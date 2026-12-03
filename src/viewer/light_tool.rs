//! The Light tool: with one light selected, square buttons at the Viewer's
//! left place it by a click on a surface, as Solaris' light placement does.
//! Specular: the highlight on the point clicked (the light on the view ray
//! reflected about the surface). Diffuse: the light along the surface's
//! normal, the point lit the most. Aim: the light kept where it is, turned to
//! the point. A drag slides the point over the surface; with Shift, it moves
//! the light nearer or further. The light keeps its distance to the point.
//! A light an operator made is moved in that operator; a file's, in the
//! Interactive Edit Session.

use super::{gizmo, pick, Viewer, ViewerInput};
use crate::core::manip::Delta;
use crate::types::{EvalResult, Prim};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use std::sync::atomic::{AtomicU8, Ordering};

/// What a click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    Specular,
    Diffuse,
    Aim,
}

static MODE: AtomicU8 = AtomicU8::new(0);

pub fn mode() -> Mode {
    match MODE.load(Ordering::Relaxed) {
        1 => Mode::Specular,
        2 => Mode::Diffuse,
        3 => Mode::Aim,
        _ => Mode::Off,
    }
}

pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Ordering::Relaxed);
}

/// The Light tool's state in a Viewer.
#[derive(Default)]
pub struct State {
    /// One light selected: the buttons show.
    pub on: bool,
    /// That light's path.
    pub path: Option<String>,
    pub drag: Option<Drag>,
    /// A press on a light or a camera (nearer than any surface) or on
    /// nothing: left to selection (a click or a box), until the button is let
    /// go.
    pub giving: bool,
}

/// A press on a surface, held.
pub struct Drag {
    path: String,
    /// The light's distance to the point.
    distance: f32,
    /// Where the light was, in the world, when the press began.
    from: Vec3,
    last_y: f32,
}

/// The light the tool places: the one prim selected, a light.
fn selected_light(prims: &[Prim], chosen: &[String]) -> Option<String> {
    let [one] = chosen else { return None };
    prims
        .iter()
        .find(|p| &p.path == one && p.light.is_some())
        .map(|p| p.path.clone())
}

/// A place's matrix in the world.
fn world(p: &crate::core::interactive_edit_session::Place) -> Mat4 {
    let (t, r, s) = gizmo::trs(p);
    p.parents * Mat4::from_scale_rotation_translation(s, r, t)
}

/// A turn that points -Z (where a light shines) from `at` to `to`.
pub(super) fn aim(at: Vec3, to: Vec3) -> Quat {
    let d = (to - at).normalize_or_zero();
    if d == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    let up = if d.y.abs() > 0.999 { Vec3::Z } else { Vec3::Y };
    let (_, r, _) = Mat4::look_at_rh(at, to, up).inverse().to_scale_rotation_translation();
    r
}

impl Viewer {
    /// The Light tool, before the handles and picking: whether it takes the
    /// left button (a mode chosen and a light selected).
    pub(super) fn light_tool(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        view: &crate::core::poly::PickView,
        input: &mut ViewerInput,
        free: bool,
    ) -> bool {
        let chosen: Vec<String> = input.hierarchy.selected_prims().to_vec();
        if chosen.len() != 1 {
            self.light.on = false;
            self.light.drag = None;
            return false;
        }
        let subnets = input.subnets;
        let eval = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
            subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let prims = match input.graph.evaluate_for_viewport_packed(&eval) {
            Some(EvalResult::Named(p)) => p,
            _ => vec![],
        };
        let Some(path) = selected_light(&prims, &chosen) else {
            self.light.on = false;
            self.light.drag = None;
            return false;
        };
        self.light.on = true;
        self.light.path = Some(path.clone());
        // The handles' keys give the left button back.
        let keys = ctx.input(|i| {
            let plain = !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.command;
            plain
                && [egui::Key::Q, egui::Key::W, egui::Key::E, egui::Key::R]
                    .iter()
                    .any(|k| i.key_pressed(*k))
        });
        if keys && !ctx.egui_wants_keyboard_input() {
            set_mode(Mode::Off);
        }
        let mode = mode();
        if mode == Mode::Off {
            self.light.drag = None;
            return false;
        }
        let (pos, pressed, down, released, shift) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_down(egui::PointerButton::Primary),
                i.pointer.button_released(egui::PointerButton::Primary),
                i.modifiers.shift,
            )
        });
        if self.light.giving {
            if !down && !released {
                self.light.giving = false;
            } else {
                return false;
            }
        }
        if !down {
            self.light.drag = None;
        }
        let Some(pos) = pos else { return true };
        let pixel = Vec2::new(pos.x - rect.min.x, pos.y - rect.min.y);
        let places = gizmo::scene_places(input.graph, input.subnets, std::slice::from_ref(&path));
        let Some(place) = places.first().cloned() else {
            return true;
        };
        let now = world(&place);
        let (_, _, light_at) = now.to_scale_rotation_translation();
        // A light or a camera in front: picked as usual, not placed on.
        if pressed && free {
            let lit = self.lights_hidden;
            let picked = pick::prim_at_drawn(view, pixel, &prims, &self.scene.standins);
            let glyph = picked
                .and_then(|q| prims.iter().find(|p| p.path == q))
                .is_some_and(|p| (p.light.is_some() && !lit) || p.camera.is_some());
            if glyph {
                self.light.giving = true;
                self.light.drag = None;
                return false;
            }
        }
        let surfaces: Vec<Prim> = prims
            .into_iter()
            .filter(|p| p.light.is_none() && p.camera.is_none())
            .collect();
        if pressed && free {
            match pick::surface_at(view, pixel, &surfaces) {
                Some((p, _)) => {
                    self.light.drag = Some(Drag {
                        path: path.clone(),
                        distance: (light_at - p).length().max(1e-3),
                        from: light_at,
                        last_y: pixel.y,
                    })
                }
                // On nothing: a click or a box selects, as with the handles.
                None => {
                    self.light.giving = true;
                    return false;
                }
            }
        }
        let Some(drag) = self.light.drag.as_mut().filter(|d| d.path == path) else {
            return true;
        };
        if shift {
            // Nearer (up) or further (down), the point kept.
            drag.distance = (drag.distance * (0.01 * (pixel.y - drag.last_y)).exp()).max(1e-3);
        }
        drag.last_y = pixel.y;
        let hit = pick::surface_at(view, pixel, &surfaces);
        let Some((p, n)) = hit else { return true };
        let at = match mode {
            Mode::Specular => {
                let v = (p - view.eye).normalize_or_zero();
                let r = v - 2.0 * v.dot(n) * n;
                p + r.normalize_or_zero() * drag.distance
            }
            Mode::Diffuse => p + n * drag.distance,
            _ => drag.from,
        };
        if place_light(input, &path, &place, at, aim(at, p)) {
            ctx.request_repaint();
        }
        true
    }
}

