//! USD stage → [`xms_scene::Scene`]: captures raw, USD-shaped data (no
//! triangulation, subdivision or baking; that's the renderer's sync), with the
//! time samples a shutter window needs. The counterpart of Hydra's UsdImaging.

use std::collections::HashSet;
use std::path::Path as FsPath;
use std::time::Instant;

use openusd::usd::{Attribute, Prim, Stage, TimeCode};
use openusd::vt::{Value, ValueKind};
use xms_scene as rs;
use xms_scene::{Mat4d, Path, PrimKind, Sampled};

use crate::values::{binding, int_array, numeric_values, scalar, tok, type_of, vec3_array};
use crate::xform::{op_matrix, quat_components};
use crate::M4;

/// What to translate.
#[derive(Clone, Debug)]
pub struct SceneOptions {
    /// Time code (default: the stage's start time, else the default value)
    pub time: Option<f64>,
    /// Shutter interval as offsets from `time` (frames). (0, 0) = one instant
    pub shutter: (f64, f64),
    /// Import BasisCurves
    pub import_curves: bool,
    /// Which primvars curves and points capture: `None` = all of them;
    /// `Some(prefix)` = the standard ones (widths, normals, texture
    /// coordinates, displayColor / displayOpacity) plus those named `prefix…`
    /// (e.g. `primvars:user:mask` with `user:`, kept as `user:mask`). Grooms
    /// often carry many per-point attributes nothing renders; a prefix keeps
    /// them from being decoded
    pub curve_primvars: Option<String>,
    /// Only what drawing the stage as boxes needs: the hierarchy, transforms,
    /// visibility, purpose, instancing, and each mesh, curves or points as the
    /// box of its authored `extent` (of its points when it has none). No mesh
    /// arrays, primvars, materials, bindings or authored values: a first pass a
    /// big stage can show quickly, before the whole of it.
    pub boxes_only: bool,
    /// Meshes, curves and points of `render` purpose (their own or inherited)
    /// kept as their boxes, as `boxes_only` makes them, their arrays not
    /// read: the heavy geometry a viewport showing proxies does not draw.
    /// The prims are there, with everything else read.
    pub skip_render_meshes: bool,
    /// Payloads left unloaded as the stage opens (USD's
    /// `InitialLoadSet::LoadNone`), else all loaded.
    pub load_none: bool,
    /// Then, in order, payloads loaded (`true`, with those below them) or
    /// unloaded (`false`, with those below them) at these paths of the stage.
    pub load_rules: Vec<(String, bool)>,
    /// Every time sample of the stage, over its authored time range (all of
    /// them when it states none), not those of the shutter alone: a stage to
    /// be shown at any frame from one translation.
    pub all_samples: bool,
    /// A layer composed over the stage, strongest (its session layer): the
    /// variants chosen in Imago.
    pub session_layer: Option<String>,
    /// Files under the stage's, weaker in this order: the stage is the file
    /// and these as one layer stack (Load USDs in line), its root an
    /// in-memory layer naming them, nothing written.
    pub under: Vec<String>,
    /// A population mask, as USD's `UsdStagePopulationMask`: only the prims at
    /// these paths, what is below them and the prims above them (as their
    /// parents, without their other children) are translated. Empty: every
    /// prim.
    pub mask: Vec<String>,
}

/// Whether the prim at `path` is in `mask` (`SceneOptions::mask`): at or
/// below one of its paths, or above one. Everything when it is empty.
pub fn in_mask(mask: &[String], path: &str) -> bool {
    let below = |p: &str, of: &str| p == of || p.strip_prefix(of).is_some_and(|r| r.starts_with('/'));
    let mut paths = mask
        .iter()
        .map(|m| m.trim().trim_end_matches('/'))
        .filter(|m| !m.is_empty())
        .peekable();
    paths.peek().is_none() || paths.any(|m| below(path, m) || below(m, path))
}

/// The default curve-primvar prefix.
pub const CURVE_PRIMVAR_PREFIX: &str = "user:";

/// Where scene-layer translation spent its time (reported as an import note).
#[derive(Default)]
struct Profile {
    curve_points: std::time::Duration,
    curve_widths_normals: std::time::Duration,
    curve_primvars: std::time::Duration,
    curve_primvars_read: usize,
    meshes: std::time::Duration,
    /// Sampled attributes: openusd decoding vs. rray's conversion
    decode: std::time::Duration,
    convert: std::time::Duration,
    /// Curve / points primvars not captured: name → prims
    skipped: std::collections::BTreeMap<String, usize>,
    /// What the full pass took from the boxes pass instead of reading again:
    /// prims (transform, visibility, purpose), point arrays.
    reused: (usize, usize),
    /// Render-purpose meshes, curves and points kept as their boxes
    /// (`SceneOptions::skip_render_meshes`), by path: one met again in full
    /// (a prototype's) is taken out.
    render_boxed: HashSet<String>,
    /// Payloads left unloaded, and those of them drawn as their
    /// `extentsHint`.
    unloaded: (usize, usize),
}

/// What the boxes pass read that the full pass needs too, by the prim's path
/// on the stage: the full pass takes it instead of reading it again. Both
/// passes read the same stage at the same time and window.
#[derive(Default)]
struct Read {
    /// Local transform and reset, visibility, purpose.
    prims: crate::HashMap<String, (Sampled<Mat4d>, bool, Sampled<bool>, rs::Purpose)>,
    /// Points read for a box where the prim authors no extent: the mesh's own
    /// when they do not change over time.
    points: crate::HashMap<String, Vec<[f32; 3]>>,
}

impl Default for SceneOptions {
    fn default() -> Self {
        SceneOptions {
            time: None,
            shutter: (0.0, 0.0),
            import_curves: true,
            curve_primvars: Some(CURVE_PRIMVAR_PREFIX.to_string()),
            boxes_only: false,
            skip_render_meshes: false,
            load_none: false,
            load_rules: vec![],
            all_samples: false,
            session_layer: None,
            under: vec![],
            mask: vec![],
        }
    }
}

/// The stage at `path`, with `opts`' session layer over it when it has one,
/// and its payloads loaded as `opts` says (`load_none`, `load_rules`).
fn open(path: &str, opts: &SceneOptions) -> Result<Stage, String> {
    let mut builder = Stage::builder();
    if let Some(session) = &opts.session_layer {
        builder = builder.session_layer(session.as_str());
    }
    if opts.load_none {
        builder = builder.load(openusd::usd::InitialLoadSet::LoadNone);
    }
    let stage = if opts.under.is_empty() {
        builder.open(path).map_err(|e| format!("Failed to open stage: {e}"))?
    } else {
        stacked(builder, path, &opts.under)?
    };
    for (at, load) in &opts.load_rules {
        let done = if *load {
            stage.load(at.as_str(), openusd::usd::LoadPolicy::WithDescendants)
        } else {
            stage.unload(at.as_str())
        };
        done.map_err(|e| format!("Payload rule {at}: {e}"))?;
    }
    Ok(stage)
}

/// `path` over `under` as one layer stack: an in-memory root layer whose
/// `subLayers` name them, strongest first, openusd opening each file as it
/// does any sublayer. Up axis, unit and time codes, which a stage reads from
/// its root, from the weakest file that has them (the model's).
fn stacked(builder: openusd::usd::StageBuilder, path: &str, under: &[String]) -> Result<Stage, String> {
    let mut root = openusd::sdf::Layer::new_anonymous("xms_stack.usda");
    let names: Vec<String> = std::iter::once(path.to_string()).chain(under.iter().cloned()).collect();
    root.edit(|l| {
        l.pseudo_root_mut()?.set_sublayers(names);
        Ok(())
    })
    .map_err(|e| format!("Stack: {e}"))?;
    let stage = builder
        .open_layer(root)
        .map_err(|e| format!("Failed to open stage: {e}"))?;
    let layers = stage.layer_stack();
    for field in [
        "upAxis",
        "metersPerUnit",
        "timeCodesPerSecond",
        "framesPerSecond",
        "startTimeCode",
        "endTimeCode",
    ] {
        let found = layers.iter().skip(1).rev().find_map(|id| {
            let layer = stage.layer(id).ok()??;
            let root = layer.pseudo_root().ok()??;
            root.field(field).ok().flatten()
        });
        if let Some(v) = found {
            let _ = stage.set_stage_metadata(field, v);
        }
    }
    Ok(stage)
}

/// A translated stage.
pub struct Translated {
    pub scene: rs::Scene,
    pub warnings: Vec<String>,
    pub seconds: f64,
}

/// Open `path` and translate the whole stage.
pub fn translate(path: &FsPath, opts: SceneOptions) -> Result<Translated, String> {
    let path_str = path.to_str().ok_or("Non-UTF-8 path")?;
    crate::register_formats();
    let stage = open(path_str, &opts)?;
    translate_stage(&stage, path, opts)
}

/// Open the stage once and translate it twice: as boxes first (handed to
/// `boxes` as soon as they are made), then in full, taking what the boxes pass
/// read (`Read`) rather than reading it again. For a big stage read in the
/// background: what it looks like is shown long before all of it is read.
pub fn translate_phased(
    path: &FsPath,
    opts: SceneOptions,
    boxes: impl FnOnce(Translated),
) -> Result<Translated, String> {
    let path_str = path.to_str().ok_or("Non-UTF-8 path")?;
    crate::register_formats();
    let stage = open(path_str, &opts)?;
    // The full pass takes what the boxes pass read.
    let read = match translate_reading(
        &stage,
        path,
        SceneOptions {
            boxes_only: true,
            ..opts.clone()
        },
        Read::default(),
    ) {
        Ok((first, read)) => {
            boxes(first);
            read
        }
        Err(_) => Read::default(),
    };
    translate_reading(
        &stage,
        path,
        SceneOptions {
            boxes_only: false,
            ..opts
        },
        read,
    )
    .map(|(t, _)| t)
}

/// Translate an already-open stage (`path` is its root layer, for `.mtlx`
/// references).
pub fn translate_stage(stage: &Stage, path: &FsPath, opts: SceneOptions) -> Result<Translated, String> {
    translate_reading(stage, path, opts, Read::default()).map(|(t, _)| t)
}

