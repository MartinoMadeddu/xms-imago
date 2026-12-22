//! Painting in the Viewer, with a Paint operator selected (`core::paint`):
//! the left button over a prim paints its points, the brush a ring on the
//! surface. The prims painted are those coming into the operator, so a
//! point painted is the point the operator writes.
//!
//! While a stroke is painted only its values and their colours change; the
//! operator, and everything below it, cooks once when the stroke ends. The
//! operator's channel is shown on the prims it painted, a float through a
//! ramp, an ID in its palette colours, whatever the display flag shows.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};

use crate::core::geo::Geo;
use crate::core::paint::{self, Channel, ChannelKind, Op, Surface};
use crate::types::{EvalResult, NodeId, NodeType};

use super::{edit, Viewer, ViewerInput};

/// What the Viewer colours: the selected Paint operator's channel on each
/// prim it painted (a stroke's values while one is painted).
#[derive(Clone, Default)]
pub struct PaintShow {
    /// Each prim's values: per point, or per sample of Mesh Colors at the
    /// levels given.
    pub prims: HashMap<String, (Arc<Vec<f32>>, Option<Arc<Vec<u8>>>)>,
    pub kind: ChannelKind,
    /// The channel's name: where the values kept are not of the prim's
    /// points (it came in remodelled), what the operator put out is shown.
    pub channel: String,
    /// Changes whenever what is shown does.
    pub key: u64,
}

/// A prim the brush can paint: as it comes into the operator.
pub struct Target {
    pub path: String,
    pub geo: Arc<Geo>,
    pub mesh: Arc<crate::types::MeshData>,
    pub world: Mat4,
    /// Made when first painted or hovered.
    pub surface: Option<Arc<Surface>>,
    /// Painting Mesh Colors: the layout at the resolution it was made for,
    /// and its samples as the brush sees them (made when first needed).
    pub layout: Option<(paint::Resolution, Arc<xms_geo::mesh_colors::Layout>)>,
    pub samples: Option<Arc<Surface>>,
}

/// The prims coming into a Paint operator, kept while its input's cook is.
#[derive(Default)]
pub struct Targets {
    key: Option<u64>,
    pub list: Vec<Target>,
}

/// A stroke being painted.
pub struct Stroke {
    pub node: NodeId,
    pub target: usize,
    pub path: String,
    pub channel: Channel,
    pub values: Arc<Vec<f32>>,
    /// An ID channel's companion weight, painted along: its channel, its
    /// values.
    pub weight: Option<(Channel, Arc<Vec<f32>>)>,
    /// Painting Mesh Colors: the levels of the samples `values` are.
    pub levels: Option<Arc<Vec<u8>>>,
    /// Where the last dab was.
    pub last: Vec3,
    /// Changes with each dab, for the Viewer to draw again.
    pub generation: u64,
}

/// An ID channel's companion weight channel, when it has one among `channels`.
fn companion(channels: &[Channel], c: &Channel) -> Option<Channel> {
    if c.kind != ChannelKind::Id || !c.weight {
        return None;
    }
    let name = c.weight_name();
    channels
        .iter()
        .find(|x| x.name == name && x.kind == ChannelKind::Float)
        .cloned()
}

/// The Paint operator selected, if any: its id, channels and active channel.
fn selected_paint(graph: &crate::node_graph::NodeGraphState) -> Option<(NodeId, Vec<Channel>, usize)> {
    let id = graph.selected_node?;
    let n = graph.nodes.iter().find(|n| n.id == id)?;
    match &n.node_type {
        NodeType::PaintAttribute { channels, active, .. } if !n.bypassed => Some((id, channels.clone(), *active)),
        _ => None,
    }
}

