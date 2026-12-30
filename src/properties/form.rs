//! The layout every node's properties share.
//!
//! A node's parameters are in groups. A group is a card with a title; under it,
//! rows. A row is a label, right-aligned in a column of the same width in every
//! group, and its value to the right. Values fill the width they are given, so
//! sliders, fields and lists line up down the panel.
//!
//! Explanations go in tooltips, on a group's title or a row's label, not in the
//! panel. What the panel shows is the parameters and the state of the node:
//! what came in, what goes out, what went wrong.

use crate::hold_menu::HoldCombo;

/// Colours of the panel. Light theme values; `theme::c` gives the dark
/// counterpart.
#[allow(non_snake_case)]
pub mod ink {
    use egui::Color32;
    pub fn PANEL_BG() -> Color32 {
        crate::theme::c(118, 118, 118)
    }
    pub fn GROUP_BG() -> Color32 {
        crate::theme::c(108, 108, 108)
    }
    pub fn TITLE() -> Color32 {
        crate::theme::c(248, 248, 248)
    }
    pub fn LABEL() -> Color32 {
        crate::theme::c(222, 222, 222)
    }
    pub fn VALUE() -> Color32 {
        crate::theme::c(240, 240, 240)
    }
    pub fn DIM() -> Color32 {
        crate::theme::c(200, 200, 200)
    }
    /// The rail of a slider, so it shows on a group.
    pub fn RAIL() -> Color32 {
        crate::theme::c(146, 146, 146)
    }
    /// Fields you type in (text, numbers), with dark fields on (see
    /// `theme::dark_fields`): dark grey, in every theme, with light text.
    /// Buttons, drop-downs and checkboxes keep the theme's.
    pub fn FIELD() -> Color32 {
        Color32::from_gray(52)
    }
    pub fn FIELD_HOVER() -> Color32 {
        Color32::from_gray(66)
    }
    pub fn FIELD_TEXT() -> Color32 {
        Color32::from_gray(232)
    }
    /// A Primitive Location field's background, in the code font: its own grey
    /// between the panel and the other fields; with dark fields on, a dark
    /// field a step lighter.
    pub fn LOCATION() -> Color32 {
        if crate::theme::dark_fields() {
            Color32::from_gray(70)
        } else {
            crate::theme::c(140, 140, 140)
        }
    }
    /// Done, found, written: green. Dark on a light panel, light on a dark one,
    /// so it reads on the group behind it in every theme.
    pub fn OK() -> Color32 {
        if light_groups() {
            Color32::from_rgb(0, 60, 15)
        } else {
            Color32::from_rgb(170, 240, 170)
        }
    }
    /// Failed, missing: red, likewise.
    pub fn BAD() -> Color32 {
        if light_groups() {
            Color32::from_rgb(110, 0, 0)
        } else {
            Color32::from_rgb(255, 185, 170)
        }
    }

    /// Whether the groups are light enough that dark text reads better on them
    /// than light text: their luminance over 18%.
    pub fn light_groups() -> bool {
        luminance(GROUP_BG()) > 0.18
    }

    /// Relative luminance (Rec. 709, linear light) of a colour.
    pub fn luminance(c: Color32) -> f32 {
        let lin = |v: u8| {
            let x = v as f32 / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }
}

/// Space between groups.
pub const GAP: f32 = 6.0;

/// How a status line reads.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Bad,
    Info,
}

/// Rows of one group.
pub struct Rows<'a> {
    pub ui: &'a mut egui::Ui,
    label_w: f32,
    /// The next row's value has a default (see `defaulted`): whether it is
    /// off it
    next_default: Option<bool>,
    /// A row's reset button was pressed (see `take_reset`)
    reset: bool,
}

/// Width of the label column: the same in every group of a panel.
fn label_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() * 0.34).clamp(76.0, 132.0)
}

/// A group with a title, and an optional tooltip on the title.
pub fn group(ui: &mut egui::Ui, title: &str, hint: Option<&str>, body: impl FnOnce(&mut Rows)) {
    group_with(ui, title, hint, |_| {}, body);
}

/// A group whose title row also holds small controls, at its right.
pub fn group_with(
    ui: &mut egui::Ui,
    title: &str,
    hint: Option<&str>,
    header: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut Rows),
) {
    let label_w = label_width(ui);
    egui::Frame::NONE
        .fill(ink::GROUP_BG())
        .inner_margin(egui::Margin {
            left: 8,
            right: 8,
            top: 5,
            bottom: 7,
        })
        .corner_radius(4.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.horizontal(|ui| {
                let r = ui.label(egui::RichText::new(title).strong().size(12.5).color(ink::TITLE()));
                if let Some(h) = hint {
                    r.on_hover_text(h);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), header);
            });
            // Its title right-clicked, while probing: the group's menu
            // (Promote Group), for the caller.
            let at = ui.input(|i| {
                i.pointer
                    .secondary_clicked()
                    .then(|| i.pointer.interact_pos())
                    .flatten()
            });
            if let Some(at) = at.filter(|p| top.response.rect.contains(*p)) {
                PROBING.with(|p| {
                    let mut p = p.borrow_mut();
                    if p.on {
                        p.group_clicked = Some((title.to_string(), at));
                    }
                });
            }
            ui.add_space(3.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            let outer = PROBING.with(|p| std::mem::replace(&mut p.borrow_mut().group, Some(title.to_string())));
            let recorded = record_group(title, hint);
            body(&mut Rows {
                ui,
                label_w,
                next_default: None,
                reset: false,
            });
            record_group_end(recorded);
            PROBING.with(|p| p.borrow_mut().group = outer);
        });
    ui.add_space(GAP);
}

impl<'a> Rows<'a> {
    /// A row: the label, then whatever `value` draws in the value column.
    /// The next row's value has a default, and is off it (`changed`): its
    /// label marked with a dot, a button at its end puts the default back
    /// (`take_reset` says it was pressed).
    pub fn defaulted(&mut self, changed: bool) {
        self.next_default = Some(changed);
    }

    /// Whether the last row's reset button was pressed (once).
    pub fn take_reset(&mut self) -> bool {
        std::mem::take(&mut self.reset)
    }

