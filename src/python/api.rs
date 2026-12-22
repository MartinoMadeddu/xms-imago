//! The `xms` module: operators found by name or path, made, wired, their
//! parameters read and set by the names `parms` declares, files opened and
//! saved, writes and renders run. Scripts reach the graph lent to them
//! (`lend`): the headless run's own, or (later) the window's.

use std::cell::Cell;
use std::path::PathBuf;

use pyo3::exceptions::{PyException, PySystemExit};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use super::parms::{self, Parm as Decl, Source};
use crate::ice::IceGraphStore;
use crate::node_graph::NodeGraphState;
use crate::types::{NodeId, NodeType};

pyo3::create_exception!(
    xms,
    OperationFailed,
    PyException,
    "Something asked of Imago could not be done: a file not read or written, a type that does not exist, a run that failed. The message says what."
);
pyo3::create_exception!(
    xms,
    InvalidNode,
    PyException,
    "An operator or ICE node that is not there, or no longer: deleted, or a path that names nothing."
);
pyo3::create_exception!(
    xms,
    InvalidParm,
    PyException,
    "A parameter an operator does not have, or a value it cannot hold."
);

// THE SESSION

/// The graph a script works on, lent while it runs.
#[derive(Clone, Copy)]
struct Lent {
    graph: *mut NodeGraphState,
    subnets: *mut IceGraphStore,
    path: *mut Option<PathBuf>,
}

thread_local! {
    static LENT: Cell<Option<Lent>> = const { Cell::new(None) };
}

/// `f` run with the graph, its ICE graphs and its file lent to scripts (on
/// this thread, while it runs).
fn lend<R>(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    path: &mut Option<PathBuf>,
    f: impl FnOnce() -> R,
) -> R {
    struct Back(Option<Lent>);
    impl Drop for Back {
        fn drop(&mut self) {
            LENT.with(|l| l.set(self.0));
        }
    }
    let lent = Lent { graph, subnets, path };
    let _back = Back(LENT.with(|l| l.replace(Some(lent))));
    f()
}

/// `f` with the graph lent; none lent, an error.
pub(super) fn with<R>(
    f: impl FnOnce(&mut NodeGraphState, &mut IceGraphStore, &mut Option<PathBuf>) -> PyResult<R>,
) -> PyResult<R> {
    let l = LENT
        .with(|l| l.get())
        .ok_or_else(|| OperationFailed::new_err("No Imago session: scripts run inside Imago, or with xms --python"))?;
    // Lent by `lend` for as long as it runs, on this thread, to one caller
    // at a time: nothing here calls back into Python while it holds them.
    unsafe { f(&mut *l.graph, &mut *l.subnets, &mut *l.path) }
}

// VALUES: through JSON, as Python's own `json` reads and writes them

pub(super) fn to_py(py: Python<'_>, v: &serde_json::Value) -> PyResult<Py<PyAny>> {
    Ok(py.import("json")?.call_method1("loads", (v.to_string(),))?.unbind())
}

pub(super) fn from_py(v: &Bound<'_, PyAny>) -> PyResult<serde_json::Value> {
    let text: String = v.py().import("json")?.call_method1("dumps", (v,))?.extract()?;
    serde_json::from_str(&text).map_err(|e| InvalidParm::new_err(e.to_string()))
}

// OPERATORS

/// An operator's name, or an error saying it is gone.
fn node_name(g: &NodeGraphState, id: NodeId) -> PyResult<String> {
    g.nodes
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.name.clone())
        .ok_or_else(|| InvalidNode::new_err("The operator is gone"))
}

/// The operator a path or name names: `/` the scene graph, `/Merge1` or
/// `Merge1` an operator in it.
fn find(g: &NodeGraphState, path: &str) -> PyResult<Option<NodeId>> {
    let p = path.trim();
    if p == "/" || p.is_empty() {
        return Ok(None);
    }
    let name = p.strip_prefix('/').unwrap_or(p);
    if name.contains('/') {
        return Err(InvalidNode::new_err(format!(
            "{path}: operators inside compounds and ICE graphs are not reached from Python yet"
        )));
    }
    g.nodes
        .iter()
        .find(|n| n.name == name)
        .map(|n| Some(n.id))
        .ok_or_else(|| InvalidNode::new_err(format!("No operator named {name}")))
}

/// An operator's type as Python names it: its add menu entry's name
/// (`LoadUSD`, `DomeLight`).
fn type_name(t: &NodeType) -> String {
    match t {
        NodeType::Compound { definition, .. } => definition.clone(),
        t => crate::node_graph::ui::default_name(t),
    }
}

/// A new operator of the add menu's entry `name`: its preset (a Dome Light
/// is the Light operator, Dome).
fn of_type(name: &str) -> PyResult<NodeType> {
    let entries: Vec<NodeType> = crate::node_graph::ui::catalog()
        .into_iter()
        .flat_map(|(_, _, e)| e.into_iter().map(|(t, _)| t))
        .collect();
    if let Some(t) = entries.iter().find(|t| type_name(t) == name) {
        return Ok(t.clone());
    }
    if let Some(t) = entries.iter().find(|t| type_name(t).eq_ignore_ascii_case(name)) {
        return Ok(t.clone());
    }
    // A compound, by its definition's name
    let library = crate::compounds::library();
    if let Ok(found) = library.for_context(name, crate::compounds::Context::Scene) {
        return Ok(crate::node_graph::ui::instance_of(&found.definition));
    }
    let mut near: Vec<String> = entries
        .iter()
        .map(type_name)
        .filter(|n| {
            let (a, b) = (n.to_ascii_lowercase(), name.to_ascii_lowercase());
            a.contains(&b) || b.contains(&a)
        })
        .collect();
    near.dedup();
    let hint = if near.is_empty() {
        String::new()
    } else {
        format!(" (did you mean {}?)", near.join(", "))
    };
    Err(OperationFailed::new_err(format!("No operator type {name}{hint}")))
}

/// An operator of the scene graph, or the scene graph itself.
///
/// Got with `xms.node("/Merge1")`, `xms.nodes()`, or made with
/// `xms.node("/").create_node("Cube")`. Two `Node`s are equal when they are the
/// same operator. An operator deleted (in the window, or by `destroy`) raises
/// `InvalidNode` when used.
///
///     root = xms.node("/")
///     cube = root.create_node("Cube")
///     cube.parm("size").set(2)
///     cube.set_view_flag()
#[pyclass(module = "xms", name = "Node", frozen, eq, hash)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Node {
    id: Option<NodeId>,
}

impl Node {
    pub(super) fn of(id: NodeId) -> Node {
        Node { id: Some(id) }
    }

    fn own(&self) -> PyResult<NodeId> {
        self.id
            .ok_or_else(|| OperationFailed::new_err("The scene graph (/) is not an operator"))
    }

    fn decl(&self, g: &NodeGraphState, name: &str) -> PyResult<(Decl, Option<usize>)> {
        let id = self.own()?;
        let n = g
            .nodes
            .iter()
            .find(|n| n.id == id)
            .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
        let table = parms::table(&n.node_type);
        if let Some(d) = table.iter().find(|d| d.name == name) {
            return Ok((d.clone(), None));
        }
        // One channel of one with several: `translate_x`, `gain_r`
        if let Some((base, ch)) = name.rsplit_once('_') {
            if let Some(d) = table.iter().find(|d| d.name == base) {
                let names = if d.colour { "rgba" } else { "xyzw" };
                if let Some(k) = names.find(ch).filter(|_| ch.len() == 1) {
                    return Ok((d.clone(), Some(k)));
                }
            }
        }
        let names: Vec<String> = table.iter().map(|d| d.name.clone()).collect();
        Err(InvalidParm::new_err(if names.is_empty() {
            format!(
                "{} ({}) has no parameters reached from Python yet",
                n.name,
                type_name(&n.node_type)
            )
        } else {
            format!("{} has no parameter {name}: it has {}", n.name, names.join(", "))
        }))
    }
}

/// A parameter's value as shown: keyed, referenced, set, or its default; at
/// the playhead, or at `frame`.
fn value(g: &NodeGraphState, id: NodeId, d: &Decl, frame: Option<f64>) -> PyResult<serde_json::Value> {
    match frame {
        // At another frame: the graph's time there for the read, as a cook
        // sets it, so a referenced parameter reads its source there too
        Some(f) => g.with_time(g.scene.seconds(f), || value_now(g, id, d, true)),
        None => value_now(g, id, d, false),
    }
}

/// A parameter's value at the graph's time. `moved`: the time is not the
/// playhead's (`with_time`), so it is read from the keys there, not the
/// value Parameters shows.
fn value_now(g: &NodeGraphState, id: NodeId, d: &Decl, moved: bool) -> PyResult<serde_json::Value> {
    let n = g
        .nodes
        .iter()
        .find(|n| n.id == id)
        .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
    let missing = || InvalidParm::new_err(format!("{}: {} has no value", n.name, d.name));
    let shown = || g.shown_at(n, g.node_frame(n));
    match &d.source {
        Source::Path(path) => match moved {
            false => g.shown_value(id, path),
            true if crate::node_graph::links::kept(path) => n.value_at(path),
            true => serde_json::to_value(&*shown())
                .ok()
                .and_then(|v| crate::compounds::get(&v, path).cloned()),
        }
        .ok_or_else(missing),
        Source::Light(attr) => match &*shown() {
            NodeType::Light { light, .. } => light.value(attr).map(|v| parms::value_json(&v)).ok_or_else(missing),
            _ => Err(missing()),
        },
        Source::Renderer(attr) => match &*shown() {
            NodeType::RenderSettings { renderer } => {
                let set = renderer.values.get(attr).cloned();
                set.or_else(|| renderer_default(&renderer.renderer, attr))
                    .map(|v| parms::value_json(&v))
                    .ok_or_else(missing)
            }
            _ => Err(missing()),
        },
        Source::Promoted(name) => match &*shown() {
            t @ NodeType::Compound { values, .. } => values
                .get(name)
                .cloned()
                .or_else(|| promoted(t, name).map(|q| q.default))
                .ok_or_else(missing),
            _ => Err(missing()),
        },
    }
}

/// A compound instance's promoted parameter `name`, from its definition.
fn promoted(t: &NodeType, name: &str) -> Option<crate::compounds::Parameter> {
    crate::node_graph::compound::with_definition(t, |d| d.parameters.iter().find(|q| q.name == name).cloned()).flatten()
}

/// What a promoted parameter is set to: a Choice's value, or one of its
/// labels for it.
pub(super) fn chosen(q: &crate::compounds::Parameter, x: serde_json::Value) -> serde_json::Value {
    match &x {
        serde_json::Value::String(label) => q
            .choices
            .iter()
            .find(|(l, _)| l == label)
            .map_or(x.clone(), |(_, v)| v.clone()),
        _ => x,
    }
}

/// A renderer setting's default, from the renderer's definition.
fn renderer_default(renderer: &str, attr: &str) -> Option<crate::core::properties::Value> {
    crate::core::renderers::definition(renderer)
        .and_then(|def| def.params.iter().find(|p| p.name == attr).map(|p| p.default_value()))
}

/// A parameter's default: what a new operator of its type has.
fn default_of(g: &NodeGraphState, id: NodeId, d: &Decl) -> PyResult<serde_json::Value> {
    let n = g
        .nodes
        .iter()
        .find(|n| n.id == id)
        .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
    let none = || InvalidParm::new_err(format!("{}: {} has no default", n.name, d.name));
    match (&d.source, &n.node_type) {
        (Source::Path(path), t) => {
            let fresh = serde_json::to_value(of_type(&type_name(t))?).map_err(|_| none())?;
            crate::compounds::get(&fresh, path).cloned().ok_or_else(none)
        }
        (Source::Light(attr), NodeType::Light { light, .. }) => {
            let mut fresh = light.clone();
            fresh.values.remove(attr);
            fresh.value(attr).map(|v| parms::value_json(&v)).ok_or_else(none)
        }
        (Source::Renderer(attr), NodeType::RenderSettings { renderer }) => renderer_default(&renderer.renderer, attr)
            .map(|v| parms::value_json(&v))
            .ok_or_else(none),
        (Source::Promoted(name), t) => promoted(t, name).map(|q| q.default).ok_or_else(none),
        _ => Err(none()),
    }
}

/// The numbers keys and references name a parameter by (`translate/0`,
/// `translate/1`…; one for a single number), channel `k`'s alone. `hold`: a
/// light's or render setting's value at its default is first held by the
/// operator, so it has one to key or reference.
fn numbers(g: &mut NodeGraphState, id: NodeId, d: &Decl, k: Option<usize>, hold: bool) -> Vec<String> {
    if hold {
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == id) {
            match (&d.source, &mut n.node_type) {
                (Source::Light(a), NodeType::Light { light, .. }) if !light.values.contains_key(a) => {
                    if let Some(v) = light.value(a) {
                        light.values.insert(a.clone(), v);
                    }
                }
                (Source::Renderer(a), NodeType::RenderSettings { renderer }) if !renderer.values.contains_key(a) => {
                    if let Some(v) = renderer_default(&renderer.renderer, a) {
                        renderer.values.insert(a.clone(), v);
                    }
                }
                (Source::Promoted(a), t @ NodeType::Compound { .. }) => {
                    let default = promoted(t, a).map(|q| q.default);
                    if let (NodeType::Compound { values, .. }, Some(v)) = (t, default) {
                        values.entry(a.clone()).or_insert(v);
                    }
                }
                _ => {}
            }
        }
    }
    let prefix = match &d.source {
        Source::Path(p) => p.to_string(),
        Source::Light(a) => format!("light/values/{a}"),
        Source::Renderer(a) => format!("renderer/values/{a}"),
        Source::Promoted(a) => format!("values/{a}"),
    };
    let under = format!("{prefix}/");
    let all: Vec<String> = g
        .keyable_values(id)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| *p == prefix || p.starts_with(&under))
        .collect();
    match k {
        None => all,
        Some(k) => all.into_iter().nth(k).into_iter().collect(),
    }
}