/// What to colour for the selected Paint operator, if one is.
pub fn show(graph: &crate::node_graph::NodeGraphState, stroke: Option<&Stroke>) -> Option<PaintShow> {
    let (id, channels, active) = selected_paint(graph)?;
    let channel = channels.get(active)?;
    let n = graph.nodes.iter().find(|n| n.id == id)?;
    let NodeType::PaintAttribute { data, .. } = &n.node_type else {
        return None;
    };
    // Painted as Mesh Colors and still in that mode: the samples.
    let mesh = matches!(&n.node_type, NodeType::PaintAttribute { resolution, .. } if resolution.mode == paint::Mode::MeshColors);
    let mut prims: HashMap<String, (Arc<Vec<f32>>, Option<Arc<Vec<u8>>>)> = data
        .prims
        .iter()
        .filter_map(|(path, p)| {
            let samples = p.samples.get(&channel.name).filter(|_| mesh);
            Some(match (samples, &p.levels) {
                (Some(v), Some(l)) => (path.clone(), (v.clone(), Some(l.clone()))),
                _ => (path.clone(), (p.values.get(&channel.name)?.clone(), None)),
            })
        })
        .collect();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (id.0, active, data.hash, &channel.name, channel.kind == ChannelKind::Id).hash(&mut h);
    if let Some(s) = stroke.filter(|s| s.node == id && s.channel.name == channel.name) {
        s.generation.hash(&mut h);
        s.target.hash(&mut h);
        prims.insert(s.path.clone(), (s.values.clone(), s.levels.clone()));
    }
    Some(PaintShow {
        prims,
        channel: channel.name.clone(),
        kind: channel.kind,
        key: h.finish(),
    })
}

