//! Draw Curves' tool in the Viewer (`core::draw_curves`): while a Draw
//! Curves node is selected and the brush is on (B, as Paint's; Q, W, E or R
//! off), a drag over a skin coming into it draws a curve, root to tip, where
//! the drag began and ended. The stroke is drawn on screen as it goes; when
//! the button is let go its points are found on the skin and kept as a
//! stroke of the node (a step of the history).

use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};

use crate::core::draw_curves::Stroke;
use crate::core::geo::{Geo, Topology};
use crate::types::{EvalResult, NodeId, NodeType};

use super::{Viewer, ViewerInput};

/// A skin coming into the node.
struct Skin {
    path: String,
    geo: Arc<Geo>,
    mesh: Arc<crate::types::MeshData>,
    world: Mat4,
}

/// A stroke being drawn: on which skin, its points there (in the world),
/// where the pointer last added one.
struct Drawing {
    skin: usize,
    points: Vec<Vec3>,
    last: Vec2,
}

#[derive(Default)]
pub struct State {
    node: Option<NodeId>,
    key: Option<u64>,
    skins: Vec<Skin>,
    drawing: Option<Drawing>,
}

/// Pixels the pointer moves before a stroke takes another point.
const STEP: f32 = 4.0;

impl Viewer {
    fn draw_skins(&mut self, input: &ViewerInput, id: NodeId) {
        let graph = &*input.graph;
        let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
            return;
        };
        let Some((src, out)) = n.inputs.first().and_then(|i| i.connected_output) else {
            self.draw_curves.skins.clear();
            self.draw_curves.key = None;
            return;
        };
        // What comes in, and which skins its Prims Location picks.
        let picks = serde_json::to_string(&n.locations).unwrap_or_default();
        let key = graph.cook_key(src, out).map(|k| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (k, &picks).hash(&mut h);
            h.finish()
        });
        if key.is_some() && key == self.draw_curves.key {
            return;
        }
        let pass = |sid: crate::types::IceGraphId, mesh: &Geo, t: &[crate::ice::Reference]| {
            input
                .subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let came = graph.eval_node_out(src, out, &mut Default::default(), &pass);
        let locs = crate::core::collections::resolved_in(&n.locations, came.as_ref());
        let came = match came {
            Some(r) if crate::core::locations::is_set(&locs) => Some(crate::core::locations::target(&r, &locs)),
            other => other,
        };
        let prims = match came {
            Some(EvalResult::Named(p)) => p,
            _ => vec![],
        };
        let any_picked = prims.iter().any(|p| p.picked);
        self.draw_curves.skins = prims
            .into_iter()
            .filter(|p| !any_picked || p.picked)
            .filter(|p| !p.mesh.indices.is_empty())
            .filter_map(|p| {
                let geo = crate::core::paint::geo_of(&p);
                matches!(geo.topology, Topology::Mesh { .. }).then(|| Skin {
                    world: p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY),
                    path: p.path.clone(),
                    geo: Arc::new(geo),
                    mesh: p.mesh.clone(),
                })
            })
            .collect();
        self.draw_curves.key = key;
    }

    /// The tool: true while a Draw Curves node is selected and the brush is
    /// on (the left button is the tool's then).
    pub(super) fn draw_curves(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        view: &crate::core::poly::PickView,
        input: &mut ViewerInput,
        free: bool,
    ) -> bool {
        let graph = &*input.graph;
        let selected = graph.selected_node.and_then(|id| {
            let n = graph.nodes.iter().find(|n| n.id == id)?;
            matches!(n.node_type, NodeType::DrawCurves { .. }).then_some(id)
        });
        let Some(id) = selected.filter(|_| !graph.nodes.iter().any(|n| Some(n.id) == selected && n.bypassed)) else {
            self.draw_curves.node = None;
            self.draw_curves.drawing = None;
            return false;
        };
        if self.draw_curves.node != Some(id) {
            self.draw_curves.node = Some(id);
            crate::core::paint::set_brush_on(true);
        }
        if !crate::core::paint::brush_on() {
            self.draw_curves.drawing = None;
            return false;
        }
        self.draw_skins(input, id);
        let (pos, pressed, down) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_down(egui::PointerButton::Primary),
            )
        });
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("draw-curves"),
        ));
        let ink = egui::Color32::from_rgb(0xFF, 0xA0, 0x30);
        if let Some(p) = pos.filter(|p| rect.contains(*p)) {
            painter.circle_stroke(p, 4.0, egui::Stroke::new(1.0, egui::Color32::WHITE));
        }
        let Some(p) = pos else {
            return true;
        };
        let at = Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        let hit = |skins: &[Skin], only: Option<usize>| -> Option<(usize, Vec3)> {
            let (o, d) = view.ray(at);
            let d = d.normalize_or_zero();
            skins
                .iter()
                .enumerate()
                .filter(|(i, _)| only.is_none_or(|o| o == *i))
                .filter_map(|(i, s)| {
                    super::pick::ray_mesh(o, d, &s.mesh, &s.world)
                        .filter(|t| *t > 0.0)
                        .map(|t| (t, i))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(t, i)| (i, o + d * t))
        };
        if pressed && free && rect.contains(p) && self.draw_curves.drawing.is_none() {
            if let Some((skin, w)) = hit(&self.draw_curves.skins, None) {
                self.draw_curves.drawing = Some(Drawing {
                    skin,
                    points: vec![w],
                    last: at,
                });
            }
        }
        let Some(mut d) = self.draw_curves.drawing.take() else {
            return true;
        };
        if down {
            if at.distance(d.last) >= STEP {
                if let Some((_, w)) = hit(&self.draw_curves.skins, Some(d.skin)) {
                    d.points.push(w);
                    d.last = at;
                }
            }
            // The stroke so far, on screen.
            let screen: Vec<egui::Pos2> = d
                .points
                .iter()
                .filter_map(|w| view.project(*w).map(|q| egui::pos2(q.x + rect.min.x, q.y + rect.min.y)))
                .collect();
            for w in screen.windows(2) {
                painter.line_segment([w[0], w[1]], egui::Stroke::new(2.0, ink));
            }
            self.draw_curves.drawing = Some(d);
            return true;
        }
        // Let go: the stroke's places on its skin, kept.
        if d.points.len() >= 2 {
            let s = &self.draw_curves.skins[d.skin];
            let to = s.world.inverse();
            let local: Vec<[f32; 3]> = d.points.iter().map(|w| to.transform_point3(*w).to_array()).collect();
            let places: Vec<(u32, [f32; 2])> = xms_ice::closest_places(&s.geo, &local).into_iter().flatten().collect();
            if places.len() >= 2 {
                let skin = s.path.clone();
                if let Some(n) = input.graph.nodes.iter_mut().find(|n| n.id == id) {
                    if let NodeType::DrawCurves { settings } = &mut n.node_type {
                        settings.strokes.push(Stroke { skin, places });
                        crate::history::note_edit(format!("{}: Draw", n.name));
                    }
                }
            }
        }
        true
    }
}
