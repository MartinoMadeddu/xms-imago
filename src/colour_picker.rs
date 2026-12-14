//! Imago's colour picker, after Gaffer's: a swatch that opens a small window
//! with a hue and saturation wheel, a value bar, R G B, H S V (and A) rows,
//! each a number and a bar, the colour as it was and as it is, Cancel and OK.
//! Values are the scene's (ACEScg), any above 1 typed; the bars stop at 1.
//! What is drawn goes through the Viewer's view, as the Viewer shows it.

use egui::{Color32, Pos2, Rect, Response, Sense, Ui, Vec2};
use std::sync::Mutex;

/// A colour swatch for `c`, RGB: a click opens the picker.
pub fn rgb(ui: &mut Ui, c: &mut [f32; 3]) -> Response {
    rgb_keyed(ui, None, c)
}

/// [`rgb`] with its own `id`, for a swatch whose row changes layout: an
/// open picker is kept by the swatch's id, and egui's own ids count the
/// widgets before it, so a row going from one field to three would close it.
pub fn rgb_keyed(ui: &mut Ui, id: Option<egui::Id>, c: &mut [f32; 3]) -> Response {
    let mut v = [c[0], c[1], c[2], 1.0];
    let r = edit(ui, id, &mut v, false);
    if r.changed() {
        *c = [v[0], v[1], v[2]];
    }
    r
}

/// A colour swatch for `c`, RGBA (alpha not premultiplied): a click opens
/// the picker, with an A row.
pub fn rgba(ui: &mut Ui, c: &mut [f32; 4]) -> Response {
    edit(ui, None, c, true)
}

/// What an open picker keeps: the colour it opened on (Cancel puts it back)
/// and the last hue (kept while the colour is grey).
#[derive(Clone, Copy, Default)]
struct Open {
    was: [f32; 4],
    hue: f32,
}

const WHEEL: f32 = 176.0;
const BAR_W: f32 = 210.0;
const BAR_H: f32 = 14.0;

fn edit(ui: &mut Ui, id: Option<egui::Id>, c: &mut [f32; 4], alpha: bool) -> Response {
    let size = Vec2::new(ui.spacing().interact_size.y * 2.0, ui.spacing().interact_size.y);
    let (rect, mut response) = match id {
        Some(id) => {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            (rect, ui.interact(rect, id, Sense::click()))
        }
        None => ui.allocate_exact_size(size, Sense::click()),
    };
    let shown = display(&[[c[0], c[1], c[2], 1.0]])[0];
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, shown);
    if alpha && c[3] < 1.0 {
        // The right half shows it over grey, as it is see-through
        let half = Rect::from_min_max(rect.center_top(), rect.max);
        let over = blend(shown, Color32::from_gray(128), c[3]);
        painter.rect_filled(half, 2.0, over);
    }
    let lit = response.hovered();
    painter.rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(
            1.0,
            if lit {
                Color32::from_gray(30)
            } else {
                Color32::from_gray(90)
            },
        ),
        egui::StrokeKind::Inside,
    );
    let id = response.id;
    let state_id = id.with("colour_picker");
    let mut open: Option<Open> = ui.ctx().data(|d| d.get_temp(state_id));
    if response.clicked() && open.is_none() {
        open = Some(Open { was: *c, hue: hsv(c).0 });
    }
    let Some(mut st) = open else {
        return response.on_hover_text(format!("{:.3} {:.3} {:.3}", c[0], c[1], c[2]));
    };
    let mut keep = true;
    let mut done = false;
    let mut changed = false;
    crate::menus::at_pointer(
        ui.ctx(),
        egui::Window::new("Colour"),
        &format!("colour_picker {:?}", id),
    )
    .id(id.with("colour_picker_window"))
    .open(&mut keep)
    .collapsible(false)
    .resizable(false)
    .show(ui.ctx(), |ui| {
        changed |= window(ui, c, alpha, &mut st, &mut done);
    });
    if changed {
        response.mark_changed();
    }
    let keep = keep && !done;
    ui.ctx().data_mut(|d| {
        if keep {
            d.insert_temp(state_id, st);
        } else {
            d.remove_temp::<Open>(state_id);
        }
    });
    response
}

