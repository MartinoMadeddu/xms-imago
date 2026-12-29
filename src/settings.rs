//! File > Settings: Imago's settings in one window, a page for each part of
//! the program, listed on its left. Each setting is kept where its part keeps
//! it (the scene's up axis, unit and rate with the graph, the Viewer's colour
//! in `colour`, its navigation in `navigation.txt`, where renderers are
//! installed in `core::renderers`).

use crate::hold_menu::HoldCombo;

/// A page of the Settings window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Scene,
    Viewer,
    Renderers,
    Interface,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::General,
        Page::Scene,
        Page::Viewer,
        Page::Renderers,
        Page::Interface,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Scene => "Scene",
            Page::Viewer => "Viewer",
            Page::Renderers => "Renderers",
            Page::Interface => "Interface",
        }
    }
}

fn open_id() -> egui::Id {
    egui::Id::new("settings_window_open")
}

/// Show the Settings window at a page.
pub fn open(ctx: &egui::Context, page: Page) {
    ctx.data_mut(|d| d.insert_temp(open_id(), Some(page)));
}

/// The Settings window, while it is open. `scene`: the graph's, saved with
/// it; `nav`: the Viewer's navigation, saved when it changes.
pub fn window(
    ctx: &egui::Context,
    scene: &mut crate::node_graph::SceneRange,
    nav: &mut crate::viewport::nav::NavSettings,
) {
    let Some(mut page) = ctx.data(|d| d.get_temp::<Option<Page>>(open_id())).flatten() else {
        return;
    };
    let mut open = true;
    crate::menus::at_pointer(ctx, egui::Window::new("Settings"), "settings")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(110.0);
                    for p in Page::ALL {
                        ui.selectable_value(&mut page, p, p.label());
                    }
                });
                ui.separator();
                ui.vertical(|ui| match page {
                    Page::General => general(ui),
                    Page::Scene => scene_page(ui, scene),
                    Page::Viewer => viewer(ui, nav),
                    Page::Renderers => renderers(ui, scene),
                    Page::Interface => {
                        crate::theme::settings(ui);
                        ui.add_space(14.0);
                        crate::ui_scale::settings(ui);
                        ui.add_space(14.0);
                        crate::icons::settings(ui);
                    }
                });
            });
        });
    ctx.data_mut(|d| d.insert_temp(open_id(), open.then_some(page)));
}

/// What a double-click on an operator does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum DoubleClick {
    /// Its Parameters in a window of their own, pinned to it.
    Window,
    /// Into the graph it holds (ICE, MaterialX, a compound), as Enter does.
    GoInside,
    /// Into the graph of one that holds one; the Parameters window of the
    /// others. The default.
    #[default]
    Both,
}

static DOUBLE_CLICK: std::sync::Mutex<Option<DoubleClick>> = std::sync::Mutex::new(None);

fn double_click_file() -> Option<std::path::PathBuf> {
    crate::file_browser::config_path("double_click.txt")
}

/// What a double-click on an operator does, as chosen (kept between
/// sessions).
pub fn double_click() -> DoubleClick {
    let mut g = DOUBLE_CLICK.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(|| {
        match double_click_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .as_deref()
            .map(str::trim)
        {
            Some("inside") => DoubleClick::GoInside,
            Some("window") => DoubleClick::Window,
            _ => DoubleClick::Both,
        }
    })
}

fn set_double_click(d: DoubleClick) {
    if let Ok(mut g) = DOUBLE_CLICK.lock() {
        *g = Some(d);
    }
    if let Some(f) = double_click_file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let word = match d {
            DoubleClick::Window => "window\n",
            DoubleClick::GoInside => "inside\n",
            DoubleClick::Both => "both\n",
        };
        let _ = std::fs::write(f, word);
    }
}

/// What the Viewer starts with, as chosen in Settings > Viewer (kept between
/// sessions): its shading, and Show all geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewerDefaults {
    pub shading: crate::viewport::display::DisplayMode,
    pub show_all_geometry: bool,
    /// Curve Shading: curves as shaded ribbons.
    pub curve_shading: bool,
}

impl Default for ViewerDefaults {
    fn default() -> Self {
        ViewerDefaults {
            shading: crate::viewport::display::DisplayMode::HiddenLine,
            show_all_geometry: false,
            curve_shading: false,
        }
    }
}

