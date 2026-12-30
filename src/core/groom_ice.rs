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

/// A groom node's inputs, each a value a wire can drive, with what it takes
/// unwired: Length and Tightness multiply the node's own, Blend is how much
/// of the node's change is kept (0 to 1).
pub fn drivers(op: &NodeType) -> Vec<(&'static str, f32)> {
    match op {
        NodeType::GenerateCurves { .. } => vec![("Length", 1.0)],
        NodeType::Clump { .. } => vec![("Tightness", 1.0), ("Blend", 1.0)],
        NodeType::GroomMask { .. } => vec![],
        _ => vec![("Blend", 1.0)],
    }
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
const SKIN: &str = "/groom/skin";
/// The curves' path while groom steps run.
const CURVES: &str = "/groom/curves";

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

fn prim(path: &str, geo: &Geo) -> Prim {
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
pub fn step(op: &NodeType, drivers: &[(&str, f32)], skin: &Geo, groom: Option<&Groom>) -> Result<Groom, String> {
    let d = |n: &str| drivers.iter().find(|(k, _)| *k == n).map(|x| x.1);
    let mut h = std::collections::hash_map::DefaultHasher::new();
    groom
        .map_or(fingerprint(skin), |g| g.key ^ fingerprint(skin).rotate_left(13))
        .hash(&mut h);
    serde_json::to_vec(op).unwrap_or_default().hash(&mut h);
    for (k, v) in drivers {
        (k, v.to_bits()).hash(&mut h);
    }
    let key = h.finish();
    if let Some(g) = cache::get(key) {
        return Ok(g);
    }
    let skin_prim = prim(SKIN, skin);
    let out = match op {
        NodeType::GenerateCurves { settings } => {
            let mut s = settings.clone();
            s.length *= d("Length").unwrap_or(1.0);
            let made = crate::core::groom::generate(&EvalResult::Named(vec![skin_prim]), None, &s);
            let curves =
                curves_of(&made, SKIN).ok_or("Generate Curves grew no curves: the graph runs on a mesh, its skin")?;
            Groom {
                curves,
                location: s.location.clone(),
                key,
            }
        }
        _ => {
            let g = groom.ok_or("Generate Curves first: the groom nodes after it work on the curves it grows")?;
            let mut op = op.clone();
            if let NodeType::Clump { settings } = &mut op {
                settings.tightness *= d("Tightness").unwrap_or(1.0);
            }
            let scene = EvalResult::Named(vec![skin_prim, prim(CURVES, &g.curves)]);
            let made = crate::node_graph::nodes::evaluate_node_type(&op, &[scene], &|_, g, _| g.clone(), 0)
                .ok_or("The groom node gave nothing back")?;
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
    for p in ports {
        let Input::Wire { node, .. } = p else {
            pending.push(p);
            continue;
        };
        let Some(op) = grooms.get(&node) else {
            pending.push(p);
            continue;
        };
        run_ports(std::mem::take(&mut pending), &mut out)?;
        // Its inputs' values: as set, or worked out by the engine when wired.
        let names = drivers(op);
        let mut values: Vec<(&str, f32)> = vec![];
        let mut wired: Vec<(usize, Input)> = vec![];
        for (i, (name, default)) in names.iter().enumerate() {
            match graph.nodes[node].inputs.get(i) {
                Some(w @ Input::Wire { .. }) => wired.push((i, w.clone())),
                Some(Input::Value(v)) => values.push((name, as_f32(v).unwrap_or(*default))),
                None => values.push((name, *default)),
            }
        }
        if !wired.is_empty() {
            let mut g = base.clone();
            let mut sets = vec![];
            for (i, w) in &wired {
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
            g.nodes[r].inputs = sets;
            let plan = xms_ice::compile_with(&g, &out.geo, references).map_err(|e| (e.node, e.message))?;
            let ran = xms_ice::run_in(&plan, &out.geo, space, params, references);
            for (i, _) in &wired {
                let v = ran
                    .geo
                    .attr(Context::Object, &format!("__groom_{i}"))
                    .and_then(|a| match &a.column {
                        Column::Float(v) => v.first().copied(),
                        Column::Int(v) => v.first().map(|x| *x as f32),
                        Column::Bool(v) => v.first().map(|x| *x as u8 as f32),
                        _ => None,
                    })
                    .unwrap_or(names[*i].1);
                values.push((names[*i].0, v));
            }
        }
        out.groom = Some(step(op, &values, &out.geo, out.groom.as_ref()).map_err(|m| (node, m))?);
    }
    run_ports(pending, &mut out)?;
    Ok(out)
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
        mesh: Arc::new(curves.to_mesh_lean()),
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
        assert!(step(&clump, &[], &skin, None).is_err());
        let g = step(&gen, &[("Length", 1.0)], &skin, None).unwrap();
        assert!(g.curves.points().len() >= 200 * 6 * 9 / 10);
        let c = step(&clump, &[("Tightness", 1.0), ("Blend", 1.0)], &skin, Some(&g)).unwrap();
        // As Clump on the same scene.
        let scene = EvalResult::Named(vec![prim(SKIN, &skin), prim(CURVES, &g.curves)]);
        let NodeType::Clump { settings } = &clump else {
            unreachable!()
        };
        let want = curves_of(&crate::core::groom_clump::apply(&scene, None, settings), SKIN).unwrap();
        assert_eq!(c.curves.points(), want.points());
        let kept = step(&clump, &[("Tightness", 1.0), ("Blend", 0.0)], &skin, Some(&g)).unwrap();
        assert_eq!(kept.curves.points(), g.curves.points());
    }
}
