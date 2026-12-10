pub mod ui;

use std::collections::BTreeSet;

use crate::core::geo::Context;
use crate::types::{EvalResult, MeshData, NodeId, Prim, PrimVar, PrimVarInterp};

/// What the Primitive Inspector shows: the scene at the operator with the view
/// flag, all of it, or the rows selected in the Scene Explorer and what is
/// below them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub node: Option<NodeId>,
    pub paths: Vec<String>,
}

/// One primitive the inspector lists: its geometry (where it is drawn, or in
/// its own space when instanced), its path, and where it is placed (column-major,
/// as `intrinsic:transform` gives it). Read as its geometry.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub mesh: MeshData,
    pub path: String,
    pub transform: [f64; 16],
    /// Its primvars that are a list per element (ICE's lists stored with Set
    /// Data), shown `[a, b, c]` in one cell.
    pub lists: Vec<String>,
    /// Its attributes of whole numbers (int or bool).
    pub ints: Vec<String>,
}

impl From<MeshData> for Part {
    /// Geometry with no path, where it is.
    fn from(mesh: MeshData) -> Part {
        Part {
            mesh,
            path: String::new(),
            transform: glam::Mat4::IDENTITY.to_cols_array().map(|x| x as f64),
            lists: vec![],
            ints: vec![],
        }
    }
}

impl std::ops::Deref for Part {
    type Target = MeshData;
    fn deref(&self) -> &MeshData {
        &self.mesh
    }
}

/// The primitives of a scene at or below any of `paths` (all of them with
/// none), each where it is drawn. `/set` takes `/set` and `/set/a`, not
/// `/settle`.
///
/// Instanced geometry is listed once, in its own space, not once per copy: a
/// point instancer's prototypes (placed at its points), and the meshes of
/// native instances (shared by every instance of a prototype). A point
/// instancer itself is listed as its points, one per instance. So what is
/// listed grows with the geometry there is, not with the copies drawn.
pub fn scene_parts(scene: EvalResult, paths: &[String]) -> Vec<Part> {
    match scene {
        EvalResult::Named(prims) => shown(&prims, paths)
            .into_iter()
            .map(|(p, placed)| {
                let at = match p.place.matrices() {
                    [one] if placed => *one,
                    _ => glam::Mat4::IDENTITY,
                };
                let (mesh, lists, ints) = part(p, placed);
                Part {
                    mesh,
                    path: p.path.clone(),
                    transform: at.to_cols_array().map(|x| x as f64),
                    lists,
                    ints,
                }
            })
            .collect(),
        scene => scene.into_parts().into_iter().map(Part::from).collect(),
    }
}

/// What the inspector would list, as its tabs count it: worked out from the
/// primitives as they are, without copying or placing any of them. The
/// geometry itself (`scene_parts`) is made only when a geometry tab is opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub points: usize,
    /// How many attributes each context holds (in `Context::ALL`'s order),
    /// told apart by name across the primitives listed: what its tab shows
    /// besides the intrinsics.
    pub attributes: [usize; 4],
}

impl Summary {
    /// Whether there is any geometry to list.
    pub fn any(&self) -> bool {
        self.points > 0
    }

    /// How many attributes `ctx` holds.
    pub fn attributes(&self, ctx: Context) -> usize {
        Context::ALL
            .iter()
            .position(|c| *c == ctx)
            .map_or(0, |i| self.attributes[i])
    }
}

/// The counts of what `scene_parts` would list.
pub fn scene_summary(scene: &EvalResult, paths: &[String]) -> Summary {
    let mut names: [BTreeSet<String>; 4] = Default::default();
    let points = match scene {
        // Listed once each: placing a primitive does not change its counts.
        EvalResult::Named(prims) => shown(prims, paths)
            .into_iter()
            .map(|(p, _)| {
                attribute_names(Some(p), &p.mesh, &mut names);
                p.mesh.point_count()
            })
            .sum(),
        EvalResult::Single(m) => {
            attribute_names(None, m, &mut names);
            m.point_count()
        }
        EvalResult::Anim(_) | EvalResult::Material(_) | EvalResult::Image(..) => 0,
    };
    Summary {
        points,
        attributes: names.map(|n| n.len()),
    }
}

/// The names of the attributes `mesh` (of `prim`, when it is one) holds, into
/// `names` by context (`Context::ALL`'s order), as its tabs list them: from
/// its geometry when that is what the mesh views (`part`), else the mesh's
/// own; the Object values it inherits too.
fn attribute_names(prim: Option<&Prim>, mesh: &MeshData, names: &mut [BTreeSet<String>; 4]) {
    use crate::core::geo::{NORMALS, POINTS, UV_NAMES};
    let slot = |ctx: Context| Context::ALL.iter().position(|c| *c == ctx).unwrap_or(0);
    let geo = prim.and_then(|p| p.geo.as_deref());
    match geo.filter(|g| g.point_count() == mesh.point_count()) {
        Some(g) => {
            // A polygon mesh's UVs are listed per corner; curves' and points'
            // where they are, by their own name.
            let polygons = matches!(g.topology, crate::core::geo::Topology::Mesh { .. });
            for ctx in Context::ALL {
                for (name, _) in g.attrs(ctx) {
                    // Named as the tabs name them.
                    let (name, ctx) = match name {
                        POINTS => ("P", ctx),
                        NORMALS => ("N", ctx),
                        n if polygons && UV_NAMES.contains(&n) => ("uv", Context::Corner),
                        n => (n, ctx),
                    };
                    names[slot(ctx)].insert(name.to_string());
                }
            }
        }
        None => {
            let point = &mut names[slot(Context::Point)];
            point.insert("P".into());
            if !mesh.normals.is_empty() {
                point.insert("N".into());
            }
            if !mesh.widths.is_empty() && !mesh.points.is_empty() {
                point.insert("widths".into());
            }
            if !mesh.uvs.is_empty() {
                names[slot(Context::Corner)].insert("uv".into());
            }
            for pv in &mesh.primvars {
                let ctx = match pv.interp {
                    PrimVarInterp::Vertex => Context::Point,
                    PrimVarInterp::Uniform => Context::Face,
                    PrimVarInterp::FaceVarying => Context::Corner,
                    PrimVarInterp::Constant => Context::Object,
                };
                names[slot(ctx)].insert(pv.name.clone());
            }
        }
    }
    let inherited = prim.map(crate::core::properties::inherited_primvars);
    for (name, value) in inherited.unwrap_or_default() {
        if value.numbers().is_some() {
            names[slot(Context::Object)].insert(name);
        }
    }
}

/// The primitives listed, and whether each is listed where it is drawn (placed)
/// or once in its own space (instanced).
fn shown<'a>(prims: &'a [Prim], paths: &[String]) -> Vec<(&'a Prim, bool)> {
    // A point instancer is listed as its instances, one point each.
    // Its prototypes are listed only when they are selected
    // themselves (a row below the instancer): selecting the
    // instancer, a group above it or nothing lists its points, not
    // the geometry drawn at them.
    let instancers: Vec<&str> = prims
        .iter()
        .filter(|p| p.instancing.is_some())
        .map(|p| p.path.as_str())
        .collect();
    let below = |q: &str, p: &str| {
        q.strip_prefix(p.trim_end_matches('/'))
            .is_some_and(|rest| rest.starts_with('/'))
    };
    let at_or_below = |q: &str, p: &str| q == p.trim_end_matches('/') || below(q, p);
    let wanted = |x: &Prim| {
        let instancer = x
            .instanced_by
            .as_ref()
            .map(|b| b.instancer.as_str())
            .or_else(|| instancers.iter().copied().find(|i| below(&x.path, i)));
        match instancer {
            Some(i) => paths
                .iter()
                .any(|p| at_or_below(&x.path, p) && below(p.trim_end_matches('/'), i)),
            None => paths.is_empty() || paths.iter().any(|p| at_or_below(&x.path, p)),
        }
    };
    let mut seen: std::collections::HashSet<*const MeshData> = std::collections::HashSet::new();
    // A material has no geometry: its inputs are in the Properties tab.
    prims
        .iter()
        .filter(|x| x.is_geometry() && wanted(x))
        .filter_map(|p| {
            if !instanced(p) {
                return Some((p, true));
            }
            seen.insert(std::sync::Arc::as_ptr(&p.mesh)).then_some((p, false))
        })
        .collect()
}

