//! Interactive Groom's panel: its ICE graph's groom shown as a layer tree, as
//! Interactive Groom (Layers)' was. Each line is a node of the graph: the
//! layers the nodes wired into the Execution Ports, in order; under
//! Generate Curves and Clump, the nodes feeding their Guides and Spines
//! (guides and clump sub-layers), source first. The tree edits the graph:
//! the eye turns a groom node on or off, up and down reorder the ports, Add
//! Layer adds a node and wires it, the bin takes one out. Selecting a line
//! selects its node in the graph, and its parameters show below.

use crate::core::groom_ice::{kinds, GroomOp};
use crate::ice::IceGraph;
use crate::icons;
use crate::types::IceGraphNodeType;
use crate::types::{NodeId, NodeType};

use super::groom_stack::ink;

const ROW: f32 = 22.0;
const INDENT: f32 = 18.0;
const TAB: f32 = 30.0;
const SHOWN: usize = 5;

/// A line of the tree.
struct Line {
    node: NodeId,
    /// 0: a layer; 1: a sub-layer of `of` (feeding its socket `socket`).
    depth: u8,
    of: Option<NodeId>,
    last: bool,
}

enum Ask {
    Select(NodeId),
    Toggle(NodeId),
    Shift(NodeId, bool),
    /// A layer dragged to a place among the layers.
    MoveTo(NodeId, usize),
    Delete(NodeId),
    /// A sub-layer for the node's Guides or Spines; for Guides, grown (a
    /// Generate Curves) or by hand (a Groom Brushes).
    AddSub(NodeId, bool),
    Add(NodeType, &'static str),
    Deselect,
}

fn root(g: &IceGraph) -> Option<NodeId> {
    g.root()
}

/// The nodes wired into the Execution Ports, in order.
fn layers(g: &IceGraph) -> Vec<(NodeId, usize)> {
    let Some(r) = root(g).and_then(|r| g.nodes.iter().find(|n| n.id == r)) else {
        return vec![];
    };
    r.inputs.iter().filter_map(|i| i.connected_output).collect()
}

fn node(g: &IceGraph, id: NodeId) -> Option<&crate::ice::IceGraphNode> {
    g.nodes.iter().find(|n| n.id == id)
}

fn socket(g: &IceGraph, id: NodeId, name: &str) -> Option<usize> {
    node(g, id)?.inputs.iter().position(|i| i.name == name)
}

fn wired(g: &IceGraph, id: NodeId, name: &str) -> Option<NodeId> {
    let k = socket(g, id, name)?;
    node(g, id)?.inputs[k].connected_output.map(|(n, _)| n)
}

/// The sub-layer socket a layer has: Generate Curves' Guides, Clump's Spines.
fn sub_socket(g: &IceGraph, id: NodeId) -> Option<&'static str> {
    match &node(g, id)?.node_type {
        IceGraphNodeType::Groom { op, .. } => match &*op.0 {
            NodeType::GenerateCurves { .. } => Some("Guides"),
            NodeType::Clump { .. } => Some("Spines"),
            _ => None,
        },
        _ => None,
    }
}

/// The chain feeding `id`'s socket `name`: the node wired there, the one
/// wired into its Strands, and so on; source first.
fn chain(g: &IceGraph, id: NodeId, name: &str) -> Vec<NodeId> {
    let mut out = vec![];
    let mut at = wired(g, id, name);
    while let Some(n) = at {
        if out.contains(&n) || out.len() > 64 {
            break;
        }
        out.push(n);
        at = wired(g, n, "Strands");
    }
    out.reverse();
    out
}

fn lines(g: &IceGraph) -> Vec<Line> {
    let mut out = vec![];
    for (id, _) in layers(g) {
        out.push(Line {
            node: id,
            depth: 0,
            of: None,
            last: false,
        });
        if let Some(sock) = sub_socket(g, id) {
            let subs = chain(g, id, sock);
            let n = subs.len();
            for (k, s) in subs.into_iter().enumerate() {
                out.push(Line {
                    node: s,
                    depth: 1,
                    of: Some(id),
                    last: k + 1 == n,
                });
            }
        }
    }
    out
}

/// The ports wired as `list`, in that order, one free after.
fn set_ports(g: &mut IceGraph, list: &[(NodeId, usize)]) {
    let Some(r) = root(g) else {
        return;
    };
    let old: Vec<_> = g.connections.iter().filter(|c| c.to_node == r).map(|c| c.id).collect();
    for c in old {
        g.remove_connection(c);
    }
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == r) {
        n.inputs = vec![crate::ice::execute_port(1)];
    }
    for (k, (from, out)) in list.iter().enumerate() {
        g.add_connection(*from, *out, r, k);
    }
}