    pub fn row<R>(&mut self, label: &str, hint: Option<&str>, value: impl FnOnce(&mut egui::Ui) -> R) -> R {
        record_row(label, hint);
        let label_w = self.label_w;
        let changed = self.next_default.take() == Some(true);
        let mut reset = false;
        let out = self
            .ui
            .horizontal(|ui| {
                let h = ui.spacing().interact_size.y;
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(label_w, h), egui::Sense::hover());
                let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                // Off its default: a dot after the label (beside it, so
                // the label stays the row's name)
                let dot = if changed { " •" } else { "" };
                let font = egui::FontId::proportional(12.5);
                // Too long for the column: cut at its end with "…" (the
                // whole label is its tooltip), not at its start by the clip.
                let room = label_w - 10.0;
                let fits = |t: &str| {
                    painter
                        .layout_no_wrap(t.to_string(), font.clone(), ink::LABEL())
                        .size()
                        .x
                        <= room
                };
                let mut shown = format!("{label}{dot}");
                let cut = !fits(&shown);
                if cut {
                    let chars: Vec<char> = label.chars().collect();
                    let n = (1..chars.len())
                        .rev()
                        .find(|&n| fits(&format!("{}…{dot}", chars[..n].iter().collect::<String>().trim_end())))
                        .unwrap_or(1);
                    shown = format!("{}…{dot}", chars[..n].iter().collect::<String>().trim_end());
                }
                painter.text(
                    rect.right_center() - egui::vec2(8.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    shown,
                    font,
                    ink::LABEL(),
                );
                if let Some(hint) = hint {
                    resp.on_hover_text(if cut {
                        format!("{label}: {hint}")
                    } else {
                        hint.to_string()
                    });
                } else if label.len() > 16 {
                    resp.on_hover_text(label);
                }
                // Room for the reset button
                let room = if changed { 24.0 } else { 0.0 };
                let w = (ui.available_width() - room).max(20.0);
                let out = ui
                    .allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(w);
                        value(ui)
                    })
                    .inner;
                if changed
                    && ui
                        .small_button(crate::icons::ARROW_COUNTER_CLOCKWISE)
                        .on_hover_text("Back to the default")
                        .clicked()
                {
                    reset = true;
                }
                out
            })
            .inner;
        if reset {
            self.reset = true;
        }
        out
    }

    /// Rows that are greyed out and cannot be changed while `on` is false.
    pub fn enabled(&mut self, on: bool, body: impl FnOnce(&mut Rows)) {
        let label_w = self.label_w;
        self.ui.add_enabled_ui(on, |ui| {
            body(&mut Rows {
                ui,
                label_w,
                next_default: None,
                reset: false,
            })
        });
    }

    /// Content across the whole group, without a label.
    pub fn wide<R>(&mut self, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        add(self.ui)
    }

    /// A number on a slider, with its unit. The slider spans `range`; a
    /// number typed may go past its end (a value already past it is kept),
    /// never below its start.
    pub fn slider(
        &mut self,
        label: &str,
        hint: Option<&str>,
        v: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        unit: &str,
    ) -> egui::Response {
        kind(|| {
            (
                format!("Number, {} to {}{unit}", range.start(), range.end()),
                num(*v as f64),
            )
        });
        self.row(label, hint, |ui| {
            slider_look(ui);
            let low = *range.start();
            let r = slider(ui, v, |v| {
                egui::Slider::new(v, range)
                    .suffix(unit)
                    .max_decimals(3)
                    .clamping(egui::SliderClamping::Never)
            });
            *v = v.max(low);
            r
        })
    }

    /// A float setting that can be read per curve from an attribute (a
    /// groom operator's map): its slider with a map button beside it. Map
    /// on: the attribute's name in place of the slider (filled with the
    /// setting's name, camel cased), the Paint button after it, and the
    /// slider on a row below as a multiplier. `key` names the setting in
    /// `maps`.
    #[allow(clippy::too_many_arguments)]
    pub fn mapped(
        &mut self,
        label: &str,
        hint: Option<&str>,
        v: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        unit: &str,
        maps: &mut crate::core::groom_mask::Maps,
        key: &str,
    ) {
        const BUTTON: f32 = 22.0;
        const VALUE: f32 = 58.0;
        let mapped = maps.0.contains_key(key);
        let mut toggle = false;
        let mut paint = false;
        self.row(label, hint, |ui| ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let w = (ui.available_width() - BUTTON - VALUE - 2.0 * gap).max(40.0);
            if mapped {
                let attr = maps.0.entry(key.to_string()).or_default();
                ui.field_sized(
                    egui::vec2(w, ui.spacing().interact_size.y),
                    egui::TextEdit::singleline(attr).hint_text("attribute"),
                );
            } else {
                slider_look(ui);
                ui.spacing_mut().slider_width = w;
                slider(ui, v, |v| {
                    egui::Slider::new(v, range.clone())
                        .show_value(false)
                        .clamping(egui::SliderClamping::Never)
                });
            }
            let icon = egui::RichText::new(crate::icons::MAP_TRIFOLD).size(14.0);
            let b = egui::Button::new(if mapped { icon.color(egui::Color32::WHITE) } else { icon })
                .min_size(egui::vec2(BUTTON, BUTTON))
                .fill(if mapped { egui::Color32::from_rgb(0x5B, 0x7B, 0xB5) } else { ui.visuals().widgets.inactive.weak_bg_fill });
            if ui
                .add(b)
                .on_hover_text(if mapped {
                    "Mapped: each curve reads this from the attribute named, at its root (on the curves, else painted on the skin), times the multiplier below. Click to set one value for every curve again"
                } else {
                    "Map from an attribute: each curve reads this from an attribute at its root, painted on the skin"
                })
                .clicked()
            {
                toggle = true;
            }
            if mapped {
                let painted = painted(ui, maps.get(key).unwrap_or(""));
                let text = egui::RichText::new(format!("{} Paint", crate::icons::PAINT_BRUSH)).size(12.0);
                let b = egui::Button::new(if painted { text.color(egui::Color32::WHITE) } else { text })
                    .min_size(egui::vec2(VALUE, BUTTON))
                    .fill(if painted { egui::Color32::from_rgb(0xC7, 0x79, 0xC5) } else { ui.visuals().widgets.inactive.weak_bg_fill });
                if ui
                    .add(b)
                    .on_hover_text(if painted {
                        "A Paint Attribute above paints this attribute: click to select it and paint"
                    } else {
                        "Make a Paint Attribute above this operator, on the skin, set to paint this attribute"
                    })
                    .clicked()
                {
                    paint = true;
                }
            } else {
                ui.add_sized(
                    egui::vec2(VALUE, ui.spacing().interact_size.y),
                    egui::DragValue::new(v).max_decimals(3).speed(0.005).suffix(unit),
                );
                *v = v.max(*range.start());
            }
        }));
        if toggle {
            if mapped {
                maps.0.remove(key);
            } else {
                maps.0.insert(key.to_string(), camel(label));
            }
        }
        if paint {
            if let Some(a) = maps.get(key) {
                let a = a.to_string();
                self.ui.data_mut(|d| d.insert_temp(egui::Id::new(PAINT_REQUEST), a));
            }
        }
        if mapped {
            self.slider(
                "× multiplier",
                Some("Times each curve's value from the attribute"),
                v,
                range,
                unit,
            );
        }
    }

    /// A whole number on a slider: typed, it may go past the slider's end,
    /// never below its start.
    pub fn slider_u32(
        &mut self,
        label: &str,
        hint: Option<&str>,
        v: &mut u32,
        range: std::ops::RangeInclusive<u32>,
        unit: &str,
    ) -> egui::Response {
        kind(|| {
            (
                format!("Whole number, {} to {}{unit}", range.start(), range.end()),
                v.to_string(),
            )
        });
        self.row(label, hint, |ui| {
            slider_look(ui);
            let low = *range.start();
            let r = slider(ui, v, |v| {
                egui::Slider::new(v, range)
                    .suffix(unit)
                    .clamping(egui::SliderClamping::Never)
            });
            *v = (*v).max(low);
            r
        })
    }

    /// A number with no fixed range, dragged or typed.
    pub fn drag(&mut self, label: &str, hint: Option<&str>, v: &mut f32, speed: f64, unit: &str) -> egui::Response {
        kind(|| {
            (
                if unit.trim().is_empty() {
                    "Number".into()
                } else {
                    format!("Number ({})", unit.trim())
                },
                num(*v as f64),
            )
        });
        self.row(label, hint, |ui| {
            let size = [ui.available_width(), ui.spacing().interact_size.y];
            number(ui, Some(size), v, |d| d.speed(speed).max_decimals(3).suffix(unit))
        })
    }

    /// A whole number, dragged or typed, within a range.
    pub fn drag_u32(
        &mut self,
        label: &str,
        hint: Option<&str>,
        v: &mut u32,
        range: std::ops::RangeInclusive<u32>,
    ) -> egui::Response {
        kind(|| {
            (
                format!("Whole number, {} to {}", range.start(), range.end()),
                v.to_string(),
            )
        });
        self.row(label, hint, |ui| {
            let size = [ui.available_width(), ui.spacing().interact_size.y];
            number(ui, Some(size), v, |d| d.range(range).speed(0.1))
        })
    }

    /// X, Y and Z side by side.
    pub fn xyz(&mut self, label: &str, hint: Option<&str>, v: &mut [f32; 3], speed: f64, unit: &str) -> bool {
        kind(|| {
            (
                if unit.trim().is_empty() {
                    "X, Y, Z".into()
                } else {
                    format!("X, Y, Z ({})", unit.trim())
                },
                v.iter().map(|x| num(*x as f64)).collect::<Vec<_>>().join(", "),
            )
        });
        self.row(label, hint, |ui| xyz_fields(ui, v, speed, unit))
    }

    /// Two values side by side: U and V. Alt held, dragging one moves both.
    pub fn uv(&mut self, label: &str, hint: Option<&str>, v: &mut [f32; 2], speed: f64) -> bool {
        kind(|| {
            (
                "U, V".into(),
                v.iter().map(|x| num(*x as f64)).collect::<Vec<_>>().join(", "),
            )
        });
        self.row(label, hint, |ui| {
            let before = *v;
            let changed = ui
                .horizontal(|ui| {
                    let gap = ui.spacing().item_spacing.x;
                    let w = ((ui.available_width() - gap) / 2.0).max(30.0);
                    let h = ui.spacing().interact_size.y;
                    let mut changed = false;
                    for (a, p) in v.iter_mut().zip(["U ", "V "]) {
                        changed |= number(ui, Some([w, h]), a, |d| d.speed(speed).max_decimals(4).prefix(p)).changed();
                    }
                    changed
                })
                .inner;
            moved_together(ui, &before, &mut v[..]);
            changed
        })
    }

    pub fn toggle(&mut self, label: &str, hint: Option<&str>, v: &mut bool) -> egui::Response {
        kind(|| ("On or off".into(), if *v { "On" } else { "Off" }.into()));
        self.row(label, hint, |ui| check(ui, v))
    }

    /// One of named choices: two side by side when they fit, more in a
    /// drop-down.
    pub fn choice<T: PartialEq + Clone + serde::Serialize>(
        &mut self,
        label: &str,
        hint: Option<&str>,
        v: &mut T,
        options: &[(T, &str)],
    ) -> bool {
        let id = self.ui.id().with(label);
        kind(|| {
            (
                format!("One of: {}", options.iter().map(|o| o.1).collect::<Vec<_>>().join(", ")),
                options
                    .iter()
                    .find(|o| o.0 == *v)
                    .map(|o| o.1.to_string())
                    .unwrap_or_default(),
            )
        });
        self.row(label, hint, |ui| choice_widget(ui, id, v, options))
    }

    /// One of named choices, always a drop-down, however few.
    pub fn dropdown<T: PartialEq + Clone + serde::Serialize>(
        &mut self,
        label: &str,
        hint: Option<&str>,
        v: &mut T,
        options: &[(T, &str)],
    ) -> bool {
        let id = self.ui.id().with(label);
        kind(|| {
            (
                format!("One of: {}", options.iter().map(|o| o.1).collect::<Vec<_>>().join(", ")),
                options
                    .iter()
                    .find(|o| o.0 == *v)
                    .map(|o| o.1.to_string())
                    .unwrap_or_default(),
            )
        });
        self.row(label, hint, |ui| choices_as(ui, id, v, options, true))
    }

    /// Text, changed on Enter or leaving the field (`typed`).
    pub fn text(&mut self, label: &str, hint: Option<&str>, v: &mut String, placeholder: &str) -> egui::Response {
        kind(|| ("Text".into(), v.clone()));
        self.row(label, hint, |ui| {
            typed(ui, v, |ui, t| {
                ui.field(
                    egui::TextEdit::singleline(t)
                        .hint_text(placeholder)
                        .desired_width(ui.available_width()),
                )
            })
        })
    }

    /// `text` for text whose variables are put in where it is used (a primitive
    /// location, a file): typing `$` lists them, and what it becomes shows
    /// under it when that differs. `keep_frames`: the frame's are left for the
    /// renderer (an Output Image).
    pub fn text_vars(
        &mut self,
        label: &str,
        hint: Option<&str>,
        v: &mut String,
        placeholder: &str,
        keep_frames: bool,
    ) -> egui::Response {
        kind(|| ("Text, with variables".into(), v.clone()));
        let r = self.row(label, hint, |ui| {
            typed(ui, v, |ui, t| {
                let r = ui.field(
                    egui::TextEdit::singleline(&mut *t)
                        .hint_text(placeholder)
                        .desired_width(ui.available_width()),
                );
                crate::variables::complete(ui, &r, t, &[]);
                r
            })
        });
        if v.contains('$') || v.contains('{') {
            let shown = if keep_frames {
                crate::core::vars::expand_keeping_frames(v.trim())
            } else {
                crate::core::vars::expand(v.trim(), &[])
            };
            if !shown.is_empty() && shown != v.trim() {
                self.status(Status::Info, format!("→ {shown}"));
            }
        }
        r
    }

    /// A value that is shown, not edited.
    pub fn value(&mut self, label: &str, text: impl Into<String>) {
        let text = text.into();
        kind(|| ("Shown, not edited".into(), String::new()));
        self.row(label, None, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(text).color(ink::VALUE())).wrap())
        });
    }

    /// A line of state in the value column: loaded, missing, solved.
    pub fn status(&mut self, s: Status, text: impl Into<String>) {
        let text = text.into();
        self.row("", None, |ui| status_label(ui, s, &text));
    }

    /// Buttons in the value column.
    /// A float ramp (`crate::ramp::float_ramp`): a value along 0 to 1 (root
    /// to tip, say), its keys on a small curve. True when changed.
    pub fn ramp(&mut self, label: &str, hint: Option<&str>, ramp: &mut crate::ramp::Ramp<f32>) -> bool {
        use crate::ramp::{float_ramp, Interp, Limits};
        kind(|| ("Ramp".into(), String::new()));
        let limits = Limits {
            interps: &[
                Interp::Step,
                Interp::Linear,
                Interp::Smooth,
                Interp::Cubic,
                Interp::MonotoneCubic,
            ],
            min_keys: 1,
            max_keys: 64,
            alpha: false,
        };
        self.row(label, hint, |ui| {
            let id = ui.id().with(("form_ramp", label));
            float_ramp(ui, id, ramp, (0.0, 1.0), &limits)
        })
    }

    pub fn buttons<R>(&mut self, label: &str, hint: Option<&str>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        kind(|| ("Buttons".into(), String::new()));
        self.row(label, hint, |ui| ui.horizontal_wrapped(add).inner)
    }
}