/// Whether a primitive is instanced geometry, or a point instancer: listed
/// once, in its own space.
pub fn instanced(p: &Prim) -> bool {
    matches!(p.place, crate::types::Placement::Many(_))
        || p.instancing.is_some()
        || p.stage
            .as_ref()
            .is_some_and(|t| t.node(&p.path).is_some_and(|n| n.proxy))
}

/// How many copies of a primitive's geometry the scene draws: a prototype's
/// points, or the instances sharing a native instance's mesh.
pub fn copies(p: &Prim, scene: &[Prim]) -> usize {
    match &p.place {
        crate::types::Placement::Many(m) => m.len(),
        _ => scene
            .iter()
            .filter(|q| std::sync::Arc::ptr_eq(&q.mesh, &p.mesh))
            .count(),
    }
}

/// One primitive, where it is drawn (`placed`) or in its own space, with the
/// Object values it inherits from the prims above it (Set Attribute on a group)
/// among its Object attributes.
/// Its list attributes' names too.
fn part(p: &Prim, placed: bool) -> (MeshData, Vec<String>, Vec<String>) {
    // What each element carries, from the geometry itself: the mesh view a
    // stage loads does not hold it (made here, when a tab asks for it).
    let with_attrs;
    let mut lists = vec![];
    let ints: Vec<String> = p
        .geo
        .iter()
        .flat_map(|g| {
            Context::ALL.into_iter().flat_map(move |ctx| {
                g.attrs(ctx)
                    .filter(|(_, a)| {
                        matches!(
                            a.column,
                            crate::core::geo::Column::Int(_) | crate::core::geo::Column::Bool(_)
                        )
                    })
                    .map(|(n, _)| n.to_string())
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let p = match &p.geo {
        // The same points: the geometry is the one the mesh views.
        Some(g) if g.point_count() == p.mesh.point_count() => {
            use crate::core::geo_mesh::GeoMesh;
            let mut mesh = (*p.mesh).clone();
            mesh.primvars = g.primvars_view();
            for ctx in Context::ALL {
                for (name, attr) in g.attrs(ctx).filter(|(_, a)| a.is_list()) {
                    if let Some(values) = list_rows(attr) {
                        lists.push(name.to_string());
                        mesh.primvars.push(PrimVar {
                            name: name.to_string(),
                            interp: interp_of(ctx),
                            values,
                        });
                    }
                }
            }
            with_attrs = Prim {
                mesh: std::sync::Arc::new(mesh),
                ..p.clone()
            };
            &with_attrs
        }
        _ => p,
    };
    let mut m = if placed {
        p.world().into_owned()
    } else {
        (*p.mesh).clone()
    };
    for (name, value) in crate::core::properties::inherited_primvars(p) {
        if let Some(n) = value.numbers() {
            m.primvars.push(PrimVar {
                name,
                interp: PrimVarInterp::Constant,
                values: vec![n],
            });
        }
    }
    (m, lists, ints)
}

/// Each element's list, of a list attribute: its values one after another (a
/// vector's components in turn). Text has none to show.
fn list_rows(a: &crate::core::geo::Attr) -> Option<Vec<Vec<f32>>> {
    use crate::core::geo::Column;
    let flat: Vec<f32> = match &a.column {
        Column::Bool(v) => v.iter().map(|x| *x as u8 as f32).collect(),
        Column::Int(v) => v.iter().map(|x| *x as f32).collect(),
        Column::Float(v) => v.to_vec(),
        Column::Vec2(v) => v.iter().flatten().copied().collect(),
        Column::Vec3(v) => v.iter().flatten().copied().collect(),
        Column::Vec4(v) | Column::Quat(v) => v.iter().flatten().copied().collect(),
        Column::Mat4(_) | Column::Token(_) => return None,
    };
    let per = flat.len() / a.len().max(1);
    Some(flat.chunks(per.max(1)).take(a.len()).map(<[f32]>::to_vec).collect())
}

fn interp_of(ctx: Context) -> PrimVarInterp {
    match ctx {
        Context::Object => PrimVarInterp::Constant,
        Context::Point => PrimVarInterp::Vertex,
        Context::Face => PrimVarInterp::Uniform,
        Context::Corner => PrimVarInterp::FaceVarying,
    }
}

// Properties

/// One row of the Properties tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PropRow {
    pub path: String,
    pub name: String,
    pub value: String,
    /// Where the value comes from: `file`, `Imago`, the Set Attribute operator
    /// that set it, or `inherited: /path` from a prim above.
    pub from: String,
    /// The operator it comes from, for "Go to Operator": the Load USD that read
    /// the file, the shape that made the prim, or the Set Attribute that set
    /// the value (on the prim, or on the group it is inherited from).
    pub node: Option<NodeId>,
}

/// The Properties tab: the selected prims themselves (a group, a camera or a
/// light as well as a mesh), or the root prims with nothing selected. `view`:
/// the operator with the view flag, whose upstream operators are searched for
/// the Set Attribute that set a value.
pub fn scene_properties(
    graph: &crate::node_graph::NodeGraphState,
    view: NodeId,
    scene: &EvalResult,
    paths: &[String],
) -> Vec<PropRow> {
    use crate::core::properties::{parents, purpose_from, purpose_of, Opinions, PurposeFrom, SetContext};
    let EvalResult::Named(prims) = scene else { return vec![] };
    let mut trees: Vec<&std::sync::Arc<crate::usd_scene::StageTree>> = vec![];
    for p in prims {
        if let Some(t) = &p.stage {
            if !trees.iter().any(|x| std::sync::Arc::ptr_eq(x, t)) {
                trees.push(t);
            }
        }
    }
    let node_of = |path: &str| {
        trees
            .iter()
            .copied()
            .find_map(|t| t.nodes.iter().find(|n| n.path == path).map(|n| (n, &**t)))
    };
    // The Xforms Imago makes above its own primitives.
    let made: Vec<String> = {
        let mut v: Vec<String> = vec![];
        for p in prims.iter().filter(|p| p.stage.is_none()) {
            for a in parents(&p.path) {
                if !v.contains(&a) && node_of(&a).is_none() {
                    v.push(a);
                }
            }
        }
        v
    };
    // What to list: the selection, or the root prims.
    let listed: Vec<String> = if !paths.is_empty() {
        paths.to_vec()
    } else {
        let mut roots: Vec<String> = trees
            .iter()
            .flat_map(|t| t.nodes.iter().filter(|n| n.depth == 1).map(|n| n.path.clone()))
            .collect();
        for p in prims {
            let root = parents(&p.path).into_iter().next().unwrap_or_else(|| p.path.clone());
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        roots
    };
    // The Set Attribute that set a value, by name, and its operator.
    let setter = |path: &str, name: &str, context: SetContext| match set_by(graph, view, path, name, context) {
        Some((id, n)) => (n, Some(id)),
        None => ("Set Attribute".to_string(), None),
    };
    // The group a value is inherited from: the operator that set it there.
    let inherited_from = |from: &str, name: &str| {
        from.strip_prefix("inherited: ")
            .and_then(|group| set_by(graph, view, group, name, SetContext::Property).map(|(id, _)| id))
    };

    // The variant sets Create made, on the prims holding them.
    let made_sets = crate::core::variant::made_sets(prims);
    let mut rows = vec![];
    for path in &listed {
        let node = node_of(path);
        // The operator a value read from the file, or made in Imago, comes from.
        let maker = match node {
            Some((_, tree)) => load_of(graph, view, tree),
            None => shape_of(graph, view, path),
        };
        let mut row = |name: &str, value: String, (from, op): (String, Option<NodeId>)| {
            rows.push(PropRow {
                path: path.clone(),
                name: name.into(),
                value,
                from,
                node: op,
            });
        };
        let prim = prims.iter().find(|p| &p.path == path);
        // The prim holding a made variant set is an Xform Imago makes.
        let imago_xform = made.contains(path) || made_sets.iter().any(|m| m.0.location == *path);
        if prim.is_none() && node.is_none() && !imago_xform {
            continue;
        }
        let origin = (if node.is_some() { "file" } else { "Imago" }).to_string();
        let made_here = || (origin.clone(), maker);
        // A value of what the prim is (a camera's lens, curves' basis): the
        // operator overriding it here, else where the prim came from.
        let made_or_set = |name: &str| {
            set_by(graph, view, path, name, SetContext::Property)
                .map(|(id, n)| (n, Some(id)))
                .unwrap_or_else(made_here)
        };
        // Those values, listed once: not again as the file's or as set.
        let mut own_values: Vec<String> = vec![];

        // What the prim is.
        let ty = match (node, prim) {
            (Some((n, _)), _) => n.type_name.clone(),
            (None, Some(p)) => match p.geo.as_ref().map(|g| &g.topology) {
                _ if p.shading.is_some() => "Material".into(),
                _ if p.camera.is_some() => "Camera".into(),
                _ if p.light.is_some() => p.light.as_ref().map(|l| l.kind.usd()).unwrap_or_default().into(),
                _ if p.render.is_some() => p.render.as_ref().map(|r| r.kind.usd()).unwrap_or_default().into(),
                _ if p.volume.is_some() => "Volume".into(),
                Some(crate::core::geo::Topology::Curves { .. }) => "BasisCurves".into(),
                Some(crate::core::geo::Topology::Points) => "Points".into(),
                _ => "Mesh".into(),
            },
            (None, None) => "Xform".into(),
        };
        let is_mesh = ty == "Mesh";
        row("type", ty, made_here());
        // Its variant sets: the variant selected, then every one it has; the
        // Variant that chose or made it, else the file.
        let made_here_sets: Vec<xms_scene::VariantSet> = made_sets
            .iter()
            .filter(|m| m.0.location == *path)
            .map(|m| m.0.listed())
            .collect();
        for set in node
            .map(|(n, _)| n.variants.as_slice())
            .unwrap_or_default()
            .iter()
            .chain(&made_here_sets)
        {
            let selected = if set.selection.is_empty() {
                "none"
            } else {
                set.selection.as_str()
            };
            let from = variant_of(graph, view, path, &set.name)
                .map(|(id, n)| (n, Some(id)))
                .unwrap_or_else(made_here);
            row(
                &format!("variant:{}", set.name),
                format!("{selected} ({})", set.variants.join(", ")),
                from,
            );
        }
        // A material Material Binding put in the scene: its surface's inputs,
        // from the Material operator that made it.
        if let Some(m) = prim.and_then(|p| p.shading.as_ref()) {
            let from = match material_of(graph, view, &m.name) {
                Some((id, n)) => (n, Some(id)),
                None => ("Imago".into(), None),
            };
            for (name, value) in crate::core::material::inputs(m) {
                row(&name, value, from.clone());
            }
            continue;
        }

        // A render prim: its attributes and relationships, from the render
        // operator that made it.
        if let Some(r) = prim.and_then(|p| p.render.as_ref()) {
            let from = render_of(graph, view, path)
                .map(|(id, n)| (n, Some(id)))
                .unwrap_or_else(made_here);
            if r.over {
                row("specifier", "over (the prim is the file's)".into(), from.clone());
            }
            for (name, a) in &r.attrs {
                row(name, a.display(), from.clone());
            }
            for (name, rel) in &r.rels {
                row(
                    name,
                    if rel.append {
                        format!("+ {}", rel.targets.join(", "))
                    } else {
                        rel.targets.join(", ")
                    },
                    from.clone(),
                );
            }
            continue;
        }

        // Its transforms, as Solaris lists them: its own under its parents
        // (and the operator that last set it), its parents', and where it is
        // in the world. Read at the frame shown.
        if let Some(place) = crate::core::interactive_edit_session::places(prims, std::slice::from_ref(path))
            .into_iter()
            .next()
        {
            let from = match xform_by(graph, view, path, node.map(|(_, t)| t)) {
                Some(x) => (x.name, Some(x.node)),
                None => made_here(),
            };
            let local = crate::selection_bar::compose(place.trs);
            row("Local Transform", trs_text(place.trs), from);
            row(
                "Parent to World",
                trs_text(crate::selection_bar::parts(place.parents)),
                ("its parents".into(), None),
            );
            row(
                "Local to World",
                trs_text(crate::selection_bar::parts(place.parents * local)),
                ("composed".into(), None),
            );
        }

        // Its own values: those of a primitive, of a stage prim, of an Xform Imago made.
        let own: Opinions = match (prim, node) {
            (Some(p), _) => Opinions {
                props: (*p.props).clone(),
                ..Default::default()
            },
            (None, Some((_, tree))) => tree.opinions.get(path).cloned().unwrap_or_default(),
            (None, None) => prims
                .iter()
                .find_map(|p| p.above.get(path).cloned())
                .unwrap_or_default(),
        };
        // What the file authors on it.
        let file_values: Vec<(String, crate::core::properties::Value)> =
            node.map(|(n, _)| n.authored.clone()).unwrap_or_default();
        // What the prims above it set, nearest winning.
        let mut inherited: std::collections::BTreeMap<String, (String, String)> = Default::default();
        let mut above: Vec<(String, Opinions)> = vec![];
        if let Some((_, tree)) = node {
            above.extend(
                tree.opinions
                    .iter()
                    .filter(|(k, _)| *k != path && path.starts_with(&format!("{k}/")))
                    .map(|(k, o)| (k.clone(), o.clone())),
            );
        }
        if let Some(p) = prims
            .iter()
            .find(|p| p.stage.is_none() && (p.path == *path || p.path.starts_with(&format!("{path}/"))))
        {
            above.extend(
                p.above
                    .iter()
                    .filter(|(k, _)| *k != path && path.starts_with(&format!("{k}/")))
                    .map(|(k, o)| (k.clone(), o.clone())),
            );
        }
        above.sort_by_key(|(k, _)| k.matches('/').count());
        for (k, o) in &above {
            for (name, v) in &o.props {
                inherited.insert(name.clone(), (v.display(), format!("inherited: {k}")));
            }
        }

        // The basics every prim has.
        match prim {
            Some(p) => {
                let purpose = |x: crate::types::Purpose| match x {
                    crate::types::Purpose::Default => "default",
                    crate::types::Purpose::Render { .. } => "render",
                    crate::types::Purpose::Proxy => "proxy",
                    crate::types::Purpose::Guide => "guide",
                };
                // Its own, or the nearest above it: authored in the file or set by Set Attribute.
                let from = match purpose_from(p) {
                    PurposeFrom::Set => setter(path, "purpose", SetContext::Property),
                    PurposeFrom::File => ("file".into(), maker),
                    PurposeFrom::Above(group, true) => (
                        format!("inherited: {group}"),
                        set_by(graph, view, &group, "purpose", SetContext::Property).map(|(id, _)| id),
                    ),
                    PurposeFrom::Above(group, false) => (format!("inherited: {group}"), maker),
                    PurposeFrom::Unset => made_here(),
                };
                row("purpose", purpose(purpose_of(p)).into(), from);
                // Instancing: a point instancer's instances and prototypes, a
                // prototype's or a native instance's copies.
                if let Some(protos) = &p.instancing {
                    row("instances", p.mesh.point_count().to_string(), made_here());
                    row("prototypes", protos.join(", "), made_here());
                } else if instanced(p) {
                    row("copies", copies(p, prims).to_string(), made_here());
                }
                // A camera: its lens and gate, where it came from.
                let mut values: Vec<(String, String)> = vec![];
                if let Some(c) = &p.camera {
                    values.extend(c.properties());
                }
                // A light: every value it has, the schema's where none is set.
                if let Some(l) = &p.light {
                    values.extend(l.properties());
                }
                // A volume: its file and each grid, as its fields.
                if let Some(v) = &p.volume {
                    values.extend(v.properties());
                }
                // Curves: their type, basis and wrap as they are now.
                if matches!(
                    p.geo.as_deref().map(|g| &g.topology),
                    Some(crate::core::geo::Topology::Curves { .. })
                ) {
                    let (ty, basis, wrap) =
                        crate::core::edit_primitive::curve_tokens(crate::core::edit_primitive::curve_shape(p));
                    for (name, v) in [("type", ty), ("basis", basis), ("wrap", wrap)] {
                        values.push((name.into(), v.into()));
                    }
                }
                for (name, value) in values {
                    row(&name, value, made_or_set(&name));
                    own_values.push(name);
                }
                let bound = p.material.clone().unwrap_or_else(|| "none".into());
                let rebound = p.source.as_ref().is_some_and(|s| s.material != p.material);
                let from = match bound_by(graph, view, path).filter(|_| p.material.is_some()) {
                    Some((id, n)) => (n, Some(id)),
                    None if rebound => ("Imago".into(), None),
                    None => made_here(),
                };
                if p.camera.is_none() && p.light.is_none() {
                    row("material:binding", bound, from.clone());
                    // Bound for previews or final renders alone.
                    if let Some(b) = &p.bindings {
                        for (name, m) in [
                            ("material:binding:preview", &b.preview),
                            ("material:binding:full", &b.full),
                        ] {
                            if let Some(m) = m {
                                row(name, m.clone(), from.clone());
                            }
                        }
                    }
                }
            }
            // A group: its purpose as its file authors it or Set Attribute set it
            // (listed below), else what it inherits from a group above.
            None => {
                let says = own.props.contains_key("purpose") || file_values.iter().any(|(k, _)| k == "purpose");
                if let (false, Some((v, from))) = (says, inherited.get("purpose")) {
                    row("purpose", v.clone(), (from.clone(), inherited_from(from, "purpose")));
                }
            }
        }
        match (own.props.get("visibility"), inherited.get("visibility"), node) {
            (Some(v), _, _) => row(
                "visibility",
                v.display(),
                setter(path, "visibility", SetContext::Property),
            ),
            (None, Some((v, from)), _) if v == "invisible" => row(
                "visibility",
                v.clone(),
                (from.clone(), inherited_from(from, "visibility")),
            ),
            (None, _, Some((n, _))) if n.hidden => row("visibility", "invisible".into(), ("file".into(), maker)),
            _ => row("visibility", "inherited".into(), made_here()),
        }
        if !own.props.contains_key("active") {
            row("active", "true".into(), made_here());
        }

        // Its own primvars: set by Set Attribute, or the geometry's (the
        // Object tab lists them).
        let has_own = |name: &str| {
            own.primvars.contains_key(name)
                || prim.is_some_and(|p| {
                    p.geo.as_ref().is_some_and(|g| g.find(name).is_some())
                        || p.mesh.primvars.iter().any(|v| v.name == name)
                })
        };
        // What the file authors on it (`kind`, `doubleSided`, custom
        // attributes, constant primvars such as a renderer's), unless Set
        // Attribute set it since or the Object tab lists it.
        for (name, v) in &file_values {
            if name == "visibility"
                || (prim.is_some() && name == "purpose")
                || own.props.contains_key(name)
                || own_values.contains(name)
                || name.strip_prefix("primvars:").is_some_and(has_own)
            {
                continue;
            }
            row(name, v.display(), ("file".into(), maker));
        }
        // A mesh's schema values it does not author, as USD reads them (and
        // Houdini lists them): how a renderer subdivides it, which way it
        // faces. "schema default" when it is USD's fallback.
        if is_mesh {
            use crate::core::geo::{Subdiv, Topology};
            let (scheme, left) = match prim.and_then(|p| p.geo.as_deref()).map(|g| &g.topology) {
                Some(Topology::Mesh {
                    subdiv, left_handed, ..
                }) => (
                    match subdiv {
                        Subdiv::CatmullClark => "catmullClark",
                        Subdiv::Loop => "loop",
                        Subdiv::Bilinear => "bilinear",
                        Subdiv::None => "none",
                    },
                    *left_handed,
                ),
                _ => ("catmullClark", false),
            };
            let schema = [
                ("subdivisionScheme", scheme, "catmullClark"),
                ("interpolateBoundary", "edgeAndCorner", "edgeAndCorner"),
                ("faceVaryingLinearInterpolation", "cornersPlus1", "cornersPlus1"),
                ("triangleSubdivisionRule", "catmullClark", "catmullClark"),
                (
                    "orientation",
                    if left { "leftHanded" } else { "rightHanded" },
                    "rightHanded",
                ),
                ("doubleSided", "false", "false"),
            ];
            for (name, value, fallback) in schema {
                let listed = file_values.iter().any(|(k, _)| k == name)
                    || own.props.contains_key(name)
                    || own_values.iter().any(|n| n == name);
                if !listed {
                    let from = match value == fallback {
                        true => ("schema default".into(), None),
                        false => made_here(),
                    };
                    row(name, value.into(), from);
                }
            }
        }
        // Values Set Attribute set on it. Only visibility and purpose are
        // inherited in USD (and Object values, in the Object tab): `kind` or
        // `doubleSided` on a group say nothing about what is below it.
        for (name, v) in &own.props {
            if name == "visibility" || own_values.contains(name) {
                continue;
            }
            row(name, v.display(), setter(path, name, SetContext::Property));
        }
        for (name, v) in &own.primvars {
            row(
                &format!("primvars:{name}"),
                v.display(),
                setter(path, name, SetContext::Object),
            );
        }
        // Constant primvars on the prims above it, inherited in USD (Rray's
        // subdivPixels, Arnold's subdiv_iterations): authored in the file or
        // set by Set Attribute, the nearest prim's (Set Attribute's over the
        // file's on the same prim), unless it has its own; with the prim and
        // the operator it comes from.
        let mut from_above: std::collections::BTreeMap<String, Inherited> = Default::default();
        let mut inherit = |name: &str, found: Inherited| {
            if from_above.get(name).is_none_or(|was| found.depth >= was.depth) {
                from_above.insert(name.to_string(), found);
            }
        };
        for group in crate::core::properties::parents(path) {
            if let Some((n, tree)) = node_of(&group) {
                for (name, v) in &n.authored {
                    if let Some(name) = name.strip_prefix("primvars:") {
                        let depth = group.matches('/').count();
                        let op = load_of(graph, view, tree);
                        inherit(
                            name,
                            Inherited {
                                depth,
                                value: v.display(),
                                group: group.clone(),
                                op,
                            },
                        );
                    }
                }
            }
        }
        for (k, o) in &above {
            for (name, v) in &o.primvars {
                let op = set_by(graph, view, k, name, SetContext::Object).map(|(id, _)| id);
                let depth = k.matches('/').count();
                inherit(
                    name,
                    Inherited {
                        depth,
                        value: v.display(),
                        group: k.clone(),
                        op,
                    },
                );
            }
        }
        let authored_here = |name: &str| {
            file_values
                .iter()
                .any(|(k, _)| k.strip_prefix("primvars:") == Some(name))
        };
        for (name, i) in from_above {
            if has_own(&name) || authored_here(&name) {
                continue;
            }
            row(
                &format!("primvars:{name}"),
                i.value,
                (format!("inherited: {}", i.group), i.op),
            );
        }
    }
    rows
}

/// A constant primvar a prim inherits: from how deep a prim above it (the
/// nearest wins), its value, that prim, and the operator it comes from.
struct Inherited {
    depth: usize,
    value: String,
    group: String,
    op: Option<NodeId>,
}

/// A transform as T, R (degrees, X then Y then Z) and S, as Solaris shows it.
fn trs_text(p: [[f32; 3]; 3]) -> String {
    let v = |a: [f32; 3]| {
        let n = |x: f32| {
            let s = format!("{:.3}", x + 0.0);
            let s = s.trim_end_matches('0').trim_end_matches('.');
            if s == "-0" {
                "0".to_string()
            } else {
                s.to_string()
            }
        };
        format!("({}, {}, {})", n(a[0]), n(a[1]), n(a[2]))
    };
    format!("T{} R{} S{}", v(p[0]), v(p[1]), v(p[2]))
}

/// The operator that last set a prim's own transform (its translate, rotate
/// and scale under its parents), and whether the Selection bar writes its
/// values there: into the operator that made the prim when nothing after it
/// moved the prim, into the Interactive Edit Session when one holds a move of it.
#[derive(Clone, Debug, PartialEq)]
pub struct XformFrom {
    pub node: NodeId,
    pub name: String,
    pub writes: bool,
}

/// Whether `from` is `to` or upstream of it.
fn reaches(graph: &crate::node_graph::NodeGraphState, from: NodeId, to: NodeId) -> bool {
    let mut queue = vec![to];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = queue.pop() {
        if id == from {
            return true;
        }
        if !seen.insert(id) {
            continue;
        }
        if let Some(n) = graph.nodes.iter().find(|n| n.id == id) {
            queue.extend(n.inputs.iter().filter_map(|i| i.connected_output.map(|(src, _)| src)));
        }
    }
    false
}

/// The operator upstream of `view` that last set the own transform of the
/// prim at `path`: an Interactive Edit Session or Edit Primitive moving it, a Transform
/// or a Reparent (keeping where it is in the world) after the operator that
/// made it, else that operator (a shape, a camera, a light, the Load USD of
/// `tree` for a stage's prim). Only operators between the one that made it
/// and `view` count, so a Transform on another branch of a Merge does not.
pub fn xform_by(
    graph: &crate::node_graph::NodeGraphState,
    view: NodeId,
    path: &str,
    tree: Option<&crate::usd_scene::StageTree>,
) -> Option<XformFrom> {
    use crate::core::edit_primitive::TRANSFORM;
    use crate::types::NodeType;
    let maker = match tree {
        Some(t) => load_of(graph, view, t),
        None => made_by(graph, view, path),
    };
    let moves = |e: &crate::core::interactive_edit_session::Edits| TRANSFORM.iter().any(|k| e.contains_key(*k));
    let after = |n: &crate::node_graph::GraphNode| maker.is_none_or(|m| m != n.id && reaches(graph, m, n.id));
    let last = upstream(graph, view, |n| {
        after(n)
            && match &n.node_type {
                NodeType::InteractiveEditSession { steps } => steps
                    .iter()
                    .any(|s| s.on && s.prims.get(path).is_some_and(|e| moves(e))),
                NodeType::EditPrimitive { edits, .. } => {
                    moves(edits) && crate::core::locations::any_names(&n.locations, path)
                }
                // It moves what comes in after the prim's maker. A placed
                // prim's placement; the points of one not placed, so its own
                // transform is still its maker's.
                NodeType::Transform { .. } => maker.is_some_and(|m| {
                    tree.is_some() || graph.nodes.iter().any(|x| x.id == m && x.node_type.holds_xform())
                }),
                NodeType::Reparent { parent, keep_world, .. } => {
                    let parent = parent.trim().trim_end_matches('/');
                    *keep_world && !parent.is_empty() && path.starts_with(&format!("{parent}/"))
                }
                _ => false,
            }
    });
    let named = |id: NodeId| {
        graph
            .nodes
            .iter()
            .find(|n| n.id == id)
            .map(|n| n.name.clone())
            .unwrap_or_default()
    };
    match last {
        Some(n) => Some(XformFrom {
            node: n.id,
            name: n.name.clone(),
            writes: matches!(n.node_type, NodeType::InteractiveEditSession { .. }),
        }),
        None => maker.map(|id| XformFrom {
            node: id,
            name: named(id),
            writes: tree.is_none() && graph.nodes.iter().any(|n| n.id == id && n.node_type.holds_xform()),
        }),
    }
}

/// The operator nearest upstream of `view` (itself first) that `is` says is the
/// one. Bypassed operators do nothing, so they are not it.
pub(crate) fn upstream<'a>(
    graph: &'a crate::node_graph::NodeGraphState,
    view: NodeId,
    is: impl Fn(&crate::node_graph::GraphNode) -> bool,
) -> Option<&'a crate::node_graph::GraphNode> {
    let mut queue = std::collections::VecDeque::from([view]);
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id) {
            continue;
        }
        let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
            continue;
        };
        if !n.bypassed && is(n) {
            return Some(n);
        }
        queue.extend(n.inputs.iter().filter_map(|i| i.connected_output.map(|(src, _)| src)));
    }
    None
}

