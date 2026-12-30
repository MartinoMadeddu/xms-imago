//! The Viewer's 3D view on wgpu, inside the egui interface (stage 2 of the
//! eframe rework). Bevy-free: the eframe shell owns a `Viewer` and the Viewer
//! pane calls `show`.
//!
//! - `camera`: orbit, pan and zoom, with the chosen navigation style.
//! - `scene`: what to draw, from the graph's output, rebuilt only when the
//!   graph, the playhead, the theme, the display mode or the Scene Explorer's
//!   choices change.
//! - `gpu`: the picture, drawn into a texture of its own and laid into the pane
//!   by egui's paint callback.

pub mod attributes;
pub(crate) mod camera;
pub mod camera_tool;
mod draw_curves;
mod edit;
pub mod gizmo;
pub(crate) mod gpu;
mod groom;
pub use groom::take_ice_sessions;
mod groom_mask;
pub mod info;
pub mod landmarks;
pub mod light_tool;
pub mod menu;
pub mod movie;
mod occlusion;
pub mod paint;
mod pick;
pub(crate) mod scene;

use std::sync::Arc;

use glam::Vec2;

use crate::viewport::nav::{Held, NavAction, NavSettings, NavStyle};
pub use gpu::{install, keep_only};

/// The start of the note saying why the Viewer's render stopped.
const STOPPED: &str = "Render stopped: ";

/// A renderer's name as shown.
fn label(renderer: &str) -> &'static str {
    match renderer {
        "rray" => "Rray",
        _ => "Arnold",
    }
}

/// What a Viewer shows (its Show menu). Lights are its own `lights_hidden`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    pub meshes: bool,
    pub bones: bool,
    pub curves: bool,
    /// Guides wired into Generate Curves, spines of Clump.
    pub guides: bool,
}

impl Default for Show {
    fn default() -> Self {
        Show {
            meshes: true,
            bones: true,
            curves: true,
            guides: true,
        }
    }
}

impl Show {
    /// Whether a prim is shown: its curves when Curves is on, its surface
    /// when Meshes is.
    pub fn prim(&self, p: &crate::types::Prim) -> bool {
        let curves = !p.mesh.curve_counts.is_empty();
        if curves {
            self.curves
        } else {
            self.meshes || p.mesh.indices.is_empty()
        }
    }
}

/// What the Viewer reads, and the playback it can toggle (Houdini's Space).
pub struct ViewerInput<'a> {
    /// Mutable: Edit Poly's picking and manipulators write to its node.
    pub graph: &'a mut crate::node_graph::NodeGraphState,
    pub subnets: &'a crate::ice::IceGraphStore,
    /// Mutable: a click on a primitive selects it, as in the Scene Explorer.
    pub hierarchy: &'a mut crate::types::SceneHierarchy,
    pub playback: &'a mut crate::timeline::Playback,
    pub revision: u64,
    pub nav: NavSettings,
    /// Edit Poly's tool (select, move, rotate, scale) and its hot handle.
    pub tool: &'a mut crate::modelling::PolyTool,
}

/// Keys and buttons as the navigation styles see them. Option, and Command on a
/// Mac, count as Alt, as under Bevy.
pub(crate) fn held(i: &egui::InputState) -> Held {
    let m = i.modifiers;
    Held {
        alt: m.alt || m.mac_cmd,
        shift: m.shift,
        ctrl: m.ctrl,
        space: i.key_down(egui::Key::Space),
        s: i.key_down(egui::Key::S),
        lmb: i.pointer.button_down(egui::PointerButton::Primary),
        mmb: i.pointer.button_down(egui::PointerButton::Middle),
        rmb: i.pointer.button_down(egui::PointerButton::Secondary),
    }
}

#[derive(Default)]
struct Drag {
    /// The drag began in the Viewer.
    active: bool,
    /// Space was used to navigate since it went down (Houdini style).
    space_used: bool,
}

/// What each Viewer has of its own that the program keeps in one place while
/// a Viewer is drawn: its display mode, the camera it looks through, and
/// whether it renders with Arnold. Put in before a Viewer and its menus are
/// drawn (`Viewer::swap_in`), taken back after (`Viewer::swap_out`).
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub mode: crate::viewport::display::DisplayMode,
    pub look: Option<String>,
    pub arnold: bool,
}

impl Default for Own {
    fn default() -> Self {
        Own {
            mode: crate::viewport::display::mode(),
            look: None,
            arnold: false,
        }
    }
}

/// As the program has them now.
fn current() -> Own {
    Own {
        mode: crate::viewport::display::mode(),
        look: camera::looking_through(),
        arnold: crate::live::in_viewer(),
    }
}

/// What was last put in: anything else there was changed from outside a
/// Viewer (a Camera operator's Look through), and goes to the Viewer last
/// used.
static PUT: std::sync::Mutex<Option<Own>> = std::sync::Mutex::new(None);
static FROM_OUTSIDE: std::sync::Mutex<Option<Own>> = std::sync::Mutex::new(None);
/// The Viewer last clicked in (by `slot`), and the one rendering with Arnold.
static ACTIVE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static ARNOLD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

#[derive(Default)]
pub struct Viewer {
    /// Which Viewer: its GPU state (`gpu::ViewerGpus`), and which is active.
    /// 0 for the first.
    pub slot: u64,
    /// Its own mode, camera looked through and render (`Own`).
    pub own: Own,
    camera: camera::Camera,
    drag: Drag,
    /// What the left button is doing for Edit Poly.
    edit_drag: crate::modelling::Drag,
    /// A handle of a Transform or Camera node being dragged.
    gizmo_drag: Option<gizmo::Drag>,
    /// What the right-click menu was opened on.
    menu: menu::Opened,
    /// Isolate: only these, and what is below them, drawn here.
    isolate: Vec<String>,
    /// Frame asked for by the menu: the selection (true) or everything.
    frame_request: Option<bool>,
    /// Painting with a Paint operator selected.
    paint: paint::State,
    groom: groom::State,
    draw_curves: draw_curves::State,
    mask_lines: groom_mask::State,
    /// The Light tool, with one light selected.
    light: light_tool::State,
    /// The Camera tool, with one camera selected.
    cam_tool: camera_tool::State,
    /// Wrap Landmarks' pairs being set (`landmarks`).
    marks: landmarks::State,
    /// Where the left button went down over the Viewer, for a click that picks
    /// a primitive (a drag is not a click).
    press: Option<egui::Pos2>,
    scene: Arc<scene::Scene>,
    cache: scene::GeometryCache,
    /// What the scene was last built for.
    built: Option<(u64, u64, u64, u64, u64)>,
    /// The selection's outlines, and what they were made for (the scene, the
    /// time, the selection): made again only when one of them moves.
    outlined: Option<((u64, u64, u64), Arc<Vec<[glam::Vec3; 2]>>)>,
    generation: u64,
    /// The scene camera looked through last frame.
    looked: Option<String>,
    /// The Viewer's own camera from before it looked through one: back to it
    /// when Perspective is chosen again.
    saved: Option<camera::Camera>,
    /// Looking through a light and navigating: the light follows the
    /// Viewer's camera (its path); the camera is shown until it is let go.
    driving: Option<String>,
    /// The light was moved by navigating this frame.
    drove: bool,
    /// A movie being exported.
    movie: Option<movie::Job>,
    /// Rendered: how the render goes, or why it stopped (until it is chosen
    /// again).
    render_note: Option<String>,
    /// Frames drawn over the last second, for the FPS overlay.
    frames: info::Frames,
    /// The Selection overlay's count, and the revisions it was made at.
    counted: Option<((u64, u64), info::Counted)>,
    /// The snapshots bar is shown (the 📷 at the bottom left; hidden to
    /// start with).
    snaps_shown: bool,
    /// The snapshot shown in place of the scene, by id, while the bar is.
    snap_showing: Option<usize>,
    /// The lights not drawn (the 💡 button; drawn to start with), in the
    /// scene or over a render; not picked then either.
    pub lights_hidden: bool,
    /// What this Viewer shows (its Show menu); what is hidden is not picked.
    pub show: Show,
}

