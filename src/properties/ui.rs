//! The Properties pane: the parameters of the selected node.
//!
//! Every node is laid out the same way (see `form`): a first group with the
//! node's type and name, then its parameters in titled groups of aligned rows,
//! then what came in and what goes out. The same words mean the same thing
//! everywhere: Translate, Rotate and Scale for every transform, Path for every
//! file, In and Out for what passes through.

use crate::hold_menu::HoldCombo;

use crate::batch::{self, BatchState};
use crate::core::anim::{AnimData, FrameRate, PoseEdit, RATE_PRESETS};
use crate::core::manip::Tool;
use crate::core::poly::{
    collapse_all, collapse_op, push_op, restore_run, ExtrudeMode, PolyMesh, PolyOp, PolyOpKind, PolySelection,
    SelSource, SubLevel,
};
use crate::file_browser::{BrowseMode, BrowseTarget, FileBrowser};
use crate::ice::ui::draw_subnet_node_properties;
use crate::ice::{GraphNavigation, IceGraphStore};
use crate::icons;
use crate::node_graph::NodeGraphState;
use crate::types::{node_type_icon, node_type_label, BodyView, MergeMode, NodeId, NodeType, RetimeMode, SplitPick};
use glam::Vec3;
use glam::{EulerRot, Quat};
use std::sync::Arc;

use super::form::{self, group, group_with, ink, FieldExt, Rows, Status};

/// Clips around the selected node and the playhead, so animation nodes can show
/// what they receive and set parameters from the current frame.
pub struct AnimContext {
    /// Playhead on the timecode axis, seconds.
    pub time: f64,
    pub output: Option<Arc<AnimData>>,
    pub input: Option<Arc<AnimData>>,
}

/// Things a node's parameters can ask the application to do.
pub enum PanelAction {
    /// Run these Write FBX nodes, for the current file or the whole folder.
    Write { targets: Vec<NodeId>, all_files: bool },
    /// Run this Write USD node.
    WriteUsd(NodeId),
    /// Run this Write Image node.
    WriteImage(NodeId),
    /// Run this Render Command: write the layer above it first if it says so,
    /// then start its command lines.
    RunCommand(NodeId),
    /// Local Submit on this RenderNode: render, or write its scene
    /// description, over its frames.
    SubmitRender(NodeId),
    /// Make these the scene's frames (a stage's time range).
    SceneRange(crate::node_graph::SceneRange),
}

/// Services the panel can reach beyond the graph.
/// Load USD's "MaterialX + Bind All": the operators to add (name, type), and
/// the Material Binding's library and rows (a primitive, the material input
/// it is bound to, from 1).
pub struct BindAll {
    pub materials: Vec<(String, NodeType)>,
    pub library: String,
    pub rows: Vec<(String, u32)>,
}

pub struct PanelIo<'a> {
    pub browser: &'a mut FileBrowser,
    pub batch: &'a BatchState,
    pub action: Option<PanelAction>,
    /// Mesh entering the selected node, when it is an Edit Poly node.
    pub poly_input: Option<crate::modelling::InputMesh>,
    /// Viewport tool of the Edit Poly node.
    pub tool: &'a mut Tool,
    /// The rows selected in the Scene Explorer: what "+ Add Location" adds.
    pub scene_paths: Vec<String>,
    /// Operators to add to the graph after the panel: a name and a type (a
    /// MaterialX operator made from a stage's material).
    pub add: Vec<(String, NodeType)>,
    /// A stage's materials made MaterialX operators and bound by a Material
    /// Binding after the selected Load USD (`BindAll`).
    pub bind_all: Option<BindAll>,
    /// The selected ICE operator's Parameter nodes: name and default, a name
    /// once.
    pub ice_params: Vec<(String, xms_ice::Value)>,
    /// The selected ICE operator's graph's node settings promoted to it.
    pub ice_settings: Vec<crate::compounds::Parameter>,
    /// Set by `draw_properties`: an ISnippet's Parameters tab is shown, its
    /// snippet to draw after.
    pub snippet_here: bool,
}

pub fn draw_properties_panel(
    ui: &mut egui::Ui,
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    nav: &GraphNavigation,
    anim: &AnimContext,
    io: &mut PanelIo,
) {
    // The attributes the Paint Attributes above the selected operator paint,
    // for its maps' Paint buttons.
    let target = graph.selected_node;
    let painted: Vec<String> = target
        .map(|t| paint_above(graph, t).into_iter().map(|(_, a)| a).collect())
        .unwrap_or_default();
    ui.data_mut(|d| d.insert_temp(egui::Id::new(form::PAINTED), std::sync::Arc::new(painted)));
    egui::Frame::NONE
        .fill(ink::PANEL_BG())
        .inner_margin(6.0)
        .show(ui, |ui| {
            if let Some(sid) = nav.current_subnet {
                let references = reference_paths(graph, sid);
                if let Some(sg) = subnets.get_mut(sid) {
                    draw_subnet_node_properties(ui, sg, &references, &io.scene_paths, io.browser);
                    return;
                }
            }
            // A MaterialX graph open: the node selected in it.
            if let Some(op) = nav.materialx {
                let found = graph
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == op)
                    .and_then(|n| match &mut n.node_type {
                        NodeType::MaterialX { graph } => Some((n.name.clone(), graph)),
                        _ => None,
                    });
                if let Some((name, g)) = found {
                    crate::materialx::params::inner(ui, op, &name, g, io);
                    return;
                }
            }
            // An ICE operator: its graph's Parameter nodes.
            io.ice_params = graph
                .selected_node
                .and_then(|id| graph.nodes.iter().find(|n| n.id == id))
                .and_then(|n| match n.node_type {
                    NodeType::Ice { id, .. } => subnets.get(id),
                    _ => None,
                })
                .map(|sg| crate::ice::compound::parameters_of(&sg.composed()))
                .unwrap_or_default();
            io.ice_settings = graph
                .selected_node
                .and_then(|id| graph.nodes.iter().find(|n| n.id == id))
                .and_then(|n| match n.node_type {
                    NodeType::Ice { id, .. } => subnets.get(id),
                    _ => None,
                })
                .map(|sg| sg.composed().parameters.clone())
                .unwrap_or_default();
            io.snippet_here = false;
            draw_properties(ui, graph, anim, io);
            // An Interactive Groom: its graph's groom as a layer tree.
            let groom = graph
                .selected_node
                .and_then(|id| graph.nodes.iter().find(|n| n.id == id))
                .and_then(|n| match n.node_type {
                    NodeType::Ice { id, groom: true, .. } => Some(id),
                    _ => None,
                });
            if let Some(sg) = groom.and_then(|sid| subnets.get_mut(sid)) {
                ui.separator();
                let mut editable = false;
                ui.horizontal_wrapped(|ui| {
                    if ui.button(format!("{} Open Interactive Session Graph Window", crate::icons::GRAPH))
                        .on_hover_text("Its groom as an ICE graph, in a window of its own: the layers as groom nodes wired into the Execution Ports. Changes there show in the layers, and the other way round")
                        .clicked()
                    {
                        if let Some(node) = graph.selected_node {
                            let level = crate::layout::level_of(&graph.inside.path);
                            let at = ui.ctx().pointer_latest_pos().unwrap_or_default();
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(crate::node_graph::ui::session_request_id(), Some((node, level, at)))
                            });
                        }
                    }
                    editable = ui
                        .button(format!("{} Make Editable ICE Graph", crate::icons::LOCK))
                        .on_hover_text("Copy its groom into an ordinary ICE operator beside it, wired as it is and displayed: a graph yours to change as any (double-click goes inside). This Interactive Groom stays as it is")
                        .clicked();
                });
                super::groom_graph::rows(ui, sg);
                if editable {
                    if let (Some(op), Some(sid)) = (graph.selected_node, groom) {
                        let told = make_editable_groom(graph, subnets, op, sid);
                        ui.data_mut(|d| d.insert_temp(egui::Id::new(("groom_told", op.0)), told));
                    }
                }
                if let Some(told) = graph
                    .selected_node
                    .and_then(|op| ui.data(|d| d.get_temp::<String>(egui::Id::new(("groom_told", op.0)))))
                {
                    ui.label(egui::RichText::new(told).weak());
                }
            }
            // An ISnippet, its Parameters tab shown: its snippet's text,
            // References and parameters, as if its node were selected inside.
            let op = graph
                .selected_node
                .and_then(|id| graph.nodes.iter().find(|n| n.id == id))
                .and_then(|n| match n.node_type {
                    NodeType::Ice { id, .. } if io.snippet_here => Some((n.id, id)),
                    _ => None,
                });
            let snippet = op.and_then(|(op, sid)| subnets.get(sid)?.lone_snippet().map(|n| (op, sid, n)));
            if let Some((op, sid, snippet)) = snippet {
                let references = reference_paths(graph, sid);
                if let Some(sg) = subnets.get_mut(sid) {
                    let was = sg.selected_node.replace(snippet);
                    ui.separator();
                    ui.data_mut(|d| d.insert_temp(crate::ice::ui::in_isnippet_id(), true));
                    draw_subnet_node_properties(ui, sg, &references, &io.scene_paths, io.browser);
                    ui.data_mut(|d| d.remove::<bool>(crate::ice::ui::in_isnippet_id()));
                    sg.selected_node = was;
                }
                // Its Make ICE Graph, under its code.
                if let Some(compound) = ui.data(|d| d.get_temp::<bool>(crate::ice::ui::make_ice_graph_id())) {
                    ui.data_mut(|d| d.remove::<bool>(crate::ice::ui::make_ice_graph_id()));
                    let told = make_ice_graph(graph, subnets, op, sid, compound);
                    ui.data_mut(|d| d.insert_temp(egui::Id::new(("isnippet_told", op.0)), told));
                }
                if let Some(told) = ui.data(|d| d.get_temp::<String>(egui::Id::new(("isnippet_told", op.0)))) {
                    ui.label(egui::RichText::new(told).weak());
                }
            }
        });
    // A map's Paint: the Paint Attribute above painting it selected, or one
    // made there.
    if let (Some(t), Some(attr)) = (
        target,
        ui.data_mut(|d| d.remove_temp::<String>(egui::Id::new(form::PAINT_REQUEST))),
    ) {
        paint_for(graph, t, &attr);
    }
}

/// The Paint Attribute nodes above `node` (up its first inputs), with each
/// attribute they paint.
fn paint_above(graph: &NodeGraphState, node: crate::types::NodeId) -> Vec<(crate::types::NodeId, String)> {
    let mut out = vec![];
    let mut at = node;
    for _ in 0..graph.nodes.len() {
        let Some(up) = graph
            .nodes
            .iter()
            .find(|n| n.id == at)
            .and_then(|n| n.inputs.first())
            .and_then(|i| i.connected_output)
            .map(|(id, _)| id)
        else {
            break;
        };
        if let Some(NodeType::PaintAttribute { channels, .. }) =
            graph.nodes.iter().find(|n| n.id == up).map(|n| &n.node_type)
        {
            out.extend(channels.iter().map(|c| (up, c.name.clone())));
        }
        at = up;
    }
    out
}

/// Paint `attr` for `node`'s map: the Paint Attribute above it painting it
/// selected, else a new one made on its first input's wire (one per
/// setting), set to paint `attr` (1 where unpainted: the setting as it is),
/// and selected.
fn paint_for(graph: &mut NodeGraphState, node: crate::types::NodeId, attr: &str) {
    if let Some((id, _)) = paint_above(graph, node).into_iter().find(|(_, a)| a == attr) {
        graph.selected_node = Some(id);
        graph.selected_nodes = vec![id];
        return;
    }
    let Some(pos) = graph.nodes.iter().find(|n| n.id == node).map(|n| n.position) else {
        return;
    };
    let mut t = NodeType::paint();
    if let NodeType::PaintAttribute { channels, active, .. } = &mut t {
        let mut c = crate::core::paint::Channel::float(attr);
        c.default = 1.0;
        *channels = vec![c];
        *active = 0;
    }
    let new = graph.add_node(format!("Paint_{attr}"), t, pos - egui::vec2(0.0, 90.0));
    let wire = graph
        .connections
        .iter()
        .find(|c| c.to_node == node && c.to_input == 0)
        .map(|c| c.id);
    match wire {
        Some(cid) => {
            graph.insert_on_wire(new, cid);
        }
        None => graph.add_connection(new, 0, node, 0),
    }
    graph.selected_node = Some(new);
    graph.selected_nodes = vec![new];
    graph.mark_dirty();
}

/// ISnippet `op` (its graph `sid`)'s snippet as an ICreationEngine beside it,
/// its inputs wired as the ISnippet's are: holding the nodes it runs
/// (`snippet_nodes`), or with `compound`, the snippet as a compound
/// (`snippet_as_compound`). What to tell.
/// Interactive Groom `op` (its graph `sid`)'s graph copied into an ordinary
/// ICE operator beside it, wired as it is, and displayed; the Interactive
/// Groom left as it was. What to tell.
fn make_editable_groom(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    op: crate::types::NodeId,
    sid: crate::types::IceGraphId,
) -> String {
    let Some(node) = graph.nodes.iter().find(|n| n.id == op) else {
        return "That Interactive Groom is gone".into();
    };
    let NodeType::Ice { references, params, .. } = &node.node_type else {
        return "Not an Interactive Groom".into();
    };
    let (name, references, params, at) = (format!("{}_ice", node.name), *references, params.clone(), node.position);
    let wires: Vec<(usize, (crate::types::NodeId, usize))> = node
        .inputs
        .iter()
        .enumerate()
        .filter_map(|(k, i)| i.connected_output.map(|w| (k, w)))
        .collect();
    let Some(mut copy) = subnets.get(sid).cloned() else {
        return "Its graph is gone".into();
    };
    let new_sid = subnets.create_subnet(name.clone());
    copy.id = new_sid;
    copy.name = name.clone();
    if let Some(slot) = subnets.get_mut(new_sid) {
        *slot = copy;
    }
    let made = graph.add_node(
        name.clone(),
        NodeType::Ice {
            id: new_sid,
            name: name.clone(),
            references,
            params,
            snippet: false,
            groom: false,
        },
        at + egui::vec2(260.0, 0.0),
    );
    for (k, (from, out)) in wires {
        graph.add_connection(from, out, made, k);
    }
    graph.view_flag = Some(made);
    crate::history::note(format!("Make Editable ICE Graph: {name}"));
    format!("{name}: its groom as an ICE graph of its own, beside it, wired as it is and displayed. Double-click it to go inside; the Interactive Groom is as it was")
}