/// The Set Attribute operator nearest upstream of `view` with a row setting
/// `name` in this context on `path` (one with no Primitive Locations, or with
/// one naming the path), or the Edit Primitive overriding it there. Its id and
/// name.
pub fn set_by(
    graph: &crate::node_graph::NodeGraphState,
    view: NodeId,
    path: &str,
    name: &str,
    context: crate::core::properties::SetContext,
) -> Option<(NodeId, String)> {
    use crate::types::NodeType;
    upstream(graph, view, |n| match &n.node_type {
        NodeType::SetAttribute { rows } => {
            rows.iter()
                .any(|r| r.context == context && r.name.trim() == name && r.is_usable())
                && (!crate::core::locations::is_set(&n.locations)
                    || crate::core::locations::any_names(&n.locations, path))
        }
        // A Geometry Render Settings: its primvars on the prims it names,
        // its other values on those and every prim below them.
        NodeType::GeometryRenderSettings { values } => {
            use crate::core::properties::SetContext;
            crate::core::render::geometry_rows(values)
                .iter()
                .any(|r| r.context == context && r.name == name)
                && (!crate::core::locations::is_set(&n.locations)
                    || match context {
                        SetContext::Object => crate::core::locations::any_names(&n.locations, path),
                        _ => crate::core::locations::any_matches(&n.locations, path),
                    })
        }
        // An Edit Primitive overriding it.
        NodeType::EditPrimitive { edits, .. } => {
            context == crate::core::properties::SetContext::Property
                && edits.contains_key(name)
                && crate::core::locations::any_names(&n.locations, path)
        }
        _ => false,
    })
    .map(|n| (n.id, n.name.clone()))
}

