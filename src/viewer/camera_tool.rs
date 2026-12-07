//! The Camera tool: with one camera selected, square buttons at the Viewer's
//! left, as the Light tool's.
//! - Lock View: the Viewer looks through the camera and navigating moves it,
//!   as through a light (orbit, pan, dolly, aimed where you look).
//! - Focus Point: a click on a surface sets the camera's focus distance to that
//!   point's depth along its view (3 decimals); a drag slides it over the
//!   surfaces, live. Nothing is picked.
//! - DoF View: three see-through planes in front of the camera: in focus
//!   (green), and the near and far ends of what is sharp (orange), from its
//!   lens, f-stop and focus distance (thin lens; the circle of confusion its
//!   film back's diagonal / 1500).
//!
//! A camera an operator made is changed in that operator; a file's, in the
//! Interactive Edit Session.

use super::{pick, Viewer, ViewerInput};
use crate::types::{EvalResult, Prim};
use glam::{Mat4, Vec2, Vec3};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Focus Point on: a click sets the focus.
static FOCUS: AtomicBool = AtomicBool::new(false);
/// DoF View on: the planes drawn.
static DOF: AtomicBool = AtomicBool::new(false);
/// The camera Lock View holds: navigating moves it while it is looked
/// through.
static LOCKED: Mutex<Option<String>> = Mutex::new(None);

/// The camera Lock View holds, if any.
pub fn locked() -> Option<String> {
    LOCKED.lock().map(|l| l.clone()).unwrap_or(None)
}

fn lock(path: Option<String>) {
    if let Ok(mut l) = LOCKED.lock() {
        *l = path;
    }
}

/// The Camera tool's state in a Viewer.
#[derive(Default)]
pub struct State {
    /// One camera selected: the buttons show.
    pub on: bool,
    /// That camera's path.
    pub path: Option<String>,
    /// A press on a surface, held: the focus follows it.
    pub focusing: bool,
    /// The last point focused on, in the Viewer's space, to mark it.
    pub point: Option<Vec3>,
}

/// The camera the tool works on: the one prim selected, a camera.
fn selected_camera(prims: &[Prim], chosen: &[String]) -> Option<String> {
    let [one] = chosen else { return None };
    prims
        .iter()
        .find(|p| &p.path == one && p.camera.is_some())
        .map(|p| p.path.clone())
}

/// Near and far ends of what is sharp, by the thin lens: `focal` and the
/// film back's `diagonal` in millimetres, `f_stop`, and `focus` in the
/// Viewer's metres. None when it has no depth of field (f-stop 0); far is
/// infinite past the hyperfocal distance.
pub fn depth_of_field(focal: f32, f_stop: f32, diagonal: f32, focus: f32) -> Option<(f32, f32)> {
    if f_stop <= 0.0 || focal <= 0.0 || focus <= 0.0 {
        return None;
    }
    let (f, n, c) = (focal as f64, f_stop as f64, (diagonal as f64 / 1500.0).max(1e-6));
    let s = focus as f64 * 1000.0;
    let h = f * f / (n * c) + f;
    let near = s * (h - f) / (h + s - 2.0 * f);
    let far = if s < h { s * (h - f) / (h - s) } else { f64::INFINITY };
    Some(((near / 1000.0) as f32, (far / 1000.0) as f32))
}