fn make_ice_graph(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    op: crate::types::NodeId,
    sid: crate::types::IceGraphId,
    compound: bool,
) -> String {
    let Some(node) = graph.nodes.iter().find(|n| n.id == op) else {
        return "That ISnippet is gone".into();
    };
    let (name, references, at) = match &node.node_type {
        NodeType::Ice { references, .. } => (
            format!("{}_{}", node.name, if compound { "compound" } else { "nodes" }),
            *references,
            node.position,
        ),
        _ => return "Not an ISnippet".into(),
    };
    let wires: Vec<(usize, (crate::types::NodeId, usize))> = node
        .inputs
        .iter()
        .enumerate()
        .filter_map(|(k, i)| i.connected_output.map(|w| (k, w)))
        .collect();
    let new_sid = subnets.create_subnet(name.clone());
    let mut fresh = crate::ice::IceGraph::new(new_sid, name.clone());
    if let Err(e) = subnets.get(sid).map_or(Err("Its graph is gone".to_string()), |sg| {
        if compound {
            sg.snippet_as_compound(&mut fresh)
        } else {
            sg.snippet_nodes(&mut fresh)
        }
    }) {
        subnets.remove(new_sid);
        return format!("No ICE graph made: {e}");
    }
    if let Some(slot) = subnets.get_mut(new_sid) {
        *slot = fresh;
    }
    let made = graph.add_node(
        name.clone(),
        NodeType::Ice {
            id: new_sid,
            name: name.clone(),
            references,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        at + egui::vec2(240.0, 0.0),
    );
    for (k, (from, out)) in wires {
        graph.add_connection(from, out, made, k);
    }
    if compound {
        format!("{name}: the snippet as a compound, beside it and wired as it is. Double-click it, select the compound and Save as Definition to share it")
    } else {
        format!("{name}: the snippet's nodes, beside it and wired as it is. Double-click it to see them")
    }
}

/// Every prim on each reference input of the ICE operator whose graph is
/// `sid`, from input 1: what Get Reference, and a Snippet's References, pick
/// from.
pub(crate) fn reference_paths(graph: &NodeGraphState, sid: crate::types::IceGraphId) -> Vec<Vec<String>> {
    let (_skip, pass) = crate::node_graph::without_ice();
    graph
        .nodes
        .iter()
        .find(|n| matches!(n.node_type, NodeType::Ice { id, .. } if id == sid))
        .map(|n| {
            n.inputs
                .iter()
                .skip(1)
                .map(|i| {
                    i.connected_output
                        .and_then(|(src, out)| graph.eval_scene_paths(src, out, &pass))
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

const FBX_EXTS: &[&str] = &["fbx"];

/// What an FBX file holds, as Load FBX reads it.
fn fbx_contents(ui: &mut egui::Ui, info: &crate::fbx_loader::FbxInfo) {
    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    if !info.meshes.is_empty() {
        group(
            ui,
            "Geometry",
            Some("Second output: one packed primitive per mesh node"),
            |f| {
                for m in info.meshes.iter().take(12) {
                    let mut what = format!(
                        "{}, {}",
                        plural(m.points, "point", "points"),
                        plural(m.polygons, "polygon", "polygons")
                    );
                    if m.skinned {
                        what.push_str(", skinned");
                    }
                    if m.uv_sets > 0 {
                        what.push_str(", UVs");
                    }
                    if !m.shapes.is_empty() {
                        what.push_str(&format!(", {}", plural(m.shapes.len(), "blend shape", "blend shapes")));
                    }
                    f.value(m.path.rsplit('/').next().unwrap_or(&m.path), what);
                }
                if info.meshes.len() > 12 {
                    f.value("", format!("and {} more", info.meshes.len() - 12));
                }
                if info.bones > 0 {
                    f.value(
                        "Bind pose",
                        if info.bind_pose {
                            "in the file: Rest stands in it"
                        } else {
                            "not in the file: Rest is the first frame"
                        },
                    );
                }
            },
        );
    }
    if !info.materials.is_empty() {
        group(ui, "Materials", None, |f| {
            for m in info.materials.iter().take(12) {
                let tex = if m.textures.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", {}",
                        m.textures
                            .iter()
                            .map(|(what, file)| format!("{what}: {}", file.rsplit(['/', '\\']).next().unwrap_or(file)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                f.value(
                    &m.name,
                    format!("colour {:.2} {:.2} {:.2}{tex}", m.color[0], m.color[1], m.color[2]),
                );
            }
        });
    }
    if !info.cameras.is_empty() {
        group(ui, "Cameras", None, |f| {
            for c in &info.cameras {
                let lens = if c.perspective {
                    format!("{:.0} mm on {:.1} × {:.1} mm", c.focal_mm, c.film_mm[0], c.film_mm[1])
                } else {
                    "orthographic".into()
                };
                f.value(
                    &c.name,
                    format!(
                        "{lens}, clip {:.2} to {:.0} m, at {:.2} {:.2} {:.2}{}",
                        c.near,
                        c.far,
                        c.position.x,
                        c.position.y,
                        c.position.z,
                        if c.animated { ", animated" } else { "" }
                    ),
                );
            }
        });
    }
    if !info.lights.is_empty() {
        group(ui, "Lights", None, |f| {
            for l in &info.lights {
                f.value(
                    &l.name,
                    format!(
                        "{}, colour {:.2} {:.2} {:.2}, intensity {:.2}, at {:.2} {:.2} {:.2}",
                        l.kind,
                        l.color[0],
                        l.color[1],
                        l.color[2],
                        l.intensity,
                        l.position.x,
                        l.position.y,
                        l.position.z
                    ),
                );
            }
        });
    }
    if !info.not_read.is_empty() {
        group(ui, "Not read in full", None, |f| {
            for n in &info.not_read {
                f.status(Status::Info, n.clone());
            }
        });
    }
}

/// The human pass's settings, as Body Collide shows them.
fn limits_group(ui: &mut egui::Ui, limits: &mut crate::core::human_ik::Limits, hint: &str) {
    group(ui, "Human limits", Some(hint), |f| {
        f.toggle("On", None, &mut limits.on);
        f.enabled(limits.on, |f| {
            f.slider(
                "Swivel",
                Some("Furthest an elbow or a knee may point away from where it points in the reference"),
                &mut limits.swivel,
                0.0..=90.0,
                "°",
            );
            f.slider(
                "Wrist and ankle",
                Some("Furthest a hand or a foot may turn away from the reference"),
                &mut limits.give,
                0.0..=90.0,
                "°",
            );
        });
    });
}

/// What a Reach or Human Limits node did.
fn reach_report(ui: &mut egui::Ui, anim: &AnimContext, reach: bool) {
    let Some(r) = anim.output.as_ref().and_then(crate::core::reach::report_for) else {
        return;
    };
    group(ui, "Result", None, |f| {
        if reach {
            f.value("Limbs", format!("{}", r.limbs));
            f.value(
                "Furthest from the goal",
                format!(
                    "{:.1} cm before, {:.1} cm after",
                    r.miss_before * 100.0,
                    r.miss_after * 100.0
                ),
            );
        }
        let h = r.human;
        f.value(
            "Bent the wrong way",
            format!("{} frames before, {} after", h.flips_before, h.flips_after),
        );
        f.value(
            "Wrist or ankle past its range",
            format!("{} frames before, {} after", h.ends_before, h.ends_after),
        );
    });
}

pub fn draw_properties(ui: &mut egui::Ui, graph: &mut NodeGraphState, anim: &AnimContext, io: &mut PanelIo) {
    // A backdrop selected, no operator: its title, description and colour.
    let backdrop = graph.selected_backdrop.filter(|_| graph.selected_node.is_none());
    if let Some(b) = backdrop.and_then(|i| graph.backdrops.get_mut(i)) {
        crate::node_graph::backdrop::parameters(ui, b);
        return;
    }
    let Some(sel_id) = graph.selected_node else {
        ui.colored_label(ink::DIM(), "Select a node to see its parameters.");
        return;
    };
    // `$OPNAME` in what its panel shows (a path's → line, Found) is its
    // name; `{name}` what comes down the wires to it.
    let _operator = graph.operator(sel_id);
    let from_above = graph.from_above(sel_id);
    // The same, for the panel: name, value, the operator it is from.
    let named = |a: &crate::node_graph::from_above::FromAbove| {
        (
            a.name.clone(),
            a.value.clone(),
            graph
                .nodes
                .iter()
                .find(|n| n.id == a.from)
                .map(|n| n.name.clone())
                .unwrap_or_default(),
        )
    };
    let above_rows: Vec<(String, String, String)> = from_above.iter().map(named).collect();
    // What it publishes itself, for those below.
    let own_rows: Vec<(String, String, String)> = graph
        .going_out(sel_id)
        .iter()
        .filter(|a| a.from == sel_id)
        .map(named)
        .collect();

    // Facts about the graph the parameter widgets need, gathered before the
    // node is borrowed for editing.
    let all_writers = batch::write_nodes(graph);
    let batch_files = batch::file_count(graph, &batch::upstream_folder_loaders(graph, &[sel_id]));
    let mut resync = false;
    // Tabs: Parameters; Prims Location, for operators that work on
    // primitives (which they work on); Graph Variables, for every operator
    // (the `{name}` that come down the wires to it).
    let takes = graph
        .nodes
        .iter()
        .find(|n| n.id == sel_id)
        .is_some_and(|n| crate::core::locations::takes_locations(&n.node_type));
    let tab_id = egui::Id::new(("parameters_tab_shown", sel_id.0));
    let mut tab = ui.data(|d| d.get_temp::<Tab>(tab_id)).unwrap_or(Tab::Parameters);
    if tab == Tab::Locations && !takes {
        tab = Tab::Parameters;
    }
    let on_locations = tab == Tab::Locations;
    // Packed primitives coming into the node: their paths, and which are picked.
    // Asked only for the nodes that list them: it cooks what is upstream.
    let packed_in: Vec<(String, bool)> = graph
        .nodes
        .iter()
        .find(|n| n.id == sel_id)
        .filter(|n| {
            on_locations
                || matches!(
                    n.node_type,
                    NodeType::PickPrims { .. }
                        | NodeType::PrunePrims { .. }
                        | NodeType::UnpackPrims
                        | NodeType::SetAttribute { .. }
                )
        })
        .and_then(|n| n.inputs.first())
        .and_then(|i| i.connected_output)
        .and_then(|(src, out)| {
            let (_skip, pass) = crate::node_graph::without_ice();
            graph.eval_packed(src, out, &pass)
        })
        .unwrap_or_default();
    let prim_paths: Vec<String> = packed_in.iter().map(|p| p.0.clone()).collect();
    // An operator whose locations name prims (Set Attribute) can name any
    // prim of the scene coming in: groups, cameras and lights too.
    let names = graph
        .nodes
        .iter()
        .find(|n| n.id == sel_id)
        .is_some_and(|n| crate::core::locations::names_prims(&n.node_type));
    let collecting = graph
        .nodes
        .iter()
        .find(|n| n.id == sel_id)
        .is_some_and(|n| matches!(n.node_type, NodeType::Collection { .. } | NodeType::LightLinker { .. }));
    let linking = graph
        .nodes
        .iter()
        .find(|n| n.id == sel_id)
        .is_some_and(|n| matches!(n.node_type, NodeType::LightLinker { .. }));
    // The lights coming into a Light Linker.
    let lights_in: Vec<String> = if linking {
        graph
            .nodes
            .iter()
            .find(|n| n.id == sel_id)
            .and_then(|n| n.inputs.first())
            .and_then(|i| i.connected_output)
            .map(|(src, out)| {
                let (_skip, pass) = crate::node_graph::without_ice();
                graph.eval_light_paths(src, out, &pass)
            })
            .unwrap_or_default()
    } else {
        vec![]
    };
    // The collections coming in: `%name` rows, and a Collection's own.
    let held_in: Vec<crate::core::collections::Held> = if on_locations || collecting {
        graph
            .nodes
            .iter()
            .find(|n| n.id == sel_id)
            .and_then(|n| n.inputs.first())
            .and_then(|i| i.connected_output)
            .map(|(src, out)| {
                let (_skip, pass) = crate::node_graph::without_ice();
                graph.eval_collections(src, out, &pass)
            })
            .unwrap_or_default()
    } else {
        vec![]
    };
    let scene_in: Vec<String> = if (on_locations && names) || collecting {
        graph
            .nodes
            .iter()
            .find(|n| n.id == sel_id)
            .and_then(|n| n.inputs.first())
            .and_then(|i| i.connected_output)
            .and_then(|(src, out)| {
                let (_skip, pass) = crate::node_graph::without_ice();
                graph.eval_scene_paths(src, out, &pass)
            })
            .unwrap_or_default()
    } else {
        vec![]
    };
    // What reaches a Material Binding: the material on each input, and the
    // materials of the scene coming in.
    let (binding_ports, scene_materials) = match graph.nodes.iter().find(|n| n.id == sel_id).map(|n| &n.node_type) {
        Some(NodeType::MaterialBinding { .. }) => {
            let (_skip, pass) = crate::node_graph::without_ice();
            graph.binding_inputs(sel_id, &pass)
        }
        _ => (vec![], vec![]),
    };
    let port_names: Vec<Option<String>> = binding_ports
        .iter()
        .map(|m| m.as_ref().map(|m| m.name.clone()))
        .collect();
    // What reaches a render operator: the scene's cameras, products and
    // RenderSettings prim.
    let render_in = match graph.nodes.iter().find(|n| n.id == sel_id).map(|n| &n.node_type) {
        Some(NodeType::RenderCommons { .. } | NodeType::RenderSettings { .. } | NodeType::RenderVariables { .. }) => {
            let (_skip, pass) = crate::node_graph::without_ice();
            graph.eval_render_context(sel_id, &pass)
        }
        _ => Default::default(),
    };
    // What a Render Command renders: the Write USD above it, its name and file;
    // and the scene's frames.
    let command_in = match graph.nodes.iter().find(|n| n.id == sel_id).map(|n| &n.node_type) {
        Some(NodeType::RenderCommand { .. }) => super::render::CommandIn {
            // `{usd}` as it comes down the wires, and who gave it.
            writer: above_rows
                .iter()
                .find(|a| a.0 == "usd")
                .map(|a| (a.2.clone(), a.1.clone())),
            scene: (graph.scene.start, graph.scene.end),
        },
        _ => Default::default(),
    };
    // What reaches a rig operator, and what it gives.
    let rig_in = super::rig::rig_in(graph, sel_id);
    // What reaches a Wrap, Wrap Landmarks or Align Scan node.
    let wrap_in = super::wrap::wrap_in(graph, sel_id);
    // What reaches a Body Collide node: its clip and its collider.
    let collide_in = match graph.nodes.iter().find(|n| n.id == sel_id).map(|n| &n.node_type) {
        Some(NodeType::Ragdoll { .. }) => graph.ragdoll_inputs(sel_id),
        _ => (None, None),
    };

    // Time: what a Local Animation keys, and where each input of a Merge
    // Animation lands.
    let time_info: Vec<(String, String)> = match graph.nodes.iter().find(|n| n.id == sel_id) {
        Some(n) if matches!(n.node_type, NodeType::LocalAnimation { .. }) => {
            let src = n
                .inputs
                .first()
                .and_then(|i| i.connected_output)
                .and_then(|(s, _)| graph.nodes.iter().find(|x| x.id == s));
            let keyed = n.channels.len();
            let local = graph.node_frame(n);
            vec![
                (
                    "Keys".into(),
                    match src {
                        Some(x) => format!(
                            "{} ({}): {keyed} number{} keyed",
                            x.name,
                            crate::types::node_type_label(&x.node_type),
                            if keyed == 1 { "" } else { "s" }
                        ),
                        None => "Wire an operator into it: its parameters are keyed here".into(),
                    },
                ),
                ("Local frame".into(), format!("{local}")),
            ]
        }
        Some(n) if matches!(n.node_type, NodeType::MergeAnimation { .. }) => graph
            .merge_shifts(n)
            .iter()
            .enumerate()
            .filter_map(|(k, (w, r, s))| {
                let (src, _) = (*w)?;
                let name = graph
                    .nodes
                    .iter()
                    .find(|x| x.id == src)
                    .map(|x| x.name.clone())
                    .unwrap_or_default();
                let port = if k < 26 {
                    ((b'A' + k as u8) as char).to_string()
                } else {
                    (k + 1).to_string()
                };
                Some((
                    port,
                    match r {
                        Some(r) => {
                            let p = s.place(*r);
                            format!("{name}: frames {:.0} to {:.0}, on {:.0} to {:.0}", r.0, r.1, p.0, p.1)
                        }
                        None => format!("{name}: not in time"),
                    },
                ))
            })
            .collect(),
        _ => vec![],
    };
    let range_now = graph.time_range(sel_id);
    // What an Edit Primitive's prims are: the form of its type, their values.
    let edit_in = super::edit_primitive::edit_in(graph, sel_id);
    let reparent_in = super::reparent::reparent_in(graph, sel_id);
    let rename_in = super::rename::rename_in(graph, sel_id);
    let attrs_in = super::rename::attrs_in(graph, sel_id);
    let variant_in = super::variant::variant_in(graph, sel_id);

    // The other operators' names: its own, when typed, made one of none of
    // them (names are unique)
    let others: Vec<String> = graph
        .nodes
        .iter()
        .filter(|n| n.id != sel_id)
        .map(|n| n.name.clone())
        .collect();
    let name_id = egui::Id::new(("operator_name_typed", sel_id));
    let typed: Option<String> = ui.data(|d| d.get_temp(name_id));

    let Some(node) = graph.nodes.iter_mut().find(|n| n.id == sel_id) else {
        return;
    };

    // The node itself
    let title = format!(
        "{}  {}",
        node_type_icon(&node.node_type),
        node_type_label(&node.node_type)
    );
    let named = node.name.clone();
    // Typed into a buffer, the name settled when the field is left (Enter,
    // or a click away): another operator's name typed on the way to one's
    // own is not taken
    let mut text = typed.clone().unwrap_or_else(|| node.name.clone());
    let mut left = false;
    group(ui, &title, None, |f| {
        // A name is not a parameter: not promoted, nor referenced.
        let r = form::unprobed(|| {
            f.text(
                "Name",
                Some("The operator's name in the graph: one word (a space becomes an underscore), unique in the graph: one another has gets a number"),
                &mut text,
                "",
            )
        });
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
    // Inside a compound, its numbers promoted follow it by name.
    if node.name != named {
        for t in graph.inside.parameters.iter_mut().flat_map(|p| p.targets.iter_mut()) {
            if t.node == named {
                t.node = node.name.clone();
            }
        }
    }

    {
        // Parameters, Prims Location for those that take it, Graph Variables.
        let set = crate::core::locations::rows(&node.locations).count();
        // Material Binding's rows are its bindings: a location and a material each.
        let tab_name = if matches!(node.node_type, NodeType::MaterialBinding { .. }) {
            "Bindings"
        } else {
            "Prims Location"
        };
        let located_label = if set == 0 {
            tab_name.to_string()
        } else {
            format!("{tab_name} ({set})")
        };
        let n = above_rows.len();
        let vars_label = if n == 0 {
            "Graph Variables".to_string()
        } else {
            format!("Graph Variables ({n})")
        };
        let mut shown: Vec<(Tab, &str, Option<&str>)> = vec![(Tab::Parameters, "Parameters", None)];
        if takes {
            shown.push((
                Tab::Locations,
                located_label.as_str(),
                Some("The primitives this operator works on. Drop prims from the Scene Explorer here"),
            ));
        }
        shown.push((
            Tab::Variables,
            vars_label.as_str(),
            Some("The {name} variables that come down the wires to this operator, read in its fields"),
        ));
        let labels: Vec<(&str, Option<&str>)> = shown.iter().map(|(_, l, h)| (*l, *h)).collect();
        let mut open = shown.iter().position(|(t, _, _)| *t == tab).unwrap_or(0);
        let responses = form::tabs(ui, ("parameters", sel_id.0), &labels, &mut open);
        tab = shown[open].0;
        // A prim dragged from the Scene Explorer and dropped on the tab.
        if let Some(k) = shown.iter().position(|(t, _, _)| *t == Tab::Locations) {
            if let Some(p) = responses[k].dnd_release_payload::<crate::types::DraggedPrims>() {
                for path in &p.0 {
                    add_location(&mut node.locations, path);
                }
                tab = Tab::Locations;
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(tab_id, tab));
    if tab == Tab::Variables {
        graph_variables_tab(ui, &above_rows, &own_rows);
        return;
    }
    if takes {
        if tab == Tab::Locations {
            let kind = match node.node_type {
                NodeType::PrunePrims { .. } => TabKind::Prune,
                NodeType::MaterialBinding { .. } => TabKind::Binds,
                _ if names => TabKind::Names,
                _ => TabKind::Takes,
            };
            let paths = if names { &scene_in } else { &prim_paths };
            let binds = match &mut node.node_type {
                NodeType::MaterialBinding { bindings, options, .. } => Some(BindColumn {
                    to: bindings,
                    options,
                    inputs: &port_names,
                    scene: &scene_materials,
                }),
                _ => None,
            };
            locations_tab(
                ui,
                &mut node.locations,
                paths,
                &io.scene_paths,
                kind,
                binds,
                None,
                &held_in,
            );
            return;
        }
    }
    let located = crate::core::locations::is_set(&node.locations);
    let mut enter_compound = false;
    let mut back_to_library = false;
    let mut explode = false;

    // A Clump whose spines come in (Clump Curves wired): its own spine
    // settings greyed (`spines_wired`).
    if matches!(node.node_type, NodeType::Clump { .. })
        && node.inputs.get(1).is_some_and(|i| i.connected_output.is_some())
    {
        spines_wired(ui, "its Clump Curves input");
    }
    // A Generate Curves: whether guides come in (Guide Curves wired).
    if matches!(node.node_type, NodeType::GenerateCurves { .. }) {
        let wired = node.inputs.get(1).is_some_and(|i| i.connected_output.is_some());
        guides_wired(ui, wired.then_some("its Guide Curves input"));
    }
    match &mut node.node_type {
        // Create
        NodeType::CreateCube { size, location, xform } => {
            location_group(ui, location, "/cube");
            super::form::xform_group(ui, xform, true, SHAPE_HINT);
            group(ui, "Shape", None, |f| { f.slider("Size", None, size, 0.1..=5.0, " m"); });
        }
        NodeType::CreateSphere { radius, segments, location, xform } => {
            location_group(ui, location, "/sphere");
            super::form::xform_group(ui, xform, true, SHAPE_HINT);
            group(ui, "Shape", None, |f| {
                f.slider("Radius", None, radius, 0.1..=3.0, " m");
                f.slider_u32("Segments", None, segments, 4..=64, "");
            });
        }
        NodeType::CreateGrid { rows, cols, size, location, xform } => {
            location_group(ui, location, "/grid");
            super::form::xform_group(ui, xform, true, SHAPE_HINT);
            group(ui, "Shape", None, |f| {
                f.slider_u32("Rows", None, rows, 1..=100, "");
                f.slider_u32("Columns", None, cols, 1..=100, "");
                f.slider("Size", None, size, 0.1..=20.0, " m");
            });
        }
        NodeType::Camera { location, xform, camera } => camera_rows(ui, location, xform, camera),
        NodeType::Light { location, xform, light } => super::light::light_rows(ui, location, xform, light, io, sel_id),
        NodeType::TestClip { seconds, fps_num, fps_den } => group(ui, "Clip", Some("A procedural walk on the spot, starting at 01:00:00:00"), |f| {
            f.slider("Length", None, seconds, 0.5..=60.0, " s");
            rate_row(f, fps_num, fps_den);
        }),

        // Files
        NodeType::ImageMerge { op, mix, bounds, .. } => {
            group(ui, "Merge", Some("B (the first input) with each A laid over it in turn (A, then A2…), alpha premultiplied, in the rendering space. The beauty is merged; other channels are B's"), |f| {
                use crate::core::image_ops::{Bounds, MergeOp};
                let ops: Vec<(MergeOp, String)> = MergeOp::ALL.iter().map(|o| (*o, format!("{o:?}"))).collect();
                let named: Vec<(MergeOp, &str)> = ops.iter().map(|(o, n)| (*o, n.as_str())).collect();
                dflt(f, op, MergeOp::default(), |f, v| { f.dropdown("Operation", Some("Over: A over B. Under: B over A. Plus, Minus, Multiply, Screen, Max, Min, Difference: channel by channel. In, Out: A inside or outside B's alpha. Atop: A over B, only inside B. Mask, Stencil: B inside or outside A's alpha"), v, &named); });
                dflt(f, mix, 1.0, |f, v| value_slider(f, "Mix", Some("0: B as it was; 1: the merge"), v, 0.0..=1.0, 0.01));
                dflt(f, bounds, Bounds::default(), |f, v| { f.choice("Bounds", Some("Which pixels the result has: every input's, B's or A's"), v, &[(Bounds::Union, "Union"), (Bounds::B, "B"), (Bounds::A, "A")]); });
            });
        }
        NodeType::ColourCorrect { grade, layers } => {
            group(ui, "Colour Correct", Some("In this order, in the rendering space: exposure, contrast about the pivot, saturation, gamma, gain, offset, then the clamps"), |f| {
                let d = crate::core::image_ops::Grade::default();
                dflt(f, &mut grade.exposure, d.exposure, |f, v| value_slider(f, "Exposure", Some("Stops: each one doubles"), v, -5.0..=5.0, 0.05));
                dflt(f, &mut grade.contrast, d.contrast, |f, v| value_slider(f, "Contrast", None, v, 0.0..=2.0, 0.01));
                dflt(f, &mut grade.pivot, d.pivot, |f, v| value_slider(f, "Pivot", Some("The value contrast leaves where it is: 0.18, middle grey"), v, 0.0..=1.0, 0.005));
                dflt(f, &mut grade.saturation, d.saturation, |f, v| value_slider(f, "Saturation", Some("0 grey, 1 as it is"), v, 0.0..=2.0, 0.01));
                dflt(f, &mut grade.gamma, d.gamma, |f, v| value_slider(f, "Gamma", None, v, 0.2..=2.0, 0.01));
                dflt(f, &mut grade.gain, d.gain, |f, v| colour_slider(f, "Gain", Some("Multiplied: one value for all three, or a colour from the square (red, green, blue apart then)"), v, 0.0..=4.0, 0.01));
                dflt(f, &mut grade.offset, d.offset, |f, v| colour_slider(f, "Offset", Some("Added: one value for all three, or a colour from the square (red, green, blue apart then)"), v, -0.5..=0.5, 0.005));
                dflt(f, &mut grade.clamp_black, d.clamp_black, |f, v| { f.toggle("Clamp black", Some("Nothing below 0"), v); });
                dflt(f, &mut grade.clamp_white, d.clamp_white, |f, v| { f.toggle("Clamp white", Some("Nothing above 1"), v); });
                dflt(f, layers, String::new(), |f, v| { f.text("Layers", Some("Other layers corrected too, by name: * any run of characters, ? one (diffuse* spec?); empty, the beauty only"), v, ""); });
            });
        }
        NodeType::Shuffle { sources, to } => {
            group(ui, "Channels", Some("Each of red, green, blue and alpha from a channel of the image (R, diffuse.r), of the second input (2:R), or a number (0, 1); empty, left as it is. Swapping works (R from G, G from R)"), |f| {
                for ((label, own), source) in ["Red", "Green", "Blue", "Alpha"].iter().zip(["R", "G", "B", "A"]).zip(sources.iter_mut()) {
                    dflt(f, source, own.to_string(), |f, v| { f.text(label, None, v, ""); });
                }
                dflt(f, to, String::new(), |f, v| { f.text("Into layer", Some("Where they go: empty, the beauty (R, G, B, A); a name, that layer (name.r, .g, .b, .a), the beauty left as it is"), v, ""); });
            });
        }
        NodeType::DeleteChannels { pattern, keep } => {
            group(ui, "Channels", Some("By name: * any run of characters, ? one; several apart by spaces (depth.* P.?)"), |f| {
                dflt(f, pattern, String::new(), |f, v| { f.text("Channels", None, v, ""); });
                dflt(f, keep, false, |f, v| { f.choice("", None, v, &[(false, "Delete them"), (true, "Keep only them")]); });
            });
        }
        NodeType::Constant { colour, width, height } => {
            group(ui, "Constant", Some("A flat colour, in the rendering space, alpha premultiplied"), |f| {
                let mut rgb = [colour[0], colour[1], colour[2]];
                dflt(f, &mut rgb, [0.18; 3], |f, v| colour_slider(f, "Colour", Some("One value for all three, or a colour from the square"), v, 0.0..=1.0, 0.01));
                colour[..3].copy_from_slice(&rgb);
                dflt(f, &mut colour[3], 1.0, |f, v| value_slider(f, "Alpha", None, v, 0.0..=1.0, 0.01));
                let mut wh = (*width, *height);
                dflt(f, &mut wh, (1920, 1080), |f, v| pair(f, "Size", None, &mut v.0, &mut v.1, ["W ", "H "], 1..=16384));
                (*width, *height) = wh;
            });
        }
        NodeType::Crop { x, y, width, height, frame } => {
            group(ui, "Box", Some("In frame pixels, from the top left"), |f| {
                let mut xy = (*x, *y);
                dflt(f, &mut xy, (0, 0), |f, v| pair(f, "Corner", None, &mut v.0, &mut v.1, ["X ", "Y "], -65536..=65536));
                (*x, *y) = xy;
                let mut wh = (*width, *height);
                dflt(f, &mut wh, (1920, 1080), |f, v| pair(f, "Size", None, &mut v.0, &mut v.1, ["W ", "H "], 1..=65536));
                (*width, *height) = wh;
                dflt(f, frame, true, |f, v| { f.toggle("Set the frame", Some("The frame becomes the box too; off, the frame stays and only pixels outside the box go"), v); });
            });
        }
        NodeType::Reformat { width, height, fit, filter, preserve_bbox, black_outside, clamp } => {
            use crate::core::image_ops::{Edges, Filter, Fit};
            group(ui, "Size", None, |f| {
                // A common size, or Custom: what the fields hold
                let mut at = FORMATS.iter().position(|(_, w, h)| w == width && h == height).unwrap_or(FORMATS.len());
                let mut choices: Vec<(usize, &str)> = FORMATS.iter().enumerate().map(|(k, (n, _, _))| (k, *n)).collect();
                choices.push((FORMATS.len(), "Custom"));
                f.dropdown("Format", Some("A common frame size; Custom, the size below"), &mut at, &choices);
                if let Some((_, w, h)) = FORMATS.get(at) {
                    (*width, *height) = (*w, *h);
                }
                let mut wh = (*width, *height);
                dflt(f, &mut wh, (1920, 1080), |f, v| pair(f, "Size", None, &mut v.0, &mut v.1, ["W ", "H "], 1..=65536));
                (*width, *height) = wh;
                dflt(f, fit, Fit::default(), |f, v| { f.choice("Fit", Some("Fit: all of it inside, its shape kept. Fill: the size filled, what is beyond cut. Distort: stretched. None: not scaled, centred: a crop both ways (pixels added round it, or cut from it)"), v, &[(Fit::Fit, "Fit"), (Fit::Fill, "Fill"), (Fit::Distort, "Distort"), (Fit::None, "None (Crop)")]); });
                dflt(f, filter, Filter::default(), |f, v| { f.choice("Filter", Some("Box: the pixels covered, averaged (good for shrinking). Bilinear: soft. Cubic: sharp"), v, &[(Filter::Box, "Box"), (Filter::Bilinear, "Bilinear"), (Filter::Cubic, "Cubic")]); });
            });
            group(ui, "Edges", None, |f| {
                let d = Edges::default();
                dflt(f, black_outside, d.black_outside, |f, v| { f.toggle("Black outside", Some("Outside the picture black; off, its outermost pixels carried on (camera shake, a texture)"), v); });
                dflt(f, clamp, d.clamp, |f, v| { f.toggle("Clamp", Some("Cubic's result kept within the pixels it is made of: no dark or bright halo at hard edges"), v); });
                dflt(f, preserve_bbox, d.preserve_bbox, |f, v| { f.toggle("Preserve bounding box", Some("Pixels that land beyond the new frame kept, not cut off (overscan)"), v); });
            });
        }
        NodeType::Transform2D { translate, rotate, scale, pivot, filter } => {
            use crate::core::image_ops::Filter;
            group(ui, "Transform", Some("In frame pixels: x right, y up; turned anticlockwise, in degrees, about the pivot"), |f| {
                dflt(f, translate, [0.0; 2], |f, v| numbers(f, "Translate", None, v, 1.0));
                dflt(f, rotate, 0.0, |f, v| value_slider(f, "Rotate", None, v, -180.0..=180.0, 0.5));
                dflt(f, scale, [1.0; 2], |f, v| numbers(f, "Scale", None, v, 0.01));
                dflt(f, pivot, [960.0, 540.0], |f, v| numbers(f, "Pivot", Some("From the frame's top left, in pixels"), v, 1.0));
                dflt(f, filter, Filter::default(), |f, v| { f.choice("Filter", None, v, &[(Filter::Box, "Box"), (Filter::Bilinear, "Bilinear"), (Filter::Cubic, "Cubic")]); });
            });
        }
        NodeType::Blur { size, gaussian } => {
            group(ui, "Blur", Some("Every channel, by a width in pixels across and down"), |f| {
                dflt(f, size, [4.0; 2], |f, v| numbers(f, "Size", None, v, 0.25));
                dflt(f, gaussian, true, |f, v| { f.choice("Filter", None, v, &[(true, "Gaussian"), (false, "Box")]); });
            });
        }
        NodeType::Invert { channels } => {
            use crate::core::image_ops::InvertChannels;
            group(ui, "Invert", Some("Each value v made 1 − v, in the channels chosen of the beauty"), |f| {
                let choices: Vec<(InvertChannels, &str)> = InvertChannels::ALL.iter().map(|c| (*c, c.label())).collect();
                dflt(f, channels, InvertChannels::default(), |f, v| { f.choice("Channels", None, v, &choices); });
            });
        }
        NodeType::Defocus { size, aspect } => {
            group(ui, "Defocus", Some("Every channel spread over a disc, as a lens out of focus: bright points become discs. In the rendering space, so highlights stay bright"), |f| {
                dflt(f, size, 10.0, |f, v| value_slider(f, "Size", Some("The disc across, in pixels"), v, 0.0..=100.0, 0.25));
                dflt(f, aspect, 1.0, |f, v| value_slider(f, "Aspect", Some("The disc's height over its width: 1 round, 2 twice as tall (anamorphic)"), v, 0.25..=4.0, 0.01));
            });
        }
        NodeType::Premultiply { undo } => {
            group(ui, "Alpha", Some("The beauty's colour multiplied by its alpha, or divided by it (where alpha is above 0)"), |f| {
                f.choice("", None, undo, &[(false, "Premultiply"), (true, "Unpremultiply")]);
            });
        }
        NodeType::WriteImage { path, colour, frames, start, end } => {
            group(ui, "File", Some("$F4 in the name is the frame (####, $F, $F2 to $F9 too). EXR keeps every channel as floats; PNG, JPEG, TIFF and TGA the beauty as 8-bit, alpha straight. Variables are put in: $GDIR/comp/$GNAME.$F4.exr"), |f| {
                path_row(f, path, "/path/to/comp.$F4.exr", io, sel_id, BrowseMode::Save, "Write image", &["exr", "png", "jpg", "tif", "tga"]);
                let file = crate::core::image_file::path_at(path, crate::core::vars::globals().frame);
                if !path.trim().is_empty() && file != path.trim() { f.status(Status::Info, format!("→ {file}")); }
            });
            group(ui, "Colour", Some("The colour it is written in. Automatic: an EXR in the rendering space; PNG, JPEG, TIFF and TGA as the Image Viewer shows it (its display and view, the look baked in), so the file matches the screen. A colour space chosen: converted to it, no view"), |f| {
                colour_space_row(f, colour, path, egui::Id::new(("write_image_colour", sel_id)), true);
            });
            group(ui, "Frames", None, |f| {
                use crate::types::WriteFrames;
                f.choice("Frames", None, frames, &[(WriteFrames::Scene, "Scene Range"), (WriteFrames::Current, "Current Frame"), (WriteFrames::Custom, "Custom")]);
                match frames {
                    WriteFrames::Scene => f.value("Range", format!("{} to {}", graph.scene.start, graph.scene.end)),
                    WriteFrames::Current => {}
                    WriteFrames::Custom => {
                        f.row("Start", None, |ui| form::number(ui, None, start, |d| d.speed(1)));
                        f.row("End", None, |ui| form::number(ui, None, end, |d| d.speed(1)));
                    }
                }
            });
            group(ui, "Write", None, |f| {
                f.buttons("Image", None, |ui| {
                    if ui.add_enabled(!path.trim().is_empty(), egui::Button::new("Write")).clicked() {
                        io.action = Some(PanelAction::WriteImage(sel_id));
                    }
                });
                match crate::core::image_ops::last(sel_id) {
                    None => {}
                    Some(Err(e)) => f.status(Status::Bad, e),
                    Some(Ok(done)) => f.status(Status::Ok, done),
                }
            });
        }
        NodeType::LoadImage { path, colour } => {
            group(ui, "File", Some("An image, or one of a sequence: $F4 is the frame in four digits ($F, $F2 to $F9 likewise; #### too). Picking one frame of a sequence takes the whole sequence. Variables are put in: $GDIR/plates/plate.$F4.exr"), |f| {
                path_row(f, path, "/path/to/plate.####.exr", io, sel_id, BrowseMode::File, "Open image", &["exr", "png", "jpg", "jpeg", "tif", "tiff", "tga", "hdr"]);
                // The file of the frame shown, and whether it is there.
                let frame = crate::core::vars::globals().frame;
                let file = crate::core::image_file::path_at(path, frame);
                if path.trim().is_empty() {
                    f.status(Status::Info, "No file set");
                } else {
                    if file != path.trim() { f.status(Status::Info, format!("→ {file}")); }
                    // Playing: nothing read here (the playback cache reads)
                    if crate::playback_cache::playing() {
                        f.status(Status::Info, "Playing");
                    } else { match crate::core::image_file::read(&file) {
                        Ok(img) => f.status(Status::Ok, format!("{} × {}, {} channels", img.width, img.height, img.channels.len())),
                        Err(e) => f.status(Status::Bad, e),
                    } }
                }
                // A sequence: its frames on disk, and the timeline set to them.
                if let Some((a, b)) = crate::core::image_file::sequence_range(path) {
                    f.value("Sequence", format!("frames {a} to {b}"));
                    let fps = crate::core::vars::globals().fps;
                    let range = crate::node_graph::SceneRange::from_stage(a as f64, b as f64, if fps > 0.0 { fps } else { 24.0 });
                    let set = f.buttons("", None, |ui| {
                        ui.button("Use as Scene Range")
                            .on_hover_text(format!("Make the scene's frames {a} to {b}, at its rate"))
                            .clicked()
                    });
                    if set {
                        io.action = Some(PanelAction::SceneRange(range));
                    }
                }
            });
            group(ui, "Colour", Some("The colour space the file's pixels are in, from the colour config: they are brought into the rendering space (ACEScg) as they are read, as a Nuke Read node does, and the Image Viewer shows them through its view. Automatic: an EXR or HDR already in the rendering space, other files as sRGB. A display space (sRGB - Display) undoes the view, so a picture made for a screen shows as it was"), |f| {
                colour_space_row(f, colour, path, egui::Id::new(("load_image_colour", sel_id)), false);
            });
        }
        NodeType::LoadVdb { path, location } => {
            group(ui, "File", Some("An OpenVDB file, or one of a sequence: $F4 is the frame in four digits (#### too). Picking one frame of a sequence takes the whole sequence. Imago reads its grids' names, types and bounds; renderers read the file itself"), |f| {
                path_row(f, path, "/path/to/smoke.####.vdb", io, sel_id, BrowseMode::File, "Open VDB", &["vdb"]);
                let frame = crate::core::vars::globals().frame;
                let file = crate::core::image_file::path_at(path, frame);
                if path.trim().is_empty() {
                    f.status(Status::Info, "No file set");
                } else {
                    if file != path.trim() { f.status(Status::Info, format!("→ {file}")); }
                    match crate::core::volume::cached(&file) {
                        Ok(v) => {
                            let names: Vec<&str> = v.grids.iter().map(|g| g.name.as_str()).collect();
                            f.status(Status::Ok, format!("{} grid(s): {}", names.len(), names.join(", ")));
                            if v.bounds().is_none() {
                                f.status(Status::Info, "The file does not give its bounds: no box in the Viewer, no extent written");
                            }
                        }
                        Err(e) => f.status(Status::Bad, e),
                    }
                }
                if let Some((a, b)) = crate::core::image_file::sequence_range(path) {
                    f.value("Sequence", format!("frames {a} to {b}"));
                }
            });
            location_group(ui, location, crate::core::volume::DEFAULT_LOCATION);
        }
        NodeType::GatherAssets { source, group_by, location, mode, overrides, added, snapshots } => {
            gather_rows(ui, io, sel_id, source, group_by, location, mode, overrides, added, snapshots);
        }
        NodeType::LoadUsd { path, mode, location, prim, convert, mask, payloads } => {
            group(ui, "File", Some("A USD file (.usda, .usdc, .usdz), read as primitives. Variables are put in: $GDIR/usd/set.usda"), |f| {
                path_row(f, path, "/path/to/file.usdz", io, sel_id, BrowseMode::File, "Open USD", &["usda", "usdc", "usdz", "usd", "abc"]);
                path_status(f, path);
            });
            let read = crate::core::vars::expand(path.trim(), &[]);
            load_mode_rows(ui, &read, mode, location, prim, *convert, mask, payloads);
            mask_rows(ui, mask);
            payload_rows(ui, payloads);
            group(ui, "Units and axis", None, |f| {
                f.toggle("Y-up metres", Some("Turn the stage to Y-up and scale it to metres by its upAxis and metersPerUnit, in its placement (the geometry stays as authored). Off: as authored, read as if Y-up metres. Either way, a layer written has it where Imago shows it, in the scene's axes and unit (File > Settings > Scene). Changing it reads the stage again"), convert);
            });
            if !read.is_empty() { usd_summary(ui, &read, *convert, mask, payloads, io); }
        }
        NodeType::RenderNode { mode, description, frames, start, end, step, .. } => {
            use crate::types::{RenderMode, WriteFrames};
            group(ui, "Render", Some("What comes in (its inputs merged, as Merge's), rendered or written when Local Submit is pressed, or from the command line: xms --headless scene.xms --render (or --write) --node NAME. Never on cook"), |f| {
                f.choice("Mode", Some("Imago Render: Imago's renderer (the Render Settings' own, Rray or Arnold), its images to the Render Settings' products (Output Image). Scene Description: the scene written as a .usda layer, for another command (husk, kick, a farm). Custom: nothing yet"), mode, &[(RenderMode::ImagoRender, "Imago Render"), (RenderMode::SceneDescription, "Scene Description"), (RenderMode::Custom, "Custom")]);
                let sd = *mode == RenderMode::SceneDescription;
                f.enabled(sd, |f| {
                    path_row(f, description, "$GDIR/$OPNAME.usda", io, sel_id, BrowseMode::Save, "Scene description", &["usda", "usdc"]);
                });
            });
            group(ui, "Frames", Some("The frames rendered, or written as time samples"), |f| {
                f.choice("Frames", None, frames, &[(WriteFrames::Scene, "Scene Range"), (WriteFrames::Current, "Current Frame"), (WriteFrames::Custom, "Custom")]);
                match frames {
                    WriteFrames::Scene => f.value("Range", format!("{} to {}", graph.scene.start, graph.scene.end)),
                    WriteFrames::Current => {}
                    WriteFrames::Custom => {
                        f.row("Start", None, |ui| form::number(ui, None, start, |d| d.speed(1)));
                        f.row("End", None, |ui| form::number(ui, None, end, |d| d.speed(1)));
                        f.row("Step", Some("Frames between two: whole frames for Imago Render, 0.5 writes a sample between frames in a scene description"), |ui| form::number(ui, None, step, |d| d.speed(0.05).range(0.05..=100.0)));
                    }
                }
            });
            group(ui, "Submit", None, |f| {
                use crate::core::command::{self, State};
                let run = command::snapshot(sel_id.0, 400);
                let running = run.as_ref().is_some_and(|r| r.state == State::Running);
                f.buttons("", None, |ui| {
                    let hint = match mode {
                        RenderMode::ImagoRender => "Render the graph's file as saved, in the background (xms --headless … --render … --node NAME): save first for changes to be rendered",
                        RenderMode::SceneDescription => "Write the scene description, here and now",
                        RenderMode::Custom => "Custom does nothing yet",
                    };
                    if ui.add_enabled(!running && *mode != RenderMode::Custom, egui::Button::new(format!("{} Local Submit", icons::PLAY))).on_hover_text(hint).clicked() {
                        io.action = Some(PanelAction::SubmitRender(sel_id));
                    }
                    if ui.add_enabled(running, egui::Button::new(format!("{} Stop", icons::STOP))).clicked() {
                        command::stop(sel_id.0);
                    }
                });
                match mode {
                    RenderMode::SceneDescription => match crate::usd_write::last(sel_id) {
                        None => {}
                        Some(Err(e)) => f.status(Status::Bad, e),
                        Some(Ok(r)) => f.status(Status::Ok, format!("Written: {} changed, {} added, over {} frames", r.changed, r.added, r.frames.max(1))),
                    },
                    _ => match &run {
                        None => {}
                        Some(r) => {
                            match &r.state {
                                State::Running => f.status(Status::Info, format!("Rendering: {:.0} s", r.elapsed.as_secs_f64())),
                                State::Done => f.status(Status::Ok, format!("Done in {:.0} s", r.elapsed.as_secs_f64())),
                                State::Stopped => f.status(Status::Info, "Stopped"),
                                State::Failed(why) => f.status(Status::Bad, why.clone()),
                            }
                            if let Some(p) = r.progress.filter(|_| running) {
                                f.wide(|ui| ui.add(egui::ProgressBar::new(p / 100.0).show_percentage()));
                            }
                        }
                    },
                }
            });
            if *mode != RenderMode::SceneDescription {
                if let Some(run) = crate::core::command::snapshot(sel_id.0, 400) {
                    super::render::console(ui, ("render_node_console", sel_id.0), Some(&run), 220.0, "");
                }
            }
        }
        NodeType::WriteUsd { path, frames, start, end, step, flatten } => {
            group(ui, "File", Some("A .usda layer with what the scene graph changed in its USD stages: it sublayers each stage's file and holds only opinions over it. Opened on its own it gives what Imago shows"), |f| {
                path_row(f, path, "/path/to/edits.usda", io, sel_id, BrowseMode::Save, "Write USD layer", &["usda", "usdc"]);
                f.toggle("Flatten", Some("One file of the whole scene: the stages' files and Imago's changes composed into it, as USD's flatten (usdcat --flatten), time samples kept; no sublayers or references, so it opens without the files it came from. .usda or .usdc by its name. Off: an override layer over the files"), flatten);
                if !*flatten && path.trim().to_ascii_lowercase().ends_with(".usdc") {
                    f.status(Status::Bad, "An override layer is .usda: turn Flatten on for .usdc");
                }
            });
            group(ui, "Frames", Some("The frames written: what changes from one to the next is written as time samples, the rest as single values. Nothing above it changing over time, one frame is written"), |f| {
                use crate::types::WriteFrames;
                f.choice("Frames", None, frames, &[(WriteFrames::Scene, "Scene Range"), (WriteFrames::Current, "Current Frame"), (WriteFrames::Custom, "Custom")]);
                match frames {
                    WriteFrames::Scene => f.value("Range", format!("{} to {}", graph.scene.start, graph.scene.end)),
                    WriteFrames::Current => {}
                    WriteFrames::Custom => {
                        f.row("Start", None, |ui| form::number(ui, None, start, |d| d.speed(1)));
                        f.row("End", None, |ui| form::number(ui, None, end, |d| d.speed(1)));
                        f.row("Step", Some("Frames between two written: 0.5 writes a sample between frames, for motion blur"), |ui| form::number(ui, None, step, |d| d.speed(0.05).range(0.05..=100.0)));
                    }
                }
            });
            group(ui, "Write", None, |f| {
                f.buttons("Override layer", Some("Moved prims get their own transform, changed geometry its changed attributes, pruned prims are deactivated, prims made in Imago are added. Over the frames, what changes as time samples"), |ui| {
                    if ui.add_enabled(!path.trim().is_empty(), egui::Button::new("Write")).clicked() {
                        io.action = Some(PanelAction::WriteUsd(sel_id));
                    }
                });
                match crate::usd_write::last(sel_id) {
                    None => {}
                    Some(Err(e)) => f.status(Status::Bad, e),
                    Some(Ok(r)) => {
                        let arcs = if r.referenced > 0 { format!(", {} referenced", r.referenced) } else { String::new() };
                        let over = if r.frames > 1 { format!(", over {} frames", r.frames) } else { String::new() };
                        f.status(Status::Ok, format!("Written: {} changed, {} deactivated, {} added{arcs}{over}", r.changed, r.deactivated, r.added));
                        for s in r.skipped.iter().take(8) { f.status(Status::Info, format!("Not written: {s}")); }
                        if r.skipped.len() > 8 { f.status(Status::Info, format!("… and {} more not written", r.skipped.len() - 8)); }
                        for n in &r.notes { f.status(Status::Info, n); }
                    }
                }
            });
        }
        NodeType::LoadFbx { path, take } => {
            group(ui, "File", Some("Everything the file holds. Clip: the skeleton and one take, baked per frame, with the mesh skinned to it. Geometry: every mesh as a packed primitive, placed where the file has it, with normals, texture coordinates, colours, material and skin weights by joint name. Rest: the skeleton in the pose its skin was bound in, one frame. Read Y up, in metres; written back in the file's own axes and unit"), |f| {
                path_row(f, path, "/path/to/take.fbx", io, sel_id, BrowseMode::File, "Open FBX", FBX_EXTS);
                take_rows(f, crate::fbx_loader::load_fbx_cached(path, *take), take);
            });
            if let Ok(scene) = crate::fbx_loader::load_scene_cached(path) { fbx_contents(ui, &scene.info); }
            clip_summary(ui, anim, false);
        }
        NodeType::LoadFbxDir { dir, index, take } => {
            let files = crate::fbx_loader::list_fbx(dir);
            group(ui, "Folder", Some("One FBX of the folder at a time. Write FBX can run over all of them"), |f| {
                path_row(f, dir, "/path/to/folder", io, sel_id, BrowseMode::Folder, "Choose FBX folder", &["fbx"]);
                if files.is_empty() {
                    f.status(if dir.is_empty() { Status::Info } else { Status::Bad }, if dir.is_empty() { "No folder set" } else { "No .fbx files in this folder" });
                    return;
                }
                let last = files.len() as u32 - 1;
                *index = (*index).min(last);
                let name = |i: usize| files[i].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                f.row("File", None, |ui| {
                    ui.horizontal(|ui| {
                        if ui.add_enabled(*index > 0, egui::Button::new(icons::CARET_LEFT)).clicked() { *index -= 1; }
                        if ui.add_enabled(*index < last, egui::Button::new(icons::CARET_RIGHT)).clicked() { *index += 1; }
                        egui::ComboBox::from_id_salt("fbx_dir_file")
                            .width(ui.available_width() - 8.0)
                            .selected_text(format!("{} of {}  {}", *index + 1, files.len(), name(*index as usize)))
                            .show_ui_hold(ui, |ui| {
                                for i in 0..files.len() { ui.selectable_value(index, i as u32, format!("{}  {}", i + 1, name(i))); }
                            });
                    });
                });
                take_rows(f, crate::fbx_loader::load_fbx_cached(&files[*index as usize].to_string_lossy(), *take), take);
            });
            clip_summary(ui, anim, false);
        }
        NodeType::LoadFbxMesh { path } => group(ui, "File", Some("Every mesh of an FBX file, where it stands, as primitives. A set for Body Collide to keep a character out of"), |f| {
            path_row(f, path, "/path/to/set.fbx", io, sel_id, BrowseMode::File, "Open FBX", &["fbx"]);
            match crate::fbx_loader::load_meshes_cached(path) {
                Ok(meshes) => {
                    let tris: usize = meshes.iter().map(|m| m.1.indices.len() / 3).sum();
                    f.status(Status::Ok, format!("{} mesh{}, {} triangles", meshes.len(), if meshes.len() == 1 { "" } else { "es" }, tris));
                }
                Err(e) if path.is_empty() => { let _ = e; f.status(Status::Info, "No file set"); }
                Err(e) => f.status(Status::Bad, e),
            }
        }),
        NodeType::WriteFbx { path, mesh } => {
            group(ui, "File", Some("Its own variables in the path: {dir} source folder, {file} source file, {char} character, {take} take name; and the built-ins ($GDIR, $GNAME, $F…)"), |f| {
                path_row(f, path, crate::types::DEFAULT_WRITE_PATH, io, sel_id, BrowseMode::Folder, "Choose output folder", &["fbx"]);
                f.toggle("Mesh", Some("Also write the skinned mesh, its skin and bind pose. Off: the skeleton and its motion only, for importing onto a skeleton the engine already has"), mesh);
                match &anim.output {
                    Some(c) => {
                        f.value("Writes", crate::fbx_writer::resolve_path(path, c).display().to_string());
                        f.value("Content", format!("{} joints, {}{}", c.joints.len(),
                            if c.frames > 1 { format!("{} frames", c.frames) } else { "one pose".into() },
                            match (&c.skin, *mesh) { (Some(s), true) => format!(", mesh of {} vertices", s.positions.len()), _ => String::new() }));
                        f.value("Space", space_line(c));
                    }
                    None => f.status(Status::Info, "No clip connected"),
                }
            });
            let running = io.batch.0.lock().unwrap().running;
            group(ui, "Write", None, |f| {
                f.enabled(!running, |f| {
                    f.buttons("This node", None, |ui| {
                        if ui.button("This file").clicked() { io.action = Some(PanelAction::Write { targets: vec![sel_id], all_files: false }); }
                        if ui.add_enabled(batch_files > 0, egui::Button::new(format!("Whole folder ({batch_files})"))).clicked() {
                            io.action = Some(PanelAction::Write { targets: vec![sel_id], all_files: true });
                        }
                    });
                    f.buttons(&format!("All {} Write nodes", all_writers.len()), None, |ui| {
                        if ui.button("This file").clicked() { io.action = Some(PanelAction::Write { targets: all_writers.clone(), all_files: false }); }
                        if ui.add_enabled(batch_files > 0, egui::Button::new(format!("Whole folder ({batch_files})"))).clicked() {
                            io.action = Some(PanelAction::Write { targets: all_writers.clone(), all_files: true });
                        }
                    });
                });
            });
            batch_log(ui, io.batch);
        }

        // Modify
        NodeType::Transform { translation, rotation, scale, pivot, order } => {
            let clip = anim.input.is_some();
            let mut reset = false;
            group_with(ui, "Transform",
                Some("Moves whatever comes in: a mesh, primitives (the picked ones, or all of them), or a clip. A clip moves by its top joints, so its skinned mesh moves with it once. Scale, then rotate in the Rotate Order, both about the Pivot, then translate"),
                |ui| { if ui.small_button("Reset").clicked() { reset = true; } },
                |f| {
                    let mut t = translation.to_array();
                    if f.xyz("Translate", None, &mut t, 0.01, "") { *translation = Vec3::from_array(t); }
                    let mut deg = [rotation.x.to_degrees(), rotation.y.to_degrees(), rotation.z.to_degrees()];
                    if f.xyz("Rotate", None, &mut deg, 0.5, "°") { *rotation = Vec3::new(deg[0].to_radians(), deg[1].to_radians(), deg[2].to_radians()); }
                    let orders: Vec<(crate::types::RotationOrder, &str)> = crate::types::RotationOrder::ALL.iter().map(|o| (*o, o.label())).collect();
                    f.dropdown("Rotate Order", Some("The order the three turns are made in, about the world's axes: XYZ turns about X first, as USD's rotateXYZ, Maya's and Houdini's xyz"), order, &orders);
                    if clip {
                        let mut s = scale.x;
                        if f.drag("Scale", Some("A skeleton scales the same on every axis"), &mut s, 0.01, "").changed() { *scale = Vec3::splat(s); }
                    } else {
                        let mut s = scale.to_array();
                        if f.xyz("Scale", None, &mut s, 0.01, "") { *scale = Vec3::from_array(s); }
                    }
                    let mut p = pivot.to_array();
                    if f.xyz("Pivot", Some("The point it turns and scales about, in the space of what comes in; the handles in the Viewer are there"), &mut p, 0.01, "") { *pivot = Vec3::from_array(p); }
                });
            if reset { *translation = Vec3::ZERO; *rotation = Vec3::ZERO; *scale = Vec3::ONE; *pivot = Vec3::ZERO; }
            if clip { clip_summary(ui, anim, true); }
        }
        NodeType::LocalAnimation { start, end, .. } => group(ui, "Local Animation",
            Some("Keys on the parameters of the operator wired into it, on frames of its own: local frame 0 falls on Start. Key them in the Keys group below, or with S"),
            |f| {
                let (mut a, mut b) = (*start as i32, *end as i32);
                if f.row("Start", Some("The scene frame its local frame 0 falls on"), |ui| form::number(ui, None, &mut a, |d| d.speed(0.25))).changed() { *start = a as i64; }
                if f.row("End", Some("The scene frame it ends on: held before Start and after End"), |ui| form::number(ui, None, &mut b, |d| d.speed(0.25))).changed() { *end = (b as i64).max(*start); }
                for (k, v) in &time_info { f.value(k, v.clone()); }
                if let Some(r) = range_now { f.value("Range", format!("{:.0} to {:.0}, {:.0} frames", r.0, r.1, r.1 - r.0 + 1.0)); }
            }),
        NodeType::MergeAnimation { align, match_rate, inputs } => group(ui, "Merge Animation",
            Some("Its inputs as one, as Merge does, each first moved or stretched in time. Wiring the last input adds another"),
            |f| {
                if f.drag_u32("Inputs", Some("How many inputs. Fewer drops the wires on the ones taken away"), inputs, 2..=64).changed() { resync = true; }
                let options: Vec<(crate::types::AnimAlign, &str)> = crate::types::AnimAlign::ALL.iter().map(|a| (*a, a.label())).collect();
                f.choice("Align", Some("First, Last and Middle line every input up with input A; Stretch and Shrink fit every input over the longest or shortest range"), align, &options);
                f.toggle("Match rate", Some("Clips coming in are resampled to the scene's rate first"), match_rate);
                for (k, v) in &time_info { f.value(k, v.clone()); }
                if let Some(r) = range_now { f.value("Range", format!("{:.0} to {:.0}", r.0, r.1)); }
            }),
        NodeType::Merge { mode, inputs } => group(ui, "Merge", Some("Its inputs, in order: on the same path the later is the stronger. Wiring the last input adds another"), |f| {
            if f.drag_u32("Inputs", Some("How many inputs. Fewer drops the wires on the ones taken away"), inputs, 2..=64).changed() { resync = true; }
            f.choice("Mode", Some("Auto goes by the first input: primitives are merged as primitives, a plain mesh or a clip becomes one mesh. Primitives and Flatten force one or the other"),
                mode, &[(MergeMode::Auto, "Auto"), (MergeMode::Primitives, "Primitives"), (MergeMode::Flatten, "Flatten")]);
            match mode {
                MergeMode::Auto => f.status(Status::Info, "Primitives when A brings primitives, else one mesh"),
                MergeMode::Primitives => f.status(Status::Info, "The inputs side by side; on the same path, the later is the stronger"),
                MergeMode::Flatten => f.status(Status::Info, "All the inputs as one mesh"),
            }
        }),
        NodeType::Ice { params, snippet, groom, .. } => {
            io.snippet_here = *snippet;
            if *groom {
                group(ui, "Interactive Groom", None, |f| { f.status(Status::Info, "Its layers below, on the skin wired in. Its ICE graph is in the Interactive Session pane (Window menu, or the button below)"); });
            } else if *snippet {
                group(ui, "ISnippet", None, |f| { f.status(Status::Info, "One snippet, locked inside: its code is below. Make ICE Graph gives the nodes it runs as an ICreationEngine of their own"); });
            } else {
                group(ui, "ICE graph", None, |f| { f.status(Status::Info, "Double-click the node, or select it and press ↓, to open its ICE graph"); });
            }
            if !io.ice_params.is_empty() {
                group(ui, "Parameters", Some("Its graph's Parameter nodes, by name: the value it gives each, the node's default until set"), |f| {
                    // Each kept on the operator (`ice::compound::keep_params`).
                    for (name, _) in &io.ice_params {
                        let Some(j) = params.get_mut(name) else { continue };
                        let Ok(mut v) = serde_json::from_value::<xms_ice::Value>(j.clone()) else { continue };
                        let was = v;
                        crate::ice::ui::value_row(f, name, &mut v);
                        if v != was {
                            *j = serde_json::to_value(v).unwrap_or_default();
                        }
                    }
                });
            }
            // Its graph's node settings promoted to it (a seed, a path).
            crate::properties::ui::promoted_groups(ui, &io.ice_settings, params);
        }

        // Primitives
        NodeType::PickPrims { pattern } => group(ui, "Pick", Some("The nodes after this one work on the picked primitives only and pass the others through: Edit Poly, Transform and the UV nodes all do"), |f| {
            pattern_rows(f, "pick_prims", "Paths", pattern, &prim_paths, false);
            if prim_paths.is_empty() { f.status(Status::Info, "No primitives coming in"); }
        }),
        NodeType::PrunePrims { pattern, keep } => group(ui, "Prune", Some("The primitives to prune are listed in the Prims Location tab"), |f| {
            f.choice("Matches", Some("Remove the primitives the Prims Location tab lists, or keep only those"), keep, &[(false, "Remove"), (true, "Keep only")]);
            // Graphs from before the tab pruned by a pattern of their own,
            // still used while the tab is empty.
            if !pattern.trim().is_empty() {
                pattern_rows(f, "prune_prims", "Older pattern", pattern, &prim_paths, false);
                f.status(Status::Info, "From an older graph: used while the Prims Location tab is empty");
            } else {
                f.status(Status::Info, "Which primitives: the Prims Location tab. Empty, nothing is pruned");
            }
            if prim_paths.is_empty() { f.status(Status::Info, "No primitives coming in"); }
        }),
        NodeType::SetAttribute { rows } => {
            let frame = crate::core::vars::globals().frame as f64;
            set_attribute_rows(ui, rows, located, prim_paths.len(), frame)
        }
        NodeType::EditPrimitive { kind, edits } => {
            super::edit_primitive::rows(ui, kind, edits, &mut node.channels, &edit_in, located)
        }
        NodeType::InteractiveEditSession { steps } => {
            explode = super::interactive_edit_session::rows(ui, steps) == Some(super::interactive_edit_session::Ask::Explode);
        }
        NodeType::Reparent { parent, mode, keep_world } => {
            super::reparent::rows(ui, parent, mode, keep_world, &reparent_in, located)
        }
        NodeType::Rename {
            find,
            replace,
            prefix,
            suffix,
        } => super::rename::rename_rows(ui, find, replace, prefix, suffix, &rename_in, located),
        NodeType::Duplicate { copies } => super::rename::duplicate_rows(ui, copies, &rename_in, located),
        NodeType::Normals {
            context,
            weighting,
            cusp,
        } => super::frames::normals_rows(ui, context, weighting, cusp),
        NodeType::Tangents {
            context,
            from,
            uv,
            bitangents,
        } => super::frames::tangents_rows(ui, context, from, uv, bitangents),
        NodeType::PaintAttribute {
            channels,
            active,
            data,
            resolution,
        } => super::paint::rows(ui, channels, active, data, resolution),
        t @ (NodeType::GenerateCurves { .. }
        | NodeType::GenerateSpines { .. }
        | NodeType::Scraggle { .. }
        | NodeType::DrawCurves { .. }
        | NodeType::Length { .. }
        | NodeType::Lift { .. }
        | NodeType::Collide { .. }
        | NodeType::Bend { .. }
        | NodeType::GroomMask { .. }
        | NodeType::Clump { .. }
        | NodeType::Frizz { .. }
        | NodeType::GroomBrushes { .. }
        | NodeType::GroomStack { .. }) => {
            groom_rows(ui, t);
        }
        NodeType::LightLinker { links } => super::light_link::rows(
            ui,
            links,
            &super::light_link::Scene {
                paths: &scene_in,
                lights: &lights_in,
                selected: &io.scene_paths,
                held: &held_in,
            },
        ),
        NodeType::Collection {
            name,
            location,
            includes,
            excludes,
            explicit_only,
        } => super::collections::rows(
            ui,
            &mut super::collections::Rows {
                name,
                location,
                includes,
                excludes,
                explicit_only,
            },
            &scene_in,
            &io.scene_paths,
            &held_in,
        ),
        NodeType::DeleteAttribute { names, context } => super::rename::delete_attribute_rows(ui, names, context, &attrs_in),
        NodeType::RenameAttribute { from, to, context } => {
            super::rename::rename_attribute_rows(ui, from, to, context, &attrs_in)
        }
        NodeType::Variant {
            mode,
            choices,
            location,
            set,
            names,
            selected,
        } => resync |= super::variant::rows(ui, mode, choices, location, set, names, selected, &variant_in),
        NodeType::Material { surface } => material_rows(ui, surface, &node.name, io, sel_id),
        NodeType::MaterialX { graph } => crate::materialx::params::operator(ui, sel_id, &node.name, graph, io),
        NodeType::MaterialBinding { library, inputs, .. } => {
            resync |= binding_rows(ui, library, inputs, &binding_ports, crate::core::locations::rows(&node.locations).count());
        }
        // Render
        NodeType::RenderCommons { scene } => super::render::scene_settings_rows(ui, scene, &render_in),
        NodeType::RenderSettings { renderer } => super::render::renderer_rows(ui, renderer, &render_in, sel_id),
        NodeType::RenderVariables { vars } => super::render::variables_rows(ui, vars, &render_in),
        NodeType::GeometryRenderSettings { values } => super::render::geometry_rows(ui, values, sel_id),
        NodeType::RenderCommand { command } => super::render::command_rows(ui, command, sel_id, &node.name, &command_in, io),
        NodeType::UnpackPrims => group(ui, "Unpack", Some("Nodes that need one mesh do this on their own. Unpack makes it explicit, or drops a pick"), |f| {
            f.value("In", format!("{} primitives", prim_paths.len()));
            f.value("Out", "One mesh");
        }),

        // UV
        NodeType::UvUnwrap { method, angle, margin, axis, tiles } => {
            use crate::core::uv::UvMethod;
            group(ui, "Unwrap", Some("The UV Editor pane shows the layout"), |f| {
                f.choice("Method", Some("Conformal: charts by normal angle, each flattened with least squares conformal maps and packed at equal density"),
                    method, &[(UvMethod::Conformal, "Conformal"), (UvMethod::Box, "Box"), (UvMethod::Planar, "Planar")]);
                match method {
                    UvMethod::Conformal => { f.slider("Chart angle", Some("Smaller: more charts, less distortion"), angle, 5.0..=89.0, "°"); }
                    UvMethod::Planar => { f.choice("Along", None, axis, &[(0, "X"), (1, "Y"), (2, "Z")]); }
                    UvMethod::Box => {}
                }
                f.slider("Margin", Some("Gap between charts, in UV space"), margin, 0.0..=0.1, "");
                f.drag_u32("UDIM tiles", Some("The separate pieces of the mesh spread over this many tiles. Pieces close together share one; the most surface goes to 1001"), tiles, 1..=100);
                if *tiles > 1 { f.value("", format!("1001 to {}", 1000 + *tiles)); }
            });
        }
        NodeType::UvTransform { offset, rotate, scale } => group(ui, "Transform", None, |f| {
            f.uv("Translate", None, offset, 0.005);
            f.drag("Rotate", None, rotate, 0.5, "°");
            f.uv("Scale", None, scale, 0.005);
        }),
        NodeType::UvEdit { edits } => {
            group(ui, "Islands", Some("In the UV Editor pane: click an island to select it, drag to move it"), |f| {
                if edits.is_empty() { f.status(Status::Info, "No island edited yet"); }
                else { f.value("Edited", format!("{} island{}", edits.len(), if edits.len() == 1 { "" } else { "s" })); }
            });
            let mut remove = None;
            for (i, e) in edits.iter_mut().enumerate() {
                let mut turn = false; let (mut flip_u, mut flip_v) = (false, false);
                group_with(ui, &format!("Island {}", e.island), None, |ui| {
                    if ui.small_button(icons::TRASH).on_hover_text("Remove this edit").clicked() { remove = Some(i); }
                    if ui.small_button("Flip V").clicked() { flip_v = true; }
                    if ui.small_button("Flip U").clicked() { flip_u = true; }
                    if ui.small_button(format!("{} 90°", icons::ARROW_COUNTER_CLOCKWISE)).clicked() { turn = true; }
                }, |f| {
                    f.uv("Translate", None, &mut e.offset, 0.002);
                    f.drag("Rotate", None, &mut e.rotate, 0.5, "°");
                    f.uv("Scale", None, &mut e.scale, 0.005);
                });
                if turn { e.rotate = (e.rotate + 90.0) % 360.0; }
                if flip_u { e.scale[0] = -e.scale[0]; }
                if flip_v { e.scale[1] = -e.scale[1]; }
            }
            if let Some(i) = remove { edits.remove(i); }
        }

        // Animation
        NodeType::RenameJoints { find, replace, strip_namespace, prefix } => {
            let names: Vec<String> = anim.input.as_ref().map(|c| c.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
            group(ui, "Rename", Some("Find is a regular expression, case ignored. Replace may use $1, $2 for its groups"), |f| {
                f.toggle("Strip namespace", Some("Remove the text up to the last ':'"), strip_namespace);
                pattern_rows(f, "rename_find", "Find", find, &names, true);
                f.text("Replace", None, replace, "");
                f.text("Prefix", None, prefix, "");
            });
            if let (Some(i), Some(o)) = (&anim.input, &anim.output) {
                group(ui, "Result", None, |f| f.wide(|ui| {
                    egui::ScrollArea::vertical().id_salt("rename_preview").max_height(220.0).show(ui, |ui| {
                        for (a, b) in i.joints.iter().zip(o.joints.iter()) {
                            let col = if a.name == b.name { ink::DIM() } else { ink::VALUE() };
                            ui.colored_label(col, format!("{}  >  {}", a.name, b.name));
                        }
                    });
                }));
            }
        }
        NodeType::TrimClip { head, tail } => {
            group(ui, "Trim", Some("Frames cut from the start and from the end of the clip"), |f| {
                let max = anim.input.as_ref().map(|i| i.frames.saturating_sub(1) as u32).unwrap_or(100_000);
                f.drag_u32("Cut at start", None, head, 0..=max);
                f.drag_u32("Cut at end", None, tail, 0..=max);
                if let Some(i) = &anim.input {
                    let playhead = i.frame_at(anim.time).clamp(i.start_frame, i.end_frame());
                    f.buttons("Playhead", None, |ui| {
                        if ui.button("Start here").clicked() { *head = (playhead - i.start_frame) as u32; *tail = (*tail).min(max - *head); }
                        if ui.button("End here").clicked() { *tail = (i.end_frame() - playhead) as u32; *head = (*head).min(max - *tail); }
                        if ui.button("Reset").clicked() { *head = 0; *tail = 0; }
                    });
                }
            });
            clip_summary(ui, anim, true);
        }
        NodeType::Retime { fps_num, fps_den, mode } => {
            group(ui, "Retime", None, |f| {
                rate_row(f, fps_num, fps_den);
                f.choice("Mode", Some("Resample keeps the duration and makes new frames. Reinterpret keeps the frames and changes the speed"),
                    mode, &[(RetimeMode::Resample, "Resample"), (RetimeMode::Reinterpret, "Reinterpret")]);
            });
            clip_summary(ui, anim, true);
        }
        NodeType::SetTimecode { hours, minutes, seconds, frames, drop_frame } => {
            group(ui, "Timecode", None, |f| {
                let tb = anim.input.as_ref().map(|i| i.rate.timebase() as u32).unwrap_or(120);
                f.row("Start", Some("Hours : minutes : seconds : frames"), |ui| {
                    ui.horizontal(|ui| {
                        form::number(ui, None, hours, |d| d.range(0..=23));
                        ui.label(":");
                        form::number(ui, None, minutes, |d| d.range(0..=59));
                        ui.label(":");
                        form::number(ui, None, seconds, |d| d.range(0..=59));
                        ui.label(":");
                        form::number(ui, None, frames, |d| d.range(0..=tb.saturating_sub(1)));
                    });
                });
                let can_drop = anim.input.as_ref().map(|i| i.rate.supports_drop_frame()).unwrap_or(true);
                f.enabled(can_drop, |f| { f.toggle("Drop frame", Some("29.97 and 59.94 only"), drop_frame); });
            });
            clip_summary(ui, anim, true);
        }
        NodeType::TimeWarp { speed, reverse } => {
            group(ui, "Time warp", None, |f| {
                f.drag("Speed", None, speed, 0.01, " ×");
                *speed = speed.clamp(0.05, 20.0);
                f.toggle("Reverse", None, reverse);
            });
            clip_summary(ui, anim, true);
        }
        NodeType::BlendClips { blend, align } => {
            group(ui, "Blend", Some("The first input, then the second. Joints are matched by name"), |f| {
                f.slider_u32("Blend", Some("Frames over which one clip becomes the other"), blend, 0..=240, "");
                f.toggle("Align", Some("Start the second clip where the first one ends"), align);
            });
            clip_summary(ui, anim, true);
        }
        NodeType::LoopClip { blend } => {
            group(ui, "Loop", Some("The end of the clip eased into the pose of its first frame. Travel is kept"), |f| {
                f.slider_u32("Blend", Some("Frames over which the end is eased"), blend, 0..=240, "");
            });
            clip_summary(ui, anim, true);
        }
        NodeType::MirrorClip => {
            group(ui, "Mirror", Some("Joints pair up by name: Left / Right, L_ / R_, _L / _R"), |f| {
                f.status(Status::Info, "Left and right swap, the motion is reflected");
            });
            clip_summary(ui, anim, true);
        }
        NodeType::SmoothClip { radius, amount, translations } => {
            group(ui, "Smooth", None, |f| {
                f.slider_u32("Radius", Some("Frames on each side"), radius, 0..=30, "");
                f.slider("Amount", None, amount, 0.0..=1.0, "");
                f.toggle("Positions too", None, translations);
            });
            clip_summary(ui, anim, true);
        }
        NodeType::InPlace { keep_height, to_root } => {
            group(ui, "In place", None, |f| {
                f.toggle("Keep height", Some("Keep the up and down motion"), keep_height);
                f.toggle("Root motion", Some("The joint above the hips carries the travel, the hips stay under it"), to_root);
            });
            clip_summary(ui, anim, true);
        }
        NodeType::FloorClip { height } => {
            group(ui, "Floor", None, |f| {
                f.drag("Height", None, height, 0.005, " m");
                if let Some(i) = &anim.input { f.value("Lowest now", format!("{:.3} m", i.lowest_point())); }
            });
            clip_summary(ui, anim, true);
        }
        NodeType::PruneJoints { words } => {
            let names: Vec<String> = anim.input.as_ref().map(|c| c.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
            group(ui, "Prune", Some("Each matching joint goes, with everything below it"), |f| {
                pattern_rows(f, "prune_words", "Joints", words, &names, false);
                if let (Some(i), Some(o)) = (&anim.input, &anim.output) { f.value("Joints", format!("{} in, {} out", i.joints.len(), o.joints.len())); }
            });
        }
        NodeType::TransformClip { .. } | NodeType::Calamari { .. } => group(ui, "Older node", None, |f| {
            f.status(Status::Info, "Open the graph again to bring this node up to date");
        }),

        // Mocap
        NodeType::SplitSkeleton { picks } => {
            let input = anim.input.clone();
            let chars: Vec<(usize, String)> = input.as_ref()
                .map(|c| c.character_roots().into_iter().map(|r| (r, c.character_name(r))).collect())
                .unwrap_or_default();
            let (mut detect, mut add) = (false, false);
            let mut removed = false;
            group_with(ui, "Outputs", Some("One output per character"), |ui| {
                if ui.add_enabled(!chars.is_empty(), egui::Button::new("Detect").small())
                    .on_hover_text("One output per character found in the incoming clip").clicked() { detect = true; }
                if ui.small_button("+").on_hover_text("Add an output").clicked() { add = true; }
            }, |f| {
                let mut remove = None;
                for (n, pick) in picks.iter_mut().enumerate() {
                    f.row(&format!("Output {}", n + 1), None, |ui| {
                        ui.horizontal(|ui| {
                            let text = match &*pick {
                                SplitPick::Character(i) => match chars.get(*i as usize) {
                                    Some((_, name)) => format!("Character {}: {name}", i + 1),
                                    None            => format!("Character {} (not in this file)", i + 1),
                                },
                                SplitPick::Joint(name) => format!("Joint {name}"),
                            };
                            egui::ComboBox::from_id_salt(("split_pick", n))
                                .width(ui.available_width() - 30.0)
                                .selected_text(text)
                                .show_ui_hold(ui, |ui| {
                                    ui.weak("Characters, by position");
                                    for (i, (_, name)) in chars.iter().enumerate() {
                                        ui.selectable_value(pick, SplitPick::Character(i as u32), format!("Character {}: {name}", i + 1));
                                    }
                                    if let Some(c) = &input {
                                        ui.separator();
                                        ui.weak("Any joint, by name");
                                        for j in &c.joints { ui.selectable_value(pick, SplitPick::Joint(j.name.clone()), &j.name); }
                                    }
                                });
                            if ui.small_button(icons::TRASH).on_hover_text("Remove this output").clicked() { remove = Some(n); }
                        });
                    });
                }
                if let Some(n) = remove { picks.remove(n); removed = true; }
            });
            if detect { *picks = (0..chars.len() as u32).map(SplitPick::Character).collect(); }
            if add { picks.push(SplitPick::Character(picks.len() as u32)); }
            resync |= detect || add || removed;
            group(ui, "Characters in", None, |f| match &input {
                None => f.status(Status::Info, "No clip connected"),
                Some(_) if chars.is_empty() => f.status(Status::Info, "None found in the incoming clip"),
                Some(c) => for (i, (root, name)) in chars.iter().enumerate() {
                    f.value(&format!("{}", i + 1), format!("{name}: {} joints from \"{}\"", c.subtree(*root).len(), c.joints[*root].name));
                },
            });
        }
        NodeType::Retarget => {
            group(ui, "Retarget", Some("The motion of the first input on the skeleton of the second. Joints are matched by the part of the body they are (from a Characterize node, or read from the names), the rest by name, ignoring namespaces and the prefix each skeleton shares. The skeletons may rest in different poses: bones are lined up at rest first"), |f| {
                match (&anim.input, &anim.output) {
                    (Some(i), Some(o)) => {
                        let (hi, ho) = (crate::core::human::Human::of(i), crate::core::human::Human::of(o));
                        f.value("Motion", format!("{} joints, {}", i.joints.len(), hi.convention));
                        f.value("Result", format!("{} joints, {}", o.joints.len(), ho.convention));
                    }
                    _ => f.status(Status::Info, "Connect a clip to both inputs"),
                }
            });
            clip_summary(ui, anim, true);
        }
        NodeType::Placeholder { inputs, outputs, description, .. } => {
            group(ui, "Placeholder", Some("A node that does not exist yet. Each input goes to the output of the same number unchanged. Save the graph to show how a new node should work: its name, its inputs and outputs and the description travel in the file"), |f| {
                f.status(Status::Info, "Input 1 goes to output 1 unchanged, input 2 to output 2, and so on");
            });
            for (title, list, base) in [("Inputs", inputs, "In"), ("Outputs", outputs, "Out")] {
                group(ui, title, None, |f| {
                    let mut remove = None;
                    for (k, name) in list.iter_mut().enumerate() {
                        f.row(&format!("{}", k + 1), None, |ui| {
                            ui.horizontal(|ui| {
                                if crate::properties::form::typed(ui, &mut *name, |ui, t| ui.field(egui::TextEdit::singleline(t).desired_width(ui.available_width() - 30.0))).changed() { resync = true; }
                                if ui.small_button(icons::TRASH).on_hover_text("Remove").clicked() { remove = Some(k); }
                            });
                        });
                    }
                    if let Some(k) = remove { list.remove(k); resync = true; }
                    f.row("", None, |ui| {
                        if ui.button(format!("+ {}", if base == "In" { "Input" } else { "Output" })).clicked() {
                            list.push(format!("{base}{}", list.len() + 1));
                            resync = true;
                        }
                    });
                });
            }
            group(ui, "Description of node functionality for LLM", Some("What the node should do, for whoever builds it: what comes in on each input, what goes out on each output, the parameters it needs"), |f| {
                f.wide(|ui| {
                    let w = ui.available_width();
                    crate::properties::form::typed(ui, &mut *description, |ui, t| ui.field(egui::TextEdit::multiline(t).desired_rows(10).desired_width(w)
                        .hint_text("What this node should do with its inputs, what each output gives, the parameters it needs")));
                });
            });
        }
        NodeType::Reach { settings } => {
            group(ui, "Reach", Some("Hands and feet of the first input go where the second input (the motion before the retarget) has them against its hips, scaled by the ratio of the hip heights. Each arm and leg is solved with two bones; the hand and the foot keep their turn. Then the Body Collide node's human pass"), |f| {
                f.toggle("Feet", None, &mut settings.feet);
                f.toggle("Hands", None, &mut settings.hands);
                f.slider("Weight", Some("How much of the way to the goal"), &mut settings.weight, 0.0..=1.0, "");
            });
            limits_group(ui, &mut settings.limits, "Elbows and knees bend about their hinge, the way the input bends them, never past what a human joint does. Wrists and ankles stay within their range. Twist joints take their share");
            reach_report(ui, anim, true);
            clip_summary(ui, anim, true);
        }
        NodeType::HumanLimits { limits } => {
            group(ui, "Inputs", Some("The first input put back within human limits, against the second: the same clip before something moved it (a retarget, Fix Pose, a blend). Both need the same skeleton"), |f| {
                if anim.input.is_none() { f.status(Status::Info, "Connect the moved clip to the first input, the clip before it to the second"); }
            });
            limits_group(ui, limits, "The Body Collide node's human pass on its own. Elbows and knees bend about their hinge, the way the reference bends them, never past what a human joint does. Wrists and ankles stay within their range. Twist joints take their share. A limit never makes a frame worse than the reference");
            reach_report(ui, anim, false);
            clip_summary(ui, anim, true);
        }
        NodeType::Capture { falloff } => {
            group(ui, "Capture", Some("Skin weights for every point of the geometry, by how near it is to each bone of the skeleton in its first frame: the four nearest, the nearest weighing most. Bones above the hips weigh nothing. The weights are point attributes, by joint name: skel:joint0 to skel:joint3 and skel:jointWeights"), |f| {
                f.slider("Falloff", Some("How fast a further bone's weight drops: higher gives a harder skin"), falloff, 1.0..=12.0, "");
                f.status(Status::Info, "Wire the geometry first, then the skeleton in the pose the mesh is in (Load FBX's Rest)");
            });
        }
        NodeType::Skin => {
            group(ui, "Skin", Some("The animation (third input) with the skin of the geometry (first input). The geometry's weights go by joint name, and bind where the rest skeleton (second input) has those joints. The same weights fit any animation whose joints have those names"), |f| {
                match anim.output.as_ref().and_then(crate::core::skin::report_for) {
                    Some(r) => {
                        f.value("Points", format!("{}", r.points));
                        f.value("Primitives", format!("{} weighted{}", r.weighted, if r.unweighted > 0 { format!(", {} without weights left out", r.unweighted) } else { String::new() }));
                        f.value("Joints", format!("{} found in the animation", r.matched));
                        if !r.missing.is_empty() {
                            f.status(Status::Bad, format!("{} joints not in the animation: {}{}", r.missing.len(), r.missing.iter().take(6).cloned().collect::<Vec<_>>().join(", "), if r.missing.len() > 6 { ", …" } else { "" }));
                        }
                        if r.not_in_rest > 0 { f.status(Status::Info, format!("{} joints of the animation are not in the rest skeleton: they bind where the animation rests", r.not_in_rest)); }
                    }
                    None => f.status(Status::Info, "Connect geometry with weights, the rest skeleton and an animation"),
                }
            });
            clip_summary(ui, anim, false);
        }
        NodeType::AutoTPose { set_hip_height, hip_height } => {
            group(ui, "Pose", Some("Rotations zeroed, the root at the origin, the hips centred. One frame, no animation"), |f| {
                let rest = anim.input.as_ref().and_then(|c| c.hip_joint().map(|h| (c.joints[h].name.clone(), c.joints[h].rest.translation.y * 100.0)));
                if let Some((name, h)) = &rest { f.value("Hips", format!("{name}, {h:.2} cm in the file")); }
                f.toggle("Set hip height", None, set_hip_height);
                f.row("Hip height", None, |ui| {
                    ui.add_enabled_ui(*set_hip_height, |ui| {
                        ui.horizontal(|ui| {
                            form::number(ui, None, hip_height, |d| d.speed(0.1).range(0.0..=300.0).suffix(" cm"));
                            if let Some((_, h)) = &rest { if ui.small_button("From file").clicked() { *hip_height = *h; } }
                        });
                    });
                });
            });
        }
        NodeType::FixPose { edits } => {
            let joints: Vec<String> = anim.input.as_ref().map(|c| c.joints.iter().map(|j| j.name.clone()).collect()).unwrap_or_default();
            let mut add = false;
            group_with(ui, "Corrections", Some("Added on every frame. Rotation in degrees, in the parent's space"), |ui| {
                if ui.small_button("+").on_hover_text("Add a correction").clicked() { add = true; }
            }, |f| { if edits.is_empty() { f.status(Status::Info, "None yet"); } });
            let mut remove = None;
            for (n, e) in edits.iter_mut().enumerate() {
                group_with(ui, &format!("Correction {}", n + 1), None, |ui| {
                    if ui.small_button(icons::TRASH).on_hover_text("Remove this correction").clicked() { remove = Some(n); }
                }, |f| {
                    pattern_rows(f, &format!("fix_joint{n}"), "Joints", &mut e.joint, &joints, false);
                    f.xyz("Rotate", None, &mut e.rotation, 0.5, "°");
                    f.xyz("Translate", None, &mut e.translation, 0.1, " cm");
                });
            }
            if let Some(n) = remove { edits.remove(n); }
            if add { edits.push(PoseEdit { joint: String::new(), rotation: [0.0; 3], translation: [0.0; 3] }); }
        }
        NodeType::ProxySkin { thickness } => group(ui, "Proxy", Some("A sphere per joint and a cylinder per bone, each bound to one bone, built in the pose of the first frame"), |f| {
            f.slider("Thickness", None, thickness, 0.25..=4.0, "");
            if let Some(skin) = anim.output.as_ref().and_then(|c| c.skin.as_ref()) {
                f.value("Mesh", format!("{} vertices, {} faces", skin.positions.len(), skin.faces.len()));
            }
        }),
        NodeType::Characterize { picks } => characterize(ui, picks, &anim.input),
        NodeType::Ragdoll { settings, view, limits } => body_collide(ui, settings, view, limits, &collide_in),
        NodeType::Wrap { settings } => super::wrap::panel(ui, settings, &wrap_in),
        NodeType::WrapLandmarks { settings } => super::wrap::landmarks_panel(ui, settings, &wrap_in),
        NodeType::AlignScan { settings } => super::wrap::align_panel(ui, settings, &wrap_in),
        t @ (NodeType::RigGuide { .. }
        | NodeType::BuildSkeleton { .. }
        | NodeType::HardBind
        | NodeType::Envelope { .. }
        | NodeType::RangeOfMotion { .. }
        | NodeType::DeltaMush { .. }
        | NodeType::BakeWeights { .. }
        | NodeType::RigidBind { .. }
        | NodeType::RigidSkin
        | NodeType::RigProxy) => super::rig::rig_rows(ui, t, &rig_in),

        // Modelling
        NodeType::EditPoly { ops, pending, edit, auto_collapse } => edit_poly(ui, ops, pending, edit, auto_collapse, io),

        // Organise
        NodeType::PassThrough => group(ui, "Pass Through", Some("Hands what comes in on to what follows, unchanged: for laying out a big graph. Rename it to say what passes through it"), |f| {
            f.status(Status::Info, "Nothing to set: what comes in goes out");
        }),
        NodeType::LayerBreak => group(ui, "Layer Break", Some("As Solaris' Layer Break: a Write USD below it writes only what the operators after it change, for a layer to compose over another (a shot's over its assets'). The opinions above it are left out, and so are the files of the stages loaded above it (not sublayered); prims it has that no longer arrive are deactivated. The Viewer and renders still see everything"), |f| {
            f.status(Status::Info, "Nothing to set: what comes in goes out");
        }),
        NodeType::SetVariable { vars } => set_variable_rows(ui, vars),
        NodeType::Compound { .. } => {
            let (enter, back) = compound_rows(ui, &mut node.node_type, sel_id, io);
            enter_compound = enter;
            back_to_library = back;
        }
        NodeType::CompoundInput { name } => group(ui, "Port", Some("Inside a compound: what comes into the instance's input port of this name. The compound's ports are named by these operators when you leave it"), |f| {
            resync |= f.text("Name", Some("The input port's name on the compound"), name, "Scene").changed();
        }),
        NodeType::CompoundOutput { name } => group(ui, "Port", Some("Inside a compound: what goes out of the instance's output port of this name"), |f| {
            resync |= f.text("Name", Some("The output port's name on the compound"), name, "Scene").changed();
        }),
    }
    spare_rows(ui, node);
    if explode {
        graph.explode_session(sel_id);
    }
    if enter_compound {
        graph.inside.request = Some(crate::node_graph::compound::Request::Enter(sel_id));
    }
    // Back to the library's definition: its ports, version and hash.
    if back_to_library {
        graph.refresh_compounds();
    }
    // Not for a row probed: its number is a stand-in for the moment (Merge's
    // 7,777,777 inputs would be made), put back after the panel.
    if resync && !form::probe_put() {
        graph.sync_sockets(sel_id);
    }
}

// Spare parameters

/// The + window's spare parameter, while it is open: for operator `node`.
#[derive(Clone)]
struct SpareDraft {
    node: NodeId,
    kind: crate::compounds::ParameterType,
    label: String,
    group: String,
    range: bool,
    min: f64,
    max: f64,
    /// A choice's options, one a line.
    options: String,
    error: Option<String>,
}

fn spare_draft_id() -> egui::Id {
    egui::Id::new("spare_parameter_draft")
}

/// An operator's spare parameters (`node_graph::spare`), by group, as a
/// compound's promoted parameters are drawn; then + to add one, in a window:
/// its type picked from those there are, a name, a group, a number's range, a
/// choice's options.
fn spare_rows(ui: &mut egui::Ui, node: &mut crate::node_graph::GraphNode) {
    use crate::compounds::ParameterType as T;
    use crate::node_graph::spare::KINDS;
    let spare = &mut node.spare;
    if !spare.is_empty() {
        let params = spare.parameters.clone();
        promoted_groups(ui, &params, &mut spare.values);
    }
    let add = ui
        .button("+ Spare Parameter")
        .on_hover_text("Add a parameter of your own to this operator: a number, text, a switch, a choice, for its parameters (or another operator's) to follow, and to promote");
    if add.clicked() {
        let d = SpareDraft {
            node: node.id,
            kind: T::Float,
            label: String::new(),
            group: "Spare".into(),
            range: false,
            min: 0.0,
            max: 1.0,
            options: String::new(),
            error: None,
        };
        ui.data_mut(|m| m.insert_temp(spare_draft_id(), d));
    }
    let Some(mut d) = ui.data(|m| m.get_temp::<SpareDraft>(spare_draft_id())) else {
        return;
    };
    // Another operator selected: its window closes.
    if d.node != node.id {
        ui.data_mut(|m| m.remove::<SpareDraft>(spare_draft_id()));
        return;
    }
    let groups: Vec<String> = {
        let mut g: Vec<String> = vec![];
        for p in &spare.parameters {
            if !p.group.is_empty() && !g.contains(&p.group) {
                g.push(p.group.clone());
            }
        }
        g
    };
    let (mut open, mut made) = (true, false);
    crate::menus::at_pointer(ui.ctx(), egui::Window::new("Add Spare Parameter"), "add_spare")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ui.ctx(), |ui| {
            egui::Grid::new("spare_grid").num_columns(2).show(ui, |ui| {
                ui.label("Type");
                let shown = KINDS.iter().find(|(k, _)| *k == d.kind).map_or("", |(_, l)| *l);
                egui::ComboBox::from_id_salt("spare_kind")
                    .selected_text(shown)
                    .show_ui_hold(ui, |ui| {
                        for (k, l) in KINDS {
                            ui.selectable_value(&mut d.kind, *k, *l);
                        }
                    });
                ui.end_row();
                ui.label("Name");
                ui.text_edit_singleline(&mut d.label);
                ui.end_row();
                ui.label("Group");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut d.group).desired_width(140.0));
                    ui.add_enabled_ui(!groups.is_empty(), |ui| {
                        crate::menus::menu(ui, icons::CARET_DOWN, |ui| {
                            for g in &groups {
                                if ui.button(g).clicked() {
                                    d.group = g.clone();
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("A group its spare parameters are in already");
                    });
                });
                ui.end_row();
                if matches!(d.kind, T::Float | T::Integer) {
                    ui.label("Range");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut d.range, "")
                            .on_hover_text("A slider between the two, else a number to drag");
                        ui.add_enabled(d.range, egui::DragValue::new(&mut d.min).speed(0.1));
                        ui.label("to");
                        ui.add_enabled(d.range, egui::DragValue::new(&mut d.max).speed(0.1));
                    });
                    ui.end_row();
                }
                if matches!(d.kind, T::Choice | T::Dropdown) {
                    ui.label("Options");
                    ui.add(
                        egui::TextEdit::multiline(&mut d.options)
                            .desired_rows(3)
                            .hint_text("one a line"),
                    );
                    ui.end_row();
                }
            });
            if let Some(e) = &d.error {
                ui.colored_label(ink::BAD(), e);
            }
            made = ui.button("Add").clicked();
        });
    if made {
        let range = d.range.then_some([d.min.min(d.max), d.min.max(d.max)]);
        let options: Vec<String> = d.options.lines().map(str::to_string).collect();
        match spare.add(d.kind, &d.label, &d.group, range, &options) {
            Ok(_) => open = false,
            Err(e) => d.error = Some(e),
        }
    }
    if open {
        ui.data_mut(|m| m.insert_temp(spare_draft_id(), d));
    } else {
        ui.data_mut(|m| m.remove::<SpareDraft>(spare_draft_id()));
    }
}

// Variables down the wires

/// Set Variable: its rows, a name and a value each, for every operator below it
/// as `{name}`.
fn set_variable_rows(ui: &mut egui::Ui, vars: &mut Vec<crate::core::vars::Variable>) {
    group(ui, "Variables", Some("Written {name} in the fields of every operator below this one, along the wires: the nearest wins. A value can hold variables: $ built-ins, the rows before it, and {name} from above"), |f| {
        let mut remove = None;
        let names: Vec<String> = vars.iter().map(|v| v.name.trim().to_lowercase()).collect();
        // A row reads the rows before it: their names and values.
        let mut earlier: Vec<(String, String)> = vec![];
        for (k, v) in vars.iter_mut().enumerate() {
            f.row(&format!("Variable {}", k + 1), None, |ui| {
                ui.horizontal(|ui| {
                    let h = ui.spacing().interact_size.y;
                    let w = ((ui.available_width() - 30.0 - ui.spacing().item_spacing.x) / 2.0).max(40.0);
                    crate::properties::form::typed(ui, &mut v.name, |ui, t| ui.field_sized([w, h], egui::TextEdit::singleline(t).hint_text("name").font(egui::TextStyle::Monospace)));
                    crate::properties::form::typed(ui, &mut v.value, |ui, t| {
    let r = ui.field_sized([w, h], egui::TextEdit::singleline(&mut *t).hint_text("value"));
    crate::variables::complete(ui, &r, t, &[]);
    r
});
                    if ui.small_button(icons::TRASH).on_hover_text("Remove this variable").clicked() { remove = Some(k); }
                });
            });
            let name = v.name.trim();
            if !name.is_empty() {
                if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    f.status(Status::Bad, "letters, digits and _ only");
                } else if names.iter().take(k).any(|n| *n == name.to_lowercase()) {
                    f.status(Status::Bad, "a variable above has this name: the first is used");
                } else {
                    let before: Vec<(&str, String)> = earlier.iter().map(|(n, v)| (n.as_str(), v.clone())).collect();
                    let shown = crate::core::vars::expand(v.value.trim(), &before);
                    f.status(Status::Info, format!("{{{}}} → {shown}", name.to_lowercase()));
                    earlier.push((name.to_lowercase(), shown));
                }
            }
        }
        if let Some(k) = remove { vars.remove(k); }
        f.buttons("Add", None, |ui| {
            if ui.button("+ Variable").clicked() {
                let n = (1..).map(|i| format!("var{i}")).find(|n| !names.contains(n)).unwrap_or_default();
                vars.push(crate::core::vars::Variable::new(&n, ""));
            }
        });
    });
}

/// The panel's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Parameters,
    Locations,
    Variables,
}

/// The Graph Variables tab: the `{name}` that come down the wires to the
/// operator shown (name, value, the operator it is from), nearest first; then
/// those it gives the operators below. Empty: nothing.
fn graph_variables_tab(ui: &mut egui::Ui, above: &[(String, String, String)], own: &[(String, String, String)]) {
    let rows = |f: &mut Rows, list: &[(String, String, String)]| {
        for (name, value, from) in list {
            let shown = if value.is_empty() {
                "(empty)".to_string()
            } else {
                value.clone()
            };
            let hint = format!("From {from}");
            f.row(&format!("{{{name}}}"), Some(hint.as_str()), |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(format!("{shown}   ← {from}")).color(ink::VALUE())).truncate(),
                );
            });
        }
    };
    if !above.is_empty() {
        group(ui, "From Above", Some("Variables the operators above publish, read as {name} in this operator's fields: Write USD's {usd}, Render Settings' {delegate}, a Set Variable's own. The nearest wins"), |f| rows(f, above));
    }
    if !own.is_empty() {
        group(
            ui,
            "Given Below",
            Some("What this operator publishes for every operator below it, over any of the same name from above"),
            |f| rows(f, own),
        );
    }
}

// Compounds

/// A compound instance's rows, in the scene graph or an ICE graph: where its
/// definition is found (or its own, editable), Go Inside, Make Editable, Save
/// as Definition… (to `save`), Revert to Latest Definition, and an editable
/// one's name, category, icon, help and author. `missing`: what the instance
/// does while its definition cannot be found. Returns whether it asked to go
/// inside, and whether it went back to the library's definition.
pub fn definition_rows(
    ui: &mut egui::Ui,
    definition: &mut String,
    version: u32,
    editable: &mut Option<Box<crate::compounds::Definition>>,
    missing: &str,
    browser: &mut FileBrowser,
    save: BrowseTarget,
) -> (bool, bool) {
    let mut enter = false;
    let mut back = false;
    let library = crate::compounds::library();
    let found = library.get(definition).cloned();
    let editable_now = editable.is_some();
    group(
        ui,
        "Compound",
        Some("A piece of graph as one operator: double-click it, or Go Inside, to see the graph inside"),
        |f| {
            match (&*editable, &found) {
                (Some(_), _) => f.status(
                    Status::Info,
                    "Editable: its own copy of the definition, kept in this graph",
                ),
                (None, Some(fd)) => f.status(
                    Status::Ok,
                    format!(
                        "{} v{}, {} ({})",
                        fd.definition.name,
                        fd.definition.version,
                        fd.path.display(),
                        fd.source.label()
                    ),
                ),
                (None, None) => f.status(
                    Status::Bad,
                    format!("{definition} was not found in the library: {missing}. Its wires and values are kept"),
                ),
            }
            if !editable_now && found.as_ref().is_some_and(|fd| fd.definition.version != version) {
                f.status(Status::Info, format!("Saved with v{version}"));
            }
            f.buttons("", None, |ui| {
            if ui.button("Go Inside").on_hover_text("The graph inside it (double-click the operator, or ↓)").clicked() {
                enter = true;
            }
            if !editable_now
                && found.is_some()
                && ui
                    .button("Make Editable")
                    .on_hover_text("A copy of the definition for this instance alone, to change inside it; it no longer follows the library")
                    .clicked()
            {
                *editable = found.as_ref().map(|fd| Box::new(fd.definition.clone()));
            }
            if editable_now
                && ui
                    .button("Save as Definition…")
                    .on_hover_text("Write its definition as an .icd file in a library folder: this instance and others then follow it")
                    .clicked()
            {
                let name = editable.as_ref().map_or(String::from("Compound.icd"), |d| d.file_name());
                let user = crate::compounds::folders()
                    .into_iter()
                    .find(|(_, s)| *s == crate::compounds::Source::User)
                    .map(|(d, _)| d);
                if let Some(dir) = user {
                    let _ = std::fs::create_dir_all(&dir);
                    browser.set_dir(&dir);
                }
                browser.open(save, BrowseMode::Save, "Save as Definition", &["icd"], &name);
            }
            // Editable, with a definition of its name in the library: back to
            // it, locked, its own copy dropped.
            if editable_now
                && found.is_some()
                && ui
                    .button("Revert to Latest Definition")
                    .on_hover_text("Drop this instance's own copy: it follows the library's definition of its name again, locked")
                    .clicked()
            {
                *editable = None;
                back = true;
            }
        });
        },
    );
    if let Some(d) = editable.as_deref_mut() {
        group(
            ui,
            "Definition",
            Some("What the library and the add menu call it"),
            |f| {
                if f
                    .text_vars(
                        "Name",
                        Some("Instances find it by this name. Variables are put in when it is entered: $OPNAME is this compound's name"),
                        &mut d.name,
                        "Compound",
                        false,
                    )
                    .changed()
                {
                    d.name = crate::core::vars::expand(d.name.trim(), &[]);
                    *definition = d.name.clone();
                }
                f.text(
                    "Category",
                    Some("Its group in the add menu's Compounds"),
                    &mut d.category,
                    "",
                );
                f.text(
                    "Icon",
                    Some("Shown before its name in the add menu"),
                    &mut d.icon,
                    icons::DIAMOND,
                );
                f.text("Help", Some("What it does: the add menu's tooltip"), &mut d.help, "");
                f.text("Author", None, &mut d.author, "");
                f.value("Version", d.version.to_string());
            },
        );
    }
    (enter, back)
}

/// A compound instance's parameters: its definition's rows
/// (`definition_rows`), and its promoted parameters. Returns whether it asked
/// to go inside, and whether it went back to the library's definition.
fn compound_rows(ui: &mut egui::Ui, t: &mut NodeType, id: NodeId, io: &mut PanelIo) -> (bool, bool) {
    let NodeType::Compound {
        definition,
        version,
        editable,
        ..
    } = &mut *t
    else {
        return (false, false);
    };
    let (enter, back) = definition_rows(
        ui,
        definition,
        *version,
        editable,
        "what comes into its first input goes on",
        io.browser,
        BrowseTarget::SaveDefinition(id),
    );
    // Its promoted parameters, by group.
    let params = crate::node_graph::compound::with_definition(&*t, |d| d.parameters.clone()).unwrap_or_default();
    if let NodeType::Compound { values, .. } = t {
        promoted_groups(ui, &params, values);
    }
    (enter, back)
}

/// A compound's promoted parameters, by group, their values in `values` (by
/// name): a scene compound's, an ICE compound's, an ICE operator's.
pub fn promoted_groups(
    ui: &mut egui::Ui,
    params: &[crate::compounds::Parameter],
    values: &mut std::collections::BTreeMap<String, serde_json::Value>,
) {
    let mut groups: Vec<String> = vec![];
    for p in params {
        if !groups.contains(&p.group) {
            groups.push(p.group.clone());
        }
    }
    for g in groups {
        let title = if g.is_empty() {
            "Parameters".to_string()
        } else {
            g.clone()
        };
        group(ui, &title, None, |f| {
            for p in params.iter().filter(|p| p.group == g) {
                promoted_row(f, p, values);
            }
        });
    }
}

/// Text rows, one each (a promoted Primitive Locations list): a field and 🗑
/// per row, + to add one; prims dropped from the Scene Explorer are added.
/// Whether they changed.
fn list_rows(f: &mut Rows, label: &str, hint: Option<&str>, rows: &mut Vec<String>) -> bool {
    let mut changed = false;
    let mut remove = None;
    for (k, row) in rows.iter_mut().enumerate() {
        let shown = if k == 0 { label } else { "" };
        f.row(shown, if k == 0 { hint } else { None }, |ui| {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 30.0).max(60.0);
                changed |= form::typed(ui, row, |ui, t| {
                    ui.field(
                        egui::TextEdit::singleline(t)
                            .desired_width(w)
                            .hint_text("/path/to/prim")
                            .font(egui::TextStyle::Monospace),
                    )
                })
                .changed();
                if ui.small_button(icons::TRASH).on_hover_text("Remove this row").clicked() {
                    remove = Some(k);
                }
            });
        });
    }
    if let Some(k) = remove {
        rows.remove(k);
        changed = true;
    }
    let add = f.row(if rows.is_empty() { label } else { "" }, None, |ui| {
        let add = ui.button("+ Row");
        form::probe_list(ui, &add, rows);
        add
    });
    if add.clicked() {
        rows.push(String::new());
        changed = true;
    }
    if let Some(p) = add.dnd_release_payload::<crate::types::DraggedPrims>() {
        rows.extend(p.0.iter().cloned());
        changed = true;
    }
    changed
}

/// One promoted parameter's row: its value, the instance's, else the default.
/// A value set back to the default is the default again, not a value of its
/// own.
fn promoted_row(
    f: &mut Rows,
    p: &crate::compounds::Parameter,
    values: &mut std::collections::BTreeMap<String, serde_json::Value>,
) {
    use crate::compounds::ParameterType as T;
    let label = if p.label.is_empty() {
        p.name.as_str()
    } else {
        p.label.as_str()
    };
    let hint = (!p.help.is_empty()).then_some(p.help.as_str());
    let now = values.get(&p.name).cloned().unwrap_or_else(|| p.default.clone());
    let changed: Option<serde_json::Value> = match p.kind {
        T::Float => {
            let mut x = now.as_f64().unwrap_or(0.0) as f32;
            let r = match p.range {
                Some([lo, hi]) => f.slider(label, hint, &mut x, lo as f32..=hi as f32, ""),
                None => f.drag(label, hint, &mut x, 0.01, ""),
            };
            r.changed().then(|| serde_json::json!(x))
        }
        T::Integer => {
            let mut x = now.as_i64().unwrap_or(0) as f32;
            let r = f.drag(label, hint, &mut x, 1.0, "");
            r.changed().then(|| serde_json::json!(x.round() as i64))
        }
        T::Boolean => {
            let mut b = now.as_bool().unwrap_or(false);
            f.toggle(label, hint, &mut b).changed().then(|| serde_json::json!(b))
        }
        T::String => {
            let mut s = now.as_str().unwrap_or_default().to_string();
            f.text_vars(label, hint, &mut s, "", false)
                .changed()
                .then(|| serde_json::json!(s))
        }
        T::Vector2 | T::Vector3 | T::Vector4 | T::Colour => {
            let n = match p.kind {
                T::Vector2 => 2,
                T::Vector4 => 4,
                _ => 3,
            };
            let mut v: Vec<f64> = match &now {
                serde_json::Value::Array(a) => a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect(),
                x => vec![x.as_f64().unwrap_or(0.0)],
            };
            v.resize(n, 0.0);
            let mut changed = false;
            f.row(label, hint, |ui| {
                ui.horizontal(|ui| {
                    for x in v.iter_mut() {
                        changed |= form::number(ui, None, x, |d| d.speed(0.01)).changed();
                    }
                });
            });
            changed.then(|| serde_json::json!(v))
        }
        T::Ramp => {
            f.value(label, "a ramp: its row comes with Ramp parameters");
            None
        }
        T::List => {
            let mut rows: Vec<String> = match &now {
                serde_json::Value::Array(a) => a.iter().map(|x| x.as_str().unwrap_or_default().to_string()).collect(),
                _ => vec![],
            };
            list_rows(f, label, hint, &mut rows).then(|| serde_json::json!(rows))
        }
        T::Choice | T::Dropdown => {
            let options: Vec<(serde_json::Value, &str)> =
                p.choices.iter().map(|(l, v)| (v.clone(), l.as_str())).collect();
            let mut picked = now.clone();
            let changed = if p.kind == T::Dropdown {
                f.dropdown(label, hint, &mut picked, &options)
            } else {
                f.choice(label, hint, &mut picked, &options)
            };
            changed.then_some(picked)
        }
    };
    if let Some(v) = changed {
        if v == p.default {
            values.remove(&p.name);
        } else {
            values.insert(p.name.clone(), v);
        }
    }
}

// Characterize

fn characterize(ui: &mut egui::Ui, picks: &mut crate::core::human::Picks, input: &Option<Arc<AnimData>>) {
    use crate::core::human::{Human, Slot};
    let Some(clip) = input else {
        group(ui, "Skeleton", None, |f| f.status(Status::Info, "Connect a clip"));
        return;
    };
    let h = Human::detect(&clip.joints, picks);
    let mut clear = false;
    group_with(ui, "Skeleton", Some("Each part is read from the joint names and the hierarchy. Pick a joint to set a part by hand; Auto goes back to the names. The spine is what lies between the hips and the chest, the neck what lies between the chest and the head"), |ui| {
        if !picks.is_empty() && ui.small_button("Auto all").on_hover_text("Forget every pick").clicked() { clear = true; }
    }, |f| {
        f.value("Convention", h.convention);
        f.value("Found", format!("{} of 20 parts{}", h.found(), if picks.is_empty() { String::new() } else { format!(", {} set by hand", h.picked.len()) }));
        if h.usable() { f.status(Status::Ok, "Body Collide and Retarget can use it"); }
        else { f.status(Status::Bad, "Hips and at least one arm or leg are needed"); }
    });
    if clear {
        picks.clear();
    }
    let bones: Vec<&str> = clip
        .joints
        .iter()
        .filter(|j| j.is_bone)
        .map(|j| j.name.as_str())
        .collect();
    let name = |j: Option<usize>| j.map(|j| clip.joints[j].name.clone());
    let chain = |v: &[usize]| match v {
        [] => "None".to_string(),
        [a] => clip.joints[*a].name.clone(),
        [a, .., b] => format!("{} to {} ({})", clip.joints[*a].name, clip.joints[*b].name, v.len()),
    };
    let twists = |v: &[crate::core::human::Twist]| {
        if v.is_empty() {
            "None".to_string()
        } else {
            v.iter()
                .map(|t| {
                    format!(
                        "{} ({})",
                        clip.joints[t.joint].name,
                        if t.in_line { "in line" } else { "beside" }
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let mut set: Option<(Slot, Option<String>)> = None;
    let mut slot_row = |f: &mut Rows, s: Slot| {
        let picked = picks.iter().rev().find(|p| p.0 == s).map(|p| p.1.clone());
        let shown = match (&picked, name(h.get(s))) {
            (Some(p), _) if p.is_empty() => "None".to_string(),
            (_, Some(n)) => n,
            (_, None) => "None".to_string(),
        };
        let id = f.ui.id().with(("slot", s));
        f.row(s.label(), None, |ui| {
            let text = egui::RichText::new(&shown).color(if picked.is_some() { ink::VALUE() } else { ink::DIM() });
            egui::ComboBox::from_id_salt(id)
                .width(ui.available_width() - 8.0)
                .selected_text(text)
                .height(320.0)
                .show_ui_hold(ui, |ui| {
                    if ui.selectable_label(picked.is_none(), "Auto, from the names").clicked() {
                        set = Some((s, None));
                    }
                    if ui.selectable_label(picked.as_deref() == Some(""), "None").clicked() {
                        set = Some((s, Some(String::new())));
                    }
                    ui.separator();
                    for b in &bones {
                        if ui.selectable_label(picked.as_deref() == Some(*b), *b).clicked() {
                            set = Some((s, Some(b.to_string())));
                        }
                    }
                });
        });
    };
    group(ui, "Trunk", None, |f| {
        slot_row(f, Slot::Hips);
        f.value("Spine", chain(&h.spine));
        slot_row(f, Slot::Chest);
        slot_row(f, Slot::Neck);
        f.value("Neck chain", chain(&h.neck));
        slot_row(f, Slot::Head);
    });
    for (k, title) in ["Left arm", "Right arm", "Left leg", "Right leg"].iter().enumerate() {
        let limb = &h.limbs[k];
        let side = if limb.left {
            crate::core::human::Side::Left
        } else {
            crate::core::human::Side::Right
        };
        use crate::core::human::Part;
        let parts: &[Part] = if limb.arm {
            &[Part::Clavicle, Part::UpperArm, Part::LowerArm, Part::Hand]
        } else {
            &[Part::Thigh, Part::Calf, Part::Foot, Part::Toe]
        };
        group(
            ui,
            title,
            Some("Twist joints are found by name: in line, between two main joints, or beside the limb"),
            |f| {
                for p in parts {
                    slot_row(f, Slot::of(*p, side).unwrap());
                }
                f.value(
                    if limb.arm { "Arm twist" } else { "Thigh twist" },
                    twists(&limb.upper_twist),
                );
                f.value(
                    if limb.arm { "Forearm twist" } else { "Calf twist" },
                    twists(&limb.mid_twist),
                );
            },
        );
    }
    if let Some((s, v)) = set {
        picks.retain(|p| p.0 != s);
        if let Some(v) = v {
            picks.push((s, v));
        }
    }
}

// Body Collide

fn body_collide(
    ui: &mut egui::Ui,
    settings: &mut crate::ragdoll::Settings,
    view: &mut BodyView,
    limits: &mut crate::core::human_ik::Limits,
    inputs: &(Option<Arc<AnimData>>, Option<Arc<crate::types::MeshData>>),
) {
    let (clip, collider) = inputs;
    group(ui, "Inputs", Some("The character follows the capture and is kept out of the collider and out of itself. Joints give way, each as far as that joint may. No bone changes length"), |f| {
        match clip {
            None => f.status(Status::Info, "Connect a clip with a human skeleton to the first input"),
            Some(c) => {
                f.value("Clip", format!("{} frames, {}", c.frames, match &c.skin {
                    Some(s) => format!("skin of {} vertices", s.positions.len()), None => "no skin: capsules stand in".into() }));
                let h = crate::core::human::Human::of(c);
                f.value("Skeleton", format!("{}, {} of 20 parts", h.convention, h.found()));
                if !h.usable() { f.status(Status::Bad, "Hips and limbs not found: put a Characterize node before this one"); }
            }
        }
        match collider {
            Some(m) => f.value("Collider", format!("{} triangles", m.indices.len() / 3)),
            None => f.value("Collider", "None: the character collides with itself only"),
        }
    });
    group(
        ui,
        "Display",
        Some("What the Viewer draws of the character. The node puts out the clip with its skin either way"),
        |f| {
            f.choice(
                "Show",
                Some("Pieces: the skin cut into one rigid piece per body. Hulls: the shapes the solver collides"),
                view,
                &[
                    (BodyView::Skin, "Skin"),
                    (BodyView::Pieces, "Pieces"),
                    (BodyView::Hulls, "Hulls"),
                ],
            );
        },
    );
    group(ui, "Contact", None, |f| {
        f.slider(
            "Margin",
            Some("Soft margin kept between the character and a surface"),
            &mut settings.margin,
            0.0..=5.0,
            " cm",
        );
        f.slider("Friction", None, &mut settings.friction, 0.0..=2.0, "");
        f.slider(
            "Release speed",
            Some("How fast a limb may be pushed out of a surface"),
            &mut settings.release,
            5.0..=300.0,
            " cm/s",
        );
        f.toggle(
            "Self collision",
            Some("Keep the character out of itself"),
            &mut settings.self_collision,
        );
        f.row("Self overlap", Some("How far its parts may overlap"), |ui| {
            ui.add_enabled_ui(settings.self_collision, |ui| {
                form::slider_look(ui);
                form::slider(ui, &mut settings.self_slack, |v| {
                    egui::Slider::new(v, 0.0..=10.0).suffix(" cm")
                });
            });
        });
        f.choice(
            "Hull detail",
            Some("How closely the convex hulls follow the skin. Also what Display: Hulls shows"),
            &mut settings.detail,
            &[(0, "Coarse"), (1, "Medium"), (2, "Fine")],
        );
    });
    group(
        ui,
        "Capture",
        Some("How closely the character follows the capture"),
        |f| {
            f.slider("Stiffness", None, &mut settings.stiffness, 0.25..=3.0, "");
            f.slider(
                "Limb release",
                Some("A limb further than this from the capture is let go"),
                &mut settings.limb_limit,
                5.0..=100.0,
                " cm",
            );
            f.slider_u32(
                "Smoothing",
                Some("Frames on each side over which the result is evened out"),
                &mut settings.smooth,
                0..=8,
                "",
            );
        },
    );
    group(ui, "Trunk", Some("Hips and spine sunk in a seat are lifted onto it, up to Max lift. Deeper than that, they are lifted that far and left in by the rest"), |f| {
        f.slider("Max lift", None, &mut settings.ghost_depth, 1.0..=40.0, " cm");
        f.slider("Rest depth", Some("How far the trunk may rest in a surface"), &mut settings.sink, 0.0..=15.0, " cm");
    });
    group(ui, "Pass through", Some("Where the capture takes the trunk through a surface, as when an actor walks through a door that was not there on the day, the character follows the capture with collisions off, and is caught again after"), |f| {
        f.slider_u32("Fade out", Some("Frames"), &mut settings.fade_out, 1..=60, "");
        f.slider_u32("Fade in", Some("Frames"), &mut settings.fade_in, 1..=60, "");
    });
    group(ui, "Human limits", Some("The solved clip goes through a human IK pass. Elbows and knees bend about their hinge, the way the capture bends them, never past 150 degrees, pointing near where the capture points them. Wrists and ankles stay within their range: flexion either way, much less from side to side. Twist joints, in line or beside the limb, take their share. Changing these does not solve again"), |f| {
        f.toggle("On", None, &mut limits.on);
        f.enabled(limits.on, |f| {
            f.slider("Swivel", Some("Furthest an elbow or a knee may point away from where it points in the capture"), &mut limits.swivel, 0.0..=90.0, "°");
            f.slider("Wrist and ankle", Some("Furthest a hand or a foot may turn away from its capture"), &mut limits.give, 0.0..=90.0, "°");
        });
        if let (Some(c), true) = (clip, limits.on) {
            let key = crate::ragdoll::key(c, collider.as_ref(), settings);
            if let Some((k, r)) = *crate::ragdoll::last_report().lock().unwrap() {
                if k == key {
                    f.value("Elbows, knees", format!("bent the wrong way in {} of {} frames, {} after", r.flips_before, r.frames, r.flips_after));
                    f.value("Wrists, ankles", format!("past their range in {} frames, {} after", r.ends_before, r.ends_after));
                }
            }
        }
    });
    group(ui, "Solve", None, |f| {
        let Some(c) = clip else {
            f.status(Status::Info, "Nothing to solve");
            return;
        };
        let key = crate::ragdoll::key(c, collider.as_ref(), settings);
        let job = crate::ragdoll::job(key).or_else(|| {
            crate::ragdoll::solved(key);
            crate::ragdoll::job(key)
        });
        let start = |c: &Arc<AnimData>| crate::ragdoll::start(c.clone(), collider.clone(), *settings);
        let Some(job) = job else {
            f.status(
                Status::Info,
                "Not solved for these inputs and settings: the clip passes through as it came",
            );
            if f.buttons("", None, |ui| ui.button("Solve").clicked()) {
                start(c);
            }
            return;
        };
        let notes = job.notes.lock().unwrap().clone();
        if !notes.is_empty() {
            f.status(Status::Info, notes);
        }
        let state = job.state.lock().unwrap();
        match &*state {
            crate::ragdoll::State::Running => {
                let done = job.done.load(std::sync::atomic::Ordering::Relaxed);
                let secs = job.started.elapsed().as_secs_f32();
                let rate = done as f32 / secs.max(0.01);
                let left = if rate > 0.0 {
                    (job.total.saturating_sub(done)) as f32 / rate
                } else {
                    0.0
                };
                f.row("Progress", None, |ui| {
                    ui.add(
                        egui::ProgressBar::new(done as f32 / job.total.max(1) as f32)
                            .text(format!("{done} of {}, {left:.0} s left", job.total)),
                    )
                });
                drop(state);
                if f.buttons("", None, |ui| ui.button("Stop").clicked()) {
                    crate::ragdoll::cancel(key);
                }
                f.ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }
            crate::ragdoll::State::Done(s) => {
                let r = s.report.clone();
                f.status(Status::Ok, format!("Solved {} frames in {:.1} s", s.frames, s.seconds));
                drop(state);
                f.value("In contact", format!("{} frames", r.contact_frames));
                f.value(
                    "Furthest",
                    format!("{:.1} cm from the capture", r.max_deviation * 100.0),
                );
                f.value(
                    "Deepest",
                    format!("{:.1} cm left in the collider", r.max_residual * 100.0),
                );
                if r.ghost_ranges.is_empty() {
                    f.value("Passed through", "Never: collisions were on throughout");
                } else {
                    f.value(
                        "Passed through",
                        format!(
                            "{} frames in {} stretch{}",
                            r.ghost_frames,
                            r.ghost_ranges.len(),
                            if r.ghost_ranges.len() == 1 { "" } else { "es" }
                        ),
                    );
                    f.row("", None, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("collide_ghosts")
                            .max_height(110.0)
                            .show(ui, |ui| {
                                for (a, b) in &r.ghost_ranges {
                                    ui.colored_label(
                                        ink::DIM(),
                                        egui::RichText::new(format!(
                                            "{} to {}  (frames {} to {})",
                                            c.timecode(c.start_frame + *a as i64),
                                            c.timecode(c.start_frame + *b as i64),
                                            a,
                                            b
                                        ))
                                        .monospace()
                                        .small(),
                                    );
                                }
                            });
                    });
                }
                f.buttons("", None, |ui| {
                    if ui.button("Solve again").clicked() {
                        start(c);
                    }
                    if ui
                        .button("Forget")
                        .on_hover_text("Remove the solved result, from memory and from disk")
                        .clicked()
                    {
                        crate::ragdoll::clear(key);
                    }
                });
            }
            crate::ragdoll::State::Failed(e) => {
                let e = e.clone();
                drop(state);
                f.status(Status::Bad, e);
                if f.buttons("", None, |ui| ui.button("Solve").clicked()) {
                    start(c);
                }
            }
            crate::ragdoll::State::Cancelled => {
                drop(state);
                f.status(Status::Info, "Stopped: the clip passes through as it came");
                if f.buttons("", None, |ui| ui.button("Solve").clicked()) {
                    start(c);
                }
            }
        }
    });
}

// Edit Poly

fn edit_poly(
    ui: &mut egui::Ui,
    ops: &mut Vec<PolyOp>,
    pending: &mut PolySelection,
    edit: &mut Option<usize>,
    auto_collapse: &mut bool,
    io: &mut PanelIo,
) {
    if edit.map(|i| i >= ops.len() || ops[i].collapsed).unwrap_or(false) {
        *edit = None;
    }
    let input = io.poly_input.clone();
    // Mesh the selection under edit applies to, and the final mesh.
    let stage = input
        .as_ref()
        .map(|m| crate::core::poly::eval_cached_seeded(&m.mesh, m.seed, ops, edit.unwrap_or(ops.len())));
    let end = input
        .as_ref()
        .map(|m| crate::core::poly::eval_cached_seeded(&m.mesh, m.seed, ops, ops.len()));

    let sel_title = match *edit {
        Some(i) => format!("Selection of #{} {}", i + 1, ops[i].kind.label()),
        None => "Selection".into(),
    };
    let mut done = false;
    group_with(
        ui,
        &sel_title,
        Some("The selection the next operation uses, built in the Viewer or by rule"),
        |ui| {
            if edit.is_some()
                && ui
                    .small_button("Done")
                    .on_hover_text("Back to the selection for the next operation")
                    .clicked()
            {
                done = true;
            }
        },
        |f| {
            if edit.is_some() {
                f.status(Status::Info, "The Viewer shows the mesh before this operation");
            }
            let sel = match *edit {
                Some(i) if i < ops.len() => &mut ops[i].selection,
                _ => &mut *pending,
            };
            selection_rows(f, sel, stage.as_deref());
            if input.is_none() {
                f.status(Status::Info, "No mesh connected");
            }
        },
    );
    if done {
        *edit = None;
    }

    group(
        ui,
        "Viewer tool",
        Some("Drag a handle in the Viewer: each drag is stored as a Transform operation"),
        |f| {
            let mut t = *io.tool;
            f.choice(
                "Tool",
                Some("Keys Q, W, E, R"),
                &mut t,
                &[
                    (Tool::Select, "Select"),
                    (Tool::Move, "Move"),
                    (Tool::Rotate, "Rotate"),
                    (Tool::Scale, "Scale"),
                ],
            );
            *io.tool = t;
        },
    );

    group(ui, "Add operation", Some("Each uses the selection above"), |f| {
        let base = pending.level.base();
        let (v, e, p) = (
            base == SubLevel::Vertex,
            base == SubLevel::Edge,
            base == SubLevel::Polygon,
        );
        let mut add: Option<PolyOpKind> = None;
        let mut line = |f: &mut Rows, title: &str, items: &[(&str, bool, PolyOpKind)]| {
            f.buttons(title, None, |ui| {
                for (label, on, kind) in items {
                    if ui.add_enabled(*on, egui::Button::new(*label)).clicked() {
                        add = Some(kind.clone());
                    }
                }
            });
        };
        line(
            f,
            "Polygon",
            &[
                (
                    "Extrude",
                    true,
                    PolyOpKind::Extrude {
                        height: 0.25,
                        mode: ExtrudeMode::Group,
                    },
                ),
                (
                    "Bevel",
                    true,
                    PolyOpKind::Bevel {
                        height: 0.25,
                        outline: -0.1,
                        mode: ExtrudeMode::Group,
                    },
                ),
                (
                    "Inset",
                    true,
                    PolyOpKind::Inset {
                        amount: 0.1,
                        by_polygon: false,
                    },
                ),
                ("Outline", true, PolyOpKind::Outline { amount: 0.05 }),
                (
                    "Hinge",
                    true,
                    PolyOpKind::Hinge {
                        angle: 30.0,
                        segments: 4,
                        edge: 0,
                    },
                ),
                ("Bridge", p || e, PolyOpKind::Bridge),
                ("Flip", true, PolyOpKind::Flip),
                ("Detach", true, PolyOpKind::Detach),
                ("Tessellate", true, PolyOpKind::Tessellate),
                ("Triangulate", true, PolyOpKind::Triangulate),
            ],
        );
        line(
            f,
            "Edge",
            &[
                (
                    "Extrude",
                    e,
                    PolyOpKind::ExtrudeEdge {
                        height: 0.0,
                        width: 0.25,
                    },
                ),
                ("Chamfer", true, PolyOpKind::Chamfer { amount: 0.05 }),
                ("Connect", e || v, PolyOpKind::Connect { segments: 1 }),
                ("Remove", e || v, PolyOpKind::Remove { clean: true }),
                ("Cap", true, PolyOpKind::Cap),
                ("Turn", e, PolyOpKind::Turn),
            ],
        );
        line(
            f,
            "Vertex",
            &[
                (
                    "Extrude",
                    true,
                    PolyOpKind::ExtrudeVertex {
                        height: 0.2,
                        width: 0.1,
                    },
                ),
                ("Weld", true, PolyOpKind::Weld { threshold: 0.01 }),
                ("Collapse", true, PolyOpKind::Collapse),
                ("Break", true, PolyOpKind::Break),
            ],
        );
        line(
            f,
            "Any",
            &[
                ("Transform", true, PolyOpKind::identity_transform()),
                ("Delete", true, PolyOpKind::Delete),
                ("Make planar", true, PolyOpKind::MakePlanar { axis: None }),
                (
                    "Relax",
                    true,
                    PolyOpKind::Relax {
                        amount: 0.5,
                        iterations: 1,
                        hold_border: true,
                    },
                ),
                ("Slice", true, PolyOpKind::Slice { axis: 1, offset: 0.0 }),
                ("Insert vertex", true, PolyOpKind::InsertVertex { segments: 1 }),
            ],
        );
        line(
            f,
            "Whole mesh",
            &[("Subdivide", true, PolyOpKind::Subdivide { iterations: 1 })],
        );
        if let Some(kind) = add {
            let selection = pending.clone();
            let level = pending.level;
            if let Some(m) = &end {
                let before = m.polys.len();
                let op = PolyOp::new(selection.clone(), kind.clone());
                *pending = match &kind {
                    // The same polygons stay selected, as in Edit Poly.
                    PolyOpKind::Extrude { .. } | PolyOpKind::Bevel { .. } | PolyOpKind::Inset { .. } => {
                        let mask = selection.poly_mask(m);
                        PolySelection {
                            level,
                            ..PolySelection::picked_polys(
                                (0..mask.len() as u32).filter(|p| mask[*p as usize]).collect(),
                            )
                        }
                    }
                    k if k.keeps_indices() => selection.clone(),
                    // The new caps.
                    PolyOpKind::Cap => {
                        let mut after = (**m).clone();
                        op.apply(&mut after);
                        PolySelection::picked_polys((before as u32..after.polys.len() as u32).collect())
                    }
                    _ => PolySelection {
                        level,
                        ..Default::default()
                    },
                };
            }
            push_op(ops, *auto_collapse, PolyOp::new(selection, kind));
            *edit = None;
        }
    });

    let live = ops.iter().filter(|op| !op.collapsed).count();
    let mut collapse_everything = false;
    group_with(
        ui,
        "Operations",
        None,
        |ui| {
            if ui
                .add_enabled(live > 0, egui::Button::new("Collapse all").small())
                .clicked()
            {
                collapse_everything = true;
            }
        },
        |f| {
            f.choice("Mode", Some("Keep live: operations stay editable until collapsed. Auto-collapse: adding one collapses those before it"),
            auto_collapse, &[(false, "Keep live"), (true, "Auto-collapse")]);
            f.value("Count", format!("{} live, {} collapsed", live, ops.len() - live));
            if let Some(m) = &end {
                f.value(
                    "Result",
                    format!("{} vertices, {} polygons", m.verts.len(), m.polys.len()),
                );
            }
        },
    );
    if collapse_everything {
        collapse_all(ops);
        *edit = None;
    }

    enum ListEdit {
        Up(usize),
        Down(usize),
        Delete(usize),
        Collapse(usize),
        Restore(usize),
    }
    let mut change = None;
    let count = ops.len();
    let mut i = 0;
    while i < count {
        if ops[i].collapsed {
            let mut j = i;
            while j + 1 < count && ops[j + 1].collapsed {
                j += 1;
            }
            let n = j - i + 1;
            let title = if n == 1 {
                format!("#{} {}  (collapsed)", i + 1, ops[i].kind.label())
            } else {
                format!("#{} to #{}  ({n} collapsed)", i + 1, j + 1)
            };
            let names = ops[i..=j].iter().map(|o| o.kind.label()).collect::<Vec<_>>().join(", ");
            group_with(
                ui,
                &title,
                Some(&names),
                |ui| {
                    if ui
                        .small_button("Restore")
                        .on_hover_text("Make editable again")
                        .clicked()
                    {
                        change = Some(ListEdit::Restore(i));
                    }
                },
                |_| {},
            );
            i = j + 1;
            continue;
        }
        let title = format!("#{} {}", i + 1, ops[i].kind.label());
        let op = &mut ops[i];
        group_with(
            ui,
            &title,
            None,
            |ui| {
                if ui.small_button(icons::TRASH).on_hover_text("Remove").clicked() {
                    change = Some(ListEdit::Delete(i));
                }
                if ui.small_button(icons::CHECK).on_hover_text("Collapse").clicked() {
                    change = Some(ListEdit::Collapse(i));
                }
                if ui
                    .add_enabled(i + 1 < count, egui::Button::new(icons::CARET_DOWN).small())
                    .on_hover_text("Later")
                    .clicked()
                {
                    change = Some(ListEdit::Down(i));
                }
                if ui
                    .add_enabled(i > 0, egui::Button::new(icons::CARET_UP).small())
                    .on_hover_text("Earlier")
                    .clicked()
                {
                    change = Some(ListEdit::Up(i));
                }
                if ui
                    .selectable_label(*edit == Some(i), icons::CROSSHAIR)
                    .on_hover_text("Edit this operation's selection")
                    .clicked()
                {
                    *edit = if *edit == Some(i) { None } else { Some(i) };
                }
                form::check(ui, &mut op.enabled).on_hover_text("On");
            },
            |f| op_rows(f, i, &mut op.kind),
        );
        i += 1;
    }
    match change {
        Some(ListEdit::Up(i)) => {
            ops.swap(i, i - 1);
            *edit = None;
        }
        Some(ListEdit::Down(i)) => {
            ops.swap(i, i + 1);
            *edit = None;
        }
        Some(ListEdit::Delete(i)) => {
            ops.remove(i);
            *edit = None;
        }
        Some(ListEdit::Collapse(i)) => {
            collapse_op(ops, i);
            *edit = None;
        }
        Some(ListEdit::Restore(i)) => {
            restore_run(ops, i);
        }
        None => {}
    }
}

/// The parameters of one Edit Poly operation.
fn op_rows(f: &mut Rows, i: usize, kind: &mut PolyOpKind) {
    let modes = [
        (ExtrudeMode::Group, "Group"),
        (ExtrudeMode::LocalNormal, "Local normal"),
        (ExtrudeMode::ByPolygon, "By polygon"),
    ];
    let mode_row = |f: &mut Rows, mode: &mut ExtrudeMode| {
        let id = f.ui.id().with(("poly_mode", i));
        f.row("Mode", None, |ui| form::choice_widget(ui, id, mode, &modes));
    };
    match kind {
        PolyOpKind::Extrude { height, mode } => {
            f.drag("Height", None, height, 0.005, "");
            mode_row(f, mode);
        }
        PolyOpKind::Bevel { height, outline, mode } => {
            f.drag("Height", None, height, 0.005, "");
            f.drag("Outline", None, outline, 0.005, "");
            mode_row(f, mode);
        }
        PolyOpKind::Inset { amount, by_polygon } => {
            f.drag("Amount", None, amount, 0.005, "");
            f.toggle("By polygon", None, by_polygon);
        }
        PolyOpKind::Transform {
            translate,
            rotate,
            scale,
            falloff,
        } => {
            f.xyz("Translate", None, translate, 0.01, "");
            // Shown and edited as XYZ angles in degrees.
            let q = Quat::from_array(*rotate).normalize();
            let (x, y, z) = q.to_euler(EulerRot::XYZ);
            let mut deg = [x.to_degrees(), y.to_degrees(), z.to_degrees()];
            if f.xyz("Rotate", None, &mut deg, 0.5, "°") {
                *rotate = Quat::from_euler(
                    EulerRot::XYZ,
                    deg[0].to_radians(),
                    deg[1].to_radians(),
                    deg[2].to_radians(),
                )
                .to_array();
            }
            f.xyz("Scale", None, scale, 0.01, "");
            f.drag(
                "Soft falloff",
                Some("Soft selection: vertices within this distance of the selection follow part of the way. 0 is off"),
                falloff,
                0.01,
                "",
            );
            *falloff = falloff.max(0.0);
        }
        PolyOpKind::Chamfer { amount } | PolyOpKind::Outline { amount } => {
            f.drag("Amount", None, amount, 0.005, "");
        }
        PolyOpKind::ExtrudeVertex { height, width } | PolyOpKind::ExtrudeEdge { height, width } => {
            f.drag("Height", None, height, 0.005, "");
            f.drag("Width", None, width, 0.005, "");
        }
        PolyOpKind::Hinge { angle, segments, edge } => {
            f.drag("Angle", None, angle, 0.5, "°");
            *angle = angle.clamp(-360.0, 360.0);
            f.drag_u32("Segments", None, segments, 1..=64);
            f.drag_u32(
                "Hinge edge",
                Some("Which edge of the selection's outline is the hinge"),
                edge,
                0..=9999,
            );
        }
        PolyOpKind::Slice { axis, offset } => {
            f.choice("Across", None, axis, &[(0, "X"), (1, "Y"), (2, "Z")]);
            f.drag("At", None, offset, 0.005, "");
        }
        PolyOpKind::InsertVertex { segments } => {
            f.drag_u32("Per edge", None, segments, 1..=64);
        }
        PolyOpKind::Remove { clean } => {
            f.toggle("Clean up", Some("Also remove the vertices left over"), clean);
        }
        PolyOpKind::Weld { threshold } => {
            f.drag("Threshold", None, threshold, 0.001, "");
        }
        PolyOpKind::Connect { segments } => {
            f.drag_u32("Segments", None, segments, 1..=64);
        }
        PolyOpKind::MakePlanar { axis } => {
            f.choice(
                "Plane",
                None,
                axis,
                &[(None, "Best fit"), (Some(0), "X"), (Some(1), "Y"), (Some(2), "Z")],
            );
        }
        PolyOpKind::Relax {
            amount,
            iterations,
            hold_border,
        } => {
            f.drag("Amount", None, amount, 0.005, "");
            f.drag_u32("Iterations", None, iterations, 1..=200);
            f.toggle("Hold borders", Some("Open borders stay where they are"), hold_border);
        }
        PolyOpKind::Subdivide { iterations } => {
            f.drag_u32("Iterations", None, iterations, 1..=4);
        }
        PolyOpKind::Delete
        | PolyOpKind::Collapse
        | PolyOpKind::Cap
        | PolyOpKind::Bridge
        | PolyOpKind::Detach
        | PolyOpKind::Break
        | PolyOpKind::Flip
        | PolyOpKind::Tessellate
        | PolyOpKind::Triangulate
        | PolyOpKind::Turn => {}
    }
}

/// Sub-object level, where the selection comes from, and its modifiers.
fn selection_rows(f: &mut Rows, sel: &mut PolySelection, mesh: Option<&PolyMesh>) {
    f.choice(
        "Level",
        None,
        &mut sel.level,
        &[
            (SubLevel::Vertex, "Vertex"),
            (SubLevel::Edge, "Edge"),
            (SubLevel::Border, "Border"),
            (SubLevel::Polygon, "Polygon"),
            (SubLevel::Element, "Element"),
        ],
    );
    #[derive(Clone, Copy, PartialEq, serde::Serialize)]
    enum Src {
        Picked,
        All,
        Normal,
        Box,
    }
    let mut src = match sel.source {
        SelSource::Picked => Src::Picked,
        SelSource::All => Src::All,
        SelSource::ByNormal { .. } => Src::Normal,
        SelSource::InBox { .. } => Src::Box,
    };
    if f.choice(
        "Source",
        Some("Picked: click or drag a box in the Viewer, Shift adds, Ctrl removes"),
        &mut src,
        &[
            (Src::Picked, "Picked"),
            (Src::All, "All"),
            (Src::Normal, "By normal"),
            (Src::Box, "In box"),
        ],
    ) {
        sel.source = match src {
            Src::Picked => SelSource::Picked,
            Src::All => SelSource::All,
            Src::Normal => SelSource::ByNormal {
                dir: [0.0, 1.0, 0.0],
                angle: 45.0,
            },
            Src::Box => {
                // Start with a box around the whole mesh.
                let (mut lo, mut hi) = ([-1.0f32; 3], [1.0f32; 3]);
                if let Some(m) = mesh.filter(|m| !m.verts.is_empty()) {
                    lo = [f32::MAX; 3];
                    hi = [f32::MIN; 3];
                    for v in &m.verts {
                        for a in 0..3 {
                            lo[a] = lo[a].min(v[a]);
                            hi[a] = hi[a].max(v[a]);
                        }
                    }
                }
                SelSource::InBox { min: lo, max: hi }
            }
        };
    }
    match &mut sel.source {
        SelSource::ByNormal { dir, angle } => {
            f.choice(
                "Facing",
                None,
                dir,
                &[
                    ([1.0, 0.0, 0.0], "+X"),
                    ([-1.0, 0.0, 0.0], "-X"),
                    ([0.0, 1.0, 0.0], "+Y"),
                    ([0.0, -1.0, 0.0], "-Y"),
                    ([0.0, 0.0, 1.0], "+Z"),
                    ([0.0, 0.0, -1.0], "-Z"),
                ],
            );
            f.drag("Within", None, angle, 0.5, "°");
            *angle = angle.clamp(0.0, 180.0);
        }
        SelSource::InBox { min, max } => {
            f.xyz("Box min", None, min, 0.01, "");
            f.xyz("Box max", None, max, 0.01, "");
        }
        SelSource::Picked | SelSource::All => {}
    }
    f.buttons("Modify", None, |ui| {
        if ui.button("Shrink").clicked() {
            sel.grow -= 1;
        }
        if ui.button("Grow").clicked() {
            sel.grow += 1;
        }
        if sel.grow != 0 {
            ui.colored_label(ink::DIM(), format!("{:+}", sel.grow));
        }
        if ui.button("Clear").clicked() {
            let level = sel.level;
            *sel = PolySelection {
                level,
                ..Default::default()
            };
        }
    });
    f.toggle("Invert", None, &mut sel.invert);
    if let (Some(m), SubLevel::Edge) = (mesh, sel.level) {
        f.buttons("Extend", None, |ui| {
            if ui
                .button("Loop")
                .on_hover_text("Extend the selected edges along their loops")
                .clicked()
            {
                sel.expand_edges(m, false);
            }
            if ui
                .button("Ring")
                .on_hover_text("Extend the selected edges across their rings")
                .clicked()
            {
                sel.expand_edges(m, true);
            }
        });
    }
    if let Some(m) = mesh {
        let what = match sel.level.base() {
            SubLevel::Vertex => "vertices",
            SubLevel::Polygon => "polygons",
            _ => "edges",
        };
        let polys = sel.poly_mask(m).iter().filter(|s| **s).count();
        let text = if sel.level.base() == SubLevel::Polygon {
            format!("{polys} polygons")
        } else {
            format!("{} {what}, on {polys} polygons", sel.count(m))
        };
        f.value("Selected", text);
    }
}

// Shared rows

/// A Material node: the name it goes into the scene by, the surface's inputs,
/// and the texture files feeding them. An input fed by a texture is greyed out:
/// its value comes from the texture.
fn material_rows(
    ui: &mut egui::Ui,
    s: &mut crate::core::material::PreviewSurface,
    name: &str,
    io: &mut PanelIo,
    node: NodeId,
) {
    use crate::core::material::{prim_name, TEXTURED};
    group(ui, "Material", Some("Material Binding puts it in the scene under its Material Library Location (/materials by default), by this name. Rename the node to rename it"), |f| {
        f.value("Prim name", prim_name(name));
    });
    let fed = |input: &str| s.texture(input).is_some();
    let (diffuse, emissive, metallic, roughness, opacity) = (
        fed("diffuseColor"),
        fed("emissiveColor"),
        fed("metallic"),
        fed("roughness"),
        fed("opacity"),
    );
    group(
        ui,
        "Surface",
        Some("A UsdPreviewSurface. Values in linear colour, as USD has them"),
        |f| {
            f.enabled(!diffuse, |f| {
                f.row("Diffuse", None, |ui| colour_fields(ui, &mut s.diffuse_color));
            });
            f.enabled(!metallic, |f| {
                f.slider("Metallic", None, &mut s.metallic, 0.0..=1.0, "");
            });
            f.enabled(!roughness, |f| {
                f.slider("Roughness", None, &mut s.roughness, 0.0..=1.0, "");
            });
            f.enabled(!opacity, |f| {
                f.slider("Opacity", None, &mut s.opacity, 0.0..=1.0, "");
            });
            f.slider(
                "Opacity threshold",
                Some("Below this opacity the surface is cut out. 0: see-through instead"),
                &mut s.opacity_threshold,
                0.0..=1.0,
                "",
            );
            f.slider("IOR", Some("Index of refraction"), &mut s.ior, 1.0..=3.0, "");
            f.slider("Clearcoat", None, &mut s.clearcoat, 0.0..=1.0, "");
            f.slider("Coat roughness", None, &mut s.clearcoat_roughness, 0.0..=1.0, "");
            f.enabled(!emissive, |f| {
                f.row("Emissive", None, |ui| colour_fields(ui, &mut s.emissive_color));
            });
        },
    );
    group(ui, "Textures", Some("Image files feeding the inputs, read through the `st` texture coordinates. Colours are read as sRGB, the rest as they are. An opacity file that is the diffuse file reads its alpha"), |f| {
        for (input, label) in TEXTURED {
            let mut file = s.textures.get(input).cloned().unwrap_or_default();
            let mut clear = false;
            f.row(label, None, |ui| {
                ui.horizontal(|ui| {
                    let w = ui.available_width() - if file.is_empty() { 34.0 } else { 62.0 };
                    crate::properties::form::typed(ui, &mut file, |ui, t| {
    let r = ui.field(egui::TextEdit::singleline(&mut *t).hint_text("/path/to/texture.png").desired_width(w.max(40.0)));
    crate::variables::complete(ui, &r, t, &[]);
    r
});
                    if ui.button(icons::FOLDER_OPEN).on_hover_text("Browse").clicked() {
                        io.browser.from_path(&file).open(BrowseTarget::Texture(node, input), BrowseMode::File, &format!("Texture for {label}"), &["png", "jpg", "jpeg", "exr", "tif", "tiff", "tga", "hdr"], "");
                    }
                    if !file.is_empty() && ui.button(icons::X).on_hover_text("No texture").clicked() { clear = true; }
                });
            });
            if clear || file.trim().is_empty() { s.textures.remove(input); } else { s.textures.insert(input.to_string(), file.clone()); }
            if !clear && !file.trim().is_empty() && !crate::core::sequences::texture_exists(&file) {
                f.status(Status::Bad, format!("{label}: file not found"));
            }
        }
    });
}

/// A colour: its swatch, which opens a picker, and its three values.
fn colour_fields(ui: &mut egui::Ui, c: &mut [f32; 3]) {
    ui.horizontal(|ui| {
        crate::colour_picker::rgb(ui, c);
        let gap = ui.spacing().item_spacing.x;
        let w = ((ui.available_width() - 2.0 * gap) / 3.0).max(30.0);
        let h = ui.spacing().interact_size.y;
        for x in c.iter_mut() {
            form::number(ui, Some([w, h]), x, |d| {
                d.speed(0.01).range(0.0..=f32::MAX).max_decimals(3)
            });
        }
    });
}

/// A row's Material column: the input of its number by default, another input
/// with a material wired in, or Location: a material already in the scene, by
/// its path, typed on a line of its own under the row.
fn bind_choice(ui: &mut egui::Ui, row: usize, col: &mut BindColumn) {
    use crate::core::material::BindTo;
    let input = |n: usize| match col.inputs.get(n.wrapping_sub(1)) {
        Some(Some(name)) => format!("{n}: {name}"),
        _ => format!("{n}: none"),
    };
    let current = col.to.get(row).cloned().unwrap_or_default();
    let text = match &current {
        BindTo::Same => input(row + 1),
        BindTo::Input(n) => input(*n as usize),
        BindTo::Path(_) => "Location".to_string(),
    };
    let mut picked = None;
    egui::ComboBox::from_id_salt(("bind_to", row)).width(96.0).selected_text(text).show_ui_hold(ui, |ui| {
        // The materials wired into this operator, by input.
        for (k, name) in col.inputs.iter().enumerate() {
            let n = k + 1;
            if name.is_none() && n != row + 1 { continue; }
            let choice = if n == row + 1 { BindTo::Same } else { BindTo::Input(n as u32) };
            let label = if n == row + 1 { format!("{} (this row's)", input(n)) } else { input(n) };
            if ui.selectable_label(current == choice, label).clicked() { picked = Some(choice); }
        }
        ui.separator();
        let at = matches!(current, BindTo::Path(_));
        if ui.selectable_label(at, "Location").on_hover_text("A material already in the scene, by its path: typed, picked or dropped from the Scene Explorer on the line under the row").clicked() && !at {
            picked = Some(BindTo::Path(String::new()));
        }
    }).response.on_hover_text("The material this row binds: one wired into this operator, or Location, a material already in the scene");
    if let Some(choice) = picked {
        while col.to.len() <= row {
            col.to.push(BindTo::Same);
        }
        col.to[row] = choice;
    }
    // Its purpose and strength.
    use crate::core::material::{BindOptions, BindPurpose};
    let mut o = col.options.get(row).copied().unwrap_or_default();
    egui::ComboBox::from_id_salt(("bind_purpose", row)).width(62.0).selected_text(o.purpose.label()).show_ui_hold(ui, |ui| {
        for p in BindPurpose::ALL {
            ui.selectable_value(&mut o.purpose, p, p.label());
        }
    }).response.on_hover_text("Which renders the binding is for: All (material:binding), Preview (material:binding:preview: viewports, the Viewer draws it) or Full (material:binding:full: final renders)");
    ui.toggle_value(&mut o.stronger, icons::ARROW_LINE_DOWN).on_hover_text("Stronger than descendants (bindMaterialAs): this binding wins over those of the prims below the ones it binds. Off: weaker, USD's default");
    if o != col.options.get(row).copied().unwrap_or_default() {
        while col.options.len() <= row {
            col.options.push(BindOptions::default());
        }
        col.options[row] = o;
    }
}

/// Under a row bound by Location: the material's path, typed, picked from the
/// materials of the scene coming in, or dropped from the Scene Explorer.
fn material_location_row(f: &mut Rows, row: usize, col: &mut BindColumn) {
    use crate::core::material::BindTo;
    let scene = col.scene;
    let Some(BindTo::Path(path)) = col.to.get_mut(row) else {
        return;
    };
    f.row("", Some("The material's path in the scene"), |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} {}", icons::ARROW_BEND_DOWN_RIGHT, icons::PALETTE)).color(ink::DIM()),
            );
            let w = (ui.available_width() - 52.0).max(60.0);
            let field = crate::properties::form::typed(ui, &mut *path, |ui, t| {
                ui.field(
                    egui::TextEdit::singleline(t)
                        .desired_width(w)
                        .hint_text("/materials/name")
                        .font(egui::TextStyle::Monospace)
                        .background_color(location_bg()),
                )
            });
            if let Some(p) = field.dnd_release_payload::<crate::types::DraggedPrims>() {
                if let Some(first) = p.0.first() {
                    *path = first.clone();
                }
            }
            ui.add_enabled_ui(!scene.is_empty(), |ui| {
                crate::menus::menu(ui, "Pick", |ui| {
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for m in scene {
                            if ui.selectable_label(path.trim() == m, m).clicked() {
                                *path = m.clone();
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .on_hover_text("A material of the scene coming in");
            });
        });
    });
    let p = path.trim();
    if p.is_empty() {
        f.status(Status::Info, "No material location: the row binds nothing");
    } else if !scene.iter().any(|m| m == p) {
        f.status(Status::Bad, format!("{p}: no material there in the scene coming in"));
    }
}

/// Material Binding's parameters: where the materials go, and what is on each
/// input. True when the number of inputs changed.
fn binding_rows(
    ui: &mut egui::Ui,
    library: &mut String,
    inputs: &mut u32,
    ports: &[Option<std::sync::Arc<crate::core::material::Material>>],
    rows: usize,
) -> bool {
    use crate::core::material::{library_path, placed};
    group(
        ui,
        "Material Library",
        Some("Where the materials wired into this operator go in the scene, each by its operator's name"),
        |f| {
            f.row(
                "Location",
                Some("A USD path. Its parents are Scopes. Variables are put in"),
                |ui| {
                    crate::properties::form::typed(ui, &mut *library, |ui, t| {
                        let r = ui.field(
                            egui::TextEdit::singleline(&mut *t)
                                .hint_text("/materials")
                                .desired_width(ui.available_width())
                                .font(egui::TextStyle::Monospace)
                                .background_color(location_bg()),
                        );
                        crate::variables::complete(ui, &r, t, &[]);
                        r
                    });
                },
            );
            let path = library_path(library);
            if path != library.trim() {
                f.status(Status::Info, format!("Used as {path}"));
            }
        },
    );
    let mut changed = false;
    group(
        ui,
        "Materials",
        Some("One input per material, on the node's left side. Wiring the last one adds another"),
        |f| {
            let places = placed(library, ports);
            for (k, m) in ports.iter().enumerate() {
                let label = format!("Input {}", k + 1);
                match (m, places.get(k).cloned().flatten()) {
                    (None, _) => f.value(&label, "No material"),
                    (Some(_), Some(path)) => f.value(&label, path),
                    (Some(m), None) => f.status(
                        Status::Bad,
                        format!(
                            "{label}: an earlier input's material is also named {}. That one is used",
                            m.name
                        ),
                    ),
                }
            }
            changed = f
                .drag_u32(
                    "Inputs",
                    Some("How many material inputs. Fewer drops the wires on the ones taken away"),
                    inputs,
                    1..=64,
                )
                .changed();
        },
    );
    group(ui, "Bindings", Some("The rows are on the Bindings tab"), |f| {
        if rows == 0 {
            f.status(Status::Info, "No rows yet: nothing is bound. On the Bindings tab, row 1 binds the material on input 1, row 2 the one on input 2…");
        } else {
            f.status(
                Status::Info,
                format!("{rows} rows on the Bindings tab. On a primitive two rows take, the later wins"),
            );
        }
    });
    changed
}

/// Load USD's population mask: the paths of the prims read, one a row, typed
/// or dropped from the Scene Explorer. Empty: the whole stage.
fn mask_rows(ui: &mut egui::Ui, mask: &mut Vec<String>) {
    let hint = "As USD's population mask: only the prims at these paths, what is below them and the prims above them are read, as their parents; the rest of the stage is not read into Imago, so a big stage is read quicker. Write USD leaves what was not read as the file has it. Empty: the whole stage. Changing it reads the stage again";
    group(ui, "Population Mask", Some(hint), |f| {
        let mut remove = None;
        for (k, row) in mask.iter_mut().enumerate() {
            f.row(&format!("{}", k + 1), None, |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 30.0).max(60.0);
                    let field = crate::properties::form::typed(ui, &mut *row, |ui, t| {
                        ui.field(
                            egui::TextEdit::singleline(t)
                                .desired_width(w)
                                .hint_text("/set/hero")
                                .font(egui::TextStyle::Monospace)
                                .background_color(location_bg()),
                        )
                    });
                    if let Some(p) = field.dnd_release_payload::<crate::types::DraggedPrims>() {
                        if let Some(first) = p.0.first() {
                            *row = first.clone();
                        }
                    }
                    if ui.small_button(icons::TRASH).on_hover_text("Remove").clicked() {
                        remove = Some(k);
                    }
                });
            });
        }
        if let Some(k) = remove {
            mask.remove(k);
        }
        f.buttons("", None, |ui| {
            let tip = "A prim's path; prims dragged from the Scene Explorer can be dropped on its field";
            if ui.button("+ Add Path").on_hover_text(tip).clicked() {
                mask.push(String::new());
            }
        });
        if mask.iter().all(|m| m.trim().is_empty()) {
            f.status(Status::Info, "No paths: the whole stage is read");
        }
    });
}

/// Load USD's payloads: all loaded or none as the stage opens, then those
/// loaded or unloaded on Scene Explorer rows, each taken away with its 🗑.
fn payload_rows(ui: &mut egui::Ui, payloads: &mut crate::usd_scene::Payloads) {
    let hint = "Which of the stage's payloads are loaded. Load None: each payload is its prim alone, drawn as the box of its extentsHint, and nothing below it is read, so a big set opens in a fraction of the time. Right-click a row of the Scene Explorer to load or unload one (with those below it): the rules are listed here, in order. Changing them reads the stage again";
    group(ui, "Payloads", Some(hint), |f| {
        f.choice(
            "",
            None,
            &mut payloads.none,
            &[(false, "Load All"), (true, "Load None")],
        );
        let mut remove = None;
        for (k, (path, load)) in payloads.rules.iter().enumerate() {
            f.row(if *load { "Loaded" } else { "Unloaded" }, None, |ui| {
                ui.horizontal(|ui| {
                    ui.monospace(path.as_str());
                    if ui.small_button(icons::TRASH).on_hover_text("Remove").clicked() {
                        remove = Some(k);
                    }
                });
            });
        }
        if let Some(k) = remove {
            payloads.rules.remove(k);
        }
        if payloads.rules.is_empty() {
            f.status(
                Status::Info,
                "Right-click a Scene Explorer row to load or unload its payload",
            );
        }
    });
}

/// How Load USD brings its file in: sublayered, or one prim of it referenced or
/// payloaded at a Primitive Location.
#[allow(clippy::too_many_arguments)]
fn load_mode_rows(
    ui: &mut egui::Ui,
    path: &str,
    mode: &mut crate::usd_scene::LoadMode,
    location: &mut String,
    prim: &mut String,
    convert: bool,
    mask: &[String],
    payloads: &crate::usd_scene::Payloads,
) {
    use crate::usd_scene::LoadMode;
    let hint = "Sublayer: the whole stage at its own paths; Write USD sublayers the file. Reference: one prim of the file (its default prim) at the Primitive Location, its paths rebased there; Write USD writes a reference on that prim. Payload: as Reference, written as a payload, which other programs load on demand";
    group(ui, "Mode", Some(hint), |f| {
        f.choice(
            "Mode",
            None,
            mode,
            &[
                (LoadMode::Sublayer, "Sublayer"),
                (LoadMode::Reference, "Reference"),
                (LoadMode::Payload, "Payload"),
            ],
        );
        if *mode == LoadMode::Sublayer {
            return;
        }
        f.row(
            "Primitive Location",
            Some("Where the file's prim goes in the scene. Its parents are Xforms. Variables are put in: /set/$OPNAME"),
            |ui| {
                crate::properties::form::typed(ui, &mut *location, |ui, t| {
                    let r = ui.field(
                        egui::TextEdit::singleline(&mut *t)
                            .hint_text("/root")
                            .desired_width(ui.available_width())
                            .font(egui::TextStyle::Monospace)
                            .background_color(location_bg()),
                    );
                    crate::variables::complete(ui, &r, t, &[]);
                    r
                });
            },
        );
        let at = crate::types::prim_location(location, &crate::types::reference_location());
        if at != location.trim() {
            f.status(Status::Info, format!("Used as {at}"));
        }
        let scene = if path.trim().is_empty() {
            None
        } else {
            crate::usd_scene::load_cached_with(path.trim(), convert, &Default::default(), mask, payloads).ok()
        };
        let roots: Vec<String> = scene
            .as_ref()
            .map(|s| {
                s.tree
                    .nodes
                    .iter()
                    .filter(|n| n.depth == 1)
                    .map(|n| n.path.clone())
                    .collect()
            })
            .unwrap_or_default();
        f.row(
            "Prim",
            Some("The prim of the file it brings in, with everything below it. Empty: the file's default prim"),
            |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 48.0).max(60.0);
                    crate::properties::form::typed(ui, &mut *prim, |ui, t| {
                        ui.field(
                            egui::TextEdit::singleline(t)
                                .hint_text("default prim")
                                .desired_width(w)
                                .font(egui::TextStyle::Monospace)
                                .background_color(location_bg()),
                        )
                    });
                    ui.add_enabled_ui(!roots.is_empty(), |ui| {
                        crate::menus::menu(ui, "Pick", |ui| {
                            if ui.selectable_label(prim.trim().is_empty(), "Default prim").clicked() {
                                prim.clear();
                                ui.close();
                            }
                            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                for r in &roots {
                                    if ui.selectable_label(prim.trim() == r, r).clicked() {
                                        *prim = r.clone();
                                        ui.close();
                                    }
                                }
                            });
                        })
                        .response
                        .on_hover_text("The file's root prims");
                    });
                });
            },
        );
        if let Some(scene) = &scene {
            match crate::usd_scene::referenced_prim(scene, prim) {
                Some(p) => {
                    let named = crate::types::prim_location(prim, "");
                    if !named.is_empty() && named != p {
                        f.status(
                            Status::Bad,
                            format!("The file has no {named}: its default prim is used"),
                        );
                    } else if named.is_empty() && scene.default_prim.is_none() {
                        f.status(
                            Status::Info,
                            "The file names no default prim: its first root prim is used",
                        );
                    }
                    let word = if *mode == LoadMode::Payload {
                        "Payloads"
                    } else {
                        "References"
                    };
                    f.status(Status::Ok, format!("{word} {p} at {at}"));
                }
                None => f.status(Status::Bad, "The file has no prims to bring in"),
            }
        }
    });
}