fn viewer_defaults_file() -> Option<std::path::PathBuf> {
    crate::file_browser::config_path("viewer_defaults.txt")
}

/// The Viewer's defaults, read from their file (Hidden Lines, Show all
/// geometry off, when there is none).
pub fn viewer_defaults() -> ViewerDefaults {
    use crate::viewport::display::DisplayMode;
    let mut d = ViewerDefaults::default();
    let text = viewer_defaults_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    for line in text.lines() {
        match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("shading", v)) => {
                if let Some(m) = DisplayMode::ALL.into_iter().find(|m| m.label() == v) {
                    d.shading = m;
                }
            }
            Some(("show_all_geometry", v)) => d.show_all_geometry = v == "1",
            Some(("curve_shading", v)) => d.curve_shading = v == "1",
            _ => {}
        }
    }
    d
}

fn set_viewer_defaults(d: ViewerDefaults) {
    if let Some(f) = viewer_defaults_file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "shading={}\nshow_all_geometry={}\ncurve_shading={}\n",
            d.shading.label(),
            d.show_all_geometry as u8,
            d.curve_shading as u8
        );
        let _ = std::fs::write(f, text);
    }
}

/// Settings > Viewer, Textures: the size images are shown at in Textured
/// mode, and the GPU memory the scene's textures may take.
fn viewer_textures(ui: &mut egui::Ui) {
    use crate::viewport::textures;
    let dim = crate::properties::form::ink::DIM();
    let (mut size, mut mb) = (textures::size(), (textures::budget() / (1024 * 1024)) as u32);
    let before = (size, mb);
    ui.strong("Textures");
    ui.horizontal(|ui| {
        ui.label("Texture Size");
        let choices = [(512u32, "512"), (1024, "1024"), (2048, "2048")];
        crate::properties::form::choice_widget(ui, egui::Id::new("settings_texture_size"), &mut size, &choices);
    })
    .response
    .on_hover_text("The largest side a texture is shown at in Textured mode: smaller is quicker to load and takes less memory. Changing it reads every texture again");
    ui.horizontal(|ui| {
        ui.label("Texture Memory");
        ui.add(egui::DragValue::new(&mut mb).range(64..=16384).speed(16.0).suffix(" MB"));
    })
    .response
    .on_hover_text("The GPU memory the scene's textures may take. Over it, the largest are shown smaller until all fit; the Memory overlay shows what they take");
    if (size, mb) != before {
        textures::set(size, mb);
    }
    ui.label(
        egui::RichText::new("Textured mode is a preview: what renders is the full textures")
            .small()
            .color(dim),
    );
    ui.add_space(8.0);
}

/// Settings > Viewer, Playback: the memory a sequence's frames read ahead
/// may take (`crate::playback_cache`).
fn playback(ui: &mut egui::Ui) {
    let dim = crate::properties::form::ink::DIM();
    let mut gb = crate::playback_cache::budget_mb() as f64 / 1024.0;
    let before = gb;
    ui.strong("Playback");
    ui.horizontal(|ui| {
        ui.label("Playback Cache");
        ui.add(egui::DragValue::new(&mut gb).range(0.25..=1024.0).speed(0.25).max_decimals(2).suffix(" GB"));
    })
    .response
    .on_hover_text("The memory an image sequence's frames may take while it plays, read ahead of the playhead and kept to loop. Only while a Load Image is viewed: anything else viewed lets it go");
    if gb != before {
        crate::playback_cache::set_budget_mb((gb * 1024.0).round() as u64);
    }
    let used = crate::playback_cache::kept_bytes() as f64 / (1024.0 * 1024.0 * 1024.0);
    ui.label(
        egui::RichText::new(format!(
            "{used:.1} GB kept now. A quarter of this computer's memory to start with ({:.1} GB)",
            crate::playback_cache::default_mb() as f64 / 1024.0
        ))
        .small()
        .color(dim),
    );
    ui.add_space(8.0);
}

fn hair_file() -> Option<std::path::PathBuf> {
    crate::file_browser::config_path("curve_shading.txt")
}