/// A field you type in (a `TextEdit` or `DragValue`): `ui.field(..)` where
/// `ui.add(..)` would be. With dark fields on, dark grey with light text; off
/// (the default), as any field of the theme. Only the field itself: buttons,
/// drop-downs and checkboxes beside it keep the theme's look.
pub trait FieldExt {
    fn field(&mut self, widget: impl egui::Widget) -> egui::Response;
    /// `field`, at a given size.
    fn field_sized(&mut self, size: impl Into<egui::Vec2>, widget: impl egui::Widget) -> egui::Response;
}

impl FieldExt for egui::Ui {
    fn field(&mut self, widget: impl egui::Widget) -> egui::Response {
        if !crate::theme::dark_fields() {
            return self.add(widget);
        }
        self.scope(|ui| {
            field_look(ui);
            ui.add(widget)
        })
        .inner
    }
    fn field_sized(&mut self, size: impl Into<egui::Vec2>, widget: impl egui::Widget) -> egui::Response {
        if !crate::theme::dark_fields() {
            return self.add_sized(size, widget);
        }
        self.scope(|ui| {
            field_look(ui);
            ui.add_sized(size, widget)
        })
        .inner
    }
}

/// A text field over `v` (drawn by `add` over the text being typed) that
/// changes `v` on Enter or on leaving the field, not as each letter is typed,
/// so what it sets off (a cook) happens once; Escape leaves `v` as it was.
/// Its response is changed only then. A change made to the text while the
/// field is not being typed in (a variable's name picked from the list under
/// it) is kept at once.
pub fn typed(
    ui: &mut egui::Ui,
    v: &mut String,
    add: impl FnOnce(&mut egui::Ui, &mut String) -> egui::Response,
) -> egui::Response {
    let row = ui.next_auto_id();
    fill(|| ("Text".into(), v.clone()));
    let key = row.with("typed");
    let draft: Option<String> = ui.data(|d| d.get_temp(key));
    let mut text = draft.clone().unwrap_or_else(|| v.clone());
    let start = text.clone();
    let mut r = add(ui, &mut text);
    r.flags.remove(egui::response::Flags::CHANGED);
    // Text that follows another: an orange edge.
    edge_if_follows(ui, row, r.rect);
    // Probed (see `probing`): the probe text in its place.
    if probe_row(ui, right_click(&r), 0.0, Some(v.as_str()), row) {
        ui.memory_mut(|m| m.surrender_focus(r.id));
        ui.data_mut(|d| d.remove::<String>(key));
        *v = PROBE_TEXT.to_string();
        r.mark_changed();
        return r;
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, text));
        return r;
    }
    if draft.is_some() {
        ui.data_mut(|d| d.remove::<String>(key));
    }
    let keep = if r.lost_focus() {
        !ui.input(|i| i.key_pressed(egui::Key::Escape))
    } else {
        text != start
    };
    if keep && text != *v {
        *v = text;
        r.mark_changed();
    }
    r
}

/// The look of a field you type in: dark grey with light text, a light text
/// cursor, lighter when hovered or being edited. Used by `field`, in a scope of
/// its own, so nothing else drawn after it takes it.
fn field_look(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    v.extreme_bg_color = ink::FIELD();
    v.text_cursor.stroke.color = ink::FIELD_TEXT();
    for w in [&mut v.widgets.inactive, &mut v.widgets.open] {
        w.bg_fill = ink::FIELD();
        w.weak_bg_fill = ink::FIELD();
        w.fg_stroke.color = ink::FIELD_TEXT();
    }
    for w in [&mut v.widgets.hovered, &mut v.widgets.active] {
        w.bg_fill = ink::FIELD_HOVER();
        w.weak_bg_fill = ink::FIELD_HOVER();
        w.fg_stroke.color = egui::Color32::WHITE;
    }
    // Hints inside the field, light too.
    v.widgets.noninteractive.fg_stroke.color = ink::FIELD_TEXT();
}

/// Tabs over a panel. Each tab is its label and an optional tooltip; a click
/// opens one (`open`), and the responses are returned for drops on a tab. Drawn
/// as the panes' tabs (`theme::dock_style`): side by side across the width, the
/// open one joined to the page; or, with the colour editor's "1995 tabs", as
/// index-card tabs (`tabs_1995`).
pub fn tabs(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    labels: &[(&str, Option<&str>)],
    open: &mut usize,
) -> Vec<egui::Response> {
    record_tabs(labels, open);
    if crate::theme::tabs_1995() {
        tabs_1995(ui, id, labels, open)
    } else {
        pane_tabs(ui, id, labels, open)
    }
}

