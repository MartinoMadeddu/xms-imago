//! Interactive Groom: groom operators held as a stack of layers inside one
//! node, run top to bottom on what comes in. Each layer is a real operator
//! (its `NodeType`), with the same parameters as on its own, so a stack can
//! later be exploded into the graph. The node's second input, Skin, goes to
//! the layers that take one (Groom Brushes). See `docs/dev/groom.md`.

use crate::types::EvalResult;

use crate::core::groom_session::Session;

/// The Groom Brushes a node brushes in the Viewer: a Groom Brushes node's
/// own, or an Interactive Groom's selected layer when it is one.
pub fn brushes(t: &NodeType) -> Option<&Session> {
    match t {
        NodeType::GroomBrushes { session } => Some(session),
        NodeType::GroomStack { stack } => match stack.selected.and_then(|a| stack.get(a)).map(|l| &*l.node) {
            Some(NodeType::GroomBrushes { session }) => Some(session),
            _ => None,
        },
        _ => None,
    }
}

pub fn brushes_mut(t: &mut NodeType) -> Option<&mut Session> {
    match t {
        NodeType::GroomBrushes { session } => Some(session),
        NodeType::GroomStack { stack } => {
            let at = stack.selected?;
            match stack.get_mut(at).map(|l| &mut *l.node) {
                Some(NodeType::GroomBrushes { session }) => Some(session),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Where the layer `l`'s sub-layers start, given `cur`, what comes into
/// it: the spines it would grow (a Clump layer with Spines (grown) on), or
/// `skin` (or `base`). `None`: from nothing, its sub-layers none.
pub fn sub_start(l: &StackLayer, cur: &EvalResult, base: &EvalResult, skin: Option<&EvalResult>) -> Option<EvalResult> {
    match &*l.node {
        NodeType::Clump { settings } if l.grown => {
            // Kept as the layers are, so the sub-layers below find theirs.
            let g = crate::core::groom_clump::spine_settings(settings);
            let key = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (0x5917_E5u64, fingerprint(cur)).hash(&mut h);
                serde_json::to_vec(&g).unwrap_or_default().hash(&mut h);
                h.finish()
            };
            if let Some(r) = cache::get(key) {
                return Some(r);
            }
            let r = crate::core::groom::generate_spines(cur, &g);
            cache::put(key, &r);
            Some(r)
        }
        _ if sub_kind(&l.node).is_some() => Some(skin.unwrap_or(base).clone()),
        _ => None,
    }
}

/// The layer `l`'s second input, made by its sub-layers run from where
/// they start (`sub_start`). `None` when none run: Clump then grows its own
/// spines (the same as Spines (grown) alone), Generate Curves grows
/// straight.
pub fn second_input(
    l: &StackLayer,
    cur: &EvalResult,
    base: &EvalResult,
    skin: Option<&EvalResult>,
    eval: &mut dyn FnMut(&NodeType, &[EvalResult]) -> Option<EvalResult>,
) -> Option<EvalResult> {
    if !l.sub.iter().any(|s| s.on) {
        return None;
    }
    let from = sub_start(l, cur, base, skin)?;
    Some(run(&l.sub, &from, base, skin, eval))
}

/// What comes into the layer at `at`: the layers above it run on `scene`,
/// or, for a sub-layer, the sub-layers above it run on `skin` (or `scene`).
pub fn input_of(
    stack: &GroomStack,
    at: At,
    scene: &EvalResult,
    skin: Option<&EvalResult>,
    eval: &mut dyn FnMut(&NodeType, &[EvalResult]) -> Option<EvalResult>,
) -> EvalResult {
    let n = at.0.min(stack.layers.len());
    match at.1 {
        None => run(&stack.layers[..n], scene, scene, skin, eval),
        Some(j) => {
            let Some(l) = stack.layers.get(at.0) else {
                return scene.clone();
            };
            let cur = run(&stack.layers[..n], scene, scene, skin, eval);
            let from = sub_start(l, &cur, scene, skin).unwrap_or_else(|| skin.unwrap_or(scene).clone());
            run(&l.sub[..j.min(l.sub.len())], &from, scene, skin, eval)
        }
    }
}

/// A key for what comes into the layer at `at`: the layers it depends on.
pub fn key_before(stack: &GroomStack, at: At) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    at.hash(&mut h);
    let n = at.0.min(stack.layers.len());
    let text = match at.1 {
        None => serde_json::to_string(&stack.layers[..n]),
        // The layers above the parent, the parent (its Clump settings and
        // Spines (grown)), its sub-layers above.
        Some(j) => serde_json::to_string(&(
            &stack.layers[..n],
            stack
                .layers
                .get(at.0)
                .map(|l| (&l.node, l.grown, &l.sub[..j.min(l.sub.len())])),
        )),
    };
    text.unwrap_or_default().hash(&mut h);
    h.finish()
}
use crate::types::NodeType;

/// One layer: its name, whether it runs, the operator it is; for an
/// operator with a second input (Generate Curves' guides, Clump's clump
/// curves), the sub-layers that make it, and whether they're shown.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StackLayer {
    pub name: String,
    pub on: bool,
    pub node: Box<NodeType>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sub: Vec<StackLayer>,
    pub open: bool,
    /// A Clump layer's Spines (grown) line: on, its sub-layers start from
    /// the spines Clump would grow (Generate Spines on the hair coming in,
    /// by the Clump's Count, Density and Seed); off, from the skin.
    pub grown: bool,
}

impl Default for StackLayer {
    fn default() -> Self {
        StackLayer {
            name: "Groom Brushes1".into(),
            on: true,
            node: Box::new(NodeType::GroomBrushes {
                session: Default::default(),
            }),
            sub: Vec::new(),
            open: true,
            grown: true,
        }
    }
}

/// Where a layer is: its place in the stack, and its place among that
/// layer's sub-layers when it is one.
pub type At = (usize, Option<usize>);

/// The stack: its layers, first run first; the one selected.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GroomStack {
    pub layers: Vec<StackLayer>,
    #[serde(skip)]
    pub selected: Option<At>,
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
            NodeType::Bend {
                settings: Default::default(),
            },
            "Bend",
        ),
        (
            NodeType::Collide {
                settings: Default::default(),
            },
            "Collide",
        ),
        (
            NodeType::GroomMask {
                settings: Default::default(),
            },
            "Groom Mask",
        ),
    ]
}

