//! Backdrops: titled, coloured boxes behind operators that group a part of
//! the graph and say what it does, as Gaffer's and Nuke's. Not operators:
//! nothing cooks them, nothing wires to them. Saved with the graph and part
//! of History.
//!
//! Tab > Backdrop draws one around the selected operators (or where the menu
//! was opened). Its title band selects and moves it, with the operators and
//! backdrops on it; its edges and corners resize it, as a window's; the rest
//! of it is the canvas, so a marquee can start on it. Selected, the Parameters pane edits
//! its title, description and colour.

use super::{GraphNode, NodeGraphState};
use crate::types::NodeId;

/// The title band's height, in the graph's units.
const BAND: f32 = 30.0;
/// The room left around the operators a backdrop is drawn around.
const ROOM: f32 = 30.0;
/// The smallest a backdrop is resized to.
const SMALLEST: egui::Vec2 = egui::vec2(140.0, BAND + 40.0);

/// Colours to pick from in its Parameters, besides any: the first the one a
/// new backdrop has.
pub const SWATCHES: [[u8; 3]; 7] = [
    [118, 124, 134],
    [92, 122, 168],
    [84, 140, 108],
    [170, 142, 72],
    [176, 100, 72],
    [150, 84, 110],
    [112, 96, 160],
];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Backdrop {
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Its top left corner, in the graph's units.
    pub min: [f32; 2],
    pub size: [f32; 2],
    /// sRGB.
    pub colour: [u8; 3],
    /// Filled with its colour, not seen through.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solid: bool,
    /// Its title's and description's size, 1 as made.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub text_scale: f32,
}

