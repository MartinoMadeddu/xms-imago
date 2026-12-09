//! The Script Editor: Python typed or loaded, run on the open graph
//! (`python::run_in`), its output and errors under it. A run is one step of
//! History, as any change made in one frame. What it defines stays for the
//! next run. The text is kept between sessions (`script_editor.py` in the
//! config folder). Also the menus scripts add to the menu bar (`menus`).

use std::cell::RefCell;
use std::path::PathBuf;

use crate::ice::IceGraphStore;
use crate::node_graph::NodeGraphState;

#[derive(Default)]
struct Editor {
    text: String,
    loaded: bool,
    /// The file it was last loaded from or saved to, shown and saved to again
    file: String,
}

thread_local! {
    static EDITOR: RefCell<Editor> = RefCell::new(Editor::default());
}

/// Where the text is kept between sessions.
fn kept() -> Option<PathBuf> {
    crate::file_browser::config_path("script_editor.py")
}

const HINT: &str = "# Python, with the xms module (docs/python-api.md). Ctrl+Enter runs it:\n\
# root = xms.node(\"/\")\n# cube = root.create_node(\"Cube\")\n# cube.parm(\"size\").set(2)\n";

/// The pane: the text above, the output below.
pub fn draw(ui: &mut egui::Ui, graph: &mut NodeGraphState, subnets: &mut IceGraphStore, path: &mut Option<PathBuf>) {
    if !crate::python::available() {
        ui.add_space(8.0);
        ui.label(
            "This Imago was built without Python: build it with --features python (Python 3.13) to run scripts here.",
        );
        return;
    }
    EDITOR.with(|e| {
        let mut e = e.borrow_mut();
        if !e.loaded {
            e.loaded = true;
            e.text = kept()
                .and_then(|f| std::fs::read_to_string(f).ok())
                .unwrap_or_else(|| HINT.to_string());
        }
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
                    Ok(t) => e.text = t,
                    Err(err) => say_error(&format!("{}: {err}", e.file.trim())),
                }
            }
            if ui
                .button("Save")
                .on_hover_text("This text written to the file")
                .clicked()
            {
                if let Err(err) = std::fs::write(e.file.trim(), &e.text) {
                    say_error(&format!("{}: {err}", e.file.trim()));
                }
            }
        });
        let full = ui.available_height();
        let input_h = (full * 0.6).max(80.0);
        let before = e.text.clone();
        let mut selected: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("script_input")
            .max_height(input_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let out = egui::TextEdit::multiline(&mut e.text)
                    .id(text_id)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(12)
                    .lock_focus(true)
                    .show(ui);
                if let Some(r) = out.cursor_range.filter(|r| !r.is_empty()) {
                    let [a, b] = r.sorted_cursors();
                    let chars: Vec<char> = e.text.chars().collect();
                    let (a, b) = (a.index.0.min(chars.len()), b.index.0.min(chars.len()));
                    selected = Some(chars[a..b].iter().collect());
                }
            });
        if e.text != before {
            if let Some(f) = kept() {
                let _ = std::fs::write(f, &e.text);
            }
        }
        ui.separator();
        // The output, the newest at the bottom
        let mut log = crate::python::log();
        egui::ScrollArea::vertical()
            .id_salt("script_output")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut log)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .interactive(true)
                        .hint_text("What scripts print, and their errors"),
                );
            });
        if run {
            let source = if whole { None } else { selected }.unwrap_or_else(|| e.text.clone());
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