/// `tabs` as the panes' tab bars draw theirs: the same colours, outline, height
/// and text, each tab as wide as its title (as 1995's are, not sharing the
/// width), a line under those not open and on to the end.
fn pane_tabs(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    labels: &[(&str, Option<&str>)],
    open: &mut usize,
) -> Vec<egui::Response> {
    use egui::{pos2, vec2, Rect, Sense, Stroke, StrokeKind, TextStyle, WidgetText};
    let dock = crate::theme::dock_style(ui.style());
    let id = ui.id().with(("form_tabs", id));
    let h = dock.tab_bar.height;
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    const PAD: f32 = 10.0; // text to the tab's sides, as 1995's
    let galleys: Vec<_> = labels
        .iter()
        .map(|(t, _)| WidgetText::from(*t).into_galley(ui, None, f32::INFINITY, TextStyle::Button))
        .collect();
    let mut x = bar.left();
    let rects: Vec<Rect> = galleys
        .iter()
        .map(|g| {
            let r = Rect::from_min_size(pos2(x, bar.top()), vec2(g.size().x + 2.0 * PAD, h));
            x = r.right();
            r
        })
        .collect();
    let responses: Vec<egui::Response> = rects
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let r = ui.interact(*r, id.with(k), Sense::click());
            match labels[k].1 {
                Some(h) => r.on_hover_text(h),
                None => r,
            }
        })
        .collect();
    if let Some(k) = responses.iter().position(|r| r.clicked()) {
        *open = k;
    }
    let painter = ui.painter_at(bar);
    let px = ui.ctx().pixels_per_point().recip();
    for (k, r) in rects.iter().enumerate() {
        let opened = k == *open;
        let st = if opened {
            &dock.tab.active
        } else if responses[k].hovered() {
            &dock.tab.hovered
        } else {
            &dock.tab.inactive
        };
        painter.rect_filled(*r, st.corner_radius, st.bg_fill);
        painter.rect_stroke(
            *r,
            st.corner_radius,
            Stroke::new(1.0, st.outline_color),
            StrokeKind::Inside,
        );
        if opened {
            // Joined to the page under it.
            painter.hline(
                (r.left() + 1.5)..=(r.right() - 1.5),
                r.bottom() - 0.5,
                Stroke::new(2.0, st.bg_fill),
            );
        } else {
            painter.hline(
                r.x_range(),
                bar.bottom() - px,
                Stroke::new(px, dock.tab_bar.hline_color),
            );
        }
        let g = galleys[k].clone();
        painter.galley_with_override_text_color(r.center() - g.size() / 2.0, g, st.text_color);
    }
    // The bar's line on from the last tab to the pane's edge.
    if x < bar.right() {
        painter.hline(
            x..=bar.right(),
            bar.bottom() - px,
            Stroke::new(px, dock.tab_bar.hline_color),
        );
    }
    ui.add_space(4.0);
    responses
}

/// `tabs` as index-card tabs: the open one raised, in front of the others and
/// joined to the page below it, with a blue band along its top; the others set
/// back behind it, lighter under the pointer.
fn tabs_1995(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    labels: &[(&str, Option<&str>)],
    open: &mut usize,
) -> Vec<egui::Response> {
    use egui::{pos2, vec2, Color32, CornerRadius, FontId, Rect, Sense, Stroke};
    const PAD: f32 = 10.0; // text to the tab's sides
    const H: f32 = 22.0; // the open tab's height
    const BACK: f32 = 3.0; // how much lower the closed tabs start
    const OVER: f32 = 2.0; // how far the open tab reaches over its neighbours
    const CUT: f32 = 3.0; // the corners' cut
    let id = ui.id().with(("form_tabs", id));
    let font = FontId::proportional(12.5);
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), H + 1.0), Sense::hover());
    let base = strip.bottom() - 1.0;
    // Each tab where it sits when closed.
    let galleys: Vec<_> = labels
        .iter()
        .map(|(t, _)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), ink::LABEL()))
        .collect();
    let mut x = strip.left() + OVER;
    let rects: Vec<Rect> = galleys
        .iter()
        .map(|g| {
            let w = g.size().x + 2.0 * PAD;
            let r = Rect::from_min_max(pos2(x, strip.top() + BACK), pos2(x + w, base));
            x += w;
            r
        })
        .collect();
    let responses: Vec<egui::Response> = rects
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let r = ui.interact(*r, id.with(k), Sense::click());
            match labels[k].1 {
                Some(h) => r.on_hover_text(h),
                None => r,
            }
        })
        .collect();
    if let Some(k) = responses.iter().position(|r| r.clicked()) {
        *open = k;
    }
    let open_now = (*open).min(labels.len().saturating_sub(1));

    // The page's colour, and the bevel's: light above and to the left,
    // shadow and dark to the right, as raised things were drawn.
    let page = ink::PANEL_BG();
    let light = page.lerp_to_gamma(Color32::WHITE, 0.45);
    let shadow = page.lerp_to_gamma(Color32::BLACK, 0.3);
    let dark = page.lerp_to_gamma(Color32::BLACK, 0.6);
    let blue = ui.visuals().selection.bg_fill;
    let painter = ui.painter_at(strip.expand(1.0));
    let line = |a: egui::Pos2, b: egui::Pos2, c: Color32| {
        painter.line_segment([a, b], Stroke::new(1.0, c));
    };
    let draw = |k: usize| {
        let opened = k == open_now;
        let r = if opened {
            Rect::from_min_max(
                pos2(rects[k].left() - OVER, strip.top()),
                pos2(rects[k].right() + OVER, base + 1.0),
            )
        } else {
            rects[k]
        };
        let fill = if opened {
            page
        } else if responses[k].hovered() {
            page.lerp_to_gamma(Color32::WHITE, 0.1)
        } else {
            page.lerp_to_gamma(Color32::BLACK, 0.12)
        };
        painter.rect_filled(
            r,
            CornerRadius {
                nw: CUT as u8,
                ne: CUT as u8,
                sw: 0,
                se: 0,
            },
            fill,
        );
        let (l, t, rt, b) = (r.left() + 0.5, r.top() + 0.5, r.right() - 0.5, r.bottom());
        line(pos2(l, b), pos2(l, t + CUT), light);
        line(pos2(l, t + CUT), pos2(l + CUT, t), light);
        line(pos2(l + CUT, t), pos2(rt - CUT, t), light);
        line(pos2(rt - CUT, t), pos2(rt, t + CUT), dark);
        line(pos2(rt, t + CUT), pos2(rt, b), dark);
        line(pos2(rt - 1.0, t + CUT), pos2(rt - 1.0, b), shadow);
        if opened {
            painter.rect_filled(
                Rect::from_min_max(pos2(l + 2.0, t + 1.5), pos2(rt - 2.0, t + 4.0)),
                CornerRadius::same(1),
                blue,
            );
        }
        let g = galleys[k].clone();
        let at = r.center() - g.size() / 2.0 + vec2(0.0, if opened { 1.0 } else { 0.0 });
        painter.galley_with_override_text_color(at, g, if opened { ink::TITLE() } else { ink::LABEL() });
    };
    // The closed tabs behind, the page's edge, then the open tab over both.
    for k in (0..labels.len()).filter(|k| *k != open_now) {
        draw(k);
    }
    line(pos2(strip.left(), base + 0.5), pos2(strip.right(), base + 0.5), light);
    if !labels.is_empty() {
        draw(open_now);
    }
    ui.add_space(4.0);
    responses
}

/// A checkbox whose box shows on the group's background in every theme.
pub fn check(ui: &mut egui::Ui, v: &mut bool) -> egui::Response {
    let row = ui.next_auto_id();
    fill(|| ("On or off".into(), if *v { "On" } else { "Off" }.into()));
    let w = &mut ui.visuals_mut().widgets;
    for s in [&mut w.inactive, &mut w.hovered] {
        s.bg_stroke = egui::Stroke::new(1.0, ink::LABEL());
    }
    w.inactive.bg_fill = ink::PANEL_BG();
    let mut r = ui.add(egui::Checkbox::without_text(v));
    edge_if_follows(ui, row, r.rect);
    // Probed (see `probing`): the other way, found by what changed.
    if probe_row(ui, right_click(&r), 0.0, None, row) {
        *v = !*v;
        r.mark_changed();
    }
    r
}

