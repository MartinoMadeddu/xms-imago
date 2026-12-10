//! The Script Editor: Python typed or loaded, run on the open graph
//! (`python::run_in`), its output and errors under it. A run is one step of
//! History, as any change made in one frame. What it defines stays for the
//! next run. The text is the graph's (`NodeGraphState::script`): saved with
//! it, gone with File > New. A pane, or a window of its own (`window`), as a
//! double-clicked node's Parameters. Also the menus scripts add to the menu
//! bar (`menus`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::ice::IceGraphStore;
use crate::node_graph::NodeGraphState;

#[derive(Default)]
struct Editor {
    /// The file it was last loaded from or saved to, shown and saved to again
    file: String,
}

thread_local! {
    static EDITOR: RefCell<Editor> = RefCell::new(Editor::default());
}

const HINT: &str = "# Python, with the xms module (docs/python-api.md). Ctrl+Enter runs it:\n\
# root = xms.node(\"/\")\n# cube = root.create_node(\"Cube\")\n# cube.parm(\"size\").set(2)\n\
# Kept with the graph when it is saved.";

/// Whether the Script Editor's window is open.
static WINDOW: AtomicBool = AtomicBool::new(false);

/// The example scripts Imago ships with (File > Examples > Python): their
/// names and text.
pub const EXAMPLES: &[(&str, &str)] = &[
    ("Build a scene", include_str!("../assets/python/01_build_a_scene.py")),
    (
        "Keys and references",
        include_str!("../assets/python/02_keys_and_references.py"),
    ),
    ("Read the scene", include_str!("../assets/python/03_read_the_scene.py")),
    (
        "ICE: noise colour",
        include_str!("../assets/python/04_ice_noise_colour.py"),
    ),
    ("A studio menu", include_str!("../assets/python/05_studio_menu.py")),
];

/// An example chosen from the menu, put in the editor next frame.
static PICKED: std::sync::Mutex<Option<usize>> = std::sync::Mutex::new(None);

/// Example `k` to be put in the Script Editor, its window opened.
pub fn pick_example(k: usize) {
    if let Ok(mut p) = PICKED.lock() {
        *p = Some(k);
    }
}

/// What an example does: its first line, `# ` off.
pub fn example_hint(text: &str) -> &str {
    text.lines().next().unwrap_or_default().trim_start_matches("# ")
}

/// The example picked put in the editor. Other text there is kept in the
/// config folder first (`script_editor_before_example.py`), and the output
/// says so.
fn take_example(graph: &mut NodeGraphState) {
    let Some(k) = PICKED.lock().ok().and_then(|mut p| p.take()) else {
        return;
    };
    let Some((name, text)) = EXAMPLES.get(k) else {
        return;
    };
    let before = graph.script.trim();
    if !before.is_empty() && !EXAMPLES.iter().any(|(_, t)| t.trim() == before) {
        if let Some(file) = crate::file_browser::config_path("script_editor_before_example.py") {
            if std::fs::write(&file, &graph.script).is_ok() {
                crate::python::note(&format!("# The text it held is kept in {}\n", file.display()));
            }
        }
    }
    graph.script = text.to_string();
    crate::python::note(&format!("# Example: {name}. Ctrl+Enter runs it\n"));
    WINDOW.store(true, Ordering::Relaxed);
}

/// The Script Editor in a window of its own (Window > Script Editor's ⧉).
pub fn open_window() {
    WINDOW.store(true, Ordering::Relaxed);
}

/// The window, when open: not a pane, so not docked into the layout.
pub fn window(
    ctx: &egui::Context,
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    path: &mut Option<PathBuf>,
) {
    take_example(graph);
    let mut open = WINDOW.load(Ordering::Relaxed);
    if !open {
        return;
    }
    egui::Window::new("Script Editor")
        .id(egui::Id::new("script_editor_window"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size(egui::vec2(640.0, 520.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(crate::properties::form::ink::PANEL_BG())
                .inner_margin(4.0)
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.push_id("script_editor_window_body", |ui| draw(ui, graph, subnets, path));
                });
        });
    WINDOW.store(open, Ordering::Relaxed);
}