/// `translate_stage`, given what an earlier pass read (`prior`); a boxes pass
/// also gives back what it read, for the full pass.
fn translate_reading(
    stage: &Stage,
    path: &FsPath,
    opts: SceneOptions,
    prior: Read,
) -> Result<(Translated, Read), String> {
    let t0 = Instant::now();
    let path_str = path.to_str().ok_or("Non-UTF-8 path")?;
    let z_up = stage
        .stage_metadata("upAxis")
        .ok()
        .flatten()
        .and_then(|v| tok(&v))
        .is_some_and(|a| a.eq_ignore_ascii_case("Z"));
    let meters_per_unit = stage.stage_metadata("metersPerUnit").ok().flatten().and_then(scalar);
    let default_prim = stage
        .stage_metadata("defaultPrim")
        .ok()
        .flatten()
        .and_then(|v| tok(&v))
        .filter(|s| !s.is_empty());
    let render_settings = stage
        .stage_metadata("renderSettingsPrimPath")
        .ok()
        .flatten()
        .and_then(|v| tok(&v))
        .filter(|s| !s.is_empty());
    let time_range = stage
        .has_authored_time_code_range()
        .then(|| (stage.start_time_code(), stage.end_time_code()));
    let time = opts.time.or(time_range.map(|r| r.0));
    let t = time.unwrap_or(0.0);
    let mut tr = Translator {
        stage,
        mask: opts.mask.clone(),
        time,
        window: match (opts.all_samples, time_range) {
            (true, Some((start, end))) => (start.min(end), start.max(end)),
            (true, None) => (-1e15, 1e15),
            (false, _) => (t + opts.shutter.0, t + opts.shutter.1),
        },
        import_curves: opts.import_curves,
        boxes_only: opts.boxes_only,
        skip_render: opts.skip_render_meshes && !opts.boxes_only,
        undefined: false,
        payloads: opts.load_none || !opts.load_rules.is_empty(),
        purposes: vec![],
        render_protos: HashSet::new(),
        scene: rs::Scene::new(),
        warnings: Vec::new(),
        prototypes: HashSet::new(),
        mtlx_refs: crate::materialx::scan_mtlx_references(path),
        unresolved_materials: 0,
        proto_problems: (0, 0, 0),
        rebase: None,
        rebased_protos: 0,
        in_proto: 0,
        proto_drops: (0, 0, 0),
        proto_stack: Vec::new(),
        proxy_active: 0,
        curve_primvars: opts.curve_primvars.clone(),
        profile: std::cell::RefCell::new(Profile::default()),
        prior: std::cell::RefCell::new(prior),
        read: std::cell::RefCell::new(Read::default()),
    };
    tr.scene.info = rs::StageInfo {
        z_up,
        meters_per_unit,
        time_range,
        time_codes_per_second: stage.time_codes_per_second(),
        source: Some(path_str.to_string()),
        default_prim,
        render_settings,
    };
    tr.scene.set_time(rs::SceneTime {
        time: t,
        shutter_open: opts.shutter.0,
        shutter_close: opts.shutter.1,
    });
    let roots = stage.root_prims().map_err(|e| format!("Can't list root prims: {e}"))?;
    // Root prims come back as names
    for name in roots {
        if let Ok(prim) = stage.prim(format!("/{}", name.as_str()).as_str()) {
            // An `over` no layer defines is listed, as Solaris does (a layer
            // of materials and overs for another's prims), but nothing in it
            // is drawn, as USD draws only defined prims (an Alembic file's
            // instance prototypes are such).
            tr.undefined = !prim.is_defined().unwrap_or(true);
            tr.walk(&prim);
            tr.undefined = false;
        }
    }
    {
        // How many prototypes actually hold children in the scene layer
        let root = rs::Path::root();
        let protos: Vec<rs::Path> = tr
            .scene
            .children(&root)
            .iter()
            .filter(|c| c.name().starts_with("__Prototype"))
            .cloned()
            .collect();
        let filled = protos.iter().filter(|p| !tr.scene.children(p).is_empty()).count();
        let (inactive, typed, path) = tr.proto_drops;
        tr.warnings.push(format!(
            "Prototypes in the scene layer: {} ({filled} with children) · prims dropped inside prototypes: {inactive} inactive/abstract, {typed} shader/subset type, {path} unparsable path · {} kept because their instance proxy is active",
            protos.len(),
            tr.proxy_active
        ));
        let (ok, empty, failed) = tr.proto_problems;
        if ok + empty + failed > 0 {
            tr.warnings.push(format!(
                "Native-instance prototypes: {ok} translated with children, {empty} opened but empty, {failed} failed to open; \
                 {} reported their prims under an instance path (filed under the prototype path)",
                tr.rebased_protos
            ));
        }
    }
    if tr.unresolved_materials > 0 {
        tr.warnings.push(format!(
            "{} material(s) without a resolvable surface shader",
            tr.unresolved_materials
        ));
    }
    let Translator {
        mut scene,
        mut warnings,
        profile,
        read,
        ..
    } = tr;
    // Where the time went
    {
        let p = profile.into_inner();
        let total = t0.elapsed();
        let known = p.curve_points + p.curve_widths_normals + p.curve_primvars + p.meshes;
        let mut note = format!(
            "Scene-layer translation: curve points {:.2} s · curve widths / normals {:.2} s · other curve primvars {:.2} s ({} read) · meshes {:.2} s · everything else {:.2} s · (all sampled attributes: decoding {:.2} s, converting {:.2} s)",
            p.curve_points.as_secs_f64(),
            p.curve_widths_normals.as_secs_f64(),
            p.curve_primvars.as_secs_f64(),
            p.curve_primvars_read,
            p.meshes.as_secs_f64(),
            total.saturating_sub(known).as_secs_f64(),
            p.decode.as_secs_f64(),
            p.convert.as_secs_f64()
        );
        if !p.render_boxed.is_empty() {
            note.push_str(&format!(
                " · {} render-purpose meshes, curves or points kept as their boxes, not read",
                p.render_boxed.len()
            ));
        }
        if p.reused != (0, 0) {
            note.push_str(&format!(
                " · from the boxes pass: {} prims' transforms, visibility and purpose, {} point arrays",
                p.reused.0, p.reused.1
            ));
        }
        if !p.skipped.is_empty() {
            let names: Vec<&str> = p.skipped.keys().map(String::as_str).take(12).collect();
            let more = p.skipped.len().saturating_sub(names.len());
            note.push_str(&format!(
                " · curve primvars not captured (not standard, not prefixed): {}{}",
                names.join(", "),
                if more > 0 {
                    format!(" (+{more} more)")
                } else {
                    String::new()
                }
            ));
        }
        warnings.push(note);
        if p.unloaded.0 > 0 {
            warnings.push(format!(
                "{} payloads not loaded: {} drawn as the box of their extentsHint, {} without one",
                p.unloaded.0,
                p.unloaded.1,
                p.unloaded.0 - p.unloaded.1
            ));
        }
        if !p.render_boxed.is_empty() {
            warnings.push(format!(
                "{} render-purpose meshes, curves or points shown as their boxes, not read: they are read when render is shown, and for a render or Write USD",
                p.render_boxed.len()
            ));
        }
    }
    // The translation itself isn't a change to sync incrementally
    let _ = scene.take_changes();
    Ok((
        Translated {
            scene,
            warnings,
            seconds: t0.elapsed().as_secs_f64(),
        },
        read.into_inner(),
    ))
}

struct Translator<'s> {
    stage: &'s Stage,
    /// The population mask (`SceneOptions::mask`).
    mask: Vec<String>,
    /// What an earlier pass read, taken as it is needed.
    prior: std::cell::RefCell<Read>,
    /// What this pass read, kept for a later one (a boxes pass's).
    read: std::cell::RefCell<Read>,
    time: Option<f64>,
    window: (f64, f64),
    import_curves: bool,
    boxes_only: bool,
    /// `SceneOptions::skip_render_meshes`, in a full pass.
    skip_render: bool,
    /// Walking below a root prim no layer defines (an `over`): its prims are
    /// listed, their geometry, lights and cameras not read.
    undefined: bool,
    /// Some payloads may be unloaded (`SceneOptions::load_none`,
    /// `load_rules`): each prim is asked whether it is loaded.
    payloads: bool,
    /// The purpose each prim being walked has, its own or inherited: the
    /// innermost last.
    purposes: Vec<rs::Purpose>,
    /// Native-instance prototypes walked under `render` purpose while render
    /// meshes are skipped: walked again, in full, when an instance of another
    /// purpose is met.
    render_protos: HashSet<String>,
    scene: rs::Scene,
    warnings: Vec<String>,
    /// Native-instance prototypes already translated
    prototypes: HashSet<String>,
    /// Materials defined by referenced .mtlx documents: path → (file, target)
    mtlx_refs: crate::HashMap<String, (String, String)>,
    /// Materials whose surface couldn't be found (diagnostics for the first
    /// few)
    unresolved_materials: usize,
    /// Native prototypes: (translated with children, opened but empty, failed
    /// to open)
    proto_problems: (usize, usize, usize),
    /// While translating a prototype whose prims report paths elsewhere
    /// (openusd composes prototypes in place, under a canonical instance):
    /// rewrite paths starting with `.0` to start with `.1` (the
    /// `/__Prototype_N` path)
    rebase: Option<(String, String)>,
    /// Prototypes whose prims reported paths outside the prototype
    rebased_protos: usize,
    /// Depth inside prototype translation, and prims dropped there by reason:
    /// (inactive or abstract, shader / node graph / subset type, unparsable
    /// path)
    in_proto: usize,
    proto_drops: (usize, usize, usize),
    /// Prototypes being translated: (prototype root path, path of the instance
    /// that led to it), innermost last. Used to see a prim as its instance
    /// proxy
    proto_stack: Vec<(String, String)>,
    /// Prototype prims kept because their instance proxy is active
    proxy_active: usize,
    curve_primvars: Option<String>,
    profile: std::cell::RefCell<Profile>,
}

fn not_block(v: Option<Value>) -> Option<Value> {
    match v {
        Some(Value::ValueBlock) | Some(Value::None) => None,
        other => other,
    }
}

fn path_of(prim: &Prim) -> Option<Path> {
    Path::new(&prim.path().to_string()).ok()
}

/// nalgebra column-vector matrix → USD row-vector `Mat4d`.
fn to_mat4d(m: &M4) -> Mat4d {
    Mat4d(std::array::from_fn(|i| std::array::from_fn(|j| m[(j, i)])))
}

fn to_u32s(v: Vec<i64>) -> Vec<u32> {
    v.into_iter().map(|x| x.max(0) as u32).collect()
}

/// Authored interpolation token; `None` when unauthored (or unknown).
fn interpolation(t: Option<String>) -> Option<rs::Interpolation> {
    match t.as_deref() {
        Some("constant") => Some(rs::Interpolation::Constant),
        Some("uniform") => Some(rs::Interpolation::Uniform),
        Some("varying") => Some(rs::Interpolation::Varying),
        Some("vertex") => Some(rs::Interpolation::Vertex),
        Some("faceVarying") => Some(rs::Interpolation::FaceVarying),
        _ => None,
    }
}