/// `numbers`, held, or why there are none.
fn numbers_held(g: &mut NodeGraphState, id: NodeId, d: &Decl, k: Option<usize>, what: &str) -> PyResult<Vec<String>> {
    let all = numbers(g, id, d, k, true);
    if all.is_empty() {
        return Err(InvalidParm::new_err(format!(
            "{what} is not a number: it cannot be keyed or referenced"
        )));
    }
    Ok(all)
}

/// A value as numbers, as many as `count`: one number, or a list of them.
fn as_numbers(x: &serde_json::Value, count: usize, what: &str) -> PyResult<Vec<f64>> {
    let wrong = || InvalidParm::new_err(format!("{what} takes {count} number(s), not {x}"));
    let one = |v: &serde_json::Value| v.as_f64().or_else(|| v.as_bool().map(|b| b as u8 as f64));
    match x {
        serde_json::Value::Array(a) if a.len() == count => a.iter().map(|v| one(v).ok_or_else(wrong)).collect(),
        v if count == 1 => one(v).map(|n| vec![n]).ok_or_else(wrong),
        _ => Err(wrong()),
    }
}

/// A parameter set to `x`, kept to the kind it holds.
fn put(g: &mut NodeGraphState, id: NodeId, d: &Decl, x: serde_json::Value) -> PyResult<()> {
    let n = g
        .nodes
        .iter_mut()
        .find(|n| n.id == id)
        .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
    let name = n.name.clone();
    let wrong = |what: &str| InvalidParm::new_err(format!("{name}: {} cannot be {what}", d.name));
    match &d.source {
        Source::Path(path) => {
            if !n.put_value(path, x.clone()) {
                return Err(wrong(&x.to_string()));
            }
        }
        Source::Light(attr) => {
            let NodeType::Light { light, .. } = &mut n.node_type else {
                return Err(wrong("set"));
            };
            let p = light
                .params()
                .into_iter()
                .find(|p| p.name == *attr)
                .ok_or_else(|| wrong("set"))?;
            light.set(attr, crate::core::render::value_of(p.value_type(), &x));
        }
        Source::Renderer(attr) => {
            let NodeType::RenderSettings { renderer } = &mut n.node_type else {
                return Err(wrong("set"));
            };
            let def = crate::core::renderers::definition(&renderer.renderer).ok_or_else(|| wrong("set"))?;
            let p = def
                .params
                .iter()
                .find(|p| p.name == *attr)
                .ok_or_else(|| wrong("set"))?;
            let v = crate::core::render::value_of(p.value_type(), &x);
            if v == p.default_value() {
                renderer.values.remove(attr);
            } else {
                renderer.values.insert(attr.clone(), v);
            }
        }
        Source::Promoted(name) => {
            let q = promoted(&n.node_type, name).ok_or_else(|| wrong("set: its definition is not found"))?;
            let NodeType::Compound { values, .. } = &mut n.node_type else {
                return Err(wrong("set"));
            };
            values.insert(name.clone(), chosen(&q, x));
        }
    }
    // A count of inputs changed: its sockets follow
    g.sync_sockets(id);
    g.mark_dirty();
    Ok(())
}

/// One channel of a value of several, or all of it.
fn channel(v: serde_json::Value, k: Option<usize>, what: &str) -> PyResult<serde_json::Value> {
    match k {
        None => Ok(v),
        Some(k) => v
            .get(k)
            .cloned()
            .ok_or_else(|| InvalidParm::new_err(format!("{what} has no channel {k}"))),
    }
}

#[pymethods]
impl Node {
    /// The operator's name, unique in the scene graph (`Merge1`); empty for the
    /// scene graph. `set_name` renames it.
    ///
    /// Returns:
    ///     str: The name.
    fn name(&self) -> PyResult<String> {
        match self.id {
            None => Ok(String::new()),
            Some(id) => with(|g, _, _| node_name(g, id)),
        }
    }

    /// Rename it. A name another operator has is numbered: `KeyLight`
    /// becomes `KeyLight1`.
    ///
    /// Args:
    ///     name: The new name, one word.
    ///
    /// Raises:
    ///     OperationFailed: The name is empty.
    fn set_name(&self, name: &str) -> PyResult<()> {
        let id = self.own()?;
        with(|g, _, _| {
            let free = g.free_name(name, id);
            if free.is_empty() {
                return Err(OperationFailed::new_err("A name is one word, not empty"));
            }
            let n = g
                .nodes
                .iter_mut()
                .find(|n| n.id == id)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            n.name = free;
            g.mark_dirty();
            Ok(())
        })
    }

    /// The operator's path: `/Merge1`, or `/` for the scene graph.
    fn path(&self) -> PyResult<String> {
        Ok(format!("/{}", self.name()?))
    }