/// The Material Binding nearest upstream of `view` with a row taking `path`:
/// the one its material binding comes from. Its id and name.
pub fn bound_by(graph: &crate::node_graph::NodeGraphState, view: NodeId, path: &str) -> Option<(NodeId, String)> {
    use crate::types::NodeType;
    upstream(graph, view, |n| {
        matches!(n.node_type, NodeType::MaterialBinding { .. })
            && crate::core::locations::any_matches(&n.locations, path)
    })
    .map(|n| (n.id, n.name.clone()))
}

/// The Material operator upstream of `view` that made the material of this
/// name. Its id and name.
pub(crate) fn material_of(
    graph: &crate::node_graph::NodeGraphState,
    view: NodeId,
    name: &str,
) -> Option<(NodeId, String)> {
    use crate::types::NodeType;
    upstream(graph, view, |n| {
        matches!(n.node_type, NodeType::Material { .. } | NodeType::MaterialX { .. })
            && crate::core::material::prim_name(&n.name) == name
    })
    .map(|n| (n.id, n.name.clone()))
}

/// The render operator nearest upstream of `view`: what a render prim's values
/// are shown as coming from. Its id and name.
fn render_of(graph: &crate::node_graph::NodeGraphState, view: NodeId, _path: &str) -> Option<(NodeId, String)> {
    use crate::types::NodeType;
    upstream(graph, view, |n| {
        matches!(
            n.node_type,
            NodeType::RenderCommons { .. } | NodeType::RenderSettings { .. } | NodeType::RenderVariables { .. }
        )
    })
    .map(|n| (n.id, n.name.clone()))
}

