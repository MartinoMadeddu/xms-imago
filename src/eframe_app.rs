//! The program's shell: a window run by eframe, the interface drawn with egui,
//! and the Viewer's 3D view on wgpu (`crate::viewer`).

use std::time::{Duration, Instant};

use crate::app::AppState;
use crate::{modelling, theme, viewport};

/// Multisampling of the interface's pass; the Viewer's picture is laid into it,
/// so its pipeline has to match.
const EGUI_SAMPLES: u16 = 4;

/// The program under eframe.
pub struct ImagoApp {
    app: AppState,
    poly_tool: modelling::PolyTool,
    nav_settings: viewport::nav::NavSettings,
    viewer: crate::viewer::Viewer,
    /// The graph's content hash last seen (revision tracking).
    last_hash: Option<u64>,
    /// The revision the Operator Stack and Scene Explorer were last built at.
    seen_scene: u64,
    /// The operators selected, as last seen (`select_made_prims`)
    seen_nodes: Vec<crate::types::NodeId>,
    /// When the last frame was drawn, for the timeline's step.
    last_frame: Instant,
    /// Closing was agreed to: let the window close.
    closing: bool,
    /// How many Viewers have GPU state: a change lets go of those closed.
    viewers_on_gpu: usize,
}

impl ImagoApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::init(&cc.egui_ctx);
        // Phosphor's icons among the fonts (`icons`).
        crate::icons::install(&cc.egui_ctx);
        // Ctrl+= and Ctrl+- set the interface's size, kept (`ui_scale`).
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // Render folders an Imago that crashed left behind.
        crate::image_viewer::clean_up_left_behind();
        if let Some(render_state) = cc.wgpu_render_state.as_ref() {
            crate::viewer::install(render_state, EGUI_SAMPLES as u32);
            crate::image_gpu::install(render_state, EGUI_SAMPLES as u32);
        }
        // A slightly wider feathering than egui's own: softer edges on
        // wires, outlines and frames. Text keeps egui's own weight.
        cc.egui_ctx
            .tessellation_options_mut(|t| t.feathering_size_in_pixels = 1.4);
        // The Viewer's shading, Curve Shading and Show all geometry, as
        // Settings > Viewer has them.
        let start = crate::settings::viewer_defaults();
        crate::viewport::display::set_mode(start.shading);
        crate::viewport::display::set_curve_shading(start.curve_shading);
        crate::settings::load_hair_look();
        let mut app = AppState::default();
        app.hierarchy.set_show_all_geometry(start.show_all_geometry);
        Self {
            app,
            poly_tool: modelling::PolyTool::default(),
            nav_settings: viewport::nav::NavSettings::default(),
            viewer: crate::viewer::Viewer::default(),
            last_hash: None,
            viewers_on_gpu: 1,
            seen_scene: 0,
            seen_nodes: vec![],
            last_frame: Instant::now(),
            closing: false,
        }
    }
}