impl Viewer {
    /// Another Viewer, looking where this one looks, in its mode.
    pub fn another(&self, slot: u64) -> Viewer {
        Viewer {
            slot,
            own: Own {
                arnold: false,
                ..self.own.clone()
            },
            camera: self.camera,
            ..Default::default()
        }
    }

    /// Its own mode, camera looked through and render put in place, before it
    /// or its menus are drawn. A change made from outside since (a Camera
    /// operator's Look through) is taken by the Viewer last used; only one
    /// Viewer renders.
    pub fn swap_in(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        let now = current();
        let put = PUT.lock().unwrap().clone();
        if put.as_ref().is_some_and(|p| *p != now) {
            *FROM_OUTSIDE.lock().unwrap() = Some(now);
        }
        if ACTIVE.load(Relaxed) == self.slot {
            if let Some(o) = FROM_OUTSIDE.lock().unwrap().take() {
                self.own = o;
            }
        }
        if self.own.arnold && ARNOLD.load(Relaxed) != self.slot {
            self.own.arnold = false;
        }
        crate::viewport::display::put_mode(self.own.mode);
        camera::look_through(self.own.look.clone());
        crate::live::put_in_viewer(self.own.arnold);
        *PUT.lock().unwrap() = Some(self.own.clone());
    }

    /// What it was changed to while drawn, taken back. Turned to Arnold, it
    /// is the one Viewer that renders.
    pub fn swap_out(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        let now = current();
        if now.arnold && !self.own.arnold {
            ARNOLD.store(self.slot, Relaxed);
        }
        self.own = now;
        *PUT.lock().unwrap() = Some(self.own.clone());
    }