/// What feeds `sub` and what it feeds, in its chain under `of`: the node
/// wired into its Strands, and the input (node, socket) its Strands go to.
fn around(g: &IceGraph, sub: NodeId) -> (Option<(NodeId, usize)>, Option<(NodeId, usize)>) {
    let before = socket(g, sub, "Strands").and_then(|k| node(g, sub)?.inputs[k].connected_output);
    let after = g
        .connections
        .iter()
        .find(|c| c.from_node == sub && c.from_output == 1)
        .map(|c| (c.to_node, c.to_input));
    (before, after)
}

fn add_groom(g: &mut IceGraph, op: NodeType, label: &str, at: egui::Pos2) -> NodeId {
    g.add_node(
        label.replace(' ', ""),
        IceGraphNodeType::Groom {
            op: GroomOp(Box::new(op)),
            on: true,
        },
        at,
    )
}

/// Where a new node goes on the canvas: below the others.
fn spot(g: &IceGraph, depth: u8) -> egui::Pos2 {
    let low = g.nodes.iter().map(|n| n.position.y).fold(0.0f32, f32::max);
    egui::pos2(40.0 + depth as f32 * 240.0, low + 90.0)
}

/// The toolbar's families: what a groom operator does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Make,
    Shape,
    Utility,
}

/// A groom operator's family in the toolbar; None for those not on it.
fn family(op: &NodeType) -> Option<Family> {
    Some(match op {
        NodeType::GenerateCurves { .. } | NodeType::GroomBrushes { .. } => Family::Make,
        NodeType::Clump { .. }
        | NodeType::Scraggle { .. }
        | NodeType::Frizz { .. }
        | NodeType::Lift { .. }
        | NodeType::Bend { .. }
        | NodeType::Length { .. } => Family::Shape,
        NodeType::Collide { .. } | NodeType::GroomMask { .. } => Family::Utility,
        _ => return None,
    })
}

/// A family's button fill, rim and icon colour: the groom grey green for
/// those that make curves, a blue grey for those that shape them, a sand
/// for utilities.
fn family_colours(f: Family) -> (egui::Color32, egui::Color32, egui::Color32) {
    use egui::Color32 as C;
    match f {
        Family::Make => (
            C::from_rgb(0x7F, 0x94, 0x83),
            C::from_rgb(0x4E, 0x61, 0x53),
            C::from_rgb(0x14, 0x20, 0x1A),
        ),
        Family::Shape => (
            C::from_rgb(0x8C, 0x9A, 0xB0),
            C::from_rgb(0x56, 0x63, 0x7A),
            C::from_rgb(0x15, 0x1B, 0x26),
        ),
        Family::Utility => (
            C::from_rgb(0xB0, 0x9A, 0x7F),
            C::from_rgb(0x77, 0x63, 0x4B),
            C::from_rgb(0x24, 0x1B, 0x10),
        ),
    }
}