/// What an operator's sub-layers make, for its second input: "guides" or
/// "clump"; none when it takes no curves there.
pub fn sub_kind(node: &NodeType) -> Option<&'static str> {
    match node {
        NodeType::GenerateCurves { .. } => Some("guides"),
        NodeType::Clump { .. } => Some("clump"),
        _ => None,
    }
}

impl GroomStack {
    /// The layer at `at`.
    pub fn get(&self, at: At) -> Option<&StackLayer> {
        let l = self.layers.get(at.0)?;
        match at.1 {
            Some(j) => l.sub.get(j),
            None => Some(l),
        }
    }

    pub fn get_mut(&mut self, at: At) -> Option<&mut StackLayer> {
        let l = self.layers.get_mut(at.0)?;
        match at.1 {
            Some(j) => l.sub.get_mut(j),
            None => Some(l),
        }
    }

    /// The list `at` sits in (the stack, or a layer's sub-layers), and its
    /// place there.
    fn level(&mut self, at: At) -> Option<(&mut Vec<StackLayer>, usize)> {
        match at.1 {
            Some(j) => Some((&mut self.layers.get_mut(at.0)?.sub, j)),
            None => Some((&mut self.layers, at.0)),
        }
    }

    fn unique(&self, label: &str) -> String {
        let taken = |n: &str| {
            self.layers
                .iter()
                .any(|l| l.name == n || l.sub.iter().any(|s| s.name == n))
        };
        let mut k = 1;
        while taken(&format!("{label}{k}")) {
            k += 1;
        }
        format!("{label}{k}")
    }

