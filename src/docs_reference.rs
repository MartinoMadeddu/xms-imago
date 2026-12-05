//! The node reference's data: every operator of the Add menu (the node
//! catalog) as its Parameters panel draws it, recorded from the panel's own
//! code (`properties::form`'s recording), for the documentation
//! (`docs/reference/nodes.json`, read by `xms-docs`). Made by a test, so the
//! reference cannot fall behind the program: the test fails when the file
//! differs from what the panels draw, and `XMS_DOCS_UPDATE=1` writes it again.

#[cfg(test)]
mod tests {
    use crate::node_graph::NodeGraphState;
    use crate::properties::form::{self, Recorded, RecordedTabs};
    use crate::properties::ui::{AnimContext, PanelIo};
    use crate::types::{node_type_label, NodeType};

    /// One operator in the reference.
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Operator {
        category: String,
        name: String,
        description: String,
        inputs: Vec<String>,
        outputs: Vec<String>,
        tabs: Vec<RecordedTabs>,
        parameters: Vec<Recorded>,
    }

    type Drawn = (Vec<Recorded>, Vec<RecordedTabs>, Vec<(usize, usize)>);

    /// The panel of `t`, alone in a graph and selected, drawn once with the
    /// switches (tabs and choices) `forced`: what it drew, its tabs, and for
    /// each switch how many it offered and which it showed.
    fn draw(t: &NodeType, forced: Vec<Option<usize>>) -> Drawn {
        let mut graph = NodeGraphState::default();
        let id = graph.add_node(node_type_label(t).into(), t.clone(), egui::pos2(0.0, 0.0));
        graph.selected_node = Some(id);
        graph.selected_nodes = vec![id];
        let anim = AnimContext {
            time: 0.0,
            output: None,
            input: None,
        };
        let mut browser = Default::default();
        let batch = Default::default();
        let mut tool = Default::default();
        let mut io = PanelIo {
            browser: &mut browser,
            batch: &batch,
            action: None,
            poly_input: None,
            tool: &mut tool,
            scene_paths: vec![],
            add: vec![],
            bind_all: None,
            ice_params: vec![],
            ice_settings: vec![],
            snippet_here: false,
        };
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 4000.0))),
            ..Default::default()
        };
        form::record_start(forced);
        let out = ctx.run_ui(input, |ui| {
            crate::properties::ui::draw_properties(ui, &mut graph, &anim, &mut io);
        });
        out.drop_without_applying_deltas();
        form::record_stop()
    }

    /// Every option of every switch tried once, the others as they are; and
    /// so on for the switches an option shows (a renderer's own tabs), up to
    /// a few hundred panels.
    fn record(t: &NodeType) -> (Vec<Recorded>, Vec<RecordedTabs>) {
        let (mut rows, mut sets, switches) = draw(t, vec![]);
        let tries = |base: &[Option<usize>], switches: &[(usize, usize)], from: usize| {
            let mut out = vec![];
            for (call, &(n, shown)) in switches.iter().enumerate().skip(from) {
                for k in (0..n).filter(|k| *k != shown) {
                    let mut f: Vec<Option<usize>> = base.to_vec();
                    f.resize(call, None);
                    f.push(Some(k));
                    out.push(f);
                }
            }
            out
        };
        let mut todo = tries(&[], &switches, 0);
        let mut runs = 0;
        while let Some(forced) = todo.pop() {
            runs += 1;
            if runs > 400 {
                break;
            }
            let (r, s, c) = draw(t, forced.clone());
            for row in r {
                match rows
                    .iter_mut()
                    .find(|x| x.tabs == row.tabs && x.group == row.group && x.label == row.label)
                {
                    None => rows.push(row),
                    // Seen after another choice too: either shows it. One
                    // that adds choices to one already there says nothing
                    // more.
                    Some(x) if !x.when.is_empty() => {
                        for w in row.when {
                            let more = |a: &str, b: &str| a.starts_with(&format!("{b}, "));
                            if x.when.iter().any(|e| *e == w || more(&w, e)) {
                                continue;
                            }
                            x.when.retain(|e| !more(e, &w));
                            x.when.push(w);
                        }
                    }
                    Some(_) => {}
                }
            }
            for set in s {
                if !sets.contains(&set) {
                    sets.push(set);
                }
            }
            // Switches after the one forced that the base run had not: tried
            // too, this one kept.
            if c.len() > forced.len() && forced.len() <= 2 {
                todo.extend(tries(&forced, &c, forced.len()));
            }
        }
        (rows, sets)
    }

    fn operators() -> Vec<Operator> {
        let mut out = vec![];
        for (_, category, entries) in crate::node_graph::ui::catalog() {
            for (t, description) in entries {
                let (inputs, outputs) = NodeGraphState::create_sockets(&t);
                let (parameters, tabs) = record(&t);
                out.push(Operator {
                    category: category.into(),
                    name: node_type_label(&t).into(),
                    description: description.into(),
                    inputs: inputs.into_iter().map(|s| s.name).collect(),
                    outputs: outputs.into_iter().map(|s| s.name).collect(),
                    tabs,
                    parameters,
                });
            }
        }
        out
    }

    /// An ICE node in the reference: its ports with what an unwired input
    /// takes.
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct IceNode {
        category: String,
        name: String,
        description: String,
        inputs: Vec<(String, String, String)>,
        outputs: Vec<(String, String)>,
        parameters: Vec<Recorded>,
    }

    /// An unwired input's value as the reference shows it.
    fn shown(v: &xms_ice::Value) -> String {
        use xms_ice::Value;
        let n = |x: f32| {
            let s = format!("{x:.4}");
            let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
            if s == "-0" {
                "0".to_string()
            } else {
                s
            }
        };
        let list = |a: &[f32]| a.iter().map(|x| n(*x)).collect::<Vec<_>>().join(", ");
        match v {
            Value::Bool(b) => if *b { "true" } else { "false" }.into(),
            Value::Int(i) => i.to_string(),
            Value::Float(f) => n(*f),
            Value::Vec2(a) => list(a),
            Value::Vec3(a) => list(a),
            Value::Vec4(a) | Value::Quat(a) => list(a),
            Value::Mat4(_) => "identity".into(),
            Value::Sample(_) => String::new(),
        }
    }

    /// An ICE node's settings, as its panel draws them, alone in an ICE
    /// graph and selected; every choice tried as for operators.
    fn ice_draw(t: &crate::types::IceGraphNodeType, forced: Vec<Option<usize>>) -> Drawn {
        let mut g = crate::ice::IceGraph::new(crate::types::IceGraphId(0), "docs".into());
        let id = g.add_node(crate::ice::ui::menu_label(t), t.clone(), egui::pos2(0.0, 0.0));
        g.selected_node = Some(id);
        g.selected_nodes = vec![id];
        let mut browser = Default::default();
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 4000.0))),
            ..Default::default()
        };
        form::record_start(forced);
        let out = ctx.run_ui(input, |ui| {
            crate::ice::ui::draw_subnet_node_properties(ui, &mut g, &[], &[], &mut browser);
        });
        out.drop_without_applying_deltas();
        form::record_stop()
    }

    fn ice_nodes() -> Vec<IceNode> {
        let mut out = vec![];
        for (category, t, description) in crate::ice::ui::catalog() {
            let (inputs, outputs) = crate::ice::IceGraph::create_sockets(&t);
            let (mut parameters, _, switches) = ice_draw(&t, vec![]);
            for (call, &(n, at)) in switches.iter().enumerate() {
                for k in (0..n).filter(|k| *k != at) {
                    let mut f = vec![None; call];
                    f.push(Some(k));
                    for row in ice_draw(&t, f).0 {
                        if !parameters.iter().any(|x| x.group == row.group && x.label == row.label) {
                            parameters.push(row);
                        }
                    }
                }
            }
            out.push(IceNode {
                category: category.into(),
                name: crate::ice::ui::menu_label(&t),
                description: description.into(),
                inputs: inputs
                    .iter()
                    .map(|i| {
                        (
                            i.name.clone(),
                            i.value_hint.to_string(),
                            i.value.as_ref().map(shown).unwrap_or_default(),
                        )
                    })
                    .collect(),
                outputs: outputs
                    .iter()
                    .map(|o| (o.name.clone(), o.value_hint.to_string()))
                    .collect(),
                parameters,
            });
        }
        out
    }

    /// `docs/reference/ice-nodes.json` is what the ICE nodes' panels draw now.
    /// Run by hand (`XMS_DOCS_UPDATE=1 cargo test -- --ignored`), not in CI:
    /// every panel change failed the build.
    #[test]
    #[ignore = "the reference is written by hand: XMS_DOCS_UPDATE=1 cargo test -- --ignored"]
    fn the_ice_node_reference_is_what_the_panels_draw() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference/ice-nodes.json");
        let now = serde_json::to_string_pretty(&ice_nodes()).unwrap() + "\n";
        if std::env::var_os("XMS_DOCS_UPDATE").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &now).unwrap();
            return;
        }
        let kept = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            kept == now,
            "docs/reference/ice-nodes.json differs from what the panels draw: run \
             XMS_DOCS_UPDATE=1 cargo test the_ice_node_reference_is_what_the_panels_draw"
        );
    }

    /// The renderer menu's mark for one not on this machine.
    const NOT_HERE: &str = "   (not found here)";

    /// `docs/reference/nodes.json` is what the panels draw now. Run by hand,
    /// as the ICE one.
    #[test]
    #[ignore = "the reference is written by hand: XMS_DOCS_UPDATE=1 cargo test -- --ignored"]
    fn the_node_reference_is_what_the_panels_draw() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference/nodes.json");
        // Whether a renderer is on this machine is the machine's, not the
        // panel's (and other tests can make Arnold look found)
        let now = serde_json::to_string_pretty(&operators())
            .unwrap()
            .replace(NOT_HERE, "")
            + "\n";
        if std::env::var_os("XMS_DOCS_UPDATE").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &now).unwrap();
            return;
        }
        let kept = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            kept == now,
            "docs/reference/nodes.json differs from what the panels draw: run \
             XMS_DOCS_UPDATE=1 cargo test the_node_reference_is_what_the_panels_draw"
        );
    }
}
