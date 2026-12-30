//! Visualise Mask: a groom operator's mask shown on the curves drawn in the
//! Viewer, coloured black (0) to orange (1), while it is selected and the
//! toggle is on. Kept by the operator's cook key, so it is made again only when the
//! operator or what comes into it changes.

use std::sync::Arc;

use crate::core::geo::Topology;
use crate::core::groom_mask::{values, Mask};
use crate::types::{EvalResult, NodeType};

use super::scene::StrandColours;
use super::{Viewer, ViewerInput};

/// The colours made, and the cook key they were made at.
#[derive(Default)]
pub struct State {
    key: Option<u64>,
    colours: Option<StrandColours>,
    /// Show Guides and Show Spines: the lines, and the key they were made
    /// at.
    aux_key: Option<u64>,
    aux: Option<AuxCurves>,
}

/// Curves a groom operator works from (Show Guides, Show Spines), drawn as
/// bright flat ribbons a few pixels wide among what is shown, hidden by what
/// is in front: in the world, a colour per point.
#[derive(Clone)]
pub struct AuxCurves {
    pub mesh: Arc<crate::types::MeshData>,
    pub colours: Arc<Vec<[f32; 4]>>,
    pub key: u64,
}

/// The operator's mask, when it shows it.
fn shown(n: &NodeType) -> Option<&Mask> {
    let m = match n {
        NodeType::Clump { settings } => &settings.mask,
        NodeType::Scraggle { settings } => &settings.mask,
        NodeType::Frizz { settings } => &settings.mask,
        NodeType::GroomMask { settings } => &settings.mask,
        NodeType::Lift { settings } => &settings.mask,
        NodeType::Collide { settings } => &settings.mask,
        NodeType::Bend { settings } => &settings.mask,
        NodeType::Length { settings } => &settings.mask,
        _ => return None,
    };
    m.show.then_some(m)
}

/// Clump's spines, one colour for all (cyan; guides are yellow). Each
/// clump's own colour is its `clumpId`'s, in the Viewer's Attributes.
/// Spines by clump level: big clumps blue, the second level green, the
/// third purple, full width for the first and half for the rest (the
/// alpha is the width's share; see `vs_ribbon`).
const SPINE: [f32; 4] = [0.0, 0.04, 0.9, 1.0];
const SPINE_2: [f32; 4] = [0.2, 0.9, 0.35, 0.5];
const SPINE_3: [f32; 4] = [0.75, 0.4, 1.0, 0.5];

/// A Clump's level: 1 with no Within, else one more than the level it is
/// within (`clumpId` 1, `clumpId2` 2…).
fn clump_level(c: &crate::core::groom_clump::Clump) -> u32 {
    if c.within.is_empty() {
        return 1;
    }
    let digits: String = c.within.chars().rev().take_while(|ch| ch.is_ascii_digit()).collect();
    let above = digits.chars().rev().collect::<String>().parse::<u32>().unwrap_or(1);
    above + 1
}

/// A Clump's spines' colour: its level's.
fn spine_colour(c: &crate::core::groom_clump::Clump) -> [f32; 4] {
    match clump_level(c) {
        1 => SPINE,
        2 => SPINE_2,
        _ => SPINE_3,
    }
}

/// Black (0) to orange (1), linear.
fn colour(v: f32) -> [f32; 4] {
    let v = v.clamp(0.0, 1.0);
    [v, 0.35 * v, 0.0, 1.0]
}

