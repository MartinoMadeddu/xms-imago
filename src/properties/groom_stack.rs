//! Interactive Groom's panel, after XGen's Interactive Groom Editor: a
//! toolbar (Add Layer; move up, down, delete the selected layer), the
//! layers as a tree in a framed list (a visibility eye, the operator's icon
//! and name, sub-layers indented under the layer they feed), and below it
//! the selected layer's own parameters.

use crate::core::groom_stack::{kinds, sub_kind, At, GroomStack};
use crate::icons;

const ROW: f32 = 22.0;
const INDENT: f32 = 18.0;
/// How far a sub-layer's line starts right of its layer's: a tab.
const TAB: f32 = 30.0;
/// Rows the tree has room for, even empty.
const SHOWN: usize = 5;

/// The tree's colours: dark, with light text, as the fields you type in
/// when dark fields are on (`theme::dark_fields`); else the theme's.
pub(super) fn ink(ui: &egui::Ui) -> (egui::Color32, egui::Color32, egui::Color32) {
    use super::form::ink;
    if crate::theme::dark_fields() {
        (ink::FIELD(), ink::FIELD_HOVER(), ink::FIELD_TEXT())
    } else {
        let v = ui.visuals();
        (v.extreme_bg_color, v.widgets.hovered.weak_bg_fill, v.text_color())
    }
}

/// What a row asked for.
enum Ask {
    Select(At),
    Toggle(At),
    Fold(usize),
    AddSub(usize),
    Deselect,
    Grown(usize),
}

fn is_clump(t: &crate::types::NodeType) -> bool {
    matches!(t, crate::types::NodeType::Clump { .. })
}

/// A Clump layer's fixed first sub-line, Spines (grown): its eye turns it
/// on (the sub-layers work on the spines Clump grows) or off (they start
/// from the skin). It has no parameters of its own: they are the Clump's
/// Count, Density and Seed.
fn grown_row(ui: &mut egui::Ui, s: &GroomStack, i: usize, ask: &mut Option<Ask>) {
    let l = &s.layers[i];
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), egui::Sense::hover());
    let (_, _, plain) = ink(ui);
    let dim = if l.grown {
        plain.gamma_multiply(0.85)
    } else {
        plain.gamma_multiply(0.4)
    };
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(4.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let ui = &mut child;
    let eye = if l.grown { icons::EYE } else { icons::EYE_SLASH };
    if ui
        .add(egui::Button::new(egui::RichText::new(eye).color(dim)).frame(false))
        .on_hover_text("On: the sub-layers below work on the spines this Clump grows (by its Count, Density and Seed). Off: they start from the skin, for spines planted or drawn by hand")
        .clicked()
    {
        *ask = Some(Ask::Grown(i));
    }
    let x = ui.cursor().min.x;
    let stroke = egui::Stroke::new(1.0, plain.gamma_multiply(0.45));
    let mid = x + INDENT + 12.0;
    let bottom = if l.sub.is_empty() {
        rect.center().y
    } else {
        rect.bottom()
    };
    ui.painter()
        .line_segment([egui::pos2(mid, rect.top()), egui::pos2(mid, bottom)], stroke);
    ui.painter().line_segment(
        [
            egui::pos2(mid, rect.center().y),
            egui::pos2(mid + TAB - 14.0, rect.center().y),
        ],
        stroke,
    );
    ui.add_space(INDENT + TAB);
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!("{}  Spines (grown)", icons::GIT_FORK))
                .italics()
                .color(dim),
        )
        .selectable(false)
        .sense(egui::Sense::empty()),
    );
    resp.on_hover_text("The spines this Clump grows: its Count, Density and Seed set them");
}

