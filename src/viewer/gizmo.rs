//! Manipulators for operators that place something: the selected Transform
//! Camera or Light node gets the move, rotate and scale handles in the Viewer,
//! the same ones Edit Poly has (`core::manip`), and a drag writes straight into
//! the node's parameters. Q, W, E, R choose the tool; with Select the pivot is
//! shown as a small tripod, so it is clear where the handles would be. Nothing
//! when another kind of node is selected.
//!
//! A Transform node's pivot is its translation: its rotation and scale turn and
//! stretch about that point, which is what the handles show. A Camera's is the
//! camera itself. An Edit Primitive's is the first prim it names of its type,
//! its handles working in that prim's parents' space: a drag overrides its
//! Translate, Rotate or Scale.
//!
//! With none of these selected, prims selected in the Viewer or the Scene
//! Explorer get the handles: on the first of them, each moving about its own
//! pivot, and a drag goes into the Interactive Edit Session at the display flag (one put
//! in after the operator viewed, if need be: `core::interactive_edit_session`).

use glam::{EulerRot, Quat, Vec2, Vec3};

use crate::core::interactive_edit_session::{self, Place};
use crate::core::manip::{self, Delta, Handle, Tool, RING_STEPS};
use crate::core::poly::PickView;
use crate::modelling::PolyTool;
use crate::node_graph::NodeGraphState;
use crate::types::{NodeId, NodeType};

use super::edit::{arrow, circle, colour, line, Overlay};

/// What a drag on the selected prims writes to: the Interactive Edit Session at the
/// display flag, which the first drag may make (`Target::node`).
pub const SESSION: NodeId = NodeId(usize::MAX);

/// Prims selected beyond this many get no handles: each is looked up in the
/// scene.
pub const MAX_PRIMS: usize = 256;

/// What the selected node offers to the handles.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub node: NodeId,
    /// Where the handles sit.
    pub pivot: Vec3,
    /// Translate, rotate, scale as the node holds them now.
    pub base: (Vec3, Quat, Vec3),
    /// A clip's Transform scales the same on every axis.
    pub uniform: bool,
    /// Cameras have no size: no Scale tool.
    pub scales: bool,
    /// The space `base` is in: the world for every node but Edit Primitive,
    /// whose prim's parents place it.
    pub parents: glam::Mat4,
    /// The selected prims a drag moves (`SESSION`), each where it is.
    pub places: Vec<Place>,
    /// For each of `places`, the operator holding its transform, and that
    /// transform: a drag writes into it rather than the Interactive Edit Session.
    pub held: Vec<Held>,
    /// Which way the prim faces in the world: the handles' axes in Local
    /// space, and always for Scale (a prim scales along its own axes).
    pub frame: Quat,
}

/// The rotation of a matrix.
fn turn(m: glam::Mat4) -> Quat {
    m.to_scale_rotation_translation().1
}

/// The operator holding a prim's transform, and its translate, rotation and
/// scale as it holds them.
pub type Held = Option<(NodeId, (Vec3, Quat, Vec3))>;

/// The target the selected node makes, if any.
/// The ICE graphs evaluated as the Viewer evaluates them: what is cooked
/// here is kept for everyone (`NodeGraphState::cooked`), so it must be the
/// real thing, never ICE left out.
fn ice(
    subnets: &crate::ice::IceGraphStore,
) -> impl Fn(crate::types::IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo + '_ {
    move |sid, mesh, template| {
        subnets
            .get(sid)
            .map(|sg| sg.evaluate(mesh, template))
            .unwrap_or_else(|| mesh.clone())
    }
}

pub fn target(graph: &NodeGraphState, subnets: &crate::ice::IceGraphStore) -> Option<Target> {
    node_target(graph, subnets, graph.selected_node?)
}

/// The target operator `id` makes, if any.
fn node_target(graph: &NodeGraphState, subnets: &crate::ice::IceGraphStore, id: NodeId) -> Option<Target> {
    let node = graph.nodes.iter().find(|n| n.id == id)?;
    // Keyed parameters as at the playhead.
    match &*graph.animated_type(node) {
        NodeType::Transform {
            translation,
            rotation,
            scale,
            pivot,
            order,
        } => {
            let uniform = node
                .inputs
                .first()
                .and_then(|i| i.connected_output)
                .and_then(|(src, _)| graph.nodes.iter().find(|n| n.id == src))
                .is_some_and(|n| n.node_type.is_anim());
            // The handles where the pivot is: it turns and scales about it.
            Some(Target {
                node: id,
                pivot: *translation + *pivot,
                base: (*translation, order.quat(*rotation), *scale),
                uniform,
                scales: true,
                parents: glam::Mat4::IDENTITY,
                places: vec![],
                held: vec![],
                frame: order.quat(*rotation),
            })
        }
        // A prim's maker holding its transform: the handles at its pivot.
        t if t.xform().is_some() => {
            let (x, scales) = t.xform()?;
            Some(Target {
                node: id,
                pivot: Vec3::from(x.translate) + Vec3::from(x.pivot),
                base: (Vec3::from(x.translate), x.quat(), Vec3::from(x.scale)),
                uniform: false,
                scales,
                parents: glam::Mat4::IDENTITY,
                places: vec![],
                held: vec![],
                frame: x.quat(),
            })
        }
        // The landmark selected: where it is on the scan, moved by the Move
        // tool (it has no turn or size).
        NodeType::Wrap { settings } => {
            let v = settings.selected?;
            let fit = crate::core::wrap::latest(settings)?;
            let l = fit.landmarks.iter().find(|l| l.vertex == v)?;
            Some(Target {
                node: id,
                pivot: l.at,
                base: (l.at, Quat::IDENTITY, Vec3::ONE),
                uniform: false,
                scales: false,
                parents: glam::Mat4::IDENTITY,
                places: vec![],
                held: vec![],
                frame: Quat::IDENTITY,
            })
        }
        NodeType::EditPrimitive { kind, edits } => {
            use crate::core::edit_primitive::{handles, EditKind};
            let pass = ice(subnets);
            let (src, out) = node.inputs.first()?.connected_output?;
            let Some(crate::types::EvalResult::Named(prims)) =
                graph.eval_node_out(src, out, &mut Default::default(), &pass)
            else {
                return None;
            };
            let (parents, [t, r, s]) = handles(
                &prims,
                &crate::core::collections::resolved(&node.locations, &prims),
                *kind,
                edits,
            )?;
            let r = r.map(f32::to_radians);
            let q = Quat::from_euler(EulerRot::XYZ, r[0], r[1], r[2]);
            Some(Target {
                node: id,
                pivot: parents.transform_point3(Vec3::from(t)),
                base: (Vec3::from(t), q, Vec3::from(s)),
                uniform: false,
                scales: *kind != EditKind::Camera,
                parents,
                places: vec![],
                held: vec![],
                frame: turn(parents) * q,
            })
        }
        _ => None,
    }
}

