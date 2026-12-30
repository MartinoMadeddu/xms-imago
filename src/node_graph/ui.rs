use super::{GraphNode, NodeGraphState};
use crate::types::{node_type_icon, ConnectionId, IceGraphId, NodeId, NodeType, RetimeMode};
use glam::Vec3;

pub const NODE_WIDTH: f32 = 180.0;
pub const NODE_HEIGHT: f32 = 50.0;
/// How far a node is dragged with Shift held before it comes out of its
/// wires, in pixels.
const PULL_OUT: f32 = 24.0;
const SOCKET_RADIUS: f32 = 4.5;
const SOCKET_HIT: f32 = 22.0;
const NODE_ROUNDING: f32 = 5.0;
/// A Load Image's size: room for its preview (`thumbs`) under its name, and
/// the file under it.
pub const LOADER: (f32, f32) = (210.0, 174.0);

/// A Load Image: drawn larger, its frame shown.
pub fn loader(node: &GraphNode) -> bool {
    matches!(node.node_type, NodeType::LoadImage { .. })
}

/// A Pass Through's width: narrow, so it reads as a point in the layout, not an
/// operator.
pub const PASS_WIDTH: f32 = 120.0;

/// How wide a node is drawn: a Pass Through narrower than the rest.
pub fn node_width(node: &GraphNode) -> f32 {
    if matches!(node.node_type, NodeType::PassThrough) {
        PASS_WIDTH
    } else if loader(node) {
        LOADER.0
    } else {
        NODE_WIDTH
    }
}

/// How round a node's corners are: a Pass Through square-cornered.
fn node_rounding(node: &GraphNode) -> f32 {
    if matches!(node.node_type, NodeType::PassThrough) {
        0.0
    } else if image_node(node) {
        (node_height(node) * 0.5).min(25.0)
    } else {
        NODE_ROUNDING
    }
}
/// The band around a node with a graph inside: a light grey, the same in every
/// theme.
fn dive_band() -> egui::Color32 {
    egui::Color32::from_rgb(200, 200, 200)
}

#[allow(dead_code)]
pub(crate) mod xsi {
    // Light-theme colours. `theme::c` returns the dark counterpart in dark mode.
    #![allow(non_snake_case)]
    use egui::Color32;
    pub fn BG() -> Color32 {
        crate::theme::c(100, 100, 100)
    }
    pub fn GRID() -> Color32 {
        crate::theme::c(90, 90, 90)
    }
    pub fn NODE_BODY() -> Color32 {
        crate::theme::raised(130, 130, 130)
    }
    pub fn NODE_BODY_SEL() -> Color32 {
        crate::theme::c(110, 120, 135)
    }
    pub fn NODE_TITLE() -> Color32 {
        crate::theme::raised(105, 105, 105)
    }
    pub fn NODE_TITLE_SUB() -> Color32 {
        crate::theme::c(80, 90, 100)
    }
    pub fn BORDER() -> Color32 {
        crate::theme::outline(70, 70, 70)
    }
    pub fn BORDER_SEL() -> Color32 {
        crate::theme::c(180, 200, 220)
    }
    pub fn TEXT() -> Color32 {
        crate::theme::c(248, 248, 248)
    }
    pub fn TEXT_DIM() -> Color32 {
        crate::theme::c(210, 210, 210)
    }
    pub fn WIRE() -> Color32 {
        crate::theme::c(160, 160, 155)
    }
    pub fn WIRE_HOV() -> Color32 {
        crate::theme::c(220, 185, 90)
    }
    pub fn SOCK_IN() -> Color32 {
        crate::theme::c(100, 140, 100)
    }
    pub fn SOCK_IN_CONN() -> Color32 {
        crate::theme::c(130, 175, 130)
    }
    pub fn SOCK_IN_HOV() -> Color32 {
        crate::theme::c(170, 215, 170)
    }
    pub fn SOCK_OUT() -> Color32 {
        crate::theme::c(150, 120, 85)
    }
    pub fn SOCK_OUT_HOV() -> Color32 {
        crate::theme::c(200, 165, 120)
    }
    pub fn SOCK_OUT_DRAG() -> Color32 {
        crate::theme::c(230, 195, 100)
    }
    /// The view flag's eye: one saturated blue in every theme, dark enough for
    /// Light's titles and bright enough for Dark's.
    pub fn VIEW_FLAG() -> Color32 {
        Color32::from_rgb(0, 100, 255)
    }
    pub fn BYPASS() -> Color32 {
        crate::theme::c(235, 170, 60)
    }
    pub fn FROZEN() -> Color32 {
        crate::theme::c(110, 200, 235)
    }
    pub fn GHOST() -> Color32 {
        crate::theme::c(230, 120, 190)
    }
    pub fn BYPASS_VEIL() -> Color32 {
        Color32::from_rgba_unmultiplied(128, 128, 128, 120)
    }
    /// The view flag's eye under the mouse: the same blue, lighter.
    pub fn VIEW_FLAG_HOV() -> Color32 {
        Color32::from_rgb(70, 150, 255)
    }
    // Sockets carrying a material: the materials' purple (`type_colours`).
    pub fn SOCK_MAT() -> Color32 {
        crate::type_colours::DataType::Material.colour()
    }
    pub fn SOCK_MAT_CONN() -> Color32 {
        crate::type_colours::connected(SOCK_MAT())
    }
    pub fn SOCK_MAT_HOV() -> Color32 {
        crate::type_colours::hovered(SOCK_MAT())
    }
}

// SOCKET POSITION HELPERS

pub fn output_socket_pos(node: &GraphNode, out_idx: usize) -> egui::Pos2 {
    // A material comes out on the right, to go into a Material Binding's side.
    if side_output(node) {
        let t = (out_idx + 1) as f32 / (node.outputs.len() + 1) as f32;
        return egui::pos2(
            node.position.x + node_width(node),
            node.position.y + node_height(node) * t,
        );
    }
    let t = (out_idx + 1) as f32 / (node.outputs.len() + 1) as f32;
    egui::pos2(
        node.position.x + node_width(node) * t,
        node.position.y + node_height(node),
    )
}

/// Where the first input on a node's side is, from its top, and the step to the
/// next.
const SIDE_TOP: f32 = 36.0;
const SIDE_STEP: f32 = 16.0;

/// Inputs on the node's left side rather than on top: Material Binding's
/// material inputs, the scene coming in on top.
pub fn side_input(node: &GraphNode, in_idx: usize) -> bool {
    in_idx > 0 && matches!(node.node_type, NodeType::MaterialBinding { .. })
}

/// An image operator's Mask: on the node's right side, half way down.
pub fn mask_input(node: &GraphNode, in_idx: usize) -> bool {
    node.node_type.takes_mask() && node.inputs.get(in_idx).is_some_and(|s| s.name == "Mask")
}

/// Which way a wire comes into input `in_idx`: 0 from above, -1 from the
/// left, 1 from the right.
pub fn input_dir(node: &GraphNode, in_idx: usize) -> f32 {
    if mask_input(node, in_idx) {
        1.0
    } else if side_input(node, in_idx) {
        -1.0
    } else {
        0.0
    }
}

/// Image operators are drawn with round ends (as Illusion's and Shake's), so
/// they read apart from the scene's.
pub fn image_node(node: &GraphNode) -> bool {
    node.node_type.gives_image()
}

/// Outputs on the node's right side rather than below it: a material's.
pub fn side_output(node: &GraphNode) -> bool {
    matches!(node.node_type, NodeType::Material { .. } | NodeType::MaterialX { .. })
}

/// A graph inside an operator, to open in the pane: an ICE node's ICE graph, a
/// MaterialX operator's graph, or a compound instance's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dive {
    Ice(IceGraphId),
    MaterialX(NodeId),
    Compound(NodeId),
}

/// The graph an operator holds, if it holds one.
pub fn dive_of(node: &GraphNode) -> Option<Dive> {
    match &node.node_type {
        // An ISnippet is locked: its code is in its parameters.
        NodeType::Ice { snippet: true, .. } => None,
        // An Interactive Groom too: its graph in the Interactive Session pane.
        NodeType::Ice { groom: true, .. } => None,
        NodeType::Ice { id, .. } => Some(Dive::Ice(*id)),
        NodeType::MaterialX { .. } => Some(Dive::MaterialX(node.id)),
        NodeType::Compound { .. } => Some(Dive::Compound(node.id)),
        _ => None,
    }
}

/// Sockets that carry a material, drawn purple: a Material's output and a
/// Material Binding's material inputs.
fn material_socket(node: &GraphNode, input: Option<usize>) -> bool {
    match input {
        Some(k) => side_input(node, k),
        None => side_output(node),
    }
}

/// A node's height: taller when its side inputs need the room.
pub fn node_height(node: &GraphNode) -> f32 {
    if loader(node) {
        return LOADER.1;
    }
    let side = (0..node.inputs.len()).filter(|&k| side_input(node, k)).count();
    if side == 0 {
        return NODE_HEIGHT;
    }
    (SIDE_TOP + SIDE_STEP * (side - 1) as f32 + 14.0).max(NODE_HEIGHT)
}

pub fn input_socket_pos(node: &GraphNode, in_idx: usize) -> egui::Pos2 {
    if mask_input(node, in_idx) {
        return egui::pos2(
            node.position.x + node_width(node),
            node.position.y + node_height(node) * 0.5,
        );
    }
    if side_input(node, in_idx) {
        let k = (0..in_idx).filter(|&k| side_input(node, k)).count();
        return egui::pos2(node.position.x, node.position.y + SIDE_TOP + SIDE_STEP * k as f32);
    }
    let on_top = |k: usize| !side_input(node, k) && !mask_input(node, k);
    let top = (0..node.inputs.len()).filter(|&k| on_top(k)).count();
    let at = (0..in_idx).filter(|&k| on_top(k)).count();
    let t = (at + 1) as f32 / (top + 1) as f32;
    egui::pos2(node.position.x + node_width(node) * t, node.position.y)
}

// GRAPH CANVAS

