//! Writing what a scene network changed as a USD override layer.
//!
//! The layer sublayers the file each stage was read from (or, for a stage Load
//! USD referenced or payloaded, writes that arc on its prim) and holds only
//! opinions over it: `over` prims with the attributes that changed. Opened on
//! its own (in usdview, rray, Imago), it composes to what Imago shows. What
//! changed comes from `crate::edits`: attributes no longer shared with the
//! loaded source.
//!
//! - Moved prims get their own transform again (`xformOp:transform`), so they
//!   keep following their parents.
//! - Changed geometry writes the changed attributes: `points` (and `extent`),
//!   topology, normals, widths, and primvars with their interpolation and
//!   indices. Attributes a prim lost are blocked (`None`).
//! - Geometry that can no longer be traced to its source (several prims merged
//!   into one) is written whole, in the prim's own space.
//! - Pruned prims are deactivated (`active = false`).
//! - Prims that did not come from a stage are written as new prims (`def`).
//! - Material binding and purpose changes are written as such. Materials
//!   Material Binding put in the scene are written as `def Material`s with
//!   their shaders, under `def Scope` parents.
//! - Lights the Light operator made are written as `def DomeLight`,
//!   `def RectLight`… with their transform and every UsdLux value; a file's
//!   light that moved, as its new transform.
//! - Render prims the render operators made are written as
//!   `def RenderSettings`, `def RenderProduct` and `def RenderVar` under
//!   `def Scope` parents (an `over` where the prim is a file's), and the layer
//!   names its RenderSettings prim (`renderSettingsPrimPath`).
//!
//! Prims inside a native instance cannot carry opinions in USD (instance
//! proxies are read-only): their edits are reported, not written. A point
//! instancer's prototypes take them as any prim, every copy changing.
//!
//! Every layer states the scene's up axis, unit and rate (File > Settings >
//! Scene). Its stages are sublayered strongest first, as a later input of a
//! Merge is stronger; each is put where Imago shows it, in the scene's axes
//! and unit, by a transform before its root prims' own
//! (`xformOp:transform:toScene`): USD corrects neither across a sublayer or a
//! reference. USD retimes a stage of another rate itself, as Imago reads it.
//!
//! Values are written at the current frame, as single values.

use crate::core::geo_mesh::GeoMesh;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::{DMat4, Mat4};

use crate::core::geo::{Attr, Column, Context, Geo, Role, Topology, NORMALS, POINTS, WIDTHS};
use crate::core::properties::{is_below, written, Opinions, Value, Written};
use crate::edits::{edit_set, PrimEdit};
use crate::node_graph::SceneRange;
use crate::types::{CurveBasis, CurveWrap, Placement, Prim, Purpose};
use crate::usd_scene::{StageNode, StageTree};

/// The last result of each Write USD node, for its properties panel.
static LAST: std::sync::Mutex<Vec<(crate::types::NodeId, Result<WriteReport, String>)>> =
    std::sync::Mutex::new(Vec::new());

pub fn remember(node: crate::types::NodeId, result: Result<WriteReport, String>) {
    let mut last = LAST.lock().unwrap();
    last.retain(|(n, _)| *n != node);
    last.push((node, result));
}

pub fn last(node: crate::types::NodeId) -> Option<Result<WriteReport, String>> {
    LAST.lock()
        .unwrap()
        .iter()
        .find(|(n, _)| *n == node)
        .map(|(_, r)| r.clone())
}

/// What a write did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WriteReport {
    /// Prims with opinions over their stage.
    pub changed: usize,
    /// Prims deactivated.
    pub deactivated: usize,
    /// Prims written as new.
    pub added: usize,
    /// Stages written as a reference or a payload on a prim.
    pub referenced: usize,
    /// Edits that could not be written, and why.
    pub skipped: Vec<String>,
    /// The frames written as time samples (0 or 1: single values).
    pub frames: usize,
    /// What was written otherwise than the stages say, and why: a stage of
    /// another rate than the scene's, one in two stages.
    pub notes: Vec<String>,
}

impl WriteReport {
    /// Counted with `r`, its notes said with `prefix`.
    fn add(&mut self, r: WriteReport, prefix: &str) {
        self.changed += r.changed;
        self.deactivated += r.deactivated;
        self.added += r.added;
        self.referenced += r.referenced;
        self.skipped
            .extend(r.skipped.into_iter().map(|s| format!("{prefix}{s}")));
        self.notes.extend(r.notes);
    }
}

/// Write the override layer for these primitives of `scene` to `out`.
pub fn write_override(prims: &[Prim], out: &Path, scene: &SceneRange) -> Result<WriteReport, String> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let (text, report) = override_layer(prims, out, scene)?;
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(report)
}

/// The override layer as text, for a layer to be written at `out` (paths to the
/// sources are relative to it).
pub fn override_layer(prims: &[Prim], out: &Path, scene: &SceneRange) -> Result<(String, WriteReport), String> {
    let (root, header, report) = specs(prims, out, None, scene);
    Ok(finish(&header, root, None, report))
}

/// The layer's text, its names and paths made valid USD first: whatever a
/// primitive came from (an FBX, a Python script), what is written opens.
/// Prim names that aren't USD names are made so (unique among their
/// siblings), and the relationships and connections to them follow; a
/// relationship or connection to a path that isn't a USD path is left out.
/// Each said in the report's notes.
fn finish(header: &Header, mut root: Spec, time: Option<(f64, f64)>, mut report: WriteReport) -> (String, WriteReport) {
    let mut renames = vec![];
    valid_names(&mut root, "", &mut renames);
    for (old, new) in &renames {
        report.notes.push(format!("{old}: not a USD name, written as {new}"));
    }
    valid_targets(&mut root, "", &renames, &mut report.notes);
    (header.text(&root, time), report)
}

/// A USD identifier: a letter or `_`, then letters, digits and `_`.
fn identifier(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_') && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

/// A property name USD takes: identifiers joined by `:`, each part made one.
fn prop_name(name: &str) -> String {
    if name.split(':').all(identifier) {
        return name.to_string();
    }
    name.split(':')
        .map(|p| crate::core::material::prim_name(if p.is_empty() { "_" } else { p }))
        .collect::<Vec<_>>()
        .join(":")
}

fn valid_names(spec: &mut Spec, path: &str, renames: &mut Vec<(String, String)>) {
    let bad: Vec<String> = spec.children.keys().filter(|k| !identifier(k)).cloned().collect();
    for k in bad {
        let base = crate::core::material::prim_name(&k);
        let (mut new, mut i) = (base.clone(), 2);
        while spec.children.contains_key(&new) {
            new = format!("{base}_{i}");
            i += 1;
        }
        let child = spec.children.remove(&k).unwrap_or_default();
        spec.children.insert(new.clone(), child);
        renames.push((format!("{path}/{k}"), format!("{path}/{new}")));
    }
    for (k, c) in spec.children.iter_mut() {
        valid_names(c, &format!("{path}/{k}"), renames);
    }
    for (_, vs) in spec.variant_sets.iter_mut() {
        for (_, v) in vs.iter_mut() {
            valid_names(v, path, renames);
        }
    }
}

/// A target USD takes: a prim path, absolute, of identifiers, and maybe a
/// property (`.outputs:surface`).
fn valid_target(t: &str) -> bool {
    let (prim, prop) = match t.find('.') {
        Some(i) => (&t[..i], Some(&t[i + 1..])),
        None => (t, None),
    };
    prim.len() > 1
        && prim.starts_with('/')
        && prim[1..].split('/').all(identifier)
        && prop.is_none_or(|p| p.split(':').all(identifier))
}

fn valid_targets(spec: &mut Spec, path: &str, renames: &[(String, String)], notes: &mut Vec<String>) {
    spec.lines.retain_mut(|l| {
        let targets = l.starts_with("rel ") || l.contains(" rel ") || l.contains(".connect = ");
        if !targets || !l.contains('<') {
            return true;
        }
        let mut out = String::with_capacity(l.len());
        let mut rest = l.as_str();
        while let Some(a) = rest.find('<') {
            let Some(b) = rest[a..].find('>') else { break };
            let mut t = rest[a + 1..a + b].to_string();
            for (old, new) in renames {
                if t == *old || t.starts_with(&format!("{old}/")) || t.starts_with(&format!("{old}.")) {
                    t = format!("{new}{}", &t[old.len()..]);
                }
            }
            if !valid_target(&t) {
                let name = l.split('=').next().unwrap_or(l).trim();
                notes.push(format!(
                    "{}: `{name}` left out: <{t}> isn't a USD path",
                    if path.is_empty() { "/" } else { path }
                ));
                return false;
            }
            out.push_str(&rest[..a]);
            out.push('<');
            out.push_str(&t);
            out.push('>');
            rest = &rest[a + b + 1..];
        }
        out.push_str(rest);
        *l = out;
        true
    });
    for (k, c) in spec.children.iter_mut() {
        valid_targets(c, &format!("{path}/{k}"), renames, notes);
    }
    for (_, vs) in spec.variant_sets.iter_mut() {
        for (_, v) in vs.iter_mut() {
            valid_targets(v, path, renames, notes);
        }
    }
}

/// What the layer says about itself, before its prims.
struct Header {
    default_prim: Option<String>,
    render_settings: Option<String>,
    /// The scene's up axis and unit.
    up_axis: &'static str,
    meters_per_unit: f64,
    /// The scene's frames a second: USD scales a stage's time of another
    /// rate to it.
    rate: f64,
    /// Strongest first.
    sublayers: Vec<String>,
}

impl Header {
    /// The layer: this header, the frames it spans (`time`: first, last)
    /// when it has time samples, then the prims.
    fn text(&self, root: &Spec, time: Option<(f64, f64)>) -> String {
        let mut text = String::from("#usda 1.0\n(\n    doc = \"Imago override layer\"\n");
        if let Some(name) = &self.default_prim {
            let _ = writeln!(text, "    defaultPrim = \"{name}\"");
        }
        if let Some((start, end)) = time {
            let _ = writeln!(text, "    startTimeCode = {}", num64(start));
            let _ = writeln!(text, "    endTimeCode = {}", num64(end));
        }
        let _ = writeln!(text, "    timeCodesPerSecond = {}", num64(self.rate));
        let _ = writeln!(text, "    framesPerSecond = {}", num64(self.rate));
        // The RenderSettings prim a renderer uses when told none: the one
        // Render Commons made.
        if let Some(path) = &self.render_settings {
            let _ = writeln!(text, "    renderSettingsPrimPath = \"{path}\"");
        }
        let _ = writeln!(text, "    metersPerUnit = {}", num64(self.meters_per_unit));
        let _ = writeln!(text, "    upAxis = \"{}\"", self.up_axis);
        if !self.sublayers.is_empty() {
            let _ = writeln!(
                text,
                "    subLayers = [\n        {}\n    ]",
                self.sublayers.join(",\n        ")
            );
        }
        text.push_str(")\n");
        for (name, child) in &root.children {
            text.push('\n');
            child.write(&mut text, name, 0);
        }
        text
    }
}

/// The edits of every frame put together, by stage (`tree_key`) and prim
/// path: each edit written at every frame, as time samples, once any frame has
/// it.
type Wide = BTreeMap<(String, String), PrimEdit>;

/// A stage the same across frames (each frame's is a tree of its own): its
/// file and where an arc puts it.
fn tree_key(t: &StageTree) -> String {
    format!(
        "{}|{}",
        t.source.display(),
        t.arc.as_ref().map_or("", |a| a.at.as_str())
    )
}

/// Each stage of `prims` once, strongest first: a stage is as strong as the
/// last of its primitives, since what comes later in a list is stronger (a
/// later input of a Merge, `merge_prims`).
fn trees_of(prims: &[Prim]) -> Vec<Arc<StageTree>> {
    let mut trees: Vec<Arc<StageTree>> = vec![];
    for p in prims.iter().rev() {
        if let Some(t) = &p.stage {
            if !trees.iter().any(|x| Arc::ptr_eq(x, t)) {
                trees.push(t.clone());
            }
        }
    }
    trees
}

/// Edit `e` of prim `p` at one frame, with what other frames edited (`u`):
/// its transform, binding, purpose, topology and attributes written too.
fn widened(mut e: PrimEdit, u: &PrimEdit, p: &Prim) -> PrimEdit {
    if u.place.is_some() && p.instanced_by.is_none() {
        e.place = Some(p.place.clone());
    }
    if u.material.is_some() {
        e.material = Some(p.material.clone());
    }
    if u.purpose.is_some() {
        e.purpose = Some(p.purpose);
    }
    e.topology |= u.topology;
    e.replaced |= u.replaced;
    let has = |ctx: Context, name: &str| p.geo.as_ref().is_some_and(|g| g.attr(ctx, name).is_some());
    for (ctx, name) in u.attrs.iter().chain(&u.removed) {
        if e.attrs.contains(&(*ctx, name.clone())) || e.removed.contains(&(*ctx, name.clone())) {
            continue;
        }
        if has(*ctx, name) {
            e.attrs.push((*ctx, name.clone()));
        } else {
            e.removed.push((*ctx, name.clone()));
        }
    }
    e
}

/// The layer's prims, its header and what was written, for `prims` of `scene`
/// at one frame; with `wide`, each prim edited at any frame written as if
/// edited at this one too.
fn specs(prims: &[Prim], out: &Path, wide: Option<&Wide>, scene: &SceneRange) -> (Spec, Header, WriteReport) {
    specs_in(prims, out, wide, &[], scene)
}

/// `specs`, of the layer itself, or of a variant's prims (`outside`: the
/// stages outside the variant), written at their paths in the scene.
fn specs_in(
    all: &[Prim],
    out: &Path,
    wide: Option<&Wide>,
    outside: &[Arc<StageTree>],
    scene: &SceneRange,
) -> (Spec, Header, WriteReport) {
    // The variant sets Create made, each with the prims of its variant shown:
    // written as the set, its variants inside it, not as prims of their own.
    let mut variant_sets: Vec<(crate::core::variant::MadeSet, Vec<&Prim>)> = vec![];
    let mut prims: Vec<Prim> = vec![];
    for p in all {
        match crate::core::variant::made_set_of(p) {
            Some(m) => match variant_sets.iter_mut().find(|(s, _)| *s == m) {
                Some((_, shown)) => shown.push(p),
                None => variant_sets.push((m, vec![p])),
            },
            None => prims.push(p.clone()),
        }
    }
    let prims = prims.as_slice();
    // Each stage once.
    let trees = trees_of(prims);
    let mut root = Spec::default();
    let mut report = WriteReport::default();
    // The stages the layer sublayers: their files at their own paths. The
    // others come in by a reference or a payload on a prim.
    let sublayered: Vec<&Arc<StageTree>> = trees.iter().filter(|t| t.arc.is_none()).collect();
    // A placement in Imago is, in the layer, this matrix's inverse times it.
    let layer_root = scene.axes();
    // The stages a prim's parent can be in: this layer's, and those outside a
    // variant.
    let all_trees: Vec<Arc<StageTree>> = trees.iter().chain(outside).cloned().collect();
    // A prim a file has (not one Reparent made above what it moved).
    let in_file = |t: &StageTree, path: &str| t.node(path).is_some() && !t.made.contains(path);
    let in_a_sublayer = |path: &str| sublayered.iter().any(|t| in_file(t, path));
    let dir = out.parent().unwrap_or(Path::new("."));
    // A prim's transform is relative to its parent: where a stage has it (it
    // can be a file's prim, or under one; in the layer, every stage is where
    // Imago shows it), else the layer's axes.
    let frame_of = |path: &str| {
        crate::core::properties::parents(path)
            .pop()
            .and_then(|a| {
                all_trees
                    .iter()
                    .find(|t| t.node(&a).is_some())
                    .map(|t| t.world(&a, true).as_mat4())
            })
            .unwrap_or(layer_root)
    };

    for tree in &trees {
        stage_notes(&mut report, tree, prims, scene);
        if let Some(arc) = &tree.arc {
            arc_prim(&mut root, tree, arc, dir, &in_a_sublayer);
            report.referenced += 1;
        }
        // Reparent, Rename: each prim of the file moved is a reference to it
        // at its new path, deactivated at the old one (Duplicate's copies
        // leave it); the prims made above are Xforms.
        for path in &tree.made {
            let spec = root.at(path);
            if spec.def.is_none() && !in_a_sublayer(path) {
                spec.def = Some("Xform");
            }
        }
        for m in tree.moves.iter().filter(|m| m.from != m.to) {
            if !m.copy {
                root.at(&m.from).meta.push("active = false".into());
            }
            let spec = root.at(&m.to);
            spec.def = Some("");
            spec.meta.push(format!(
                "prepend {} = @{}@<{}>",
                if tree.arc.as_ref().is_some_and(|a| a.payload) {
                    "payload"
                } else {
                    "references"
                },
                relative(&tree.source, dir).display(),
                m.file
            ));
            report.referenced += 1;
        }
        // Variant: the variants chosen, on the prims holding the sets.
        for (file, sets) in &tree.variants {
            let at = match &tree.arc {
                Some(a) => a.place(file),
                None => Some(file.clone()),
            };
            if let Some(at) = at {
                root.at(&at).meta.push(crate::usd_scene::variants_metadata(sets));
                report.changed += 1;
            }
        }
        let nodes: BTreeMap<&str, &StageNode> = tree.nodes.iter().map(|n| (n.path.as_str(), n)).collect();
        let set = edit_set(prims, tree);
        let by_path: BTreeMap<&str, &Prim> = prims
            .iter()
            .filter(|p| p.stage.as_ref().is_some_and(|t| Arc::ptr_eq(t, tree)))
            .map(|p| (p.path.as_str(), p))
            .collect();

        // Across frames: every prim of the stage any frame edited.
        let edits: Vec<PrimEdit> = match wide {
            None => set.prims.clone(),
            Some(w) => {
                let key = tree_key(tree);
                w.range((key.clone(), String::new())..)
                    .take_while(|((k, _), _)| *k == key)
                    .filter_map(|((_, path), u)| {
                        let p = by_path.get(path.as_str())?;
                        let e = set.prims.iter().find(|e| e.path == *path).cloned().unwrap_or(PrimEdit {
                            path: path.clone(),
                            ..Default::default()
                        });
                        Some(widened(e, u, p))
                    })
                    .collect()
            }
        };
        for e in &edits {
            let (Some(p), Some(node)) = (by_path.get(e.path.as_str()), nodes.get(e.path.as_str())) else {
                continue;
            };
            if let Some(why) = read_only(node) {
                report.skipped.push(format!("{}: {why}", e.path));
                continue;
            }
            let spec = root.at(&e.path);
            let had = spec.lines.len() + spec.meta.len();
            prim_opinions(spec, p, e, node, tree);
            // A placement edit that leaves its own transform as it was (what
            // moved is above it) writes nothing.
            if spec.lines.len() + spec.meta.len() > had {
                report.changed += 1;
            }
        }
        for path in &set.removed {
            if let Some(why) = nodes.get(path.as_str()).and_then(|n| read_only(n)) {
                report.skipped.push(format!("{path}: removed, but {why}"));
                continue;
            }
            root.at(path).meta.push("active = false".into());
            report.deactivated += 1;
        }
        for path in &set.added {
            if let Some(p) = by_path.get(path.as_str()) {
                new_prim(root.at(path), p, frame_of(path));
                report.added += 1;
            }
        }
        // Values set on prims without geometry (groups, cameras, lights).
        for (path, o) in &set.opinions {
            if let Some(why) = nodes.get(path.as_str()).and_then(|n| read_only(n)) {
                report.skipped.push(format!("{path}: {why}"));
                continue;
            }
            opinions(
                root.at(path),
                o,
                nodes.get(path.as_str()).is_some_and(|n| n.reset_xform),
            );
            report.changed += 1;
        }
    }
    // Each stage where Imago shows it, in the scene's axes and unit: the
    // correction from its own put before the transforms of its root prims,
    // or of the prim its arc brings in. A root prim a stronger stage has too
    // is as that one puts it.
    let fix_of = |t: &StageTree| layer_root.as_dmat4().inverse() * t.root.as_dmat4();
    for (i, tree) in trees.iter().enumerate() {
        let fix = fix_of(tree);
        let tops: Vec<&StageNode> = match &tree.arc {
            Some(arc) => tree.node(&arc.at).into_iter().collect(),
            None => tree
                .nodes
                .iter()
                .filter(|n| n.depth == 1 && (!tree.made.contains(&n.path) || !in_a_sublayer(&n.path)))
                .collect(),
        };
        for n in tops {
            if let Some(stronger) = trees[..i].iter().find(|t| in_file(t, &n.path)) {
                if !fix_of(stronger).abs_diff_eq(fix, 1e-9) {
                    report.notes.push(format!(
                        "{}: in stages of other axes or units: where the strongest has it",
                        n.path
                    ));
                }
            } else if fix.abs_diff_eq(DMat4::IDENTITY, 1e-9) {
                // In the scene's axes and unit already.
            } else if let Some(why) = read_only(n) {
                report
                    .skipped
                    .push(format!("{}: not put in the scene's axes and unit: {why}", n.path));
            } else {
                to_scene(root.at(&n.path), &fix, n);
            }
        }
    }
    // Prims that came from no stage at all (shapes, meshes made by nodes,
    // materials), in the scene's axes and unit. Their parents are Xforms,
    // except where a stage already has a prim on that path; those with
    // materials alone below them (the Material Library Location) are Scopes.
    let in_a_stage = |path: &str| all_trees.iter().any(|t| in_file(t, path));
    // Values set on those Xforms, carried by each primitive below them.
    let mut above: BTreeMap<String, Opinions> = BTreeMap::new();
    let mut made: Vec<&Prim> = prims.iter().filter(|p| p.stage.is_none()).collect();
    made.sort_by_key(|p| p.shading.is_some() || p.render.is_some());
    // Point-instancer prototypes taken from files, as they were read: each a
    // reference to the file's prim at the prototype's root, not its geometry.
    let (referenced, whole) = referenced_prototypes(&made);
    for (root, why) in whole {
        report
            .notes
            .push(format!("{root}: a prototype from a file, written whole: {why}"));
    }
    let mut written: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for p in made {
        if let Some(f) = proto_file(p).filter(|f| referenced.contains(f.root.as_str())) {
            if written.insert(f.root.as_str()) {
                reference_prototype(root.at(&f.root), f, dir);
                report.added += 1;
                let segments: Vec<&str> = f.root.split('/').filter(|s| !s.is_empty()).collect();
                for n in 1..segments.len() {
                    let parent = format!("/{}", segments[..n].join("/"));
                    let spec = root.at(&parent);
                    if spec.def.is_none() && !in_a_stage(&parent) {
                        spec.def = Some("Xform");
                    }
                }
            }
            for (path, o) in p.above.iter() {
                above.entry(path.clone()).or_default().merge(o);
            }
            continue;
        }
        if p.path.is_empty() || !p.path.starts_with('/') || p.path == "/" {
            report.skipped.push(format!(
                "{}: not a primitive path",
                if p.path.is_empty() {
                    "(no path)"
                } else {
                    p.path.as_str()
                }
            ));
            continue;
        }
        new_prim(root.at(&p.path), p, frame_of(&p.path));
        // A prim made to hold collections where a stage has one: an `over`.
        if p.is_holder() && in_a_stage(&p.path) {
            root.at(&p.path).def = None;
        }
        // A render prim of a file, changed: an `over`.
        if p.render.as_ref().is_some_and(|r| r.over) {
            report.changed += 1;
        } else {
            report.added += 1;
        }
        let segments: Vec<&str> = p.path.split('/').filter(|s| !s.is_empty()).collect();
        for n in 1..segments.len() {
            let parent = format!("/{}", segments[..n].join("/"));
            let spec = root.at(&parent);
            if spec.def.is_none() && !in_a_stage(&parent) {
                spec.def = Some(if p.shading.is_some() || p.render.is_some() || p.is_holder() {
                    "Scope"
                } else {
                    "Xform"
                });
            }
        }
        for (path, o) in p.above.iter() {
            above.entry(path.clone()).or_default().merge(o);
        }
    }
    for (m, shown) in &variant_sets {
        report.add(
            variant_set(&mut root, &m.0, shown, out, wide, &all_trees, scene, &in_a_stage),
            "",
        );
        // Values set on the prim holding the set, and above it.
        for p in shown {
            for (path, o) in p.above.iter() {
                let inside = path
                    .strip_prefix(m.0.location.as_str())
                    .is_some_and(|r| r.starts_with('/'));
                if !inside {
                    above.entry(path.clone()).or_default().merge(o);
                }
            }
        }
    }
    for (path, o) in &above {
        opinions(root.at(path), o, false);
        report.changed += 1;
    }

    // The prim a reference to this layer gets when it names none: the first
    // stage's first root prim, else the first prim made here (Imago does not
    // read the stage's own defaultPrim yet).
    let prims = all;
    let default_prim = sublayered
        .iter()
        .flat_map(|t| t.nodes.iter())
        .find(|n| n.depth == 1)
        .map(|n| n.name.clone())
        .or_else(|| {
            trees
                .iter()
                .find_map(|t| t.arc.as_ref())
                .and_then(|a| a.at.split('/').find(|s| !s.is_empty()).map(str::to_string))
        })
        .or_else(|| {
            prims
                .iter()
                .filter(|p| p.stage.is_none())
                .find_map(|p| p.path.split('/').find(|s| !s.is_empty()).map(str::to_string))
        });

    // The stages' files as sublayers, strongest first, under the scene's axis,
    // unit and rate (stage metadata only comes from the root layer).
    let header = Header {
        default_prim,
        render_settings: crate::core::render::layer_settings(prims),
        up_axis: scene.up_axis.token(),
        meters_per_unit: scene.meters_per_unit,
        rate: scene.fps(),
        // A stack (Load USDs in line): its files, strongest first.
        sublayers: sublayered
            .iter()
            .flat_map(|t| std::iter::once(&t.source).chain(t.under.iter()))
            .map(|f| format!("@{}@", relative(f, dir).display()))
            .collect(),
    };
    // Collections, on the prims holding them: each one's API schema and its
    // properties (an `over` on a prim of a stage).
    for p in prims {
        let Some(cs) = &p.collections else { continue };
        let spec = root.at(&p.path);
        for c in cs.iter() {
            api_schema(spec, &crate::core::collections::api(c));
            let decl = |l: &str| l.split(" = ").next().unwrap_or("").to_string();
            let lines = crate::core::collections::usda_lines(c);
            spec.lines.retain(|l| !lines.iter().any(|n| decl(n) == decl(l)));
            spec.lines.extend(lines);
        }
        if p.stage.is_some() {
            report.changed += 1;
        }
    }
    root.prune();
    (root, header, report)
}

/// An API schema applied to a prim: added to its `prepend apiSchemas`.
fn api_schema(spec: &mut Spec, name: &str) {
    const START: &str = "prepend apiSchemas = [";
    let quoted = format!("\"{name}\"");
    match spec.meta.iter_mut().find(|m| m.starts_with(START)) {
        Some(m) if m.contains(&quoted) => {}
        Some(m) => {
            let inner = m[START.len()..].trim_end_matches(']').to_string();
            *m = format!("{START}{inner}, {quoted}]");
        }
        None => spec.meta.push(format!("{START}{quoted}]")),
    }
}

/// The frames from `start` to `end` (both included when the step lands on
/// it), `step` apart (a step of nothing is 1).
pub fn frame_list(start: f64, end: f64, step: f64) -> Vec<f64> {
    let step = if step > 1e-6 { step } else { 1.0 };
    if end < start {
        return vec![];
    }
    let n = (((end - start) / step) + 1e-9).floor() as usize;
    (0..=n.min(100_000)).map(|k| start + k as f64 * step).collect()
}

/// Write the override layer for the primitives at each of `frames` (each its
/// time code and what arrives then) of `scene` to `out`: what changes from
/// frame to frame as time samples, at the scene's rate. One frame: as
/// `write_override`.
pub fn write_frames(frames: &[(f64, Vec<Prim>)], out: &Path, scene: &SceneRange) -> Result<WriteReport, String> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let (text, report) = frames_layer(frames, out, scene)?;
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(report)
}