/// The layer tree with its toolbar, `under` (the caller's buttons) beneath
/// it, then the selected layer's parameters.
pub fn rows(ui: &mut egui::Ui, g: &mut IceGraph, under: impl FnOnce(&mut egui::Ui)) {
    let mut ask = None;
    let selected = g.selected_node;
    // Toolbar: a button per groom operator, coloured by what it does
    // (makes curves, shapes them, utilities), adding it after the selected
    // layer; then up, down and delete. Generate Spines comes from a clump
    // button.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let mut last = None;
        for (op, _) in crate::core::groom_ice::kinds() {
            let Some(family) = family(&op) else { continue };
            if last.is_some_and(|f| f != family) {
                ui.separator();
            }
            last = Some(family);
            let (fill, rim, ink) = family_colours(family);
            let label = crate::types::node_type_label(&op);
            let b = egui::Button::new(
                egui::RichText::new(crate::types::node_type_icon(&op))
                    .size(17.0)
                    .color(ink),
            )
            .min_size(egui::vec2(30.0, 30.0))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, rim))
            .corner_radius(6.0);
            if ui.add(b).on_hover_text(label.clone()).clicked() {
                ask = Some(Ask::Add(op, label));
            }
        }
    });
    // The edit buttons on a line of their own, under a rule, at the right.
    ui.add_space(4.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let some = selected.is_some_and(|s| lines(g).iter().any(|l| l.node == s));
            let small = |t: &str| {
                egui::Button::new(egui::RichText::new(t).size(11.0))
                    .min_size(egui::vec2(18.0, 18.0))
                    .corner_radius(4.0)
            };
            if ui
                .add_enabled(some, small(icons::TRASH))
                .on_hover_text("Delete the selected layer's node")
                .clicked()
            {
                ask = selected.map(Ask::Delete);
            }
            if ui
                .add_enabled(some, small(icons::ARROW_DOWN))
                .on_hover_text("Move the selected layer down: it runs later")
                .clicked()
            {
                ask = selected.map(|s| Ask::Shift(s, false));
            }
            if ui
                .add_enabled(some, small(icons::ARROW_UP))
                .on_hover_text("Move the selected layer up: it runs earlier")
                .clicked()
            {
                ask = selected.map(|s| Ask::Shift(s, true));
            }
        });
    });
    ui.add_space(2.0);
    let all = lines(g);
    let (bg, hover, plain) = ink(ui);
    let v = ui.visuals().clone();
    egui::Frame::new()
        .fill(bg)
        .stroke(v.widgets.noninteractive.bg_stroke)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                let weak = plain.gamma_multiply(0.6);
                ui.label(egui::RichText::new(icons::EYE).color(weak));
                ui.add_space(INDENT);
                ui.label(egui::RichText::new("Name").color(weak));
            });
            ui.separator();
            // Layers' rows, for a drag to drop among.
            let mut tops: Vec<(NodeId, egui::Rect)> = vec![];
            let mut dragged: Option<NodeId> = None;
            let mut dropped = false;
            for l in &all {
                let Some(n) = node(g, l.node) else { continue };
                let sense = if l.depth == 0 { egui::Sense::click_and_drag() } else { egui::Sense::click() };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), sense);
                if l.depth == 0 {
                    tops.push((l.node, rect));
                    if resp.dragged() {
                        dragged = Some(l.node);
                    }
                    if resp.drag_stopped() {
                        dragged = Some(l.node);
                        dropped = true;
                    }
                }
                let sel = selected == Some(l.node);
                if sel {
                    ui.painter().rect_filled(rect, 2.0, v.selection.bg_fill);
                } else if resp.hovered() {
                    ui.painter().rect_filled(rect, 2.0, hover);
                }
                if resp.clicked() {
                    ask = Some(Ask::Select(l.node));
                }
                let text = if sel { v.selection.stroke.color } else { plain };
                let (groom, on) = match &n.node_type {
                    IceGraphNodeType::Groom { on, .. } => (true, *on),
                    _ => (false, true),
                };
                let dim = if on { text } else { text.gamma_multiply(0.4) };
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(egui::vec2(4.0, 0.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let ui = &mut child;
                let eye = if on { icons::EYE } else { icons::EYE_SLASH };
                if ui.add_enabled(groom, egui::Button::new(egui::RichText::new(eye).color(dim)).frame(false)).on_hover_text("Shown: the layer runs. Hidden: the groom passes by it").clicked() {
                    ask = Some(Ask::Toggle(l.node));
                }
                let x = ui.cursor().min.x;
                if l.depth > 0 {
                    let stroke = egui::Stroke::new(1.0, text.gamma_multiply(0.45));
                    let mid = x + INDENT + 12.0;
                    let bottom = if l.last { rect.center().y } else { rect.bottom() };
                    ui.painter().line_segment([egui::pos2(mid, rect.top()), egui::pos2(mid, bottom)], stroke);
                    ui.painter().line_segment([egui::pos2(mid, rect.center().y), egui::pos2(mid + TAB - 14.0, rect.center().y)], stroke);
                    ui.add_space(INDENT + TAB);
                } else {
                    ui.add_space(INDENT + 4.0);
                }
                let icon = crate::types::subnet_node_icon(&n.node_type);
                let mut label = egui::RichText::new(format!("{icon}  {}", n.name)).color(dim);
                if !groom {
                    label = label.italics();
                }
                ui.add(egui::Label::new(label).selectable(false).sense(egui::Sense::empty()));
                if l.depth == 0 {
                    if let Some(sock) = sub_socket(g, l.node) {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // One look on every line, selected or not: a
                            // small dark button, its menu the two ways to
                            // make the sub-layer.
                            let (word, tip, grown, grown_tip) = match sock {
                                "Guides" => (
                                    "guides",
                                    "Add a guides layer feeding this one's Guides: drawn by hand (Groom Brushes) or grown (Generate Curves). Add Lift, Bend or Scraggle after it to shape them",
                                    "Generate Curves",
                                    "Guides grown: a few curves where this layer's Density lets hair grow, its Length and Points copied over. Comb them with a Groom Brushes after it",
                                ),
                                _ => (
                                    "clump",
                                    "Add a clump layer feeding this one's Spines: grown from the hair (Generate Spines) or drawn by hand (Groom Brushes). Add Lift, Scraggle or Length after it to change them",
                                    "Generate Spines",
                                    "Spines grown from the hair: the spines this Clump would grow, by its Count, Density and Seed",
                                ),
                            };
                            let resp = ui
                                .add(
                                    egui::Button::new(egui::RichText::new(format!("{} {word}", icons::TREE_STRUCTURE)).small().color(plain))
                                        .fill(bg)
                                        .stroke(egui::Stroke::new(1.0, plain.gamma_multiply(0.35))),
                                )
                                .on_hover_text(tip);
                            egui::Popup::menu(&resp).show(|ui| {
                                if ui
                                    .button("Groom Brushes")
                                    .on_hover_text("By hand, from nothing: select it and Plant or Draw curves on the skin in the Viewer, then comb them")
                                    .clicked()
                                {
                                    ask = Some(Ask::AddSub(l.node, false));
                                    ui.close();
                                }
                                if ui.button(grown).on_hover_text(grown_tip).clicked() {
                                    ask = Some(Ask::AddSub(l.node, true));
                                    ui.close();
                                }
                            });
                        });
                    }
                }
            }
            // Dragging a layer: where it would go marked; let go, it goes there.
            if let (Some(id), Some(at)) = (dragged, ui.ctx().pointer_latest_pos()) {
                let place = tops.iter().filter(|(_, r)| at.y > r.center().y).count();
                let y = match tops.get(place) {
                    Some((_, r)) => r.top(),
                    None => tops.last().map_or(at.y, |(_, r)| r.bottom()),
                };
                let x = tops.first().map_or(at.x..=at.x, |(_, r)| r.left()..=r.right());
                ui.painter().hline(x, y, egui::Stroke::new(2.0, v.selection.stroke.color));
                if dropped {
                    let from = tops.iter().position(|(n, _)| *n == id).unwrap_or(0);
                    let to = if place > from { place - 1 } else { place };
                    if to != from {
                        ask = Some(Ask::MoveTo(id, to));
                    }
                }
            }
            let rest = (SHOWN.saturating_sub(all.len()) as f32 * ROW).max(ROW * 0.5);
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), rest), egui::Sense::click());
            if all.is_empty() {
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No layers yet: Generate Curves first (the green button above)", egui::FontId::proportional(13.0), plain.gamma_multiply(0.6));
            }
            if resp.clicked() {
                ask = Some(Ask::Deselect);
            }
            // Delete or Backspace over the tree: the selected layer deleted.
            if ui.ui_contains_pointer()
                && !ui.ctx().egui_wants_keyboard_input()
                && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
            {
                if let Some(s) = selected.filter(|s| all.iter().any(|l| l.node == *s)) {
                    ask = Some(Ask::Delete(s));
                }
            }
        });
    // A layer added or taken out: the graph laid out again, framed.
    let reshaped = matches!(ask, Some(Ask::Add(..) | Ask::AddSub(..) | Ask::Delete(..)));
    act(g, &all, ask);
    if reshaped {
        crate::ice::ui::tidy(ui.ctx(), g);
    }
    under(ui);
    // The selected layer's parameters.
    let Some(sel) = g.selected_node.filter(|s| all.iter().any(|l| l.node == *s)) else {
        return;
    };
    let Some(n) = g.nodes.iter_mut().find(|n| n.id == sel) else {
        return;
    };
    ui.add_space(6.0);
    egui::Frame::new()
        .fill(v.faint_bg_color)
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::types::subnet_node_icon(&n.node_type)).strong());
                ui.add(egui::TextEdit::singleline(&mut n.name).desired_width(f32::INFINITY))
                    .on_hover_text("The node's name in the graph");
            });
            ui.weak(crate::types::subnet_node_label(&n.node_type));
        });
    // Its inputs that take a value and aren't wired: Blend, Length, Tightness.
    let values: Vec<usize> = n
        .inputs
        .iter()
        .enumerate()
        .filter(|(_, i)| {
            i.value.is_some() && i.connected_output.is_none() && !crate::ice::ui::doubles_a_setting(&i.name)
        })
        .map(|(k, _)| k)
        .collect();
    if !values.is_empty() {
        super::form::group(ui, "Inputs", Some("Blend: how much of its change is kept"), |f| {
            for k in &values {
                let input = &mut n.inputs[*k];
                if let Some(v) = input.value.as_mut() {
                    crate::ice::ui::value_row(f, &input.name, v);
                }
            }
        });
    }
    // A Clump fed by a clump sub-layer: its own spine settings greyed.
    let spines_in = n
        .inputs
        .iter()
        .find(|i| i.name == "Spines")
        .is_some_and(|i| i.connected_output.is_some());
    if spines_in {
        super::ui::spines_wired(ui, "its clump sub-layer");
    }
    // A Generate Curves: whether a guides sub-layer feeds it.
    let guides_in = n
        .inputs
        .iter()
        .find(|i| i.name == "Guides")
        .map(|i| i.connected_output.is_some());
    if let Some(wired) = guides_in {
        super::ui::guides_wired(ui, wired.then_some("its guides sub-layer"));
    }
    if let IceGraphNodeType::Groom { op, .. } = &mut n.node_type {
        ui.push_id(("groom-graph-layer", sel.0), |ui| super::ui::groom_rows(ui, &mut op.0));
    }
}