/// Curve Shading's look, read from its file (the defaults when there is
/// none), and put in use.
pub fn load_hair_look() {
    use crate::viewport::display::{set_hair_look, HairLook};
    let mut h = HairLook::default();
    let text = hair_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else {
            continue;
        };
        let nums: Vec<f32> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        match (k, nums.as_slice()) {
            ("colour", [r, g, b]) => h.colour = [*r, *g, *b],
            ("highlight", [x]) => h.highlight = *x,
            ("highlight_width", [x]) => h.highlight_width = *x,
            ("root_darkening", [x]) => h.root_darkening = *x,
            _ => {}
        }
    }
    set_hair_look(h);
}

fn save_hair_look(h: crate::viewport::display::HairLook) {
    if let Some(f) = hair_file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "colour={} {} {}\nhighlight={}\nhighlight_width={}\nroot_darkening={}\n",
            h.colour[0], h.colour[1], h.colour[2], h.highlight, h.highlight_width, h.root_darkening
        );
        let _ = std::fs::write(f, text);
    }
}

/// Settings > Viewer, Curve Shading: how hair is lit when the Viewer draws
/// curves as ribbons. Changes show at once.
fn hair_look_ui(ui: &mut egui::Ui) {
    use crate::viewport::display::{hair_look, set_hair_look, HairLook};
    let dim = crate::properties::form::ink::DIM();
    let now = hair_look();
    let mut h = now;
    ui.strong("Curve Shading");
    ui.horizontal(|ui| {
        ui.label("Hair Colour");
        ui.color_edit_button_rgb(&mut h.colour)
            .on_hover_text("The colour curves are drawn in as ribbons (not those with a look of their own, or coloured by a mask or an attribute)");
    });
    ui.horizontal(|ui| {
        ui.label("Highlight");
        ui.add(egui::Slider::new(&mut h.highlight, 0.0..=1.0))
            .on_hover_text("The highlight along the strands: 0 none, 1 bright");
    });
    ui.horizontal(|ui| {
        ui.label("Highlight Width");
        ui.add(egui::Slider::new(&mut h.highlight_width, 0.0..=1.0))
            .on_hover_text("How broad the highlight is: 0 a thin line, 1 broad");
    });
    ui.horizontal(|ui| {
        ui.label("Root Darkening");
        ui.add(egui::Slider::new(&mut h.root_darkening, 0.0..=1.0))
            .on_hover_text("How much darker the hair is towards the root: 0 not at all, 1 black at the root");
    });
    if ui
        .button("Reset")
        .on_hover_text("Curve Shading's look as Imago starts it")
        .clicked()
    {
        h = HairLook::default();
    }
    if h != now {
        set_hair_look(h);
        save_hair_look(h);
    }
    ui.label(
        egui::RichText::new("How the Viewer lights curves drawn as ribbons (the Shading menu's Curve Shading)")
            .small()
            .color(dim),
    );
    ui.add_space(8.0);
}

/// Settings > Viewer, Start with: the shading and Show all geometry a new
/// Imago starts with. Changing them changes nothing until then.
fn viewer_start(ui: &mut egui::Ui) {
    use crate::viewport::display::DisplayMode;
    let dim = crate::properties::form::ink::DIM();
    let id = egui::Id::new("settings_viewer_defaults");
    let now: ViewerDefaults = ui.data(|d| d.get_temp(id)).unwrap_or_else(viewer_defaults);
    let mut d = now;
    ui.strong("Start with");
    ui.horizontal(|ui| {
        ui.label("Shading");
        let choices: Vec<(DisplayMode, &str)> = DisplayMode::ALL.iter().map(|m| (*m, m.label())).collect();
        crate::properties::form::choice_widget(ui, egui::Id::new("settings_viewer_shading"), &mut d.shading, &choices);
    });
    ui.horizontal(|ui| {
        crate::properties::form::check(ui, &mut d.show_all_geometry)
            .on_hover_text("Every composed stage drawn as geometry, not closed prims as their boxes: the Scene Explorer's toggle, on to start with");
        ui.label("Show all geometry");
    });
    ui.horizontal(|ui| {
        crate::properties::form::check(ui, &mut d.curve_shading)
            .on_hover_text("Curves drawn as ribbons at their widths, lit as hair, in the shaded modes: the Shading menu's Curve Shading, on to start with");
        ui.label("Curve Shading");
    });
    if d != now {
        set_viewer_defaults(d);
    }
    ui.data_mut(|m| m.insert_temp(id, d));
    ui.label(
        egui::RichText::new("What a new Imago's Viewer starts with: its menus change them for now")
            .small()
            .color(dim),
    );
    ui.add_space(8.0);
}