/// The override layer of `frames` as text (see `write_frames`).
pub fn frames_layer(
    frames: &[(f64, Vec<Prim>)],
    out: &Path,
    scene: &SceneRange,
) -> Result<(String, WriteReport), String> {
    let (root, header, report, time) = layer_specs(frames, out, scene)?;
    Ok(finish(&header, root, time, report))
}

/// The layer of `frames`, before it is text: its prims, its header, what was
/// written, and the frames it spans when it has time samples.
fn layer_specs(
    frames: &[(f64, Vec<Prim>)],
    out: &Path,
    scene: &SceneRange,
) -> Result<(Spec, Header, WriteReport, Option<(f64, f64)>), String> {
    match frames {
        [] => return Err("No frames to write".into()),
        [(_, prims)] => {
            let (root, header, report) = specs(prims, out, None, scene);
            return Ok((root, header, report, None));
        }
        _ => {}
    }
    // What any frame edits, by stage and prim, is written at every frame.
    let mut wide: Wide = BTreeMap::new();
    for (_, prims) in frames {
        for tree in trees_of(prims) {
            let key = tree_key(&tree);
            for e in edit_set(prims, &tree).prims {
                let u = wide.entry((key.clone(), e.path.clone())).or_insert_with(|| PrimEdit {
                    path: e.path.clone(),
                    ..Default::default()
                });
                if e.place.is_some() {
                    u.place = e.place.clone();
                }
                if e.material.is_some() {
                    u.material = e.material.clone();
                }
                if e.purpose.is_some() {
                    u.purpose = e.purpose;
                }
                u.topology |= e.topology;
                u.replaced |= e.replaced;
                for a in e.attrs.iter().chain(&e.removed) {
                    if !u.attrs.contains(a) {
                        u.attrs.push(a.clone());
                    }
                }
            }
        }
    }
    let made: Vec<(f64, Spec, Header, WriteReport)> = frames
        .iter()
        .map(|(f, prims)| {
            let (root, header, report) = specs(prims, out, Some(&wide), scene);
            (*f, root, header, report)
        })
        .collect();
    let mut report = made[0].3.clone();
    for (_, _, _, r) in &made[1..] {
        for s in &r.skipped {
            if !report.skipped.contains(s) {
                report.skipped.push(s.clone());
            }
        }
        for n in &r.notes {
            if !report.notes.contains(n) {
                report.notes.push(n.clone());
            }
        }
        report.changed = report.changed.max(r.changed);
        report.deactivated = report.deactivated.max(r.deactivated);
        report.added = report.added.max(r.added);
    }
    let at: Vec<(f64, &Spec)> = made.iter().map(|(f, root, _, _)| (*f, root)).collect();
    let mut notes = vec![];
    let root = merged(&at, "", &mut notes);
    for n in notes {
        if !report.skipped.contains(&n) {
            report.skipped.push(n);
        }
    }
    report.frames = frames.len();
    let (first, last) = (frames[0].0, frames[frames.len() - 1].0);
    let header = made.into_iter().next().map(|m| m.2).expect("frames");
    Ok((root, header, report, Some((first, last))))
}

/// Write the layer of `frames` over the layers of `bases` (see
/// `frames_layer_above`) to `out`.
pub fn write_frames_above(
    frames: &[(f64, Vec<Prim>)],
    bases: &[Vec<(f64, Vec<Prim>)>],
    out: &Path,
    scene: &SceneRange,
) -> Result<WriteReport, String> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let (text, report) = frames_layer_above(frames, bases, out, scene)?;
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(report)
}

/// The layer of `frames` over the layers of `bases`, each what a Layer Break
/// gives at the same frames, as Solaris' Layer Break: only what it says that
/// they do not. Their sublayers are stripped (the layer is to be composed over
/// theirs), and prims they have that no longer arrive are deactivated. Each
/// is compared with its frames merged, so a value is left out only when it is
/// the same at every frame.
pub fn frames_layer_above(
    frames: &[(f64, Vec<Prim>)],
    bases: &[Vec<(f64, Vec<Prim>)>],
    out: &Path,
    scene: &SceneRange,
) -> Result<(String, WriteReport), String> {
    let (mut root, mut header, mut report, time) = layer_specs(frames, out, scene)?;
    let now: std::collections::HashSet<&str> = frames
        .iter()
        .flat_map(|(_, prims)| prims.iter().map(|p| p.path.as_str()))
        .collect();
    let mut gone: Vec<&str> = vec![];
    for base in bases {
        let Ok((under, above, _, _)) = layer_specs(base, out, scene) else {
            continue;
        };
        root.subtract(&under);
        header.sublayers.retain(|l| !above.sublayers.contains(l));
        if header.render_settings == above.render_settings {
            header.render_settings = None;
        }
        gone.extend(
            base.iter()
                .flat_map(|(_, prims)| prims.iter().map(|p| p.path.as_str()))
                .filter(|p| p.starts_with('/') && !now.contains(p)),
        );
    }
    gone.sort_unstable();
    gone.dedup();
    // The highest of them: what is below goes with it.
    let tops: Vec<&str> = gone
        .iter()
        .copied()
        .filter(|p| !gone.iter().any(|g| g != p && is_below(p, g)))
        .collect();
    for path in tops {
        let spec = root.at(path);
        if !spec.meta.iter().any(|m| m == "active = false") {
            spec.meta.push("active = false".into());
        }
    }
    root.prune();
    let (changed, deactivated, added, referenced) = root.tally();
    report.changed = changed;
    report.deactivated = deactivated;
    report.added = added;
    report.referenced = referenced;
    report.notes.push(format!(
        "Layer Break: only what is below {} written; the stages' files above {} are not sublayered",
        if bases.len() == 1 { "it" } else { "them" },
        if bases.len() == 1 { "it" } else { "them" },
    ));
    Ok(finish(&header, root, time, report))
}

/// A line of a prim spec as its declaration, its value and the metadata after
/// it (`float3[] primvars:c`, `[(1, 0, 0)]`, ` (\n interpolation = …\n)`).
fn split_line(line: &str) -> Option<(&str, &str, &str)> {
    let (decl, rest) = line.split_once(" = ")?;
    Some(match rest.rfind(" (\n") {
        Some(i) => (decl, &rest[..i], &rest[i..]),
        None => (decl, rest, ""),
    })
}

/// Whether USD can give a value of this declaration time samples: not a
/// relationship, nor a `uniform` attribute.
fn sampleable(decl: &str) -> bool {
    !decl.starts_with("rel ") && !decl.starts_with("uniform ") && !decl.starts_with("prepend ")
}