/// A value's colour, linear: a float from grey through orange to a pale
/// yellow; an ID in its palette colour.
pub fn colour(v: f32, kind: ChannelKind) -> [f32; 4] {
    let lin = |c: egui::Color32| {
        let f = |x: u8| {
            let s = x as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        [f(c.r()), f(c.g()), f(c.b()), 1.0]
    };
    match kind {
        ChannelKind::Id => lin(crate::properties::paint::id_colour(v.round() as i32)),
        ChannelKind::Float => {
            let t = v.clamp(0.0, 1.0);
            let stops: [(f32, [f32; 3]); 4] = [
                (0.0, [0.16, 0.16, 0.16]),
                (0.35, [0.45, 0.10, 0.12]),
                (0.7, [0.95, 0.40, 0.06]),
                (1.0, [1.0, 0.88, 0.45]),
            ];
            for w in stops.windows(2) {
                let ((a, ca), (b, cb)) = (w[0], w[1]);
                if t <= b {
                    let k = (t - a) / (b - a);
                    return [
                        ca[0] + (cb[0] - ca[0]) * k,
                        ca[1] + (cb[1] - ca[1]) * k,
                        ca[2] + (cb[2] - ca[2]) * k,
                        1.0,
                    ];
                }
            }
            [1.0, 0.88, 0.45, 1.0]
        }
    }
}

impl Viewer {
    /// The prims coming into the selected Paint operator `id`.
    fn paint_targets(&mut self, input: &ViewerInput, id: NodeId) {
        let graph = &*input.graph;
        let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
            return;
        };
        let Some((src, out)) = n.inputs.first().and_then(|i| i.connected_output) else {
            self.paint.targets = Targets::default();
            return;
        };
        let key = graph.cook_key(src, out).map(|k| k ^ (id.0 as u64).rotate_left(40));
        if key.is_some() && key == self.paint.targets.key {
            return;
        }
        let pass = |sid: crate::types::IceGraphId, mesh: &Geo, t: &[crate::ice::Reference]| {
            input
                .subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let prims = match graph.eval_node_out(src, out, &mut Default::default(), &pass) {
            Some(EvalResult::Named(p)) => p,
            _ => vec![],
        };
        let list = prims
            .into_iter()
            .filter(|p| !p.mesh.indices.is_empty())
            .map(|p| {
                let geo = Arc::new(paint::geo_of(&p));
                Target {
                    world: p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY),
                    path: p.path.clone(),
                    geo,
                    mesh: p.mesh.clone(),
                    surface: None,
                    layout: None,
                    samples: None,
                }
            })
            .collect();
        self.paint.targets = Targets { key, list };
    }

    /// The brush: true while a Paint operator is selected (the left button
    /// is the brush's then, not selection's).
    pub(super) fn paint(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        view: &crate::core::poly::PickView,
        input: &mut ViewerInput,
        free: bool,
        overlay: &mut edit::Overlay,
    ) -> bool {
        let Some((id, channels, active)) = selected_paint(input.graph) else {
            self.paint.stroke = None;
            self.paint.node = None;
            return false;
        };
        // A Paint operator newly selected: the brush is on.
        if self.paint.node != Some(id) {
            self.paint.node = Some(id);
            paint::set_brush_on(true);
        }
        if !paint::brush_on() {
            if let Some(s) = self.paint.stroke.take() {
                self.finish(input, s);
            }
            self.paint.sizing = None;
            return false;
        }
        let Some(channel) = channels.get(active).cloned() else {
            return true;
        };
        self.paint_targets(input, id);
        self.paint.res = input
            .graph
            .nodes
            .iter()
            .find(|n| n.id == id)
            .and_then(|n| match &n.node_type {
                NodeType::PaintAttribute { resolution, .. } => Some(*resolution),
                _ => None,
            })
            .unwrap_or_default();
        let (pos, pressed, down, smaller, larger, b_held) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_down(egui::PointerButton::Primary),
                i.key_pressed(egui::Key::OpenBracket),
                i.key_pressed(egui::Key::CloseBracket),
                i.key_down(egui::Key::B),
            )
        });
        let mut b = paint::brush();
        if free && (smaller || larger) {
            b.radius *= if larger { 1.25 } else { 0.8 };
            paint::set_brush(b);
        }
        // B held and the left button dragged: the radius, by the drag across.
        if let Some((x0, r0, at, i)) = self.paint.sizing {
            if down {
                if let Some(p) = pos {
                    b.radius = (r0 * ((p.x - x0) * 0.01).exp()).max(0.001);
                    paint::set_brush(b);
                }
                self.brush_ring(at, i, &b, overlay);
                return true;
            }
            self.paint.sizing = None;
            return true;
        }

        // Under the pointer: the nearest prim hit.
        let hit = pos.filter(|p| rect.contains(*p)).and_then(|p| {
            let px = Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
            let (o, d) = view.ray(px);
            let d = d.normalize_or_zero();
            let mut best: Option<(f32, usize)> = None;
            for (i, t) in self.paint.targets.list.iter().enumerate() {
                if let Some(dist) = super::pick::ray_mesh(o, d, &t.mesh, &t.world) {
                    if dist > 0.0 && best.is_none_or(|(b, _)| dist < b) {
                        best = Some((dist, i));
                    }
                }
            }
            best.map(|(t, i)| (o + d * t, i))
        });

        // Shift smooths while it is held (floats only).
        let shift = ctx.input(|i| i.modifiers.shift);
        let mut b = b;
        if shift && channel.kind == ChannelKind::Float {
            b.op = Op::Smooth;
        }

        // Flood: a click fills the prim under the brush.
        if b.op == Op::Flood {
            if pressed && free {
                if let Some((_, i)) = hit {
                    let s = self.surface(i);
                    let mut values = self.values_of(input, id, i, &channel);
                    paint::flood(Arc::make_mut(&mut values).as_mut_slice(), &s, &b, &channel);
                    self.commit(input, id, i, &channel, values, "flood");
                    if let (Some(w), Some(wb)) = (companion(&channels, &channel), paint::weight_brush(&b)) {
                        let mut wv = self.values_of(input, id, i, &w);
                        paint::flood(Arc::make_mut(&mut wv).as_mut_slice(), &s, &wb, &w);
                        self.commit(input, id, i, &w, wv, "flood");
                    }
                }
            }
            self.paint.stroke = None;
        } else
        // B and the left button: sizing, not painting.
        if pressed && free && b_held {
            if let (Some(p), Some((at, i))) = (pos, hit) {
                self.paint.sizing = Some((p.x, b.radius, at, i));
            }
            return true;
        }

        // A stroke: begun over a prim, dabs along the way, kept when let go.
        if pressed && free {
            if let Some((at, i)) = hit {
                // Random: a new pick for this stroke.
                let mut next = paint::brush();
                next.seed = next.seed.wrapping_add(1);
                paint::set_brush(next);
                b.seed = next.seed;
                let values = self.values_of(input, id, i, &channel);
                let weight = companion(&channels, &channel).map(|w| {
                    let v = self.values_of(input, id, i, &w);
                    (w, v)
                });
                let levels = self.layout(i).map(|l| Arc::new(l.levels().to_vec()));
                self.paint.stroke = Some(Stroke {
                    levels,
                    weight,
                    node: id,
                    target: i,
                    path: self.paint.targets.list[i].path.clone(),
                    channel: channel.clone(),
                    values,
                    last: at,
                    generation: 0,
                });
                self.dab(at, &b);
            }
        } else if down {
            if let (Some(s), Some((at, i))) = (self.paint.stroke.as_ref(), hit) {
                if s.target == i {
                    // Dabs a quarter of the radius apart, from the last one.
                    let from = s.last;
                    let step = (b.radius * 0.25).max(1e-4);
                    let n = ((at - from).length() / step).floor() as usize;
                    for k in 1..=n.min(64) {
                        self.dab(from + (at - from) * (k as f32 / n as f32), &b);
                    }
                }
            }
        } else if let Some(s) = self.paint.stroke.take() {
            self.finish(input, s);
        }

        if let Some((at, i)) = hit {
            self.brush_ring(at, i, &b, overlay);
        }
        true
    }

    /// The brush: a ring on the surface at `at` on target `i`, about the
    /// normal there.
    fn brush_ring(&mut self, at: Vec3, i: usize, b: &paint::Brush, overlay: &mut edit::Overlay) {
        let s = self.surface(i);
        let mut near = vec![];
        s.tree.near(at.to_array(), 1, 0.0, &mut near);
        let n = near.first().map(|(j, _)| s.normals[*j as usize]).unwrap_or(Vec3::Y);
        let (u, v) = n.any_orthonormal_pair();
        let c = [1.0, 1.0, 1.0, 1.0];
        let ring = |r: f32, out: &mut Vec<f32>| {
            for k in 0..48 {
                let a0 = k as f32 / 48.0 * std::f32::consts::TAU;
                let a1 = (k + 1) as f32 / 48.0 * std::f32::consts::TAU;
                let p0 = at + (u * a0.cos() + v * a0.sin()) * r + n * r * 0.02;
                let p1 = at + (u * a1.cos() + v * a1.sin()) * r + n * r * 0.02;
                edit::line(out, p0, p1, c);
            }
        };
        ring(b.radius, &mut overlay.top);
        ring(b.radius * 0.5, &mut overlay.top);
        edit::line(&mut overlay.top, at, at + n * b.radius * 0.5, c);
    }

    /// Painting Mesh Colors on target `i` (a polygon mesh, the operator in
    /// that mode): its layout, made again when the resolution changes.
    fn layout(&mut self, i: usize) -> Option<Arc<xms_geo::mesh_colors::Layout>> {
        let res = self.paint.res;
        if res.mode != paint::Mode::MeshColors {
            return None;
        }
        let t = &mut self.paint.targets.list[i];
        if t.layout.as_ref().is_none_or(|(r, _)| *r != res) {
            t.samples = None;
            t.layout = paint::layout_of(&t.geo, t.world, &res).map(|l| (res, l));
        }
        t.layout.as_ref().map(|(_, l)| l.clone())
    }

    /// The brush's view of target `i`, made once: its points, or its samples
    /// when painting Mesh Colors.
    fn surface(&mut self, i: usize) -> Arc<Surface> {
        if let Some(layout) = self.layout(i) {
            let t = &mut self.paint.targets.list[i];
            return t
                .samples
                .get_or_insert_with(|| Arc::new(Surface::samples(&t.geo, t.world, &layout)))
                .clone();
        }
        let t = &mut self.paint.targets.list[i];
        t.surface
            .get_or_insert_with(|| Arc::new(Surface::new(&t.geo, t.world)))
            .clone()
    }

    /// The values of `channel` on target `i`: the operator's, else the
    /// channel's default at each point; a value per sample when painting
    /// Mesh Colors.
    fn values_of(&mut self, input: &ViewerInput, id: NodeId, i: usize, channel: &Channel) -> Arc<Vec<f32>> {
        if let Some(layout) = self.layout(i) {
            let t = &self.paint.targets.list[i];
            let painted = input
                .graph
                .nodes
                .iter()
                .find(|x| x.id == id)
                .and_then(|x| match &x.node_type {
                    NodeType::PaintAttribute { data, .. } => data.prims.get(&t.path),
                    _ => None,
                });
            return paint::samples_for(painted, &t.geo, layout, channel, None).values;
        }
        let t = &self.paint.targets.list[i];
        let n = t.geo.point_count();
        let kept = input
            .graph
            .nodes
            .iter()
            .find(|x| x.id == id)
            .and_then(|x| match &x.node_type {
                NodeType::PaintAttribute { data, .. } => data
                    .prims
                    .get(&t.path)
                    .filter(|p| p.topology == paint::topology_hash(&t.geo) && p.rest.len() == n)
                    .and_then(|p| p.values.get(&channel.name).cloned()),
                _ => None,
            });
        kept.filter(|v| v.len() == n)
            .unwrap_or_else(|| Arc::new(vec![channel.default; n]))
    }

    /// One dab of the stroke at `at`.
    fn dab(&mut self, at: Vec3, b: &paint::Brush) {
        let Some(target) = self.paint.stroke.as_ref().map(|s| s.target) else {
            return;
        };
        let surface = self.surface(target);
        let Some(s) = self.paint.stroke.as_mut() else { return };
        if paint::dab(Arc::make_mut(&mut s.values).as_mut_slice(), &surface, at, b, &s.channel) > 0 {
            s.generation = s.generation.wrapping_add(1);
        }
        if let (Some((w, v)), Some(wb)) = (s.weight.as_mut(), paint::weight_brush(b)) {
            paint::dab(Arc::make_mut(v).as_mut_slice(), &surface, at, &wb, w);
        }
        s.last = at;
    }

    /// A stroke let go: its values kept, its companion weight's too.
    fn finish(&mut self, input: &mut ViewerInput, s: Stroke) {
        self.commit(input, s.node, s.target, &s.channel, s.values, "paint");
        if let Some((w, v)) = s.weight {
            self.commit(input, s.node, s.target, &w, v, "paint");
        }
    }

    /// Values painted on target `i` kept by the operator: a step of the
    /// history, and a cook.
    fn commit(
        &mut self,
        input: &mut ViewerInput,
        id: NodeId,
        i: usize,
        channel: &Channel,
        values: Arc<Vec<f32>>,
        verb: &str,
    ) {
        let Some(t) = self.paint.targets.list.get(i) else {
            return;
        };
        let (path, geo) = (t.path.clone(), t.geo.clone());
        let layout = self.layout(i).filter(|l| l.len() == values.len());
        if let Some(n) = input.graph.nodes.iter_mut().find(|n| n.id == id) {
            if let NodeType::PaintAttribute { data, .. } = &mut n.node_type {
                match &layout {
                    Some(l) => data.set_samples(&path, &geo, channel, l, values),
                    None => *data.values_mut(&path, &geo, channel) = (*values).clone(),
                }
                data.rehash();
                crate::history::note_edit(format!("{}: {} {} on {path}", n.name, verb, channel.name));
            }
        }
    }
}

