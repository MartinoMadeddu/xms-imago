//! The parameters of Wrap Landmarks, Align Scan and Wrap (`core::wrap`): the
//! pairs found or set, the scan's alignment, and how the Base is fitted.

use std::sync::Arc;

use crate::core::wrap::{AlignSettings, LandmarkSettings, Resolved, WrapSettings};
use crate::node_graph::NodeGraphState;
use crate::types::{EvalResult, NodeId, NodeType};

use super::form::{group, Status};

/// What reaches a Wrap, Wrap Landmarks or Align Scan node.
#[derive(Default, Clone)]
pub struct WrapIn {
    /// Which inputs are wired, by input.
    pub wired: [bool; 3],
    /// Wrap Landmarks: how many points the Base has, and its pairs.
    pub base_points: usize,
    pub resolved: Option<Arc<Resolved>>,
    /// Align Scan and Wrap: the landmarks coming in, (Base point, its
    /// position, the place on the Scan).
    pub marks: Vec<(u32, glam::Vec3, glam::Vec3)>,
}

pub fn wrap_in(graph: &NodeGraphState, id: NodeId) -> WrapIn {
    let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
        return WrapIn::default();
    };
    if !matches!(
        n.node_type,
        NodeType::Wrap { .. } | NodeType::WrapLandmarks { .. } | NodeType::AlignScan { .. }
    ) {
        return WrapIn::default();
    }
    let port = |k: usize| n.inputs.get(k).and_then(|i| i.connected_output);
    let (_skip, pass) = crate::node_graph::without_ice();
    let eval = |k: usize| -> Option<EvalResult> {
        let (src, out) = port(k)?;
        graph.eval_node_out(src, out, &mut Default::default(), &pass)
    };
    let wired = [port(0).is_some(), port(1).is_some(), port(2).is_some()];
    match &n.node_type {
        NodeType::WrapLandmarks { settings } => {
            let base = eval(0).map(|r| r.work_mesh()).unwrap_or_default();
            let scan = eval(1).map(|r| r.shared_mesh()).unwrap_or_default();
            let resolved = (!base.vertices.is_empty() && !scan.indices.is_empty())
                .then(|| crate::core::wrap::resolve(&base, &scan, settings));
            WrapIn {
                wired,
                base_points: base.vertices.len(),
                resolved,
                marks: vec![],
            }
        }
        NodeType::AlignScan { .. } => WrapIn {
            wired,
            marks: eval(1).map(|r| crate::core::wrap::landmarks_of(&r)).unwrap_or_default(),
            ..Default::default()
        },
        _ => WrapIn {
            wired,
            marks: eval(2).map(|r| crate::core::wrap::landmarks_of(&r)).unwrap_or_default(),
            ..Default::default()
        },
    }
}

/// Wrap Landmarks: how they are found, and the pairs.
pub fn landmarks_panel(ui: &mut egui::Ui, s: &mut LandmarkSettings, w: &WrapIn) {
    let found: Vec<crate::core::wrap::Pair> = w.resolved.as_ref().map(|r| r.pairs.clone()).unwrap_or_default();
    group(
        ui,
        "Inputs",
        Some("A landmark pairs a point of the Base with the place on the Scan it goes to: Align Scan moves the Scan onto the Base by them, Wrap holds the Base's points there"),
        |f| {
            if !w.wired[0] {
                f.status(Status::Info, "Connect the mesh whose topology you want to the Base input");
            }
            if !w.wired[1] {
                f.status(Status::Info, "Connect the scan to the Scan input");
            }
            if w.wired[0] && w.wired[1] {
                f.value("Base points", w.base_points.to_string());
                let how = match &w.resolved {
                    Some(r) if r.found => "found by shape",
                    Some(_) => "set",
                    None => "none",
                };
                f.value("Landmarks", format!("{} {how}", found.len()));
            }
        },
    );
    group(
        ui,
        "Find",
        Some("Found by shape while none are set: the Base aligned onto the Scan for the search only, points spread evenly over it, each paired with the nearest place on the Scan. The first change in the Viewer or the list keeps them, to correct"),
        |f| {
            f.toggle(
                "Find by Shape",
                Some("Off: none are found, every pair is set by hand in the Viewer"),
                &mut s.detect,
            );
            f.drag_u32(
                "Count",
                Some("How many are found: a few are enough to align the Scan, more hold more of the Base in place when wrapping"),
                &mut s.count,
                1..=512,
            );
            f.buttons("", None, |ui| {
                if ui
                    .add_enabled(!s.pairs.is_empty() || !s.detect, egui::Button::new("Find Again"))
                    .on_hover_text("The pairs found by shape in place of these (Undo brings these back)")
                    .clicked()
                {
                    s.pairs.clear();
                    s.detect = true;
                    s.selected = None;
                }
                if ui
                    .add_enabled(!found.is_empty(), egui::Button::new("Clear"))
                    .on_hover_text("Every pair taken away, and none found: set them by hand in the Viewer")
                    .clicked()
                {
                    s.pairs.clear();
                    s.detect = false;
                    s.selected = None;
                }
            });
        },
    );
    group(
        ui,
        "Pairs",
        Some("Numbered as the Viewer shows them, on the Base and on the Scan"),
        |f| {
            f.status(
                Status::Info,
                "In the Viewer, with this node selected: click a point on the Base, then its place on the Scan (or the Scan first). Drag a numbered dot to slide it over its mesh. Delete takes the selected pair away; Esc drops a pair begun",
            );
            if found.is_empty() {
                return;
            }
            let selected = s.selected;
            let mut select = None;
            let mut remove = None;
            egui::ScrollArea::vertical()
                .id_salt("wrap_landmark_pairs")
                .max_height(260.0)
                .show(f.ui, |ui| {
                    for (k, p) in found.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let on = selected == Some(k);
                            let text = format!(
                                "{:>3}  point {:<7} {}",
                                k + 1,
                                p.base,
                                if p.by_hand { "set" } else { "found" }
                            );
                            if ui
                                .selectable_label(on, egui::RichText::new(text).monospace())
                                .on_hover_text(format!(
                                    "On the Scan at {:.4}, {:.4}, {:.4}",
                                    p.scan[0], p.scan[1], p.scan[2]
                                ))
                                .clicked()
                            {
                                select = Some(if on { None } else { Some(k) });
                            }
                            if ui
                                .small_button(crate::icons::X)
                                .on_hover_text("Take this pair away")
                                .clicked()
                            {
                                remove = Some(k);
                            }
                        });
                    }
                });
            if let Some(sel) = select {
                s.selected = sel;
            }
            if let Some(k) = remove {
                let pairs = s.editable(&found);
                if k < pairs.len() {
                    pairs.remove(k);
                }
                s.selected = match s.selected {
                    Some(i) if i == k => None,
                    Some(i) if i > k => Some(i - 1),
                    other => other,
                };
            }
        },
    );
}

