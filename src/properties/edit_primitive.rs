//! Edit Primitive's parameters: its Type, then the form of that type with the
//! target's values (`core::edit_primitive::params`). A value changed is an
//! override, marked ✎ with ↺ beside it to give it back to the target; the
//! Overrides group lists them all.

use std::collections::BTreeMap;

use crate::core::edit_primitive::{params, plain, survey, targets, typed, EditKind, Param};
use crate::core::properties::Value;
use crate::node_graph::NodeGraphState;
use crate::types::{EvalResult, NodeId, NodeType};

use super::form::{group, Rows, Status};

/// What reaches the selected Edit Primitive: how many prims its locations
/// name, the kind of the first, how many are of another kind than its Type,
/// and the form of its Type with the values of the first of that kind.
#[derive(Clone, Default)]
pub struct EditIn {
    pub targets: usize,
    pub first: Option<EditKind>,
    pub other: usize,
    pub form: Vec<Param>,
    /// The first target of its Type, whose values the form shows.
    pub shown: Option<String>,
}

pub fn edit_in(graph: &NodeGraphState, id: NodeId) -> EditIn {
    let Some(n) = graph.nodes.iter().find(|n| n.id == id) else {
        return EditIn::default();
    };
    let NodeType::EditPrimitive { kind, .. } = &n.node_type else {
        return EditIn::default();
    };
    // Looking through every prim (and a stage's every prim) for the targets
    // takes long on a big scene: kept while what comes in, the locations and
    // the Type are the same (the overrides change only what it sets), not
    // done again at every frame.
    let input = n.inputs.first().and_then(|i| i.connected_output);
    let key = input.and_then(|(src, out)| graph.cook_key(src, out)).map(|k| {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (id.0, k, &n.locations, *kind).hash(&mut h);
        h.finish()
    });
    thread_local! {
        static KEPT: std::cell::RefCell<Option<(u64, EditIn)>> = const { std::cell::RefCell::new(None) };
    }
    if let Some(k) = key {
        if let Some(found) = KEPT.with(|c| c.borrow().as_ref().filter(|(kk, _)| *kk == k).map(|(_, e)| e.clone())) {
            return found;
        }
    }
    let found = edit_in_now(graph, n, *kind);
    if let Some(k) = key {
        KEPT.with(|c| *c.borrow_mut() = Some((k, found.clone())));
    }
    found
}

fn edit_in_now(graph: &NodeGraphState, n: &crate::node_graph::GraphNode, kind: EditKind) -> EditIn {
    let kind = &kind;
    let (_skip, pass) = crate::node_graph::without_ice();
    let scene = n
        .inputs
        .first()
        .and_then(|i| i.connected_output)
        .and_then(|(src, out)| graph.eval_node_out(src, out, &mut Default::default(), &pass));
    let Some(EvalResult::Named(prims)) = scene else {
        return EditIn::default();
    };
    let (count, first, other) = survey(&prims, &crate::core::collections::resolved(&n.locations, &prims), *kind);
    let all = targets(&prims, &crate::core::collections::resolved(&n.locations, &prims));
    let shown = all.iter().find(|t| kind.takes(t.kind()));
    EditIn {
        targets: count,
        first,
        other,
        form: shown.map(|t| params(*kind, t)).unwrap_or_default(),
        shown: shown.map(|t| t.path().to_string()),
    }
}