impl Viewer {
    /// The selected groom operator's mask, as colours on its curves (by
    /// prim path), while Visualise Mask is on. The curves drawn are coloured
    /// by them, in place of their own colour.
    pub(super) fn mask_colours(&mut self, input: &ViewerInput) -> Option<StrandColours> {
        let graph = &*input.graph;
        let id = graph.selected_node?;
        let n = graph.nodes.iter().find(|n| n.id == id)?;
        // An Interactive Groom: its selected layer's mask, on what the
        // layers above it make.
        let layer = match &n.node_type {
            NodeType::GroomStack { stack } => {
                let at = stack.selected?;
                Some((stack, at, stack.get(at)?))
            }
            _ => None,
        };
        let mask = match layer {
            Some((_, _, l)) => shown(&l.node)?,
            None => shown(&n.node_type)?,
        };
        let (src, out) = n.inputs.first().and_then(|i| i.connected_output)?;
        let key = graph
            .cook_key(id, 0)
            .zip(graph.cook_key(src, out))
            .map(|(a, b)| a ^ b.rotate_left(17) ^ 0x6D61_736B)
            .map(|k| match layer {
                Some((stack, at, _)) => {
                    k ^ crate::core::groom_stack::key_before(stack, at).rotate_left(29) ^ at.0 as u64
                }
                None => k,
            });
        if key.is_some() && key == self.mask_lines.key {
            return self.mask_lines.colours.clone();
        }
        let pass = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
            input
                .subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let came = graph.eval_node_out(src, out, &mut Default::default(), &pass);
        let came = match (layer, came) {
            (Some((stack, at, _)), Some(scene)) => {
                let skin = n
                    .inputs
                    .get(1)
                    .and_then(|i| i.connected_output)
                    .and_then(|(s, o)| graph.eval_node_out(s, o, &mut Default::default(), &pass));
                Some(crate::core::groom_stack::input_of(
                    stack,
                    at,
                    &scene,
                    skin.as_ref(),
                    &mut |t, i| crate::node_graph::nodes::evaluate_node_type(t, i, &pass, 0),
                ))
            }
            (_, came) => came,
        };
        let before = match came {
            Some(EvalResult::Named(p)) => p,
            _ => vec![],
        };
        let any_picked = before.iter().any(|p| p.picked);
        let mut prims = std::collections::HashMap::new();
        for p in before.iter().filter(|p| !any_picked || p.picked) {
            let geo = crate::core::paint::geo_of(p);
            if !matches!(geo.topology, Topology::Curves { .. }) {
                continue;
            }
            let v = values(mask, &geo, p, &before).unwrap_or_else(|| vec![1.0; geo.points().len()]);
            prims.insert(p.path.clone(), Arc::new(v.into_iter().map(colour).collect::<Vec<_>>()));
        }
        let colours = StrandColours {
            prims,
            key: key.unwrap_or(0) | 1,
        };
        self.mask_lines.key = key;
        self.mask_lines.colours = Some(colours.clone());
        Some(colours)
    }

