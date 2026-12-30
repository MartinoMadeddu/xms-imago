use super::{IceGraph, IceGraphNode};
use crate::hold_menu::HoldCombo;
use crate::types::{ConnectionId, IceGraphNodeType, NodeId};
use std::collections::HashSet;

// ICE look, named
// Modelled on Softimage ICE: nodes in solid colours by kind (green for data
// and maths, blue for getting and setting geometry, teal for the tree's in and
// out) with a two-line title (the node's own name in bold, its type beneath)
// and a collapse box; a row per port,
// outputs first then inputs; small dots on the node's edge coloured by data
// type, wires in the same colour; a light grey canvas with a fine grid. Every
// size and colour is here, so the look can be tuned in one place.

/// How far a node is dragged with Shift held before it comes out of its
/// wires, in pixels.
pub(crate) const PULL_OUT: f32 = 24.0;
const TITLE_H: f32 = 32.0; // two lines: the node's name, then its type
const FOLDED_H: f32 = 20.0; // a collapsed node: its name only
const ROW_H: f32 = 15.0; // one port per row
const PAD_B: f32 = 4.0; // space under the last row
const MIN_W: f32 = 96.0;
const TITLE_CH: f32 = 7.4; // width of a title character, for sizing nodes
const LABEL_CH: f32 = 5.9; // width of a label character
const ICONS_W: f32 = 20.0; // collapse box, right of the title
const PORT_R: f32 = 3.2;
const SOCK_HIT: f32 = 16.0; // invisible hit area around a port
const ROUNDING: f32 = 5.0;
const TYPE_PT: f32 = 9.5; // the type line under the name
const TITLE_PT: f32 = 12.5;
const LABEL_PT: f32 = 10.5;
const GRID: f32 = 12.0; // canvas grid spacing
const WIRE_W: f32 = 1.6;

mod pal {
    #![allow(non_snake_case)]
    use egui::Color32;
    // ICE's own look, the same in both themes.
    // The canvas: light grey in the Light theme, dark in the dark ones, as
    // the scene graph's.
    pub fn BG() -> Color32 {
        crate::theme::canvas(170, 100)
    }
    pub fn GRID() -> Color32 {
        crate::theme::canvas(161, 92)
    }
    pub fn BREADCRUMB_BG() -> Color32 {
        crate::theme::c(78, 78, 82)
    }
    pub fn TEXT() -> Color32 {
        crate::theme::c(248, 248, 248)
    }
    pub fn TEXT_DIM() -> Color32 {
        crate::theme::c(210, 210, 210)
    }

    pub fn INK() -> Color32 {
        Color32::from_rgb(12, 12, 12)
    } // titles and labels
    pub fn INK_TYPE() -> Color32 {
        Color32::from_rgba_unmultiplied(12, 12, 12, 150)
    } // the type line
    pub fn DIVIDER() -> Color32 {
        Color32::from_black_alpha(80)
    } // the line under the title
    pub fn RIM() -> Color32 {
        Color32::from_rgb(38, 38, 38)
    } // the node's edge
    pub fn FRAME() -> Color32 {
        Color32::from_rgb(105, 105, 105)
    } // the grey ring around it
    pub fn SELECTED() -> Color32 {
        crate::theme::graph_selection()
    } // the ring of a selected node
    pub fn PORT_RIM() -> Color32 {
        Color32::from_rgb(30, 30, 30)
    }

    // Node colours, by kind.
    pub fn GREEN() -> Color32 {
        Color32::from_rgb(112, 186, 154)
    } // constants, maths, random, arrays: the cyan-green of MaterialX's geometric nodes
    pub fn BLUE() -> Color32 {
        Color32::from_rgb(102, 150, 204)
    } // get / set geometry
    pub fn ORANGE() -> Color32 {
        Color32::from_rgb(192, 140, 92)
    } // what makes geometry: scattering, instancing
    pub fn PORTS() -> Color32 {
        Color32::from_rgb(52, 52, 52)
    } // Execution Ports: dark grey, as MaterialX's material
    pub fn GROOM() -> Color32 {
        let [r, g, b] = crate::node_graph::ui::GROOM_COLOUR;
        Color32::from_rgb(r, g, b)
    } // a groom node: as groom nodes in the scene graph
    pub fn COMPOUND() -> Color32 {
        Color32::from_rgb(162, 146, 204)
    } // a compound: lavender
    pub fn YELLOW() -> Color32 {
        let [r, g, b] = crate::node_graph::ui::SNIPPET_COLOUR;
        Color32::from_rgb(r, g, b)
    } // a snippet: code, as an ISnippet in the scene graph

    // Data types: the colours every graph of XMS gives them (`type_colours`).
    pub fn ERROR() -> Color32 {
        Color32::from_rgb(230, 40, 30)
    } // the node a graph broke at
    pub fn OTHER() -> Color32 {
        crate::type_colours::DataType::Other.colour()
    } // execute and the rest: dark grey
    pub fn ARRAY() -> Color32 {
        crate::type_colours::array()
    } // an array, whatever it holds: the closures' pink
}

/// Where everything of a node sits, relative to its top-left corner.
struct Layout {
    size: egui::Vec2,
    inputs: Vec<egui::Vec2>,
    outputs: Vec<egui::Vec2>,
}

/// The title: the node type's full name in PascalCase (`GetData`,
/// `CrossProduct`, `ExecutionPorts`).
fn title_text(node: &IceGraphNode) -> String {
    crate::types::subnet_node_label(&node.node_type)
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// A Get Data or Get Array Data reading from another prim: its Geometry input
/// wired.
fn from_geometry(node: &IceGraphNode) -> bool {
    matches!(
        node.node_type,
        IceGraphNodeType::GetData { .. } | IceGraphNodeType::GetArrayData { .. }
    ) && node
        .inputs
        .get(super::READ_GEOMETRY)
        .is_some_and(|i| i.connected_output.is_some())
}

/// A Get Data or Get Array Data reading at places on a surface: its Index
/// wired with a Param UV.
fn sampled(node: &IceGraphNode) -> bool {
    super::read_at(node) == super::ReadAt::Place
}

/// A Get Data or Get Array Data reading at the elements its Index numbers:
/// its Index wired alone.
fn indexed(node: &IceGraphNode) -> bool {
    super::read_at(node) == super::ReadAt::Index
}

/// A constant's value, or the attribute a Get or Set Data names, shown in a row
/// of its own under the title.
fn value_text(node: &IceGraphNode) -> Option<String> {
    use xms_ice::Value;
    let list = |v: &[f32]| format!("<{}>", v.iter().map(|x| short(*x)).collect::<Vec<_>>().join(", "));
    match &node.node_type {
        IceGraphNodeType::Constant { value } => Some(match value {
            Value::Bool(b) => b.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => short(*f),
            Value::Vec2(v) => list(v),
            Value::Vec3(v) => list(v),
            Value::Vec4(v) | Value::Quat(v) => list(v),
            Value::Mat4(m) if *m == glam::Mat4::IDENTITY.to_cols_array() => "identity".into(),
            Value::Mat4(m) => format!("origin {}", list(&m[12..15])),
            Value::Sample(l) => format!("face {}", l.face),
        }),
        // Across contexts: where from, and how the values become one.
        // Wired to a Polygon and Param UV: read there.
        IceGraphNodeType::GetData { name, .. } if sampled(node) && from_geometry(node) => {
            Some(format!("geometry.{name} at Param UV"))
        }
        IceGraphNodeType::GetArrayData { name, .. } if sampled(node) && from_geometry(node) => {
            Some(format!("geometry.{name}[] at Param UV"))
        }
        IceGraphNodeType::GetData { name, .. } if indexed(node) && from_geometry(node) => {
            Some(format!("geometry.{name} at Index"))
        }
        IceGraphNodeType::GetData { name, .. } if indexed(node) => Some(format!("{name} at Index")),
        IceGraphNodeType::GetData { name, .. } if sampled(node) => Some(format!("{name} at Param UV")),
        IceGraphNodeType::GetArrayData { name, .. } if sampled(node) => Some(format!("{name}[] at Param UV")),
        IceGraphNodeType::GetData { name, .. } if from_geometry(node) => Some(format!("geometry.{name}")),
        IceGraphNodeType::GetArrayData { name, .. } if indexed(node) && from_geometry(node) => {
            Some(format!("geometry.{name}[] at Index"))
        }
        IceGraphNodeType::GetArrayData { name, .. } if indexed(node) => Some(format!("{name}[] at Index")),
        IceGraphNodeType::GetArrayData { name, .. } if from_geometry(node) => Some(format!("geometry.{name}[]")),
        IceGraphNodeType::GetData {
            name,
            context: Some(c),
            resample,
        } => Some(format!("{}.{name} ({})", context_word(*c), resample_word(*resample))),
        IceGraphNodeType::SetData {
            name,
            context: Some(c),
            resample,
        } => Some(format!("{}.{name} ({})", context_word(*c), resample_word(*resample))),
        IceGraphNodeType::GetData { name, .. } | IceGraphNodeType::SetData { name, .. } => Some(format!("self.{name}")),
        IceGraphNodeType::Root { context } => Some(format!("per {context:?}")),
        IceGraphNodeType::Random { seed } => Some(format!("seed {seed}")),
        IceGraphNodeType::Scatter { seed, weight } if weight.trim().is_empty() => Some(format!("seed {seed}")),
        IceGraphNodeType::Scatter { seed, weight } => Some(format!("seed {seed}, by {weight}")),
        IceGraphNodeType::ClosestPoint => None,
        IceGraphNodeType::GetBounds => None,
        IceGraphNodeType::NearPoints => None,
        IceGraphNodeType::GetArrayData { name, context: Some(c) } => Some(format!("{}.{name}[]", context_word(*c))),
        IceGraphNodeType::GetArrayData { name, context: None } => Some(format!("{name}[]")),
        IceGraphNodeType::RandomOrientation { seed } => Some(format!("seed {seed}")),
        IceGraphNodeType::GetReference { input, paths } => Some(match crate::core::locations::rows(paths).count() {
            0 => format!("Reference {input}: all"),
            1 => format!(
                "Reference {input}: {}",
                crate::core::locations::rows(paths).next().unwrap_or_default()
            ),
            n => format!("Reference {input}: {n} rows"),
        }),
        // The instancer's name, not its whole path: hierarchies get long.
        IceGraphNodeType::Instancer { path, seed, draw_mode } => {
            let name = path.trim().trim_end_matches('/').rsplit('/').next().unwrap_or_default();
            Some(match draw_mode {
                crate::types::DrawMode::Default => format!("{name}, seed {seed}"),
                m => format!("{name}, seed {seed}, {}", m.label().to_lowercase()),
            })
        }
        // Generate Curves: where its curves go.
        IceGraphNodeType::Groom { op, .. } => match &*op.0 {
            crate::types::NodeType::GenerateCurves { settings } => Some(settings.location.clone()),
            _ => None,
        },
        IceGraphNodeType::AddPoints { path } => Some(
            path.trim()
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string(),
        ),
        IceGraphNodeType::Compose { op } => Some(op.output().name().to_string()),
        IceGraphNodeType::Ramp { ramp } => Some(match ramp {
            xms_ice::ramp::RampOp::Float(r) => format!("{} keys, {}", r.keys.len(), r.interp.label().to_lowercase()),
            xms_ice::ramp::RampOp::Colour(r) => format!("{} keys, {}", r.keys.len(), r.interp.label().to_lowercase()),
        }),
        IceGraphNodeType::Decompose { op } => Some(match op {
            xms_ice::Decompose::AxisAngle => "axis and angle".to_string(),
            op => op.input().name().to_string(),
        }),
        IceGraphNodeType::Compound {
            definition,
            editable: Some(_),
            ..
        } => Some(format!("{definition}, editable")),
        IceGraphNodeType::Compound { definition, .. } => Some(definition.clone()),
        IceGraphNodeType::CompoundInput { name, .. } => Some(format!("in: {name}")),
        IceGraphNodeType::CompoundOutput { name } => Some(format!("out: {name}")),
        IceGraphNodeType::Parameter { name, .. } => Some(format!("${{{name}}}")),
        // Its name, and what it runs over when not the graph's.
        IceGraphNodeType::Snippet { text, run_over, .. } => {
            let name = xms_ice::lang::parse(text)
                .map(|s| s.name)
                .unwrap_or_else(|_| "does not parse".into());
            Some(match run_over {
                Some(c) => format!("{name}, per {}", context_word(*c)),
                None => name,
            })
        }
        IceGraphNodeType::Math { .. } | IceGraphNodeType::Array { .. } | IceGraphNodeType::Concat => None,
    }
}

/// A snippet's text, edited: monospace, line numbers beside it, applied (into
/// `text`) with Ctrl+Enter or when the editor is left, not as it is typed. Under
/// it, why it does not parse, or why the graph last failed on it (`error`).
/// Whether the text was applied changed.
fn snippet_editor(
    ui: &mut egui::Ui,
    graph: crate::types::IceGraphId,
    node: NodeId,
    text: &mut String,
    error: &Option<(NodeId, String)>,
) -> bool {
    let id = egui::Id::new(("ice_snippet_text", graph.0, node.0));
    let mut draft: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| text.clone());
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let lines = draft.lines().count().max(1) + usize::from(draft.ends_with('\n'));
    let numbers: String = (1..=lines).map(|k| format!("{k:>3}\n")).collect();
    let mut applied = false;
    ui.with_layout(
        egui::Layout::right_to_left(egui::Align::Min),
        crate::theme::scripting_area_button,
    );
    crate::theme::scripting_area(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(numbers.trim_end())
                        .font(font.clone())
                        .color(ui.visuals().weak_text_color()),
                )
                .selectable(false),
            );
            // Ctrl+Enter taken before the editor sees it, so it adds no line.
            let edit_id = id.with("edit");
            let ctrl_enter = ui.memory(|m| m.has_focus(edit_id))
                && ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter)
                        || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter)
                });
            // Coloured, and the line that does not parse underlined, as it is typed
            let broken = xms_ice::lang::parse(&draft).err().map(|e| e.pos.line);
            let mut layouter = |ui: &egui::Ui, t: &dyn egui::TextBuffer, wrap: f32| {
                crate::code_colours::layout(
                    ui,
                    t.as_str(),
                    crate::code_colours::Lang::Isl,
                    font.clone(),
                    wrap,
                    broken,
                )
            };
            let edit = ui.add(
                egui::TextEdit::multiline(&mut draft)
                    .id(edit_id)
                    .font(font.clone())
                    .code_editor()
                    .layouter(&mut layouter)
                    .desired_rows(10)
                    .desired_width(f32::INFINITY),
            );
            if (ctrl_enter || edit.lost_focus()) && draft != *text {
                *text = draft.clone();
                applied = true;
            }
        });
    });
    if draft == *text {
        ui.data_mut(|d| d.remove::<String>(id));
    } else {
        ui.data_mut(|d| d.insert_temp(id, draft.clone()));
        ui.label(egui::RichText::new("Not applied: Ctrl+Enter").weak());
    }
    let why = match xms_ice::lang::parse(text) {
        Err(e) => Some(e.to_string()),
        Ok(_) => error.as_ref().filter(|(n, _)| *n == node).map(|(_, m)| m.clone()),
    };
    if let Some(why) = why {
        ui.colored_label(ui.visuals().error_fg_color, why);
    }
    applied
}

/// Set while an ISnippet's snippet is drawn in the scene's panel: its button
/// is Make ICE Graph, not Make Compound (which would unlock it).
pub fn in_isnippet_id() -> egui::Id {
    egui::Id::new("ice_in_isnippet")
}

/// Make ICE Graph (false) or Make Compound (true) pressed in an ISnippet, for
/// the scene's panel to do.
pub fn make_ice_graph_id() -> egui::Id {
    egui::Id::new("ice_make_ice_graph")
}