fn primvar_values(v: Value) -> Option<rs::PrimvarValues> {
    // The common array types straight to their final form (no padded intermediate;
    // a float array is moved as is), large ones in parallel
    use rayon::prelude::*;
    let big = |n: usize| n >= crate::values::PAR_CONVERT;
    match v {
        Value::FloatVec(a) => return Some(rs::PrimvarValues::Float(a.into_vec())),
        Value::DoubleVec(a) if big(a.len()) => {
            return Some(rs::PrimvarValues::Float(a.par_iter().map(|&x| x as f32).collect()))
        }
        Value::DoubleVec(a) => return Some(rs::PrimvarValues::Float(a.iter().map(|&x| x as f32).collect())),
        Value::Vec2fVec(a) if big(a.len()) => {
            return Some(rs::PrimvarValues::Float2(a.par_iter().map(|p| [p.x, p.y]).collect()))
        }
        Value::Vec2fVec(a) => return Some(rs::PrimvarValues::Float2(a.iter().map(|p| [p.x, p.y]).collect())),
        Value::Vec3fVec(a) if big(a.len()) => {
            return Some(rs::PrimvarValues::Float3(
                a.par_iter().map(|p| [p.x, p.y, p.z]).collect(),
            ))
        }
        Value::Vec3fVec(a) => return Some(rs::PrimvarValues::Float3(a.iter().map(|p| [p.x, p.y, p.z]).collect())),
        Value::Vec3dVec(a) if big(a.len()) => {
            return Some(rs::PrimvarValues::Float3(
                a.par_iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect(),
            ))
        }
        Value::Vec3dVec(a) => {
            return Some(rs::PrimvarValues::Float3(
                a.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect(),
            ))
        }
        other => primvar_values_generic(other),
    }
}

/// Other kinds (scalars, ints, halves, doubles of other widths, …) through the
/// padded numeric reader.
fn primvar_values_generic(v: Value) -> Option<rs::PrimvarValues> {
    let (dims, vals) = numeric_values(v)?;
    Some(match dims {
        1 => rs::PrimvarValues::Float(vals.iter().map(|x| x[0]).collect()),
        2 => rs::PrimvarValues::Float2(vals.iter().map(|x| [x[0], x[1]]).collect()),
        3 => rs::PrimvarValues::Float3(vals.iter().map(|x| [x[0], x[1], x[2]]).collect()),
        _ => rs::PrimvarValues::Float4(vals),
    })
}

/// A shader input value as a scene value (tokens, strings and assets become
/// text).
fn shader_value(v: Value) -> Option<rs::ShaderValue> {
    if let Some(s) = tok(&v) {
        return Some(rs::ShaderValue::String(s));
    }
    Some(match v {
        Value::AssetPath(ap) => {
            if ap.is_empty() {
                return None;
            }
            rs::ShaderValue::Asset(
                ap.resolved_path()
                    .map(str::to_string)
                    .unwrap_or_else(|| ap.asset_path().to_string()),
            )
        }
        // Arrays, whole.
        Value::IntVec(a) => rs::ShaderValue::Ints(a.into_vec()),
        Value::Int64Vec(a) => rs::ShaderValue::Ints(a.into_iter().map(|x| x as i32).collect()),
        Value::BoolVec(a) => rs::ShaderValue::Ints(a.into_iter().map(i32::from).collect()),
        Value::StringVec(a) => rs::ShaderValue::Strings(a.into_vec()),
        Value::TokenVec(a) => rs::ShaderValue::Strings(a.iter().map(|t| t.as_str().to_string()).collect()),
        Value::Vec4fVec(a) => rs::ShaderValue::Floats {
            width: 4,
            values: a.iter().flat_map(|p| [p.x, p.y, p.z, p.w]).collect(),
        },
        Value::Vec4dVec(a) => rs::ShaderValue::Floats {
            width: 4,
            values: a
                .iter()
                .flat_map(|p| [p.x as f32, p.y as f32, p.z as f32, p.w as f32])
                .collect(),
        },
        v @ (Value::FloatVec(_)
        | Value::DoubleVec(_)
        | Value::HalfVec(_)
        | Value::Vec2fVec(_)
        | Value::Vec2dVec(_)
        | Value::Vec2hVec(_)
        | Value::Vec3fVec(_)
        | Value::Vec3dVec(_)
        | Value::Vec3hVec(_)) => {
            let (width, values) = numeric_values(v)?;
            rs::ShaderValue::Floats {
                width,
                values: values
                    .into_iter()
                    .flat_map(|x| x.into_iter().take(width as usize))
                    .collect(),
            }
        }
        Value::Bool(b) => rs::ShaderValue::Bool(b),
        Value::Int(i) => rs::ShaderValue::Int(i),
        Value::Int64(i) => rs::ShaderValue::Int(i as i32),
        Value::Float(f) => rs::ShaderValue::Float(f),
        Value::Double(d) => rs::ShaderValue::Float(d as f32),
        other => {
            let (dims, vals) = numeric_values(other)?;
            let x = *vals.first()?;
            match dims {
                1 => rs::ShaderValue::Float(x[0]),
                2 => rs::ShaderValue::Vec2([x[0], x[1]]),
                3 => rs::ShaderValue::Vec3([x[0], x[1], x[2]]),
                _ => rs::ShaderValue::Vec4(x),
            }
        }
    })
}

/// Properties the scene layer reads where they belong (geometry, primvars,
/// transforms, bindings), or that are arrays by schema: not listed among a
/// prim's authored values.
fn listed_elsewhere(name: &str) -> bool {
    const ARRAYS: &[&str] = &[
        "points",
        "normals",
        "faceVertexCounts",
        "faceVertexIndices",
        "holeIndices",
        "extent",
        "extentsHint",
        "velocities",
        "accelerations",
        "widths",
        "curveVertexCounts",
        "cornerIndices",
        "cornerSharpnesses",
        "creaseIndices",
        "creaseLengths",
        "creaseSharpnesses",
        "positions",
        "orientations",
        "scales",
        "protoIndices",
        "ids",
        "invisibleIds",
        "angularVelocities",
        "xformOpOrder",
        "proxyPrim",
        "prototypes",
    ];
    ARRAYS.contains(&name)
        || [
            "primvars:",
            "xformOp:",
            "material:binding",
            "collection:",
            "skel:",
            "proxyPrim",
        ]
        .iter()
        .any(|p| name.starts_with(p))
}

/// A primvar of one value for the whole prim: interpolation `constant`, or
/// none authored (USD's fallback). Renderers' settings on groups are these,
/// and the prims below inherit them. Its `:indices` are not one.
fn constant_primvar(prim: &Prim, name: &str) -> bool {
    let authored = || {
        prim.attribute(name)
            .metadata::<Value>("interpolation")
            .ok()
            .flatten()
            .and_then(|v| tok(&v))
    };
    name.starts_with("primvars:")
        && !name.ends_with(":indices")
        && matches!(interpolation(authored()), None | Some(rs::Interpolation::Constant))
}

/// A value that is one value: a number, a bool, a token, a string, an asset or
/// a small vector. Arrays are not.
fn one_value(v: Value) -> Option<rs::ShaderValue> {
    if numeric_values(v.clone()).is_some_and(|(_, values)| values.len() != 1) {
        return None;
    }
    shader_value(v)
}

/// Where a connected attribute's value comes from.
enum Source {
    /// Output `output` of the shader at `node`
    Node(String, String),
    /// A value (e.g. a material interface input)
    Value(Value),
    None,
}

impl<'s> Translator<'s> {
    // ----- attribute access ------------------------------------------------

    /// Value at the translation time (default value, then earliest sample, when
    /// no time).
    fn value(&self, prim: &Prim, name: &str) -> Option<Value> {
        let a = prim.attribute(name);
        not_block(match self.time {
            Some(t) => a
                .get_at::<Value>(TimeCode::new(t))
                .ok()
                .flatten()
                .or_else(|| a.get::<Value>().ok().flatten()),
            None => a
                .get::<Value>()
                .ok()
                .flatten()
                .or_else(|| a.get_at::<Value>(TimeCode::EARLIEST).ok().flatten()),
        })
    }

    fn value_at(&self, prim: &Prim, name: &str, t: f64) -> Option<Value> {
        let a = prim.attribute(name);
        not_block(
            a.get_at::<Value>(TimeCode::new(t))
                .ok()
                .flatten()
                .or_else(|| a.get::<Value>().ok().flatten()),
        )
    }

    /// Sample times of an animated attribute covering the shutter window
    /// (samples inside it plus the bracketing ones); empty when it's static.
    fn sample_times(&self, attr: &Attribute) -> Vec<f64> {
        if !attr.might_be_time_varying().unwrap_or(false) {
            return Vec::new();
        }
        let (open, close) = self.window;
        let mut times = attr.time_samples_in(open..=close).unwrap_or_default();
        for t in [open, close] {
            if let Ok(Some((lo, hi))) = attr.bracketing_time_samples(TimeCode::new(t)) {
                times.push(lo);
                times.push(hi);
            }
        }
        times.sort_by(f64::total_cmp);
        times.dedup();
        times
    }

    /// An attribute as time samples over the shutter window, converted by `f`
    /// (one sample when it's static).
    fn sampled<T: Clone>(&self, prim: &Prim, name: &str, f: impl Fn(Value) -> Option<T>) -> Option<Sampled<T>> {
        let attr = prim.attribute(name);
        let times = self.sample_times(&attr);
        let (mut dec, mut conv) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
        let mut timed = |get: &dyn Fn() -> Option<Value>| -> Option<T> {
            let t0 = std::time::Instant::now();
            let v = get();
            let t1 = std::time::Instant::now();
            let out = v.and_then(&f);
            dec += t1 - t0;
            conv += t1.elapsed();
            out
        };
        let samples: Vec<(f64, T)> = if times.len() > 1 {
            times
                .into_iter()
                .filter_map(|t| {
                    timed(&|| not_block(attr.get_at::<Value>(TimeCode::new(t)).ok().flatten())).map(|x| (t, x))
                })
                .collect()
        } else {
            timed(&|| self.value(prim, name))
                .map(|x| vec![(self.time.unwrap_or(0.0), x)])
                .unwrap_or_default()
        };
        {
            let mut p = self.profile.borrow_mut();
            p.decode += dec;
            p.convert += conv;
        }
        (!samples.is_empty()).then(|| Sampled::from_samples(samples))
    }

    fn scalar_of(&self, prim: &Prim, names: &[&str], default: f64) -> f64 {
        names
            .iter()
            .find_map(|n| self.value(prim, n).and_then(scalar))
            .unwrap_or(default)
    }

    fn token_of(&self, prim: &Prim, name: &str) -> Option<String> {
        self.value(prim, name).and_then(|v| tok(&v))
    }

    fn sampled_f32(&self, prim: &Prim, names: &[&str], default: f32) -> Sampled<f32> {
        names
            .iter()
            .find_map(|n| self.sampled(prim, n, |v| scalar(v).map(|x| x as f32)))
            .unwrap_or_else(|| Sampled::constant(default))
    }

    // ----- transforms --------------------------------------------------------

    /// Its `xformOpOrder`, empty when it has none.
    fn op_order(&self, prim: &Prim) -> Vec<String> {
        match self.value(prim, "xformOpOrder") {
            Some(Value::TokenVec(v)) => v.iter().map(|t| t.as_str().to_string()).collect(),
            Some(Value::StringVec(v)) => v.into_vec(),
            _ => Vec::new(),
        }
    }

