//! The Image Viewer pane: renders and images, on `xms_image`.
//!
//! Its top bar renders the scene the view flag shows, without a Write USD or
//! Render Command in the graph: choose the RenderSettings prim (the one the
//! scene names to start with) and the camera (the settings' own, or any camera
//! of the scene), press Render. The scene is written as a layer in a folder of
//! its own under the system's temporary folder and its command line (⚙: husk,
//! kick or your own, with tokens) renders the current frame of it there, in the
//! background (`core::command`); husk saves a snapshot every two seconds; each
//! snapshot, and the finished frame, comes into the view as it is written. Stop
//! ends it. Under the bar: the layer (AOV), channel, exposure and gamma of the
//! view, then the image, zoomed and panned, with the values under the pointer;
//! under it the snapshots bar (Snap keeps the image, to go back and forth
//! between it and the next render). Its log shows what the command prints.
//!
//! A renderer whose definition says how (Arnold) renders in Imago's own
//! process instead (a `crate::live` session), its image coming in bucket by
//! bucket: with **IPR** (on by default) in passes, sent each change to the
//! graph as it renders; without, once at the Render Settings' samples. Stop
//! stops it.

use crate::hold_menu::HoldCombo;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::core::command::{self, State};
use crate::core::render::SettingsInfo;
use crate::node_graph::NodeGraphState;
use crate::types::EvalResult;

/// The key its renders run under in `core::command`: no operator has it.
const RUN_KEY: usize = usize::MAX - 7;

/// A render going, or the last one: where it writes, and what of it is shown.
struct Run {
    image: PathBuf,
    /// The file as last read, by when it was written.
    seen: Option<SystemTime>,
    /// What the view's corner says.
    title: String,
    finished: bool,
}

/// An image being read off the main thread.
type Reading = Arc<Mutex<Option<(Result<xms_image::Image, String>, String, Option<SystemTime>)>>>;

/// The pane's state.
#[derive(Default)]
pub struct ImageViewerState {
    pub view: xms_image::ImageView,
    /// The RenderSettings prim chosen. Empty: the one the scene names.
    pub settings: String,
    /// The camera chosen. Empty: the RenderSettings prim's.
    pub camera: String,
    /// The command line rendering a frame, with tokens (`VIEWER_TOKENS`). Kept
    /// in Imago's config folder.
    line: Option<String>,
    /// The scene's RenderSettings prims and cameras, by the graph's revision.
    lists: Option<(u64, Vec<SettingsInfo>, Vec<String>)>,
    run: Option<Run>,
    reading: Reading,
    busy: bool,
    message: String,
    show_log: bool,
    /// The ⚙ window is open.
    show_settings: bool,
    /// The colour space the image is in, from the config's. Empty: the
    /// config's rendering space (ACEScg in Imago's), what renders are in.
    pub input: String,
    /// The space, display and view the image's transform was made for.
    shown_in: Option<(String, crate::colour::View)>,
    /// A file to open, typed in the ⚙ window.
    open_path: String,
    /// What the viewed operator's image was looked for at: the graph's
    /// revision and the frame.
    graph_key: Option<(u64, u64)>,
    /// The viewed operator's image (Load Image), while it gives one, and the
    /// colour space it is in: shown in place of renders.
    graph_image: Option<(Arc<xms_image::Image>, String)>,
    /// IPR off: Render renders once in Imago, at the Render Settings'
    /// samples, bucket by bucket. On (the default): in passes, sent each
    /// change. A renderer that cannot render in Imago runs the command line.
    ipr_off: bool,
    /// The last render was live: its status is shown.
    last_live: bool,
    /// The RenderSettings prim and camera chosen when it last rendered in
    /// Imago: the scene sent after each change has that camera too.
    live_camera: (String, String),
    /// When the live image last came into the view, and whether it is what it
    /// shows (its texture then kept up to date bucket by bucket).
    live_shown: Option<std::time::Instant>,
    showing_live: bool,
    /// Render was pressed while the scene's geometry was still being read:
    /// it starts by itself once it is (Stop cancels).
    waiting: bool,
}

/// How often a render in Imago is drawn as its buckets come in: only what
/// changed goes to the GPU.
const LIVE_DRAW: std::time::Duration = std::time::Duration::from_millis(33);
/// How often the view's own copy of it (its values under the cursor, the CPU
/// path) is brought up to date.
const LIVE_IMAGE: std::time::Duration = std::time::Duration::from_millis(250);

/// A render's images in memory, as the view shows images: an AOV each, its
/// channels named as in an EXR (`R`… for the beauty, `diffuse.R`…, `Z`).
pub(crate) fn image_of(layers: &[xms_render::Layer]) -> xms_image::Image {
    let (w, h) = layers
        .first()
        .map(|l| (l.frame.width, l.frame.height))
        .unwrap_or_default();
    let mut channels = vec![];
    for l in layers.iter().filter(|l| (l.frame.width, l.frame.height) == (w, h)) {
        for (k, c) in ["R", "G", "B", "A"].iter().enumerate().take(l.channels) {
            let name = match (l.name.as_str(), l.channels) {
                ("RGBA", _) => c.to_string(),
                (n, 1) => n.to_string(),
                (n, _) => format!("{n}.{c}"),
            };
            channels.push(xms_image::Channel {
                name,
                values: l.frame.rgba.iter().map(|p| p[k]).collect(),
            });
        }
    }
    xms_image::Image {
        width: w,
        height: h,
        origin: (0, 0),
        frame: (0, 0, w, h),
        channels,
    }
}

/// The command lines the ⚙ menu fills in: name, line, what it does. Custom is
/// any other line.
pub const VIEWER_PRESETS: [(&str, &str, &str); 2] = [
    ("husk", "husk -R {delegate} -s \"{settings}\" -c \"{camera}\" -f $F -n 1 -V 2a --snapshot 2 --snapshot-suffix \"\" -o \"{image}\" \"{usd}\"",
        "Houdini's husk: Karma, or Arnold with its delegate for Arnold settings; a snapshot every two seconds, written to the image itself"),
    ("kick", "kick -i \"{usd}\" -frame $F -c \"{camera}\" -o \"{image}\" -dw -dp -v 2",
        "Arnold's kick, reading the layer (arnold-usd's procedural): the image comes in when the frame is done"),
];