/// The General page: how the graphs answer the mouse.
fn general(ui: &mut egui::Ui) {
    let dim = crate::properties::form::ink::DIM();
    ui.strong("Node Graph");
    let now = double_click();
    let mut pick = now;
    ui.horizontal(|ui| {
        ui.label("Double-click an operator");
        crate::properties::form::choice_widget(
            ui,
            egui::Id::new("settings_double_click"),
            &mut pick,
            &[
                (DoubleClick::Window, "Parameters window"),
                (DoubleClick::GoInside, "Go inside"),
                (DoubleClick::Both, "Go inside, else Parameters window"),
            ],
        );
    });
    if pick != now {
        set_double_click(pick);
    }
    ui.label(
        egui::RichText::new(
            "Parameters window: its parameters in a floating window, pinned to it (one per operator). \
             Go inside: into an ICE, MaterialX or compound's graph. Go inside, else Parameters window: \
             into the graph of one that holds one, the window of the others. Enter or ↓ always goes inside",
        )
        .small()
        .color(dim),
    );
}

/// Units a scene can be in, as USD states them (`metersPerUnit`).
const UNITS: [(f64, &str); 6] = [
    (1.0, "Metres"),
    (0.01, "Centimetres"),
    (0.001, "Millimetres"),
    (0.1, "Decimetres"),
    (0.0254, "Inches"),
    (0.3048, "Feet"),
];

/// The scene's up axis, unit and rate: what its layers say (Write USD's,
/// renders'), each stage put in them where Imago shows it.
fn scene_page(ui: &mut egui::Ui, scene: &mut crate::node_graph::SceneRange) {
    use crate::node_graph::UpAxis;
    let dim = crate::properties::form::ink::DIM();
    ui.strong("Scene");
    egui::Grid::new("settings_scene").num_columns(2).show(ui, |ui| {
        ui.label("Up axis");
        egui::ComboBox::from_id_salt("settings_up_axis")
            .selected_text(scene.up_axis.token())
            .show_ui_hold(ui, |ui| {
                for a in UpAxis::ALL {
                    ui.selectable_value(&mut scene.up_axis, a, a.token());
                }
            });
        ui.end_row();
        ui.label("Unit");
        let now = UNITS
            .iter()
            .find(|u| (u.0 - scene.meters_per_unit).abs() < 1e-9)
            .map_or_else(|| format!("{} m", scene.meters_per_unit), |u| u.1.to_string());
        egui::ComboBox::from_id_salt("settings_unit")
            .selected_text(now)
            .show_ui_hold(ui, |ui| {
                for (m, name) in UNITS {
                    ui.selectable_value(&mut scene.meters_per_unit, m, name);
                }
            });
        ui.end_row();
        ui.label("Frames a second");
        crate::timeline::ui::scene_rate(ui, scene, "settings_scene_rate");
        ui.end_row();
    });
    ui.label(
        egui::RichText::new(
            "Saved with the scene. Imago works in Y-up metres; every layer it writes (Write USD, a render) says these, \
             with each stage where Imago shows it. A stage of another rate is retimed to the scene's by seconds, as \
             USD does, and its Load USD says so",
        )
        .small()
        .color(dim),
    );
}