pub fn draw_node_graph(ui: &mut egui::Ui, graph: &mut NodeGraphState) -> Option<Dive> {
    let mut dive_into: Option<Dive> = None;

    let (response, painter) = ui.allocate_painter(
        egui::Vec2::new(ui.available_width(), ui.available_height()),
        egui::Sense::click_and_drag(),
    );
    let canvas_rect = response.rect;
    graph.canvas_size = canvas_rect.size();
    let pan = graph.pan_offset;
    let zoom = graph.zoom;

    // to_screen: canvas-space → screen-space, applying zoom around canvas origin
    let to_screen = |p: egui::Pos2| canvas_rect.min + egui::vec2(p.x * zoom + pan.x, p.y * zoom + pan.y);
    // to_canvas: screen-space → canvas-space
    let to_canvas = |p: egui::Pos2| {
        egui::pos2(
            (p.x - canvas_rect.min.x - pan.x) / zoom,
            (p.y - canvas_rect.min.y - pan.y) / zoom,
        )
    };

    // Frame every node
    let frame_key = response.hovered()
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::A));
    // Asked of an empty graph (a new file): nothing to frame, so the first
    // node put down is not moved to the middle once it is there.
    if graph.frame_request && graph.nodes.is_empty() && canvas_rect.width() > 40.0 {
        graph.frame_request = false;
    }
    if (graph.frame_request || frame_key) && canvas_rect.width() > 40.0 && !graph.nodes.is_empty() {
        graph.frame_request = false;
        let mut bounds = egui::Rect::NOTHING;
        for node in &graph.nodes {
            bounds = bounds.union(egui::Rect::from_min_size(
                node.position,
                egui::vec2(node_width(node), node_height(node)),
            ));
        }
        for b in &graph.backdrops {
            bounds = bounds.union(b.rect());
        }
        let room = canvas_rect.size() - egui::vec2(60.0, 70.0);
        // Not so small that the names cannot be read: a graph too large
        // for that is shown from its middle.
        graph.zoom = (room.x / bounds.width()).min(room.y / bounds.height()).clamp(0.45, 1.0);
        let middle = bounds.center().to_vec2() * graph.zoom;
        graph.pan_offset = canvas_rect.size() * 0.5 - middle;
        ui.ctx().request_repaint();
    }

    // Add-node menu: Tab, right-click, or right-click on an output, anywhere
    // over the canvas, nodes included.
    let mut opened_now = false;
    let over_canvas = ui.rect_contains_pointer(canvas_rect);
    // Not while typing. Tab also moves egui's focus to the next widget (the
    // menu bar's first): that focus is let go, the menu takes it.
    if over_canvas && !ui.ctx().text_edit_focused() && ui.input(|i| i.key_pressed(egui::Key::Tab)) {
        ui.ctx().memory_mut(|m| {
            if let Some(f) = m.focused() {
                m.surrender_focus(f);
            }
        });
        let cursor = ui.input(|i| i.pointer.hover_pos()).unwrap_or(canvas_rect.center());
        graph.tab_menu_screen_pos = Some(cursor);
        graph.tab_menu_canvas_pos = Some(to_canvas(cursor));
        graph.menu_from = None;
        opened_now = true;
    }
    // A right-click anywhere on the canvas. Over an output socket the menu
    // belongs to that socket; over a wire it is left to the wire.
    let right_click = ui
        .input(|i| {
            if i.pointer.secondary_clicked() {
                i.pointer.interact_pos()
            } else {
                None
            }
        })
        .filter(|p| canvas_rect.contains(*p) && ui.rect_contains_pointer(canvas_rect));
    if let Some(cursor) = right_click {
        let socket = graph.nodes.iter().find_map(|node| {
            (0..node.outputs.len())
                .find(|o| to_screen(output_socket_pos(node, *o)).distance(cursor) <= SOCKET_HIT * 0.5 + 2.0)
                .map(|o| (node.id, o))
        });
        // Over a node: the menu is for it too (Make Compound takes the
        // selection), so it is selected if it was not.
        let on_node = graph
            .nodes
            .iter()
            .rev()
            .find(|n| {
                egui::Rect::from_min_size(to_screen(n.position), egui::vec2(node_width(n), node_height(n)) * zoom)
                    .contains(cursor)
            })
            .map(|n| n.id);
        if let Some(id) = on_node.filter(|id| !graph.selected_nodes.contains(id)) {
            graph.selected_nodes = vec![id];
            graph.selected_node = Some(id);
        }
        if socket.is_some() || on_node.is_some() || response.secondary_clicked() {
            graph.tab_menu_screen_pos = Some(cursor);
            graph.tab_menu_canvas_pos = Some(to_canvas(cursor));
            graph.menu_from = socket;
            graph.connecting_from = None;
            opened_now = true;
        }
    }
    if let Some(screen_pos) = graph.tab_menu_screen_pos {
        let canvas_pos = graph.tab_menu_canvas_pos.unwrap_or_default();
        let before: Vec<NodeId> = graph.nodes.iter().map(|n| n.id).collect();
        let mut close = false;
        let area_resp = egui::Area::new(egui::Id::new("tab_add_node"))
            .fixed_pos(screen_pos)
            .order(egui::Order::Foreground)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(180.0);
                    if let Some((from, _)) = graph.menu_from {
                        if let Some(node) = graph.nodes.iter().find(|n| n.id == from) {
                            ui.label(egui::RichText::new(format!("After {}", node.name)).small());
                            ui.separator();
                        }
                    }
                    if add_node_menu(ui, graph, canvas_pos, opened_now) {
                        close = true;
                    }
                });
            });
        // Where the new node goes: under the socket it was asked from and
        // wired to it, or centred on the place that was clicked.
        let fresh: Vec<NodeId> = graph
            .nodes
            .iter()
            .map(|n| n.id)
            .filter(|id| !before.contains(id))
            .collect();
        if let Some(new_id) = fresh.first().copied() {
            let from = graph
                .menu_from
                .and_then(|(id, out)| graph.nodes.iter().find(|n| n.id == id).map(|n| (id, out, n.position)));
            let mut at = match from {
                Some((_, _, pos)) => pos + egui::vec2(0.0, NODE_HEIGHT + 50.0),
                None => canvas_pos - egui::vec2(NODE_WIDTH * 0.5, NODE_HEIGHT * 0.5),
            };
            // Step sideways until the place is free.
            let taken = |p: egui::Pos2, graph: &NodeGraphState| {
                graph.nodes.iter().any(|n| {
                    n.id != new_id
                        && (n.position.x - p.x).abs() < NODE_WIDTH + 10.0
                        && (n.position.y - p.y).abs() < NODE_HEIGHT + 10.0
                })
            };
            for _ in 0..40 {
                if !taken(at, graph) {
                    break;
                }
                at.x += NODE_WIDTH + 30.0;
            }
            if let Some(node) = graph.nodes.iter_mut().find(|n| n.id == new_id) {
                node.position = at;
            }
            if let Some((src, out, _)) = from {
                let has_input = graph
                    .nodes
                    .iter()
                    .find(|n| n.id == new_id)
                    .map(|n| !n.inputs.is_empty())
                    .unwrap_or(false);
                if has_input {
                    graph.add_connection(src, out, new_id, 0);
                    // Added under the viewed operator, from its viewed
                    // output: the view moves down to it, as in Houdini.
                    if graph.view_flag == Some(src) && graph.viewed_output() == out {
                        graph.set_view_flag(new_id);
                    }
                }
            }
            graph.selected_node = Some(new_id);
            graph.selected_nodes = vec![new_id];
            // Never leave a new node out of sight: move the view just enough.
            let rect = egui::Rect::from_min_size(to_screen(at), egui::vec2(NODE_WIDTH, NODE_HEIGHT) * zoom);
            let view = canvas_rect.shrink(12.0);
            let mut shift = egui::Vec2::ZERO;
            if rect.max.x > view.max.x {
                shift.x = view.max.x - rect.max.x;
            }
            if rect.min.x + shift.x < view.min.x {
                shift.x = view.min.x - rect.min.x;
            }
            if rect.max.y > view.max.y {
                shift.y = view.max.y - rect.max.y;
            }
            if rect.min.y + shift.y < view.min.y {
                shift.y = view.min.y - rect.min.y;
            }
            graph.pan_offset += shift;
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if !opened_now
            && ui.input(|i| i.pointer.any_click())
            && !area_resp.response.contains_pointer()
            && !ui.ctx().any_popup_open()
        {
            close = true;
        }
        if close {
            graph.tab_menu_screen_pos = None;
            graph.tab_menu_canvas_pos = None;
            graph.menu_from = None;
        }
    }

    // The grid, twice as dense as the ICE and MaterialX graphs'; zoomed far
    // out, every other line, so it never gets closer than 8 pixels.
    let mut grid_spacing = 25.0 * zoom.max(0.01);
    while grid_spacing < 8.0 {
        grid_spacing *= 2.0;
    }
    let offset_x = pan.x % grid_spacing;
    let offset_y = pan.y % grid_spacing;
    let mut x = canvas_rect.min.x + offset_x;
    while x < canvas_rect.max.x {
        painter.line_segment(
            [egui::pos2(x, canvas_rect.min.y), egui::pos2(x, canvas_rect.max.y)],
            egui::Stroke::new(1.0, xsi::GRID()),
        );
        x += grid_spacing;
    }
    let mut y = canvas_rect.min.y + offset_y;
    while y < canvas_rect.max.y {
        painter.line_segment(
            [egui::pos2(canvas_rect.min.x, y), egui::pos2(canvas_rect.max.x, y)],
            egui::Stroke::new(1.0, xsi::GRID()),
        );
        y += grid_spacing;
    }

    // Backdrops, under the wires and operators.
    super::backdrop::draw(ui, &painter, graph, &to_screen, zoom);

    // Connections. A node dragged with Shift held over a wire it can go
    // into lights the wire; let go of, it goes in.
    let mut hovered_conn: Option<ConnectionId> = None;
    let dropping = graph
        .dragging_node
        .filter(|_| ui.input(|i| i.modifiers.shift) && graph.selected_nodes.len() <= 1)
        .and_then(|d| graph.nodes.iter().find(|n| n.id == d))
        .map(|n| {
            let at = to_screen(n.position);
            (
                n.id,
                egui::Rect::from_min_size(at, egui::vec2(node_width(n), node_height(n)) * zoom),
            )
        });
    graph.drop_on_wire = None;
    // An operator dragged from the Tools pane: the wire under the pointer
    // lights, and takes it when it is let go.
    let tool = egui::DragAndDrop::has_payload_of_type::<crate::tools::DraggedOperator>(ui.ctx());
    // Where it is, over the canvas: something else being dragged, the
    // canvas is not "hovered".
    let tool_at = tool
        .then(|| ui.ctx().pointer_latest_pos())
        .flatten()
        .filter(|p| canvas_rect.contains(*p));
    let mut tool_wire: Option<ConnectionId> = None;
    for conn in &graph.connections.clone() {
        if let (Some(fn_), Some(tn)) = (
            graph.nodes.iter().find(|n| n.id == conn.from_node),
            graph.nodes.iter().find(|n| n.id == conn.to_node),
        ) {
            let fp = to_screen(output_socket_pos(fn_, conn.from_output));
            let tp = to_screen(input_socket_pos(tn, conn.to_input));
            let side = (side_output(fn_), input_dir(tn, conn.to_input));
            let is_sel = graph.selected_connection == Some(conn.id)
                || graph
                    .unplug
                    .as_ref()
                    .is_some_and(|p| p.holds(conn.from_node, &conn.from_output, conn.to_node, &conn.to_input));
            if let Some(ptr) = response.hover_pos() {
                if is_near_bezier(ptr, fp, tp, side, 10.0) {
                    hovered_conn = Some(conn.id);
                }
            }
            if let Some(ptr) = tool_at {
                if tool_wire.is_none() && is_near_bezier(ptr, fp, tp, side, 10.0) {
                    tool_wire = Some(conn.id);
                }
            }
            if let Some((d, r)) = dropping {
                if graph.drop_on_wire.is_none() && graph.can_insert_on_wire(d, conn.id) && crosses_rect(r, fp, tp, side)
                {
                    graph.drop_on_wire = Some(conn.id);
                }
            }
            let lit =
                hovered_conn == Some(conn.id) || graph.drop_on_wire == Some(conn.id) || tool_wire == Some(conn.id);
            draw_wire_to(&painter, fp, tp, side, lit, is_sel);
        }
    }
    // X held, a line dragged across wires: they come off when it ends.
    let (cutting, cut) = crate::graph_ports::Cut::track(ui, &response, &painter);
    if let Some(line) = cut {
        let off: Vec<ConnectionId> = graph
            .connections
            .iter()
            .filter(|conn| {
                let (Some(fn_), Some(tn)) = (
                    graph.nodes.iter().find(|n| n.id == conn.from_node),
                    graph.nodes.iter().find(|n| n.id == conn.to_node),
                ) else {
                    return false;
                };
                let fp = to_screen(output_socket_pos(fn_, conn.from_output));
                let tp = to_screen(input_socket_pos(tn, conn.to_input));
                let side = (side_output(fn_), input_dir(tn, conn.to_input));
                crate::graph_ports::lines_cross(&line, &wire_points(fp, tp, side))
            })
            .map(|c| c.id)
            .collect();
        for cid in off {
            graph.remove_connection(cid);
        }
    }
    // Let go of: added where the pointer is, into the wire under it if it
    // can go there, and selected.
    if let Some(dropped) = response.dnd_release_payload::<crate::tools::DraggedOperator>() {
        if let Some(ptr) = tool_at {
            let t = dropped.0.clone();
            let at = to_canvas(ptr) - egui::vec2(80.0, 22.0);
            let id = graph.add_node(default_name(&t), t, at);
            if let Some(cid) = tool_wire {
                graph.insert_on_wire(id, cid);
            }
            graph.selected_node = Some(id);
            graph.selected_nodes = vec![id];
            graph.selected_connection = None;
        }
    }
    if let Some(cid) = hovered_conn {
        // LMB click → select wire, clear node selection
        if response.clicked() {
            graph.selected_connection = Some(cid);
            graph.selected_nodes.clear();
            graph.selected_node = None;
        }
        // RMB → delete immediately (existing behaviour)
        if response.secondary_clicked() {
            graph.remove_connection(cid);
        }
    }

    // In-progress wire
    if let Some((fid, fo)) = graph.connecting_from {
        if let Some(fn_) = graph.nodes.iter().find(|n| n.id == fid) {
            let fp = to_screen(output_socket_pos(fn_, fo));
            let ptr = ui.input(|i| i.pointer.hover_pos());
            if let Some(ptr) = ptr {
                // From a side output the free end comes in from the left, as
                // it will into a side input: not down into the pointer as a
                // wire into the top of an operator does.
                // Over an input, the end goes in as that input takes it.
                let side = side_output(fn_);
                let over = graph.nodes.iter().find_map(|n| {
                    (0..n.inputs.len()).find_map(|k| {
                        let at = to_screen(input_socket_pos(n, k));
                        ((at - ptr).length() < SOCKET_HIT * 0.5 && n.id != fid).then(|| input_dir(n, k))
                    })
                });
                let end = over.unwrap_or(if side { -1.0 } else { 0.0 });
                draw_wire_to(&painter, fp, ptr, (side, end), false, false);
            }
        }
    }
    // Wires picked up off an output: from the pointer to their inputs.
    if let Some(ptr) = ui.input(|i| i.pointer.hover_pos()) {
        for (to, input) in &graph.carrying {
            if let Some(tn) = graph.nodes.iter().find(|n| n.id == *to) {
                // Into a side input, the free end leaves the pointer going
                // across, as from a side output.
                let dir = input_dir(tn, *input);
                draw_wire_to(
                    &painter,
                    ptr,
                    to_screen(input_socket_pos(tn, *input)),
                    (dir != 0.0, dir),
                    false,
                    true,
                );
            }
        }
    }

    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        graph.connecting_from = None;
        graph.unplug = None;
        graph.carrying.clear();
    }

    // Delete selected nodes or wire
    // Use canvas_rect.contains(pointer) instead of response.hovered() so that
    // the delete key fires even when the pointer is over a node widget. Not
    // while text is typed (a file name in the file browser, a parameter), and
    // not with the pointer over a window above the graph: Backspace there is
    // the text's.
    let ptr_in_canvas = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| canvas_rect.contains(p) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
    if ptr_in_canvas
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
    {
        graph.delete_selected();
    }

    // Ctrl+L (Cmd on macOS): the nodes laid out, as ICE's Ctrl+L does.
    if ptr_in_canvas
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::L))
    {
        graph.auto_layout();
    }

    // D: the selected nodes bypassed, as their bypass flags do: all of them
    // bypassed, or all back on when every one already is. Not Ctrl+D
    // (duplicate).
    if ptr_in_canvas
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.key_pressed(egui::Key::D) && !i.modifiers.command && !i.modifiers.ctrl)
    {
        let mut ids = graph.selected_nodes.clone();
        if ids.is_empty() {
            ids.extend(graph.selected_node);
        }
        let all_off = ids
            .iter()
            .all(|id| graph.nodes.iter().any(|n| n.id == *id && n.bypassed));
        for id in ids {
            if graph.nodes.iter().any(|n| n.id == id && n.bypassed == all_off) {
                graph.toggle_bypass(id);
            }
        }
    }

    // Up arrow, inside a compound: back out to the graph it is in.
    if ptr_in_canvas
        && !graph.inside.path.is_empty()
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.key_pressed(egui::Key::ArrowUp))
    {
        graph.inside.request = Some(super::compound::Request::Leave);
    }

    // Down arrow or Enter: into the selected ICE, MaterialX or compound node,
    // as a double-click does. Not while the add menu is open (Enter picks
    // there).
    if ptr_in_canvas
        && !ui.ctx().egui_wants_keyboard_input()
        && graph.tab_menu_screen_pos.is_none()
        && ui.input(|i| i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::Enter))
    {
        let selected = graph
            .selected_node
            .and_then(|id| graph.nodes.iter().find(|n| n.id == id));
        if let Some(d) = selected.and_then(dive_of) {
            dive_into = Some(d);
        }
    }

    // Nodes
    let nodes_clone = graph.nodes.clone();
    for node in &nodes_clone {
        if let Some(id) = draw_node(ui, &painter, graph, node, &to_screen, &to_canvas, canvas_rect) {
            dive_into = Some(id);
        }
    }

    // Marquee select
    // The middle button pans, unless it went down on a node: then it
    // shows that node's information.
    let is_panning =
        ui.input(|i| i.modifiers.shift) || (ui.input(|i| i.pointer.middle_down()) && graph.info_node.is_none());
    let is_wiring = graph.connecting_from.is_some() || cutting;
    let is_dragging = graph.dragging_node.is_some();

    if response.drag_started() && !is_panning && !is_wiring && !is_dragging && graph.tab_menu_screen_pos.is_none() {
        if let Some(pos) = response.interact_pointer_pos() {
            graph.marquee_start = Some(to_canvas(pos));
        }
    }

    if response.dragged() && !is_panning && !is_wiring && !is_dragging {
        if let (Some(start), Some(cur)) = (
            graph.marquee_start,
            response.interact_pointer_pos().map(|p| to_canvas(p)),
        ) {
            let r = egui::Rect::from_two_pos(start, cur);
            // Highlight nodes inside the marquee
            let newly_selected: Vec<NodeId> = graph
                .nodes
                .iter()
                .filter(|n| {
                    let node_rect = egui::Rect::from_min_size(n.position, egui::vec2(node_width(n), node_height(n)));
                    r.intersects(node_rect)
                })
                .map(|n| n.id)
                .collect();
            graph.selected_nodes = newly_selected;

            // Draw the marquee rectangle in screen space
            let sr = egui::Rect::from_two_pos(to_screen(start), to_screen(cur));
            crate::graph_ports::draw_marquee(&painter, sr, false);
        }
    }

    if response.drag_stopped() {
        if graph.marquee_start.is_some() {
            // Commit marquee selection — selected_nodes already set above.
            // If nothing was selected, clear.
            graph.marquee_start = None;
            // Set selected_node to first in selection for properties panel sync
            graph.selected_node = graph.selected_nodes.first().copied();
        }
    }

    // The button let go of after a wire was dragged, over no port that took
    // it (the ports, drawn above, take it first): it is gone. Wires picked
    // up and let go of over the canvas are so unplugged.
    if ui.input(|i| i.pointer.primary_released()) {
        if graph.wire_dragged {
            graph.connecting_from = None;
        }
        graph.wire_dragged = false;
        graph.carrying.clear();
        graph.pressed_input = None;
    }

    // Cancel wire if mouse released over empty canvas
    if graph.connecting_from.is_some() && response.drag_stopped() {
        graph.connecting_from = None;
    }

    // Click on empty canvas: a picked port's wires come off; a wire being
    // drawn is let go of.
    if response.clicked() && !is_panning && hovered_conn.is_none() {
        if let Some(picked) = graph.unplug.take() {
            let off: Vec<ConnectionId> = graph
                .connections
                .iter()
                .filter(|c| picked.holds(c.from_node, &c.from_output, c.to_node, &c.to_input))
                .map(|c| c.id)
                .collect();
            for cid in off {
                graph.remove_connection(cid);
            }
        }
        graph.connecting_from = None;
    }

    // Click on empty canvas → clear all selection
    if response.clicked() && !is_panning && !is_wiring && hovered_conn.is_none() {
        graph.selected_nodes.clear();
        graph.selected_node = None;
        graph.selected_connection = None;
        graph.selected_backdrop = None;
    }

    // Pan (shift+drag or MMB)
    if response.dragged() && is_panning {
        graph.pan_offset += response.drag_delta();
    }

    // Zoom (scroll wheel, zoom toward cursor): over a node too, which
    // takes the hover from the canvas; not under a menu or window.
    if ui.rect_contains_pointer(canvas_rect) {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let factor = 1.0 + scroll * 0.002;
            let cursor_s = ui.input(|i| i.pointer.hover_pos()).unwrap_or(canvas_rect.center());
            // cursor in canvas space before zoom change
            let cursor_c = to_canvas(cursor_s);
            graph.zoom = (graph.zoom * factor).clamp(0.15, 4.0);
            // Recompute pan so cursor_c stays under cursor_s after zoom
            graph.pan_offset = egui::vec2(
                cursor_s.x - canvas_rect.min.x - cursor_c.x * graph.zoom,
                cursor_s.y - canvas_rect.min.y - cursor_c.y * graph.zoom,
            );
        }
    }

    // Inside a locked compound a dark layer lies over the whole graph: it
    // follows its definition and cannot be changed here.
    if graph.inside.locked {
        let p = ui.painter_at(canvas_rect);
        p.rect_filled(canvas_rect, 0.0, egui::Color32::from_black_alpha(110));
        p.text(
            canvas_rect.left_top() + egui::vec2(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            "Locked: it follows its definition. Make Editable to change it",
            egui::FontId::proportional(13.0),
            egui::Color32::from_gray(235),
        );
    }
    dive_into
}

