//! Groom nodes in ICE: the groom operators (Generate Curves, Clump, Scraggle
//! and the rest) as ICE nodes, each an Execute of an Object graph run on the
//! skin. Generate Curves grows the groom's curves; each groom node after it
//! works on them, by the same code as its scene operator; at the end they are
//! a prim of their own beside the skin, as an Add Points' points are.
//!
//! The ICE engine never sees them. A graph with groom nodes runs its
//! Execution Ports in stretches (`run`): the ordinary ports between groom
//! nodes run in the engine as ever, each groom node between them. A value
//! wired into a groom node (a noise into Clump's Tightness) is worked out by
//! a short run of the engine that writes it to an attribute. Each step's
//! curves are kept (`cache`), so a change late in the graph runs only what
//! follows. See `docs/dev/groom.md`.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glam::Mat4;

use crate::core::geo::{Attr, Column, Context, Geo, Role};
use crate::core::geo_mesh::GeoMesh;
use crate::types::{EvalResult, NodeType, Prim};

/// A groom operator held by an ICE node: the scene operator's own settings.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct GroomOp(pub Box<NodeType>);

impl PartialEq for GroomOp {
    fn eq(&self, other: &Self) -> bool {
        serde_json::to_value(&self.0).ok() == serde_json::to_value(&other.0).ok()
    }
}

/// The groom operators an ICE graph offers, with what each does.
pub fn kinds() -> Vec<(NodeType, &'static str)> {
    vec![
        (
            NodeType::GenerateCurves { settings: Default::default() },
            "Grows the groom's curves on the skin the graph runs on, by count and density (Length wireable, a multiplier); the groom nodes after it work on them. At the end they are a curves prim at its Primitive Location; an Execute",
        ),
        (
            NodeType::GroomBrushes { session: Default::default() },
            "Curves styled by hand in the Viewer (select it, as a layer of an Interactive Groom, and brush): comb, plant, draw, snake and the rest, in layers of strokes; on the groom, or from nothing (plant or draw guides)",
        ),
        (
            NodeType::GenerateSpines { settings: crate::core::groom::spines_preset() },
            "Clump spines grown from the hair wired into its Strands (each the blend of the hairs nearest its root): wire its Strands out into a Clump's Spines, through Scraggle or Lift to change them",
        ),
        (
            NodeType::Clump { settings: Default::default() },
            "Pulls the groom's hair into clumps around spines it grows (Tightness wireable, a multiplier); Blend: how much of its change is kept; an Execute",
        ),
        (NodeType::Scraggle { settings: Default::default() }, "Scraggle on the groom's hair; Blend: how much of its change is kept; an Execute"),
        (NodeType::Frizz { settings: Default::default() }, "Frizz on the groom's hair; Blend: how much of its change is kept; an Execute"),
        (NodeType::Lift { settings: Default::default() }, "Lifts the groom's hair off the skin; Blend: how much of its change is kept; an Execute"),
        (NodeType::Bend { settings: Default::default() }, "Bends the groom's hair towards the skin; Blend: how much of its change is kept; an Execute"),
        (NodeType::Length { settings: Default::default() }, "The groom's hair longer or shorter; Blend: how much of its change is kept; an Execute"),
        (NodeType::Collide { settings: Default::default() }, "Keeps the groom's hair out of the skin; Blend: how much of its change is kept; an Execute"),
        (NodeType::GroomMask { settings: Default::default() }, "Writes a mask on the groom's hair, for the nodes after; an Execute"),
    ]
}

/// `true`, for serde's defaults.
pub fn yes() -> bool {
    true
}

/// What a groom node's input takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Takes {
    /// A value a wire can drive, this unwired.
    Value(f32),
    /// Curves from another groom node's Strands output.
    Strands,
}