/// Where a row was right-clicked this frame, on its response.
fn right_click(r: &egui::Response) -> Option<egui::Pos2> {
    r.secondary_clicked()
        .then(|| r.interact_pointer_pos().unwrap_or(r.rect.left_bottom()))
}

/// An orange edge around a row whose value follows another (a reference, a
/// promotion), where its field is not drawn orange itself.
fn edge_if_follows(ui: &egui::Ui, row: egui::Id, rect: egui::Rect) {
    if follows(row) {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            3.0,
            egui::Stroke::new(2.0, follows_orange()),
            egui::StrokeKind::Outside,
        );
    }
}

/// Sliders fill the value column, with a rail that shows on the group.
/// A setting's label camel cased, an attribute's name: "Stray Pull" →
/// "strayPull".
pub fn camel(label: &str) -> String {
    let mut out = String::new();
    for (k, w) in label.split_whitespace().enumerate() {
        let w: String = w.chars().filter(|c| c.is_alphanumeric()).collect();
        let mut cs = w.chars();
        if let Some(c) = cs.next() {
            if k == 0 {
                out.extend(c.to_lowercase());
            } else {
                out.extend(c.to_uppercase());
            }
            out.extend(cs.flat_map(|c| c.to_lowercase()));
        }
    }
    out
}

/// Where a map's Paint button asks for a Paint Attribute: the attribute's
/// name, taken by the caller that can change the graph.
pub const PAINT_REQUEST: &str = "groom_map_paint_request";
/// The attributes Paint Attribute nodes above the operator shown paint, set
/// by the caller before its panel is drawn.
pub const PAINTED: &str = "groom_map_painted";

/// Whether a Paint Attribute above paints `attribute`.
fn painted(ui: &egui::Ui, attribute: &str) -> bool {
    !attribute.is_empty()
        && ui.data(|d| {
            d.get_temp::<std::sync::Arc<Vec<String>>>(egui::Id::new(PAINTED))
                .is_some_and(|v| v.iter().any(|a| a == attribute))
        })
}

pub fn slider_look(ui: &mut egui::Ui) {
    ui.spacing_mut().slider_width = (ui.available_width() - 66.0).max(40.0);
    ui.visuals_mut().widgets.inactive.bg_fill = ink::RAIL();
}

/// An error shown here is printed to the terminal too, once (Imago's rule:
/// `crate::errors`).
pub fn status_label(ui: &mut egui::Ui, s: Status, text: &str) -> egui::Response {
    if s == Status::Bad {
        crate::errors::report("", text);
    }
    let (mark, col) = match s {
        Status::Ok => (format!("{} ", crate::icons::CHECK), ink::OK()),
        Status::Bad => (format!("{} ", crate::icons::X), ink::BAD()),
        Status::Info => (String::new(), ink::DIM()),
    };
    ui.add(egui::Label::new(egui::RichText::new(format!("{mark}{text}")).color(col)).wrap())
}

/// Held while dragging one number of a row (X, Y, Z…), the others move by as
/// much: Alt, Option on macOS. Not Shift, which egui's fields take for finer
/// dragging (the two together: all of them, finely).
pub fn together(ui: &egui::Ui) -> bool {
    ui.input(|i| i.modifiers.alt)
}

/// A row of numbers drawn, `before` what they were: with `together` held and
/// one of them changed, the others changed by as much.
pub fn moved_together(ui: &egui::Ui, before: &[f32], v: &mut [f32]) {
    if together(ui) {
        all_by_one(before, v);
    }
}

/// One of `v` changed from `before`: the others changed by as much. None or
/// several changed: as it is.
fn all_by_one(before: &[f32], v: &mut [f32]) {
    if before.len() != v.len() {
        return;
    }
    let changed: Vec<usize> = (0..v.len()).filter(|&k| v[k] != before[k]).collect();
    if let [k] = changed[..] {
        let by = v[k] - before[k];
        for (j, x) in v.iter_mut().enumerate() {
            if j != k {
                *x += by;
            }
        }
    }
}

/// X, Y, Z fields filling the width. Alt held, dragging one moves all three
/// (`together`).
pub fn xyz_fields(ui: &mut egui::Ui, v: &mut [f32; 3], speed: f64, unit: &str) -> bool {
    let before = *v;
    let changed = ui
        .horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let w = ((ui.available_width() - 2.0 * gap) / 3.0).max(30.0);
            let h = ui.spacing().interact_size.y;
            let mut changed = false;
            for (a, p) in v.iter_mut().zip(["X ", "Y ", "Z "]) {
                let r = number(ui, Some([w, h]), a, |d| {
                    d.speed(speed).max_decimals(3).prefix(p).suffix(unit)
                });
                changed |= r.changed();
            }
            changed
        })
        .inner;
    moved_together(ui, &before, &mut v[..]);
    changed
}

/// Side-by-side buttons for two short choices, else a drop-down.
pub fn choice_widget<T: PartialEq + Clone + serde::Serialize>(
    ui: &mut egui::Ui,
    id: egui::Id,
    v: &mut T,
    options: &[(T, &str)],
) -> bool {
    choices_as(ui, id, v, options, false)
}