/// The Camera operator: where it is, where it looks, its lens and gate, and a
/// button to look through it.
/// What the Transform group of a shape says.
const SHAPE_HINT: &str = "Where the prim is under its parents: its points stay in its own space, as USD's xformOps. A Transform after it moves it too; the Viewer's handles and the Selection bar write here";

fn camera_rows(
    ui: &mut egui::Ui,
    location: &mut String,
    xform: &mut crate::types::Xform,
    c: &mut crate::core::camera::Camera,
) {
    use crate::core::camera::Projection;
    let path = crate::types::prim_location(location, &crate::types::camera_location());
    group(
        ui,
        "Primitive",
        Some("Where the camera is in the scene. Its parents are Xforms"),
        |f| {
            f.text_vars(
                "Primitive Location",
                Some("A USD path, such as /camera or /shot/cam_main. Variables are put in: /shot/$OPNAME"),
                location,
                "/camera",
                false,
            );
            if path != location.trim() {
                f.status(Status::Info, format!("Used as {path}"));
            }
        },
    );
    super::form::xform_group(
        ui,
        xform,
        false,
        "It looks down its -Z axis, with +Y up. No scale: it would stretch what it sees. A Transform after it moves it too",
    );
    group(ui, "Lens", Some("As USD has them: focal length and gate in tenths of a scene unit, which is millimetres in a centimetre scene. The field of view comes from their ratio"), |f| {
        f.choice("Projection", None, &mut c.projection, &[(Projection::Perspective, "Perspective"), (Projection::Orthographic, "Orthographic")]);
        f.slider("Focal length", None, &mut c.focal_length, 4.0..=300.0, "");
        f.row("Filmback Presets", Some("Cameras' filmbacks (gates), width by height in millimetres"), |ui| {
            let current = crate::core::camera::filmback_name(c.horizontal_aperture, c.vertical_aperture).unwrap_or("Custom");
            egui::ComboBox::from_id_salt("filmback_presets").width(ui.available_width() - 8.0).selected_text(current).show_ui_hold(ui, |ui| {
                for (name, w, h) in crate::core::camera::FILMBACKS {
                    if ui.selectable_label(current == *name, format!("{name}   {w} × {h} mm")).clicked() {
                        c.horizontal_aperture = *w;
                        c.vertical_aperture = *h;
                    }
                }
            });
        });
        f.row("Filmback", Some("Horizontal and vertical aperture: the gate"), |ui| {
            ui.horizontal(|ui| {
                let h = ui.spacing().interact_size.y;
                let w = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(30.0);
                form::number(ui, Some([w, h]), &mut c.horizontal_aperture, |d| d.speed(0.05).range(0.01..=1000.0).prefix("H "));
                form::number(ui, Some([w, h]), &mut c.vertical_aperture, |d| d.speed(0.05).range(0.01..=1000.0).prefix("V "));
            });
        });
        f.row("Filmback offset", Some("Shift of the gate, horizontal and vertical. Written, not shown in the Viewer yet"), |ui| {
            ui.horizontal(|ui| {
                let h = ui.spacing().interact_size.y;
                let w = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(30.0);
                form::number(ui, Some([w, h]), &mut c.horizontal_aperture_offset, |d| d.speed(0.05).prefix("H "));
                form::number(ui, Some([w, h]), &mut c.vertical_aperture_offset, |d| d.speed(0.05).prefix("V "));
            });
        });
        f.row("Clipping", Some("Near and far, in scene units"), |ui| {
            ui.horizontal(|ui| {
                let h = ui.spacing().interact_size.y;
                let w = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(30.0);
                form::number(ui, Some([w, h]), &mut c.clipping_range[0], |d| d.speed(0.01).range(0.0001..=f32::MAX).prefix("near "));
                form::number(ui, Some([w, h]), &mut c.clipping_range[1], |d| d.speed(10.0).range(0.001..=f32::MAX).prefix("far "));
            });
        });
        f.drag("f-stop", Some("0: no depth of field. Written for renderers, not shown in the Viewer"), &mut c.f_stop, 0.05, "");
        f.drag("Focus distance", Some("In scene units. Written for renderers; leaving the camera in the Viewer keeps this far a point to orbit about"), &mut c.focus_distance, 0.05, "");
        f.row("Shutter", Some("When the shutter opens and closes, in frames from the frame rendered: -0.25 to 0.25 is a 180° shutter about the frame. Both 0: no motion blur. Renders sample what moves at both, and at the frame"), |ui| {
            ui.horizontal(|ui| {
                let h = ui.spacing().interact_size.y;
                let w = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(30.0);
                form::number(ui, Some([w, h]), &mut c.shutter_open, |d| d.speed(0.01).range(-10.0..=10.0).prefix("open "));
                form::number(ui, Some([w, h]), &mut c.shutter_close, |d| d.speed(0.01).range(-10.0..=10.0).prefix("close "));
            });
        });
        if c.projection == Projection::Perspective {
            f.value("Field of view", format!("{:.1}° wide, {:.1}° high", 2.0 * (c.horizontal_aperture * 0.5 / c.focal_length.max(1e-6)).atan().to_degrees(),
                c.fov(c.gate_aspect()).to_degrees()));
        }
    });
    group(ui, "View", None, |f| {
        let looking = crate::viewer::camera::looking_through().as_deref() == Some(path.as_str());
        f.buttons(
            "Viewer",
            Some("The Viewer's camera menu does the same, for every camera of the scene"),
            |ui| {
                if looking {
                    if ui.button("Back to Perspective").clicked() {
                        crate::viewer::camera::look_through(None);
                    }
                } else if ui.button("Look through").clicked() {
                    crate::viewer::camera::look_through(Some(path.clone()));
                }
            },
        );
        if looking {
            f.status(
                Status::Ok,
                "The Viewer looks through it. Navigating leaves it, where it was",
            );
        }
    });
}

