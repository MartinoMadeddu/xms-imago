//! USD stage reader.
//!
//! Stages are read composed, through `xms-usd` (see `usd_stage`): sublayers,
//! references, payloads, inherits, specializes and variants are resolved, and
//! instancing is kept. The result is a `UsdScene`: meshes, curves and points as
//! geometry in their own space with every primvar, each placed by its world
//! transform (Y-up metres) and with its material binding, plus cameras,
//! materials with their textures, skeletons, lights, time range and the stage
//! hierarchy for the scene explorer.
//!
//! When the composed read fails, or finds no meshes, the root layer alone is
//! read as before (`load_root_layer`): every `xformOpOrder` op, up axis and
//! unit, no composition.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use glam::{Mat4, Quat, Vec3};
use xms_usd::openusd::{sdf, sdf::AbstractData, vt::Value};

use crate::types::MeshData;

#[derive(Clone, Debug)]
pub struct UsdMesh {
    pub path: String,
    pub mesh: Arc<MeshData>,
    /// Path of the bound material, when there is one.
    pub material: Option<String>,
    /// The geometry in its own space, with every primvar: what `mesh` is a view
    /// of. `None` from the root-layer reader.
    pub geo: Option<Arc<crate::core::geo::Geo>>,
    /// In place, or copies of a mesh shared between instances.
    pub place: crate::types::Placement,
    /// Its USD purpose (render, proxy, guide, or none).
    pub purpose: crate::types::Purpose,
}

/// A point instancer, as a points primitive: one point per instance, with the
/// instancer's arrays as Point attributes (`points` from `positions`, `orient`,
/// `scale`, `protoIndex`, `id`), in its own space, placed where the instancer
/// is. Its prototypes are primitives of their own, drawn at its points; it is
/// not drawn itself.
#[derive(Clone, Debug)]
pub struct UsdInstancer {
    pub path: String,
    pub geo: Arc<crate::core::geo::Geo>,
    pub mesh: Arc<MeshData>,
    pub place: crate::types::Placement,
    pub purpose: crate::types::Purpose,
    /// Its prototypes' paths as listed, by `protoIndex`.
    pub prototypes: Arc<Vec<String>>,
    /// The meshes drawn at its points (in `UsdScene::meshes`): each one's path,
    /// the `protoIndex` of its prototype, and its transform inside it.
    pub members: Vec<(String, u32, glam::Mat4)>,
    /// Instances not drawn (`invisibleIds`).
    pub hidden: Arc<Vec<i64>>,
    /// Inside a prototype of another point instancer (nested): that instancer's
    /// path, the `protoIndex` of the prototype, and this one's transform inside
    /// it. Its `place` is then one copy per point of that instancer using the
    /// prototype.
    pub by: Option<(String, u32, glam::Mat4)>,
}

#[derive(Clone, Debug, Default)]
pub struct UsdCamera {
    pub path: String,
    pub camera: crate::core::camera::Camera,
    /// Its world placement (root correction included).
    pub place: crate::types::Placement,
    pub purpose: crate::types::Purpose,
}

impl UsdCamera {
    /// Where it is, in the Viewer's space.
    pub fn position(&self) -> [f32; 3] {
        self.place
            .matrices()
            .first()
            .map(|m| m.w_axis.truncate().to_array())
            .unwrap_or([0.0; 3])
    }
}

/// A UsdLux light of the stage.
#[derive(Clone, Debug, Default)]
pub struct UsdLight {
    pub path: String,
    pub light: crate::core::light::Light,
    /// Its world placement (root correction included).
    pub place: crate::types::Placement,
    pub purpose: crate::types::Purpose,
}

#[derive(Clone, Debug, Default)]
pub struct UsdMaterial {
    pub path: String,
    pub diffuse: Option<[f32; 3]>,
    pub roughness: Option<f32>,
    pub metallic: Option<f32>,
    pub opacity: Option<f32>,
    /// Texture files, with the surface input each one feeds.
    pub textures: Vec<(String, String)>,
    /// Its network as a MaterialX graph, when every shader it reads is a
    /// MaterialX or UsdPreviewSurface one: what a MaterialX operator made from
    /// it starts with (see `materialx::from_usd`).
    pub graph: Option<std::sync::Arc<xms_matx::Graph>>,
    /// Why it has no graph, or what of it was left out.
    pub graph_notes: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UsdSkeleton {
    pub path: String,
    pub joints: Vec<String>,
}

/// One prim of the composed stage, as the scene explorer lists it.
#[derive(Clone, Debug, Default)]
pub struct StageNode {
    /// Path as the user sees it: under an instance, the instance's own path.
    pub path: String,
    pub name: String,
    pub type_name: String,
    /// 1 for a root prim.
    pub depth: usize,
    /// Invisible: listed, not drawn.
    pub hidden: bool,
    /// Its own transform, relative to its parent (as authored, f64).
    pub local: glam::DMat4,
    /// It ignores its parents' transforms (`!resetXformStack!`).
    pub reset_xform: bool,
    /// Its `xformOpOrder` in the file (empty when it has none, or was not
    /// read): what a layer puts the scene's correction before.
    pub ops: Vec<String>,
    /// Inside a native instance: read from the prototype, and read-only in USD
    /// (instance proxies cannot carry opinions).
    pub proxy: bool,
    /// A point instancer's prototype: drawn through the instancer.
    pub prototype: bool,
    /// What the file authors on it beyond the fields above, by name: `kind`,
    /// `instanceable`, `purpose` when authored here (not inherited),
    /// `doubleSided`, custom attributes. Single values only.
    pub authored: Vec<(String, crate::core::properties::Value)>,
    /// Its variant sets: each set's variants and the one selected, read when
    /// the stage loads; the other variants are composed only when chosen.
    pub variants: Vec<xms_scene::VariantSet>,
    /// The collections it holds (`CollectionAPI`), as authored.
    pub collections: Vec<crate::core::collections::Collection>,
    /// A payload left unloaded: nothing below it read, drawn as its box.
    pub unloaded: bool,
}

/// The stage hierarchy, depth first (parents before their children). Shared by
/// every packed primitive that came from the stage.
#[derive(Clone, Default)]
pub struct StageTree {
    pub nodes: Vec<StageNode>,
    /// The stage's up-axis and unit correction, included in every primitive's
    /// placement: what writing takes off again to get back to the file's space.
    pub root: glam::Mat4,
    /// The file the stage was read from, and its up axis and unit: what an
    /// override layer sublayers, and corrects to the scene's.
    pub source: std::path::PathBuf,
    /// Files under `source`, weaker in this order: Load USDs in line, one
    /// layer stack. Written as sublayers after it.
    pub under: Vec<std::path::PathBuf>,
    pub up_axis: String,
    pub meters_per_unit: Option<f64>,
    /// Its time codes a second (`timeCodesPerSecond`): Imago reads it at
    /// the scene's frames scaled by it over the scene's rate, as USD does
    /// (`retimed`).
    pub time_codes_per_second: Option<f64>,
    /// Values Set Attribute set on prims of the stage that are not geometry
    /// primitives (Xforms, cameras, lights, materials), by path. Empty as
    /// loaded: everything in it is an edit, written by Write USD as `over`s.
    pub opinions: std::collections::BTreeMap<String, crate::core::properties::Opinions>,
    /// Where each path is in `nodes`. Empty in trees made by hand (tests),
    /// where `node` looks through the list instead.
    pub index: std::collections::HashMap<String, usize>,
    /// Brought in by a reference or a payload (Load USD's mode): one prim of
    /// the file at a Primitive Location, its paths rebased there. `None`:
    /// sublayered, at the file's own paths.
    pub arc: Option<StageArc>,
    /// The RenderSettings prim the file names (`renderSettingsPrimPath`), at
    /// its path in the scene: the one rendered when Imago names none.
    pub render_settings: Option<String>,
    /// Prims of the file Reparent moved: each written as a reference to it at
    /// its new path, deactivated at its old one.
    pub moves: Vec<Moved>,
    /// Prims Reparent put above what it moved where the file has none (its
    /// Parent and the prims above that): Xforms, written as `def`s.
    pub made: std::collections::BTreeSet<String>,
    /// Read turned to Y-up and metres (Load USD's Y-up metres).
    pub convert: bool,
    /// The variants chosen in Imago (Variant), by the prim's path in the file:
    /// composed in a session layer over the file's own choices, and written
    /// by Write USD as `variants` on `over`s.
    pub variants: Variants,
    /// Load USD's population mask: only the prims at these paths, below and
    /// above them were read (`xms_usd::SceneOptions::mask`). Empty: all.
    pub mask: Vec<String>,
    /// Load USD's payloads loaded and not.
    pub payloads: Payloads,
}

/// Variants chosen, by a prim's path in the file, then by variant set.
pub type Variants = std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>;

/// A layer choosing `variants`: an `over` on each prim with its
/// `variants = { … }`, nested as the prims are. Empty for none.
pub fn variants_layer(variants: &Variants) -> String {
    let mut out = String::from("#usda 1.0\n");
    // The prims, parents first, each opened once.
    let mut open: Vec<String> = vec![];
    for (path, sets) in variants {
        let names: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let common = open.iter().zip(&names).take_while(|(a, b)| a.as_str() == **b).count();
        while open.len() > common {
            open.pop();
            out.push_str(&format!("{}}}\n", "    ".repeat(open.len())));
        }
        for (k, name) in names.iter().enumerate().skip(common) {
            let pad = "    ".repeat(k);
            if k + 1 == names.len() {
                out.push_str(&format!(
                    "{pad}over {} (\n{pad}    {}\n{pad})\n{pad}{{\n",
                    quoted(name),
                    variants_metadata(sets)
                ));
            } else {
                out.push_str(&format!("{pad}over {}\n{pad}{{\n", quoted(name)));
            }
            open.push(name.to_string());
        }
    }
    while !open.is_empty() {
        open.pop();
        out.push_str(&format!("{}}}\n", "    ".repeat(open.len())));
    }
    out
}

/// A prim's variant selections as `.usda` metadata.
pub fn variants_metadata(sets: &std::collections::BTreeMap<String, String>) -> String {
    let chosen: Vec<String> = sets
        .iter()
        .map(|(set, v)| format!("string {} = {}", quoted(set), quoted(v)))
        .collect();
    format!("variants = {{ {} }}", chosen.join("; "))
}

/// A string as `.usda` writes it.
pub fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The session layer choosing `variants`, written beside the program's other
/// temporary files once per choice. `None` for none.
fn session_layer(variants: &Variants) -> Result<Option<std::path::PathBuf>, String> {
    if variants.is_empty() {
        return Ok(None);
    }
    use std::hash::{Hash, Hasher};
    let text = variants_layer(variants);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let dir = std::env::temp_dir().join("xms_variants");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{:016x}.usda", h.finish()));
    if !file.exists() {
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(Some(file))
}

/// A prim of the file Reparent or Rename moved: `file` is its path in the
/// file, `from` the path deactivated, `to` where the reference to it is. A
/// copy (Duplicate) leaves `from` as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moved {
    pub file: String,
    pub from: String,
    pub to: String,
    pub copy: bool,
}

/// Which payloads of a stage are loaded (Load USD's Payloads): all, or none
/// as it opens; then, in order, those loaded or unloaded since at a path of
/// the file (a Scene Explorer row's right-click), with those below it. An
/// unloaded payload is its prim alone, drawn as the box of its `extentsHint`:
/// nothing below it is composed or read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Payloads {
    /// None loaded as the stage opens.
    #[serde(default)]
    pub none: bool,
    /// `(path in the file, loaded)`, in the order chosen.
    #[serde(default)]
    pub rules: Vec<(String, bool)>,
}

impl Payloads {
    /// All loaded, no rule: as stages always were.
    pub fn is_default(&self) -> bool {
        *self == Payloads::default()
    }

    /// The payload at `path` (a path of the file) and those below it loaded,
    /// or unloaded: earlier rules there or below it are taken over.
    pub fn set(&mut self, path: &str, load: bool) {
        let below = |p: &str| path == "/" || p == path || p.strip_prefix(path).is_some_and(|r| r.starts_with('/'));
        self.rules.retain(|(p, _)| !below(p));
        self.rules.push((path.to_string(), load));
    }
}

/// How Load USD brings its file in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum LoadMode {
    /// The whole stage, at its own paths: Write USD sublayers the file.
    #[default]
    Sublayer,
    /// One prim of the file (its default prim) at a Primitive Location: Write
    /// USD writes `references` on that prim.
    Reference,
    /// As Reference, written as `payload`: loaded on demand elsewhere, always
    /// loaded in Imago.
    Payload,
}