    /// Clicked in: the Viewer a change from outside goes to.
    fn used(&self) {
        ACTIVE.store(self.slot, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, mut input: ViewerInput) {
        let rect = ui.max_rect();
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        // An operator dragged in from the Operators bar: outlined while over
        // the Viewer; let go, it goes into the graph after the selected
        // operator, else after the one shown, its first input wired.
        if response.dnd_hover_payload::<crate::tools::DraggedOperator>().is_some() {
            ui.ctx()
                .layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new(("viewer_drop", self.slot)),
                ))
                .rect_stroke(
                    rect.shrink(2.0),
                    0.0,
                    egui::Stroke::new(2.0, crate::theme::selection()),
                    egui::StrokeKind::Inside,
                );
        }
        if let Some(dropped) = response.dnd_release_payload::<crate::tools::DraggedOperator>() {
            input.graph.add_after_shown(dropped.0.clone());
        }
        if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))) {
            self.used();
        }
        let aspect = rect.width() / rect.height().max(1.0);
        self.follow_look_through();
        self.navigate(ui.ctx(), rect, &input.nav, input.playback);
        self.frame_keys(ui.ctx(), rect, &input);
        self.drive_light(&mut input);

        // Export Movie: the playhead on the movie's next frame, before the
        // scene is built for it. Not while textures are still loading.
        let ppp = ui.ctx().pixels_per_point();
        let pane = [
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        ];
        // The movie is made by the Viewer last used.
        if self.movie.is_none() && ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == self.slot {
            let film = self.looking().map(|(_, _, c)| c.gate_aspect());
            self.movie = movie::Job::start(input.graph, input.playback, pane, film);
        }
        let mut capture = None;
        if let Some(job) = &mut self.movie {
            let ready = crate::viewport::textures::pending() == 0;
            match job.step(input.playback, ready) {
                None => self.movie = None,
                Some(movie::Step::Frame(c)) => capture = Some(c),
                Some(movie::Step::Wait) => {}
            }
            ui.ctx().request_repaint();
        }

        // The scene again only when what it is made from changed.
        // The selected Paint operator's channel, coloured.
        let painting = paint::show(input.graph, self.paint.stroke.as_ref());
        // A groom operator selected with Visualise Mask on: its curves
        // coloured by its mask.
        let masking = self.mask_colours(&input);
        // A Generate Curves or Clump selected, showing what it works from.
        let aux = self.aux_curves(&input);
        let key = (
            input.revision,
            input.playback.time.to_bits(),
            crate::theme::revision()
                ^ crate::viewport::textures::generation().rotate_left(32)
                ^ crate::core::rig::view::revision().rotate_left(16)
                // Attributes shown, and the selection: its wireframe is drawn,
                // and attributes may be shown on it.
                ^ attributes::revision().rotate_left(48)
                ^ input.hierarchy.selection_revision().rotate_left(8),
            input.hierarchy.display_revision,
            // The camera looked through is not drawn.
            crate::viewport::display::key()
                ^ (self.looked.as_deref().map(hash_of).unwrap_or(0) << 8)
                ^ hash_of(&self.isolate.join("\n")).rotate_left(24)
                ^ painting.as_ref().map(|p| p.key).unwrap_or(0).rotate_left(4)
                ^ masking.as_ref().map(|m| m.key).unwrap_or(0).rotate_left(36)
                ^ aux.as_ref().map(|a| a.key).unwrap_or(0).rotate_left(44)
                ^ (self.show.meshes as u64) << 1
                ^ (self.show.bones as u64) << 2
                ^ (self.show.curves as u64) << 3
                ^ (self.show.guides as u64) << 5,
        );
        if self.built != Some(key) {
            self.built = Some(key);
            self.generation = self.generation.wrapping_add(1);
            let inputs = scene::Inputs {
                graph: &*input.graph,
                subnets: input.subnets,
                hierarchy: input.hierarchy,
                time: input.playback.time,
                isolate: &self.isolate,
                paint: painting.as_ref(),
                strands: masking.as_ref(),
                aux: aux.as_ref().filter(|_| self.show.guides),
                show: self.show,
            };
            self.scene = Arc::new(scene::build(&inputs, &mut self.cache, self.generation));
        }

        // Through a camera of the scene, or the Viewer's own.
        let looking = self.looking();
        let (view_proj, eye) = match &looking {
            // A light being moved by navigating: the Viewer's camera, ahead
            // of the light's next cook.
            Some(_) if self.driving.is_some() => (self.camera.view_proj(aspect), self.camera.eye),
            Some((_, world, cam)) => (cam.view_proj(*world, aspect), world.w_axis.truncate()),
            None => (self.camera.view_proj(aspect), self.camera.eye),
        };

        // Edit Poly: picking, manipulators, and the lines they draw.
        let view = crate::core::poly::PickView {
            view_proj,
            size: glam::Vec2::new(rect.width(), rect.height()),
            eye,
        };
        // Q, W, E, R over the Viewer: the selection tools, whatever is
        // selected (and the brush off); B the brush again.
        {
            let over = ui
                .ctx()
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|p| rect.contains(p));
            if over && !ui.ctx().egui_wants_keyboard_input() {
                use crate::core::manip::Tool;
                let keys = ui.ctx().input(|i| {
                    let plain = !i.modifiers.ctrl && !i.modifiers.alt && !i.modifiers.command;
                    [egui::Key::Q, egui::Key::W, egui::Key::E, egui::Key::R, egui::Key::B]
                        .map(|k| plain && i.key_pressed(k))
                });
                for (k, t) in [Tool::Select, Tool::Move, Tool::Rotate, Tool::Scale]
                    .into_iter()
                    .enumerate()
                {
                    if keys[k] {
                        input.tool.tool = t;
                        crate::core::paint::set_brush_on(false);
                    }
                }
                if keys[4] {
                    crate::core::paint::set_brush_on(true);
                }
            }
        }
        let mut overlay = edit::run(
            ui.ctx(),
            rect,
            &view,
            input.graph,
            input.subnets,
            &input.nav,
            input.tool,
            &mut self.edit_drag,
        );
        // Handles of the selected Transform or Camera node.
        {
            let (cursor, held) = ui.ctx().input(|i| (i.pointer.hover_pos(), held(i)));
            let over = cursor.is_some_and(|p| {
                rect.contains(p)
                    && ui
                        .ctx()
                        .layer_id_at(p)
                        .map(|l| l == egui::LayerId::background())
                        .unwrap_or(true)
            });
            let free = over && !input.nav.style.claims_left_button(held);
            // A Paint operator selected: the left button is the brush's.
            let brushing = self.paint(ui.ctx(), rect, &view, &mut input, free, &mut overlay);
            let free = free && !brushing;
            // A Groom Brushes selected: the left button is its brush's.
            let grooming = self.groom(ui.ctx(), rect, &view, &mut input, free);
            let free = free && !grooming;
            // A Draw Curves selected: the left button draws.
            let drawing = self.draw_curves(ui.ctx(), rect, &view, &mut input, free);
            let free = free && !drawing;
            // A light placed by a click: the left button is the Light tool's.
            let placing = self.light_tool(ui.ctx(), rect, &view, &mut input, free);
            let free = free && !placing;
            // Focus Point on, a camera selected: the left button sets its focus.
            let focusing = self.camera_tool(ui.ctx(), rect, &view, &mut input, free);
            let free = free && !focusing;
            // A Wrap Landmarks node selected: the left button sets its pairs.
            let marking = self.landmarks(ui.ctx(), rect, &view, &mut input, free);
            let free = free && !marking;
            // The middle button is the camera's in some styles (Blender's),
            // and with the navigation keys in all.
            let middle_free = over
                && input
                    .nav
                    .style
                    .action(crate::viewport::nav::Held {
                        mmb: true,
                        lmb: false,
                        rmb: false,
                        ..held
                    })
                    .is_none();
            let g = gizmo::run(
                ui.ctx(),
                rect,
                &view,
                input.graph,
                input.tool,
                &mut self.gizmo_drag,
                free,
                middle_free,
                input.hierarchy.selected_prims(),
                input.subnets,
            );
            overlay.top.extend(g.top);
            self.pick_prims(ui.ctx(), rect, &view, &mut input, free, &mut overlay);
            self.context_menu(&response, rect, &view, &mut input);
        }

        let size = pane;
        // For the Image Viewer, rendering a scene with no camera.
        let (world, fov) = self.look_at(&looking, aspect);
        crate::live::put_viewer_look(world, fov);
        let live = self.rendered(ui.ctx(), &input, &looking, aspect, pane);
        // A snapshot chosen in the bar, else the render.
        let still = self
            .snaps_shown
            .then(|| {
                xms_image::Snaps::shared()
                    .lock()
                    .ok()?
                    .get(self.snap_showing)
                    .map(|s| s.image.clone())
            })
            .flatten();
        let rendering = live.is_some();
        // The lights' shapes, unless the button hides them: in the scene, or
        // over the render
        if !self.lights_hidden {
            if rendering || still.is_some() {
                overlay.top.extend_from_slice(&self.scene.light_lines);
            } else {
                overlay.depth.extend_from_slice(&self.scene.light_lines);
            }
        }
        let background = match (still, live) {
            (Some(image), _) => Some(gpu::Background::Still(image)),
            (None, live) => live.map(gpu::Background::Live),
        };
        // The movie's frame through the same camera, at its own aspect.
        if let Some(c) = &mut capture {
            let a = c.size[0] as f32 / c.size[1].max(1) as f32;
            c.view_proj = match &looking {
                Some((_, world, cam)) => cam.view_proj(*world, a),
                None => self.camera.view_proj(a),
            };
        }
        // Points coloured by an attribute shown, as Edit Poly's dots are drawn.
        overlay.points.extend_from_slice(&self.scene.dots);
        let frame = gpu::Frame {
            slot: self.slot,
            capture,
            view_proj,
            eye,
            size,
            clear: scene::linear(crate::theme::viewport_bg()),
            scene: self.scene.clone(),
            overlay,
            display: crate::colour::view(crate::colour::Pane::Viewer),
            background,
        };
        ui.painter().add(eframe::egui_wgpu::Callback::new_paint_callback(
            rect,
            gpu::ViewerPaint(frame),
        ));
        if info::shown().origin {
            self.origin_label(ui, rect, view_proj);
        }
        self.draw_camera_tool(ui, rect, view_proj);
        self.draw_landmarks(ui, rect);
        let labels_note = attributes::draw_labels(
            ui,
            rect,
            view_proj,
            eye,
            &self.scene.labels,
            self.scene.occluders.as_deref(),
        );
        if let Some((path, _, cam)) = &looking {
            gate(ui, rect, &path, cam);
        }
        let bar = self.snaps_bar(ui.ctx(), rect);
        // Attributes, at the top left under the Viewer's bar: the names of
        // the attributes of the prims shown, made only while its menu is open.
        let mut all = input.hierarchy.show_all_geometry;
        let under_attributes = attributes::button(ui.ctx(), rect, self.slot, &mut all, || {
            let subnets = input.subnets;
            let eval =
                |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, template: &[crate::ice::Reference]| {
                    subnets
                        .get(sid)
                        .map(|sg| sg.evaluate(mesh, template))
                        .unwrap_or_else(|| mesh.clone())
                };
            let mut names: Vec<String> = match input.graph.evaluate_for_viewport_packed(&eval) {
                Some(crate::types::EvalResult::Named(prims)) => prims
                    .iter()
                    .filter_map(|p| p.geo.as_deref())
                    .flat_map(|g| {
                        crate::core::geo::Context::ALL
                            .into_iter()
                            .flat_map(move |c| g.attrs(c).map(|(n, _)| n.to_string()))
                    })
                    .collect(),
                _ => vec![],
            };
            names.sort();
            names.dedup();
            names
        });
        input.hierarchy.set_show_all_geometry(all);
        // The lights drawn or not.
        let under_attributes = self.lights_button(ui.ctx(), rect, under_attributes);
        // The brush's tools under it, while a Paint operator is selected.
        paint::toolbar(ui.ctx(), rect, self.slot, under_attributes, input.graph);
        // The Light tool's, while one light is selected.
        light_tool::toolbar(
            ui.ctx(),
            rect,
            self.slot,
            under_attributes,
            self.light.on,
            self.light.path.as_deref(),
        );
        // The Camera tool's, while one camera is selected.
        camera_tool::toolbar(
            ui.ctx(),
            rect,
            self.slot,
            under_attributes,
            self.cam_tool.on,
            self.cam_tool.path.as_deref(),
        );
        // How the render goes (or why it stopped), else what the triangle
        // budget drew as boxes, at the bottom left, over the snapshots bar.
        let note = self
            .render_note
            .clone()
            .or_else(|| match (&self.scene.notice, labels_note) {
                (Some(n), Some(l)) => Some(format!("{n}\n{l}")),
                (n, l) => n.clone().or(l),
            });
        if let Some(text) = &note {
            let painter = ui.painter_at(rect);
            let galley = painter.layout(
                text.clone(),
                egui::FontId::proportional(11.5),
                egui::Color32::from_gray(235),
                (rect.width() - 24.0).max(80.0),
            );
            let at = egui::pos2(rect.min.x + 10.0, bar - 10.0 - galley.size().y);
            painter.rect_filled(
                egui::Rect::from_min_size(at, galley.size()).expand(5.0),
                3.0,
                egui::Color32::from_black_alpha(150),
            );
            painter.galley(at, galley, egui::Color32::from_gray(235));
        }
        // Overlay info at the top right (File > Settings > Viewer > Overlays),
        // read again twice a second.
        let shown = info::shown();
        if shown.any() {
            let fps = self.frames.tick();
            let ms = ui.input(|i| i.unstable_dt) * 1000.0;
            let frame = input.graph.frame();
            let camera = shown.camera.then(|| match &looking {
                Some((path, _, cam)) => format!(
                    "{}  {:.0} mm  {:.1} x {:.1}  frame {frame}",
                    path.rsplit('/').next().unwrap_or(path),
                    cam.focal_length,
                    cam.horizontal_aperture,
                    cam.vertical_aperture
                ),
                None => format!("Perspective  {:.0}° fov  frame {frame}", self.camera.fov.to_degrees()),
            });
            // Counted again only when the scene or the selection changed.
            let selection = shown.selection.then(|| {
                let key = (input.revision, input.hierarchy.selection_revision());
                match self.counted {
                    Some((k, c)) if k == key => c,
                    _ => {
                        let subnets = input.subnets;
                        let eval = |sid: crate::types::IceGraphId,
                                    mesh: &crate::core::geo::Geo,
                                    template: &[crate::ice::Reference]| {
                            subnets
                                .get(sid)
                                .map(|sg| sg.evaluate(mesh, template))
                                .unwrap_or_else(|| mesh.clone())
                        };
                        let c = match input.graph.evaluate_for_viewport_packed(&eval) {
                            Some(crate::types::EvalResult::Named(prims)) => {
                                info::count(&prims, input.hierarchy.selected_prims())
                            }
                            _ => info::Counted::default(),
                        };
                        self.counted = Some((key, c));
                        c
                    }
                }
            });
            let render = (shown.render && crate::live::in_viewer())
                .then(|| crate::live::with(|s| s.as_ref().map(|s| (s.status(), s.elapsed()))))
                .flatten();
            let facts = info::Facts {
                camera,
                selection,
                render,
            };
            info::draw(ui, rect, &info::lines(shown, fps, ms, &facts));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    /// A click on a primitive selects it in the Scene Explorer (Shift adds,
    /// Ctrl takes away, a click on nothing clears); a box dragged selects what
    /// it touches (the same). The selected primitives are
    /// outlined by their bounds. Not while an Edit Poly node is selected, whose
    /// clicks and boxes pick components, nor on a handle.
    /// The square button under the Attributes one: the lights drawn, in the
    /// scene or over a render (on to start with). Where it ends.
    fn lights_button(&mut self, ctx: &egui::Context, rect: egui::Rect, top: f32) -> f32 {
        let shown = egui::Area::new(egui::Id::new(("viewer_lights_drawn", self.slot)))
            .order(egui::Order::Background)
            .fixed_pos(egui::pos2(rect.min.x + 10.0, top + GAP))
            .constrain_to(rect)
            .show(ctx, |ui| {
                // As the A: its grey painted inside the square, the edge
                // within it (a frame's stroke drew outside: 2 px bigger)
                let bg = ui.painter().add(egui::Shape::Noop);
                let square = egui::Frame::NONE
                    .inner_margin(3.0)
                    .show(ui, |ui| {
                        let b = egui::Button::new(crate::icons::LIGHTBULB).selected(!self.lights_hidden);
                        let hint = if self.lights_hidden {
                            "Draw the lights, in the scene and over a render, to see and pick them"
                        } else {
                            "Lights drawn: click to hide them (they can't be picked then)"
                        };
                        if square_button(ui, b).on_hover_text(hint).clicked() {
                            self.lights_hidden = !self.lights_hidden;
                        }
                    })
                    .response
                    .rect;
                ui.painter().set(bg, attributes::square_backdrop(square));
                square
            });
        shown.inner.max.y
    }

    fn pick_prims(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        view: &crate::core::poly::PickView,
        input: &mut ViewerInput,
        free: bool,
        overlay: &mut edit::Overlay,
    ) {
        let editing = input
            .graph
            .selected_node
            .and_then(|id| input.graph.nodes.iter().find(|n| n.id == id))
            .is_some_and(|n| matches!(n.node_type, crate::types::NodeType::EditPoly { .. }));
        let (pressed, released, down, pos, ctrl, shift) = ctx.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_released(egui::PointerButton::Primary),
                i.pointer.button_down(egui::PointerButton::Primary),
                i.pointer.latest_pos(),
                i.modifiers.ctrl || i.modifiers.mac_cmd,
                i.modifiers.shift,
            )
        });
        if pressed {
            self.press = if free && !editing && input.tool.hot.is_none() && self.gizmo_drag.is_none() {
                pos
            } else {
                None
            };
        }
        let subnets = input.subnets;
        let eval = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, template: &[crate::ice::Reference]| {
            subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, template))
                .unwrap_or_else(|| mesh.clone())
        };
        let mut prims = match input.graph.evaluate_for_viewport_packed(&eval) {
            Some(crate::types::EvalResult::Named(p)) => p,
            _ => vec![],
        };
        // Lights not drawn are not picked, nor what the Show menu hides.
        if self.lights_hidden {
            prims.retain(|p| p.light.is_none());
        }
        prims.retain(|p| p.light.is_some() || self.show.prim(p));
        let origin = Vec2::new(rect.min.x, rect.min.y);
        let boxed = |start: egui::Pos2, end: egui::Pos2| start.distance(end) > 4.0;
        if let (Some(start), Some(now), true) = (self.press, pos, down) {
            if boxed(start, now) {
                edit::draw_marquee(ctx, rect, egui::Rect::from_two_pos(start, now));
                ctx.request_repaint();
            }
        }
        if released {
            if let (Some(start), Some(end)) = (self.press.take(), pos) {
                if boxed(start, end) {
                    let at = |p: egui::Pos2| Vec2::new(p.x, p.y) - origin;
                    let mut paths = pick::prims_in_rect(view, at(start), at(end), &prims, &self.scene.standins);
                    // As the Selection bar's Pick has it: models, or tops.
                    let mode = input.hierarchy.pick;
                    if mode != crate::types::PickMode::Prim {
                        let mut seen = std::collections::HashSet::new();
                        paths = paths
                            .iter()
                            .map(|p| mode.picked(p, &prims))
                            .filter(|p| seen.insert(p.clone()))
                            .collect();
                    }
                    input.hierarchy.select_boxed(paths, shift, ctrl);
                    select_makers(input, &prims);
                    ctx.request_repaint();
                } else if free {
                    match pick::prim_at_drawn(view, Vec2::new(end.x, end.y) - origin, &prims, &self.scene.standins) {
                        Some(path) => {
                            let path = input.hierarchy.pick.picked(&path, &prims);
                            // Shift adds, Ctrl takes away (as Houdini, Maya, XSI).
                            let has = input.hierarchy.selected_paths().contains(&path);
                            if shift || ctrl {
                                if has == ctrl {
                                    input.hierarchy.click(&path, true, false, &[]);
                                }
                            } else {
                                input.hierarchy.click(&path, false, false, &[]);
                            }
                        }
                        None => {
                            if !ctrl && !shift {
                                input.hierarchy.clear_selection()
                            }
                        }
                    }
                    select_makers(input, &prims);
                    ctx.request_repaint();
                }
            }
        }
        if input.hierarchy.selected_paths().is_empty() {
            return;
        }
        let made_for = (
            input.revision,
            input.playback.time.to_bits(),
            input.hierarchy.selection_revision(),
        );
        let outlines = match &self.outlined {
            Some((k, lines)) if *k == made_for => lines.clone(),
            _ => {
                let lines = Arc::new(Self::outline(&prims, input.hierarchy.selected_set()));
                self.outlined = Some((made_for, lines.clone()));
                lines
            }
        };
        // The Viewer's selection colour; the boxes hidden by what is in front.
        let [r, g, b] = edit::selection();
        let c = edit::colour(r, g, b, 1.0);
        for [a, b] in outlines.iter() {
            edit::line(&mut overlay.depth, *a, *b, c);
        }
        // Lights and cameras: their own lines, in the selection's colour.
        for [a, b] in pick::selected_glyphs(&prims, input.hierarchy.selected_set()) {
            edit::line(&mut overlay.top, a, b, c);
        }
    }

    /// The lines outlining the selected prims' boxes.
    fn outline(prims: &[crate::types::Prim], selected: &std::collections::HashSet<String>) -> Vec<[glam::Vec3; 2]> {
        let mut out = vec![];
        for (lo, hi) in pick::selected_bounds(prims, selected) {
            let p = |x: f32, y: f32, z: f32| glam::Vec3::new(x, y, z);
            let corners = [
                p(lo.x, lo.y, lo.z),
                p(hi.x, lo.y, lo.z),
                p(hi.x, hi.y, lo.z),
                p(lo.x, hi.y, lo.z),
                p(lo.x, lo.y, hi.z),
                p(hi.x, lo.y, hi.z),
                p(hi.x, hi.y, hi.z),
                p(lo.x, hi.y, hi.z),
            ];
            for (a, b) in [
                (0, 1),
                (1, 2),
                (2, 3),
                (3, 0),
                (4, 5),
                (5, 6),
                (6, 7),
                (7, 4),
                (0, 4),
                (1, 5),
                (2, 6),
                (3, 7),
            ] {
                out.push([corners[a], corners[b]]);
            }
        }
        out
    }

    /// The 📷 at the bottom left, and while it is on the snapshots bar beside
    /// it: the program's snapshots (the Image Viewer's too), Snap keeping the
    /// render in the Viewer. Where its top is.
    fn snaps_bar(&mut self, ctx: &egui::Context, rect: egui::Rect) -> f32 {
        let shown = egui::Area::new(egui::Id::new(("viewer_snaps", self.slot)))
            .order(egui::Order::Background)
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(egui::pos2(rect.min.x + 10.0, rect.max.y - 8.0))
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                egui::Frame::NONE
                    .fill(crate::theme::c(90, 90, 90).gamma_multiply(0.92))
                    .stroke(egui::Stroke::new(1.0_f32, crate::theme::c(70, 70, 70)))
                    .corner_radius(4.0)
                    .inner_margin(3.0)
                    .show(ui, |ui| {
                        // Open: half the Viewer's width, whatever it shows (its
                        // slider sizes from the width left, which then held
                        // last frame's size and moved with the label)
                        if self.snaps_shown {
                            let w = (rect.width() * 0.5 - 6.0).max(120.0);
                            ui.set_min_width(w);
                            ui.set_max_width(w);
                        }
                        ui.horizontal(|ui| {
                            ui.toggle_value(&mut self.snaps_shown, crate::icons::CAMERA)
                                .on_hover_text(
                                    "Snapshots: keep the render here, and show any snapshot (the Image Viewer's too)",
                                );
                            if !self.snaps_shown {
                                return;
                            }
                            ui.separator();
                            // Snap: what Arnold rendered in the Viewer so far.
                            let rendering = crate::live::in_viewer()
                                && crate::live::with(|l| l.as_ref().is_some_and(|l| l.rendering()));
                            let active = rendering.then_some(|| {
                                let layers =
                                    crate::live::with(|l| l.as_ref().map(|l| l.pixels().layers())).unwrap_or_default();
                                (
                                    Arc::new(crate::image_viewer::image_of(&layers)),
                                    "Viewer, Arnold".to_string(),
                                )
                            });
                            xms_image::view::snapshots_bar(
                                ui,
                                "viewer_snaps",
                                &xms_image::Snaps::shared(),
                                &mut self.snap_showing,
                                "Viewer",
                                active,
                            );
                        });
                    });
            });
        shown.response.rect.top()
    }

    /// Rendered (Viewer > Arnold): the program's live render through this
    /// view (started, else taken from the Image Viewer, if it is not
    /// already), in IPR, sent each change and each move; its pixels to show.
    fn rendered(
        &mut self,
        ctx: &egui::Context,
        input: &ViewerInput,
        looking: &Option<(String, glam::Mat4, crate::core::camera::Camera)>,
        aspect: f32,
        size: [u32; 2],
    ) -> Option<Arc<xms_render::Pixels>> {
        if !crate::live::in_viewer() {
            // Why it stopped stays, until Arnold is chosen again; how it went
            // goes.
            if !self.render_note.as_ref().is_some_and(|n| n.starts_with(STOPPED)) {
                self.render_note = None;
            }
            return None;
        }
        self.render_note = None;
        // Every stage read whole first, render meshes and all: the Viewer
        // draws meanwhile, and looks again.
        if let Err(why) = crate::usd_scene::ready_to_render() {
            self.render_note = Some(format!("{why}: the render starts when it is read"));
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return None;
        }
        let (world, fov) = self.look_at(looking, aspect);
        let frame = input.graph.frame();
        let key = (input.revision, frame.to_bits());
        let scene = || crate::live::scene(input.graph, input.subnets);
        let with = crate::live::viewer_renderer();
        let shot = || {
            let prims = crate::live::with_viewport_settings(scene()?, &with);
            let motion = crate::live::motion(input.graph, input.subnets, frame, &prims);
            Some((prims, motion))
        };
        let done = crate::live::with(|s| -> Result<(Arc<xms_render::Pixels>, String), String> {
            let name = crate::live::viewer_renderer();
            let renderer = crate::live::renderer_for(&name).ok_or_else(|| {
                crate::live::why_not(&name).unwrap_or_else(|| format!("{name} does not render live in Imago"))
            })?;
            let s = crate::live::session_for(s, &renderer)?;
            if s.rendering() && s.in_viewer() {
                if let Some(why) = s.update(&input.graph.scene, key, frame, shot) {
                    return Err(why);
                }
                s.look(world, fov, size);
            } else {
                let (prims, motion) = shot().ok_or("The view flag shows no scene")?;
                let view = crate::live::view(&input.graph.scene, world, fov, size);
                s.render(prims, motion, &input.graph.scene, key, frame, true, Some(view))?;
            }
            Ok((s.pixels().clone(), s.status()))
        });
        // Buckets come in on Arnold's threads.
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        match done {
            Ok((pixels, status)) => {
                self.render_note = Some(format!("{} {status}", label(&crate::live::viewer_renderer())));
                Some(pixels)
            }
            // Back to drawing, rather than trying again each frame.
            Err(why) => {
                crate::live::set_in_viewer(false);
                self.render_note = Some(format!("{STOPPED}{why}"));
                None
            }
        }
    }

    /// The camera of the scene looked through, as the scene has it now.
    /// Where the camera is, looking down -Z, without the scale a camera of
    /// the scene may have, and its vertical field of view.
    fn look_at(
        &self,
        looking: &Option<(String, glam::Mat4, crate::core::camera::Camera)>,
        aspect: f32,
    ) -> (glam::Mat4, f32) {
        match looking {
            Some((_, w, cam)) => {
                let (eye, forward, up, _) = crate::core::camera::frame(*w);
                (glam::Mat4::look_to_rh(eye, forward, up).inverse(), cam.fov(aspect))
            }
            None => (
                glam::Mat4::look_at_rh(self.camera.eye, self.camera.target, glam::Vec3::Y).inverse(),
                self.camera.fov,
            ),
        }
    }

    fn looking(&self) -> Option<(String, glam::Mat4, crate::core::camera::Camera)> {
        let path = camera::looking_through()?;
        self.scene.cameras.iter().find(|c| c.0 == path).cloned()
    }

    /// Choosing a camera keeps the Viewer's own; choosing Perspective again
    /// gives it back as it was.
    fn follow_look_through(&mut self) {
        let now = camera::looking_through();
        if now == self.looked {
            return;
        }
        self.driving = None;
        match (&self.looked, &now) {
            (None, Some(_)) => self.saved = Some(self.camera),
            (Some(_), None) => {
                if let Some(c) = self.saved.take() {
                    self.camera = c;
                }
            }
            _ => {}
        }
        self.looked = now;
    }

    /// Navigating or framing leaves the camera looked through: the Viewer's own
    /// takes its place, where it was, its field of view and its focus distance
    /// (or five metres) to turn about.
    /// Through a light, it is not left: the Viewer's camera takes the light's
    /// place and the light follows it (`drive_light`).
    fn leave_camera(&mut self, aspect: f32) {
        let Some((path, world, cam)) = self.looking() else {
            return;
        };
        // A light, or a camera Lock View holds: navigating moves it
        let light = self.scene.lights_seen.contains(&path) || self.camera_locked(&path);
        if light && self.driving.as_deref() == Some(path.as_str()) {
            self.drove = true;
            return;
        }
        let (at, forward, _, unit) = crate::core::camera::frame(world);
        let dist = if cam.focus_distance > 0.0 {
            cam.focus_distance * unit
        } else {
            5.0
        };
        self.camera = camera::Camera {
            eye: at,
            target: at + forward * dist,
            fov: cam.fov(aspect),
        };
        if light {
            self.driving = Some(path);
            self.drove = true;
            return;
        }
        camera::look_through(None);
        self.looked = None;
        self.saved = None;
    }

    /// The light looked through, moved where navigating put the Viewer's
    /// camera, aimed along it.
    fn drive_light(&mut self, input: &mut ViewerInput) {
        if !std::mem::take(&mut self.drove) {
            // Let go: the light as cooked is shown again.
            if !self.drag.active {
                self.driving = None;
            }
            return;
        }
        let Some(path) = self.driving.clone() else { return };
        let places = gizmo::scene_places(input.graph, input.subnets, std::slice::from_ref(&path));
        let Some(place) = places.first() else { return };
        let (eye, target) = (self.camera.eye, self.camera.target);
        light_tool::place_light(input, &path, place, eye, light_tool::aim(eye, target));
    }

    /// "0,0,0" at the origin, while it is inside the Viewer.
    fn origin_label(&self, ui: &egui::Ui, rect: egui::Rect, view_proj: glam::Mat4) {
        let p = view_proj * glam::Vec4::new(0.0, 0.0, 0.0, 1.0);
        if p.w <= 0.0 {
            return;
        }
        let at = egui::pos2(
            rect.min.x + (p.x / p.w * 0.5 + 0.5) * rect.width(),
            rect.min.y + (0.5 - p.y / p.w * 0.5) * rect.height(),
        );
        if !rect.shrink(12.0).contains(at) {
            return;
        }
        let painter = ui.painter_at(rect);
        let galley = painter.layout_no_wrap("0,0,0".into(), egui::FontId::proportional(10.0), egui::Color32::WHITE);
        let frame = egui::Rect::from_min_size(at, galley.size() + egui::vec2(8.0, 8.0));
        painter.rect_filled(frame, 0.0, egui::Color32::from_rgba_premultiplied(0, 0, 0, 180));
        painter.galley(at + egui::vec2(4.0, 4.0), galley, egui::Color32::WHITE);
    }

    /// F, G, Z or . frames the selection (an Edit Poly node's selected
    /// elements, or its whole mesh); A or H frames everything shown. Keys from
    /// Maya, Houdini, Max, Blender and Modo. The pointer has to be over the
    /// Viewer.
    fn frame_keys(&mut self, ctx: &egui::Context, rect: egui::Rect, input: &ViewerInput) {
        use glam::Vec3;
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        // D over the Viewer: Settings at its Viewer page.
        let settings = ctx.input(|i| {
            i.key_pressed(egui::Key::D)
                && i.modifiers.is_none()
                && i.pointer.hover_pos().is_some_and(|p| rect.contains(p))
        });
        if settings {
            crate::settings::open(ctx, crate::settings::Page::Viewer);
        }
        let (selection, all, held, pointer) = ctx.input(|i| {
            let k = |key| i.key_pressed(key);
            (
                k(egui::Key::F) || k(egui::Key::G) || k(egui::Key::Z) || k(egui::Key::Period),
                k(egui::Key::A) || k(egui::Key::H),
                i.modifiers.ctrl
                    || i.modifiers.alt
                    || i.modifiers.mac_cmd
                    || i.key_down(egui::Key::Space)
                    || i.key_down(egui::Key::S),
                i.pointer.hover_pos(),
            )
        });
        // Frame Selected or Frame All from the right-click menu.
        let (selection, all, held, pointer) = match self.frame_request.take() {
            Some(sel) => (sel, !sel, false, Some(rect.center())),
            None => (selection, all, held, pointer),
        };
        if !(selection || all) || held || !pointer.is_some_and(|p| rect.contains(p)) {
            return;
        }

        let subnets = input.subnets;
        let eval = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, template: &[crate::ice::Reference]| {
            subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, template))
                .unwrap_or_else(|| mesh.clone())
        };
        let mut target: Option<(Vec3, f32)> = None;
        if let Some(stage) = crate::modelling::stage(input.graph, &eval) {
            if selection {
                let picked = stage.selection.vertex_set(&stage.mesh);
                target = camera::bounds_of(
                    stage
                        .mesh
                        .verts
                        .iter()
                        .enumerate()
                        .filter(|(v, _)| picked[*v])
                        .map(|(_, p)| *p),
                );
                // One vertex has no size: show its surroundings.
                if let Some((_, r)) = &mut target {
                    let whole = camera::bounds_of(stage.mesh.verts.iter().copied())
                        .map(|b| b.1)
                        .unwrap_or(1.0);
                    *r = r.max(whole * 0.08);
                }
            }
            if target.is_none() {
                target = camera::bounds_of(stage.mesh.verts.iter().copied());
            }
        }
        // The prims selected (and those below them), by their boxes.
        let selected = input.hierarchy.selected_set();
        if target.is_none() && selection && !selected.is_empty() {
            if let Some(crate::types::EvalResult::Named(prims)) = input.graph.evaluate_for_viewport_packed(&eval) {
                let mut points: Vec<Vec3> = vec![];
                let picked = prims
                    .iter()
                    .filter(|p| attributes::in_scope(attributes::Scope::Selected, &p.path, selected));
                for p in picked {
                    match crate::viewport::bounds::world_bounds(p) {
                        Some((lo, hi)) => points.extend([lo, hi]),
                        // A light or a camera: its drawn shape; else where it is.
                        None => {
                            let lines = pick::glyph_lines(p);
                            if lines.is_empty() {
                                points.extend(p.place.matrices().iter().map(|m| m.w_axis.truncate()));
                            } else {
                                points.extend(lines.iter().flatten().copied());
                            }
                        }
                    }
                }
                target = camera::bounds_of(points.into_iter()).map(|(c, r)| (c, r.max(0.5)));
            }
        }
        if target.is_none() {
            let mut points: Vec<Vec3> = vec![];
            match input.graph.evaluate_for_viewport_packed(&eval) {
                // Primitives by their boxes: instanced copies are not made
                // into one mesh just to be measured.
                Some(crate::types::EvalResult::Named(prims)) => {
                    for (lo, hi) in prims.iter().filter_map(crate::viewport::bounds::world_bounds) {
                        points.extend([lo, hi]);
                    }
                    // Volumes: their boxes (they have no mesh)
                    for p in prims.iter().filter(|p| p.volume.is_some()) {
                        points.extend(pick::glyph_lines(p).iter().flatten().copied());
                    }
                }
                Some(other) => {
                    let mesh = other.shared_mesh();
                    points.extend(mesh.vertices.iter().map(|v| Vec3::from_array(*v)));
                    points.extend(mesh.points.iter().map(|v| Vec3::from_array(*v)));
                    points.extend(mesh.curve_points.iter().map(|v| Vec3::from_array(*v)));
                }
                None => {}
            }
            for clip in input.graph.display_clips() {
                points.extend(
                    clip.world_pose(clip.index_at(input.playback.time))
                        .iter()
                        .map(|m| m.w_axis.truncate()),
                );
            }
            target = camera::bounds_of(points.into_iter());
        }
        let Some((centre, radius)) = target else { return };
        self.leave_camera(rect.width() / rect.height().max(1.0));
        let dir = self.camera.eye - self.camera.target;
        self.camera.eye = camera::frame_position(
            centre,
            radius,
            dir,
            self.camera.fov,
            rect.width() / rect.height().max(1.0),
        );
        self.camera.target = centre;
        ctx.request_repaint();
    }

    /// Orbit, pan and zoom, with the keys and buttons of the navigation style.
    fn navigate(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        nav: &NavSettings,
        playback: &mut crate::timeline::Playback,
    ) {
        let typing = ctx.egui_wants_keyboard_input();
        let (mut h, pressed, delta, wheel, pointer, space_down, space_up) = ctx.input(|i| {
            (
                held(i),
                i.pointer.any_pressed(),
                i.pointer.delta(),
                wheel_points(i),
                i.pointer.hover_pos(),
                i.key_pressed(egui::Key::Space),
                i.key_released(egui::Key::Space),
            )
        });
        if typing {
            h.space = false;
            h.s = false;
        }

        // Houdini style: Space navigates while held, and plays on a tap.
        if nav.style == NavStyle::Houdini && !typing {
            if space_down {
                self.drag.space_used = false;
            }
            if h.space && (h.lmb || h.mmb || h.rmb) {
                self.drag.space_used = true;
            }
            if space_up && !self.drag.space_used {
                playback.playing = !playback.playing;
            }
        }

        // Over the Viewer itself, not a window or menu above it.
        let over = pointer.is_some_and(|p| {
            rect.contains(p)
                && ctx
                    .layer_id_at(p)
                    .map(|l| l == egui::LayerId::background())
                    .unwrap_or(true)
        });

        // A drag belongs to the camera only if it began in the Viewer.
        if pressed && !(h.lmb && h.mmb && self.drag.active) {
            self.drag.active = over;
        }
        if !(h.lmb || h.mmb || h.rmb) {
            self.drag.active = false;
        }

        let mut d = Vec2::new(delta.x, delta.y);
        // A jump this size is the cursor being placed, not dragged.
        if d.length() > 400.0 {
            d = Vec2::ZERO;
        }
        let action = if self.drag.active { nav.style.action(h) } else { None };
        if action.is_some() || (wheel != 0.0 && over) {
            self.leave_camera(rect.width() / rect.height().max(1.0));
        }
        match action {
            Some(NavAction::Orbit) => self.camera.orbit(d),
            Some(NavAction::Pan) => self.camera.pan(d, nav.style.pan_sign()),
            Some(NavAction::Zoom) => self.camera.zoom(nav.zoom(d) * 0.01),
            None => {}
        }
        // egui gives the wheel in points, 50 a notch.
        if wheel != 0.0 && over {
            self.camera.zoom(wheel / 50.0 * 0.12);
        }
        if action.is_some() {
            ctx.request_repaint();
        }
    }
}