/// Path field with a button that opens the file browser.
fn path_row(
    f: &mut Rows,
    value: &mut String,
    hint: &str,
    io: &mut PanelIo,
    node: NodeId,
    mode: BrowseMode,
    title: &str,
    exts: &[&str],
) {
    f.row(
        "Path",
        Some("Variables are put in: $JOB/assets/set.usda. Type $ for the list"),
        |ui| {
            ui.horizontal(|ui| {
                let w = ui.available_width() - 34.0;
                crate::properties::form::typed(ui, &mut *value, |ui, t| {
                    let r = ui.field(
                        egui::TextEdit::singleline(&mut *t)
                            .hint_text(hint)
                            .desired_width(w.max(40.0)),
                    );
                    crate::variables::complete(ui, &r, t, &[]);
                    r
                });
                if ui.button(icons::FOLDER_OPEN).on_hover_text("Browse").clicked() {
                    io.browser
                        .from_path(value)
                        .open(BrowseTarget::Node(node), mode, title, exts, "");
                }
            });
        },
    );
    // What it is with its variables put in, when that differs.
    let path = crate::core::vars::expand(value.trim(), &[]);
    if !path.is_empty() && path != value.trim() {
        f.status(Status::Info, format!("→ {path}"));
    }
}

/// Loaded or not, and the take when the file has several.
fn take_rows(f: &mut Rows, loaded: Result<crate::fbx_loader::LoadedFbx, String>, take: &mut u32) {
    match loaded {
        Ok(loaded) => {
            f.status(Status::Ok, "Loaded");
            if loaded.takes.len() > 1 {
                let options: Vec<(u32, &str)> = loaded
                    .takes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (i as u32, n.as_str()))
                    .collect();
                f.choice("Take", None, take, &options);
            }
        }
        Err(e) => f.status(Status::Bad, e),
    }
}