    /// Local transform from xformOps, sampled at the union of the ops' sample
    /// times in the window, and the `resetXformStack` flag.
    fn local_xform(&self, prim: &Prim) -> (Sampled<Mat4d>, bool) {
        let ops = self.op_order(prim);
        if ops.is_empty() {
            return (Sampled::default(), false);
        }
        let reset = ops.iter().any(|o| o == "!resetXformStack!");
        let mut times: Vec<f64> = Vec::new();
        for op in &ops {
            let name = op.strip_prefix("!invert!").unwrap_or(op);
            if name != "!resetXformStack!" {
                times.extend(self.sample_times(&prim.attribute(name)));
            }
        }
        times.sort_by(f64::total_cmp);
        times.dedup();
        let eval = |t: Option<f64>| -> M4 {
            let mut m = M4::identity();
            for op in &ops {
                if op == "!resetXformStack!" {
                    m = M4::identity();
                    continue;
                }
                let (inverse, name) = match op.strip_prefix("!invert!") {
                    Some(n) => (true, n),
                    None => (false, op.as_str()),
                };
                let val = match t {
                    Some(t) => self.value_at(prim, name, t),
                    None => self.value(prim, name),
                };
                let Some(val) = val else { continue };
                let kind = name.split(':').nth(1).unwrap_or("");
                let Some(mut om) = op_matrix(kind, val) else { continue };
                if inverse {
                    om = om.try_inverse().unwrap_or(om);
                }
                m *= om;
            }
            m
        };
        let samples = if times.len() > 1 {
            times.into_iter().map(|t| (t, to_mat4d(&eval(Some(t))))).collect()
        } else {
            vec![(self.time.unwrap_or(0.0), to_mat4d(&eval(None)))]
        };
        (Sampled::from_samples(samples), reset)
    }

    // ----- walk --------------------------------------------------------------

    /// Whether a prim inside a prototype is active as seen through its
    /// instance: its path is mapped back through the enclosing instances,
    /// innermost first.
    fn proxy_is_active(&self, prim: &Prim) -> bool {
        let mut s = prim.path().to_string();
        for (root, instance) in self.proto_stack.iter().rev() {
            if let Some(rest) = s
                .strip_prefix(root.as_str())
                .filter(|r| r.is_empty() || r.starts_with('/'))
            {
                s = format!("{instance}{rest}");
            }
        }
        if s == prim.path().to_string() {
            return false;
        }
        self.stage
            .prim(s.as_str())
            .ok()
            .and_then(|p| p.is_active().ok())
            .unwrap_or(false)
    }

    /// Note a prim dropped while translating a prototype (diagnostics).
    fn proto_drop(&mut self, prim: &Prim, reason: usize, why: String) {
        if self.in_proto == 0 {
            return;
        }
        let n = match reason {
            0 => &mut self.proto_drops.0,
            1 => &mut self.proto_drops.1,
            _ => &mut self.proto_drops.2,
        };
        *n += 1;
        if *n == 1 {
            self.warnings.push(format!(
                "First prototype prim dropped ({why}): {} type `{}`",
                prim.path(),
                type_of(prim)
            ));
        }
    }

    fn walk(&mut self, prim: &Prim) {
        // Outside the population mask: not composed into the scene at all.
        if self.proto_stack.is_empty() && !in_mask(&self.mask, &prim.path().to_string()) {
            return;
        }
        let active = prim.is_active();
        let abstract_ = prim.is_abstract();
        let mut is_active = active.as_ref().map_or(true, |a| *a);
        if !is_active && !self.proto_stack.is_empty() {
            // openusd can report prims in the prototype namespace as inactive where
            // the instance proxy (what the direct import reads) is active: ask the proxy
            if self.proxy_is_active(prim) {
                is_active = true;
                self.proxy_active += 1;
            }
        }
        if !is_active || abstract_.as_ref().map_or(false, |a| *a) {
            let why = format!(
                "is_active {:?}, is_abstract {:?}",
                active.as_ref().ok(),
                abstract_.as_ref().ok()
            );
            self.proto_drop(prim, 0, why);
            return;
        }
        let Some(path) = self.scene_path(prim) else {
            self.proto_drop(prim, 2, "path not accepted by the scene layer".into());
            return;
        };
        let ty = type_of(prim);
        if matches!(ty.as_str(), "Shader" | "NodeGraph" | "GeomSubset") {
            self.proto_drop(prim, 1, format!("type {ty}"));
            return; // captured by their material / mesh
        }
        // As the boxes pass read them, else read now.
        let key = prim.path().to_string();
        let known = self.prior.borrow_mut().prims.remove(&key);
        let (xf, reset, visible, purpose) = match known {
            Some(k) => {
                self.profile.borrow_mut().reused.0 += 1;
                k
            }
            None => {
                let (xf, reset) = self.local_xform(prim);
                let visible = self
                    .sampled(prim, "visibility", |v| tok(&v).map(|t| t != "invisible"))
                    .unwrap_or_default();
                let purpose = match self.token_of(prim, "purpose").as_deref() {
                    Some("render") => rs::Purpose::Render,
                    Some("proxy") => rs::Purpose::Proxy,
                    Some("guide") => rs::Purpose::Guide,
                    _ => rs::Purpose::Default,
                };
                (xf, reset, visible, purpose)
            }
        };
        // Its purpose as USD has it: its own, else the one above it.
        let effective = match purpose {
            rs::Purpose::Default => self.purposes.last().copied().unwrap_or_default(),
            own => own,
        };
        let render = effective == rs::Purpose::Render;
        if !render {
            self.profile.borrow_mut().render_boxed.remove(&key);
        }
        // A payload left unloaded: the prim, as the box of its `extentsHint`
        // when it has one, and nothing below it composed or read.
        let unloaded = self.payloads && self.proto_stack.is_empty() && !prim.is_loaded().unwrap_or(true);
        let mut descend = true;
        let kind = if self.undefined && ty != "Material" {
            // Under an `over` root: listed, not drawn; its materials read.
            PrimKind::Group
        } else if unloaded {
            descend = false;
            let hinted = self.hint_box(prim);
            let mut p = self.profile.borrow_mut();
            p.unloaded.0 += 1;
            p.unloaded.1 += usize::from(hinted.is_some());
            hinted.map_or(PrimKind::Group, |m| PrimKind::Mesh(Box::new(m)))
        } else if prim.is_instance().unwrap_or(false) {
            descend = false; // instance proxies: the prototype is translated once
                             // `prototype()` gives the prototype's path (`/__Prototype_N`)
            match prim.prototype() {
                Ok(Some(proto)) => {
                    let proto_path = proto.to_string();
                    let first = self.prototypes.insert(proto_path.clone());
                    // Walked as boxes for a render instance, met now from one
                    // of another purpose: walked again, in full.
                    let again = !first && !render && self.render_protos.remove(&proto_path);
                    if first || again {
                        if self.skip_render && render {
                            self.render_protos.insert(proto_path.clone());
                        }
                        match self.stage.prim(proto_path.as_str()) {
                            Ok(proto_prim) => {
                                let n = proto_prim.children().map(|c| c.len());
                                self.purposes.push(effective);
                                self.walk_prototype(&proto_prim, &prim.path().to_string());
                                self.purposes.pop();
                                if !matches!(n, Ok(k) if k > 0) {
                                    self.proto_problems.1 += 1;
                                    if self.proto_problems.1 <= 3 {
                                        let inst_children = prim
                                            .children()
                                            .map_or_else(|e| format!("error {e}"), |c| c.len().to_string());
                                        let n = n.map_or_else(|e| format!("error {e}"), |k| k.to_string());
                                        self.warnings.push(format!(
                                            "Prototype {proto_path} (of instance {}) opened but lists {n} children; the instance itself lists {inst_children}",
                                            prim.path()
                                        ));
                                    }
                                } else {
                                    self.proto_problems.0 += 1;
                                }
                            }
                            Err(e) => {
                                self.proto_problems.2 += 1;
                                if self.proto_problems.2 <= 3 {
                                    let inst_children = prim
                                        .children()
                                        .map_or_else(|e| format!("error {e}"), |c| c.len().to_string());
                                    self.warnings.push(format!(
                                        "Prototype {proto_path} (of instance {}) can't be opened by path: {e}; the instance itself lists {inst_children} children",
                                        prim.path()
                                    ));
                                }
                            }
                        }
                    }
                    match Path::new(&proto_path) {
                        Ok(p) => PrimKind::Instance { prototype: p },
                        Err(_) => PrimKind::Group,
                    }
                }
                _ => PrimKind::Group,
            }
        } else {
            // Geometry, or what stands for it in a render prim skipped.
            let geometry = matches!(ty.as_str(), "Mesh" | "Points") || (ty == "BasisCurves" && self.import_curves);
            match ty.as_str() {
                "Mesh" | "BasisCurves" | "Points" if self.boxes_only => self
                    .box_of(prim)
                    .map_or(PrimKind::Group, |m| PrimKind::Mesh(Box::new(m))),
                _ if geometry && render && self.skip_render => {
                    self.profile.borrow_mut().render_boxed.insert(key.clone());
                    self.box_of(prim)
                        .map_or(PrimKind::Group, |m| PrimKind::Mesh(Box::new(m)))
                }
                "Material" if self.boxes_only => {
                    descend = false;
                    PrimKind::Group
                }
                "Mesh" => {
                    let t = std::time::Instant::now();
                    let k = self.mesh(prim).map_or(PrimKind::Group, |m| PrimKind::Mesh(Box::new(m)));
                    self.profile.borrow_mut().meshes += t.elapsed();
                    k
                }
                "BasisCurves" if self.import_curves => self
                    .curves(prim)
                    .map_or(PrimKind::Group, |c| PrimKind::Curves(Box::new(c))),
                "Points" => self
                    .points(prim)
                    .map_or(PrimKind::Group, |p| PrimKind::Points(Box::new(p))),
                "Sphere" | "Cube" | "Cylinder" | "Cylinder_1" | "Cone" | "Capsule" | "Capsule_1" | "Plane" => {
                    PrimKind::Gprim(Box::new(self.gprim(prim, &ty)))
                }
                "PointInstancer" => PrimKind::Instancer(Box::new(self.instancer(prim))),
                "Material" => {
                    descend = false;
                    let m = self.material(prim);
                    if m.surface.is_none() && m.mtlx_document.is_none() {
                        self.unresolved_materials += 1;
                        if self.unresolved_materials <= 3 {
                            let d = self.material_diagnostic(prim);
                            self.warnings.push(d);
                        }
                    }
                    PrimKind::Material(Box::new(m))
                }
                "DistantLight" | "SphereLight" | "RectLight" | "DiskLight" | "CylinderLight" | "DomeLight"
                | "DomeLight_1" => PrimKind::Light(Box::new(self.light(prim, &ty))),
                "Camera" => PrimKind::Camera(Box::new(self.camera(prim))),
                "RenderSettings" => PrimKind::RenderSettings(Box::new(self.render_settings(prim))),
                _ => PrimKind::Group,
            }
        };
        let mut p = rs::Prim::new(path, kind);
        p.type_name = ty.clone();
        if matches!(p.kind, PrimKind::Gprim(_)) {
            p.primvars = self.primvars(prim, &[]);
        }
        if self.boxes_only {
            self.read
                .borrow_mut()
                .prims
                .insert(key, (xf.clone(), reset, visible.clone(), purpose));
        }
        p.unloaded = unloaded;
        p.local_xform = xf;
        p.reset_xform_stack = reset;
        p.visible = visible;
        p.purpose = purpose;
        if !self.boxes_only {
            p.xform_ops = self.op_order(prim);
            p.material_binding = binding(prim).and_then(|b| self.target_path(&b));
            p.opaque = ["primvars:rray:opaque", "rray:opaque", "primvars:arnold:opaque"]
                .iter()
                .find_map(|n| self.value(prim, n).and_then(scalar))
                .map(|v| v != 0.0);
            p.authored = self.authored(prim);
            p.variants = variant_sets(prim);
            p.collections = self.collections(prim);
        }
        self.scene.insert(p);
        if descend {
            self.purposes.push(effective);
            for c in prim.children().unwrap_or_default() {
                self.walk(&c);
            }
            self.purposes.pop();
        }
    }