    /// A layer of `kind` added after the selected one, among its
    /// sub-layers when a sub-layer is selected, else at the bottom; then
    /// selected.
    pub fn add(&mut self, mut kind: NodeType, label: &str) {
        // A Clump below other Clumps: the next sub-clump level, within the
        // last of them.
        if let NodeType::Clump { settings } = &mut kind {
            let (list, upto): (&[StackLayer], usize) = match self.selected.filter(|a| self.get(*a).is_some()) {
                Some((i, Some(j))) => (&self.layers[i].sub, j + 1),
                Some((i, None)) => (&self.layers, i + 1),
                None => (&self.layers, self.layers.len()),
            };
            let above: Vec<&crate::core::groom_clump::Clump> = list[..upto]
                .iter()
                .filter_map(|l| match &*l.node {
                    NodeType::Clump { settings } => Some(settings),
                    _ => None,
                })
                .collect();
            if let Some(last) = above.last() {
                settings.within = if last.id_attribute.is_empty() {
                    crate::core::groom_clump::CLUMP_ID.into()
                } else {
                    last.id_attribute.clone()
                };
                settings.id_attribute = format!("{}{}", crate::core::groom_clump::CLUMP_ID, above.len() + 1);
            }
        }
        let layer = StackLayer {
            name: self.unique(label),
            node: Box::new(kind),
            ..StackLayer::default()
        };
        let at = match self.selected.filter(|a| self.get(*a).is_some()) {
            Some((i, Some(j))) => {
                self.layers[i].sub.insert(j + 1, layer);
                (i, Some(j + 1))
            }
            Some((i, None)) => {
                self.layers.insert(i + 1, layer);
                (i + 1, None)
            }
            None => {
                self.layers.push(layer);
                (self.layers.len() - 1, None)
            }
        };
        self.selected = Some(at);
    }

    /// A sub-layer for the layer at `i`'s second input, a Groom Brushes,
    /// added at the bottom of its sub-layers; then selected.
    pub fn add_sub(&mut self, i: usize) {
        let name = self.unique("Groom Brushes");
        if let Some(l) = self.layers.get_mut(i) {
            l.sub.push(StackLayer {
                name,
                ..StackLayer::default()
            });
            l.open = true;
            self.selected = Some((i, Some(l.sub.len() - 1)));
        }
    }

    /// The selected layer moved one up (`up`) or down, among its own list.
    pub fn shift(&mut self, up: bool) {
        let Some(at) = self.selected else {
            return;
        };
        let Some((list, i)) = self.level(at) else {
            return;
        };
        let j = if up { i.checked_sub(1) } else { Some(i + 1) };
        if let Some(j) = j.filter(|j| *j < list.len()) {
            list.swap(i, j);
            self.selected = Some(match at.1 {
                Some(_) => (at.0, Some(j)),
                None => (j, None),
            });
        }
    }

    /// The selected layer taken out, with its sub-layers.
    pub fn remove(&mut self) {
        let Some(at) = self.selected.take() else {
            return;
        };
        if let Some((list, i)) = self.level(at) {
            if i < list.len() {
                list.remove(i);
            }
        }
    }
}

/// `layers` run top to bottom on `start`, those that are on. `skin` goes to
/// the layers that take one (Groom Brushes); a layer's sub-layers are run
/// on `skin` (or, without one, `base`, what came into the node) to make its
/// second input. `eval` runs one operator on its inputs.
pub fn run(
    layers: &[StackLayer],
    start: &EvalResult,
    base: &EvalResult,
    skin: Option<&EvalResult>,
    eval: &mut dyn FnMut(&NodeType, &[EvalResult]) -> Option<EvalResult>,
) -> EvalResult {
    let mut cur = start.clone();
    // Each layer's output is kept (`cache`), by what it was made from: what
    // came in, the skin, and every layer down to it. Changing a layer runs
    // only it and those below; the Viewer asking again runs none.
    let mut key = fingerprint(start) ^ fingerprint_opt(skin).rotate_left(21) ^ fingerprint(base).rotate_left(43);
    for l in layers.iter().filter(|l| l.on) {
        key = layer_key(key, l);
        if let Some(out) = cache::get(key) {
            cur = out;
            continue;
        }
        let mut ins = vec![cur.clone()];
        if matches!(*l.node, NodeType::GroomBrushes { .. }) {
            ins.extend(skin.cloned());
        } else if let Some(second) = second_input(l, &cur, base, skin, eval) {
            ins.push(second);
        }
        if let Some(out) = eval(&l.node, &ins) {
            cur = out;
        }
        cache::put(key, &cur);
    }
    cur
}