/// `choice_widget`, a drop-down whatever the options when `dropdown`.
fn choices_as<T: PartialEq + Clone + serde::Serialize>(
    ui: &mut egui::Ui,
    id: egui::Id,
    v: &mut T,
    options: &[(T, &str)],
    dropdown: bool,
) -> bool {
    let row = ui.next_auto_id();
    fill(|| {
        (
            format!("One of: {}", options.iter().map(|o| o.1).collect::<Vec<_>>().join(", ")),
            options
                .iter()
                .find(|o| o.0 == *v)
                .map(|o| o.1.to_string())
                .unwrap_or_default(),
        )
    });
    if let Some(k) = record_choice(options.len(), options.iter().position(|o| o.0 == *v)) {
        *v = options[k].0.clone();
        record_when(options[k].1);
    }
    let chars: usize = options.iter().map(|o| o.1.len()).sum();
    let fits =
        !dropdown && options.len() <= 2 && (chars as f32) * 7.5 + options.len() as f32 * 18.0 < ui.available_width();
    let before = options.iter().position(|o| o.0 == *v);
    let shown = ui.scope(|ui| {
        choice_shown(ui, id, v, options, fits);
    });
    let rect = shown.response.rect;
    edge_if_follows(ui, row, rect);
    // Probed (see `probing`): the next option, found by what changed; its
    // options kept, for a list promoted.
    let at = ui.input(|i| {
        i.pointer
            .secondary_clicked()
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    if probe_row(ui, at.filter(|p| rect.contains(*p)), 0.0, None, row) {
        let kept: Vec<(String, serde_json::Value)> = options
            .iter()
            .map(|(t, l)| (l.to_string(), serde_json::to_value(t).unwrap_or_default()))
            .collect();
        PROBING.with(|p| p.borrow_mut().choices.insert(row, kept));
        let k = before.map_or(0, |k| (k + 1) % options.len().max(1));
        if let Some(o) = options.get(k) {
            *v = o.0.clone();
        }
        return true;
    }
    options.iter().position(|o| o.0 == *v) != before
}

/// The options of `choice_widget`: side by side when they `fit`, else a
/// drop-down.
fn choice_shown<T: PartialEq + Clone>(ui: &mut egui::Ui, id: egui::Id, v: &mut T, options: &[(T, &str)], fits: bool) {
    if fits {
        ui.horizontal(|ui| {
            for (t, name) in options {
                if ui.selectable_label(*v == *t, *name).clicked() {
                    *v = t.clone();
                }
            }
        });
    } else {
        let current = options.iter().find(|o| o.0 == *v).map(|o| o.1).unwrap_or("");
        egui::ComboBox::from_id_salt(id)
            .width(ui.available_width() - 8.0)
            .selected_text(current)
            .show_ui_hold(ui, |ui| {
                for (t, name) in options {
                    if ui.selectable_label(*v == *t, *name).clicked() {
                        *v = t.clone();
                    }
                }
            });
    }
}

// Finding a row's number in the operator's parameters

/// What the parameters a right-click on a number's row stands for (see
/// `probing`): no operator's number is likely to be it.
pub const PROBE: f64 = 7_777_777.0;

/// What a text row's text stands for while probed, as `PROBE` for a number's:
/// letters and digits only, so a row that makes its text a path or a name
/// keeps them (found in what it makes, in any case).
pub const PROBE_TEXT: &str = "xmsprobe7777777";

/// Finding which of an operator's numbers a row shows.
#[derive(Default)]
struct Probing {
    on: bool,
    /// The number right-clicked: its value before, where the pointer was.
    clicked: Option<(f64, egui::Pos2)>,
    /// A text row right-clicked: its text before.
    text: Option<String>,
    /// The row right-clicked: its key.
    clicked_row: Option<egui::Id>,
    /// The row being found this frame, while nothing is clicked.
    finding: Option<egui::Id>,
    /// What the rows are known for: the operator and its references.
    whose: u64,
    /// Each row's number, by the row's key: its path, None for a row with
    /// none found.
    rows: std::collections::HashMap<egui::Id, Option<String>>,
    /// The numbers that follow another (references), drawn orange.
    linked: Vec<String>,
    /// A list's options (each its label and its value as JSON), by the row's
    /// key: seen while probing, for a list promoted.
    choices: std::collections::HashMap<egui::Id, Vec<(String, serde_json::Value)>>,
    /// The group whose rows are being drawn, its title.
    group: Option<String>,
    /// Each group's rows drawn this frame: the group's title, the row's key.
    group_rows: Vec<(String, egui::Id)>,
    /// A group's title right-clicked: the title, where the pointer was.
    group_clicked: Option<(String, egui::Pos2)>,
    /// A group whose rows are all to be found (Promote Group), whatever
    /// follows what: its title. Kept until done.
    seeking: Option<String>,
}

thread_local! {
    static PROBING: std::cell::RefCell<Probing> = std::cell::RefCell::new(Probing::default());
}

/// A row probed this frame: right-clicked (its value before, where the
/// pointer was), or being found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Probe {
    Clicked(f64, egui::Pos2),
    Finding(egui::Id),
}

/// While on, a right-click on a number's row (a slider, a drag field, X Y Z,
/// U V) puts `PROBE` in its place for the caller to find the number's path in
/// the operator's parameters, then put the value back (`probed`). And while
/// numbers of the operator follow others (`linked`), one row a frame not yet
/// known is probed the same way, untouched, so the rows of those numbers are
/// found and drawn orange. On only while an operator's own parameters are
/// drawn: never for an ICE node's. The rows found are kept while `whose` (the
/// operator and its references) is the same.
pub fn probing(on: bool, whose: u64, linked: Vec<String>) {
    PROBING.with(|p| {
        let mut p = p.borrow_mut();
        if p.whose != whose {
            p.rows.clear();
            p.choices.clear();
            p.whose = whose;
        }
        p.on = on;
        p.clicked = None;
        p.clicked_row = None;
        p.text = None;
        p.finding = None;
        p.linked = linked;
        p.group_rows.clear();
        p.group_clicked = None;
    });
}

/// The row probed this frame. Probing stops.
pub fn probed() -> Option<Probe> {
    PROBING.with(|p| {
        let mut p = p.borrow_mut();
        p.on = false;
        let clicked = p.clicked.take().map(|(v, at)| Probe::Clicked(v, at));
        clicked.or(p.finding.take().map(Probe::Finding))
    })
}

/// `f` with probing off: rows that are not parameters (a node's name).
pub fn unprobed<R>(f: impl FnOnce() -> R) -> R {
    let was = PROBING.with(|p| std::mem::replace(&mut p.borrow_mut().on, false));
    let r = f();
    PROBING.with(|p| p.borrow_mut().on = was);
    r
}

/// The text of the text row right-clicked this frame (see `probed`), when it
/// was a text row.
pub fn probed_text() -> Option<String> {
    PROBING.with(|p| p.borrow().text.clone())
}

/// Whether a row's number is `PROBE` this frame, put back after the panel:
/// what a change to it would set off (a Merge making its inputs) waits.
pub fn probe_put() -> bool {
    PROBING.with(|p| {
        let p = p.borrow();
        p.clicked.is_some() || p.finding.is_some()
    })
}

/// The number the row being found shows: its path, or None.
pub fn found(row: egui::Id, path: Option<String>) {
    PROBING.with(|p| {
        p.borrow_mut().rows.insert(row, path);
    });
}

/// Whether the row with key `row`, while probing, shows a number that follows
/// another: its own path, or a list it is a row of (`paths/0` of `paths`).
fn follows(row: egui::Id) -> bool {
    PROBING.with(|p| {
        let p = p.borrow();
        let linked = |path: &str| {
            p.linked
                .iter()
                .any(|l| path == l || path.strip_prefix(l.as_str()).is_some_and(|r| r.starts_with('/')))
        };
        p.on && matches!(p.rows.get(&row), Some(Some(path)) if linked(path))
    })
}

/// The title of the group the row right-clicked is in: a parameter promoted
/// from it goes in a group of that name, as Promote Group puts it. Empty
/// outside a group.
pub fn row_group() -> String {
    PROBING.with(|p| {
        let p = p.borrow();
        p.clicked_row
            .and_then(|r| p.group_rows.iter().find(|(_, x)| *x == r))
            .map(|(g, _)| g.clone())
            .unwrap_or_default()
    })
}

/// The options of the list row right-clicked or found (`row`), when it was a
/// list: each its label and its value as JSON.
pub fn row_choices(row: Option<egui::Id>) -> Vec<(String, serde_json::Value)> {
    PROBING.with(|p| {
        let p = p.borrow();
        let row = row.or(p.clicked_row);
        row.and_then(|r| p.choices.get(&r).cloned()).unwrap_or_default()
    })
}

/// The group whose title was right-clicked this frame, and where.
pub fn group_clicked() -> Option<(String, egui::Pos2)> {
    PROBING.with(|p| p.borrow_mut().group_clicked.take())
}

/// Find every row of group `title` (Promote Group), one a frame while
/// nothing is done; None stops.
pub fn seek_group(title: Option<String>) {
    PROBING.with(|p| p.borrow_mut().seeking = title);
}

/// Whether a group's rows are being found (`seek_group`): each probed row is
/// to be put back.
pub fn seeking() -> bool {
    PROBING.with(|p| p.borrow().seeking.is_some())
}

/// A list's button that adds a row (`r`), probed as a row of the list: a row
/// of the probe text is added, so an empty list is found and promoted whole.
pub fn probe_list(ui: &egui::Ui, r: &egui::Response, list: &mut Vec<String>) {
    if probe_row(ui, right_click(r), 0.0, Some(""), r.id) {
        list.push(PROBE_TEXT.to_string());
    }
}

/// The rows of group `title` drawn this frame, once each is found: its path
/// (None for a row that is not a parameter) and its options (a list's). None
/// while some are still to be found.
pub fn group_found(title: &str) -> Option<Vec<(Option<String>, Vec<(String, serde_json::Value)>)>> {
    PROBING.with(|p| {
        let p = p.borrow();
        let mut out = vec![];
        for (g, row) in &p.group_rows {
            if g != title {
                continue;
            }
            let path = p.rows.get(row)?.clone();
            out.push((path, p.choices.get(row).cloned().unwrap_or_default()));
        }
        Some(out)
    })
}

/// A number a row edits: written as `PROBE` and read back.
pub trait Probed {
    fn get(&self) -> f64;
    fn put(&mut self, x: f64);
}

macro_rules! probed {
    ($($t:ty),*) => {$(
        impl Probed for $t {
            fn get(&self) -> f64 {
                *self as f64
            }
            fn put(&mut self, x: f64) {
                *self = x as $t;
            }
        }
    )*};
}
probed!(f32, f64, i32, i64, u32, u64, usize);

/// A number that follows another: desaturated orange.
pub fn follows_orange() -> egui::Color32 {
    egui::Color32::from_rgb(160, 118, 78)
}

/// A number field (a `DragValue` on `v`, made by `make`), at `size` or its
/// own, dark when fields are, orange when it follows another: a right-click
/// on it, while probing, is taken (see `probing`). Every number field of the
/// Parameters pane is one, so each has the references and Promote menu.
pub fn number<T: egui::emath::Numeric + Probed>(
    ui: &mut egui::Ui,
    size: Option<[f32; 2]>,
    v: &mut T,
    make: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> egui::Response {
    let row = ui.next_auto_id();
    fill(|| ("Number".into(), num(v.get())));
    let orange = follows(row);
    let d = make(egui::DragValue::new(&mut *v)).update_while_editing(false);
    let mut r = if orange {
        ui.scope(|ui| {
            let vis = ui.visuals_mut();
            let hover = egui::Color32::from_rgb(182, 136, 92);
            for (w, fill) in [
                (&mut vis.widgets.inactive, follows_orange()),
                (&mut vis.widgets.open, follows_orange()),
                (&mut vis.widgets.hovered, hover),
                (&mut vis.widgets.active, hover),
            ] {
                w.bg_fill = fill;
                w.weak_bg_fill = fill;
                w.fg_stroke.color = egui::Color32::WHITE;
            }
            match size {
                Some(s) => ui.add_sized(s, d),
                None => ui.add(d),
            }
        })
        .inner
    } else {
        match size {
            Some(s) => ui.field_sized(s, d),
            None => ui.field(d),
        }
    };
    probe(ui, &mut r, v, row);
    r
}

/// A slider (made by `make` on `v`), on orange when it follows another: a
/// right-click does not move it, and, while probing, is taken (see
/// `probing`).
pub fn slider<T: egui::emath::Numeric + Probed>(
    ui: &mut egui::Ui,
    v: &mut T,
    make: impl FnOnce(&mut T) -> egui::Slider<'_>,
) -> egui::Response {
    let row = ui.next_auto_id();
    fill(|| ("Number".into(), num(v.get())));
    let behind = follows(row).then(|| ui.painter().add(egui::Shape::Noop));
    let before = v.get();
    let mut r = ui.add(make(&mut *v).update_while_editing(false));
    if let Some(at) = behind {
        let rect = r.rect.expand(2.0);
        ui.painter()
            .set(at, egui::Shape::rect_filled(rect, 3.0, follows_orange()));
    }
    // egui moves a slider under any button: not under the right one.
    if r.secondary_clicked() || (r.is_pointer_button_down_on() && ui.input(|i| i.pointer.secondary_down())) {
        v.put(before);
    }
    probe(ui, &mut r, v, row);
    r
}

/// While probing: a row's number right-clicked, or a row not yet known, one
/// a frame, on a frame where nothing but the pointer moving happens: `PROBE`
/// in its place, marked changed so a caller that copies the number writes it
/// back. Until every row is known, another frame is asked for.
fn probe(ui: &egui::Ui, r: &mut egui::Response, v: &mut impl Probed, row: egui::Id) {
    let was = v.get();
    if probe_row(ui, right_click(r), was, None, row) {
        v.put(PROBE);
        r.mark_changed();
    }
}

/// Whether row `row` (its response `r`, its number `was`, or its text) is
/// probed this frame (see `probe`): right-clicked, or found while nothing is
/// done.
fn probe_row(ui: &egui::Ui, clicked_at: Option<egui::Pos2>, was: f64, text: Option<&str>, row: egui::Id) -> bool {
    let clicked = clicked_at.is_some();
    let still = || {
        let quiet = ui.input(|i| {
            !i.pointer.any_down()
                && !i.pointer.any_released()
                && i.events
                    .iter()
                    .all(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)))
        });
        quiet && ui.memory(|m| m.focused().is_none())
    };
    PROBING.with(|p| {
        let mut p = p.borrow_mut();
        if !p.on {
            return false;
        }
        if let Some(g) = p.group.clone() {
            if !p.group_rows.iter().any(|(_, r)| *r == row) {
                p.group_rows.push((g, row));
            }
        }
        if p.clicked.is_some() {
            return false;
        }
        let sought = p.seeking.is_some() && p.seeking == p.group;
        if clicked {
            p.clicked = clicked_at.map(|at| (was, at));
            p.clicked_row = Some(row);
            p.text = text.map(str::to_string);
        } else if (!p.linked.is_empty() || sought) && !p.rows.contains_key(&row) {
            ui.ctx().request_repaint();
            if p.finding.is_some() || !still() {
                return false;
            }
            p.finding = Some(row);
        } else {
            return false;
        }
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// While probing, the number right-clicked is taken and probing stops;
    /// not probing, nothing is. A row found is kept for the same operator and
    /// references, and shows orange when its number follows another.
    #[test]
    fn probing_takes_one_number() {
        probing(true, 1, vec!["scale/2".into()]);
        PROBING.with(|p| p.borrow_mut().clicked = Some((2.0, egui::pos2(1.0, 1.0))));
        assert!(probe_put(), "a change set off by the probe waits");
        assert_eq!(probed(), Some(Probe::Clicked(2.0, egui::pos2(1.0, 1.0))));
        assert!(!probe_put());
        assert_eq!(probed(), None);
        let row = egui::Id::new("row");
        found(row, Some("scale/2".into()));
        assert!(!follows(row), "not probing: no row is drawn orange");
        probing(true, 1, vec!["scale/2".into()]);
        assert!(follows(row), "the row found is kept for the same operator");
        probing(true, 1, vec![]);
        assert!(!follows(row), "it follows no more");
        probing(true, 2, vec!["scale/2".into()]);
        assert!(!follows(row), "another operator: its rows are found again");
        let mut x = 3.0f32;
        x.put(PROBE);
        assert_eq!(x.get(), PROBE, "the probe is a number a float holds exactly");
        let mut n = 4u32;
        n.put(PROBE);
        assert_eq!(n.get(), PROBE);
    }

    /// A group's rows sought (Promote Group): an empty list is found by its
    /// button that adds a row, which adds the probe; once found, the group is.
    #[test]
    fn an_empty_list_is_found_by_its_add_button() {
        let ctx = egui::Context::default();
        let frame = |list: &mut Vec<String>| {
            ctx.run_ui(Default::default(), |ui| {
                group(ui, "Paths", None, |f| {
                    let add = f.ui.button("+ Row");
                    probe_list(f.ui, &add, list);
                });
            })
            .drop_without_applying_deltas();
        };
        probing(true, 7, vec![]);
        seek_group(Some("Paths".into()));
        assert!(seeking());
        let mut list = vec![];
        frame(&mut list);
        assert_eq!(list, vec![PROBE_TEXT.to_string()], "the probe is a row of it");
        let Some(Probe::Finding(row)) = probed() else {
            panic!("the button is found")
        };
        assert_eq!(group_found("Paths"), None, "not yet known");
        found(row, Some("paths/0".into()));
        let mut list = vec![];
        probing(true, 7, vec![]);
        frame(&mut list);
        assert!(list.is_empty(), "known: not probed again");
        probed();
        assert_eq!(group_found("Paths"), Some(vec![(Some("paths/0".to_string()), vec![])]));
        seek_group(None);
    }

    /// A text field changes its text on Enter, not as each letter is typed;
    /// Escape leaves it as it was.
    #[test]
    fn text_is_changed_on_enter() {
        let ctx = egui::Context::default();
        let id = egui::Id::new("field");
        let frame = |v: &mut String, events: Vec<egui::Event>| {
            let mut changed = false;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                changed |= typed(ui, v, |ui, t| ui.add(egui::TextEdit::singleline(t).id(id))).changed();
            })
            .drop_without_applying_deltas();
            changed
        };
        let key = |k: egui::Key| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut v = "1".to_string();
        frame(&mut v, vec![]);
        ctx.memory_mut(|m| m.request_focus(id));
        assert!(!frame(&mut v, vec![egui::Event::Text("2".into())]));
        assert!(!frame(&mut v, vec![egui::Event::Text("5".into())]));
        assert_eq!(v, "1", "not while typing");
        let mut changed = frame(&mut v, vec![key(egui::Key::Enter)]);
        changed |= frame(&mut v, vec![]);
        assert!(changed);
        assert_eq!(v, "125", "on Enter");
        ctx.memory_mut(|m| m.request_focus(id));
        frame(&mut v, vec![egui::Event::Text("9".into())]);
        let mut changed = frame(&mut v, vec![key(egui::Key::Escape)]);
        changed |= frame(&mut v, vec![]);
        assert!(!changed);
        assert_eq!(v, "125", "Escape leaves it");
    }

    use super::ink::luminance;
    use egui::Color32;

    /// Contrast as WCAG has it: (lighter + 0.05) / (darker + 0.05).
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// The status colours read on the greys the groups take, light or dark:
    /// 2.75 to 1 at the least, at the middle grey where dark and light read
    /// alike, far more away from it; the old ones were under 2 on light greys.
    #[test]
    fn status_colours_read_on_the_groups() {
        let pick = |bg: Color32, dark: Color32, light: Color32| if luminance(bg) > 0.18 { dark } else { light };
        for g in [40u8, 60, 80, 100, 108, 118, 125, 130, 150, 170, 190, 210] {
            let bg = Color32::from_gray(g);
            let ok = pick(bg, Color32::from_rgb(0, 60, 15), Color32::from_rgb(170, 240, 170));
            let bad = pick(bg, Color32::from_rgb(110, 0, 0), Color32::from_rgb(255, 185, 170));
            assert!(contrast(ok, bg) >= 2.75, "green on grey {g}: {}", contrast(ok, bg));
            assert!(contrast(bad, bg) >= 2.75, "red on grey {g}: {}", contrast(bad, bg));
        }
    }

    /// Dragging one of a row with Alt: the others move by as much; nothing or
    /// several changed (a value typed, a paste), they are left.
    #[test]
    fn one_number_dragged_moves_the_others_by_as_much() {
        let before = [1.0, 2.0, -1.0];
        let mut v = [1.5, 2.0, -1.0];
        all_by_one(&before, &mut v);
        assert_eq!(v, [1.5, 2.5, -0.5]);
        let mut same = before;
        all_by_one(&before, &mut same);
        assert_eq!(same, before);
        let mut two = [0.0, 0.0, -1.0];
        all_by_one(&before, &mut two);
        assert_eq!(two, [0.0, 0.0, -1.0]);
    }
}