fn hash_of(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Looking through a camera: what is outside its gate darkened, the gate's
/// edge, and the camera's name at the top, in the middle.
fn gate(ui: &egui::Ui, rect: egui::Rect, path: &str, cam: &crate::core::camera::Camera) {
    let (w, h) = cam.gate_in_view(rect.width() / rect.height().max(1.0));
    let g = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width() * w, rect.height() * h));
    let painter = ui.painter_at(rect);
    let shade = egui::Color32::from_black_alpha(120);
    if g.left() > rect.left() + 0.5 {
        painter.rect_filled(
            egui::Rect::from_min_max(rect.min, egui::pos2(g.left(), rect.bottom())),
            0.0,
            shade,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(g.right(), rect.top()), rect.max),
            0.0,
            shade,
        );
    }
    if g.top() > rect.top() + 0.5 {
        painter.rect_filled(
            egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), g.top())),
            0.0,
            shade,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(rect.left(), g.bottom()), rect.max),
            0.0,
            shade,
        );
    }
    painter.rect_stroke(
        g.shrink(0.5),
        0.0,
        egui::Stroke::new(1.0, egui::Color32::from_gray(190)),
        egui::StrokeKind::Inside,
    );
    let name = path.rsplit('/').next().unwrap_or(path);
    painter.text(
        g.center_top() + egui::vec2(0.0, 10.0),
        egui::Align2::CENTER_TOP,
        format!("{} {name}", crate::icons::VIDEO_CAMERA),
        egui::FontId::proportional(15.0),
        egui::Color32::from_gray(230),
    );
}