// SINGLE NODE

/// One name per node type, the same in the menu, on the node and in the
/// properties.
fn node_type_label(t: &NodeType) -> &'static str {
    crate::types::node_type_label(t)
}

// DROPPED ON A VIEWER: an operator dragged out of the graph and let go of
// over the Viewer or the Image Viewer, or thrown at one, gets the view flag
// and goes back to where it was.

/// How fast a node let go of outside the graph is thrown (screen points a
/// second), and how far a throw reaches.
const THROW_SPEED: f32 = 1200.0;
const THROW_REACH: f32 = 2500.0;

thread_local! {
    /// Where the Viewers and the Image Viewer are on screen: this frame's so
    /// far, and last frame's (the graph may be drawn before them).
    static TARGETS: std::cell::RefCell<(Vec<egui::Rect>, Vec<egui::Rect>)> = Default::default();
    /// Where the nodes being dragged started.
    static DRAG_FROM: std::cell::RefCell<Vec<(NodeId, egui::Pos2)>> = Default::default();
}

/// A pane a node can be dropped on to view it, drawn this frame.
pub fn view_target(rect: egui::Rect) {
    TARGETS.with(|t| t.borrow_mut().0.push(rect));
}

/// The frame begins: the panes drawn last frame are where nodes drop.
pub fn new_frame() {
    TARGETS.with(|t| {
        let mut t = t.borrow_mut();
        t.1 = std::mem::take(&mut t.0);
    });
}

fn view_targets() -> Vec<egui::Rect> {
    TARGETS.with(|t| t.borrow().1.clone())
}