pub fn rows(ui: &mut egui::Ui, s: &mut GroomStack) {
    let mut ask = None;
    // Toolbar.
    ui.horizontal(|ui| {
        ui.menu_button(format!("{} Add Layer", icons::PLUS), |ui| {
            for (kind, label) in kinds() {
                if ui.button(format!("{} {label}", crate::types::node_type_icon(&kind))).clicked() {
                    s.add(kind, label);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("A groom operator added after the selected layer (among its sub-layers when a sub-layer is selected), or at the bottom");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let some = s.selected.is_some_and(|a| s.get(a).is_some());
            if ui.add_enabled(some, egui::Button::new(icons::TRASH).frame(false)).on_hover_text("Delete the selected layer, with its sub-layers").clicked() {
                s.remove();
            }
            if ui.add_enabled(some, egui::Button::new(icons::ARROW_DOWN).frame(false)).on_hover_text("Move the selected layer down: it runs later").clicked() {
                s.shift(false);
            }
            if ui.add_enabled(some, egui::Button::new(icons::ARROW_UP).frame(false)).on_hover_text("Move the selected layer up: it runs earlier").clicked() {
                s.shift(true);
            }
        });
    });
    // The tree.
    let v = ui.visuals().clone();
    egui::Frame::new()
        .fill(ink(ui).0)
        .stroke(v.widgets.noninteractive.bg_stroke)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                let weak = ink(ui).2.gamma_multiply(0.6);
                ui.label(egui::RichText::new(icons::EYE).color(weak));
                ui.add_space(INDENT);
                ui.label(egui::RichText::new("Name").color(weak));
            });
            ui.separator();
            let mut lines = 0;
            for i in 0..s.layers.len() {
                row(ui, s, (i, None), 0, &mut ask);
                lines += 1;
                if s.layers[i].open {
                    if is_clump(&s.layers[i].node) {
                        grown_row(ui, s, i, &mut ask);
                        lines += 1;
                    }
                    for j in 0..s.layers[i].sub.len() {
                        row(ui, s, (i, Some(j)), 1, &mut ask);
                        lines += 1;
                    }
                }
            }
            // Room for SHOWN rows; a click there selects nothing.
            let rest = (SHOWN.saturating_sub(lines) as f32 * ROW).max(ROW * 0.5);
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), rest), egui::Sense::click());
            if s.layers.is_empty() {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "No layers yet: Add Layer",
                    egui::FontId::proportional(13.0),
                    ink(ui).2.gamma_multiply(0.6),
                );
            }
            if resp.clicked() {
                ask = Some(Ask::Deselect);
            }
        });
    match ask {
        Some(Ask::Select(at)) => s.selected = Some(at),
        Some(Ask::Toggle(at)) => {
            if let Some(l) = s.get_mut(at) {
                l.on = !l.on;
            }
        }
        Some(Ask::Fold(i)) => s.layers[i].open = !s.layers[i].open,
        Some(Ask::AddSub(i)) => s.add_sub(i),
        Some(Ask::Grown(i)) => s.layers[i].grown = !s.layers[i].grown,
        Some(Ask::Deselect) => s.selected = None,
        None => {}
    }
    // The selected layer's parameters.
    let Some(at) = s.selected else {
        return;
    };
    let Some(l) = s.get_mut(at) else {
        return;
    };
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(v.faint_bg_color)
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::types::node_type_icon(&l.node)).strong());
                ui.add(egui::TextEdit::singleline(&mut l.name).desired_width(f32::INFINITY))
                    .on_hover_text("The layer's name");
            });
            ui.weak(crate::types::node_type_label(&l.node));
        });
    ui.push_id(("groom-layer", at), |ui| super::ui::groom_rows(ui, &mut l.node));
}

/// One line of the tree: the layer at `at`, `depth` levels in.
fn row(ui: &mut egui::Ui, s: &GroomStack, at: At, depth: usize, ask: &mut Option<Ask>) {
    let Some(l) = s.get(at) else {
        return;
    };
    let selected = s.selected == Some(at);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), egui::Sense::click());
    let (_, hover, plain) = ink(ui);
    let v = ui.visuals();
    if selected {
        ui.painter().rect_filled(rect, 2.0, v.selection.bg_fill);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 2.0, hover);
    }
    let text = if selected { v.selection.stroke.color } else { plain };
    let dim = if l.on { text } else { text.gamma_multiply(0.4) };
    if resp.clicked() {
        *ask = Some(Ask::Select(at));
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(4.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let ui = &mut child;
    let eye = if l.on { icons::EYE } else { icons::EYE_SLASH };
    if ui
        .add(egui::Button::new(egui::RichText::new(eye).color(dim)).frame(false))
        .on_hover_text("Shown: the layer runs. Hidden: it is skipped")
        .clicked()
    {
        *ask = Some(Ask::Toggle(at));
    }
    // Tree lines for a sub-layer, a fold arrow for a layer with sub-layers.
    let x = ui.cursor().min.x;
    if depth > 0 {
        // Under the layer's icon, then a tab in.
        let stroke = egui::Stroke::new(1.0, text.gamma_multiply(0.45));
        let mid = x + INDENT + 12.0;
        let last = at.1.is_some_and(|j| j + 1 == s.layers[at.0].sub.len());
        let bottom = if last { rect.center().y } else { rect.bottom() };
        ui.painter()
            .line_segment([egui::pos2(mid, rect.top()), egui::pos2(mid, bottom)], stroke);
        ui.painter().line_segment(
            [
                egui::pos2(mid, rect.center().y),
                egui::pos2(mid + TAB - 14.0, rect.center().y),
            ],
            stroke,
        );
        ui.add_space(INDENT + TAB);
    } else if !l.sub.is_empty() || is_clump(&l.node) {
        let caret = if l.open { icons::CARET_DOWN } else { icons::CARET_RIGHT };
        if ui
            .add(
                egui::Button::new(egui::RichText::new(caret).color(text))
                    .frame(false)
                    .min_size(egui::vec2(INDENT, 0.0)),
            )
            .clicked()
        {
            *ask = Some(Ask::Fold(at.0));
        }
    } else {
        ui.add_space(INDENT + 4.0);
    }
    // Not selectable text, so a click on the name selects the layer.
    ui.add(
        egui::Label::new(
            egui::RichText::new(format!("{}  {}", crate::types::node_type_icon(&l.node), l.name)).color(dim),
        )
        .selectable(false)
        .sense(egui::Sense::empty()),
    );
    if depth == 0 {
        if let Some(kind) = sub_kind(&l.node) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let tip = match kind {
                    "guides" => "Add a guides layer: a Groom Brushes sub-layer whose curves feed this layer's Guide Curves. Plant, Draw or add Generate Curves among them",
                    _ => "Add a clump layer: a Groom Brushes sub-layer, after Spines (grown): comb the grown spines, or plant and draw more. Add Lift, Length or Scraggle among them the same way",
                };
                if ui
                    .add(egui::Button::new(egui::RichText::new(format!("{} {kind}", icons::TREE_STRUCTURE)).small().color(text)).frame(false))
                    .on_hover_text(tip)
                    .clicked()
                {
                    *ask = Some(Ask::AddSub(at.0));
                }
            });
        }
    }
}