/// A context as Get Data's line under the title names it.
fn context_word(c: crate::core::geo::Context) -> &'static str {
    use crate::core::geo::Context;
    match c {
        Context::Point => "point",
        Context::Face => "face",
        Context::Corner => "corner",
        Context::Object => "object",
    }
}

fn resample_word(r: xms_ice::Resample) -> &'static str {
    match r {
        xms_ice::Resample::Average => "average",
        xms_ice::Resample::Sum => "sum",
        xms_ice::Resample::Min => "min",
        xms_ice::Resample::Max => "max",
    }
}

/// A number as short as it reads: 1, 0.5, 0.125.
fn short(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

/// A node's size as drawn open, in graph units (its position is its top left).
pub(crate) fn node_size(node: &IceGraphNode) -> egui::Vec2 {
    layout(node, false).size
}

/// Move nodes down, out of any node above that they overlap, so none is
/// drawn over another: each keeps its column. For graphs built in code, whose
/// positions don't know how tall each node is drawn.
pub(crate) fn spread(graph: &mut IceGraph) {
    const GAP: f32 = 16.0;
    let rect = |n: &IceGraphNode| egui::Rect::from_min_size(n.position, node_size(n)).shrink(2.0);
    for _ in 0..graph.nodes.len() * graph.nodes.len() {
        let mut order: Vec<usize> = (0..graph.nodes.len()).collect();
        order.sort_by(|&a, &b| {
            let (pa, pb) = (graph.nodes[a].position, graph.nodes[b].position);
            pa.y.total_cmp(&pb.y).then(pa.x.total_cmp(&pb.x))
        });
        let hit = order.iter().enumerate().find_map(|(k, &upper)| {
            order[k + 1..]
                .iter()
                .find(|&&lower| rect(&graph.nodes[upper]).intersects(rect(&graph.nodes[lower])))
                .map(|&lower| (upper, lower))
        });
        let Some((upper, lower)) = hit else { return };
        let bottom = graph.nodes[upper].position.y + node_size(&graph.nodes[upper]).y;
        graph.nodes[lower].position.y = bottom + GAP;
    }
}

/// Rows: the outputs, then the inputs. Collapsed, a node is its title row
/// alone, every port on its edge at mid-height.
fn layout(node: &IceGraphNode, collapsed: bool) -> Layout {
    let title = (node.name.chars().count() as f32 * TITLE_CH).max(title_text(node).chars().count() as f32 * LABEL_CH)
        + ICONS_W
        + 18.0;
    let label = |n: &str| n.chars().count() as f32 * LABEL_CH + 22.0;
    let value = value_text(node);
    let widest = node
        .outputs
        .iter()
        .map(|o| label(&o.name))
        .chain(node.inputs.iter().map(|i| label(&i.name)))
        .chain(value.as_deref().map(label))
        .fold(0.0, f32::max);
    let w = title.max(widest).max(MIN_W).round();
    if collapsed {
        let mid = FOLDED_H * 0.5;
        return Layout {
            size: egui::vec2(w, FOLDED_H),
            inputs: vec![egui::vec2(0.0, mid); node.inputs.len()],
            outputs: vec![egui::vec2(w, mid); node.outputs.len()],
        };
    }
    // A constant's value takes the first row.
    let first = value.is_some() as usize;
    let row_y = |r: usize| TITLE_H + (r as f32 + 0.5) * ROW_H;
    let outs = node.outputs.len();
    Layout {
        size: egui::vec2(w, TITLE_H + (first + outs + node.inputs.len()) as f32 * ROW_H + PAD_B),
        outputs: (0..outs).map(|r| egui::vec2(w, row_y(first + r))).collect(),
        inputs: (0..node.inputs.len())
            .map(|r| egui::vec2(0.0, row_y(first + outs + r)))
            .collect(),
    }
}

fn input_socket_pos(node: &IceGraphNode, idx: usize, collapsed: &HashSet<NodeId>) -> egui::Pos2 {
    node.position
        + layout(node, collapsed.contains(&node.id))
            .inputs
            .get(idx)
            .copied()
            .unwrap_or_default()
}

fn output_socket_pos(node: &IceGraphNode, idx: usize, collapsed: &HashSet<NodeId>) -> egui::Pos2 {
    node.position
        + layout(node, collapsed.contains(&node.id))
            .outputs
            .get(idx)
            .copied()
            .unwrap_or_default()
}

/// The text colours that read on a node's colour: black on light ones, white on
/// dark ones (Execution Ports). The name's, then the type line's.
fn inks(body: egui::Color32) -> (egui::Color32, egui::Color32) {
    let lum = 0.299 * body.r() as f32 + 0.587 * body.g() as f32 + 0.114 * body.b() as f32;
    if lum > 110.0 {
        (pal::INK(), pal::INK_TYPE())
    } else {
        (
            egui::Color32::from_rgb(240, 240, 240),
            egui::Color32::from_rgba_unmultiplied(240, 240, 240, 160),
        )
    }
}

/// A Ramp's parameters: what it gives (a float or a colour; changing it keeps
/// the keys, a colour's grey its value), and its keys in the ramp widget.
/// Whether what it gives changed (its output is made again).
fn ramp_rows(ui: &mut egui::Ui, id: egui::Id, ramp: &mut xms_ice::ramp::RampOp) -> bool {
    use crate::properties::form::group;
    use crate::ramp::{colour_ramp, float_ramp, Interp, Key, Limits, Ramp};
    use xms_ice::ramp::RampOp;
    let limits = Limits {
        interps: &[
            Interp::Step,
            Interp::Linear,
            Interp::Smooth,
            Interp::Cubic,
            Interp::MonotoneCubic,
        ],
        min_keys: 1,
        max_keys: 256,
        alpha: false,
    };
    let mut gives_colour = matches!(ramp, RampOp::Colour(_));
    let was = gives_colour;
    group(
        ui,
        "Ramp",
        Some("Its In, 0 to 1 along it, through its keys: a float, or a colour. Click for a key, drag one to move it, right-click it to take it away; each key listed with its place and value. Before the first key, the first's value; after the last, the last's"),
        |f| {
            f.choice(
                "Gives",
                Some("A float (a width, a weight, a falloff) or a colour (RGB). Changed, the keys stay: a float key becomes its grey, a colour key the mean of its R, G and B"),
                &mut gives_colour,
                &[(false, "Float"), (true, "Colour")],
            );
            let ui = &mut *f.ui;
            match ramp {
                RampOp::Float(r) => {
                    float_ramp(ui, id, r, (0.0, 1.0), &limits);
                }
                RampOp::Colour(r) => {
                    colour_ramp(ui, id, r, &limits);
                }
            }
        },
    );
    if gives_colour != was {
        let grey = |pos: f32, v: f32| Key {
            pos,
            value: [v, v, v, 1.0],
        };
        let mean = |pos: f32, c: [f32; 4]| Key {
            pos,
            value: (c[0] + c[1] + c[2]) / 3.0,
        };
        *ramp = match ramp {
            RampOp::Float(r) => RampOp::Colour(Ramp {
                keys: r.keys.iter().map(|k| grey(k.pos, k.value)).collect(),
                interp: r.interp,
            }),
            RampOp::Colour(r) => RampOp::Float(Ramp {
                keys: r.keys.iter().map(|k| mean(k.pos, k.value)).collect(),
                interp: r.interp,
            }),
        };
        return true;
    }
    false
}

/// A node's colour, by kind.
fn tint(t: &IceGraphNodeType) -> egui::Color32 {
    match t {
        IceGraphNodeType::Root { .. } => pal::PORTS(),
        IceGraphNodeType::GetData { .. } | IceGraphNodeType::SetData { .. } => pal::BLUE(),
        IceGraphNodeType::Constant { .. }
        | IceGraphNodeType::Math { .. }
        | IceGraphNodeType::Random { .. }
        | IceGraphNodeType::Array { .. }
        | IceGraphNodeType::RandomOrientation { .. }
        | IceGraphNodeType::Concat
        | IceGraphNodeType::Compose { .. }
        | IceGraphNodeType::Ramp { .. }
        | IceGraphNodeType::Decompose { .. } => pal::GREEN(),
        IceGraphNodeType::GetReference { .. } | IceGraphNodeType::GetArrayData { .. } => pal::BLUE(),
        // The Geometry category: what makes or queries geometry.
        IceGraphNodeType::Scatter { .. }
        | IceGraphNodeType::Instancer { .. }
        | IceGraphNodeType::AddPoints { .. }
        | IceGraphNodeType::ClosestPoint
        | IceGraphNodeType::GetBounds
        | IceGraphNodeType::NearPoints => pal::ORANGE(),
        IceGraphNodeType::Groom { .. } => pal::GROOM(),
        IceGraphNodeType::Compound { .. } => pal::COMPOUND(),
        IceGraphNodeType::CompoundInput { .. } | IceGraphNodeType::CompoundOutput { .. } => pal::PORTS(),
        IceGraphNodeType::Parameter { .. } => pal::GREEN(),
        IceGraphNodeType::Snippet { .. } => pal::YELLOW(),
    }
}

/// Which nodes are collapsed: view state, kept with the canvas, not saved.
fn collapsed_id() -> egui::Id {
    egui::Id::new("ice_collapsed_nodes")
}

// Breadcrumb

pub fn draw_breadcrumb(ui: &mut egui::Ui, subnet_name: &str) -> bool {
    let mut exit = false;
    ui.horizontal(|ui| {
        egui::Frame::NONE
            .fill(pal::BREADCRUMB_BG())
            .inner_margin(egui::vec2(8.0, 4.0))
            .show(ui, |ui| {
                if ui.link(egui::RichText::new("Root").color(pal::TEXT())).clicked() {
                    exit = true;
                }
                ui.label(egui::RichText::new(" › ").color(pal::TEXT_DIM()));
                ui.label(
                    egui::RichText::new(subnet_name)
                        .color(egui::Color32::from_rgb(180, 200, 230))
                        .strong(),
                );
            });
    });
    exit
}

/// The dark bar across the top of an ICE graph (the dark fields' grey):
/// `crumbs` (where it is) at the left, the context the graph runs in in the
/// middle, and the data types' colours at the right, as the wires and ports
/// wear them, in at most half the bar: smaller as the bar narrows. In a
/// groom graph arrays are named strands.
pub fn bar(ui: &mut egui::Ui, graph: &IceGraph, crumbs: impl FnOnce(&mut egui::Ui)) {
    use crate::type_colours::DataType as T;
    let groom = graph
        .nodes
        .iter()
        .any(|n| matches!(n.node_type, IceGraphNodeType::Groom { .. }));
    let context = graph.nodes.iter().find_map(|n| match n.node_type {
        IceGraphNodeType::Root { context } => Some(context),
        _ => None,
    });
    let types = [
        (if groom { "strands (array)" } else { "array" }, pal::ARRAY()),
        ("float", T::Float.colour()),
        ("integer", T::Integer.colour()),
        ("string", T::String.colour()),
        ("vector", T::Vector.colour()),
        ("execute", T::Other.colour()),
    ];
    dark_bar(ui, crumbs, context.map(context_word), &types);
}

/// A dark bar across the top of a graph (the dark fields' grey): `crumbs`
/// at the left, `context` ("Context: …", the word green) in the middle, and
/// `legend`, the ports' colours, at the right in at most half the bar,
/// smaller as it narrows (the dots alone when narrower still). The ICE
/// editor's and the Node Graph's.
pub fn dark_bar(
    ui: &mut egui::Ui,
    crumbs: impl FnOnce(&mut egui::Ui),
    context: Option<&str>,
    types: &[(&str, egui::Color32)],
) {
    use crate::properties::form::ink;
    let mut left_end = 0.0;
    let shown = egui::Frame::NONE
        .fill(ink::FIELD())
        .inner_margin(egui::vec2(12.0, 6.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                crumbs(ui);
                left_end = ui.cursor().min.x;
            });
        });
    let r = shown.response.rect;
    let painter = ui.painter_at(r);
    let width = |text: &str, size: f32| {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), BAR_DIM)
                .size()
                .x
        })
    };
    // The legend, right to left from the bar's end, at most half its width.
    const SIZE: f32 = 13.0;
    let natural: f32 = types.iter().map(|(n, _)| width(n, SIZE) + 10.0 + 5.0 + 14.0).sum();
    let room = r.width() * 0.5 - 12.0;
    let k = (room / natural).min(1.0);
    let mut x = r.max.x - 12.0;
    let y = r.center().y;
    if k >= 0.45 {
        let size = SIZE * k;
        for (name, colour) in types.iter().rev() {
            let w = width(name, size);
            painter.text(
                egui::pos2(x, y),
                egui::Align2::RIGHT_CENTER,
                *name,
                egui::FontId::proportional(size),
                BAR_DIM,
            );
            x -= w + 5.0 * k;
            painter.circle(
                egui::pos2(x - 5.0 * k, y),
                4.5 * k,
                *colour,
                egui::Stroke::new(1.0, pal::PORT_RIM()),
            );
            x -= 10.0 * k + 14.0 * k;
        }
    } else {
        // Too narrow for names: the dots alone.
        for (_, colour) in types.iter().rev() {
            painter.circle(
                egui::pos2(x - 4.0, y),
                3.5,
                *colour,
                egui::Stroke::new(1.0, pal::PORT_RIM()),
            );
            x -= 11.0;
        }
    }
    // The context, centred between the crumbs and the legend, smaller if it
    // must be, left out if there is no room.
    if let Some(c) = context {
        let text = format!("Context: {c}");
        let gap = x - left_end - 24.0;
        let size = (13.0 * gap / width(&text, 13.0)).min(13.0);
        if size >= 8.0 {
            // "Context:" in the bar's light grey, the context itself green.
            let font = egui::FontId::proportional(size);
            let mut job = egui::text::LayoutJob::default();
            job.append("Context: ", 0.0, egui::TextFormat::simple(font.clone(), BAR_TEXT));
            job.append(c, 0.0, egui::TextFormat::simple(font, BAR_CONTEXT));
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            let at = egui::pos2((left_end + x) * 0.5 - galley.size().x * 0.5, y - galley.size().y * 0.5);
            painter.galley(at, galley, BAR_TEXT);
        }
    }
}

/// Lay the graph out and frame it, on Ctrl+L.
fn tidy_key(ui: &egui::Ui, keys_free: bool) -> bool {
    keys_free && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::L))
}

/// A groom node's value input that multiplies a setting of its own of the
/// same name (Length, Tightness): unwired it is 1 and changes nothing, so
/// its panel shows only the setting; wire it to drive the setting.
pub fn doubles_a_setting(name: &str) -> bool {
    matches!(name, "Length" | "Tightness")
}

/// The bar's text, light on its dark grey whatever the theme: names white,
/// the rest light grey.
pub const BAR_TEXT: egui::Color32 = egui::Color32::from_gray(245);
pub const BAR_DIM: egui::Color32 = egui::Color32::from_gray(200);
/// The context the graph runs in, on the bar: green.
pub const BAR_CONTEXT: egui::Color32 = egui::Color32::from_rgb(0x8F, 0xD1, 0x9E);

/// Ask the ICE graph drawn next to frame every node, as F does.
fn frame_next(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("ice_frame_request"), true));
}

/// Lay `graph` out: the Execution Ports at the right, each node a column
/// left of the furthest node it feeds, a column's nodes in the order of
/// the nodes they feed; the nodes that feed none further left still. Then
/// framed.
pub fn tidy(ctx: &egui::Context, graph: &mut IceGraph) {
    lay_out(graph);
    frame_next(ctx);
}