    /// The operator's type, as the add menu names it.
    ///
    /// The type `create_node` takes to make another: `LoadUSD`, `Merge`,
    /// `DomeLight` (one Light operator, of type Dome), `RenderSettings`; a
    /// compound's definition name (`Frame Camera`).
    ///
    /// Returns:
    ///     str: The type.
    fn r#type(&self) -> PyResult<String> {
        match self.id {
            None => Ok(String::new()),
            Some(id) => with(|g, _, _| {
                g.nodes
                    .iter()
                    .find(|n| n.id == id)
                    .map(|n| type_name(&n.node_type))
                    .ok_or_else(|| InvalidNode::new_err("The operator is gone"))
            }),
        }
    }

    fn __repr__(&self) -> PyResult<String> {
        match self.id {
            None => Ok("<xms.Node />".into()),
            Some(_) => Ok(format!("<xms.Node {} ({})>", self.path()?, self.r#type()?)),
        }
    }

    /// The operators in it: the scene graph's, for `xms.node("/")`.
    ///
    /// Returns:
    ///     list[Node]: The operators; empty for an operator.
    fn children(&self) -> PyResult<Vec<Node>> {
        if self.id.is_some() {
            return Ok(vec![]);
        }
        with(|g, _, _| Ok(g.nodes.iter().map(|n| Node::of(n.id)).collect()))
    }

    /// Make an operator in the scene graph.
    ///
    /// Called on the scene graph (`xms.node("/")`). The operator is placed to
    /// the right of the others in the Node Graph. `on_node_created` callbacks
    /// run.
    ///
    /// Args:
    ///     type: The add menu's name for it: `Cube`, `LoadUSD`, `Merge`,
    ///         `DomeLight`, `RenderSettings`, `ICreationEngine`, `Grade`…; or a
    ///         compound's definition name (`xms.compounds()`).
    ///     name: Its name; its type's, numbered (`Cube1`), when None. A name
    ///         taken
    ///         is numbered.
    ///
    /// Returns:
    ///     Node: The new operator.
    ///
    /// Raises:
    ///     OperationFailed: No such type (the message suggests near names), or
    ///         this is not the scene graph.
    #[pyo3(signature = (r#type, name = None))]
    fn create_node(&self, py: Python<'_>, r#type: &str, name: Option<&str>) -> PyResult<Node> {
        if self.id.is_some() {
            return Err(OperationFailed::new_err(
                "Operators are made in the scene graph: xms.node(\"/\").create_node(…)",
            ));
        }
        let mut t = of_type(r#type)?;
        with(|g, subnets, _| {
            // An ICE operator's graph, an ISnippet's, made now (the window
            // makes it the frame after its add menu)
            if let NodeType::Ice { id, name, .. } = &mut t {
                if *id == crate::types::IceGraphId(usize::MAX) {
                    *id = subnets.create_subnet(name.clone());
                } else if *id == crate::ice::NEW_SNIPPET {
                    *id = subnets.create_snippet(name.clone(), crate::ice::SNIPPET);
                }
            }
            let x = g.nodes.iter().map(|n| n.position.x).fold(f32::MIN, f32::max);
            let y = g.nodes.iter().map(|n| n.position.y).fold(f32::MAX, f32::min);
            let at = if x == f32::MIN {
                egui::pos2(200.0, 100.0)
            } else {
                egui::pos2(x + 220.0, y)
            };
            let name = name.map(str::to_string).unwrap_or_else(|| type_name(&t));
            let id = g.add_node(name, t, at);
            // Its callbacks now, not again from the window
            g.created.retain(|c| *c != id);
            Ok(Node::of(id))
        })
        .inspect(|n| created(py, n.id.into_iter().collect()))
    }

    /// What is wired into each of its inputs.
    ///
    /// Returns:
    ///     list[Node | None]: For each input in order, the operator wired there,
    ///         or None.
    fn inputs(&self) -> PyResult<Vec<Option<Node>>> {
        let id = self.own()?;
        with(|g, _, _| {
            let n = g
                .nodes
                .iter()
                .find(|n| n.id == id)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            Ok(n.inputs
                .iter()
                .map(|i| i.connected_output.map(|(src, _)| Node::of(src)))
                .collect())
        })
    }

    /// Its inputs' names, in order (`Scene`, `Mask`; `Input 1`, `Input 2` on a
    /// Merge).
    ///
    /// Returns:
    ///     list[str]: The names.
    fn input_names(&self) -> PyResult<Vec<String>> {
        let id = self.own()?;
        with(|g, _, _| {
            let n = g
                .nodes
                .iter()
                .find(|n| n.id == id)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            Ok(n.inputs.iter().map(|i| i.name.clone()).collect())
        })
    }

    /// The operators its output is wired into.
    ///
    /// Returns:
    ///     list[Node]: Each operator once.
    fn outputs(&self) -> PyResult<Vec<Node>> {
        let id = self.own()?;
        with(|g, _, _| {
            let mut out: Vec<Node> = g
                .connections
                .iter()
                .filter(|c| c.from_node == id)
                .map(|c| Node::of(c.to_node))
                .collect();
            out.dedup();
            Ok(out)
        })
    }

    /// Wire an operator into one of its inputs, or unwire it.
    ///
    /// A Merge grows an input when its last is wired, as in the window.
    ///
    ///     merge.set_input(0, cube)
    ///     grade.set_input("Mask", roto)
    ///     merge.set_input(1, None)        # unwired
    ///
    /// Args:
    ///     input: The input's number (from 0) or name (`"Scene"`).
    ///     node: The operator wired in; None to unwire the input.
    ///     output: Which of `node`'s outputs, from 0.
    ///
    /// Raises:
    ///     OperationFailed: No such input or output, or the operator itself.
    #[pyo3(signature = (input, node, output = 0))]
    fn set_input(&self, input: &Bound<'_, PyAny>, node: Option<PyRef<'_, Node>>, output: usize) -> PyResult<()> {
        let id = self.own()?;
        with(|g, _, _| {
            let n = g
                .nodes
                .iter()
                .find(|n| n.id == id)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            let k = match input.extract::<usize>() {
                Ok(k) => k,
                Err(_) => {
                    let name: String = input.extract()?;
                    n.inputs
                        .iter()
                        .position(|i| i.name == name)
                        .ok_or_else(|| OperationFailed::new_err(format!("{} has no input {name}", n.name)))?
                }
            };
            if k >= n.inputs.len() {
                return Err(OperationFailed::new_err(format!(
                    "{} has {} inputs",
                    n.name,
                    n.inputs.len()
                )));
            }
            match node {
                None => {
                    let gone: Vec<_> = g
                        .connections
                        .iter()
                        .filter(|c| c.to_node == id && c.to_input == k)
                        .map(|c| c.id)
                        .collect();
                    for c in gone {
                        g.remove_connection(c);
                    }
                }
                Some(from) => {
                    let src = from.own()?;
                    let s = g
                        .nodes
                        .iter()
                        .find(|n| n.id == src)
                        .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
                    if output >= s.outputs.len() {
                        return Err(OperationFailed::new_err(format!(
                            "{} has {} outputs",
                            s.name,
                            s.outputs.len()
                        )));
                    }
                    if src == id {
                        return Err(OperationFailed::new_err("An operator does not feed itself"));
                    }
                    g.add_connection(src, output, id, k);
                    g.keep_an_input_free(id);
                    g.sync_sockets(id);
                }
            }
            g.mark_dirty();
            Ok(())
        })
    }

    /// Set the view flag: what the Viewer shows and a headless render cooks.
    ///
    /// Only one operator has it: setting it on one takes it off the other.
    ///
    /// Args:
    ///     on: True to set it, False to take it off.
    #[pyo3(signature = (on = true))]
    fn set_view_flag(&self, on: bool) -> PyResult<()> {
        let id = self.own()?;
        with(|g, _, _| {
            node_name(g, id)?;
            if on {
                g.set_view_flag(id);
            } else if g.view_flag == Some(id) {
                g.view_flag = None;
            }
            g.mark_dirty();
            Ok(())
        })
    }

    /// Whether it has the view flag.
    ///
    /// Returns:
    ///     bool: True when the Viewer shows it.
    fn is_viewed(&self) -> PyResult<bool> {
        let id = self.own()?;
        with(|g, _, _| Ok(g.view_flag == Some(id)))
    }

    /// Bypass the operator: what comes into its first input goes through
    /// unchanged.
    ///
    /// Args:
    ///     on: True to bypass, False to stop.
    #[pyo3(signature = (on = true))]
    fn set_bypass(&self, on: bool) -> PyResult<()> {
        let id = self.own()?;
        with(|g, _, _| {
            let n = g
                .nodes
                .iter_mut()
                .find(|n| n.id == id)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            n.bypassed = on;
            g.mark_dirty();
            Ok(())
        })
    }

    /// Whether it is bypassed.
    ///
    /// Returns:
    ///     bool: True when bypassed.
    fn is_bypassed(&self) -> PyResult<bool> {
        let id = self.own()?;
        with(|g, _, _| {
            g.nodes
                .iter()
                .find(|n| n.id == id)
                .map(|n| n.bypassed)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))
        })
    }

    /// Delete the operator and its wires.
    ///
    /// Its view flag goes to the operator its first input comes from, as in the
    /// window. The `Node` raises `InvalidNode` from then on.
    fn destroy(&self) -> PyResult<()> {
        let id = self.own()?;
        with(|g, _, _| {
            node_name(g, id)?;
            let kept: Vec<NodeId> = g.selected_nodes.iter().copied().filter(|n| *n != id).collect();
            g.selected_nodes = vec![id];
            g.delete_selected();
            g.selected_nodes = kept;
            Ok(())
        })
    }

    /// The names of its parameters reached from Python.
    ///
    /// Each is a declared, stable name (`focal_length`, `translate`), not the
    /// label in Parameters; a compound's are its promoted parameters' names.
    ///
    /// Returns:
    ///     list[str]: The names, in Parameters' order.
    fn parms(&self) -> PyResult<Vec<String>> {
        let id = self.own()?;
        with(|g, _, _| {
            let n = g
                .nodes
                .iter()
                .find(|n| n.id == id)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            Ok(parms::table(&n.node_type).into_iter().map(|d| d.name).collect())
        })
    }

    /// One of its parameters, by name.
    ///
    /// A parameter of several numbers is reached whole (`translate`) or by one
    /// channel: `translate_x`, `translate_y`, `translate_z`; a colour's
    /// `colour_r`, `colour_g`, `colour_b`, `colour_a`.
    ///
    /// Args:
    ///     name: The parameter's name (`parms()` lists them).
    ///
    /// Returns:
    ///     Parm: The parameter.
    ///
    /// Raises:
    ///     InvalidParm: It has no parameter of that name (the message lists
    ///         those it has).
    fn parm(&self, name: &str) -> PyResult<Parm> {
        with(|g, _, _| self.decl(g, name))?;
        Ok(Parm {
            node: self.own()?,
            name: name.into(),
        })
    }

    /// A parameter of several values, as a whole: `parm_tuple("translate")`.
    ///
    /// The same as `parm(name)` for a whole parameter; there for scripts
    /// written
    /// the Houdini way.
    ///
    /// Args:
    ///     name: The parameter's name.
    ///
    /// Returns:
    ///     Parm: The parameter.
    ///
    /// Raises:
    ///     InvalidParm: It has no parameter of that name.
    fn parm_tuple(&self, name: &str) -> PyResult<Parm> {
        let (_, k) = with(|g, _, _| self.decl(g, name))?;
        if k.is_some() {
            return Err(InvalidParm::new_err(format!("{name} is one channel: parm(\"{name}\")")));
        }
        Ok(Parm {
            node: self.own()?,
            name: name.into(),
        })
    }

    /// A parameter's value: `node.parm(name).eval(frame)` in one call.
    ///
    /// Args:
    ///     name: The parameter's name, or one channel's (`translate_x`).
    ///     frame: The frame; the playhead's when None.
    ///
    /// Returns:
    ///     The value: a number, bool or str, or a list for several numbers.
    ///
    /// Raises:
    ///     InvalidParm: No such parameter.
    #[pyo3(signature = (name, frame = None))]
    fn eval_parm(&self, py: Python<'_>, name: &str, frame: Option<f64>) -> PyResult<Py<PyAny>> {
        self.parm(name)?.eval(py, frame)
    }

    /// Its ICE graph, for an ICE operator (`ICreationEngine`) or an `ISnippet`.
    ///
    ///     ice = xms.node("ICreationEngine1").ice_graph()
    ///     scatter = ice.create_node("ScatterOnSurface")
    ///
    /// Returns:
    ///     IceGraph: The graph, its nodes made, set and wired from Python.
    ///
    /// Raises:
    ///     OperationFailed: It is not an ICE operator.
    fn ice_graph(&self) -> PyResult<super::ice::IceGraph> {
        let id = self.own()?;
        with(|g, _, _| {
            let n = g
                .nodes
                .iter()
                .find(|n| n.id == id)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            match n.node_type {
                NodeType::Ice { id: graph, .. } => Ok(super::ice::IceGraph { graph, owner: id }),
                _ => Err(OperationFailed::new_err(format!("{} has no ICE graph", n.name))),
            }
        })
    }

    /// Cook the scene it outputs, at a frame, for reading.
    ///
    /// Cooked as Write USD cooks it (the USD stages it reads are read first),
    /// without moving the playhead; the `Scene` keeps it as it was then.
    ///
    ///     scene = xms.node("Merge1").scene(frame=1001)
    ///     for prim in scene.traverse(type="Mesh"):
    ///         print(prim.path(), prim.bound())
    ///
    /// Args:
    ///     frame: The frame; the playhead's when None.
    ///
    /// Returns:
    ///     Scene: Its primitives.
    ///
    /// Raises:
    ///     OperationFailed: It outputs nothing at that frame, or an image.
    #[pyo3(signature = (frame = None))]
    fn scene(&self, frame: Option<f64>) -> PyResult<super::scene::Scene> {
        super::scene::scene_of(self.own()?, frame)
    }

    /// Cook the image an image operator outputs, at a frame, for reading.
    ///
    ///     img = xms.node("Grade1").image(frame=1001)
    ///     rgba = img.pixels("R", "G", "B", "A")
    ///
    /// Args:
    ///     frame: The frame; the playhead's when None.
    ///
    /// Returns:
    ///     Image: Its pixels.
    ///
    /// Raises:
    ///     OperationFailed: It outputs nothing at that frame, or a scene.
    #[pyo3(signature = (frame = None))]
    fn image(&self, frame: Option<f64>) -> PyResult<super::scene::Image> {
        super::scene::image_of(self.own()?, frame)
    }

    /// Set several parameters at once.
    ///
    ///     cam.set_parms({"focal_length": 50, "f_stop": 2.8,
    ///                    "translate": (0, 1.7, 12)})
    ///
    /// Args:
    ///     values: A dict of parameter names to values, as `Parm.set` takes
    ///         them.
    ///
    /// Raises:
    ///     InvalidParm: A name it does not have, or a value a parameter cannot
    ///         hold. Those before it in the dict are set.
    fn set_parms(&self, values: &Bound<'_, PyDict>) -> PyResult<()> {
        for (k, v) in values.iter() {
            let name: String = k.extract()?;
            self.parm(&name)?.set(&v)?;
        }
        Ok(())
    }

    /// Run the operator: Write USD and Write Image write, Render Command
    /// renders.
    ///
    /// The graph is cooked at each frame, as File > Write does. With `wait`, it
    /// returns when done; without, at once, the `Job` telling how it goes (in
    /// the
    /// window, a long write then does not freeze it).
    ///
    ///     job = xms.node("WriteUSD1").execute(frames=range(1001, 1101))
    ///     print(job.exit_code(), job.log())
    ///
    /// Args:
    ///     frames: Any iterable of frames (`range(1001, 1101)`, `[1001,
    ///         1100]`),
    ///         written as one range from the lowest to the highest; the
    ///         operator's own frames when None.
    ///     wait: True to return when done.
    ///
    /// Returns:
    ///     Job: The run.
    ///
    /// Raises:
    ///     OperationFailed: It is not an operator that runs, or (waiting) the
    ///         run
    ///         failed: its log is in the message.
    #[pyo3(signature = (frames = None, wait = true))]
    fn execute(&self, frames: Option<&Bound<'_, PyAny>>, wait: bool) -> PyResult<Job> {
        let id = self.own()?;
        let range: Option<(i64, i64)> = match frames {
            None => None,
            Some(f) => {
                let list: Vec<i64> = f.try_iter()?.map(|x| x?.extract::<i64>()).collect::<PyResult<_>>()?;
                match (list.iter().min(), list.iter().max()) {
                    (Some(a), Some(b)) => Some((*a, *b)),
                    _ => return Err(OperationFailed::new_err("No frames given")),
                }
            }
        };
        with(|g, subnets, path| execute(g, subnets, path.as_deref(), id, range, wait))
    }
}

/// A Write USD's, Write Image's or Render Command's run, its frames `range`
/// when given (its own after).
fn execute(
    g: &mut NodeGraphState,
    subnets: &IceGraphStore,
    file: Option<&std::path::Path>,
    id: NodeId,
    range: Option<(i64, i64)>,
    wait: bool,
) -> PyResult<Job> {
    use crate::types::WriteFrames;
    let name = node_name(g, id)?;
    let before = g
        .nodes
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.node_type.clone())
        .unwrap();
    // The frames asked for, for this run
    if let Some((a, b)) = range {
        let n = g.nodes.iter_mut().find(|n| n.id == id).unwrap();
        match &mut n.node_type {
            NodeType::WriteUsd { frames, start, end, .. } | NodeType::WriteImage { frames, start, end, .. } => {
                (*frames, *start, *end) = (WriteFrames::Custom, a, b);
            }
            NodeType::RenderCommand { command } => {
                (command.custom_range, command.start, command.end) = (true, a, b);
            }
            _ => {}
        }
    }
    let scene = file
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default().join("untitled.xms"));
    let first = range.map_or(g.scene.start, |r| r.0);
    let result = (|| -> Result<Job, String> {
        match &before {
            NodeType::WriteUsd { .. } => {
                // Every stage read before anything is written, as headless does
                crate::headless::cook(g, subnets, &scene, first)?;
                crate::write_usd(g, subnets, id);
                match crate::usd_write::last(id) {
                    Some(Ok(r)) => Ok(Job::finished(&name, r.notes.join("\n"))),
                    Some(Err(e)) => Err(e),
                    None => Err("nothing written".into()),
                }
            }
            NodeType::WriteImage { .. } => {
                crate::headless::cook(g, subnets, &scene, first)?;
                crate::write_image(g, subnets, id);
                match crate::core::image_ops::last(id) {
                    Some(Ok(done)) => Ok(Job::finished(&name, done)),
                    Some(Err(e)) => Err(e),
                    None => Err("nothing written".into()),
                }
            }
            NodeType::RenderCommand { .. } => {
                crate::headless::cook(g, subnets, &scene, first)?;
                crate::run_command(g, subnets, id);
                let mut job = Job {
                    node: name.clone(),
                    key: Some(id.0),
                    done: false,
                    ok: false,
                    log: String::new(),
                };
                if wait {
                    job.finish()?;
                }
                Ok(job)
            }
            other => Err(format!("a {} is not run", type_name(other))),
        }
    })();
    // Its own frames back
    if range.is_some() {
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == id) {
            n.node_type = before;
        }
    }
    result.map_err(|e| OperationFailed::new_err(format!("{name}: {e}")))
}

/// A write or render run by `Node.execute`.
///
///     job = node.execute(wait=False)
///     ...
///     job.wait()
///     print(job.exit_code(), job.log())
#[pyclass(module = "xms", name = "Job")]
pub struct Job {
    node: String,
    /// A Render Command's run, by its operator's key, until it ends
    key: Option<usize>,
    done: bool,
    ok: bool,
    log: String,
}

impl Job {
    fn finished(node: &str, log: String) -> Job {
        Job {
            node: node.into(),
            key: None,
            done: true,
            ok: true,
            log,
        }
    }

    fn finish(&mut self) -> Result<(), String> {
        if let Some(key) = self.key.filter(|_| !self.done) {
            let r = crate::headless::wait_for(key, &self.node, &|s| println!("{s}"));
            self.done = true;
            self.ok = r.is_ok();
            if let Err(e) = r {
                self.log = e.clone();
                return Err(e);
            }
        }
        Ok(())
    }
}

#[pymethods]
impl Job {
    /// Wait for it to end.
    ///
    /// Raises:
    ///     OperationFailed: It failed: its log is in the message.
    fn wait(&mut self) -> PyResult<()> {
        self.finish()
            .map_err(|e| OperationFailed::new_err(format!("{}: {e}", self.node)))
    }

    /// Whether it has ended.
    fn done(&self) -> bool {
        self.done
    }

    /// How it ended: 0 when it went well, 1 when not; None while it runs.
    fn exit_code(&self) -> Option<i32> {
        self.done.then_some(if self.ok { 0 } else { 1 })
    }

    /// What it has said so far: one line per frame written, and any error.
    fn log(&self) -> String {
        self.log.clone()
    }