/// The variables of its command line: its own in braces, then the built-ins it
/// sets (the graph's work too: `vars::GLOBALS_LIST`).
pub const VIEWER_TOKENS: [(&str, &str); 7] = [
    ("{usd}", "the scene, written as a layer in the render folder"),
    ("{image}", "the image to write, in the render folder"),
    ("{settings}", "the RenderSettings prim chosen"),
    (
        "{camera}",
        "the camera chosen, else the settings' own; with none, its option is left out",
    ),
    (
        "{delegate}",
        "husk's -R for the settings' renderer: HdArnoldRendererPlugin for Arnold; for Karma none, its option left out",
    ),
    ("$F", "the frame; $F4 four digits (0001)"),
    ("$$", "a $; a name that is none of these is the shell's ($1)"),
];

fn line_file() -> Option<PathBuf> {
    crate::file_browser::config_path("image_viewer_command.txt")
}
/// Where husk's path was kept before the command line was: read once, to start
/// the line from it.
fn husk_file() -> Option<PathBuf> {
    crate::file_browser::config_path("husk_path.txt")
}

impl ImageViewerState {
    /// Its command line: the one saved, else husk's preset (with husk's path,
    /// when one was given before).
    fn line(&mut self) -> &mut String {
        self.line.get_or_insert_with(|| {
            let saved = line_file()
                .and_then(|f| std::fs::read_to_string(f).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            saved.unwrap_or_else(|| {
                let husk = husk_file()
                    .and_then(|f| std::fs::read_to_string(f).ok())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty() && s != "husk");
                let preset = VIEWER_PRESETS[0].1;
                match husk {
                    Some(h) => format!("\"{h}\"{}", &preset["husk".len()..]),
                    None => preset.to_string(),
                }
            })
        })
    }

    fn save_line(&mut self) {
        let value = self.line().clone();
        if let Some(f) = line_file() {
            if let Some(dir) = f.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(f, value);
        }
    }

    /// Reads an image file in the background; it is shown when read.
    fn read(&mut self, path: PathBuf, title: String, written: Option<SystemTime>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let slot = self.reading.clone();
        std::thread::spawn(move || {
            let result = xms_image::read(&path);
            if let Ok(mut s) = slot.lock() {
                *s = Some((result, title, written));
            }
        });
    }
}

/// The scene the view flag shows, as primitives.
fn scene(graph: &NodeGraphState, subnets: &crate::ice::IceGraphStore) -> Option<Vec<crate::types::Prim>> {
    crate::live::scene(graph, subnets)
}

/// What the Image Viewer's render folders are called, before the program's id.
const RENDER_DIR: &str = "xms-imago-render-";

/// Where the Image Viewer's renders go: a folder of this program's own, deleted
/// when it closes (`clean_up`).
pub(crate) fn render_dir() -> PathBuf {
    std::env::temp_dir().join(format!("{RENDER_DIR}{}", std::process::id()))
}