fn viewer(ui: &mut egui::Ui, nav: &mut crate::viewport::nav::NavSettings) {
    // Its tabs: the Viewer's settings, and the overlays over it.
    let tab_id = egui::Id::new("settings_viewer_tab");
    let mut tab: usize = ui.data(|d| d.get_temp(tab_id)).unwrap_or(0);
    crate::properties::form::tabs(
        ui,
        "settings_viewer_tabs",
        &[("General", None), ("Overlays", None), ("Renderers", None)],
        &mut tab,
    );
    ui.data_mut(|d| d.insert_temp(tab_id, tab));
    ui.add_space(6.0);
    if tab == 2 {
        viewport_renderers(ui);
        return;
    }
    if tab == 1 {
        ui.strong("Overlay info");
        ui.label(
            egui::RichText::new("Shown at the Viewer's top right")
                .small()
                .color(crate::properties::form::ink::DIM()),
        );
        ui.add_space(4.0);
        crate::viewer::info::settings(ui);
        return;
    }
    viewer_start(ui);
    hair_look_ui(ui);
    let dim = crate::properties::form::ink::DIM();
    ui.strong("Navigation");
    let before = *nav;
    ui.horizontal(|ui| {
        ui.label("Style");
        egui::ComboBox::from_id_salt("settings_nav_style")
            .selected_text(nav.style.label())
            .show_ui_hold(ui, |ui| {
                for style in crate::viewport::nav::NavStyle::ALL {
                    ui.selectable_value(&mut nav.style, style, style.label());
                }
            })
            .response
            .on_hover_text("The keys and mouse buttons that move the Viewer's camera, as the program named has them");
    });
    ui.checkbox(&mut nav.invert_zoom, "Invert zoom drag");
    if *nav != before {
        nav.save();
    }
    ui.label(
        egui::RichText::new("The ? at the Viewer's top left shows the keys")
            .small()
            .color(dim),
    );
    ui.add_space(8.0);

    viewer_textures(ui);
    playback(ui);

    ui.strong("Colour");
    let mut follows = crate::colour::viewer_follows();
    if ui
        .checkbox(&mut follows, "As Image Viewer")
        .on_hover_text("The Viewer shows the view and display the Image Viewer's menus choose: one colour for both")
        .changed()
    {
        crate::colour::set_viewer_follows(follows);
    }
    ui.add_enabled_ui(!follows, |ui| {
        ui.horizontal(|ui| {
            ui.label("View and display");
            crate::colour::menus(ui, crate::colour::Pane::Viewer);
        });
    });
    ui.label(egui::RichText::new(crate::colour::about()).small().color(dim));
    ui.label(
        egui::RichText::new(
            "OpenColorIO's: the config is $OCIO's when it names one, else Imago's own (see docs/colour.md)",
        )
        .small()
        .color(dim),
    );
}

/// Each renderer that renders in the Viewer: the settings it renders with
/// when the scene has none of its own.
fn viewport_renderers(ui: &mut egui::Ui) {
    let dim = crate::properties::form::ink::DIM();
    egui::ScrollArea::vertical().show(ui, |ui| {
        // Each renderer that renders in the Viewer: the settings it renders
        // with when the scene has none.
        for d in crate::core::renderers::definitions()
            .into_iter()
            .filter(|d| d.live.is_some())
        {
            let mut r = crate::live::viewport_settings(&d.name);
            let before = r.clone();
            let id = egui::Id::new(("viewport_render_open", d.name.as_str()));
            egui::CollapsingHeader::new(&d.label).id_salt(id).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "What {} renders the Viewer with when the scene has no Render Settings of its own",
                        d.label
                    ))
                    .color(dim),
                );
                crate::properties::render::settings_rows(ui, &mut r, Some(&d));
            });
            if r != before {
                crate::live::set_viewport_settings(r);
            }
        }
    });
}

/// Arnold's Autodesk analytics, in Imago's process: off unless turned on,
/// the environment's `ARNOLD_ADP_DISABLE` over both. Counts from the next
/// start: Arnold reads it when it is loaded.
fn arnold_analytics_row(f: &mut crate::properties::form::Rows) {
    use crate::core::renderers::{arnold_analytics, arnold_analytics_outside, set_arnold_analytics, ADP};
    use crate::properties::form::Status;
    let outside = arnold_analytics_outside();
    let hint = format!(
        "Autodesk's analytics (ADP) in Arnold rendering inside Imago, and the privacy window it opens. Off: {ADP}=1 as Imago starts. On some systems (Rocky Linux 8) it aborts Imago while rendering. Arnold reads it when it is loaded: a change counts from Imago's next start. {ADP} in the environment wins"
    );
    f.enabled(outside.is_none(), |f| {
        let mut on = arnold_analytics();
        if f.toggle("Autodesk Analytics", Some(hint.as_str()), &mut on).changed() {
            set_arnold_analytics(on);
        }
    });
    match outside {
        Some(v) => {
            let by = crate::env_file::set_by(ADP).map_or("the environment".into(), |f| f.display().to_string());
            f.status(Status::Info, format!("Set by {by}: {ADP}={v}"))
        }
        None => {
            let now = std::env::var(ADP).is_ok_and(|v| v.trim() == "0");
            if now != arnold_analytics() {
                f.status(Status::Info, "From Imago's next start");
            }
        }
    }
}