/// Whether the selected operator has handles of its own in the Viewer, or
/// tools that take the left button there (Edit Poly).
fn has_own_handles(graph: &NodeGraphState) -> bool {
    let Some(n) = graph
        .selected_node
        .and_then(|id| graph.nodes.iter().find(|n| n.id == id))
    else {
        return false;
    };
    matches!(
        n.node_type,
        NodeType::Transform { .. } | NodeType::EditPrimitive { .. } | NodeType::EditPoly { .. }
    ) || n.node_type.holds_xform()
        || matches!(&n.node_type, NodeType::Wrap { settings } if settings.selected.is_some())
}

/// The places of the prims selected, in the scene viewed. Nothing when the
/// selected operator has handles of its own, or too many prims are selected.
pub fn selected_places(graph: &NodeGraphState, subnets: &crate::ice::IceGraphStore, chosen: &[String]) -> Vec<Place> {
    if has_own_handles(graph) {
        return vec![];
    }
    scene_places(graph, subnets, chosen)
}

/// The places of `chosen` in the scene viewed, whatever operator is selected
/// (the Selection bar's). Nothing for none, or more than `MAX_PRIMS`.
pub fn scene_places(graph: &NodeGraphState, subnets: &crate::ice::IceGraphStore, chosen: &[String]) -> Vec<Place> {
    use std::hash::{Hash, Hasher};
    if chosen.is_empty() || chosen.len() > MAX_PRIMS {
        return vec![];
    }
    // Kept while the scene viewed, the time and the selection are the same:
    // the handles and the Selection bar ask every frame, and looking prims up
    // goes through the whole scene.
    static KEPT: std::sync::Mutex<Option<(u64, Vec<Place>)>> = std::sync::Mutex::new(None);
    let key = graph
        .view_flag
        .and_then(|v| graph.cook_key(v, graph.view_output))
        .map(|k| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (k, graph.time.to_bits(), chosen).hash(&mut h);
            h.finish()
        });
    if let Some(key) = key {
        if let Some((k, places)) = KEPT.lock().unwrap().as_ref() {
            if *k == key {
                return places.clone();
            }
        }
    }
    let places = looked_up(graph, subnets, chosen);
    if let Some(key) = key {
        *KEPT.lock().unwrap() = Some((key, places.clone()));
    }
    places
}

/// `scene_places`, looked up in the scene.
fn looked_up(graph: &NodeGraphState, subnets: &crate::ice::IceGraphStore, chosen: &[String]) -> Vec<Place> {
    let pass = ice(subnets);
    let Some(crate::types::EvalResult::Named(prims)) = graph.evaluate_for_viewport_packed(&pass) else {
        return vec![];
    };
    interactive_edit_session::places(&prims, chosen)
}