/// The picker's window: true when the colour changed; `close` set by
/// Cancel and OK.
fn window(ui: &mut Ui, c: &mut [f32; 4], alpha: bool, st: &mut Open, close: &mut bool) -> bool {
    let mut changed = false;
    let (_, s, v) = hsv(c);
    let h = st.hue;
    ui.horizontal_top(|ui| {
        // The wheel: hue around, saturation out from the middle
        let (rect, r) = ui.allocate_exact_size(Vec2::splat(WHEEL), Sense::click_and_drag());
        draw_wheel(ui, rect, h, s, v);
        if let Some(p) = r
            .interact_pointer_pos()
            .filter(|_| r.dragged() || r.clicked() || r.is_pointer_button_down_on())
        {
            let d = p - rect.center();
            let nh = ((-d.y).atan2(d.x) / std::f32::consts::TAU).rem_euclid(1.0);
            let ns = (d.length() / (WHEEL * 0.5)).min(1.0);
            set_hsv(c, st, nh, ns, v);
            changed = true;
        }
        // The value bar beside it
        let (rect, r) = ui.allocate_exact_size(Vec2::new(BAR_H, WHEEL), Sense::click_and_drag());
        let steps: Vec<[f32; 4]> = (0..32)
            .map(|k| {
                let t = 1.0 - k as f32 / 31.0;
                let [r, g, b] = hsv_rgb(h, s, t);
                [r, g, b, 1.0]
            })
            .collect();
        gradient(ui, rect, &steps, false);
        marker(ui, rect, 1.0 - v.min(1.0), false);
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on()) {
            let nv = (1.0 - (p.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
            set_hsv(c, st, h, s, nv);
            changed = true;
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for k in 0..3 {
                let name = ["R", "G", "B"][k];
                let now = *c;
                let ramp: Vec<[f32; 4]> = (0..24)
                    .map(|i| {
                        let mut q = now;
                        q[k] = i as f32 / 23.0;
                        q[3] = 1.0;
                        q
                    })
                    .collect();
                if let Some(t) = row(ui, name, &mut c[k], f32::INFINITY, &ramp) {
                    c[k] = t;
                }
                if c[k] != now[k] {
                    let (nh, ns, _) = hsv(c);
                    if ns > 1e-4 {
                        st.hue = nh;
                    }
                    changed = true;
                }
            }
            ui.add_space(4.0);
            let (h, s, v) = (st.hue, hsv(c).1, hsv(c).2);
            let rows: [(&str, f32, f32); 3] = [("H", h, 1.0), ("S", s, 1.0), ("V", v, f32::INFINITY)];
            for (k, (name, val, top)) in rows.into_iter().enumerate() {
                let ramp: Vec<[f32; 4]> = (0..24)
                    .map(|i| {
                        let t = i as f32 / 23.0;
                        let [r, g, b] = match k {
                            0 => hsv_rgb(t, s.max(0.6), v.clamp(0.6, 1.0)),
                            1 => hsv_rgb(h, t, v.min(1.0)),
                            _ => hsv_rgb(h, s, t),
                        };
                        [r, g, b, 1.0]
                    })
                    .collect();
                let mut x = val;
                let bar = row(ui, name, &mut x, top, &ramp);
                let x = bar.unwrap_or(x);
                if x != val {
                    let (mut nh, mut ns, mut nv) = (h, s, v);
                    match k {
                        0 => nh = x,
                        1 => ns = x,
                        _ => nv = x,
                    }
                    set_hsv(c, st, nh, ns, nv);
                    changed = true;
                }
            }
            if alpha {
                ui.add_space(4.0);
                let now = *c;
                let ramp: Vec<[f32; 4]> = (0..24)
                    .map(|i| {
                        let t = i as f32 / 23.0;
                        [
                            now[0] * t + 0.2 * (1.0 - t),
                            now[1] * t + 0.2 * (1.0 - t),
                            now[2] * t + 0.2 * (1.0 - t),
                            1.0,
                        ]
                    })
                    .collect();
                if let Some(t) = row(ui, "A", &mut c[3], 1.0, &ramp) {
                    c[3] = t;
                }
                changed |= c[3] != now[3];
            }
        });
    });
    // As it was, and as it is
    ui.add_space(6.0);
    let [was, now] = {
        let d = display(&[[st.was[0], st.was[1], st.was[2], 1.0], [c[0], c[1], c[2], 1.0]]);
        [d[0], d[1]]
    };
    ui.columns(2, |cols| {
        for (k, (label, colour)) in [("Was", was), ("Now", now)].into_iter().enumerate() {
            let ui = &mut cols[k];
            ui.small(label);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
            ui.painter().rect_filled(rect, 2.0, colour);
            ui.painter().rect_stroke(
                rect,
                2.0,
                egui::Stroke::new(1.0, Color32::from_gray(90)),
                egui::StrokeKind::Inside,
            );
        }
    });
    ui.add_space(4.0);
    ui.columns(2, |cols| {
        let w = cols[0].available_width();
        if cols[0].add_sized([w, 22.0], egui::Button::new("Cancel")).clicked() {
            if *c != st.was {
                *c = st.was;
                changed = true;
            }
            *close = true;
        }
        if cols[1].add_sized([w, 22.0], egui::Button::new("OK")).clicked() {
            *close = true;
        }
    });
    changed
}