/// A new Interactive Groom's first layer: Generate Curves, selected.
pub fn start(g: &mut IceGraph) {
    act(
        g,
        &[],
        Some(Ask::Add(
            NodeType::GenerateCurves {
                settings: Default::default(),
            },
            "Generate Curves",
        )),
    );
    crate::ice::ui::lay_out(g);
}

fn act(g: &mut IceGraph, all: &[Line], ask: Option<Ask>) {
    let line = |id: NodeId| all.iter().find(|l| l.node == id);
    match ask {
        Some(Ask::Select(id)) => {
            g.selected_node = Some(id);
            g.selected_nodes = vec![id];
        }
        Some(Ask::Deselect) => {
            g.selected_node = None;
            g.selected_nodes.clear();
        }
        Some(Ask::Toggle(id)) => {
            if let Some(IceGraphNodeType::Groom { on, .. }) =
                g.nodes.iter_mut().find(|n| n.id == id).map(|n| &mut n.node_type)
            {
                *on = !*on;
            }
        }
        Some(Ask::Shift(id, up)) => {
            if line(id).is_some_and(|l| l.depth == 0) {
                let mut list = layers(g);
                if let Some(i) = list.iter().position(|(n, _)| *n == id) {
                    let j = if up { i.checked_sub(1) } else { Some(i + 1) };
                    if let Some(j) = j.filter(|j| *j < list.len()) {
                        list.swap(i, j);
                        set_ports(g, &list);
                    }
                }
            }
        }
        Some(Ask::MoveTo(id, to)) => {
            let mut list = layers(g);
            if let Some(i) = list.iter().position(|(n, _)| *n == id) {
                let item = list.remove(i);
                list.insert(to.min(list.len()), item);
                set_ports(g, &list);
            }
        }
        Some(Ask::Delete(id)) => match line(id) {
            Some(l) if l.depth == 0 => {
                // Its sub-layers go with it.
                let subs: Vec<NodeId> = sub_socket(g, id).map(|s| chain(g, id, s)).unwrap_or_default();
                let list: Vec<_> = layers(g).into_iter().filter(|(n, _)| *n != id).collect();
                g.remove_node(id);
                for s in subs {
                    g.remove_node(s);
                }
                set_ports(g, &list);
            }
            Some(_) => {
                // Taken out of its chain: what fed it feeds what it fed.
                let (before, after) = around(g, id);
                g.remove_node(id);
                if let (Some((bn, bo)), Some((an, ai))) = (before, after) {
                    g.add_connection(bn, bo, an, ai);
                }
            }
            None => {}
        },
        Some(Ask::AddSub(id, grown)) => {
            let Some(sock) = sub_socket(g, id) else {
                return;
            };
            let kind = match node(g, id).map(|n| &n.node_type) {
                Some(IceGraphNodeType::Groom { op, .. }) => (*op.0).clone(),
                _ => return,
            };
            let (op, label) = {
                match &kind {
                    NodeType::Clump { settings } if grown => (
                        NodeType::GenerateSpines {
                            settings: crate::core::groom_clump::spine_settings(settings),
                        },
                        "Generate Spines",
                    ),
                    // Guides grown: a few curves where this layer's hair
                    // grows, as long, with as many points.
                    NodeType::GenerateCurves { settings } if grown => (
                        NodeType::GenerateCurves {
                            settings: crate::core::groom::Generate {
                                location: "guides".into(),
                                count: 50,
                                density: settings.density.clone(),
                                length: settings.length,
                                length_map: settings.length_map.clone(),
                                points: settings.points,
                                seed: settings.seed ^ 0x6D1D,
                                ..Default::default()
                            },
                        },
                        "Guides",
                    ),
                    // Spines by hand, from nothing.
                    NodeType::Clump { .. } => (
                        NodeType::GroomBrushes {
                            session: Default::default(),
                        },
                        "Spines",
                    ),
                    // Guides: drawn or planted by hand, from nothing.
                    _ => (
                        NodeType::GroomBrushes {
                            session: Default::default(),
                        },
                        "Guides",
                    ),
                }
            };
            // At the head of the chain: its source.
            let head = chain(g, id, sock).first().copied();
            let at = spot(g, 1);
            let n = add_groom(g, op, label, at);
            match head {
                Some(h) => {
                    if let Some(k) = socket(g, h, "Strands") {
                        g.add_connection(n, 1, h, k);
                    }
                }
                None => {
                    if let Some(k) = socket(g, id, sock) {
                        g.add_connection(n, 1, id, k);
                    }
                }
            }
            g.selected_node = Some(n);
            g.selected_nodes = vec![n];
        }
        Some(Ask::Add(op, label)) => {
            let sel = g.selected_node.and_then(line).map(|l| (l.node, l.depth));
            match sel {
                // In a chain: after the sub-layer selected.
                Some((s, 1)) => {
                    let (_, after) = around(g, s);
                    let at = spot(g, 1);
                    let n = add_groom(g, op, label, at);
                    if let Some(k) = socket(g, n, "Strands") {
                        g.add_connection(s, 1, n, k);
                    }
                    if let Some((an, ai)) = after {
                        g.add_connection(n, 1, an, ai);
                    }
                    g.selected_node = Some(n);
                    g.selected_nodes = vec![n];
                }
                _ => {
                    let mut list = layers(g);
                    let at = spot(g, 0);
                    let n = add_groom(g, op, label, at);
                    let i = sel
                        .and_then(|(s, _)| list.iter().position(|(m, _)| *m == s))
                        .map_or(list.len(), |i| i + 1);
                    list.insert(i, (n, 0));
                    set_ports(g, &list);
                    g.selected_node = Some(n);
                    g.selected_nodes = vec![n];
                }
            }
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op_of(g: &IceGraph, id: NodeId) -> &'static str {
        match &node(g, id).unwrap().node_type {
            IceGraphNodeType::Groom { op, .. } => crate::types::node_type_label(&op.0),
            _ => "other",
        }
    }

    /// Add Layer wires nodes into the ports in order; a clump layer feeds
    /// Clump's Spines; up reorders the ports; deleting a layer takes its
    /// sub-layers with it.
    #[test]
    fn the_tree_edits_the_graph() {
        let mut g = IceGraph::new(crate::types::IceGraphId(0), "groom".into());
        let gen = NodeType::GenerateCurves {
            settings: Default::default(),
        };
        let clump = NodeType::Clump {
            settings: Default::default(),
        };
        act(&mut g, &[], Some(Ask::Add(gen, "Generate Curves")));
        let l = lines(&g);
        act(&mut g, &l, Some(Ask::Add(clump, "Clump")));
        let l = lines(&g);
        assert_eq!(l.len(), 2);
        assert_eq!(op_of(&g, l[0].node), "Generate Curves");
        assert_eq!(op_of(&g, l[1].node), "Clump");
        let c = l[1].node;
        act(&mut g, &l, Some(Ask::AddSub(c, true)));
        let l = lines(&g);
        assert_eq!(l.len(), 3);
        assert_eq!((l[2].depth, op_of(&g, l[2].node)), (1, "Generate Spines"));
        assert_eq!(wired(&g, c, "Spines"), Some(l[2].node));
        act(&mut g, &l, Some(Ask::Shift(c, true)));
        assert_eq!(lines(&g)[0].node, c);
        let l = lines(&g);
        act(&mut g, &l, Some(Ask::Delete(c)));
        let l = lines(&g);
        assert_eq!(l.len(), 1);
        assert_eq!(g.nodes.len(), 2, "the root and Generate Curves");
    }
}