/// The Variant nearest upstream of `view` choosing a variant of the set `set`
/// of the prim at `path`, or making it: its id and name.
fn variant_of(
    graph: &crate::node_graph::NodeGraphState,
    view: NodeId,
    path: &str,
    set: &str,
) -> Option<(NodeId, String)> {
    use crate::types::NodeType;
    upstream(graph, view, |n| match &n.node_type {
        NodeType::Variant {
            mode,
            choices,
            location,
            set: made,
            ..
        } => match mode {
            crate::core::variant::VariantMode::Select => choices
                .iter()
                .any(|c| c.set == set && crate::types::prim_location(&c.prim, "") == path),
            crate::core::variant::VariantMode::Create => {
                made.trim() == set && crate::types::prim_location(location, "") == path
            }
        },
        _ => false,
    })
    .map(|n| (n.id, n.name.clone()))
}

/// The Load USD operator upstream of `view` that read this stage: the one whose
/// file gives a stage from the same layer, else the nearest one.
pub(crate) fn load_of(
    graph: &crate::node_graph::NodeGraphState,
    view: NodeId,
    tree: &crate::usd_scene::StageTree,
) -> Option<NodeId> {
    use crate::types::NodeType;
    // By its file: the stage's source is the path it was read by (the
    // strongest of a stack), so nothing is read again to find it.
    let reads = |n: &crate::node_graph::GraphNode| {
        matches!(&n.node_type, NodeType::LoadUsd { path, .. }
        if std::path::PathBuf::from(crate::core::vars::expand(path.trim(), &[])) == tree.source)
    };
    upstream(graph, view, reads)
        .or_else(|| upstream(graph, view, |n| matches!(n.node_type, NodeType::LoadUsd { .. })))
        .map(|n| n.id)
}