/// A stage brought in by a reference or a payload: the file's prim `prim`, and
/// everything below it, at `at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageArc {
    pub payload: bool,
    /// Its path in the file (`/Asset`).
    pub prim: String,
    /// Where it is in the scene (`/root`).
    pub at: String,
}

impl StageArc {
    /// A path of the file where the arc puts it: `None` for what is not at or
    /// below its prim, which the arc leaves out.
    pub fn place(&self, path: &str) -> Option<String> {
        if path == self.prim {
            return Some(self.at.clone());
        }
        let rest = path.strip_prefix(&self.prim).filter(|r| r.starts_with('/'))?;
        Some(format!("{}{rest}", self.at))
    }
}

/// The root prim a reference to the file brings in: the one `named` (any prim
/// of the file, by path) if it has it, else its `defaultPrim`, else its first
/// root prim, as Imago has no other way to choose. `None` for a file with no
/// prims.
pub fn referenced_prim(scene: &UsdScene, named: &str) -> Option<String> {
    let tree = &scene.tree;
    let named = crate::types::prim_location(named, "");
    if !named.is_empty() && tree.node(&named).is_some() {
        return Some(named);
    }
    let default = scene
        .default_prim
        .as_deref()
        .map(|n| format!("/{}", n.trim_start_matches('/')));
    if let Some(d) = default.filter(|d| tree.node(d).is_some()) {
        return Some(d);
    }
    tree.nodes.iter().find(|n| n.depth == 1).map(|n| n.path.clone())
}

/// The stage as a reference or a payload brings it in: its prim and what is
/// below it, at the arc's location, the rest left out. The prims above the
/// location are Xforms, made by Imago.
pub fn rebased(tree: &StageTree, arc: &StageArc) -> StageTree {
    let from = arc.prim.split('/').filter(|s| !s.is_empty()).count();
    let at: Vec<&str> = arc.at.split('/').filter(|s| !s.is_empty()).collect();
    let mut nodes: Vec<StageNode> = (1..at.len())
        .map(|k| StageNode {
            path: format!("/{}", at[..k].join("/")),
            name: at[k - 1].to_string(),
            type_name: "Xform".into(),
            depth: k,
            ..Default::default()
        })
        .collect();
    for n in &tree.nodes {
        let Some(path) = arc.place(&n.path) else { continue };
        let name = path.rsplit('/').next().unwrap_or("").to_string();
        // Its collections' paths where the arc puts them.
        let place =
            |v: &[String]| -> Vec<String> { v.iter().map(|p| arc.place(p).unwrap_or_else(|| p.clone())).collect() };
        let collections = n
            .collections
            .iter()
            .map(|c| crate::core::collections::Collection {
                includes: place(&c.includes),
                excludes: place(&c.excludes),
                ..c.clone()
            })
            .collect();
        nodes.push(StageNode {
            path,
            name,
            depth: at.len() + n.depth - from,
            collections,
            ..n.clone()
        });
    }
    let index = nodes.iter().enumerate().map(|(i, n)| (n.path.clone(), i)).collect();
    StageTree {
        nodes,
        index,
        arc: Some(arc.clone()),
        opinions: Default::default(),
        root: tree.root,
        source: tree.source.clone(),
        up_axis: tree.up_axis.clone(),
        meters_per_unit: tree.meters_per_unit,
        time_codes_per_second: tree.time_codes_per_second,
        render_settings: tree.render_settings.as_deref().and_then(|p| arc.place(p)),
        convert: tree.convert,
        variants: tree.variants.clone(),
        mask: tree.mask.clone(),
        payloads: tree.payloads.clone(),
        ..Default::default()
    }
}

impl StageTree {
    /// A prim's own transform, relative to its parent: the one Edit Primitive
    /// set when `edited` and there is one (`Opinions::transform`), else as
    /// loaded. `None` for a path the stage does not have.
    pub fn local(&self, path: &str, edited: bool) -> Option<glam::DMat4> {
        let n = self.node(path)?;
        let set = if edited {
            self.opinions.get(path).and_then(|o| o.transform)
        } else {
            None
        };
        Some(set.map(|a| glam::DMat4::from_cols_array(&a)).unwrap_or(n.local))
    }

    /// Where a prim is in the world: the stage's root correction, then the
    /// transforms of its parents and its own (`local`), from the nearest that
    /// resets the stack. The root's correction alone for `/`.
    pub fn world(&self, path: &str, edited: bool) -> glam::DMat4 {
        let root = self.root.as_dmat4();
        let names: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let mut m = root;
        for k in 1..=names.len() {
            let at = format!("/{}", names[..k].join("/"));
            let Some(n) = self.node(&at) else { continue };
            if n.reset_xform {
                m = root;
            }
            m *= self.local(&at, edited).unwrap_or(n.local);
        }
        m
    }

    /// The path in the file of the prim at a scene path: through the deepest
    /// Reparent move holding it, else the arc's prim, else the path itself.
    /// `None` for a prim the file does not have (one Imago made above an arc
    /// or a move).
    pub fn file_path(&self, path: &str) -> Option<String> {
        let below = |root: &str| path == root || path.strip_prefix(root).is_some_and(|r| r.starts_with('/'));
        if let Some(m) = self.moves.iter().filter(|m| below(&m.to)).max_by_key(|m| m.to.len()) {
            return Some(format!("{}{}", m.file, &path[m.to.len()..]));
        }
        if self.made.contains(path) {
            return None;
        }
        match &self.arc {
            Some(a) if below(&a.at) => Some(format!("{}{}", a.prim, &path[a.at.len()..])),
            Some(_) => None,
            None => Some(path.to_string()),
        }
    }

    /// The prim at a path.
    pub fn node(&self, path: &str) -> Option<&StageNode> {
        match self.index.get(path) {
            Some(&i) => self.nodes.get(i),
            None if self.index.is_empty() => self.nodes.iter().find(|n| n.path == path),
            None => None,
        }
    }

    /// A value the file authors on the prim at a path.
    pub fn authored(&self, path: &str, name: &str) -> Option<&crate::core::properties::Value> {
        self.node(path)?
            .authored
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }
}

impl std::fmt::Debug for StageTree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "StageTree({} prims)", self.nodes.len())
    }
}

#[derive(Clone, Debug, Default)]
pub struct UsdScene {
    /// Folder the layer was read from: texture paths are relative to it.
    pub base_dir: std::path::PathBuf,
    /// The composed stage's hierarchy. Empty when only the root layer was read.
    pub tree: Arc<StageTree>,
    pub meshes: Vec<UsdMesh>,
    /// Point instancers, each a points primitive (its prototypes' meshes are in
    /// `meshes`, placed at its points).
    pub instancers: Vec<UsdInstancer>,
    pub cameras: Vec<UsdCamera>,
    pub materials: Vec<UsdMaterial>,
    pub skeletons: Vec<UsdSkeleton>,
    pub lights: Vec<UsdLight>,
    pub up_axis: String,
    pub meters_per_unit: Option<f64>,
    /// The `defaultPrim` the file names, if it names one.
    pub default_prim: Option<String>,
    /// Start, end and time codes per second, when authored.
    pub time: Option<(f64, f64, f64)>,
    /// How many prims of each type the layer holds.
    pub prim_counts: BTreeMap<String, usize>,
    /// Attributes that change over time.
    pub animated: usize,
    /// What the layer holds that was not read in full.
    pub notes: Vec<String>,
    /// Turned to Y-up and metres (the Load USD operator's choice), not as
    /// authored.
    pub converted: bool,
    /// The first, boxes-only pass of a stage still being read: each mesh is the
    /// box of its extent; materials and authored values come with the whole
    /// stage.
    pub reading: bool,
    /// A stage that changes over time: what it is at other frames
    /// (`at_frame`). `None`: the same at every frame.
    pub timed: Option<Arc<crate::usd_stage::Timed>>,
}

impl UsdScene {
    /// Each material as the viewport can show it, by material path.
    pub fn looks(&self) -> std::collections::HashMap<String, Arc<crate::types::Look>> {
        self.materials
            .iter()
            .map(|m| {
                let file = |role: &str| {
                    m.textures
                        .iter()
                        .find(|(r, _)| r == role)
                        .map(|(_, f)| self.base_dir.join(f))
                };
                let look = crate::types::Look {
                    name: m.path.rsplit('/').next().unwrap_or("").to_string(),
                    // A textured surface is white under its texture.
                    color: m.diffuse.unwrap_or(if file("diffuseColor").is_some() {
                        [1.0; 3]
                    } else {
                        [0.6; 3]
                    }),
                    roughness: m.roughness.unwrap_or(0.5),
                    metallic: m.metallic.unwrap_or(0.0),
                    opacity: m.opacity.unwrap_or(1.0),
                    color_map: file("diffuseColor"),
                    emissive_map: file("emissiveColor"),
                    roughness_map: file("roughness"),
                    metallic_map: file("metallic"),
                    normal_map: file("normal"),
                    cutout: m.textures.iter().any(|(r, _)| r == "opacity"),
                    ..Default::default()
                };
                (m.path.clone(), Arc::new(look))
            })
            .collect()
    }

    /// Triangles drawn, every instanced copy counted.
    pub fn triangles(&self) -> usize {
        self.meshes
            .iter()
            .map(|m| m.mesh.indices.len() / 3 * m.place.copies())
            .sum()
    }
}

// Reading values

fn floats(v: &Value) -> Option<Vec<f64>> {
    // gf's vectors, quaternions (real part first) and matrices are plain
    // arrays of their numbers.
    fn f<T: bytemuck::Pod>(a: &[T]) -> Vec<f64> {
        bytemuck::cast_slice::<T, f32>(a).iter().map(|x| *x as f64).collect()
    }
    fn d<T: bytemuck::Pod>(a: &[T]) -> Vec<f64> {
        bytemuck::cast_slice::<T, f64>(a).to_vec()
    }
    fn h<T: bytemuck::Pod>(a: &[T]) -> Vec<f64> {
        bytemuck::cast_slice::<T, u16>(a)
            .iter()
            .map(|b| xms_usd::openusd::gf::f16::from_bits(*b).to_f64())
            .collect()
    }
    use std::slice::from_ref as one;
    Some(match v {
        Value::Float(x) => vec![*x as f64],
        Value::Double(x) => vec![*x],
        Value::Half(x) => vec![x.to_f64()],
        Value::Int(x) => vec![*x as f64],
        Value::FloatVec(a) => f(a),
        Value::Vec2f(x) => f(one(x)),
        Value::Vec3f(x) => f(one(x)),
        Value::Vec4f(x) => f(one(x)),
        Value::Quatf(x) => f(one(x)),
        Value::Vec2fVec(a) => f(a),
        Value::Vec3fVec(a) => f(a),
        Value::Vec4fVec(a) => f(a),
        Value::QuatfVec(a) => f(a),
        Value::DoubleVec(a) => a.to_vec(),
        Value::Vec2d(x) => d(one(x)),
        Value::Vec3d(x) => d(one(x)),
        Value::Vec4d(x) => d(one(x)),
        Value::Quatd(x) => d(one(x)),
        Value::Matrix2d(x) => d(one(x)),
        Value::Matrix3d(x) => d(one(x)),
        Value::Matrix4d(x) => d(one(x)),
        Value::Vec2dVec(a) => d(a),
        Value::Vec3dVec(a) => d(a),
        Value::Vec4dVec(a) => d(a),
        Value::QuatdVec(a) => d(a),
        Value::Matrix4dVec(a) => d(a),
        Value::HalfVec(a) => a.iter().map(|x| x.to_f64()).collect(),
        Value::Vec2h(x) => h(one(x)),
        Value::Vec3h(x) => h(one(x)),
        Value::Vec4h(x) => h(one(x)),
        Value::Quath(x) => h(one(x)),
        Value::Vec2hVec(a) => h(a),
        Value::Vec3hVec(a) => h(a),
        Value::Vec4hVec(a) => h(a),
        Value::QuathVec(a) => h(a),
        _ => return None,
    })
}

fn ints(v: &Value) -> Option<Vec<usize>> {
    Some(match v {
        Value::IntVec(a) => a.iter().map(|x| (*x).max(0) as usize).collect(),
        Value::UintVec(a) => a.iter().map(|x| *x as usize).collect(),
        Value::Int64Vec(a) => a.iter().map(|x| (*x).max(0) as usize).collect(),
        Value::Uint64Vec(a) => a.iter().map(|x| *x as usize).collect(),
        _ => return None,
    })
}