pub fn rows(
    ui: &mut egui::Ui,
    kind: &mut EditKind,
    edits: &mut BTreeMap<String, serde_json::Value>,
    channels: &mut Vec<crate::core::keys::Channel>,
    found: &EditIn,
    located: bool,
) {
    // The Type follows the targets until something is overridden.
    if let Some(first) = found.first {
        if edits.is_empty() && first != *kind {
            *kind = first;
        }
    }
    let mut back: Vec<String> = vec![];
    group(
        ui,
        "Edit",
        Some("The prims the Prims Location tab names, edited as what they are. The form shows the first one's values; what you change overrides them, on every prim named of this type"),
        |f| {
            let options: Vec<(EditKind, &str)> = EditKind::ALL.iter().map(|k| (*k, k.label())).collect();
            f.choice(
                "Type",
                Some("What the prims are edited as: set from the first prim named. Xform's values (transform, visibility, purpose, active, kind) are every prim's"),
                kind,
                &options,
            );
            if !located {
                f.status(Status::Info, "Name the prims in the Prims Location tab");
            } else if found.targets == 0 {
                f.status(Status::Bad, "No prim of the scene coming in is named");
            } else {
                if let Some(path) = &found.shown {
                    f.value("Showing", path.clone());
                }
                if found.other > 0 {
                    f.status(
                        Status::Bad,
                        format!(
                            "{} of {} named {} not {}: left as they are",
                            found.other,
                            found.targets,
                            if found.other == 1 { "is" } else { "are" },
                            kind.label()
                        ),
                    );
                }
            }
        },
    );
    // The form, by its groups, in their order; renderers' own settings
    // apart, below.
    let mut groups: Vec<&str> = vec![];
    for p in found.form.iter().filter(|p| p.renderer.is_empty()) {
        if !groups.contains(&p.group.as_str()) {
            groups.push(&p.group);
        }
    }
    for g in groups {
        group(ui, g, None, |f| {
            for p in found.form.iter().filter(|p| p.renderer.is_empty() && p.group == g) {
                if let Some(name) = row(f, p, edits) {
                    back.push(name);
                }
            }
        });
    }
    if *kind == EditKind::Light && found.targets > 0 {
        back.extend(renderer_rows(ui, &found.form, edits));
    }
    if !edits.is_empty() {
        group(
            ui,
            "Overrides",
            Some("The values this operator sets; every other one is the prim's own"),
            |f| {
                for (name, j) in edits.iter() {
                    let like = found
                        .form
                        .iter()
                        .find(|p| p.name == *name)
                        .map(|p| typed(&p.value, j).display())
                        .unwrap_or_else(|| j.to_string());
                    f.buttons(name, None, |ui| {
                        ui.label(like);
                        if ui
                            .small_button(crate::icons::ARROW_COUNTER_CLOCKWISE)
                            .on_hover_text("Back to the prim's own")
                            .clicked()
                        {
                            back.push(name.clone());
                        }
                    });
                }
                f.buttons("", None, |ui| {
                    if ui
                        .button("Revert all")
                        .on_hover_text("Every value back to the prim's own")
                        .clicked()
                    {
                        back.extend(edits.keys().cloned());
                    }
                });
            },
        );
    }
    for name in back {
        edits.remove(&name);
        // Its keys go with it.
        let path = format!("edits/{name}");
        channels.retain(|c| c.path != path && !c.path.starts_with(&format!("{path}/")));
    }
}