    /// What the groom operators of the network displayed work from, each
    /// while its toggle is on (and the Viewer's Show > Guides & Spines):
    /// Generate Curves' guides wired in (Show Guides, yellow), Clump's
    /// spines, wired in or grown (Show Spines, cyan).
    /// Drawn where the operator used them, among the hair, wider and
    /// brighter than it, as XGen draws guides.
    pub(super) fn aux_curves(&mut self, input: &ViewerInput) -> Option<AuxCurves> {
        let graph = &*input.graph;
        // The network displayed: the display node and all that feeds it.
        let mut shown = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut todo: Vec<crate::types::NodeId> = graph.view_flag.into_iter().collect();
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
                continue;
            };
            todo.extend(n.inputs.iter().filter_map(|i| i.connected_output.map(|(src, _)| src)));
            if n.bypassed {
                continue;
            }
            match &n.node_type {
                NodeType::GenerateCurves { settings } if settings.show_guides => shown.push(n),
                NodeType::Clump { settings } if settings.show_spines => shown.push(n),
                NodeType::GroomStack { stack } if stack.layers.iter().any(|l| l.on && aux_layer(&l.node)) => {
                    shown.push(n)
                }
                NodeType::Ice { id, groom: true, .. } if !ice_aux(input.subnets.get(*id)).is_empty() => shown.push(n),
                _ => {}
            }
        }
        if shown.is_empty() {
            return None;
        }
        shown.sort_by_key(|n| n.id.0);
        let mut key = Some(0x6775_6964u64);
        for n in &shown {
            // An Interactive Groom's layers' Show Guides and Show Spines,
            // which its cook key doesn't see (they aren't saved).
            let shows = match &n.node_type {
                NodeType::GroomStack { stack } => stack
                    .layers
                    .iter()
                    .fold(1u64, |b, l| b.rotate_left(1) ^ (l.on && aux_layer(&l.node)) as u64),
                // And its graph, which the cook key may not see as it is
                // edited from its Parameters.
                NodeType::Ice { id, groom: true, .. } => input.subnets.get(*id).map_or(0, |sg| {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    for x in &sg.nodes {
                        serde_json::to_vec(&x.node_type).unwrap_or_default().hash(&mut h);
                    }
                    for c in &sg.connections {
                        (c.from_node.0, c.from_output, c.to_node.0, c.to_input).hash(&mut h);
                    }
                    ice_aux(Some(sg)).iter().for_each(|x| x.0.hash(&mut h));
                    h.finish()
                }),
                _ => 0,
            };
            key = key
                .zip(graph.cook_key(n.id, 0))
                .map(|(a, b)| a.rotate_left(7) ^ b ^ (n.id.0 as u64) ^ shows.rotate_left(41));
        }
        if key.is_none() || key != self.mask_lines.aux_key {
            let pass = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
                input
                    .subnets
                    .get(sid)
                    .map(|sg| sg.evaluate(mesh, t))
                    .unwrap_or_else(|| mesh.clone())
            };
            // Each curve with its colour: guides yellow, spines their
            // clump's own.
            let mut curves: Vec<([f32; 4], Vec<[f32; 3]>)> = vec![];
            for n in &shown {
                let eval = |k: usize| {
                    n.inputs
                        .get(k)
                        .and_then(|i| i.connected_output)
                        .and_then(|(src, out)| graph.eval_node_out(src, out, &mut Default::default(), &pass))
                };
                match &n.node_type {
                    // Interactive Groom: its Generate Curves layers' guides
                    // and Clump layers' spines, made by their sub-layers.
                    NodeType::GroomStack { stack } => {
                        let skin = eval(1);
                        let Some(scene) = eval(0).or_else(|| skin.clone()) else {
                            continue;
                        };
                        let mut run = |t: &NodeType, i: &[EvalResult]| {
                            crate::node_graph::nodes::evaluate_node_type(t, i, &pass, 0)
                        };
                        for (i, l) in stack
                            .layers
                            .iter()
                            .enumerate()
                            .filter(|(_, l)| l.on && aux_layer(&l.node))
                        {
                            // What comes into the layer, and its second
                            // input as its sub-layers make it.
                            let into =
                                crate::core::groom_stack::input_of(stack, (i, None), &scene, skin.as_ref(), &mut run);
                            let made =
                                crate::core::groom_stack::second_input(l, &into, &scene, skin.as_ref(), &mut run);
                            match &*l.node {
                                NodeType::GenerateCurves { .. } => {
                                    if let Some(r) = &made {
                                        curves.extend(curves_of(r).into_iter().map(|c| (GUIDE, c)));
                                    }
                                }
                                NodeType::Clump { settings } => {
                                    curves.extend(
                                        crate::core::groom_clump::shown_spines(&into, made.as_ref(), settings)
                                            .into_iter()
                                            .map(|(_, c)| (spine_colour(settings), c)),
                                    );
                                }
                                _ => {}
                            }
                        }
                    }
                    // The ICE Interactive Groom: its Generate Curves nodes'
                    // guides and Clump nodes' spines, as they reach them,
                    // on the skin wired in.
                    NodeType::Ice { id, groom: true, .. } => {
                        let Some(sg) = input.subnets.get(*id) else { continue };
                        let prims = match eval(0) {
                            Some(EvalResult::Named(p)) => p,
                            _ => continue,
                        };
                        let any_picked = prims.iter().any(|p| p.picked && !p.mesh.indices.is_empty());
                        let Some(p) = prims
                            .iter()
                            .find(|p| !p.mesh.indices.is_empty() && (!any_picked || p.picked))
                        else {
                            continue;
                        };
                        let world = p.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
                        let skin = crate::core::paint::geo_of(p);
                        let to_world = |c: Vec<[f32; 3]>| -> Vec<[f32; 3]> {
                            c.into_iter()
                                .map(|q| world.transform_point3(glam::Vec3::from(q)).to_array())
                                .collect()
                        };
                        use crate::core::groom_ice::{prim, CURVES, SKIN};
                        for node in ice_aux(Some(sg)) {
                            let Some(op) = sg.nodes.iter().find(|x| x.id == node).and_then(|x| match &x.node_type {
                                crate::types::IceGraphNodeType::Groom { op, .. } => Some(op.0.clone()),
                                _ => None,
                            }) else {
                                continue;
                            };
                            let (on, strands) = crate::ice::groom_at(sg, node, &skin);
                            let wired = |name: &str| strands.iter().find(|(k, _)| k == name).map(|x| &x.1);
                            match &*op {
                                NodeType::GenerateCurves { .. } => {
                                    if let Some(g) = wired("Guides") {
                                        let r = EvalResult::Named(vec![prim(CURVES, &g.curves)]);
                                        curves.extend(curves_of(&r).into_iter().map(|c| (GUIDE, to_world(c))));
                                    }
                                }
                                NodeType::Clump { settings } => {
                                    let Some(on) = on else { continue };
                                    let into = EvalResult::Named(vec![prim(SKIN, &skin), prim(CURVES, &on.curves)]);
                                    let spines =
                                        wired("Spines").map(|g| EvalResult::Named(vec![prim(CURVES, &g.curves)]));
                                    curves.extend(
                                        crate::core::groom_clump::shown_spines(&into, spines.as_ref(), settings)
                                            .into_iter()
                                            .map(|(_, c)| (spine_colour(settings), to_world(c))),
                                    );
                                }
                                _ => {}
                            }
                        }
                    }
                    NodeType::GenerateCurves { .. } => {
                        if let Some(EvalResult::Named(ps)) = eval(1) {
                            for p in &ps {
                                let g = crate::core::paint::geo_of(p);
                                let m = p.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
                                let Topology::Curves { counts, .. } = &g.topology else {
                                    continue;
                                };
                                let pts = g.points();
                                let mut first = 0usize;
                                for &c in counts.iter() {
                                    let r = first..(first + c as usize).min(pts.len());
                                    first += c as usize;
                                    curves.push((
                                        [1.0, 0.75, 0.05, 1.0],
                                        pts[r]
                                            .iter()
                                            .map(|q| m.transform_point3(glam::Vec3::from(*q)).to_array())
                                            .collect(),
                                    ));
                                }
                            }
                        }
                    }
                    NodeType::Clump { settings } => {
                        let first = eval(0);
                        let locs = crate::core::collections::resolved_in(&n.locations, first.as_ref());
                        let first = match first {
                            Some(r) if crate::core::locations::is_set(&locs) => {
                                Some(crate::core::locations::target(&r, &locs))
                            }
                            other => other,
                        };
                        if let Some(r) = first {
                            curves.extend(
                                crate::core::groom_clump::shown_spines(&r, eval(1).as_ref(), settings)
                                    .into_iter()
                                    .map(|(_, c)| (spine_colour(settings), c)),
                            );
                        }
                    }
                    _ => {}
                }
            }
            let mut mesh = crate::types::MeshData {
                curve_basis: xms_geo::CurveBasis::Linear,
                ..Default::default()
            };
            let mut colours = vec![];
            for (colour, c) in &curves {
                if c.len() < 2 {
                    continue;
                }
                mesh.curve_counts.push(c.len() as u32);
                mesh.curve_points.extend_from_slice(c);
                colours.extend(std::iter::repeat_n(*colour, c.len()));
            }
            self.mask_lines.aux_key = key;
            self.mask_lines.aux = (!mesh.curve_counts.is_empty()).then(|| AuxCurves {
                mesh: Arc::new(mesh),
                colours: Arc::new(colours),
                key: key.unwrap_or(0) | 1,
            });
        }
        self.mask_lines.aux.clone()
    }
}