/// The Viewer's painting state.
#[derive(Default)]
pub struct State {
    pub targets: Targets,
    pub stroke: Option<Stroke>,
    /// The Paint operator selected last.
    pub node: Option<NodeId>,
    /// Sizing the brush (B and a drag): where the drag began, the radius
    /// then, and the place on target `i` the ring stays at.
    pub sizing: Option<(f32, f32, Vec3, usize)>,
    /// The selected Paint operator's resolution, this frame.
    pub res: paint::Resolution,
}

/// The brush's tools as a column of square buttons at the Viewer's left,
/// under `top`, while a Paint operator is selected: the same as its
/// Parameters, and Mirror X.
pub fn toolbar(ctx: &egui::Context, rect: egui::Rect, slot: u64, top: f32, graph: &crate::node_graph::NodeGraphState) {
    let Some((_, channels, active)) = selected_paint(graph) else {
        return;
    };
    let kind = channels.get(active).map(|c| c.kind);
    let mut b = paint::brush();
    let before = b;
    egui::Area::new(egui::Id::new(("viewer_paint_tools", slot)))
        .order(egui::Order::Background)
        .fixed_pos(egui::pos2(rect.min.x + 10.0, top + 6.0))
        .constrain_to(rect)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(crate::theme::c(90, 90, 90).gamma_multiply(0.92))
                .stroke(egui::Stroke::new(1.0_f32, crate::theme::c(70, 70, 70)))
                .corner_radius(4.0)
                .inner_margin(3.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
                    ui.vertical(|ui| {
                        let size = egui::vec2(22.0, 22.0);
                        crate::properties::paint::tool_buttons(ui, &mut b, kind, size);
                        ui.separator();
                        let m = crate::properties::paint::square(
                            ui,
                            crate::icons::FLIP_HORIZONTAL,
                            None,
                            b.mirror,
                            true,
                            size,
                        )
                        .on_hover_text("Mirror X: also on the other side of the prim's own X = 0");
                        if m.clicked() {
                            b.mirror = !b.mirror;
                        }
                    });
                });
        });
    if b != before {
        paint::set_brush(b);
    }
}