/// Deletes this program's render folder (the layers written, the images
/// rendered): when it closes. A render going is stopped first, and given two
/// seconds to end, so its files can go.
pub fn clean_up() {
    command::stop(RUN_KEY);
    let t0 = std::time::Instant::now();
    while command::snapshot(RUN_KEY, 0).is_some_and(|s| s.state == State::Running)
        && t0.elapsed() < std::time::Duration::from_secs(2)
    {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(render_dir());
}

/// Deletes the render folders of programs no longer running (one that crashed,
/// or was killed): when it starts. Another Imago running keeps its own.
pub fn clean_up_left_behind() {
    let Ok(read) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for e in read.filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().to_string();
        let Some(pid) = name.strip_prefix(RENDER_DIR).and_then(|p| p.parse::<u32>().ok()) else {
            continue;
        };
        if pid != std::process::id() && !running(pid) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Whether a program with this id is running. On Windows not asked: taken as
/// running.
fn running(pid: u32) -> bool {
    #[cfg(not(windows))]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(true)
    }
    #[cfg(windows)]
    {
        let _ = pid;
        true
    }
}

pub fn draw(
    ui: &mut egui::Ui,
    st: &mut ImageViewerState,
    graph: &NodeGraphState,
    subnets: &crate::ice::IceGraphStore,
    revision: u64,
    browser: &mut crate::file_browser::FileBrowser,
) {
    // The scene's RenderSettings prims and cameras, when the graph changed.
    if st.lists.as_ref().is_none_or(|(r, ..)| *r != revision) {
        let (settings, cameras) = match scene(graph, subnets) {
            Some(prims) => (
                crate::core::render::settings_list(&prims),
                crate::core::render::cameras(&prims),
            ),
            None => (vec![], vec![]),
        };
        st.lists = Some((revision, settings, cameras));
    }
    let (settings, cameras) = st
        .lists
        .as_ref()
        .map(|(_, s, c)| (s.clone(), c.clone()))
        .unwrap_or_default();
    if !st.settings.is_empty() && !settings.iter().any(|s| s.path == st.settings) {
        st.settings.clear();
    }
    if !st.camera.is_empty() && !cameras.contains(&st.camera) {
        st.camera.clear();
    }
    let chosen = settings
        .iter()
        .find(|s| s.path == st.settings)
        .or(settings.first())
        .cloned();

    // The viewed operator's image, when it gives one: shown as the Viewer
    // shows a scene, again when the graph changes or the frame moves. A
    // sequence playing: its frames from the playback cache, read ahead.
    let key = (revision, graph.frame().to_bits());
    let viewed_node = graph.view_flag.and_then(|id| graph.nodes.iter().find(|n| n.id == id));
    if let Some(played) = viewed_node.and_then(|n| playing_frame(n, graph)) {
        // Cooked again, all its layers, when it stops
        st.graph_key = None;
        if let (Some((img, space)), Some(n)) = (played, viewed_node) {
            if !st.graph_image.as_ref().is_some_and(|(i, _)| Arc::ptr_eq(i, &img)) {
                st.showing_live = false;
                st.view.set(img.clone(), played_title(&n.name, &n.node_type, graph));
            }
            st.graph_image = Some((img, space));
        }
    } else if st.graph_key != Some(key) {
        st.graph_key = Some(key);
        let viewed = graph.view_flag.and_then(|id| graph.nodes.iter().find(|n| n.id == id));
        st.graph_image = match viewed.map(|n| (&n.name, &n.node_type)) {
            Some((name, t)) if t.gives_image() => {
                let (_skip, pass) = crate::node_graph::without_ice();
                match graph.evaluate_for_viewport_packed(&pass) {
                    Some(EvalResult::Image(img, space)) => {
                        let shown = st.graph_image.as_ref().is_some_and(|(i, _)| Arc::ptr_eq(i, &img));
                        if !shown {
                            st.showing_live = false;
                            st.view.set(img.clone(), image_title(name, t, graph));
                        }
                        Some((img, space))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
    }

    // What has been read comes into the view.
    let done = st.reading.lock().ok().and_then(|mut s| s.take());
    if let Some((result, title, written)) = done {
        st.busy = false;
        let running = command::snapshot(RUN_KEY, 0).is_some_and(|s| s.state == State::Running);
        match result {
            Ok(img) => {
                // A render or an opened file now shows, not the operator's image.
                st.graph_image = None;
                st.showing_live = false;
                st.view.set(Arc::new(img), title);
                if let Some(r) = &mut st.run {
                    r.seen = written;
                }
            }
            // A snapshot read while it was being written: the next one will do.
            Err(_) if running || crate::live::with(|l| l.as_ref().is_some_and(|l| l.rendering())) => {}
            Err(e) => st.message = e,
        }
    }
    poll(st);
    // In Imago: the graph's changes sent (IPR); the image, in memory, shown as
    // its buckets come in.
    let due = st.live_shown.is_none_or(|t| t.elapsed() >= LIVE_IMAGE);
    let (live_layers, why) = crate::live::with(|live| {
        let Some(live) = live else { return (None, None) };
        let key = (revision, graph.frame().to_bits());
        let (settings_path, camera) = &st.live_camera;
        let why = live.update(&graph.scene, key, graph.frame(), || {
            let prims = with_camera(scene(graph, subnets)?, settings_path, camera);
            let motion = crate::live::motion(graph, subnets, graph.frame(), &prims);
            Some((prims, motion))
        });
        // At once when it is done: what a snapshot keeps.
        // The Viewer's render is the Viewer's to show.
        let shown = !live.in_viewer() && (live.done() || due);
        (shown.then(|| live.layers()).flatten(), why)
    });
    if let Some(why) = why {
        st.message = why;
    }
    if let Some(layers) = live_layers {
        st.live_shown = Some(std::time::Instant::now());
        st.showing_live = true;
        st.graph_image = None;
        st.view.set(
            Arc::new(image_of(&layers)),
            format!("Imago   frame {}", graph.frame().round() as i64),
        );
    }
    let live_rendering = crate::live::with(|l| l.as_ref().is_some_and(|l| l.rendering()));

    let run = command::snapshot(RUN_KEY, 400);
    let running = run.as_ref().is_some_and(|r| r.state == State::Running) || live_rendering;
    if live_rendering {
        ui.ctx().request_repaint_after(LIVE_DRAW);
    } else if running || st.busy {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    }

    // An image operator viewed: nothing to render, so no render row; it stays
    // while a render runs, to stop it
    let image_op = graph
        .view_flag
        .and_then(|id| graph.nodes.iter().find(|n| n.id == id))
        .is_some_and(|n| n.node_type.gives_image());
    let render_row = !image_op || running;
    // Top bar: what to render, Render and Stop
    if render_row {
        ui.horizontal(|ui| {
        let current = match &chosen {
            Some(s) => s.path.clone(),
            None => "No RenderSettings".into(),
        };
        ui.add_enabled_ui(!settings.is_empty(), |ui| {
            egui::ComboBox::from_id_salt("image_viewer_settings")
                .width(170.0)
                .selected_text(current)
                .show_ui_hold(ui, |ui| {
                    for s in &settings {
                        let label = if s.named {
                            format!("{}   (the scene's)", s.path)
                        } else {
                            s.path.clone()
                        };
                        let picked = chosen.as_ref().is_some_and(|c| c.path == s.path);
                        if ui.selectable_label(picked, label).clicked() {
                            st.settings = if s.named { String::new() } else { s.path.clone() };
                        }
                    }
                })
                .response
                .on_hover_text("The RenderSettings prim rendered");
        });
        let own = chosen.as_ref().and_then(|s| s.camera.clone());
        let camera_text = if st.camera.is_empty() {
            match &own {
                Some(c) => format!("Its camera: {c}"),
                None => "Its camera".into(),
            }
        } else {
            st.camera.clone()
        };
        ui.add_enabled_ui(chosen.is_some(), |ui| {
            egui::ComboBox::from_id_salt("image_viewer_camera")
                .width(190.0)
                .selected_text(camera_text)
                .show_ui_hold(ui, |ui| {
                    let label = match &own {
                        Some(c) => format!("The RenderSettings' ({c})"),
                        None => "The RenderSettings'".into(),
                    };
                    if ui.selectable_label(st.camera.is_empty(), label).clicked() {
                        st.camera.clear();
                    }
                    for c in &cameras {
                        if ui.selectable_label(st.camera == *c, c.as_str()).clicked() {
                            st.camera = c.clone();
                        }
                    }
                })
                .response
                .on_hover_text("The camera rendered through");
        });
        ui.separator();
        // A renderer that can (Arnold) renders in Imago: IPR, on by default,
        // in passes as you work; off, once at the Render Settings' samples.
        // Another runs the command line.
        let in_imago = chosen.as_ref().is_some_and(|s| crate::live::renderer_for(s.renderer).is_some());
        let mut ipr = !st.ipr_off;
        ui.add_enabled_ui(in_imago, |ui| ui.toggle_value(&mut ipr, "IPR"))
            .inner
            .on_hover_text("Interactive: Render renders in passes, from few samples up, and each change to the graph goes to the renderer while it renders, the scene written again only when it must be. Off: once, each bucket finished at the Render Settings' samples. Both in Imago, with the layer's own RenderSettings and camera")
            .on_disabled_hover_text(match chosen.as_ref().and_then(|s| crate::live::why_not(s.renderer)) {
                Some(why) => format!("It does not render in Imago here ({why}), so Render runs the command line in the settings (gear). File > Settings > Renderers says where it is looked for"),
                None => "In Imago with a renderer whose definition says how (Arnold); this one runs the command line in the settings (gear)".into(),
            });
        if ipr == st.ipr_off {
            st.ipr_off = !ipr;
            if !ipr {
                crate::live::with(|l| l.as_mut().map(|l| l.stop()));
            }
        }
        let can = chosen.is_some() && !running && !st.waiting;
        let clicked = ui
            .add_enabled(can, egui::Button::new(format!("{} Render", crate::icons::PLAY)))
            .on_hover_text(match (in_imago, ipr) {
                (true, true) => "The scene the view flag shows, in Imago, in passes: changes go to it as you work",
                (true, false) => "The current frame of the scene the view flag shows, in Imago, bucket by bucket at the Render Settings' samples",
                _ => "The current frame of the scene the view flag shows, with the command line in the settings (gear), in the background",
            })
            .clicked();
        // The scene's geometry still being read (the render meshes, the
        // first time): the render waits for it, then starts by itself.
        let mut go = false;
        if clicked || st.waiting {
            if crate::usd_scene::loading_for_render() {
                if clicked {
                    st.message.clear();
                }
                st.waiting = chosen.is_some();
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            } else {
                go = std::mem::take(&mut st.waiting) || clicked;
            }
        }
        if go {
            if let Some(s) = &chosen {
                st.message.clear();
                if in_imago {
                    if let Err(e) = render_live(st, graph, subnets, s, revision, ipr) {
                        st.message = e;
                    }
                } else {
                    st.last_live = false;
                    start(st, graph, subnets, s);
                }
            }
        }
        if ui
            .add_enabled(running || st.waiting, egui::Button::new(format!("{} Stop", crate::icons::STOP)))
            .clicked()
        {
            st.waiting = false;
            // The Viewer's render too: it would start again.
            crate::live::set_in_viewer(false);
            let stopped = crate::live::with(|l| match l.as_mut().filter(|l| l.rendering()) {
                Some(l) => {
                    l.stop();
                    true
                }
                None => false,
            });
            if !stopped {
                command::stop(RUN_KEY);
            }
        }
        let status = crate::live::with(|l| l.as_ref().map(|l| (l.status(), l.elapsed()))).filter(|_| st.last_live);
        if st.waiting {
            ui.spinner();
            ui.label("Loading renderable geometry: the render starts when it is read")
                .on_hover_text("The stages' render meshes, not read while the Viewer shows proxies, are read the first time something is rendered");
        } else if let Some((status, elapsed)) = status {
            // The time running, else what it took
            ui.label(format!("{status}  {:.1} s", elapsed.as_secs_f32()));
        } else {
            match &run {
                Some(r) if r.state == State::Running => match r.progress {
                    Some(p) => {
                        ui.add(egui::ProgressBar::new(p / 100.0).desired_width(120.0).show_percentage());
                    }
                    None => {
                        ui.spinner();
                    }
                },
                Some(r) => {
                    let secs = r.elapsed.as_secs_f64();
                    let (text, colour) = match &r.state {
                        State::Done => (format!("Done in {secs:.1} s"), crate::properties::form::ink::OK()),
                        State::Stopped => ("Stopped".to_string(), egui::Color32::from_gray(200)),
                        State::Failed(why) => (why.clone(), crate::properties::form::ink::BAD()),
                        State::Running => (String::new(), egui::Color32::WHITE),
                    };
                    ui.label(egui::RichText::new(text).color(colour));
                }
                None => {}
            }
        }
        if !st.message.is_empty() {
            ui.label(egui::RichText::new(st.message.clone()).color(crate::properties::form::ink::BAD()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.toggle_value(&mut st.show_settings, crate::icons::GEAR).on_hover_text(
                "Its command line (husk, kick or your own), and opening an image: in a window of its own",
            );
            ui.toggle_value(&mut st.show_log, "Log")
                .on_hover_text("What the command prints");
        });
    });
    }
    settings_window(ui.ctx(), st, graph, chosen.as_ref());
    // The image through the display transform of the view chosen.
    let v = crate::colour::view(crate::colour::Pane::ImageViewer);
    // An operator's image is in the space its operator says; renders and
    // opened files in the one chosen here. Either way, a change of space only
    // remakes what is shown, from the pixels already in memory.
    let input = st
        .graph_image
        .as_ref()
        .map(|(_, space)| space.clone())
        .unwrap_or_else(|| st.input.clone());
    let now = (input, v);
    // On the GPU the transform is a shader (`image_gpu`); the view's own CPU
    // transform is made only for an image the GPU cannot take.
    let gpu = st.view.shown().is_some_and(|(img, _)| crate::image_gpu::fits(&img));
    if !gpu && (st.shown_in.as_ref() != Some(&now) || st.view.display.is_none()) {
        st.view.display = display_transform(&now.0, &now.1);
    }
    st.shown_in = Some(now);
    // The view's own controls, the view and display, then the image
    ui.horizontal(|ui| {
        st.view.controls(ui);
        ui.separator();
        crate::colour::menus(ui, crate::colour::Pane::ImageViewer);
        ui.separator();
        proxy_menu(ui, "image_viewer_proxy");
    });
    ui.separator();
    // The image, the snapshots bar under it, the log under that.
    let w = ui.available_width();
    let show_log = st.show_log && render_row;
    let below = 34.0 + if show_log { 210.0 } else { 0.0 };
    let h = (ui.available_height() - below).max(80.0);
    // The image on the GPU (the colour transform a shader: a change of space
    // or view shows at once), else the view's own CPU path.
    let (from, view) = st.shown_in.clone().unwrap_or_default();
    // A render in Imago, while it is what is shown (not a snapshot): its
    // texture kept up to date as buckets come in.
    let active = st.view.snap_shown().is_none();
    let live = (st.showing_live && active)
        .then(|| crate::live::with(|l| l.as_ref().filter(|l| !l.in_viewer()).map(|l| l.pixels().clone())))
        .flatten();
    // IPR off: the buckets being rendered, outlined in orange.
    let buckets = live
        .as_ref()
        .filter(|_| st.ipr_off && live_rendering)
        .map(|p| p.rendering())
        .unwrap_or_default();
    let draw = move |painter: &egui::Painter,
                     rect: egui::Rect,
                     image: &Arc<xms_image::Image>,
                     layer: &xms_image::Layer,
                     show: xms_image::Show,
                     look: &xms_image::Look| {
        // Over the canvas (always on screen), the image placed in it.
        let canvas = painter.clip_rect();
        let place = [
            (rect.min.x - canvas.min.x) / canvas.width(),
            (rect.min.y - canvas.min.y) / canvas.height(),
            rect.width() / canvas.width(),
            rect.height() / canvas.height(),
        ];
        painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
            canvas,
            crate::image_gpu::ImagePaint {
                image: image.clone(),
                layer: layer.clone(),
                show,
                look: *look,
                from: from.clone(),
                view: view.clone(),
                place,
                live: live.clone(),
                slot: 0,
            },
        ));
        // In image pixels from the image's top left, as the frame is.
        let scale = rect.width() / image.width.max(1) as f32;
        for [x, y, w, h] in &buckets {
            let min = rect.min + egui::vec2(*x as f32, *y as f32) * scale;
            let at = egui::Rect::from_min_size(min, egui::vec2(*w as f32, *h as f32) * scale);
            painter.rect_stroke(
                at,
                0.0,
                egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 150, 30)),
                egui::StrokeKind::Inside,
            );
        }
    };
    ui.allocate_ui(egui::vec2(w, h), |ui| {
        st.view.canvas(ui, gpu.then_some(&draw as &xms_image::GpuDraw))
    });
    // Its right-click menu's Save: where to, then `save_chosen`.
    if let Some(raw) = st.view.save_asked.take() {
        ask_save(browser, crate::file_browser::BrowseTarget::SaveImage(raw), raw);
    }
    ui.horizontal(|ui| st.view.snapshots(ui));
    if show_log {
        // A render in Imago: Arnold's own warnings and errors.
        let log = st
            .last_live
            .then(|| crate::live::with(|l| l.as_ref().map(|l| l.log())))
            .flatten();
        crate::properties::render::console(
            ui,
            "image_viewer_log",
            log.as_ref().or(run.as_ref()),
            150.0,
            "Nothing yet: press Render",
        );
    }
}

/// A sequence of the viewed Load Image while the timeline plays: read ahead
/// (`crate::playback_cache`), its frame now if read (`Some(None)`: not yet,
/// the last one stays). `None`: not one playing, cooked as always; anything
/// but a Load Image viewed lets the cache go.
fn playing_frame(
    node: &crate::node_graph::GraphNode,
    graph: &NodeGraphState,
) -> Option<Option<(Arc<xms_image::Image>, String)>> {
    let crate::types::NodeType::LoadImage { path, colour } = &node.node_type else {
        crate::playback_cache::not_viewed();
        return None;
    };
    let sequence = crate::core::image_file::path_at(path, 1) != crate::core::image_file::path_at(path, 2);
    if !sequence || !crate::playback_cache::playing() || !crate::image_gpu::available() {
        return None;
    }
    let frame = graph.frame().round() as i64;
    crate::playback_cache::want(path, frame);
    let file = crate::core::image_file::path_at(path, frame);
    // Not read yet: the last frame stays up (never cooked here: that waits)
    let Some(img) = crate::playback_cache::frame(&file) else {
        return Some(None);
    };
    crate::playback_cache::shown_file(&file);
    Some(Some((img, crate::core::image_file::colour_space(colour, &file))))
}

/// Proxy: the resolution a sequence plays at (one choice for every view).
fn proxy_menu(ui: &mut egui::Ui, id: &str) {
    let mut div = crate::playback_cache::proxy();
    let before = div;
    let choices = [(1u32, "Full"), (2, "½"), (4, "¼")];
    ui.label("Proxy")
        .on_hover_text("The resolution a sequence plays at: smaller reads, holds and shows more frames. Stopped, the frame is shown in full");
    crate::properties::form::choice_widget(ui, egui::Id::new(id), &mut div, &choices);
    if div != before {
        crate::playback_cache::set_proxy(div);
    }
}

/// A frame playing's title: its file, the proxy, and the frames shown a
/// second.
fn played_title(name: &str, t: &crate::types::NodeType, graph: &NodeGraphState) -> String {
    let proxy = match crate::playback_cache::proxy() {
        2 => "  ½",
        4 => "  ¼",
        _ => "",
    };
    let fps = crate::playback_cache::fps()
        .map(|f| format!("  {f} fps"))
        .unwrap_or_default();
    format!("{}{proxy}{fps}", image_title(name, t, graph))
}

/// What an image operator's image is called in a view: a file's name, else
/// the operator's.
fn image_title(name: &str, t: &crate::types::NodeType, graph: &NodeGraphState) -> String {
    match t {
        crate::types::NodeType::LoadImage { path, .. } => {
            let file = crate::core::image_file::path_at(path, graph.frame().round() as i64);
            Path::new(&file)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| name.to_string())
        }
        _ => name.to_string(),
    }
}

/// A Viewer tab showing an image operator's image.
#[derive(Default)]
struct ViewerImage {
    view: xms_image::ImageView,
    /// The graph's revision and frame it was cooked for.
    key: Option<(u64, u64)>,
    /// The image and the colour space it is in.
    image: Option<(Arc<xms_image::Image>, String)>,
    /// The space and view its CPU transform was made for.
    shown_in: Option<(String, crate::colour::View)>,
}

thread_local! {
    /// Each Viewer tab's, by tab.
    static VIEWER_IMAGES: std::cell::RefCell<std::collections::HashMap<usize, ViewerImage>> =
        Default::default();
}

/// The Viewer showing what has the view flag when it is an image: the image,
/// with the Image Viewer's controls (layer, channel, exposure, gamma, Fit,
/// 1:1) and the Viewer's own View and Display (Settings > Viewer), zoomed and
/// panned as in the Image Viewer, saved from its right-click menu as there.
/// Renders and snapshots stay the Image Viewer's. Whether it showed one (else
/// the Viewer shows its scene).
pub fn in_viewer(
    ui: &mut egui::Ui,
    tab: usize,
    graph: &NodeGraphState,
    revision: u64,
    browser: &mut crate::file_browser::FileBrowser,
) -> bool {
    let viewed = graph.view_flag.and_then(|id| graph.nodes.iter().find(|n| n.id == id));
    let Some(node) = viewed.filter(|n| n.node_type.gives_image()) else {
        // Nothing to play viewed: the playback cache let go
        crate::playback_cache::not_viewed();
        return false;
    };
    VIEWER_IMAGES.with(|all| {
        let mut all = all.borrow_mut();
        let st = all.entry(tab).or_default();
        // A sequence playing: its frames read ahead; else cooked again when
        // the graph changes or the frame moves
        let key = (revision, graph.frame().to_bits());
        if let Some(played) = playing_frame(node, graph) {
            st.key = None;
            if let Some((img, space)) = played {
                if !st.image.as_ref().is_some_and(|(i, _)| Arc::ptr_eq(i, &img)) {
                    st.view
                        .set(img.clone(), played_title(&node.name, &node.node_type, graph));
                }
                st.image = Some((img, space));
            }
        } else if st.key != Some(key) {
            st.key = Some(key);
            let (_skip, pass) = crate::node_graph::without_ice();
            st.image = match graph.evaluate_for_viewport_packed(&pass) {
                Some(EvalResult::Image(img, space)) => {
                    let shown = st.image.as_ref().is_some_and(|(i, _)| Arc::ptr_eq(i, &img));
                    if !shown {
                        st.view
                            .set(img.clone(), image_title(&node.name, &node.node_type, graph));
                    }
                    Some((img, space))
                }
                _ => None,
            };
        }
        // Through the Viewer's own view
        let v = crate::colour::view(crate::colour::Pane::Viewer);
        let from = st.image.as_ref().map(|(_, s)| s.clone()).unwrap_or_default();
        let gpu = st.view.shown().is_some_and(|(img, _)| crate::image_gpu::fits(&img));
        let now = (from.clone(), v.clone());
        if !gpu && (st.shown_in.as_ref() != Some(&now) || st.view.display.is_none()) {
            st.view.display = display_transform(&now.0, &now.1);
        }
        st.shown_in = Some(now);
        ui.horizontal(|ui| {
            st.view.controls(ui);
            ui.separator();
            crate::colour::menus(ui, crate::colour::Pane::Viewer);
            ui.separator();
            proxy_menu(ui, "viewer_image_proxy");
        });
        ui.separator();
        let slot = crate::image_gpu::viewer_slot(tab);
        let draw = move |painter: &egui::Painter,
                         rect: egui::Rect,
                         image: &Arc<xms_image::Image>,
                         layer: &xms_image::Layer,
                         show: xms_image::Show,
                         look: &xms_image::Look| {
            let canvas = painter.clip_rect();
            let place = [
                (rect.min.x - canvas.min.x) / canvas.width(),
                (rect.min.y - canvas.min.y) / canvas.height(),
                rect.width() / canvas.width(),
                rect.height() / canvas.height(),
            ];
            painter.add(eframe::egui_wgpu::Callback::new_paint_callback(
                canvas,
                crate::image_gpu::ImagePaint {
                    image: image.clone(),
                    layer: layer.clone(),
                    show,
                    look: *look,
                    from: from.clone(),
                    view: v.clone(),
                    place,
                    live: None,
                    slot,
                },
            ));
        };
        let size = ui.available_size();
        ui.allocate_ui(size, |ui| {
            st.view.canvas(ui, gpu.then_some(&draw as &xms_image::GpuDraw))
        });
        // Its right-click menu's Save: where to, then `save_viewer`
        if let Some(raw) = st.view.save_asked.take() {
            ask_save(
                browser,
                crate::file_browser::BrowseTarget::SaveViewerImage(tab, raw),
                raw,
            );
        }
    });
    true
}

/// ⚙: a floating window, so its menus (the presets) open inside it rather than
/// closing it as a menu would. Its command line, and an image to open.
fn settings_window(
    ctx: &egui::Context,
    st: &mut ImageViewerState,
    graph: &NodeGraphState,
    chosen: Option<&SettingsInfo>,
) {
    let mut open = st.show_settings;
    let w = egui::Window::new("Image Viewer: settings").id(egui::Id::new("image_viewer_settings_window"));
    let w = if open {
        crate::menus::at_pointer(ctx, w, "image_viewer_settings")
    } else {
        w
    };
    w.open(&mut open).collapsible(false).resizable(true).default_width(460.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Command");
                let line = st.line().clone();
                let current = VIEWER_PRESETS.iter().find(|(_, l, _)| *l == line).map(|(n, _, _)| *n).unwrap_or("Custom");
                egui::ComboBox::from_id_salt("image_viewer_command").width(100.0).selected_text(current).show_ui_hold(ui, |ui| {
                    for (name, l, about) in VIEWER_PRESETS {
                        if ui.selectable_label(current == name, name).on_hover_text(about).clicked() { *st.line() = l.to_string(); st.save_line(); }
                    }
                    // Custom: the line as it is, to change.
                    let _ = ui.selectable_label(current == "Custom", "Custom").on_hover_text("Your own line: change it below. Any line that is not a preset's is Custom");
                }).response.on_hover_text("husk, kick, or your own line");
            });
            let tokens = VIEWER_TOKENS.iter().map(|(t, what)| format!("{t}  {what}")).collect::<Vec<_>>().join("\n");
            let r = ui.add(egui::TextEdit::multiline(st.line()).code_editor().desired_rows(3).desired_width(420.0))
                .on_hover_text(format!("Run through the system's shell, in the render folder. Its own variables, in braces, and the built-ins:\n{tokens}\n\nType {{ or $ for the list"));
            // `{name}` as it leaves the node viewed (a Set Variable's `{shot}`),
            // for the list on `{` and the line under it.
            let _above = graph.reading_out_of(graph.view_flag, "ImageViewer");
            // Its own first: what they stand for, given when it renders.
            let locals: Vec<(&str, &str, String)> = VIEWER_TOKENS.iter().filter(|(t, _)| t.starts_with('{'))
                .map(|(t, what)| (t.trim_start_matches('{').trim_end_matches('}'), *what, String::new())).collect();
            if r.changed() | crate::variables::complete(ui, &r, st.line(), &locals) { st.save_line(); }
            if let Some(s) = chosen {
                let (template, dir) = (st.line().clone(), render_dir());
                let frame = graph.frame().round() as i64;
                let shown = line_for(&template, s, &st.camera, frame, &dir.join(format!("render.{frame:04}.exr")), &dir.join("scene.usda"));
                ui.add(egui::Label::new(egui::RichText::new(shown).monospace().small().color(crate::properties::form::ink::DIM())).wrap());
            }
            ui.label(egui::RichText::new("On macOS a program started from the Dock does not see your shell's PATH: give the renderer's full path (…/Houdini.framework/Versions/Current/Resources/bin/husk, …/Arnold/bin/kick)").small());
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Image colour space");
                input_menu(ui, &mut st.input);
            });
            ui.separator();
            ui.label("Open an image");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut st.open_path).desired_width(300.0).hint_text("/path/to/image.exr"));
                if ui.button("Open").clicked() && !st.open_path.trim().is_empty() {
                    let p = PathBuf::from(st.open_path.trim());
                    let title = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    st.message.clear();
                    // Its values are as stored: shown from the space its kind
                    // is usually in (an 8-bit file sRGB), changeable in the menu.
                    st.input = crate::core::image_file::colour_space("", st.open_path.trim());
                    st.read(p, title, None);
                }
            });
        });
    st.show_settings = open;
}