/// The prim specs of several frames (each its time code and its spec at
/// `path`) as one: a value the same at every frame once, others as time
/// samples. What USD cannot animate yet changed is said in `notes`.
fn merged(frames: &[(f64, &Spec)], path: &str, notes: &mut Vec<String>) -> Spec {
    let mut out = Spec {
        def: frames.iter().find_map(|(_, s)| s.def),
        ..Default::default()
    };
    for (_, s) in frames {
        for m in &s.meta {
            if !out.meta.contains(m) {
                out.meta.push(m.clone());
            }
        }
        // Metadata has no time samples: the first frame's.
        for (k, v) in &s.custom {
            out.custom.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    // Each declaration's value at each frame, in the order first written.
    let mut order: Vec<String> = vec![];
    let mut values: BTreeMap<String, (String, Vec<Option<String>>)> = BTreeMap::new();
    for (k, (_, s)) in frames.iter().enumerate() {
        for line in &s.lines {
            match split_line(line) {
                Some((decl, value, meta)) => {
                    let entry = values.entry(decl.to_string()).or_insert_with(|| {
                        order.push(decl.to_string());
                        (meta.to_string(), vec![None; frames.len()])
                    });
                    entry.1[k] = Some(value.to_string());
                }
                None if !out.lines.contains(line) => out.lines.push(line.clone()),
                None => {}
            }
        }
    }
    for decl in order {
        let (meta, at) = &values[&decl];
        let present: Vec<&String> = at.iter().flatten().collect();
        let same = present.len() == frames.len() && present.windows(2).all(|w| w[0] == w[1]);
        if same || !sampleable(&decl) {
            if !same {
                notes.push(format!(
                    "{path}: {decl} changes from frame to frame, which USD cannot animate: written as at the first frame"
                ));
            }
            out.lines.push(format!("{decl} = {}{meta}", present[0]));
            continue;
        }
        // A frame without it: a prim's transform is identity there; else the
        // nearest frame's value.
        let filled: Vec<String> = (0..at.len())
            .map(|k| match &at[k] {
                Some(v) => v.clone(),
                None if decl.ends_with("xformOp:transform") => matrix(&DMat4::IDENTITY),
                None => (0..at.len())
                    .filter_map(|j| at[j].as_ref().map(|v| (j.abs_diff(k), v)))
                    .min_by_key(|(d, _)| *d)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default(),
            })
            .collect();
        if !meta.is_empty() {
            out.lines.push(format!("{decl}{meta}"));
        }
        let samples: Vec<String> = frames
            .iter()
            .zip(&filled)
            .map(|((f, _), v)| format!("    {}: {v},", num64(*f)))
            .collect();
        out.lines
            .push(format!("{decl}.timeSamples = {{\n{}\n}}", samples.join("\n")));
    }
    // Children, by name, from the frames that have them.
    let mut names: Vec<&String> = vec![];
    for (_, s) in frames {
        for n in s.children.keys() {
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    for name in names {
        let of: Vec<(f64, &Spec)> = frames
            .iter()
            .filter_map(|(f, s)| s.children.get(name).map(|c| (*f, c)))
            .collect();
        let child = merged(&of, &format!("{path}/{name}"), notes);
        out.children.insert(name.clone(), child);
    }
    // Variant sets, each variant merged from the frames that have it.
    for (_, s) in frames {
        for (set, variants) in &s.variant_sets {
            if out.variant_sets.iter().any(|(n, _)| n == set) {
                continue;
            }
            let merged_variants = variants
                .iter()
                .map(|(name, _)| {
                    let of: Vec<(f64, &Spec)> = frames
                        .iter()
                        .filter_map(|(f, s)| {
                            let (_, vs) = s.variant_sets.iter().find(|(n, _)| n == set)?;
                            vs.iter().find(|(n, _)| n == name).map(|(_, v)| (*f, v))
                        })
                        .collect();
                    (name.clone(), merged(&of, &format!("{path}{{{set}={name}}}"), notes))
                })
                .collect();
            out.variant_sets.push((set.clone(), merged_variants));
        }
    }
    out
}

/// The prim a referenced or payloaded stage is at: `def` with no type (the
/// file's prim gives it one) and the arc to the file's prim. Its parents are
/// Xforms, unless a sublayered stage has them.
fn arc_prim(
    root: &mut Spec,
    tree: &StageTree,
    arc: &crate::usd_scene::StageArc,
    dir: &Path,
    in_a_sublayer: &dyn Fn(&str) -> bool,
) {
    let segments: Vec<&str> = arc.at.split('/').filter(|s| !s.is_empty()).collect();
    for n in 1..segments.len() {
        let parent = format!("/{}", segments[..n].join("/"));
        let spec = root.at(&parent);
        if spec.def.is_none() && !in_a_sublayer(&parent) {
            spec.def = Some("Xform");
        }
    }
    let spec = root.at(&arc.at);
    if spec.def.is_none() && !in_a_sublayer(&arc.at) {
        spec.def = Some("");
    }
    let file = relative(&tree.source, dir);
    spec.meta.push(format!(
        "prepend {} = @{}@<{}>",
        if arc.payload { "payload" } else { "references" },
        file.display(),
        arc.prim
    ));
}

/// The transform put before a prim's own to have it in the scene's axes and
/// unit, where Imago shows it.
const TO_SCENE: &str = "xformOp:transform:toScene";

/// `fix` before the transforms of `node`, a stage's root prim (or the prim
/// its arc brings in): its op order written again with `TO_SCENE` first
/// (after a reset of the stack), so the file's own ops, animated or not, still
/// apply. The order is the one this layer has for it when an edit wrote one,
/// else the file's; a prim whose file's order was not read has its transform
/// as read put in with `fix`. Once: one that has it is left as it is.
fn to_scene(spec: &mut Spec, fix: &DMat4, node: &StageNode) {
    const ORDER: &str = "uniform token[] xformOpOrder = ";
    let written = spec.lines.iter().position(|l| l.starts_with(ORDER));
    let ops = match written {
        Some(i) => op_order(&spec.lines[i][ORDER.len()..]),
        None => node.ops.clone(),
    };
    if ops.iter().any(|o| o == TO_SCENE) {
        return;
    }
    let (value, ops) = if written.is_none() && ops.is_empty() && !node.local.abs_diff_eq(DMat4::IDENTITY, 1e-9) {
        let reset = node.reset_xform.then(|| "!resetXformStack!".to_string());
        (*fix * node.local, reset.into_iter().collect())
    } else {
        (*fix, ops)
    };
    let order = with_first(ops, TO_SCENE);
    if let Some(i) = written {
        spec.lines.remove(i);
    }
    spec.lines.push(format!("matrix4d {TO_SCENE} = {}", matrix(&value)));
    spec.lines
        .push(format!("{ORDER}{}", list(order.iter(), |o| format!("\"{o}\""))));
}

/// The ops of an `xformOpOrder` value (`["xformOp:translate", …]`).
fn op_order(value: &str) -> Vec<String> {
    value
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|o| o.trim().trim_matches('"').to_string())
        .filter(|o| !o.is_empty())
        .collect()
}

/// `op` first in an op order, after the stack's reset when it has one.
fn with_first(mut ops: Vec<String>, op: &str) -> Vec<String> {
    let at = usize::from(ops.first().is_some_and(|o| o == "!resetXformStack!"));
    ops.insert(at, op.to_string());
    ops
}

/// What a stage says otherwise than the scene, or has otherwise than Imago
/// shows it, in `report.notes`: its rate (USD retimes it to the scene's, as
/// Imago reads it), its axes and unit kept as authored, and its prims that a
/// stronger stage's primitive took the place of (USD composes them under it;
/// Imago shows the stronger one's alone).
fn stage_notes(report: &mut WriteReport, tree: &StageTree, prims: &[Prim], scene: &SceneRange) {
    let file = tree.source.file_name().map_or_else(
        || tree.source.display().to_string(),
        |f| f.to_string_lossy().into_owned(),
    );
    let fps = scene.fps();
    if let Some(rate) = tree.time_codes_per_second.filter(|r| (r - fps).abs() > 1e-6) {
        report.notes.push(format!(
            "{file}: {} time codes a second, the scene {}: retimed to the scene's by seconds, as USD does (its time code {} at frame {})",
            num64(rate),
            num64(fps),
            num64(rate),
            num64(fps)
        ));
    }
    let metres = tree.meters_per_unit.is_none_or(|u| (u - 1.0).abs() < 1e-9);
    if !tree.convert && (tree.up_axis == "Z" || !metres) {
        report.notes.push(format!(
            "{file}: not Y-up metres, kept as authored: written as Imago shows it (Load USD's Y-up metres turns it)"
        ));
    }
    let taken: Vec<&str> = prims
        .iter()
        .filter(|p| p.stage.as_deref().is_some_and(|t| !std::ptr::eq(t, tree)))
        .filter(|p| tree.node(&p.path).is_some() && !tree.made.contains(&p.path))
        .map(|p| p.path.as_str())
        .collect();
    if let Some(first) = taken.first() {
        let more = match taken.len() {
            1 => String::new(),
            n => format!(" and {} more", n - 1),
        };
        report.notes.push(format!(
            "{first}{more}: also in {file}, which USD composes under the stronger stage's: Imago shows only the stronger's"
        ));
    }
}

/// A variant set Create made, on its prim (an Xform where no stage has it):
/// the set, its selection and each variant, what it has below the prim: prims
/// made in Imago as new, stages by their arcs, with what was done to them. The
/// shown variant as it is now (`shown`, edited after the Variant too).
#[allow(clippy::too_many_arguments)]
fn variant_set(
    root: &mut Spec,
    m: &crate::core::variant::Made,
    shown: &[&Prim],
    out: &Path,
    wide: Option<&Wide>,
    outside: &[Arc<StageTree>],
    scene: &SceneRange,
    in_a_stage: &dyn Fn(&str) -> bool,
) -> WriteReport {
    for path in crate::core::properties::parents(&m.location)
        .into_iter()
        .chain([m.location.clone()])
    {
        let spec = root.at(&path);
        if spec.def.is_none() && !in_a_stage(&path) {
            spec.def = Some("Xform");
        }
    }
    let mut report = WriteReport::default();
    let mut variants = vec![];
    for (name, stored) in &m.variants {
        let prims: Vec<Prim> = if *name == m.selected {
            shown
                .iter()
                .map(|p| crate::core::variant::out_of_set(p, &m.location))
                .collect()
        } else {
            stored
                .iter()
                .map(|p| crate::core::variant::out_of_set(p, &m.location))
                .collect()
        };
        let (mut inner, _, r) = specs_in(&prims, out, wide, outside, scene);
        report.add(r, &format!("{name}: "));
        sublayered_in_variant(&mut inner, &prims, &m.location, out, outside, scene);
        let v = Spec {
            children: std::mem::take(&mut inner.at(&m.location).children),
            ..Default::default()
        };
        variants.push((name.clone(), v));
    }
    let spec = root.at(&m.location);
    spec.meta
        .push(format!("prepend variantSets = {}", crate::usd_scene::quoted(&m.set)));
    spec.meta.push(crate::usd_scene::variants_metadata(
        &[(m.set.clone(), m.selected.clone())].into_iter().collect(),
    ));
    spec.variant_sets.push((m.set.clone(), variants));
    report
}

/// A sublayered stage's prims in a variant, which can hold no sublayer: each
/// prim of it just below the set's prim (`location`) a reference to the
/// file's, placed where Imago shows it (the file's prims above it, and the
/// stage's axes, are not in the reference). What is below them, and their
/// edits, are `over`s as in any stage.
fn sublayered_in_variant(
    inner: &mut Spec,
    prims: &[Prim],
    location: &str,
    out: &Path,
    outside: &[Arc<StageTree>],
    scene: &SceneRange,
) {
    let dir = out.parent().unwrap_or(Path::new("."));
    let layer_root = scene.axes().as_dmat4();
    // Where the set's prim is in the layer: a stage's outside the variant, else
    // made by Imago (an Xform, its own transform none).
    let at = outside
        .iter()
        .find(|t| t.node(location).is_some())
        .map_or(DMat4::IDENTITY, |t| layer_root.inverse() * t.world(location, true));
    let mut trees: Vec<&Arc<StageTree>> = vec![];
    for t in prims
        .iter()
        .filter_map(|p| p.stage.as_ref())
        .filter(|t| t.arc.is_none())
    {
        if !trees.iter().any(|x| Arc::ptr_eq(x, t)) {
            trees.push(t);
        }
    }
    for t in trees {
        let children = t
            .nodes
            .iter()
            .filter(|n| crate::core::properties::parents(&n.path).pop().as_deref() == Some(location));
        for n in children {
            // Where it is now: a primitive's placement, else the stage's.
            let world = prims
                .iter()
                .find(|p| p.path == n.path)
                .and_then(|p| match &p.place {
                    Placement::One(m) => Some(m.as_dmat4()),
                    _ => None,
                })
                .unwrap_or_else(|| t.world(&n.path, true));
            let local = at.inverse() * layer_root.inverse() * world;
            let spec = inner.at(&n.path);
            spec.lines.retain(|l| {
                !l.starts_with("matrix4d xformOp:transform") && !l.starts_with("uniform token[] xformOpOrder")
            });
            spec.lines
                .insert(0, format!("matrix4d xformOp:transform = {}", matrix(&local)));
            spec.lines
                .insert(1, "uniform token[] xformOpOrder = [\"xformOp:transform\"]".into());
            if spec.def.is_none() {
                spec.def = Some("");
            }
            let file = t.file_path(&n.path).unwrap_or_else(|| n.path.clone());
            spec.meta.push(format!(
                "prepend references = @{}@<{file}>",
                relative(&t.source, dir).display()
            ));
        }
    }
}

/// The file's prim a point instancer's prototype prim is, when an Instancer
/// took it from a stage.
fn proto_file(p: &Prim) -> Option<&crate::types::ProtoFile> {
    p.instanced_by.as_ref()?.file.as_deref()
}

/// The prototype roots whose every prim is as its file has it: the Instancer
/// took it unchanged, and nothing after changed its geometry or material.
/// Then those from a file written whole, each with why.
fn referenced_prototypes<'a>(made: &[&'a Prim]) -> (std::collections::HashSet<&'a str>, Vec<(&'a str, &'static str)>) {
    let mut roots: BTreeMap<&str, Option<&'static str>> = BTreeMap::new();
    for p in made {
        let Some(by) = &p.instanced_by else { continue };
        let Some(f) = by.file.as_deref() else {
            continue;
        };
        let why = if !f.as_read {
            Some("changed before the Instancer took it")
        } else if !match (&f.geo, &p.geo) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        } {
            Some("its geometry changed after the Instancer")
        } else if f.material != p.material {
            Some("its material changed after the Instancer")
        } else {
            None
        };
        let entry = roots.entry(f.root.as_str()).or_insert(None);
        if entry.is_none() {
            *entry = why;
        }
    }
    // A root with a prim of no file below it (one made in Imago) is written whole.
    for p in made {
        if p.instanced_by.as_ref().is_some_and(|b| b.file.is_none()) {
            for (r, why) in roots.iter_mut() {
                if is_below(&p.path, r) && why.is_none() {
                    *why = Some("it has prims made in Imago");
                }
            }
        }
    }
    let referenced = roots.iter().filter(|(_, w)| w.is_none()).map(|(r, _)| *r).collect();
    let whole = roots.into_iter().filter_map(|(r, w)| Some((r, w?))).collect();
    (referenced, whole)
}

/// A prototype's root as a reference to its file's prim, placed within the
/// prototype where its stage has it.
fn reference_prototype(spec: &mut Spec, f: &crate::types::ProtoFile, dir: &Path) {
    spec.def = Some("");
    spec.meta.push(format!(
        "prepend references = @{}@<{}>",
        relative(&f.source, dir).display(),
        f.prim
    ));
    spec.lines
        .push(format!("matrix4d xformOp:transform = {}", matrix(&f.world)));
    spec.lines
        .push("uniform token[] xformOpOrder = [\"xformOp:transform\"]".into());
}

/// Why a prim cannot carry opinions, if it cannot.
/// A point instancer's prototype takes opinions as any prim: what is edited on
/// it changes every copy (its copies moving are its instancer's points).
fn read_only(node: &StageNode) -> Option<&'static str> {
    if node.proxy {
        Some("inside a native instance, which USD keeps read-only (edit the prototype, or de-instance it)")
    } else {
        None
    }
}

// Prim specs

/// A prim in the layer: `over` unless given a type (`def`), its metadata and
/// attribute lines, its children by name, and its variant sets, each its
/// variants by name, what each has below the prim.
#[derive(Default)]
struct Spec {
    def: Option<&'static str>,
    meta: Vec<String>,
    /// Its `customData`, by key (`a:b` nested, `b` in the dictionary `a`):
    /// each entry's declaration, `string note = "…"`'s `string note`, and value.
    custom: BTreeMap<String, (String, String)>,
    lines: Vec<String>,
    children: BTreeMap<String, Spec>,
    variant_sets: Vec<(String, Vec<(String, Spec)>)>,
}

impl Spec {
    /// Its `over`s that say nothing left out.
    fn prune(&mut self) {
        self.children.retain(|_, c| {
            c.prune();
            c.def.is_some()
                || !c.meta.is_empty()
                || !c.custom.is_empty()
                || !c.lines.is_empty()
                || !c.children.is_empty()
                || !c.variant_sets.is_empty()
        });
        for (_, variants) in &mut self.variant_sets {
            for (_, v) in variants {
                v.prune();
            }
        }
    }

    /// Less what `under` says, as a layer composed over it: its lines, metadata
    /// and custom data the same left out, a `def` it has the same an `over`,
    /// children and variants likewise. Not pruned.
    fn subtract(&mut self, under: &Spec) {
        use std::collections::HashSet;
        if self.def.is_some() && self.def == under.def {
            self.def = None;
        }
        let meta: HashSet<&String> = under.meta.iter().collect();
        self.meta.retain(|m| !meta.contains(m));
        self.custom.retain(|k, v| under.custom.get(k) != Some(&*v));
        let lines: HashSet<&String> = under.lines.iter().collect();
        self.lines.retain(|l| !lines.contains(l));
        for (name, child) in self.children.iter_mut() {
            if let Some(u) = under.children.get(name) {
                child.subtract(u);
            }
        }
        for (set, variants) in self.variant_sets.iter_mut() {
            let Some((_, theirs)) = under.variant_sets.iter().find(|(n, _)| *n == *set) else {
                continue;
            };
            for (name, v) in variants.iter_mut() {
                if let Some((_, u)) = theirs.iter().find(|(n, _)| *n == *name) {
                    v.subtract(u);
                }
            }
        }
        // A set none of whose variants says anything left: the one under it
        // stands.
        self.variant_sets
            .retain(|(_, variants)| variants.iter().any(|(_, v)| !v.says_nothing()));
    }

    /// Whether it, and everything in it, says nothing: what `prune` takes
    /// away.
    fn says_nothing(&self) -> bool {
        self.def.is_none()
            && self.meta.is_empty()
            && self.custom.is_empty()
            && self.lines.is_empty()
            && self.children.values().all(Spec::says_nothing)
            && self
                .variant_sets
                .iter()
                .all(|(_, vs)| vs.iter().all(|(_, v)| v.says_nothing()))
    }

    /// The prims below this one written: (changed, deactivated, added,
    /// brought in by a reference or a payload).
    fn tally(&self) -> (usize, usize, usize, usize) {
        let mut t = (0, 0, 0, 0);
        for c in self.children.values() {
            if c.meta
                .iter()
                .any(|m| m.contains("references = @") || m.contains("payload = @"))
            {
                t.3 += 1;
            } else if c.def.is_some() {
                t.2 += 1;
            } else if c.meta.iter().any(|m| m == "active = false") {
                t.1 += 1;
            } else if !c.lines.is_empty() || !c.meta.is_empty() || !c.custom.is_empty() {
                t.0 += 1;
            }
            let below = c.tally();
            t = (t.0 + below.0, t.1 + below.1, t.2 + below.2, t.3 + below.3);
        }
        t
    }

    /// The spec at a path, made (as `over`s) on the way.
    fn at(&mut self, path: &str) -> &mut Spec {
        path.split('/')
            .filter(|s| !s.is_empty())
            .fold(self, |s, name| s.children.entry(name.to_string()).or_default())
    }