fn token(v: &Value) -> Option<String> {
    match v {
        Value::Token(s) => Some(s.as_str().to_string()),
        Value::String(s) => Some(s.clone()),
        Value::AssetPath(a) => Some(a.authored_path.clone()),
        _ => None,
    }
}

fn tokens(v: &Value) -> Option<Vec<String>> {
    match v {
        Value::TokenVec(a) => Some(a.iter().map(|t| t.as_str().to_string()).collect()),
        Value::StringVec(a) => Some(a.to_vec()),
        _ => None,
    }
}

/// A layer of either format.
enum Layer {
    Binary(Box<dyn AbstractData>),
    Text(crate::usda_text::TextLayer),
}

struct Reader {
    data: Layer,
    animated: usize,
}

impl Reader {
    fn field(&mut self, path: &str, field: &str) -> Option<Value> {
        match &mut self.data {
            Layer::Text(layer) => layer.get(path, field),
            Layer::Binary(data) => {
                let p = if path == "/" {
                    sdf::Path::abs_root()
                } else {
                    sdf::path(path).ok()?
                };
                data.field(&p, field).ok().map(|v| v.into_owned())
            }
        }
    }
    /// Value of an attribute: its default, or its first time sample.
    fn attr(&mut self, prim: &str, name: &str) -> Option<Value> {
        let path = format!("{prim}.{name}");
        if let Some(v) = self.field(&path, "default") {
            if !matches!(v, Value::ValueBlock) {
                return Some(v);
            }
        }
        match self.field(&path, "timeSamples") {
            Some(Value::TimeSamples(samples)) => samples.into_iter().next().map(|(_, v)| v),
            _ => None,
        }
    }
    fn is_animated(&mut self, prim: &str, name: &str) -> bool {
        matches!(self.field(&format!("{prim}.{name}"), "timeSamples"), Some(Value::TimeSamples(s)) if s.len() > 1)
    }
    fn children(&mut self, prim: &str) -> Vec<String> {
        self.field(prim, "primChildren")
            .and_then(|v| tokens(&v))
            .unwrap_or_default()
    }
    fn props(&mut self, prim: &str) -> Vec<String> {
        self.field(prim, "properties")
            .and_then(|v| tokens(&v))
            .unwrap_or_default()
    }
    /// First target of a relationship or connection.
    fn target(&mut self, prim: &str, name: &str, field: &str) -> Option<String> {
        match self.field(&format!("{prim}.{name}"), field)? {
            Value::PathListOp(op) => op
                .explicit_items()
                .iter()
                .chain(op.prepended_items())
                .chain(op.appended_items())
                .chain(op.added_items())
                .next()
                .map(|p| p.to_string()),
            _ => None,
        }
    }
}

// Transforms

/// A flat USD matrix as a bevy matrix. USD writes rows and multiplies row
/// vectors, bevy writes columns and multiplies column vectors: the two
/// differences cancel, so the sixteen numbers are taken as they come.
pub fn mat4_from_usd(v: &[f64]) -> Mat4 {
    if v.len() < 16 {
        return Mat4::IDENTITY;
    }
    let mut a = [0.0f32; 16];
    for (o, i) in a.iter_mut().zip(v) {
        *o = *i as f32;
    }
    Mat4::from_cols_array(&a)
}

fn rotation(axis: char, degrees: f64) -> Mat4 {
    let r = degrees.to_radians() as f32;
    match axis {
        'X' => Mat4::from_rotation_x(r),
        'Y' => Mat4::from_rotation_y(r),
        _ => Mat4::from_rotation_z(r),
    }
}

/// One transform op as a matrix. `kind` is the part after `xformOp:`.
fn op_matrix(kind: &str, value: &Value) -> Option<Mat4> {
    let v = floats(value)?;
    let v3 = |v: &[f64]| Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32);
    Some(match kind {
        "translate" if v.len() >= 3 => Mat4::from_translation(v3(&v)),
        "scale" if v.len() >= 3 => Mat4::from_scale(v3(&v)),
        "scale" if v.len() == 1 => Mat4::from_scale(Vec3::splat(v[0] as f32)),
        // USD quaternions are written real part first.
        "orient" if v.len() >= 4 => {
            Mat4::from_quat(Quat::from_xyzw(v[1] as f32, v[2] as f32, v[3] as f32, v[0] as f32).normalize())
        }
        "transform" if v.len() >= 16 => mat4_from_usd(&v),
        "rotateX" | "rotateY" | "rotateZ" if !v.is_empty() => rotation(kind.chars().last()?, v[0]),
        // rotateXYZ turns about X first, then Y, then Z.
        k if k.starts_with("rotate") && k.len() == 9 && v.len() >= 3 => {
            let mut m = Mat4::IDENTITY;
            for (axis, angle) in k[6..].chars().zip(&v) {
                m = rotation(axis, *angle) * m;
            }
            m
        }
        _ => return None,
    })
}

/// Local transform of a prim from its `xformOpOrder`, and whether it resets the
/// stack, which cuts the prim loose from its parents.
fn local_xform(r: &mut Reader, prim: &str) -> (Mat4, bool) {
    let Some(order) = r.attr(prim, "xformOpOrder").and_then(|v| tokens(&v)) else {
        return (Mat4::IDENTITY, false);
    };
    let (mut local, mut reset) = (Mat4::IDENTITY, false);
    for op in order {
        if op == "!resetXformStack!" {
            reset = true;
            local = Mat4::IDENTITY;
            continue;
        }
        let (name, invert) = match op.strip_prefix("!invert!") {
            Some(n) => (n.to_string(), true),
            None => (op.clone(), false),
        };
        let kind = name.split(':').nth(1).unwrap_or("").to_string();
        if r.is_animated(prim, &name) {
            r.animated += 1;
        }
        let Some(m) = r.attr(prim, &name).and_then(|v| op_matrix(&kind, &v)) else {
            continue;
        };
        local *= if invert { m.inverse() } else { m };
    }
    (local, reset)
}

// Meshes

/// Names tried for the texture coordinates, before any other 2D primvar.
const UV_NAMES: [&str; 5] = [
    "primvars:st",
    "primvars:st0",
    "primvars:UVMap",
    "primvars:map1",
    "primvars:uv",
];

fn read_mesh(r: &mut Reader, prim: &str, props: &[String], world: &Mat4) -> Option<MeshData> {
    let points = floats(&r.attr(prim, "points")?)?;
    let counts = ints(&r.attr(prim, "faceVertexCounts")?)?;
    let indices = ints(&r.attr(prim, "faceVertexIndices")?)?;
    if points.len() < 9 || indices.is_empty() {
        return None;
    }
    if r.is_animated(prim, "points") {
        r.animated += 1;
    }
    let vertices: Vec<[f32; 3]> = points
        .chunks_exact(3)
        .map(|p| {
            world
                .transform_point3(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32))
                .to_array()
        })
        .collect();
    // A mirrored transform or a left-handed mesh turns the faces inside out.
    let left_handed = r.attr(prim, "orientation").and_then(|v| token(&v)).as_deref() == Some("leftHanded");
    let flip = left_handed != (world.determinant() < 0.0);

    // Texture coordinates, per vertex or per face corner, indexed or not.
    let uv_name = UV_NAMES
        .iter()
        .map(|n| n.to_string())
        .find(|n| props.contains(n))
        .or_else(|| {
            props
                .iter()
                .find(|p| {
                    p.starts_with("primvars:")
                        && !p.ends_with(":indices")
                        && matches!(
                            r.attr(prim, p),
                            Some(Value::Vec2f(_) | Value::Vec2d(_) | Value::Vec2h(_))
                        )
                })
                .cloned()
        });
    let uv = uv_name.and_then(|name| {
        let values = floats(&r.attr(prim, &name)?)?;
        let index = r.attr(prim, &format!("{name}:indices")).and_then(|v| ints(&v));
        let count = index.as_ref().map(|i| i.len()).unwrap_or(values.len() / 2);
        let stated = r
            .field(&format!("{prim}.{name}"), "interpolation")
            .and_then(|v| token(&v));
        let per_corner = match stated.as_deref() {
            Some("faceVarying") => true,
            Some("vertex") | Some("varying") => false,
            _ => count == indices.len() && count != vertices.len(),
        };
        Some((values, index, per_corner))
    });
    let uv_at = |corner: usize, vertex: usize| -> [f32; 2] {
        let Some((values, index, per_corner)) = &uv else {
            return [0.0; 2];
        };
        let slot = if *per_corner { corner } else { vertex };
        let i = match index {
            Some(ix) => ix.get(slot).copied().unwrap_or(0),
            None => slot,
        };
        match values.get(i * 2..i * 2 + 2) {
            Some(p) => [p[0] as f32, p[1] as f32],
            None => [0.0; 2],
        }
    };

    let mut tris: Vec<u32> = Vec::with_capacity(indices.len() * 2);
    let mut uvs: Vec<[f32; 2]> = if uv.is_some() {
        Vec::with_capacity(indices.len() * 2)
    } else {
        vec![]
    };
    let mut polys: Vec<Vec<u32>> = Vec::with_capacity(counts.len());
    let mut at = 0usize;
    for n in &counts {
        let n = *n;
        if at + n > indices.len() {
            break;
        }
        if n >= 3 && indices[at..at + n].iter().all(|i| *i < vertices.len()) {
            // Corners of this face, in the winding the mesh ends up with.
            let corners: Vec<usize> = if flip {
                (0..n).rev().map(|k| at + k).collect()
            } else {
                (0..n).map(|k| at + k).collect()
            };
            polys.push(corners.iter().map(|c| indices[*c] as u32).collect());
            for k in 1..n - 1 {
                for c in [corners[0], corners[k], corners[k + 1]] {
                    tris.push(indices[c] as u32);
                    if uv.is_some() {
                        uvs.push(uv_at(c, indices[c]));
                    }
                }
            }
        }
        at += n;
    }
    if tris.is_empty() {
        return None;
    }
    let mut mesh = MeshData::from_triangles(vertices, tris);
    mesh.face_count = polys.len();
    mesh.polys = polys;
    mesh.uvs = uvs;
    Some(mesh)
}

// Materials

fn read_material(r: &mut Reader, prim: &str) -> (UsdMaterial, usize) {
    let mut out = UsdMaterial {
        path: prim.to_string(),
        ..Default::default()
    };
    // Shaders anywhere under the material.
    let mut shaders = vec![];
    let mut todo = vec![prim.to_string()];
    while let Some(p) = todo.pop() {
        for c in r.children(&p) {
            let child = format!("{p}/{c}");
            if r.field(&child, "typeName").and_then(|v| token(&v)).as_deref() == Some("Shader") {
                shaders.push(child.clone());
            }
            todo.push(child);
        }
    }
    let file_of = |r: &mut Reader, shader: &str| r.attr(shader, "inputs:file").and_then(|v| token(&v));
    for shader in &shaders {
        if r.attr(shader, "info:id").and_then(|v| token(&v)).as_deref() != Some("UsdPreviewSurface") {
            continue;
        }
        let scalar = |r: &mut Reader, name: &str| {
            r.attr(shader, name)
                .and_then(|v| floats(&v))
                .and_then(|v| v.first().copied())
                .map(|v| v as f32)
        };
        out.diffuse = r
            .attr(shader, "inputs:diffuseColor")
            .and_then(|v| floats(&v))
            .filter(|v| v.len() >= 3)
            .map(|v| [v[0] as f32, v[1] as f32, v[2] as f32]);
        out.roughness = scalar(r, "inputs:roughness");
        out.metallic = scalar(r, "inputs:metallic");
        out.opacity = scalar(r, "inputs:opacity");
        // Inputs wired to a texture: follow the wire to the file.
        for input in r.props(shader) {
            let Some(role) = input.strip_prefix("inputs:") else {
                continue;
            };
            let Some(source) = r.target(shader, &input, "connectionPaths") else {
                continue;
            };
            let source_prim = source.split('.').next().unwrap_or("").to_string();
            if let Some(file) = file_of(r, &source_prim) {
                out.textures.push((role.to_string(), file));
            }
        }
    }
    (out, shaders.len())
}

// The stage