/// A row: its name, its number (typed past 1 where `top` lets it), and a bar
/// of `ramp` (0 to 1 along it). The bar's value when it was pressed or dragged.
fn row(ui: &mut Ui, name: &str, v: &mut f32, top: f32, ramp: &[[f32; 4]]) -> Option<f32> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.add_sized([12.0, BAR_H], egui::Label::new(name));
        ui.add_sized(
            [58.0, BAR_H + 4.0],
            egui::DragValue::new(v)
                .range(0.0..=top)
                .speed(0.002)
                .max_decimals(4)
                .min_decimals(3),
        );
        let (rect, r) = ui.allocate_exact_size(Vec2::new(BAR_W, BAR_H), Sense::click_and_drag());
        gradient(ui, rect, ramp, true);
        marker(ui, rect, v.clamp(0.0, 1.0), true);
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on()) {
            out = Some(((p.x - rect.min.x) / rect.width()).clamp(0.0, 1.0));
        }
    });
    out
}

/// `steps` laid evenly along `rect` (across when `across`, else down), in the
/// Viewer's view.
fn gradient(ui: &Ui, rect: Rect, steps: &[[f32; 4]], across: bool) {
    let shown = display(steps);
    let mut mesh = egui::Mesh::default();
    let n = shown.len().max(2);
    for (k, col) in shown.iter().enumerate() {
        let t = k as f32 / (n - 1) as f32;
        let (a, b) = if across {
            let x = rect.min.x + t * rect.width();
            (Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y))
        } else {
            let y = rect.min.y + t * rect.height();
            (Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y))
        };
        mesh.colored_vertex(a, *col);
        mesh.colored_vertex(b, *col);
        if k > 0 {
            let i = (2 * k) as u32;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i + 1, i);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, Color32::from_gray(90)),
        egui::StrokeKind::Outside,
    );
}

/// A bar's handle at `t` (0 to 1 along it).
fn marker(ui: &Ui, rect: Rect, t: f32, across: bool) {
    let p = if across {
        Pos2::new(rect.min.x + t * rect.width(), rect.center().y)
    } else {
        Pos2::new(rect.center().x, rect.min.y + t * rect.height())
    };
    ui.painter().circle_filled(p, 4.5, Color32::from_gray(225));
    ui.painter()
        .circle_stroke(p, 4.5, egui::Stroke::new(1.0, Color32::from_gray(20)));
}