impl Viewer {
    /// The Camera tool, before the handles and picking: whether it takes the
    /// left button (Focus Point on and a camera selected).
    pub(super) fn camera_tool(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        view: &crate::core::poly::PickView,
        input: &mut ViewerInput,
        free: bool,
    ) -> bool {
        let chosen: Vec<String> = input.hierarchy.selected_prims().to_vec();
        let off = |s: &mut State| {
            s.on = false;
            s.focusing = false;
        };
        if chosen.len() != 1 {
            off(&mut self.cam_tool);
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
        let Some(path) = selected_camera(&prims, &chosen) else {
            off(&mut self.cam_tool);
            return false;
        };
        if self.cam_tool.path.as_deref() != Some(path.as_str()) {
            self.cam_tool.point = None;
        }
        self.cam_tool.on = true;
        self.cam_tool.path = Some(path.clone());
        if !FOCUS.load(Ordering::Relaxed) {
            self.cam_tool.focusing = false;
            return false;
        }
        let (pos, pressed, down) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_down(egui::PointerButton::Primary),
            )
        });
        if !down {
            self.cam_tool.focusing = false;
        }
        let Some(pos) = pos else { return true };
        let pixel = Vec2::new(pos.x - rect.min.x, pos.y - rect.min.y);
        let surfaces: Vec<Prim> = prims
            .into_iter()
            .filter(|p| p.light.is_none() && p.camera.is_none())
            .collect();
        if pressed && free {
            // On nothing: left to selection, as with the handles.
            if pick::surface_at(view, pixel, &surfaces).is_none() {
                return false;
            }
            self.cam_tool.focusing = true;
        }
        if !self.cam_tool.focusing {
            return true;
        }
        let Some((p, _)) = pick::surface_at(view, pixel, &surfaces) else {
            return true;
        };
        let Some((_, world, cam)) = self.scene.cameras.iter().find(|c| c.0 == path).cloned() else {
            return true;
        };
        let (eye, forward, _, unit) = crate::core::camera::frame(world);
        // Its depth along the camera's view, in scene units, 3 decimals
        let depth = (p - eye).dot(forward) / unit.max(1e-9);
        let d = (depth.max(0.0) * 1000.0).round() / 1000.0;
        self.cam_tool.point = Some(p);
        if (cam.focus_distance - d).abs() > 1e-4 {
            crate::selection_bar::set_main(
                input.graph,
                input.subnets,
                std::slice::from_ref(&path),
                &[("focusDistance", serde_json::json!(d))],
            );
            ctx.request_repaint();
        }
        true
    }

    /// DoF View's planes, and Focus Point's mark, for the camera selected.
    pub(super) fn draw_camera_tool(&self, ui: &egui::Ui, rect: egui::Rect, view_proj: Mat4) {
        if !self.cam_tool.on {
            return;
        }
        let Some(path) = self.cam_tool.path.as_deref() else {
            return;
        };
        let Some((_, world, cam)) = self.scene.cameras.iter().find(|c| c.0 == path) else {
            return;
        };
        let painter = ui.painter_at(rect);
        let screen = |p: Vec3| -> Option<egui::Pos2> {
            let c = view_proj * p.extend(1.0);
            (c.w > 1e-6).then(|| {
                egui::pos2(
                    rect.min.x + (c.x / c.w * 0.5 + 0.5) * rect.width(),
                    rect.min.y + (0.5 - c.y / c.w * 0.5) * rect.height(),
                )
            })
        };
        if FOCUS.load(Ordering::Relaxed) {
            if let Some(at) = self.cam_tool.point.and_then(screen) {
                let ink = crate::theme::c(120, 220, 120);
                painter.circle_stroke(at, 6.0, egui::Stroke::new(1.5, ink));
                painter.line_segment(
                    [at - egui::vec2(10.0, 0.0), at + egui::vec2(10.0, 0.0)],
                    egui::Stroke::new(1.0, ink),
                );
                painter.line_segment(
                    [at - egui::vec2(0.0, 10.0), at + egui::vec2(0.0, 10.0)],
                    egui::Stroke::new(1.0, ink),
                );
            }
        }
        if !DOF.load(Ordering::Relaxed) {
            return;
        }
        let (eye, forward, up, unit) = crate::core::camera::frame(*world);
        let right = forward.cross(up).normalize_or_zero();
        let focus = cam.focus_distance * unit;
        let diagonal = (cam.horizontal_aperture.powi(2) + cam.vertical_aperture.powi(2)).sqrt();
        let dof = depth_of_field(cam.focal_length, cam.f_stop, diagonal, focus);
        let mut planes = vec![(focus, "in focus", crate::theme::c(110, 220, 110))];
        if let Some((near, far)) = dof {
            planes.push((near, "near", crate::theme::c(240, 160, 60)));
            if far.is_finite() {
                planes.push((far, "far", crate::theme::c(240, 160, 60)));
            }
        }
        // Looked through, a plane fills the view: its distances only.
        let through = super::camera::looking_through().as_deref() == Some(path);
        let mut text = vec![];
        for (d, name, colour) in planes {
            if d <= 0.0 {
                continue;
            }
            text.push(format!("{name} {:.3}", d / unit.max(1e-9)));
            if through {
                continue;
            }
            // The film back's frame at that depth
            let (hw, hh) = (
                d * cam.horizontal_aperture * 0.5 / cam.focal_length.max(1e-3),
                d * cam.vertical_aperture * 0.5 / cam.focal_length.max(1e-3),
            );
            let centre = eye + forward * d;
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y)| centre + right * (x * hw) + up * (y * hh));
            let pts: Option<Vec<egui::Pos2>> = corners.iter().map(|c| screen(*c)).collect();
            let Some(pts) = pts else { continue };
            painter.add(egui::Shape::convex_polygon(
                pts.clone(),
                colour.gamma_multiply(0.18),
                egui::Stroke::new(1.0, colour.gamma_multiply(0.8)),
            ));
            painter.text(
                pts[3] + egui::vec2(4.0, 2.0),
                egui::Align2::LEFT_TOP,
                format!("{name} {:.3}", d / unit.max(1e-9)),
                egui::FontId::monospace(11.0),
                colour,
            );
        }
        if dof.is_some_and(|(_, far)| !far.is_finite()) {
            text.push("far: infinity".into());
        }
        if through && !text.is_empty() {
            painter.text(
                egui::pos2(rect.min.x + 44.0, rect.max.y - 60.0),
                egui::Align2::LEFT_BOTTOM,
                text.join("   "),
                egui::FontId::monospace(11.0),
                crate::theme::c(230, 230, 230),
            );
        }
    }

    /// Lock View holding the camera looked through: navigating moves it.
    pub(super) fn camera_locked(&self, path: &str) -> bool {
        locked().as_deref() == Some(path)
    }
}