fn read_scene(data: Layer, convert: bool) -> UsdScene {
    let mut r = Reader { data, animated: 0 };
    let mut scene = UsdScene {
        converted: convert,
        ..Default::default()
    };
    scene.up_axis = r
        .field("/", "upAxis")
        .and_then(|v| token(&v))
        .unwrap_or_else(|| "Y".into());
    scene.meters_per_unit = r
        .field("/", "metersPerUnit")
        .and_then(|v| floats(&v))
        .and_then(|v| v.first().copied());
    scene.default_prim = r
        .field("/", "defaultPrim")
        .and_then(|v| token(&v))
        .filter(|s| !s.is_empty());
    let number = |r: &mut Reader, name: &str| {
        r.field("/", name)
            .and_then(|v| floats(&v))
            .and_then(|v| v.first().copied())
    };
    if let (Some(start), Some(end)) = (number(&mut r, "startTimeCode"), number(&mut r, "endTimeCode")) {
        scene.time = Some((start, end, number(&mut r, "timeCodesPerSecond").unwrap_or(24.0)));
    }
    // When asked: to Y-up, and to metres when the layer says what its unit is.
    let root = if convert {
        axes(&scene.up_axis, scene.meters_per_unit)
    } else {
        Mat4::IDENTITY
    };

    let (mut composed, mut instanced, mut subsets) = (0usize, 0usize, 0usize);
    let mut todo: Vec<(String, Mat4)> = vec![("/".to_string(), root)];
    while let Some((parent, parent_world)) = todo.pop() {
        let mut kids = r.children(&parent);
        kids.reverse(); // the stack then pops them in file order
        let mut next = vec![];
        for name in kids {
            let prim = if parent == "/" {
                format!("/{name}")
            } else {
                format!("{parent}/{name}")
            };
            let kind = r.field(&prim, "typeName").and_then(|v| token(&v)).unwrap_or_default();
            *scene
                .prim_counts
                .entry(if kind.is_empty() {
                    "(untyped)".into()
                } else {
                    kind.clone()
                })
                .or_default() += 1;
            for field in [
                "references",
                "payload",
                "inheritPaths",
                "specializes",
                "variantSetNames",
            ] {
                if r.field(&prim, field).is_some() {
                    composed += 1;
                    break;
                }
            }
            if matches!(r.field(&prim, "instanceable"), Some(Value::Bool(true))) {
                instanced += 1;
            }
            let (local, reset) = local_xform(&mut r, &prim);
            let world = if reset { root * local } else { parent_world * local };
            let props = r.props(&prim);
            match kind.as_str() {
                "Mesh" => {
                    if let Some(mesh) = read_mesh(&mut r, &prim, &props, &world) {
                        let material = r.target(&prim, "material:binding", "targetPaths");
                        scene.meshes.push(UsdMesh {
                            path: prim.clone(),
                            mesh: Arc::new(mesh),
                            material,
                            geo: None,
                            place: Default::default(),
                            purpose: Default::default(),
                        });
                    }
                }
                "Camera" => {
                    let one = |r: &mut Reader, n: &str, d: f32| {
                        r.attr(&prim, n)
                            .and_then(|v| floats(&v))
                            .and_then(|v| v.first().copied())
                            .map(|v| v as f32)
                            .unwrap_or(d)
                    };
                    let clip = r
                        .attr(&prim, "clippingRange")
                        .and_then(|v| floats(&v))
                        .filter(|v| v.len() >= 2)
                        .map(|v| [v[0] as f32, v[1] as f32])
                        .unwrap_or([1.0, 1.0e6]);
                    let ortho = r
                        .attr(&prim, "projection")
                        .and_then(|v| token(&v))
                        .is_some_and(|p| p == "orthographic");
                    let camera = crate::core::camera::Camera {
                        projection: if ortho {
                            crate::core::camera::Projection::Orthographic
                        } else {
                            crate::core::camera::Projection::Perspective
                        },
                        focal_length: one(&mut r, "focalLength", 50.0),
                        horizontal_aperture: one(&mut r, "horizontalAperture", 20.955),
                        vertical_aperture: one(&mut r, "verticalAperture", 15.2908),
                        horizontal_aperture_offset: one(&mut r, "horizontalApertureOffset", 0.0),
                        vertical_aperture_offset: one(&mut r, "verticalApertureOffset", 0.0),
                        clipping_range: clip,
                        f_stop: one(&mut r, "fStop", 0.0),
                        focus_distance: one(&mut r, "focusDistance", 0.0),
                        shutter_open: one(&mut r, "shutter:open", 0.0),
                        shutter_close: one(&mut r, "shutter:close", 0.0),
                    };
                    scene.cameras.push(UsdCamera {
                        path: prim.clone(),
                        camera,
                        place: crate::types::Placement::One(world),
                        purpose: Default::default(),
                    });
                }
                "Material" => {
                    let (m, shaders) = read_material(&mut r, &prim);
                    scene.materials.push(m);
                    if shaders > 0 {
                        *scene.prim_counts.entry("Shader".into()).or_default() += shaders;
                    }
                }
                "Skeleton" => {
                    let joints = r.attr(&prim, "joints").and_then(|v| tokens(&v)).unwrap_or_default();
                    scene.skeletons.push(UsdSkeleton {
                        path: prim.clone(),
                        joints,
                    });
                }
                "GeomSubset" => subsets += 1,
                "PointInstancer" => instanced += 1,
                // The root layer on its own: the light's type, where it is; its values are the schema's.
                k if crate::core::light::LightType::from_usd(k).is_some() => scene.lights.push(UsdLight {
                    path: prim.clone(),
                    light: crate::core::light::Light::new(
                        crate::core::light::LightType::from_usd(k).unwrap_or_default(),
                    ),
                    place: crate::types::Placement::One(world),
                    purpose: Default::default(),
                }),
                _ => {}
            }
            // Materials are read whole above; nothing under them is geometry.
            if kind != "Material" {
                next.push((prim, world));
            }
        }
        todo.extend(next);
    }
    scene.animated = r.animated;

    let count = |scene: &UsdScene, kind: &str| scene.prim_counts.get(kind).copied().unwrap_or(0);
    if composed > 0 {
        scene.notes.push(format!("{composed} prims use references, payloads, inherits or variants: other files and variants are not resolved"));
    }
    if instanced > 0 {
        scene.notes.push(format!(
            "{instanced} instanced prims or point instancers are not expanded"
        ));
    }
    if subsets > 0 {
        scene
            .notes
            .push(format!("{subsets} face subsets (per-face materials) are not read"));
    }
    if scene.animated > 0 {
        scene.notes.push(format!(
            "{} animated attributes are read at their first sample",
            scene.animated
        ));
    }
    if !scene.skeletons.is_empty() || count(&scene, "SkelAnimation") > 0 {
        scene
            .notes
            .push("Skeletons are listed; skinning and skeletal animation are not applied".into());
    }
    for (kind, what) in [
        ("BasisCurves", "curves"),
        ("Points", "point clouds"),
        ("NurbsPatch", "NURBS patches"),
        ("Volume", "volumes"),
    ] {
        if count(&scene, kind) > 0 {
            scene.notes.push(format!("{} {what} are not read", count(&scene, kind)));
        }
    }
    scene
}

/// Unpack a `.usdz` into a folder of its own in the temp directory and return
/// its first `.usda` or `.usdc`: the root layer. The textures come out beside
/// it. A usdz stores its files uncompressed. Files already unpacked at the
/// right size are left alone.
fn extract_usdz(path: &Path) -> Result<std::path::PathBuf, String> {
    use std::hash::{Hash, Hasher};
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    let dir = std::env::temp_dir().join(format!("xms_usdz_{:016x}", h.finish()));
    let mut layer = None;
    let mut i = 0usize;
    while i + 30 < bytes.len() {
        if &bytes[i..i + 4] != b"PK\x03\x04" {
            i += 1;
            continue;
        }
        let u16_at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
        let size = u32::from_le_bytes([bytes[i + 18], bytes[i + 19], bytes[i + 20], bytes[i + 21]]) as usize;
        let name_end = i + 30 + u16_at(i + 26);
        let start = name_end + u16_at(i + 28);
        let end = start + size;
        if name_end > bytes.len() || end > bytes.len() {
            break;
        }
        let name = String::from_utf8_lossy(&bytes[i + 30..name_end]).to_string();
        i = end.max(i + 1);
        // Nothing that would land outside the folder.
        if name.is_empty() || name.ends_with('/') || name.starts_with('/') || name.split('/').any(|part| part == "..") {
            continue;
        }
        let out = dir.join(&name);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let there = std::fs::metadata(&out)
            .map(|m| m.len() as usize == size)
            .unwrap_or(false);
        if !there {
            std::fs::write(&out, &bytes[start..end]).map_err(|e| e.to_string())?;
        }
        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        if layer.is_none() && (ext == "usda" || ext == "usdc" || ext == "usd") {
            layer = Some(out);
        }
    }
    layer.ok_or_else(|| "no usda or usdc layer inside the usdz".to_string())
}

fn open(path: &Path) -> Result<Layer, String> {
    // Binary layers start with this tag, whatever the extension says.
    let mut head = [0u8; 8];
    let binary = std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
        .is_ok()
        && &head == b"PXR-USDC";
    if binary {
        xms_usd::openusd::sdf::usdc::read_file(path)
            .map(Layer::Binary)
            .map_err(|e| e.to_string())
    } else {
        std::fs::read_to_string(path)
            .map(|text| Layer::Text(crate::usda_text::parse(&text)))
            .map_err(|e| e.to_string())
    }
}

/// Read a USD file as authored. Not cached: see `load_cached`.
#[cfg(test)]
pub fn load(path: &Path) -> Result<UsdScene, String> {
    load_phased(path, false, &Variants::new(), &[], &Payloads::default(), true, |_| {})
}

/// Read a USD file, giving `boxes` the stage drawn as boxes as soon as that
/// much is read (see `usd_stage::read_phased`). `convert`: turned to Y-up and
/// metres. `variants`: the variants chosen in Imago, composed in a session
/// layer over the file's. `mask`: the population mask, the prims read (all
/// when empty). `payloads`: which are loaded. `render`: render-purpose meshes
/// read, else their boxes.
fn load_phased(
    path: &Path,
    convert: bool,
    variants: &Variants,
    mask: &[String],
    payloads: &Payloads,
    render: bool,
    boxes: impl FnOnce(UsdScene),
) -> Result<UsdScene, String> {
    load_phased_over(path, &[], convert, variants, mask, payloads, render, boxes)
}