/// The Transform group of an operator that makes a prim (Cube, Sphere, Grid,
/// Camera, Light): the prim's own transform, as the Transform operator's.
/// Without Scale where a scale would say nothing or distort (a camera, a
/// dome, a distant light).
pub fn xform_group(ui: &mut egui::Ui, x: &mut crate::types::Xform, scales: bool, hint: &str) {
    let mut reset = false;
    group_with(
        ui,
        "Transform",
        Some(hint),
        |ui| {
            if ui.small_button("Reset").clicked() {
                reset = true;
            }
        },
        |f| {
            f.xyz("Translate", None, &mut x.translate, 0.01, "");
            f.xyz(
                "Rotate",
                Some("Degrees, turned in the Rotate Order"),
                &mut x.rotate,
                0.5,
                "°",
            );
            let orders: Vec<(crate::types::RotationOrder, &str)> = crate::types::RotationOrder::ALL
                .iter()
                .map(|o| (*o, o.label()))
                .collect();
            f.dropdown(
                "Rotate Order",
                Some("The order the three turns are made in, about the parent's axes: XYZ turns about X first, as USD's rotateXYZ, Maya's and Houdini's xyz"),
                &mut x.order,
                &orders,
            );
            if scales {
                f.xyz(
                    "Scale",
                    Some("Scales the prim as USD does: a light's own size (width, height, radius) stays as it is"),
                    &mut x.scale,
                    0.01,
                    "",
                );
            }
            f.xyz(
                "Pivot",
                Some("The point it turns and scales about, in its own space; the handles in the Viewer are there"),
                &mut x.pivot,
                0.01,
                "",
            );
        },
    );
    if reset {
        *x = crate::types::Xform {
            order: x.order,
            ..Default::default()
        };
    }
}