/// `tidy`'s layout alone, the view left as it is.
pub fn lay_out(graph: &mut IceGraph) {
    use std::collections::HashMap;
    const GAP_X: f32 = 70.0;
    const GAP_Y: f32 = 28.0;
    let Some(root) = graph.root() else { return };
    // Each node's column: the longest way from it to the root.
    let mut col: HashMap<NodeId, usize> = HashMap::from([(root, 0)]);
    for _ in 0..graph.nodes.len() {
        let mut moved = false;
        for c in &graph.connections {
            if let Some(&d) = col.get(&c.to_node) {
                let e = col.entry(c.from_node).or_insert(0);
                if *e < d + 1 && c.from_node != root {
                    *e = d + 1;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    let far = col.values().copied().max().unwrap_or(0) + 1;
    for n in &graph.nodes {
        col.entry(n.id).or_insert(far);
    }
    let size: HashMap<NodeId, egui::Vec2> = graph.nodes.iter().map(|n| (n.id, node_size(n))).collect();
    let columns = col.values().copied().max().unwrap_or(0) + 1;
    let anchor = graph
        .nodes
        .iter()
        .find(|n| n.id == root)
        .map_or(egui::Pos2::ZERO, |n| n.position);
    let mut y_of: HashMap<NodeId, f32> = HashMap::from([(root, anchor.y)]);
    let mut x = anchor.x;
    for k in 1..columns {
        let mut ids: Vec<NodeId> = col.iter().filter(|(_, d)| **d == k).map(|(id, _)| *id).collect();
        if ids.is_empty() {
            continue;
        }
        let width = ids.iter().map(|id| size[id].x).fold(0.0, f32::max);
        x -= width + GAP_X;
        // Where each wants to be: level with the nodes it feeds.
        let want = |id: &NodeId| {
            let ys: Vec<f32> = graph
                .connections
                .iter()
                .filter(|c| c.from_node == *id)
                .filter_map(|c| y_of.get(&c.to_node).copied())
                .collect();
            if ys.is_empty() {
                f32::MAX
            } else {
                ys.iter().sum::<f32>() / ys.len() as f32
            }
        };
        let mut wanted: Vec<(NodeId, f32)> = ids.drain(..).map(|id| (id, want(&id))).collect();
        wanted.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0 .0.cmp(&b.0 .0)));
        let mut bottom = f32::MIN;
        for (id, w) in wanted {
            let w = if w == f32::MAX { bottom.max(anchor.y) } else { w };
            let y = if bottom == f32::MIN { w } else { w.max(bottom + GAP_Y) };
            bottom = y + size[&id].y;
            y_of.insert(id, y);
            if let Some(n) = graph.nodes.iter_mut().find(|n| n.id == id) {
                n.position = egui::pos2(x + width - size[&id].x, y);
            }
        }
    }
}

/// The bar over an ICE graph: Scene, the ICE operator, the compounds entered
/// (a click goes back out to one), ↑ Up while inside one, and Make Editable
/// while the one looked at is locked. Returns whether Root was clicked, and
/// what to tell.
pub fn draw_ice_bar(ui: &mut egui::Ui, graph: &mut IceGraph) -> (bool, Option<String>) {
    let (path, locked) = graph.entered();
    let (mut root, mut out_to, mut editable) = (false, None, false);
    bar(ui, graph, |ui| {
        if ui.link(egui::RichText::new("Scene").color(BAR_TEXT)).clicked() {
            root = true;
        }
        let strong = |t: &str| egui::RichText::new(t).color(BAR_TEXT).strong();
        let gap = |ui: &mut egui::Ui| ui.label(egui::RichText::new("›").color(BAR_DIM));
        gap(ui);
        if path.is_empty() {
            ui.label(strong(graph.name.as_str()));
            return;
        }
        if ui.link(strong(graph.name.as_str())).clicked() {
            out_to = Some(0);
        }
        for (k, name) in path.iter().enumerate() {
            gap(ui);
            if k + 1 == path.len() {
                ui.label(strong(name.as_str()));
            } else if ui.link(strong(name.as_str())).clicked() {
                out_to = Some(k + 1);
            }
        }
        if ui
            .button("↑ Up")
            .on_hover_text("Back out of this compound (↑)")
            .clicked()
        {
            out_to = Some(path.len() - 1);
        }
        if locked {
            ui.label(egui::RichText::new(format!("{} Locked", crate::icons::LOCK)).color(BAR_DIM));
            if ui
                .button("Make Editable")
                .on_hover_text("A copy of the definition for this instance alone, to change here; it no longer follows the library")
                .clicked()
            {
                editable = true;
            }
        }
    });
    let mut told = None;
    if editable {
        told = super::compound::make_editable(graph);
    }
    // Back out to the graph `depth` compounds in (0: the operator's own); all
    // the way out when going to the scene network.
    let depth = if root { Some(0) } else { out_to };
    if let Some(depth) = depth {
        while graph.outer.len() > depth {
            told = super::compound::leave(graph).or(told);
        }
    }
    (root, told)
}

// Subnet node properties

/// The parameters of a node inside an ICE subnet, laid out like every other
/// node's (see `properties::form`). The parameters of the node selected in an
/// ICE graph. `references`: every prim on each of its operator's reference
/// inputs, by path, from input 1 (Get Reference picks from them); `selected`:
/// the prims selected in the Scene Explorer (a Get Reference row adds them).
/// `browser`: where an ICE compound's Save as Definition asks for a file.
pub fn draw_subnet_node_properties(
    ui: &mut egui::Ui,
    graph: &mut IceGraph,
    references: &[Vec<String>],
    selected: &[String],
    browser: &mut crate::file_browser::FileBrowser,
) {
    use crate::core::geo::Context;
    use crate::properties::form::group;
    // The geometry the graph last ran on, for Get Data's list: listed only
    // while the list is open.
    let last_input = graph.last_input.clone();
    // Why the graph last failed, and on which node: a snippet shows it under
    // its text.
    let error = graph.error.lock().ok().and_then(|e| e.clone());
    // The context the graph runs over: Set Data's Resample is for writing
    // from it into another.
    let runs_over = graph
        .nodes
        .iter()
        .find_map(|n| match n.node_type {
            IceGraphNodeType::Root { context } => Some(context),
            _ => None,
        })
        .unwrap_or(Context::Point);
    row_menu(ui.ctx(), graph);
    let mut resync = false;
    let mut as_compound = false;
    // A compound's: go inside, or its ports again from the library.
    let (mut enter, mut back) = (false, false);
    let graph_id = graph.id;
    // Its settings promoted: drawn following their parameter.
    let promoted: Vec<String> = graph
        .selected_node
        .and_then(|s| graph.nodes.iter().find(|n| n.id == s))
        .map(|n| {
            graph
                .parameters
                .iter()
                .flat_map(|p| p.targets.iter().filter(|t| t.node == n.name).map(|t| t.path.clone()))
                .collect()
        })
        .unwrap_or_default();
    let whose = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (graph_id.0, graph.selected_node.map(|n| n.0), &promoted).hash(&mut h);
        h.finish()
    };
    // The other nodes' names: its own, when typed, made one of none of them
    // (names are unique)
    let others: Vec<String> = graph
        .nodes
        .iter()
        .filter(|n| Some(n.id) != graph.selected_node)
        .map(|n| n.name.clone())
        .collect();
    let name_id = egui::Id::new(("ice_node_name_typed", graph_id.0, graph.selected_node.map(|n| n.0)));
    let typed: Option<String> = ui.data(|d| d.get_temp(name_id));
    let Some(node) = graph
        .selected_node
        .and_then(|s| graph.nodes.iter_mut().find(|n| n.id == s))
    else {
        ui.label("Select a node to see its parameters.");
        return;
    };
    let named = node.name.clone();
    let title = format!(
        "{}  {}",
        crate::types::subnet_node_icon(&node.node_type),
        crate::types::subnet_node_label(&node.node_type)
    );
    // An ISnippet's node goes by the ISnippet's name: not shown.
    if !ui.data(|d| d.get_temp::<bool>(in_isnippet_id())).unwrap_or(false) {
        // Typed into a buffer, the name settled when the field is left
        let mut text = typed.clone().unwrap_or_else(|| node.name.clone());
        let mut left = false;
        group(ui, &title, None, |f| {
            let r = f.text(
                "Name",
                Some("The node's name: one word (a space becomes an underscore), unique in the graph: one another has gets a number"),
                &mut text,
                "",
            );
            left = r.lost_focus();
            if r.has_focus() {
                f.ui.data_mut(|d| d.insert_temp(name_id, text.clone()));
            }
        });
        if left {
            ui.data_mut(|d| d.remove_temp::<String>(name_id));
            let base = crate::node_graph::node_name(text.trim());
            if !base.is_empty() {
                let taken: Vec<&str> = others.iter().map(String::as_str).collect();
                node.name = crate::node_graph::free_name(&base, &taken);
            }
        } else if typed.is_some() && !ui.memory(|m| m.focused().is_some()) {
            ui.data_mut(|d| d.remove_temp::<String>(name_id));
        }
    }
    // Its settings promoted follow it by name.
    if node.name != named {
        for t in graph.parameters.iter_mut().flat_map(|p| p.targets.iter_mut()) {
            if t.node == named {
                t.node = node.name.clone();
            }
        }
    }
    // Get Data and Get Array Data with a Polygon wired read there.
    let at_samples = sampled(node);
    let at_index = indexed(node);
    // A compound's promoted parameters.
    let compound_params = super::compound::definition(&node.node_type)
        .map(|d| d.parameters.clone())
        .unwrap_or_default();
    // Its settings' rows, right-clicked, have their menu (see
    // `properties::form::probing`); the node is put back after.
    let before = node.clone();
    crate::properties::form::probing(true, whose, promoted);
    let ramp_id = egui::Id::new(("ice_ramp", node.id.0));
    // A Clump with its Spines wired: its own spine settings greyed.
    if matches!(&node.node_type, IceGraphNodeType::Groom { op, .. } if matches!(*op.0, crate::types::NodeType::Clump { .. }))
        && node
            .inputs
            .iter()
            .any(|i| i.name == "Spines" && i.connected_output.is_some())
    {
        crate::properties::ui::spines_wired(ui, "the node wired into its Spines");
    }
    // A Generate Curves: whether a node feeds its Guides.
    if matches!(&node.node_type, IceGraphNodeType::Groom { op, .. } if matches!(*op.0, crate::types::NodeType::GenerateCurves { .. }))
    {
        let wired = node
            .inputs
            .iter()
            .any(|i| i.name == "Guides" && i.connected_output.is_some());
        crate::properties::ui::guides_wired(ui, wired.then_some("the node wired into its Guides"));
    }
    match &mut node.node_type {
        IceGraphNodeType::Root { context } => group(ui, "Runs over", None, |f| {
            f.choice(
                "Context",
                Some("The elements every Execute port runs over"),
                context,
                &[
                    (Context::Point, "Point"),
                    (Context::Face, "Face"),
                    (Context::Corner, "Corner"),
                    (Context::Object, "Object"),
                ],
            );
        }),
        IceGraphNodeType::GetData {
            name,
            context,
            resample,
        } => {
            group(ui, "Attribute", None, |f| {
                f.text("Name", Some("P is the points, N the normals, uv the first texture coordinates; intrinsic:… what the primitive has from its topology (intrinsic:ptIndex, intrinsic:area, intrinsic:pointCount…); any other name is an attribute of the geometry"), name, "P");
                // Every attribute of the geometry the graph last ran on, as the
                // Primitive Inspector lists them: choosing one sets the name
                // and where it is read from. Listed when opened, not before.
                if last_input.lock().is_ok_and(|g| g.is_some()) {
                    f.row(
                        "Attributes",
                        Some("The attributes of the geometry coming in, then its intrinsics: pick one to read it"),
                        |ui| {
                            egui::ComboBox::from_id_salt("ice_get_data_attrs")
                                .width(ui.available_width() - 8.0)
                                .selected_text("Pick an attribute...")
                                .show_ui_hold(ui, |ui| {
                                    for (c, n, kind) in &super::readable(&last_input) {
                                        if ui
                                            .selectable_label(*n == *name, format!("{n}   {} {kind}", context_word(*c)))
                                            .clicked()
                                        {
                                            *name = if n == "points" { "P".into() } else { n.clone() };
                                            *context = Some(*c);
                                        }
                                    }
                                });
                        },
                    );
                }
                if at_index {
                    f.choice("Context", Some("Read at the elements the Index numbers (Houdini's point() and prim()): point numbers, face numbers, corner numbers. Auto: where the attribute is, points first. Near Points' Points are point numbers"),
                             context, &[(None, "Auto"), (Some(Context::Point), "Point"), (Some(Context::Face), "Face"), (Some(Context::Corner), "Corner"), (Some(Context::Object), "Object")]);
                    return;
                }
                if at_samples {
                    f.choice("Context", Some("Read at the Face Index (wired into the Index) and Param UV (Houdini's primuv): a point's or a corner's attribute blended from the corners the place is made from, a face's that face's, the object's its one value. Auto: the first that has it, point, corner, face, object"),
                             context, &[(None, "Auto"), (Some(Context::Point), "Point"), (Some(Context::Face), "Face"), (Some(Context::Corner), "Corner"), (Some(Context::Object), "Object")]);
                    return;
                }
                f.choice("Context", Some("Where the attribute is read from. Auto: the graph's own context, or Object. Another context is read across: a face reads its points, a corner its point or face, a point the faces or corners around it. Wire an Index alone (Near Points' Points, element numbers) to read at those elements; an Index with its Param UV (a Face Index: Closest Point on Surface's, Scatter on Surface's, or stored) to read at that place; wire a Geometry (Get Reference) to read it from that prim, element by element (it has the same topology: a rest mesh and its animated copy)"),
                         context, &[(None, "Auto"), (Some(Context::Point), "Point"), (Some(Context::Face), "Face"), (Some(Context::Corner), "Corner"), (Some(Context::Object), "Object")]);
                if context.is_some_and(|c| c != Context::Object) {
                    f.choice("Resample", Some("Reading from another context resamples it: when an element touches several of the context read (a face's points, the faces around a point), how they become one value"),
                             resample, &[(xms_ice::Resample::Average, "Average"), (xms_ice::Resample::Sum, "Sum"), (xms_ice::Resample::Min, "Min"), (xms_ice::Resample::Max, "Max")]);
                }
            })
        }
        IceGraphNodeType::SetData {
            name,
            context,
            resample,
        } => group(ui, "Attribute", None, |f| {
            f.text(
                "Name",
                Some("P is the points, N the normals; any other name makes or sets an attribute (not intrinsic:…, which are read only)"),
                name,
                "P",
            );
            f.choice("Context", Some("Where the attribute is written. Auto: the graph's own context. Into another, each element there takes the values of the graph's elements it touches: a face its points, a point the faces around it, the object all of them"),
                     context, &[(None, "Auto"), (Some(Context::Point), "Point"), (Some(Context::Face), "Face"), (Some(Context::Corner), "Corner"), (Some(Context::Object), "Object")]);
            if context.is_some_and(|c| c != runs_over) && runs_over != Context::Object {
                f.choice("Resample", Some("Writing into another context resamples: when an element written touches several of the graph's (a face's points, the faces around a point), how their values become one"),
                         resample, &[(xms_ice::Resample::Average, "Average"), (xms_ice::Resample::Sum, "Sum"), (xms_ice::Resample::Min, "Min"), (xms_ice::Resample::Max, "Max")]);
            }
        }),
        IceGraphNodeType::Constant { value } => group(ui, "Value", None, |f| {
            value_row(f, "Value", value);
        }),
        IceGraphNodeType::Random { seed } => group(ui, "Random", None, |f| {
            f.row(
                "Seed",
                Some("Another seed, other values; the same seed gives the same values every time"),
                |ui| crate::properties::form::number(ui, None, seed, |d| d.speed(1)),
            );
        }),
        IceGraphNodeType::Scatter { seed, weight } => group(ui, "Scatter", None, |f| {
            f.row(
                "Seed",
                Some("Another seed, other places; the same seed gives the same places every time"),
                |ui| crate::properties::form::number(ui, None, seed, |d| d.speed(1)),
            );
            f.text("Weight", Some("A per-face or per-point number scaling how many land where (0 none there, 2 twice as many); empty, evenly by area"), weight, "");
        }),
        IceGraphNodeType::GetArrayData { name, context } if at_index => group(ui, "Attribute", None, |f| {
            f.text("Name", Some("The list the element the Index numbers holds: one stored with Set Data (a list per element, such as Near Points' Points kept by a capture), or any other attribute's one value as a list of one"), name, "P");
            f.choice("Context", Some("What the Index numbers: points, faces, corners. Auto: where the attribute is, points first"),
                     context, &[(None, "Auto"), (Some(Context::Point), "Point"), (Some(Context::Face), "Face"), (Some(Context::Corner), "Corner"), (Some(Context::Object), "Object")]);
        }),
        IceGraphNodeType::GetArrayData { name, context } if at_samples => group(ui, "Attribute", None, |f| {
            f.text("Name", Some("What each sample reads of the face it is on, kept as a list: P its points' positions, intrinsic:ptIndices their numbers, uv its corners'; intrinsic:triP the points the place is made from and intrinsic:bary their weights; a face's own attribute, a list of one"), name, "P");
            f.choice("Context", Some("Which of the face's elements: its points, its corners, the face itself, the object. Auto: the first that has the attribute"),
                     context, &[(None, "Auto"), (Some(Context::Point), "Point"), (Some(Context::Face), "Face"), (Some(Context::Corner), "Corner"), (Some(Context::Object), "Object")]);
        }),
        IceGraphNodeType::GetArrayData { name, context } => group(ui, "Attribute", None, |f| {
            f.text("Name", Some("The attribute each element reads as a list, every value it touches kept: P from Point, a face's points' positions; intrinsic:ptIndices, a face's point numbers; intrinsic:faceIndices, a point's faces"), name, "intrinsic:ptIndices");
            f.choice("Context", Some("Where the values are read from. Auto: where the attribute is (intrinsic:ptIndices: Point, intrinsic:faceIndices: Face). A face reads its points or corners, a point the faces or corners around it, a corner its point or face (a list of one); in an Object graph, every one, as the graph's array"),
                     context, &[(None, "Auto"), (Some(Context::Point), "Point"), (Some(Context::Face), "Face"), (Some(Context::Corner), "Corner"), (Some(Context::Object), "Object")]);
        }),
        IceGraphNodeType::RandomOrientation { seed } => group(ui, "Random", None, |f| {
            f.row(
                "Seed",
                Some("Another seed, other turns; the same seed gives the same turns every time"),
                |ui| crate::properties::form::number(ui, None, seed, |d| d.speed(1)),
            );
        }),
        IceGraphNodeType::GetReference { input, paths } => {
            group(ui, "Reference", None, |f| {
                f.row(
                    "Input",
                    Some("Which of the operator's reference inputs: 1 is the first after the scene"),
                    |ui| {
                        crate::properties::form::number(ui, None, input, |d| d.range(1..=64).speed(0.05))
                    },
                );
            });
            // The prims on that input, to pick from, as in a Prims Location tab.
            let there = references
                .get((*input as usize).saturating_sub(1))
                .map(Vec::as_slice)
                .unwrap_or_default();
            crate::properties::ui::locations_tab(
                ui,
                paths,
                there,
                selected,
                crate::properties::ui::TabKind::Names,
                None,
                None,
                &[],
            );
        }
        IceGraphNodeType::Instancer { path, seed, draw_mode } => group(ui, "Instancer", None, |f| {
            f.choice("Draw Mode", Some("How viewports draw the prototypes: as geometry, as their bounding boxes, or as axes at their origins. Written as model:drawMode on each prototype, so other USD viewers draw them so too; the Scene Explorer's right-click chooses for the Viewer alone"),
                     draw_mode, &[(crate::types::DrawMode::Default, "Geometry"), (crate::types::DrawMode::Bounds, "Bounding Box"), (crate::types::DrawMode::Origin, "Origin")]);
            f.text("Primitive Location", Some("Where the point instancer is made: a path (/root/instancer), or a name alone, beside the primitive the graph runs on (scatter on /set/ground is /set/scatter). Its prototypes go under it, in Prototypes"), path, "/root/instancer");
            f.row("Seed", Some("Which prototype each instance takes when Proto Indices is -1: another seed, other picks; the same seed, the same every time"), |ui| crate::properties::form::number(ui, None, seed, |d| d.speed(1)));
        }),
        IceGraphNodeType::Groom { op, .. } => crate::properties::ui::groom_rows(ui, &mut op.0),
        IceGraphNodeType::AddPoints { path } => group(ui, "Add Points", None, |f| {
            f.text("Primitive Location", Some("Where the points are added: a path (/root/points), or a name alone, beside the primitive the graph runs on (scattered on /set/ground is /set/scattered). Written to USD as a Points prim"), path, "/root/points");
        }),
        IceGraphNodeType::Ramp { ramp } => {
            if ramp_rows(ui, ramp_id, ramp) {
                resync = true;
            }
        }
        IceGraphNodeType::Compose { op } => group(ui, "Compose", None, |f| {
            let choices: Vec<(xms_ice::Compose, &str)> =
                xms_ice::Compose::ALL.iter().map(|c| (*c, c.label())).collect();
            if f.choice("Makes", Some("What it makes, and from what: numbers into a vector, a vector and a number into a bigger one, numbers into a rotation"), op, &choices) {
                resync = true;
            }
        }),
        IceGraphNodeType::Decompose { op } => group(ui, "Decompose", None, |f| {
            let choices: Vec<(xms_ice::Decompose, &str)> =
                xms_ice::Decompose::ALL.iter().map(|d| (*d, d.label())).collect();
            if f.choice("From", Some("What it takes apart, and into what: a vector into its numbers, or into a smaller vector and a number; a rotation into its numbers, or its axis and angle (degrees)"), op, &choices) {
                resync = true;
            }
        }),
        IceGraphNodeType::Compound {
            definition,
            version,
            editable,
            values,
            ..
        } => {
            // `$OPNAME` in its definition's name: this compound's.
            let _operator = crate::core::vars::operator(&node.name);
            (enter, back) = crate::properties::ui::definition_rows(
                ui,
                definition,
                *version,
                editable,
                "its outputs give nothing",
                browser,
                crate::file_browser::BrowseTarget::SaveIceDefinition(graph_id, node.id),
            );
            crate::properties::ui::promoted_groups(ui, &compound_params, values);
        }
        IceGraphNodeType::CompoundInput { name, value } => group(
            ui,
            "Port",
            Some("Inside a compound: what comes into the instance's input port of this name. The compound's ports are named by these nodes, top to bottom"),
            |f| {
                crate::properties::form::unprobed(|| f.text("Name", Some("The input port's name on the compound"), name, "Value"));
                value_with_type(f, "Value", value, Some("What the port holds while nothing is wired to the instance's"));
            },
        ),
        IceGraphNodeType::CompoundOutput { name } => group(
            ui,
            "Port",
            Some("Inside a compound: what goes out of the instance's output port of this name. Wired from an Execute (Set Data), the port is an Execute"),
            |f| {
                crate::properties::form::unprobed(|| f.text("Name", Some("The output port's name on the compound"), name, "Value"));
            },
        ),
        IceGraphNodeType::Parameter { name, default } => group(
            ui,
            "Parameter",
            Some("A value its ICE operator gives, by name, in the operator's parameters: what a scene compound can promote"),
            |f| {
                crate::properties::form::unprobed(|| f.text("Name", Some("What the ICE operator's parameters call it"), name, "parameter"));
                value_with_type(f, "Default", default, Some("Its value while the operator gives none"));
            },
        ),
        IceGraphNodeType::Snippet { text, run_over, references: rows } => {
            group(ui, "Snippet", Some("Code in ISL, the ICE Scripting Language: OSL's syntax and types, ICE's attributes (@P), lowered into ICE's own nodes. Ctrl+Enter or leaving the text applies it. Help > Documentation: ISL, ISL functions"), |f| {
                f.choice(
                    "Run Over",
                    Some("The elements its body runs over, once each: the graph's own context unless set (or pinned by its text's [[ string context = … ]])"),
                    run_over,
                    &[
                        (None, "The Graph's"),
                        (Some(Context::Point), "Point"),
                        (Some(Context::Face), "Face"),
                        (Some(Context::Corner), "Corner"),
                        (Some(Context::Object), "Object"),
                    ],
                );
            });
            if snippet_editor(ui, graph_id, node.id, text, &error) {
                resync = true;
            }
            // Under the code: a compound of it; in an ISnippet (whose own graph
            // stays locked), both made beside it, with its nodes too (done by
            // the scene's panel).
            let in_isnippet = ui.data(|d| d.get_temp::<bool>(in_isnippet_id())).unwrap_or(false);
            ui.horizontal(|ui| {
                let compound = ui.button("Make Compound").on_hover_text(if in_isnippet {
                    "This snippet as a compound, in an ICreationEngine beside the ISnippet, wired as it is: its free parameters the compound's ports. Save it as a definition from the compound's parameters to share it and find it in the add menu"
                } else {
                    "This snippet as a compound of its own: its free parameters its ports. Save it as a definition from the compound's parameters to share it and find it in the add menu"
                });
                if compound.clicked() {
                    if in_isnippet {
                        ui.data_mut(|d| d.insert_temp(make_ice_graph_id(), true));
                    } else {
                        as_compound = true;
                    }
                }
                if in_isnippet
                    && ui
                        .button("Make ICE Graph")
                        .on_hover_text("The nodes this snippet runs, as an ICreationEngine beside it, wired as it is: to see how it works, or to carry on in nodes")
                        .clicked()
                {
                    ui.data_mut(|d| d.insert_temp(make_ice_graph_id(), false));
                }
            });
            // Its geometry parameters with nothing wired: which prims of their
            // reference input each reads, as a Get Reference's rows.
            let reading: Vec<(String, usize)> = xms_ice::lang::parse(text)
                .map(|s| xms_ice::lang::ports(&s))
                .unwrap_or_default()
                .into_iter()
                .filter(|p| !p.output && node.inputs.iter().any(|i| i.name == p.name && i.connected_output.is_none()))
                .filter_map(|p| Some((p.name, p.reference?)))
                .collect();
            for (name, input) in reading {
                let at = match rows.iter().position(|r| r.name == name) {
                    Some(at) => at,
                    None => {
                        rows.push(crate::types::SnippetReference {
                            name: name.clone(),
                            paths: vec![],
                        });
                        rows.len() - 1
                    }
                };
                let there = references
                    .get(input.saturating_sub(1))
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                let title = format!("{name}: Prims on Reference {input}");
                crate::properties::ui::locations_tab(
                    ui,
                    &mut rows[at].paths,
                    there,
                    selected,
                    crate::properties::ui::TabKind::Names,
                    None,
                    Some(&title),
                    &[],
                );
            }
        }
        IceGraphNodeType::Math { .. }
        | IceGraphNodeType::Array { .. }
        | IceGraphNodeType::Concat
        | IceGraphNodeType::ClosestPoint
        | IceGraphNodeType::GetBounds
        | IceGraphNodeType::NearPoints => {}
    }
    if let Some(probe) = crate::properties::form::probed() {
        let now = serde_json::to_value(&node.node_type).unwrap_or_default();
        let was = serde_json::to_value(&before.node_type).ok();
        // Not its definition's own rows (an editable compound's name).
        let path = crate::keys_ui::probed_path(&now, was.as_ref()).filter(|p| !p.starts_with("editable/"));
        *node = before;
        match probe {
            crate::properties::form::Probe::Clicked(_, at) => {
                if let Some(path) = path {
                    let m = RowMenu {
                        node: node.id,
                        what: Row::Setting(
                            path,
                            crate::properties::form::row_choices(None),
                            crate::properties::form::row_group(),
                        ),
                        at,
                    };
                    ui.data_mut(|d| d.insert_temp(row_menu_id(), m));
                }
            }
            crate::properties::form::Probe::Finding(row) => crate::properties::form::found(row, path),
        }
    }
    if enter || back {
        let id = node.id;
        if back {
            super::compound::refresh_ports(graph, id);
        }
        if enter {
            ui.data_mut(|d| d.insert_temp(enter_id(), id));
        }
        return;
    }
    // A snippet made a compound of its own.
    if as_compound {
        let id = node.id;
        let told = match super::compound::snippet_compound(graph, id) {
            Ok(_) => "Made a compound of the snippet: its parameters are its ports. Save as Definition, in its parameters, to share it".into(),
            Err(e) => e,
        };
        ui.data_mut(|d| d.insert_temp(told_id(), told));
        return;
    }
    // Compose's and Decompose's ports follow what they make or take apart:
    // made again, wires kept by place; a snippet's follow its signature, kept
    // by name.
    if resync {
        let id = node.id;
        graph.resync_sockets(id);
        return;
    }
    // What each input holds while nothing is wired to it.
    let groom = matches!(node.node_type, IceGraphNodeType::Groom { .. });
    let free: Vec<usize> = node
        .inputs
        .iter()
        .enumerate()
        .filter(|(_, i)| i.connected_output.is_none() && i.value.is_some())
        .filter(|(_, i)| !(groom && doubles_a_setting(&i.name)))
        .map(|(k, _)| k)
        .collect();
    if !free.is_empty() {
        group(ui, "Inputs", Some("Used while nothing is wired in"), |f| {
            for k in free {
                let input = &mut node.inputs[k];
                let Some(value) = input.value.as_mut() else { continue };
                let top = f.ui.cursor().top();
                value_with_type(f, &input.name, value, None);
                // Right-clicked: its menu (Promote Input).
                let rows = egui::Rect::from_x_y_ranges(f.ui.max_rect().x_range(), top..=f.ui.cursor().top());
                let at = f.ui.input(|i| {
                    i.pointer
                        .secondary_clicked()
                        .then(|| i.pointer.interact_pos())
                        .flatten()
                });
                if let Some(at) = at.filter(|p| rows.contains(*p)) {
                    let m = RowMenu {
                        node: node.id,
                        what: Row::Input(k),
                        at,
                    };
                    f.ui.data_mut(|d| d.insert_temp(row_menu_id(), m));
                }
            }
        });
    }
    group_menu(ui.ctx(), graph);
}

/// A group's menu, opened by a right-click on its title: the node, the
/// group, where the pointer was.
#[derive(Clone)]
struct GroupMenu {
    node: NodeId,
    title: String,
    at: egui::Pos2,
}

fn group_menu_id() -> egui::Id {
    egui::Id::new("ice_group_menu")
}

/// Promote Group or Remove Group Promotion chosen: done once its rows are
/// found (`properties::form::seek_group`).
#[derive(Clone)]
struct GroupAsk {
    node: NodeId,
    title: String,
    remove: bool,
}

fn group_ask_id() -> egui::Id {
    egui::Id::new("ice_group_ask")
}

/// The menu of a group whose title was right-clicked in the parameters:
/// Promote Group promotes each of its settings into a group of its name,
/// Remove Group Promotion takes them back. What it did is told by the graph.
fn group_menu(ctx: &egui::Context, graph: &mut IceGraph) {
    let id = graph.selected_node;
    if let (Some((title, at)), Some(node)) = (crate::properties::form::group_clicked(), id) {
        ctx.data_mut(|d| d.insert_temp(group_menu_id(), GroupMenu { node, title, at }));
    }
    let editable = !locked(ctx, graph);
    if let Some(m) = ctx.data(|d| d.get_temp::<GroupMenu>(group_menu_id())) {
        let mut chosen = None;
        let area = egui::Area::new(group_menu_id())
            .order(egui::Order::Foreground)
            .fixed_pos(m.at)
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.label(egui::RichText::new(&m.title).small().weak());
                    let hint = "Locked: it follows its definition. Make Editable to change it";
                    if ui
                        .add_enabled(editable, egui::Button::new("Promote Group"))
                        .on_hover_text("Each of its settings a parameter, in a group of this name")
                        .on_disabled_hover_text(hint)
                        .clicked()
                    {
                        chosen = Some(false);
                    }
                    if ui
                        .add_enabled(editable, egui::Button::new("Remove Group Promotion"))
                        .on_disabled_hover_text(hint)
                        .clicked()
                    {
                        chosen = Some(true);
                    }
                });
            });
        let away = ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer();
        if let Some(remove) = chosen {
            let ask = GroupAsk {
                node: m.node,
                title: m.title.clone(),
                remove,
            };
            ctx.data_mut(|d| d.insert_temp(group_ask_id(), ask));
            crate::properties::form::seek_group(Some(m.title.clone()));
        }
        if chosen.is_some() || away || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.data_mut(|d| d.remove::<GroupMenu>(group_menu_id()));
        }
    }
    let Some(ask) = ctx.data(|d| d.get_temp::<GroupAsk>(group_ask_id())) else {
        return;
    };
    let done = |ctx: &egui::Context| {
        ctx.data_mut(|d| d.remove::<GroupAsk>(group_ask_id()));
        crate::properties::form::seek_group(None);
    };
    // Another node shown: nothing to do.
    if id != Some(ask.node) {
        done(ctx);
        return;
    }
    let Some(rows) = crate::properties::form::group_found(&ask.title) else {
        return;
    };
    done(ctx);
    let told = group_promoted(graph, ask.node, &ask.title, rows, ask.remove);
    ctx.data_mut(|d| d.insert_temp(told_id(), told));
}