/// The wheel at value `v` (at most 1 drawn), its handle at `h`, `s`.
fn draw_wheel(ui: &Ui, rect: Rect, h: f32, s: f32, v: f32) {
    const RINGS: usize = 12;
    const SPOKES: usize = 72;
    let c = rect.center();
    let radius = rect.width() * 0.5;
    let vv = v.min(1.0);
    let mut cols = vec![{
        let [r, g, b] = hsv_rgb(0.0, 0.0, vv);
        [r, g, b, 1.0]
    }];
    let mut pos = vec![c];
    for ring in 1..=RINGS {
        let sat = ring as f32 / RINGS as f32;
        for k in 0..SPOKES {
            let hue = k as f32 / SPOKES as f32;
            let a = hue * std::f32::consts::TAU;
            pos.push(c + Vec2::new(a.cos(), -a.sin()) * radius * sat);
            let [r, g, b] = hsv_rgb(hue, sat, vv);
            cols.push([r, g, b, 1.0]);
        }
    }
    let shown = display(&cols);
    let mut mesh = egui::Mesh::default();
    for (p, col) in pos.iter().zip(shown) {
        mesh.colored_vertex(*p, col);
    }
    let at = |ring: usize, k: usize| (1 + (ring - 1) * SPOKES + k % SPOKES) as u32;
    for k in 0..SPOKES {
        mesh.add_triangle(0, at(1, k), at(1, k + 1));
    }
    for ring in 1..RINGS {
        for k in 0..SPOKES {
            mesh.add_triangle(at(ring, k), at(ring + 1, k), at(ring + 1, k + 1));
            mesh.add_triangle(at(ring, k), at(ring + 1, k + 1), at(ring, k + 1));
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter()
        .circle_stroke(c, radius, egui::Stroke::new(1.0, Color32::from_gray(90)));
    let a = h * std::f32::consts::TAU;
    let m = c + Vec2::new(a.cos(), -a.sin()) * radius * s.min(1.0);
    ui.painter()
        .circle_stroke(m, 5.0, egui::Stroke::new(2.0, Color32::WHITE));
    ui.painter()
        .circle_stroke(m, 6.5, egui::Stroke::new(1.0, Color32::BLACK));
}

/// `c` set from hue, saturation and value, its alpha kept; the hue kept.
fn set_hsv(c: &mut [f32; 4], st: &mut Open, h: f32, s: f32, v: f32) {
    let [r, g, b] = hsv_rgb(h, s, v);
    c[0] = r;
    c[1] = g;
    c[2] = b;
    st.hue = h;
}

/// Hue (0 to 1), saturation and value (the largest of R, G, B: past 1 for
/// values past 1).
fn hsv(c: &[f32; 4]) -> (f32, f32, f32) {
    let (r, g, b) = (c[0].max(0.0), c[1].max(0.0), c[2].max(0.0));
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let mut h = 0.0;
    if d > 0.0 {
        h = if mx == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if mx == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        } / 6.0;
    }
    (h, if mx > 0.0 { d / mx } else { 0.0 }, mx)
}

fn hsv_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    match i.rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The Viewer's view, kept while it is the same.
static SHOWN: Mutex<Option<(xms_colour::View, xms_colour::Cpu)>> = Mutex::new(None);

/// Colours in the working space as the Viewer shows them, for the screen.
fn display(colours: &[[f32; 4]]) -> Vec<Color32> {
    let mut px = colours.to_vec();
    let view = crate::colour::view(crate::colour::Pane::Viewer);
    if let Ok(mut g) = SHOWN.lock() {
        if g.as_ref().is_none_or(|(v, _)| *v != view) {
            *g = crate::colour::Colour::get()
                .cpu("", &view)
                .ok()
                .map(|cpu| (view.clone(), cpu));
        }
        if let Some((_, cpu)) = g.as_ref() {
            cpu.apply(&mut px);
        }
    }
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    px.iter()
        .map(|p| Color32::from_rgb(byte(p[0]), byte(p[1]), byte(p[2])))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hue, saturation and value there and back; a value past 1 kept.
    #[test]
    fn hsv_round_trips() {
        for c in [[0.8, 0.2, 0.05, 1.0], [0.1, 0.5, 0.9, 1.0], [2.5, 1.0, 0.5, 1.0]] {
            let (h, s, v) = hsv(&c);
            let back = hsv_rgb(h, s, v);
            for k in 0..3 {
                assert!((back[k] - c[k]).abs() < 1e-5, "{c:?} {back:?}");
            }
        }
        assert_eq!(hsv(&[2.5, 1.0, 0.5, 1.0]).2, 2.5);
    }
}