/// The editor: the text above, the output below, both as tall as the space
/// they are given lets them.
pub fn draw(ui: &mut egui::Ui, graph: &mut NodeGraphState, subnets: &mut IceGraphStore, path: &mut Option<PathBuf>) {
    if !crate::python::available() {
        ui.add_space(8.0);
        ui.label(
            "This Imago was built without Python (--no-default-features): build it with the python feature to run scripts here.",
        );
        return;
    }
    EDITOR.with(|e| {
        let mut e = e.borrow_mut();
        let text_id = ui.id().with("script_text");
        // Ctrl+Enter (⌘↩) while typing: run, the newline not typed
        let mut run = ui.memory(|m| m.has_focus(text_id))
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        let mut whole = false;
        ui.horizontal(|ui| {
            if ui
                .button("▶ Run")
                .on_hover_text("Run the selection, or all of it (Ctrl+Enter)")
                .clicked()
            {
                run = true;
            }
            if ui.button("Run all").clicked() {
                (run, whole) = (true, true);
            }
            ui.separator();
            if ui.button("Clear output").clicked() {
                crate::python::clear_log();
            }
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut e.file)
                    .hint_text("/path/to/script.py")
                    .desired_width(220.0),
            );
            if ui
                .button("Load")
                .on_hover_text("The file's text in place of this")
                .clicked()
            {
                match std::fs::read_to_string(e.file.trim()) {
                    Ok(t) => graph.script = t,
                    Err(err) => say_error(&format!("{}: {err}", e.file.trim())),
                }
            }
            if ui
                .button("Save")
                .on_hover_text("This text written to the file")
                .clicked()
            {
                if let Err(err) = std::fs::write(e.file.trim(), &graph.script) {
                    say_error(&format!("{}: {err}", e.file.trim()));
                }
            }
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                crate::theme::scripting_area_button,
            );
        });
        // The text gets 60% of the height, the output the rest
        let gap = ui.spacing().item_spacing.y * 2.0 + 6.0;
        let room = (ui.available_height() - gap).max(120.0);
        let input_h = (room * 0.6).round();
        let output_h = room - input_h;
        let width = ui.available_width();
        let mut selected: Option<String> = None;
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let mut layouter = |ui: &egui::Ui, t: &dyn egui::TextBuffer, wrap: f32| {
            crate::code_colours::layout(
                ui,
                t.as_str(),
                crate::code_colours::Lang::Python,
                font.clone(),
                wrap,
                None,
            )
        };
        crate::theme::scripting_area(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("script_input")
                .max_height(input_h)
                .min_scrolled_height(input_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let out = egui::TextEdit::multiline(&mut graph.script)
                        .id(text_id)
                        .code_editor()
                        .layouter(&mut layouter)
                        .hint_text(HINT)
                        .min_size(egui::vec2(width, input_h))
                        .desired_width(f32::INFINITY)
                        .lock_focus(true)
                        .show(ui);
                    if let Some(r) = out.cursor_range.filter(|r| !r.is_empty()) {
                        let [a, b] = r.sorted_cursors();
                        let chars: Vec<char> = graph.script.chars().collect();
                        let (a, b) = (a.index.0.min(chars.len()), b.index.0.min(chars.len()));
                        selected = Some(chars[a..b].iter().collect());
                    }
                });
        });
        ui.separator();
        // The output, the newest at the bottom
        let mut log = crate::python::log();
        crate::theme::scripting_area(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("script_output")
                .max_height(output_h)
                .min_scrolled_height(output_h)
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut log)
                            .code_editor()
                            .min_size(egui::vec2(width, output_h))
                            .desired_width(f32::INFINITY)
                            .hint_text("What scripts print, and their errors"),
                    );
                });
        });
        if run {
            let source = if whole { None } else { selected }.unwrap_or_else(|| graph.script.clone());
            let name = if e.file.trim().is_empty() {
                "<Script Editor>".to_string()
            } else {
                e.file.trim().to_string()
            };
            crate::python::run_in(graph, subnets, path, &source, &name);
        }
    });
}

fn say_error(s: &str) {
    eprintln!("Script Editor: {s}");
}

// SCRIPTS' MENUS

/// A script's menu item chosen this frame: (menu, label), run before the
/// next frame's interface (`python::frame`).
static CHOSEN: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// The item chosen, once.
pub fn chosen() -> Option<(String, String)> {
    CHOSEN.lock().ok().and_then(|mut c| c.take())
}

/// A shortcut as scripts write it (`Ctrl+Shift+P`, `Alt+F5`); `Ctrl` is
/// Cmd on a Mac.
pub fn shortcut(text: &str) -> Option<egui::KeyboardShortcut> {
    let mut m = egui::Modifiers::NONE;
    let mut key = None;
    for part in text.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "cmd" | "command" => m = m | egui::Modifiers::COMMAND,
            "shift" => m = m | egui::Modifiers::SHIFT,
            "alt" | "option" => m = m | egui::Modifiers::ALT,
            _ => key = egui::Key::from_name(part),
        }
    }
    key.map(|k| egui::KeyboardShortcut::new(m, k))
}

/// The scripts' menus, in the menu bar after Help; and their shortcuts,
/// pressed with no field typed in.
pub fn menus(ui: &mut egui::Ui) {
    let items = crate::python::menu_items();
    if items.is_empty() {
        return;
    }
    let mut names: Vec<String> = vec![];
    for (m, _, _) in &items {
        if !names.contains(m) {
            names.push(m.clone());
        }
    }
    for name in names {
        crate::menus::menu(ui, name.as_str(), |ui| {
            for (m, label, keys) in items.iter().filter(|(m, _, _)| *m == name) {
                let text = keys.as_deref().and_then(shortcut).map(|s| ui.ctx().format_shortcut(&s));
                let mut b = egui::Button::new(label.as_str());
                if let Some(t) = text {
                    b = b.shortcut_text(t);
                }
                if ui.add(b).clicked() {
                    if let Ok(mut c) = CHOSEN.lock() {
                        *c = Some((m.clone(), label.clone()));
                    }
                    ui.close();
                }
            }
        });
    }
    if !ui.ctx().egui_wants_keyboard_input() {
        for (m, label, keys) in &items {
            if let Some(s) = keys.as_deref().and_then(shortcut) {
                if ui.ctx().input_mut(|i| i.consume_shortcut(&s)) {
                    if let Ok(mut c) = CHOSEN.lock() {
                        *c = Some((m.clone(), label.clone()));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_read_as_scripts_write_them() {
        let s = shortcut("Ctrl+Shift+P").unwrap();
        assert_eq!(
            (s.modifiers, s.logical_key),
            (egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P)
        );
        assert_eq!(shortcut("Alt+F5").unwrap().logical_key, egui::Key::F5);
        assert!(shortcut("Ctrl+Nothing").is_none());
    }
}