/// A key for a layer run after what `before` stands for.
fn layer_key(before: u64, l: &StackLayer) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    before.hash(&mut h);
    serde_json::to_vec(l).unwrap_or_default().hash(&mut h);
    h.finish()
}

/// What a scene is, cheaply: its prims' paths, places, picks and their
/// geometry's identity (the shared data a cooked node hands on unchanged),
/// with its size and first and last points, so data made anew is told
/// apart from the old.
pub fn fingerprint(r: &EvalResult) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let EvalResult::Named(prims) = r {
        prims.len().hash(&mut h);
        for p in prims {
            p.path.hash(&mut h);
            p.picked.hash(&mut h);
            for m in p.place.matrices() {
                for v in m.to_cols_array() {
                    v.to_bits().hash(&mut h);
                }
            }
            (std::sync::Arc::as_ptr(&p.mesh) as usize).hash(&mut h);
            if let Some(g) = &p.geo {
                (std::sync::Arc::as_ptr(g) as usize).hash(&mut h);
                let pts = g.points();
                pts.len().hash(&mut h);
                for q in pts.first().iter().chain(pts.last().iter()) {
                    for v in q.iter() {
                        v.to_bits().hash(&mut h);
                    }
                }
            }
        }
    } else {
        std::mem::discriminant(r).hash(&mut h);
    }
    h.finish()
}

fn fingerprint_opt(r: Option<&EvalResult>) -> u64 {
    r.map_or(0x5EED, fingerprint)
}

/// The layers' outputs kept, the most recent first, a few dozen at most.
mod cache {
    use crate::types::EvalResult;
    use std::sync::Mutex;

    /// How many layer outputs are kept.
    const KEPT: usize = 24;

    static KEPT_OUT: Mutex<Vec<(u64, EvalResult)>> = Mutex::new(Vec::new());

    pub fn get(key: u64) -> Option<EvalResult> {
        let mut kept = KEPT_OUT.lock().ok()?;
        let i = kept.iter().position(|(k, _)| *k == key)?;
        let e = kept.remove(i);
        let out = e.1.clone();
        kept.insert(0, e);
        Some(out)
    }

    pub fn put(key: u64, r: &EvalResult) {
        if let Ok(mut kept) = KEPT_OUT.lock() {
            kept.retain(|(k, _)| *k != key);
            kept.insert(0, (key, r.clone()));
            kept.truncate(KEPT);
        }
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
        assert_eq!(s.selected, Some((2, None)));
        s.shift(true);
        assert_eq!(s.layers[1].name, "Clump1");
        assert_eq!(s.selected, Some((1, None)));
        s.add_sub(1);
        assert_eq!(s.selected, Some((1, Some(0))));
        assert_eq!(s.layers[1].sub[0].name, "Groom Brushes2");
        s.selected = Some((0, None));
        s.remove();
        assert_eq!(s.layers.len(), 2);
        let text = serde_json::to_string(&NodeType::GroomStack { stack: s }).unwrap();
        assert!(text.contains("GroomStack"));
        let back: NodeType = serde_json::from_str(&text).unwrap();
        assert!(matches!(back, NodeType::GroomStack { stack } if stack.layers[0].sub.len() == 1));
    }

    #[test]
    fn clumps_below_clumps_are_sub_levels() {
        let mut s = GroomStack::default();
        for _ in 0..3 {
            s.add(
                NodeType::Clump {
                    settings: Default::default(),
                },
                "Clump",
            );
        }
        let c = |i: usize| match &*s.layers[i].node {
            NodeType::Clump { settings } => (settings.id_attribute.clone(), settings.within.clone()),
            _ => panic!(),
        };
        assert_eq!(c(0), ("clumpId".into(), String::new()));
        assert_eq!(c(1), ("clumpId2".into(), "clumpId".into()));
        assert_eq!(c(2), ("clumpId3".into(), "clumpId2".into()));
    }
}
