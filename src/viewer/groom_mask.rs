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
    /// The selected groom operator's mask, as colours on its curves (by
    /// prim path), while Visualise Mask is on. The curves drawn are coloured
    /// by them, in place of their own colour.
    pub(super) fn mask_colours(&mut self, input: &ViewerInput) -> Option<StrandColours> {
        let graph = &*input.graph;
        let id = graph.selected_node?;
        let n = graph.nodes.iter().find(|n| n.id == id)?;
        let mask = shown(&n.node_type)?;
        let (src, out) = n.inputs.first().and_then(|i| i.connected_output)?;
        let key = graph
            .cook_key(id, 0)
            .zip(graph.cook_key(src, out))
            .map(|(a, b)| a ^ b.rotate_left(17) ^ 0x6D61_736B);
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
        let before = match graph.eval_node_out(src, out, &mut Default::default(), &pass) {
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
        self.mask_lines = State {
            key,
            colours: Some(colours.clone()),
        };
        Some(colours)
    }
}