/// The operator upstream of `view` that made the prim at `path`: the Load
/// USD of `tree` for a stage's prim, else the shape, camera or light.
pub fn maker(
    graph: &crate::node_graph::NodeGraphState,
    view: NodeId,
    path: &str,
    tree: Option<&crate::usd_scene::StageTree>,
) -> Option<NodeId> {
    match tree {
        Some(t) => load_of(graph, view, t),
        None => made_by(graph, view, path),
    }
}

/// The operator upstream of `view` that made the primitive at `path` itself.
pub(crate) fn made_by(graph: &crate::node_graph::NodeGraphState, view: NodeId, path: &str) -> Option<NodeId> {
    shape_where(graph, view, |p| p == path)
}

/// The shape operator upstream of `view` that made the primitive at `path`, or
/// one below it (for an Xform Imago made above a shape).
fn shape_of(graph: &crate::node_graph::NodeGraphState, view: NodeId, path: &str) -> Option<NodeId> {
    shape_where(graph, view, |p| p == path || p.starts_with(&format!("{path}/")))
}

/// The shape operator nearest upstream of `view` whose prim's path `is` takes.
fn shape_where(graph: &crate::node_graph::NodeGraphState, view: NodeId, is: impl Fn(&str) -> bool) -> Option<NodeId> {
    upstream(graph, view, |n| made_path(graph, n).is_some_and(|p| is(&p))).map(|n| n.id)
}

