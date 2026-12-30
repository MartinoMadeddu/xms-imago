//! Groom Brushes' brush in the Viewer (`core::groom_session`): while a
//! Groom Brushes node is selected, the left button drags its tool over the
//! curves coming in, as they are styled. Each frame of a stroke writes the
//! node again (the Viewer shows it at once); the history keeps the stroke as
//! one step. The brush is a circle on the screen, and reaches the curves
//! behind as well as those in front.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};

use crate::core::geo::{Geo, Topology};
use crate::core::groom_session::{self as gs, Curves, Session, Tool};
use crate::types::{EvalResult, NodeId, NodeType};

use super::{Viewer, ViewerInput};

type V3 = [f32; 3];

/// A curves prim coming into the node (or one it made for planted curves).
#[derive(Clone)]
pub struct Target {
    pub path: String,
    pub geo: Arc<Geo>,
    pub world: Mat4,
    pub mesh: Arc<crate::types::MeshData>,
}

/// A stroke being dragged: the session as it was when it began, and per
/// target the curves as they were shown then (`start`, their curves) and as
/// the stroke has them now (`pts`).
pub struct Stroke {
    node: NodeId,
    before: Session,
    targets: Vec<Target>,
    shown: Vec<Shown>,
    touched: HashSet<(usize, usize)>,
    deleted: BTreeSet<String>,
    last: Vec2,
    /// Snake and Snake Comb: the curves grabbed, and where the pointer was
    /// when they were.
    grabs: Vec<Grab>,
    press: Vec2,
}

/// A curves prim's points as the stroke began and as it has them now, and
/// its curves.
type Shown = (Vec<V3>, Vec<V3>, Curves);

/// A curve grabbed by Snake or Snake Comb: its prim, its number and the
/// point grabbed; where that point was in the world when grabbed; how much
/// of the drag it takes (less towards the brush's edge); where it is
/// reaching for now (it follows the pointer a little behind).
#[derive(Clone, Copy)]
struct Grab {
    target: usize,
    curve: usize,
    point: usize,
    start: Vec3,
    weight: f32,
    tip: Vec3,
}

/// Snake: how far from the pointer, in pixels, a point can be grabbed.
const SNAKE_REACH: f32 = 40.0;
/// Snake: the ring at the pointer, in pixels.
const SNAKE_RING: f32 = 6.0;
/// The most curves lit at once (Snake Comb on a dense groom).
const LIT: usize = 2000;
/// Draw: pixels the pointer moves before a stroke takes another point.
const DRAW_STEP: f32 = 4.0;
const HIGHLIGHT: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xA0, 0x30);

/// The Viewer's grooming state.
#[derive(Default)]
pub struct State {
    /// The Groom Brushes selected last.
    node: Option<NodeId>,
    /// Sizing the brush (B and a drag): where the drag began, the radius
    /// then, and the ring's centre.
    sizing: Option<(f32, f32, egui::Pos2)>,
    key: Option<u64>,
    targets: Vec<Target>,
    skins: Vec<Target>,
    /// Snake, before a press: the curves as shown, by the node's cook key,
    /// to show which point a press would grab.
    hover: Option<(Option<u64>, Vec<Target>, Vec<Shown>)>,
    stroke: Option<Stroke>,
    /// Draw, while dragging: the skin drawn on, the stroke's points there
    /// (in the world), where the pointer last added one.
    drawing: Option<(usize, Vec<Vec3>, Vec2)>,
}

/// An Interactive Groom's layer brushed: its graph and its node there.
type IceLayer = (crate::types::IceGraphId, NodeId);

/// Sessions brushed on Interactive Groom layers, to be written into their
/// graphs (the Viewer reads the graphs only): taken by the program after the
/// Viewer, the same frame (`take_ice_sessions`).
static ICE_SESSIONS: std::sync::Mutex<Vec<(crate::types::IceGraphId, NodeId, Session)>> =
    std::sync::Mutex::new(Vec::new());