/// Guides yellow.
const GUIDE: [f32; 4] = [1.0, 0.75, 0.05, 1.0];

/// An Interactive Groom layer drawn by aux_curves: Generate Curves with
/// Show Guides, Clump with Show Spines.
fn aux_layer(t: &NodeType) -> bool {
    match t {
        NodeType::GenerateCurves { settings } => settings.show_guides,
        NodeType::Clump { settings } => settings.show_spines,
        _ => false,
    }
}

/// An ICE Interactive Groom's groom nodes the Viewer draws guides or spines
/// of: on, and their Show Guides or Show Spines on.
fn ice_aux(sg: Option<&crate::ice::IceGraph>) -> Vec<crate::types::NodeId> {
    sg.map(|sg| {
        sg.nodes
            .iter()
            .filter(|x| match &x.node_type {
                crate::types::IceGraphNodeType::Groom { op, on } => *on && aux_layer(&op.0),
                _ => false,
            })
            .map(|x| x.id)
            .collect()
    })
    .unwrap_or_default()
}

/// Each curve of `r`'s curves prims, its points in the world.
fn curves_of(r: &EvalResult) -> Vec<Vec<[f32; 3]>> {
    let EvalResult::Named(ps) = r else {
        return vec![];
    };
    let mut out = vec![];
    for p in ps {
        let g = crate::core::paint::geo_of(p);
        let m = p.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
        let Topology::Curves { counts, .. } = &g.topology else {
            continue;
        };
        let pts = g.points();
        let mut first = 0usize;
        for &c in counts.iter() {
            let r = first..(first + c as usize).min(pts.len());
            first += c as usize;
            out.push(
                pts[r]
                    .iter()
                    .map(|q| m.transform_point3(glam::Vec3::from(*q)).to_array())
                    .collect(),
            );
        }
    }
    out
}
