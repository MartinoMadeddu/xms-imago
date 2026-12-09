//! Press, hold, move, release: a dropdown or a menu opens on the press, and
//! the item the button is let go over is picked, as menus do on most
//! desktops. A quick click still opens it and leaves it open.
//!
//! egui opens a popup on a click (press and release on its button) and an
//! item takes a click the same way, so the pointer's events are rewritten
//! before egui sees them (`hook`): a press on a button that opens a popup
//! (registered as it is drawn, `opener`) becomes a click, so it opens at
//! once; letting go elsewhere becomes a click there, on the item under it.

use std::sync::Mutex;

/// The buttons that open popups, as last drawn: their rects and popups.
static OPENERS: Mutex<Vec<(egui::Rect, egui::Id)>> = Mutex::new(Vec::new());
static NEXT: Mutex<Vec<(egui::Rect, egui::Id)>> = Mutex::new(Vec::new());
/// A press that opened a popup: where it was.
static HELD: Mutex<Option<egui::Pos2>> = Mutex::new(None);

/// A button `response` that opens the popup `popup`.
pub fn opener(response: &egui::Response, popup: egui::Id) {
    if let Ok(mut n) = NEXT.lock() {
        n.push((response.interact_rect, popup));
    }
}

/// Before a frame: the openers drawn in the last one are those it uses.
fn end_frame() {
    if let (Ok(mut now), Ok(mut next)) = (OPENERS.lock(), NEXT.lock()) {
        *now = std::mem::take(&mut *next);
    }
}

/// How far the pointer may move between press and release for it to count
/// as a click on the button (the menu stays open).
const SLOP: f32 = 6.0;

/// Rewrites the pointer's events: see the module's note.
pub fn hook(ctx: &egui::Context, raw: &mut egui::RawInput) {
    use egui::{Event, PointerButton};
    end_frame();
    let openers = OPENERS.lock().map(|o| o.clone()).unwrap_or_default();
    let mut held = HELD.lock().map(|h| *h).unwrap_or(None);
    let mut out = Vec::with_capacity(raw.events.len());
    for e in raw.events.drain(..) {
        match &e {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers,
            } => {
                let on = openers
                    .iter()
                    .find(|(r, p)| r.contains(*pos) && !egui::Popup::is_id_open(ctx, *p));
                if on.is_some() {
                    // A click now: it opens.
                    out.push(e.clone());
                    out.push(Event::PointerButton {
                        pos: *pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: *modifiers,
                    });
                    held = Some(*pos);
                    continue;
                }
                out.push(e);
            }
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers,
            } if held.is_some() => {
                let from = held.take().unwrap_or(*pos);
                if from.distance(*pos) > SLOP {
                    // Let go over an item: a click on it.
                    out.push(Event::PointerButton {
                        pos: *pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: *modifiers,
                    });
                    out.push(e);
                }
                // Let go where it was pressed: the click already opened it.
            }
            _ => out.push(e),
        }
    }
    raw.events = out;
    if let Ok(mut h) = HELD.lock() {
        *h = held;
    }
}

/// `ComboBox::show_ui`, its button registered as an opener, drawn grey (its
/// button and its list a shade under the panel, not a button's white).
pub trait HoldCombo {
    fn show_ui_hold<R>(
        self,
        ui: &mut egui::Ui,
        contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<Option<R>>;
}

impl HoldCombo for egui::ComboBox {
    fn show_ui_hold<R>(
        self,
        ui: &mut egui::Ui,
        contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<Option<R>> {
        let r = ui
            .scope(|ui| {
                let panel = ui.visuals().widgets.noninteractive.bg_fill;
                let shade = |k: f32| {
                    egui::Color32::from_rgb(
                        (panel.r() as f32 * k) as u8,
                        (panel.g() as f32 * k) as u8,
                        (panel.b() as f32 * k) as u8,
                    )
                };
                let v = &mut ui.style_mut().visuals;
                // The button the grey of its list
                v.widgets.inactive.weak_bg_fill = shade(0.94);
                v.widgets.hovered.weak_bg_fill = shade(0.98);
                v.widgets.active.weak_bg_fill = shade(0.9);
                v.widgets.open.weak_bg_fill = shade(0.9);
                v.window_fill = shade(0.94);
                // Dark schemes draw buttons with no edge: a drop-down's
                // shade then barely shows on the panel. A lighter grey edge,
                // as Light's darker one (Light left as it is).
                if crate::theme::is_dark() {
                    let lighter = |k: f32| {
                        egui::Color32::from_rgb(
                            (panel.r() as f32 + (255.0 - panel.r() as f32) * k) as u8,
                            (panel.g() as f32 + (255.0 - panel.g() as f32) * k) as u8,
                            (panel.b() as f32 + (255.0 - panel.b() as f32) * k) as u8,
                        )
                    };
                    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, lighter(0.28));
                }
                self.show_ui(ui, contents)
            })
            .inner;
        opener(&r.response, r.response.id.with("popup"));
        r
    }
}