/// Starts rendering the current frame of the scene with these settings.
fn start(
    st: &mut ImageViewerState,
    graph: &NodeGraphState,
    subnets: &crate::ice::IceGraphStore,
    settings: &SettingsInfo,
) {
    st.message.clear();
    if let Err(why) = crate::usd_scene::ready_to_render() {
        st.message = why;
        return;
    }
    let Some(prims) = scene(graph, subnets) else {
        st.message = "The view flag shows no scene".into();
        return;
    };
    // A stage first read by this cook: shown as boxes until it is read.
    if crate::usd_scene::any_reading() {
        st.message = "A stage is still being read: render when it is done".into();
        return;
    }
    let dir = render_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        st.message = format!("{}: {e}", dir.display());
        return;
    }
    let layer = dir.join("scene.usda");
    // What moves in the shutter, sampled at its open and close too.
    let motion = crate::live::motion(graph, subnets, graph.frame(), &prims);
    if let Err(e) = crate::live::write_scene(&prims, &motion, graph.frame(), &layer, &graph.scene) {
        st.message = format!("The scene could not be written: {e}");
        return;
    }
    let frame = graph.frame().round() as i64;
    let image = dir.join(format!("render.{frame:04}.exr"));
    let _ = std::fs::remove_file(&image);
    let _ = std::fs::remove_file(part_of(&image));
    // Its own first, then `{name}` as it comes down to the node viewed.
    let line = {
        let _o = graph.reading_out_of(graph.view_flag, "ImageViewer");
        line_for(&st.line().clone(), settings, &st.camera, frame, &image, &layer)
    };
    command::start(RUN_KEY, vec![line], Some(dir), vec![]);
    // What comes in is shown, whatever snapshot was.
    st.view.show_active();
    let camera = if st.camera.is_empty() {
        settings.camera.clone().unwrap_or_default()
    } else {
        st.camera.clone()
    };
    st.run = Some(Run {
        image,
        seen: None,
        title: format!("frame {frame}   {}   {camera}", settings.path),
        finished: false,
    });
}

