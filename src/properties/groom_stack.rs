//! Interactive Groom's panel: its layers as a list (on or off, reordered,
//! taken out, added from the groom operators), and below it the selected
//! layer's own parameters.

use crate::core::groom_stack::{kinds, GroomStack};

use super::form::group;

pub fn rows(ui: &mut egui::Ui, s: &mut GroomStack) {
    group(ui, "Layers", Some("Groom operators run top to bottom on what comes in, each with its own parameters. Click a layer to show them below. The Skin input goes to the layers that take one (Groom Brushes)"), |f| {
        let n = s.layers.len();
        let mut shift = None;
        let mut remove = None;
        for i in 0..n {
            let selected = s.selected == Some(i);
            let l = &mut s.layers[i];
            let icon = crate::types::node_type_icon(&l.node);
            f.buttons("", None, |ui| {
                ui.push_id(i, |ui| {
                    ui.checkbox(&mut l.on, "").on_hover_text("On: the layer runs. Off: it is skipped");
                    if ui.selectable_label(selected, format!("{icon} {}", l.name)).clicked() {
                        s.selected = if selected { None } else { Some(i) };
                    }
                    if ui.add_enabled(i > 0, egui::Button::new(crate::icons::ARROW_UP)).on_hover_text("Up: runs earlier").clicked() {
                        shift = Some((i, true));
                    }
                    if ui.add_enabled(i + 1 < n, egui::Button::new(crate::icons::ARROW_DOWN)).on_hover_text("Down: runs later").clicked() {
                        shift = Some((i, false));
                    }
                    if ui.button(crate::icons::X).on_hover_text("Take the layer out").clicked() {
                        remove = Some(i);
                    }
                });
            });
        }
        if let Some((i, up)) = shift {
            s.shift(i, up);
        }
        if let Some(i) = remove {
            s.remove(i);
        }
        f.buttons("", None, |ui| {
            ui.menu_button("Add Layer", |ui| {
                for (kind, label) in kinds() {
                    if ui.button(label).clicked() {
                        s.add(kind, label);
                        ui.close();
                    }
                }
            });
        });
    });
    let Some(i) = s.selected.filter(|i| *i < s.layers.len()) else {
        return;
    };
    let l = &mut s.layers[i];
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Layer");
        ui.text_edit_singleline(&mut l.name);
    });
    ui.push_id(("groom-layer", i), |ui| super::ui::groom_rows(ui, &mut l.node));
}
