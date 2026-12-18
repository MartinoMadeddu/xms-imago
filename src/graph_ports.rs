//! What every graph of XMS does the same way with its ports, wires and
//! selection (the scene graph, ICE graphs, MaterialX graphs):
//!
//! - **Unplugging by clicking:** click a port that has a wire (an input, or an
//!   output with one or more), then click the empty canvas: its wires come off.
//!   The picked port shows a ring and its wires the selection colour until
//!   then; Escape, or a click anywhere else, lets it go. An output picked this
//!   way still draws a new wire, so clicking an input instead connects it as
//!   before.
//! - **Unplugging in one motion:** drag from an input with a wire: the wire
//!   comes off and follows the pointer, into another input or, let go of over
//!   the canvas, nowhere. Ctrl+drag (Cmd on macOS) from an output picks up all
//!   its wires, to another output or nowhere. A plain drag from an output draws
//!   a new wire: an output feeds any number of inputs.
//! - **Box select:** drag on the empty canvas to select every node the box
//!   touches; dragging one of them moves them all; Delete deletes them.
//! - **Wires:** click a wire to select it; Delete takes it off.
//! - **Cutting:** hold X and drag across wires: every wire the line crosses
//!   comes off when the button is let go of (`Cut`).
//! - **Drawing backwards:** drag from an empty input to an output.
//! - **Left-to-right wires** (`wire_h`): out of the right of an output, into
//!   the left of an input; one going back left loops out and round.
//!
//! Each graph keeps its own state (its nodes and ports are its own types); this
//! module holds the shared shape of it and its drawing.

/// A port picked by a click, to be unplugged by a click on the canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked<N, P> {
    /// An input and the wire into it.
    Input(N, P),
    /// An output and every wire out of it.
    Output(N, P),
}

impl<N: Copy + PartialEq, P: PartialEq> Picked<N, P> {
    /// The node the port is on.
    #[cfg(test)]
    pub fn node(&self) -> N {
        match self {
            Picked::Input(n, _) | Picked::Output(n, _) => *n,
        }
    }

    /// Whether a wire from `from`'s output `out` into `to`'s input `inp` is one
    /// of the picked port's.
    pub fn holds(&self, from: N, out: &P, to: N, inp: &P) -> bool {
        match self {
            Picked::Input(n, p) => *n == to && p == inp,
            Picked::Output(n, p) => *n == from && p == out,
        }
    }
}

/// The ring around a picked port: in the selection colour, a little wider than
/// the port.
pub fn draw_picked(painter: &egui::Painter, at: egui::Pos2, radius: f32) {
    painter.circle_stroke(
        at,
        radius + 3.0,
        egui::Stroke::new(2.0, crate::theme::graph_selection()),
    );
}

/// The box being dragged out to select nodes, in screen space. `light`: over a
/// light canvas, where the dark schemes' tint would not show (ICE's and
/// MaterialX's go dark with the theme, as the scene graph's, and pass false).
pub fn draw_marquee(painter: &egui::Painter, r: egui::Rect, light: bool) {
    let (fill, edge) = if light || !crate::theme::is_dark() {
        crate::theme::marquee_light()
    } else {
        (
            // A see-through tint: unmultiplied, so its alpha scales the
            // colour down rather than adding a bright blue to the canvas.
            egui::Color32::from_rgba_unmultiplied(100, 140, 200, 40),
            crate::theme::c(120, 160, 220),
        )
    };
    painter.rect_filled(r, 2.0, fill);
    painter.rect_stroke(r, 2.0, egui::Stroke::new(1.0, edge), egui::StrokeKind::Middle);
}

