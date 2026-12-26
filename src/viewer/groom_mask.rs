//! Visualise Mask: a groom operator's mask drawn on its curves in the
//! Viewer, black (0) to orange (1), while it is selected and the toggle is
//! on. Kept by the operator's cook key, so it is made again only when the
//! operator or what comes into it changes.

use glam::{Mat4, Vec3};

use crate::core::geo::Topology;
use crate::core::groom_mask::{values, Mask};
use crate::types::{EvalResult, NodeType};

use super::{edit, Viewer, ViewerInput};

/// The lines drawn, and the cook key they were made at.
#[derive(Default)]
pub struct State {
    key: Option<u64>,
    lines: Vec<f32>,
}

/// The operator's mask, when it shows it.
fn shown(n: &NodeType) -> Option<&Mask> {
    let m = match n {
        NodeType::Clump { settings } => &settings.mask,
        NodeType::Scraggle { settings } => &settings.mask,
        NodeType::Frizz { settings } => &settings.mask,
        NodeType::GroomMask { settings } => &settings.mask,
        _ => return None,
    };
    m.show.then_some(m)
}

/// Black (0) to orange (1), linear.
fn colour(v: f32) -> [f32; 4] {
    let v = v.clamp(0.0, 1.0);
    [v, 0.35 * v, 0.0, 1.0]
}

impl Viewer {
    pub(super) fn mask_overlay(&mut self, input: &ViewerInput, overlay: &mut edit::Overlay) {
        let graph = &*input.graph;
        let Some(id) = graph.selected_node else {
            return;
        };
        let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
            return;
        };
        let Some(mask) = shown(&n.node_type) else {
            return;
        };
        let Some((src, out)) = n.inputs.first().and_then(|i| i.connected_output) else {
            return;
        };
        // The mask on what comes in, drawn on what the operator makes.
        let key = graph
            .cook_key(id, 0)
            .zip(graph.cook_key(src, out))
            .map(|(a, b)| a ^ b.rotate_left(17) ^ 0x6D61_736B);
        if key.is_none() || key != self.mask_lines.key {
            let pass = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
                input
                    .subnets
                    .get(sid)
                    .map(|sg| sg.evaluate(mesh, t))
                    .unwrap_or_else(|| mesh.clone())
            };
            let before = match graph.eval_node_out(src, out, &mut Default::default(), &pass) {
                Some(EvalResult::Named(p)) => p,
                _ => vec![],
            };
            let after = match graph.eval_node_out(id, 0, &mut Default::default(), &pass) {
                Some(EvalResult::Named(p)) => p,
                _ => vec![],
            };
            let any_picked = before.iter().any(|p| p.picked);
            let mut lines = vec![];
            for p in before.iter().filter(|p| !any_picked || p.picked) {
                let geo = crate::core::paint::geo_of(p);
                let Topology::Curves { counts, .. } = &geo.topology else {
                    continue;
                };
                let v = values(mask, &geo, p, &before).unwrap_or_else(|| vec![1.0; geo.points().len()]);
                // Drawn where the operator put the curves.
                let shown = after
                    .iter()
                    .find(|q| q.path == p.path)
                    .map(crate::core::paint::geo_of)
                    .filter(|g| g.points().len() == geo.points().len())
                    .unwrap_or_else(|| geo.clone());
                let world = p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
                let pts = shown.points();
                let mut first = 0usize;
                for &c in counts.iter() {
                    let r = first..(first + c as usize).min(pts.len());
                    first += c as usize;
                    for k in r.start + 1..r.end {
                        let (a, b) = (
                            world.transform_point3(Vec3::from(pts[k - 1])),
                            world.transform_point3(Vec3::from(pts[k])),
                        );
                        edit::line(&mut lines, a, b, colour(0.5 * (v[k - 1] + v[k])));
                    }
                }
            }
            self.mask_lines = State { key, lines };
        }
        overlay.depth.extend_from_slice(&self.mask_lines.lines);
    }
}