fn rate_row(f: &mut Rows, num: &mut u32, den: &mut u32) {
    let mut cur = FrameRate::new(*num, *den);
    let labels: Vec<String> = RATE_PRESETS.iter().map(|(name, _)| format!("{name} fps")).collect();
    let options: Vec<(FrameRate, &str)> = RATE_PRESETS
        .iter()
        .zip(&labels)
        .map(|((_, r), l)| (*r, l.as_str()))
        .collect();
    if f.choice("Rate", None, &mut cur, &options) {
        *num = cur.num;
        *den = cur.den;
    }
}

/// What comes in and what goes out of a clip node.
fn clip_summary(ui: &mut egui::Ui, anim: &AnimContext, with_input: bool) {
    let line = |c: &AnimData| {
        format!(
            "{} to {}, {} frames at {} fps{}",
            c.timecode(c.start_frame),
            c.timecode(c.end_frame()),
            c.frames,
            c.rate.label(),
            if c.drop_frame { " DF" } else { "" }
        )
    };
    group(ui, "Clip", None, |f| {
        if with_input {
            match &anim.input {
                Some(i) => f.value("In", line(i)),
                None => f.status(Status::Info, "No clip connected"),
            }
        }
        if let Some(o) = &anim.output {
            f.value("Out", line(o));
        }
    });
}