/// Where a node let go of at `pointer`, moving at `velocity`, is aimed: none
/// inside the graph (`graph`); a viewer it is over; else, thrown fast enough,
/// the nearest one ahead of it.
fn aimed_at(
    pointer: egui::Pos2,
    velocity: egui::Vec2,
    graph: egui::Rect,
    targets: &[egui::Rect],
) -> Option<egui::Rect> {
    if graph.contains(pointer) {
        return None;
    }
    if let Some(t) = targets.iter().find(|t| t.contains(pointer)) {
        return Some(*t);
    }
    if velocity.length() < THROW_SPEED {
        return None;
    }
    let dir = velocity.normalized();
    targets
        .iter()
        .filter_map(|t| {
            ray_hits(pointer, dir, *t)
                .filter(|d| *d <= THROW_REACH)
                .map(|d| (d, *t))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| t)
}

/// How far along `dir` from `from` a ray meets `rect`, if it does.
fn ray_hits(from: egui::Pos2, dir: egui::Vec2, rect: egui::Rect) -> Option<f32> {
    let (mut near, mut far) = (0.0f32, f32::INFINITY);
    for (o, d, lo, hi) in [
        (from.x, dir.x, rect.min.x, rect.max.x),
        (from.y, dir.y, rect.min.y, rect.max.y),
    ] {
        if d.abs() < 1e-6 {
            if o < lo || o > hi {
                return None;
            }
        } else {
            let (a, b) = ((lo - o) / d, (hi - o) / d);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
    }
    (near <= far).then_some(near)
}

fn draw_node(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    graph: &mut NodeGraphState,
    node: &GraphNode,
    to_screen: &impl Fn(egui::Pos2) -> egui::Pos2,
    to_canvas: &impl Fn(egui::Pos2) -> egui::Pos2,
    canvas_rect: egui::Rect,
) -> Option<Dive> {
    let mut dive: Option<Dive> = None;
    let zoom = graph.zoom;
    let np = to_screen(node.position);
    let height = node_height(node);
    let width = node_width(node);
    let rounding = node_rounding(node);
    let rect = egui::Rect::from_min_size(np, egui::vec2(width * zoom, height * zoom));
    let id = node.id;
    let is_sel = graph.selected_node == Some(id) || graph.selected_nodes.contains(&id);
    let is_sub = matches!(node.node_type, NodeType::Ice { .. });

    // Node body
    // As the ICE nodes: a grey ring around the node (the selection blue when
    // selected), one colour over the whole node, a dark edge, the name in
    // bold over the type.
    // One colour over the whole node, by the add-menu category it is in.
    let (body, ink, ink_dim) = node_colours(&node.node_type);
    let _ = is_sub;
    let w = ring_width(zoom, is_sel);
    // A node with a graph inside (ICE, MaterialX) always wears a band as
    // wide as the selection's, in a light grey: it looks selected in
    // another colour. Selected, the selection goes around the band.
    let dives = dive_of(node).is_some();
    // An Interactive Groom wears it too, though it is locked: it stands out
    // among the groom operators.
    let banded = dives || matches!(node.node_type, NodeType::Ice { groom: true, .. });
    if banded {
        let band = ring_width(zoom, true);
        let r = rounding * zoom;
        if is_sel {
            painter.rect_filled(rect.expand(band + w), r + band + w, crate::theme::graph_selection());
        } else {
            // A hair of dark outside the band, so it reads on the canvas.
            painter.rect_filled(
                rect.expand(band + 1.0),
                r + band + 1.0,
                egui::Color32::from_rgb(70, 70, 70),
            );
        }
        painter.rect_filled(rect.expand(band), r + band, dive_band());
    } else {
        let ring = rect.expand(w);
        painter.rect_filled(
            ring,
            rounding * zoom + w,
            if is_sel {
                crate::theme::graph_selection()
            } else {
                egui::Color32::from_rgb(105, 105, 105)
            },
        );
    }
    painter.rect_filled(rect, rounding * zoom, body);
    // And a small arrow into it, at the bottom right.
    if dives {
        let c = egui::pos2(rect.max.x - 10.0 * zoom, rect.max.y - 9.0 * zoom);
        let s = 3.5 * zoom;
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(c.x - s, c.y - s * 0.6),
                egui::pos2(c.x + s, c.y - s * 0.6),
                egui::pos2(c.x, c.y + s * 0.8),
            ],
            ink_dim,
            egui::Stroke::NONE,
        ));
        painter.line_segment(
            [egui::pos2(c.x - s, c.y + s * 1.3), egui::pos2(c.x + s, c.y + s * 1.3)],
            egui::Stroke::new(1.2 * zoom, ink_dim),
        );
    }

    let title_h = 32.0 * zoom;
    let title_rect = egui::Rect::from_min_size(np, egui::vec2(width * zoom, title_h));
    painter.rect_stroke(
        rect,
        rounding * zoom,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(38, 38, 38)),
        egui::StrokeKind::Middle,
    );

    // Icon, then the name in bold (drawn twice, a hair apart), the type
    // beneath in PascalCase, all from the left, after the bypass ring.
    // The node's icon leads the name, as in the add menu.
    // A Pass Through, narrow, has no icon: its name has the room.
    // An image operator (round ends): name and type centred, the bypass and
    // view buttons in from its ends, in its top half as every node's; no
    // freeze or ghost (they are the Viewer's).
    let image = image_node(node);
    let inset = if image { 14.0 } else { 4.0 } * zoom;
    let mid = 12.0 * zoom;
    let text_x = np.x + 24.0 * zoom;
    let pass = matches!(node.node_type, NodeType::PassThrough);
    let name_font = egui::FontId::proportional(12.5 * zoom);
    let icon_w = if pass { 0.0 } else { 17.0 * zoom };
    let name_w = painter
        .layout_no_wrap(node.name.clone(), name_font.clone(), ink)
        .size()
        .x;
    let lead = if image {
        rect.center().x - (icon_w + name_w) * 0.5
    } else {
        text_x
    };
    let (name_y, type_y) = (np.y + 12.0 * zoom, np.y + 25.0 * zoom);
    if !pass {
        painter.text(
            egui::pos2(lead, name_y),
            egui::Align2::LEFT_CENTER,
            node_type_icon(&node.node_type),
            egui::FontId::proportional(12.0 * zoom),
            ink,
        );
    }
    let name_x = lead + icon_w;
    // The freeze and ghost buttons show when the node is under the
    // pointer or one of them is on; the name stops short of them.
    let hovered_node = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p));
    let flags_shown = !image && (hovered_node || node.frozen || node.ghost);
    let flag_size = 16.0 * zoom;
    let name_end = np.x + width * zoom - inset - flag_size * if flags_shown { 3.0 } else { 1.0 } - 4.0 * zoom;
    let name_start = if image {
        np.x + inset + flag_size + 2.0 * zoom
    } else {
        np.x
    };
    let name_painter = painter.with_clip_rect(painter.clip_rect().intersect(egui::Rect::from_min_max(
        egui::pos2(name_start, np.y),
        egui::pos2(name_end, type_y + 8.0 * zoom),
    )));
    for dx in [0.0, 0.6] {
        name_painter.text(
            egui::pos2(name_x + dx * zoom, name_y),
            egui::Align2::LEFT_CENTER,
            &node.name,
            name_font.clone(),
            ink,
        );
    }
    let type_name: String = node_type_label(&node.node_type)
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect();
    let (type_x, type_align) = if image {
        (rect.center().x, egui::Align2::CENTER_CENTER)
    } else {
        (name_x, egui::Align2::LEFT_CENTER)
    };
    name_painter.text(
        egui::pos2(type_x, type_y),
        type_align,
        type_name,
        egui::FontId::proportional(9.5 * zoom),
        ink_dim,
    );

    // A Load Image: the frame it reads, and the file under it.
    if let NodeType::LoadImage { path, colour } = &node.node_type {
        draw_loader(ui, painter, graph, rect, zoom, path, colour, ink, ink_dim);
    }

    // Pressed anywhere on it (its buttons and ports aside): moved, selected.
    let _ = title_rect;
    let dr = ui.allocate_rect(rect, egui::Sense::click_and_drag());

    // The view flag button, at the top right of the title bar.
    let has_view_flag = graph.has_view_flag(id);
    let eye_icon = if has_view_flag {
        crate::icons::EYE
    } else {
        crate::icons::CIRCLE
    };
    let eye_size = 16.0 * zoom;
    let eye_pos = egui::pos2(np.x + width * zoom - eye_size - inset, np.y + mid - 8.0 * zoom);
    let eye_rect = egui::Rect::from_min_size(eye_pos, egui::vec2(eye_size, eye_size));

    let eye_response = ui.allocate_rect(eye_rect, egui::Sense::click());

    let eye_color = if has_view_flag {
        if eye_response.hovered() {
            xsi::VIEW_FLAG_HOV()
        } else {
            xsi::VIEW_FLAG()
        }
    } else {
        if eye_response.hovered() {
            ink
        } else {
            ink_dim
        }
    };

    // The eye fills its square; the empty circle stays small.
    let glyph_size = zoom * if has_view_flag { 16.0 } else { 12.0 };
    painter.text(
        egui::pos2(eye_pos.x + eye_size / 2.0, eye_pos.y + eye_size / 2.0),
        egui::Align2::CENTER_CENTER,
        eye_icon,
        // The eye filled in where the view flag is.
        egui::FontId::new(
            glyph_size,
            if has_view_flag {
                crate::icons::fill_family()
            } else {
                egui::FontFamily::Proportional
            },
        ),
        eye_color,
    );

    // A click puts the view flag here. On the viewed operator it moves on
    // to its next output, when it has several. The flag never goes off.
    let outputs: Vec<String> = node.outputs.iter().map(|o| o.name.clone()).collect();
    let viewed = outputs.get(graph.viewed_output()).cloned().unwrap_or_default();
    let click_at = if dr.clicked() { dr.interact_pointer_pos() } else { None };
    let on_eye = click_at.map(|p| eye_rect.contains(p)).unwrap_or(false);
    if eye_response.clicked() || on_eye {
        graph.set_view_flag(id);
    }

    if eye_response.hovered() {
        let tooltip_text = match (has_view_flag, outputs.len() > 1) {
            (true, true) => format!("The scene is this operator's {viewed} output. Click to view its next output"),
            (true, false) => "The scene is this operator's output: the Viewer, the Scene Explorer and the Primitive Inspector show it".to_string(),
            (false, _) => "Click to make this operator's output the scene".to_string(),
        };
        eye_response.on_hover_text(tooltip_text);
    }

    // Freeze and ghost buttons, left of the eye
    // Drawn by hand, as the bypass ring is: a snowflake (frozen: keeps its
    // result) and a wireframe square (ghosted: drawn grey in the Viewer).
    let mut on_flag = false;
    if flags_shown {
        for (k, which) in [(2.0, 0u8), (1.0, 1u8)] {
            let at = egui::pos2(eye_pos.x - flag_size * k - 2.0 * zoom * (k - 1.0), eye_pos.y);
            let r_rect = egui::Rect::from_min_size(at, egui::vec2(flag_size, flag_size));
            let resp = ui.allocate_rect(r_rect, egui::Sense::click());
            let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| r_rect.contains(p));
            let on = if which == 0 { node.frozen } else { node.ghost };
            let col = if on {
                if which == 0 {
                    xsi::FROZEN()
                } else {
                    xsi::GHOST()
                }
            } else if over {
                ink
            } else {
                ink_dim
            };
            let c = r_rect.center();
            let r = 4.6 * zoom;
            let st = egui::Stroke::new(1.3 * zoom, col);
            if which == 0 {
                for a in 0..3 {
                    let ang = a as f32 * std::f32::consts::PI / 3.0 + std::f32::consts::FRAC_PI_2;
                    let d = egui::vec2(ang.cos(), ang.sin()) * r;
                    painter.line_segment([c - d, c + d], st);
                }
            } else {
                let q = egui::Rect::from_center_size(c, egui::vec2(r * 1.8, r * 1.8));
                painter.rect_stroke(q, 0.0, st, egui::StrokeKind::Middle);
                painter.line_segment([q.left_top(), q.right_bottom()], st);
            }
            let hit = click_at.is_some_and(|p| r_rect.contains(p));
            on_flag |= hit;
            if resp.clicked() || hit {
                if which == 0 {
                    graph.toggle_frozen(id);
                } else {
                    graph.toggle_ghost(id);
                }
            }
            resp.on_hover_text(match (which, on) {
                (0, true)  => "Frozen: keeps the result it had when frozen; what is above it can change without it cooking again. Click to let it cook again",
                (0, false) => "Freeze: keep this node's result as it is now",
                (_, true)  => "Ghosted: its output is drawn in the Viewer as a grey wireframe. Click to stop",
                _          => "Ghost: draw this node's output in the Viewer as a grey wireframe, beside the scene",
            });
        }
    }
    // A frozen node wears a bar of its colour along the bottom.
    if node.frozen {
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.min.x + 6.0 * zoom, rect.max.y - 4.0 * zoom),
            egui::pos2(rect.max.x - 6.0 * zoom, rect.max.y - 2.0 * zoom),
        );
        painter.rect_filled(bar, 1.0 * zoom, xsi::FROZEN());
    }

    // Middle button held on a node: its information
    let (mid_pressed, mid_down, press) = ui.input(|i| {
        (
            i.pointer.button_pressed(egui::PointerButton::Middle),
            i.pointer.middle_down(),
            i.pointer.press_origin(),
        )
    });
    if mid_pressed && press.is_some_and(|p| rect.contains(p)) {
        graph.info_node = Some(id);
    }
    if !mid_down && graph.info_node == Some(id) {
        graph.info_node = None;
    }

    // Bypass button, left of the title
    let on_bypass;
    {
        let by_rect = egui::Rect::from_min_size(
            egui::pos2(np.x + inset, np.y + mid - 8.0 * zoom),
            egui::vec2(eye_size, eye_size),
        );
        let by = ui.allocate_rect(by_rect, egui::Sense::click());
        let over = ui
            .input(|i| i.pointer.hover_pos())
            .map(|p| by_rect.contains(p))
            .unwrap_or(false);
        let col = if node.bypassed {
            xsi::BYPASS()
        } else if over {
            ink
        } else {
            ink_dim
        };
        // Drawn by hand: a ring, with a bar through it when bypassed.
        let c = by_rect.center();
        let r = 4.5 * zoom;
        painter.circle_stroke(c, r, egui::Stroke::new(1.3 * zoom, col));
        if node.bypassed {
            let d = egui::vec2(r, -r) * 1.25;
            painter.line_segment([c - d, c + d], egui::Stroke::new(1.6 * zoom, col));
        }
        on_bypass = click_at.map(|p| by_rect.contains(p)).unwrap_or(false);
        if by.clicked() || on_bypass {
            graph.toggle_bypass(id);
        }
        by.on_hover_text(if node.bypassed {
            "Bypassed: the first input passes through unchanged. Click to turn the node back on"
        } else {
            "Bypass this node"
        });
    }
    if node.bypassed {
        painter.rect_filled(rect, rounding * zoom, xsi::BYPASS_VEIL());
    }

    // Output sockets
    for (i, out) in node.outputs.iter().enumerate() {
        let sp = to_screen(output_socket_pos(node, i));
        let purple = material_socket(node, None);
        let hit = egui::Rect::from_center_size(sp, egui::vec2(SOCKET_HIT, SOCKET_HIT));
        let sr = ui.allocate_rect(hit, egui::Sense::click_and_drag());

        let is_wiring = graph.connecting_from == Some((id, i));
        let r = SOCKET_RADIUS * zoom * if sr.hovered() || is_wiring { 1.3 } else { 1.0 };
        painter.circle_filled(sp, r + 1.0, egui::Color32::from_rgb(30, 30, 30));
        painter.circle_filled(
            sp,
            r,
            if is_wiring {
                xsi::SOCK_OUT_DRAG()
            } else if sr.hovered() {
                if purple {
                    xsi::SOCK_MAT_HOV()
                } else {
                    xsi::SOCK_OUT_HOV()
                }
            } else if purple {
                xsi::SOCK_MAT()
            } else {
                xsi::SOCK_OUT()
            },
        );
        if side_output(node) {
            painter.text(
                egui::pos2(sp.x + SOCKET_RADIUS * zoom + 4.0, sp.y),
                egui::Align2::LEFT_CENTER,
                &out.name,
                egui::FontId::proportional(9.0 * zoom),
                xsi::TEXT_DIM(),
            );
        } else {
            painter.text(
                egui::pos2(sp.x, sp.y + SOCKET_RADIUS * zoom + 3.0),
                egui::Align2::CENTER_TOP,
                &out.name,
                egui::FontId::proportional(9.0 * zoom),
                xsi::TEXT_DIM(),
            );
        }

        // The left button draws a wire. The right button opens the add-node
        // menu for this socket, handled with the canvas.
        let left = ui.input(|i| i.pointer.primary_down());
        if left
            && (sr.drag_started_by(egui::PointerButton::Primary)
                || (sr.is_pointer_button_down_on() && graph.connecting_from.is_none()))
        {
            graph.connecting_from = Some((id, i));
        }
        if sr.drag_started_by(egui::PointerButton::Primary) {
            graph.wire_dragged = true;
            graph.unplug = None;
            // Ctrl+drag (Cmd on macOS): its wires picked up, to go to
            // another output or, let go of over the canvas, nowhere.
            if ui.input(|i| i.modifiers.command) {
                let off: Vec<(ConnectionId, NodeId, usize)> = graph
                    .connections
                    .iter()
                    .filter(|c| c.from_node == id && c.from_output == i)
                    .map(|c| (c.id, c.to_node, c.to_input))
                    .collect();
                if !off.is_empty() {
                    graph.connecting_from = None;
                    graph.carrying = off.iter().map(|(_, n, k)| (*n, *k)).collect();
                    for (cid, _, _) in off {
                        graph.remove_connection(cid);
                    }
                }
            }
        }
        // Wires picked up off another output, let go of here: they come
        // from this output now (not into its own node).
        // So does a wire drawn backwards from an empty input.
        if sr.contains_pointer() && ui.input(|i| i.pointer.primary_released()) && !graph.carrying.is_empty() {
            for (to, input) in std::mem::take(&mut graph.carrying) {
                if to != id {
                    graph.add_connection(id, i, to, input);
                    graph.keep_an_input_free(to);
                }
            }
        }
        // Clicked, with wires out of it: picked, to unplug them with a click
        // on the canvas (or still to wire, with a click on an input).
        if sr.clicked() {
            let wired = graph
                .connections
                .iter()
                .any(|c| c.from_node == id && c.from_output == i);
            graph.unplug = wired.then_some(crate::graph_ports::Picked::Output(id, i));
        }
        if graph.unplug == Some(crate::graph_ports::Picked::Output(id, i)) {
            crate::graph_ports::draw_picked(painter, sp, SOCKET_RADIUS * zoom);
        }
    }

    // Input sockets
    // A Mask aside: one image input still takes a wire anywhere across.
    let lone = (0..node.inputs.len()).filter(|&k| !mask_input(node, k)).count() == 1;
    for (i, inp) in node.inputs.iter().enumerate() {
        let sp = to_screen(input_socket_pos(node, i));
        let mask = mask_input(node, i);
        let side = side_input(node, i) || mask;
        let hit = egui::Rect::from_center_size(sp, egui::vec2(SOCKET_HIT, SOCKET_HIT));
        let sr = ui.allocate_rect(hit, egui::Sense::click_and_drag());
        // A wire carried to a node of one input goes in anywhere across it,
        // from above it to half way down: no aiming at the dot. Only while
        // carrying one, so the title still takes clicks and drags.
        let drop = if lone && !side && graph.connecting_from.is_some() {
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), sp.y - SOCKET_HIT * zoom.max(1.0)),
                egui::pos2(rect.right(), rect.center().y),
            )
        } else {
            hit
        };
        let over = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| drop.contains(p) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
        let lit = sr.hovered() || (over && graph.connecting_from.is_some());

        let r = SOCKET_RADIUS * zoom * if lit { 1.3 } else { 1.0 };
        let purple = material_socket(node, Some(i));
        if mask {
            // A mask: a violet arrow pointing into the node's right side
            let ink = if lit {
                egui::Color32::from_rgb(190, 180, 245)
            } else if inp.connected_output.is_some() {
                egui::Color32::from_rgb(150, 140, 230)
            } else {
                egui::Color32::from_rgb(127, 119, 221)
            };
            let s = r * 1.5;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(sp.x + s, sp.y - s),
                    egui::pos2(sp.x + s, sp.y + s),
                    egui::pos2(sp.x - s * 0.4, sp.y),
                ],
                ink,
                egui::Stroke::new(1.0, egui::Color32::from_rgb(30, 30, 30)),
            ));
            painter.text(
                egui::pos2(sp.x + s + 3.0, sp.y),
                egui::Align2::LEFT_CENTER,
                &inp.name,
                egui::FontId::proportional(9.0 * zoom),
                xsi::TEXT_DIM(),
            );
        } else {
            painter.circle_filled(sp, r + 1.0, egui::Color32::from_rgb(30, 30, 30));
            painter.circle_filled(
                sp,
                r,
                if lit {
                    if purple {
                        xsi::SOCK_MAT_HOV()
                    } else {
                        xsi::SOCK_IN_HOV()
                    }
                } else if inp.connected_output.is_some() {
                    if purple {
                        xsi::SOCK_MAT_CONN()
                    } else {
                        xsi::SOCK_IN_CONN()
                    }
                } else if purple {
                    xsi::SOCK_MAT()
                } else {
                    xsi::SOCK_IN()
                },
            );
        }
        if mask {
        } else if side {
            painter.text(
                egui::pos2(sp.x - SOCKET_RADIUS * zoom - 4.0, sp.y),
                egui::Align2::RIGHT_CENTER,
                &inp.name,
                egui::FontId::proportional(9.0 * zoom),
                xsi::TEXT_DIM(),
            );
        } else {
            painter.text(
                egui::pos2(sp.x, sp.y - SOCKET_RADIUS * zoom - 3.0),
                egui::Align2::CENTER_BOTTOM,
                &inp.name,
                egui::FontId::proportional(9.0 * zoom),
                xsi::TEXT_DIM(),
            );
        }

        // Dragged with a wire in it: the wire picked up, its end following
        // the pointer, to go into another input or, let go of over the
        // canvas, nowhere. Which socket was pressed is found from where the
        // press was: the node's title, under the socket, would take the drag.
        if ui.input(|i| i.pointer.primary_pressed() && i.pointer.press_origin().is_some_and(|p| hit.contains(p))) {
            graph.pressed_input = Some((id, i));
        }
        let pulled = graph.pressed_input == Some((id, i))
            && ui.input(|i| i.pointer.primary_down() && i.pointer.is_decidedly_dragging());
        if pulled && graph.connecting_from.is_none() && graph.carrying.is_empty() {
            graph.pressed_input = None;
            if inp.connected_output.is_none() {
                // An empty input dragged: a wire drawn backwards, from it to
                // the output it is let go of on.
                graph.carrying = vec![(id, i)];
                graph.wire_dragged = true;
                graph.unplug = None;
            } else if let Some(src) = inp.connected_output {
                let cid = graph
                    .connections
                    .iter()
                    .find(|c| c.to_node == id && c.to_input == i)
                    .map(|c| c.id);
                if let Some(cid) = cid {
                    graph.remove_connection(cid);
                }
                graph.connecting_from = Some(src);
                graph.wire_dragged = true;
                graph.unplug = None;
            }
        }
        let released = ui.input(|inp| inp.pointer.primary_released());
        if released && (sr.contains_pointer() || (over && graph.connecting_from.is_some())) {
            if let Some((fn_, fo)) = graph.connecting_from {
                if fn_ != id {
                    graph.add_connection(fn_, fo, id, i);
                    graph.keep_an_input_free(id);
                }
                graph.connecting_from = None;
                graph.wire_dragged = false;
                graph.unplug = None;
            } else if sr.clicked() && inp.connected_output.is_some() {
                // Clicked, with a wire into it: picked, to unplug it with a
                // click on the canvas.
                graph.unplug = Some(crate::graph_ports::Picked::Input(id, i));
            }
        }
        if graph.unplug == Some(crate::graph_ports::Picked::Input(id, i)) {
            crate::graph_ports::draw_picked(painter, sp, SOCKET_RADIUS * zoom);
        }
    }

    // Title bar drag / click
    if dr.clicked() && !on_eye && !on_bypass && !on_flag {
        graph.unplug = None;
        // Clicking a node: select it. If not shift-held, clear multi-selection.
        if !ui.input(|i| i.modifiers.shift) {
            graph.selected_nodes.clear();
        }
        graph.selected_node = Some(id);
        if !graph.selected_nodes.contains(&id) {
            graph.selected_nodes.push(id);
        }
    }
    // Double-clicked: its Parameters in a window of their own, or into its
    // graph, as File > Settings > General says. The arrow at the bottom right
    // of a node with a graph inside always goes in, as Enter and ↓ do.
    if dr.double_clicked() && !on_eye && !on_bypass && !on_flag {
        use crate::settings::DoubleClick;
        let inside = dive_of(node);
        match crate::settings::double_click() {
            DoubleClick::GoInside => dive = inside,
            DoubleClick::Both if inside.is_some() => dive = inside,
            DoubleClick::Window | DoubleClick::Both => {
                let at = dr.interact_pointer_pos().unwrap_or(rect.center());
                let level = crate::layout::level_of(&graph.inside.path);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(float_request_id(), Some((id, level, at))));
            }
        }
    }
    if let Some(d) = dive_of(node) {
        let arrow = egui::Rect::from_center_size(
            egui::pos2(rect.max.x - 10.0 * zoom, rect.max.y - 9.0 * zoom),
            egui::vec2(14.0, 14.0) * zoom,
        );
        let a = ui.allocate_rect(arrow, egui::Sense::click());
        if a.clicked() {
            dive = Some(d);
        }
        a.on_hover_text("Go inside (Enter, ↓)");
    }
    // The left button moves nodes; the middle one, held, shows information.
    if dr.drag_started_by(egui::PointerButton::Primary) && graph.connecting_from.is_none() {
        // If dragging a node not in the current selection, replace selection
        if !graph.selected_nodes.contains(&id) {
            graph.selected_nodes = vec![id];
            graph.selected_node = Some(id);
        }
        graph.dragging_node = Some(id);
        graph.drag_offset = dr.interact_pointer_pos().unwrap_or_default() - np;
        graph.pulled_out = false;
        let from: Vec<(NodeId, egui::Pos2)> = graph
            .nodes
            .iter()
            .filter(|n| graph.selected_nodes.contains(&n.id))
            .map(|n| (n.id, n.position))
            .collect();
        DRAG_FROM.with(|d| *d.borrow_mut() = from);
    }
    if dr.dragged_by(egui::PointerButton::Primary) && graph.dragging_node == Some(id) {
        // Shift held and dragged far enough: out of the wires it is in.
        let far = |i: &egui::InputState| {
            i.modifiers.shift
                && i.pointer
                    .press_origin()
                    .zip(i.pointer.latest_pos())
                    .is_some_and(|(a, b)| a.distance(b) > PULL_OUT)
        };
        if !graph.pulled_out && graph.selected_nodes.len() <= 1 && ui.input(far) {
            graph.pulled_out = true;
            graph.pull_out(id);
        }
        // Over a viewer: it lights up, to view the node let go of there
        if let Some(ptr) = dr.interact_pointer_pos() {
            if let Some(over) = aimed_at(ptr, egui::Vec2::ZERO, canvas_rect, &view_targets()) {
                let fg = ui
                    .ctx()
                    .layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("view_drop")));
                let blue = egui::Color32::from_rgb(0, 100, 255);
                fg.rect_stroke(
                    over.shrink(2.0),
                    0.0,
                    egui::Stroke::new(3.0, blue),
                    egui::StrokeKind::Inside,
                );
                let text = format!("View {}", node.name);
                let font = egui::FontId::proportional(14.0);
                let galley = fg.layout_no_wrap(text, font, egui::Color32::WHITE);
                let at = egui::Rect::from_min_size(ptr + egui::vec2(14.0, 10.0), galley.size() + egui::vec2(12.0, 6.0));
                fg.rect_filled(at, 3.0, blue);
                fg.galley(at.min + egui::vec2(6.0, 3.0), galley, egui::Color32::WHITE);
            }
        }
        if let Some(ptr) = dr.interact_pointer_pos() {
            let new_pos = to_canvas(ptr - graph.drag_offset);
            if let Some(n) = graph.nodes.iter_mut().find(|n| n.id == id) {
                let delta = new_pos - n.position;
                n.position = new_pos;
                // Move all other selected nodes by the same delta
                if graph.selected_nodes.len() > 1 {
                    let ids: Vec<NodeId> = graph.selected_nodes.iter().copied().filter(|&i| i != id).collect();
                    for other_id in ids {
                        if let Some(other) = graph.nodes.iter_mut().find(|n| n.id == other_id) {
                            other.position += delta;
                        }
                    }
                }
            }
        }
    }
    if dr.drag_stopped() {
        graph.dragging_node = None;
        // Let go of over a viewer, or thrown at one: viewed, and back where
        // it was
        let (ptr, velocity) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.velocity()));
        let from = DRAG_FROM.with(|d| std::mem::take(&mut *d.borrow_mut()));
        if ptr.is_some_and(|p| aimed_at(p, velocity, canvas_rect, &view_targets()).is_some()) {
            for (n, at) in from {
                if let Some(node) = graph.nodes.iter_mut().find(|x| x.id == n) {
                    node.position = at;
                }
            }
            graph.drop_on_wire = None;
            if graph.view_flag != Some(id) {
                graph.set_view_flag(id);
            }
            graph.mark_dirty();
        } else if let Some(cid) = graph.drop_on_wire.take() {
            if ui.input(|i| i.modifiers.shift) {
                graph.insert_on_wire(id, cid);
            }
        }
    }

    // A prim dragged from the Scene Explorer onto an operator that works on
    // primitives joins its Primitive Locations; the operator is selected
    // with its Prims Location tab open. On a Light Linker, a link for it.
    let linker = matches!(node.node_type, NodeType::LightLinker { .. });
    if crate::core::locations::takes_locations(&node.node_type) || linker {
        // The prims carried are kept while over the operator: the payload
        // can be gone in the frame the button is let go (egui drops it at the
        // end of a pass, and a frame can take two), so that frame takes them
        // from here.
        let kept = egui::Id::new(("prims_over", node.id.0));
        let carried = egui::DragAndDrop::payload::<crate::types::DraggedPrims>(ui.ctx());
        let released = ui.input(|i| i.pointer.any_released());
        let over = ui
            .input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()))
            .is_some_and(|p| rect.contains(p));
        match (&carried, over) {
            (Some(p), true) => {
                ui.data_mut(|d| d.insert_temp(kept, p.0.clone()));
                painter.rect_stroke(
                    rect.expand(3.0),
                    6.0 * zoom,
                    egui::Stroke::new(2.0, crate::theme::graph_selection()),
                    egui::StrokeKind::Outside,
                );
            }
            _ if !released => {
                ui.data_mut(|d| d.remove_temp::<Vec<String>>(kept));
            }
            _ => {}
        }
        if released {
            let paths = ui.data_mut(|d| d.remove_temp::<Vec<String>>(kept));
            let paths = paths.filter(|_| over);
            if let Some(paths) = paths {
                egui::DragAndDrop::clear_payload(ui.ctx());
                if let Some(n) = graph.nodes.iter_mut().find(|n| n.id == node.id) {
                    if let NodeType::LightLinker { links } = &mut n.node_type {
                        for path in &paths {
                            crate::core::light_link::add_prim(links, path);
                        }
                    } else {
                        for path in &paths {
                            if !n.locations.iter().any(|l| l.trim() == path) {
                                n.locations.push(path.clone());
                            }
                        }
                    }
                }
                graph.selected_node = Some(node.id);
                graph.selected_nodes = vec![node.id];
                ui.data_mut(|d| d.insert_temp(egui::Id::new(("parameters_tab", node.id.0)), true));
            }
        }
    }

    dive
}