fn one() -> f32 {
    1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// A channel a shade darker: a solid backdrop's band.
fn shade(c: u8) -> u8 {
    (u16::from(c) * 4 / 5) as u8
}

/// Light text on a dark colour, dark on a light one.
fn ink_on(c: egui::Color32) -> egui::Color32 {
    let dark = u32::from(c.r()) * 299 + u32::from(c.g()) * 587 + u32::from(c.b()) * 114 < 140_000;
    egui::Color32::from_gray(if dark { 245 } else { 20 })
}

impl Backdrop {
    pub fn rect(&self) -> egui::Rect {
        egui::Rect::from_min_size(
            egui::pos2(self.min[0], self.min[1]),
            egui::vec2(self.size[0], self.size[1]),
        )
    }

    /// An operator is on it when its middle is.
    fn holds(&self, n: &GraphNode) -> bool {
        self.rect().contains(node_rect(n).center())
    }
}

fn node_rect(n: &GraphNode) -> egui::Rect {
    egui::Rect::from_min_size(
        n.position,
        egui::vec2(super::ui::node_width(n), super::ui::node_height(n)),
    )
}

impl NodeGraphState {
    /// A backdrop around the selected operators, or of a size of its own
    /// with its middle at `at`; selected, the operators not.
    pub fn add_backdrop(&mut self, at: egui::Pos2) {
        let around = self
            .nodes
            .iter()
            .filter(|n| self.selected_nodes.contains(&n.id))
            .fold(egui::Rect::NOTHING, |r, n| r.union(node_rect(n)));
        let rect = match around.is_positive() {
            true => egui::Rect::from_min_max(
                around.min - egui::vec2(ROOM, ROOM + BAND),
                around.max + egui::vec2(ROOM, ROOM),
            ),
            false => egui::Rect::from_center_size(at, egui::vec2(360.0, 240.0)),
        };
        self.backdrops.push(Backdrop {
            title: "Title".into(),
            description: String::new(),
            min: [rect.min.x, rect.min.y],
            size: [rect.width(), rect.height()],
            colour: SWATCHES[0],
            solid: false,
            text_scale: 1.0,
        });
        self.selected_backdrop = Some(self.backdrops.len() - 1);
        self.selected_nodes.clear();
        self.selected_node = None;
        self.selected_connection = None;
    }
}

/// What a backdrop's band, pressed, carries while it is dragged: the
/// operators and the backdrops on it when the drag began.
#[derive(Clone, Default)]
struct Carried {
    nodes: Vec<NodeId>,
    backdrops: Vec<usize>,
}

/// Draws the graph's backdrops, under its wires and operators, and takes
/// their clicks and drags. Before the operators are drawn, so they are above.
pub fn draw(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    graph: &mut NodeGraphState,
    to_screen: &dyn Fn(egui::Pos2) -> egui::Pos2,
    zoom: f32,
) {
    // An operator selected since: the backdrop is not.
    if graph.selected_node.is_some() || graph.selected_backdrop.is_some_and(|i| i >= graph.backdrops.len()) {
        graph.selected_backdrop = None;
    }
    for i in 0..graph.backdrops.len() {
        let b = &graph.backdrops[i];
        let rect = egui::Rect::from_min_max(to_screen(b.rect().min), to_screen(b.rect().max));
        let [r, g, bl] = b.colour;
        let edge = egui::Color32::from_rgb(r, g, bl);
        let corner = 4.0 * zoom;
        let selected = graph.selected_backdrop == Some(i);
        let scale = b.text_scale.clamp(0.25, 8.0);
        // Solid: its colour, the band a shade darker; else seen through, the
        // band its colour.
        let (body, band_colour) = match b.solid {
            true => (edge, egui::Color32::from_rgb(shade(r), shade(g), shade(bl))),
            false => (egui::Color32::from_rgba_unmultiplied(r, g, bl, 90), edge),
        };
        painter.rect_filled(rect, corner, body);
        let band = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), BAND * scale.max(1.0) * zoom));
        painter.rect_filled(
            band,
            egui::CornerRadius {
                nw: corner as u8,
                ne: corner as u8,
                sw: 0,
                se: 0,
            },
            band_colour,
        );
        let outline = match selected {
            true => egui::Stroke::new(super::ui::ring_width(zoom, true), crate::theme::graph_selection()),
            false => egui::Stroke::new(1.0, band_colour),
        };
        painter.rect_stroke(rect, corner, outline, egui::StrokeKind::Outside);
        let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        clip.text(
            band.center(),
            egui::Align2::CENTER_CENTER,
            &b.title,
            egui::FontId::proportional(16.0 * scale * zoom),
            ink_on(band_colour),
        );
        if !b.description.is_empty() && zoom * scale > 0.3 {
            let pad = 10.0 * zoom;
            let colour = if b.solid {
                ink_on(body)
            } else {
                ui.visuals().text_color()
            };
            let text = clip.layout(
                b.description.clone(),
                egui::FontId::proportional(12.0 * scale * zoom),
                colour,
                (rect.width() - 2.0 * pad).max(1.0),
            );
            clip.galley(band.left_bottom() + egui::vec2(pad, pad), text, colour);
        }
        // The corner it is resized by.
        let grip = egui::Rect::from_min_max(rect.max - egui::vec2(14.0, 14.0), rect.max);
        painter.add(egui::Shape::convex_polygon(
            vec![grip.right_top(), grip.right_bottom(), grip.left_bottom()],
            band_colour,
            egui::Stroke::NONE,
        ));

        let id = ui.id().with(("backdrop", i));
        let held = ui
            .interact(band, id, egui::Sense::click_and_drag())
            .on_hover_text("Drag to move it with what is on it; select it to edit it");
        if held.clicked() || held.drag_started() {
            graph.selected_backdrop = Some(i);
            graph.selected_nodes.clear();
            graph.selected_node = None;
            graph.selected_connection = None;
        }
        if held.drag_started() {
            let b = &graph.backdrops[i];
            let carried = Carried {
                nodes: graph.nodes.iter().filter(|n| b.holds(n)).map(|n| n.id).collect(),
                backdrops: (0..graph.backdrops.len())
                    .filter(|&k| k != i && b.rect().contains_rect(graph.backdrops[k].rect()))
                    .collect(),
            };
            ui.data_mut(|d| d.insert_temp(id, carried));
        }
        if held.dragged() {
            let delta = held.drag_delta() / zoom;
            let carried: Carried = ui.data(|d| d.get_temp(id)).unwrap_or_default();
            for k in carried.backdrops.into_iter().chain([i]) {
                if let Some(b) = graph.backdrops.get_mut(k) {
                    b.min = [b.min[0] + delta.x, b.min[1] + delta.y];
                }
            }
            for n in graph.nodes.iter_mut().filter(|n| carried.nodes.contains(&n.id)) {
                n.position += delta;
            }
        }
        // Its edges and corners resize it, as a window's: after the band, so
        // the top edge is taken over it; the corners last, over the edges.
        for (k, (grip, sides, cursor)) in grips(rect).into_iter().enumerate() {
            let r = ui
                .interact(grip, id.with(("resize", k)), egui::Sense::drag())
                .on_hover_cursor(cursor);
            if r.dragged() {
                let b = &mut graph.backdrops[i];
                let to = resized(b.rect(), sides, r.drag_delta() / zoom);
                b.min = [to.min.x, to.min.y];
                b.size = [to.width(), to.height()];
            }
        }
    }
}