/// The image shown written where the file browser said: `raw`, as rendered
/// (an `.exr` added when it has no extension); else as shown (`.png`). What
/// happened, for the status line.
pub fn save_chosen(st: &ImageViewerState, path: &Path, raw: bool) -> String {
    saved(&st.view, path, raw)
}

/// A Viewer tab's image saved where the file browser said, as `save_chosen`.
pub fn save_viewer(tab: usize, path: &Path, raw: bool) -> String {
    VIEWER_IMAGES.with(|all| match all.borrow().get(&tab) {
        Some(st) => saved(&st.view, path, raw),
        None => "The image was not saved: that Viewer shows no image now".into(),
    })
}

/// What `view` shows written to `path` (an extension added when it has
/// none): what happened, for the status line.
fn saved(view: &xms_image::ImageView, path: &Path, raw: bool) -> String {
    let path = if path.extension().is_none() {
        path.with_extension(if raw { "exr" } else { "png" })
    } else {
        path.to_path_buf()
    };
    match view.save(&path, raw) {
        Ok(()) => format!("Saved {}{}", path.display(), if raw { "" } else { " (as shown)" }),
        Err(e) => format!("The image was not saved: {e}"),
    }
}

/// The file browser asked where to save a view's image: raw as an `.exr`,
/// else as shown.
fn ask_save(browser: &mut crate::file_browser::FileBrowser, target: crate::file_browser::BrowseTarget, raw: bool) {
    let (title, exts, name): (&str, &[&str], &str) = if raw {
        ("Save raw image", &["exr"], "render.exr")
    } else {
        ("Save image as shown", &["png", "jpg", "tif"], "render.png")
    };
    browser.open(target, crate::file_browser::BrowseMode::Save, title, exts, name);
}