// ------------------------------------------------------------- recording

/// A row a panel drew, recorded for the documentation's node reference
/// (`crate::docs_reference`): the tabs open above it, its group, its label,
/// its tooltip and what kind of value it holds.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Recorded {
    pub tabs: Vec<String>,
    pub group: String,
    pub group_hint: String,
    pub label: String,
    pub hint: String,
    pub kind: String,
    /// What it held when recorded: a new operator's default.
    pub value: String,
    /// The choices it is shown after, when the panel shows it only then: each
    /// one way to see it ("Mode: Reference").
    pub when: Vec<String>,
}

/// The tabs a panel offers, recorded: their labels and tooltips.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RecordedTabs {
    pub above: Vec<String>,
    pub tabs: Vec<(String, String)>,
}

#[derive(Default)]
struct Recorder {
    on: bool,
    rows: Vec<Recorded>,
    tab_sets: Vec<RecordedTabs>,
    group: (String, String),
    kind: Option<(String, String)>,
    /// What to pick at each switch (a `tabs` call or a choice), in the order
    /// they come, while recording (`None`: as it is); and for each, how many
    /// it offered and which it showed first.
    forced: Vec<Option<usize>>,
    switches: Vec<(usize, usize)>,
    open: Vec<String>,
    when: Vec<String>,
}

thread_local! {
    static RECORDER: std::cell::RefCell<Recorder> = std::cell::RefCell::new(Recorder::default());
}

/// Start recording what panels draw on this thread, picking at the `n`th
/// switch (a `tabs` call or a choice) `forced[n]`.
pub fn record_start(forced: Vec<Option<usize>>) {
    RECORDER.with(|r| {
        *r.borrow_mut() = Recorder {
            on: true,
            forced,
            ..Default::default()
        }
    });
}

/// Stop recording: the rows drawn, the tab sets offered, and for each
/// switch how many it offered and which it showed unforced.
pub fn record_stop() -> (Vec<Recorded>, Vec<RecordedTabs>, Vec<(usize, usize)>) {
    RECORDER.with(|r| {
        let r = std::mem::take(&mut *r.borrow_mut());
        (r.rows, r.tab_sets, r.switches)
    })
}

/// A choice of `n` options showing `at`, recorded; while recording, the
/// option to show instead, when one is asked for.
fn record_choice(n: usize, at: Option<usize>) -> Option<usize> {
    if !recording() || n == 0 {
        return None;
    }
    RECORDER.with(|r| {
        let mut r = r.borrow_mut();
        let call = r.switches.len();
        r.switches.push((n, at.unwrap_or(0)));
        let k = r
            .forced
            .get(call)
            .copied()
            .flatten()
            .filter(|k| Some(*k) != at && *k < n)?;
        Some(k)
    })
}

/// A choice drawn by a panel's own widget (a drop-down of its own) among
/// `labels`, showing `at`, recorded as `choice` records its own: its options
/// as the row's kind, and while recording the option to show instead, when
/// one is asked for (the caller sets it).
pub fn recorded_pick(labels: &[&str], at: Option<usize>) -> Option<usize> {
    fill(|| {
        (
            format!("One of: {}", labels.join(", ")),
            at.and_then(|k| labels.get(k))
                .map(|l| l.to_string())
                .unwrap_or_default(),
        )
    });
    let k = record_choice(labels.len(), at)?;
    record_when(labels[k]);
    Some(k)
}

/// A forced choice's condition, for the rows after it.
fn record_when(label: &str) {
    if recording() {
        RECORDER.with(|r| {
            let mut r = r.borrow_mut();
            let row = r.rows.last().map(|x| x.label.clone()).unwrap_or_default();
            r.when.push(format!("{row}: {label}"));
        });
    }
}

/// A number as the reference shows it: no trailing zeros.
fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

fn recording() -> bool {
    RECORDER.with(|r| r.borrow().on)
}

/// What the next row holds, for the recording.
fn kind(k: impl FnOnce() -> (String, String)) {
    if recording() {
        let k = k();
        RECORDER.with(|r| r.borrow_mut().kind = Some(k));
    }
}

fn record_group(title: &str, hint: Option<&str>) -> Option<(String, String)> {
    if !recording() {
        return None;
    }
    RECORDER.with(|r| {
        Some(std::mem::replace(
            &mut r.borrow_mut().group,
            (title.to_string(), hint.unwrap_or_default().to_string()),
        ))
    })
}

fn record_group_end(outer: Option<(String, String)>) {
    if let Some(outer) = outer {
        RECORDER.with(|r| r.borrow_mut().group = outer);
    }
}

fn record_row(label: &str, hint: Option<&str>) {
    if !recording() {
        return;
    }
    RECORDER.with(|r| {
        let mut r = r.borrow_mut();
        let (kind, value) = r.kind.take().unwrap_or_default();
        if label.trim().is_empty() {
            return;
        }
        let row = Recorded {
            when: if r.when.is_empty() {
                vec![]
            } else {
                vec![r.when.join(", ")]
            },
            tabs: r.open.clone(),
            group: r.group.0.clone(),
            group_hint: r.group.1.clone(),
            label: label.to_string(),
            hint: hint.unwrap_or_default().to_string(),
            kind,
            value,
        };
        let same = |x: &Recorded| x.tabs == row.tabs && x.group == row.group && x.label == row.label;
        if !r.rows.iter().any(same) {
            r.rows.push(row);
        }
    });
}

/// What the last row recorded holds, when its helper did not say: from the
/// widget drawn in it.
fn fill(k: impl FnOnce() -> (String, String)) {
    if !recording() {
        return;
    }
    let (kind, value) = k();
    RECORDER.with(|r| {
        if let Some(row) = r.borrow_mut().rows.last_mut() {
            if row.kind.is_empty() {
                row.kind = kind;
                row.value = value;
            }
        }
    });
}

/// A `tabs` call, recorded; while recording, the tab it opens is the one
/// asked for.
fn record_tabs(labels: &[(&str, Option<&str>)], open: &mut usize) {
    if !recording() || labels.is_empty() {
        return;
    }
    RECORDER.with(|r| {
        let mut r = r.borrow_mut();
        let call = r.switches.len();
        r.switches.push((labels.len(), *open));
        if let Some(k) = r.forced.get(call).copied().flatten() {
            *open = k.min(labels.len() - 1);
        }
        let set = RecordedTabs {
            above: r.open.clone(),
            tabs: labels
                .iter()
                .map(|(l, h)| (l.to_string(), h.unwrap_or_default().to_string()))
                .collect(),
        };
        if !r.tab_sets.contains(&set) {
            r.tab_sets.push(set);
        }
        let shown = labels[(*open).min(labels.len() - 1)].0.to_string();
        r.open.push(shown);
    });
}