/// Whether the Selection bar and the handles put every edit into the Edit
/// Session, even of a prim whose operator holds its transform.
pub static SESSION_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where the own transform of each of `chosen` is written: the operator that
/// made it when that operator holds it and nothing after it moved the prim
/// (`prim_inspector::xform_by`), else `None`, the Interactive Edit Session. All `None`
/// with `SESSION_ONLY` on.
pub fn sources(graph: &NodeGraphState, subnets: &crate::ice::IceGraphStore, chosen: &[String]) -> Vec<Option<NodeId>> {
    use std::hash::{Hash, Hasher};
    if SESSION_ONLY.load(std::sync::atomic::Ordering::Relaxed) || chosen.is_empty() || chosen.len() > MAX_PRIMS {
        return vec![None; chosen.len()];
    }
    let Some(view) = graph.view_flag else {
        return vec![None; chosen.len()];
    };
    // Kept as the places are: asked every frame.
    static KEPT: std::sync::Mutex<Option<(u64, Vec<Option<NodeId>>)>> = std::sync::Mutex::new(None);
    let key = graph.cook_key(view, graph.view_output).map(|k| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (k, graph.time.to_bits(), chosen).hash(&mut h);
        h.finish()
    });
    if let (Some(key), Some((k, kept))) = (key, KEPT.lock().unwrap().as_ref()) {
        if *k == key {
            return kept.clone();
        }
    }
    let pass = ice(subnets);
    let prims = match graph.evaluate_for_viewport_packed(&pass) {
        Some(crate::types::EvalResult::Named(p)) => p,
        _ => vec![],
    };
    let found: Vec<Option<NodeId>> = chosen
        .iter()
        .map(|path| {
            // A stage's prim (a group of it too): its Load USD made it.
            let tree = prims
                .iter()
                .find(|p| &p.path == path)
                .and_then(|p| p.stage.clone())
                .or_else(|| {
                    prims
                        .iter()
                        .filter_map(|p| p.stage.as_ref())
                        .find(|t| t.nodes.iter().any(|n| &n.path == path))
                        .cloned()
                });
            crate::prim_inspector::xform_by(graph, view, path, tree.as_deref())
                .filter(|x| x.writes && graph.nodes.iter().any(|n| n.id == x.node && n.node_type.holds_xform()))
                .map(|x| x.node)
        })
        .collect();
    if let Some(key) = key {
        *KEPT.lock().unwrap() = Some((key, found.clone()));
    }
    found
}

/// The handles of the prims selected: on the first, its place as the scene
/// viewed has it. One prim whose operator holds its transform: that
/// operator's handles, writing into it.
pub fn session_target(
    graph: &NodeGraphState,
    subnets: &crate::ice::IceGraphStore,
    chosen: &[String],
) -> Option<Target> {
    let places = selected_places(graph, subnets, chosen);
    let first = places.first()?;
    if let ([one], [Some(id)]) = (places.as_slice(), sources(graph, subnets, chosen).as_slice()) {
        if let Some(t) = node_target(graph, subnets, *id) {
            return Some(Target {
                pivot: one.parents.transform_point3(t.pivot),
                parents: one.parents,
                frame: turn(one.parents) * t.frame,
                ..t
            });
        }
    }
    // Several: each into the operator holding it, the rest into the session.
    let ids = sources(graph, subnets, chosen);
    let held: Vec<Held> = places
        .iter()
        .map(|p| {
            let id = chosen
                .iter()
                .position(|c| *c == p.path)
                .and_then(|i| ids.get(i).copied().flatten())?;
            let n = graph.nodes.iter().find(|n| n.id == id)?;
            let (x, _) = graph.animated_type(n).xform().map(|(x, s)| (*x, s))?;
            Some((id, (Vec3::from(x.translate), x.quat(), Vec3::from(x.scale))))
        })
        .collect();
    let (t, r, s) = trs(first);
    Some(Target {
        node: SESSION,
        pivot: first.parents.transform_point3(t),
        base: (t, r, s),
        uniform: false,
        scales: true,
        parents: first.parents,
        frame: turn(first.parents) * r,
        places,
        held,
    })
}

/// A place's translate, rotation and scale.
pub fn trs(p: &Place) -> (Vec3, Quat, Vec3) {
    let r = p.trs[1].map(f32::to_radians);
    (
        Vec3::from(p.trs[0]),
        Quat::from_euler(EulerRot::XYZ, r[0], r[1], r[2]),
        Vec3::from(p.trs[2]),
    )
}

/// Whether a drag has moved nothing yet.
fn still(delta: Delta) -> bool {
    match delta {
        Delta::Translate(v) => v.length_squared() < 1e-14,
        Delta::Rotate(q) => q.angle_between(Quat::IDENTITY) < 1e-7,
        Delta::Scale(k) => (k - Vec3::ONE).length_squared() < 1e-14,
    }
}

/// A drag made in the world on the selected prims, each from `places` (as
/// it was when the drag began) about its own pivot: the part dragged, as the
/// Interactive Edit Session keeps it.
pub fn prim_values(places: &[Place], delta: Delta) -> Vec<(String, &'static str, serde_json::Value)> {
    let (part, name) = match delta {
        Delta::Translate(_) => (0, "translate"),
        Delta::Rotate(_) => (1, "rotate"),
        Delta::Scale(_) => (2, "scale"),
    };
    places
        .iter()
        .map(|p| {
            let (t, r, s) = manip::compose(trs(p), into(p.parents, delta));
            let v = match part {
                0 => t.to_array(),
                1 => {
                    let (x, y, z) = r.to_euler(EulerRot::XYZ);
                    [x.to_degrees(), y.to_degrees(), z.to_degrees()]
                }
                _ => s.to_array(),
            };
            (p.path.clone(), name, serde_json::json!(v))
        })
        .collect()
}

/// A drag made in the world, in the space of `parents`: a move turned and
/// scaled into it, a turn about the same world axis seen from it.
pub fn into(parents: glam::Mat4, delta: Delta) -> Delta {
    match delta {
        Delta::Translate(v) => Delta::Translate(parents.inverse().transform_vector3(v)),
        Delta::Rotate(q) => {
            let (_, r, _) = parents.to_scale_rotation_translation();
            Delta::Rotate((r.inverse() * q * r).normalize())
        }
        Delta::Scale(k) => Delta::Scale(k),
    }
}