/// Progress and results of the last write.
fn batch_log(ui: &mut egui::Ui, batch: &BatchState) {
    let p = batch.0.lock().unwrap();
    if p.log.is_empty() && !p.running {
        return;
    }
    group(ui, "Log", None, |f| {
        f.wide(|ui| {
            if p.running {
                ui.add(
                    egui::ProgressBar::new(p.done as f32 / p.total.max(1) as f32)
                        .text(format!("Writing {} of {}", p.done, p.total)),
                );
            }
            egui::ScrollArea::vertical()
                .id_salt("batch_log")
                .max_height(260.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &p.log {
                        let col = if line.starts_with("FAILED") {
                            ink::BAD()
                        } else {
                            ink::LABEL()
                        };
                        ui.colored_label(col, egui::RichText::new(line).small());
                    }
                });
        })
    });
}

/// Under a file to read (after `path_row`, which shows what it becomes):
/// whether it is set, and there.
fn path_status(f: &mut Rows, typed: &str) {
    let path = crate::core::vars::expand(typed.trim(), &[]);
    if path.is_empty() {
        f.status(Status::Info, "No file set");
    } else if std::path::Path::new(&path).exists() {
        f.status(Status::Ok, "Found");
    } else {
        f.status(Status::Bad, "Not found");
    }
}

/// A colour space from the config, or Automatic (empty): by the file `path`,
/// an EXR or HDR in the rendering space, other files sRGB.
fn colour_space_row(f: &mut Rows, colour: &mut String, path: &str, id: egui::Id, write: bool) {
    let auto = crate::core::image_file::colour_space("", path);
    let exr = path.trim().to_ascii_lowercase().ends_with(".exr");
    let shown = if colour.is_empty() && write && !exr {
        // Written as the Image Viewer shows it
        let v = crate::colour::view(crate::colour::Pane::ImageViewer);
        format!("Automatic (as the Image Viewer: {} / {})", v.display, v.view)
    } else if colour.is_empty() {
        format!(
            "Automatic ({})",
            if auto.is_empty() {
                crate::colour::Colour::get().rendering()
            } else {
                auto
            }
        )
    } else {
        colour.clone()
    };
    f.row("Colour space", None, |ui| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .show_ui_hold(ui, |ui| {
                if ui.selectable_label(colour.is_empty(), "Automatic").clicked() {
                    colour.clear();
                }
                for space in crate::colour::Colour::get().spaces() {
                    if ui.selectable_label(*colour == space, space.as_str()).clicked() {
                        *colour = space;
                    }
                }
            })
    });
}

/// Numbers side by side on one row, filling it, as X, Y, Z are: R G B (A)
/// for three or four, X Y for two.
fn numbers(f: &mut Rows, label: &str, hint: Option<&str>, values: &mut [f32], speed: f64) {
    let names: &[&str] = match values.len() {
        2 => &["X ", "Y "],
        3 | 4 => &["R ", "G ", "B ", "A "],
        _ => &[],
    };
    f.row(label, hint, |ui| {
        ui.horizontal(|ui| {
            let n = values.len().max(1) as f32;
            let gap = ui.spacing().item_spacing.x;
            let w = ((ui.available_width() - (n - 1.0) * gap) / n).max(30.0);
            let h = ui.spacing().interact_size.y;
            for (k, v) in values.iter_mut().enumerate() {
                let p = names.get(k).copied().unwrap_or("");
                form::number(ui, Some([w, h]), v, |d| d.speed(speed).prefix(p));
            }
        })
        .response
    });
}

/// Image operators' number fields: this wide, a slider beside.
const FIELD_W: f32 = 64.0;

/// A slider over `range` beside a field, as the Image Viewer's snapshots
/// bar: a thin rail, a thin upright bar where the value is (at an end when
/// a typed value is past it, the value kept). Dragged or clicked with the
/// left button.
fn side_slider(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, width: f32) -> egui::Response {
    let h = ui.spacing().interact_size.y;
    let (rect, mut r) = ui.allocate_exact_size(egui::vec2(width.max(24.0), h), egui::Sense::click_and_drag());
    let (lo, hi) = (*range.start(), *range.end());
    // Inset by half the bar, so the ends are reached
    let inset = 3.0;
    let (left, span) = (rect.left() + inset, (rect.width() - 2.0 * inset).max(1.0));
    let primary = ui.input(|i| i.pointer.primary_down() || i.pointer.primary_released());
    if let Some(p) = r
        .interact_pointer_pos()
        .filter(|_| primary && (r.dragged() || r.clicked() || r.is_pointer_button_down_on()))
    {
        let t = ((p.x - left) / span).clamp(0.0, 1.0);
        let nv = lo + (hi - lo) * t;
        if nv != *v {
            *v = nv;
            r.mark_changed();
        }
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let mid = rect.center().y;
        let rail = egui::Rect::from_min_max(egui::pos2(left, mid - 1.5), egui::pos2(left + span, mid + 1.5));
        painter.rect_filled(rail, 1.0, form::ink::RAIL());
        let t = if hi > lo {
            ((*v - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let x = left + span * t;
        let bar = egui::Rect::from_center_size(egui::pos2(x, mid), egui::vec2(3.0, h - 6.0));
        // Imago's dark field grey (a light grey on a dark scheme), a step
        // lighter under the pointer
        let lit = r.hovered() || r.dragged();
        let col = match (crate::theme::is_dark(), lit) {
            (false, false) => form::ink::FIELD_HOVER(),
            (false, true) => egui::Color32::from_gray(96),
            (true, false) => form::ink::DIM(),
            (true, true) => form::ink::VALUE(),
        };
        painter.rect_filled(bar, 1.0, col);
    }
    r
}

/// An image operator's number: its field, and a slider over `range` beside
/// it (a typed value may go past it).
fn value_slider(
    f: &mut Rows,
    label: &str,
    hint: Option<&str>,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f64,
) {
    f.row(label, hint, |ui| {
        ui.horizontal(|ui| {
            let h = ui.spacing().interact_size.y;
            let field = form::number(ui, Some([FIELD_W, h]), v, |d| d.speed(speed).max_decimals(3));
            let w = ui.available_width() - ui.spacing().item_spacing.x;
            field | side_slider(ui, v, range, w)
        })
        .inner
    });
}

/// An image operator's colour: one field and a slider for all three
/// channels, and a square that opens the picker. Once they differ (picked),
/// red, green and blue side by side, the square still there.
fn colour_slider(
    f: &mut Rows,
    label: &str,
    hint: Option<&str>,
    rgb: &mut [f32; 3],
    range: std::ops::RangeInclusive<f32>,
    speed: f64,
) {
    let key = f.ui.id().with(("colour_square", label));
    f.row(label, hint, |ui| {
        ui.horizontal(|ui| {
            let h = ui.spacing().interact_size.y;
            let gap = ui.spacing().item_spacing.x;
            let square = h * 1.6 + gap;
            let mut r = if rgb[0] == rgb[1] && rgb[1] == rgb[2] {
                let mut v = rgb[0];
                let field = form::number(ui, Some([FIELD_W, h]), &mut v, |d| d.speed(speed).max_decimals(3));
                let w = ui.available_width() - square - gap;
                let r = field | side_slider(ui, &mut v, range, w);
                if v != rgb[0] {
                    *rgb = [v; 3];
                }
                r
            } else {
                let w = ((ui.available_width() - square - 2.0 * gap) / 3.0).max(30.0);
                let mut r = form::number(ui, Some([w, h]), &mut rgb[0], |d| d.speed(speed).prefix("R "));
                r |= form::number(ui, Some([w, h]), &mut rgb[1], |d| d.speed(speed).prefix("G "));
                r |= form::number(ui, Some([w, h]), &mut rgb[2], |d| d.speed(speed).prefix("B "));
                r
            };
            // An id from the row's name: the row changes layout when the
            // channels part, and an open picker is kept by the swatch's id
            r |= crate::colour_picker::rgb_keyed(ui, Some(key), rgb);
            r
        })
        .inner
    });
}

/// Two whole numbers side by side (a size, a corner).
fn pair<T: egui::emath::Numeric + form::Probed>(
    f: &mut Rows,
    label: &str,
    hint: Option<&str>,
    a: &mut T,
    b: &mut T,
    names: [&str; 2],
    range: std::ops::RangeInclusive<T>,
) {
    f.row(label, hint, |ui| {
        ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let h = ui.spacing().interact_size.y;
            let w = ((ui.available_width() - gap) / 2.0).max(30.0);
            let r = form::number(ui, Some([w, h]), a, |d| {
                d.speed(1).range(range.clone()).prefix(names[0])
            });
            r | form::number(ui, Some([w, h]), b, |d| d.speed(1).range(range).prefix(names[1]))
        })
        .inner
    });
}

/// A row whose value has a default: off it, its label dotted and a reset
/// button at its end (`Rows::defaulted`); pressed, the default put back.
fn dflt<T: PartialEq + Clone>(f: &mut Rows, v: &mut T, default: T, draw: impl FnOnce(&mut Rows, &mut T)) {
    f.defaulted(*v != default);
    draw(f, v);
    if f.take_reset() {
        *v = default;
    }
}

/// Frame sizes Reformat offers: (name, width, height).
const FORMATS: &[(&str, u32, u32)] = &[
    ("HD 1080 (1920×1080)", 1920, 1080),
    ("HD 720 (1280×720)", 1280, 720),
    ("UHD 4K (3840×2160)", 3840, 2160),
    ("2K DCI (2048×1080)", 2048, 1080),
    ("2K Flat (1998×1080)", 1998, 1080),
    ("2K Scope (2048×858)", 2048, 858),
    ("4K DCI (4096×2160)", 4096, 2160),
    ("4K Flat (3996×2160)", 3996, 2160),
    ("4K Scope (4096×1716)", 4096, 1716),
    ("PAL (720×576)", 720, 576),
    ("NTSC (720×486)", 720, 486),
    ("Square 1K (1024×1024)", 1024, 1024),
    ("Square 2K (2048×2048)", 2048, 2048),
    ("Square 4K (4096×4096)", 4096, 4096),
];

/// A unit's usual name, for a stage's metersPerUnit.
fn unit_name(metres: f64) -> &'static str {
    match metres {
        m if (m - 0.01).abs() < 1e-9 => "centimetres",
        m if (m - 0.001).abs() < 1e-9 => "millimetres",
        m if (m - 0.0254).abs() < 1e-9 => "inches",
        m if (m - 0.3048).abs() < 1e-9 => "feet",
        m if (m - 1000.0).abs() < 1e-6 => "kilometres",
        _ => "another unit",
    }
}

/// What a USD file holds, from the cached stage (`convert`: read turned to Y-up
/// and metres).
/// Load USD's materials with a network as MaterialX operators, and the rows
/// binding each primitive to its own: the library their parent (the one most
/// share), so the operators take the stage's materials' places.
/// A stage material's network for a MaterialX operator: its UsdPreviewSurface
/// family as standard nodes (`standard_surface`, `image`, `geompropvalue`),
/// which every MaterialX renderer and Imago's editor take; others as they are.
fn standard_nodes(g: &xms_matx::Graph) -> xms_matx::Graph {
    xms_matx::standard::standard_from_preview(g, crate::materialx::lib())
        .map(|(g, _)| g)
        .unwrap_or_else(|| g.clone())
}

fn bind_all(scene: &crate::usd_scene::UsdScene, made: &[&crate::usd_scene::UsdMaterial]) -> BindAll {
    let parent = |p: &str| {
        p.rsplit_once('/')
            .map(|(a, _)| if a.is_empty() { "/".to_string() } else { a.to_string() })
            .unwrap_or_else(|| "/".into())
    };
    let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
    for m in made {
        *counts.entry(parent(&m.path)).or_default() += 1;
    }
    let library = counts
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .map(|(p, _)| p)
        .unwrap_or_else(crate::types::material_library);
    let index: std::collections::HashMap<&str, u32> = made
        .iter()
        .enumerate()
        .map(|(k, m)| (m.path.as_str(), k as u32 + 1))
        .collect();
    let rows = scene
        .meshes
        .iter()
        .filter_map(|mesh| Some((mesh.path.clone(), *index.get(mesh.material.as_deref()?)?)))
        .collect();
    BindAll {
        materials: made
            .iter()
            .filter_map(|m| {
                Some((
                    m.path.rsplit('/').next().unwrap_or(&m.path).to_string(),
                    NodeType::MaterialX {
                        graph: standard_nodes(m.graph.as_ref()?),
                    },
                ))
            })
            .collect(),
        library,
        rows,
    }
}