/// Which sides a grip moves: left, top, right, bottom.
type Sides = [bool; 4];

/// How far a grip reaches either side of an edge, and a corner's size, in
/// points.
const EDGE: f32 = 4.0;
const CORNER: f32 = 14.0;

/// The grips of a backdrop at `rect` (on the screen): its four edges, then
/// its four corners, each with the sides it moves and its cursor.
fn grips(rect: egui::Rect) -> [(egui::Rect, Sides, egui::CursorIcon); 8] {
    use egui::CursorIcon as C;
    let (l, t, r, b) = (rect.min.x, rect.min.y, rect.max.x, rect.max.y);
    let span = |a: f32, z: f32| (a + CORNER, z - CORNER);
    let (x0, x1) = span(l, r);
    let (y0, y1) = span(t, b);
    let at = |x: (f32, f32), y: (f32, f32)| egui::Rect::from_x_y_ranges(x.0..=x.1, y.0..=y.1);
    let corner = |x: f32, y: f32, dx: f32, dy: f32| {
        egui::Rect::from_two_pos(
            egui::pos2(x - EDGE * dx, y - EDGE * dy),
            egui::pos2(x + CORNER * dx, y + CORNER * dy),
        )
    };
    [
        (
            at((l - EDGE, l + EDGE), (y0, y1)),
            [true, false, false, false],
            C::ResizeWest,
        ),
        (
            at((x0, x1), (t - EDGE, t + EDGE)),
            [false, true, false, false],
            C::ResizeNorth,
        ),
        (
            at((r - EDGE, r + EDGE), (y0, y1)),
            [false, false, true, false],
            C::ResizeEast,
        ),
        (
            at((x0, x1), (b - EDGE, b + EDGE)),
            [false, false, false, true],
            C::ResizeSouth,
        ),
        (corner(l, t, 1.0, 1.0), [true, true, false, false], C::ResizeNorthWest),
        (corner(r, t, -1.0, 1.0), [false, true, true, false], C::ResizeNorthEast),
        (corner(l, b, 1.0, -1.0), [true, false, false, true], C::ResizeSouthWest),
        (corner(r, b, -1.0, -1.0), [false, false, true, true], C::ResizeSouthEast),
    ]
}

/// `rect` with the `sides` given moved by `by`, never smaller than
/// `SMALLEST`: a side stops where it would be, the other stays.
fn resized(mut rect: egui::Rect, [left, top, right, bottom]: Sides, by: egui::Vec2) -> egui::Rect {
    if left {
        rect.min.x = (rect.min.x + by.x).min(rect.max.x - SMALLEST.x);
    }
    if right {
        rect.max.x = (rect.max.x + by.x).max(rect.min.x + SMALLEST.x);
    }
    if top {
        rect.min.y = (rect.min.y + by.y).min(rect.max.y - SMALLEST.y);
    }
    if bottom {
        rect.max.y = (rect.max.y + by.y).max(rect.min.y + SMALLEST.y);
    }
    rect
}