/// Put the light at `path` (whose place is `place`) at `at` in the world,
/// turned by `turn`, its own scale kept: in the operator that made it, else
/// in the Interactive Edit Session. False when it is there already.
pub(super) fn place_light(
    input: &mut ViewerInput,
    path: &str,
    place: &crate::core::interactive_edit_session::Place,
    at: Vec3,
    turn: Quat,
) -> bool {
    let (t0, r0, s) = gizmo::trs(place);
    let local = place.parents.inverse() * Mat4::from_rotation_translation(turn, at);
    let (_, r, t) = local.to_scale_rotation_translation();
    if (t - t0).length_squared() < 1e-12 && r.angle_between(r0) < 1e-6 {
        return false;
    }
    let path = path.to_string();
    match gizmo::sources(input.graph, input.subnets, std::slice::from_ref(&path))
        .first()
        .copied()
        .flatten()
    {
        Some(id) => {
            gizmo::write(input.graph, id, Delta::Translate(Vec3::ZERO), (t, r, s));
            gizmo::write(input.graph, id, Delta::Rotate(Quat::IDENTITY), (t, r, s));
        }
        None => {
            let (x, y, z) = r.to_euler(EulerRot::XYZ);
            input.graph.record_edits(
                "Place Light",
                &[
                    (path.clone(), "translate", serde_json::json!(t.to_array())),
                    (
                        path.clone(),
                        "rotate",
                        serde_json::json!([x.to_degrees(), y.to_degrees(), z.to_degrees()]),
                    ),
                ],
            );
        }
    }
    true
}

/// The Light tool's buttons, a column of squares at the Viewer's left under
/// `top`, while one light is selected.
pub fn toolbar(ctx: &egui::Context, rect: egui::Rect, slot: u64, top: f32, on: bool, light: Option<&str>) {
    if !on {
        return;
    }
    let looking = super::camera::looking_through();
    let through = light.is_some() && looking.as_deref() == light;
    let mut m = mode();
    egui::Area::new(egui::Id::new(("viewer_light_tools", slot)))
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
                        for (which, icon, hint) in [
                            (
                                Mode::Specular,
                                crate::icons::DROP,
                                "Specular: click a surface, the light's highlight goes there (drag to slide it; Shift-drag: nearer or further)",
                            ),
                            (
                                Mode::Diffuse,
                                crate::icons::CIRCLE_HALF,
                                "Diffuse: click a surface, the light goes along its normal, lighting the point the most (drag to slide; Shift-drag: nearer or further)",
                            ),
                            (
                                Mode::Aim,
                                crate::icons::TARGET,
                                "Aim: click a surface, the light turns to it where it is",
                            ),
                        ] {
                            let r = crate::properties::paint::square(ui, icon, None, m == which, true, size)
                                .on_hover_text(hint);
                            if r.clicked() {
                                m = if m == which { Mode::Off } else { which };
                            }
                        }
                        // Look Through: the Viewer sees from the light; off,
                        // back to the view it had.
                        let r = crate::properties::paint::square(ui, crate::icons::EYE, None, through, true, size)
                            .on_hover_text("Look Through: the Viewer sees from this light (navigating moves it, aimed where you look); off: back to the view you had");
                        if r.clicked() {
                            super::camera::look_through(if through { None } else { light.map(str::to_string) });
                        }
                    });
                });
        });
    if m != mode() {
        set_mode(m);
    }
}