fn usd_summary(
    ui: &mut egui::Ui,
    path: &str,
    convert: bool,
    mask: &[String],
    payloads: &crate::usd_scene::Payloads,
    io: &mut PanelIo,
) {
    // A big stage is read in the background: its boxes first, then the
    // whole of it. Say how far it has come.
    let reading = crate::usd_scene::reading(path, convert);
    let scene = match crate::usd_scene::load_cached_with(path, convert, &Default::default(), mask, payloads) {
        Ok(s) => s,
        Err(e) if reading.is_some() => {
            group(ui, "Stage", None, |f| f.status(Status::Info, e));
            return;
        }
        Err(e) => {
            group(ui, "Stage", None, |f| {
                f.status(Status::Bad, format!("Could not read the file: {e}"))
            });
            return;
        }
    };
    if let Some(r) = reading {
        group(ui, "Stage", None, |f| f.status(Status::Info, r));
    }
    let leaf = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    group(ui, "Stage", None, |f| {
        f.value(
            "Meshes",
            format!("{} primitives, {} triangles", scene.meshes.len(), scene.triangles()),
        );
        // As the stage says, and what Imago does with it.
        let kept = if scene.converted {
            "turned to Y-up"
        } else {
            "kept as authored"
        };
        f.value(
            "Up axis",
            if scene.up_axis == "Y" {
                "Y".to_string()
            } else {
                format!("{}, {kept}", scene.up_axis)
            },
        );
        let unit = match scene.meters_per_unit {
            None => "Not stated (USD's fallback is centimetres): kept as authored".to_string(),
            Some(u) if (u - 1.0).abs() < 1e-9 => "Metres".to_string(),
            Some(u) if scene.converted => format!("{u} m per unit ({}), scaled to metres", unit_name(u)),
            Some(u) => format!("{u} m per unit ({}), kept as authored", unit_name(u)),
        };
        f.value("Unit", unit);
        if !scene.converted && (scene.up_axis != "Y" || scene.meters_per_unit.is_some_and(|u| (u - 1.0).abs() > 1e-9)) {
            f.status(
                Status::Info,
                "Not Y-up metres: shown as authored in Imago's Y-up metres, and written so. Turn on Y-up metres to stand it up and scale it, or move and scale it yourself",
            );
        }
        let moving = if scene.timed.is_some() { ", animated" } else { "" };
        match scene.time {
            Some((start, end, rate)) => {
                f.value("Time", format!("{start} to {end} at {rate} per second{moving}"));
                // Another rate than the scene's: USD retimes it, and Imago as it.
                let fps = crate::core::vars::globals().fps;
                if fps > 0.0 && (rate - fps).abs() > 1e-6 {
                    f.status(Status::Info, format!("Not the scene's {fps} frames a second: retimed to it by seconds, as USD does (its time code {rate} at frame {fps}). Use as Scene Range takes its rate"));
                }
                let range = crate::node_graph::SceneRange::from_stage(start, end, rate);
                let set = f.buttons("", None, |ui| {
                    ui.button("Use as Scene Range")
                        .on_hover_text(format!(
                            "Make the scene's frames {} to {} at {} fps: a time code of the stage is then a frame",
                            range.start,
                            range.end,
                            range.fps()
                        ))
                        .clicked()
                });
                if set {
                    io.action = Some(PanelAction::SceneRange(range));
                }
            }
            None if scene.timed.is_some() => f.value("Time", "Animated; the stage states no time range"),
            None => {}
        }
        let kinds: Vec<String> = scene.prim_counts.iter().map(|(k, n)| format!("{n} {k}")).collect();
        f.value("Prims", kinds.join(", "));
    });
    let list = |ui: &mut egui::Ui, title: String, rows: Vec<(String, String)>| {
        if rows.is_empty() {
            return;
        }
        egui::CollapsingHeader::new(title).default_open(false).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(ui.id().with("usd_rows"))
                .max_height(180.0)
                .show(ui, |ui| {
                    for (name, detail) in rows {
                        ui.colored_label(ink::LABEL(), name);
                        if !detail.is_empty() {
                            ui.colored_label(ink::DIM(), egui::RichText::new(detail).small());
                        }
                    }
                });
        });
    };
    // Materials: what each is, and a MaterialX operator made from its network.
    if !scene.materials.is_empty() {
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.id().with("usd_materials_open"),
            false,
        );
        let made: Vec<&crate::usd_scene::UsdMaterial> = scene.materials.iter().filter(|m| m.graph.is_some()).collect();
        state.show_header(ui, |ui| {
            ui.label(format!("Materials ({})", scene.materials.len()));
            if !made.is_empty() {
                let left = scene.materials.len() - made.len();
                let tip = format!(
                    "Every material with a network made a MaterialX operator ({}), all into one Material Binding after this node, each primitive bound to its own as in the stage{}",
                    made.len(),
                    if left > 0 { format!(". {left} without a network (see each) keep their stage binding") } else { String::new() }
                );
                if ui.small_button("→ MaterialX + Bind All").on_hover_text(tip).clicked() {
                    io.bind_all = Some(bind_all(&scene, &made));
                }
            }
        })
        .body(|ui| {
            egui::ScrollArea::vertical().id_salt(ui.id().with("usd_materials")).max_height(240.0).show(ui, |ui| {
                for m in &scene.materials {
                    let mut parts = vec![];
                    if let Some(c) = m.diffuse { parts.push(format!("colour {:.2} {:.2} {:.2}", c[0], c[1], c[2])); }
                    if let Some(v) = m.roughness { parts.push(format!("roughness {v:.2}")); }
                    if let Some(v) = m.metallic { parts.push(format!("metallic {v:.2}")); }
                    if let Some(v) = m.opacity { parts.push(format!("opacity {v:.2}")); }
                    for (role, file) in &m.textures { parts.push(format!("{role}: {file}")); }
                    ui.horizontal(|ui| {
                        ui.colored_label(ink::LABEL(), leaf(&m.path));
                        if let Some(g) = &m.graph {
                            if ui.small_button("→ MaterialX").on_hover_text(format!(
                                "Add a MaterialX operator with this material's network ({} nodes), named after it. Bound by a Material Binding whose library is {}, it takes the place of this one",
                                g.nodes.len(), m.path.rsplit_once('/').map(|(p, _)| if p.is_empty() { "/" } else { p }).unwrap_or("/"))).clicked()
                            {
                                io.add.push((leaf(&m.path), NodeType::MaterialX { graph: standard_nodes(g) }));
                            }
                        }
                    });
                    if !parts.is_empty() { ui.colored_label(ink::DIM(), egui::RichText::new(parts.join("\n")).small()); }
                    for n in m.graph_notes.iter().take(3) {
                        ui.colored_label(ink::DIM(), egui::RichText::new(format!("MaterialX: {n}")).small());
                    }
                }
            });
        });
    }
    list(
        ui,
        format!("Cameras ({})", scene.cameras.len()),
        scene
            .cameras
            .iter()
            .map(|c| {
                let (k, at) = (&c.camera, c.position());
                (
                    leaf(&c.path),
                    format!(
                        "{} {} mm, aperture {} x {}, clip {} to {}, at {:.2} {:.2} {:.2}",
                        k.projection.token(),
                        k.focal_length,
                        k.horizontal_aperture,
                        k.vertical_aperture,
                        k.clipping_range[0],
                        k.clipping_range[1],
                        at[0],
                        at[1],
                        at[2]
                    ),
                )
            })
            .collect(),
    );
    list(
        ui,
        format!("Skeletons ({})", scene.skeletons.len()),
        scene
            .skeletons
            .iter()
            .map(|s| (leaf(&s.path), format!("{} joints", s.joints.len())))
            .collect(),
    );
    list(
        ui,
        format!("Lights ({})", scene.lights.len()),
        scene
            .lights
            .iter()
            .map(|l| {
                let at = l
                    .place
                    .matrices()
                    .first()
                    .map(|m| m.w_axis.truncate().to_array())
                    .unwrap_or([0.0; 3]);
                (
                    leaf(&l.path),
                    format!(
                        "{}, intensity {}, at {:.2} {:.2} {:.2}",
                        l.light.kind.usd(),
                        l.light.float("inputs:intensity"),
                        at[0],
                        at[1],
                        at[2]
                    ),
                )
            })
            .collect(),
    );
    if !scene.notes.is_empty() {
        ui.add_space(form::GAP);
        group(ui, "Not read in full", None, |f| {
            for n in &scene.notes {
                f.status(Status::Info, n.clone());
            }
        });
    }
}

/// A name pattern: comma-separated regular expressions (see `core::pattern`),
/// with a picker of the names coming in and a match count. With `single`, the
/// field holds one expression and picking replaces it. The background of a
/// Primitive Location field: a grey of its own, between the panel and the other
/// fields, in light and dark schemes alike.
pub(crate) fn location_bg() -> egui::Color32 {
    ink::LOCATION()
}

/// Add a path to a list of Primitive Locations, unless it is there already.
fn add_location(list: &mut Vec<String>, path: &str) {
    let path = path.trim();
    if path.is_empty() {
        list.push(String::new());
        return;
    }
    if !list.iter().any(|l| l.trim() == path) {
        list.push(path.to_string());
    }
}

/// Set Attribute's rows: each a context, a name (the common ones offered), a
/// type and a value, keyed at frames (◆) or not. `located`: the Prims
/// Location tab names prims. `frame`: the playhead's, where a keyed row's
/// value is shown and keyed.
fn set_attribute_rows(
    ui: &mut egui::Ui,
    rows: &mut Vec<crate::core::set_attribute::SetRow>,
    located: bool,
    coming_in: usize,
    frame: f64,
) {
    use crate::core::properties::{preset, SetContext, ValueType, OBJECT_PRESETS, PROPERTY_PRESETS};
    use crate::core::set_attribute::SetRow;
    let hint = "One value per prim, on the prims the Prims Location tab names: a group, a camera or a light as well as a mesh. Without locations, on every primitive coming in (or those an earlier Pick Primitives chose). Values per point, face or corner are ICE's";
    group(ui, "Set Attribute", Some(hint), |f| {
        if located {
            f.status(Status::Info, "On the prims the Prims Location tab names");
        } else if coming_in == 0 {
            f.status(Status::Info, "No primitives coming in");
        } else {
            f.status(Status::Info, format!("No Prims Location: on the {coming_in} primitives coming in (or the picked ones). Groups, cameras and lights need a location"));
        }
        if rows.is_empty() {
            f.status(Status::Info, "No rows: nothing is set");
        }
    });
    let context_hint = "Object: a constant primvar (primvars:name), data for rendering that shaders read and the prims below a group inherit. Property: the prim's own attribute or metadata (visibility, purpose, kind, active…), not seen by shaders, not inherited";
    let mut remove = None;
    let mut up = None;
    let mut key = None;
    for (k, row) in rows.iter_mut().enumerate() {
        // Its key at the playhead: filled on one, hollow keyed elsewhere.
        let (on, keyed) = (row.key_at(frame).is_some(), !row.keys.is_empty());
        // Filled on a key, an outline elsewhere.
        let diamond = if on {
            icons::filled(icons::DIAMOND, 13.0)
        } else {
            egui::RichText::new(icons::DIAMOND)
        };
        let diamond = diamond.color(if keyed {
            egui::Color32::from_rgb(225, 80, 70)
        } else {
            ink::DIM()
        });
        let title = format!(
            "{}  {}",
            k + 1,
            if row.name.trim().is_empty() {
                "(no name)"
            } else {
                row.name.trim()
            }
        );
        group_with(
            ui,
            &title,
            Some("Where two rows set the same name, the later one wins"),
            |ui| {
                if ui.small_button(icons::TRASH).on_hover_text("Remove this row").clicked() {
                    remove = Some(k);
                }
                let tip = if on {
                    "Take the key at the playhead away"
                } else {
                    "Key the value at the playhead: keyed, the row has a value a frame, written by Write USD as time samples"
                };
                if ui.small_button(diamond).on_hover_text(tip).clicked() {
                    key = Some(k);
                }
                if k > 0 && ui.small_button(icons::CARET_UP).on_hover_text("Move up").clicked() {
                    up = Some(k);
                }
            },
            |f| {
                let was = row.context;
                f.choice(
                    "Context",
                    Some(context_hint),
                    &mut row.context,
                    &[(SetContext::Object, "Object"), (SetContext::Property, "Property")],
                );
                // An Object value is a column of a Geo: only the types it holds.
                if row.context != was
                    && row.context == SetContext::Object
                    && !ValueType::OBJECT.contains(&row.value.kind())
                    && !ValueType::OBJECT_ARRAYS.contains(&row.value.kind())
                {
                    row.value = ValueType::Float.convert(&row.value);
                }
                let offered = match row.context {
                    SetContext::Object => OBJECT_PRESETS,
                    SetContext::Property => PROPERTY_PRESETS,
                };
                let name_hint = match row.context {
                SetContext::Object => "Written as primvars:name. Pick a common one, or type any name",
                SetContext::Property => "The attribute or metadata to set. Pick a common one, or type any name (userProperties:assetId, focalLength)",
            };
                f.row("Name", Some(name_hint), |ui| {
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 48.0).max(60.0);
                        crate::properties::form::typed(ui, &mut row.name, |ui, t| {
                            ui.field(
                                egui::TextEdit::singleline(t)
                                    .desired_width(w)
                                    .hint_text("name")
                                    .font(egui::TextStyle::Monospace),
                            )
                        });
                        crate::menus::menu(ui, "Pick", |ui| {
                            for p in offered {
                                if ui
                                    .selectable_label(row.name.trim() == p.name, p.name)
                                    .on_hover_text(p.hint)
                                    .clicked()
                                {
                                    *row = SetRow::from_preset(row.context, p);
                                }
                            }
                        });
                    });
                });
                let known = preset(row.context, &row.name);
                match known {
                    // A common name has its type.
                    Some(p) => {
                        if row.value.kind() != p.ty {
                            row.value = p.ty.convert(&row.value);
                        }
                        f.value("Type", p.ty.usd());
                    }
                    None => {
                        let types: Vec<ValueType> = match row.context {
                            SetContext::Object => [&ValueType::OBJECT[..], &ValueType::OBJECT_ARRAYS[..]].concat(),
                            SetContext::Property => [&ValueType::ALL[..], &ValueType::ARRAYS[..]].concat(),
                        };
                        let options: Vec<(ValueType, &str)> = types.iter().map(|t| (*t, t.usd())).collect();
                        let mut ty = row.value.kind();
                        if f.choice("Type", None, &mut ty, &options) {
                            row.value = ty.convert(&row.value);
                            for k in &mut row.keys {
                                k.value = ty.convert(&k.value);
                            }
                        }
                    }
                }
                // Keyed: the value at the playhead, and a change keys it there.
                let mut v = row.value_at(frame);
                let was = v.clone();
                value_row(f, &mut v, known.map(|p| p.tokens).unwrap_or(&[]));
                if v != was {
                    if row.keys.is_empty() {
                        row.value = v;
                    } else {
                        row.set_key(frame, v);
                    }
                }
                if !row.keys.is_empty() {
                    let (a, b) = (row.keys[0].frame, row.keys[row.keys.len() - 1].frame);
                    f.value("Keys", format!("{} (frames {a} to {b})", row.keys.len()));
                }
                if row.name.trim().is_empty() {
                    f.status(Status::Info, "No name: this row sets nothing");
                } else if let Some(p) = known {
                    f.status(Status::Info, p.hint);
                }
            },
        );
    }
    if let Some(k) = key {
        let row = &mut rows[k];
        if row.key_at(frame).is_some() {
            row.remove_key(frame);
        } else {
            row.set_key(frame, row.value_at(frame));
        }
    }
    if let Some(k) = remove {
        rows.remove(k);
    }
    if let Some(k) = up {
        rows.swap(k, k - 1);
    }
    group(ui, "Rows", None, |f| {
        f.buttons("Add", Some("Object: a primvar, displayColor to start. Property: an attribute or metadata, visibility to start. Either can be renamed"), |ui| {
            if ui.button("+ Object").clicked() { rows.push(SetRow::from_preset(SetContext::Object, &OBJECT_PRESETS[0])); }
            if ui.button("+ Property").clicked() { rows.push(SetRow::from_preset(SetContext::Property, &PROPERTY_PRESETS[0])); }
        });
    });
}

/// A value's field, for its type. Tokens with fixed values are a choice.
fn value_row(f: &mut Rows, v: &mut crate::core::properties::Value, tokens: &[&str]) {
    use crate::core::properties::Value;
    // Alt held, dragging one moves them all (`form::together`).
    let fields = |ui: &mut egui::Ui, v: &mut [f32]| {
        let before = v.to_vec();
        ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let n = v.len() as f32;
            let w = ((ui.available_width() - (n - 1.0) * gap) / n).max(30.0);
            let h = ui.spacing().interact_size.y;
            for x in v.iter_mut() {
                form::number(ui, Some([w, h]), x, |d| d.speed(0.01).max_decimals(4));
            }
        });
        form::moved_together(ui, &before, v);
    };
    match v {
        Value::Bool(b) => {
            f.toggle("Value", None, b);
        }
        Value::Int(i) => {
            f.row("Value", None, |ui| {
                let h = ui.spacing().interact_size.y;
                form::number(ui, Some([ui.available_width(), h]), i, |d| d.speed(0.1));
            });
        }
        Value::Float(x) => {
            f.drag("Value", None, x, 0.01, "");
        }
        Value::Double(x) => {
            f.row("Value", None, |ui| {
                let h = ui.spacing().interact_size.y;
                form::number(ui, Some([ui.available_width(), h]), x, |d| d.speed(0.01));
            });
        }
        Value::Token(s) if !tokens.is_empty() => {
            let options: Vec<(String, &str)> = tokens.iter().map(|t| (t.to_string(), *t)).collect();
            f.choice("Value", None, s, &options);
        }
        Value::String(s) | Value::Token(s) => {
            f.text_vars("Value", Some("Variables are put in: $OPNAME, $GNAME…"), s, "", false);
        }
        Value::Asset(s) => {
            f.text_vars(
                "Value",
                Some("A file path, written as @path@, its variables put in: $JOB/tex/sky.exr"),
                s,
                "/path/to/file",
                false,
            );
        }
        Value::Float2(a) => {
            f.row("Value", None, |ui| fields(ui, a));
        }
        Value::Float3(a) => {
            f.row("Value", None, |ui| fields(ui, a));
        }
        Value::Float4(a) => {
            f.row("Value", None, |ui| fields(ui, a));
        }
        Value::Color3f(c) => {
            f.row("Value", None, |ui| {
                ui.horizontal(|ui| {
                    crate::colour_picker::rgb(ui, c);
                    fields(ui, c);
                });
            });
        }
        array @ (Value::IntArray(_)
        | Value::FloatArray(_)
        | Value::Float3Array(_)
        | Value::Color3fArray(_)
        | Value::StringArray(_)
        | Value::TokenArray(_)) => {
            f.row(
                "Value",
                Some("The elements between commas: 1, 2, 3; (1, 0, 0), (0, 1, 0) for vectors and colours; words for strings and tokens"),
                |ui| {
                    let w = ui.available_width();
                    super::render::list_field(ui, array, w)
                },
            );
        }
    }
}

/// What an operator's Prims Location tab does with its paths.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabKind {
    /// The operator works on what a path matches and everything below it.
    Takes,
    /// As Takes, for removing: empty prunes nothing.
    Prune,
    /// A path names that prim alone, of any kind (Set Attribute).
    Names,
    /// As Takes, each row with the material it binds: empty binds nothing.
    Binds,
    /// A Collection's includes or excludes: as Takes, empty takes nothing.
    Collects,
}

/// Material Binding's Material column: what each row binds, the material on
/// each input (its name), and the materials of the scene coming in.
pub(crate) struct BindColumn<'a> {
    to: &'a mut Vec<crate::core::material::BindTo>,
    options: &'a mut Vec<crate::core::material::BindOptions>,
    inputs: &'a [Option<String>],
    scene: &'a [String],
}

/// The Prims Location tab: the Primitive Locations an operator works on, one
/// per row, each with how many of the primitives coming in it matches.
/// `title`: its group's, when not Primitive Locations (a snippet's reference).
#[allow(clippy::too_many_arguments)]
pub(crate) fn locations_tab(
    ui: &mut egui::Ui,
    list: &mut Vec<String>,
    paths: &[String],
    selected: &[String],
    kind: TabKind,
    mut binds: Option<BindColumn>,
    title: Option<&str>,
    held: &[crate::core::collections::Held],
) {
    use crate::core::locations;
    // Each row as it is read: `%name` the collection's members.
    let read: Vec<String> = crate::core::collections::resolve(list, held).into_owned();
    let names = kind == TabKind::Names;
    let collects = kind == TabKind::Collects;
    let prune = kind == TabKind::Prune || collects;
    let binding = kind == TabKind::Binds;
    let hits = |row: &str, p: &str| {
        if names {
            locations::names(row, p)
        } else {
            locations::matches(row, p)
        }
    };
    let hint = if collects {
        "A path takes that prim and everything below it (Explicit Only: the prim alone). * stands for any run of characters in a name, ? for one, ** for any number of levels; %name another collection. Patterns are matched against the scene coming in"
    } else if binding {
        "Each row binds a material to the primitive at its path and every one below it: the material input of the row's number, unless another input is chosen in its Material column, or Location, a material already in the scene by its path. On a primitive two rows take, the later row wins"
    } else if names {
        "A path names that prim alone: a group, a camera or a light as well as a mesh. * stands for any run of characters in a name, ? for one, ** for any number of levels: /set/* names the children of /set, /set/** /set and everything below it"
    } else {
        "A path takes that primitive and everything below it. * stands for any run of characters in a name, ? for one, ** for any number of levels: /set/**/lamp*"
    };
    group(
        ui,
        title.unwrap_or(if binding { "Bindings" } else { "Primitive Locations" }),
        Some(hint),
        |f| {
            let mut remove = None;
            for (k, row) in list.iter_mut().enumerate() {
                f.row(&format!("{}", k + 1), None, |ui| {
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - if binds.is_some() { 274.0 } else { 74.0 }).max(60.0);
                        // A path, not text: grey, in the code font, so a location
                        // is told apart from the other text fields at a glance.
                        crate::properties::form::typed(ui, &mut *row, |ui, t| {
                            ui.field(
                                egui::TextEdit::singleline(t)
                                    .desired_width(w)
                                    .hint_text("/path/to/prim")
                                    .font(egui::TextStyle::Monospace)
                                    .background_color(location_bg()),
                            )
                        });
                        // How many of the primitives coming in this row matches.
                        if !row.trim().is_empty() && !paths.is_empty() {
                            let n = paths.iter().filter(|p| hits(&read[k], p)).count();
                            let text = egui::RichText::new(format!("{n}")).monospace();
                            let label = if n == 0 {
                                ui.colored_label(ink::BAD(), text)
                            } else {
                                ui.label(text)
                            };
                            label.on_hover_text(
                                if crate::core::collections::reference(row)
                                    .is_some_and(|c| !held.iter().any(|h| h.collection.name == c))
                                {
                                    "No collection of this name coming in".to_string()
                                } else if n == 0 {
                                    "Matches no primitive coming in".to_string()
                                } else {
                                    format!("Matches {n} of the primitives coming in")
                                },
                            );
                        }
                        if let Some(col) = binds.as_mut() {
                            bind_choice(ui, k, col);
                        }
                        if ui.small_button(icons::TRASH).on_hover_text("Remove").clicked() {
                            remove = Some(k);
                        }
                    });
                });
                // Bound to a material of the scene by its path: the path, under the row.
                if let Some(col) = binds.as_mut() {
                    material_location_row(f, k, col);
                }
            }
            if let Some(k) = remove {
                list.remove(k);
                // Its material goes with it.
                if let Some(col) = binds.as_mut() {
                    if k < col.options.len() {
                        col.options.remove(k);
                    }
                    if k < col.to.len() {
                        col.to.remove(k);
                    }
                }
            }
            f.row("", None, |ui| {
            ui.horizontal(|ui| {
                let tip = match selected {
                    [] => "Add a row. Select prims in the Scene Explorer first to add their paths, or drag prims from it and drop them here".to_string(),
                    [one] => format!("Add {one}, the prim selected in the Scene Explorer. Prims dragged from the Scene Explorer can be dropped here"),
                    many => format!("Add the {} prims selected in the Scene Explorer. Prims dragged from the Scene Explorer can be dropped here", many.len()),
                };
                let add = ui.button("+ Add Location").on_hover_text(tip);
                crate::properties::form::probe_list(ui, &add, list);
                if add.clicked() {
                    if selected.is_empty() { add_location(list, ""); }
                    for p in selected { add_location(list, p); }
                }
                if let Some(p) = add.dnd_release_payload::<crate::types::DraggedPrims>() { for path in &p.0 { add_location(list, path); } }
                ui.add_enabled_ui(!paths.is_empty(), |ui| {
                    crate::menus::menu(ui, "Pick", |ui| {
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            // The scene's collections first, as `%name`.
                            let mut names: Vec<String> = vec![];
                            for h in held {
                                let n = format!("%{}", h.collection.name);
                                if !names.contains(&n) { names.push(n); }
                            }
                            for p in names.iter().chain(paths) {
                                let listed = list.iter().any(|l| l.trim() == p);
                                if ui.selectable_label(listed, p).clicked() && !listed { add_location(list, p); }
                            }
                        });
                    }).response.on_hover_text("Add a path from the primitives coming in");
                });
            });
        });
            let set = locations::is_set(list);
            let taken = paths
                .iter()
                .filter(|p| read.iter().any(|row| !row.trim().is_empty() && hits(row, p)))
                .count();
            match (set, prune) {
                (false, _) if binding => f.status(
                    Status::Info,
                    "Empty: nothing is bound. Add a row per material: row 1 binds the material on input 1",
                ),
                (false, false) => f.status(
                    Status::Info,
                    "Empty: every primitive coming in (or those an earlier Pick Primitives chose)",
                ),
                (false, true) if collects => f.status(Status::Info, "Empty: none"),
                (false, true) => f.status(Status::Info, "Empty: nothing is pruned"),
                (true, _) if paths.is_empty() => f.status(Status::Info, "No primitives coming in"),
                (true, _) if names => f.status(
                    Status::Info,
                    format!("Names {taken} of the {} prims of the scene coming in", paths.len()),
                ),
                (true, _) => f.status(
                    Status::Info,
                    format!("Takes {taken} of the {} primitives coming in", paths.len()),
                ),
            }
        },
    );
}

fn pattern_rows(f: &mut Rows, id: &str, label: &str, text: &mut String, names: &[String], single: bool) {
    use crate::core::pattern;
    let hint = if single {
        "A regular expression, case ignored"
    } else {
        "Comma-separated regular expressions, case ignored. A plain word matches names containing it"
    };
    f.row(label, Some(hint), |ui| {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 48.0).max(60.0);
            crate::properties::form::typed(ui, &mut *text, |ui, t| {
                ui.field(egui::TextEdit::singleline(t).desired_width(w).hint_text("regex, regex"))
            });
            ui.add_enabled_ui(!names.is_empty(), |ui| {
                crate::menus::menu(ui, "Pick", |ui| {
                    let filter_id = ui.id().with(id).with("filter");
                    let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
                    ui.field(
                        egui::TextEdit::singleline(&mut filter)
                            .desired_width(200.0)
                            .hint_text("filter the list"),
                    );
                    let shown = pattern::NamePattern::new(&filter);
                    let current = pattern::NamePattern::new(text);
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for n in names {
                            if !shown.is_empty() && !shown.matches(n) {
                                continue;
                            }
                            if single {
                                if ui.selectable_label(false, n).clicked() {
                                    *text = regex::escape(n);
                                    ui.close();
                                }
                            } else if ui.selectable_label(current.matches(n), n).clicked() {
                                pattern::toggle(text, n);
                            }
                        }
                    });
                    if !single && !filter.trim().is_empty() && ui.button("Use the filter as a pattern").clicked() {
                        let mut list: Vec<String> = pattern::parts(text).into_iter().map(String::from).collect();
                        list.extend(pattern::parts(&filter).into_iter().map(String::from));
                        *text = list.join(", ");
                        filter.clear();
                    }
                    ui.data_mut(|d| d.insert_temp(filter_id, filter));
                })
                .response
                .on_hover_text("Pick from the names coming in");
            });
        });
    });
    if let Some(e) = pattern::error(text) {
        f.status(Status::Bad, e);
    } else if !names.is_empty() && !text.trim().is_empty() {
        let p = pattern::NamePattern::new(text);
        let n = names.iter().filter(|x| p.matches(x)).count();
        f.status(Status::Info, format!("Matches {n} of {}", names.len()));
    }
}

/// The axes and unit a clip is written in.
fn space_line(c: &AnimData) -> String {
    let axis = |(a, sgn): (i32, i32)| {
        format!(
            "{}{}",
            if sgn < 0 { "-" } else { "" },
            ["X", "Y", "Z"][a.clamp(0, 2) as usize]
        )
    };
    let unit = |cm: f64| match cm {
        x if (x - 1.0).abs() < 1e-9 => "cm".to_string(),
        x if (x - 100.0).abs() < 1e-9 => "m".into(),
        x if (x - 0.1).abs() < 1e-9 => "mm".into(),
        x if (x - 2.54).abs() < 1e-9 => "inches".into(),
        x => format!("{x} cm units"),
    };
    match c.space.as_deref() {
        Some(sp) => format!("{} up, {}, as the source file", axis(sp.up), unit(sp.unit_cm)),
        None => "Y up, cm (made in this program)".into(),
    }
}

/// The Primitive Location of a shape: where in the scene its primitive is.
/// Parents on the path are plain Xforms. What is typed is cleaned into a USD
/// path, and the panel says so when that changes it.
/// A refresh waiting to be applied: the items it found, and what they change.
#[derive(Clone)]
struct Pending {
    query: String,
    items: Vec<crate::core::gather::Item>,
    changes: crate::core::gather::Changes,
}

/// Gather Assets' panel: the source, the rules, Refresh, the items.
#[allow(clippy::too_many_arguments)]
fn gather_rows(
    ui: &mut egui::Ui,
    io: &mut PanelIo,
    node: NodeId,
    source: &mut crate::core::gather::Source,
    group_by: &mut String,
    location: &mut String,
    mode: &mut crate::usd_scene::LoadMode,
    overrides: &mut Vec<crate::core::gather::Override>,
    added: &mut Vec<crate::core::gather::Added>,
    snapshots: &mut Vec<crate::core::gather::Snapshot>,
) {
    use crate::core::gather::{self as g, Source};
    let pending_id = egui::Id::new(("gather_pending", node.0));
    group(ui, "Source", Some("Where the list of what belongs to the shot comes from. A folder pattern: the files matching a path whose {fields} are read from the names (a field twice is one value; {version} is digits; * is anything). A manifest: a JSON or CSV file of items, each with its path and fields. $ variables, and {names} published above, are put in first"), |f| {
        let mut folder = matches!(source, Source::Folder { .. });
        if f.choice("From", None, &mut folder, &[(true, "Folder pattern"), (false, "Manifest")]) {
            *source = if folder { Source::default() } else { Source::Manifest { path: String::new() } };
        }
        match source {
            Source::Folder { pattern } => {
                f.text_vars("Pattern", Some("$JOB/shots/$SHOT/cache/{type}/{asset}/v{version}/{asset}.usd"), pattern, "$JOB/shots/$SHOT/cache/{type}/{asset}/v{version}/{asset}.usd", false);
            }
            Source::Manifest { path } => {
                path_row(f, path, "/path/to/shot.json", io, node, BrowseMode::File, "Open Manifest", &["json", "csv"]);
            }
        }
    });
    group(ui, "Rules", Some("How what is found becomes the scene"), |f| {
        f.text(
            "Group By",
            Some("The fields that make one item, comma-separated: its versions are the files that share them"),
            group_by,
            "asset",
        );
        f.text("Location", Some("Where each item goes, its {fields} filled in (and {name}, {version}, {path}): a prim path. Sublayered, items are at their own paths"), location, "/shot/{type}/{asset}");
        f.choice(
            "Mode",
            Some("Reference: each file's default prim at its location; Write USD writes a reference. Payload: as Reference, written as a payload. Sublayer: each whole file at its own paths"),
            mode,
            &[
                (crate::usd_scene::LoadMode::Reference, "Reference"),
                (crate::usd_scene::LoadMode::Payload, "Payload"),
                (crate::usd_scene::LoadMode::Sublayer, "Sublayer"),
            ],
        );
    });

    let query = g::query(source);
    let mut pending: Option<Pending> = ui
        .data(|d| d.get_temp(pending_id))
        .filter(|p: &Pending| p.query == query);
    group(ui, "Gathered", Some("What the source listed when it was last asked, kept with the graph: the scene does not change when files appear, only when you refresh and apply. A snapshot is kept for each query, so another $SHOT has its own"), |f| {
        let now = g::snapshot(snapshots, source);
        match now {
            None => f.status(Status::Info, "Not gathered for this query: Refresh to ask the source"),
            Some(s) => f.value("Items", format!("{}", s.items.len())),
        }
        let refresh = f.buttons("", None, |ui| {
            ui.button(format!("{} Refresh", icons::ARROWS_CLOCKWISE))
                .on_hover_text("Ask the source again, and show what changed")
                .clicked()
        });
        if refresh {
            match g::gather(source, group_by) {
                Ok(items) => match now {
                    // The first time: kept at once.
                    None => {
                        g::keep(snapshots, query.clone(), items);
                        pending = None;
                    }
                    Some(s) => {
                        let changes = g::changes(&s.items, &items);
                        pending = Some(Pending { query: query.clone(), items, changes });
                    }
                },
                Err(e) => {
                    crate::errors::report("Gather Assets", &e);
                    f.status(Status::Bad, e);
                }
            }
        }
        if let Some(p) = &pending {
            if p.changes.is_empty() {
                f.status(Status::Ok, "Up to date");
            } else {
                f.status(Status::Info, p.changes.summary());
                let (apply, discard) = f.buttons("", None, |ui| (ui.button("Apply").clicked(), ui.button("Discard").clicked()));
                if apply {
                    g::keep(snapshots, query.clone(), p.items.clone());
                    pending = None;
                } else if discard {
                    pending = None;
                }
            }
        }
    });
    ui.data_mut(|d| match &pending {
        Some(p) => {
            d.insert_temp(pending_id, p.clone());
        }
        None => d.remove::<Pending>(pending_id),
    });

    let items = g::snapshot(snapshots, source)
        .map(|s| s.items.clone())
        .unwrap_or_default();
    let resolved = g::resolve(&items, overrides, location, added);
    if !resolved.is_empty() {
        group(ui, "Items", Some("Each item: on or off, its version (the latest found, or one kept), where it goes. Newer: a newer version than the one kept was found. Missing: its file is gone, and it is left out"), |f| {
            f.wide(|ui| {
                egui::Grid::new(("gather_items", node.0)).num_columns(4).striped(true).show(ui, |ui| {
                    for r in &resolved {
                        if r.added {
                            continue;
                        }
                        let item = items.iter().find(|i| i.key == r.key);
                        let mut on = r.status != g::Status::Off;
                        if ui.checkbox(&mut on, &r.key).on_hover_text(&r.file).changed() {
                            edit_override(overrides, &r.key, |o| o.off = !on);
                        }
                        // Latest, or a version kept.
                        let pin = overrides.iter().find(|o| o.key == r.key).and_then(|o| o.pin);
                        let shown = match (pin, r.version) {
                            (_, None) => "—".to_string(),
                            (None, Some(v)) => format!("Latest (v{v:03})"),
                            (Some(p), _) => format!("v{p:03}"),
                        };
                        if r.version.is_some() {
                            egui::ComboBox::from_id_salt(("gather_version", node.0, &r.key)).selected_text(shown).show_ui(ui, |ui| {
                                if ui.selectable_label(pin.is_none(), "Latest").clicked() {
                                    edit_override(overrides, &r.key, |o| o.pin = None);
                                }
                                for (v, _) in item.map(|i| i.versions.as_slice()).unwrap_or(&[]).iter().rev() {
                                    if ui.selectable_label(pin == Some(*v), format!("v{v:03}")).clicked() {
                                        edit_override(overrides, &r.key, |o| o.pin = Some(*v));
                                    }
                                }
                            });
                        } else {
                            ui.label(shown);
                        }
                        let mut at = r.location.clone();
                        let changed = crate::properties::form::typed(ui, &mut at, |ui, t| ui.field(egui::TextEdit::singleline(t).desired_width(160.0)));
                        if changed.changed() {
                            let own = at.trim().to_string();
                            let filled = g::fill(location, &r.fields);
                            edit_override(overrides, &r.key, |o| o.location = (!own.is_empty() && own != filled).then_some(own));
                        }
                        ui.label(status_text(r));
                        ui.end_row();
                    }
                });
            });
        });
    }
    group(
        ui,
        "Added by hand",
        Some("Files that are not in the source, each at its own location: a camera from elsewhere, a fix"),
        |f| {
            let mut remove = None;
            for (k, a) in added.iter_mut().enumerate() {
                f.text_vars("File", None, &mut a.file, "/path/to/extra.usd", false);
                f.text("Location", None, &mut a.location, "/shot/extra");
                let gone = !std::path::Path::new(&crate::core::vars::expand(a.file.trim(), &[])).is_file();
                if gone && !a.file.trim().is_empty() {
                    f.status(Status::Bad, "File not found: left out");
                }
                if f.buttons("", None, |ui| ui.button("Remove").clicked()) {
                    remove = Some(k);
                }
            }
            if let Some(k) = remove {
                added.remove(k);
            }
            if f.buttons("", None, |ui| ui.button("+ Add Item").clicked()) {
                added.push(g::Added {
                    file: String::new(),
                    location: "/shot/extra".into(),
                });
            }
        },
    );
    // The frames of what is loaded, together.
    let mut time: Option<(f64, f64, f64)> = None;
    for r in resolved.iter().filter(|r| r.status.loads()) {
        if let Some((a, b, rate)) = crate::usd_scene::load_cached(&r.file, false).ok().and_then(|s| s.time) {
            time = Some(match time {
                None => (a, b, rate),
                Some((x, y, q)) => (x.min(a), y.max(b), q),
            });
        }
    }
    if let Some((start, end, rate)) = time {
        group(ui, "Time", None, |f| {
            f.value("Frames", format!("{start} to {end} at {rate} per second"));
            let range = crate::node_graph::SceneRange::from_stage(start, end, rate);
            if f.buttons("", None, |ui| {
                ui.button("Use as Scene Range")
                    .on_hover_text("Make the scene's frames those of what is gathered")
                    .clicked()
            }) {
                io.action = Some(PanelAction::SceneRange(range));
            }
        });
    }
}