/// Renders live: the renderer started, once, then the scene written and
/// loaded; what changes after goes to it as it renders.
fn render_live(
    st: &mut ImageViewerState,
    graph: &NodeGraphState,
    subnets: &crate::ice::IceGraphStore,
    settings: &SettingsInfo,
    revision: u64,
    ipr: bool,
) -> Result<(), String> {
    crate::usd_scene::ready_to_render()?;
    let prims = scene(graph, subnets).ok_or("The view flag shows no scene")?;
    let prims = with_camera(prims, &settings.path, &st.camera);
    // A scene with no camera: through the Viewer's, at the settings'
    // resolution (else a camera of the renderer's own, framing the scene).
    let through = crate::core::render::cameras(&prims)
        .is_empty()
        .then(crate::live::viewer_look)
        .flatten()
        .map(|(world, fov)| crate::live::view(&graph.scene, world, fov, resolution(&prims, &settings.path)));
    if crate::usd_scene::any_reading() {
        return Err("A stage is still being read: render when it is done".into());
    }
    let motion = crate::live::motion(graph, subnets, graph.frame(), &prims);
    let renderer = crate::live::renderer_for(settings.renderer)
        .ok_or_else(|| format!("{} does not render live in Imago", settings.renderer))?;
    // The Image Viewer's render: the Viewer stops rendering.
    crate::live::set_in_viewer(false);
    crate::live::with(|l| {
        let s = crate::live::session_for(l, &renderer)?;
        s.render(
            prims,
            motion,
            &graph.scene,
            (revision, graph.frame().to_bits()),
            graph.frame(),
            ipr,
            through,
        )?;
        // Its own, even through the Viewer's view.
        s.for_image_viewer();
        Ok::<(), String>(())
    })?;
    st.live_camera = (settings.path.clone(), st.camera.clone());
    st.last_live = true;
    st.view.show_active();
    Ok(())
}