    /// What a prim authors beyond the schema fields the scene layer carries,
    /// for listing: `kind` and `instanceable`, every authored attribute
    /// holding one value, and its constant primvars of one value (a
    /// renderer's settings, `primvars:arnold:subdiv_iterations`, which the
    /// prims below inherit). Geometry arrays, other primvars, transforms and
    /// relationships are read where they belong, so they are skipped by name
    /// (a primvar by its interpolation) before any value is fetched.
    fn authored(&self, prim: &Prim) -> Vec<(String, rs::ShaderValue)> {
        let mut out = vec![];
        if let Ok(Some(k)) = prim.kind() {
            if !k.as_str().is_empty() {
                out.push(("kind".to_string(), rs::ShaderValue::String(k.as_str().to_string())));
            }
        }
        if let Ok(Some(Value::Bool(b))) = prim.metadata::<Value>("instanceable") {
            out.push(("instanceable".to_string(), rs::ShaderValue::Bool(b)));
        }
        for name in prim.authored_property_names().unwrap_or_default() {
            let name = name.as_str();
            if listed_elsewhere(name) && !constant_primvar(prim, name) {
                continue;
            }
            if let Some(v) = self.value(prim, name).and_then(one_value) {
                out.push((name.to_string(), v));
            }
        }
        out
    }

    /// A prim's collections: every `collection:<name>:includes` or
    /// `:excludes` it authors, with the collection's expansion rule and
    /// `includeRoot`. Targets as the scene files paths.
    fn collections(&self, prim: &Prim) -> Vec<rs::CollectionSpec> {
        let mut out: Vec<rs::CollectionSpec> = vec![];
        for name in prim.authored_property_names().unwrap_or_default() {
            let name = name.as_str();
            let Some(rest) = name.strip_prefix("collection:") else {
                continue;
            };
            let Some((c, what)) = rest.rsplit_once(':') else {
                continue;
            };
            if !matches!(what, "includes" | "excludes" | "expansionRule" | "includeRoot") {
                continue;
            }
            let k = match out.iter().position(|x| x.name == c) {
                Some(k) => k,
                None => {
                    out.push(rs::CollectionSpec {
                        name: c.to_string(),
                        expansion_rule: "expandPrims".into(),
                        ..Default::default()
                    });
                    out.len() - 1
                }
            };
            let targets = || -> Vec<String> {
                prim.relationship(name)
                    .targets()
                    .unwrap_or_default()
                    .iter()
                    .map(|t| {
                        let t = t.to_string();
                        self.target_path(&t).map(|p| p.to_string()).unwrap_or(t)
                    })
                    .collect()
            };
            match what {
                "includes" => out[k].includes = targets(),
                "excludes" => out[k].excludes = targets(),
                "expansionRule" => {
                    if let Some(t) = self.value(prim, name).and_then(|v| tok(&v)) {
                        out[k].expansion_rule = t;
                    }
                }
                _ => out[k].include_root = matches!(self.value(prim, name), Some(Value::Bool(true))),
            }
        }
        out
    }

    /// A native-instance prototype (`/__Prototype_N`) and its subtree, once.
    fn walk_prototype(&mut self, proto: &Prim, instance: &str) {
        let Some(path) = path_of(proto) else { return };
        self.proto_stack.push((path.as_str().to_string(), instance.to_string()));
        self.scene.insert(rs::Prim::new(path.clone(), PrimKind::Group));
        let children = proto.children().unwrap_or_default();
        // openusd may report a prototype's prims under the canonical instance's path;
        // file them under the prototype path, where instances (and the mapping of
        // instance-proxy paths) look for them
        let reported_parent = children
            .first()
            .map(|c| c.path().to_string())
            .and_then(|p| p.rsplit_once('/').map(|(a, _)| a.to_string()));
        let saved = self.rebase.take();
        if let Some(rp) = reported_parent.filter(|rp| !rp.is_empty() && rp != path.as_str()) {
            self.rebased_protos += 1;
            self.rebase = Some((rp, path.as_str().to_string()));
        }
        self.in_proto += 1;
        for c in children {
            self.walk(&c);
        }
        self.in_proto -= 1;
        self.rebase = saved;
        self.proto_stack.pop();
    }

    /// The scene path for a prim: its own path, rebased into the prototype
    /// being translated when its prims report paths elsewhere.
    fn scene_path(&self, prim: &Prim) -> Option<Path> {
        self.target_path(&prim.path().to_string())
    }

    /// A path (prim or relationship target) as the scene layer files it,
    /// rebased into the prototype being translated when needed.
    fn target_path(&self, s: &str) -> Option<Path> {
        if let Some((from, to)) = &self.rebase {
            if s == from {
                return Path::new(to).ok();
            }
            if let Some(rest) = s.strip_prefix(from.as_str()).filter(|r| r.starts_with('/')) {
                return Path::new(&format!("{to}{rest}")).ok();
            }
        }
        Path::new(s).ok()
    }

    // ----- geometry ------------------------------------------------------------

    fn primvar(&self, prim: &Prim, attr: &str, name: &str) -> Option<rs::Primvar> {
        let values = self.sampled(prim, attr, primvar_values)?;
        let interp = prim
            .attribute(attr)
            .metadata::<Value>("interpolation")
            .ok()
            .flatten()
            .and_then(|v| tok(&v));
        let element_size = match prim.attribute(attr).metadata::<Value>("elementSize").ok().flatten() {
            Some(Value::Int(n)) => n.max(1) as usize,
            Some(Value::Int64(n)) => n.max(1) as usize,
            _ => 1,
        };
        Some(rs::Primvar {
            name: name.to_string(),
            interpolation: interpolation(interp),
            values,
            indices: self
                .value(prim, &format!("{attr}:indices"))
                .and_then(int_array)
                .map(to_u32s),
            element_size,
        })
    }

    /// Every numeric `primvars:<name>` except normals and renderer-namespaced
    /// ones.
    fn primvars(&self, prim: &Prim, skip: &[&str]) -> Vec<rs::Primvar> {
        let mut out = Vec::new();
        for prop in prim.property_names().unwrap_or_default() {
            let full = prop.as_str();
            let Some(name) = full.strip_prefix("primvars:") else {
                continue;
            };
            if name.contains(':') || skip.contains(&name) {
                continue;
            }
            if let Some(pv) = self.primvar(prim, full, name) {
                out.push(pv);
            }
        }
        out
    }

    /// A mesh, curves or points as its box, a mesh of six quads: from its
    /// authored `extent`, or from its points when it has none (or an empty
    /// one), so every prim with geometry has a box.
    fn box_of(&self, prim: &Prim) -> Option<rs::Mesh> {
        let from_points = || {
            let points = self.value(prim, "points").and_then(vec3_array)?;
            let first = *points.first()?;
            let bounds = points.iter().fold((first, first), |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
                    [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
                )
            });
            // Kept: the full pass reads the same points for the mesh.
            self.read.borrow_mut().points.insert(prim.path().to_string(), points);
            Some(bounds)
        };
        let (lo, hi) = self
            .value(prim, "extent")
            .and_then(vec3_array)
            .filter(|e| e.len() == 2 && (0..3).all(|k| e[0][k] <= e[1][k]))
            .map(|e| (e[0], e[1]))
            .or_else(from_points)?;
        Some(box_mesh(lo, hi))
    }

    /// An unloaded payload's box: around the pairs of its `extentsHint` (one
    /// per purpose), else its `extent`. `None` without either.
    fn hint_box(&self, prim: &Prim) -> Option<rs::Mesh> {
        let around = |e: Vec<[f32; 3]>| {
            e.chunks_exact(2)
                .filter(|p| (0..3).all(|k| p[0][k] <= p[1][k]))
                .map(|p| (p[0], p[1]))
                .reduce(|(a, b), (c, d)| {
                    (
                        std::array::from_fn(|k| a[k].min(c[k])),
                        std::array::from_fn(|k| b[k].max(d[k])),
                    )
                })
        };
        let (lo, hi) = ["extentsHint", "extent"]
            .iter()
            .find_map(|n| self.value(prim, n).and_then(vec3_array).and_then(around))?;
        Some(box_mesh(lo, hi))
    }
}

/// A box, a mesh of six quads.
fn box_mesh(lo: [f32; 3], hi: [f32; 3]) -> rs::Mesh {
    {
        let corner = |c: u32| {
            [
                if c & 1 != 0 { hi[0] } else { lo[0] },
                if c & 2 != 0 { hi[1] } else { lo[1] },
                if c & 4 != 0 { hi[2] } else { lo[2] },
            ]
        };
        const FACES: [u32; 24] = [0, 2, 3, 1, 4, 5, 7, 6, 0, 1, 5, 4, 2, 6, 7, 3, 0, 4, 6, 2, 1, 3, 7, 5];
        rs::Mesh {
            points: Sampled::constant((0..8).map(corner).collect()),
            face_vertex_counts: vec![4; 6],
            face_vertex_indices: FACES.to_vec(),
            ..Default::default()
        }
    }
}