    fn __repr__(&self) -> String {
        format!("<xms.Job {} {}>", self.node, if self.done { "done" } else { "running" })
    }
}

// PARAMETERS

/// A parameter of an operator, or one channel of one.
///
/// Got with `node.parm("focal_length")`, `node.parm("translate_x")` or
/// `node.parm_tuple("translate")`. Values are Python numbers, bools and
/// strings; a parameter of several numbers takes and gives a list or tuple; a
/// choice is set by its name.
///
///     t = cam.parm_tuple("translate")
///     t.set((0, 1.7, 12))
///     t.set_keyframe(1001)
///     print(t.eval(frame=1050))
#[pyclass(module = "xms", name = "Parm")]
pub struct Parm {
    node: NodeId,
    name: String,
}

#[pymethods]
impl Parm {
    /// Its name, as `Node.parm` takes it (`focal_length`, `translate_x`).
    fn name(&self) -> String {
        self.name.clone()
    }

    /// Its label in Parameters (`Focal Length`).
    fn label(&self) -> PyResult<String> {
        with(|g, _, _| Ok(Node::of(self.node).decl(g, &self.name)?.0.label))
    }

    /// The operator it belongs to.
    ///
    /// Returns:
    ///     Node: The operator.
    fn node(&self) -> Node {
        Node::of(self.node)
    }

    /// Its value as the operator sees it at a frame.
    ///
    /// Keyed: the curve's value there. Referenced: the value it follows. Else
    /// the
    /// value set, or its default.
    ///
    /// Args:
    ///     frame: The frame; the playhead's when None.
    ///
    /// Returns:
    ///     A number, bool or str; a list for several numbers.
    #[pyo3(signature = (frame = None))]
    fn eval(&self, py: Python<'_>, frame: Option<f64>) -> PyResult<Py<PyAny>> {
        let v = with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            channel(value(g, self.node, &d, frame)?, k, &self.name)
        })?;
        to_py(py, &v)
    }

    /// Set its value.
    ///
    /// As in Parameters: keyed, it is keyed at the playhead with the value;
    /// referenced, the parameter it follows is set.
    ///
    ///     cam.parm("focal_length").set(35)
    ///     cam.parm("translate").set((0, 1.7, 12))
    ///     light.parm("type").set("Dome")
    ///
    /// Args:
    ///     v: A number, bool or str; a tuple or list for several numbers; a
    ///         choice by its name.
    ///
    /// Raises:
    ///     InvalidParm: A value it cannot hold.
    fn set(&self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let x = from_py(v)?;
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let x = match k {
                None => x,
                Some(k) => {
                    let mut all = value(g, self.node, &d, None)?;
                    match all.get_mut(k) {
                        Some(slot) => *slot = x,
                        None => return Err(InvalidParm::new_err(format!("{} has no channel {k}", d.name))),
                    }
                    all
                }
            };
            let own = g.begin_edit(self.node);
            let done = put(g, self.node, &d, x);
            if let Some(own) = own {
                g.end_edit(self.node, own);
            }
            done
        })
    }

    /// Key it at a frame.
    ///
    ///     p.set_keyframe(1001, 0.0)
    ///     p.set_keyframe(1100)            # its value at 1100, keyed
    ///
    /// Every number of a parameter of several is keyed. A light's or render
    /// setting's value at its default is keyed too.
    ///
    /// Args:
    ///     frame: The frame.
    ///     value: The value: a number, or a tuple for several. Its value at
    ///         that
    ///         frame when None.
    ///
    /// Raises:
    ///     InvalidParm: It is not a number (a string, a choice, a path), or
    ///         `value` has the wrong count of numbers.
    ///     OperationFailed: It follows another parameter: `unreference` it
    ///         first.
    #[pyo3(signature = (frame, value = None))]
    fn set_keyframe(&self, frame: f64, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        let x = value.map(from_py).transpose()?;
        let value = self::value;
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let paths = numbers_held(g, self.node, &d, k, &self.name)?;
            if paths.iter().any(|p| g.link_of(self.node, p).is_some()) {
                return Err(OperationFailed::new_err(format!(
                    "{} follows another parameter: unreference it to key it",
                    self.name
                )));
            }
            let x = match x {
                Some(x) => x,
                None => channel(value(g, self.node, &d, Some(frame))?, k, &self.name)?,
            };
            for (p, v) in paths.iter().zip(as_numbers(&x, paths.len(), &self.name)?) {
                g.set_key_value(self.node, p, frame, v);
            }
            g.mark_dirty();
            Ok(())
        })
    }

    /// Its keys, in frame order.
    ///
    /// Returns:
    ///     list[tuple[float, value]]: `(frame, value)` for each frame any of its
    ///         numbers is keyed at; for several numbers the value is a list,
    ///             each
    ///         number at that frame.
    fn keyframes(&self, py: Python<'_>) -> PyResult<Vec<(f64, Py<PyAny>)>> {
        let keys = with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let paths = numbers(g, self.node, &d, k, false);
            let n = g
                .nodes
                .iter()
                .find(|n| n.id == self.node)
                .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
            let mut frames: Vec<f64> = n
                .channels
                .iter()
                .filter(|c| paths.contains(&c.path))
                .flat_map(|c| c.keys.iter().map(|k| k.frame))
                .collect();
            frames.sort_by(f64::total_cmp);
            frames.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            frames
                .into_iter()
                .map(|f| Ok((f, channel(value(g, self.node, &d, Some(f))?, k, &self.name)?)))
                .collect::<PyResult<Vec<_>>>()
        })?;
        keys.into_iter().map(|(f, v)| Ok((f, to_py(py, &v)?))).collect()
    }

    /// Whether any of its numbers is keyed.
    ///
    /// Returns:
    ///     bool: True when keyed.
    fn is_keyed(&self) -> PyResult<bool> {
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let paths = numbers(g, self.node, &d, k, false);
            Ok(g.nodes
                .iter()
                .find(|n| n.id == self.node)
                .is_some_and(|n| n.channels.iter().any(|c| paths.contains(&c.path) && !c.keys.is_empty())))
        })
    }

    /// Delete its keys at a frame, or all of them.
    ///
    /// With none left, it keeps the value it had at the playhead.
    ///
    /// Args:
    ///     frame: The frame whose keys go; all of them when None.
    #[pyo3(signature = (frame = None))]
    fn delete_keyframes(&self, frame: Option<f64>) -> PyResult<()> {
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let paths = numbers(g, self.node, &d, k, false);
            let keys: Vec<(String, f64)> = g
                .nodes
                .iter()
                .find(|n| n.id == self.node)
                .map(|n| {
                    n.channels
                        .iter()
                        .filter(|c| paths.contains(&c.path))
                        .flat_map(|c| c.keys.iter().map(|k| (c.path.clone(), k.frame)))
                        .filter(|(_, f)| frame.is_none_or(|at| (at - f).abs() < 1e-6))
                        .collect()
                })
                .unwrap_or_default();
            for (p, f) in keys {
                g.remove_key(self.node, &p, f);
            }
            g.mark_dirty();
            Ok(())
        })
    }

    /// Make it follow another parameter, as Parameters' Reference does.
    ///
    /// It takes the other's value from then on, at every frame, until
    /// `unreference`. Number by number: a single number follows a single
    /// number,
    /// three follow three (`translate` follows another `translate`).
    ///
    /// Args:
    ///     other: The parameter followed (of this operator or another).
    ///
    /// Raises:
    ///     InvalidParm: Either is not a number, or their counts of numbers
    ///         differ.
    ///     OperationFailed: The reference cannot be made (the message says
    ///         why).
    fn reference(&self, other: PyRef<'_, Parm>) -> PyResult<()> {
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let (od, ok) = Node::of(other.node).decl(g, &other.name)?;
            let mine = numbers_held(g, self.node, &d, k, &self.name)?;
            let theirs = numbers_held(g, other.node, &od, ok, &other.name)?;
            if mine.len() != theirs.len() {
                return Err(InvalidParm::new_err(format!(
                    "{} has {} number(s), {} has {}",
                    self.name,
                    mine.len(),
                    other.name,
                    theirs.len()
                )));
            }
            for (a, b) in mine.iter().zip(&theirs) {
                g.link(self.node, a, other.node, b).map_err(OperationFailed::new_err)?;
            }
            g.mark_dirty();
            Ok(())
        })
    }

    /// Stop following another parameter, keeping the value it had.
    fn unreference(&self) -> PyResult<()> {
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let paths = numbers(g, self.node, &d, k, false);
            if !paths.iter().any(|p| g.link_of(self.node, p).is_some()) {
                return Ok(());
            }
            let had = value(g, self.node, &d, None)?;
            for p in paths {
                g.unlink(self.node, &p);
            }
            put(g, self.node, &d, had)
        })
    }

    /// Whether any of its numbers follows another parameter.
    ///
    /// Returns:
    ///     bool: True when referenced.
    fn is_referenced(&self) -> PyResult<bool> {
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            Ok(numbers(g, self.node, &d, k, false)
                .iter()
                .any(|p| g.link_of(self.node, p).is_some()))
        })
    }

    /// The kind of value it holds.
    ///
    /// Returns:
    ///     str: `bool`, `int`, `float`, `string`, or a tuple's kind and size:
    ///         `float3`, `int2`, `colour3`, `colour4`.
    fn r#type(&self) -> PyResult<String> {
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let v = channel(value(g, self.node, &d, None)?, k, &self.name)?;
            let one = |v: &serde_json::Value| match v {
                serde_json::Value::Bool(_) => "bool",
                serde_json::Value::Number(n) if n.is_f64() => "float",
                serde_json::Value::Number(_) => "int",
                serde_json::Value::String(_) => "string",
                serde_json::Value::Null => "none",
                _ => "dict",
            };
            Ok(match &v {
                serde_json::Value::Array(a) => {
                    let kind = if d.colour {
                        "colour"
                    } else {
                        a.first().map(one).unwrap_or("float")
                    };
                    format!("{kind}{}", a.len())
                }
                v => one(v).to_string(),
            })
        })
    }

    /// Its default: the value a new operator of its type has.
    ///
    /// Returns:
    ///     The default value.
    fn default(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let v = with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            channel(default_of(g, self.node, &d)?, k, &self.name)
        })?;
        to_py(py, &v)
    }

    /// Set it back to its default, its keys and reference gone.
    fn revert_to_default(&self, py: Python<'_>) -> PyResult<()> {
        self.delete_keyframes(None)?;
        self.unreference()?;
        let all = with(|g, _, _| {
            let (d, _) = Node::of(self.node).decl(g, &self.name)?;
            default_of(g, self.node, &d)
        })?;
        let v = with(|g, _, _| {
            let (_, k) = Node::of(self.node).decl(g, &self.name)?;
            channel(all, k, &self.name)
        })?;
        self.set(to_py(py, &v)?.bind(py))
    }

    fn __repr__(&self) -> String {
        format!("<xms.Parm {}>", self.name)
    }
}

// THE MODULE

/// The operator at `path`, or the scene graph itself for `"/"`.
///
/// Args:
///     path: The operator's path (`"/Merge1"`) or its name alone (`"Merge1"`);
///         `"/"` is the scene graph, whose `create_node` makes operators.
///
/// Returns:
///     Node: The operator.
///
/// Raises:
///     InvalidNode: No operator has that path.
#[pyfunction]
fn node(path: &str) -> PyResult<Node> {
    with(|g, _, _| Ok(Node { id: find(g, path)? }))
}