/// The prim a shape operator makes (a Cube, Sphere, Grid, Camera, Light, Load
/// VDB): its location, read as its own, so `$OPNAME` is its name.
pub(crate) fn made_path(graph: &crate::node_graph::NodeGraphState, n: &crate::node_graph::GraphNode) -> Option<String> {
    use crate::types::{prim_location, NodeType};
    let _o = graph.reading(n);
    match &n.node_type {
        NodeType::CreateCube { location, .. } => Some(prim_location(location, "/cube")),
        NodeType::CreateSphere { location, .. } => Some(prim_location(location, "/sphere")),
        NodeType::CreateGrid { location, .. } => Some(prim_location(location, "/grid")),
        NodeType::Camera { location, .. } => Some(prim_location(location, "/camera")),
        NodeType::Light { location, .. } => Some(prim_location(location, crate::core::light::DEFAULT_LOCATION)),
        NodeType::LoadVdb { location, .. } => Some(prim_location(location, crate::core::volume::DEFAULT_LOCATION)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Prim;

    #[test]
    fn a_selected_row_shows_what_is_at_or_below_it() {
        let cube = || crate::node_graph::nodes::create_cube(1.0);
        let scene = || {
            EvalResult::Named(
                ["/set/a", "/set/grp/b", "/settle", "/other"]
                    .iter()
                    .map(|p| Prim::new(p.to_string(), cube()))
                    .collect(),
            )
        };
        let sel = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(scene_parts(scene(), &[]).len(), 4, "nothing selected: the whole scene");
        assert_eq!(
            scene_parts(scene(), &sel(&["/set"])).len(),
            2,
            "a group: what is below it, not /settle"
        );
        assert_eq!(scene_parts(scene(), &sel(&["/set/grp/b"])).len(), 1, "a prim: itself");
        assert_eq!(
            scene_parts(scene(), &sel(&["/set/a", "/other"])).len(),
            2,
            "several rows: all of them"
        );
        assert!(scene_parts(scene(), &sel(&["/gone"])).is_empty());
        // A plain mesh has no path: always all of it.
        assert_eq!(scene_parts(EvalResult::Single(cube()), &sel(&["/set"])).len(), 1);
    }

    /// The counts the tabs show are those of what a geometry tab lists, worked
    /// out without making it; the attributes a stage's lean view leaves out
    /// come from the geometry when it is made.
    #[test]
    fn the_counts_match_and_attributes_come_from_the_geometry() {
        use crate::core::geo::{Attr, Column, Context, Geo, Role};
        use crate::core::geo_mesh::GeoMesh;
        use std::sync::Arc;
        let mut geo = Geo::from_polygons(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            vec![4],
            vec![0, 1, 2, 3],
        );
        geo.set(
            Context::Point,
            "heat",
            Attr::new(Column::Float(Arc::new(vec![1.0, 2.0, 3.0, 4.0])), Role::None),
        );
        let lean = geo.to_mesh_lean();
        assert!(
            lean.primvars.is_empty(),
            "the lean view leaves the attributes in the geometry"
        );
        let prim = |path: &str| Prim {
            geo: Some(Arc::new(geo.clone())),
            place: crate::types::Placement::One(glam::Mat4::from_translation(glam::Vec3::X)),
            ..Prim::new(path.into(), lean.clone())
        };
        let scene = EvalResult::Named(vec![prim("/a"), prim("/b")]);
        let parts = scene_parts(scene.clone(), &[]);
        let summary = scene_summary(&scene, &[]);
        assert_eq!(summary.points, parts.iter().map(|m| m.point_count()).sum::<usize>());
        assert_eq!(summary.points, 8);
        // The tabs count attributes, by name across the primitives: P, heat.
        assert_eq!(summary.attributes(Context::Point), 2);
        assert_eq!(summary.attributes(Context::Face), 0);
        assert_eq!(summary.attributes(Context::Corner), 0);
        assert_eq!(summary.attributes(Context::Object), 0);
        let heat = parts[0]
            .primvars
            .iter()
            .find(|p| p.name == "heat")
            .expect("heat, from the geometry");
        assert_eq!(heat.values, vec![vec![1.0], vec![2.0], vec![3.0], vec![4.0]]);
        assert_eq!(scene_summary(&scene, &["/b".to_string()]).points, 4);
    }

    /// A list per element (ICE's lists stored with Set Data) is listed as one
    /// array per row, counted as one attribute.
    #[test]
    fn list_attributes_are_one_array_per_row() {
        use crate::core::geo::{Attr, Column, Geo, Role};
        use crate::core::geo_mesh::GeoMesh;
        use std::sync::Arc;
        let mut geo = Geo::from_polygons(vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![3], vec![0, 1, 2]);
        let near = Column::Int(Arc::new(vec![1, 2, 0, 2, 0, -1]));
        geo.set(Context::Point, "near", Attr::lists(near, 2, Role::None));
        let weight = Column::Float(Arc::new(vec![0.25, 0.75, 1.0, 0.0, 0.5, 0.5]));
        geo.set(Context::Point, "weight", Attr::lists(weight, 2, Role::None));
        let prim = Prim {
            geo: Some(Arc::new(geo.clone())),
            ..Prim::new("/a".into(), geo.to_mesh_lean())
        };
        let scene = EvalResult::Named(vec![prim]);
        assert_eq!(scene_summary(&scene, &[]).attributes(Context::Point), 3);
        let parts = scene_parts(scene, &[]);
        assert_eq!(parts[0].lists, vec!["near".to_string(), "weight".to_string()]);
        let table = ui::parts_table(&parts, &crate::types::PrimInspectorTab::Vertex);
        let col = |name: &str| &table.cols.iter().find(|c| c.0 == name).unwrap().1;
        assert_eq!(col("near")[2], vec![0.0, -1.0]);
        assert!(table.arrays.iter().any(|a| a.0 == "near") && table.arrays.iter().any(|a| a.0 == "weight"));
        assert_eq!(crate::types::array_text(&col("near")[2]), "[0, -1]");
        assert_eq!(crate::types::array_text(&col("weight")[0]), "[0.2500, 0.7500]");
    }

    /// The Properties tab of a group Imago made, and of a cube below it: what
    /// each has, and where it comes from. Instanced geometry is listed once, in
    /// its own space; a point instancer as its points.
    #[test]
    fn instanced_geometry_is_listed_once() {
        use crate::types::Placement;
        use std::sync::Arc;
        let cube = crate::node_graph::nodes::create_cube(1.0);
        let shared = Arc::new(cube.clone());
        let at = |x: f32| glam::Mat4::from_translation(glam::Vec3::new(x, 0.0, 0.0));
        // A prototype at 1000 points, and a point instancer of 1000 points.
        let proto = Prim {
            mesh: shared.clone(),
            place: Placement::Many((0..1000).map(|k| at(k as f32)).collect()),
            ..Prim::new("/inst/proto".into(), Default::default())
        };
        let points = crate::types::MeshData {
            points: (0..1000).map(|k| [k as f32, 0.0, 0.0]).collect(),
            ..Default::default()
        };
        let instancer = Prim {
            instancing: Some(Arc::new(vec!["/inst/proto".into()])),
            place: Placement::One(at(0.0)),
            ..Prim::new("/inst".into(), points)
        };
        let scene = || EvalResult::Named(vec![instancer.clone(), proto.clone()]);
        let parts = scene_parts(scene(), &["/inst".to_string()]);
        assert_eq!(parts.len(), 1, "the instancer selected: its instances alone");
        assert_eq!(parts[0].points.len(), 1000, "one point per instance");
        let parts = scene_parts(scene(), &["/inst/proto".to_string()]);
        assert_eq!(parts.len(), 1);
        assert_eq!(
            parts[0].vertices.len(),
            cube.vertices.len(),
            "the prototype once, not 1000 times"
        );
        assert_eq!(
            scene_parts(scene(), &[]).len(),
            1,
            "nothing selected: the instancer as its points"
        );
        let parts = scene_parts(
            EvalResult::Named(vec![instancer.clone(), proto.clone()]),
            &["/".to_string()],
        );
        assert_eq!(
            (parts.len(), parts[0].points.len()),
            (1, 1000),
            "a group above it: the instancer as its points"
        );
        assert_eq!(copies(&proto, &[]), 1000);
        // Two prims sharing one mesh (native instances' proxies): listed once.
        let tree = Arc::new(crate::usd_scene::StageTree {
            nodes: ["/a", "/a/m", "/b", "/b/m"]
                .iter()
                .map(|p| crate::usd_scene::StageNode {
                    path: p.to_string(),
                    proxy: p.ends_with("/m"),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        });
        let proxy = |p: &str| Prim {
            mesh: shared.clone(),
            stage: Some(tree.clone()),
            place: Placement::One(at(3.0)),
            ..Prim::new(p.into(), Default::default())
        };
        let prims = vec![proxy("/a/m"), proxy("/b/m")];
        assert_eq!(scene_parts(EvalResult::Named(prims.clone()), &[]).len(), 1);
        assert_eq!(copies(&prims[0], &prims), 2);
    }

    /// A prim's transforms are listed with the operator that last set its
    /// own: the light that made it, a Transform after a cube (not after the
    /// light, on another branch of the Merge), an Interactive Edit Session moving it.
    /// A mesh lists the constant primvars the file authors on the prims
    /// above it (a renderer's subdivision on its group), and its schema
    /// values it does not author, as Houdini does.
    #[test]
    fn a_mesh_lists_what_it_inherits_from_the_file_and_its_schema_defaults() {
        use crate::types::NodeType;
        let dir = std::env::temp_dir().join("xms_inspector_inherited");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("inherited.usda");
        std::fs::write(
            &file,
            r#"#usda 1.0
def Xform "set"
{
    int primvars:arnold:subdiv_iterations = 2 (
        interpolation = "constant"
    )
    token primvars:arnold:subdiv_type = "catclark"
    def Xform "geo"
    {
        int primvars:arnold:subdiv_iterations = 3
        def Mesh "a" {
            int[] faceVertexCounts = [4]
            int[] faceVertexIndices = [0, 1, 2, 3]
            point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
            uniform token subdivisionScheme = "none"
        }
    }
}
"#,
        )
        .unwrap();
        let pass = |_: crate::types::IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone();
        let mut g = crate::node_graph::NodeGraphState::default();
        let load = g.add_node(
            "Load".into(),
            NodeType::load_usd(file.to_string_lossy().into_owned()),
            egui::pos2(0.0, 0.0),
        );
        g.set_view_flag(load);
        let (view, _, scene) = g.evaluate_scene(&pass).unwrap();
        let rows = scene_properties(&g, view, &scene, &["/set/geo/a".to_string()]);
        let find = |name: &str| {
            rows.iter()
                .find(|r| r.name == name)
                .map(|r| (r.value.clone(), r.from.clone()))
        };
        // The nearest prim's, each once.
        let (value, from) = find("primvars:arnold:subdiv_iterations").expect("inherited");
        assert!(value.contains('3') && from == "inherited: /set/geo", "{value} {from}");
        let (value, from) = find("primvars:arnold:subdiv_type").expect("inherited");
        assert!(
            value.contains("catclark") && from == "inherited: /set",
            "{value} {from}"
        );
        assert_eq!(
            rows.iter()
                .filter(|r| r.name == "primvars:arnold:subdiv_iterations")
                .count(),
            1
        );
        // Authored: as the file says; not: USD's fallback, said so.
        assert_eq!(find("subdivisionScheme").map(|(_, f)| f), Some("file".into()));
        assert_eq!(
            find("interpolateBoundary"),
            Some(("edgeAndCorner".into(), "schema default".into()))
        );
        assert_eq!(
            find("orientation"),
            Some(("rightHanded".into(), "schema default".into()))
        );
        // The group lists its own, from the file.
        let group = scene_properties(&g, view, &scene, &["/set".to_string()]);
        assert!(group
            .iter()
            .any(|r| r.name == "primvars:arnold:subdiv_type" && r.from == "file"));
    }

    #[test]
    fn transforms_say_who_set_them() {
        use crate::types::NodeType;
        let pass = |_: crate::types::IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone();
        let mut g = crate::node_graph::NodeGraphState::default();
        let light = g.add_node(
            "Key".into(),
            NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Rect)),
            egui::pos2(0.0, 0.0),
        );
        let cube = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(200.0, 0.0));
        let mv = g.add_node(
            "Move".into(),
            NodeType::Transform {
                translation: glam::Vec3::X,
                rotation: glam::Vec3::ZERO,
                scale: glam::Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            egui::pos2(200.0, 100.0),
        );
        let merge = g.add_node("Merge".into(), NodeType::merge(), egui::pos2(0.0, 200.0));
        g.add_connection(cube, 0, mv, 0);
        g.add_connection(light, 0, merge, 0);
        g.add_connection(mv, 0, merge, 1);
        g.set_view_flag(merge);
        let key = "/lights/Key".to_string();
        let props = |g: &crate::node_graph::NodeGraphState, path: &str| {
            let (view, _, scene) = g.evaluate_scene(&pass).unwrap();
            scene_properties(g, view, &scene, &[path.to_string()])
        };
        let get = |rows: &[PropRow], name: &str| rows.iter().find(|r| r.name == name).cloned().unwrap();

        let rows = props(&g, &key);
        let local = get(&rows, "Local Transform");
        assert_eq!((local.from.as_str(), local.node), ("Key", Some(light)));
        assert_eq!(local.value, "T(0, 2, 4) R(-30, 0, 0) S(1, 1, 1)");
        assert_eq!(
            get(&rows, "Local to World").value,
            local.value,
            "nothing above it moves it"
        );
        let x = xform_by(&g, merge, &key, None).unwrap();
        assert!(x.writes, "the light holds its own transform");

        // The cube is placed by its own transform: the Transform after it
        // moves that, so it set it last, and the bar does not write into it.
        let rows = props(&g, "/cube");
        let local = get(&rows, "Local Transform");
        assert_eq!((local.from.as_str(), local.node), ("Move", Some(mv)));
        assert_eq!(local.value, "T(1, 0, 0) R(0, 0, 0) S(1, 1, 1)");
        assert!(!xform_by(&g, merge, "/cube", None).unwrap().writes);
        // Without the Transform, the Cube holds it, and is written into.
        let x = xform_by(&g, mv, "/cube", None).unwrap();
        assert_eq!((x.node, x.writes), (mv, false));
        let x = xform_by(&g, cube, "/cube", None).unwrap();
        assert_eq!((x.node, x.writes), (cube, true));
        // The light moved by a Transform: that is what set it last, and the
        // bar does not write into it (it moves by its own amount).
        let mv2 = g.add_node(
            "MoveLight".into(),
            NodeType::Transform {
                translation: glam::Vec3::Y,
                rotation: glam::Vec3::ZERO,
                scale: glam::Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(light, 0, mv2, 0);
        g.add_connection(mv2, 0, merge, 0);
        let x = xform_by(&g, merge, &key, None).unwrap();
        assert_eq!((x.node, x.writes), (mv2, false));
        assert_eq!(
            get(&props(&g, &key), "Local Transform").value,
            "T(0, 3, 4) R(-30, 0, 0) S(1, 1, 1)"
        );
        g.add_connection(light, 0, merge, 0);

        // An Interactive Edit Session moving the light: it is what set it last.
        let session = g.add_node(
            "InteractiveEditSession".into(),
            NodeType::InteractiveEditSession { steps: vec![] },
            egui::pos2(0.0, 300.0),
        );
        g.add_connection(merge, 0, session, 0);
        g.set_view_flag(session);
        g.record_edits(
            "Move",
            &[(key.clone(), "translate", serde_json::json!([5.0, 0.0, 0.0]))],
        );
        let rows = props(&g, &key);
        let local = get(&rows, "Local Transform");
        assert_eq!(
            (local.from.as_str(), local.node),
            ("InteractiveEditSession1", Some(session))
        );
        assert!(local.value.starts_with("T(5, 0, 0)"), "{}", local.value);
        assert!(xform_by(&g, session, &key, None).unwrap().writes);
    }

    #[test]
    fn properties_say_what_a_prim_has_and_where_from() {
        use crate::core::properties::{SetContext, Value};
        use crate::core::set_attribute::SetRow;
        use crate::types::NodeType;
        let pass = |_: crate::types::IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone();
        let mut g = crate::node_graph::NodeGraphState::default();
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: "/root/geo/cube".into(),
                xform: Default::default(),
            },
            egui::pos2(0.0, 0.0),
        );
        let set = g.add_node(
            "Hide".into(),
            NodeType::SetAttribute {
                rows: vec![
                    SetRow {
                        context: SetContext::Property,
                        name: "visibility".into(),
                        value: Value::Token("invisible".into()),
                        keys: vec![],
                    },
                    SetRow {
                        context: SetContext::Property,
                        name: "kind".into(),
                        value: Value::Token("group".into()),
                        keys: vec![],
                    },
                ],
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(cube, 0, set, 0);
        g.nodes.iter_mut().find(|n| n.id == set).unwrap().locations = vec!["/root/geo".into()];
        g.set_view_flag(set);
        let (view, _, scene) = g.evaluate_scene(&pass).unwrap();
        let find = |rows: &[PropRow], name: &str| {
            rows.iter()
                .find(|r| r.name == name)
                .map(|r| (r.value.clone(), r.from.clone()))
        };

        let group = scene_properties(&g, view, &scene, &["/root/geo".to_string()]);
        assert_eq!(find(&group, "type"), Some(("Xform".into(), "Imago".into())));
        assert_eq!(find(&group, "visibility"), Some(("invisible".into(), "Hide".into())));
        // Go to Operator: the shape that made the Xform, the Set Attribute that set a value.
        let op = |rows: &[PropRow], name: &str| rows.iter().find(|r| r.name == name).and_then(|r| r.node);
        assert_eq!((op(&group, "type"), op(&group, "visibility")), (Some(cube), Some(set)));
        assert_eq!(find(&group, "kind"), Some(("group".into(), "Hide".into())));

        let cube_rows = scene_properties(&g, view, &scene, &["/root/geo/cube".to_string()]);
        assert_eq!(find(&cube_rows, "type"), Some(("Mesh".into(), "Imago".into())));
        assert_eq!(
            find(&cube_rows, "visibility"),
            Some(("invisible".into(), "inherited: /root/geo".into()))
        );
        assert_eq!(find(&cube_rows, "kind"), None, "kind is not inherited");
        assert_eq!(find(&cube_rows, "purpose"), Some(("default".into(), "Imago".into())));
        assert_eq!(
            (op(&cube_rows, "purpose"), op(&cube_rows, "visibility")),
            (Some(cube), Some(set)),
            "inherited: the operator that set it on the group"
        );

        // Nothing selected: the root prims.
        let roots = scene_properties(&g, view, &scene, &[]);
        assert!(roots.iter().all(|r| r.path == "/root") && !roots.is_empty());
    }

    /// Curves list their type, basis and wrap as they are, an Edit Primitive
    /// overriding one named as where it comes from, each once.
    #[test]
    fn curves_list_what_edit_primitive_made_them() {
        use crate::core::edit_primitive::{edit, EditKind};
        use crate::core::geo::{CurveBasis, CurveWrap, Geo, Topology};
        use crate::core::geo_mesh::GeoMesh;
        use crate::types::NodeType;
        use std::sync::Arc;
        let mut hair = Geo::from_points(vec![[0.0; 3], [0.0, 1.0, 0.0], [0.0, 2.0, 0.0], [0.0, 3.0, 0.0]]);
        hair.topology = Topology::curves(vec![4], CurveBasis::Bspline, CurveWrap::Nonperiodic);
        let prims = vec![Prim {
            geo: Some(Arc::new(hair.clone())),
            ..Prim::new("/hair".into(), hair.to_mesh())
        }];
        let mut edits = std::collections::BTreeMap::new();
        edits.insert("basis".to_string(), serde_json::json!("catmullRom"));
        let mut g = crate::node_graph::NodeGraphState::default();
        let ep = g.add_node(
            "Groom".into(),
            NodeType::EditPrimitive {
                kind: EditKind::Curves,
                edits: edits.clone(),
            },
            egui::pos2(0.0, 0.0),
        );
        g.nodes.iter_mut().find(|n| n.id == ep).unwrap().locations = vec!["/hair".into()];
        let list = vec!["/hair".to_string()];
        let scene = edit(&EvalResult::Named(prims), &list, EditKind::Curves, &edits);
        let rows = scene_properties(&g, ep, &scene, &list);
        let find = |name: &str| {
            rows.iter()
                .filter(|r| r.name == name)
                .map(|r| (r.value.clone(), r.from.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(find("basis"), [("catmullRom".to_string(), "Groom".to_string())]);
        assert_eq!(find("wrap"), [("nonperiodic".to_string(), "Imago".to_string())]);
    }
}