/// The palette node bodies take, by add-menu category.
const CATEGORY_COLOURS: [(&str, [u8; 3]); 13] = [
    // The pastel palette at 80%, one colour per category.
    ("Create", [0xAE, 0xC0, 0x96]),     // light green   (#DAF0BB)
    ("Modify", [0x96, 0xA2, 0xC0]),     // light blue    (#BCCAF0)
    ("UV", [0xC0, 0xB2, 0x88]),         // sand          (#F0DEAA)
    ("File", [0xC0, 0x9E, 0x96]),       // salmon        (#F0C5BB)
    ("Primitives", [0x55, 0x5F, 0x7C]), // slate blue    (#6A779B)
    ("Animation", [0x96, 0xA2, 0xC0]),  // light blue    (#BCCAF0)
    ("Mocap", [0xAB, 0x98, 0xBA]),      // mauve         (#D6BEE8)
    ("Materials", [0xC0, 0x96, 0xA8]),  // rose          (#F0BCD2)
    ("Render", [0x96, 0xBA, 0xC0]),     // light cyan    (#BBE8F0)
    ("Lights", [0xC0, 0xB8, 0x78]),     // pale yellow   (#F0E696)
    ("Image", [0xC0, 0xA8, 0x8A]),      // apricot       (#F0D2AC)
    ("Paint", [0xC0, 0x82, 0xC0]),      // orchid        (#F0A2F0)
    ("Groom", GROOM_COLOUR),            // grey green    (#7F9483)
];

/// The ICE node's own colour, whatever its category: the teal of Softimage's
/// ICETree, at the same 80% as the palette.
const ICE_NODE_COLOUR: [u8; 3] = [0x5A, 0x95, 0x7B]; // teal          (#70BA9A)

/// Groom nodes', in the scene graph and in ICE graphs, Interactive Groom's
/// too: the groom brown mixed with ICE's teal, a grey green.
pub const GROOM_COLOUR: [u8; 3] = [0x7F, 0x94, 0x83]; // grey green (#7F9483)

/// An ISnippet's, and a Snippet node's in an ICE graph: yellow, code apart
/// from nodes.
pub const SNIPPET_COLOUR: [u8; 3] = [0xD2, 0xB4, 0x3C]; // yellow        (#D2B43C)

/// Cameras stand apart from the shapes they are listed with: mid grey, with
/// dark text as the other nodes have.
const CAMERA_NODE_COLOUR: [u8; 3] = [0x6E, 0x6E, 0x6E];

/// System Commands look like a 90s terminal: black, green text.
const SYSTEM_NODE: ([u8; 3], [u8; 3], [u8; 3]) = ([0x0C, 0x0C, 0x0C], [0x4C, 0xF0, 0x4C], [0x2E, 0xB0, 0x2E]);

/// A node's body colour, and the text colours that read on it: black on the
/// light colours, white on the dark ones. The ICE node has its own colour;
/// nodes in no category keep the theme's node grey.
fn node_colours(t: &NodeType) -> (egui::Color32, egui::Color32, egui::Color32) {
    // The ICE node stands apart from its category.
    if matches!(t, NodeType::Ice { snippet: true, .. }) {
        let [r, g, b] = SNIPPET_COLOUR;
        return colours_on(r, g, b);
    }
    // An Interactive Groom: a groom node, not an ICE operator.
    if matches!(t, NodeType::Ice { groom: true, .. }) {
        let [r, g, b] = GROOM_COLOUR;
        return colours_on(r, g, b);
    }
    if matches!(t, NodeType::Ice { .. }) {
        let [r, g, b] = ICE_NODE_COLOUR;
        return colours_on(r, g, b);
    }
    // An Edit Primitive editing lights or cameras: their operators' colours,
    // so the graph reads as what it edits.
    use crate::core::edit_primitive::EditKind;
    if let NodeType::EditPrimitive {
        kind: EditKind::Light, ..
    } = t
    {
        if let Some(c) = category_colours("Lights") {
            return c;
        }
    }
    if matches!(t, NodeType::Camera { .. })
        || matches!(
            t,
            NodeType::EditPrimitive {
                kind: EditKind::Camera,
                ..
            }
        )
    {
        let [r, g, b] = CAMERA_NODE_COLOUR;
        // Dark text on its mid grey, a darker dim than on the light colours.
        return (
            egui::Color32::from_rgb(r, g, b),
            egui::Color32::from_rgb(10, 10, 10),
            egui::Color32::from_rgb(38, 38, 38),
        );
    }
    // Compounds: the node grey of the Dark theme, in every theme.
    if matches!(
        t,
        NodeType::Compound { .. } | NodeType::CompoundInput { .. } | NodeType::CompoundOutput { .. }
    ) {
        let c = crate::theme::raised_in(crate::theme::Preset::Dark, 130, 130, 130);
        return colours_on(c.r(), c.g(), c.b());
    }
    if is_system_command(t) {
        let rgb = |[r, g, b]: [u8; 3]| egui::Color32::from_rgb(r, g, b);
        return (rgb(SYSTEM_NODE.0), rgb(SYSTEM_NODE.1), rgb(SYSTEM_NODE.2));
    }
    use std::sync::OnceLock;
    type Table = Vec<(std::mem::Discriminant<NodeType>, [u8; 3])>;
    static TABLE: OnceLock<Table> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        catalog()
            .into_iter()
            .flat_map(|(_, category, nodes)| {
                let colour = CATEGORY_COLOURS
                    .iter()
                    .find(|(c, _)| *c == category)
                    .map(|(_, rgb)| *rgb);
                nodes
                    .into_iter()
                    .filter_map(move |(n, _)| colour.map(|c| (std::mem::discriminant(&n), c)))
            })
            .collect()
    });
    let Some(&(_, [r, g, b])) = table.iter().find(|(d, _)| *d == std::mem::discriminant(t)) else {
        return (xsi::NODE_BODY(), xsi::TEXT(), xsi::TEXT_DIM());
    };
    colours_on(r, g, b)
}

/// The colours of a category of the add menu, as its nodes have them: a body
/// and the text colours that read on it. `None` for a category with no
/// colour of its own (its nodes the node grey).
pub fn category_colours(category: &str) -> Option<(egui::Color32, egui::Color32, egui::Color32)> {
    if category == "System Commands" {
        let rgb = |[r, g, b]: [u8; 3]| egui::Color32::from_rgb(r, g, b);
        return Some((rgb(SYSTEM_NODE.0), rgb(SYSTEM_NODE.1), rgb(SYSTEM_NODE.2)));
    }
    CATEGORY_COLOURS
        .iter()
        .find(|(c, _)| *c == category)
        .map(|(_, [r, g, b])| colours_on(*r, *g, *b))
}

/// Whether a node is in the System Commands category of the add menu.
fn is_system_command(t: &NodeType) -> bool {
    use std::sync::OnceLock;
    static KINDS: OnceLock<Vec<std::mem::Discriminant<NodeType>>> = OnceLock::new();
    KINDS
        .get_or_init(|| {
            catalog()
                .into_iter()
                .filter(|(_, c, _)| *c == "System Commands")
                .flat_map(|(_, _, nodes)| nodes.into_iter().map(|(n, _)| std::mem::discriminant(&n)))
                .collect()
        })
        .contains(&std::mem::discriminant(t))
}

/// A body colour and the text colours that read on it.
fn colours_on(r: u8, g: u8, b: u8) -> (egui::Color32, egui::Color32, egui::Color32) {
    let light = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 125.0;
    let (ink, dim) = if light {
        (egui::Color32::from_rgb(15, 15, 15), egui::Color32::from_rgb(70, 70, 70))
    } else {
        (
            egui::Color32::from_rgb(248, 248, 248),
            egui::Color32::from_rgb(215, 215, 215),
        )
    };
    (egui::Color32::from_rgb(r, g, b), ink, dim)
}

// ADD-NODE MENU