/// Group `title`'s rows of node `id` (their paths and options) promoted, or
/// their promotion removed: each setting once, a list's rows the list. What
/// was done.
fn group_promoted(
    graph: &mut IceGraph,
    id: NodeId,
    title: &str,
    rows: Vec<(Option<String>, Vec<(String, serde_json::Value)>)>,
    remove: bool,
) -> String {
    let Some(node) = graph.nodes.iter().find(|n| n.id == id) else {
        return "That node is gone".into();
    };
    let name = node.name.clone();
    let v = serde_json::to_value(&node.node_type).unwrap_or_default();
    let mut paths: Vec<(String, Vec<(String, serde_json::Value)>)> = vec![];
    for (path, choices) in rows {
        let Some(path) = path.filter(|p| !p.starts_with("editable/")) else {
            continue;
        };
        let path = crate::compounds::whole_list(&v, &path);
        if !paths.iter().any(|(p, _)| *p == path) {
            paths.push((path, choices));
        }
    }
    let mut n = 0;
    let mut refused = None;
    for (path, choices) in paths {
        // Its name now: promoting can rename it (named as another).
        let name = graph
            .nodes
            .iter()
            .find(|m| m.id == id)
            .map_or(name.clone(), |m| m.name.clone());
        let promoted = graph
            .parameters
            .iter()
            .any(|p| p.targets.iter().any(|t| t.node == name && t.path == path));
        if remove && promoted {
            super::compound::remove_promotion(graph, &name, &path);
            n += 1;
        } else if !remove && !promoted {
            match super::compound::promote_setting(graph, id, &path, title, choices) {
                Ok(_) => n += 1,
                Err(e) => refused = refused.or(Some(e)),
            }
        }
    }
    let name = graph.nodes.iter().find(|m| m.id == id).map_or(name, |m| m.name.clone());
    match (remove, n) {
        (false, 0) if refused.is_some() => refused.unwrap_or_default(),
        (false, 0) => format!("Nothing in {title} to promote"),
        (true, 0) => format!("Nothing in {title} promoted"),
        (false, n) => format!("Promoted {n} of {name}'s {title}"),
        (true, n) => format!("{n} of {name}'s {title} its own again"),
    }
}