/// `load_phased`, the file over `under` as one layer stack.
#[allow(clippy::too_many_arguments)]
fn load_phased_over(
    path: &Path,
    under: &[String],
    convert: bool,
    variants: &Variants,
    mask: &[String],
    payloads: &Payloads,
    render: bool,
    boxes: impl FnOnce(UsdScene),
) -> Result<UsdScene, String> {
    let mut _t = crate::timings::span(format!("usd: load {}", path.display()));
    if !path.exists() {
        return Err(format!("{} not found", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // A usdz is unpacked first, so its textures are files on disk.
    let layer = if ext == "usdz" {
        extract_usdz(path)?
    } else {
        path.to_path_buf()
    };
    let base_dir = layer.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let session = session_layer(variants)?;
    // The file as given (a .usdz, not the folder it was unpacked into): what
    // an override layer sublayers; how it was read, for reading it again.
    let as_read = |tree: &mut Arc<StageTree>| {
        let tree = std::sync::Arc::make_mut(tree);
        tree.source = path.to_path_buf();
        tree.convert = convert;
        tree.variants = variants.clone();
        tree.mask = mask.to_vec();
        tree.payloads = payloads.clone();
        tree.under = under.iter().map(std::path::PathBuf::from).collect();
    };
    let composed = crate::usd_stage::read_phased(
        &layer,
        convert,
        session.as_deref(),
        mask,
        payloads,
        render,
        under,
        |mut first| {
            first.base_dir = base_dir.clone();
            as_read(&mut first.tree);
            boxes(first);
        },
    );
    let mut scene = match composed {
        // Prims listed, drawn or not (a layer of materials and overs): as
        // composed.
        Ok(scene) if !scene.meshes.is_empty() || !scene.tree.nodes.is_empty() => scene,
        // A mask may take no meshes: it says what is read.
        Ok(scene) if !mask.is_empty() => scene,
        other => {
            // Nothing composed (no prims at all): the root layer on its own
            // may still give meshes (older reader, more lenient).
            let why = match &other {
                Ok(_) => "no meshes found".to_string(),
                Err(e) => e.clone(),
            };
            match (load_root_layer(&layer, &ext, convert), other) {
                (Ok(mut root), _) if !root.meshes.is_empty() => {
                    root.notes
                        .insert(0, format!("Read the root layer only, without composition ({why})"));
                    root
                }
                (_, Ok(scene)) => scene,
                (Ok(root), Err(_)) => root,
                (Err(e), Err(_)) => return Err(e),
            }
        }
    };
    scene.base_dir = base_dir;
    as_read(&mut scene.tree);
    _t.note(format!(
        "{} meshes, {} instancers",
        scene.meshes.len(),
        scene.instancers.len()
    ));
    Ok(scene)
}

/// The root layer on its own, without composition: the reader used before
/// stages were composed, kept as a fallback.
fn load_root_layer(layer: &Path, ext: &str, convert: bool) -> Result<UsdScene, String> {
    let mut scene = match open(layer) {
        Ok(data) => read_scene(data, convert),
        Err(e) => {
            // The older text reader copes with some files this one refuses.
            let meshes = crate::usd_loader::load_usd_meshes(layer).map_err(|_| e.clone())?;
            let mut scene = UsdScene {
                up_axis: "Y".into(),
                ..Default::default()
            };
            scene.meshes = meshes
                .into_iter()
                .map(|(path, mesh)| UsdMesh {
                    path,
                    mesh: Arc::new(mesh),
                    material: None,
                    geo: None,
                    place: Default::default(),
                    purpose: Default::default(),
                })
                .collect();
            scene
                .notes
                .push(format!("Read with the fallback text reader, meshes only ({e})"));
            scene
        }
    };
    scene.base_dir = layer.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    if scene.meshes.is_empty() && ext != "usdz" {
        // Nothing found: let the older text reader try.
        if let Ok(meshes) = crate::usd_loader::load_usd_meshes(layer) {
            if !meshes.is_empty() {
                scene.meshes = meshes
                    .into_iter()
                    .map(|(path, mesh)| UsdMesh {
                        path,
                        mesh: Arc::new(mesh),
                        material: None,
                        geo: None,
                        place: Default::default(),
                        purpose: Default::default(),
                    })
                    .collect();
                scene
                    .notes
                    .push("Read with the fallback text reader, meshes only".into());
            }
        }
    }
    Ok(scene)
}

/// What is known of a stage: nothing yet, its boxes, or all of it.
#[derive(Clone)]
enum Known {
    Reading,
    Boxes(Arc<UsdScene>),
    Done(Result<Arc<UsdScene>, String>),
}

/// How a file is read: turned to Y-up and metres, the variants chosen, the
/// population mask, its render meshes read (`render_meshes`), its payloads.
/// How a file is read; the last: the files under it, in line, with their times.
type Way = (
    bool,
    Variants,
    Vec<String>,
    bool,
    Payloads,
    Vec<(String, Option<std::time::SystemTime>)>,
);

/// A file, when it was last changed, how it is read (`Way`), and what is
/// known of it.
type Cached = (
    std::path::PathBuf,
    Option<std::time::SystemTime>,
    Way,
    Arc<Mutex<Known>>,
);
static CACHE: Mutex<Vec<Cached>> = Mutex::new(Vec::new());
/// Moves when a stage read in the background has more to show: its boxes, then
/// the whole of it. Part of a Load USD node's cook key.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn changed() {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether stages are read with their render-purpose meshes. Not to start
/// with: while the Viewer shows proxies, the heavy render geometry is not
/// drawn, so it is kept as its boxes and not read (a big set reads in a
/// fraction of the time). On for the rest of the session once render is
/// shown, or a render or Write USD needs them (`read_render_meshes`). On in
/// tests, which read stages whole.
static RENDER_MESHES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(cfg!(test));

/// See `RENDER_MESHES`.
pub fn render_meshes() -> bool {
    RENDER_MESHES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Stages read with their render meshes from now on: those read without them
/// are read again, in the background. Whether every stage read has them
/// already (false: one was read without them, and is read again now).
pub fn read_render_meshes() -> bool {
    if RENDER_MESHES.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    let without = CACHE.lock().is_ok_and(|c| c.iter().any(|(_, _, w, _)| !w.3));
    if without {
        changed();
    }
    !without
}

/// For a render or Write USD: every stage read whole, render meshes and all.
/// `Err` with why not yet: their render meshes are being read (asked for
/// now, when they were not), or a stage is being read.
pub fn ready_to_render() -> Result<(), String> {
    if !read_render_meshes() {
        return Err("Loading renderable geometry (the stages' render meshes)".into());
    }
    if any_reading() {
        return Err("A stage is still being read".into());
    }
    Ok(())
}

/// True while a render must wait: render meshes still to be read (asked
/// for now, when they were not) or a stage being read. A render asked for
/// meanwhile waits and starts by itself (the Image Viewer, the Viewer).
pub fn loading_for_render() -> bool {
    ready_to_render().is_err()
}

/// From a layer's up axis and unit to Y-up metres (a unit not stated is
/// left as it is).
pub fn axes(up_axis: &str, meters_per_unit: Option<f64>) -> Mat4 {
    let mut m = Mat4::IDENTITY;
    if up_axis == "Z" {
        m = Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    }
    if let Some(unit) = meters_per_unit {
        if unit > 0.0 && (unit - 1.0).abs() > 1e-9 {
            m *= Mat4::from_scale(Vec3::splat(unit as f32));
        }
    }
    m
}

/// The stage at its time code `frame` (`retimed` from the scene's): itself
/// when nothing of it changes over time, or at the time it was read at. Each
/// time is made once, and the last few are kept.
pub fn at_frame(scene: &Arc<UsdScene>, frame: f64) -> Arc<UsdScene> {
    let Some(timed) = &scene.timed else {
        return scene.clone();
    };
    if (frame - timed.start()).abs() < 1e-9 {
        return scene.clone();
    }
    let key = frame.to_bits();
    let kept = timed
        .frames
        .lock()
        .ok()
        .and_then(|f| f.iter().find(|(k, _)| *k == key).map(|(_, s)| s.clone()));
    if let Some(s) = kept {
        return s;
    }
    let mut s = timed.at(frame);
    // As the stage first read: where its textures are, the file as given (a
    // tree shared with it already is).
    s.base_dir = scene.base_dir.clone();
    if s.tree.source != scene.tree.source {
        Arc::make_mut(&mut s.tree).source = scene.tree.source.clone();
    }
    s.timed = scene.timed.clone();
    let s = Arc::new(s);
    if let Ok(mut f) = timed.frames.lock() {
        if f.len() >= 24 {
            f.remove(0);
        }
        f.push((key, s.clone()));
    }
    s
}

/// Whether the stage of `path`, read, changes over time (without reading it).
pub fn animated(path: &str, convert: bool) -> bool {
    let path = std::path::Path::new(path);
    let Ok(cache) = CACHE.lock() else { return false };
    cache
        .iter()
        .filter(|(p, _, (c, _, _, _, _, u), _)| p == path && *c == convert && u.is_empty())
        .any(|(_, _, _, k)| {
            k.lock()
                .is_ok_and(|k| matches!(&*k, Known::Done(Ok(s)) if s.timed.is_some()))
        })
}

thread_local! {
    /// The frame Load USD cooks at and the scene's frames a second
    /// (`cooking_at`).
    static COOK_FRAME: std::cell::Cell<Option<(f64, f64)>> = const { std::cell::Cell::new(None) };
}

/// Run `f` with Load USD cooking at `frame` of a scene of `rate` frames a
/// second.
pub fn cooking_at<R>(frame: f64, rate: f64, f: impl FnOnce() -> R) -> R {
    let was = COOK_FRAME.with(|c| c.replace(Some((frame, rate))));
    let r = f();
    COOK_FRAME.with(|c| c.set(was));
    r
}

/// The frame Load USD cooks at: `None` outside a graph's cook (the stage at
/// the time it was read at).
pub fn cook_frame() -> Option<f64> {
    COOK_FRAME.with(|c| c.get()).map(|(frame, _)| frame)
}

/// The time code of a stage of `rate` time codes a second (USD's 24 when it
/// says none) at the frame cooked.
pub fn cook_time(rate: Option<f64>) -> Option<f64> {
    COOK_FRAME
        .with(|c| c.get())
        .map(|(frame, scene)| retimed(frame, rate.unwrap_or(24.0), scene))
}

/// A stage's time code at a scene's `frame`: scaled by its rate over the
/// scene's, as USD scales a sublayered or referenced layer's time to the root
/// layer's `timeCodesPerSecond` (the same second, not the same number).
pub fn retimed(frame: f64, stage: f64, scene: f64) -> f64 {
    if scene <= 0.0 || stage <= 0.0 || (stage - scene).abs() < 1e-9 {
        frame
    } else {
        frame * stage / scene
    }
}

/// See `GENERATION`.
pub fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether a stage being read has had more to show since last asked: the
/// graph's revision moves, so what shows the stage is made again.
pub fn take_changed() -> bool {
    CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// How far reading `path` has come, for the Load USD node's parameters: `None`
/// once it is read (or before it is asked for).
pub fn reading(path: &str, convert: bool) -> Option<&'static str> {
    let path = std::path::PathBuf::from(path.trim());
    let known = CACHE
        .lock()
        .ok()?
        .iter()
        .find(|(p, _, (c, v, _, r, _, u), _)| {
            *p == path && *c == convert && v.is_empty() && u.is_empty() && *r == render_meshes()
        })
        .map(|(_, _, _, k)| k.clone())?;
    let known = known.lock().ok()?;
    match *known {
        Known::Reading => Some("Reading the stage…"),
        Known::Boxes(_) => Some("Shown as boxes; reading the geometry…"),
        Known::Done(_) => None,
    }
}

/// Whether any stage is still being read: Write USD waits for it, so it never
/// writes boxes in place of geometry.
pub fn any_reading() -> bool {
    CACHE.lock().is_ok_and(|c| {
        c.iter()
            .any(|(_, _, _, k)| k.lock().is_ok_and(|k| !matches!(*k, Known::Done(_))))
    })
}

/// A USD file as far as it is read, and again when it changes on disk. The
/// first time a file is asked for, it is read on a thread of its own: this
/// waits for its first pass (prims, properties and boxes), as a load always
/// did, then returns the boxes while the rest of the stage is read in the
/// background and replaces them when it is done. In tests the file is read at
/// once. `convert`: turned to Y-up and metres, a read of its own (turning the
/// conversion on or off reads the file again).
pub fn load_cached(path: &str, convert: bool) -> Result<Arc<UsdScene>, String> {
    load_cached_with(path, convert, &Variants::new(), &[], &Payloads::default())
}

/// `load_cached`, with the variants chosen in Imago (`variants`, by the
/// prim's path in the file) composed over the file's own choices, in a
/// session layer: a choice of its own, cached as one.
pub fn load_cached_with(
    path: &str,
    convert: bool,
    variants: &Variants,
    mask: &[String],
    payloads: &Payloads,
) -> Result<Arc<UsdScene>, String> {
    load_cached_over(path, &[], convert, variants, mask, payloads)
}

/// `load_cached_with`, the file over `under` (weaker in this order) as one
/// layer stack: Load USDs in line.
pub fn load_cached_over(
    path: &str,
    under: &[String],
    convert: bool,
    variants: &Variants,
    mask: &[String],
    payloads: &Payloads,
) -> Result<Arc<UsdScene>, String> {
    let path = std::path::PathBuf::from(path);
    let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mask: Vec<String> = mask
        .iter()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect();
    let under: Vec<(String, Option<std::time::SystemTime>)> = under
        .iter()
        .map(|u| (u.clone(), std::fs::metadata(u).and_then(|m| m.modified()).ok()))
        .collect();
    let way = (
        convert,
        variants.clone(),
        mask,
        render_meshes(),
        payloads.clone(),
        under,
    );
    let known = {
        let Ok(mut cache) = CACHE.lock() else {
            return Err("The stage cache is unavailable".into());
        };
        match cache.iter().find(|(p, s, w, _)| *p == path && *s == stamp && *w == way) {
            Some((_, _, _, known)) => known.clone(),
            None => {
                let known = Arc::new(Mutex::new(Known::Reading));
                // An older read of the file, the other way, stays: switching
                // back is instant until the file changes. One without its
                // render meshes goes once they are read: never needed again.
                cache.retain(|(p, s, w, _)| {
                    let without =
                        way.3 && !w.3 && (&w.0, &w.1, &w.2, &w.4, &w.5) == (&way.0, &way.1, &way.2, &way.4, &way.5);
                    !(*p == path && (*s != stamp || without))
                });
                if cache.len() >= 6 {
                    cache.remove(0);
                }
                cache.push((path.clone(), stamp, way.clone(), known.clone()));
                read_in_background(path, way, known.clone());
                known
            }
        }
    };
    // The first pass, waited for: nothing can be shown or worked on before it.
    let now = loop {
        let now = known.lock().map(|k| k.clone()).unwrap_or(Known::Reading);
        if !matches!(now, Known::Reading) {
            break now;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    match now {
        Known::Reading => Err("Reading the stage…".into()),
        Known::Boxes(scene) => Ok(scene),
        Known::Done(result) => result,
    }
}

#[cfg(not(test))]
fn read_in_background(
    path: std::path::PathBuf,
    (convert, variants, mask, render, payloads, under): Way,
    known: Arc<Mutex<Known>>,
) {
    std::thread::spawn(move || {
        let under: Vec<String> = under.into_iter().map(|u| u.0).collect();
        let full = load_phased_over(&path, &under, convert, &variants, &mask, &payloads, render, |boxes| {
            if let Ok(mut k) = known.lock() {
                if matches!(*k, Known::Reading) {
                    *k = Known::Boxes(Arc::new(boxes));
                }
            }
            changed();
        });
        if let Ok(mut k) = known.lock() {
            *k = Known::Done(full.map(Arc::new));
        }
        changed();
    });
}

#[cfg(test)]
fn read_in_background(
    path: std::path::PathBuf,
    (convert, variants, mask, render, payloads, under): Way,
    known: Arc<Mutex<Known>>,
) {
    let under: Vec<String> = under.into_iter().map(|u| u.0).collect();
    let full = load_phased_over(&path, &under, convert, &variants, &mask, &payloads, render, |_| {}).map(Arc::new);
    if let Ok(mut k) = known.lock() {
        *k = Known::Done(full);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(name: &str, text: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("xms_usd_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
    /// A primitive as it is drawn: its geometry where its first copy is placed.
    fn world(m: &UsdMesh) -> MeshData {
        match m.place.matrices().first() {
            Some(at) => crate::node_graph::nodes::place_mesh(&m.mesh, at),
            None => (*m.mesh).clone(),
        }
    }
    /// A population mask: the prims at its paths and below them are read,
    /// those above them as their parents, nothing else.
    #[test]
    fn a_population_mask_reads_its_prims_alone() {
        let quad = "int[] faceVertexCounts = [4]\n int[] faceVertexIndices = [0, 1, 2, 3]\n point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]";
        let path = write(
            "masked.usda",
            &format!(
                "#usda 1.0\ndef Xform \"set\" {{\n def Mesh \"hero\" {{ {quad} }}\n def Mesh \"crowd\" {{ {quad} }}\n}}\ndef Mesh \"far\" {{ {quad} }}\n"
            ),
        );
        let all = load_phased(&path, false, &Variants::new(), &[], &Payloads::default(), true, |_| {}).unwrap();
        assert_eq!(all.meshes.len(), 3);
        let masked = load_phased(
            &path,
            false,
            &Variants::new(),
            &["/set/hero".into()],
            &Payloads::default(),
            true,
            |_| {},
        )
        .unwrap();
        let paths: Vec<&str> = masked.meshes.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths, ["/set/hero"]);
        assert!(
            masked.tree.nodes.iter().any(|n| n.path == "/set"),
            "its parent, as a parent"
        );
        assert_eq!(masked.tree.mask, ["/set/hero".to_string()]);
    }

    /// A stage of another rate than the scene's at the same second, as USD
    /// retimes it; of the same rate, frame for frame.
    #[test]
    fn a_stage_of_another_rate_is_read_at_the_same_second() {
        assert_eq!(retimed(24.0, 25.0, 24.0), 25.0);
        assert_eq!(retimed(1001.0, 25.0, 25.0), 1001.0);
        assert_eq!(cooking_at(48.0, 24.0, || cook_time(Some(12.0))), Some(24.0));
        assert_eq!(cooking_at(48.0, 24.0, || cook_time(None)), Some(48.0), "USD's 24");
        assert_eq!(cook_time(Some(25.0)), None, "outside a cook");
    }

    /// An animated stage is shown at any frame: a moving Xform's mesh where it
    /// is then, points that move as they are then; what does not change is the
    /// stage as read, its geometry shared.
    #[test]
    fn an_animated_stage_is_shown_at_every_frame() {
        let quad = "int[] faceVertexCounts = [4]\n int[] faceVertexIndices = [0, 1, 2, 3]";
        let path = write(
            "animated.usda",
            &format!(
                r#"#usda 1.0
(
    startTimeCode = 1
    endTimeCode = 10
    timeCodesPerSecond = 24
)
def Xform "mover" {{
    double3 xformOp:translate.timeSamples = {{ 1: (0, 0, 0), 10: (0, 9, 0) }}
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Mesh "quad" {{
        {quad}
        point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
    }}
}}
def Mesh "wave" {{
    {quad}
    point3f[] points.timeSamples = {{
        1: [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
        10: [(0, 0, 9), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
    }}
}}
def Mesh "still" {{
    {quad}
    point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
}}
"#
            ),
        );
        let base = Arc::new(load(&path).unwrap());
        assert!(base.timed.is_some(), "it changes over time");
        assert_eq!(base.time, Some((1.0, 10.0, 24.0)));
        assert!(Arc::ptr_eq(&at_frame(&base, 1.0), &base), "the frame it was read at");
        let later = at_frame(&base, 5.5);
        assert!(Arc::ptr_eq(&at_frame(&base, 5.5), &later), "made once");
        let mesh = |s: &UsdScene, p: &str| s.meshes.iter().find(|m| m.path == p).cloned().unwrap();
        let y = |m: &UsdMesh| m.place.matrices()[0].w_axis.y;
        assert_eq!(y(&mesh(&base, "/mover/quad")), 0.0);
        assert!((y(&mesh(&later, "/mover/quad")) - 4.5).abs() < 1e-5);
        let z = |m: &UsdMesh| m.geo.as_ref().unwrap().points()[0][2];
        assert!(
            (z(&mesh(&later, "/wave")) - 4.5).abs() < 1e-5,
            "points as they are then"
        );
        let (a, b) = (mesh(&base, "/still"), mesh(&later, "/still"));
        assert!(Arc::ptr_eq(a.geo.as_ref().unwrap(), b.geo.as_ref().unwrap()), "shared");
        assert_eq!(later.tree.source, base.tree.source);
        // Made from what moves alone, it is what the whole stage walked gives.
        let timed = base.timed.as_ref().unwrap();
        for f in [1.0, 3.0, 5.5, 10.0] {
            assert_eq!(timed.check(f), (true, None), "frame {f}");
        }
        // A stage that does not change is itself at every frame.
        let flat = Arc::new(load(&write("flat.usda", "#usda 1.0\ndef Xform \"x\" {}\n")).unwrap());
        assert!(flat.timed.is_none() && Arc::ptr_eq(&at_frame(&flat, 7.0), &flat));
    }

    fn bounds(m: &MeshData) -> (Vec3, Vec3) {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in &m.vertices {
            lo = lo.min(Vec3::from_array(*v));
            hi = hi.max(Vec3::from_array(*v));
        }
        (lo, hi)
    }
    const QUAD: &str = r#"
            int[] faceVertexCounts = [4]
            int[] faceVertexIndices = [0, 1, 2, 3]
            point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
"#;

    #[test]
    fn a_matrix_keeps_its_translation() {
        // The translation of a USD matrix is its last row.
        let m = mat4_from_usd(&[
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 5.0, 6.0, 7.0, 1.0,
        ]);
        assert_eq!(m.transform_point3(Vec3::ZERO), Vec3::new(5.0, 6.0, 7.0));
        // A quarter turn about Z, written the USD way, takes X to Y.
        let r = mat4_from_usd(&[
            0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]);
        assert!((r.transform_point3(Vec3::X) - Vec3::Y).length() < 1e-6);
    }

    #[test]
    fn transform_ops_apply_in_order_down_the_hierarchy() {
        let path = write(
            "ops.usda",
            &format!(
                r#"#usda 1.0
def Xform "car" {{
    double3 xformOp:translate = (10, 0, 0)
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Xform "wheel" {{
        matrix4d xformOp:transform = ( (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 1, 0), (0, 2, 0, 1) )
        uniform token[] xformOpOrder = ["xformOp:transform"]
        def Mesh "tyre" {{
            float3 xformOp:rotateXYZ = (0, 0, 90)
            float3 xformOp:scale = (2, 2, 2)
            uniform token[] xformOpOrder = ["xformOp:rotateXYZ", "xformOp:scale"]
{QUAD}        }}
    }}
    def Mesh "loose" {{
        double3 xformOp:translate = (0, 0, 3)
        uniform token[] xformOpOrder = ["!resetXformStack!", "xformOp:translate"]
{QUAD}    }}
}}
"#
            ),
        );
        let scene = load(&path).unwrap();
        assert_eq!(scene.meshes.len(), 2, "{:?}", scene.notes);
        let tyre = scene.meshes.iter().find(|m| m.path.ends_with("tyre")).unwrap();
        // Scaled by two, turned a quarter about Z, then moved by (10, 2, 0).
        let (lo, hi) = bounds(&world(tyre));
        assert!(
            (lo - Vec3::new(8.0, 2.0, 0.0)).length() < 1e-4 && (hi - Vec3::new(10.0, 4.0, 0.0)).length() < 1e-4,
            "{lo} {hi}"
        );
        // The reset stack ignores the parents.
        let loose = scene.meshes.iter().find(|m| m.path.ends_with("loose")).unwrap();
        assert!((bounds(&world(loose)).0 - Vec3::new(0.0, 0.0, 3.0)).length() < 1e-4);
    }

    #[test]
    fn a_stage_is_read_as_authored_unless_asked_to_be_turned_to_y_up_metres() {
        let path = write(
            "units.usda",
            &format!(
                r#"#usda 1.0
(
    metersPerUnit = 0.01
    upAxis = "Z"
)
def Mesh "m" {{
    int[] faceVertexCounts = [3]
    int[] faceVertexIndices = [0, 1, 2]
    point3f[] points = [(0, 0, 0), (100, 0, 0), (0, 0, 200)]
}}
"#
            ),
        );
        let scene = load(&path).unwrap();
        assert_eq!(
            (scene.up_axis.as_str(), scene.meters_per_unit, scene.converted),
            ("Z", Some(0.01), false)
        );
        let (_, hi) = bounds(&world(&scene.meshes[0]));
        // As authored: 200 units up Z, as USD composes it and a renderer reads it.
        assert!((hi - Vec3::new(100.0, 0.0, 200.0)).length() < 1e-4, "{hi}");
        assert_eq!(scene.tree.root, glam::Mat4::IDENTITY);
        // Turned: 200 centimetres up Z is two metres up Y.
        let scene = load_phased(&path, true, &Variants::new(), &[], &Payloads::default(), true, |_| {}).unwrap();
        assert!(scene.converted);
        let (_, hi) = bounds(&world(&scene.meshes[0]));
        assert!((hi - Vec3::new(1.0, 2.0, 0.0)).length() < 1e-4, "{hi}");
    }

    #[test]
    fn uvs_cameras_and_materials_are_read() {
        let path = write(
            "look.usda",
            r#"#usda 1.0
def Xform "world" {
    def Mesh "card" {
        int[] faceVertexCounts = [4]
        int[] faceVertexIndices = [0, 1, 2, 3]
        point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
        texCoord2f[] primvars:st = [(0, 0), (1, 0), (1, 1), (0, 1)] (
            interpolation = "vertex"
        )
        rel material:binding = </world/looks/red>
    }
    def Camera "cam" {
        float focalLength = 35
        float2 clippingRange = (0.1, 500)
        double3 xformOp:translate = (0, 1, 8)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }
    def Scope "looks" {
        def Material "red" {
            token outputs:surface.connect = </world/looks/red/surface.outputs:surface>
            def Shader "surface" {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor.connect = </world/looks/red/tex.outputs:rgb>
                float inputs:roughness = 0.4
                token outputs:surface
            }
            def Shader "tex" {
                uniform token info:id = "UsdUVTexture"
                asset inputs:file = @textures/red.png@
                float3 outputs:rgb
            }
        }
    }
}
"#,
        );
        let scene = load(&path).unwrap();
        let card = &scene.meshes[0];
        assert_eq!(card.material.as_deref(), Some("/world/looks/red"));
        // Two triangles, a UV per corner, matching the corner positions.
        assert_eq!(card.mesh.uvs.len(), 6);
        for (corner, uv) in card.mesh.uvs.iter().enumerate() {
            let p = card.mesh.vertices[card.mesh.indices[corner] as usize];
            assert_eq!([p[0], p[1]], *uv);
        }
        assert_eq!(scene.cameras.len(), 1);
        assert_eq!(
            (scene.cameras[0].camera.focal_length, scene.cameras[0].position()),
            (35.0, [0.0, 1.0, 8.0])
        );
        assert_eq!(scene.materials.len(), 1);
        assert_eq!(scene.materials[0].roughness, Some(0.4));
        assert_eq!(
            scene.materials[0].textures,
            vec![("diffuseColor".to_string(), "textures/red.png".to_string())]
        );
        assert_eq!(scene.prim_counts.get("Shader"), Some(&2));
    }

    #[test]
    fn the_example_files_load() {
        for (file, meshes) in [
            (crate::example_files::SHAPES_USD, 3),
            (crate::example_files::TABLE_USD, 5),
        ] {
            let path = crate::example_files::path(file);
            if !std::path::Path::new(&path).exists() {
                continue;
            }
            let scene = load(std::path::Path::new(&path)).unwrap();
            assert_eq!(scene.meshes.len(), meshes, "{file}: {:?}", scene.notes);
        }
    }

    #[test]
    fn instances_share_their_prototype_meshes() {
        use crate::types::Placement;
        let path = write(
            "instances.usda",
            &format!(
                r#"#usda 1.0
def Xform "asset" {{
    def Mesh "box" {{
{QUAD}    }}
}}
def Xform "a" (
    instanceable = true
    references = </asset>
)
{{
    double3 xformOp:translate = (10, 0, 0)
    uniform token[] xformOpOrder = ["xformOp:translate"]
}}
def Xform "b" (
    instanceable = true
    references = </asset>
)
{{
    double3 xformOp:translate = (20, 0, 0)
    uniform token[] xformOpOrder = ["xformOp:translate"]
}}
def PointInstancer "trees" {{
    rel prototypes = [</trees/protos/box>]
    int[] protoIndices = [0, 0, 0]
    point3f[] positions = [(0, 0, 0), (0, 5, 0), (0, 10, 0)]
    def Scope "protos" {{
        def Mesh "box" {{
{QUAD}        }}
    }}
}}
"#
            ),
        );
        let scene = load(&path).unwrap();
        let find = |p: &str| {
            scene.meshes.iter().find(|m| m.path == p).unwrap_or_else(|| {
                panic!(
                    "no {p}: {:?} {:?}",
                    scene.meshes.iter().map(|m| &m.path).collect::<Vec<_>>(),
                    scene.notes
                )
            })
        };
        // Two native instances: one shared mesh, each placed.
        let (a, b) = (find("/a/box"), find("/b/box"));
        assert!(Arc::ptr_eq(&a.mesh, &b.mesh));
        let x = |m: &UsdMesh| match &m.place {
            Placement::One(t) => t.w_axis.x,
            _ => panic!("not placed"),
        };
        assert_eq!((x(a), x(b)), (10.0, 20.0));
        // The point instancer: one primitive holding three copies.
        let trees = find("/trees/protos/box");
        let ys: Vec<f32> = trees.place.matrices().iter().map(|m| m.w_axis.y).collect();
        assert_eq!(ys, vec![0.0, 5.0, 10.0]);
        // The asset itself, two instances and three points, two triangles each.
        assert_eq!(scene.triangles(), 2 * 6);
        // A copy made into a mesh lands where it is placed.
        let placed = crate::node_graph::nodes::place_mesh(&b.mesh, &b.place.matrices()[0]);
        assert!((bounds(&placed).0 - Vec3::new(20.0, 0.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn purposes_are_kept_and_render_knows_its_proxy() {
        use crate::types::Purpose;
        let path = write(
            "purposes.usda",
            &format!(
                r#"#usda 1.0
def Xform "asset" {{
    def Scope "render" {{
        uniform token purpose = "render"
        def Mesh "hi" {{
{QUAD}        }}
    }}
    def Scope "proxy" {{
        uniform token purpose = "proxy"
        def Mesh "lo" {{
{QUAD}        }}
    }}
    def Mesh "helper" {{
        uniform token purpose = "guide"
{QUAD}    }}
}}
def Mesh "plain" {{
{QUAD}}}
"#
            ),
        );
        let scene = load(&path).unwrap();
        let purpose = |p: &str| {
            scene
                .meshes
                .iter()
                .find(|m| m.path == p)
                .map(|m| m.purpose)
                .unwrap_or_else(|| panic!("no {p}: {:?}", scene.notes))
        };
        assert_eq!(purpose("/asset/render/hi"), Purpose::Render { has_proxy: true });
        assert_eq!(purpose("/asset/proxy/lo"), Purpose::Proxy);
        assert_eq!(purpose("/asset/helper"), Purpose::Guide);
        assert_eq!(purpose("/plain"), Purpose::Default);

        // By default: the proxy stands in for the render mesh, guides are off.
        let h = crate::types::SceneHierarchy::default();
        let drawn: Vec<&str> = scene
            .meshes
            .iter()
            .filter(|m| h.draws_purpose(m.purpose))
            .map(|m| m.path.as_str())
            .collect();
        assert_eq!(drawn, vec!["/asset/proxy/lo", "/plain"]);
    }

    /// A layer of materials and overs (for another layer's prims) is listed
    /// whole, as Solaris lists it: an `over` root and what is below it, its
    /// materials read; geometry under an `over` root is listed, not drawn.
    /// Nothing to draw, one primitive with no geometry carries the stage, as
    /// loaded: no edit.
    #[test]
    fn a_layer_of_materials_and_overs_is_listed() {
        let path = write(
            "overs.usda",
            &format!(
                r#"#usda 1.0
(
    defaultPrim = "ASSET"
)
over "ASSET" {{
    over "geo" {{
        over "body" (
            prepend apiSchemas = ["MaterialBindingAPI"]
        ) {{
            rel material:binding = </ASSET/mtl/body_mat>
        }}
        def Mesh "stray" {{
{QUAD}        }}
    }}
    def Scope "mtl" {{
        def Material "body_mat" {{
        }}
    }}
}}
"#
            ),
        );
        let scene = load(&path).unwrap();
        let nodes: Vec<&str> = scene.tree.nodes.iter().map(|n| n.path.as_str()).collect();
        for p in ["/ASSET", "/ASSET/geo/body", "/ASSET/geo/stray", "/ASSET/mtl/body_mat"] {
            assert!(nodes.contains(&p), "{p} listed: {nodes:?}");
        }
        assert_eq!(scene.materials.len(), 1);
        assert!(scene.meshes.is_empty(), "the mesh under an over root is not drawn");
        let prims = crate::node_graph::nodes::stage_prims(&scene, LoadMode::Sublayer, "", "").unwrap();
        assert_eq!(prims.len(), 1);
        assert_eq!(prims[0].path, "/ASSET");
        assert!(prims[0].stage.is_some());
        assert!(
            crate::edits::prim_edit(&prims[0]).is_some_and(|e| e.is_empty()),
            "as loaded"
        );
        let mut h = crate::types::SceneHierarchy::default();
        h.rebuild_scene(Some((
            crate::types::NodeId(0),
            "Load".into(),
            crate::types::EvalResult::Named(prims),
        )));
        let rows: Vec<String> = h.objects.iter().filter_map(|o| o.path.clone()).collect();
        assert!(rows.contains(&"/ASSET/mtl/body_mat".to_string()), "{rows:?}");
    }

    /// Payload rules: one at a path takes over those at it and below it; one
    /// at the root, all of them.
    #[test]
    fn a_payload_rule_takes_over_those_below_it() {
        let mut p = Payloads::default();
        p.set("/set/rock", false);
        p.set("/set/tree", false);
        p.set("/set/rock/moss", true);
        p.set("/set", true);
        assert_eq!(p.rules, vec![("/set".to_string(), true)]);
        p.set("/setting", false);
        p.set("/", false);
        assert_eq!(p.rules, vec![("/".to_string(), false)]);
        assert!(!p.is_default() && Payloads::default().is_default());
    }

    /// Read without render meshes (render hidden, as Imago starts): a render
    /// mesh is its box, of eight corners, at its purpose still; the rest are
    /// read, and the notes say how many were kept as boxes.
    #[test]
    fn render_meshes_are_boxes_until_they_are_wanted() {
        use crate::types::Purpose;
        let path = write(
            "render_boxed.usda",
            &format!(
                r#"#usda 1.0
def Xform "rock" {{
    uniform token purpose = "render"
    def Mesh "hi" {{
{QUAD}    }}
}}
def Mesh "plain" {{
{QUAD}}}
"#
            ),
        );
        let read = |render: bool| {
            load_phased(
                &path,
                false,
                &Variants::new(),
                &[],
                &Payloads::default(),
                render,
                |_| {},
            )
            .unwrap()
        };
        let points = |scene: &UsdScene, p: &str| {
            let m = scene
                .meshes
                .iter()
                .find(|m| m.path == p)
                .unwrap_or_else(|| panic!("no {p}"));
            (m.mesh.vertices.len(), m.purpose)
        };
        let (whole, boxed) = (read(true), read(false));
        let render = Purpose::Render { has_proxy: false };
        assert_eq!(points(&whole, "/rock/hi"), (4, render));
        assert_eq!(points(&boxed, "/rock/hi"), (8, render), "its box");
        assert_eq!(points(&boxed, "/plain"), (4, Purpose::Default));
        assert!(
            boxed.notes.iter().any(|n| n.starts_with("1 render-purpose")),
            "{:?}",
            boxed.notes
        );
        // Drawn as its box while render is hidden; nothing of no purpose goes.
        let h = crate::types::SceneHierarchy::default();
        assert!(h.boxes_purpose(render) && !h.draws_purpose(render));
        assert!(h.draws_purpose(Purpose::Default));
    }

    #[test]
    fn curves_and_points_are_read_as_they_are_authored() {
        use crate::types::{CurveBasis, CurveWrap};
        let path = write(
            "strands.usda",
            r#"#usda 1.0
def Xform "groom" {
    double3 xformOp:translate = (0, 10, 0)
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def BasisCurves "hair" {
        uniform token type = "cubic"
        uniform token basis = "catmullRom"
        int[] curveVertexCounts = [4, 4]
        point3f[] points = [(0, 0, 0), (0, 1, 0), (0, 2, 0), (0, 3, 0), (1, 0, 0), (1, 1, 0), (1, 2, 0), (1, 3, 0)]
        float[] widths = [0.1]
    }
    def Points "dust" {
        point3f[] points = [(5, 0, 0), (6, 0, 0)]
        float[] widths = [0.5, 0.25]
    }
}
"#,
        );
        let scene = load(&path).unwrap();
        let find = |p: &str| {
            scene
                .meshes
                .iter()
                .find(|m| m.path == p)
                .unwrap_or_else(|| panic!("no {p}: {:?}", scene.notes))
        };
        let hair = &world(find("/groom/hair"));
        assert_eq!(hair.curve_counts, vec![4, 4]);
        assert_eq!(
            (hair.curve_basis, hair.curve_wrap),
            (CurveBasis::CatmullRom, CurveWrap::Nonperiodic)
        );
        // In world space, like meshes.
        assert_eq!(hair.curve_points[1], [0.0, 11.0, 0.0]);
        let dust = &world(find("/groom/dust"));
        assert_eq!(dust.points, vec![[5.0, 10.0, 0.0], [6.0, 10.0, 0.0]]);
        assert_eq!(dust.widths, vec![0.5, 0.25]);
        // Listed in the hierarchy as geometry, like meshes.
        assert!(scene
            .tree
            .nodes
            .iter()
            .any(|n| n.path == "/groom/hair" && n.type_name == "BasisCurves"));
    }

    /// What a file authors beyond geometry is read for listing: kind,
    /// instanceable, purpose where authored, single-valued attributes. A point
    /// instancer in another's prototype: a points primitive at each copy of
    /// that prototype, its own prototype's mesh at each of its points in every
    /// copy.
    #[test]
    fn nested_point_instancers_are_drawn_through_the_outer_one() {
        let path = write(
            "nested_instancers.usda",
            r#"#usda 1.0
def PointInstancer "field" {
    point3f[] positions = [(0, 0, 0), (10, 0, 0)]
    int[] protoIndices = [0, 0]
    rel prototypes = [</field/Protos/tuft>]
    def Scope "Protos" {
        def Xform "tuft" {
            def PointInstancer "blades" {
                point3f[] positions = [(0, 1, 0), (0, 2, 0), (0, 3, 0)]
                int[] protoIndices = [0, 0, 0]
                rel prototypes = [</field/Protos/tuft/blades/Protos/blade>]
                def Scope "Protos" {
                    def Mesh "blade" {
                        int[] faceVertexCounts = [3]
                        int[] faceVertexIndices = [0, 1, 2]
                        point3f[] points = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]
                    }
                }
            }
        }
    }
}
"#,
        );
        let scene = load(&path).unwrap();
        assert_eq!(scene.instancers.len(), 2, "{:?}", scene.notes);
        let inner = scene
            .instancers
            .iter()
            .find(|i| i.path == "/field/Protos/tuft/blades")
            .expect("the nested instancer");
        assert_eq!(inner.by.as_ref().map(|(o, k, _)| (o.as_str(), *k)), Some(("/field", 0)));
        assert_eq!(inner.place.copies(), 2, "one copy per point of the outer instancer");
        let blade = scene
            .meshes
            .iter()
            .find(|m| m.path.ends_with("/blade"))
            .expect("the blade is drawn");
        let mut at: Vec<(i32, i32)> = blade
            .place
            .matrices()
            .iter()
            .map(|m| (m.w_axis.x.round() as i32, m.w_axis.y.round() as i32))
            .collect();
        at.sort();
        assert_eq!(at, vec![(0, 1), (0, 2), (0, 3), (10, 1), (10, 2), (10, 3)]);
        assert!(
            !scene.notes.iter().any(|n| n.contains("not expanded")),
            "{:?}",
            scene.notes
        );
    }

    /// A reference brings in the default prim (or the one named) and what is
    /// below it, at the Primitive Location, with Xforms above it.
    #[test]
    fn a_reference_rebases_the_default_prim() {
        let path = write(
            "two_roots.usda",
            r#"#usda 1.0
(
    defaultPrim = "asset"
)
def Xform "other" {
}
def Xform "asset" {
    def Xform "geo" {
        def Mesh "body" {
            int[] faceVertexCounts = [3]
            int[] faceVertexIndices = [0, 1, 2]
            point3f[] points = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]
        }
    }
}
"#,
        );
        let scene = load(&path).unwrap();
        assert_eq!(scene.default_prim.as_deref(), Some("asset"));
        assert_eq!(referenced_prim(&scene, "").as_deref(), Some("/asset"));
        assert_eq!(
            referenced_prim(&scene, "other").as_deref(),
            Some("/other"),
            "a prim named by the node"
        );
        assert_eq!(referenced_prim(&scene, "/missing").as_deref(), Some("/asset"));
        let arc = StageArc {
            payload: false,
            prim: "/asset".into(),
            at: "/shot/root".into(),
        };
        let tree = rebased(&scene.tree, &arc);
        let listed: Vec<(&str, usize)> = tree.nodes.iter().map(|n| (n.path.as_str(), n.depth)).collect();
        assert_eq!(
            listed,
            vec![
                ("/shot", 1),
                ("/shot/root", 2),
                ("/shot/root/geo", 3),
                ("/shot/root/geo/body", 4)
            ]
        );
        assert_eq!(
            tree.node("/shot/root/geo/body").map(|n| n.type_name.as_str()),
            Some("Mesh")
        );
        assert_eq!(arc.place("/other"), None, "what the reference leaves out");
    }

    #[test]
    fn collections_are_read_from_the_file() {
        let path = write(
            "collections.usda",
            r#"#usda 1.0
def Scope "collections" (
    prepend apiSchemas = ["CollectionAPI:lamps", "CollectionAPI:all"]
)
{
    uniform token collection:lamps:expansionRule = "explicitOnly"
    rel collection:lamps:includes = [</set/a>, </set/b>]
    rel collection:lamps:excludes = </set/b>
    uniform bool collection:all:includeRoot = 1
}
def Xform "set" {
    def Xform "a" {}
    def Xform "b" {}
}
"#,
        );
        let scene = load(&path).unwrap();
        let node = scene.tree.node("/collections").expect("the holder");
        let lamps = node.collections.iter().find(|c| c.name == "lamps").expect("lamps");
        assert!(lamps.explicit_only);
        assert_eq!(lamps.includes, ["/set/a", "/set/b"]);
        assert_eq!(lamps.excludes, ["/set/b"]);
        assert!(lamps.has("/set/a") && !lamps.has("/set/b"));
        let all = node.collections.iter().find(|c| c.name == "all").expect("all");
        assert!(all.has("/set/b"));
    }

    #[test]
    fn what_the_file_authors_is_read() {
        use crate::core::properties::{purpose_from, PurposeFrom, Value};
        let path = write(
            "authored.usda",
            r#"#usda 1.0
def Xform "set" (
    kind = "assembly"
)
{
    uniform token purpose = "proxy"
    int primvars:arnold:subdiv_iterations = 2 (
        interpolation = "constant"
    )
    token primvars:arnold:subdiv_type = "catclark"
    def Mesh "a" {
        float2[] primvars:st = [(0, 0), (1, 0), (1, 1), (0, 1)] (
            interpolation = "faceVarying"
        )
        int[] primvars:st:indices = [0, 1, 2, 3]
        int[] faceVertexCounts = [4]
        int[] faceVertexIndices = [0, 1, 2, 3]
        point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
        uniform bool doubleSided = 1
        uniform token subdivisionScheme = "none"
        custom string userProperties:assetId = "car-01"
        custom float userProperties:weight = 2.5
        custom float[] userProperties:samples = [1, 2, 3]
    }
}
"#,
        );
        let scene = load(&path).unwrap();
        let tree = &scene.tree;
        assert_eq!(tree.authored("/set", "kind"), Some(&Value::Token("assembly".into())));
        assert_eq!(tree.authored("/set", "purpose"), Some(&Value::Token("proxy".into())));
        assert_eq!(tree.authored("/set/a", "doubleSided"), Some(&Value::Bool(true)));
        assert_eq!(
            tree.authored("/set/a", "subdivisionScheme"),
            Some(&Value::Token("none".into()))
        );
        assert_eq!(
            tree.authored("/set/a", "userProperties:assetId"),
            Some(&Value::Token("car-01".into()))
        );
        assert_eq!(
            tree.authored("/set/a", "userProperties:weight"),
            Some(&Value::Float(2.5))
        );
        // Constant primvars are, with interpolation or without (constant is
        // USD's fallback): what the prims below inherit.
        assert_eq!(
            tree.authored("/set", "primvars:arnold:subdiv_iterations"),
            Some(&Value::Int(2))
        );
        assert_eq!(
            tree.authored("/set", "primvars:arnold:subdiv_type"),
            Some(&Value::Token("catclark".into()))
        );
        // Arrays and geometry are not listed, nor primvars of the geometry;
        // purpose is authored on /set, not on /set/a.
        for name in [
            "userProperties:samples",
            "points",
            "faceVertexIndices",
            "purpose",
            "primvars:st",
            "primvars:st:indices",
        ] {
            assert!(tree.authored("/set/a", name).is_none(), "{name}");
        }
        assert!(tree.node("/set/a").is_some() && tree.index.len() == tree.nodes.len());

        // The mesh inherits proxy from /set, and says so.
        let m = &scene.meshes[0];
        let prim = crate::types::Prim {
            stage: Some(scene.tree.clone()),
            purpose: m.purpose,
            source: m.geo.clone().map(|geo| {
                Arc::new(crate::types::Source {
                    geo,
                    place: m.place.clone(),
                    material: None,
                    purpose: m.purpose,
                })
            }),
            ..crate::types::Prim::new(m.path.clone(), (*m.mesh).clone())
        };
        assert_eq!(prim.purpose, crate::types::Purpose::Proxy);
        assert_eq!(purpose_from(&prim), PurposeFrom::Above("/set".into(), false));
    }

    #[test]
    fn geometry_stays_local_with_every_primvar() {
        use crate::core::geo::{Context, Role, ST};
        let path = write(
            "primvars.usda",
            r#"#usda 1.0
(
    upAxis = "Z"
)
def Xform "set" {
    double3 xformOp:translate = (0, 0, 5)
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Mesh "card" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {
        int[] faceVertexCounts = [4]
        int[] faceVertexIndices = [0, 1, 2, 3]
        point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
        uniform token orientation = "leftHanded"
        texCoord2f[] primvars:st = [(0, 0), (1, 0), (1, 1), (0, 1)] (
            interpolation = "faceVarying"
        )
        int[] primvars:st:indices = [0, 1, 2, 3]
        color3f[] primvars:displayColor = [(1, 0, 0)] (
            interpolation = "constant"
        )
        float[] primvars:heat = [0.5] (
            interpolation = "uniform"
        )
    }
}
"#,
        );
        let scene = load(&path).unwrap();
        let card = &scene.meshes[0];
        let geo = card.geo.as_ref().expect("loaded as geometry");
        // Points as authored: the transform is in the placement.
        assert_eq!(geo.points()[2], [1.0, 1.0, 0.0]);
        let (lo, _) = bounds(&world(card));
        // As authored, Z up left as it is: the set's 5 up Z.
        assert!((lo - Vec3::new(0.0, 0.0, 5.0)).length() < 1e-4, "{lo}");
        assert_eq!(scene.tree.root, glam::Mat4::IDENTITY);
        // Every primvar, in its context, with its indices and role.
        let st = geo.attr(Context::Corner, ST).expect("st per corner");
        assert_eq!(
            (st.indices.as_ref().map(|i| i.len()), st.role),
            (Some(4), Role::TexCoord)
        );
        assert_eq!(
            geo.attr(Context::Object, "displayColor").map(|a| a.role),
            Some(Role::Color)
        );
        assert_eq!(
            geo.attr(Context::Face, "heat").and_then(|a| a.column.floats()),
            Some(&[0.5][..])
        );
        assert!(matches!(
            geo.topology,
            crate::core::geo::Topology::Mesh { left_handed: true, .. }
        ));
        // The MeshData view still has its UVs per triangle corner.
        assert_eq!(card.mesh.uvs.len(), 6);
    }

    #[test]
    fn a_missing_file_is_an_error_and_loads_are_cached() {
        assert!(load_cached("/nowhere/at/all.usda", false).is_err());
        let path = write("cached.usda", &format!("#usda 1.0\ndef Mesh \"m\" {{\n{QUAD}}}\n"));
        let a = load_cached(path.to_str().unwrap(), false).unwrap();
        let b = load_cached(path.to_str().unwrap(), false).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
    }

    #[test]
    fn references_and_variants_are_composed() {
        write(
            "wheel.usda",
            &format!(
                r#"#usda 1.0
(
    defaultPrim = "wheel"
)
def Xform "wheel" (
    variantSets = "size"
    variants = {{ string size = "big" }}
)
{{
    variantSet "size" = {{
        "big" {{
            def Mesh "tyre" {{
                double3 xformOp:translate = (0, 5, 0)
                uniform token[] xformOpOrder = ["xformOp:translate"]
{QUAD}            }}
        }}
        "small" {{
            def Mesh "tyre" {{
{QUAD}            }}
        }}
    }}
}}
"#
            ),
        );
        let path = write(
            "car.usda",
            r#"#usda 1.0
def Xform "car" {
    def "front" (
        references = @./wheel.usda@
    )
    {
    }
}
"#,
        );
        let scene = load(&path).unwrap();
        // Composed, not the root layer alone.
        assert!(
            !scene.notes.iter().any(|n| n.contains("root layer only")),
            "{:?}",
            scene.notes
        );
        assert_eq!(scene.meshes.len(), 1, "{:?}", scene.notes);
        assert_eq!(scene.meshes[0].path, "/car/front/tyre");
        // The selected variant, "big", moved up by 5.
        assert!((bounds(&world(&scene.meshes[0])).0.y - 5.0).abs() < 1e-4);
        // The stage hierarchy holds the referenced prims.
        assert!(scene
            .tree
            .nodes
            .iter()
            .any(|n| n.path == "/car/front/tyre" && n.depth == 3));
        // The variant set is listed on the prim holding it, names only.
        let front = scene.tree.node("/car/front").unwrap();
        assert_eq!(
            front.variants,
            vec![xms_scene::VariantSet {
                name: "size".into(),
                variants: vec!["big".into(), "small".into()],
                selection: "big".into(),
            }]
        );
        assert!(scene.tree.node("/car").unwrap().variants.is_empty());
    }
}