/// `prims` with `camera` (when one is chosen) as the camera of their
/// RenderSettings prim at `settings`: the camera the Image Viewer chose, which
/// a renderer in Imago takes from the layer.
fn with_camera(mut prims: Vec<crate::types::Prim>, settings: &str, camera: &str) -> Vec<crate::types::Prim> {
    if camera.is_empty() {
        return prims;
    }
    if let Some(r) = prims
        .iter_mut()
        .find(|p| p.path == settings)
        .and_then(|p| p.render.as_mut())
    {
        let r = Arc::make_mut(r);
        r.rels.remove("camera");
        r.target("camera", camera);
    }
    prims
}

/// The resolution of the RenderSettings prim at `settings`, else 1920 x 1080.
fn resolution(prims: &[crate::types::Prim], settings: &str) -> [u32; 2] {
    prims
        .iter()
        .find(|p| p.path == settings)
        .and_then(|p| p.render.as_ref()?.attrs.get("resolution"))
        .and_then(|a| {
            let t = a.literal.trim_matches(|c| c == '(' || c == ')');
            let (w, h) = t.split_once(',')?;
            Some([w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?])
        })
        .filter(|[w, h]| *w > 0 && *h > 0)
        .unwrap_or([1920, 1080])
}

/// The command line rendering one frame of a layer to an image: its template
/// with the tokens put in, an option whose token stands for nothing (no camera,
/// Karma's delegate) left out.
fn line_for(template: &str, settings: &SettingsInfo, camera: &str, frame: i64, image: &Path, layer: &Path) -> String {
    let camera = if camera.is_empty() {
        settings.camera.clone().unwrap_or_default()
    } else {
        camera.to_string()
    };
    let delegate = if settings.renderer == "arnold" {
        "HdArnoldRendererPlugin"
    } else {
        ""
    };
    let t = command::Tokens {
        usd: layer.display().to_string(),
        name: "ImageViewer".into(),
        start: frame,
        end: frame,
        frame,
        more: vec![
            ("image", image.display().to_string()),
            ("settings", settings.path.clone()),
            ("camera", camera),
            ("delegate", delegate.into()),
        ],
    };
    crate::core::vars::expand(&command::without_empty(template, &t), &t.locals())
}