/// A row's menu, opened by a right-click on it in the parameters: the node,
/// the input or the setting (by its path), where the pointer was.
#[derive(Clone)]
struct RowMenu {
    node: NodeId,
    what: Row,
    at: egui::Pos2,
}

#[derive(Clone)]
enum Row {
    Input(usize),
    /// Its path, its options when it is a list, and its group (it is
    /// promoted into a group of that name).
    Setting(String, Vec<(String, serde_json::Value)>, String),
}

fn row_menu_id() -> egui::Id {
    egui::Id::new("ice_row_menu")
}

/// The menu of a row right-clicked in the parameters, while it is open: an
/// input's Promote Input, a setting's Promote or Remove Promotion. What it did
/// is told by the graph (`told_id`).
fn row_menu(ctx: &egui::Context, graph: &mut IceGraph) {
    let Some(m) = ctx.data(|d| d.get_temp::<RowMenu>(row_menu_id())) else {
        return;
    };
    let close = |ctx: &egui::Context| ctx.data_mut(|d| d.remove::<RowMenu>(row_menu_id()));
    let Some(node) = graph.nodes.iter().find(|n| n.id == m.node) else {
        close(ctx);
        return;
    };
    let title = match &m.what {
        Row::Input(k) => node.inputs.get(*k).map(|i| i.name.clone()),
        Row::Setting(path, ..) => Some(format!("{} {}", node.name, crate::core::keys::label(path))),
    };
    let Some(title) = title else {
        close(ctx);
        return;
    };
    let promoted = match &m.what {
        Row::Setting(path, ..) => graph
            .parameters
            .iter()
            .any(|p| p.targets.iter().any(|t| t.node == node.name && t.path == *path)),
        Row::Input(_) => false,
    };
    let node_name = node.name.clone();
    let editable = !locked(ctx, graph);
    let in_compound = !graph.outer.is_empty();
    let (mut promote, mut remove) = (false, false);
    let area = egui::Area::new(row_menu_id())
        .order(egui::Order::Foreground)
        .fixed_pos(m.at)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.label(egui::RichText::new(title).small().weak());
                match &m.what {
                    Row::Input(_) => promote = promote_button(ui, "Promote Input", editable, in_compound),
                    Row::Setting(..) if promoted => {
                        remove = ui
                            .add_enabled(editable, egui::Button::new("Remove Promotion"))
                            .on_hover_text("Its own value again, no longer the parameter's")
                            .clicked();
                    }
                    Row::Setting(..) => promote = promote_button(ui, "Promote", editable, in_compound),
                }
            });
        });
    let away = ctx.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer();
    let told = match (&m.what, promote, remove) {
        (Row::Input(k), true, _) => super::compound::promote_input(graph, m.node, *k),
        (Row::Setting(path, choices, group), true, _) => {
            Some(super::compound::promote_setting(graph, m.node, path, group, choices.clone()).unwrap_or_else(|e| e))
        }
        (Row::Setting(path, ..), _, true) => {
            super::compound::remove_promotion(graph, &node_name, path);
            Some(format!(
                "{node_name} {} is its own again",
                crate::core::keys::label(path)
            ))
        }
        _ => None,
    };
    if let Some(told) = told {
        ctx.data_mut(|d| d.insert_temp(told_id(), told));
    }
    if promote || remove || away || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close(ctx);
    }
}

/// Promote Input's button: inside a compound, the input a port of it; else a
/// parameter of the ICE operator. Not where the graph cannot be changed.
fn promote_button(ui: &mut egui::Ui, label: &str, editable: bool, in_compound: bool) -> bool {
    let what = if in_compound {
        "A port of the compound, its value this input's: a Compound Input wired in"
    } else {
        "A parameter of the ICE operator, in its parameters, its value this input's: a Parameter node wired in"
    };
    ui.add_enabled(editable, egui::Button::new(label))
        .on_hover_text(what)
        .on_disabled_hover_text("Locked: it follows its definition. Make Editable to change it")
        .clicked()
}

/// A value's type (a choice; changed, the value made of the new type) and the
/// value.
fn value_with_type(f: &mut crate::properties::form::Rows, label: &str, value: &mut xms_ice::Value, hint: Option<&str>) {
    use xms_ice::Value;
    let mut kind = value.ty();
    if f.choice(
        &format!("{label} type"),
        hint,
        &mut kind,
        &[
            (xms_ice::Ty::Float, "Scalar"),
            (xms_ice::Ty::Int, "Integer"),
            (xms_ice::Ty::Vec2, "2D Vector"),
            (xms_ice::Ty::Vec3, "3D Vector"),
            (xms_ice::Ty::Vec4, "4D Vector"),
            (xms_ice::Ty::Quat, "Rotation"),
            (xms_ice::Ty::Mat4, "Matrix"),
            (xms_ice::Ty::Bool, "Boolean"),
        ],
    ) {
        *value = match kind {
            xms_ice::Ty::Int => Value::Int(0),
            xms_ice::Ty::Vec2 => value.convert(xms_ice::Ty::Vec2).unwrap_or(Value::Vec2([0.0; 2])),
            xms_ice::Ty::Vec3 => value.convert(xms_ice::Ty::Vec3).unwrap_or(Value::Vec3([0.0; 3])),
            xms_ice::Ty::Vec4 => value.convert(xms_ice::Ty::Vec4).unwrap_or(Value::Vec4([0.0; 4])),
            // No rotation: (0, 0, 0, 1).
            xms_ice::Ty::Quat => Value::Quat([0.0, 0.0, 0.0, 1.0]),
            xms_ice::Ty::Mat4 => super::identity(),
            xms_ice::Ty::Bool => Value::Bool(false),
            _ => value.convert(xms_ice::Ty::Float).unwrap_or(Value::Float(0.0)),
        };
    }
    value_row(f, label, value);
}

/// Where the graph broke the last time it ran, and why: the node in this
/// graph, when there is one (inside a compound looked at, the node inside it
/// that broke; outside it, the compound holding that node). The graph that
/// ran is the outermost, while a compound's inside is looked at.
fn broken(graph: &IceGraph) -> Option<(Option<NodeId>, String)> {
    let top = graph.outer.first().map_or(graph, |o| &*o.graph);
    let (_, message) = top.error.lock().ok()?.clone()?;
    let way = top.broke.lock().ok()?.clone();
    let entered: Vec<NodeId> = graph.outer.iter().map(|o| o.instance).collect();
    let here = way
        .starts_with(&entered)
        .then(|| way.get(entered.len()).copied())
        .flatten();
    Some((here, message))
}

fn scene_locked_id() -> egui::Id {
    egui::Id::new("ice_scene_locked")
}

/// Whether the scene graph is inside a locked compound, so its ICE graphs
/// cannot be changed: set once a frame.
pub fn set_scene_locked(ctx: &egui::Context, locked: bool) {
    ctx.data_mut(|d| d.insert_temp(scene_locked_id(), locked));
}

/// Whether the graph cannot be changed: inside a locked ICE compound, or in
/// a locked scene compound.
fn locked(ctx: &egui::Context, graph: &IceGraph) -> bool {
    ctx.data(|d| d.get_temp::<bool>(scene_locked_id())).unwrap_or(false) || graph.entered().1
}

/// What a node's menu has to tell, until the graph is drawn.
fn told_id() -> egui::Id {
    egui::Id::new("ice_told")
}

/// Where a compound to go inside of waits, until the graph is drawn.
fn enter_id() -> egui::Id {
    egui::Id::new("ice_compound_enter")
}

/// A row editing one value, by its type.
pub fn value_row(f: &mut crate::properties::form::Rows, label: &str, value: &mut xms_ice::Value) {
    use xms_ice::Value;
    match value {
        Value::Bool(b) => {
            f.toggle(label, None, b);
        }
        Value::Int(i) => {
            f.row(label, None, |ui| {
                crate::properties::form::number(ui, None, i, |d| d.speed(1))
            });
        }
        Value::Float(x) => {
            f.drag(label, None, x, 0.01, "");
        }
        Value::Vec2(v) => {
            f.uv(label, None, v, 0.01);
        }
        Value::Vec3(v) => {
            f.xyz(label, None, v, 0.01, "");
        }
        Value::Vec4(v) | Value::Quat(v) => {
            f.row(label, None, |ui| {
                let before = *v;
                for c in v.iter_mut() {
                    crate::properties::form::number(ui, None, c, |d| d.speed(0.01));
                }
                crate::properties::form::moved_together(ui, &before, &mut v[..]);
            });
        }
        // Its axes and origin, a row each (its columns).
        Value::Mat4(m) => {
            for (k, row) in ["X Axis", "Y Axis", "Z Axis", "Origin"].iter().enumerate() {
                let mut v = [m[k * 4], m[k * 4 + 1], m[k * 4 + 2]];
                f.xyz(&format!("{label} {row}"), None, &mut v, 0.01, "");
                m[k * 4..k * 4 + 3].copy_from_slice(&v);
            }
        }
        // Made by Scatter on Surface, never typed in.
        Value::Sample(_) => {}
    }
}

// Main canvas