/// Every node the menu offers, by category: the node as it is made, and one
/// line on what it does. Names and icons come from the node types, so the menu,
/// the node and the properties say the same thing.
pub fn catalog() -> Vec<(&'static str, &'static str, Vec<(NodeType, &'static str)>)> {
    use crate::types::SplitPick;
    vec![
        (crate::icons::CUBE, "Create", vec![
            (NodeType::cube(1.0), "A cube"),
            (NodeType::sphere(0.5, 32), "A sphere"),
            (NodeType::grid(10, 10, 2.0), "A flat grid of quads"),
            (NodeType::camera(), "A camera at a Primitive Location, with its lens, gate and clipping as USD has them. Look through it from the Viewer's camera menu"),
            (NodeType::TestClip { seconds: 4.0, fps_num: 30, fps_den: 1 }, "A walk on the spot, to try the animation nodes"),
        ]),
        (crate::icons::PLACEHOLDER, "Placeholder", vec![
            (NodeType::Placeholder { inputs: vec!["In".into()], outputs: vec!["Out".into()], description: String::new(), unknown: None }, "A node that does not exist yet: name it, give it inputs and outputs, describe what it should do. Data goes through unchanged"),
        ]),
        (crate::icons::ROWS, "Organise", vec![
            (NodeType::SetVariable { vars: vec![crate::core::vars::Variable::new("shot", "")] }, "Variables of its own, written {name}, for every operator below it: a shot, a variant, a folder. What comes in goes on"),
            (NodeType::PassThrough, "Hands the scene on unchanged: for laying out big graphs, a place to gather wires or branch from"),
            (NodeType::CompoundInput { name: "Scene".into() }, "Inside a compound: what comes into its input port of this name"),
            (NodeType::CompoundOutput { name: "Scene".into() }, "Inside a compound: what goes out of its output port of this name"),
        ]),
        (crate::icons::FOLDER_OPEN, "File", vec![
            (NodeType::load_usd(String::new()), "A USD file, as primitives: sublayered, or its default prim referenced or payloaded at a Primitive Location"),
            (NodeType::gather_assets(Default::default()), "What belongs to a shot, gathered from a folder pattern or a manifest: caches, cameras, assets, each referenced at its location, latest version or one kept. Refresh shows what changed"),
            (NodeType::write_usd("$GDIR/$OPNAME.usda"), "What the scene graph changed in its USD stages, as an override layer"),
            (NodeType::LayerBreak, "A Write USD below it writes only what the operators after it change: the opinions and files above it are left out, as Solaris' Layer Break"),
            (NodeType::LoadImage { path: String::new(), colour: String::new() }, "An image, or a sequence (plate.####.exr): viewed, the Image Viewer shows it. Every layer of an EXR"),
            (NodeType::LoadVdb { path: String::new(), location: crate::core::volume::DEFAULT_LOCATION.into() }, "An OpenVDB file, or a sequence (smoke.$F4.vdb), as a USD Volume: a field per grid, rendered from the file; its box in the Viewer"),
            (NodeType::LoadFbx { path: String::new(), take: 0 }, "Everything in an FBX file: the clip, every mesh with its weights and materials, the rest skeleton"),
            (NodeType::LoadFbxDir { dir: String::new(), index: 0, take: 0 }, "One FBX of a folder at a time; Write FBX can run over all of them"),
            (NodeType::WriteFbx { path: crate::types::DEFAULT_WRITE_PATH.into(), mesh: false }, "Write the clip as FBX, with the skeleton it came in with"),
        ]),
        (crate::icons::IMAGE, "Image", vec![
            (NodeType::ImageMerge { inputs: 2, op: Default::default(), mix: 1.0, bounds: Default::default() }, "B with each A laid over it: Over, Plus, Multiply, Screen, In, Out…, alpha premultiplied"),
            (NodeType::ColourCorrect { grade: Default::default(), layers: String::new() }, "Exposure, contrast, saturation, gamma, gain and offset, in the rendering space"),
            (NodeType::Shuffle { sources: ["R".into(), "G".into(), "B".into(), "A".into()], to: String::new() }, "Red, green, blue and alpha from any channel, of this image or a second; or into a layer of their own"),
            (NodeType::DeleteChannels { pattern: String::new(), keep: false }, "Channels deleted, or only some kept, by name"),
            (NodeType::Constant { colour: [0.18, 0.18, 0.18, 1.0], width: 1920, height: 1080 }, "A flat colour of a size"),
            (NodeType::Crop { x: 0, y: 0, width: 1920, height: 1080, frame: true }, "The pixels inside a box"),
            (NodeType::Reformat { width: 1920, height: 1080, fit: Default::default(), filter: Default::default(), preserve_bbox: false, black_outside: true, clamp: false }, "A new size: fitted, filled or stretched"),
            (NodeType::Transform2D { translate: [0.0; 2], rotate: 0.0, scale: [1.0; 2], pivot: [960.0, 540.0], filter: Default::default() }, "Moved, turned and scaled about a pivot"),
            (NodeType::Blur { size: [4.0; 2], gaussian: true }, "Blurred, Gaussian or box"),
            (NodeType::Defocus { size: 10.0, aspect: 1.0 }, "Out of focus, as a lens: bright points become discs"),
            (NodeType::Invert { channels: Default::default() }, "Channels turned over: 1 − the value"),
            (NodeType::Premultiply { undo: false }, "Colour multiplied by alpha"),
            (NodeType::Premultiply { undo: true }, "Colour divided by alpha"),
            (NodeType::WriteImage { path: String::new(), colour: String::new(), frames: Default::default(), start: 1, end: 1 }, "Its image written: EXR with every channel, or PNG, JPEG, TIFF; a frame or a range"),
        ]),
        (crate::icons::HAMMER, "Modify", vec![
            (NodeType::Transform { translation: Vec3::ZERO, rotation: Vec3::ZERO, scale: Vec3::ONE, pivot: Default::default(), order: Default::default() }, "Translate, rotate and scale anything: a mesh, primitives or a clip"),
            (NodeType::EditPoly { ops: vec![], pending: Default::default(), edit: None, auto_collapse: false }, "Polygon modelling in one node"),
            (NodeType::WrapLandmarks { settings: Default::default() }, "Pairs of points, a point of the Base and its place on the Scan, for Align Scan and Wrap: found by shape, or set and corrected in the Viewer, the two side by side"),
            (NodeType::AlignScan { settings: Default::default() }, "The Scan moved, turned and scaled onto the Base by the landmarks: the Base stays where it is, at its size"),
            (NodeType::Wrap { settings: Default::default() }, "The Base's topology fitted onto the Scan, as R3DS Wrap does, through the landmarks wired in"),
            (NodeType::Normals { context: crate::core::geo::Context::Point, weighting: Default::default(), cusp: 60.0 }, "Normals made from the geometry: smooth per point, hard past an angle per corner, or flat per face; along curves, what ribbons face"),
            (NodeType::Tangents { context: crate::core::geo::Context::Point, from: Default::default(), uv: String::new(), bitangents: false }, "Tangents made from the geometry: along U of the texture coordinates (or the edges) on meshes, along curves"),
            (NodeType::merge(), "Any number of inputs as one: primitives side by side, or one mesh. Wiring the last input adds another"),
            (NodeType::Ice { id: IceGraphId(usize::MAX), name: "ICreationEngine".into(), references: 1, params: Default::default(), snippet: false, groom: false }, "ICE: a graph inside a node, run on every point, face or corner of each primitive"),
            (NodeType::Ice { id: crate::ice::NEW_SNIPPET, name: "ISnippet".into(), references: 1, params: Default::default(), snippet: true, groom: false }, "Code run on every point, face or corner of each primitive, in OSL's syntax with ICE's attributes (@P): one snippet, locked inside (Make ICE Graph gives its nodes). Its reference inputs are what its geometry parameters read"),
        ]),
        (crate::icons::PACKAGE, "Primitives", vec![
            (NodeType::PickPrims { pattern: String::new() }, "Choose primitives for the operators after this one to work on"),
            (NodeType::PrunePrims { pattern: String::new(), keep: false }, "Remove primitives, or keep only some"),
            (NodeType::SetAttribute { rows: vec![] }, "Set values on prims: a primvar for rendering, or a property such as visibility, purpose, kind or active"),
            (NodeType::EditPrimitive { kind: Default::default(), edits: Default::default() }, "Edit prims already in the scene as what they are: a camera's lens, a light's values, any prim's transform. Its form shows the prim's values; what you change overrides them"),
            (NodeType::InteractiveEditSession { steps: vec![] }, "What you do to prims in the Viewer and the Selection bar, kept as steps: switch one off, rename, reorder; Freeze makes them one, Explode puts them in the graph"),
            (NodeType::Reparent { parent: String::new(), mode: Default::default(), keep_world: true }, "Move prims under another prim, with what is below them: those named, or the whole scene"),
            (NodeType::Rename { find: String::new(), replace: String::new(), prefix: String::new(), suffix: String::new() }, "Rename prims: part of the name replaced, a prefix or suffix added"),
            (NodeType::Duplicate { copies: Default::default() }, "Copies of prims beside them, with what is below them, each moved a step further"),
            (NodeType::Collection { name: "$OPNAME".into(), location: crate::core::collections::DEFAULT_LOCATION.into(), includes: vec![], excludes: vec![], explicit_only: false }, "A named set of prims (USD's collections): paths or patterns included and excluded. %name in any Prims Location list takes its members"),
            (NodeType::DeleteAttribute { names: String::new(), context: None }, "Take attributes (primvars) away from the primitives' geometry, by name"),
            (NodeType::RenameAttribute { from: String::new(), to: String::new(), context: None }, "Give attributes (primvars) of the primitives' geometry new names"),
            (NodeType::variant(Default::default()), "Choose variants of the stages' variant sets (Select), or make a variant set, its variants from the inputs (Create)"),
            (NodeType::UnpackPrims, "Merge primitives into one mesh"),
        ]),
        (crate::icons::PALETTE, "Materials", vec![
            (NodeType::Material { surface: Default::default() }, "A UsdPreviewSurface material: colour, roughness, metallic, opacity and textures. Named by the node"),
            (NodeType::materialx(), "A material made from a graph of MaterialX nodes: open_pbr_surface (it starts with one), standard_surface, textures, maths. Double-click it to open its graph. Named by the node"),
            (NodeType::MaterialBinding { library: crate::types::material_library(), inputs: 1, bindings: vec![], options: vec![] }, "Put materials in the scene and bind them: each Prims Location row binds the material input of its number"),
        ]),
        (crate::icons::LIGHTBULB, "Lights", vec![
            (NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Dome)), "Light from every direction, from an environment image (an HDR): the sky and everything around"),
            (NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Rect)), "A rectangle that emits from one side, along its -Z: a softbox, a window"),
            (NodeType::light(crate::core::light::Light::point()), "A point: light from one place in every direction (a sphere light treated as a point)"),
            (NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Sphere)), "A sphere that emits from its surface: a bulb"),
            (NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Disk)), "A disk that emits from one side, along its -Z: a spot's lens"),
            (NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Cylinder)), "A cylinder along its X: a tube"),
            (NodeType::light(crate::core::light::Light::new(crate::core::light::LightType::Distant)), "Parallel light from far away, along its -Z: the sun"),
            (NodeType::LightLinker { links: vec![crate::core::light_link::Link::new("", "")] }, "Which prims each light lights and shadows: a table of links, each its lights and prims (paths, patterns or %collections) with Light and Shadow on or off. Prims dropped on it get a link each"),
        ]),
        (crate::icons::PAINT_BRUSH, "Paint", vec![
            (NodeType::paint(), "Values painted on the prims' points in the Viewer, a point attribute per channel: a float (density, weights) or an ID (biomes, variants). Read by ICE, written to USD as primvars"),
        ]),
        (crate::icons::GRAINS, "Groom", vec![
            (NodeType::DrawCurves { settings: Default::default() }, "Curves drawn by hand on a skin in the Viewer, root to tip, lifted off it: quick flow curves to wire into Generate Curves' Guide Curves"),
            (NodeType::GenerateSpines { settings: crate::core::groom::spines_preset() }, "Clump spines grown from the hair coming in, each the blend of the hairs nearest its root, as Generate Curves blends guides: comb, lift or trim them, then wire them into Clump's Clump Curves"),
            (NodeType::GenerateCurves { settings: Default::default() }, "Curves grown on a skin (a mesh): about Count of them, where a painted Density allows, straight along its normals, or shaped by the curves wired into Guide Curves; each keeps its root on the skin"),
            (NodeType::Ice { id: IceGraphId(usize::MAX), name: "InteractiveGroom".into(), references: 1, params: Default::default(), snippet: false, groom: true }, "A groom built as layers on the skin wired in: Generate Curves, Clump, Scraggle and the rest, each on or off, reordered, with guides and clump sub-layers; an ICE graph inside (double-click to open it), its layers its groom nodes"),
            (NodeType::GroomBrushes { session: Default::default() }, "Curves styled by hand in the Viewer: comb, length, cut, smooth, lift and delete, in layers that can be turned off, weighted or frozen; kept by each curve's root, so a change upstream shows through"),
            (NodeType::Scraggle { settings: Default::default() }, "Broad smooth noise on curves: waves and kinks that break up the flow and too-perfect clumps; neighbours bending together or each its own way"),
            (NodeType::Frizz { settings: Default::default() }, "Fine fast jitter along curves, square to them: frizz, static, broken ends; on all curves or a share of them, more towards the tips"),
            (NodeType::Bend { settings: Default::default() }, "Curves curled smoothly towards the skin (or away), each segment turned a little more than the one before, as hair bends under its weight; where along them set by a profile; lengths kept; masked by painted maps, noise or a random share"),
            (NodeType::Collide { settings: Default::default() }, "Hair kept out of its skin, as Houdini's push by VDB: points closer than Offset are pushed out, the rest of the hair following so it bends over the skin, its length kept; masked by painted maps, noise or a random share"),
            (NodeType::Lift { settings: Default::default() }, "Curves turned rigidly about their roots: up towards the skin's normal (stopping upright) or down towards the skin (stopping flat), their lengths kept; masked by painted maps, noise or a random share"),
            (NodeType::Length { settings: Default::default() }, "Curves made longer or shorter: scaled about their roots, or trimmed and extended at their tips; by a multiplier, varied per curve between a min and a max; masked by painted maps, noise or a random share"),
            (NodeType::Clump { settings: Default::default() }, "Hairs pulled together around spines, the curves wired into Clump Curves: tighter towards the tips by a ramp, strays left out, each clump a little different"),
            (NodeType::GroomMask { settings: Default::default() }, "A mask made once and written on the curves by name (mask, say): from painted maps, a noise, a ramp along the curves, a random share; other operators' Masking tabs read it as an Attribute"),
        ]),
        (crate::icons::FILM_SLATE, "Render", vec![
            (NodeType::RenderCommons { scene: Default::default() }, "The RenderSettings prim: camera, resolution, overscan, motion blur, depth of field, purposes; and the RenderProduct, the image file it makes"),
            (NodeType::RenderSettings { renderer: Default::default() }, "A renderer's settings (Arnold, one from your renderers folder, or a Custom one typed in) on the scene's RenderSettings prim, and its standard AOVs as RenderVars"),
            (NodeType::RenderVariables { vars: Default::default() }, "RenderVars (AOVs) of a product: add or override them row by row: name, source, type, format, filter"),
            (NodeType::GeometryRenderSettings { values: Default::default() }, "Renderers' settings per prim, a tab each (Rray, Arnold): subdivision, displacement, visibility… on the prims its Prims Location names. Tick a setting to set it"),
        ]),
        (crate::icons::TERMINAL_WINDOW, "System Commands", vec![
            (NodeType::render_node(), "Render what comes into it (its inputs merged): Imago's renderer to the Render Settings' products, or the scene description written for another command, over its frames. Runs on Local Submit, or from the command line, never on cook"),
            (NodeType::RenderCommand { command: Default::default() }, "Run a command line on the system: husk on the layer the Write USD above writes ({usd}), over the scene's frames. Runs when you press Run, never on cook"),
        ]),
        (crate::icons::MAP_TRIFOLD, "UV", vec![
            (NodeType::UvUnwrap { method: crate::core::uv::UvMethod::Conformal, angle: 66.0, margin: 0.02, axis: 1, tiles: 1 }, "Make texture coordinates"),
            (NodeType::UvTransform { offset: [0.0; 2], rotate: 0.0, scale: [1.0; 2] }, "Translate, rotate and scale the whole UV layout"),
            (NodeType::UvEdit { edits: vec![] }, "Move single UV islands, in the UV Editor"),
        ]),
        (crate::icons::FILM_STRIP, "Animation", vec![
            (NodeType::LocalAnimation { start: 1, end: 48, inherited: serde_json::Value::Null }, "Key the parameters of the operator before it, on frames of its own, from Start to End"),
            (NodeType::MergeAnimation { align: crate::types::AnimAlign::First, match_rate: false, inputs: 2 }, "Inputs as one, each moved in time: to start, end or be centred with input A, or stretched or squeezed to fit"),
            (NodeType::RenameJoints { find: String::new(), replace: String::new(), strip_namespace: true, prefix: String::new() }, "Rename joints by pattern"),
            (NodeType::TrimClip { head: 0, tail: 0 }, "Cut frames from the start and the end"),
            (NodeType::Retime { fps_num: 30, fps_den: 1, mode: RetimeMode::Resample }, "Change the frame rate"),
            (NodeType::SetTimecode { hours: 1, minutes: 0, seconds: 0, frames: 0, drop_frame: false }, "Change where the clip starts"),
            (NodeType::TimeWarp { speed: 1.0, reverse: false }, "Play faster, slower or backwards"),
            (NodeType::BlendClips { blend: 15, align: true }, "One clip, then another, blended"),
            (NodeType::LoopClip { blend: 15 }, "Ease the end into the start, so the clip cycles"),
            (NodeType::MirrorClip, "Swap left and right"),
            (NodeType::SmoothClip { radius: 3, amount: 1.0, translations: true }, "Filter out jitter"),
            (NodeType::InPlace { keep_height: true, to_root: false }, "Hold the hips over their starting point"),
            (NodeType::FloorClip { height: 0.0 }, "Put the lowest point on the floor"),
            (NodeType::PruneJoints { words: "finger, thumb".into() }, "Remove joints and everything below them"),
        ]),
        (crate::icons::PERSON_SIMPLE_RUN, "Mocap", vec![
            (NodeType::SplitSkeleton { picks: vec![SplitPick::Character(0), SplitPick::Character(1)] }, "One output per character in the take"),
            (NodeType::Characterize { picks: vec![] }, "Say which joint is which part of a human, for Body Collide and Retarget"),
            (NodeType::Retarget, "The motion of one skeleton on another"),
            (NodeType::Reach { settings: Default::default() }, "Hands and feet where the motion before the retarget has them, within human limits"),
            (NodeType::HumanLimits { limits: Default::default() }, "A clip something moved, put back within what a human body can do"),
            (NodeType::Capture { falloff: 6.0 }, "Skin weights for a mesh, by proximity to the bones"),
            (NodeType::Skin, "Put a mesh's skin weights on any animation, by joint name"),
            (NodeType::AutoTPose { set_hip_height: false, hip_height: 90.0 }, "A neutral pose, one frame"),
            (NodeType::FixPose { edits: vec![] }, "Correct joints by hand, on every frame"),
            (NodeType::ProxySkin { thickness: 1.0 }, "A body of spheres and cylinders, bound to the skeleton"),
            (NodeType::Ragdoll { settings: Default::default(), view: Default::default(), limits: Default::default() }, "Keep the character out of the set and out of itself, within what a human body can do"),
        ]),
        (crate::icons::BONE, "Rigging", {
            use crate::core::rig::{node::guide, Component, Side};
            vec![
                (guide(Component::Spine, Side::Centre), "Guide locators for a spine: hips, mid, chest; fitted to the mesh"),
                (guide(Component::Neck, Side::Centre), "Guide locators for the neck and the head, on the spine's chest"),
                (guide(Component::Arm, Side::Left), "Guide locators for an arm: clavicle to hand, and the elbow's pole"),
                (guide(Component::Hand, Side::Left), "Guide locators for the fingers and the thumb, on an arm's wrist"),
                (guide(Component::Leg, Side::Left), "Guide locators for a leg: hip to toe, the heel, and the knee's pole"),
                (guide(Component::AnimalLeg, Side::Left), "Guide locators for a four-legged animal's leg: hip, stifle, hock, fetlock, hoof, toe"),
                (guide(Component::Chain, Side::Centre), "Guide locators for a chain of joints along a curve: a tail, a tentacle, an antenna"),
                (guide(Component::Body, Side::Centre), "Guide locators for a machine's frame: a car's body, a hull, a fuselage"),
                (guide(Component::Hinge, Side::Centre), "Guide locators for a hinge: a door, a flap, an aileron, a bucket"),
                (guide(Component::Rotor, Side::Centre), "Guide locators for a rotor, a propeller or a turret: spins, blades pitch"),
                (guide(Component::Piston, Side::Centre), "Guide locators for a piston: a cylinder and its sliding rod"),
                (guide(Component::Wheel, Side::Left), "Guide locators for a wheel: suspension, steering, spin"),
                (guide(Component::Gear, Side::Centre), "Guide locators for a gear; on another gear's centre, it meshes with it"),
                (guide(Component::Tread, Side::Left), "Guide locators for a tank's tread: links round two wheels"),
                (NodeType::BuildSkeleton { settings: Default::default() }, "Joints from guides, named and oriented for Unreal, HumanIK or Maya, with limits"),
                (NodeType::HardBind, "Every point of the mesh to one joint, along the surface"),
                (NodeType::Envelope { edits: vec![] }, "Move where joints' regions meet: slide, tilt, grow"),
                (NodeType::RangeOfMotion { settings: Default::default() }, "Every joint swept within its limits, then whole-body poses"),
                (NodeType::DeltaMush { settings: Default::default() }, "The skinned mesh at the playhead, smoothed, its detail kept"),
                (NodeType::BakeWeights { settings: Default::default(), samples: 120 }, "Smooth weights fitted to the hard skin, mushed over a range of motion"),
                (NodeType::RigidBind { rows: vec![] }, "Each primitive bound whole to one joint: a machine's pieces"),
                (NodeType::RigidSkin, "Bound primitives moved by their joints at the playhead, materials kept"),
                (NodeType::RigProxy, "Simple shapes for a skeleton with no mesh, each bound to its joint"),
            ]
        }),
    ]
}

