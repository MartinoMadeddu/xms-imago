//! Wrap's parameters: how the Base is fitted onto the Scan, and its landmarks,
//! found or moved, one of them on the Viewer's handle (`core::wrap`).

use crate::core::wrap::{latest, Moved, WrapSettings};
use crate::node_graph::NodeGraphState;
use crate::types::{NodeId, NodeType};

use super::form::{group, Status};

/// Which of Wrap's inputs are wired.
#[derive(Default, Clone, Copy)]
pub struct WrapIn {
    pub base: bool,
    pub scan: bool,
}

pub fn wrap_in(graph: &NodeGraphState, id: NodeId) -> WrapIn {
    let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
        return WrapIn::default();
    };
    if !matches!(n.node_type, NodeType::Wrap { .. }) {
        return WrapIn::default();
    }
    let wired = |k: usize| n.inputs.get(k).is_some_and(|i| i.connected_output.is_some());
    WrapIn {
        base: wired(0),
        scan: wired(1),
    }
}

pub fn panel(ui: &mut egui::Ui, s: &mut WrapSettings, wired: WrapIn) {
    let fit = latest(s);
    group(
        ui,
        "Inputs",
        Some(
            "The Base's points are moved onto the Scan; its topology, texture coordinates and every other channel stay",
        ),
        |f| {
            if !wired.base {
                f.status(
                    Status::Info,
                    "Connect the mesh whose topology you want to the Base input",
                );
            }
            if !wired.scan {
                f.status(Status::Info, "Connect the scan (or any mesh) to fit it onto to the Scan input: until then the Base goes through as it is");
            }
            if let Some(fit) = &fit {
                f.value("Points", format!("{} fitted", fit.mesh.vertices.len()));
                f.value("Off the scan", format!("{:.4} on average", fit.mean_error));
            }
        },
    );
    group(ui, "Fit", Some("Aligned as a whole, warped through the landmarks, then pulled onto the scan in passes, smoothed less at each"), |f| {
        f.drag_u32("Landmarks", Some("How many are found, spread evenly over the Base, each paired with the nearest point of the Scan once aligned"), &mut s.landmarks, 0..=512);
        f.drag_u32("Passes", Some("Passes of fitting: more follow the scan more closely, slower"), &mut s.iterations, 1..=50);
        f.slider("Stiffness", Some("How smooth the first passes keep the Base: 1, it bends as a whole at first; 0, every point goes its own way from the start"), &mut s.stiffness, 0.0..=1.0, "");
        f.slider("Detail", Some("How closely the last passes follow the Scan: 1, onto it"), &mut s.detail, 0.0..=1.0, "");
        f.drag("Reach", Some("Base points farther than this from the Scan are carried by their neighbours rather than pulled onto it; 0: no limit"), &mut s.reach, 0.01, "");
        if s.reach < 0.0 {
            s.reach = 0.0;
        }
    });
    group(
        ui,
        "Landmarks",
        Some("Select one to move it with the Viewer's handle: a moved landmark is where its Base point goes"),
        |f| {
            let Some(fit) = &fit else {
                f.status(Status::Info, "Landmarks are found once the Base and the Scan are wired");
                return;
            };
            let moved = s.moved.len();
            f.buttons("", None, |ui| {
                if ui
                    .add_enabled(moved > 0, egui::Button::new(format!("Reset {moved} moved")))
                    .on_hover_text("Every moved landmark back where it was found")
                    .clicked()
                {
                    s.moved.clear();
                }
                if ui
                    .add_enabled(s.selected.is_some(), egui::Button::new("Deselect"))
                    .clicked()
                {
                    s.selected = None;
                }
            });
            let selected = s.selected;
            let mut select = None;
            let mut reset = None;
            egui::ScrollArea::vertical()
                .id_salt("wrap_landmarks")
                .max_height(220.0)
                .show(f.ui, |ui| {
                    for (k, l) in fit.landmarks.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let on = selected == Some(l.vertex);
                            let text = format!(
                                "{:>3}  point {:<6} {}",
                                k + 1,
                                l.vertex,
                                if l.moved { "moved" } else { "found" }
                            );
                            if ui
                                .selectable_label(on, egui::RichText::new(text).monospace())
                                .on_hover_text(format!(
                                    "On the scan at {:.3}, {:.3}, {:.3}; the fitted point {:.4} from it",
                                    l.at.x, l.at.y, l.at.z, l.error
                                ))
                                .clicked()
                            {
                                select = Some(if on { None } else { Some(l.vertex) });
                            }
                            if l.moved
                                && ui
                                    .small_button("Reset")
                                    .on_hover_text("Back where it was found")
                                    .clicked()
                            {
                                reset = Some(l.vertex);
                            }
                        });
                    }
                });
            if let Some(sel) = select {
                s.selected = sel;
            }
            if let Some(v) = reset {
                s.moved.retain(|m: &Moved| m.vertex != v);
            }
        },
    );
}