/// `key`'s override changed by `edit`; one that changes nothing removed.
fn edit_override(
    overrides: &mut Vec<crate::core::gather::Override>,
    key: &str,
    edit: impl FnOnce(&mut crate::core::gather::Override),
) {
    if !overrides.iter().any(|o| o.key == key) {
        overrides.push(crate::core::gather::Override {
            key: key.into(),
            ..Default::default()
        });
    }
    if let Some(o) = overrides.iter_mut().find(|o| o.key == key) {
        edit(o);
    }
    overrides.retain(|o| o.off || o.pin.is_some() || o.location.is_some());
}

fn status_text(r: &crate::core::gather::Resolved) -> String {
    use crate::core::gather::Status as S;
    match r.status {
        S::Found => "Found".into(),
        S::Newer => format!("Newer: v{:03}", r.newest.unwrap_or(0)),
        S::Missing => "Missing".into(),
        S::Off => "Off".into(),
    }
}

fn location_group(ui: &mut egui::Ui, location: &mut String, fallback: &str) {
    group(
        ui,
        "Primitive",
        Some("Where the shape is in the scene. Its parents are Xforms"),
        |f| {
            f.text_vars(
                "Primitive Location",
                Some("A USD path, such as /cube or /set/props/box1. Variables are put in: /set/$OPNAME"),
                location,
                fallback,
                false,
            );
            let path = crate::types::prim_location(location, fallback);
            if path != location.trim() {
                f.status(Status::Info, format!("Used as {path}"));
            }
        },
    );
}

/// A groom operator's Masking tab: its mask's layers, each its source and
/// how it combines with those before it.
fn mask_tab(ui: &mut egui::Ui, mask: &mut crate::core::groom_mask::Mask) {
    use crate::core::groom_mask::{Combine, Layer, Source};
    if mask.layers.is_empty() {
        ui.label("No mask: the operator acts everywhere, all the way. Add Mask to limit it: by a painted attribute, a noise, a ramp along the curves or a random share of them.");
    }
    ui.checkbox(&mut mask.show, "Visualise Mask").on_hover_text(
        "While this operator is selected, the Viewer shows the mask on its curves: black where it is 0 (the operator does nothing), orange where it is 1 (all of it)",
    );
    let mut remove = None;
    for (i, l) in mask.layers.iter_mut().enumerate() {
        // Each layer's widgets their own: two Source menus are two menus.
        ui.push_id(("mask_layer", i), |ui| group(ui, &format!("Mask {}", i + 1), Some("The first mask on sets the value, 0 to 1, per point; each one after combines with it. The operator then acts by that much at each point"), |f| {
            f.buttons("", None, |ui| {
                ui.checkbox(&mut l.on, "On");
                if ui.button("Remove").clicked() {
                    remove = Some(i);
                }
            });
            f.dropdown("Source", Some("Attribute: a float attribute on the curves, else on their skin at each root (painted in Mesh Colors or per point). Noise: a noise in space. Along Curve: a ramp root to tip. Random: a share of the curves, by their ids"), &mut l.source, &Source::ALL);
            if i > 0 {
                f.dropdown("Combine", Some("How it combines with the masks before it"), &mut l.combine, &Combine::ALL);
            }
            match l.source {
                Source::Attribute => {
                    f.text("Attribute", Some("A float attribute, 0 to 1: on the curves (per point or per curve), else painted on their skin (as Scalp's density), read at each root"), &mut l.attribute, "name");
                }
                Source::Noise => {
                    f.slider("Frequency", Some("The noise's waves per unit of the scene"), &mut l.frequency, 0.0..=50.0, "");
                    f.slider("Low", Some("Noise below this is 0"), &mut l.low, 0.0..=1.0, "");
                    f.slider("High", Some("Noise above this is 1 (between, eased)"), &mut l.high, 0.0..=1.0, "");
                    f.toggle("Per Point", Some("Read at each point, not only at each root (off: whole curves)"), &mut l.per_point);
                    f.slider_u32("Seed", None, &mut l.seed, 0..=1000, "");
                }
                Source::AlongCurve => {
                    f.ramp("Ramp", Some("The value along each curve: the root at the left, the tip at the right"), &mut l.ramp);
                }
                Source::Random => {
                    f.slider("Fraction", Some("The share of curves picked: 1, picked curves; 0, the others"), &mut l.fraction, 0.0..=1.0, "");
                    f.slider_u32("Seed", None, &mut l.seed, 0..=1000, "");
                }
            }
            f.toggle("Invert", Some("1 becomes 0 and 0 becomes 1"), &mut l.invert);
            f.slider("Strength", Some("1: all of it; 0: as if it were not there"), &mut l.strength, 0.0..=1.0, "");
        }));
    }
    if let Some(i) = remove {
        mask.layers.remove(i);
    }
    if ui
        .button("Add Mask")
        .on_hover_text("Another layer, combined with those before it")
        .clicked()
    {
        mask.layers.push(Layer::default());
    }
}

/// A groom operator's rows (also an Interactive Groom layer's).
/// Mark the next Clump panel drawn as having its spines from elsewhere
/// (`from`, named in its note): its Count and Density greyed.
pub(crate) fn spines_wired(ui: &egui::Ui, from: &str) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new("clump_spines_wired"), from.to_string()));
}

/// Tell the next Generate Curves panel drawn whether guides feed it
/// (`from` names where they come in): without, its Guides and Radius are
/// greyed; with, a note that Length scales the guides'.
pub(crate) fn guides_wired(ui: &egui::Ui, from: Option<&str>) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new("generate_guides_wired"), from.map(str::to_string)));
}

pub(crate) fn groom_rows(ui: &mut egui::Ui, t: &mut NodeType) {
    // Generate Spines: Generate Curves with the spine preset, its panel too.
    let spines = matches!(t, NodeType::GenerateSpines { .. });
    match t {
        NodeType::GenerateCurves { settings: g } | NodeType::GenerateSpines { settings: g } => {
            let tab_id = ui.id().with("generate_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "generate_tabs",
                &[
                    (
                        "Generate",
                        Some("Where curves grow, how many, how long, shaped by what"),
                    ),
                    ("Look", Some("How the curves render: their width along them")),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                group(ui, "Look", Some("How the curves render (USD widths)"), |f| {
                    f.slider(
                        "Width",
                        Some("Each curve's width at its root, as renderers read it"),
                        &mut g.width,
                        0.0..=0.1,
                        "",
                    );
                    f.ramp("Width Profile", Some("Width along each curve, times Width: the root at the left, the tip at the right. By default thinning to the tip"), &mut g.width_profile);
                })
            } else {
                let title = if spines { "Generate Spines" } else { "Generate Curves" };
                group(ui, title, Some("Curves grown on each skin coming in (the meshes its Prims Location picks, or every one), straight along the skin's normals, or shaped by the curves wired into Guide Curves (Length then a multiplier of theirs); each keeps its root (rootPolygon, rootIndex, rootParamUV, id, rootNormal, rootTangent)"), |f| {
                    f.toggle("Show Guides", Some("The Viewer draws the guide curves wired in, in yellow, while this operator is in the network displayed (and Show > Guides & Spines is on). Off: hidden for this operator. Not saved"), &mut g.show_guides);
                    f.text("Primitive Location", Some("Where each skin's curves go: a path, or a name alone, beside the skin (hair on /head/scalp is /head/hair), numbered when taken"), &mut g.location, "curves");
                    f.slider_u32("Count", Some("About how many curves on each skin, spread by area (and the density). About: so that more curves, or a repainted density, keep the curves there"), &mut g.count, 1..=100000, "");
                    f.text("Density", Some("A float attribute on the skin, 0 to 1: how many grow where. Painted in Mesh Colors, read where each root lands. Empty: evenly"), &mut g.density, "evenly");
                    f.slider("Length", Some("Each curve's length, in the scene's units; with Guide Curves wired in, a multiplier of the guides' lengths (1: as the guides)"), &mut g.length, 0.0..=10.0, "");
                    f.text("Length Map", Some("A float attribute on the skin scaling each curve's length where it grows. Empty: none"), &mut g.length_map, "none");
                    let least = if spines { 0 } else { 2 };
                    f.slider_u32("Points", Some("Points along each curve, its root first"), &mut g.points, least..=64, "");
                    f.slider_u32("Seed", Some("Which roots: the same seed, the same roots"), &mut g.seed, 0..=1000, "");
                    // Whether guides come in, when the caller knows: Guides
                    // and Radius count only with them.
                    let fed = f.ui.data_mut(|d| d.remove_temp::<Option<String>>(egui::Id::new("generate_guides_wired")));
                    match (&fed, spines) {
                        (Some(Some(from)), false) => f.status(Status::Info, format!("Guides come in from {from}: each curve blends the nearest of them, and Length scales theirs (1: as the guides)")),
                        (Some(None), false) => f.status(Status::Info, "No guides wired in: the curves grow straight along the normals; Guides and Radius count once guides come in"),
                        _ => {}
                    }
                    f.enabled(spines || !matches!(fed, Some(None)), |f| {
                        f.slider_u32("Guides", Some("Guide Curves wired in: how many of the nearest guides each curve blends, by distance"), &mut g.guides, 1..=16, "");
                        f.slider("Radius", Some("Guide Curves wired in: only guides whose roots are this close (0: any). A curve with none so close grows along the normal"), &mut g.radius, 0.0..=10.0, "");
                    });
                    if spines {
                        f.status(Status::Info, "Generate Spines: the hair coming in is its guides; Points 0 gives spines as many points as the hair");
                        f.text("Within", Some("Sub-clumps: a clump id attribute on the hair (clumpId, say): every clump it names gets at least one spine. Set Clump's Within to the same"), &mut g.within, "none");
                        f.slider("Reach", Some("Spines grow only where the hair is, within the spacing of its roots, and this much farther; Count then counts spines there, not over the whole skin. 0: just where the hair is"), &mut g.reach, 0.0..=1.0, "");
                    }
                })
            }
        }
        NodeType::Scraggle { settings: s } => {
            let tab_id = ui.id().with("scraggle_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "scraggle_tabs",
                &[
                    ("Scraggle", None),
                    (
                        "Masking",
                        Some(
                            "Where it acts, and how much: painted maps, noise, a ramp along the curves, a random share",
                        ),
                    ),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                mask_tab(ui, &mut s.mask);
            } else {
                group(
                    ui,
                    "Scraggle",
                    Some(
                        "Broad smooth noise: each point moved by a 3D noise of where it is, the root left where it is",
                    ),
                    |f| {
                        f.mapped(
                            "Amount",
                            Some("How far the points move, at most"),
                            &mut s.amount,
                            0.0..=1.0,
                            "",
                            &mut s.maps,
                            "amount",
                        );
                        f.slider(
                            "Frequency",
                            Some("The noise's waves per unit of the scene: low, broad bends; high, kinks"),
                            &mut s.frequency,
                            0.0..=50.0,
                            "",
                        );
                        f.slider(
                            "Correlation",
                            Some("1: neighbouring curves bend together; 0: each its own way"),
                            &mut s.correlation,
                            0.0..=1.0,
                            "",
                        );
                        f.ramp("Profile", Some("The amount along each curve, times Amount: the root at the left, the tip at the right. Click for a key, drag one to move it, right-click it to take it away"), &mut s.profile);
                        f.toggle(
                            "Preserve Length",
                            Some("Each segment keeps its length: the curve bends, it does not stretch"),
                            &mut s.preserve_length,
                        );
                        f.slider_u32("Seed", None, &mut s.seed, 0..=1000, "");
                    },
                );
            }
        }
        NodeType::DrawCurves { settings: s } => {
            let tab_id = ui.id().with("draw_curves_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "draw_curves_tabs",
                &[
                    ("Draw Curves", None),
                    (
                        "Masking",
                        Some("Where the curves lift, and how much: painted maps, noise, a random share"),
                    ),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                mask_tab(ui, &mut s.mask);
            } else {
                group(ui, "Draw Curves", Some("Select this node and drag over the skin in the Viewer: each stroke is a curve, root where it starts, tip where it ends. B turns the tool on, Q, W, E or R off. The curves follow the skin, and wire into Generate Curves' Guide Curves"), |f| {
                    f.text("Primitive Location", Some("Where the curves go: a name beside the skin, or a path"), &mut s.location, "guides");
                    f.slider("Lift", Some("Degrees each curve is turned up off the skin, rigidly about its root (its length kept): 0 lying on it, 90 upright. The Masking tab scales it per curve"), &mut s.lift_degrees, 0.0..=90.0, "°");
                    f.slider_u32("Points", Some("Points along each curve, evenly spaced, the root first"), &mut s.points, 2..=64, "");
                    f.slider("Width", Some("The curves' width, as renderers read it"), &mut s.width, 0.0..=0.1, "");
                    let n = s.strokes.len();
                    f.buttons(&format!("{n} curves"), Some("The curves drawn"), |ui| {
                        if ui.add_enabled(n > 0, egui::Button::new("Undo Last")).on_hover_text("Take the last curve drawn away").clicked() {
                            s.strokes.pop();
                        }
                        if ui.add_enabled(n > 0, egui::Button::new("Clear")).on_hover_text("Take every curve drawn away").clicked() {
                            s.strokes.clear();
                        }
                    });
                })
            }
        }
        NodeType::Length { settings: s } => {
            let tab_id = ui.id().with("length_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "length_tabs",
                &[
                    ("Length", None),
                    (
                        "Masking",
                        Some("Where curves change length, and how much: painted maps, noise, a random share"),
                    ),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                mask_tab(ui, &mut s.mask);
            } else {
                use crate::core::groom_fx::LengthMode;
                group(ui, "Length", Some("Each curve's length times Multiplier, or, as Variance rises, times its own value between Min and Max (picked by its id). The root stays; so does the number of points"), |f| {
                    f.choice("Mode", Some("Scale: the whole curve scaled about its root, its curls growing with it. Trim/Extend: the tip cut back or carried on along its last direction, the shape kept"), &mut s.mode, &[(LengthMode::Scale, "Scale"), (LengthMode::TrimExtend, "Trim/Extend")]);
                    f.mapped("Multiplier", Some("Every curve's length times this (Variance 0)"), &mut s.multiplier, 0.0..=3.0, "", &mut s.maps, "multiplier");
                    f.slider("Min", Some("The least a curve's own multiplier can be"), &mut s.min, 0.0..=3.0, "");
                    f.slider("Max", Some("The most a curve's own multiplier can be"), &mut s.max, 0.0..=3.0, "");
                    f.slider("Variance", Some("0: every curve times Multiplier; 1: each times its own between Min and Max; between, part way"), &mut s.variance, 0.0..=1.0, "");
                    f.slider_u32("Seed", None, &mut s.seed, 0..=1000, "");
                });
            }
        }
        NodeType::Lift { settings: s } => {
            let tab_id = ui.id().with("lift_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "lift_tabs",
                &[
                    ("Lift", None),
                    (
                        "Masking",
                        Some("Where curves lift, and how much: painted maps, noise, a random share"),
                    ),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                mask_tab(ui, &mut s.mask);
            } else {
                group(ui, "Lift", Some("Each curve turned rigidly about its root, its length and shape kept, by its root's normal (rootNormal; up when it has none)"), |f| {
                    f.mapped("Lift", Some("Degrees: positive towards the skin's normal (stopping upright), negative towards the skin (stopping flat). The Masking tab scales it per curve"), &mut s.degrees, -90.0..=90.0, "°", &mut s.maps, "degrees");
                });
            }
        }
        NodeType::Bend { settings: s } => {
            let tab_id = ui.id().with("bend_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "bend_tabs",
                &[("Bend", None), ("Masking", Some("Where curves bend, and how much"))],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                mask_tab(ui, &mut s.mask);
            } else {
                group(ui, "Bend", Some("Each curve curled smoothly towards the skin (or away), each segment turned a little more than the one before, as a hair bends under its weight; lengths kept. Unlike Lift, which turns the whole curve rigidly, Bend curves it"), |f| {
                    f.mapped("Bend", Some("Degrees the tip turns in all: positive towards the skin, negative away from it. The Masking tab scales it per curve"), &mut s.degrees, -180.0..=180.0, "°", &mut s.maps, "degrees");
                    f.ramp("Profile", Some("How much of the bend is done by each place along the curve: the root at the left, the tip at the right. A straight ramp bends evenly; low at first and rising late bends only the ends"), &mut s.profile);
                    f.slider("Variance", Some("Each curve's bend varied at random by up to this share"), &mut s.variance, 0.0..=1.0, "");
                    f.slider_u32("Seed", None, &mut s.seed, 0..=1000, "");
                });
            }
        }
        NodeType::Collide { settings: s } => {
            let tab_id = ui.id().with("collide_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "collide_tabs",
                &[
                    ("Collide", None),
                    ("Masking", Some("Where hair is kept out of the skin, and how much")),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                mask_tab(ui, &mut s.mask);
            } else {
                group(ui, "Collide", Some("Hair kept out of its skin: each point closer than Offset, or inside, is pushed out along the way away from the skin, using a grid of distances to the skin made once and kept (as Houdini's push by VDB)"), |f| {
                    f.slider("Offset", Some("How far off the skin hair must stay"), &mut s.offset, 0.0..=0.2, "");
                    f.slider("Follow", Some("How much of a point's push the rest of the hair takes on: 0 only that point moves, 1 all beyond it moves with it, so the hair bends over the skin rather than kinking"), &mut s.follow, 0.0..=1.0, "");
                    f.slider_u32("Resolution", Some("The distance grid's cells along the skin's longest side: more follows the skin closer, and takes longer to make (once per skin)"), &mut s.resolution, 16..=256, "");
                    f.toggle("Preserve Length", Some("Each hair brought back to its length after, trimmed or extended along itself"), &mut s.preserve_length);
                });
            }
        }
        NodeType::GroomMask { settings: s } => {
            group(ui, "Groom Mask", Some("A mask made once and written on the curves as a float attribute per point, 0 to 1: other operators' Masking tabs read it by name, as an Attribute"), |f| {
                f.text("Name", Some("The attribute written on the curves"), &mut s.name, "mask");
            });
            mask_tab(ui, &mut s.mask);
        }
        NodeType::Clump { settings: s } => {
            let tab_id = ui.id().with("clump_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "clump_tabs",
                &[
                    ("Clump", Some("How hairs join their spines and how tight")),
                    (
                        "Shape",
                        Some(
                            "The clumps' own shape: their spines curled, their hairs flattened and twisted round them",
                        ),
                    ),
                    (
                        "Masking",
                        Some(
                            "Where it acts, and how much: painted maps, noise, a ramp along the curves, a random share",
                        ),
                    ),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 2 {
                mask_tab(ui, &mut s.mask);
            } else if open == 1 {
                let sh = &mut s.shape;
                group(
                    ui,
                    "Curl",
                    Some("Each spine coiled round its own path (wired in or grown), its hairs following"),
                    |f| {
                        f.slider(
                            "Curl Radius",
                            Some("How far from its path a spine coils: 0, no curl"),
                            &mut sh.curl_radius,
                            0.0..=0.5,
                            "",
                        );
                        f.slider(
                            "Curl Frequency",
                            Some("Turns per unit of a spine's length"),
                            &mut sh.curl_frequency,
                            0.0..=50.0,
                            "",
                        );
                        f.ramp(
                            "Curl Profile",
                            Some("Curl along the spine, times Curl Radius: the root at the left, the tip at the right"),
                            &mut sh.curl_profile,
                        );
                    },
                );
                group(ui, "Flatness", Some("Each clump flattened along the skin's normal at its spine's root: a ribbon lying on the skin, as long hair's clumps flatten towards the tips"), |f| {
                    f.slider("Flatness", Some("0 round, 1 flat"), &mut sh.flatness, 0.0..=1.0, "");
                    f.ramp("Flat Profile", Some("Flatness along the clump, times Flatness: the root at the left, the tip at the right"), &mut sh.flat_profile);
                });
                group(
                    ui,
                    "Twist",
                    Some("The hairs turned round their spine, more towards the tip"),
                    |f| {
                        f.slider(
                            "Twist",
                            Some("Degrees turned at the tip (in between, along the clump)"),
                            &mut sh.twist,
                            -1080.0..=1080.0,
                            "°",
                        );
                        f.slider(
                            "Variance",
                            Some("Each clump's curl and twist varied at random, by up to this share"),
                            &mut sh.variance,
                            0.0..=1.0,
                            "",
                        );
                    },
                )
            } else {
                group(ui, "Clump", Some("Each hair joins the spine (a curve wired into Clump Curves) whose root is nearest its own, and its points are pulled towards the spine's as far along it; the root stays. Each hair is given its clump's number, clumpId"), |f| {
                    f.toggle("Show Spines", Some("The Viewer draws the clumps' spines (wired in or grown, curled as Shape has them), in cyan, while this operator is in the network displayed (and Show > Guides & Spines is on). Off: hidden for this operator. Not saved"), &mut s.show_spines);
                    f.mapped("Tightness", Some("How far each hair takes its clump's shape, keeping its side of the spine: 0 not at all, 1 fully"), &mut s.tightness, 0.0..=1.0, "", &mut s.maps, "tightness");
                    f.ramp("Profile", Some("How far each hair has closed on its spine along it: 0 at its own offset, 1 on the spine; the root at the left, the tip at the right. Click for a key, drag one to move it, right-click it to take it away"), &mut s.profile);
                    f.toggle("Clump Radius Only", Some("On: hairs whose roots are further than Radius from every spine's root are left alone. Off: every hair joins its nearest spine"), &mut s.radius_only);
                    f.slider("Radius", Some("With Clump Radius Only: how far from a spine's root a hair's root may be to join it"), &mut s.radius, 0.0..=2.0, "");
                    f.toggle("Preserve Length", Some("Each hair keeps its length: the clumped curve is trimmed or extended along itself to the hair's own length"), &mut s.preserve_length);
                    f.slider("Stray", Some("The share of hairs left out of their clump"), &mut s.stray, 0.0..=1.0, "");
                    f.mapped("Stray Pull", Some("How far a stray turns the way the three nearest clumps go, blended by how near they are, keeping its place (each stray from 70% of it to all of it): 0 leaves strays where they were"), &mut s.stray_pull, 0.0..=1.0, "", &mut s.maps, "stray_pull");
                    f.slider("Variance", Some("Each clump's tightness varied at random, by up to this share"), &mut s.variance, 0.0..=1.0, "");
                    // Its spines from elsewhere: these don't count; greyed.
                    let from = f.ui.data_mut(|d| d.remove_temp::<String>(egui::Id::new("clump_spines_wired")));
                    if let Some(from) = &from {
                        f.status(Status::Info, format!("Count and Density: the spines come from {from}, so set them there"));
                    }
                    f.enabled(from.is_none(), |f| {
                        f.slider_u32("Count", Some("With nothing wired into Clump Curves: how many clumps grow on the hair's skin, each spine the blend of the hairs rooted nearest it"), &mut s.count, 1..=5000, "");
                        f.text("Density", Some("With nothing wired in: a float attribute on the skin, 0 to 1, where clumps grow. Empty: evenly"), &mut s.density, "evenly");
                    });
                    f.slider_u32("Seed", None, &mut s.seed, 0..=1000, "");
                    f.text("ID Attribute", Some("The int attribute each hair's clump number is written to: clumpId, or clumpId2, clumpId3… for sub-clump levels. Display Attribute colours any clumpId… at random per clump"), &mut s.id_attribute, "clumpId");
                    f.text("Within", Some("Sub-clumps: the ID Attribute of the Clump above (clumpId, say). Each hair joins only spines in its own clump there, so sub-clumps never straddle two clumps; grown spines give each of those clumps at least one. Empty: none"), &mut s.within, "none");
                })
            }
        }
        NodeType::Frizz { settings: s } => {
            let tab_id = ui.id().with("frizz_tab");
            let mut open = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
            form::tabs(
                ui,
                "frizz_tabs",
                &[
                    ("Frizz", None),
                    (
                        "Masking",
                        Some(
                            "Where it acts, and how much: painted maps, noise, a ramp along the curves, a random share",
                        ),
                    ),
                ],
                &mut open,
            );
            ui.data_mut(|d| d.insert_temp(tab_id, open));
            if open == 1 {
                mask_tab(ui, &mut s.mask);
            } else {
                group(
                    ui,
                    "Frizz",
                    Some("Fine fast jitter along each curve, square to it, the root left where it is"),
                    |f| {
                        f.mapped(
                            "Amount",
                            Some("How far the points move, at most"),
                            &mut s.amount,
                            0.0..=0.2,
                            "",
                            &mut s.maps,
                            "amount",
                        );
                        f.slider(
                            "Frequency",
                            Some("Waves per unit of a curve's length; a curve needs points enough to show them"),
                            &mut s.frequency,
                            0.0..=200.0,
                            "",
                        );
                        f.ramp("Profile", Some("The amount along each curve, times Amount: the root at the left, the tip at the right. Click for a key, drag one to move it, right-click it to take it away"), &mut s.profile);
                        f.slider(
                            "Frizzy",
                            Some("The share of curves frizzed: 1 all, 0.1 one in ten (flyaways)"),
                            &mut s.fraction,
                            0.0..=1.0,
                            "",
                        );
                        f.toggle(
                            "Preserve Length",
                            Some("Each segment keeps its length"),
                            &mut s.preserve_length,
                        );
                        f.slider_u32("Seed", None, &mut s.seed, 0..=1000, "");
                    },
                );
            }
        }
        NodeType::GroomBrushes { session: s } => {
            use crate::core::groom_session::{Layer, Tool};
            let tools: Vec<(Tool, &str)> = Tool::ALL.iter().map(|t| (*t, t.name())).collect();
            group(ui, "Brush", Some("Drag over the curves in the Viewer while this node is selected. As Paint's: B turns the brush on, Q, W, E or R off; B held and a drag left or right sizes it; [ and ] too"), |f| {
                f.dropdown("Tool", Some("Comb pulls the points along the drag, more at the tips; Length makes curves longer (right) or shorter (left); Cut only shorter; Smooth evens out kinks; Lift turns curves up (drag up) or down along their root's normal; Delete takes curves out; Plant plants a curve where you click the skin; Draw draws one on the skin, root to tip, then lifts it off; Snake Comb does the same to every curve in the brush, less towards its edge; Snake grabs the curve under the pointer by its nearest point and moves it as a snake under water: pushed towards its root it coils, pulled away it straightens, each segment keeping its length (Strength: how closely it follows)"), &mut s.brush.tool, &tools);
                f.slider("Radius", Some("The brush's size on the screen, in pixels"), &mut s.brush.radius, 2.0..=400.0, "px");
                f.slider("Strength", Some("How much each dab does"), &mut s.brush.strength, 0.0..=1.0, "");
                if s.brush.tool == Tool::Draw {
                    f.slider("Draw Lift", Some("How far a drawn curve is lifted off the skin, turned rigidly about its root, in degrees"), &mut s.brush.draw_lift, 0.0..=90.0, "°");
                    f.slider_u32("Draw Points", Some("Points along a drawn curve, its root first"), &mut s.brush.plant_points, 2..=64, "");
                    {
                        use crate::core::groom_session::Mirror;
                        f.choice("Mirror", Some("Each curve drawn again on the other side of the skin, across its own plane square to this axis (in the skin's space). Off: just the one"), &mut s.brush.mirror, &[(Mirror::Off, "Off"), (Mirror::X, "X"), (Mirror::Y, "Y"), (Mirror::Z, "Z")]);
                    }
                }
                if s.brush.tool == Tool::Plant {
                    use crate::core::groom_session::PlantShape;
                    f.choice("Plant Shape", Some("Normal: straight along the skin's normal. Blend: the blended shape and length of the 3 curves nearest (along the normal when there are none)"), &mut s.brush.plant_shape, &[(PlantShape::Normal, "Normal"), (PlantShape::Blend, "Blend")]);
                    f.slider("Plant Length", Some("How long a curve planted along the normal is"), &mut s.brush.plant_length, 0.0..=5.0, "");
                    f.slider_u32("Plant Points", Some("Points along a curve planted along the normal, its root first"), &mut s.brush.plant_points, 2..=64, "");
                }
            });
            group(ui, "Layers", Some("Strokes go to the active layer. Each one on adds its offsets, times its weight, in each curve's root frame; off, it does nothing. Kept by each curve's root (rootPolygon, rootIndex), so more or fewer curves upstream keep their styling"), |f| {
                let mut remove = None;
                let n = s.layers.len();
                for (i, l) in s.layers.iter_mut().enumerate() {
                    let label = format!("{} ({} curves{})", l.name, l.offsets.len(), if l.deleted.is_empty() { String::new() } else { format!(", {} deleted", l.deleted.len()) });
                    f.buttons(&label, Some("Make it the active layer; turn it on or off; take it out"), |ui| {
                        if ui.selectable_label(s.active == i, "Active").clicked() {
                            s.active = i;
                        }
                        ui.checkbox(&mut l.on, "On");
                        if n > 1 && ui.button("Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                    f.slider(&format!("{} Weight", l.name), Some("How much of the layer applies: 0 none, 1 all, more to push it further"), &mut l.weight, 0.0..=2.0, "");
                }
                if let Some(i) = remove {
                    s.layers.remove(i);
                    s.active = s.active.min(s.layers.len() - 1);
                }
                f.buttons("", None, |ui| {
                    if ui.button("Add Layer").on_hover_text("A new layer, made active").clicked() {
                        s.layers.push(Layer { name: format!("Layer{}", s.layers.len() + 1), ..Layer::default() });
                        s.active = s.layers.len() - 1;
                    }
                    if ui.button("Clear").on_hover_text("The active layer's strokes and deletions taken out").clicked() {
                        let l = s.active_mut();
                        l.offsets.clear();
                        l.deleted.clear();
                    }
                    if ui.button("Freeze").on_hover_text("The layers that are on made one, doing what they did; those off dropped").clicked() {
                        s.freeze();
                    }
                });
            })
        }
        NodeType::GroomStack { stack } => super::groom_stack::rows(ui, stack),
        _ => {}
    }
}