/// Put the part of a transform a drag changed back into the node: only that
/// part, so a move leaves the rotation written as it was.
pub fn write(graph: &mut NodeGraphState, id: NodeId, delta: Delta, (t, r, s): (Vec3, Quat, Vec3)) {
    let euler = || {
        let (x, y, z) = r.to_euler(EulerRot::XYZ);
        Vec3::new(x, y, z)
    };
    // As at the playhead: a keyed number dragged is keyed there.
    graph.edit_animated(id, |node_type| match node_type {
        NodeType::Transform {
            translation,
            rotation,
            scale,
            order,
            ..
        } => match delta {
            Delta::Translate(_) => {
                if *translation != t {
                    *translation = t;
                }
            }
            Delta::Rotate(_) => {
                let e = order.angles(r);
                if *rotation != e {
                    *rotation = e;
                }
            }
            Delta::Scale(_) => {
                if *scale != s {
                    *scale = s;
                }
            }
        },
        nt if nt.xform().is_some() => {
            let Some((x, scales)) = nt.xform_mut() else { return };
            match delta {
                Delta::Translate(_) => {
                    if x.translate != t.to_array() {
                        x.translate = t.to_array();
                    }
                }
                Delta::Rotate(_) => {
                    let e = x.order.angles(r);
                    let d = [e.x.to_degrees(), e.y.to_degrees(), e.z.to_degrees()];
                    if x.rotate != d {
                        x.rotate = d;
                    }
                }
                Delta::Scale(_) if scales => {
                    if x.scale != s.to_array() {
                        x.scale = s.to_array();
                    }
                }
                Delta::Scale(_) => {}
            }
        }
        // The selected landmark moved: where its base point goes.
        NodeType::Wrap { settings } => {
            let (Delta::Translate(_), Some(v)) = (delta, settings.selected) else {
                return;
            };
            match settings.moved.iter_mut().find(|m| m.vertex == v) {
                Some(m) if m.at == t.to_array() => {}
                Some(m) => m.at = t.to_array(),
                None => settings.moved.push(crate::core::wrap::Moved {
                    vertex: v,
                    at: t.to_array(),
                }),
            }
        }
        // An override of the part dragged, the rest left to the prim.
        NodeType::EditPrimitive { edits, .. } => {
            let (name, v) = match delta {
                Delta::Translate(_) => ("translate", t),
                Delta::Rotate(_) => {
                    let e = euler();
                    (
                        "rotate",
                        Vec3::new(e.x.to_degrees(), e.y.to_degrees(), e.z.to_degrees()),
                    )
                }
                Delta::Scale(_) => ("scale", s),
            };
            let j = serde_json::json!(v.to_array());
            if edits.get(name) != Some(&j) {
                edits.insert(name.to_string(), j);
            }
        }
        _ => {}
    });
}

/// A handle being dragged.
#[derive(Clone, Debug)]
pub struct Drag {
    pub node: NodeId,
    pub handle: Handle,
    pub start: Vec2,
    pub pivot: Vec3,
    pub size: f32,
    pub base: (Vec3, Quat, Vec3),
    pub tool: Tool,
    /// The selected prims dragged (`SESSION`), as they were when it began.
    pub places: Vec<Place>,
    /// Who holds each of `places`' transforms, as it held it then.
    pub held: Vec<Held>,
    /// The handles' axes when it began.
    pub frame: Quat,
    /// Dragged with the middle button, anywhere: Maya's.
    pub middle: bool,
}

/// The tool a target can use: Scale on a camera falls back to Move.
fn tool_for(t: &Target, tool: Tool) -> Tool {
    if tool == Tool::Scale && !t.scales {
        Tool::Move
    } else {
        tool
    }
}