/// Draw an ICE tree and handle its editing and navigation, as the main network
/// does: Shift+drag or middle-drag pans, the wheel zooms toward the pointer, F
/// or A frames every node. A compound: double-click it, or select it and press
/// ↓, to go inside; ↑ comes back out. Returns whether the Up arrow asks to go
/// back up to the scene network, and what to tell.
pub fn draw_subnet_graph(ui: &mut egui::Ui, graph: &mut IceGraph) -> (bool, Option<String>) {
    let mut told = None;
    let (response, painter) = ui.allocate_painter(
        egui::Vec2::new(ui.available_width(), ui.available_height()),
        egui::Sense::click_and_drag(),
    );
    let canvas_rect = response.rect;
    // The types of the outputs, wired or not, for the ports and wires.
    graph.refresh_types();
    let mut collapsed: HashSet<NodeId> = ui.data(|d| d.get_temp(collapsed_id())).unwrap_or_default();
    let keys_free = response.hovered() && !ui.ctx().egui_wants_keyboard_input();

    // Up arrow: out of the compound looked at, else back up to the scene
    // network. Down arrow or Enter: inside the compound selected.
    if keys_free && ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
        if graph.outer.is_empty() {
            return (true, None);
        }
        return (false, super::compound::leave(graph));
    }
    let compound_selected = graph.selected_node.filter(|s| {
        graph
            .nodes
            .iter()
            .any(|n| n.id == *s && matches!(n.node_type, IceGraphNodeType::Compound { .. }))
    });
    let down = ui.input(|i| i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::Enter));
    if let Some(id) = compound_selected.filter(|_| keys_free && down) {
        ui.data_mut(|d| d.insert_temp(enter_id(), id));
    }

    // Delete or Backspace: the selected wire, else the selected nodes
    // Pointer anywhere over the canvas, nodes included, as in the main network.
    // Not with the pointer over a window above the graph (the file browser).
    let ptr_in_canvas = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| canvas_rect.contains(p) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
    if ptr_in_canvas
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
    {
        graph.delete_selected();
    }

    // Copy and paste (Ctrl+C, Ctrl+V; Cmd on macOS)
    // The selected nodes and the wires between them, pasted under the
    // pointer. egui gives Cmd+V as a Paste event (the clipboard's text),
    // not as a key.
    if ptr_in_canvas && !ui.ctx().egui_wants_keyboard_input() {
        let (copy, paste) = ui.input(|i| {
            let copy = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            let paste = i.events.iter().find_map(|e| match e {
                egui::Event::Paste(t) => Some(Some(t.clone())),
                egui::Event::Key {
                    key: egui::Key::V,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => Some(None),
                _ => None,
            });
            (copy, paste)
        });
        if copy {
            if let Some(text) = crate::graph_io::copy_ice(graph, &graph.selected_nodes) {
                ui.ctx().copy_text(text);
            }
        }
        // Ctrl+D (Cmd on macOS): the selected nodes duplicated, beside them
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::D)) {
            if let Some(text) = crate::graph_io::copy_ice(graph, &graph.selected_nodes) {
                crate::graph_io::paste_ice(graph, Some(&text), None);
            }
        }
        if let Some(text) = paste {
            let at = ui.input(|i| i.pointer.hover_pos()).map(|p| {
                egui::pos2(
                    (p.x - canvas_rect.min.x - graph.pan_offset.x) / graph.zoom,
                    (p.y - canvas_rect.min.y - graph.pan_offset.y) / graph.zoom,
                )
            });
            crate::graph_io::paste_ice(graph, text.as_deref(), at);
        }
    }

    // Tidy (Ctrl+L): laid out, then framed below.
    if tidy_key(ui, keys_free) {
        tidy(ui.ctx(), graph);
    }

    // Frame every node (F or A, or after Tidy)
    let asked = ui.ctx().data_mut(|d| {
        d.remove_temp::<bool>(egui::Id::new("ice_frame_request"))
            .unwrap_or(false)
    });
    if (asked || keys_free && ui.input(|i| i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::A)))
        && canvas_rect.width() > 40.0
        && !graph.nodes.is_empty()
    {
        let mut bounds = egui::Rect::NOTHING;
        for node in &graph.nodes {
            let lay = layout(node, collapsed.contains(&node.id));
            bounds = bounds.union(egui::Rect::from_min_size(node.position, lay.size));
        }
        let room = canvas_rect.size() - egui::vec2(60.0, 60.0);
        graph.zoom = (room.x / bounds.width()).min(room.y / bounds.height()).clamp(0.3, 1.5);
        graph.pan_offset = canvas_rect.size() * 0.5 - bounds.center().to_vec2() * graph.zoom;
        ui.ctx().request_repaint();
    }

    // Zoom (wheel, toward the pointer): over a node too, which takes the
    // hover from the canvas; not under a menu or window.
    if ui.rect_contains_pointer(canvas_rect) {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let cursor = ui.input(|i| i.pointer.hover_pos()).unwrap_or(canvas_rect.center());
            let (z0, pan0) = (graph.zoom, graph.pan_offset);
            let under = (cursor - canvas_rect.min - pan0) / z0; // canvas point under the pointer
            graph.zoom = (z0 * (1.0 + scroll * 0.002)).clamp(0.15, 4.0);
            graph.pan_offset = cursor - canvas_rect.min - under * graph.zoom;
        }
    }

    let pan = graph.pan_offset;
    let z = graph.zoom;
    let to_screen = |p: egui::Pos2| canvas_rect.min + p.to_vec2() * z + pan;
    let to_canvas = move |p: egui::Pos2| egui::Pos2::ZERO + (p - canvas_rect.min - pan) / z;

    // Light grey canvas with a fine grid that moves and scales with the view.
    painter.rect_filled(canvas_rect, 0.0, pal::BG());
    let step = GRID * z;
    if step >= 5.0 {
        let grid = egui::Stroke::new(1.0_f32, pal::GRID());
        let mut x = canvas_rect.min.x + pan.x.rem_euclid(step);
        while x < canvas_rect.max.x {
            painter.line_segment(
                [egui::pos2(x, canvas_rect.min.y), egui::pos2(x, canvas_rect.max.y)],
                grid,
            );
            x += step;
        }
        let mut y = canvas_rect.min.y + pan.y.rem_euclid(step);
        while y < canvas_rect.max.y {
            painter.line_segment(
                [egui::pos2(canvas_rect.min.x, y), egui::pos2(canvas_rect.max.x, y)],
                grid,
            );
            y += step;
        }
    }

    // Existing connections. A node dragged with Shift held over a wire it
    // can go into lights the wire; let go of, it goes in.
    let mut hovered: Option<ConnectionId> = None;
    let dropping = graph
        .dragging_node
        .filter(|_| ui.input(|i| i.modifiers.shift) && graph.selected_nodes.len() <= 1)
        .and_then(|d| graph.nodes.iter().find(|n| n.id == d))
        .map(|n| {
            let size = layout(n, collapsed.contains(&n.id)).size * z;
            (n.id, egui::Rect::from_min_size(to_screen(n.position), size))
        });
    graph.drop_on_wire = None;
    let mut drawn: Vec<(ConnectionId, egui::Pos2, egui::Pos2)> = Vec::new();
    for conn in &graph.connections.clone() {
        if let (Some(fn_), Some(tn)) = (
            graph.nodes.iter().find(|n| n.id == conn.from_node),
            graph.nodes.iter().find(|n| n.id == conn.to_node),
        ) {
            let fp = to_screen(output_socket_pos(fn_, conn.from_output, &collapsed));
            let tp = to_screen(input_socket_pos(tn, conn.to_input, &collapsed));
            drawn.push((conn.id, fp, tp));
            if let Some(ptr) = response.hover_pos() {
                if is_near_bezier_h(ptr, fp, tp, 10.0) {
                    hovered = Some(conn.id);
                }
            }
            if let Some((d, r)) = dropping {
                if graph.drop_on_wire.is_none() && graph.can_insert_on_wire(d, conn.id) && crosses_rect_h(r, fp, tp) {
                    graph.drop_on_wire = Some(conn.id);
                }
            }
            let colour = out_colour(graph, fn_.id, conn.from_output);
            // Selected, or a wire of the port picked to unplug: a band in the
            // selection colour under it.
            let picked = graph
                .unplug
                .as_ref()
                .is_some_and(|p| p.holds(conn.from_node, &conn.from_output, conn.to_node, &conn.to_input));
            if graph.selected_wire == Some(conn.id) || picked {
                draw_selected_wire_h(&painter, fp, tp, z);
            }
            let lit = hovered == Some(conn.id) || graph.drop_on_wire == Some(conn.id);
            draw_wire_h(&painter, fp, tp, colour, lit, z);
        }
    }
    // X held, a line dragged across wires: they come off when it ends.
    let (cutting, cut) = crate::graph_ports::Cut::track(ui, &response, &painter);
    if let Some(line) = cut {
        for (cid, fp, tp) in drawn {
            if crate::graph_ports::lines_cross(&line, &crate::graph_ports::wire_h(fp, tp, z)) {
                graph.remove_connection(cid);
            }
        }
    }
    // Click a wire: select it (Delete takes it off). Right-click: take it off.
    if let Some(cid) = hovered {
        if response.clicked() {
            graph.selected_wire = Some(cid);
            graph.selected_node = None;
            graph.selected_nodes.clear();
            graph.unplug = None;
        }
        if response.secondary_clicked() {
            graph.remove_connection(cid);
        }
    }

    // In-progress wire — use raw pointer pos, not response.hover_pos()
    if let Some((fid, fo)) = graph.connecting_from {
        if let Some(fn_) = graph.nodes.iter().find(|n| n.id == fid) {
            let fp = to_screen(output_socket_pos(fn_, fo, &collapsed));
            let ptr = ui.input(|i| i.pointer.hover_pos());
            let colour = out_colour(graph, fid, fo);
            if let Some(ptr) = ptr {
                draw_wire_h(&painter, fp, ptr, colour, false, z);
            }
        }
    }

    // Wires picked up off an output: from the pointer to their inputs.
    if let Some(ptr) = ui.input(|i| i.pointer.hover_pos()) {
        for (to, input) in &graph.carrying {
            if let Some(tn) = graph.nodes.iter().find(|n| n.id == *to) {
                draw_selected_wire_h(&painter, ptr, to_screen(input_socket_pos(tn, *input, &collapsed)), z);
            }
        }
    }

    // Cancel on Escape
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        graph.connecting_from = None;
        graph.unplug = None;
        graph.carrying.clear();
    }

    // Draw all nodes — sockets handle their own press/release via raw input
    let nodes_clone = graph.nodes.clone();
    for node in &nodes_clone {
        draw_subnet_node(ui, &painter, graph, node, &to_screen, &to_canvas, z, &mut collapsed);
    }
    // Where the graph broke, the last time it ran: a red ring on the node,
    // and why, along the top of the canvas.
    if let Some((here, message)) = broken(graph) {
        if let Some((id, node)) = here.and_then(|id| graph.nodes.iter().find(|n| n.id == id).map(|n| (id, n))) {
            let size = layout(node, collapsed.contains(&id)).size * z;
            let r = egui::Rect::from_min_size(to_screen(node.position), size).expand(3.0 * z);
            painter.rect_stroke(
                r,
                ROUNDING * z,
                egui::Stroke::new(2.0_f32, pal::ERROR()),
                egui::StrokeKind::Outside,
            );
        }
        painter.text(
            canvas_rect.left_top() + egui::vec2(8.0, 8.0),
            egui::Align2::LEFT_TOP,
            message,
            egui::FontId::proportional(12.0),
            pal::ERROR(),
        );
    }
    ui.data_mut(|d| d.insert_temp(collapsed_id(), collapsed));
    // Locked: a dark layer, and a change put back.
    if locked(ui.ctx(), graph) {
        painter.rect_filled(canvas_rect, 0.0, egui::Color32::from_black_alpha(90));
        painter.text(
            canvas_rect.left_bottom() + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "Locked: it follows its definition. Make Editable to change it",
            egui::FontId::proportional(12.0),
            egui::Color32::WHITE,
        );
    }

    // Cancel wire only if mouse released and no socket consumed it
    // (drag_stopped on the background canvas means we missed all sockets)
    if graph.connecting_from.is_some() && response.drag_stopped() {
        graph.connecting_from = None;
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
    }

    // Pan with Shift+drag or MMB
    let is_mmb = ui.input(|i| i.pointer.middle_down());
    let panning = ui.input(|i| i.modifiers.shift) || is_mmb;
    if response.dragged() && panning {
        graph.pan_offset += response.drag_delta();
    }

    // Box select: drag on the empty canvas
    let busy = panning || graph.connecting_from.is_some() || graph.dragging_node.is_some() || cutting;
    if response.drag_started_by(egui::PointerButton::Primary) && !busy {
        graph.marquee = response.interact_pointer_pos().map(to_canvas);
    }
    if let (Some(start), true) = (graph.marquee, response.dragged() && !busy) {
        if let Some(cur) = response.interact_pointer_pos().map(to_canvas) {
            let r = egui::Rect::from_two_pos(start, cur);
            let folded: HashSet<NodeId> = ui.data(|d| d.get_temp(collapsed_id())).unwrap_or_default();
            graph.selected_nodes = graph
                .nodes
                .iter()
                .filter(|n| {
                    r.intersects(egui::Rect::from_min_size(
                        n.position,
                        layout(n, folded.contains(&n.id)).size,
                    ))
                })
                .map(|n| n.id)
                .collect();
            graph.selected_node = graph.selected_nodes.first().copied();
            graph.selected_wire = None;
            crate::graph_ports::draw_marquee(
                &painter,
                egui::Rect::from_two_pos(to_screen(start), to_screen(cur)),
                false,
            );
        }
    }
    if response.drag_stopped() {
        graph.marquee = None;
    }

    // A click on the empty canvas: a picked port's wires come off, a wire
    // being drawn is let go of, nothing is selected.
    if response.clicked() && hovered.is_none() {
        if let Some(picked) = graph.unplug.take() {
            graph.unplug(&picked);
        }
        graph.connecting_from = None;
        graph.selected_node = None;
        graph.selected_nodes.clear();
        graph.selected_wire = None;
    }

    // Add a node: Tab or right-click on the canvas, as in every graph
    // A menu with a search line: ↓ and ↑ through what is found, Enter adds.
    let menu_id = egui::Id::new(("ice_add", graph.id.0));
    let mut menu_at: Option<egui::Pos2> = ui.data(|d| d.get_temp::<Option<egui::Pos2>>(menu_id)).flatten();
    let mut opened_now = false;
    if response.hovered()
        && hovered.is_none()
        && (response.secondary_clicked() || ui.input(|i| i.key_pressed(egui::Key::Tab)))
    {
        menu_at = ui.input(|i| i.pointer.hover_pos());
        opened_now = true;
    }
    if let Some(at) = menu_at {
        let mut close = false;
        let area = egui::Area::new(menu_id.with("area"))
            .fixed_pos(at)
            .order(egui::Order::Foreground)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(190.0);
                    match add_menu(ui, opened_now) {
                        Some(Added::Node(t)) => {
                            let name = match &t {
                                IceGraphNodeType::Compound { definition, .. } => definition.clone(),
                                t => crate::types::subnet_node_label(t).to_string(),
                            };
                            let id = graph.add_node(name, t, to_canvas(at));
                            graph.selected_node = Some(id);
                            close = true;
                        }
                        Some(Added::MakeCompound) => {
                            let mut ids = graph.selected_nodes.clone();
                            ids.extend(graph.selected_node);
                            told = Some(match super::compound::make_compound(graph, &ids, "Compound") {
                                Ok(_) => "Made a compound: double-click it, or ↓, to go inside".into(),
                                Err(e) => e,
                            });
                            close = true;
                        }
                        None => {}
                    }
                });
            });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if !opened_now
            && ui.input(|i| i.pointer.any_click())
            && !area.response.contains_pointer()
            && !ui.ctx().any_popup_open()
        {
            close = true;
        }
        if close {
            menu_at = None;
        }
    }
    ui.data_mut(|d| d.insert_temp(menu_id, menu_at));
    if let Some(m) = ui.data(|d| d.get_temp::<String>(told_id())) {
        ui.data_mut(|d| d.remove::<String>(told_id()));
        told = Some(m);
    }
    // A compound double-clicked, or ↓: inside it.
    if let Some(id) = ui.data(|d| d.get_temp::<NodeId>(enter_id())) {
        ui.data_mut(|d| d.remove::<NodeId>(enter_id()));
        told = Some(super::compound::enter(graph, id).unwrap_or_else(|e| e));
    }
    if super::compound::keep_locked(graph) {
        told = Some("Locked: it follows its definition. Make Editable to change it here".into());
    }
    (false, told)
}

