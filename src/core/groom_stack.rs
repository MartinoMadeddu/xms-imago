//! Interactive Groom: groom operators held as a stack of layers inside one
//! node, run top to bottom on what comes in. Each layer is a real operator
//! (its `NodeType`), with the same parameters as on its own, so a stack can
//! later be exploded into the graph. The node's second input, Skin, goes to
//! the layers that take one (Groom Brushes). See `docs/dev/groom.md`.

use crate::types::NodeType;

/// One layer: its name, whether it runs, the operator it is.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StackLayer {
    pub name: String,
    pub on: bool,
    pub node: Box<NodeType>,
}

impl Default for StackLayer {
    fn default() -> Self {
        StackLayer {
            name: "Groom Brushes1".into(),
            on: true,
            node: Box::new(NodeType::GroomBrushes {
                session: Default::default(),
            }),
        }
    }
}

/// The stack: its layers, first run first; the one shown in the panel.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GroomStack {
    pub layers: Vec<StackLayer>,
    #[serde(skip)]
    pub selected: Option<usize>,
}

/// The operators a layer can be, with their names.
pub fn kinds() -> Vec<(NodeType, &'static str)> {
    vec![
        (
            NodeType::GenerateCurves {
                settings: Default::default(),
            },
            "Generate Curves",
        ),
        (
            NodeType::GroomBrushes {
                session: Default::default(),
            },
            "Groom Brushes",
        ),
        (
            NodeType::Clump {
                settings: Default::default(),
            },
            "Clump",
        ),
        (
            NodeType::Scraggle {
                settings: Default::default(),
            },
            "Scraggle",
        ),
        (
            NodeType::Frizz {
                settings: Default::default(),
            },
            "Frizz",
        ),
        (
            NodeType::Lift {
                settings: Default::default(),
            },
            "Lift",
        ),
        (
            NodeType::Length {
                settings: Default::default(),
            },
            "Length",
        ),
        (
            NodeType::GroomMask {
                settings: Default::default(),
            },
            "Groom Mask",
        ),
    ]
}

impl GroomStack {
    /// A layer of `kind` added at the bottom, named after it, and selected.
    pub fn add(&mut self, kind: NodeType, label: &str) {
        let mut k = 1;
        while self.layers.iter().any(|l| l.name == format!("{label}{k}")) {
            k += 1;
        }
        self.layers.push(StackLayer {
            name: format!("{label}{k}"),
            on: true,
            node: Box::new(kind),
        });
        self.selected = Some(self.layers.len() - 1);
    }

    /// The layer at `i` moved one up (`up`) or down.
    pub fn shift(&mut self, i: usize, up: bool) {
        let j = if up { i.checked_sub(1) } else { Some(i + 1) };
        if let Some(j) = j.filter(|j| *j < self.layers.len()) {
            self.layers.swap(i, j);
            if self.selected == Some(i) {
                self.selected = Some(j);
            } else if self.selected == Some(j) {
                self.selected = Some(i);
            }
        }
    }

    /// The layer at `i` taken out.
    pub fn remove(&mut self, i: usize) {
        if i < self.layers.len() {
            self.layers.remove(i);
            self.selected = match self.selected {
                Some(s) if s == i => None,
                Some(s) if s > i => Some(s - 1),
                s => s,
            };
        }
    }
}

/// What a layer is given: what the layers above made, and the skin for
/// those that take one.
pub fn layer_inputs(
    node: &NodeType,
    cur: &crate::types::EvalResult,
    skin: Option<&crate::types::EvalResult>,
) -> Vec<crate::types::EvalResult> {
    match node {
        NodeType::GroomBrushes { .. } => std::iter::once(cur.clone()).chain(skin.cloned()).collect(),
        _ => vec![cur.clone()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_add_shift_and_remove() {
        let mut s = GroomStack::default();
        for (k, l) in kinds().into_iter().take(3) {
            s.add(k, l);
        }
        assert_eq!(s.layers[0].name, "Generate Curves1");
        assert_eq!(s.selected, Some(2));
        s.shift(2, true);
        assert_eq!(s.layers[1].name, "Clump1");
        assert_eq!(s.selected, Some(1));
        s.remove(0);
        assert_eq!(s.selected, Some(0));
        let text = serde_json::to_string(&NodeType::GroomStack { stack: s }).unwrap();
        assert!(text.contains("GroomStack"));
        let back: NodeType = serde_json::from_str(&text).unwrap();
        assert!(matches!(back, NodeType::GroomStack { stack } if stack.layers.len() == 2));
    }
}