/// The Camera tool's buttons, a column of squares at the Viewer's left under
/// `top`, while one camera is selected.
pub fn toolbar(ctx: &egui::Context, rect: egui::Rect, slot: u64, top: f32, on: bool, camera: Option<&str>) {
    let Some(camera) = camera.filter(|_| on) else { return };
    let looking = super::camera::looking_through();
    let through = looking.as_deref() == Some(camera);
    // Locked to another, or no longer looked through: let go.
    if locked().is_some_and(|l| looking.as_deref() != Some(l.as_str())) {
        lock(None);
    }
    let held = through && locked().as_deref() == Some(camera);
    let (mut focus, mut dof) = (FOCUS.load(Ordering::Relaxed), DOF.load(Ordering::Relaxed));
    egui::Area::new(egui::Id::new(("viewer_camera_tools", slot)))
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
                        let r = crate::properties::paint::square(ui, crate::icons::LOCK, None, held, true, size)
                            .on_hover_text("Lock View: the Viewer looks through this camera and navigating moves it (orbit, pan, dolly), as the Viewer's own camera moves; off: the camera stays, the Viewer still looks through it");
                        if r.clicked() {
                            if held {
                                lock(None);
                            } else {
                                if !through {
                                    super::camera::look_through(Some(camera.to_string()));
                                }
                                lock(Some(camera.to_string()));
                            }
                        }
                        let r = crate::properties::paint::square(ui, crate::icons::CROSSHAIR, None, focus, true, size)
                            .on_hover_text("Focus Point: click a surface, the camera's focus distance becomes that point's depth along its view (drag to slide it, live)");
                        if r.clicked() {
                            focus = !focus;
                        }
                        let r = crate::properties::paint::square(ui, crate::icons::STACK, None, dof, true, size)
                            .on_hover_text("DoF View: the plane in focus (green) and the near and far ends of what is sharp (orange), from the lens, f-stop and focus distance. F-stop 0: no depth of field, the focus plane alone");
                        if r.clicked() {
                            dof = !dof;
                        }
                    });
                });
        });
    FOCUS.store(focus, Ordering::Relaxed);
    DOF.store(dof, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The thin lens: a 50 mm at f/2.8 focused at 3 m on a full frame back
    /// (circle of confusion 43.3 / 1500 = 0.0289 mm) is sharp from about 2.74
    /// m to 3.32 m; past the hyperfocal distance (about 31 m), far is
    /// infinite; f-stop 0, none.
    #[test]
    fn depth_of_field_by_the_thin_lens() {
        let diag = (36f32 * 36.0 + 24.0 * 24.0).sqrt();
        let (near, far) = depth_of_field(50.0, 2.8, diag, 3.0).unwrap();
        assert!((near - 2.74).abs() < 0.01 && (far - 3.32).abs() < 0.01, "{near} {far}");
        let (near, far) = depth_of_field(50.0, 2.8, diag, 40.0).unwrap();
        assert!(far.is_infinite() && near > 10.0, "{near} {far}");
        assert!(depth_of_field(50.0, 0.0, diag, 3.0).is_none());
    }
}