impl<'s> Translator<'s> {
    fn mesh(&self, prim: &Prim) -> Option<rs::Mesh> {
        // Points the boxes pass read, when they do not change over time (one
        // value, read as `sampled` reads it); else read now.
        let known = self.prior.borrow_mut().points.remove(&prim.path().to_string());
        let points = match known {
            Some(p) if self.sample_times(&prim.attribute("points")).len() <= 1 => {
                self.profile.borrow_mut().reused.1 += 1;
                Sampled::from_samples(vec![(self.time.unwrap_or(0.0), p)])
            }
            _ => self.sampled(prim, "points", vec3_array)?,
        };
        let counts = self
            .value(prim, "faceVertexCounts")
            .and_then(int_array)
            .map(to_u32s)
            .unwrap_or_default();
        let indices = self
            .value(prim, "faceVertexIndices")
            .and_then(int_array)
            .map(to_u32s)
            .unwrap_or_default();
        let normals = if prim.attribute("primvars:normals").is_defined().unwrap_or(false) {
            self.primvar(prim, "primvars:normals", "normals")
        } else {
            self.primvar(prim, "normals", "normals")
        };
        let scheme = self.token_of(prim, "subdivisionScheme");
        let level = [
            "primvars:rray:subdivLevel",
            "rray:subdivLevel",
            "primvars:arnold:subdiv_iterations",
        ]
        .iter()
        .find_map(|n| self.value(prim, n).and_then(scalar))
        .map(|v| v.max(0.0).round() as u32);
        let ints = |n: &str| self.value(prim, n).and_then(int_array).map(to_u32s).unwrap_or_default();
        let floats = |n: &str| {
            self.value(prim, n)
                .and_then(crate::values::float_array)
                .unwrap_or_default()
        };
        let subdivision = rs::Subdivision {
            scheme,
            level,
            interpolate_boundary: self.token_of(prim, "interpolateBoundary"),
            crease_indices: ints("creaseIndices"),
            crease_lengths: ints("creaseLengths"),
            crease_sharpnesses: floats("creaseSharpnesses"),
            corner_indices: ints("cornerIndices"),
            corner_sharpnesses: floats("cornerSharpnesses"),
        };
        let mut subsets = Vec::new();
        for c in prim.children().unwrap_or_default() {
            if type_of(&c) != "GeomSubset" {
                continue;
            }
            // Face subsets only (as the importer: any family)
            if self.token_of(&c, "elementType").is_some_and(|e| e != "face") {
                continue;
            }
            subsets.push(rs::GeomSubset {
                name: c.path().to_string(),
                faces: self
                    .value(&c, "indices")
                    .and_then(int_array)
                    .map(to_u32s)
                    .unwrap_or_default(),
                material_binding: binding(&c).and_then(|b| self.target_path(&b)),
            });
        }
        Some(rs::Mesh {
            points,
            face_vertex_counts: counts,
            face_vertex_indices: indices,
            hole_indices: ints("holeIndices"),
            left_handed: self.token_of(prim, "orientation").as_deref() == Some("leftHanded"),
            subdivision,
            normals,
            primvars: self.primvars(prim, &["normals"]),
            subsets,
        })
    }

    fn curves(&self, prim: &Prim) -> Option<rs::Curves> {
        let t = std::time::Instant::now();
        let points = self.sampled(prim, "points", vec3_array)?;
        self.profile.borrow_mut().curve_points += t.elapsed();
        let t = std::time::Instant::now();
        let (widths, normals) = (
            self.primvar(prim, "widths", "widths"),
            self.primvar(prim, "normals", "normals"),
        );
        self.profile.borrow_mut().curve_widths_normals += t.elapsed();
        let primvars = self.curve_primvars(prim, &["normals", "widths"]);
        Some(rs::Curves {
            curve_type: self.token_of(prim, "type").unwrap_or_else(|| "cubic".into()),
            basis: self.token_of(prim, "basis").unwrap_or_else(|| "bezier".into()),
            wrap: self.token_of(prim, "wrap").unwrap_or_else(|| "nonperiodic".into()),
            curve_vertex_counts: self
                .value(prim, "curveVertexCounts")
                .and_then(int_array)
                .map(to_u32s)
                .unwrap_or_default(),
            points,
            widths,
            normals,
            primvars,
        })
    }

    fn points(&self, prim: &Prim) -> Option<rs::Points> {
        let points = self.sampled(prim, "points", vec3_array)?;
        Some(rs::Points {
            points,
            widths: self.primvar(prim, "widths", "widths"),
            primvars: self.curve_primvars(prim, &["widths"]),
        })
    }

    /// Primvars of curves / points (see `SceneOptions::curve_primvars`): all of
    /// them, or the standard ones plus those with the prefix; the others are
    /// listed in the profile, not decoded. Namespaced names (`user:mask`) are
    /// kept whole; `…:indices` attributes belong to their primvar.
    fn curve_primvars(&self, prim: &Prim, skip: &[&str]) -> Vec<rs::Primvar> {
        let t = std::time::Instant::now();
        let standard =
            |n: &str| crate::curves::CURVE_ST_NAMES.contains(&n) || n == "displayColor" || n == "displayOpacity";
        let mut out = Vec::new();
        for prop in prim.property_names().unwrap_or_default() {
            let full = prop.as_str();
            let Some(name) = full.strip_prefix("primvars:") else {
                continue;
            };
            if name.ends_with(":indices") || skip.contains(&name) {
                continue;
            }
            let wanted = match &self.curve_primvars {
                None => true,
                Some(prefix) => standard(name) || (!prefix.is_empty() && name.starts_with(prefix.as_str())),
            };
            if wanted {
                if let Some(pv) = self.primvar(prim, full, name) {
                    out.push(pv);
                }
            } else {
                *self.profile.borrow_mut().skipped.entry(name.to_string()).or_default() += 1;
            }
        }
        let mut p = self.profile.borrow_mut();
        p.curve_primvars += t.elapsed();
        p.curve_primvars_read += out.len();
        out
    }

    fn gprim(&self, prim: &Prim, ty: &str) -> rs::Gprim {
        let axis = match self.token_of(prim, "axis").as_deref() {
            Some("X") => rs::Axis::X,
            Some("Y") => rs::Axis::Y,
            _ => rs::Axis::Z,
        };
        match ty {
            "Sphere" => rs::Gprim::Sphere {
                radius: self.scalar_of(prim, &["radius"], 1.0),
            },
            "Cube" => rs::Gprim::Cube {
                size: self.scalar_of(prim, &["size"], 2.0),
            },
            "Cylinder" | "Cylinder_1" => rs::Gprim::Cylinder {
                radius: self.scalar_of(prim, &["radius"], 1.0),
                height: self.scalar_of(prim, &["height"], 2.0),
                axis,
            },
            "Cone" => rs::Gprim::Cone {
                radius: self.scalar_of(prim, &["radius"], 1.0),
                height: self.scalar_of(prim, &["height"], 2.0),
                axis,
            },
            "Capsule" | "Capsule_1" => rs::Gprim::Capsule {
                radius: self.scalar_of(prim, &["radius"], 0.5),
                height: self.scalar_of(prim, &["height"], 1.0),
                axis,
            },
            _ => rs::Gprim::Plane {
                width: self.scalar_of(prim, &["width"], 2.0),
                length: self.scalar_of(prim, &["length"], 2.0),
                axis,
            },
        }
    }

    fn instancer(&self, prim: &Prim) -> rs::Instancer {
        let prototypes = prim
            .relationship("prototypes")
            .targets()
            .unwrap_or_default()
            .iter()
            .filter_map(|t| self.target_path(&t.to_string()))
            .collect();
        let orientations = ["orientations", "orientationsf"]
            .iter()
            // Authored components, reordered (real, i, j, k) → (i, j, k, real): lossless
            // (narrowing to f32 is exact: the authored values are f32)
            .find_map(|n| {
                self.sampled(prim, n, |v| {
                    quat_components(v).map(|qs| {
                        qs.into_iter()
                            .map(|q| [q[1] as f32, q[2] as f32, q[3] as f32, q[0] as f32])
                            .collect::<Vec<_>>()
                    })
                })
            });
        let ids = |n: &str| self.value(prim, n).and_then(int_array);
        rs::Instancer {
            prototypes,
            proto_indices: self
                .value(prim, "protoIndices")
                .and_then(int_array)
                .map(to_u32s)
                .unwrap_or_default(),
            positions: self.sampled(prim, "positions", vec3_array).unwrap_or_default(),
            orientations,
            scales: self.sampled(prim, "scales", vec3_array),
            invisible_ids: ids("invisibleIds").unwrap_or_default(),
            ids: ids("ids"),
        }
    }

    // ----- materials -------------------------------------------------------------

    /// Follow a connection to the shader output (or value) it comes from,
    /// through NodeGraph outputs and material / node-graph interface inputs.
    fn resolve(&self, attr: &Attribute, depth: usize) -> Source {
        let Some(c) = attr.connections().unwrap_or_default().first().map(|p| p.to_string()) else {
            return Source::None;
        };
        let Some((prim_path, prop)) = c.split_once('.') else {
            return Source::None;
        };
        let Ok(src) = self.stage.prim(prim_path) else {
            return Source::None;
        };
        // Anything that isn't a NodeGraph or Material is a shader node (as the importer
        // does: some assets type their shaders differently, or not at all)
        let ty = type_of(&src);
        if ty != "NodeGraph" && ty != "Material" && prop.starts_with("outputs:") {
            return Source::Node(prim_path.to_string(), prop.trim_start_matches("outputs:").to_string());
        }
        if depth > 8 {
            return Source::None;
        }
        // NodeGraph output or interface input: follow it, else use its value
        let next = src.attribute(prop);
        match self.resolve(&next, depth + 1) {
            Source::None => self.value(&src, prop).map_or(Source::None, Source::Value),
            found => found,
        }
    }

    fn capture_node(&self, node_path: &str, m: &mut rs::Material, seen: &mut HashSet<String>) {
        if !seen.insert(node_path.to_string()) {
            return;
        }
        let (Ok(node), Ok(path)) = (self.stage.prim(node_path), Path::new(node_path)) else {
            return;
        };
        let mut inputs = Vec::new();
        let mut upstream = Vec::new();
        for prop in node.property_names().unwrap_or_default() {
            let full = prop.as_str();
            let Some(name) = full.strip_prefix("inputs:") else {
                continue;
            };
            let attr = node.attribute(full);
            let value = match self.resolve(&attr, 0) {
                Source::Node(src, output) => {
                    upstream.push(src.clone());
                    match Path::new(&src) {
                        Ok(p) => Some(rs::ShaderValue::Connection { node: p, output }),
                        Err(_) => None,
                    }
                }
                Source::Value(v) => shader_value(v),
                Source::None => self.value(&node, full).and_then(shader_value),
            };
            if let Some(value) = value {
                // Its colour space (`colorSpace` metadata): a texture's file, a
                // colour.
                let color_space = attr
                    .metadata::<Value>("colorSpace")
                    .ok()
                    .flatten()
                    .and_then(|v| tok(&v));
                inputs.push(rs::ShaderInput {
                    name: name.to_string(),
                    value,
                    color_space,
                });
            }
        }
        m.nodes.push(rs::ShaderNode {
            path,
            id: self.token_of(&node, "info:id").unwrap_or_default(),
            type_name: type_of(&node),
            inputs,
        });
        for u in upstream {
            self.capture_node(&u, m, seen);
        }
    }