/// A light's renderers, as the Light operator has them: a choice per renderer
/// with settings for lights, and Rray always; none chosen to start with, so
/// only USD's values show. A chosen renderer shows its groups, its settings
/// edited as any other value (an override when changed); clicked again, they
/// hide. The names given back by ↺.
fn renderer_rows(ui: &mut egui::Ui, form: &[Param], edits: &mut BTreeMap<String, serde_json::Value>) -> Vec<String> {
    let defs = crate::core::renderers::definitions();
    let mut names: Vec<String> = vec![];
    for p in form.iter().filter(|p| !p.renderer.is_empty()) {
        if !names.contains(&p.renderer) {
            names.push(p.renderer.clone());
        }
    }
    if !names.iter().any(|n| n == "rray") && defs.iter().any(|d| d.name == "rray") {
        names.push("rray".into());
    }
    if names.is_empty() {
        return vec![];
    }
    let label = |n: &str| {
        defs.iter()
            .find(|d| d.name == n)
            .map(|d| d.label.clone())
            .unwrap_or_else(|| n.to_string())
    };
    names.sort_by_key(|n| (n != "rray", label(n)));
    let key = ui.id().with("edit_light_renderer");
    // Empty: none chosen.
    let mut tab: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    if !names.contains(&tab) {
        tab.clear();
    }
    group(
        ui,
        "Renderers",
        Some("Each renderer's own settings for these lights. Choose one to see them; a value changed is written, the others are the prim's own or the renderer's default"),
        |f| {
            f.row("Renderer", None, |ui| {
                ui.horizontal(|ui| {
                    for n in &names {
                        let set = form
                            .iter()
                            .filter(|p| p.renderer == *n && edits.contains_key(&p.name))
                            .count();
                        let text = if set > 0 {
                            format!("{} ({set})", label(n))
                        } else {
                            label(n)
                        };
                        if ui.selectable_label(tab == *n, text).clicked() {
                            if tab == *n {
                                tab.clear();
                            } else {
                                tab = n.clone();
                            }
                        }
                    }
                });
            });
            if !tab.is_empty() && !form.iter().any(|p| p.renderer == tab) {
                f.status(
                    Status::Info,
                    format!("{} has no settings for lights yet", label(&tab)),
                );
            }
        },
    );
    ui.data_mut(|d| d.insert_temp(key, tab.clone()));
    let mut back = vec![];
    if tab.is_empty() {
        return back;
    }
    let mut groups: Vec<&str> = vec![];
    for p in form.iter().filter(|p| p.renderer == tab) {
        if !groups.contains(&p.group.as_str()) {
            groups.push(&p.group);
        }
    }
    let title = label(&tab);
    for g in groups {
        group(ui, &format!("{title} {g}"), None, |f| {
            for p in form.iter().filter(|p| p.renderer == tab && p.group == g) {
                if let Some(name) = row(f, p, edits) {
                    back.push(name);
                }
            }
        });
    }
    back
}

/// One value: the override when there is one, else the target's. A change
/// makes it an override. The name, when ↺ gives it back.
fn row(f: &mut Rows, p: &Param, edits: &mut BTreeMap<String, serde_json::Value>) -> Option<String> {
    let overridden = edits.contains_key(&p.name);
    let mut v = edits
        .get(&p.name)
        .map(|j| typed(&p.value, j))
        .unwrap_or_else(|| p.value.clone());
    let before = v.clone();
    let label = if overridden {
        format!("{} {}", p.label, crate::icons::PENCIL_SIMPLE)
    } else {
        p.label.clone()
    };
    let mut hint = p.help.clone();
    if overridden {
        if !hint.is_empty() {
            hint.push_str("\n\n");
        }
        hint.push_str(&format!("Overridden. The prim's own: {}", p.value.display()));
    }
    let hint = (!hint.is_empty()).then_some(hint.as_str());
    let mut back = false;
    match &mut v {
        Value::Token(t) if !p.choices.is_empty() => {
            let mut options: Vec<(String, &str)> = p
                .choices
                .iter()
                .map(|c| (c.clone(), if c.is_empty() { "(none)" } else { c.as_str() }))
                .collect();
            if !p.choices.contains(t) {
                options.push((t.clone(), t.as_str()));
            }
            let mut picked = t.clone();
            f.choice(&label, hint, &mut picked, &options);
            *t = picked;
        }
        Value::Bool(b) => {
            f.toggle(&label, hint, b);
        }
        Value::Float3(xyz) if p.group == "Xform" => {
            let speed = if p.name == "rotate" { 0.5 } else { 0.05 };
            let unit = if p.name == "rotate" { "°" } else { "" };
            f.xyz(&label, hint, xyz, speed, unit);
        }
        other => {
            f.row(&label, hint, |ui| {
                ui.horizontal(|ui| {
                    super::render::value_field(ui, other, p.range);
                })
            });
        }
    }
    if overridden {
        f.buttons("", None, |ui| {
            back = ui
                .small_button(crate::icons::ARROW_COUNTER_CLOCKWISE)
                .on_hover_text("Back to the prim's own")
                .clicked();
        });
    }
    if v != before {
        edits.insert(p.name.clone(), plain(&v));
    }
    back.then(|| p.name.clone())
}