/// Align Scan: whether it scales, and how far the pairs are apart.
pub fn align_panel(ui: &mut egui::Ui, s: &mut AlignSettings, w: &WrapIn) {
    group(
        ui,
        "Align",
        Some("The Scan moved, turned and scaled so its landmarks lie on their Base points, as closely as they all can (least squares): the Base stays where it is, at its size"),
        |f| {
            if !w.wired[0] {
                f.status(Status::Info, "Connect the scan to the Scan input");
            }
            if !w.wired[1] {
                f.status(Status::Info, "Connect Wrap Landmarks to the Landmarks input: until then the Scan goes through as it is");
            }
            f.toggle(
                "Scale",
                Some("Scaled to the Base's size as well; off, only moved and turned"),
                &mut s.scale,
            );
            let n = w.marks.len();
            if n == 0 {
                return;
            }
            let (m, before, after) = crate::core::wrap::scan_onto_base(&w.marks, s.scale);
            let (k, _, _) = m.to_scale_rotation_translation();
            f.value("Landmarks", n.to_string());
            f.value("Scaled by", format!("{:.4}", k.x));
            f.value("Apart, before", format!("{before:.4} on average"));
            f.value("Apart, after", format!("{after:.4} on average"));
            if n < 3 {
                f.status(
                    Status::Info,
                    "Fewer than three landmarks: one moves the Scan, two move, turn and scale it along their line",
                );
            }
        },
    );
}

/// Wrap: how the Base is fitted onto the Scan.
pub fn panel(ui: &mut egui::Ui, s: &mut WrapSettings, w: &WrapIn) {
    let fit = crate::core::wrap::latest(s);
    group(
        ui,
        "Inputs",
        Some(
            "The Base's points are moved onto the Scan; its topology, texture coordinates and every other channel stay",
        ),
        |f| {
            if !w.wired[0] {
                f.status(
                    Status::Info,
                    "Connect the mesh whose topology you want to the Base input",
                );
            }
            if !w.wired[1] {
                f.status(Status::Info, "Connect the scan, aligned onto the Base (Align Scan), to the Scan input: until then the Base goes through as it is");
            }
            if !w.wired[2] && !s.align {
                f.status(Status::Info, "No Landmarks wired: the Base is pulled onto the nearest of the Scan only. Wire Align Scan's Landmarks to hold its points where they go");
            }
            if w.wired[2] {
                f.value("Landmarks", format!("{} kept", w.marks.len()));
            }
            if let Some(fit) = &fit {
                f.value("Points", format!("{} fitted", fit.mesh.vertices.len()));
                f.value("Off the scan", format!("{:.4} on average", fit.mean_error));
            }
        },
    );
    group(
        ui,
        "Fit",
        Some("Bent through the landmarks, then pulled onto the scan in passes, smoothed less at each"),
        |f| {
            f.drag_u32(
                "Passes",
                Some("Passes of fitting: more follow the scan more closely, slower"),
                &mut s.iterations,
                1..=50,
            );
            f.slider("Stiffness", Some("How smooth the first passes keep the Base: 1, it bends as a whole at first; 0, every point goes its own way from the start"), &mut s.stiffness, 0.0..=1.0, "");
            f.slider(
                "Detail",
                Some("How closely the last passes follow the Scan: 1, onto it"),
                &mut s.detail,
                0.0..=1.0,
                "",
            );
            f.drag("Reach", Some("Base points farther than this from the Scan are carried by their neighbours rather than pulled onto it; 0: no limit"), &mut s.reach, 0.01, "");
            if s.reach < 0.0 {
                s.reach = 0.0;
            }
            f.toggle(
            "Move Base onto Scan",
            Some("As Wrap did before Wrap Landmarks and Align Scan (graphs saved then have it on): the Base moved, turned and scaled onto the Scan first, and, with no landmarks wired, landmarks found. Off, the Base stays where it is, at its size"),
            &mut s.align,
        );
            if s.align && !w.wired[2] {
                f.drag_u32("Landmarks", Some("How many are found, spread evenly over the Base, each paired with the nearest point of the Scan once moved onto it"), &mut s.landmarks, 0..=512);
            }
        },
    );
}