/// A groom node's inputs, in order. Length and Tightness multiply the
/// node's own; Blend is how much of its change is kept (0 to 1). Guides and
/// Spines take curves from another groom node's Strands; Strands is what its
/// own Strands output works on (wired into the Execution Ports it works on
/// the groom instead).
pub fn sockets(op: &NodeType) -> Vec<(&'static str, Takes)> {
    use Takes::*;
    match op {
        NodeType::GenerateCurves { .. } => vec![("Length", Value(1.0)), ("Guides", Strands)],
        NodeType::GenerateSpines { .. } => vec![("Strands", Strands)],
        NodeType::Clump { .. } => vec![
            ("Tightness", Value(1.0)),
            ("Blend", Value(1.0)),
            ("Spines", Strands),
            ("Strands", Strands),
        ],
        NodeType::GroomMask { .. } => vec![("Strands", Strands)],
        _ => vec![("Blend", Value(1.0)), ("Strands", Strands)],
    }
}

/// A groom node's value inputs, with what each takes unwired.
pub fn drivers(op: &NodeType) -> Vec<(&'static str, f32)> {
    sockets(op)
        .into_iter()
        .filter_map(|(n, t)| match t {
            Takes::Value(v) => Some((n, v)),
            Takes::Strands => None,
        })
        .collect()
}

/// The groom's curves between steps: their geometry (in the skin's space),
/// where they go, and a key for what made them.
#[derive(Clone)]
pub struct Groom {
    pub curves: Geo,
    pub location: String,
    key: u64,
}

/// The skin's path while groom steps run.
pub const SKIN: &str = "/groom/skin";
/// The curves' path while groom steps run.
pub const CURVES: &str = "/groom/curves";