/// The wheel this frame, in points as egui counted them before 0.33 (50 a
/// notch), straight from its events: not eased over the frames after, so a
/// notch zooms by the same step at once.
fn wheel_points(i: &egui::InputState) -> f32 {
    i.events
        .iter()
        .map(|e| match e {
            egui::Event::MouseWheel { unit, delta, .. } => match unit {
                egui::MouseWheelUnit::Point => delta.y,
                egui::MouseWheelUnit::Line => delta.y * 50.0,
                egui::MouseWheelUnit::Page => delta.y * i.viewport_rect().height(),
            },
            _ => 0.0,
        })
        .sum()
}

/// The Viewer's square buttons down its left (Attributes, lights): one size.
pub const SQUARE: egui::Vec2 = egui::vec2(22.0, 22.0);

/// The gap between them.
pub const GAP: f32 = 4.0;

/// `b` as one of those squares: exactly `SQUARE`, its padding taken off so
/// a wide glyph doesn't widen it.
pub fn square_button(ui: &mut egui::Ui, b: egui::Button) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::Vec2::ZERO;
        ui.add_sized(SQUARE, b.min_size(SQUARE))
    })
    .inner
}

/// The operators that made the prims selected in the Viewer (a Load USD for
/// a stage's prim, a light, a camera, a shape), selected in the Node Graph too,
/// so both agree. Prims no operator is known to have made leave the Node
/// Graph's selection as it is, and so does an operator with a Viewer tool of
/// its own selected (Paint Attribute, Edit Poly, UV Edit, Wrap): picking prims
/// does not take the tool away.
fn select_makers(input: &mut ViewerInput, prims: &[crate::types::Prim]) {
    use crate::types::NodeType;
    let Some(view) = input.graph.view_flag else {
        return;
    };
    let tool = input
        .graph
        .selected_node
        .and_then(|id| input.graph.nodes.iter().find(|n| n.id == id))
        .is_some_and(|n| {
            crate::core::groom_stack::brushes(&n.node_type).is_some()
                || groom::ice_layer(input, n).is_some()
                || matches!(
                    n.node_type,
                    NodeType::PaintAttribute { .. }
                        | NodeType::EditPoly { .. }
                        | NodeType::UvEdit { .. }
                        | NodeType::Wrap { .. }
                )
        });
    if tool {
        return;
    }
    let paths = input.hierarchy.selected_paths();
    if paths.len() > 64 {
        return;
    }
    let mut ids: Vec<crate::types::NodeId> = vec![];
    for p in paths {
        // A stage's prim (a group of it too): its tree.
        let tree = prims
            .iter()
            .find(|q| &q.path == p)
            .and_then(|q| q.stage.clone())
            .or_else(|| {
                prims
                    .iter()
                    .filter_map(|q| q.stage.as_ref())
                    .find(|t| t.nodes.iter().any(|n| &n.path == p))
                    .cloned()
            });
        if let Some(id) = crate::prim_inspector::maker(input.graph, view, p, tree.as_deref()) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    if let Some(last) = ids.last().copied() {
        input.graph.selected_node = Some(last);
        input.graph.selected_nodes = ids;
        input.graph.selected_connection = None;
    }
}