/// A selected backdrop's Parameters: its title, description and colour.
pub fn parameters(ui: &mut egui::Ui, b: &mut Backdrop) {
    ui.strong("Backdrop");
    ui.add_space(6.0);
    egui::Grid::new("backdrop_parameters")
        .num_columns(2)
        .spacing([10.0, 8.0])
        .show(ui, |ui| {
            ui.label("Title");
            ui.add(egui::TextEdit::singleline(&mut b.title).desired_width(f32::INFINITY));
            ui.end_row();
            ui.label("Description");
            ui.add(
                egui::TextEdit::multiline(&mut b.description)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text("What this part of the graph does"),
            );
            ui.end_row();
            ui.label("Colour");
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut b.colour);
                for c in SWATCHES {
                    let [r, g, bl] = c;
                    let (rect, r_) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                    ui.painter().rect_filled(rect, 3.0, egui::Color32::from_rgb(r, g, bl));
                    if b.colour == c {
                        ui.painter().rect_stroke(
                            rect.expand(1.0),
                            3.0,
                            egui::Stroke::new(2.0, crate::theme::graph_selection()),
                            egui::StrokeKind::Outside,
                        );
                    }
                    if r_.clicked() {
                        b.colour = c;
                    }
                }
            });
            ui.end_row();
            ui.label("Solid");
            ui.checkbox(&mut b.solid, "")
                .on_hover_text("Filled with its colour, as a card, not seen through");
            ui.end_row();
            ui.label("Text Size");
            ui.add(
                egui::Slider::new(&mut b.text_scale, 0.5..=4.0)
                    .suffix("×")
                    .fixed_decimals(2),
            )
            .on_hover_text("Its title's and description's size: 1 as made");
            ui.end_row();
        });
    ui.add_space(8.0);
    ui.weak("Drag its title to move it with what is on it, its edges and corners to resize it. Delete removes it, not what is on it.");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::NodeType;

    #[test]
    fn a_backdrop_goes_around_the_selected_operators_and_is_selected() {
        let mut g = NodeGraphState::default();
        let a = g.add_node("A".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        let b = g.add_node("B".into(), NodeType::cube(1.0), egui::pos2(0.0, 200.0));
        g.selected_nodes = vec![a, b];
        g.selected_node = Some(a);
        g.add_backdrop(egui::pos2(500.0, 500.0));
        let d = &g.backdrops[0];
        assert!(g.nodes.iter().all(|n| d.holds(n)));
        assert_eq!(d.min, [-ROOM, -ROOM - BAND]);
        assert_eq!((g.selected_backdrop, g.selected_node), (Some(0), None));
        assert!(g.selected_nodes.is_empty());
    }

    #[test]
    fn with_nothing_selected_it_is_where_the_menu_was() {
        let mut g = NodeGraphState::default();
        g.add_backdrop(egui::pos2(100.0, 100.0));
        assert_eq!(g.backdrops[0].rect().center(), egui::pos2(100.0, 100.0));
    }

    #[test]
    fn an_edge_moves_one_side_a_corner_two_never_below_the_smallest() {
        let r = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(400.0, 300.0));
        let left = resized(r, [true, false, false, false], egui::vec2(-50.0, 20.0));
        assert_eq!((left.min, left.max), (egui::pos2(-50.0, 0.0), r.max));
        let top_right = resized(r, [false, true, true, false], egui::vec2(25.0, -10.0));
        assert_eq!(
            (top_right.min, top_right.max),
            (egui::pos2(0.0, -10.0), egui::pos2(425.0, 300.0))
        );
        let squashed = resized(r, [false, false, true, true], egui::vec2(-1000.0, -1000.0));
        assert_eq!(squashed.size(), SMALLEST);
        let from_left = resized(r, [true, false, false, false], egui::vec2(1000.0, 0.0));
        assert_eq!((from_left.min.x, from_left.max.x), (400.0 - SMALLEST.x, 400.0));
    }

    #[test]
    fn the_grips_are_the_edges_then_the_corners_on_the_border() {
        let r = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(400.0, 300.0));
        let g = grips(r);
        assert!(g[0].0.contains(egui::pos2(0.0, 150.0)) && g[3].0.contains(egui::pos2(200.0, 300.0)));
        assert!(g[7].0.contains(r.max) && g[4].0.contains(r.min));
        // Edges stop short of the corners.
        assert!(!g[0].0.contains(egui::pos2(0.0, 5.0)));
    }

    #[test]
    fn a_saved_backdrop_reads_see_through_at_its_size_when_it_says_nothing() {
        let old = r#"{"title":"T","min":[0,0],"size":[200,100],"colour":[1,2,3]}"#;
        let b: Backdrop = serde_json::from_str(old).unwrap();
        assert!(!b.solid && b.text_scale == 1.0);
        // Written back as it was: neither is written at its default.
        let again = serde_json::to_string(&b).unwrap();
        assert!(!again.contains("solid") && !again.contains("text_scale"));
        let b = Backdrop {
            solid: true,
            text_scale: 2.0,
            ..b
        };
        let back: Backdrop = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(back, b);
    }

    #[test]
    fn delete_takes_the_backdrop_and_leaves_what_is_on_it() {
        let mut g = NodeGraphState::default();
        let a = g.add_node("A".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        g.selected_nodes = vec![a];
        g.add_backdrop(egui::Pos2::ZERO);
        g.delete_selected();
        assert!(g.backdrops.is_empty());
        assert_eq!(g.nodes.len(), 1);
        assert_eq!(g.selected_backdrop, None);
    }
}