/// Name for a new node of this type: its label without spaces.
pub fn default_name(t: &NodeType) -> String {
    node_type_label(t).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Width in pixels of the ring around a node. It follows the zoom, but a
/// selected node keeps a ring of at least 3 pixels however far the graph is
/// zoomed out, and at most 6 however far in, so the selection always shows.
pub fn ring_width(zoom: f32, selected: bool) -> f32 {
    if selected {
        (4.0 * zoom).clamp(3.0, 6.0)
    } else {
        2.0 * zoom.max(0.5)
    }
}

fn add_node_menu(ui: &mut egui::Ui, graph: &mut NodeGraphState, cp: egui::Pos2, opened_now: bool) -> bool {
    let mut added = false;
    ui.set_min_width(150.0);
    // Type to find a node: by its name, its category or what it does.
    let search_id = egui::Id::new("scene_add_search");
    let mut search: String = if opened_now {
        String::new()
    } else {
        ui.data(|d| d.get_temp(search_id)).unwrap_or_default()
    };
    let field = ui.add(
        egui::TextEdit::singleline(&mut search)
            .hint_text("Search nodes")
            .desired_width(170.0),
    );
    if opened_now {
        field.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(search_id, search.clone()));
    let words = search.trim().to_lowercase();
    if !words.is_empty() {
        ui.separator();
        // What is found: the operators, Make Compound (an action among
        // Organise's), the library's compounds; each a row, ↓ and ↑ moving
        // through them, Enter taking one.
        let matches = |text: &str| {
            let text = text.to_lowercase();
            words.split_whitespace().all(|w| text.contains(w))
        };
        let mut found: Vec<(String, String, Pick)> = catalog()
            .into_iter()
            .flat_map(|(_, category, nodes)| nodes.into_iter().map(move |(t, hint)| (t, hint, category)))
            .filter(|(t, hint, category)| matches(&format!("{} {} {}", node_type_label(t), category, hint)))
            .map(|(t, hint, category)| {
                (
                    format!("{}  {}   {category}", node_type_icon(&t), node_type_label(&t)),
                    hint.to_string(),
                    Pick::Node(t),
                )
            })
            .collect();
        let selected = graph.selected_nodes.len();
        if matches("make compound organise pack the selected operators") {
            let label = match selected {
                0 => format!("{}  Make Compound   Organise", crate::icons::DIAMOND),
                n => format!("{}  Make Compound ({n} selected)   Organise", crate::icons::DIAMOND),
            };
            found.push((label, MAKE_COMPOUND_HINT.to_string(), Pick::MakeCompound));
        }
        if matches("backdrop organise box group title note") {
            let label = format!("{}  Backdrop   Organise", crate::icons::SQUARE);
            found.push((label, BACKDROP_HINT.to_string(), Pick::Backdrop));
        }
        for f in crate::compounds::library().of_context(crate::compounds::Context::Scene) {
            let d = &f.definition;
            if matches(&format!("{} {} {} compound", d.name, d.category, d.help)) {
                let icon = if d.icon.is_empty() {
                    crate::icons::DIAMOND
                } else {
                    d.icon.as_str()
                };
                found.push((
                    format!("{icon}  {}   Compounds", d.name),
                    d.help.clone(),
                    Pick::Node(instance_of(d)),
                ));
            }
        }
        let (hi, moved, enter) =
            crate::menus::search_keys(ui, egui::Id::new("scene_add_pick"), &words, found.len(), opened_now);
        let mut chosen = if enter && found.get(hi).is_some() {
            Some(hi)
        } else {
            None
        };
        for (k, (label, hint, t)) in found.iter().enumerate() {
            // Make Compound needs operators selected.
            let enabled = !matches!(t, Pick::MakeCompound) || selected > 0;
            let r = ui
                .add_enabled_ui(enabled, |ui| ui.selectable_label(k == hi, label.as_str()))
                .inner
                .on_hover_text(hint.as_str())
                .on_disabled_hover_text("Select the operators to pack first");
            if moved && k == hi {
                r.scroll_to_me(None);
            }
            if r.clicked() {
                chosen = Some(k);
            }
        }
        if found.is_empty() {
            ui.label("No node by that name");
        }
        match chosen.and_then(|k| found.get(k)) {
            Some((_, _, Pick::Node(t))) => {
                let name = match t {
                    NodeType::Compound { definition, .. } => super::node_name(definition),
                    t => default_name(t),
                };
                graph.add_node(name, t.clone(), cp);
                added = true;
            }
            Some((_, _, Pick::MakeCompound)) if selected > 0 => {
                graph.make_compound_request = Some(graph.selected_nodes.clone());
                added = true;
            }
            Some((_, _, Pick::Backdrop)) => {
                graph.add_backdrop(cp);
                added = true;
            }
            _ => {}
        }
        return added;
    }
    ui.separator();
    // Categories look like the items in them: menu rows, not buttons.
    ui.visuals_mut().button_frame = false;
    // The library's scene compounds, by category, where each came from.
    let library = crate::compounds::library();
    let found = library.of_context(crate::compounds::Context::Scene);
    if !found.is_empty() {
        crate::menus::menu(ui, format!("{}  Compounds", crate::icons::DIAMOND), |ui| {
            ui.set_min_width(200.0);
            let mut category: Option<&str> = None;
            for f in found {
                let d = &f.definition;
                if category != Some(d.category.as_str()) {
                    category = Some(d.category.as_str());
                    if !d.category.is_empty() {
                        ui.label(egui::RichText::new(&d.category).small().strong());
                    }
                }
                let icon = if d.icon.is_empty() {
                    crate::icons::DIAMOND
                } else {
                    d.icon.as_str()
                };
                let hint = format!(
                    "{}\n{} (v{}), {}",
                    d.help,
                    f.path.display(),
                    d.version,
                    f.source.label()
                );
                if ui
                    .button(format!("{icon}  {}", d.name))
                    .on_hover_text(hint.trim())
                    .clicked()
                {
                    graph.add_node(super::node_name(&d.name), instance_of(d), cp);
                    added = true;
                    ui.close();
                }
            }
        });
    }
    for (icon, category, nodes) in catalog() {
        crate::menus::menu(ui, format!("{icon}  {category}"), |ui| {
            ui.set_min_width(170.0);
            for (t, hint) in nodes {
                let label = format!("{}  {}", node_type_icon(&t), node_type_label(&t));
                if ui.button(label).on_hover_text(hint).clicked() {
                    let name = default_name(&t);
                    graph.add_node(name, t, cp);
                    added = true;
                    // Closes the category's menu. The Tab menu around it is
                    // an area of its own, closed by the caller on `added`.
                    ui.close();
                }
            }
            if category == "Organise" {
                let backdrop = ui
                    .button(format!("{}  Backdrop", crate::icons::SQUARE))
                    .on_hover_text(BACKDROP_HINT)
                    .clicked();
                if backdrop {
                    graph.add_backdrop(cp);
                }
                if backdrop || make_compound_item(ui, graph) {
                    added = true;
                    ui.close();
                }
            }
        });
    }
    added
}

/// What the Tab menu's search found: an operator, or one of Organise's actions.
enum Pick {
    Node(NodeType),
    MakeCompound,
    Backdrop,
}

/// What Backdrop does, for its tooltip.
const BACKDROP_HINT: &str = "A titled, coloured box around the selected operators (or here), to group them and say what they do. Select it to edit its title, description and colour";

/// What Make Compound does, for its tooltip.
const MAKE_COMPOUND_HINT: &str = "Pack the selected operators into a compound, in their place: the wires crossing the selection become its ports. It is editable; Save as Definition in its parameters writes it to the library";

/// A locked instance of a library definition, as the add menu places it.
pub(crate) fn instance_of(d: &crate::compounds::Definition) -> NodeType {
    NodeType::Compound {
        definition: d.name.clone(),
        version: d.version,
        hash: d.hash(),
        inputs: d.inputs.iter().map(|p| p.name.clone()).collect(),
        outputs: d.outputs.iter().map(|p| p.name.clone()).collect(),
        values: Default::default(),
        editable: None,
    }
}

/// Make Compound, an action among Organise's operators: it packs the
/// selected ones into a compound. Returns whether it was taken.
fn make_compound_item(ui: &mut egui::Ui, graph: &mut NodeGraphState) -> bool {
    let picked: Vec<NodeId> = graph.selected_nodes.clone();
    let label = match picked.len() {
        0 => format!("{}  Make Compound", crate::icons::DIAMOND),
        n => format!("{}  Make Compound ({n} selected)", crate::icons::DIAMOND),
    };
    let r = ui
        .add_enabled(!picked.is_empty(), egui::Button::new(label))
        .on_hover_text(MAKE_COMPOUND_HINT)
        .on_disabled_hover_text("Select the operators to pack first");
    if r.clicked() {
        graph.make_compound_request = Some(picked);
        return true;
    }
    false
}

// BEZIER HELPERS

#[allow(dead_code)]
/// Where the graph asks for an operator's Parameters window: (the
/// operator, the level of the graph it is in, where it was double-clicked).
pub fn float_request_id() -> egui::Id {
    egui::Id::new("float_parameters_request")
}

/// An Interactive Groom whose Interactive Session window is asked for (its
/// Parameters' button): the operator, its graph level, where.
pub fn session_request_id() -> egui::Id {
    egui::Id::new("float_session_request")
}

/// A node inside an ICE or MaterialX graph, double-clicked for its
/// Parameters window: its graph and itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InnerNode {
    Ice(crate::types::IceGraphId, crate::types::NodeId),
    MaterialX(crate::types::NodeId, u32),
}