/// What a geometry is, cheaply: its sizes and every column's shared data.
fn fingerprint(geo: &Geo) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for ctx in [Context::Point, Context::Face, Context::Corner, Context::Object] {
        geo.count(ctx).hash(&mut h);
        for (name, a) in geo.attrs(ctx) {
            name.hash(&mut h);
            let at = match &a.column {
                Column::Bool(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Int(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Float(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Vec2(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Vec3(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Vec4(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Quat(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Mat4(v) => Arc::as_ptr(v) as *const u8 as usize,
                Column::Token(v) => Arc::as_ptr(v) as *const u8 as usize,
            };
            at.hash(&mut h);
        }
    }
    h.finish()
}

thread_local! {
    /// The groom node a run stops at (engine node), to give what reaches it
    /// (`CAUGHT`): the Viewer's brushes on an Interactive Groom's layer.
    static STOP: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    static CAUGHT: std::cell::RefCell<Option<Option<Groom>>> = const { std::cell::RefCell::new(None) };
    /// What reached the stopped node's Guides and Spines: the Viewer's
    /// guides and spines of an Interactive Groom.
    static CAUGHT_STRANDS: std::cell::RefCell<Vec<(String, Groom)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The message a run stopped at `STOP` ends with: not an error.
pub const STOPPED: &str = "\u{0}stopped";

/// Stop the next run on this thread at engine node `node` (`take_caught`).
pub fn stop_at(node: Option<usize>) {
    STOP.with(|s| s.set(node));
    CAUGHT.with(|c| *c.borrow_mut() = None);
    CAUGHT_STRANDS.with(|c| c.borrow_mut().clear());
}

/// What reached the node a run stopped at: `None` if it never ran there;
/// `Some(None)` if nothing (no curves yet).
pub fn take_caught() -> Option<Option<Groom>> {
    STOP.with(|s| s.set(None));
    CAUGHT.with(|c| c.borrow_mut().take())
}

/// What reached the stopped node's Guides, Spines (by name), taken.
pub fn take_caught_strands() -> Vec<(String, Groom)> {
    CAUGHT_STRANDS.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// The steps' curves kept, the most recent first.
mod cache {
    use std::sync::Mutex;

    const KEPT: usize = 24;
    static KEPT_OUT: Mutex<Vec<(u64, super::Groom)>> = Mutex::new(Vec::new());

    pub fn get(key: u64) -> Option<super::Groom> {
        let mut kept = KEPT_OUT.lock().ok()?;
        let i = kept.iter().position(|(k, _)| *k == key)?;
        let e = kept.remove(i);
        let out = e.1.clone();
        kept.insert(0, e);
        Some(out)
    }

    pub fn put(key: u64, g: &super::Groom) {
        if let Ok(mut kept) = KEPT_OUT.lock() {
            kept.retain(|(k, _)| *k != key);
            kept.insert(0, (key, g.clone()));
            kept.truncate(KEPT);
        }
    }
}

pub fn prim(path: &str, geo: &Geo) -> Prim {
    Prim {
        geo: Some(Arc::new(geo.clone())),
        ..Prim::new(path.into(), geo.to_mesh_lean())
    }
}

fn curves_of(r: &EvalResult, not: &str) -> Option<Geo> {
    let EvalResult::Named(ps) = r else {
        return None;
    };
    ps.iter()
        .filter(|p| p.path != not && !p.mesh.curve_counts.is_empty())
        .find_map(|p| Some(p.geo.as_deref()?.clone()))
}

/// One groom step: `op` on `groom` (none before Generate Curves), on `skin`,
/// with its inputs' values `drivers` (by name).
pub fn step(
    op: &NodeType,
    drivers: &[(&str, f32)],
    wired: &[(&str, Groom)],
    skin: &Geo,
    groom: Option<&Groom>,
) -> Result<Groom, String> {
    let d = |n: &str| drivers.iter().find(|(k, _)| *k == n).map(|x| x.1);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    groom
        .map_or(fingerprint(skin), |g| g.key ^ fingerprint(skin).rotate_left(13))
        .hash(&mut h);
    serde_json::to_vec(op).unwrap_or_default().hash(&mut h);
    for (k, v) in drivers {
        (k, v.to_bits()).hash(&mut h);
    }
    for (k, g) in wired {
        (k, g.key).hash(&mut h);
    }
    let strands = |n: &str| wired.iter().find(|(k, _)| *k == n).map(|x| &x.1);
    let as_scene = |g: &Groom| EvalResult::Named(vec![prim(SKIN, skin), prim(CURVES, &g.curves)]);
    let key = h.finish();
    if let Some(g) = cache::get(key) {
        return Ok(g);
    }
    let skin_prim = prim(SKIN, skin);
    let out = match op {
        NodeType::GenerateCurves { settings } => {
            let mut s = settings.clone();
            s.length *= d("Length").unwrap_or(1.0);
            let guides = strands("Guides").map(as_scene);
            let made = crate::core::groom::generate(&EvalResult::Named(vec![skin_prim]), guides.as_ref(), &s);
            let curves =
                curves_of(&made, SKIN).ok_or("Generate Curves grew no curves: the graph runs on a mesh, its skin")?;
            Groom {
                curves,
                location: s.location.clone(),
                key,
            }
        }
        NodeType::GenerateSpines { settings } => {
            let hair = groom.ok_or("Generate Spines grows spines from hair: wire curves into its Strands")?;
            let made = crate::core::groom::generate_spines(&as_scene(hair), settings);
            let curves = curves_of(&made, SKIN).ok_or("Generate Spines grew no spines")?;
            Groom {
                curves,
                location: settings.location.clone(),
                key,
            }
        }
        // Groom Brushes with nothing before it: what it plants and draws.
        NodeType::GroomBrushes { .. } if groom.is_none() => {
            let made = crate::node_graph::nodes::evaluate_node_type(
                op,
                &[EvalResult::Named(vec![skin_prim])],
                &|_, g, _| g.clone(),
                0,
            )
            .ok_or("The groom node gave nothing back")?;
            // Nothing planted yet: no curves, an empty groom.
            let curves = curves_of(&made, SKIN).unwrap_or_else(|| {
                let mut g = Geo::from_points(vec![]);
                g.topology = crate::core::geo::Topology::curves(
                    vec![],
                    xms_geo::CurveBasis::Linear,
                    xms_geo::CurveWrap::Nonperiodic,
                );
                g
            });
            Groom {
                curves,
                location: "curves".into(),
                key,
            }
        }
        _ => {
            let g = groom.ok_or("No curves to work on: Generate Curves first, or wire curves into Reference 1 (or a Get Reference into its Strands)")?;
            let mut op = op.clone();
            if let NodeType::Clump { settings } = &mut op {
                settings.tightness *= d("Tightness").unwrap_or(1.0);
            }
            let scene = EvalResult::Named(vec![skin_prim, prim(CURVES, &g.curves)]);
            let made = match (&op, strands("Spines")) {
                (NodeType::Clump { settings }, Some(sp)) => crate::core::groom_clump::apply(
                    &scene,
                    Some(&EvalResult::Named(vec![prim(CURVES, &sp.curves)])),
                    settings,
                ),
                _ => crate::node_graph::nodes::evaluate_node_type(&op, &[scene], &|_, g, _| g.clone(), 0)
                    .ok_or("The groom node gave nothing back")?,
            };
            let mut curves = curves_of(&made, SKIN).ok_or("The groom node lost the curves")?;
            // Blend: only so much of its change kept.
            let blend = d("Blend").unwrap_or(1.0).clamp(0.0, 1.0);
            if blend < 1.0 && curves.points().len() == g.curves.points().len() {
                let pts: Vec<[f32; 3]> = g
                    .curves
                    .points()
                    .iter()
                    .zip(curves.points())
                    .map(|(a, b)| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * blend))
                    .collect();
                curves.set(Context::Point, "P", Attr::new(Column::Vec3(Arc::new(pts)), Role::Point));
            }
            Groom {
                curves,
                location: g.location.clone(),
                key,
            }
        }
    };
    cache::put(key, &out);
    Ok(out)
}

/// What a graph with groom nodes made: the skin as its ordinary ports left it,
/// what its Instancers and Add Points made, and the groom.
pub struct Ran {
    pub geo: Geo,
    pub instances: Vec<xms_ice::Instances>,
    pub points: Vec<xms_ice::AddedPoints>,
    pub groom: Option<Groom>,
}

/// `graph` (the engine's) with its groom nodes (`grooms`, by node) run as
/// steps between stretches of its other Execute ports, on `skin`. An error:
/// the node and why.
pub fn run(
    graph: &xms_ice::Graph,
    grooms: &HashMap<usize, NodeType>,
    off: &std::collections::HashSet<usize>,
    skin: &Geo,
    space: Mat4,
    params: &HashMap<String, xms_ice::Value>,
    references: &[xms_ice::Reference],
) -> Result<Ran, (usize, String)> {
    use xms_ice::{Input, Op};
    let first = *grooms.keys().min().unwrap_or(&0);
    let r = graph
        .nodes
        .iter()
        .position(|n| matches!(n.op, Op::Root { .. }))
        .ok_or((first, "The graph has no root".to_string()))?;
    if !matches!(
        graph.nodes[r].op,
        Op::Root {
            context: Context::Object
        }
    ) {
        return Err((
            first,
            "Groom nodes run in an Object graph: set the Execution Ports to Object, the graph on the skin".into(),
        ));
    }
    // The graph without the groom nodes' inputs: the engine never runs them.
    let mut base = graph.clone();
    for k in grooms.keys() {
        base.nodes[*k].inputs.clear();
    }
    let ports = graph.nodes[r].inputs.clone();
    let mut out = Ran {
        geo: skin.clone(),
        instances: vec![],
        points: vec![],
        groom: None,
    };
    // The ordinary ports `pending`, run in the engine on the skin as it is.
    let run_ports = |pending: Vec<Input>, out: &mut Ran| -> Result<(), (usize, String)> {
        if pending.is_empty() {
            return Ok(());
        }
        let mut g = base.clone();
        g.nodes[r].inputs = pending;
        let plan = xms_ice::compile_with(&g, &out.geo, references).map_err(|e| (e.node, e.message))?;
        let ran = xms_ice::run_in(&plan, &out.geo, space, params, references);
        out.geo = ran.geo;
        out.instances.extend(ran.instances);
        out.points.extend(ran.points);
        Ok(())
    };
    let mut pending = vec![];
    let mut memo: HashMap<usize, Groom> = HashMap::new();
    for p in ports {
        let Input::Wire { node, .. } = p else {
            pending.push(p);
            continue;
        };
        if !grooms.contains_key(&node) {
            pending.push(p);
            continue;
        }
        run_ports(std::mem::take(&mut pending), &mut out)?;
        let g = node_step(
            &Ctx {
                graph,
                base: &base,
                grooms,
                off,
                r,
                space,
                params,
                references,
            },
            node,
            &out.geo,
            out.groom.as_ref(),
            &mut memo,
            0,
        )?;
        out.groom = Some(g);
    }
    run_ports(pending, &mut out)?;
    Ok(out)
}

/// What `run`'s groom steps need of the graph.
struct Ctx<'a> {
    graph: &'a xms_ice::Graph,
    base: &'a xms_ice::Graph,
    grooms: &'a HashMap<usize, NodeType>,
    off: &'a std::collections::HashSet<usize>,
    r: usize,
    space: Mat4,
    params: &'a HashMap<String, xms_ice::Value>,
    references: &'a [xms_ice::Reference],
}

/// The groom node `node` run on `on` (the groom, run as an Execute; else
/// what its Strands input brings, for its Strands output), on `skin`: its
/// value inputs as set or worked out by the engine, its Guides, Spines and
/// Strands from the groom nodes wired there (each once, `memo`).
fn node_step(
    c: &Ctx,
    node: usize,
    skin: &Geo,
    on: Option<&Groom>,
    memo: &mut HashMap<usize, Groom>,
    depth: usize,
) -> Result<Groom, (usize, String)> {
    use xms_ice::{Input, Op};
    if depth > 64 {
        return Err((node, "The groom nodes are wired in a loop".into()));
    }
    let op = &c.grooms[&node];
    // Off: what it would work on, as it came.
    if c.off.contains(&node) {
        let brought = if depth == 0 {
            None
        } else {
            strands_in(c, node, skin, on, memo, depth + 1)?
        };
        return brought
            .or(on.cloned())
            .ok_or((node, "Turned off with nothing before it".into()));
    }
    let socks = sockets(op);
    let mut values: Vec<(&str, f32)> = vec![];
    let mut wired_values: Vec<(usize, Input)> = vec![];
    let mut strands: Vec<(&str, Groom)> = vec![];
    for (i, (name, takes)) in socks.iter().enumerate() {
        let input = c.graph.nodes[node].inputs.get(i);
        match (takes, input) {
            (Takes::Value(_), Some(w @ Input::Wire { .. })) => wired_values.push((i, w.clone())),
            (Takes::Value(d), Some(Input::Value(v))) => values.push((name, as_f32(v).unwrap_or(*d))),
            (Takes::Value(d), None) => values.push((name, *d)),
            // A Get Reference: the curves of the reference it reads.
            (Takes::Strands, Some(Input::Wire { node: from, .. }))
                if matches!(c.graph.nodes[*from].op, xms_ice::Op::GetReference { .. }) =>
            {
                let xms_ice::Op::GetReference { input, paths } = &c.graph.nodes[*from].op else {
                    unreachable!()
                };
                let g = reference_curves(c, *input, paths.as_deref()).ok_or((
                    node,
                    format!("{name}: no curves on the reference its Get Reference reads"),
                ))?;
                strands.push((name, g));
            }
            (Takes::Strands, Some(Input::Wire { node: from, .. })) => {
                if !c.grooms.contains_key(from) {
                    return Err((
                        node,
                        format!("{name} takes curves: wire another groom node's Strands into it"),
                    ));
                }
                // The node wired there, on what its own Strands input brings.
                let g = match memo.get(from) {
                    Some(g) => g.clone(),
                    None => {
                        // The chain's first node, its own Strands unwired,
                        // starts from the groom as it is here, for spines grown
                        // from it; from nothing, for guides (planted or grown
                        // anew) and for curves by hand.
                        let by_hand =
                            matches!(c.grooms.get(&chain_head(c, *from)), Some(NodeType::GroomBrushes { .. }));
                        let base = if *name == "Guides" || by_hand { None } else { on };
                        let brought = strands_in(c, *from, skin, base, memo, depth + 1)?.or(base.cloned());
                        let g = node_step(c, *from, skin, brought.as_ref(), memo, depth + 1)?;
                        memo.insert(*from, g.clone());
                        g
                    }
                };
                strands.push((name, g));
            }
            (Takes::Strands, _) => {}
        }
    }
    if !wired_values.is_empty() {
        let mut g = c.base.clone();
        let mut sets = vec![];
        for (i, w) in &wired_values {
            let at = g.add(
                Op::SetData {
                    name: format!("__groom_{i}"),
                    context: Some(Context::Object),
                    resample: xms_ice::Resample::Average,
                },
                vec![w.clone()],
            );
            sets.push(Input::Wire { node: at, output: 0 });
        }
        g.nodes[c.r].inputs = sets;
        let plan = xms_ice::compile_with(&g, skin, c.references).map_err(|e| (e.node, e.message))?;
        let ran = xms_ice::run_in(&plan, skin, c.space, c.params, c.references);
        for (i, _) in &wired_values {
            let Takes::Value(d) = socks[*i].1 else { continue };
            let v = ran
                .geo
                .attr(Context::Object, &format!("__groom_{i}"))
                .and_then(|a| match &a.column {
                    Column::Float(v) => v.first().copied(),
                    Column::Int(v) => v.first().map(|x| *x as f32),
                    Column::Bool(v) => v.first().map(|x| *x as u8 as f32),
                    _ => None,
                })
                .unwrap_or(d);
            values.push((socks[*i].0, v));
        }
    }
    // Its own Strands input is what it works on, but for an Execute (the groom).
    let own = strands
        .iter()
        .position(|(n, _)| *n == "Strands")
        .map(|i| strands.remove(i).1);
    let on = if depth == 0 {
        on.cloned().or(own)
    } else {
        own.or(on.cloned())
    };
    // Nothing before a node that works on curves: Reference 1's curves (the
    // groom brought in, to clump, comb or shape).
    let makes = matches!(
        op,
        NodeType::GenerateCurves { .. } | NodeType::GenerateSpines { .. } | NodeType::GroomBrushes { .. }
    );
    let on = if on.is_none() && !makes {
        reference_curves(c, 1, None)
    } else {
        on
    };
    // Asked to stop here: what reaches it, kept; the run goes no further.
    if STOP.with(|s| s.get()) == Some(node) {
        CAUGHT.with(|c| *c.borrow_mut() = Some(on));
        CAUGHT_STRANDS.with(|c| *c.borrow_mut() = strands.iter().map(|(n, g)| (n.to_string(), g.clone())).collect());
        return Err((node, STOPPED.into()));
    }
    step(op, &values, &strands, skin, on.as_ref()).map_err(|m| (node, m))
}

/// What the groom node `node`'s Strands input brings: the Strands of the
/// groom node wired there, run on what its own brings in turn.
/// The curves prims of the reference input `input` (1: Reference 1), those
/// at `paths` when given, as a groom: into the skin's space, one prim's as
/// they are, several joined (their points and curves; their other
/// attributes dropped). None when there are none.
fn reference_curves(c: &Ctx, input: usize, paths: Option<&[String]>) -> Option<Groom> {
    let r = c.references.get(input.checked_sub(1)?)?;
    let to = c.space.inverse();
    let found: Vec<(&str, Geo)> = r
        .meshes
        .iter()
        .filter(|m| paths.is_none_or(|ps| ps.iter().any(|p| p == &m.path)))
        .filter_map(|m| {
            let g = m.geo.get();
            matches!(g.topology, crate::core::geo::Topology::Curves { .. }).then(|| {
                let mut g = (**g).clone();
                let into = to * m.world;
                let pts: Vec<[f32; 3]> = g
                    .points()
                    .iter()
                    .map(|p| into.transform_point3(glam::Vec3::from(*p)).to_array())
                    .collect();
                g.set(Context::Point, "P", Attr::new(Column::Vec3(Arc::new(pts)), Role::Point));
                (m.path.as_str(), g)
            })
        })
        .collect();
    let (path, curves) = match found.len() {
        0 => return None,
        1 => found.into_iter().next()?,
        _ => {
            let path = found[0].0;
            let (mut pts, mut counts) = (vec![], vec![]);
            let (mut basis, mut wrap) = (xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
            for (_, g) in &found {
                if let crate::core::geo::Topology::Curves {
                    counts: n,
                    basis: b,
                    wrap: w,
                } = &g.topology
                {
                    counts.extend(n.iter().copied());
                    (basis, wrap) = (*b, *w);
                }
                pts.extend_from_slice(g.points());
            }
            let mut g = Geo::from_points(pts);
            g.topology = crate::core::geo::Topology::curves(counts, basis, wrap);
            (path, g)
        }
    };
    Some(Groom {
        key: fingerprint(&curves) ^ 0x5265_6643,
        curves,
        location: path.to_string(),
    })
}

thread_local! {
    /// Set while a Viewer that hides curves cooks what it shows: groom
    /// graphs leave their groom out (`light`).
    static LIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this thread cooks with grooms left out: for a Viewer whose Show
/// menu hides curves, so combing guides or spines doesn't run the whole
/// groom. Never for a render or an export (they cook on their own).
pub fn light() -> bool {
    LIGHT.with(|l| l.get())
}

/// While it lives, this thread cooks with grooms left out when `on`.
pub struct Light(bool);

impl Light {
    pub fn new(on: bool) -> Light {
        Light(LIGHT.with(|l| l.replace(on)))
    }
}

impl Drop for Light {
    fn drop(&mut self) {
        LIGHT.with(|l| l.set(self.0));
    }
}

/// The first node of the chain ending at `node`: back along the Strands
/// wires to the one whose own Strands is unwired.
fn chain_head(c: &Ctx, mut node: usize) -> usize {
    use xms_ice::Input;
    for _ in 0..c.graph.nodes.len() {
        let Some(op) = c.grooms.get(&node) else { break };
        let Some(i) = sockets(op).iter().position(|(n, _)| *n == "Strands") else {
            break;
        };
        match c.graph.nodes[node].inputs.get(i) {
            Some(Input::Wire { node: from, .. }) if c.grooms.contains_key(from) => node = *from,
            _ => break,
        }
    }
    node
}

fn strands_in(
    c: &Ctx,
    node: usize,
    skin: &Geo,
    on: Option<&Groom>,
    memo: &mut HashMap<usize, Groom>,
    depth: usize,
) -> Result<Option<Groom>, (usize, String)> {
    use xms_ice::Input;
    let op = &c.grooms[&node];
    let Some(i) = sockets(op).iter().position(|(n, _)| *n == "Strands") else {
        return Ok(None);
    };
    let Some(Input::Wire { node: from, .. }) = c.graph.nodes[node].inputs.get(i) else {
        return Ok(None);
    };
    if let xms_ice::Op::GetReference { input, paths } = &c.graph.nodes[*from].op {
        return reference_curves(c, *input, paths.as_deref()).map(Some).ok_or((
            node,
            "Strands: no curves on the reference its Get Reference reads".into(),
        ));
    }
    if !c.grooms.contains_key(from) {
        return Err((
            node,
            "Strands takes curves: wire another groom node's Strands or a Get Reference into it".into(),
        ));
    }
    if let Some(g) = memo.get(from) {
        return Ok(Some(g.clone()));
    }
    let brought = strands_in(c, *from, skin, on, memo, depth + 1)?.or(on.cloned());
    let g = node_step(c, *from, skin, brought.as_ref(), memo, depth + 1)?;
    memo.insert(*from, g.clone());
    Ok(Some(g))
}

fn as_f32(v: &xms_ice::Value) -> Option<f32> {
    match v {
        xms_ice::Value::Float(f) => Some(*f),
        xms_ice::Value::Int(i) => Some(*i as f32),
        xms_ice::Value::Bool(b) => Some(*b as u8 as f32),
        _ => None,
    }
}

/// The groom an ICE graph made on `skin` (its prim), as a prim beside it at
/// its Primitive Location, numbered if the path is taken; it records its skin
/// as Generate Curves' curves do.
pub fn prim_beside(skin: &Prim, groom: &Groom, taken: &mut std::collections::HashSet<String>) -> Prim {
    let parent = skin.path.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
    let wanted = if groom.location.starts_with('/') {
        groom.location.trim_end_matches('/').to_string()
    } else {
        format!("{parent}/{}", groom.location.trim_matches('/'))
    };
    let mut path = wanted.clone();
    let mut k = 1;
    while !taken.insert(path.clone()) {
        path = format!("{wanted}_{k}");
        k += 1;
    }
    let mut curves = groom.curves.clone();
    curves.set(
        Context::Object,
        crate::core::groom::GROOM_SKIN,
        Attr::new(Column::Token(Arc::new(vec![skin.path.as_str().into()])), Role::None),
    );
    Prim {
        place: skin.place.clone(),
        // Not lean: the Viewer draws curves at their widths, a primvar.
        mesh: Arc::new(curves.to_mesh()),
        geo: Some(Arc::new(curves)),
        ..Prim::new(path, Default::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generate Curves grows the groom; Clump after it matches the scene
    /// operators; Blend 0 keeps the curves as they came; Clump first is an
    /// error.
    #[test]
    fn groom_steps_match_the_scene_operators() {
        let skin = crate::core::groom::tests::grid(4);
        let gen = NodeType::GenerateCurves {
            settings: crate::core::groom::Generate {
                count: 200,
                points: 6,
                ..Default::default()
            },
        };
        let clump = NodeType::Clump {
            settings: Default::default(),
        };
        assert!(step(&clump, &[], &[], &skin, None).is_err());
        let g = step(&gen, &[("Length", 1.0)], &[], &skin, None).unwrap();
        assert!(g.curves.points().len() >= 200 * 6 * 9 / 10);
        let c = step(&clump, &[("Tightness", 1.0), ("Blend", 1.0)], &[], &skin, Some(&g)).unwrap();
        // As Clump on the same scene.
        let scene = EvalResult::Named(vec![prim(SKIN, &skin), prim(CURVES, &g.curves)]);
        let NodeType::Clump { settings } = &clump else {
            unreachable!()
        };
        let want = curves_of(&crate::core::groom_clump::apply(&scene, None, settings), SKIN).unwrap();
        assert_eq!(c.curves.points(), want.points());
        let kept = step(&clump, &[("Tightness", 1.0), ("Blend", 0.0)], &[], &skin, Some(&g)).unwrap();
        assert_eq!(kept.curves.points(), g.curves.points());
        // Groom Brushes from nothing (a guides sub-layer): an empty groom,
        // not an error; on the groom, the groom as it came (no strokes).
        let brushes = NodeType::GroomBrushes {
            session: Default::default(),
        };
        let empty = step(&brushes, &[], &[], &skin, None).unwrap();
        assert_eq!(empty.curves.points().len(), 0);
        let same = step(&brushes, &[("Blend", 1.0)], &[], &skin, Some(&g)).unwrap();
        assert_eq!(same.curves.points(), g.curves.points());
    }
}