/// Keys, hit test and drag for this frame; the handles to draw. Nothing when
/// the selected node has no handles. `free`: the cursor is over the Viewer and
/// the navigation style does not claim the left button.
pub fn run(
    ctx: &egui::Context,
    rect: egui::Rect,
    view: &PickView,
    graph: &mut NodeGraphState,
    tool: &mut PolyTool,
    drag: &mut Option<Drag>,
    free: bool,
    middle_free: bool,
    chosen: &[String],
    subnets: &crate::ice::IceGraphStore,
) -> Overlay {
    let Some(t) = target(graph, subnets).or_else(|| session_target(graph, subnets, chosen)) else {
        *drag = None;
        return Overlay::default();
    };
    let origin = Vec2::new(rect.min.x, rect.min.y);
    let (cursor, pressed, down, mid_pressed, mid_down, keys, ctrl, alt) = ctx.input(|i| {
        (
            i.pointer.hover_pos().map(|p| Vec2::new(p.x - origin.x, p.y - origin.y)),
            i.pointer.button_pressed(egui::PointerButton::Primary),
            i.pointer.button_down(egui::PointerButton::Primary),
            i.pointer.button_pressed(egui::PointerButton::Middle),
            i.pointer.button_down(egui::PointerButton::Middle),
            [
                i.key_pressed(egui::Key::Q),
                i.key_pressed(egui::Key::W),
                i.key_pressed(egui::Key::E),
                i.key_pressed(egui::Key::R),
            ],
            i.modifiers.ctrl,
            i.modifiers.alt || i.modifiers.mac_cmd,
        )
    });
    if !ctx.egui_wants_keyboard_input() && !ctrl && !alt {
        for (k, which) in [Tool::Select, Tool::Move, Tool::Rotate, Tool::Scale]
            .into_iter()
            .enumerate()
        {
            if keys[k] {
                tool.tool = which;
            }
        }
    }
    let used = tool_for(&t, tool.tool);
    let size = manip::gizmo_size(view, t.pivot);
    // The handles' axes: the prim's own in Local space (the Selection bar's
    // Global and Local), and always for Scale.
    let space: crate::selection_bar::Space = ctx
        .data(|d| d.get_temp(egui::Id::new("selection_bar_space")))
        .unwrap_or_default();
    let frame = if used == Tool::Scale || space == crate::selection_bar::Space::Local {
        t.frame
    } else {
        Quat::IDENTITY
    };

    // A drag in progress, or over.
    if let Some(d) = drag.clone() {
        let held_down = if d.middle { mid_down } else { down };
        if !held_down || d.node != t.node {
            *drag = None;
        } else {
            let now = cursor.unwrap_or(d.start);
            let mut delta = manip::drag_delta(view, d.tool, d.handle, d.pivot, d.size, d.start, now, d.frame, d.middle);
            if let (true, Delta::Scale(s)) = (t.uniform, delta) {
                // One axis pulled scales all three alike.
                let k = if (s.x - 1.0).abs() > 1e-6 {
                    s.x
                } else if (s.y - 1.0).abs() > 1e-6 {
                    s.y
                } else {
                    s.z
                };
                delta = Delta::Scale(Vec3::splat(k));
            }
            if d.node == SESSION {
                // Into the Interactive Edit Session: none made for a press that moves
                // nothing.
                if !still(delta) {
                    let verb = match delta {
                        Delta::Translate(_) => "Move",
                        Delta::Rotate(_) => "Rotate",
                        Delta::Scale(_) => "Scale",
                    };
                    // Each prim whose operator holds its transform: into it,
                    // about its pivot. The rest into the Interactive Edit Session.
                    let mut rest = vec![];
                    for (k, p) in d.places.iter().enumerate() {
                        match d.held.get(k).copied().flatten() {
                            Some((id, base)) => {
                                let local = into(p.parents, delta);
                                write(graph, id, local, manip::compose(base, local));
                            }
                            None => rest.push(p.clone()),
                        }
                    }
                    if !rest.is_empty() {
                        graph.record_edits(verb, &prim_values(&rest, delta));
                    }
                }
            } else {
                let delta = into(t.parents, delta);
                write(graph, d.node, delta, manip::compose(d.base, delta));
            }
            ctx.request_repaint();
        }
    }
    tool.hot = match drag {
        Some(d) => Some(d.handle),
        None if free => cursor.and_then(|c| manip::hit_handle(view, used, t.pivot, size, c, 9.0, frame)),
        None => None,
    };
    let start = |handle: Handle, c: Vec2, middle: bool| Drag {
        node: t.node,
        handle,
        start: c,
        pivot: t.pivot,
        size,
        base: t.base,
        tool: used,
        places: t.places.clone(),
        held: t.held.clone(),
        frame,
        middle,
    };
    if pressed && free && drag.is_none() {
        if let (Some(handle), Some(c)) = (tool.hot, cursor) {
            // The handle dragged is the one the middle button moves by next.
            tool.set_active(used, handle);
            *drag = Some(start(handle, c, false));
        }
    }
    // The middle button anywhere in the Viewer: by the last handle dragged,
    // as in Maya. Not with Select, nor when the middle button moves the
    // camera.
    if mid_pressed && middle_free && used != Tool::Select && drag.is_none() {
        if let Some(c) = cursor {
            let handle = tool.active(used);
            // Scale's centre is the only even one; Rotate has no centre.
            *drag = Some(start(handle, c, true));
        }
    }
    let mut o = Overlay::default();
    let lit = drag.as_ref().map(|d| d.handle).or(tool.hot);
    draw(&mut o, t.pivot, size, used, lit, Some(tool.active(used)), view, frame);
    o
}

/// The handles of `tool` at `c`: arrows for Move, rings for Rotate, boxed lines
/// for Scale; with Select a small tripod marking the pivot.
/// `active`: the handle the middle button moves by, drawn as Maya draws it,
/// yellow; `frame` turns the axes.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    o: &mut Overlay,
    c: Vec3,
    size: f32,
    tool: Tool,
    hot: Option<Handle>,
    active: Option<Handle>,
    view: &PickView,
    frame: Quat,
) {
    let start = o.top.len();
    draw_thin(o, c, size, tool, hot, active, view, frame);
    thicken(&mut o.top, start, c, view, 3.0);
}