    fn write(&self, out: &mut String, name: &str, depth: usize) {
        let pad = "    ".repeat(depth);
        match self.def {
            // No type: what the prim references gives it one.
            Some("") => {
                let _ = write!(out, "{pad}def \"{name}\"");
            }
            Some(ty) => {
                let _ = write!(out, "{pad}def {ty} \"{name}\"");
            }
            None => {
                let _ = write!(out, "{pad}over \"{name}\"");
            }
        }
        let custom = custom_data(&self.custom);
        if !self.meta.is_empty() || custom.is_some() {
            let _ = write!(
                out,
                " (\n{}\n{pad})",
                self.meta
                    .iter()
                    .chain(custom.as_ref())
                    .map(|m| format!("{pad}    {}", m.replace('\n', &format!("\n{pad}    "))))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
        let _ = writeln!(out, "\n{pad}{{");
        for l in &self.lines {
            let _ = writeln!(out, "{pad}    {l}");
        }
        for (i, (n, c)) in self.children.iter().enumerate() {
            if i > 0 || !self.lines.is_empty() {
                out.push('\n');
            }
            c.write(out, n, depth + 1);
        }
        for (set, variants) in &self.variant_sets {
            if !self.lines.is_empty() || !self.children.is_empty() {
                out.push('\n');
            }
            let _ = writeln!(out, "{pad}    variantSet {} = {{", crate::usd_scene::quoted(set));
            for (name, v) in variants {
                let _ = writeln!(out, "{pad}        {} {{", crate::usd_scene::quoted(name));
                for (n, c) in &v.children {
                    c.write(out, n, depth + 3);
                }
                let _ = writeln!(out, "{pad}        }}");
            }
            let _ = writeln!(out, "{pad}    }}");
        }
        let _ = writeln!(out, "{pad}}}");
    }
}

/// The opinions for one edited prim of a stage.
fn prim_opinions(spec: &mut Spec, p: &Prim, e: &PrimEdit, node: &StageNode, tree: &StageTree) {
    let src = p.source.as_ref().expect("edits come from prims with a source");
    // Its placement when loaded: root · parents · its own transform.
    let loaded = match &src.place {
        Placement::One(m) => m.as_dmat4(),
        _ => DMat4::IDENTITY,
    };

    if let Some(Placement::One(now)) = &e.place {
        // Its parents as they are now: a group above it moved (Edit
        // Primitive) moves them, written on the group. Its own transform is
        // what is left: L' = parents⁻¹ · now, written where it is not L.
        let parent = crate::core::properties::parents(&p.path).pop().unwrap_or_default();
        let above = tree.world(&parent, true) * tree.world(&parent, false).inverse();
        let parents = above * loaded * node.local.inverse();
        let local = parents.inverse() * now.as_dmat4();
        if !local.abs_diff_eq(node.local, 1e-6) {
            spec.lines
                .push(format!("matrix4d xformOp:transform = {}", matrix(&local)));
            spec.lines.push(format!(
                "uniform token[] xformOpOrder = {}",
                xform_order(node.reset_xform)
            ));
        }
    }
    if let Some(m) = &e.material {
        bind(spec, m.as_deref());
    }
    if let Some(b) = &e.bindings {
        more_bindings(spec, b, p.material.as_deref());
    }
    if let Some(purpose) = e.purpose {
        spec.lines
            .push(format!("uniform token purpose = \"{}\"", purpose_token(purpose)));
    }
    for (name, value) in &e.props {
        property(spec, name, value);
    }

    if e.replaced {
        // The whole geometry, from the mesh as drawn, back in the prim's own space.
        let drawn = match &p.place {
            Placement::One(m) => m.as_dmat4(),
            _ => DMat4::IDENTITY,
        };
        let to_local = (loaded.inverse() * drawn).as_mat4();
        let local = crate::node_graph::nodes::place_mesh(&p.mesh, &to_local);
        let geo = Geo::from_mesh(&local);
        geometry(spec, &geo, true);
        // What the source had and this does not: blocked.
        for ctx in Context::ALL {
            for (name, attr) in src.geo.attrs(ctx) {
                if geo.attr(ctx, name).is_none() {
                    block(spec, name, attr);
                }
            }
        }
        return;
    }
    let Some(geo) = &p.geo else { return };
    // Curves' points with their counts, type, basis and wrap: a reader that
    // lays the file's curves out otherwise than Imago (USD's Alembic reader)
    // would join Imago's points into other curves.
    let curves = matches!(geo.topology, Topology::Curves { .. });
    if e.topology || (curves && e.attrs.iter().any(|(_, n)| &**n == POINTS)) {
        topology(spec, &geo.topology, true);
    }
    // A point instancer: its points and their attributes are its arrays.
    let instancer = p.instancing.is_some();
    for (ctx, name) in &e.attrs {
        if let Some(attr) = geo.attr(*ctx, name) {
            if instancer {
                instancer_array(spec, *ctx, name, attr);
            } else {
                let (ctx, attr) = as_written(geo, *ctx, name, attr);
                attribute(spec, ctx, name, &attr);
            }
        }
        if &**name == POINTS && !instancer {
            extent(spec, geo);
        }
    }
    for (ctx, name) in &e.removed {
        if let Some(attr) = src.geo.attr(*ctx, name) {
            block(spec, name, attr);
        }
    }
    let _ = tree;
}

/// A prim that is not in the stage (or not in any): written whole, as new.
fn new_prim(spec: &mut Spec, p: &Prim, root: Mat4) {
    // A prim made to hold collections: a Scope (they are written after).
    if p.is_holder() {
        spec.def = Some("Scope");
        return;
    }
    // A material: its shaders below it, and no place of its own.
    if let Some(m) = &p.shading {
        spec.def = Some("Material");
        let (lines, shaders) = crate::core::material::network(m, &p.path);
        spec.lines.extend(lines);
        for s in shaders {
            let child = spec.children.entry(s.name).or_default();
            child.def = Some("Shader");
            child.lines = s.lines;
        }
        for (name, value) in p.props.iter() {
            property(spec, name, value);
        }
        return;
    }
    // A render prim: its attributes and relationships. One of a file is
    // an `over`.
    if let Some(r) = &p.render {
        spec.def = if r.over { None } else { Some(r.kind.usd()) };
        spec.lines.extend(r.lines());
        for (name, value) in p.props.iter() {
            property(spec, name, value);
        }
        return;
    }
    // A light: where it is, which way it faces, and every value it has.
    if let Some(l) = &p.light {
        spec.def = Some(l.kind.usd());
        let place = match &p.place {
            Placement::One(m) => root.as_dmat4().inverse() * m.as_dmat4(),
            _ => root.as_dmat4().inverse(),
        };
        if place != DMat4::IDENTITY {
            spec.lines
                .push(format!("matrix4d xformOp:transform = {}", matrix(&place)));
            spec.lines
                .push("uniform token[] xformOpOrder = [\"xformOp:transform\"]".into());
        }
        if p.purpose != Purpose::Default {
            spec.lines
                .push(format!("uniform token purpose = \"{}\"", purpose_token(p.purpose)));
        }
        spec.lines.extend(l.usda_lines(true));
        for (name, value) in p.props.iter() {
            property(spec, name, value);
        }
        return;
    }
    // A volume: where it is, its box, its material, and a field per grid,
    // each an OpenVDBAsset below it naming the file and the grid.
    if let Some(v) = &p.volume {
        spec.def = Some("Volume");
        let place = match &p.place {
            Placement::One(m) => root.as_dmat4().inverse() * m.as_dmat4(),
            _ => root.as_dmat4().inverse(),
        };
        if place != DMat4::IDENTITY {
            spec.lines
                .push(format!("matrix4d xformOp:transform = {}", matrix(&place)));
            spec.lines
                .push("uniform token[] xformOpOrder = [\"xformOp:transform\"]".into());
        }
        if p.purpose != Purpose::Default {
            spec.lines
                .push(format!("uniform token purpose = \"{}\"", purpose_token(p.purpose)));
        }
        if let Some((lo, hi)) = v.bounds() {
            let f = |x: [f64; 3]| v3(&x.map(|c| c as f32));
            spec.lines.push(format!("float3[] extent = [{}, {}]", f(lo), f(hi)));
        }
        if let Some(m) = &p.material {
            bind(spec, Some(m));
        }
        if let Some(b) = &p.bindings {
            more_bindings(spec, b, p.material.as_deref());
        }
        for g in v.grids.iter().filter(|g| g.is_field()) {
            let field = &g.field;
            spec.lines.push(format!("rel field:{field} = <{}/{field}>", p.path));
            let child = spec.children.entry(field.clone()).or_default();
            child.def = Some("OpenVDBAsset");
            child
                .lines
                .push(format!("asset filePath = @{}@", v.file.replace('@', "")));
            child
                .lines
                .push(format!("token fieldName = \"{}\"", g.name.replace('"', "")));
            if g.index > 0 {
                child.lines.push(format!("int fieldIndex = {}", g.index));
            }
        }
        for (name, value) in p.props.iter() {
            property(spec, name, value);
        }
        return;
    }
    // A camera: where it is, and its lens.
    if let Some(c) = &p.camera {
        spec.def = Some("Camera");
        let place = match &p.place {
            Placement::One(m) => root.as_dmat4().inverse() * m.as_dmat4(),
            _ => root.as_dmat4().inverse(),
        };
        if place != DMat4::IDENTITY {
            spec.lines
                .push(format!("matrix4d xformOp:transform = {}", matrix(&place)));
            spec.lines
                .push("uniform token[] xformOpOrder = [\"xformOp:transform\"]".into());
        }
        if p.purpose != Purpose::Default {
            spec.lines
                .push(format!("uniform token purpose = \"{}\"", purpose_token(p.purpose)));
        }
        spec.lines.extend(c.usda_lines());
        for (name, value) in p.props.iter() {
            property(spec, name, value);
        }
        return;
    }
    // A point instancer made in Imago (an ICE Instancer): USD's
    // PointInstancer, its points and their attributes its arrays, and its
    // prototypes, which are below it.
    if let Some(protos) = &p.instancing {
        spec.def = Some("PointInstancer");
        let place = match &p.place {
            Placement::One(m) => root.as_dmat4().inverse() * m.as_dmat4(),
            _ => root.as_dmat4().inverse(),
        };
        if place != DMat4::IDENTITY {
            spec.lines
                .push(format!("matrix4d xformOp:transform = {}", matrix(&place)));
            spec.lines
                .push("uniform token[] xformOpOrder = [\"xformOp:transform\"]".into());
        }
        if p.purpose != Purpose::Default {
            spec.lines
                .push(format!("uniform token purpose = \"{}\"", purpose_token(p.purpose)));
        }
        let targets: Vec<String> = protos.iter().map(|t| format!("<{t}>")).collect();
        spec.lines.push(format!("rel prototypes = [{}]", targets.join(", ")));
        if let Some(geo) = &p.geo {
            for (name, attr) in geo.attrs(Context::Point) {
                instancer_array(spec, Context::Point, name, attr);
            }
        }
        for (name, value) in p.props.iter() {
            property(spec, name, value);
        }
        return;
    }
    let geo = p.geo.as_deref().cloned().unwrap_or_else(|| Geo::from_mesh(&p.mesh));
    spec.def = Some(match geo.topology {
        Topology::Mesh { .. } => "Mesh",
        Topology::Curves { .. } => "BasisCurves",
        Topology::Points => "Points",
    });
    // Its placement, without the root correction the file's axes do not have.
    // A prototype of a point instancer made in Imago: its place within the
    // prototype, which the instancer places at each instance.
    let place = match (&p.instanced_by, &p.place) {
        (Some(by), _) => by.inside.as_dmat4(),
        (None, Placement::One(m)) => root.as_dmat4().inverse() * m.as_dmat4(),
        (None, _) => root.as_dmat4().inverse(),
    };
    if place != DMat4::IDENTITY {
        spec.lines
            .push(format!("matrix4d xformOp:transform = {}", matrix(&place)));
        spec.lines
            .push("uniform token[] xformOpOrder = [\"xformOp:transform\"]".into());
    }
    if let Some(m) = &p.material {
        bind(spec, Some(m));
    }
    if let Some(b) = &p.bindings {
        more_bindings(spec, b, p.material.as_deref());
    }
    if p.purpose != Purpose::Default {
        spec.lines
            .push(format!("uniform token purpose = \"{}\"", purpose_token(p.purpose)));
    }
    for (name, value) in p.props.iter() {
        property(spec, name, value);
    }
    geometry(spec, &geo, false);
}

/// A prim's `customData` metadata, its entries nested by `:` in their keys;
/// `None` without any.
fn custom_data(entries: &BTreeMap<String, (String, String)>) -> Option<String> {
    fn dict(entries: &[(&[&str], &str, &str)], out: &mut String, depth: usize) {
        let pad = "    ".repeat(depth);
        let mut k = 0;
        while k < entries.len() {
            let (key, ty, value) = entries[k];
            if key.len() == 1 {
                let _ = writeln!(out, "{pad}{ty} {} = {value}", quoted_key(key[0]));
                k += 1;
                continue;
            }
            // The entries of one nested dictionary are next to each other:
            // the keys are sorted.
            let inner: Vec<(&[&str], &str, &str)> = entries[k..]
                .iter()
                .take_while(|(x, ..)| x.len() > 1 && x[0] == key[0])
                .map(|(x, t, v)| (&x[1..], *t, *v))
                .collect();
            k += inner.len();
            let _ = writeln!(out, "{pad}dictionary {} = {{", quoted_key(key[0]));
            dict(&inner, out, depth + 1);
            let _ = writeln!(out, "{pad}}}");
        }
    }
    if entries.is_empty() {
        return None;
    }
    let split: Vec<(Vec<&str>, &str, &str)> = entries
        .iter()
        .map(|(k, (ty, v))| {
            let key: Vec<&str> = k.split(':').filter(|s| !s.is_empty()).collect();
            (key, ty.as_str(), v.as_str())
        })
        .filter(|(k, ..)| !k.is_empty())
        .collect();
    let refs: Vec<(&[&str], &str, &str)> = split.iter().map(|(k, t, v)| (k.as_slice(), *t, *v)).collect();
    let mut out = String::new();
    dict(&refs, &mut out, 1);
    Some(format!("customData = {{\n{out}}}"))
}

/// A dictionary key as usda has it: bare when an identifier, else quoted.
fn quoted_key(key: &str) -> String {
    let ident = key.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ident {
        key.to_string()
    } else {
        format!("\"{}\"", key.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// A Property set by Set Attribute: the prim's attribute (`uniform` where the
/// schema has it so) or its metadata, by name. `documentation` is the prim's
/// `doc`; `customData:<key>` an entry of its `customData`.
fn property(spec: &mut Spec, name: &str, value: &Value) {
    if let Some(key) = name.strip_prefix("customData:") {
        if !key.is_empty() {
            spec.custom
                .insert(key.to_string(), (value.kind().usd().to_string(), value.usda()));
        }
        return;
    }
    let name = &prop_name(name);
    match written(name) {
        Written::Metadata if name == "documentation" => spec.meta.push(format!("doc = {}", value.usda())),
        Written::Metadata => spec.meta.push(format!("{name} = {}", value.usda())),
        Written::Uniform => spec
            .lines
            .push(format!("uniform {} {name} = {}", value.kind().usd(), value.usda())),
        Written::Attribute => spec
            .lines
            .push(format!("{} {name} = {}", value.kind().usd(), value.usda())),
    }
}

/// A transform's op order: the stack reset first where the prim resets it.
fn xform_order(reset_xform: bool) -> &'static str {
    if reset_xform {
        "[\"!resetXformStack!\", \"xformOp:transform\"]"
    } else {
        "[\"xformOp:transform\"]"
    }
}

/// The values set on a prim without geometry: Object ones as constant primvars,
/// Property ones as they are written on any prim.
fn opinions(spec: &mut Spec, o: &Opinions, reset_xform: bool) {
    // Its own transform, Edit Primitive's: what is below it follows.
    if let Some(m) = o.transform {
        spec.lines.push(format!(
            "matrix4d xformOp:transform = {}",
            matrix(&DMat4::from_cols_array(&m))
        ));
        spec.lines
            .push(format!("uniform token[] xformOpOrder = {}", xform_order(reset_xform)));
    }
    for (name, value) in &o.primvars {
        spec.lines.push(format!(
            "{} primvars:{} = {} (\n    interpolation = \"constant\"\n)",
            value.kind().usd(),
            prop_name(name),
            value.usda()
        ));
    }
    for (name, value) in &o.props {
        property(spec, name, value);
    }
}

/// Every attribute and the topology of a geometry.
fn geometry(spec: &mut Spec, geo: &Geo, over: bool) {
    topology(spec, &geo.topology, over);
    for ctx in Context::ALL {
        for (name, attr) in geo.attrs(ctx) {
            let (ctx, attr) = as_written(geo, ctx, name, attr);
            attribute(spec, ctx, name, &attr);
        }
    }
    mesh_colors(spec, geo);
    extent(spec, geo);
}

/// A polygon mesh's Mesh Colors (`xms_geo::mesh_colors`), as Imago reads them
/// back: per channel, each polygon's level (`xms:meshColors:<name>:levels`)
/// and every sample's value (`xms:meshColors:<name>`), in the layout's order
/// (the points', then the edges', then the polygons'). Plain attributes, not
/// primvars: renderers read the channel's values at the points, its primvar.
fn mesh_colors(spec: &mut Spec, geo: &Geo) {
    for name in geo.mesh_color_names() {
        let Some(c) = geo.mesh_colors(name) else { continue };
        let name = prop_name(name);
        spec.lines.push(format!(
            "uniform uchar[] xms:meshColors:{name}:levels = {}",
            list(c.layout.levels().iter(), |l| l.to_string())
        ));
        spec.lines.push(format!(
            "float[] xms:meshColors:{name} = {}",
            list(c.values.iter(), |x| num(*x))
        ));
    }
}

/// An attribute as USD's readers take it: curves' widths one per curve
/// (`uniform`, what an ICE graph per curve sets) as one per point, which
/// renderers read (Arnold's USD reader takes no widths per curve).
fn as_written<'a>(geo: &Geo, ctx: Context, name: &str, attr: &'a Attr) -> (Context, std::borrow::Cow<'a, Attr>) {
    use std::borrow::Cow;
    let (Topology::Curves { counts, .. }, Context::Face, Column::Float(values)) = (&geo.topology, ctx, &attr.column)
    else {
        return (ctx, Cow::Borrowed(attr));
    };
    if name != WIDTHS {
        return (ctx, Cow::Borrowed(attr));
    }
    let of = |curve: usize| {
        let at = attr
            .indices
            .as_ref()
            .map_or(curve, |ix| ix.get(curve).copied().unwrap_or(0) as usize);
        values.get(at).or(values.first()).copied().unwrap_or(0.0)
    };
    let per_point: Vec<f32> = counts
        .iter()
        .enumerate()
        .flat_map(|(curve, n)| std::iter::repeat_n(of(curve), *n as usize))
        .collect();
    (
        Context::Point,
        Cow::Owned(Attr::new(Column::Float(Arc::new(per_point)), attr.role)),
    )
}

fn topology(spec: &mut Spec, t: &Topology, over: bool) {
    match t {
        Topology::Points => {}
        Topology::Mesh {
            counts,
            indices,
            left_handed,
            ..
        } => {
            spec.lines.push(format!(
                "int[] faceVertexCounts = {}",
                list(counts.iter(), |c| c.to_string())
            ));
            spec.lines.push(format!(
                "int[] faceVertexIndices = {}",
                list(indices.iter(), |i| i.to_string())
            ));
            if *left_handed || over {
                let o = if *left_handed { "leftHanded" } else { "rightHanded" };
                spec.lines.push(format!("uniform token orientation = \"{o}\""));
            }
        }
        Topology::Curves { counts, basis, wrap } => {
            let (ty, b) = match basis {
                CurveBasis::Linear => ("linear", "bezier"),
                CurveBasis::Bezier => ("cubic", "bezier"),
                CurveBasis::Bspline => ("cubic", "bspline"),
                CurveBasis::CatmullRom => ("cubic", "catmullRom"),
            };
            let w = match wrap {
                CurveWrap::Nonperiodic => "nonperiodic",
                CurveWrap::Periodic => "periodic",
                CurveWrap::Pinned => "pinned",
            };
            spec.lines.push(format!(
                "int[] curveVertexCounts = {}",
                list(counts.iter(), |c| c.to_string())
            ));
            spec.lines.push(format!("uniform token type = \"{ty}\""));
            spec.lines.push(format!("uniform token basis = \"{b}\""));
            spec.lines.push(format!("uniform token wrap = \"{w}\""));
        }
    }
}

/// The USD attribute name of an attribute: its own for the schema's (`points`,
/// `normals`, `widths`), `primvars:` for the rest.
fn usd_name(name: &str) -> String {
    match name {
        POINTS | NORMALS | WIDTHS => name.to_string(),
        _ => format!("primvars:{}", prop_name(name)),
    }
}

/// The schema's arrays of motion, one a point: what renderers blur points by
/// when they are not sampled over the shutter (points whose count changes).
const MOTION: [&str; 2] = ["velocities", "accelerations"];

/// Whether an attribute is one of `MOTION` as the schema has it: three
/// numbers a point.
fn is_motion(ctx: Context, name: &str, attr: &Attr) -> bool {
    MOTION.contains(&name) && ctx == Context::Point && attr.indices.is_none() && matches!(attr.column, Column::Vec3(_))
}

/// An attribute, with its interpolation and indices.
fn attribute(spec: &mut Spec, ctx: Context, name: &str, attr: &Attr) {
    let Some((ty, values)) = typed_values(&attr.column, attr.role) else {
        return;
    };
    let usd = usd_name(name);
    if name == POINTS {
        spec.lines.push(format!("point3f[] points = {values}"));
        return;
    }
    if is_motion(ctx, name, attr) {
        spec.lines.push(format!("vector3f[] {name} = {values}"));
        return;
    }
    // A list per element: USD's `elementSize`.
    let size = if attr.is_list() {
        format!("\n    elementSize = {}", attr.element_size)
    } else {
        String::new()
    };
    spec.lines.push(format!(
        "{ty}[] {usd} = {values} ({size}\n    interpolation = \"{}\"\n)",
        ctx.usd_interpolation()
    ));
    if let Some(ix) = &attr.indices {
        spec.lines
            .push(format!("int[] {usd}:indices = {}", list(ix.iter(), |i| i.to_string())));
    }
}

/// A point instancer's attribute as the instancer's own array: `points` as
/// `positions`, `orient` as `orientations`, `scale` as `scales`, `protoIndex`
/// as `protoIndices`, `id` as `ids`. Others as primvars.
fn instancer_array(spec: &mut Spec, ctx: Context, name: &str, attr: &Attr) {
    let (usd, ty) = match name {
        POINTS => ("positions", "point3f"),
        "orient" => ("orientations", "quath"),
        "scale" => ("scales", "float3"),
        "protoIndex" => ("protoIndices", "int"),
        "id" => ("ids", "int64"),
        "velocities" if is_motion(ctx, name, attr) => ("velocities", "vector3f"),
        "accelerations" if is_motion(ctx, name, attr) => ("accelerations", "vector3f"),
        "angularVelocities" if ctx == Context::Point && matches!(attr.column, Column::Vec3(_)) => {
            ("angularVelocities", "vector3f")
        }
        _ => return attribute(spec, ctx, name, attr),
    };
    let Some((_, values)) = typed_values(&attr.column, attr.role) else {
        return;
    };
    spec.lines.push(format!("{ty}[] {usd} = {values}"));
}

/// An attribute the prim no longer has: blocked, so the weaker opinion is not
/// seen through.
fn block(spec: &mut Spec, name: &str, attr: &Attr) {
    let Some((ty, _)) = typed_values(&attr.column, attr.role) else {
        return;
    };
    if MOTION.contains(&name) {
        spec.lines.push(format!("vector3f[] {name} = None"));
    }
    let usd = usd_name(name);
    spec.lines.push(format!("{ty}[] {usd} = None"));
    if attr.indices.is_some() {
        spec.lines.push(format!("int[] {usd}:indices = None"));
    }
}

/// The bounds of the points, which USD wants to match them.
fn extent(spec: &mut Spec, geo: &Geo) {
    if let Some((lo, hi)) = geo.bounds() {
        spec.lines.push(format!("float3[] extent = [{}, {}]", v3(&lo), v3(&hi)));
    }
}

fn bind(spec: &mut Spec, material: Option<&str>) {
    api_schema(spec, "MaterialBindingAPI");
    match material {
        Some(m) => spec.lines.push(format!("rel material:binding = <{m}>")),
        None => spec.lines.push("rel material:binding = None".into()),
    }
}

/// A prim's preview and full bindings, and the strength of each of its
/// bindings (`all`: its binding for all purposes), as `bindMaterialAs` on the
/// relationship: a stronger binding for all is written again with it.
fn more_bindings(spec: &mut Spec, b: &crate::core::material::Bindings, all: Option<&str>) {
    use crate::core::material::BindPurpose;
    for purpose in BindPurpose::ALL {
        let stronger = b.stronger[purpose as usize];
        let Some(target) = b.of(purpose, all) else { continue };
        if purpose == BindPurpose::All {
            if !stronger {
                continue;
            }
            spec.lines.retain(|l| !l.starts_with("rel material:binding ="));
        }
        api_schema(spec, "MaterialBindingAPI");
        let line = format!("rel {} = <{target}>", purpose.relationship());
        spec.lines.push(if stronger {
            format!("{line} (\n    bindMaterialAs = \"strongerThanDescendants\"\n)")
        } else {
            line
        });
    }
}

fn purpose_token(p: Purpose) -> &'static str {
    match p {
        Purpose::Default => "default",
        Purpose::Render { .. } => "render",
        Purpose::Proxy => "proxy",
        Purpose::Guide => "guide",
    }
}

/// The USD array type of a column, and its values as text.
fn typed_values(c: &Column, role: Role) -> Option<(&'static str, String)> {
    Some(match c {
        Column::Float(v) => ("float", list(v.iter(), |x| num(*x))),
        Column::Int(v) => ("int", list(v.iter(), |x| x.to_string())),
        Column::Bool(v) => ("bool", list(v.iter(), |x| x.to_string())),
        Column::Vec2(v) => (
            if role == Role::TexCoord { "texCoord2f" } else { "float2" },
            list(v.iter(), |p| format!("({}, {})", num(p[0]), num(p[1]))),
        ),
        Column::Vec3(v) => (
            match role {
                Role::Point => "point3f",
                Role::Normal => "normal3f",
                Role::Vector => "vector3f",
                Role::Color => "color3f",
                _ => "float3",
            },
            list(v.iter(), v3),
        ),
        Column::Vec4(v) => (
            if role == Role::Color { "color4f" } else { "float4" },
            list(v.iter(), |p| {
                format!("({}, {}, {}, {})", num(p[0]), num(p[1]), num(p[2]), num(p[3]))
            }),
        ),
        Column::Quat(v) => (
            "quatf",
            list(v.iter(), |q| {
                format!("({}, {}, {}, {})", num(q[3]), num(q[0]), num(q[1]), num(q[2]))
            }),
        ),
        Column::Token(v) => ("token", list(v.iter(), |t| format!("\"{}\"", t.replace('"', "\\\"")))),
        Column::Mat4(_) => return None,
    })
}

// Text

fn list<T>(items: impl Iterator<Item = T>, f: impl Fn(T) -> String) -> String {
    format!("[{}]", items.map(f).collect::<Vec<_>>().join(", "))
}

/// A number as USD reads it (`properties::usda_number`).
fn num(x: f32) -> String {
    crate::core::properties::usda_float(x)
}
fn num64(x: f64) -> String {
    crate::core::properties::usda_number(x)
}

fn v3(p: &[f32; 3]) -> String {
    format!("({}, {}, {})", num(p[0]), num(p[1]), num(p[2]))
}

/// A matrix as USD writes it: rows, with the translation in the last row.
/// glam's columns are USD's rows.
fn matrix(m: &DMat4) -> String {
    let c = m.to_cols_array_2d();
    let row = |r: &[f64; 4]| format!("({}, {}, {}, {})", num64(r[0]), num64(r[1]), num64(r[2]), num64(r[3]));
    format!("( {}, {}, {}, {} )", row(&c[0]), row(&c[1]), row(&c[2]), row(&c[3]))
}

/// `path` relative to `dir` when they share a start, else as it is.
fn relative(path: &Path, dir: &Path) -> PathBuf {
    let (Ok(path), Ok(dir)) = (path.canonicalize(), dir.canonicalize()) else {
        return path.to_path_buf();
    };
    let (p, d): (Vec<_>, Vec<_>) = (path.components().collect(), dir.components().collect());
    let common = p.iter().zip(&d).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return path;
    }
    let mut out = PathBuf::from(".");
    for _ in common..d.len() {
        out.push("..");
    }
    for c in &p[common..] {
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{EvalResult, MeshData, Source};

    /// A stage on disk, loaded as Load USD gives it: packed primitives with
    /// their sources.
    fn load(name: &str, text: &str) -> (PathBuf, Vec<Prim>) {
        let dir = std::env::temp_dir().join("xms_usd_write_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        (path.clone(), prims_of(&path))
    }

    fn prims_of(path: &Path) -> Vec<Prim> {
        packed(&crate::usd_scene::load(path).unwrap())
    }

    /// A stage's primitives, as Load USD gives them.
    fn packed(scene: &crate::usd_scene::UsdScene) -> Vec<Prim> {
        scene
            .meshes
            .iter()
            .map(|m| Prim {
                mesh: m.mesh.clone(),
                geo: m.geo.clone(),
                place: m.place.clone(),
                stage: Some(scene.tree.clone()),
                material: m.material.clone(),
                purpose: m.purpose,
                source: m.geo.clone().map(|geo| {
                    Arc::new(Source {
                        geo,
                        place: m.place.clone(),
                        material: m.material.clone(),
                        purpose: m.purpose,
                    })
                }),
                ..Prim::new(m.path.clone(), MeshData::default())
            })
            .collect()
    }

    const QUAD: &str = r#"
        int[] faceVertexCounts = [4]
        int[] faceVertexIndices = [0, 1, 2, 3]
        point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
"#;

    fn stage_text() -> String {
        format!(
            r#"#usda 1.0
(
    upAxis = "Z"
    metersPerUnit = 0.01
)
def Xform "set" {{
    double3 xformOp:translate = (0, 0, 100)
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Mesh "a" {{{QUAD}    }}
    def Mesh "b" {{{QUAD}    }}
    def Mesh "c" {{{QUAD}    }}
}}
"#
        )
    }

    /// Below a Layer Break, only what the operators after it change: the
    /// stage is not sublayered, what was moved or pruned above it says
    /// nothing, what moves below it is an `over`, a prim made below it a
    /// `def`, and a prim made above it and pruned below it deactivated.
    #[test]
    fn below_a_layer_break_only_what_changes_after_it_is_written() {
        let (_, loaded) = load("break.usda", &stage_text());
        let up = |p: &mut Prim| p.place = p.place.moved(glam::Mat4::from_translation(glam::Vec3::Y));
        let made = |p: &Prim, path: &str| Prim {
            path: path.into(),
            stage: None,
            source: None,
            ..p.clone()
        };
        // Above the break: b moved, c pruned, /above made.
        let mut at_break: Vec<Prim> = loaded.iter().filter(|p| p.path != "/set/c").cloned().collect();
        up(at_break.iter_mut().find(|p| p.path == "/set/b").unwrap());
        at_break.push(made(&loaded[0], "/above"));
        // Below it: a moved, /above pruned, /extra made.
        let mut after: Vec<Prim> = at_break.iter().filter(|p| p.path != "/above").cloned().collect();
        up(after.iter_mut().find(|p| p.path == "/set/a").unwrap());
        after.push(made(&loaded[0], "/extra"));
        let out = std::env::temp_dir().join("xms_usd_write_test/break_over.usda");
        let scene = SceneRange::default();
        let (text, report) =
            frames_layer_above(&[(1.0, after.clone())], &[vec![(1.0, at_break)]], &out, &scene).unwrap();
        assert!(!text.contains("subLayers"), "{text}");
        assert!(text.contains("over \"set\"") && text.contains("over \"a\""), "{text}");
        assert!(!text.contains("\"b\"") && !text.contains("\"c\""), "{text}");
        assert!(text.contains("def Mesh \"extra\""), "{text}");
        assert!(text.contains("over \"above\" (\n    active = false"), "{text}");
        assert_eq!((report.added, report.deactivated), (1, 1), "{report:?}");
        // With nothing above it, as Write USD writes it.
        let (whole, _) = override_layer(&after, &out, &scene).unwrap();
        assert!(whole.contains("subLayers") && whole.contains("\"b\""), "{whole}");
    }

    /// A stage of 25 time codes a second in a scene of 24: the layer says the
    /// scene's rate (USD retimes the stage to it, as Imago reads it), and the
    /// report says so.
    #[test]
    fn an_override_has_the_scenes_rate_and_says_where_a_stage_differs() {
        let (_, prims) = load(
            "rate.usda",
            &stage_text().replace("upAxis", "timeCodesPerSecond = 25\n    upAxis"),
        );
        let out = std::env::temp_dir().join("xms_usd_write_test/rate_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert!(
            text.contains("timeCodesPerSecond = 24") && text.contains("framesPerSecond = 24"),
            "{text}"
        );
        assert!(!text.contains("startTimeCode"), "no time of its own: {text}");
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.starts_with("rate.usda: 25 time codes a second, the scene 24")),
            "{report:?}"
        );
        let at_25 = SceneRange {
            fps_num: 25,
            ..Default::default()
        };
        let (text, report) = override_layer(&prims, &out, &at_25).unwrap();
        assert!(text.contains("timeCodesPerSecond = 25"), "{text}");
        assert!(!report.notes.iter().any(|n| n.contains("time codes")), "{report:?}");
    }

    /// A list per element (ICE's, stored with Set Data) is written as a
    /// primvar of that `elementSize`.
    #[test]
    fn a_list_per_point_is_written_with_its_element_size() {
        let mut g = Geo::from_points(vec![[0.0; 3]; 2]);
        g.set(
            Context::Point,
            "cageWeight",
            Attr::lists(
                Column::Float(Arc::new(vec![1.0, 0.5, 0.0, 1.0, 0.25, 0.0])),
                3,
                Role::None,
            ),
        );
        let mut spec = Spec::default();
        geometry(&mut spec, &g, false);
        let text = spec.lines.join("\n");
        assert!(
            text.contains(
                "float[] primvars:cageWeight = [1, 0.5, 0, 1, 0.25, 0] (\n    elementSize = 3\n    interpolation = \"vertex\"\n)"
            ),
            "{text}"
        );
    }

    /// Widths one per curve (an ICE graph per curve) are written one per
    /// point, as renderers read them; others as they are.
    #[test]
    fn curves_widths_per_curve_are_written_per_point() {
        let mut hair = Geo::from_points(vec![[0.0; 3]; 5]);
        hair.topology = Topology::curves(vec![3, 2], xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
        hair.set(
            Context::Face,
            WIDTHS,
            Attr::new(Column::Float(Arc::new(vec![0.1, 0.2])), Role::None),
        );
        hair.set(
            Context::Face,
            "bindPoly",
            Attr::new(Column::Int(Arc::new(vec![4, 7])), Role::None),
        );
        let mut spec = Spec::default();
        geometry(&mut spec, &hair, false);
        let text = spec.lines.join("\n");
        assert!(text.contains("float[] widths = [0.1, 0.1, 0.1, 0.2, 0.2]"), "{text}");
        assert!(text.contains("interpolation = \"vertex\""), "{text}");
        assert!(
            text.contains("int[] primvars:bindPoly = [4, 7]"),
            "per curve still: {text}"
        );
    }

    /// Curves whose points moved (a deformer): written with their counts,
    /// so whatever reads the file lays the points out as Imago does.
    #[test]
    fn curves_moved_are_written_with_their_counts() {
        let text = r#"#usda 1.0
(
    upAxis = "Y"
)
def BasisCurves "hair" {
    int[] curveVertexCounts = [3, 2]
    point3f[] points = [(0, 0, 0), (0, 1, 0), (0, 2, 0), (1, 0, 0), (1, 1, 0)]
    uniform token type = "linear"
}
"#;
        let (_, mut prims) = load("curves.usda", text);
        let hair = prims.iter_mut().find(|p| p.path == "/hair").expect("the curves");
        let mut g = (**hair.geo.as_ref().unwrap()).clone();
        g.points_mut()[1] = [0.0, 1.5, 0.0];
        hair.geo = Some(Arc::new(g));
        let out = std::env::temp_dir().join("xms_usd_write_test/curves_over.usda");
        let (layer, _) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert!(layer.contains("int[] curveVertexCounts = [3, 2]"), "{layer}");
        assert!(layer.contains("point3f[] points"), "{layer}");
    }

    /// Kept as authored (Z-up centimetres, not turned to Y-up metres): no
    /// opinions, the scene's axes and unit, and a note that it lies as
    /// authored.
    #[test]
    fn an_untouched_stage_writes_no_opinions() {
        let (_, prims) = load("untouched.usda", &stage_text());
        let out = std::env::temp_dir().join("xms_usd_write_test/untouched_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!(
            WriteReport {
                notes: vec![],
                ..report.clone()
            },
            WriteReport::default()
        );
        assert!(
            report.notes[0].contains("not Y-up metres, kept as authored"),
            "{report:?}"
        );
        assert!(!text.contains("over "), "{text}");
        assert!(
            text.contains("upAxis = \"Y\"")
                && text.contains("metersPerUnit = 1")
                && text.contains("@./untouched.usda@"),
            "{text}"
        );
    }

    /// Turned to Y-up metres in Imago: in the layer, the scene's axes and
    /// unit, the correction put before the root prim's own transform (kept,
    /// animated or not), and read back where Imago shows it. Referenced, the
    /// same on the prim the reference is on.
    #[test]
    fn a_stage_of_other_axes_is_written_where_imago_shows_it() {
        use crate::usd_scene::LoadMode;
        let (path, _) = load("turned.usda", &stage_text());
        let scene = crate::usd_scene::load_cached(&path.to_string_lossy(), true).unwrap();
        let out = std::env::temp_dir().join("xms_usd_write_test/turned_over.usda");
        let check = |prims: &[Prim], out: &Path| {
            let report = write_override(prims, out, &SceneRange::default()).unwrap();
            assert!(report.notes.is_empty(), "turned: nothing to say {report:?}");
            let text = std::fs::read_to_string(out).unwrap();
            assert!(
                text.contains("upAxis = \"Y\"") && text.contains("metersPerUnit = 1"),
                "{text}"
            );
            assert!(text.contains("matrix4d xformOp:transform:toScene = "), "{text}");
            let back = crate::usd_scene::load(out).unwrap();
            for p in prims {
                let m = back.meshes.iter().find(|m| m.path == p.path).expect("read back");
                let (Placement::One(now), Placement::One(was)) = (&m.place, &p.place) else {
                    panic!("placed")
                };
                assert!(now.abs_diff_eq(*was, 1e-4), "{}: {now} vs {was}", p.path);
            }
            text
        };
        let text = check(&packed(&scene), &out);
        assert!(
            text.contains("uniform token[] xformOpOrder = [\"xformOp:transform:toScene\", \"xformOp:translate\"]"),
            "the file's own op after it: {text}"
        );
        let referenced = crate::node_graph::nodes::stage_prims(&scene, LoadMode::Reference, "/root", "").unwrap();
        let out = std::env::temp_dir().join("xms_usd_write_test/turned_ref_over.usda");
        let text = check(&referenced, &out);
        assert_eq!(text.matches("xformOp:transform:toScene = ").count(), 1, "{text}");
    }

    /// Two stages with a prim on the same path, merged either way: the later
    /// input's stage sublayered first (the stronger), neither prim
    /// deactivated, and read back, the stronger one's prim.
    #[test]
    fn of_two_stages_on_a_path_the_later_input_is_stronger() {
        // Each with `/x`, wide as `x`, and a prim of its own.
        let stage = |name: &str, x: f32| {
            let quad = QUAD.replace("(1, 0, 0)", &format!("({x}, 0, 0)"));
            let text = format!("#usda 1.0\ndef Mesh \"x\" {{{quad}}}\ndef Mesh \"{name}\" {{{QUAD}}}\n");
            load(&format!("{name}.usda"), &text).1
        };
        let (a, b) = (stage("weak", 1.0), stage("strong", 3.0));
        let out = std::env::temp_dir().join("xms_usd_write_test/two_stages_over.usda");
        for (first, second, strong, weak) in [(&a, &b, "strong", "weak"), (&b, &a, "weak", "strong")] {
            let merged = crate::node_graph::nodes::merge_prims(first, second);
            let report = write_override(&merged, &out, &SceneRange::default()).unwrap();
            let text = std::fs::read_to_string(&out).unwrap();
            let layers = format!("@./{strong}.usda@,\n        @./{weak}.usda@");
            assert!(text.contains(&layers), "{layers} in {text}");
            assert!(!text.contains("active = false"), "{text}");
            assert!(report.notes.iter().any(|n| n.starts_with("/x: also in")), "{report:?}");
            let back = crate::usd_scene::load(&out).unwrap();
            let x = back.meshes.iter().find(|m| m.path == "/x").expect("/x read back");
            let wide = if strong == "strong" { 3.0 } else { 1.0 };
            assert_eq!(x.geo.as_ref().unwrap().points()[1][0], wide, "{strong}'s");
        }
    }

    /// The correction goes before the ops this layer wrote, else the file's,
    /// after a reset of the stack; once.
    #[test]
    fn the_correction_goes_before_a_prims_own_ops() {
        let fix = DMat4::from_scale(glam::DVec3::splat(0.01));
        let node = StageNode {
            ops: vec!["!resetXformStack!".into(), "xformOp:translate".into()],
            ..Default::default()
        };
        let mut spec = Spec::default();
        to_scene(&mut spec, &fix, &node);
        assert_eq!(
            spec.lines[1],
            "uniform token[] xformOpOrder = [\"!resetXformStack!\", \"xformOp:transform:toScene\", \"xformOp:translate\"]"
        );
        to_scene(&mut spec, &fix, &node);
        assert_eq!(spec.lines.len(), 2, "once");
        let mut edited = Spec {
            lines: vec![
                "matrix4d xformOp:transform = ( (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1) )".into(),
                "uniform token[] xformOpOrder = [\"xformOp:transform\"]".into(),
            ],
            ..Default::default()
        };
        to_scene(&mut edited, &fix, &node);
        assert_eq!(edited.lines.len(), 3, "{:?}", edited.lines);
        assert!(edited.lines[2].ends_with("[\"xformOp:transform:toScene\", \"xformOp:transform\"]"));
        // Its ops not read: its transform as read, with the correction.
        let unread = StageNode {
            local: DMat4::from_translation(glam::DVec3::X),
            ..Default::default()
        };
        let mut spec = Spec::default();
        to_scene(&mut spec, &fix, &unread);
        assert_eq!(
            spec.lines[0],
            format!("matrix4d {TO_SCENE} = {}", matrix(&(fix * unread.local)))
        );
        assert_eq!(op_order("[\"a\", \"b\"]"), vec!["a", "b"]);
    }

    #[test]
    fn edits_written_and_read_back_compose_to_what_was_shown() {
        let (_, mut prims) = load("edited.usda", &stage_text());
        // a: points moved. b: moved by a Transform. c: pruned.
        let mut g = (**prims[0].geo.as_ref().unwrap()).clone();
        g.points_mut()[2] = [1.0, 1.0, 5.0];
        prims[0].geo = Some(Arc::new(g));
        prims[1].place = prims[1]
            .place
            .moved(Mat4::from_translation(glam::Vec3::new(2.0, 0.0, 0.0)));
        let shown_b = prims[1].place.clone();
        prims.truncate(2);

        let out = std::env::temp_dir().join("xms_usd_write_test/edited_over.usda");
        let report = write_override(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!(
            (report.changed, report.deactivated, report.added),
            (2, 1, 0),
            "{report:?}"
        );

        // The override, opened on its own, composes over the original.
        let back = crate::usd_scene::load(&out).unwrap();
        let find = |p: &str| back.meshes.iter().find(|m| m.path == p);
        let a = find("/set/a").expect("a is there");
        assert_eq!(a.geo.as_ref().unwrap().points()[2], [1.0, 1.0, 5.0]);
        let b = find("/set/b").expect("b is there");
        let (Placement::One(now), Placement::One(was)) = (&b.place, &shown_b) else {
            panic!("placed")
        };
        assert!(now.abs_diff_eq(*was, 1e-4), "{now} vs {was}");
        assert!(find("/set/c").is_none(), "c is deactivated");
        // The scene's axis and unit.
        assert_eq!((back.up_axis.as_str(), back.meters_per_unit), ("Y", Some(1.0)));
    }

    /// Over frames, what changes is written as time samples (a prim moved by a
    /// different amount at each frame, a cube made in Imago that moves), what
    /// does not as single values; read back, each frame is as it was shown.
    #[test]
    fn frames_are_written_as_time_samples_and_read_back() {
        let (_, prims) = load("timed.usda", &stage_text());
        let at = |x: f32| {
            let mut ps: Vec<Prim> = prims.clone();
            ps[1].place = ps[1].place.moved(Mat4::from_translation(glam::Vec3::new(x, 0.0, 0.0)));
            let mut cube = cube_at("/made/cube");
            cube.place = Placement::One(Mat4::from_translation(glam::Vec3::new(0.0, x, 0.0)));
            ps.push(cube);
            ps
        };
        let shown: Vec<(f64, Vec<Prim>)> = vec![(1.0, at(2.0)), (2.0, at(4.0)), (3.0, at(4.0))];
        let out = std::env::temp_dir().join("xms_usd_write_test/timed_over.usda");
        let report = write_frames(&shown, &out, &SceneRange::default()).unwrap();
        assert_eq!(report.frames, 3, "{report:?}");
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "startTimeCode = 1",
            "endTimeCode = 3",
            "timeCodesPerSecond = 24",
            "matrix4d xformOp:transform.timeSamples = {",
            "uniform token[] xformOpOrder = [\"xformOp:transform\"]",
            "def Mesh \"cube\"",
        ] {
            assert!(text.contains(line), "{line} in {text}");
        }
        assert!(
            !text.contains("faceVertexCounts.timeSamples"),
            "what does not change: once"
        );
        let back = Arc::new(crate::usd_scene::load(&out).unwrap());
        assert!(back.timed.is_some());
        for (f, x) in [(1.0, 2.0), (2.0, 4.0), (3.0, 4.0)] {
            let s = crate::usd_scene::at_frame(&back, f);
            let find = |p: &str| s.meshes.iter().find(|m| m.path == p).unwrap().place.matrices()[0];
            let was = prims[1].place.matrices()[0];
            assert!(
                (find("/set/b").w_axis.x - (was.w_axis.x + x)).abs() < 1e-3,
                "b at frame {f}"
            );
            assert!((find("/made/cube").w_axis.y - x).abs() < 1e-3, "the cube at frame {f}");
        }
    }

    /// Specs of several frames as one: the same value once, others as time
    /// samples; a relationship or a uniform is never sampled; children only
    /// some frames have are kept.
    #[test]
    fn velocities_are_the_schema_s_not_primvars() {
        let mut g = Geo::from_points(vec![[0.0; 3], [1.0, 0.0, 0.0]]);
        let v = |x: f32| Attr::new(Column::Vec3(Arc::new(vec![[x, 0.0, 0.0]; 2])), Role::Vector);
        g.set(Context::Point, "velocities", v(24.0));
        g.set(Context::Point, "accelerations", v(1.0));
        g.set(Context::Face, "velocities_face", v(2.0));
        let mut spec = Spec::default();
        geometry(&mut spec, &g, false);
        let text = spec.lines.join("\n");
        assert!(
            text.contains("vector3f[] velocities = [(24, 0, 0), (24, 0, 0)]"),
            "{text}"
        );
        assert!(
            text.contains("vector3f[] accelerations = [(1, 0, 0), (1, 0, 0)]"),
            "{text}"
        );
        assert!(
            !text.contains("primvars:velocities ") && !text.contains("primvars:accelerations"),
            "{text}"
        );
        let mut spec = Spec::default();
        block(&mut spec, "velocities", &v(0.0));
        assert!(
            spec.lines.contains(&"vector3f[] velocities = None".to_string()),
            "{:?}",
            spec.lines
        );
    }

    #[test]
    fn documentation_and_custom_data_are_metadata() {
        let mut s = Spec::default();
        property(&mut s, "documentation", &Value::String("A chair".into()));
        property(&mut s, "customData:asset:version", &Value::Int(3));
        property(&mut s, "customData:asset:name", &Value::String("chair".into()));
        property(&mut s, "customData:note", &Value::String("new".into()));
        property(&mut s, "customData:", &Value::Int(1));
        let mut out = String::new();
        s.write(&mut out, "chair", 0);
        assert!(out.contains("    doc = \"A chair\"\n"), "{out}");
        let custom = "    customData = {
        dictionary asset = {
            string name = \"chair\"
            int version = 3
        }
        string note = \"new\"
    }";
        assert!(out.contains(custom), "{out}");
    }

    #[test]
    fn frame_specs_merge_into_time_samples() {
        let spec = |lines: &[&str], child: bool| Spec {
            lines: lines.iter().map(|l| l.to_string()).collect(),
            children: if child {
                BTreeMap::from([("kid".to_string(), Spec::default())])
            } else {
                BTreeMap::new()
            },
            ..Default::default()
        };
        let a = spec(
            &[
                "float x = 1",
                "int[] n = [4]",
                "rel r = </a>",
                "color3f[] primvars:c = [(1, 0, 0)] (\n    interpolation = \"constant\"\n)",
            ],
            false,
        );
        let b = spec(
            &[
                "float x = 2",
                "int[] n = [4]",
                "rel r = </b>",
                "color3f[] primvars:c = [(0, 1, 0)] (\n    interpolation = \"constant\"\n)",
            ],
            true,
        );
        let mut notes = vec![];
        let m = merged(&[(1.0, &a), (2.0, &b)], "/p", &mut notes);
        assert!(
            m.lines
                .contains(&"float x.timeSamples = {\n    1: 1,\n    2: 2,\n}".to_string()),
            "{:?}",
            m.lines
        );
        assert!(m.lines.contains(&"int[] n = [4]".to_string()));
        assert!(m.lines.contains(&"rel r = </a>".to_string()));
        assert!(notes.iter().any(|n| n.contains("rel r")), "{notes:?}");
        assert!(
            m.lines
                .contains(&"color3f[] primvars:c (\n    interpolation = \"constant\"\n)".to_string()),
            "{:?}",
            m.lines
        );
        assert!(m.children.contains_key("kid"));
        assert_eq!(frame_list(1.0, 3.0, 1.0), vec![1.0, 2.0, 3.0]);
        assert_eq!(frame_list(1.0, 2.0, 0.5), vec![1.0, 1.5, 2.0]);
        assert!(frame_list(5.0, 1.0, 1.0).is_empty());
    }

    /// A cube made in Imago, as the Cube operator gives it.
    fn cube_at(path: &str) -> Prim {
        Prim::new(path.into(), crate::node_graph::nodes::create_cube(1.0))
    }

    /// Names and paths that aren't USD's (an FBX's, say) are made so, or
    /// left out, and said: what is written opens.
    #[test]
    fn names_and_targets_that_arent_usd_are_made_valid() {
        let out = std::env::temp_dir().join("xms_usd_write_test/valid_names.usda");
        let mut body = cube_at("/root/body mesh.001");
        body.material = Some("Body Mat.001".into());
        let mut ok = cube_at("/root/arm");
        ok.material = Some("/materials/skin".into());
        let (text, report) = override_layer(&[body, ok], &out, &SceneRange::default()).unwrap();
        assert!(text.contains("def Mesh \"body_mesh_001\""), "{text}");
        assert!(!text.contains("Body Mat.001"), "{text}");
        assert!(text.contains("rel material:binding = </materials/skin>"), "{text}");
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("written as /root/body_mesh_001")),
            "{report:?}"
        );
        assert!(
            report.notes.iter().any(|n| n.contains("isn't a USD path")),
            "{report:?}"
        );
        let mut attr = cube_at("/root/leg");
        attr.props = std::sync::Arc::new(
            [("my attr".to_string(), crate::core::properties::Value::Float(1.0))]
                .into_iter()
                .collect(),
        );
        let (text, _) = override_layer(&[attr], &out, &SceneRange::default()).unwrap();
        assert!(text.contains(" my_attr = "), "{text}");
    }

    #[test]
    fn a_shape_is_written_as_a_mesh_under_xforms_and_is_the_default_prim() {
        let out = std::env::temp_dir().join("xms_usd_write_test/shape_over.usda");
        let report = write_override(&[cube_at("/root/asset/cube1")], &out, &SceneRange::default()).unwrap();
        assert_eq!(report.added, 1, "{report:?}");
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "def Xform \"root\"",
            "def Xform \"asset\"",
            "def Mesh \"cube1\"",
            "defaultPrim = \"root\"",
            "upAxis = \"Y\"",
            "metersPerUnit = 1",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        assert!(!text.contains("over "), "{text}");
        // Read back: the cube is there, where it was made.
        let back = crate::usd_scene::load(&out).unwrap();
        let cube = back
            .meshes
            .iter()
            .find(|m| m.path == "/root/asset/cube1")
            .expect("the cube is read back");
        assert_eq!(cube.geo.as_ref().unwrap().points().len(), 8);

        // On its own at the default location, the cube is the default prim.
        let (text, _) = override_layer(&[cube_at("/cube")], &out, &SceneRange::default()).unwrap();
        assert!(
            text.contains("defaultPrim = \"cube\"") && text.contains("def Mesh \"cube\""),
            "{text}"
        );
    }

    #[test]
    fn collections_are_written_on_their_holders() {
        use crate::core::collections::{make, Made};
        let scene = EvalResult::Named(vec![cube_at("/set/a"), cube_at("/set/b")]);
        let inc = vec!["/set".to_string()];
        let exc = vec!["/set/b".to_string()];
        let made = |name: &'static str, location: &'static str| Made {
            name,
            location,
            includes: &inc,
            excludes: &exc,
            explicit_only: false,
        };
        let scene = make(&scene, &made("all", "/collections"));
        let scene = make(&scene, &made("more", "/collections"));
        let EvalResult::Named(prims) = make(&scene, &made("mine", "/set/a")) else {
            panic!()
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/collections.usda");
        let (text, _) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert!(
            text.contains(
                "def Scope \"collections\" (\n    prepend apiSchemas = [\"CollectionAPI:all\", \"CollectionAPI:more\"]\n)"
            ),
            "{text}"
        );
        assert!(text.contains("rel collection:all:includes = </set>"), "{text}");
        assert!(text.contains("rel collection:all:excludes = </set/b>"), "{text}");
        assert!(
            text.contains("uniform token collection:more:expansionRule = \"expandPrims\""),
            "{text}"
        );
        assert!(
            text.contains("def Mesh \"a\" (\n        prepend apiSchemas = [\"CollectionAPI:mine\"]"),
            "{text}"
        );
        // Read back as the file's collections.
        write_override(&prims, &out, &SceneRange::default()).unwrap();
        let back = crate::usd_scene::load(&out).unwrap();
        let all = back
            .tree
            .node("/collections")
            .and_then(|n| n.collections.iter().find(|c| c.name == "all").cloned())
            .expect("read back");
        assert!(all.has("/set/a") && !all.has("/set/b"));
    }

    #[test]
    fn api_schemas_are_one_list() {
        let mut spec = Spec::default();
        bind(&mut spec, Some("/m/paint"));
        api_schema(&mut spec, "CollectionAPI:a");
        api_schema(&mut spec, "CollectionAPI:a");
        assert_eq!(
            spec.meta,
            ["prepend apiSchemas = [\"MaterialBindingAPI\", \"CollectionAPI:a\"]"]
        );
    }

    /// Material Binding's result written: the materials as `def Material`s
    /// under a Scope, the bindings as `material:binding`, and read back by the
    /// USD reader Imago loads stages with.
    /// Preview and full bindings beside the one for all, and a stronger one
    /// with `bindMaterialAs`.
    #[test]
    fn purpose_bindings_and_strength_are_written() {
        use crate::core::material::Bindings;
        let mut spec = Spec::default();
        bind(&mut spec, Some("/m/paint"));
        let b = Bindings {
            preview: Some("/m/grey".into()),
            full: None,
            stronger: [true, false, false],
        };
        more_bindings(&mut spec, &b, Some("/m/paint"));
        assert_eq!(
            spec.lines,
            [
                "rel material:binding = </m/paint> (\n    bindMaterialAs = \"strongerThanDescendants\"\n)",
                "rel material:binding:preview = </m/grey>",
            ]
        );
        assert_eq!(spec.meta.len(), 1, "MaterialBindingAPI once");
    }

    #[test]
    fn bound_materials_are_written_and_read_back() {
        use crate::core::material::{bind, BindTo, Material, PreviewSurface};
        let (_, mut prims) = load("bound.usda", &stage_text());
        prims.push(cube_at("/root/cube"));
        let mut paint = PreviewSurface {
            roughness: 0.25,
            metallic: 1.0,
            ..Default::default()
        };
        paint
            .textures
            .insert("diffuseColor".into(), "textures/paint.png".into());
        paint.textures.insert("normal".into(), "textures/paint_n.png".into());
        let materials = [
            Some(Arc::new(Material::new("paint", &paint))),
            Some(Arc::new(Material::new("chrome", &PreviewSurface::default()))),
        ];
        let rows = vec!["/set".to_string(), "/root".to_string()];
        let EvalResult::Named(bound) = bind(
            Some(&EvalResult::Named(prims)),
            &materials,
            "/materials",
            &rows,
            &[BindTo::Same, BindTo::Same],
            &[],
        ) else {
            panic!()
        };

        let out = std::env::temp_dir().join("xms_usd_write_test/bound_over.usda");
        let report = write_override(&bound, &out, &SceneRange::default()).unwrap();
        assert_eq!(
            (report.changed, report.added),
            (3, 3),
            "a, b and c bound; the cube and two materials added: {report:?}"
        );
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "def Scope \"materials\"",
            "def Material \"paint\"",
            "def Shader \"PreviewSurface\"",
            "def Shader \"diffuseColorTexture\"",
            "rel material:binding = </materials/paint>",
            "rel material:binding = </materials/chrome>",
            "def Xform \"root\"",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        let back = crate::usd_scene::load(&out).unwrap();
        let material = |p: &str| {
            back.meshes
                .iter()
                .find(|m| m.path == p)
                .and_then(|m| m.material.clone())
        };
        assert_eq!(material("/set/a").as_deref(), Some("/materials/paint"));
        assert_eq!(material("/root/cube").as_deref(), Some("/materials/chrome"));
        let read = back
            .materials
            .iter()
            .find(|m| m.path == "/materials/paint")
            .expect("paint is read back");
        assert_eq!((read.roughness, read.metallic), (Some(0.25), Some(1.0)));
        assert!(
            read.textures
                .contains(&("diffuseColor".to_string(), "textures/paint.png".to_string())),
            "{:?}",
            read.textures
        );
    }

    /// Load USD in Reference mode: the file's prim at /root, its paths rebased;
    /// written as a reference on /root (with the transform from the file's axes
    /// and unit to the layer's) and edits under it, which, opened, give the
    /// prims where Imago showed them.
    #[test]
    fn a_referenced_stage_is_written_as_a_reference_and_composes_back() {
        use crate::usd_scene::LoadMode;
        let (path, _) = load("referenced.usda", &stage_text());
        let scene = crate::usd_scene::load(&path).unwrap();
        let mut prims = crate::node_graph::nodes::stage_prims(&scene, LoadMode::Reference, "/root", "").unwrap();
        let paths: Vec<&str> = prims.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(
            paths,
            vec!["/root/a", "/root/b", "/root/c"],
            "the file names no default prim: its first root prim, /set"
        );
        let b = prims.iter().position(|p| p.path == "/root/b").unwrap();
        prims[b].place = prims[b]
            .place
            .moved(Mat4::from_translation(glam::Vec3::new(2.0, 0.0, 0.0)));
        let shown: Vec<(String, Placement)> = prims.iter().map(|p| (p.path.clone(), p.place.clone())).collect();

        let out = std::env::temp_dir().join("xms_usd_write_test/referencing.usda");
        let report = write_override(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!((report.referenced, report.changed), (1, 1), "{report:?}");
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "def \"root\"",
            "prepend references = @./referenced.usda@</set>",
            "matrix4d xformOp:transform",
            "upAxis = \"Y\"",
            "defaultPrim = \"root\"",
            "over \"b\"",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        assert!(!text.contains("subLayers"), "{text}");
        // Read back: every prim where Imago showed it.
        let back = crate::usd_scene::load(&out).unwrap();
        for (path, place) in shown {
            let m = back
                .meshes
                .iter()
                .find(|m| m.path == path)
                .unwrap_or_else(|| panic!("{path} is read back"));
            let (Placement::One(now), Placement::One(was)) = (&m.place, &place) else {
                panic!("placed")
            };
            assert!(now.abs_diff_eq(*was, 1e-3), "{path}: {now} vs {was}");
        }

        // Payload: the same, written as a payload.
        let prims = crate::node_graph::nodes::stage_prims(&scene, LoadMode::Payload, "/shot/set", "").unwrap();
        let (text, _) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert!(
            text.contains("prepend payload = @./referenced.usda@</set>") && text.contains("def Xform \"shot\""),
            "{text}"
        );
    }

    /// A camera made by the Camera operator is written as a `def Camera` with
    /// its lens; a file's camera moved by a Transform as its new transform.
    /// Read back, both are where Imago showed them.
    /// A volume: a USD Volume, its box, a field per grid naming the file and
    /// the grid (a second of the same name by its index), no field for point
    /// data; a sequence's file at each frame.
    #[test]
    fn volumes_are_written_with_a_field_per_grid() {
        use crate::core::volume::{Grid, Volume};
        let grid = |name: &str, field: &str, index: usize, value_type: &str| Grid {
            name: name.into(),
            field: field.into(),
            index,
            value_type: value_type.into(),
            bounds: Some(([-1.0, 0.0, -1.0], [1.0, 2.0, 1.0])),
            ..Default::default()
        };
        let at = |frame: u32| {
            let volume = Volume {
                file: format!("/fx/smoke.{frame:04}.vdb"),
                grids: vec![
                    grid("density", "density", 0, "float"),
                    grid("density", "density_1", 1, "float"),
                    grid("points", "points", 0, "ptdataidx32"),
                ],
            };
            vec![Prim {
                volume: Some(std::sync::Arc::new(volume)),
                place: Placement::One(Mat4::IDENTITY),
                ..Prim::new("/volumes/smoke".into(), crate::types::MeshData::default())
            }]
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/volume_over.usda");
        let (text, report) = override_layer(&at(1), &out, &SceneRange::default()).unwrap();
        assert_eq!(report.added, 1);
        for line in [
            "def Volume \"smoke\"",
            "float3[] extent = [(-1, 0, -1), (1, 2, 1)]",
            "rel field:density = </volumes/smoke/density>",
            "rel field:density_1 = </volumes/smoke/density_1>",
            "def OpenVDBAsset \"density_1\"",
            "asset filePath = @/fx/smoke.0001.vdb@",
            "token fieldName = \"density\"",
            "int fieldIndex = 1",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        assert!(!text.contains("field:points"), "point data is not a field: {text}");
        let shown: Vec<(f64, Vec<Prim>)> = vec![(1.0, at(1)), (2.0, at(2))];
        write_frames(&shown, &out, &SceneRange::default()).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("asset filePath.timeSamples = {"), "{text}");
        assert!(text.contains("2: @/fx/smoke.0002.vdb@"), "{text}");
    }

    #[test]
    fn cameras_are_written_and_read_back() {
        let pass = |_: crate::types::IceGraphId, g: &Geo, _: &[crate::ice::Reference]| g.clone();
        // Placed (at the origin it has no transform to write)
        let mut camera = crate::types::NodeType::camera();
        if let Some((x, _)) = camera.xform_mut() {
            *x = crate::types::Xform::at([0.0, 1.0, 5.0], [-10.0, 0.0, 0.0]);
        }
        let Some(EvalResult::Named(made)) = crate::node_graph::nodes::evaluate_node_type(&camera, &[], &pass, 0) else {
            panic!()
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/camera_over.usda");
        let report = write_override(&made, &out, &SceneRange::default()).unwrap();
        assert_eq!(report.added, 1);
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "def Camera \"camera\"",
            "token projection = \"perspective\"",
            "float focalLength = 50",
            "matrix4d xformOp:transform",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        let back = crate::usd_scene::load(&out).unwrap();
        let cam = back
            .cameras
            .iter()
            .find(|c| c.path == "/camera")
            .expect("the camera is read back");
        assert_eq!(cam.camera.focal_length, 50.0);
        let shown = made[0].place.matrices()[0].w_axis.truncate().to_array();
        assert!(
            cam.position().iter().zip(shown).all(|(a, b)| (a - b).abs() < 1e-4),
            "{:?} vs {shown:?}",
            cam.position()
        );

        // A file's camera, moved.
        let (path, _) = load(
            "with_camera.usda",
            &format!(
                r#"#usda 1.0
def Xform "shot" {{
    def Mesh "card" {{{QUAD}    }}
    def Camera "cam" {{
        float focalLength = 35
        double3 xformOp:translate = (0, 1, 8)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }}
}}
"#
            ),
        );
        let scene = crate::usd_scene::load(&path).unwrap();
        let mut prims =
            crate::node_graph::nodes::stage_prims(&scene, crate::usd_scene::LoadMode::Sublayer, "", "").unwrap();
        let k = prims
            .iter()
            .position(|p| p.path == "/shot/cam")
            .expect("the file's camera is a primitive");
        assert_eq!(prims[k].camera.as_ref().map(|c| c.focal_length), Some(35.0));
        prims[k].place = prims[k]
            .place
            .moved(Mat4::from_translation(glam::Vec3::new(3.0, 0.0, 0.0)));
        let out = std::env::temp_dir().join("xms_usd_write_test/camera_moved.usda");
        let report = write_override(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!((report.changed, report.added), (1, 0), "only its transform: {report:?}");
        let back = crate::usd_scene::load(&out).unwrap();
        let moved = back.cameras.iter().find(|c| c.path == "/shot/cam").unwrap();
        assert!(
            (moved.position()[0] - 3.0).abs() < 1e-4 && (moved.position()[2] - 8.0).abs() < 1e-4,
            "{:?}",
            moved.position()
        );

        // A file's camera, its lens overridden by Edit Primitive: the focal
        // length written over it, and nothing else of its lens.
        let loaded =
            crate::node_graph::nodes::stage_prims(&scene, crate::usd_scene::LoadMode::Sublayer, "", "").unwrap();
        let mut edits = std::collections::BTreeMap::new();
        edits.insert("focalLength".to_string(), serde_json::json!(85.0));
        let edited = crate::core::edit_primitive::edit(
            &EvalResult::Named(loaded),
            &["/shot/cam".to_string()],
            crate::core::edit_primitive::EditKind::Camera,
            &edits,
        );
        let EvalResult::Named(edited) = edited else { panic!() };
        let out = std::env::temp_dir().join("xms_usd_write_test/camera_lens.usda");
        let report = write_override(&edited, &out, &SceneRange::default()).unwrap();
        assert_eq!((report.changed, report.added), (1, 0), "{report:?}");
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("float focalLength = 85"), "{text}");
        assert!(!text.contains("horizontalAperture"), "{text}");
        let back = crate::usd_scene::load(&out).unwrap();
        let lens = back.cameras.iter().find(|c| c.path == "/shot/cam").unwrap();
        assert_eq!(lens.camera.focal_length, 85.0);
    }

    /// The render operators' prims are written as `def RenderSettings`,
    /// `RenderProduct` and `RenderVar` under Scopes, with their relationships,
    /// and the layer names the RenderSettings prim. Read back, they are prims
    /// of those types.
    #[test]
    fn render_prims_are_written_and_read_back() {
        use crate::core::render::{self, RendererSettings, SceneSettings};
        let cube = cube_at("/set/cube");
        let cam = Prim {
            camera: Some(Arc::new(Default::default())),
            ..Prim::new("/cam".into(), MeshData::default())
        };
        let scene = render::scene_settings(Some(&EvalResult::Named(vec![cube, cam])), &SceneSettings::default());
        let EvalResult::Named(prims) =
            render::renderer_settings(Some(&scene), &RendererSettings::for_renderer("arnold"))
        else {
            panic!()
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/render.usda");
        let report = write_override(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!(
            report.added, 5,
            "cube, camera, settings, product, the RGBA var: {report:?}"
        );
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "renderSettingsPrimPath = \"/Render/Settings\"",
            "def Scope \"Render\"",
            "def RenderSettings \"Settings\"",
            "def Scope \"Products\"",
            "def RenderProduct \"beauty\"",
            "def Scope \"Vars\"",
            "def RenderVar \"RGBA\"",
            "uniform int2 resolution = (1920, 1080)",
            "rel camera = </cam>",
            "rel products = </Render/Products/beauty>",
            "rel orderedVars = </Render/Products/Vars/RGBA>",
            "uniform string sourceName = \"RGBA\"",
            "string driver:parameters:aov:name = \"RGBA\"",
            "int arnold:global:AA_samples = 3",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        let back = crate::usd_scene::load(&out).unwrap();
        for (path, ty) in [
            ("/Render/Settings", "RenderSettings"),
            ("/Render/Products/beauty", "RenderProduct"),
            ("/Render/Products/Vars/RGBA", "RenderVar"),
        ] {
            assert!(
                back.tree.nodes.iter().any(|n| n.path == path && n.type_name == ty),
                "{path} read back as a {ty}"
            );
        }
    }

    /// A file's RenderSettings prim is found without a wire and changed with an
    /// `over`; the AOVs go on the file's product, appended to its own.
    #[test]
    fn a_files_render_settings_are_changed_with_overs() {
        use crate::core::render::{self, RendererSettings};
        let (path, _) = load(
            "with_render.usda",
            &format!(
                r#"#usda 1.0
def Xform "set" {{
    def Mesh "card" {{{QUAD}    }}
}}
def Scope "Render" {{
    def RenderSettings "rs" {{
        uniform int2 resolution = (640, 480)
    }}
    def Scope "Products" {{
        def RenderProduct "main" {{
        }}
    }}
}}
"#
            ),
        );
        let scene = crate::usd_scene::load(&path).unwrap();
        let prims =
            crate::node_graph::nodes::stage_prims(&scene, crate::usd_scene::LoadMode::Sublayer, "", "").unwrap();
        let EvalResult::Named(prims) = render::renderer_settings(
            Some(&EvalResult::Named(prims)),
            &RendererSettings::for_renderer("arnold"),
        ) else {
            panic!()
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/render_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!(report.changed, 2, "the settings and the product: {report:?}");
        for line in [
            "over \"rs\"",
            "int arnold:global:AA_samples = 3",
            "over \"main\"",
            "append rel orderedVars = [</Render/Products/Vars/RGBA>]",
            "def Scope \"Vars\"",
            "def RenderVar \"RGBA\"",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        assert!(
            !text.contains("def RenderSettings") && !text.contains("renderSettingsPrimPath"),
            "the file's prim is not made again:\n{text}"
        );
    }

    /// A light the Light operator made is written as its UsdLux type with every
    /// value; a file's lights are read with their values, and one moved by a
    /// Transform is written as its new transform.
    #[test]
    fn lights_are_written_and_read_back() {
        use crate::core::light::{Light, LightType};
        use crate::core::properties::Value;
        let pass = |_: crate::types::IceGraphId, g: &Geo, _: &[crate::ice::Reference]| g.clone();
        let mut rect = Light::new(LightType::Rect);
        rect.set("inputs:width", Value::Float(2.0));
        rect.set("inputs:intensity", Value::Float(5.0));
        let mut made = vec![];
        // Each named as its operator would be: `/lights/$OPNAME`.
        for (name, l) in [
            ("dome", Light::new(LightType::Dome)),
            ("rect", rect),
            ("point", Light::point()),
        ] {
            let _o = crate::core::vars::operator(name);
            let Some(EvalResult::Named(p)) =
                crate::node_graph::nodes::evaluate_node_type(&crate::types::NodeType::light(l), &[], &pass, 0)
            else {
                panic!()
            };
            made.extend(p);
        }
        let out = std::env::temp_dir().join("xms_usd_write_test/lights.usda");
        let report = write_override(&made, &out, &SceneRange::default()).unwrap();
        assert_eq!(report.added, 3);
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "def Xform \"lights\"",
            "def DomeLight \"dome\"",
            "uniform token poleAxis = \"scene\"",
            "float guideRadius = 1",
            "def RectLight \"rect\"",
            "float inputs:width = 2",
            "float inputs:intensity = 5",
            "def SphereLight \"point\"",
            "bool treatAsPoint = true",
            "matrix4d xformOp:transform",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        let back = crate::usd_scene::load(&out).unwrap();
        let find = |p: &str| {
            back.lights
                .iter()
                .find(|l| l.path == p)
                .unwrap_or_else(|| panic!("{p} read back"))
        };
        assert_eq!(find("/lights/dome").light.kind, LightType::Dome);
        let r = find("/lights/rect");
        assert_eq!(
            (r.light.float("inputs:width"), r.light.float("inputs:intensity")),
            (2.0, 5.0)
        );
        assert!(find("/lights/point").light.is_point());

        // A file's light, moved.
        let (path, _) = load(
            "with_light.usda",
            &format!(
                r#"#usda 1.0
def Xform "set" {{
    def Mesh "card" {{{QUAD}    }}
    def DistantLight "sun" {{
        float inputs:angle = 1
    }}
}}
"#
            ),
        );
        let scene = crate::usd_scene::load(&path).unwrap();
        let mut prims =
            crate::node_graph::nodes::stage_prims(&scene, crate::usd_scene::LoadMode::Sublayer, "", "").unwrap();
        let k = prims
            .iter()
            .position(|p| p.path == "/set/sun")
            .expect("the file's light is a primitive");
        let sun = prims[k].light.clone().unwrap();
        assert_eq!(
            (sun.kind, sun.float("inputs:angle"), sun.float("inputs:intensity")),
            (LightType::Distant, 1.0, 50000.0),
            "UsdLux's fallback for a distant light"
        );
        prims[k].place = prims[k]
            .place
            .moved(Mat4::from_translation(glam::Vec3::new(0.0, 5.0, 0.0)));
        let out = std::env::temp_dir().join("xms_usd_write_test/light_moved.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!(
            (report.changed, report.added),
            (1, 0),
            "only its transform: {report:?}\n{text}"
        );
        assert!(
            text.contains("over \"sun\"") && text.contains("xformOp:transform") && !text.contains("DistantLight"),
            "{text}"
        );
    }

    #[test]
    fn a_shape_beside_a_stage_is_added_in_the_scene_axes() {
        let (_, mut prims) = load("with_shape.usda", &stage_text());
        prims.push(cube_at("/props/cube"));
        let out = std::env::temp_dir().join("xms_usd_write_test/with_shape_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!((report.changed, report.added), (0, 1), "{report:?}");
        assert!(
            text.contains("defaultPrim = \"set\"") && text.contains("def Xform \"props\""),
            "{text}"
        );
        assert!(!text.contains("over \"set\""), "the stage is untouched: {text}");
        // Written in the scene's Y-up metres, it reads back where Imago drew it.
        std::fs::write(&out, &text).unwrap();
        let back = crate::usd_scene::load(&out).unwrap();
        let cube = back
            .meshes
            .iter()
            .find(|m| m.path == "/props/cube")
            .expect("the cube is read back");
        let world = Prim {
            place: cube.place.clone(),
            ..Prim::new(cube.path.clone(), (*cube.mesh).clone())
        }
        .world()
        .into_owned();
        let bounds = |vs: &[[f32; 3]]| {
            vs.iter().fold(
                (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
                |(lo, hi), v| (lo.min(glam::Vec3::from(*v)), hi.max(glam::Vec3::from(*v))),
            )
        };
        let (lo, hi) = bounds(&world.vertices);
        assert!(
            lo.abs_diff_eq(glam::Vec3::splat(-0.5), 1e-3) && hi.abs_diff_eq(glam::Vec3::splat(0.5), 1e-3),
            "{lo} {hi}"
        );
    }

    #[test]
    fn a_prim_without_a_path_is_listed_as_not_written() {
        let out = std::env::temp_dir().join("xms_usd_write_test/no_path_over.usda");
        let (_, report) = override_layer(&[cube_at("")], &out, &SceneRange::default()).unwrap();
        assert_eq!((report.added, report.skipped.len()), (0, 1), "{report:?}");
    }

    #[test]
    fn set_attribute_values_are_written_on_their_prims() {
        use crate::core::properties::SetContext;
        use crate::core::set_attribute::{set_attributes, SetRow};
        use crate::types::EvalResult;
        let (_, prims) = load("set_attribute.usda", &stage_text());
        let row = |context, name: &str, value| SetRow {
            context,
            name: name.into(),
            value,
            keys: vec![],
        };
        let at = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let set = |input: Vec<Prim>, rows: &[SetRow], l: &[&str]| match set_attributes(
            &EvalResult::Named(input),
            rows,
            &at(l),
        ) {
            EvalResult::Named(p) => p,
            _ => panic!("primitives"),
        };
        // On a mesh: a constant primvar and properties. On the group: kind.
        let prims = set(
            prims,
            &[
                row(SetContext::Object, "displayColor", Value::Color3f([1.0, 0.0, 0.0])),
                row(SetContext::Property, "doubleSided", Value::Bool(true)),
                row(
                    SetContext::Property,
                    "userProperties:assetId",
                    Value::String("a-1".into()),
                ),
            ],
            &["/set/a"],
        );
        let prims = set(
            prims,
            &[row(SetContext::Property, "kind", Value::Token("assembly".into()))],
            &["/set"],
        );
        let prims = set(
            prims,
            &[row(
                SetContext::Property,
                "visibility",
                Value::Token("invisible".into()),
            )],
            &["/set/b"],
        );

        let out = std::env::temp_dir().join("xms_usd_write_test/set_attribute_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!(
            (report.changed, report.deactivated, report.added),
            (3, 0, 0),
            "{report:?}\n{text}"
        );
        for line in [
            "over \"set\" (\n    kind = \"assembly\"\n)",
            "color3f[] primvars:displayColor = [(1, 0, 0)] (\n    interpolation = \"constant\"",
            "uniform bool doubleSided = true",
            "string userProperties:assetId = \"a-1\"",
            "token visibility = \"invisible\"",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        // Read back: b is invisible, so not drawn; a carries its colour.
        std::fs::write(&out, &text).unwrap();
        let back = crate::usd_scene::load(&out).unwrap();
        assert!(back.meshes.iter().all(|m| m.path != "/set/b"), "b is invisible");
        let a = back.meshes.iter().find(|m| m.path == "/set/a").expect("a is there");
        assert!(a.geo.as_ref().unwrap().attr(Context::Object, "displayColor").is_some());

        // A group deactivated: one opinion on it, nothing below it written.
        let two = format!("#usda 1.0\ndef Xform \"set\" {{\n    def Mesh \"a\" {{{QUAD}    }}\n}}\ndef Xform \"props\" {{\n    def Mesh \"b\" {{{QUAD}    }}\n}}\n");
        let (_, prims) = load("set_attribute_off.usda", &two);
        let prims = set(
            prims,
            &[row(SetContext::Property, "active", Value::Bool(false))],
            &["/props"],
        );
        assert_eq!(
            prims.iter().map(|p| p.path.as_str()).collect::<Vec<_>>(),
            vec!["/set/a"],
            "what is below /props left the scene"
        );
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!((report.changed, report.deactivated), (1, 0), "{report:?}\n{text}");
        assert!(
            text.contains("over \"props\" (\n    active = false\n)") && !text.contains("\"b\""),
            "{text}"
        );
    }

    #[test]
    fn values_on_the_xforms_above_a_shape_are_written_there() {
        use crate::core::properties::SetContext;
        use crate::core::set_attribute::{set_attributes, SetRow};
        use crate::types::EvalResult;
        let rows = [
            SetRow {
                context: SetContext::Object,
                name: "displayColor".into(),
                value: Value::Color3f([0.0, 1.0, 0.0]),
                keys: vec![],
            },
            SetRow {
                context: SetContext::Property,
                name: "visibility".into(),
                value: Value::Token("invisible".into()),
                keys: vec![],
            },
        ];
        let shapes = vec![
            cube_at("/root/asset/geo/cube1"),
            cube_at("/root/asset/geo/cube2"),
            cube_at("/root/other"),
        ];
        let EvalResult::Named(prims) =
            set_attributes(&EvalResult::Named(shapes), &rows, &["/root/asset/geo".to_string()])
        else {
            panic!()
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/above_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert_eq!((report.added, report.changed), (3, 1), "once, on the Xform: {report:?}");
        assert_eq!(text.matches("primvars:displayColor").count(), 1, "{text}");
        for line in [
            "def Xform \"geo\"",
            "color3f primvars:displayColor = (0, 1, 0) (\n    interpolation = \"constant\"",
            "token visibility = \"invisible\"",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        // Read back: what is below the invisible Xform is not drawn.
        std::fs::write(&out, &text).unwrap();
        let back = crate::usd_scene::load(&out).unwrap();
        let paths: Vec<&str> = back.meshes.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths, vec!["/root/other"], "{text}");
    }

    /// A point instancer made in Imago (an ICE Instancer): written as a
    /// `PointInstancer` with its prototypes below it, and read back with its
    /// instances where they were.
    #[test]
    fn a_point_instancer_made_in_imago_is_written_whole() {
        use crate::core::geo::{Attr, Column, Context, Geo, Role};
        use crate::types::InstancedBy;
        let mut geo = Geo::from_points(vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
        geo.set(
            Context::Point,
            "protoIndex",
            Attr::new(Column::Int(Arc::new(vec![0, 0])), Role::None),
        );
        geo.set(
            Context::Point,
            "orient",
            Attr::new(Column::Quat(Arc::new(vec![[0.0, 0.0, 0.0, 1.0]; 2])), Role::None),
        );
        geo.set(
            Context::Point,
            "scale",
            Attr::new(Column::Vec3(Arc::new(vec![[1.0; 3], [2.0; 3]])), Role::None),
        );
        let geo = Arc::new(geo);
        let place = Placement::One(Mat4::IDENTITY);
        let instancer = Prim {
            geo: Some(geo.clone()),
            place: place.clone(),
            instancing: Some(Arc::new(vec!["/set/scatter/Prototypes/box".into()])),
            ..Prim::new("/set/scatter".into(), geo.to_mesh())
        };
        let by = InstancedBy {
            instancer: "/set/scatter".into(),
            index: 0,
            inside: Mat4::IDENTITY,
            hidden: Arc::new(vec![]),
            geo: geo.clone(),
            place: place.clone(),
            file: None,
        };
        let quad = Geo::from_polygons(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            vec![4],
            vec![0, 1, 2, 3],
        );
        let proto = Prim {
            geo: Some(Arc::new(quad.clone())),
            place: Placement::Many(crate::core::instancing::copies(&geo, &place, &by).into()),
            instanced_by: Some(Arc::new(by)),
            ..Prim::new("/set/scatter/Prototypes/box".into(), quad.to_mesh())
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/made_instancer.usda");
        write_override(&[instancer, proto], &out, &SceneRange::default()).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "def PointInstancer \"scatter\"",
            "rel prototypes = [</set/scatter/Prototypes/box>]",
            "int[] protoIndices = [0, 0]",
            "point3f[] positions = [(0, 0, 0), (5, 0, 0)]",
            "quath[] orientations = [(1, 0, 0, 0), (1, 0, 0, 0)]",
            "float3[] scales",
            "def Mesh \"box\"",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        // The prototype is not placed at the instances: its own place only.
        let after = &text[text.find("def Mesh \"box\"").unwrap()..];
        assert!(!after.contains("xformOp:transform"), "{text}");
        let back = crate::usd_scene::load(&out).unwrap();
        assert_eq!(back.instancers.len(), 1, "{text}");
        assert_eq!(back.instancers[0].geo.points(), &[[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
    }

    /// An Instancer's prototype taken from a file, as the file has it: a
    /// reference to the file's prim, placed where its stage has it; changed
    /// after, written whole.
    #[test]
    fn a_prototype_from_a_file_is_a_reference_to_it() {
        use crate::core::geo::Geo;
        use crate::types::{InstancedBy, ProtoFile};
        let dir = std::env::temp_dir().join("xms_usd_write_test/proto_ref");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("tree.usda");
        std::fs::write(&file, "#usda 1.0\n").unwrap();
        let points = Arc::new(Geo::from_points(vec![[0.0; 3], [5.0, 0.0, 0.0]]));
        let place = Placement::One(Mat4::IDENTITY);
        let instancer = Prim {
            geo: Some(points.clone()),
            place: place.clone(),
            instancing: Some(Arc::new(vec!["/scatter/Prototypes/tree".into()])),
            ..Prim::new("/scatter".into(), points.to_mesh())
        };
        let leaf = Arc::new(Geo::from_polygons(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            vec![4],
            vec![0, 1, 2, 3],
        ));
        let proto = |geo: Arc<Geo>| {
            let f = ProtoFile {
                root: "/scatter/Prototypes/tree".into(),
                source: file.clone(),
                prim: "/assets/tree".into(),
                world: glam::DMat4::from_translation(glam::DVec3::new(0.0, 2.0, 0.0)),
                geo: Some(leaf.clone()),
                material: None,
                as_read: true,
            };
            let by = InstancedBy {
                instancer: "/scatter".into(),
                index: 0,
                inside: Mat4::IDENTITY,
                hidden: Arc::new(vec![]),
                geo: points.clone(),
                place: place.clone(),
                file: Some(Arc::new(f)),
            };
            Prim {
                geo: Some(geo.clone()),
                place: Placement::Many(crate::core::instancing::copies(&points, &place, &by).into()),
                instanced_by: Some(Arc::new(by)),
                ..Prim::new("/scatter/Prototypes/tree/leaf".into(), geo.to_mesh())
            }
        };
        let out = dir.join("over.usda");
        let (text, _) =
            override_layer(&[instancer.clone(), proto(leaf.clone())], &out, &SceneRange::default()).unwrap();
        assert!(
            text.contains("def \"tree\" (\n            prepend references = @./tree.usda@</assets/tree>\n        )"),
            "{text}"
        );
        assert!(text.contains("(0, 2, 0, 1)"), "placed where its stage has it: {text}");
        assert!(!text.contains("def Mesh \"leaf\""), "{text}");
        // Changed after the Instancer: the geometry, written whole.
        let mut moved = (*leaf).clone();
        moved.points_mut()[0] = [0.0, 3.0, 0.0];
        let (text, report) =
            override_layer(&[instancer, proto(Arc::new(moved))], &out, &SceneRange::default()).unwrap();
        assert!(!text.contains("references"), "{text}");
        assert!(text.contains("def Mesh \"leaf\""), "{text}");
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("its geometry changed after the Instancer")),
            "said why: {report:?}"
        );
    }

    /// A file instancer's prototype edited: an `over` on it, every copy
    /// changing; not reported as not written.
    #[test]
    fn a_file_instancer_s_prototype_takes_edits() {
        let text = format!(
            r#"#usda 1.0
def PointInstancer "inst" {{
    rel prototypes = [</inst/protos/box>]
    int[] protoIndices = [0, 0]
    point3f[] positions = [(0, 0, 0), (5, 0, 0)]
    def Scope "protos" {{
        def Mesh "box" {{{QUAD}    }}
    }}
}}
"#
        );
        let path = std::env::temp_dir().join("xms_usd_write_test/instancer_proto.usda");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let mut prims = prims_of(&path);
        let b = prims
            .iter_mut()
            .find(|p| p.path.ends_with("/box"))
            .expect("the prototype");
        let mut g = (**b.geo.as_ref().unwrap()).clone();
        g.points_mut()[0] = [0.0, 3.0, 0.0];
        b.geo = Some(Arc::new(g));
        let out = std::env::temp_dir().join("xms_usd_write_test/instancer_proto_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert!(report.skipped.is_empty(), "{report:?}");
        assert!(text.contains("over \"box\""), "{text}");
        assert!(text.contains("(0, 3, 0)"), "{text}");
    }

    /// A point instancer whose points moved: its positions are written, its
    /// prototypes' copies are not edits of their own, and read back the
    /// instances are where they were moved.
    #[test]
    fn a_point_instancer_writes_its_arrays() {
        use crate::types::EvalResult;
        let text = format!(
            r#"#usda 1.0
def PointInstancer "inst" {{
    rel prototypes = [</inst/protos/box>]
    int[] protoIndices = [0, 0]
    point3f[] positions = [(0, 0, 0), (5, 0, 0)]
    def Scope "protos" {{
        def Mesh "box" {{{QUAD}    }}
    }}
}}
"#
        );
        let path = std::env::temp_dir().join("xms_usd_write_test/instancer.usda");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let scene = crate::usd_scene::load(&path).unwrap();
        assert_eq!(scene.instancers.len(), 1);
        // As Load USD gives it: the prototype mesh, and the instancer.
        let inst = &scene.instancers[0];
        let mut prims = prims_of(&path);
        prims.iter_mut().for_each(|p| {
            p.instanced_by = inst
                .members
                .iter()
                .find(|(m, _, _)| *m == p.path)
                .map(|(_, index, inside)| {
                    Arc::new(crate::types::InstancedBy {
                        instancer: inst.path.clone(),
                        index: *index,
                        inside: *inside,
                        hidden: inst.hidden.clone(),
                        geo: inst.geo.clone(),
                        place: inst.place.clone(),
                        file: None,
                    })
                });
        });
        let mut moved = (*inst.geo).clone();
        moved.points_mut()[1] = [7.0, 0.0, 0.0];
        prims.push(Prim {
            // The same stage as the prototype mesh, as Load USD gives them.
            geo: Some(Arc::new(moved)),
            place: inst.place.clone(),
            stage: prims[0].stage.clone(),
            instancing: Some(inst.prototypes.clone()),
            source: Some(Arc::new(Source {
                geo: inst.geo.clone(),
                place: inst.place.clone(),
                material: None,
                purpose: inst.purpose,
            })),
            ..Prim::new(inst.path.clone(), (*inst.mesh).clone())
        });
        let EvalResult::Named(prims) = crate::core::instancing::sync(EvalResult::Named(prims)) else {
            panic!()
        };
        let box_ = prims.iter().find(|p| p.path.ends_with("box")).unwrap();
        assert_eq!(box_.place.matrices()[1].w_axis.x, 7.0, "the copies follow the points");

        let out = std::env::temp_dir().join("xms_usd_write_test/instancer_over.usda");
        let (text, report) = override_layer(&prims, &out, &SceneRange::default()).unwrap();
        assert!(text.contains("point3f[] positions = [(0, 0, 0), (7, 0, 0)]"), "{text}");
        assert_eq!(
            text.matches("instancer.usda@").count(),
            1,
            "one stage, one sublayer: {text}"
        );
        assert!(
            report.skipped.is_empty() && report.changed == 1,
            "only the instancer: {report:?}\n{text}"
        );
        std::fs::write(&out, &text).unwrap();
        let back = crate::usd_scene::load(&out).unwrap();
        let b = back
            .meshes
            .iter()
            .find(|m| m.path.ends_with("box"))
            .expect("the prototype is read back");
        assert_eq!(b.place.matrices().len(), 2);
        assert!((b.place.matrices()[1].w_axis.x - 7.0).abs() < 1e-4);
    }

    /// A group of a file moved by Edit Primitive is written as its own
    /// transform, the file's hierarchy kept: the meshes below it get none of
    /// their own, and read back they are where Imago showed them.
    #[test]
    fn a_moved_group_is_written_on_the_group() {
        let (_, prims) = load(
            "group_moved.usda",
            &format!(
                r#"#usda 1.0
def Xform "set" {{
    def Xform "table" {{
        double3 xformOp:translate = (2, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        def Mesh "top" {{{QUAD}        }}
        def Mesh "leg" {{{QUAD}        }}
    }}
}}
"#
            ),
        );
        let mut edits = BTreeMap::new();
        edits.insert("translate".to_string(), serde_json::json!([2.0, 3.0, 0.0]));
        let EvalResult::Named(edited) = crate::core::edit_primitive::edit(
            &EvalResult::Named(prims),
            &["/set/table".to_string()],
            crate::core::edit_primitive::EditKind::Xform,
            &edits,
        ) else {
            panic!()
        };
        let shown: Vec<f32> = edited
            .iter()
            .map(|p| p.place.matrices().first().map_or(0.0, |m| m.w_axis.y))
            .collect();
        assert!(shown.iter().all(|y| (y - 3.0).abs() < 1e-5), "{shown:?}");
        let out = std::env::temp_dir().join("xms_usd_write_test/group_moved_over.usda");
        write_override(&edited, &out, &SceneRange::default()).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        assert_eq!(
            text.matches("xformOp:transform =").count(),
            1,
            "on the group alone:\n{text}"
        );
        let group = text.find("over \"table\"").expect("an over on the group");
        let op = text.find("xformOp:transform").unwrap();
        let mesh = text.find("\"top\"").unwrap_or(usize::MAX);
        assert!(group < op && op < mesh, "{text}");
        let back = prims_of(&out);
        assert!(back.iter().all(|p| p
            .place
            .matrices()
            .first()
            .is_some_and(|m| (m.w_axis.y - 3.0).abs() < 1e-5)));
    }

    /// A file's group reparented is a reference to it at its new path, the old
    /// one deactivated; its binding to a material outside it is written again.
    /// Read back, its meshes are where they were in the world.
    #[test]
    fn a_reparented_group_is_a_reference_at_its_new_path() {
        let (_, prims) = load(
            "reparented.usda",
            &format!(
                r#"#usda 1.0
def Xform "set" {{
    double3 xformOp:translate = (2, 0, 0)
    uniform token[] xformOpOrder = ["xformOp:translate"]
    def Mesh "top" {{{QUAD}        rel material:binding = </mtl/wood>
    }}
}}
def Xform "world" {{
    double3 xformOp:translate = (0, 5, 0)
    uniform token[] xformOpOrder = ["xformOp:translate"]
}}
def Scope "mtl" {{
    def Material "wood" {{
    }}
}}
"#
            ),
        );
        let shown: Vec<Placement> = prims.iter().map(|p| p.place.clone()).collect();
        let EvalResult::Named(moved) = crate::core::reparent::reparent(
            &EvalResult::Named(prims),
            &["/set".to_string()],
            "/world",
            crate::core::reparent::ReparentMode::Primitives,
            true,
        ) else {
            panic!()
        };
        let out = std::env::temp_dir().join("xms_usd_write_test/reparented_over.usda");
        write_override(&moved, &out, &SceneRange::default()).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        for line in [
            "prepend references = @./reparented.usda@</set>",
            "active = false",
            "rel material:binding = </mtl/wood>",
            "matrix4d xformOp:transform",
        ] {
            assert!(text.contains(line), "{line} missing in\n{text}");
        }
        let back = prims_of(&out);
        let top = back
            .iter()
            .find(|p| p.path == "/world/set/top")
            .expect("at its new path");
        assert!(!back.iter().any(|p| p.path == "/set/top"), "gone from the old one");
        let (Placement::One(now), Placement::One(was)) = (&top.place, &shown[0]) else {
            panic!("placed")
        };
        assert!(now.abs_diff_eq(*was, 1e-4), "{now} vs {was}");
    }

    #[test]
    fn opinions_on_a_prim_without_geometry() {
        let mut spec = Spec::default();
        let mut o = Opinions::default();
        o.primvars.insert("variant".into(), Value::Int(3));
        o.props.insert("active".into(), Value::Bool(false));
        o.props.insert("purpose".into(), Value::Token("guide".into()));
        opinions(&mut spec, &o, false);
        assert_eq!(
            spec.lines[0],
            "int primvars:variant = 3 (\n    interpolation = \"constant\"\n)"
        );
        assert_eq!(spec.lines[1], "uniform token purpose = \"guide\"");
        assert_eq!(spec.meta, vec!["active = false".to_string()]);
    }

    #[test]
    fn primvars_keep_their_interpolation_indices_and_type() {
        let mut spec = Spec::default();
        let st = Attr::indexed(
            Column::Vec2(Arc::new(vec![[0.0, 0.0], [1.0, 1.0]])),
            vec![0, 1, 1, 0],
            Role::TexCoord,
        );
        attribute(&mut spec, Context::Corner, "st", &st);
        assert!(
            spec.lines[0].starts_with("texCoord2f[] primvars:st = [(0, 0), (1, 1)]"),
            "{}",
            spec.lines[0]
        );
        assert!(spec.lines[0].contains("interpolation = \"faceVarying\""));
        assert_eq!(spec.lines[1], "int[] primvars:st:indices = [0, 1, 1, 0]");
        block(
            &mut spec,
            "displayColor",
            &Attr::new(Column::Vec3(Arc::new(vec![[1.0, 0.0, 0.0]])), Role::Color),
        );
        assert_eq!(spec.lines[2], "color3f[] primvars:displayColor = None");
    }

    /// A mesh's Mesh Colors are written on it: each channel's levels and
    /// samples, beside its primvar at the points.
    #[test]
    fn mesh_colors_are_written_on_the_mesh() {
        use xms_geo::mesh_colors::{Layout, MeshColors};
        let mut g = Geo::from_polygons(
            vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            vec![4],
            vec![0, 3, 2, 1],
        );
        let layout = Arc::new(Layout::new(&g.topology, 4, vec![1]).unwrap());
        let values: Vec<f32> = (0..layout.len()).map(|i| i as f32 * 0.5).collect();
        g.set_mesh_colors(
            "density",
            MeshColors {
                layout,
                values: Arc::new(values),
            },
        );
        let mut spec = Spec::default();
        geometry(&mut spec, &g, false);
        let text = spec.lines.join("\n");
        assert!(
            text.contains("uniform uchar[] xms:meshColors:density:levels = [1]"),
            "{text}"
        );
        assert!(
            text.contains("float[] xms:meshColors:density = [0, 0.5, 1, 1.5, 2, 2.5, 3, 3.5, 4]"),
            "{text}"
        );
        assert!(text.contains("primvars:density"), "the points' values too");
    }
}