/// Every node the add menu offers: its category, the node as it is made, and a
/// line on what it does.
pub(crate) fn catalog() -> Vec<(&'static str, IceGraphNodeType, &'static str)> {
    use xms_ice::{Math, Value};
    let mut out = vec![
        ("Data Access", IceGraphNodeType::get("P"), "Read an attribute of the geometry: P (the points) or any other by name, in the graph's context or from another (a face reading its points). Wire an Index alone (element numbers: Near Points' Points) to read at those elements, Houdini's point(); an Index (a Face Index: Scatter on Surface's, Closest Point on Surface's, or stored) with its Param UV to read at that place instead, blended from the corners there, Houdini's primuv(); in the graph's space"),
        ("Data Access", IceGraphNodeType::set("P"), "Write an attribute; its Execute goes into the Execution Ports"),
        ("Constants", IceGraphNodeType::Constant { value: Value::Float(0.0) }, "A number"),
        ("Constants", IceGraphNodeType::Constant { value: Value::Int(0) }, "A whole number"),
        ("Constants", IceGraphNodeType::Constant { value: Value::Vec2([0.0; 2]) }, "Two numbers"),
        ("Constants", IceGraphNodeType::Constant { value: Value::Vec3([0.0; 3]) }, "Three numbers: a position, a direction, a colour"),
        ("Constants", IceGraphNodeType::Constant { value: Value::Vec4([0.0; 4]) }, "Four numbers"),
        ("Constants", IceGraphNodeType::Constant { value: Value::Bool(false) }, "True or false"),
        ("Constants", IceGraphNodeType::Constant { value: Value::Quat([0.0, 0.0, 0.0, 1.0]) }, "A rotation (i, j, k, real); none by default"),
        ("Constants", IceGraphNodeType::Constant { value: super::identity() }, "A matrix: three axes and an origin; the identity by default"),
        ("Random", IceGraphNodeType::Random { seed: 0 }, "A random value between Min and Max, one per element; with a Count, an array of that many. Wire a Seed (ptIndex, an id, a face's index) to say what each is drawn for"),
        ("Geometry", IceGraphNodeType::Scatter { seed: 0, weight: String::new() }, "Places on the surface, spread evenly by area, or along curves by length (or by a weight attribute), in an Object graph: their positions, the normals there, and each place as its Face Index and Param UV (Houdini's parametric coordinates), each an array"),
        ("Data Access", IceGraphNodeType::GetArrayData { name: "intrinsic:ptIndices".into(), context: None }, "Read an attribute as a list per element, every value it touches kept: a face's point numbers (ptIndices), its points' positions (P from Point), a point's faces (faceIndices). Array Size, Select in Array, Sum and Average make one value of each; maths works item by item. Wire a Polygon and Param UV into it to read, at each, the values of the face (or curve) it is on: its points' P, ptIndices, its corners' uv; triP and bary are the corners the place is made from and their weights"),
        ("Geometry", IceGraphNodeType::GetBounds, "The box around the prims of a reference input (Geometry: Get Reference; a group: what is below it), in this graph's space: its Min and Max corners, one value each. For framing a camera on them, centring or sizing by them"),
        ("Geometry", IceGraphNodeType::ClosestPoint, "The nearest places on reference meshes and curves (Geometry: Get Reference) to each Origin (P, per point), within a Radius (0: anywhere): each as its Face Index and Param UV (Houdini's xyzdist), to read with Get Data or store, and how far each is. For deformers: shrink-wrap, stick to a body, bind and carry, blend by distance"),
        ("Geometry", IceGraphNodeType::NearPoints, "The points nearest each Origin (P, per point), of reference prims (Geometry: Get Reference) or, unwired, the graph's own: up to a Count (0: every one within the Radius), within a Radius (0: anywhere), nearest first (Houdini's nearpoints). A list per point of their numbers (ptIndex) and how far each is: Select in Array, Array Size, Sum and Average make one value; searching its own points, a point finds itself first. For neighbours: smoothing, relaxing, clumping, falloffs"),
        ("Random", IceGraphNodeType::RandomOrientation { seed: 0 }, "Random rotations up along the normals given and turned at random: one per point or face (an orient attribute), or an array of them from Scatter's normals (an Instancer's orientations). Wire a Seed to say what each is drawn for"),
        ("Data Access", IceGraphNodeType::GetReference { input: 1, paths: vec![] }, "Prims on one of the operator's reference inputs, by path (an array): all, or those its rows name, picked from the scene wired there"),
        ("Geometry", IceGraphNodeType::AddPoints { path: "/root/points".into() }, "Points added to the stage: a Points primitive at the Primitive Location you choose, a point at each of the Positions (Scatter on Surface's), with Widths (one for all or an array; 0: the Viewer's own size); an Execute"),
        ("Geometry", IceGraphNodeType::Instancer { path: "/root/instancer".into(), seed: 0, draw_mode: crate::types::DrawMode::Default }, "A point instancer, as USD's: prototypes (paths) at positions, with proto indices, orientations and scales, at the Primitive Location you choose; an Execute"),
    ];
    for (op, what) in crate::core::groom_ice::kinds() {
        out.push((
            "Groom",
            IceGraphNodeType::Groom {
                op: crate::core::groom_ice::GroomOp(Box::new(op)),
                on: true,
            },
            what,
        ));
    }
    out.push(("Math", IceGraphNodeType::Ramp { ramp: xms_ice::ramp::RampOp::float() }, "A float through a ramp: In, 0 to 1 along it, mapped by its keys (a width along a curve, a falloff, a remap). Edit the keys in its parameters"));
    out.push(("Math", IceGraphNodeType::Ramp { ramp: xms_ice::ramp::RampOp::colour() }, "A colour from a ramp: In, 0 to 1 along it, mapped by its keys to a colour (colour by age, by height). Edit the keys in its parameters"));
    out.push(("Math", IceGraphNodeType::Compose { op: xms_ice::Compose::Vec3 }, "A vector from its parts: numbers into a 2D, 3D or 4D vector, a vector and a number into a bigger one, numbers into a rotation. Choose in its parameters"));
    out.push(("Math", IceGraphNodeType::Decompose { op: xms_ice::Decompose::Vec3 }, "A vector taken apart, an output per part: into its numbers, or a smaller vector and a number; a rotation into its numbers, or its axis and angle. Choose in its parameters"));
    for op in xms_ice::ArrayOp::ALL {
        out.push(("Arrays", IceGraphNodeType::Array { op }, ""));
    }
    out.push(("Compounds", IceGraphNodeType::CompoundInput { name: "Value".into(), value: Value::Float(0.0) }, "Inside a compound: what comes into its input port of this name, its value while nothing is wired to the instance's"));
    out.push((
        "Compounds",
        IceGraphNodeType::CompoundOutput { name: "Value".into() },
        "Inside a compound: what goes out of its output port of this name",
    ));
    out.push(("Data Access", IceGraphNodeType::Parameter { name: "parameter".into(), default: Value::Float(0.0) }, "A value the ICE operator gives in its parameters, by name; its default until set. A scene compound can promote it"));
    out.push((
        "Snippets",
        IceGraphNodeType::Snippet {
            text: super::SNIPPET.into(),
            run_over: None,
            references: vec![],
        },
        "Code in a node: OSL's syntax and types with ICE's attributes (@P, get_data), lowered into ICE's own nodes. Its parameters are its ports",
    ));
    for (_, hint, text) in super::SNIPPET_EXAMPLES {
        out.push((
            "Snippets",
            IceGraphNodeType::Snippet {
                text: text.into(),
                run_over: None,
                references: vec![],
            },
            hint,
        ));
    }
    out.push(("Arrays", IceGraphNodeType::Concat, "Arrays one after the other, all of one type (paths of two Get References, positions of two scatters); single values join as one element. Wiring the last input adds another"));
    out.push(("Matrix", IceGraphNodeType::Compose { op: xms_ice::Compose::Matrix }, "A matrix from three axes and an origin: a frame (tangent, normal, bitangent and a position). Its columns are the axes and the origin"));
    out.push((
        "Matrix",
        IceGraphNodeType::Decompose {
            op: xms_ice::Decompose::Matrix,
        },
        "A matrix taken apart into its three axes and its origin",
    ));
    for op in Math::ALL {
        let about = match op {
            Math::Distance => "How far apart two positions are",
            Math::Invert => "A matrix's inverse: from its frame back to where it is from",
            Math::Transpose => "A matrix's transpose: the inverse of a frame's turn (its axes unit and at right angles), cheaper than inverting",
            Math::TransformPoint => "A position through a matrix: turned, scaled and moved (into the frame's parent space)",
            Math::TransformVector => "A direction through a matrix: turned and scaled, not moved",
            Math::Multiply => "Multiply numbers or vectors; scale a vector; combine two rotations, or two matrices (the right one applies first)",
            Math::Less | Math::LessOrEqual | Math::Greater | Math::GreaterOrEqual => "Two numbers compared: a boolean, per element",
            Math::Equal | Math::NotEqual => "Whether two values of one type (booleans, numbers, vectors) are the same",
            Math::And | Math::Or | Math::Not => "Booleans combined, or turned over",
            Math::Select => "If True where the Condition holds, If False where it does not: per element, any type (the two of one)",
            Math::Mod => "The remainder of A divided by B, never negative for a positive B (OSL's mod); ints or numbers",
            Math::Atan2 => "The angle, in radians, of a direction given as Y and X",
            Math::Sign => "-1, 0 or 1, by the number's sign",
            Math::Perlin => "OSL's Perlin noise of a position, about -1 to 1: the same value an OSL shader's snoise(p) gives there",
            Math::Simplex => "OSL's simplex noise of a position, about -1 to 1: smoother than Perlin's, without its grid",
            Math::CellNoise => "OSL's cell noise: one value from 0 to 1 per unit cube of the position, the same all through it",
            Math::ToInt => "A number or boolean as an integer: a float cut towards zero (2.7 is 2, -2.7 is -2); Round, Floor or Ceiling it first to choose",
            Math::ToFloat => "An integer or boolean as a float (true is 1)",
            Math::ToVector => "A number as a vector, the same in X, Y and Z",
            _ => "",
        };
        let category = match op {
            Math::Invert | Math::Transpose | Math::TransformPoint | Math::TransformVector => "Matrix",
            Math::Less
            | Math::LessOrEqual
            | Math::Greater
            | Math::GreaterOrEqual
            | Math::Equal
            | Math::NotEqual
            | Math::And
            | Math::Or
            | Math::Not
            | Math::Select => "Logic",
            Math::Perlin | Math::Simplex | Math::CellNoise => "Noise",
            Math::ToInt | Math::ToFloat | Math::ToVector => "Convert",
            _ => "Math",
        };
        out.push((category, IceGraphNodeType::Math { op }, about));
    }
    out
}

/// The add menu: a search line, then the nodes by category. The node chosen, if
/// one was.
/// What the add menu adds: a node, or the selected nodes made a compound.
#[derive(Clone)]
enum Added {
    Node(IceGraphNodeType),
    MakeCompound,
}

/// An entry of the add menu: its category, its label, a line on what it does.
struct Entry {
    category: String,
    label: String,
    hint: String,
    added: Added,
}

/// A node's name in the add menu: an example snippet by its example's.
pub(crate) fn menu_label(t: &IceGraphNodeType) -> String {
    match t {
        IceGraphNodeType::Snippet { text, .. } => super::SNIPPET_EXAMPLES
            .iter()
            .find(|(_, _, example)| example == text)
            .map_or("Snippet".into(), |(name, _, _)| name.to_string()),
        t => crate::types::subnet_node_label(t).into(),
    }
}

/// Every node the add menu makes, compounds included, with its entry's
/// group and label (Python's `create_node`).
#[cfg_attr(not(feature = "python"), allow(dead_code))]
pub(crate) fn types() -> Vec<(String, String, IceGraphNodeType)> {
    entries()
        .into_iter()
        .filter_map(|e| match e.added {
            // The label after its icon
            Added::Node(t) => Some((
                e.category,
                e.label.split_once("  ").map_or(e.label.clone(), |(_, l)| l.to_string()),
                t,
            )),
            Added::MakeCompound => None,
        })
        .collect()
}

/// Every entry of the add menu: the nodes, Make Compound, and the library's
/// ICE compounds.
fn entries() -> Vec<Entry> {
    let mut out: Vec<Entry> = catalog()
        .into_iter()
        .map(|(category, t, hint)| Entry {
            category: category.into(),
            label: format!("{}  {}", crate::types::subnet_node_icon(&t), menu_label(&t)),
            hint: hint.into(),
            added: Added::Node(t),
        })
        .collect();
    out.push(Entry {
        category: "Geometry".into(),
        label: "∥  Tangent".into(),
        hint: "Each point's (or corner's) tangent, as the Tangents operator makes it: along U of the texture coordinates on a mesh (st, else any; its edges with none), along the curve on curves. Get Data of intrinsic:tangent; in a snippet, @intrinsic:tangent".into(),
        added: Added::Node(IceGraphNodeType::get(xms_geo::intrinsics::TANGENT)),
    });
    out.push(Entry {
        category: "Compounds".into(),
        label: format!("{}  Make Compound", crate::icons::DIAMOND),
        hint: "The selected nodes as one compound, the wires crossing the selection its ports: double-click it, or ↓, to go inside".into(),
        added: Added::MakeCompound,
    });
    for f in crate::compounds::library().of_context(crate::compounds::Context::Ice) {
        let d = &f.definition;
        let names = |ports: &[crate::compounds::Port]| ports.iter().map(|p| p.name.clone()).collect();
        out.push(Entry {
            category: "Compounds".into(),
            label: format!(
                "{}  {}",
                if d.icon.is_empty() {
                    crate::icons::DIAMOND
                } else {
                    d.icon.as_str()
                },
                d.name
            ),
            hint: d.help.clone(),
            added: Added::Node(IceGraphNodeType::Compound {
                definition: d.name.clone(),
                version: d.version,
                hash: d.hash(),
                inputs: names(&d.inputs),
                outputs: names(&d.outputs),
                values: Default::default(),
                editable: None,
            }),
        });
    }
    out
}

fn add_menu(ui: &mut egui::Ui, opened_now: bool) -> Option<Added> {
    let search_id = egui::Id::new("ice_add_search");
    let mut search: String = if opened_now {
        String::new()
    } else {
        ui.data(|d| d.get_temp(search_id)).unwrap_or_default()
    };
    let field = ui.add(
        egui::TextEdit::singleline(&mut search)
            .hint_text("Search nodes")
            .desired_width(180.0),
    );
    if opened_now {
        field.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(search_id, search.clone()));
    ui.separator();
    let all = entries();
    let words = search.trim().to_lowercase();
    let mut chosen = None;
    if !words.is_empty() {
        let found: Vec<&Entry> = all
            .iter()
            .filter(|e| {
                let text = format!("{} {} {}", e.label, e.category, e.hint).to_lowercase();
                words.split_whitespace().all(|w| text.contains(w))
            })
            .collect();
        let (hi, moved, enter) =
            crate::menus::search_keys(ui, egui::Id::new("ice_add_pick"), &words, found.len(), opened_now);
        for (k, e) in found.iter().enumerate() {
            let mut r = ui.selectable_label(k == hi, format!("{}   {}", e.label, e.category));
            if !e.hint.is_empty() {
                r = r.on_hover_text(e.hint.as_str());
            }
            if moved && k == hi {
                r.scroll_to_me(None);
            }
            if r.clicked() {
                chosen = Some(e.added.clone());
            }
        }
        if found.is_empty() {
            ui.label("No node by that name");
        }
        if enter {
            chosen = found.get(hi).map(|e| e.added.clone());
        }
        return chosen;
    }
    // Categories, each a submenu, as in the scene graph's menu.
    let mut categories: Vec<&str> = vec![];
    for e in &all {
        if !categories.contains(&e.category.as_str()) {
            categories.push(&e.category);
        }
    }
    for category in categories {
        crate::menus::menu(ui, category, |ui| {
            for e in all.iter().filter(|e| e.category == category) {
                let mut r = ui.button(e.label.as_str());
                if !e.hint.is_empty() {
                    r = r.on_hover_text(e.hint.as_str());
                }
                if r.clicked() {
                    chosen = Some(e.added.clone());
                    ui.close();
                }
            }
        });
    }
    chosen
}

/// A type's colour on ports and wires; Execute and what is not known yet are
/// dark grey.
fn ty_colour(t: Option<xms_ice::Ty>) -> egui::Color32 {
    use crate::type_colours::DataType;
    use xms_ice::Ty;
    match t {
        Some(Ty::Float) => DataType::Float,
        Some(Ty::Int) => DataType::Integer,
        Some(Ty::Bool) => DataType::Boolean,
        Some(Ty::Vec2 | Ty::Vec3) => DataType::Vector,
        // Four numbers, and a rotation (a quaternion).
        Some(Ty::Vec4 | Ty::Quat) => DataType::Vector4,
        Some(Ty::Mat4) => DataType::Matrix,
        Some(Ty::Sample | Ty::Token) => DataType::Other,
        None => DataType::Other,
    }
    .colour()
}

/// An output's colour: the type it gives, as the graph's last run found it; an
/// array's own colour whatever it holds (its port says what).
fn out_colour(graph: &IceGraph, node: NodeId, output: usize) -> egui::Color32 {
    if graph.output_is_array(node, output) || strands_out(graph, node, output) {
        return pal::ARRAY();
    }
    ty_colour(graph.output_type(node, output))
}

/// A groom node's Strands output: curves, an array of strands, though the
/// engine (which never runs groom nodes) knows it only as a placeholder.
fn strands_out(graph: &IceGraph, node: NodeId, output: usize) -> bool {
    graph.nodes.iter().find(|n| n.id == node).is_some_and(|n| {
        matches!(n.node_type, IceGraphNodeType::Groom { .. })
            && n.outputs.get(output).is_some_and(|o| o.name == "Strands")
    })
}