/// Each renderer: whether it is on this machine and what is wrong, where it
/// is installed (for one rendering in Imago), its definition; your folder.
/// What each renders the Viewer with is the Viewer page's, Renderers tab.
fn renderers(ui: &mut egui::Ui, scene: &mut crate::node_graph::SceneRange) {
    use crate::core::renderers;
    use crate::properties::form::{group, Status};
    let dim = crate::properties::form::ink::DIM();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let env = crate::materialx::renderer_shaders_from_env();
        group(ui, "Shaders", Some("Renderers' own shaders as MaterialX nodes, in MaterialX graphs: those Imago ships (ai_standard_volume), and, from the SDK, every one the renderer's MaterialX definitions have (Arnold's materialx/arnold/nodedefs.mtlx), named with its prefix (ai_) and listed under the renderer in the add menu"), |f| {
            let hint = format!("Saved with the graph. {}=1 in the environment turns it on for every graph, as a wrapper launching Imago would", crate::materialx::RENDERER_SHADERS);
            f.enabled(!env, |f| {
                let mut on = scene.renderer_shaders || env;
                if f.toggle("Load from SDK", Some(hint.as_str()), &mut on).changed() {
                    scene.renderer_shaders = on;
                }
            });
            if env {
                f.status(Status::Info, format!("On: {}=1", crate::materialx::RENDERER_SHADERS));
            }
            for n in crate::materialx::shader_notes() {
                f.status(Status::Info, n);
            }
        });
        for d in renderers::definitions() {
            group(ui, &d.label, Some(d.about.as_str()), |f| {
                if let Some(folder) = &d.folder {
                    // Typed, then set when the field is left: each change
                    // looks for the renderers again.
                    let var = folder.variable.as_str();
                    let id = egui::Id::new(("renderer_folder", var));
                    let mut text = f
                        .ui
                        .ctx()
                        .data(|m| m.get_temp::<String>(id))
                        .unwrap_or_else(|| renderers::folder_var(var).unwrap_or_default());
                    let env = std::env::var(var).ok().filter(|v| !v.is_empty());
                    let hint = format!(
                        "Where {} is installed: ${var} inside Imago, its bin/ on the PATH of the command lines it runs. Empty: ${var} from the environment ({}). Programs opened from the Finder or the Dock on macOS do not see variables set in a shell's profile, so set it here",
                        d.label,
                        env.as_deref().unwrap_or("not set")
                    );
                    let shown = env.map(|e| format!("${var}: {e}")).unwrap_or_else(|| format!("${var} is not set"));
                    let r = f.text(&folder.label, Some(hint.as_str()), &mut text, &shown);
                    if r.lost_focus() {
                        renderers::set_folder(var, &text);
                        f.ui.ctx().data_mut(|m| m.remove::<String>(id));
                    } else if r.changed() {
                        f.ui.ctx().data_mut(|m| m.insert_temp(id, text));
                    }
                }
                crate::properties::render::definition_rows(f, &d);
                if d.live.as_ref().is_some_and(|l| l.backend == "arnold") {
                    arnold_analytics_row(f);
                }
            });
        }
        for e in renderers::errors() {
            crate::properties::form::status_label(ui, Status::Bad, &e);
        }
        ui.add_space(6.0);
        if let Some(dir) = renderers::folder() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Your definitions: {}", dir.display())).small().color(dim));
                if ui.small_button("Open").on_hover_text("Show the folder (made if it is not there)").clicked() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = crate::docs::show(&dir);
                }
            });
        }
        ui.label(
            egui::RichText::new("$XMS_RENDERERS names another folder. See docs/renderers.md, Renderer definitions")
                .small()
                .color(dim),
        );
    });
}