/// The lines from `start` on drawn `px` pixels wide: copies beside each, a
/// pixel apart across it as seen from the eye. The overlay's lines are a
/// pixel wide.
fn thicken(out: &mut Vec<f32>, start: usize, c: Vec3, view: &PickView, px: f32) {
    // A pixel at the handles, in the world.
    let side = (view.eye - c).normalize_or_zero().any_orthonormal_vector();
    let pixel = match (view.project(c), view.project(c + side)) {
        (Some(a), Some(b)) if a.distance(b) > 1e-6 => 1.0 / a.distance(b),
        _ => return,
    };
    const V: usize = 7; // position and colour
    let lines: Vec<f32> = out[start..].to_vec();
    let half = (px - 1.0) * 0.5;
    let steps: Vec<f32> = {
        let n = (half * 2.0).ceil() as i32;
        (1..=n).map(|k| k as f32 * 0.5).filter(|o| *o <= half + 1e-3).collect()
    };
    for seg in lines.chunks_exact(2 * V) {
        let a = Vec3::new(seg[0], seg[1], seg[2]);
        let b = Vec3::new(seg[V], seg[V + 1], seg[V + 2]);
        let across = (b - a).cross(view.eye - (a + b) * 0.5).normalize_or_zero();
        if across == Vec3::ZERO {
            continue;
        }
        for o in &steps {
            for sign in [1.0, -1.0] {
                let d = across * (o * sign * pixel);
                let mut copy = seg.to_vec();
                for (k, v) in [(0, a + d), (V, b + d)] {
                    copy[k..k + 3].copy_from_slice(&v.to_array());
                }
                out.extend_from_slice(&copy);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_thin(
    o: &mut Overlay,
    c: Vec3,
    size: f32,
    tool: Tool,
    hot: Option<Handle>,
    active: Option<Handle>,
    view: &PickView,
    frame: Quat,
) {
    let axes = manip::axes(frame);
    let col = |h: Handle| {
        if hot == Some(h) {
            return colour(1.0, 0.9, 0.2, 1.0);
        }
        // The one the middle button moves by: Maya's yellow, a little
        // softer than the one under the pointer.
        if active == Some(h) && tool != Tool::Select {
            return colour(0.95, 0.8, 0.15, 1.0);
        }
        match h {
            Handle::Axis(0) => colour(0.92, 0.22, 0.22, 1.0),
            Handle::Axis(1) => colour(0.35, 0.8, 0.2, 1.0),
            Handle::Axis(_) => colour(0.25, 0.5, 1.0, 1.0),
            Handle::Centre => colour(0.9, 0.9, 0.9, 1.0),
        }
    };
    for a in 0..3 {
        let c_a = col(Handle::Axis(a));
        let tip = c + axes[a] * size;
        match tool {
            Tool::Move => arrow(&mut o.top, c, tip, c_a),
            Tool::Scale => {
                line(&mut o.top, c, tip, c_a);
                let k = size * 0.06;
                for b in 0..3 {
                    line(&mut o.top, tip - axes[b] * k, tip + axes[b] * k, c_a);
                }
            }
            Tool::Rotate => {
                for k in 0..RING_STEPS {
                    line(
                        &mut o.top,
                        manip::ring_point(c, size, a, k, frame),
                        manip::ring_point(c, size, a, k + 1, frame),
                        c_a,
                    );
                }
            }
            Tool::Select => {
                let dim = {
                    let mut x = c_a;
                    x[3] = 0.7;
                    x
                };
                line(&mut o.top, c, c + axes[a] * size * 0.45, dim);
            }
        }
    }
    if tool != Tool::Rotate {
        circle(
            &mut o.top,
            c,
            view.eye - c,
            size * if tool == Tool::Select { 0.04 } else { 0.07 },
            col(Handle::Centre),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;

    fn view() -> PickView {
        let size = Vec2::new(800.0, 600.0);
        let eye = Vec3::new(3.0, 2.5, 5.0);
        let proj = Mat4::perspective_infinite_reverse_rh(0.8, size.x / size.y, 0.1);
        PickView {
            view_proj: proj * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y),
            size,
            eye,
        }
    }

    /// A Transform node's handles sit at its translation; a drag along X moves
    /// it along X and nothing else; a ring turns it; a camera's rotation comes
    /// back in degrees.
    #[test]
    fn handles_write_into_the_node() {
        let mut g = NodeGraphState::default();
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: "/cube".into(),
                xform: Default::default(),
            },
            egui::pos2(0.0, 0.0),
        );
        let mv = g.add_node(
            "Move".into(),
            NodeType::Transform {
                translation: Vec3::new(0.2, 0.0, 0.0),
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(cube, 0, mv, 0);
        g.selected_node = Some(mv);
        let t = target(&g, &Default::default()).unwrap();
        assert_eq!(t.pivot, Vec3::new(0.2, 0.0, 0.0));
        assert!(!t.uniform && t.scales);
        let v = view();
        let size = manip::gizmo_size(&v, t.pivot);
        let from = v.project(t.pivot + Vec3::X * 0.5).unwrap();
        let to = v.project(t.pivot + Vec3::X * 1.0).unwrap();
        let d = manip::drag_delta(
            &v,
            Tool::Move,
            Handle::Axis(0),
            t.pivot,
            size,
            from,
            to,
            Quat::IDENTITY,
            false,
        );
        write(&mut g, mv, d, manip::compose(t.base, d));
        let NodeType::Transform {
            translation,
            rotation,
            scale,
            ..
        } = &g.nodes.iter().find(|n| n.id == mv).unwrap().node_type
        else {
            panic!()
        };
        assert!(
            (translation.x - 0.7).abs() < 2e-3 && translation.y.abs() < 1e-4 && translation.z.abs() < 1e-4,
            "{translation}"
        );
        assert_eq!((*rotation, *scale), (Vec3::ZERO, Vec3::ONE));
        // A quarter turn about Y comes back as 90 degrees in the Euler.
        let t = target(&g, &Default::default()).unwrap();
        let d = Delta::Rotate(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        write(&mut g, mv, d, manip::compose(t.base, d));
        let NodeType::Transform { rotation, .. } = &g.nodes.iter().find(|n| n.id == mv).unwrap().node_type else {
            panic!()
        };
        assert!((rotation.y - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{rotation}");

        let cam = g.add_node(
            "Cam".into(),
            NodeType::Camera {
                location: "/camera".into(),
                xform: crate::types::Xform::at([0.0, 1.0, 4.0], [0.0; 3]),
                camera: Default::default(),
            },
            egui::pos2(0.0, 200.0),
        );
        g.selected_node = Some(cam);
        let t = target(&g, &Default::default()).unwrap();
        assert!(!t.scales && t.pivot == Vec3::new(0.0, 1.0, 4.0));
        let d = Delta::Rotate(Quat::from_rotation_x(-30f32.to_radians()));
        write(&mut g, cam, d, manip::compose(t.base, d));
        let NodeType::Camera { xform, .. } = &g.nodes.iter().find(|n| n.id == cam).unwrap().node_type else {
            panic!()
        };
        assert!((xform.rotate[0] + 30.0).abs() < 1e-3, "{:?}", xform.rotate);
    }

    /// An Edit Primitive's handles sit on its prim and override the part
    /// dragged; a drag in the world is taken into the prim's parents' space.
    #[test]
    fn edit_primitive_handles_override_the_part_dragged() {
        let mut g = NodeGraphState::default();
        let cube = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        let ep = g.add_node(
            "Edit".into(),
            NodeType::EditPrimitive {
                kind: crate::core::edit_primitive::EditKind::Mesh,
                edits: Default::default(),
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(cube, 0, ep, 0);
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == ep) {
            n.locations = vec![crate::types::cube_location()];
        }
        g.selected_node = Some(ep);
        let t = target(&g, &Default::default()).expect("handles on the cube");
        assert!(t.scales && t.pivot.length() < 1e-6);
        let d = into(t.parents, Delta::Translate(Vec3::X * 0.5));
        write(&mut g, ep, d, manip::compose(t.base, d));
        let NodeType::EditPrimitive { edits, .. } = &g.nodes.iter().find(|n| n.id == ep).unwrap().node_type else {
            panic!()
        };
        assert_eq!(edits.get("translate"), Some(&serde_json::json!([0.5, 0.0, 0.0])));
        assert!(!edits.contains_key("rotate"), "only the part dragged");
        assert!((target(&g, &Default::default()).unwrap().pivot - Vec3::X * 0.5).length() < 1e-6);
        // Under a parent turned a quarter about Y, a move along the world's X
        // is along the parent's Z.
        let turned = glam::Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let Delta::Translate(v) = into(turned, Delta::Translate(Vec3::X)) else {
            panic!()
        };
        assert!((v - Vec3::Z).length() < 1e-6, "{v}");
    }

    /// With no operator of its own selected, the prims selected get the
    /// handles, and a drag goes into an Interactive Edit Session: each prim about its
    /// own pivot; none with an operator that has handles of its own.
    #[test]
    fn selected_prims_are_dragged_into_an_edit_session() {
        let mut g = NodeGraphState::default();
        let made = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        // A Transform after it: its own transform is no longer the Cube's to
        // hold, so the session takes the moves.
        let cube = g.add_node(
            "Still".into(),
            NodeType::Transform {
                translation: Vec3::ZERO,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(made, 0, cube, 0);
        g.set_view_flag(cube);
        let path = crate::types::cube_location();
        assert!(session_target(&g, &Default::default(), &[]).is_none());
        let t = session_target(&g, &Default::default(), std::slice::from_ref(&path)).expect("handles on the cube");
        assert_eq!((t.node, t.places.len()), (SESSION, 1));
        assert!(t.pivot.length() < 1e-6);
        // A press that moves nothing writes nothing.
        assert!(still(Delta::Translate(Vec3::ZERO)));
        let values = prim_values(&t.places, Delta::Translate(Vec3::X * 0.5));
        assert_eq!(values[0].2, serde_json::json!([0.5, 0.0, 0.0]));
        let s = g.record_edits("Move", &values).unwrap();
        assert_eq!(g.view_flag, Some(s));
        let t = session_target(&g, &Default::default(), std::slice::from_ref(&path)).unwrap();
        assert!((t.pivot - Vec3::X * 0.5).length() < 1e-5, "{}", t.pivot);
        // An eighth of a turn after the move: the move kept, the step one.
        let r = prim_values(
            &t.places,
            Delta::Rotate(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)),
        );
        g.record_edits("Rotate", &r);
        assert_eq!(g.session_steps(s).unwrap().len(), 1);
        let t = session_target(&g, &Default::default(), std::slice::from_ref(&path)).unwrap();
        assert!((t.places[0].trs[1][1] - 45.0).abs() < 1e-3, "{:?}", t.places[0].trs);
        assert!((t.pivot - Vec3::X * 0.5).length() < 1e-5, "about its own pivot");
        // An Edit Primitive selected: its handles, not the selection's.
        let ep = g.add_node(
            "Edit".into(),
            NodeType::EditPrimitive {
                kind: Default::default(),
                edits: Default::default(),
            },
            egui::pos2(0.0, 300.0),
        );
        g.add_connection(cube, 0, ep, 0);
        g.selected_node = Some(ep);
        assert!(session_target(&g, &Default::default(), std::slice::from_ref(&path)).is_none());
    }

    /// A Transform on a clip scales alike on every axis.
    #[test]
    fn a_clip_transform_scales_evenly() {
        let mut g = NodeGraphState::default();
        let clip = g.add_node(
            "Clip".into(),
            NodeType::TestClip {
                seconds: 1.0,
                fps_num: 30,
                fps_den: 1,
            },
            egui::pos2(0.0, 0.0),
        );
        let mv = g.add_node(
            "Move".into(),
            NodeType::Transform {
                translation: Vec3::ZERO,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(clip, 0, mv, 0);
        g.selected_node = Some(mv);
        assert!(target(&g, &Default::default()).unwrap().uniform);
        g.selected_node = Some(clip);
        assert!(target(&g, &Default::default()).is_none());
    }

    /// A prim whose operator holds its transform, nothing after it moving
    /// it: the handles are that operator's, and a drag writes into it, in its
    /// Rotate Order. Once an Interactive Edit Session holds a move of it, the session's.
    #[test]
    fn a_prim_is_moved_where_its_transform_is_held() {
        let mut g = NodeGraphState::default();
        let light = g.add_node(
            "Key".into(),
            NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Rect)),
            egui::pos2(0.0, 0.0),
        );
        g.set_view_flag(light);
        let path = "/lights/Key".to_string();
        let chosen = std::slice::from_ref(&path);
        assert_eq!(sources(&g, &Default::default(), chosen), vec![Some(light)]);
        let t = session_target(&g, &Default::default(), chosen).expect("the light's handles");
        assert_eq!(t.node, light);
        assert!(t.scales, "a rect light has a size to scale");
        assert!((t.pivot - Vec3::new(0.0, 2.0, 4.0)).length() < 1e-5);
        let d = Delta::Translate(Vec3::X);
        write(
            &mut g,
            t.node,
            into(t.parents, d),
            manip::compose(t.base, into(t.parents, d)),
        );
        let (x, _) = g
            .nodes
            .iter()
            .find(|n| n.id == light)
            .unwrap()
            .node_type
            .xform()
            .map(|(x, s)| (*x, s))
            .unwrap();
        assert_eq!(x.translate, [1.0, 2.0, 4.0]);

        // The bar typing a world rotation: only the rotation changes.
        let place = scene_places(&g, &Default::default(), chosen)[0].clone();
        let typed = crate::selection_bar::typed_held(&place, &x, crate::selection_bar::Space::Global, 1, 1, 45.0);
        assert_eq!(typed.translate, x.translate);
        assert!(
            (typed.rotate[0] + 30.0).abs() < 1e-3 && (typed.rotate[1] - 45.0).abs() < 1e-3,
            "{:?}",
            typed.rotate
        );

        // An Interactive Edit Session holding a move of it: the session's from now on.
        g.record_edits(
            "Move",
            &[(path.clone(), "translate", serde_json::json!([0.0, 0.0, 0.0]))],
        );
        assert_eq!(sources(&g, &Default::default(), chosen), vec![None]);
        assert_eq!(session_target(&g, &Default::default(), chosen).unwrap().node, SESSION);
    }

    /// Several prims: each whose operator holds its transform is known with
    /// that transform, to be written into; the others go to the session.
    #[test]
    fn several_prims_are_each_moved_where_held() {
        let mut g = NodeGraphState::default();
        let rect = crate::core::light::Light::new(crate::core::light::LightType::Rect);
        let a = g.add_node("A".into(), NodeType::light(rect.clone()), egui::pos2(0.0, 0.0));
        let b = g.add_node("B".into(), NodeType::light(rect), egui::pos2(200.0, 0.0));
        let made = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(400.0, 0.0));
        let moved = g.add_node(
            "Moved".into(),
            NodeType::Transform {
                translation: Vec3::ZERO,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            egui::pos2(400.0, 100.0),
        );
        g.add_connection(made, 0, moved, 0);
        let merge = g.add_node(
            "Merge".into(),
            NodeType::Merge {
                mode: Default::default(),
                inputs: 3,
            },
            egui::pos2(0.0, 300.0),
        );
        g.add_connection(a, 0, merge, 0);
        g.add_connection(b, 0, merge, 1);
        g.add_connection(moved, 0, merge, 2);
        g.set_view_flag(merge);
        let chosen: Vec<String> = ["/lights/A", "/lights/B", "/cube"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let t = session_target(&g, &Default::default(), &chosen).unwrap();
        assert_eq!(t.node, SESSION);
        let ids: Vec<Option<NodeId>> = t.held.iter().map(|h| h.map(|(id, _)| id)).collect();
        assert_eq!(ids, vec![Some(a), Some(b), None], "the cube was moved after its Cube");
        // What a drag does with them, as `run` does.
        let d = Delta::Translate(Vec3::X);
        for (k, p) in t.places.iter().enumerate() {
            if let Some((id, base)) = t.held[k] {
                let local = into(p.parents, d);
                write(&mut g, id, local, manip::compose(base, local));
            }
        }
        for id in [a, b] {
            let x = *g
                .nodes
                .iter()
                .find(|n| n.id == id)
                .unwrap()
                .node_type
                .xform()
                .unwrap()
                .0;
            assert_eq!(x.translate, [1.0, 2.0, 4.0]);
        }
    }
}