/// What an output gives, for its port's tooltip: "3D vector", "array of surface
/// samples"…
fn out_text(graph: &IceGraph, node: NodeId, output: usize) -> String {
    if strands_out(graph, node, output) {
        return "strands: curves, an array of points each".into();
    }
    let Some(ty) = graph.output_type(node, output) else {
        let execute = graph
            .nodes
            .iter()
            .find(|n| n.id == node)
            .and_then(|n| n.outputs.get(output))
            .is_some_and(|o| o.value_hint == "Execute");
        return if execute {
            "execute".into()
        } else {
            "not known yet (the graph has not run)".into()
        };
    };
    if graph.output_is_array(node, output) {
        format!("array of {}s", ty.name())
    } else {
        ty.name().into()
    }
}

/// What an input takes, for its port's tooltip: what is wired into it, or the
/// type of its own value.
fn in_text(graph: &IceGraph, input: &super::IceGraphInputSocket) -> String {
    if input.value_hint == "Execute" {
        return "execute".into();
    }
    match (input.connected_output, input.value) {
        (Some((from, out)), _) => out_text(graph, from, out),
        (None, Some(v)) => format!("{} (its own value)", v.ty().name()),
        (None, None) => "nothing wired".into(),
    }
}

/// An input's colour: what is wired into it, or the value it holds.
fn in_colour(graph: &IceGraph, input: &super::IceGraphInputSocket) -> egui::Color32 {
    if input.value_hint == "Execute" {
        return pal::OTHER();
    }
    match input.connected_output {
        Some((from, out)) => out_colour(graph, from, out),
        None => ty_colour(input.value.map(|v| v.ty())),
    }
}

// Single node

#[allow(clippy::too_many_arguments)]
fn draw_subnet_node(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    graph: &mut IceGraph,
    node: &IceGraphNode,
    to_screen: &impl Fn(egui::Pos2) -> egui::Pos2,
    to_canvas: &impl Fn(egui::Pos2) -> egui::Pos2,
    z: f32,
    collapsed: &mut HashSet<NodeId>,
) {
    let id = node.id;
    let folded = collapsed.contains(&id);
    let np = to_screen(node.position);
    let lay = layout(node, folded);
    let rect = egui::Rect::from_min_size(np, lay.size * z);
    let font = |pt: f32| egui::FontId::proportional(pt * z);
    let is_sel = graph.selected_node == Some(id) || graph.selected_nodes.contains(&id);
    let body = tint(&node.node_type);
    let (ink, ink_type) = inks(body);

    // A grey ring, the body, a dark edge; the selection blue around it when
    // selected, wide enough to see at any zoom.
    let w = crate::node_graph::ui::ring_width(z, is_sel);
    let ring = rect.expand(w);
    painter.rect_filled(
        ring,
        if ROUNDING > 0.0 { ROUNDING * z + w } else { 0.0 },
        if is_sel { pal::SELECTED() } else { pal::FRAME() },
    );
    painter.rect_filled(rect, ROUNDING * z, body);
    painter.rect_stroke(
        rect,
        ROUNDING * z,
        egui::Stroke::new(1.0_f32, pal::RIM()),
        egui::StrokeKind::Middle,
    );

    // Two-line title: the node's own name in bold (drawn twice, a hair
    // apart), its type in small dim text beneath. Collapsed, only the name.
    let name_y = if folded {
        np.y + FOLDED_H * 0.5 * z
    } else {
        np.y + 12.0 * z
    };
    for dx in [0.0, 0.6] {
        painter.text(
            egui::pos2(np.x + (7.0 + dx) * z, name_y),
            egui::Align2::LEFT_CENTER,
            &node.name,
            font(TITLE_PT),
            ink,
        );
    }
    if !folded {
        painter.text(
            egui::pos2(np.x + 7.0 * z, np.y + 25.0 * z),
            egui::Align2::LEFT_CENTER,
            title_text(node),
            font(TYPE_PT),
            ink_type,
        );
        // A thin line between the title and the ports, short of the edges.
        let y = np.y + TITLE_H * z - 0.5;
        painter.line_segment(
            [egui::pos2(rect.min.x + 4.0 * z, y), egui::pos2(rect.max.x - 4.0 * z, y)],
            egui::Stroke::new(1.0_f32, pal::DIVIDER()),
        );
    }

    // A constant's value, under the title.
    if let (false, Some(v)) = (folded, value_text(node)) {
        painter.text(
            egui::pos2(np.x + 7.0 * z, np.y + (TITLE_H + ROW_H * 0.5) * z),
            egui::Align2::LEFT_CENTER,
            v,
            egui::FontId::monospace(LABEL_PT * z),
            ink,
        );
    }

    // The collapse box, at the right of the title.
    let fold_rect = egui::Rect::from_center_size(
        egui::pos2(
            rect.max.x - 11.0 * z,
            np.y + (if folded { FOLDED_H * 0.5 } else { 12.0 }) * z,
        ),
        egui::vec2(11.0, 9.0) * z,
    );
    draw_fold_box(painter, fold_rect);

    // IMPORTANT: title bar allocated FIRST → lowest hit-test priority
    // The whole node, so a click or drag on its body selects or moves it
    // rather than starting a box on the canvas.
    let dr = ui.allocate_rect(rect, egui::Sense::click_and_drag());
    let fold = ui
        .allocate_rect(fold_rect.expand(2.0 * z), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if folded { "Expand" } else { "Collapse" });
    if fold.clicked() {
        if !collapsed.remove(&id) {
            collapsed.insert(id);
        }
    }

    // Output ports (right edge) — allocated before inputs, highest priority
    for (i, out) in node.outputs.iter().enumerate() {
        let sp = np + lay.outputs[i] * z;
        let hit = egui::Rect::from_center_size(sp, egui::Vec2::splat((SOCK_HIT * z).max(10.0)));
        let sr = ui
            .allocate_rect(hit, egui::Sense::click_and_drag())
            .on_hover_text(out_text(graph, id, i));
        let wiring = graph.connecting_from == Some((id, i));
        draw_port(painter, sp, out_colour(graph, id, i), sr.hovered() || wiring, z);
        if !folded {
            painter.text(
                egui::pos2(sp.x - 7.0 * z, sp.y),
                egui::Align2::RIGHT_CENTER,
                &out.name,
                font(LABEL_PT),
                ink,
            );
        }

        // Fire on the very first frame of press
        if sr.drag_started() || (sr.is_pointer_button_down_on() && graph.connecting_from.is_none()) {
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
        if sr.contains_pointer() && ui.input(|s| s.pointer.primary_released()) && !graph.carrying.is_empty() {
            for (to, input) in std::mem::take(&mut graph.carrying) {
                if to != id {
                    graph.add_connection(id, i, to, input);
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
            crate::graph_ports::draw_picked(painter, sp, PORT_R * z.max(0.6));
        }
    }

    // Input ports (left edge)
    let lone = node.inputs.len() == 1;
    for (i, inp) in node.inputs.iter().enumerate() {
        let sp = np + lay.inputs[i] * z;
        let hit = egui::Rect::from_center_size(sp, egui::Vec2::splat((SOCK_HIT * z).max(10.0)));
        let sr = ui
            .allocate_rect(hit, egui::Sense::click_and_drag())
            .on_hover_text(in_text(graph, inp));
        // A wire carried to a node of one input goes in anywhere along its
        // row, across the node: no aiming at the dot. Only while carrying
        // one, so the node still takes clicks and drags.
        let drop = if lone && graph.connecting_from.is_some() {
            egui::Rect::from_min_max(
                egui::pos2(hit.left(), hit.top()),
                egui::pos2(rect.right(), hit.bottom()),
            )
        } else {
            hit
        };
        let over = ui
            .input(|s| s.pointer.hover_pos())
            .is_some_and(|p| drop.contains(p) && ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
        // Hovered while a wire is being drawn: a target.
        let target = (sr.hovered() || over) && graph.connecting_from.is_some();
        draw_port(painter, sp, in_colour(graph, inp), target, z);
        if !folded {
            painter.text(
                egui::pos2(sp.x + 7.0 * z, sp.y),
                egui::Align2::LEFT_CENTER,
                &inp.name,
                font(LABEL_PT),
                ink,
            );
        }

        // Complete wire: mouse released while this socket is hovered.
        // Use raw input so the canvas response can't steal the release.
        // Dragged with a wire in it: the wire picked up, its end following
        // the pointer, to go into another input or, let go of over the
        // canvas, nowhere.
        if sr.drag_started_by(egui::PointerButton::Primary) && graph.connecting_from.is_none() {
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
        let released = ui.input(|s| s.pointer.primary_released());
        if released && (sr.contains_pointer() || (over && graph.connecting_from.is_some())) {
            if let Some((fn_, fo)) = graph.connecting_from {
                if fn_ != id {
                    graph.add_connection(fn_, fo, id, i);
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
            crate::graph_ports::draw_picked(painter, sp, PORT_R * z.max(0.6));
        }
    }

    // Title bar interactions (lowest priority — allocated first)
    // A click selects the node; Shift+click adds it to the selection.
    if dr.clicked() {
        graph.unplug = None;
        graph.selected_wire = None;
        if ui.input(|i| i.modifiers.shift) {
            if let Some(k) = graph.selected_nodes.iter().position(|n| *n == id) {
                graph.selected_nodes.remove(k);
            } else {
                // The node selected before joins too.
                if let Some(s) = graph.selected_node {
                    if !graph.selected_nodes.contains(&s) {
                        graph.selected_nodes.push(s);
                    }
                }
                graph.selected_nodes.push(id);
            }
        } else {
            graph.selected_nodes = vec![id];
        }
        graph.selected_node = Some(id);
    }
    // Double-clicked: its Parameters in a window of their own, or a
    // compound's inside (after the nodes are drawn), as File > Settings >
    // General says.
    if dr.double_clicked() {
        let compound = matches!(node.node_type, IceGraphNodeType::Compound { .. });
        let (window, inside) = crate::node_graph::ui::double_click_does(compound);
        if inside {
            ui.data_mut(|d| d.insert_temp(enter_id(), id));
        }
        if window {
            let at = dr.interact_pointer_pos().unwrap_or(dr.rect.center());
            let ask = crate::node_graph::ui::InnerNode::Ice(graph.id, id);
            ui.data_mut(|d| d.insert_temp(crate::node_graph::ui::inner_float_request_id(), Some((ask, at))));
        }
    }
    let terminal = matches!(node.node_type, IceGraphNodeType::Root { .. });
    if !terminal {
        // An input that holds a value can be promoted: a port of the compound
        // it is in, else a parameter of the ICE operator.
        let editable = !locked(ui.ctx(), graph);
        let in_compound = !graph.outer.is_empty();
        let promotable: Vec<(usize, String)> = node
            .inputs
            .iter()
            .enumerate()
            .filter(|(_, i)| i.connected_output.is_none() && i.value.is_some())
            .map(|(k, i)| (k, i.name.clone()))
            .collect();
        dr.context_menu(|ui| {
            if !promotable.is_empty() {
                if editable {
                    crate::menus::menu(ui, "Promote Input", |ui| {
                        for (k, name) in &promotable {
                            if promote_button(ui, name, true, in_compound) {
                                if let Some(told) = super::compound::promote_input(graph, id, *k) {
                                    ui.data_mut(|d| d.insert_temp(told_id(), told));
                                }
                                ui.close();
                            }
                        }
                    });
                } else {
                    promote_button(ui, "Promote Input", false, in_compound);
                }
                ui.separator();
            }
            if ui.button("Delete").clicked() {
                graph.remove_node(id);
                ui.close();
            }
        });
    }
    // Only drag the node if we are not mid-wire. A node of the selection
    // moves the whole selection; another is selected and moved alone.
    if dr.drag_started() && graph.connecting_from.is_none() {
        graph.dragging_node = Some(id);
        graph.drag_offset = dr.interact_pointer_pos().unwrap_or_default() - np;
        if !graph.selected_nodes.contains(&id) {
            graph.selected_nodes = vec![id];
        }
        graph.selected_node = Some(id);
        graph.selected_wire = None;
        graph.pulled_out = false;
    }
    if dr.dragged() && graph.dragging_node == Some(id) {
        // Shift held and dragged far enough: out of the wires it is in.
        let far = |i: &egui::InputState| {
            i.modifiers.shift
                && i.pointer
                    .press_origin()
                    .zip(i.pointer.latest_pos())
                    .is_some_and(|(a, b)| a.distance(b) > PULL_OUT)
        };
        let root = matches!(node.node_type, IceGraphNodeType::Root { .. });
        if !root && !graph.pulled_out && graph.selected_nodes.len() <= 1 && ui.input(far) {
            graph.pulled_out = true;
            graph.pull_out(id);
        }
        if let Some(ptr) = dr.interact_pointer_pos() {
            let delta = to_canvas(ptr - graph.drag_offset) - node.position;
            let moving = graph.selected_nodes.clone();
            for n in graph.nodes.iter_mut().filter(|n| moving.contains(&n.id) || n.id == id) {
                n.position += delta;
            }
        }
    }
    if dr.drag_stopped() {
        graph.dragging_node = None;
        if let Some(cid) = graph.drop_on_wire.take() {
            if ui.input(|i| i.modifiers.shift) {
                graph.insert_on_wire(id, cid);
            }
        }
    }
}

/// The band under a selected wire: the same curve as `draw_wire_h`, wide, in
/// the selection colour.
pub(crate) fn draw_selected_wire_h(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, z: f32) {
    painter.add(egui::Shape::line(
        crate::graph_ports::wire_h(from, to, z),
        egui::Stroke::new(6.0 * z.clamp(0.7, 1.5), crate::theme::graph_selection()),
    ));
}

/// A port: a small dot in its type's colour on the node's edge, larger under
/// the pointer.
pub(crate) fn draw_port(painter: &egui::Painter, at: egui::Pos2, colour: egui::Color32, hot: bool, z: f32) {
    let r = (if hot { PORT_R + 1.5 } else { PORT_R }) * z.max(0.6);
    painter.circle_filled(at, r + 1.0, pal::PORT_RIM());
    painter.circle_filled(at, r, colour);
}

/// The collapse box: a small grey box with three lines in it.
pub(crate) fn draw_fold_box(painter: &egui::Painter, r: egui::Rect) {
    painter.rect_filled(r, 1.5, egui::Color32::from_rgb(200, 200, 200));
    painter.rect_stroke(r, 1.5, egui::Stroke::new(1.0_f32, pal::RIM()), egui::StrokeKind::Middle);
    for k in 1..=3 {
        let y = r.min.y + r.height() * k as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(r.min.x + 2.0, y), egui::pos2(r.max.x - 2.0, y)],
            egui::Stroke::new(1.0_f32, pal::RIM()),
        );
    }
}

// Wire drawing

/// A wire from an output to an input: a thin curve in the colour of the data it
/// carries.
pub fn draw_wire_h(
    painter: &egui::Painter,
    from: egui::Pos2,
    to: egui::Pos2,
    colour: egui::Color32,
    hovered: bool,
    z: f32,
) {
    painter.add(egui::Shape::line(
        crate::graph_ports::wire_h(from, to, z),
        egui::Stroke::new(
            (if hovered { WIRE_W + 1.4 } else { WIRE_W }) * z.clamp(0.7, 1.5),
            if hovered { egui::Color32::WHITE } else { colour },
        ),
    ));
}

/// Whether the wire from `from` to `to` (as `draw_wire_h` draws it, at view
/// scale 1) passes through `r`.
pub(crate) fn crosses_rect_h(r: egui::Rect, from: egui::Pos2, to: egui::Pos2) -> bool {
    crate::graph_ports::wire_h(from, to, 1.0)
        .into_iter()
        .any(|q| r.contains(q))
}

pub(crate) fn is_near_bezier_h(p: egui::Pos2, from: egui::Pos2, to: egui::Pos2, thresh: f32) -> bool {
    crate::graph_ports::near_line(p, &crate::graph_ports::wire_h(from, to, 1.0), thresh)
}