    fn material(&self, prim: &Prim) -> rs::Material {
        let mut m = rs::Material::default();
        let mut seen = HashSet::new();
        // Terminals in the importer's order: the universal one, then any render-context
        // `outputs:<context>:<terminal>` (e.g. `outputs:mtlx:surface`, `outputs:ri:surface`)
        // in property order
        let props: Vec<String> = prim
            .property_names()
            .unwrap_or_default()
            .iter()
            .map(|t| t.as_str().to_string())
            .collect();
        for (slot, terminal) in ["surface", "displacement", "volume"].into_iter().enumerate() {
            let base = format!("outputs:{terminal}");
            let suffix = format!(":{terminal}");
            let names: Vec<String> = std::iter::once(base.clone())
                .chain(
                    props
                        .iter()
                        .filter(|p| p.starts_with("outputs:") && p.ends_with(&suffix) && **p != base)
                        .cloned(),
                )
                .collect();
            for n in &names {
                if let Source::Node(node, output) = self.resolve(&prim.attribute(n.as_str()), 0) {
                    if let Ok(p) = Path::new(&node) {
                        let t = Some((p, output));
                        match slot {
                            0 => m.surface = t,
                            1 => m.displacement = t,
                            _ => m.volume = t,
                        }
                        self.capture_node(&node, &mut m, &mut seen);
                    }
                    break;
                }
            }
        }
        m.mtlx_document = self.mtlx_refs.get(&prim.path().to_string()).cloned();
        m
    }