impl eframe::App for ImagoApp {
    /// Dropdowns and menus picked by press, hold and release.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        crate::hold_menu::hook(ctx, raw_input);
    }

    /// Quit without closing the window (Cmd+Q on macOS) too.
    fn on_exit(&mut self) {
        crate::live::end();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.25);
        self.last_frame = now;
        let ctx = ui.ctx().clone();
        crate::ui_scale::frame(&ctx);
        // Renderers' shaders from their SDKs, as the graph or the environment
        // says, before anything lists the MaterialX nodes.
        let sdk_shaders = self.app.graph.scene.renderer_shaders || crate::materialx::renderer_shaders_from_env();
        crate::materialx::renderer_shaders(sdk_shaders);

        // Python's: startup scripts, new operators told, a menu item run
        crate::python::frame(
            &mut self.app.graph,
            &mut self.app.subnets,
            &mut self.app.graph_file.path,
            crate::script_editor::chosen(),
        );

        // The interface, undo, what changed, questions before closing, then
        // what the panes show.
        crate::draw_ui(
            ui,
            &mut self.app,
            &mut self.poly_tool,
            &mut self.nav_settings,
            dt,
            Some(&mut self.viewer),
        );
        // The GPU state of Viewers closed let go.
        let open = 1 + self.app.tabs.viewers.len();
        if open != self.viewers_on_gpu {
            if let Some(rs) = _frame.wgpu_render_state() {
                let mut slots = vec![self.viewer.slot];
                slots.extend(self.app.tabs.viewers.values().map(|v| v.slot));
                crate::viewer::keep_only(rs, &slots);
            }
            self.viewers_on_gpu = open;
        }
        // Going in and out of compounds, as the panes asked: before undo, so
        // leaving an editable one is a step of the graph it is in.
        {
            let a = &mut self.app;
            let told = crate::inside_compound::frame(crate::inside_compound::Panes {
                graph: &mut a.graph,
                subnets: &mut a.subnets,
                history: &mut a.history,
                nav: &mut a.nav,
                inside: &mut a.inside,
            });
            if let Some(m) = told {
                a.graph_file.message = m;
            }
        }
        crate::history_frame(&ctx, &mut self.app);
        // The graph's variables ($GNAME, $GDIR, $F…), for paths and command
        // lines. A change other than the frame cooks again what reads paths.
        let a = &self.app;
        let file = a.graph_file.path.as_deref();
        let globals = crate::core::vars::Globals {
            gname: file
                .and_then(|p| p.file_stem())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            gdir: file
                .and_then(|p| p.parent())
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            frame: a.graph.scene.frame(a.playback.time).round() as i64,
            start: a.graph.scene.start,
            end: a.graph.scene.end,
            fps: a.graph.scene.fps(),
            user: a.graph.variables.clone(),
        };
        if crate::core::vars::set_globals(globals) {
            self.app.revision.0 = self.app.revision.0.wrapping_add(1);
            // Another graph, folder or `$JOB`: the library's folders may be
            // others, and its compounds' definitions too.
            crate::compounds::rescan();
            let told = self.app.graph.refresh_compounds();
            if !told.is_empty() {
                self.app.graph_file.message = told.join(". ");
            }
        }
        crate::track_revision_frame(&ctx, &mut self.app, &mut self.last_hash);

        // Closing the window asks first when there are unsaved changes.
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested && !self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // The question and the save are the root scene graph's.
            let a = &mut self.app;
            crate::inside_compound::leave_all(&mut a.graph, &mut a.subnets, &mut a.history, &mut a.nav, &mut a.inside);
        }
        if crate::save_first_frame(&ctx, &mut self.app, close_requested && !self.closing) {
            self.closing = true;
            // Renders started from Render Command end with the program.
            crate::core::command::stop_all();
            // Arnold ended before the files it renders from are taken away.
            crate::live::end();
            // The Image Viewer's temporary layers and renders go with it.
            crate::image_viewer::clean_up();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Example files the graph names that are not there: offered, fetched.
        if !self.app.save_first.busy() {
            crate::downloads::frame(&ctx, &mut self.app.downloads, &self.app.graph);
            if let Some(m) = self.app.downloads.message.take() {
                self.app.graph_file.message = m;
            }
        }

        crate::refresh_scene_hierarchy(&mut self.app, &mut self.seen_scene);
        crate::select_made_prims(&mut self.app, &mut self.seen_nodes);

        // A new frame when something happens; while something runs on its
        // own (playback, textures decoding, a batch), keep drawing.
        let busy = self.app.playback.playing
            || viewport::textures::pending() > 0
            || self.app.batch.0.lock().map(|p| p.running).unwrap_or(false)
            || crate::core::command::any_running();
        if busy {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

/// Open the window and run the program until it closes.
pub fn run() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(format!(
            "XMS | Imago {}{}",
            env!("CARGO_PKG_VERSION"),
            crate::python::version_tag()
        ))
        .with_app_id("xms-imago")
        .with_inner_size([1600.0, 1000.0])
        .with_maximized(true);
    if let Some((rgba, width, height)) = crate::decode_png(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(egui::IconData { rgba, width, height });
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        // Smoother wires and outlines, as under Bevy (4 samples there).
        multisampling: EGUI_SAMPLES,
        ..Default::default()
    };
    eframe::run_native("XMS | Imago", options, Box::new(|cc| Ok(Box::new(ImagoApp::new(cc)))))
}