/// Where husk writes its snapshots unless told otherwise: the image's name with
/// `_part` before its extension (`render.0012_part.exr`).
fn part_of(image: &Path) -> PathBuf {
    let stem = image
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = image
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    image.with_file_name(format!("{stem}_part{ext}"))
}

/// The image or its snapshot, whichever was written last, and when: a line that
/// writes snapshots beside the image (husk's `_part`) shows them too. The image
/// wins a tie: it is the finished frame.
fn newest(image: &Path) -> Option<(PathBuf, SystemTime)> {
    let at = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let part = part_of(image);
    match (at(image), at(&part)) {
        (Some(i), Some(p)) if p > i => Some((part, p)),
        (Some(i), _) => Some((image.to_path_buf(), i)),
        (None, Some(p)) => Some((part, p)),
        (None, None) => None,
    }
}

/// A render's image read again when the file changes, until it is finished.
fn poll(st: &mut ImageViewerState) {
    let Some(r) = &st.run else { return };
    if r.finished || st.busy {
        return;
    }
    let running = command::snapshot(RUN_KEY, 0).is_some_and(|s| s.state == State::Running);
    match newest(&r.image) {
        Some((path, w)) if r.seen != Some(w) => {
            let title = r.title.clone();
            st.read(path, title, Some(w));
        }
        // Up to date: done once the render is.
        _ if !running => {
            if let Some(r) = &mut st.run {
                r.finished = true;
            }
        }
        _ => {}
    }
}

/// The menu of the colour space the image is in: the config's rendering
/// space, or another of its spaces (an 8-bit sRGB image).
fn input_menu(ui: &mut egui::Ui, input: &mut String) {
    let colour = crate::colour::Colour::get();
    let label = if input.is_empty() {
        format!("Rendering: {} {}", colour.rendering(), crate::icons::CARET_DOWN)
    } else {
        format!("{input} {}", crate::icons::CARET_DOWN)
    };
    crate::menus::menu(ui, label, |ui| {
        if ui
            .radio(input.is_empty(), format!("The rendering space ({})", colour.rendering()))
            .clicked()
        {
            input.clear();
            ui.close();
        }
        ui.separator();
        for space in colour.spaces() {
            if ui.radio(*input == space, space.as_str()).clicked() {
                *input = space;
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("The colour space the images are in: the config's rendering space, what renders are in (ACEScg), or another for an image that is not a render (an 8-bit sRGB image)");
}

/// The image's display transform from colour space `from` (empty: the
/// rendering space) to a display and view: `None` when the config cannot make
/// it (then sRGB's curve shows it), with the reason printed.
fn display_transform(from: &str, v: &crate::colour::View) -> Option<xms_image::Transform> {
    use std::hash::{Hash, Hasher};
    let colour = crate::colour::Colour::get();
    let space = if from.is_empty() {
        colour.rendering()
    } else {
        from.to_string()
    };
    match colour.cpu(&space, v) {
        Ok(cpu) => {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (from, v).hash(&mut h);
            Some(xms_image::Transform {
                id: h.finish(),
                apply: std::sync::Arc::new(move |px: &mut [[f32; 4]]| cpu.apply(px)),
            })
        }
        Err(e) => {
            eprintln!("Image Viewer colour: {e}; shown through sRGB's curve");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn render_folders_left_behind_are_deleted() {
        // An id no program has (beyond the usual pid range).
        let gone = std::env::temp_dir().join(format!("{RENDER_DIR}{}", 4_000_000_000u32));
        let mine = render_dir();
        std::fs::create_dir_all(&gone).unwrap();
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::write(mine.join("scene.usda"), "#usda 1.0").unwrap();
        clean_up_left_behind();
        assert!(!gone.exists() && mine.exists(), "only folders of programs not running");
        clean_up();
        assert!(!mine.exists(), "its own when it closes");
    }

    #[test]
    fn a_frame_is_rendered_with_the_settings_and_camera_chosen() {
        let (husk, kick) = (VIEWER_PRESETS[0].1, VIEWER_PRESETS[1].1);
        let s = SettingsInfo {
            path: "/Render/Settings".into(),
            camera: None,
            renderer: "karma",
            named: true,
        };
        let line = line_for(
            husk,
            &s,
            "",
            12,
            Path::new("/tmp/r/render.0012.exr"),
            Path::new("/tmp/r/scene.usda"),
        );
        assert_eq!(line, "husk -s \"/Render/Settings\" -f 12 -n 1 -V 2a --snapshot 2 --snapshot-suffix \"\" -o \"/tmp/r/render.0012.exr\" \"/tmp/r/scene.usda\"", "Karma, no camera known: no -R, no -c");
        let arnold = SettingsInfo {
            renderer: "arnold",
            camera: Some("/cam".into()),
            ..s
        };
        let line = line_for(husk, &arnold, "/shot/cam2", 1, Path::new("o.exr"), Path::new("l.usda"));
        assert!(
            line.starts_with("husk -R HdArnoldRendererPlugin -s \"/Render/Settings\" -c \"/shot/cam2\" -f 1"),
            "{line}"
        );
        let line = line_for(kick, &arnold, "", 3, Path::new("o.exr"), Path::new("l.usda"));
        assert_eq!(
            line, "kick -i \"l.usda\" -frame 3 -c \"/cam\" -o \"o.exr\" -dw -dp -v 2",
            "the settings' camera when none is chosen"
        );
        // A name set nowhere is left for the shell; the environment's own
        // (`$HOME`) are put in by Imago (see `core::vars`).
        let line = line_for(
            "/opt/my/render $USD $F4 > $XMS_NOT_SET_ANYWHERE/log",
            &arnold,
            "",
            7,
            Path::new("o.exr"),
            Path::new("l.usda"),
        );
        assert_eq!(
            line, "/opt/my/render l.usda 0007 > $XMS_NOT_SET_ANYWHERE/log",
            "a custom line"
        );
    }

    /// husk's snapshots, beside the image as `_part` (an older husk line), or
    /// the image itself: whichever was written last is shown.
    #[test]
    fn the_newest_of_the_image_and_its_snapshot_is_shown() {
        let dir = std::env::temp_dir().join(format!("xms_viewer_newest_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("render.0012.exr");
        assert_eq!(part_of(&image), dir.join("render.0012_part.exr"));
        assert!(newest(&image).is_none());
        std::fs::write(part_of(&image), "snapshot").unwrap();
        assert_eq!(newest(&image).unwrap().0, part_of(&image), "only the snapshot yet");
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&image, "frame").unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&image)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert_eq!(newest(&image).unwrap().0, image, "the finished frame, written after");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