/// A left-to-right wire as points, `z` the view's scale: a curve out of the
/// right of `from` into the left of `to`. Its handles grow with how far it
/// goes across, and with how far up or down when the ports are near level
/// in x, so nodes stacked above each other get an S, not a kinked diagonal.
/// A wire going back left (its input left of its output) loops: out to the
/// right, back across between the two, round into the input from the left.
pub fn wire_h(from: egui::Pos2, to: egui::Pos2, z: f32) -> Vec<egui::Pos2> {
    let dx = to.x - from.x;
    let dy = (to.y - from.y).abs();
    let mut pts = Vec::with_capacity(49);
    if dx >= 0.0 {
        let off = (dx * 0.5).max((dy * 0.4).min(120.0 * z)).max(25.0 * z);
        cubic(
            &mut pts,
            [from, egui::pos2(from.x + off, from.y), egui::pos2(to.x - off, to.y), to],
            24,
        );
    } else {
        let r = (dy * 0.5).clamp(40.0 * z, 100.0 * z);
        let m = egui::pos2((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
        let k = -dx * 0.5;
        cubic(
            &mut pts,
            [from, egui::pos2(from.x + r, from.y), egui::pos2(m.x + k, m.y), m],
            24,
        );
        pts.pop();
        cubic(
            &mut pts,
            [m, egui::pos2(m.x - k, m.y), egui::pos2(to.x - r, to.y), to],
            24,
        );
    }
    pts
}

/// How far a side port's handle reaches across: half the way across, and
/// more when the ports are far apart up or down (see `wire_h`).
pub fn across(from: egui::Pos2, to: egui::Pos2) -> f32 {
    ((to.x - from.x).abs() * 0.5)
        .max(((to.y - from.y).abs() * 0.4).min(120.0))
        .max(25.0)
}

/// A cubic Bézier's `n` + 1 points, onto `out`.
pub fn cubic(out: &mut Vec<egui::Pos2>, [p0, p1, p2, p3]: [egui::Pos2; 4], n: usize) {
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        let (a, b, c, d) = (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
        out.push(egui::pos2(
            a * p0.x + b * p1.x + c * p2.x + d * p3.x,
            a * p0.y + b * p1.y + c * p2.y + d * p3.y,
        ));
    }
}

/// Whether the polyline `pts` passes within `thresh` of `p`.
pub fn near_line(p: egui::Pos2, pts: &[egui::Pos2], thresh: f32) -> bool {
    pts.windows(2).any(|w| {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let t = if ab.length_sq() > 0.0 {
            ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (a + ab * t - p).length() < thresh
    })
}

/// Whether two polylines cross.
pub fn lines_cross(a: &[egui::Pos2], b: &[egui::Pos2]) -> bool {
    fn side(p: egui::Pos2, q: egui::Pos2, r: egui::Pos2) -> f32 {
        (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
    }
    a.windows(2).any(|s| {
        b.windows(2).any(|t| {
            let (d1, d2) = (side(t[0], t[1], s[0]), side(t[0], t[1], s[1]));
            let (d3, d4) = (side(s[0], s[1], t[0]), side(s[0], s[1], t[1]));
            // Touching counts: a line through a point where two of the
            // wire's segments meet crosses it.
            d1 * d2 <= 0.0 && d3 * d4 <= 0.0 && (d1 != 0.0 || d2 != 0.0)
        })
    })
}

/// Cutting wires: hold X (not with Ctrl/Cmd, not while typing) and drag on
/// a graph's canvas; a line follows the pointer. Each frame, `Cut::track`
/// says whether a cut is on (the graph then starts no box selection) and,
/// the button let go of, gives the line, in screen space, to cut every wire
/// it crosses with (`lines_cross`).
pub struct Cut;

impl Cut {
    /// The cut on `canvas` this frame: (whether one is on, the line when it
    /// ends). Draws the line.
    pub fn track(ui: &egui::Ui, canvas: &egui::Response, painter: &egui::Painter) -> (bool, Option<Vec<egui::Pos2>>) {
        let id = canvas.id.with("xms_cut");
        let typing = ui.ctx().egui_wants_keyboard_input();
        let (x, down, ptr) = ui.input(|i| {
            (
                i.key_down(egui::Key::X) && !i.modifiers.command,
                i.pointer.primary_down(),
                i.pointer.hover_pos(),
            )
        });
        let mut line: Vec<egui::Pos2> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let over = ptr.is_some_and(|p| canvas.rect.contains(p));
        if x && !typing && over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if down && (!line.is_empty() || (x && !typing && over)) {
            if let Some(p) = ptr {
                if line.last().is_none_or(|l| (*l - p).length() > 2.0) {
                    line.push(p);
                }
            }
            if line.len() > 1 {
                painter.add(egui::Shape::line(
                    line.clone(),
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(235, 80, 70)),
                ));
            }
            ui.data_mut(|d| d.insert_temp(id, line));
            return (true, None);
        }
        if !line.is_empty() {
            ui.data_mut(|d| d.remove::<Vec<egui::Pos2>>(id));
            return (true, Some(line).filter(|l| l.len() > 1));
        }
        (x && !typing && over, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_port_holds_its_wires() {
        let input: Picked<u32, usize> = Picked::Input(2, 0);
        assert!(input.holds(1, &0, 2, &0));
        assert!(!input.holds(1, &0, 2, &1), "another input of the node");
        let output: Picked<u32, usize> = Picked::Output(1, 0);
        assert!(
            output.holds(1, &0, 2, &0) && output.holds(1, &0, 3, &4),
            "every wire out of it"
        );
        assert!(!output.holds(1, &1, 2, &0));
        assert_eq!(output.node(), 1);
    }

    /// A line across a wire cuts it; one beside it doesn't.
    #[test]
    fn a_line_across_a_wire_crosses_it() {
        let wire = wire_h(egui::pos2(0.0, 0.0), egui::pos2(200.0, 100.0), 1.0);
        let across = [egui::pos2(100.0, -20.0), egui::pos2(100.0, 120.0)];
        let beside = [egui::pos2(-50.0, 50.0), egui::pos2(-10.0, 120.0)];
        assert!(lines_cross(&across, &wire));
        assert!(!lines_cross(&beside, &wire));
    }

    /// A wire going back left starts and ends at its ports, and leaves the
    /// output going right and comes into the input from the left.
    #[test]
    fn a_wire_going_back_loops_round() {
        let (from, to) = (egui::pos2(300.0, 0.0), egui::pos2(0.0, 200.0));
        let w = wire_h(from, to, 1.0);
        assert_eq!((w[0], *w.last().unwrap()), (from, to));
        assert!(w[1].x > from.x, "out to the right");
        assert!(w[w.len() - 2].x < to.x, "in from the left");
        assert!(
            w.iter().all(|p| p.x <= from.x + 101.0 && p.x >= to.x - 101.0),
            "no wide swing"
        );
    }
}