pub fn take_ice_sessions() -> Vec<(crate::types::IceGraphId, NodeId, Session)> {
    ICE_SESSIONS
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

/// The Interactive Groom layer brushed, if the operator `n` is an
/// Interactive Groom whose selected layer is a Groom Brushes: its graph, its
/// node, its session.
pub(super) fn ice_layer(input: &ViewerInput, n: &crate::node_graph::GraphNode) -> Option<(IceLayer, Session)> {
    let NodeType::Ice {
        id: sid, groom: true, ..
    } = n.node_type
    else {
        return None;
    };
    let sg = input.subnets.get(sid)?;
    let sel = sg.selected_node?;
    let node = sg.nodes.iter().find(|x| x.id == sel)?;
    match &node.node_type {
        crate::types::IceGraphNodeType::Groom { op, on: true } => match &*op.0 {
            NodeType::GroomBrushes { session } => Some(((sid, sel), session.clone())),
            _ => None,
        },
        _ => None,
    }
}

/// The operator brushed and its session: a Groom Brushes (or an Interactive
/// Groom (Layers)' Groom Brushes layer), or an Interactive Groom whose
/// selected layer is a Groom Brushes.
fn selected(input: &ViewerInput) -> Option<(NodeId, Session)> {
    let id = input.graph.selected_node?;
    let n = input.graph.nodes.iter().find(|n| n.id == id)?;
    if n.bypassed {
        return None;
    }
    crate::core::groom_stack::brushes(&n.node_type)
        .map(|s| (id, s.clone()))
        .or_else(|| ice_layer(input, n).map(|(_, s)| (id, s)))
}

/// `f` on the session the operator `id` brushes (given its name), kept: in
/// the operator, or for an Interactive Groom's layer, queued for its graph.
fn edit_session(input: &mut ViewerInput, id: NodeId, f: impl FnOnce(&mut Session, &str)) {
    let Some(n) = input.graph.nodes.iter().find(|n| n.id == id) else {
        return;
    };
    if let Some(((sid, node), mut session)) = ice_layer(input, n) {
        let name = n.name.clone();
        f(&mut session, &name);
        if let Ok(mut q) = ICE_SESSIONS.lock() {
            q.retain(|(s, n, _)| !(*s == sid && *n == node));
            q.push((sid, node, session));
        }
        return;
    }
    if let Some(n) = input.graph.nodes.iter_mut().find(|n| n.id == id) {
        let name = n.name.clone();
        if let Some(session) = crate::core::groom_stack::brushes_mut(&mut n.node_type) {
            f(session, &name);
        }
    }
}

/// Each segment's direction kept, its length set to `lens`'s, root first.
fn keep_lengths(p: &mut [Vec3], lens: &[f32]) {
    for k in 1..p.len() {
        let d = (p[k] - p[k - 1]).normalize_or(Vec3::Y);
        p[k] = p[k - 1] + d * lens[k - 1];
    }
}

/// How much of the brush a point `d` pixels from its centre gets.
fn falloff(d: f32, r: f32) -> f32 {
    let t = (d / r.max(1e-3)).min(1.0);
    let s = 1.0 - t * t;
    s * s
}

impl Viewer {
    /// The curves prims coming into the node `id` (those its Prims Location
    /// picks, when it picks some).
    fn groom_targets(&mut self, input: &ViewerInput, id: NodeId) {
        let graph = &*input.graph;
        let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
            return;
        };
        // An Interactive Groom's layer: the curves reaching its node, on the
        // skin coming in, named as its graph's groom steps name them.
        if let NodeType::Ice {
            id: sid, groom: true, ..
        } = n.node_type
        {
            self.ice_targets(input, n, sid);
            return;
        }
        // Its curves, and the skins Plant plants on: the meshes coming in on
        // either input (the second, Skin, for skins alone).
        let wired: Vec<(NodeId, usize)> = n.inputs.iter().take(2).filter_map(|i| i.connected_output).collect();
        let mut key = Some((id.0 as u64).rotate_left(40));
        let layer = match &n.node_type {
            NodeType::GroomStack { stack } => stack.selected.map(|at| (stack.clone(), at)),
            _ => None,
        };
        if let Some((stack, at)) = &layer {
            key = key.map(|k| k ^ crate::core::groom_stack::key_before(stack, *at));
        }
        for (k, &(src, out)) in wired.iter().enumerate() {
            key = key
                .zip(graph.cook_key(src, out))
                .map(|(a, b)| a ^ b.rotate_left(k as u32 * 7));
        }
        if wired.is_empty() {
            self.groom.targets.clear();
            self.groom.skins.clear();
            self.groom.key = None;
            return;
        }
        if key.is_some() && key == self.groom.key {
            return;
        }
        let pass = |sid: crate::types::IceGraphId, mesh: &Geo, t: &[crate::ice::Reference]| {
            input
                .subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let (mut targets, mut skins) = (vec![], vec![]);
        let each: Vec<(usize, (NodeId, usize))> = n
            .inputs
            .iter()
            .take(2)
            .enumerate()
            .filter_map(|(k, i)| i.connected_output.map(|c| (k, c)))
            .collect();
        let mut ins: Vec<(usize, Option<EvalResult>)> = each
            .iter()
            .map(|&(k, (src, out))| (k, graph.eval_node_out(src, out, &mut Default::default(), &pass)))
            .collect();
        // An Interactive Groom's layer: what the layers above it make.
        if let Some((stack, at)) = &layer {
            let scene = ins.iter().find(|(k, _)| *k == 0).and_then(|(_, r)| r.clone());
            let skin = ins.iter().find(|(k, _)| *k == 1).and_then(|(_, r)| r.clone());
            if let Some(scene) = scene.or_else(|| skin.clone()) {
                let into = crate::core::groom_stack::input_of(stack, *at, &scene, skin.as_ref(), &mut |t, i| {
                    crate::node_graph::nodes::evaluate_node_type(t, i, &pass, 0)
                });
                ins.retain(|(k, _)| *k != 0);
                ins.insert(0, (0, Some(into)));
            }
        }
        for (k, r) in ins {
            let prims = match r {
                Some(EvalResult::Named(p)) => p,
                _ => vec![],
            };
            let any_picked = prims.iter().any(|p| p.picked);
            for p in prims {
                let geo = crate::core::paint::geo_of(&p);
                let t = Target {
                    world: p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY),
                    path: p.path.clone(),
                    geo: Arc::new(geo),
                    mesh: p.mesh.clone(),
                };
                match t.geo.topology {
                    Topology::Curves { .. } if k == 0 && (!any_picked || p.picked) => targets.push(t),
                    Topology::Mesh { .. } if !t.mesh.indices.is_empty() => skins.push(t),
                    _ => {}
                }
            }
        }
        self.groom.targets = targets;
        self.groom.skins = skins;
        self.groom.key = key;
    }

    /// `groom_targets` for an Interactive Groom (`n`, its graph `sid`): its
    /// selected layer's curves as they reach it, and the skin it runs on.
    fn ice_targets(&mut self, input: &ViewerInput, n: &crate::node_graph::GraphNode, sid: crate::types::IceGraphId) {
        let graph = &*input.graph;
        let (Some(sg), Some((src, out))) = (
            input.subnets.get(sid),
            n.inputs.first().and_then(|i| i.connected_output),
        ) else {
            self.groom.targets.clear();
            self.groom.skins.clear();
            self.groom.key = None;
            return;
        };
        let Some(sel) = sg.selected_node else {
            return;
        };
        // Its key: what comes in, and the graph but the brushed node itself
        // (its strokes don't change what reaches it).
        let key = graph.cook_key(src, out).map(|k| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (k, sel.0).hash(&mut h);
            for x in sg.nodes.iter().filter(|x| x.id != sel) {
                serde_json::to_vec(&x.node_type).unwrap_or_default().hash(&mut h);
            }
            for c in &sg.connections {
                (c.from_node.0, c.from_output, c.to_node.0, c.to_input).hash(&mut h);
            }
            h.finish()
        });
        if key.is_some() && key == self.groom.key {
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
        let any_picked = prims.iter().any(|p| p.picked && !p.mesh.indices.is_empty());
        let (mut targets, mut skins) = (vec![], vec![]);
        if let Some(p) = prims
            .iter()
            .find(|p| !p.mesh.indices.is_empty() && (!any_picked || p.picked))
        {
            let world = p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
            let skin = crate::core::paint::geo_of(p);
            if let Some(g) = crate::ice::groom_input(sg, sel, &skin) {
                targets.push(Target {
                    world,
                    path: crate::core::groom_ice::CURVES.into(),
                    mesh: Arc::new(crate::core::geo_mesh::GeoMesh::to_mesh_lean(&g.curves)),
                    geo: Arc::new(g.curves),
                });
            }
            skins.push(Target {
                world,
                path: crate::core::groom_ice::SKIN.into(),
                geo: Arc::new(skin),
                mesh: p.mesh.clone(),
            });
        }
        self.groom.targets = targets;
        self.groom.skins = skins;
        self.groom.key = key;
    }

    /// The brush: true while a Groom Brushes node is selected (the left
    /// button is the brush's then, not selection's).
    pub(super) fn groom(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        view: &crate::core::poly::PickView,
        input: &mut ViewerInput,
        free: bool,
    ) -> bool {
        let Some((id, session)) = selected(input) else {
            self.groom.stroke = None;
            self.groom.node = None;
            return false;
        };
        // Newly selected: the brush is on. B turns it on, Q, W, E or R off,
        // as Paint's.
        if self.groom.node != Some(id) {
            self.groom.node = Some(id);
            crate::core::paint::set_brush_on(true);
        }
        if !crate::core::paint::brush_on() {
            if let Some(s) = self.groom.stroke.take() {
                self.end_stroke(input, s);
            }
            self.groom.sizing = None;
            return false;
        }
        self.groom_targets(input, id);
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
        let b = session.brush;
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("groom-brush"),
        ));
        let set_radius = |input: &mut ViewerInput, r: f32| {
            edit_session(input, id, |session, _| session.brush.radius = r);
        };
        // B held and the left button dragged: the radius, by the drag across.
        if let Some((x0, r0, at)) = self.groom.sizing {
            if down {
                let r = pos.map_or(b.radius, |p| (r0 * ((p.x - x0) * 0.01).exp()).clamp(2.0, 400.0));
                set_radius(input, r);
                painter.circle_stroke(at, r, egui::Stroke::new(1.0, egui::Color32::WHITE));
                return true;
            }
            self.groom.sizing = None;
            return true;
        }
        if pressed && free && b_held && self.groom.stroke.is_none() {
            if let Some(p) = pos.filter(|p| rect.contains(*p)) {
                self.groom.sizing = Some((p.x, b.radius, p));
                return true;
            }
        }
        // [ and ]: the brush smaller or larger.
        if free && (smaller || larger) {
            set_radius(input, (b.radius * if larger { 1.25 } else { 0.8 }).clamp(2.0, 400.0));
        }
        // The ring, where the pointer is: the brush's, or Snake's small one
        // with the point it grabs (or would) and its curve lit.
        if let Some(p) = pos.filter(|p| rect.contains(*p)) {
            if matches!(b.tool, Tool::Snake | Tool::SnakeComb) {
                let ring = if b.tool == Tool::Snake { SNAKE_RING } else { b.radius };
                painter.circle_stroke(p, ring, egui::Stroke::new(1.0, egui::Color32::WHITE));
                let at = Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
                match &self.groom.stroke {
                    Some(s) => {
                        for g in s.grabs.iter().take(LIT) {
                            light(
                                &painter,
                                rect,
                                view,
                                &s.targets[g.target],
                                &s.shown[g.target],
                                g.curve,
                                g.point,
                            );
                        }
                    }
                    None => {
                        let key = input.graph.cook_key(id, 0);
                        if self.groom.hover.as_ref().is_none_or(|h| h.0 != key || key.is_none()) {
                            let (t, sh) = self.shown(&session);
                            self.groom.hover = Some((key, t, sh));
                        }
                        if let Some((_, t, sh)) = &self.groom.hover {
                            for g in grabs(t, sh, view, at, &b).iter().take(LIT) {
                                light(&painter, rect, view, &t[g.target], &sh[g.target], g.curve, g.point);
                            }
                        }
                    }
                }
            } else if b.tool == Tool::Draw {
                painter.circle_stroke(p, 4.0, egui::Stroke::new(1.0, egui::Color32::WHITE));
            } else {
                painter.circle_stroke(p, b.radius, egui::Stroke::new(1.0, egui::Color32::WHITE));
            }
        }
        let Some(p) = pos else {
            return true;
        };
        let at = Vec2::new(p.x - rect.min.x, p.y - rect.min.y);

        if b.tool == Tool::Draw {
            let pressed = pressed && free && rect.contains(p);
            self.draw_at(input, id, &session, view, (rect, &painter), at, (pressed, down));
            return true;
        }
        if b.tool == Tool::Plant {
            if pressed && free && rect.contains(p) {
                self.plant_at(input, id, &session, view, at);
            }
            return true;
        }
        if pressed && free && rect.contains(p) && self.groom.stroke.is_none() {
            let (targets, shown) = self.shown(&session);
            self.groom.stroke = Some(Stroke {
                node: id,
                before: session.clone(),
                targets,
                shown,
                touched: HashSet::new(),
                deleted: BTreeSet::new(),
                last: at,
                grabs: vec![],
                press: at,
            });
            if let Some(s) = self.groom.stroke.as_mut() {
                s.grabs = grabs(&s.targets, &s.shown, view, at, &b);
            }
        }
        let Some(mut s) = self.groom.stroke.take() else {
            return true;
        };
        if s.node != id {
            return true;
        }
        if !down {
            self.end_stroke(input, s);
            return true;
        }
        let drag = at - s.last;
        let changed = if matches!(b.tool, Tool::Snake | Tool::SnakeComb) {
            // Under water: it keeps moving while the button is held.
            ctx.request_repaint();
            snake_step(&mut s, view, at, &b)
        } else if drag.length_squared() > 0.25 || pressed {
            self.groom_dab(&mut s, view, at, drag, &b);
            true
        } else {
            false
        };
        if changed {
            s.last = at;
            // The node, as the stroke has it so far.
            let mut next = s.before.clone();
            let mut moved: HashMap<String, (Vec<V3>, Vec<V3>, [V3; 3])> = HashMap::new();
            for &(t, c) in &s.touched {
                let (start, now, cs) = &s.shown[t];
                let r = cs.ranges[c].clone();
                moved.insert(
                    cs.keys[c].clone(),
                    (start[r.clone()].to_vec(), now[r].to_vec(), cs.frames[c]),
                );
            }
            gs::keep_stroke(&mut next, &moved, &s.deleted);
            next.brush = b;
            edit_session(input, id, |session, _| *session = next);
        }
        self.groom.stroke = Some(s);
        true
    }

    /// Every curves prim it brushes, and each one's curves as shown now.
    fn shown(&self, session: &Session) -> (Vec<Target>, Vec<Shown>) {
        let targets = self.all_targets(session);
        let shown = targets
            .iter()
            .map(|t| {
                let g = gs::styled(&t.geo, &t.path, &session.layers);
                let c = Curves::of(&g).unwrap_or(Curves {
                    ranges: vec![],
                    keys: vec![],
                    frames: vec![],
                });
                let p = g.points().to_vec();
                (p.clone(), p, c)
            })
            .collect();
        (targets, shown)
    }

    /// The curves prims coming in, and those the node made for planted
    /// curves (empty but for them), placed as their skins.
    fn all_targets(&self, session: &Session) -> Vec<Target> {
        let mut out = self.groom.targets.clone();
        for (path, skin) in &session.made {
            if out.iter().any(|t| &t.path == path) {
                continue;
            }
            if let Some(s) = self.groom.skins.iter().find(|s| &s.path == skin) {
                out.push(Target {
                    path: path.clone(),
                    geo: Arc::new(gs::empty_curves()),
                    world: s.world,
                    mesh: Default::default(),
                });
            }
        }
        out
    }

    /// The skin under the pointer at `at`: its number and where it is hit,
    /// in the world. Only `only` when given.
    fn skin_hit(&self, view: &crate::core::poly::PickView, at: Vec2, only: Option<usize>) -> Option<(usize, Vec3)> {
        let (o, d) = view.ray(at);
        let d = d.normalize_or_zero();
        self.groom
            .skins
            .iter()
            .enumerate()
            .filter(|(i, _)| only.is_none_or(|k| k == *i))
            .filter_map(|(i, s)| {
                super::pick::ray_mesh(o, d, &s.mesh, &s.world)
                    .filter(|t| *t > 0.0)
                    .map(|t| (t, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(t, i)| (i, o + d * t))
    }

    /// Where a curve rooted at `world_hit` on `skin` goes: the curves prim
    /// whose curves root nearest it (its path, its world, its curves as
    /// styled now), or, with none, a prim the node makes beside the skin
    /// (its path and the skin's, to record).
    fn home(
        &self,
        session: &Session,
        skin: &Target,
        world_hit: Vec3,
    ) -> (String, Mat4, Option<Geo>, Option<(String, String)>) {
        let targets = self.all_targets(session);
        let nearest = targets
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let g = gs::styled(&c.geo, &c.path, &session.layers);
                let cs = Curves::of(&g)?;
                cs.ranges
                    .iter()
                    .filter_map(|r| g.points().get(r.start))
                    .map(|p| c.world.transform_point3(Vec3::from(*p)).distance_squared(world_hit))
                    .min_by(f32::total_cmp)
                    .map(|dd| (dd, i, g))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match nearest {
            Some((_, i, g)) => (targets[i].path.clone(), targets[i].world, Some(g), None),
            None => {
                let parent = skin.path.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
                let path = format!("{parent}/curves");
                (path.clone(), skin.world, None, Some((path, skin.path.clone())))
            }
        }
    }

    /// A curve kept on the node's active layer (a step of the history,
    /// named `what`): `pts` and `frame` in the skin's space, rooted at
    /// `face`, `uv`; moved into the space of the curves prim at `path`.
    #[allow(clippy::too_many_arguments)]
    fn keep_curve(
        input: &mut ViewerInput,
        id: NodeId,
        (path, world, made): (String, Mat4, Option<(String, String)>),
        skin_world: Mat4,
        (face, uv): (u32, [f32; 2]),
        pts: &[V3],
        frame: [V3; 3],
        what: &str,
    ) {
        let m = world.inverse() * skin_world;
        let points: Vec<V3> = pts
            .iter()
            .map(|p| m.transform_point3(Vec3::from(*p)).to_array())
            .collect();
        let dir = |v: V3| m.transform_vector3(Vec3::from(v)).normalize_or_zero().to_array();
        edit_session(input, id, |session, name| {
            if let Some((p, s)) = made {
                session.made.insert(p, s);
            }
            session.planted += 1;
            let index = -session.planted;
            session.active_mut().planted.entry(path).or_default().push(gs::Planted {
                polygon: face as i32,
                index,
                uv,
                points,
                normal: dir(frame[1]),
                tangent: dir(frame[0]),
            });
            crate::history::note_edit(format!("{name}: {what}"));
        });
    }

    /// Plant: a curve planted where the pointer at `at` meets a skin. It
    /// joins the curves prim whose curves root nearest it, or, with none, a
    /// prim the node makes beside the skin. Straight along the normal, or
    /// shaped as the curves around it (Plant Shape). A step of the history.
    fn plant_at(
        &mut self,
        input: &mut ViewerInput,
        id: NodeId,
        session: &Session,
        view: &crate::core::poly::PickView,
        at: Vec2,
    ) {
        let Some((k, world_hit)) = self.skin_hit(view, at, None) else {
            return;
        };
        let skin = self.groom.skins[k].clone();
        let (path, world, styled, made) = self.home(session, &skin, world_hit);
        let local_hit = skin.world.inverse().transform_point3(world_hit).to_array();
        let Some(Some((face, uv))) = xms_ice::closest_places(&skin.geo, &[local_hit]).first().copied() else {
            return;
        };
        let b = session.brush;
        let guides = match (&styled, b.plant_shape) {
            (Some(g), gs::PlantShape::Blend) => {
                let n = Curves::of(g)
                    .and_then(|cs| cs.ranges.iter().map(|r| r.len()).max())
                    .unwrap_or(8)
                    .max(2);
                crate::core::groom::Guides::new(&[(g.clone(), world)], &skin.geo, skin.world, n)
            }
            _ => None,
        };
        let Some((pts, frame)) = crate::core::groom::plant(
            &skin.geo,
            face,
            uv,
            guides.as_ref(),
            3,
            b.plant_length,
            b.plant_points.max(2) as usize,
        ) else {
            return;
        };
        Self::keep_curve(
            input,
            id,
            (path, world, made),
            skin.world,
            (face, uv),
            &pts,
            frame,
            "Plant",
        );
    }

    /// Draw: a drag over a skin draws a curve on it, root to tip (drawn on
    /// screen as it goes); let go, it is lifted off the skin by Draw Lift
    /// and kept as Plant keeps a curve. True while the tool is busy.
    fn draw_at(
        &mut self,
        input: &mut ViewerInput,
        id: NodeId,
        session: &Session,
        view: &crate::core::poly::PickView,
        (rect, painter): (egui::Rect, &egui::Painter),
        at: Vec2,
        (pressed, down): (bool, bool),
    ) {
        if pressed && self.groom.drawing.is_none() {
            if let Some((k, w)) = self.skin_hit(view, at, None) {
                self.groom.drawing = Some((k, vec![w], at));
            }
        }
        let Some((k, mut points, mut last)) = self.groom.drawing.take() else {
            return;
        };
        if down {
            if at.distance(last) >= DRAW_STEP {
                if let Some((_, w)) = self.skin_hit(view, at, Some(k)) {
                    points.push(w);
                    last = at;
                }
            }
            let screen: Vec<egui::Pos2> = points
                .iter()
                .filter_map(|w| view.project(*w).map(|q| egui::pos2(q.x + rect.min.x, q.y + rect.min.y)))
                .collect();
            for w in screen.windows(2) {
                painter.line_segment([w[0], w[1]], egui::Stroke::new(2.0, HIGHLIGHT));
            }
            self.groom.drawing = Some((k, points, last));
            return;
        }
        // Let go: the stroke's places on its skin, a curve lying there,
        // lifted, kept.
        if points.len() < 2 {
            return;
        }
        let Some(skin) = self.groom.skins.get(k).cloned() else {
            return;
        };
        let to = skin.world.inverse();
        let local: Vec<V3> = points.iter().map(|w| to.transform_point3(*w).to_array()).collect();
        let b = session.brush;
        // The stroke, and its mirror across the skin when Mirror is on.
        let mirrored: Option<Vec<V3>> = local.iter().map(|p| b.mirror.of(*p)).collect();
        for stroke in std::iter::once(local).chain(mirrored) {
            let places: Vec<(u32, [f32; 2])> = xms_ice::closest_places(&skin.geo, &stroke)
                .into_iter()
                .flatten()
                .collect();
            if places.len() < 2 {
                continue;
            }
            let Some((pts, face, uv, frame)) =
                crate::core::draw_curves::drawn(&skin.geo, places, b.plant_points.max(2) as usize, b.draw_lift)
            else {
                continue;
            };
            let root = skin.world.transform_point3(Vec3::from(stroke[0]));
            let (path, world, _, made) = self.home(session, &skin, root);
            Self::keep_curve(
                input,
                id,
                (path, world, made),
                skin.world,
                (face, uv),
                &pts,
                frame,
                "Draw",
            );
        }
    }

    /// A stroke ended: named in the history (it is one step there).
    fn end_stroke(&mut self, input: &mut ViewerInput, s: Stroke) {
        if let Some((id, session)) = selected(input).filter(|(id, _)| *id == s.node) {
            if let Some(n) = input.graph.nodes.iter().find(|n| n.id == id) {
                crate::history::note_edit(format!("{}: {}", n.name, session.brush.tool.name()));
            }
        }
    }

    /// One dab of the brush at `at` (pixels), dragged by `drag` since the
    /// last one.
    fn groom_dab(&self, s: &mut Stroke, view: &crate::core::poly::PickView, at: Vec2, drag: Vec2, b: &gs::Brush) {
        for (ti, t) in s.targets.clone().iter().enumerate() {
            let Some((_, pts, cs)) = s.shown.get_mut(ti) else {
                continue;
            };
            let inv = t.world.inverse();
            for c in 0..cs.ranges.len() {
                let r = cs.ranges[c].clone();
                if r.len() < 2 || s.deleted.contains(&cs.keys[c]) {
                    continue;
                }
                let world: Vec<Vec3> = pts[r.clone()]
                    .iter()
                    .map(|p| t.world.transform_point3(Vec3::from(*p)))
                    .collect();
                let w: Vec<f32> = world
                    .iter()
                    .map(|p| view.project(*p).map_or(0.0, |q| falloff(q.distance(at), b.radius)))
                    .collect();
                let most = w.iter().cloned().fold(0.0, f32::max);
                if most <= 0.0 {
                    continue;
                }
                let now_lens: Vec<f32> = pts[r.clone()]
                    .windows(2)
                    .map(|p| Vec3::from(p[1]).distance(Vec3::from(p[0])))
                    .collect();
                let mut p: Vec<Vec3> = world;
                let n = p.len();
                let st = b.strength;
                match b.tool {
                    Tool::Plant | Tool::Draw | Tool::Snake | Tool::SnakeComb => continue,
                    Tool::Delete => {
                        s.deleted.insert(cs.keys[c].clone());
                        continue;
                    }
                    Tool::Comb => {
                        for k in 1..n {
                            let along = k as f32 / (n - 1) as f32;
                            let Some(q) = view.project(p[k]) else { continue };
                            let m = screen_to_world(view, p[k], q, drag);
                            p[k] += m * (st * w[k] * along);
                        }
                        keep_lengths(
                            &mut p,
                            &now_lens.iter().map(|l| l * t.world.x_axis.length()).collect::<Vec<_>>(),
                        );
                    }
                    Tool::Length | Tool::Cut => {
                        let amount = if b.tool == Tool::Cut { -drag.length() } else { drag.x };
                        let f = (1.0 + amount * 0.01 * st * most).max(0.05);
                        let l: Vec<f32> = now_lens.iter().map(|l| l * f * t.world.x_axis.length()).collect();
                        keep_lengths(&mut p, &l);
                    }
                    Tool::Smooth => {
                        let o = p.clone();
                        for k in 1..n - 1 {
                            let avg = (o[k - 1] + o[k + 1]) * 0.5;
                            p[k] += (avg - o[k]) * (st * w[k] * 0.5);
                        }
                        keep_lengths(
                            &mut p,
                            &now_lens.iter().map(|l| l * t.world.x_axis.length()).collect::<Vec<_>>(),
                        );
                    }
                    Tool::Lift => {
                        let nrm = t
                            .world
                            .transform_vector3(Vec3::from(cs.frames[c][1]))
                            .normalize_or(Vec3::Y);
                        let a = -drag.y * 0.02 * st * most;
                        for k in 1..n {
                            let d = (p[k] - p[k - 1]).normalize_or(nrm);
                            p[k] = p[k - 1] + (d + nrm * a).normalize_or(d);
                        }
                        keep_lengths(
                            &mut p,
                            &now_lens.iter().map(|l| l * t.world.x_axis.length()).collect::<Vec<_>>(),
                        );
                    }
                }
                for (k, q) in p.iter().enumerate() {
                    pts[r.start + k] = inv.transform_point3(*q).to_array();
                }
                s.touched.insert((ti, c));
            }
        }
    }
}

/// The curves Snake or Snake Comb grabs at `at`: Snake, the one with the
/// point nearest (within `SNAKE_REACH` pixels); Snake Comb, each with a
/// point within the brush, by its nearest, weighed by the brush's falloff.
/// Roots are not grabbed.
fn grabs(
    targets: &[Target],
    shown: &[Shown],
    view: &crate::core::poly::PickView,
    at: Vec2,
    b: &gs::Brush,
) -> Vec<Grab> {
    let one = b.tool == Tool::Snake;
    let reach = if one { SNAKE_REACH } else { b.radius };
    let mut out: Vec<(f32, Grab)> = vec![];
    for (ti, t) in targets.iter().enumerate() {
        let Some((_, pts, cs)) = shown.get(ti) else { continue };
        for (c, r) in cs.ranges.iter().enumerate() {
            let mut best: Option<(f32, usize, Vec3)> = None;
            for k in 1..r.len() {
                let w = t.world.transform_point3(Vec3::from(pts[r.start + k]));
                let Some(q) = view.project(w) else { continue };
                let d = q.distance(at);
                if d <= reach && best.is_none_or(|b| d < b.0) {
                    best = Some((d, k, w));
                }
            }
            if let Some((d, k, w)) = best {
                let grab = Grab {
                    target: ti,
                    curve: c,
                    point: k,
                    start: w,
                    weight: if one { 1.0 } else { falloff(d, reach) },
                    tip: w,
                };
                out.push((d, grab));
            }
        }
    }
    if one {
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.truncate(1);
    }
    out.into_iter()
        .filter(|(_, g)| g.weight > 0.0)
        .map(|(_, g)| g)
        .collect()
}

/// Curve `c` of a prim drawn over the Viewer, lit, its point `k` a dot.
fn light(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &crate::core::poly::PickView,
    t: &Target,
    shown: &Shown,
    c: usize,
    k: usize,
) {
    let Some(r) = shown.2.ranges.get(c).cloned() else {
        return;
    };
    let screen: Vec<Option<egui::Pos2>> = shown.1[r]
        .iter()
        .map(|p| {
            view.project(t.world.transform_point3(Vec3::from(*p)))
                .map(|q| egui::pos2(q.x + rect.min.x, q.y + rect.min.y))
        })
        .collect();
    for w in screen.windows(2) {
        if let (Some(a), Some(b)) = (w[0], w[1]) {
            painter.line_segment([a, b], egui::Stroke::new(2.0, HIGHLIGHT));
        }
    }
    if let Some(Some(q)) = screen.get(k) {
        painter.circle_filled(*q, 4.0, HIGHLIGHT);
        painter.circle_stroke(*q, 5.0, egui::Stroke::new(1.0, egui::Color32::WHITE));
    }
}

/// Snake and Snake Comb, once a frame while the button is held: each
/// grabbed point reaches a little further towards where the pointer has
/// dragged it (times its weight; Strength: how closely it follows), and its
/// curve follows (`groom_session::snake`).
fn snake_step(s: &mut Stroke, view: &crate::core::poly::PickView, at: Vec2, b: &gs::Brush) -> bool {
    if s.grabs.is_empty() {
        return false;
    }
    let follow = (0.05 + 0.6 * b.strength).min(1.0);
    let drag = at - s.press;
    for gi in 0..s.grabs.len() {
        let g = s.grabs[gi];
        let Some(q) = view.project(g.start) else { continue };
        let want = g.start + screen_to_world(view, g.start, q, drag) * g.weight;
        let tip = g.tip + (want - g.tip) * follow;
        s.grabs[gi].tip = tip;
        let t = &s.targets[g.target];
        let (first, now, cs) = &mut s.shown[g.target];
        let r = cs.ranges[g.curve].clone();
        let mut moved: Vec<V3> = now[r.clone()]
            .iter()
            .map(|p| t.world.transform_point3(Vec3::from(*p)).to_array())
            .collect();
        let lens: Vec<f32> = first[r.clone()]
            .windows(2)
            .map(|p| t.world.transform_vector3(Vec3::from(p[1]) - Vec3::from(p[0])).length())
            .collect();
        gs::snake(&mut moved, &lens, g.point, tip.to_array());
        let inv = t.world.inverse();
        for (j, p) in moved.iter().enumerate() {
            now[r.start + j] = inv.transform_point3(Vec3::from(*p)).to_array();
        }
        s.touched.insert((g.target, g.curve));
    }
    true
}

/// A drag of `drag` pixels at a point `p` (in the world, seen at `q`), as a
/// move in the world: on the plane through `p` square to the eye.
fn screen_to_world(view: &crate::core::poly::PickView, p: Vec3, q: Vec2, drag: Vec2) -> Vec3 {
    let n = (p - view.eye).normalize_or(Vec3::Z);
    let (o, d) = view.ray(q + drag);
    let d = d.normalize_or_zero();
    let den = d.dot(n);
    if den.abs() < 1e-6 {
        return Vec3::ZERO;
    }
    let t = (p - o).dot(n) / den;
    o + d * t - p
}