/// The scene graph's operators, in the order they were made.
///
/// Args:
///     type: Only operators of this type (`"LoadUSD"`, `"DomeLight"`), as
///         `Node.type()` names them. All of them when None.
///
/// Returns:
///     list[Node]: The operators.
#[pyfunction]
#[pyo3(signature = (r#type = None))]
fn nodes(r#type: Option<&str>) -> PyResult<Vec<Node>> {
    with(|g, _, _| {
        Ok(g.nodes
            .iter()
            .filter(|n| r#type.is_none_or(|t| type_name(&n.node_type) == t))
            .map(|n| Node::of(n.id))
            .collect())
    })
}

/// The operators selected in the Node Graph.
///
/// Headless, nothing is selected: an empty list.
///
/// Returns:
///     list[Node]: The selected operators, the one shown in Parameters first.
#[pyfunction]
fn selected_nodes() -> PyResult<Vec<Node>> {
    with(|g, _, _| Ok(g.selected_nodes.iter().map(|id| Node::of(*id)).collect()))
}

/// Open a graph file in place of the graph there.
///
/// Its operators, ICE graphs, variables and Script Editor text replace the
/// current graph's; unsaved changes are lost. In the window, it is one step of
/// History.
///
/// Args:
///     path: The `.xms` file.
///
/// Raises:
///     OperationFailed: The file cannot be read.
#[pyfunction]
fn open(path: &str) -> PyResult<()> {
    let file = PathBuf::from(path);
    let file = file
        .canonicalize()
        .map_err(|e| OperationFailed::new_err(format!("{path}: {e}")))?;
    with(|g, subnets, at| {
        let mut graph = NodeGraphState::default();
        let mut trees = IceGraphStore::default();
        crate::graph_io::load(&mut graph, &mut trees, &file)
            .map_err(|e| OperationFailed::new_err(format!("{path}: {e}")))?;
        *g = graph;
        *subnets = trees;
        *at = Some(file);
        Ok(())
    })
}

/// Start a new, empty graph in place of the one there.
///
/// Unsaved changes are lost.
#[pyfunction]
fn new() -> PyResult<()> {
    with(|g, subnets, at| {
        *g = NodeGraphState::default();
        *subnets = IceGraphStore::default();
        *at = None;
        Ok(())
    })
}

/// Save the graph.
///
/// The `on_save` callbacks run first; one of them raising stops the save.
///
/// Args:
///     path: The `.xms` file to save to. None: the file the graph was opened
///         from or last saved to.
///
/// Raises:
///     OperationFailed: The graph has never been saved and no path is given,
///         an `on_save` callback refused, or the file cannot be written.
#[pyfunction]
#[pyo3(signature = (path = None))]
fn save(path: Option<&str>) -> PyResult<()> {
    with(|g, subnets, at| {
        let file = match path {
            Some(p) => PathBuf::from(p),
            None => at
                .clone()
                .ok_or_else(|| OperationFailed::new_err("Never saved: give it a path"))?,
        };
        before_save(&file).map_err(OperationFailed::new_err)?;
        crate::graph_io::save(g, subnets, &file)
            .map_err(|e| OperationFailed::new_err(format!("{}: {e}", file.display())))?;
        *at = Some(file);
        Ok(())
    })
}

/// The file the graph was opened from or last saved to.
///
/// Returns:
///     str | None: Its path; None for a graph never saved.
#[pyfunction]
fn path() -> PyResult<Option<String>> {
    with(|_, _, at| Ok(at.as_ref().map(|p| p.display().to_string())))
}

/// The operator types `create_node` makes.
///
/// The add menu's entries without spaces (`Cube`, `LoadUSD`, `DomeLight`,
/// `Grade`), each once; compounds are listed by `compounds()`.
///
/// Returns:
///     list[str]: The types' names, in the add menu's order.
#[pyfunction]
fn node_types() -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (_, _, entries) in crate::node_graph::ui::catalog() {
        for (t, _) in entries {
            let name = type_name(&t);
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// The compound definitions in the library, by name.
///
/// `create_node` takes these names: `root.create_node("Frame Camera")` places
/// a scene compound, `ice.create_node(name)` an ICE one.
///
/// Args:
///     context: `"scene"` for the scene graph's compounds, `"ice"` for ICE
///         graphs'.
///
/// Returns:
///     list[str]: Their names, sorted.
///
/// Raises:
///     OperationFailed: `context` is neither `"scene"` nor `"ice"`.
#[pyfunction]
#[pyo3(signature = (context = "scene"))]
fn compounds(context: &str) -> PyResult<Vec<String>> {
    let context = match context {
        "scene" => crate::compounds::Context::Scene,
        "ice" => crate::compounds::Context::Ice,
        c => return Err(OperationFailed::new_err(format!("{c:?}: \"scene\" or \"ice\""))),
    };
    let mut names: Vec<String> = crate::compounds::library()
        .of_context(context)
        .into_iter()
        .map(|f| f.definition.name.clone())
        .collect();
    names.sort();
    Ok(names)
}

// TIME AND VARIABLES

/// The playhead's frame.
///
/// Returns:
///     float: The frame (whole unless the playhead is between frames).
#[pyfunction]
fn frame() -> PyResult<f64> {
    with(|g, _, _| Ok(g.frame()))
}

/// Move the playhead to `frame`.
///
/// What is cooked from then on (`eval`, `scene`, `image` without a frame,
/// `execute`) is at that frame. In the window, the Timeline follows.
///
/// Args:
///     frame: The frame.
#[pyfunction]
fn set_frame(frame: f64) -> PyResult<()> {
    with(|g, _, _| {
        g.time = g.scene.seconds(frame);
        Ok(())
    })
}

/// The scene's frame range, as the Timeline and Settings > Scene have it.
///
/// Returns:
///     tuple[int, int]: The first and last frames.
#[pyfunction]
fn frame_range() -> PyResult<(i64, i64)> {
    with(|g, _, _| Ok((g.scene.start, g.scene.end)))
}

/// Set the scene's frame range, and its rate when given.
///
/// Args:
///     start: The first frame.
///     end: The last frame, not before `start`.
///     fps: Frames a second (`24`, `25`, `23.976`; the NTSC rates are kept
///         exact, 24000/1001). The rate is unchanged when None.
///
/// Raises:
///     OperationFailed: `end` is before `start`, or `fps` is not above 0.
#[pyfunction]
#[pyo3(signature = (start, end, fps = None))]
fn set_frame_range(start: i64, end: i64, fps: Option<f64>) -> PyResult<()> {
    if end < start {
        return Err(OperationFailed::new_err(format!("{end} is before {start}")));
    }
    if fps.is_some_and(|f| !(f > 0.0)) {
        return Err(OperationFailed::new_err("The rate is more than 0 frames a second"));
    }
    with(|g, _, _| {
        g.scene.start = start;
        g.scene.end = end;
        if let Some(f) = fps {
            // 23.976 and the like are NTSC's: 24000/1001
            let ntsc = ((f * 1001.0 / 1000.0).round() - f * 1001.0 / 1000.0).abs() < 1e-3 && f.fract() != 0.0;
            (g.scene.fps_num, g.scene.fps_den) = if f.fract() == 0.0 {
                (f as u32, 1)
            } else if ntsc {
                ((f * 1001.0 / 1000.0).round() as u32 * 1000, 1001)
            } else {
                ((f * 1000.0).round() as u32, 1000)
            };
        }
        g.mark_dirty();
        Ok(())
    })
}

/// The scene's rate.
///
/// Returns:
///     float: Frames a second (`23.976…` for 24000/1001).
#[pyfunction]
fn fps() -> PyResult<f64> {
    with(|g, _, _| Ok(g.scene.fps()))
}

/// The global variables as they are at `frame`: the graph's file, the
/// scene's range, its own variables.
fn globals_at(g: &NodeGraphState, path: &Option<PathBuf>, frame: f64) -> crate::core::vars::Globals {
    crate::core::vars::Globals {
        gname: path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        gdir: path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        frame: frame.round() as i64,
        start: g.scene.start,
        end: g.scene.end,
        fps: g.scene.fps(),
        user: g.variables.clone(),
    }
}

/// `f` with the global variables as at `frame`, then as they were.
pub(super) fn at_frame<R>(g: &NodeGraphState, path: &Option<PathBuf>, frame: f64, f: impl FnOnce() -> R) -> R {
    use crate::core::vars;
    let was = vars::globals();
    vars::set_globals(globals_at(g, path, frame));
    let r = f();
    vars::set_globals(was);
    r
}

/// Put the variables into `text`, as a path parameter does.
///
/// Every variable a path parameter knows is put in: `$JOB` and the graph's own
/// (File > Variables), `$GNAME` and `$GDIR` (the graph's file), `$F`, `$F4`
/// (the frame, padded), `$FSTART`, `$FEND`, `$FPS`, and the environment's.
/// Per-operator ones (`$OPNAME`) are not, there being no operator.
///
///     xms.expand("$JOB/render/$SHOT/$GNAME.$F4.exr", frame=1001)
///
/// Args:
///     text: The text, variables written `$NAME` or `${NAME}`.
///     frame: The frame for `$F`; the playhead's when None.
///
/// Returns:
///     str: The text with its variables put in.
#[pyfunction]
#[pyo3(signature = (text, frame = None))]
fn expand(text: &str, frame: Option<f64>) -> PyResult<String> {
    with(|g, _, path| {
        let f = frame.unwrap_or_else(|| g.frame());
        Ok(at_frame(g, path, f, || crate::core::vars::expand(text, &[])))
    })
}

/// The graph's own variables and `$JOB` (File > Variables), as
/// `xms.variables`.
///
/// They are saved with the graph, and every path parameter and `xms.expand`
/// puts them in. `JOB` is the graph's own `$JOB`, before the environment's.
/// `xms.variables["SHOT"]` reads one (`KeyError` when there is none),
/// `xms.variables["SHOT"] = "sh010"` sets one, `"SHOT" in xms.variables`
/// asks whether there is one.
///
///     xms.variables["SHOT"] = "sh010"
///     xms.variables.set("SEQ", "sq01")
///     print(xms.variables.names(), "SHOT" in xms.variables)
#[pyclass(module = "xms", name = "Variables")]
struct Variables;

/// A variable's name: letters, digits and `_`, not starting with a digit.
fn variable_name(name: &str) -> PyResult<&str> {
    let ok = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok {
        Ok(name)
    } else {
        Err(OperationFailed::new_err(format!(
            "{name:?} is not a variable's name: letters, digits and _"
        )))
    }
}

#[pymethods]
impl Variables {
    /// A variable's value.
    ///
    /// Args:
    ///     name: Its name, without `$`.
    ///
    /// Returns:
    ///     str | None: Its value (it can hold other variables: `$JOB/assets`);
    ///         None when there is no such variable.
    fn get(&self, name: &str) -> PyResult<Option<String>> {
        with(|g, _, _| {
            let v = &g.variables;
            Ok(if name == "JOB" {
                (!v.job.is_empty()).then(|| v.job.clone())
            } else {
                v.list.iter().find(|x| x.name == name).map(|x| x.value.clone())
            })
        })
    }

    /// Make a variable, or give it a new value.
    ///
    /// Args:
    ///     name: Its name: letters, digits and `_`, not starting with a digit.
    ///     value: Its value; it can hold other variables (`$JOB/assets`).
    ///
    /// Raises:
    ///     OperationFailed: Not a variable's name.
    fn set(&self, name: &str, value: &str) -> PyResult<()> {
        let name = variable_name(name)?;
        with(|g, _, _| {
            let v = &mut g.variables;
            if name == "JOB" {
                v.job = value.into();
            } else if let Some(x) = v.list.iter_mut().find(|x| x.name == name) {
                x.value = value.into();
            } else {
                v.list.push(crate::core::vars::Variable::new(name, value));
            }
            g.mark_dirty();
            Ok(())
        })
    }

    /// Delete a variable.
    ///
    /// Args:
    ///     name: Its name.
    ///
    /// Returns:
    ///     bool: True when there was one.
    fn remove(&self, name: &str) -> PyResult<bool> {
        with(|g, _, _| {
            let v = &mut g.variables;
            let had = if name == "JOB" {
                !std::mem::take(&mut v.job).is_empty()
            } else {
                let n = v.list.len();
                v.list.retain(|x| x.name != name);
                v.list.len() != n
            };
            if had {
                g.mark_dirty();
            }
            Ok(had)
        })
    }

    /// The variables' names.
    ///
    /// Returns:
    ///     list[str]: `JOB` first when set, then in the order they were made.
    fn names(&self) -> PyResult<Vec<String>> {
        with(|g, _, _| {
            let v = &g.variables;
            Ok((!v.job.is_empty())
                .then(|| "JOB".to_string())
                .into_iter()
                .chain(v.list.iter().map(|x| x.name.clone()))
                .collect())
        })
    }

    /// `xms.variables["SHOT"]`: a variable's value; `KeyError` when there is
    /// none.
    fn __getitem__(&self, name: &str) -> PyResult<String> {
        self.get(name)?
            .ok_or_else(|| pyo3::exceptions::PyKeyError::new_err(name.to_string()))
    }

    /// `xms.variables["SHOT"] = "sh010"`: the same as `set`.
    fn __setitem__(&self, name: &str, value: &str) -> PyResult<()> {
        self.set(name, value)
    }

    /// `"SHOT" in xms.variables`: whether there is such a variable.
    fn __contains__(&self, name: &str) -> PyResult<bool> {
        Ok(self.get(name)?.is_some())
    }

    fn __repr__(&self) -> PyResult<String> {
        Ok(format!("<xms.Variables {}>", self.names()?.join(", ")))
    }
}

/// What `xms.undo_group(label)` gives: a `with` block grouping changes into
/// one step of History.
#[pyclass(module = "xms", name = "UndoGroup")]
pub struct UndoGroup {
    label: String,
}

#[pymethods]
impl UndoGroup {
    fn __enter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    #[pyo3(signature = (*_args))]
    fn __exit__(&self, _args: &Bound<'_, pyo3::types::PyTuple>) -> bool {
        false
    }

    fn __repr__(&self) -> String {
        format!("<xms.UndoGroup {}>", self.label)
    }
}

/// Group changes into one step of History, as a `with` block.
///
///     with xms.undo_group("Light rig"):
///         ...
///
/// In the window, every change a script makes in one run is already one step
/// of History, so this changes nothing yet; it is there so scripts written
/// with it keep working when finer steps come.
///
/// Args:
///     label: The step's name in History.
#[pyfunction]
fn undo_group(label: &str) -> UndoGroup {
    UndoGroup { label: label.into() }
}

#[pymodule]
fn xms(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("OperationFailed", py.get_type::<OperationFailed>())?;
    m.add("InvalidNode", py.get_type::<InvalidNode>())?;
    m.add("InvalidParm", py.get_type::<InvalidParm>())?;
    m.add_class::<Node>()?;
    m.add_class::<Parm>()?;
    m.add_class::<Job>()?;
    m.add_class::<UndoGroup>()?;
    m.add_function(wrap_pyfunction!(node, m)?)?;
    m.add_function(wrap_pyfunction!(nodes, m)?)?;
    m.add_function(wrap_pyfunction!(selected_nodes, m)?)?;
    m.add_function(wrap_pyfunction!(open, m)?)?;
    m.add_function(wrap_pyfunction!(new, m)?)?;
    m.add_function(wrap_pyfunction!(save, m)?)?;
    m.add_function(wrap_pyfunction!(path, m)?)?;
    m.add_function(wrap_pyfunction!(undo_group, m)?)?;
    m.add_class::<Menu>()?;
    m.add_function(wrap_pyfunction!(compounds, m)?)?;
    m.add_function(wrap_pyfunction!(node_types, m)?)?;
    m.add_function(wrap_pyfunction!(frame, m)?)?;
    m.add_function(wrap_pyfunction!(set_frame, m)?)?;
    m.add_function(wrap_pyfunction!(frame_range, m)?)?;
    m.add_function(wrap_pyfunction!(set_frame_range, m)?)?;
    m.add_function(wrap_pyfunction!(fps, m)?)?;
    m.add_function(wrap_pyfunction!(expand, m)?)?;
    m.add_class::<Variables>()?;
    m.add("variables", Variables)?;
    super::scene::register(m)?;
    super::ice::register(m)?;
    m.add_function(wrap_pyfunction!(on_node_created, m)?)?;
    m.add_function(wrap_pyfunction!(on_save, m)?)?;
    m.add_function(wrap_pyfunction!(menu, m)?)?;
    Ok(())
}

// IN THE WINDOW: the Script Editor, startup scripts, callbacks, menus

/// What scripts printed in the window, and their errors: the Script
/// Editor's output.
static LOG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The output so far.
pub fn log() -> String {
    LOG.lock().map(|l| l.clone()).unwrap_or_default()
}

pub fn clear_log() {
    if let Ok(mut l) = LOG.lock() {
        l.clear();
    }
}

pub(super) fn say(s: &str) {
    if let Ok(mut l) = LOG.lock() {
        l.push_str(s);
        // The last megabyte kept
        if l.len() > 1 << 20 {
            let cut = l.len() - (1 << 19);
            let at = (cut..l.len()).find(|k| l.is_char_boundary(*k)).unwrap_or(l.len());
            l.drain(..at);
        }
    }
}

/// `sys.stdout` and `sys.stderr` while a script runs in the window: into
/// the output.
#[pyclass(module = "xms")]
struct Capture;

#[pymethods]
impl Capture {
    fn write(&self, s: &str) -> usize {
        say(s);
        s.chars().count()
    }

    fn flush(&self) {}
}

/// `f` with what Python prints going to the output.
fn captured<R>(py: Python<'_>, f: impl FnOnce() -> R) -> R {
    let sys = py.import("sys").ok();
    let was = sys
        .as_ref()
        .map(|s| (s.getattr("stdout").ok(), s.getattr("stderr").ok()));
    if let Some(sys) = &sys {
        if let Ok(c) = Bound::new(py, Capture) {
            let _ = sys.setattr("stdout", &c);
            let _ = sys.setattr("stderr", &c);
        }
    }
    let r = f();
    if let (Some(sys), Some((out, err))) = (&sys, was) {
        if let Some(out) = out {
            let _ = sys.setattr("stdout", out);
        }
        if let Some(err) = err {
            let _ = sys.setattr("stderr", err);
        }
    }
    r
}

/// The Script Editor's namespace: what one run defines, the next sees.
static EDITOR: std::sync::OnceLock<Py<PyDict>> = std::sync::OnceLock::new();

/// Script `source` run in the window on its graph, in the Script Editor's
/// namespace, its output and errors to the output. Whether it went well.
pub fn run_in(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    path: &mut Option<PathBuf>,
    source: &str,
    file: &str,
) -> bool {
    start();
    lend(graph, subnets, path, || {
        Python::attach(|py| {
            captured(py, || {
                let globals = match EDITOR.get() {
                    Some(g) => g.bind(py).clone(),
                    None => match main_namespace(py) {
                        Ok(g) => {
                            let _ = py.run(c"import xms", Some(&g), None);
                            EDITOR.get_or_init(|| g.clone().unbind());
                            g
                        }
                        Err(e) => {
                            e.print(py);
                            return false;
                        }
                    },
                };
                exit_code(py, exec(py, source, file, &globals)) == 0
            })
        })
    })
}

/// The startup scripts' folders: `~/.xms`, `$JOB/xms`, then each of
/// `XMS_PYTHONPATH`.
fn startup_folders() -> Vec<PathBuf> {
    let mut out = vec![];
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        out.push(PathBuf::from(home).join(".xms"));
    }
    if let Some(job) = std::env::var_os("JOB") {
        out.push(PathBuf::from(job).join("xms"));
    }
    if let Some(more) = std::env::var_os("XMS_PYTHONPATH") {
        out.extend(std::env::split_paths(&more));
    }
    out
}

/// Whether there are startup scripts to run (Python is started only then,
/// or when a script is first run).
pub fn has_startup() -> bool {
    startup_folders().iter().any(|f| f.join("init.py").is_file()) || std::env::var_os("XMS_PYTHONPATH").is_some()
}

/// The startup scripts run, in order: each folder put on `sys.path`, its
/// `init.py` run in a namespace of its own. One that raises is told in the
/// output and the next runs.
pub fn startup(graph: &mut NodeGraphState, subnets: &mut IceGraphStore, path: &mut Option<PathBuf>) {
    start();
    lend(graph, subnets, path, || {
        Python::attach(|py| {
            captured(py, || {
                for folder in startup_folders() {
                    if let Ok(sys_path) = py.import("sys").and_then(|s| s.getattr("path")) {
                        let _ = sys_path.call_method1("append", (folder.display().to_string(),));
                    }
                    let init = folder.join("init.py");
                    let Ok(source) = std::fs::read_to_string(&init) else {
                        continue;
                    };
                    let file = init.display().to_string();
                    say(&format!("# {file}\n"));
                    let r = main_namespace(py).and_then(|g| exec(py, &source, &file, &g));
                    exit_code(py, r);
                }
            })
        })
    })
}

/// `on_node_created`'s callbacks: (the type they are for, or any; the
/// callable).
static CREATED: std::sync::Mutex<Vec<(Option<String>, Py<PyAny>)>> = std::sync::Mutex::new(Vec::new());
/// `on_save`'s callbacks.
static SAVES: std::sync::Mutex<Vec<Py<PyAny>>> = std::sync::Mutex::new(Vec::new());

/// A menu item added by a script.
struct MenuItem {
    menu: String,
    label: String,
    shortcut: Option<String>,
    call: Py<PyAny>,
}

static MENUS: std::sync::Mutex<Vec<MenuItem>> = std::sync::Mutex::new(Vec::new());

/// The callbacks for operators `ids` just made, run (with the graph lent):
/// an error told in the output.
fn created(py: Python<'_>, ids: Vec<NodeId>) {
    let calls: Vec<(Option<String>, Py<PyAny>)> = match CREATED.lock() {
        Ok(c) if !c.is_empty() => c.iter().map(|(t, f)| (t.clone(), f.clone_ref(py))).collect(),
        _ => return,
    };
    for id in ids {
        let Ok(ty) = with(|g, _, _| {
            g.nodes
                .iter()
                .find(|n| n.id == id)
                .map(|n| type_name(&n.node_type))
                .ok_or_else(|| InvalidNode::new_err("gone"))
        }) else {
            continue;
        };
        for (want, f) in &calls {
            if want.as_ref().is_none_or(|w| *w == ty) {
                if let Err(e) = f.call1(py, (Node::of(id),)) {
                    e.print(py);
                }
            }
        }
    }
}

/// Whether any script asked to hear of new operators.
pub fn hears_created() -> bool {
    CREATED.lock().is_ok_and(|c| !c.is_empty())
}

/// Operators `ids`, made in the window, told to `on_node_created`'s
/// callbacks, with the graph lent.
pub fn fire_created(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    path: &mut Option<PathBuf>,
    ids: Vec<NodeId>,
) {
    lend(graph, subnets, path, || {
        Python::attach(|py| captured(py, || created(py, ids)))
    })
}

/// `on_save`'s callbacks, before the graph is saved to `path`: one raising
/// stops the save, its message the reason. They see the path, not the graph.
pub fn before_save(path: &std::path::Path) -> Result<(), String> {
    let has = SAVES.lock().is_ok_and(|s| !s.is_empty());
    if !has {
        return Ok(());
    }
    Python::attach(|py| {
        let calls: Vec<Py<PyAny>> = SAVES
            .lock()
            .map(|s| s.iter().map(|f| f.clone_ref(py)).collect())
            .unwrap_or_default();
        for f in calls {
            if let Err(e) = f.call1(py, (path.display().to_string(),)) {
                let message = e.value(py).to_string();
                return Err(if message.is_empty() { e.to_string() } else { message });
            }
        }
        Ok(())
    })
}

/// The menus scripts added: (menu, label, shortcut), in order.
pub fn menu_items() -> Vec<(String, String, Option<String>)> {
    MENUS
        .lock()
        .map(|m| {
            m.iter()
                .map(|i| (i.menu.clone(), i.label.clone(), i.shortcut.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// Menu item `label` of menu `menu` run, with the graph lent, its output and
/// errors to the output.
pub fn run_menu(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    path: &mut Option<PathBuf>,
    menu: &str,
    label: &str,
) {
    lend(graph, subnets, path, || {
        Python::attach(|py| {
            let call = MENUS.lock().ok().and_then(|m| {
                m.iter()
                    .find(|i| i.menu == menu && i.label == label)
                    .map(|i| i.call.clone_ref(py))
            });
            if let Some(f) = call {
                captured(py, || {
                    if let Err(e) = f.call0(py) {
                        e.print(py);
                    }
                })
            }
        })
    })
}

/// `@xms.on_node_created("LoadUSD")`: the decorator, for that type (or any).
#[pyclass(module = "xms")]
struct OnCreated {
    ty: Option<String>,
}

#[pymethods]
impl OnCreated {
    fn __call__(&self, py: Python<'_>, f: Py<PyAny>) -> Py<PyAny> {
        add_created(py, self.ty.clone(), &f);
        f
    }
}

/// Which function `f` is, to know it again when its script runs again: its
/// file and name. None for a lambda or what has no name.
fn known_as(py: Python<'_>, f: &Py<PyAny>) -> Option<(String, String)> {
    let f = f.bind(py);
    let name: String = f.getattr("__qualname__").ok()?.extract().ok()?;
    let file: String = f
        .getattr("__code__")
        .ok()?
        .getattr("co_filename")
        .ok()?
        .extract()
        .ok()?;
    (!name.contains("<lambda>")).then_some((file, name))
}

/// Callback `f` for operators of `ty` (or any): one of the same file, name
/// and type replaced, so running a script again does not add it twice.
fn add_created(py: Python<'_>, ty: Option<String>, f: &Py<PyAny>) {
    let key = known_as(py, f);
    if let Ok(mut c) = CREATED.lock() {
        if key.is_some() {
            c.retain(|(t, g)| !(*t == ty && known_as(py, g) == key));
        }
        c.push((ty, f.clone_ref(py)));
    }
}

/// Call a function for every operator made from now on, as a decorator.
///
///     @xms.on_node_created
///     def any_made(node): ...
///
///     @xms.on_node_created("LoadUSD")
///     def load_made(node):
///         node.parm("location").set("/root/$OPNAME")
///
/// The function is called with the new `Node`, for operators made from the
/// add menu, the Tools bar, a paste or a script; not for those read from a
/// file. It is replaced when defined again (the same name in the same file),
/// so running a script twice does not call it twice. An error it raises is
/// printed to the Script Editor's output.
///
/// Args:
///     type: Only operators of this type (`"LoadUSD"`); all of them when used
///         bare.
///
/// Returns:
///     The decorator (bare: the function itself).
#[pyfunction]
#[pyo3(signature = (r#type = None))]
fn on_node_created(py: Python<'_>, r#type: Option<&Bound<'_, PyAny>>) -> PyResult<Py<PyAny>> {
    match r#type {
        Some(f) if f.is_callable() => {
            let f = f.clone().unbind();
            add_created(py, None, &f);
            Ok(f)
        }
        Some(t) => Ok(Py::new(py, OnCreated { ty: Some(t.extract()?) })?.into_any()),
        None => Ok(Py::new(py, OnCreated { ty: None })?.into_any()),
    }
}

/// Call a function before the graph is saved, as a decorator.
///
///     @xms.on_save
///     def check_version(path):
///         if "_v" not in path:
///             raise xms.OperationFailed("Save with a version: _v###")
///
/// The function is called with the path the graph is about to be saved to,
/// from the window (File > Save) and from `xms.save`. Raising stops the save,
/// and the message is shown as the reason. It is replaced when defined again
/// (the same name in the same file).
///
/// Args:
///     f: The function, taking the path.
///
/// Returns:
///     The function itself.
#[pyfunction]
fn on_save(py: Python<'_>, f: Py<PyAny>) -> PyResult<Py<PyAny>> {
    let key = known_as(py, &f);
    let mut s = SAVES.lock().map_err(|e| OperationFailed::new_err(e.to_string()))?;
    if key.is_some() {
        s.retain(|g| known_as(py, g) != key);
    }
    s.push(f.clone_ref(py));
    Ok(f)
}

/// A menu of the window's menu bar, from `xms.menu(name)`.
#[pyclass(module = "xms", name = "Menu")]
struct Menu {
    name: String,
}

#[pymethods]
impl Menu {
    /// Add an item to the menu, or replace the item of the same label.
    ///
    ///     xms.menu("Studio").add("Publish Layout", publish_layout,
    ///                            shortcut="Ctrl+Shift+P")
    ///
    /// The function runs with the graph like any script, its output and errors
    /// in
    /// the Script Editor's output. The shortcut works when no field is being
    /// typed
    /// in.
    ///
    /// Args:
    ///     label: The item's label.
    ///     f: The function it calls, taking no arguments.
    ///     shortcut: `Ctrl`, `Shift`, `Alt` and a key joined by `+`
    ///         (`"Ctrl+Shift+P"`, `"Alt+F5"`); `Ctrl` is Cmd on a Mac.
    ///
    /// Raises:
    ///     OperationFailed: `f` is not a function.
    #[pyo3(signature = (label, f, shortcut = None))]
    fn add(&self, py: Python<'_>, label: &str, f: Py<PyAny>, shortcut: Option<&str>) -> PyResult<()> {
        if !f.bind(py).is_callable() {
            return Err(OperationFailed::new_err(format!(
                "{label}: what it calls is not a function"
            )));
        }
        let mut m = MENUS.lock().map_err(|e| OperationFailed::new_err(e.to_string()))?;
        m.retain(|i| !(i.menu == self.name && i.label == label));
        m.push(MenuItem {
            menu: self.name.clone(),
            label: label.into(),
            shortcut: shortcut.map(str::to_string),
            call: f,
        });
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!("<xms.Menu {}>", self.name)
    }
}

/// A menu of the window's menu bar, made when first asked for.
///
/// Scripts' menus come after Help, in the order they were first asked for.
///
///     xms.menu("Studio").add("Publish", publish, shortcut="Ctrl+Shift+P")
///
/// Args:
///     name: The menu's name.
///
/// Returns:
///     Menu: The menu, to `add` items to.
#[pyfunction]
fn menu(name: &str) -> Menu {
    Menu { name: name.into() }
}

/// The Python this Imago runs, `3.13`: the library it was linked with,
/// asked without starting it.
pub fn version() -> String {
    // Py_GetVersion may be called before Python starts
    let v = unsafe { std::ffi::CStr::from_ptr(pyo3::ffi::Py_GetVersion()) };
    let v = v.to_string_lossy();
    let full = v.split_whitespace().next().unwrap_or("");
    full.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// Python started once, with `xms` importable.
fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        pyo3::append_to_inittab!(xms);
        match home() {
            Some(home) => {
                if let Err(e) = start_at(&home) {
                    eprintln!("Python ({}): {e}", home.display());
                }
            }
            None => Python::initialize(),
        }
    });
}

/// The Python Imago ships with: `python/` beside the program, as in the
/// downloads; else the one it was built with (`XMS_PYTHON_HOME`, from
/// build.rs). None: the Python found as any program's (built by hand).
fn home() -> Option<PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|e| Some(e.parent()?.join("python")));
    let built = option_env!("XMS_PYTHON_HOME").map(PathBuf::from);
    // Its standard library: lib/python3.13 (Linux, macOS) or Lib (Windows)
    [beside, built]
        .into_iter()
        .flatten()
        .find(|h| h.join("lib/python3.13/os.py").is_file() || h.join("Lib/os.py").is_file())
}

/// Python started with its standard library in `home`, as PyO3's
/// `Python::initialize` starts it otherwise: no signal handlers of its own,
/// released for `Python::attach`.
fn start_at(home: &std::path::Path) -> Result<(), String> {
    use pyo3::ffi;
    let home = std::ffi::CString::new(home.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let failed = |s: ffi::PyStatus| unsafe {
        (ffi::PyStatus_Exception(s) != 0).then(|| {
            let m = s.err_msg;
            if m.is_null() {
                "could not start".to_string()
            } else {
                std::ffi::CStr::from_ptr(m).to_string_lossy().into_owned()
            }
        })
    };
    // SAFETY: Python not started yet (once, in `start`); the config is set up
    // by Python's own calls and cleared after use.
    unsafe {
        let mut config = std::mem::MaybeUninit::<ffi::PyConfig>::uninit();
        ffi::PyConfig_InitPythonConfig(config.as_mut_ptr());
        let config = config.as_mut_ptr();
        (*config).install_signal_handlers = 0;
        let mut result = match failed(ffi::PyConfig_SetBytesString(
            config,
            &raw mut (*config).home,
            home.as_ptr(),
        )) {
            Some(e) => Err(e),
            None => failed(ffi::Py_InitializeFromConfig(config)).map_or(Ok(()), Err),
        };
        ffi::PyConfig_Clear(config);
        if result.is_ok() {
            ffi::PyEval_SaveThread();
        } else if ffi::Py_IsInitialized() != 0 {
            result = Ok(());
        }
        result
    }
}

/// Script `source` compiled under the name `file` (its tracebacks say it)
/// and run in `globals`.
fn exec(py: Python<'_>, source: &str, file: &str, globals: &Bound<'_, PyDict>) -> PyResult<()> {
    let builtins = py.import("builtins")?;
    if !globals.contains("__builtins__")? {
        globals.set_item("__builtins__", &builtins)?;
    }
    globals.set_item("__file__", file)?;
    let code = builtins.call_method1("compile", (source, file, "exec"))?;
    builtins.call_method1("exec", (code, globals))?;
    Ok(())
}

/// A namespace of its own called `__main__`.
fn main_namespace(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let globals = PyDict::new(py);
    globals.set_item("__name__", "__main__")?;
    Ok(globals)
}

/// A script's end as an exit code: 0 done, `sys.exit(n)`'s n, 1 with an
/// error (its traceback printed).
fn exit_code(py: Python<'_>, r: PyResult<()>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) if e.is_instance_of::<PySystemExit>(py) => match e.value(py).getattr("code").ok() {
            Some(c) if c.is_none() => 0,
            Some(c) => c.extract::<i32>().unwrap_or_else(|_| {
                eprintln!("{c}");
                1
            }),
            None => 0,
        },
        Err(e) => {
            e.print(py);
            1
        }
    }
}

/// Script `source` (called `file` in its errors) run as `__main__`, `argv`
/// its `sys.argv`, on a graph of its own (empty until it opens one): its
/// exit code (an error printed with its traceback: 1; `sys.exit(n)`: n).
fn run(source: &str, file: &str, argv: &[String]) -> i32 {
    start();
    let mut graph = NodeGraphState::default();
    let mut subnets = IceGraphStore::default();
    let mut path: Option<PathBuf> = None;
    lend(&mut graph, &mut subnets, &mut path, || {
        Python::attach(|py| {
            let go = || -> PyResult<()> {
                py.import("sys")?.setattr("argv", PyList::new(py, argv)?)?;
                exec(py, source, file, &main_namespace(py)?)
            };
            exit_code(py, go())
        })
    })
}

/// `xms --python script.py -- args`: the script run, no window. Its exit
/// code.
pub fn run_file(script: &str, args: &[String]) -> i32 {
    match std::fs::read_to_string(script) {
        Ok(source) => {
            let argv: Vec<String> = std::iter::once(script.to_string())
                .chain(args.iter().cloned())
                .collect();
            let code = run(&source, script, &argv);
            crate::image_viewer::clean_up();
            code
        }
        Err(e) => {
            eprintln!("{script}: {e}");
            2
        }
    }
}

/// Script `source` run as `run_file` runs one.
#[cfg(test)]
pub fn run_source(source: &str) -> i32 {
    run(source, "<script>", &["<script>".to_string()])
}

#[cfg(test)]
mod tests {
    use super::run_source;

    /// A script run, its asserts its own: 0 when they hold.
    fn ok(script: &str) {
        let _one = one_at_a_time();
        let tmp = std::env::temp_dir().join(format!("xms-python-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let source = format!("TMP = {:?}\n{script}", tmp.display().to_string());
        let code = run_source(&source);
        forget_callbacks();
        assert_eq!(code, 0, "the script failed (its traceback above)");
    }

    /// Scripts' callbacks and menus are the session's, shared by every run:
    /// tests take turns, each starting with none.
    fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = ONE.lock().unwrap_or_else(|e| e.into_inner());
        forget_callbacks();
        guard
    }

    fn forget_callbacks() {
        super::CREATED.lock().map(|mut c| c.clear()).ok();
        super::SAVES.lock().map(|mut c| c.clear()).ok();
        super::MENUS.lock().map(|mut c| c.clear()).ok();
    }

    /// The window's side: an editor run keeps its namespace, callbacks fire
    /// for operators made by scripts and in the window, `on_save` may stop
    /// a save, menu items run. One test, as these are shared by all runs.
    #[test]
    fn the_window_runs_scripts_callbacks_and_menus() {
        use super::*;
        let _one = one_at_a_time();
        let mut graph = NodeGraphState::default();
        let mut subnets = IceGraphStore::default();
        let mut path = None;
        let mut go = |src: &str| run_in(&mut graph, &mut subnets, &mut path, src, "<test>");
        assert!(go(r#"
made = []
@xms.on_node_created
def any_made(node):
    made.append(node.name())
@xms.on_node_created("Merge")
def merge_made(node):
    made.append("merge " + node.name())
def stop(path):
    if path.endswith("no.xms"):
        raise xms.OperationFailed("not that one")
xms.on_save(stop)
ran = []
xms.menu("Test Tools").add("Note", lambda: ran.append(1), shortcut="Ctrl+Shift+N")
xms.node("/").create_node("Cube")
xms.node("/").create_node("Merge")
print("hello from the editor")
"#));
        // What one run defined, the next sees
        assert!(go("assert made == ['Cube1', 'Merge1', 'merge Merge1'], made"));
        // The same callback defined again replaces the first, not adds to it
        assert!(go(r#"
@xms.on_node_created
def any_made(node):
    made.append(node.name())
xms.node("/").create_node("Cube", "TwiceProbe")
assert made.count("TwiceProbe") == 1, made
"#));
        assert!(log().contains("hello from the editor"));
        // Made in the window: told once a frame
        let id = graph.add_node("Sphere".into(), of_type("Sphere").unwrap(), egui::Pos2::ZERO);
        assert_eq!(graph.created, vec![id]);
        let ids = std::mem::take(&mut graph.created);
        fire_created(&mut graph, &mut subnets, &mut path, ids);
        let mut go = |src: &str| run_in(&mut graph, &mut subnets, &mut path, src, "<test>");
        assert!(go("assert made[-1] == 'Sphere1', made"));
        // A save stopped by a script, its reason told; another let through
        assert_eq!(
            before_save(std::path::Path::new("/tmp/no.xms")),
            Err("not that one".into())
        );
        assert!(before_save(std::path::Path::new("/tmp/yes.xms")).is_ok());
        // A menu item
        assert!(menu_items().contains(&("Test Tools".into(), "Note".into(), Some("Ctrl+Shift+N".into()))));
        run_menu(&mut graph, &mut subnets, &mut path, "Test Tools", "Note");
        let mut go = |src: &str| run_in(&mut graph, &mut subnets, &mut path, src, "<test>");
        assert!(go("assert ran == [1], ran"));
        // An error: false, its traceback in the output
        assert!(!go("raise ValueError('on purpose')"));
        assert!(log().contains("ValueError: on purpose"));
    }

    #[test]
    fn a_graph_is_built_saved_and_opened_again() {
        ok(r#"
import os, xms
root = xms.node("/")
cube = root.create_node("Cube")
move = root.create_node("Transform", "Lift")
merge = root.create_node("Merge")
assert (cube.name(), move.name(), merge.name()) == ("Cube1", "Lift", "Merge1"), (cube.name(), move.name(), merge.name())
assert cube.type() == "Cube" and cube.path() == "/Cube1"
move.set_input(0, cube)
merge.set_input(0, move)
merge.set_input(1, cube)
assert len(merge.input_names()) == 3, merge.input_names()   # one kept free
merge.set_view_flag()
assert merge.is_viewed()
move.parm_tuple("translate").set((1, 2, 3))
move.parm("translate_y").set(5)
cube.set_parms({"size": 2.5, "location": "/box"})
assert move.eval_parm("translate") == [1, 5, 3]
assert xms.node("Merge1").inputs()[0] == move
assert [n.name() for n in xms.nodes(type="Merge")] == ["Merge1"]
other = root.create_node("Merge")
assert other.name() == "Merge2"
other.set_name("Lift")
assert other.name() == "Lift1", other.name()
other.destroy()
try:
    other.name()
    raise SystemExit("a destroyed operator still answers")
except xms.InvalidNode:
    pass
path = os.path.join(TMP, "built.xms")
xms.save(path)
xms.new()
assert xms.nodes() == []
xms.open(path)
assert [n.name() for n in xms.nodes()] == ["Cube1", "Lift", "Merge1"]
assert xms.node("/Lift").eval_parm("translate") == [1, 5, 3]
assert xms.node("Cube1").eval_parm("size") == 2.5
assert xms.node("Merge1").inputs()[1] == xms.node("Cube1")
# The same file (macOS's temporary folder is a link: /var is /private/var).
assert os.path.realpath(xms.path()) == os.path.realpath(path), (xms.path(), path)
"#);
    }

    #[test]
    fn parameters_say_what_they_cannot_be() {
        ok(r#"
import xms
root = xms.node("/")
cam = root.create_node("Camera")
cam.parm("focal_length").set(35)
assert cam.eval_parm("focal_length") == 35
assert cam.parm("focal_length").label() == "Focal Length"
for bad in [lambda: cam.parm("focal"), lambda: cam.parm("focal_length").set("long")]:
    try:
        bad()
        raise SystemExit("no error")
    except xms.InvalidParm as e:
        assert "focal" in str(e)
load = root.create_node("LoadUSD")
load.parm("mode").set("Reference")
assert load.eval_parm("mode") == "Reference"
try:
    load.parm("mode").set("Nonsense")
    raise SystemExit("no error")
except xms.InvalidParm:
    pass
try:
    root.create_node("Merj")
    raise SystemExit("no error")
except xms.OperationFailed:
    pass
try:
    xms.node("Nowhere")
    raise SystemExit("no error")
except xms.InvalidNode:
    pass
"#);
    }

    /// Step 3: keys, references, defaults, values at a frame; the scene's
    /// frames and rate; variables.
    #[test]
    fn parameters_are_keyed_referenced_and_reverted() {
        ok(r#"
import xms
root = xms.node("/")
cam = root.create_node("Camera")
t = cam.parm_tuple("translate")
t.set_keyframe(1, (0, 0, 0))
t.set_keyframe(11, (10, 0, 0))
assert t.is_keyed() and cam.parm("translate_x").is_keyed()
assert [f for f, _ in t.keyframes()] == [1, 11], t.keyframes()
assert t.keyframes()[1][1] == [10, 0, 0], t.keyframes()
assert 0 < t.eval(frame=6)[0] < 10, t.eval(frame=6)
assert cam.eval_parm("translate", frame=11)[0] == 10
# One channel keyed alone
cam.parm("translate_y").set_keyframe(1, 2)
assert cam.parm("translate_y").eval(frame=1) == 2
# Set while keyed: keyed at the playhead with it
xms.set_frame(11)
assert xms.frame() == 11
cam.parm("translate_x").set(20)
assert dict(cam.parm("translate_x").keyframes())[11] == 20, cam.parm("translate_x").keyframes()
t.delete_keyframes(11)
assert [f for f, _ in t.keyframes()] == [1]
t.delete_keyframes()
assert not t.is_keyed()
# A reference follows its source, until unreferenced
cam2 = root.create_node("Camera")
f2 = cam2.parm("focal_length")
f2.reference(cam.parm("focal_length"))
cam.parm("focal_length").set(85)
assert f2.is_referenced() and f2.eval() == 85, f2.eval()
f2.unreference()
assert not f2.is_referenced() and f2.eval() == 85
# A reference to a keyed parameter follows its keys, at any frame
src = cam.parm("focal_length")
src.set_keyframe(1, 20)
src.set_keyframe(11, 40)
f2.reference(src)
assert abs(f2.eval(frame=11) - 40) < 1e-6 and abs(f2.eval(frame=1) - 20) < 1e-6, (f2.eval(frame=1), f2.eval(frame=11))
f2.unreference()
src.delete_keyframes()
try:
    t.reference(cam.parm("focal_length"))
    raise SystemExit("three numbers followed one")
except xms.InvalidParm:
    pass
# Defaults and types
fl = cam.parm("focal_length")
fl.revert_to_default()
assert fl.eval() == fl.default(), (fl.eval(), fl.default())
assert fl.type() == "float" and t.type() == "float3", (fl.type(), t.type())
# A light's setting keyed, from its default
dome = root.create_node("DomeLight")
i = dome.parm("intensity")
i.set_keyframe(1, 1.0)
i.set_keyframe(11, 3.0)
assert abs(i.eval(frame=11) - 3) < 1e-6 and abs(i.eval(frame=1) - 1) < 1e-6
# Frames, rate, variables
xms.set_frame_range(1001, 1100, fps=23.976)
assert xms.frame_range() == (1001, 1100)
assert abs(xms.fps() - 23.976) < 1e-3, xms.fps()
xms.variables.set("SHOT", "sh010")
xms.variables["SEQ"] = "sq01"
assert xms.variables["SHOT"] == "sh010" and "SEQ" in xms.variables
assert xms.variables.names() == ["SHOT", "SEQ"], xms.variables.names()
assert xms.expand("$SEQ/$SHOT.$F4", frame=1001) == "sq01/sh010.1001", xms.expand("$SEQ/$SHOT.$F4", frame=1001)
assert xms.variables.remove("SEQ") and "SEQ" not in xms.variables
"#);
    }

    /// Step 4: an operator's scene and image, as NumPy arrays.
    #[test]
    fn scenes_and_images_are_queried() {
        ok(r#"
import xms, numpy as np
root = xms.node("/")
cube = root.create_node("Cube")
cube.parm("translate").set((1, 2, 3))
scene = cube.scene()
meshes = scene.traverse(type="Mesh")
assert len(meshes) == 1, scene.traverse()
mesh = meshes[0]
# The groups above it are there, parents first
assert scene.traverse()[0].path() == "/" + mesh.path().split("/")[1], scene.traverse()
up = mesh.parent()
assert up is None or mesh.path() in [c.path() for c in up.children()], (mesh.path(), up)
P = mesh.attribute("P")
assert P.dtype == np.float32 and P.shape[1] == 3 and P.shape[0] == mesh.point_count(), P.shape
assert np.allclose(P.mean(axis=0), (1, 2, 3), atol=1e-4), P.mean(axis=0)
lo, hi = mesh.bound()
assert np.allclose((np.array(lo) + np.array(hi)) / 2, (1, 2, 3), atol=1e-4), (lo, hi)
assert "P" in mesh.attribute_names()
assert mesh.world_transform().shape == (4, 4)
assert mesh.purpose() in ("default", "render") and mesh.visible()
scene.write_usd(TMP + "/cube.usda")
assert "def Mesh" in open(TMP + "/cube.usda").read() or "Mesh" in open(TMP + "/cube.usda").read()
try:
    mesh.attribute("nothing")
    raise SystemExit("no such attribute read")
except xms.OperationFailed:
    pass
# An image
c = root.create_node("Constant")
c.set_parms({"colour": (0.25, 0.5, 0.75, 1), "width": 8, "height": 4})
img = c.image()
assert img.size() == (8, 4), img.size()
px = img.pixels("R", "G", "B")
assert px.shape == (4, 8, 3) and px.dtype == np.float32, px.shape
assert np.allclose(px[2, 3], (0.25, 0.5, 0.75)), px[2, 3]
assert img.colour_space() == "ACEScg"
try:
    cube.image()
    raise SystemExit("a scene read as an image")
except xms.OperationFailed:
    pass
"#);
    }

    /// The example scripts Imago ships run, one after another, as a user
    /// would run them on a new graph.
    #[test]
    fn the_examples_run() {
        let all: Vec<String> = crate::script_editor::EXAMPLES
            .iter()
            .map(|(name, text)| format!("print('-- {name}')\nexec(compile({text:?}, {name:?}, 'exec'), {{}})"))
            .collect();
        ok(&format!(
            "{}\nimport xms\nassert abs(xms.node('WitnessCam').parm('focal_length').eval(frame=48) - 50) < 1e-6",
            all.join("\n")
        ));
    }

    /// Every public name of `xms` has a docstring, and is on the reference
    /// page (`reference.py`): a new one cannot go in undocumented.
    #[test]
    fn every_python_name_is_documented() {
        ok(&format!("OUT = None\n{}", include_str!("reference.py")));
    }

    /// The guide's examples run: its sections' code, in order, that needs
    /// nothing but what the guide makes (`docs/python.md`).
    #[test]
    fn the_guide_runs() {
        let guide = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/python.md");
        ok(&format!(
            r#"
import re
RUN = ["A first script", "Parameters", "Keys and references", "Frames and variables",
       "ICE graphs", "Files", "In the window: callbacks and menus", "Errors", "Recipes"]
SKIP = ("xms.open(", "xms.save(", "WriteUSD1", "Scatter1", "LoadImage1", "Grade1", "Merge1\").scene")
text = open({guide:?}, encoding="utf-8").read()
for section in re.split(r"\n## ", text)[1:]:
    title = section.split("\n", 1)[0]
    if title not in RUN:
        continue
    for block in re.findall(r"```python\n(.*?)```", section, re.S):
        if any(s in block for s in SKIP):
            continue
        print("--", title)
        exec(compile(block, title, "exec"), globals())
"#
        ));
    }

    /// Writes `docs/python-reference.md` from the docstrings:
    /// `cargo test --bin xms-imago python_reference -- --ignored`.
    #[test]
    #[ignore]
    fn python_reference() {
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/python-reference.md");
        ok(&format!("OUT = {out:?}\n{}", include_str!("reference.py")));
    }

    /// Step 5: an ICE operator's graph made, set and wired from Python.
    #[test]
    fn ice_graphs_are_built() {
        ok(r#"
import xms
root = xms.node("/")
grid = root.create_node("Grid")
eng = root.create_node("ICreationEngine")
eng.set_input(0, grid)
ice = eng.ice_graph()
assert ice.owner() == eng
names = xms.ice_types()
assert len(names) == len(set(names)), sorted(n for n in names if names.count(n) > 1)
assert "ScatterOnSurface" in names and "Multiply" in names and "GetData" in names, names
# Two entries of one label: the second with its group's name
assert "Tangent" in names and "GeometryTangent" in names, names
assert ice.create_node("GeometryTangent").type() == "GeometryTangent"
rand = ice.create_node("RandomValue")
# Named as the window names it: the menu's label, numbered
assert rand.name() == "Random_Value1" and rand.type() == "RandomValue", (rand.name(), rand.type())
rand.set_parms({"seed": 7})
assert rand.eval_parm("seed") == 7
# An input's value, by its port's name
mult = ice.create_node("Multiply", "twice")
assert mult.name() == "twice"
port = mult.parms()[0]
mult.parm(port).set(2)
assert mult.parm(port).eval() == 2, mult.parm(port).eval()
setter = ice.create_node("SetData")
setter.parm("name").set("Cd")
assert setter.eval_parm("name") == "Cd"
# Wired into the root, which keeps an Execute port free
root_node = ice.root()
before = len(root_node.input_names())
root_node.set_input(0, setter)
assert root_node.inputs()[0] == setter and len(root_node.input_names()) == before + 1
root_node.set_input(0, None)
assert root_node.inputs()[0] is None
try:
    ice.create_node("NoSuchNode")
    raise SystemExit("made a node of no type")
except xms.OperationFailed:
    pass
try:
    root_node.destroy()
    raise SystemExit("the root went")
except xms.OperationFailed:
    pass
mult.destroy()
assert "twice" not in [n.name() for n in ice.nodes()]
assert len(eng.scene()) >= 1
"#);
    }

    /// Step 5: a compound by its definition's name, its promoted
    /// parameters set, keyed and reverted.
    #[test]
    fn compounds_are_made_by_name() {
        ok(r#"
import xms
root = xms.node("/")
assert "Frame Camera" in xms.compounds(), xms.compounds()
fc = root.create_node("Frame Camera")
assert fc.type() == "Frame Camera", fc.type()
assert "padding" in fc.parms(), fc.parms()
pad = fc.parm("padding")
assert abs(pad.eval() - 1.1) < 1e-6, pad.eval()
pad.set(1.5)
assert abs(pad.eval() - 1.5) < 1e-6
pad.set_keyframe(1, 1.2)
pad.set_keyframe(10, 1.8)
assert abs(pad.eval(frame=10) - 1.8) < 1e-6, pad.eval(frame=10)
pad.revert_to_default()
assert not pad.is_keyed() and abs(pad.eval() - 1.1) < 1e-6
"#);
    }

    #[test]
    fn lights_and_render_settings_take_their_definitions_names() {
        ok(r#"
import xms
root = xms.node("/")
dome = root.create_node("DomeLight")
assert dome.type() == "DomeLight", dome.type()
assert "intensity" in dome.parms() and "texture_file" in dome.parms(), dome.parms()
dome.parm("intensity").set(1.5)
assert abs(dome.eval_parm("intensity") - 1.5) < 1e-6
rs = root.create_node("RenderSettings")
assert rs.eval_parm("renderer") == "rray", rs.eval_parm("renderer")
before = rs.eval_parm("samples_per_pixel")
rs.parm("samples_per_pixel").set(before + 7)
assert rs.eval_parm("samples_per_pixel") == before + 7
rs.parm("samples_per_pixel").set(before)
assert rs.eval_parm("samples_per_pixel") == before
"#);
    }

    #[test]
    fn write_usd_writes_when_executed() {
        ok(r#"
import os, xms
root = xms.node("/")
cube = root.create_node("Cube")
w = root.create_node("WriteUSD")
w.set_input(0, cube)
out = os.path.join(TMP, "cube.usda")
w.parm("path").set(out)
job = w.execute(frames=[1])
assert job.done() and job.exit_code() == 0
assert os.path.exists(out)
assert "Cube" in open(out).read() or "cube" in open(out).read()
"#);
    }

    #[test]
    fn a_script_s_exit_code_is_the_run_s() {
        assert_eq!(run_source("import sys\nsys.exit(3)"), 3);
        assert_eq!(run_source("raise ValueError('no')"), 1);
        assert_eq!(run_source("import sys\nsys.exit()"), 0);
    }
}