/// Where an ICE or MaterialX graph asks for a node's Parameters window:
/// (the node, where it was double-clicked).
pub fn inner_float_request_id() -> egui::Id {
    egui::Id::new("float_inner_parameters_request")
}

/// Whether a double-click on a node opens its Parameters window, and whether
/// it goes inside (`inside`: the node has a graph in it), as File > Settings
/// > General says.
pub fn double_click_does(inside: bool) -> (bool, bool) {
    use crate::settings::DoubleClick;
    match crate::settings::double_click() {
        DoubleClick::GoInside => (false, inside),
        DoubleClick::Both => (!inside, inside),
        DoubleClick::Window => (true, false),
    }
}

/// A Load Image's preview under its name, and its file, size and colour
/// space under that.
#[allow(clippy::too_many_arguments)]
fn draw_loader(
    ui: &egui::Ui,
    painter: &egui::Painter,
    graph: &NodeGraphState,
    rect: egui::Rect,
    zoom: f32,
    path: &str,
    colour: &str,
    ink: egui::Color32,
    ink_dim: egui::Color32,
) {
    let (pw, ph) = (super::thumbs::SIDE.0 as f32, super::thumbs::SIDE.1 as f32);
    let well = egui::Rect::from_min_size(
        rect.min + egui::vec2((LOADER.0 - pw) * 0.5, 34.0) * zoom,
        egui::vec2(pw, ph) * zoom,
    );
    painter.rect_filled(well, 2.0 * zoom, egui::Color32::from_rgb(40, 40, 40));
    let file = crate::core::image_file::path_at(path, graph.frame().round() as i64);
    let space = crate::core::image_file::colour_space(colour, &file);
    let shown = (!path.trim().is_empty())
        .then(|| super::thumbs::get(ui.ctx(), &file, &space))
        .flatten();
    let mut size = None;
    if let Some((tex, s)) = &shown {
        let [tw, th] = tex.size().map(|v| v as f32);
        let k = (pw / tw).min(ph / th);
        let fit = egui::Rect::from_center_size(well.center(), egui::vec2(tw * k, th * k) * zoom);
        painter.image(
            tex.id(),
            fit,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        size = Some(*s);
    }
    let name = std::path::Path::new(path)
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| "No file".into());
    let clip = painter.with_clip_rect(painter.clip_rect().intersect(rect.shrink(8.0 * zoom)));
    clip.text(
        egui::pos2(well.min.x, well.max.y + 9.0 * zoom),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(9.5 * zoom),
        ink,
    );
    let space_name = if space.is_empty() {
        crate::colour::Colour::get().rendering()
    } else {
        space
    };
    let info = match size {
        Some((w, h)) => format!("{w} × {h} · {space_name}"),
        None => space_name,
    };
    clip.text(
        egui::pos2(well.min.x, well.max.y + 21.0 * zoom),
        egui::Align2::LEFT_CENTER,
        info,
        egui::FontId::proportional(9.0 * zoom),
        ink_dim,
    );
}

pub fn draw_wire(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, hovered: bool, selected: bool) {
    draw_wire_to(painter, from, to, (false, 0.0), hovered, selected);
}

/// The curve's handles: down out of an output below the node or right out of
/// one on its right side, and down into an input on top, right into one on
/// the left side, left into one on the right (a mask). `side`: (the output is
/// on the side, the way into the input: `input_dir`).
fn handles(from: egui::Pos2, to: egui::Pos2, side: (bool, f32)) -> (egui::Pos2, egui::Pos2) {
    let off = (to.y - from.y).abs().max(60.0) * 0.5;
    // Side ports reach across as left-to-right wires do (`graph_ports::wire_h`):
    // further when far apart up or down, not a kinked diagonal.
    let across = crate::graph_ports::across(from, to);
    let c1 = if side.0 {
        egui::pos2(from.x + across, from.y)
    } else {
        egui::pos2(from.x, from.y + off)
    };
    let c2 = if side.1 != 0.0 {
        egui::pos2(to.x + side.1 * across, to.y)
    } else {
        egui::pos2(to.x, to.y - off)
    };
    (c1, c2)
}

/// A wire between an output and an input, either of them on a side.
pub fn draw_wire_to(
    painter: &egui::Painter,
    from: egui::Pos2,
    to: egui::Pos2,
    side: (bool, f32),
    hovered: bool,
    selected: bool,
) {
    let (c1, c2) = handles(from, to, side);
    let pts: Vec<egui::Pos2> = (0..=20).map(|i| bezier(from, c1, c2, to, i as f32 / 20.0)).collect();
    let (width, color) = if selected {
        (3.5, egui::Color32::from_rgb(220, 120, 80))
    } else if hovered {
        (3.5, xsi::WIRE_HOV())
    } else {
        (2.0, xsi::WIRE())
    };
    painter.add(egui::Shape::line(pts, egui::Stroke::new(width, color)));
}

/// The wire from `from` to `to` as points, as `draw_wire_to` draws it.
fn wire_points(from: egui::Pos2, to: egui::Pos2, side: (bool, f32)) -> Vec<egui::Pos2> {
    let (c1, c2) = handles(from, to, side);
    (0..=24).map(|i| bezier(from, c1, c2, to, i as f32 / 24.0)).collect()
}

/// Whether the wire from `from` to `to` passes through `r`.
fn crosses_rect(r: egui::Rect, from: egui::Pos2, to: egui::Pos2, side: (bool, f32)) -> bool {
    let (c1, c2) = handles(from, to, side);
    (0..=40).any(|i| r.contains(bezier(from, c1, c2, to, i as f32 / 40.0)))
}

fn is_near_bezier(p: egui::Pos2, from: egui::Pos2, to: egui::Pos2, side: (bool, f32), thresh: f32) -> bool {
    let (c1, c2) = handles(from, to, side);
    (0..=20).any(|i| {
        let q = bezier(from, c1, c2, to, i as f32 / 20.0);
        ((q.x - p.x).powi(2) + (q.y - p.y).powi(2)).sqrt() < thresh
    })
}

fn bezier(p0: egui::Pos2, p1: egui::Pos2, p2: egui::Pos2, p3: egui::Pos2, t: f32) -> egui::Pos2 {
    let mt = 1.0 - t;
    egui::pos2(
        mt * mt * mt * p0.x + 3.0 * mt * mt * t * p1.x + 3.0 * mt * t * t * p2.x + t * t * t * p3.x,
        mt * mt * mt * p0.y + 3.0 * mt * mt * t * p1.y + 3.0 * mt * t * t * p2.y + t * t * t * p3.y,
    )
}
// NODE INFORMATION (middle button held on a node)

/// Lines describing what one output of a node puts out.
pub fn output_info(r: &Option<crate::types::EvalResult>) -> Vec<String> {
    use crate::types::EvalResult;
    match r {
        None => vec!["Nothing".into()],
        Some(EvalResult::Single(m)) => vec![format!(
            "One mesh: {} points, {} triangles",
            m.vertices.len(),
            m.indices.len() / 3
        )],
        Some(EvalResult::Named(prims)) => {
            let copies: usize = prims.iter().map(|p| p.place.copies().max(1)).sum();
            let points: usize = prims
                .iter()
                .map(|p| p.mesh.vertices.len() * p.place.copies().max(1))
                .sum();
            let tris: usize = prims
                .iter()
                .map(|p| p.mesh.indices.len() / 3 * p.place.copies().max(1))
                .sum();
            let cameras = prims.iter().filter(|p| p.camera.is_some()).count();
            let renders = prims.iter().filter(|p| p.render.is_some()).count();
            let mut mats: Vec<&str> = prims.iter().filter_map(|p| p.material.as_deref()).collect();
            mats.sort();
            mats.dedup();
            let mut out = vec![format!(
                "{} primitive{}{}",
                prims.len(),
                if prims.len() == 1 { "" } else { "s" },
                if copies != prims.len() {
                    format!(", {copies} copies drawn")
                } else {
                    String::new()
                }
            )];
            out.push(format!("{points} points, {tris} triangles"));
            if !mats.is_empty() {
                out.push(format!(
                    "{} material{}",
                    mats.len(),
                    if mats.len() == 1 { "" } else { "s" }
                ));
            }
            if cameras > 0 {
                out.push(format!("{cameras} camera{}", if cameras == 1 { "" } else { "s" }));
            }
            if renders > 0 {
                out.push(format!("{renders} render prim{}", if renders == 1 { "" } else { "s" }));
            }
            if let Some(p) = prims.first() {
                out.push(format!("First: {}", p.path));
            }
            out
        }
        Some(EvalResult::Anim(c)) => {
            let mut out = vec![format!(
                "Clip: {} joints, {} frames at {}/{} fps",
                c.joints.len(),
                c.frames,
                c.rate.num,
                c.rate.den
            )];
            out.push(format!("{:.2} s, from frame {}", c.duration_seconds(), c.start_frame));
            if let Some(k) = &c.skin {
                out.push(format!("Skinned mesh: {} points", k.positions.len()));
            }
            out
        }
        Some(EvalResult::Material(m)) => vec![format!("Material {}", m.name)],
        Some(EvalResult::Image(img, space)) => vec![format!(
            "Image {} × {}, {} channels, {}",
            img.width,
            img.height,
            img.channels.len(),
            if space.is_empty() {
                "rendering space"
            } else {
                space.as_str()
            }
        )],
    }
}

/// While the middle button is held on a node: a panel beside it with its type,
/// its flags, what is wired in, what each output puts out and how long it last
/// took to cook. Its outputs are cooked if they are not yet.
pub fn info_popup(
    ctx: &egui::Context,
    graph: &NodeGraphState,
    canvas: egui::Rect,
    eval_subnet: &impl Fn(
        crate::types::IceGraphId,
        &crate::core::geo::Geo,
        &[crate::ice::Reference],
    ) -> crate::core::geo::Geo,
) {
    let Some(id) = graph.info_node else { return };
    let Some(node) = graph.nodes.iter().find(|n| n.id == id) else {
        return;
    };
    let (pan, zoom) = (graph.pan_offset, graph.zoom);
    let right = canvas.min
        + egui::vec2(
            (node.position.x + node_width(node)) * zoom + pan.x + 10.0,
            node.position.y * zoom + pan.y,
        );
    egui::Area::new(egui::Id::new("node_info"))
        .order(egui::Order::Tooltip)
        .fixed_pos(right)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(320.0);
                ui.label(egui::RichText::new(&node.name).strong());
                ui.label(egui::RichText::new(node_type_label(&node.node_type)).weak());
                let mut flags = vec![];
                if graph.view_flag == Some(id) {
                    flags.push("viewed");
                }
                if node.bypassed {
                    flags.push("bypassed");
                }
                if node.frozen {
                    flags.push("frozen");
                }
                if node.ghost {
                    flags.push("ghosted");
                }
                if !flags.is_empty() {
                    ui.label(flags.join(", "));
                }
                ui.separator();
                for (i, inp) in node.inputs.iter().enumerate() {
                    let from = inp
                        .connected_output
                        .and_then(|(src, out)| graph.nodes.iter().find(|n| n.id == src).map(|n| (n, out)))
                        .map(|(n, out)| {
                            if n.outputs.len() > 1 {
                                format!(
                                    "{}.{}",
                                    n.name,
                                    n.outputs.get(out).map(|o| o.name.as_str()).unwrap_or("?")
                                )
                            } else {
                                n.name.clone()
                            }
                        });
                    if from.is_some() || i == 0 {
                        ui.label(format!(
                            "In {}: {}",
                            inp.name,
                            from.unwrap_or_else(|| "not wired".into())
                        ));
                    }
                }
                for (k, out) in node.outputs.iter().enumerate() {
                    let r = graph.eval_node_out(id, k, &mut Default::default(), eval_subnet);
                    ui.label(egui::RichText::new(format!("Out {}", out.name)).strong());
                    for line in output_info(&r) {
                        ui.label(line);
                    }
                }
                if let Some(ms) = graph.cook_times.get(id) {
                    ui.separator();
                    ui.label(egui::RichText::new(format!("Last cooked in {ms:.1} ms (its own work)")).weak());
                }
            });
        });
}

#[cfg(test)]
mod wheel_tests {
    use super::*;

    /// The wheel zooms the graph with the pointer over a node, as over the
    /// empty canvas: the node takes the hover, not the wheel.
    #[test]
    fn the_wheel_zooms_over_a_node_too() {
        let ctx = egui::Context::default();
        crate::icons::install(&ctx);
        let mut g = NodeGraphState::default();
        g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(100.0, 100.0));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        // A frame drawn: where the node is on screen.
        let frame = |g: &mut NodeGraphState, events: Vec<egui::Event>| {
            let mut node = egui::Rect::NOTHING;
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                let at = ui.max_rect().min;
                draw_node_graph(ui, g);
                let n = &g.nodes[0];
                node = egui::Rect::from_min_size(
                    at + (n.position.to_vec2() * g.zoom + g.pan_offset),
                    egui::vec2(node_width(n), node_height(n)) * g.zoom,
                );
            })
            .drop_without_applying_deltas();
            node
        };
        let over = frame(&mut g, vec![]).center();
        frame(&mut g, vec![egui::Event::PointerMoved(over)]);
        assert_eq!(g.zoom, 1.0);
        frame(
            &mut g,
            vec![
                egui::Event::PointerMoved(over),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 120.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        for _ in 0..10 {
            frame(&mut g, vec![egui::Event::PointerMoved(over)]);
        }
        assert!(g.zoom > 1.0, "zoomed in over the node: {}", g.zoom);
    }
}

#[cfg(test)]
mod view_drop {
    use super::*;

    /// Let go of over a viewer, or thrown at one from outside the graph;
    /// never inside the graph, nor thrown too slowly or away from it.
    #[test]
    fn a_node_is_aimed_at_a_viewer() {
        let graph = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(500.0, 500.0));
        let viewer = egui::Rect::from_min_max(egui::pos2(600.0, 0.0), egui::pos2(1200.0, 500.0));
        let targets = [viewer];
        let still = egui::Vec2::ZERO;
        assert_eq!(
            aimed_at(egui::pos2(800.0, 200.0), still, graph, &targets),
            Some(viewer),
            "over it"
        );
        assert_eq!(
            aimed_at(egui::pos2(300.0, 200.0), egui::vec2(5000.0, 0.0), graph, &targets),
            None,
            "inside the graph"
        );
        // Just past the graph's edge, flicked towards the viewer
        let edge = egui::pos2(520.0, 200.0);
        assert_eq!(
            aimed_at(edge, egui::vec2(3000.0, 100.0), graph, &targets),
            Some(viewer),
            "thrown at it"
        );
        assert_eq!(
            aimed_at(edge, egui::vec2(300.0, 0.0), graph, &targets),
            None,
            "too slow"
        );
        assert_eq!(
            aimed_at(edge, egui::vec2(0.0, 3000.0), graph, &targets),
            None,
            "away from it"
        );
    }
}