    /// Why a material's surface wasn't found: its outputs, their raw connection
    /// targets, and what each target is.
    fn material_diagnostic(&self, prim: &Prim) -> String {
        let mut parts = Vec::new();
        for prop in prim.property_names().unwrap_or_default() {
            let name = prop.as_str();
            if !name.starts_with("outputs:") {
                continue;
            }
            let conns = prim.attribute(name).connections();
            let desc = match conns {
                Err(e) => format!("error {e}"),
                Ok(c) if c.is_empty() => "no connection".to_string(),
                Ok(c) => c
                    .iter()
                    .map(|t| {
                        let s = t.to_string();
                        let target = s.split_once('.').map_or(s.as_str(), |(p, _)| p);
                        let what = match self.stage.prim(target) {
                            Ok(p) => format!("type `{}`, scene path ok: {}", type_of(&p), Path::new(target).is_ok()),
                            Err(e) => format!("not found ({e})"),
                        };
                        format!("`{s}` → {what}")
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
            };
            parts.push(format!("{name}: {desc}"));
        }
        if parts.is_empty() {
            parts.push("no outputs".to_string());
        }
        format!("material {} · {}", prim.path(), parts.join(" · "))
    }

    // ----- lights, cameras, settings ----------------------------------------------

    fn light(&self, prim: &Prim, ty: &str) -> rs::Light {
        let p = |n: &str| [format!("inputs:{n}"), n.to_string()];
        let f = |n: &str, d: f64| {
            let [a, b] = p(n);
            self.scalar_of(prim, &[a.as_str(), b.as_str()], d) as f32
        };
        let asset = |n: &str| {
            let [a, b] = p(n);
            [a, b]
                .iter()
                .find_map(|k| self.value(prim, k).and_then(shader_value))
                .and_then(|v| match v {
                    rs::ShaderValue::Asset(s) | rs::ShaderValue::String(s) => Some(s),
                    _ => None,
                })
        };
        let kind = match ty {
            "DistantLight" => rs::LightKind::Distant {
                angle: f("angle", 0.53),
            },
            "SphereLight" => rs::LightKind::Sphere {
                radius: f("radius", 0.5),
                treat_as_point: f("treatAsPoint", 0.0) != 0.0,
            },
            "RectLight" => rs::LightKind::Rect {
                width: f("width", 1.0),
                height: f("height", 1.0),
                texture: asset("texture:file"),
            },
            "DiskLight" => rs::LightKind::Disk {
                radius: f("radius", 0.5),
            },
            "CylinderLight" => rs::LightKind::Cylinder {
                radius: f("radius", 0.5),
                length: f("length", 1.0),
                treat_as_line: f("treatAsLine", 0.0) != 0.0,
            },
            _ => rs::LightKind::Dome {
                texture: asset("texture:file"),
                format: self.token_of(prim, "inputs:texture:format"),
                pole_axis: self.token_of(prim, "poleAxis"),
            },
        };
        let color = ["inputs:color", "color"]
            .iter()
            .find_map(|n| self.sampled(prim, n, crate::values::vec3))
            .unwrap_or_else(|| Sampled::constant([1.0; 3]));
        let opt = |n: &str| {
            let [a, b] = p(n);
            [a, b]
                .iter()
                .find_map(|k| self.value(prim, k).and_then(scalar))
                .map(|v| v as f32)
        };
        rs::Light {
            kind,
            // UsdLux's fallback: 50000 for a distant light (the sun), 1 for the others.
            intensity: self.sampled_f32(
                prim,
                &["inputs:intensity", "intensity"],
                if ty.starts_with("DistantLight") { 50000.0 } else { 1.0 },
            ),
            exposure: self.sampled_f32(prim, &["inputs:exposure", "exposure"], 0.0),
            color,
            normalize: f("normalize", 0.0) != 0.0,
            enable_color_temperature: f("enableColorTemperature", 0.0) != 0.0,
            color_temperature: f("colorTemperature", 6500.0),
            cone_angle: opt("shaping:cone:angle"),
            cone_softness: opt("shaping:cone:softness"),
            focus: opt("shaping:focus"),
            camera_visible: [
                "karma:light:renderlightgeo",
                "inputs:camera:visible",
                "primvars:visibleInCamera",
            ]
            .iter()
            .find_map(|n| self.value(prim, n).and_then(scalar))
            .is_some_and(|v| v != 0.0),
        }
    }

    fn camera(&self, prim: &Prim) -> rs::Camera {
        // Apertures stay f64: the fallbacks aren't exact in f32 (authored floats widen exactly)
        let f = |n: &str, d: f64| self.scalar_of(prim, &[n], d);
        let clip = self
            .value(prim, "clippingRange")
            .and_then(numeric_values)
            .and_then(|(_, v)| v.first().map(|x| [x[0], x[1]]));
        let d = rs::Camera::default();
        rs::Camera {
            projection_orthographic: self.token_of(prim, "projection").as_deref() == Some("orthographic"),
            focal_length: self.sampled_f32(prim, &["focalLength"], 50.0),
            horizontal_aperture: f("horizontalAperture", d.horizontal_aperture),
            vertical_aperture: f("verticalAperture", d.vertical_aperture),
            horizontal_aperture_offset: f("horizontalApertureOffset", 0.0),
            vertical_aperture_offset: f("verticalApertureOffset", 0.0),
            clipping_range: clip.unwrap_or(d.clipping_range),
            f_stop: self.sampled_f32(prim, &["fStop"], 0.0),
            focus_distance: self.sampled_f32(prim, &["focusDistance"], 0.0),
            shutter_open: self.scalar_of(prim, &["shutter:open"], 0.0),
            shutter_close: self.scalar_of(prim, &["shutter:close"], 0.0),
        }
    }

    fn render_settings(&self, prim: &Prim) -> rs::RenderSettings {
        let camera = prim
            .relationship("camera")
            .targets()
            .ok()
            .and_then(|t| t.first().and_then(|p| Path::new(&p.to_string()).ok()));
        let resolution = self
            .value(prim, "resolution")
            .and_then(|v| match v {
                Value::Vec2f(p) => Some([p.x as u32, p.y as u32]),
                other => match other.coerce_to_kind(ValueKind::Vec2f) {
                    Ok(Value::Vec2f(p)) => Some([p.x as u32, p.y as u32]),
                    _ => None,
                },
            })
            .filter(|r| r[0] > 0 && r[1] > 0);
        let mut attributes = Vec::new();
        for prop in prim.property_names().unwrap_or_default() {
            let name = prop.as_str();
            if name.starts_with("rray:") {
                if let Some(v) = self.value(prim, name).and_then(shader_value) {
                    attributes.push((name.to_string(), v));
                }
            }
        }
        rs::RenderSettings {
            camera,
            resolution,
            pixel_aspect_ratio: self.value(prim, "pixelAspectRatio").and_then(scalar).map(|v| v as f32),
            attributes,
        }
    }
}

/// A prim's variant sets as composed: each set's variants and the one
/// selected. Only names are read; the variants not selected are not composed.
fn variant_sets(prim: &Prim) -> Vec<rs::VariantSet> {
    let sets = prim.variant_sets();
    sets.names()
        .unwrap_or_default()
        .into_iter()
        .map(|name| {
            let set = sets.get(name.clone());
            rs::VariantSet {
                variants: set.names().unwrap_or_default(),
                selection: set.selection().ok().flatten().unwrap_or_default(),
                name,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mask_takes_its_paths_what_is_below_and_above_them() {
        let mask = vec!["/set/hero".to_string()];
        assert!(in_mask(&mask, "/set"));
        assert!(in_mask(&mask, "/set/hero"));
        assert!(in_mask(&mask, "/set/hero/geo"));
        assert!(!in_mask(&mask, "/set/heroine"));
        assert!(!in_mask(&mask, "/set/crowd"));
        assert!(in_mask(&[], "/anything"));
    }

    /// The full pass of `translate_phased` takes from the boxes pass what it
    /// read, and gives what a single full translation gives: the same
    /// transforms, visibility, purposes and points, animated or not, with an
    /// extent authored or not.
    #[test]
    fn the_full_pass_reusing_the_boxes_pass_is_a_full_translation() {
        let dir = std::env::temp_dir().join("xms_usd_phased_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("phased.usda");
        let quad = "int[] faceVertexCounts = [4]\n        int[] faceVertexIndices = [0, 1, 2, 3]";
        std::fs::write(
            &path,
            format!(
                r#"#usda 1.0
(
    startTimeCode = 1
    endTimeCode = 10
)
def Xform "mover" {{
    double3 xformOp:translate.timeSamples = {{ 1: (0, 0, 0), 10: (0, 9, 0) }}
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Mesh "no_extent" {{
        {quad}
        point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
        uniform token purpose = "proxy"
    }}
}}
def Mesh "wave" {{
    {quad}
    point3f[] points.timeSamples = {{
        1: [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
        10: [(0, 0, 9), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
    }}
    token visibility.timeSamples = {{ 1: "inherited", 5: "invisible" }}
}}
def Mesh "with_extent" {{
    {quad}
    point3f[] points = [(0, 0, 0), (2, 0, 0), (2, 2, 0), (0, 2, 0)]
    float3[] extent = [(0, 0, 0), (2, 2, 0)]
}}
"#
            ),
        )
        .unwrap();
        let opts = SceneOptions {
            all_samples: true,
            ..Default::default()
        };
        let mut boxes_seen = false;
        let phased = translate_phased(&path, opts.clone(), |_| boxes_seen = true).unwrap();
        let single = translate(&path, opts).unwrap();
        assert!(boxes_seen);
        assert!(
            phased.warnings.iter().any(|w| w.contains("from the boxes pass")),
            "{:?}",
            phased.warnings
        );
        let mut n = 0;
        for a in single.scene.prims() {
            let b = phased
                .scene
                .get(&a.path)
                .unwrap_or_else(|| panic!("{} missing", a.path.as_str()));
            assert_eq!(a.local_xform, b.local_xform, "{}", a.path.as_str());
            assert_eq!(a.reset_xform_stack, b.reset_xform_stack);
            assert_eq!(a.visible, b.visible, "{}", a.path.as_str());
            assert_eq!(a.purpose, b.purpose, "{}", a.path.as_str());
            if let (PrimKind::Mesh(x), PrimKind::Mesh(y)) = (&a.kind, &b.kind) {
                assert_eq!(x.points, y.points, "{}", a.path.as_str());
                n += 1;
            }
        }
        assert_eq!(n, 3);
    }

    /// A shader's array inputs are read whole: numbers (a colour three of
    /// them), ints, tokens.
    #[test]
    fn a_shader_s_arrays_are_read_whole() {
        let dir = std::env::temp_dir().join("xms_usd_shader_arrays");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ramp.usda");
        std::fs::write(
            &path,
            r#"#usda 1.0
def Material "m"
{
    token outputs:surface.connect = </m/ramp.outputs:out>
    def Shader "ramp"
    {
        uniform token info:id = "arnold:ramp_rgb"
        float[] inputs:position = [0, 0.5, 1]
        color3f[] inputs:color = [(1, 0, 0), (0, 1, 0), (0, 0, 1)]
        int[] inputs:interpolation = [1, 1, 3]
        token[] inputs:names = ["a", "b"]
        float inputs:input = 0.25
        token outputs:out
    }
}
"#,
        )
        .unwrap();
        let scene = translate(&path, SceneOptions::default()).unwrap().scene;
        let m = scene.get(&Path::new("/m").unwrap()).unwrap();
        let PrimKind::Material(m) = &m.kind else {
            panic!("not a material")
        };
        let ramp = m.nodes.iter().find(|n| n.path.as_str() == "/m/ramp").unwrap();
        let input = |name: &str| ramp.inputs.iter().find(|i| i.name == name).map(|i| i.value.clone());
        assert_eq!(
            input("position"),
            Some(rs::ShaderValue::Floats {
                width: 1,
                values: vec![0.0, 0.5, 1.0]
            })
        );
        assert_eq!(
            input("color"),
            Some(rs::ShaderValue::Floats {
                width: 3,
                values: vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
            })
        );
        assert_eq!(input("interpolation"), Some(rs::ShaderValue::Ints(vec![1, 1, 3])));
        assert_eq!(
            input("names"),
            Some(rs::ShaderValue::Strings(vec!["a".into(), "b".into()]))
        );
        assert_eq!(input("input"), Some(rs::ShaderValue::Float(0.25)));
    }

    /// A prim's variant sets are listed with their variants and selection;
    /// a session layer choosing another variant composes that one.
    #[test]
    fn variant_sets_are_listed_and_a_session_layer_chooses() {
        let dir = std::env::temp_dir().join("xms_usd_variant_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("car.usda");
        std::fs::write(
            &path,
            r#"#usda 1.0
def Xform "car" (
    prepend variantSets = "paint"
    variants = { string paint = "red" }
)
{
    variantSet "paint" = {
        "red" { def Xform "red_body" {} }
        "blue" { def Xform "blue_body" {} }
    }
}
"#,
        )
        .unwrap();
        let session = dir.join("session.usda");
        std::fs::write(
            &session,
            "#usda 1.0\nover \"car\" (\n    variants = { string \"paint\" = \"blue\" }\n)\n{\n}\n",
        )
        .unwrap();
        let car = Path::new("/car").unwrap();
        let read = |session: Option<String>| {
            translate(
                &path,
                SceneOptions {
                    session_layer: session,
                    ..Default::default()
                },
            )
            .unwrap()
            .scene
        };
        let plain = read(None);
        let sets = &plain.get(&car).unwrap().variants;
        assert_eq!(sets.len(), 1);
        assert_eq!((sets[0].name.as_str(), sets[0].selection.as_str()), ("paint", "red"));
        assert_eq!(sets[0].variants, vec!["blue".to_string(), "red".to_string()]);
        assert!(plain.get(&Path::new("/car/red_body").unwrap()).is_some());
        let blue = read(Some(session.to_string_lossy().into_owned()));
        assert_eq!(blue.get(&car).unwrap().variants[0].selection, "blue");
        assert!(blue.get(&Path::new("/car/blue_body").unwrap()).is_some());
        assert!(blue.get(&Path::new("/car/red_body").unwrap()).is_none());
    }

    /// Skipping render meshes: a mesh of `render` purpose, its own or one
    /// above it, is its box, its points not read; a mesh of no purpose, of
    /// proxy purpose, or under render but set to proxy itself, is read. A
    /// prototype first met from a render instance is read in full when an
    /// instance of no purpose meets it too.
    #[test]
    fn render_meshes_are_kept_as_boxes_when_skipped() {
        let dir = std::env::temp_dir().join("xms_usd_render_skipped");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("purposes.usda");
        let quad = "int[] faceVertexCounts = [4]\n    int[] faceVertexIndices = [0, 1, 2, 3]\n    point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]";
        std::fs::write(
            &path,
            format!(
                r#"#usda 1.0
def Xform "asset" {{
    def Xform "render" {{
        uniform token purpose = "render"
        def Mesh "hi" {{ {quad} }}
        def Mesh "own_proxy" {{
            {quad}
            uniform token purpose = "proxy"
        }}
    }}
    def Mesh "lo" {{
        {quad}
        uniform token purpose = "proxy"
    }}
}}
def Mesh "plain" {{ {quad} }}
class "Rock" {{
    def Mesh "geo" {{ {quad} }}
}}
def Xform "heavy" (
    instanceable = true
    inherits = </Rock>
) {{
    uniform token purpose = "render"
}}
def Xform "light" (
    instanceable = true
    inherits = </Rock>
) {{
}}
"#
            ),
        )
        .unwrap();
        let read = |skip: bool| {
            let mut boxes = None;
            let full = translate_phased(
                &path,
                SceneOptions {
                    skip_render_meshes: skip,
                    ..Default::default()
                },
                |b| boxes = Some(b),
            )
            .unwrap();
            (full, boxes.unwrap())
        };
        let points = |sc: &rs::Scene, p: &str| match &sc.get(&Path::new(p).unwrap()).unwrap().kind {
            PrimKind::Mesh(m) => m.points.first().map_or(0, Vec::len),
            other => panic!("{p}: {other:?}"),
        };
        let (all, _) = read(false);
        let (skipped, boxes) = read(true);
        // A box is its eight corners; a quad its four points.
        assert_eq!(points(&all.scene, "/asset/render/hi"), 4);
        assert_eq!(points(&skipped.scene, "/asset/render/hi"), 8, "render: its box");
        assert_eq!(points(&boxes.scene, "/asset/render/hi"), 8);
        for p in ["/asset/render/own_proxy", "/asset/lo", "/plain"] {
            assert_eq!(points(&skipped.scene, p), 4, "{p}: read");
        }
        assert_eq!(
            skipped
                .scene
                .get(&Path::new("/asset/render/hi").unwrap())
                .unwrap()
                .purpose,
            rs::Purpose::Default,
            "its own purpose, as authored: none"
        );
        assert!(
            skipped
                .warnings
                .iter()
                .any(|w| w.starts_with("1 render-purpose meshes")),
            "{:?}",
            skipped.warnings
        );
        assert!(!all.warnings.iter().any(|w| w.contains("render-purpose meshes")));
        // The rock's prototype: read, as "light" has no purpose.
        let protos: Vec<String> = skipped
            .scene
            .prims()
            .filter(|p| p.path.as_str().starts_with("/__Prototype") && matches!(p.kind, PrimKind::Mesh(_)))
            .map(|p| p.path.as_str().to_string())
            .collect();
        assert_eq!(protos.len(), 1, "{protos:?}");
        assert_eq!(points(&skipped.scene, &protos[0]), 4);
    }

    /// Payloads: all loaded by default; left unloaded (`load_none`), each is
    /// its prim alone, the box of its `extentsHint` when it has one; a rule
    /// loads one back, or unloads one of those loaded.
    #[test]
    fn payloads_load_as_asked() {
        let dir = std::env::temp_dir().join("xms_usd_payloads");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("rock.usda"),
            "#usda 1.0\ndef Xform \"Rock\" {\n    def Mesh \"geo\" {\n        int[] faceVertexCounts = [3]\n        int[] faceVertexIndices = [0, 1, 2]\n        point3f[] points = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]\n    }\n}\n",
        )
        .unwrap();
        let path = dir.join("set.usda");
        std::fs::write(
            &path,
            r#"#usda 1.0
def Xform "set" {
    def Xform "rock" (
        payload = @./rock.usda@</Rock>
    ) {
        float3[] extentsHint = [(-1, -2, -3), (1, 2, 3)]
    }
    def Xform "tree" (
        payload = @./rock.usda@</Rock>
    ) {
    }
}
"#,
        )
        .unwrap();
        let read = |load_none: bool, load_rules: Vec<(String, bool)>| {
            translate(
                &path,
                SceneOptions {
                    load_none,
                    load_rules,
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let has = |t: &Translated, p: &str| t.scene.get(&Path::new(p).unwrap()).is_some();
        let prim = |t: &Translated, p: &str| t.scene.get(&Path::new(p).unwrap()).unwrap().clone();
        let all = read(false, vec![]);
        assert!(has(&all, "/set/rock/geo") && has(&all, "/set/tree/geo"));
        assert!(!prim(&all, "/set/rock").unloaded);
        assert!(!all.warnings.iter().any(|w| w.contains("payloads not loaded")));

        let none = read(true, vec![]);
        assert!(
            !has(&none, "/set/rock/geo") && !has(&none, "/set/tree/geo"),
            "nothing below them"
        );
        let rock = prim(&none, "/set/rock");
        assert!(rock.unloaded && rock.type_name == "Xform");
        match &rock.kind {
            PrimKind::Mesh(m) => {
                let pts = m.points.first().unwrap();
                assert_eq!(pts.len(), 8);
                assert!(pts.contains(&[-1.0, -2.0, -3.0]) && pts.contains(&[1.0, 2.0, 3.0]));
            }
            other => panic!("{other:?}"),
        }
        let tree = prim(&none, "/set/tree");
        assert!(tree.unloaded && matches!(tree.kind, PrimKind::Group), "no hint: no box");
        assert!(!prim(&none, "/set").unloaded);
        assert!(
            none.warnings
                .iter()
                .any(|w| w.starts_with("2 payloads not loaded: 1 drawn")),
            "{:?}",
            none.warnings
        );

        let one = read(true, vec![("/set/rock".into(), true)]);
        assert!(
            has(&one, "/set/rock/geo") && !has(&one, "/set/tree/geo"),
            "the rock loaded back"
        );
        let but = read(false, vec![("/set/tree".into(), false)]);
        assert!(
            has(&but, "/set/rock/geo") && !has(&but, "/set/tree/geo"),
            "the tree unloaded"
        );
        assert!(prim(&but, "/set/tree").unloaded);

        // Read in two passes, the same.
        let phased = translate_phased(
            &path,
            SceneOptions {
                load_none: true,
                ..Default::default()
            },
            |_| {},
        )
        .unwrap();
        assert!(prim(&phased, "/set/rock").unloaded && !has(&phased, "/set/rock/geo"));
    }
}
