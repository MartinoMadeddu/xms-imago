//! ICE graphs from Python: an ICE operator's graph (`node.ice_graph()`), its
//! nodes made by the ICE add menu's names, wired, and set. A node's
//! parameters are its settings (`parms::ice_table`), its inputs' values by
//! their ports' names (`count`, `b`), and a compound's promoted parameters.

use pyo3::prelude::*;

use super::api::{from_py, to_py, with, InvalidNode, InvalidParm, Node, OperationFailed};
use super::parms::{self, Source};
use crate::ice::IceGraph as Graph;
use crate::types::{IceGraphId, IceGraphNodeType, NodeId};

/// A label as a Python name: each word capitalised, spaces taken out
/// (Scatter on Surface: `ScatterOnSurface`).
fn python_name(label: &str) -> String {
    label
        .split_whitespace()
        .flat_map(|w| {
            let mut c = w.chars().filter(|c| c.is_alphanumeric());
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>())
        })
        .collect()
}

/// An ICE node type's Python name: its add menu entry's (`GetData`); a
/// compound's, its definition's.
fn type_name(t: &IceGraphNodeType) -> String {
    match t {
        IceGraphNodeType::Compound { definition, .. } => definition.clone(),
        t => python_name(&crate::ice::ui::menu_label(t)),
    }
}

/// The ICE add menu's entries by Python name: `GetData`, `Tangent`,
/// `ScatterOnSurface`; compounds by their definitions' names.
fn entries() -> Vec<(String, IceGraphNodeType)> {
    let mut out: Vec<(String, IceGraphNodeType)> = vec![];
    for (label, t) in crate::ice::ui::types() {
        let name = match &t {
            IceGraphNodeType::Compound { definition, .. } => definition.clone(),
            _ => python_name(&label),
        };
        // An entry in two of the menu's groups, once
        if !out.iter().any(|(n, _)| *n == name) {
            out.push((name, t));
        }
    }
    out
}

/// A new node of the ICE add menu's entry `name`.
fn of_type(name: &str) -> PyResult<IceGraphNodeType> {
    let all = entries();
    if let Some((_, t)) = all
        .iter()
        .find(|(n, _)| n == name)
        .or_else(|| all.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)))
    {
        return Ok(t.clone());
    }
    let low = name.to_ascii_lowercase();
    let mut near: Vec<String> = all
        .into_iter()
        .map(|(n, _)| n)
        .filter(|n| {
            let n = n.to_ascii_lowercase();
            n.contains(&low) || low.contains(&n)
        })
        .collect();
    near.dedup();
    let hint = if near.is_empty() {
        " (xms.ice_types() lists them)".to_string()
    } else {
        format!(" (did you mean {}?)", near.join(", "))
    };
    Err(OperationFailed::new_err(format!("No ICE node type {name}{hint}")))
}

/// The ICE nodes `create_node` makes, by name.
#[pyfunction]
fn ice_types() -> Vec<String> {
    entries().into_iter().map(|(n, _)| n).collect()
}

/// `f` with ICE graph `id` (and the scene graph, to tell its operator it
/// changed).
fn with_graph<R>(id: IceGraphId, f: impl FnOnce(&mut Graph) -> PyResult<R>) -> PyResult<R> {
    with(|g, subnets, _| {
        let graph = subnets
            .get_mut(id)
            .ok_or_else(|| InvalidNode::new_err("The ICE graph is gone"))?;
        let before = graph.content_hash();
        let r = f(graph);
        if graph.content_hash() != before {
            g.mark_dirty();
        }
        r
    })
}

fn node_of(graph: &Graph, id: NodeId) -> PyResult<&crate::ice::IceGraphNode> {
    graph
        .nodes
        .iter()
        .find(|n| n.id == id)
        .ok_or_else(|| InvalidNode::new_err("The ICE node is gone"))
}

/// A port's Python name: `Count` → `count`, `Up Vector` → `up_vector`.
fn port_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
}

/// An ICE value as Python sees it: `{"Float": 2.0}` is `2.0`. The kind it
/// was, kept to set it back.
fn untag(v: serde_json::Value) -> (Option<String>, serde_json::Value) {
    match v {
        serde_json::Value::Object(m) if m.len() == 1 && m.keys().all(|k| k.starts_with(char::is_uppercase)) => {
            let (k, v) = m.into_iter().next().expect("one");
            (Some(k), v)
        }
        v => (None, v),
    }
}

/// `x` shaped as `old` is: a whole number where it held one (`3.0` for a
/// seed), the kind it was tagged with.
fn like(old: &serde_json::Value, x: serde_json::Value) -> serde_json::Value {
    use serde_json::Value as J;
    let (tag, inner) = untag(old.clone());
    let x = match (&inner, x) {
        (J::Number(o), J::Number(n)) if (o.is_i64() || o.is_u64()) && n.as_f64().is_some_and(|f| f.fract() == 0.0) => {
            J::from(n.as_f64().unwrap_or_default() as i64)
        }
        (J::Array(o), J::Array(a)) if o.len() == a.len() => {
            J::Array(o.iter().zip(a).map(|(o, x)| like(o, x)).collect())
        }
        (_, x) => x,
    };
    match tag {
        Some(t) => serde_json::json!({ t: x }),
        None => x,
    }
}

/// Where a parameter of an ICE node is kept.
enum Place {
    /// A setting, at a path of its type.
    Setting(&'static str),
    /// A compound's promoted parameter.
    Promoted(String),
    /// Input `k`'s value.
    Input(usize),
}

/// Parameter `name` of node `n`: a setting, a promoted parameter, or an
/// input's value.
fn place(n: &crate::ice::IceGraphNode, name: &str) -> PyResult<Place> {
    let table = parms::ice_table(&n.node_type);
    if let Some(d) = table.iter().find(|d| d.name == name) {
        return Ok(match &d.source {
            Source::Path(p) => Place::Setting(p),
            Source::Promoted(q) => Place::Promoted(q.clone()),
            _ => unreachable!("ICE settings are paths or promoted"),
        });
    }
    if let Some(k) = n
        .inputs
        .iter()
        .position(|i| i.value.is_some() && port_name(&i.name) == name)
    {
        return Ok(Place::Input(k));
    }
    Err(InvalidParm::new_err(format!(
        "{} has no parameter {name}: it has {}",
        n.name,
        names(n).join(", ")
    )))
}

/// Its parameters' names: settings, then inputs' values.
fn names(n: &crate::ice::IceGraphNode) -> Vec<String> {
    let mut out: Vec<String> = parms::ice_table(&n.node_type).into_iter().map(|d| d.name).collect();
    for i in n.inputs.iter().filter(|i| i.value.is_some()) {
        let name = port_name(&i.name);
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

fn get(n: &crate::ice::IceGraphNode, name: &str) -> PyResult<serde_json::Value> {
    let none = || InvalidParm::new_err(format!("{}: {name} has no value", n.name));
    Ok(match place(n, name)? {
        Place::Setting(path) => {
            let v = serde_json::to_value(&n.node_type).map_err(|_| none())?;
            let v = crate::compounds::get(&v, path).cloned().ok_or_else(none)?;
            untag(v).1
        }
        Place::Promoted(q) => match &n.node_type {
            IceGraphNodeType::Compound { values, .. } => match values.get(&q) {
                Some(v) => v.clone(),
                None => crate::ice::compound::definition(&n.node_type)
                    .ok()
                    .and_then(|d| d.parameters.iter().find(|p| p.name == q).map(|p| p.default.clone()))
                    .ok_or_else(none)?,
            },
            _ => return Err(none()),
        },
        Place::Input(k) => {
            let v = n.inputs[k].value.as_ref().ok_or_else(none)?;
            untag(serde_json::to_value(v).map_err(|_| none())?).1
        }
    })
}

fn put(graph: &mut Graph, id: NodeId, name: &str, x: serde_json::Value) -> PyResult<()> {
    let n = graph
        .nodes
        .iter_mut()
        .find(|n| n.id == id)
        .ok_or_else(|| InvalidNode::new_err("The ICE node is gone"))?;
    let wrong = |e: &dyn std::fmt::Display| InvalidParm::new_err(format!("{}: {name} cannot be that ({e})", n.name));
    match place(n, name)? {
        Place::Setting(path) => {
            let mut v = serde_json::to_value(&n.node_type).map_err(|e| wrong(&e))?;
            let old = crate::compounds::get(&v, path).cloned().unwrap_or_default();
            if !crate::compounds::put(&mut v, path, like(&old, x)) {
                return Err(wrong(&"no such setting"));
            }
            n.node_type = serde_json::from_value(v).map_err(|e| wrong(&e))?;
            // Its ports follow what it now is (a snippet's text, an attribute)
            graph.resync_sockets(id);
        }
        Place::Promoted(q) => {
            let def = crate::ice::compound::definition(&n.node_type).map_err(|e| wrong(&e))?;
            let x = def
                .parameters
                .iter()
                .find(|p| p.name == q)
                .map_or(x.clone(), |p| super::api::chosen(p, x.clone()));
            if let IceGraphNodeType::Compound { values, .. } = &mut n.node_type {
                values.insert(q, x);
            }
        }
        Place::Input(k) => {
            let old = n.inputs[k]
                .value
                .as_ref()
                .and_then(|v| serde_json::to_value(v).ok())
                .unwrap_or_default();
            let v = serde_json::from_value(like(&old, x)).map_err(|e| wrong(&e))?;
            n.inputs[k].value = Some(v);
        }
    }
    Ok(())
}

/// A port by number or by name (`"Points"`, or its Python name `points`).
fn port(names: &[String], which: &Bound<'_, PyAny>, what: &str) -> PyResult<usize> {
    if let Ok(k) = which.extract::<usize>() {
        return (k < names.len())
            .then_some(k)
            .ok_or_else(|| OperationFailed::new_err(format!("No {what} {k}: it has {}", names.len())));
    }
    let name: String = which.extract()?;
    names
        .iter()
        .position(|n| *n == name || port_name(n) == name)
        .ok_or_else(|| OperationFailed::new_err(format!("No {what} {name}: it has {}", names.join(", "))))
}

/// An ICE operator's graph.
#[pyclass(module = "xms", name = "IceGraph", frozen)]
pub struct IceGraph {
    pub(super) graph: IceGraphId,
    /// The ICE operator it is the graph of.
    pub(super) owner: NodeId,
}

impl IceGraph {
    fn node(&self, id: NodeId) -> IceNode {
        IceNode {
            graph: self.graph,
            owner: self.owner,
            id,
        }
    }
}

#[pymethods]
impl IceGraph {
    /// The ICE operator it belongs to.
    fn owner(&self) -> Node {
        Node::of(self.owner)
    }

    /// Its nodes, the root (Execution Ports) among them.
    fn nodes(&self) -> PyResult<Vec<IceNode>> {
        with_graph(self.graph, |g| Ok(g.nodes.iter().map(|n| self.node(n.id)).collect()))
    }

    /// The node called `name`.
    #[pyo3(name = "node")]
    fn node_named(&self, name: &str) -> PyResult<IceNode> {
        with_graph(self.graph, |g| {
            g.nodes
                .iter()
                .find(|n| n.name == name)
                .map(|n| self.node(n.id))
                .ok_or_else(|| InvalidNode::new_err(format!("No ICE node {name}")))
        })
    }

    /// Its root, Execution Ports: what is wired into it is what the graph
    /// does.
    fn root(&self) -> PyResult<IceNode> {
        with_graph(self.graph, |g| {
            g.root()
                .map(|id| self.node(id))
                .ok_or_else(|| InvalidNode::new_err("The ICE graph has no root"))
        })
    }

    /// A new node of the ICE add menu's entry `type` (`ScatterOnSurface`,
    /// `Multiply`, `GetData`; `xms.ice_types()`) or of a compound by its
    /// definition's name, called `name` (else its type's, numbered).
    #[pyo3(signature = (r#type, name = None))]
    fn create_node(&self, r#type: &str, name: Option<&str>) -> PyResult<IceNode> {
        let t = of_type(r#type)?;
        with_graph(self.graph, |g| {
            let x = g.nodes.iter().map(|n| n.position.x).fold(f32::MIN, f32::max);
            let at = if x == f32::MIN {
                egui::pos2(100.0, 100.0)
            } else {
                egui::pos2(x + 200.0, 100.0)
            };
            let default = match &t {
                IceGraphNodeType::Compound { definition, .. } => definition.clone(),
                t => crate::types::subnet_node_label(t).to_string(),
            };
            let id = g.add_node(name.map_or(default, str::to_string), t, at);
            Ok(self.node(id))
        })
    }

    fn __repr__(&self) -> PyResult<String> {
        with_graph(self.graph, |g| Ok(format!("<xms.IceGraph {}>", g.name)))
    }
}

/// A node of an ICE graph.
#[pyclass(module = "xms", name = "IceNode", frozen, eq, hash)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct IceNode {
    graph: IceGraphId,
    owner: NodeId,
    id: NodeId,
}

#[pymethods]
impl IceNode {
    #[getter]
    fn name(&self) -> PyResult<String> {
        with_graph(self.graph, |g| Ok(node_of(g, self.id)?.name.clone()))
    }

    /// Renamed: kept to letters, digits and `_`, and its graph's alone.
    fn set_name(&self, name: &str) -> PyResult<()> {
        with_graph(self.graph, |g| {
            let name = crate::node_graph::node_name(name);
            if g.nodes.iter().any(|n| n.name == name && n.id != self.id) {
                return Err(OperationFailed::new_err(format!("Another ICE node is called {name}")));
            }
            g.nodes
                .iter_mut()
                .find(|n| n.id == self.id)
                .ok_or_else(|| InvalidNode::new_err("The ICE node is gone"))?
                .name = name;
            Ok(())
        })
    }

    /// Its type's Python name, as `create_node` takes it.
    fn r#type(&self) -> PyResult<String> {
        with_graph(self.graph, |g| Ok(type_name(&node_of(g, self.id)?.node_type)))
    }

    /// The graph it is in.
    fn graph(&self) -> IceGraph {
        IceGraph {
            graph: self.graph,
            owner: self.owner,
        }
    }

    /// Its inputs' names (`Points`, `Execute 1`).
    fn input_names(&self) -> PyResult<Vec<String>> {
        with_graph(self.graph, |g| {
            Ok(node_of(g, self.id)?.inputs.iter().map(|i| i.name.clone()).collect())
        })
    }

    /// Its outputs' names.
    fn output_names(&self) -> PyResult<Vec<String>> {
        with_graph(self.graph, |g| {
            Ok(node_of(g, self.id)?.outputs.iter().map(|o| o.name.clone()).collect())
        })
    }

    /// What is wired into each input: the node, or None.
    fn inputs(&self) -> PyResult<Vec<Option<IceNode>>> {
        with_graph(self.graph, |g| {
            Ok(node_of(g, self.id)?
                .inputs
                .iter()
                .map(|i| {
                    i.connected_output.map(|(id, _)| IceNode {
                        graph: self.graph,
                        owner: self.owner,
                        id,
                    })
                })
                .collect())
        })
    }

    /// Input `input` (a number or a name) wired from `node`'s output
    /// `output` (a number or a name); `node` None: unwired. The root keeps
    /// one Execute port free, as the window's.
    #[pyo3(signature = (input, node, output = None))]
    fn set_input(
        &self,
        input: &Bound<'_, PyAny>,
        node: Option<PyRef<'_, IceNode>>,
        output: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        if node.as_ref().is_some_and(|n| n.graph != self.graph) {
            return Err(OperationFailed::new_err(
                "Nodes of another ICE graph cannot be wired in",
            ));
        }
        let from = node.map(|n| n.id);
        with_graph(self.graph, |g| {
            let ins: Vec<String> = node_of(g, self.id)?.inputs.iter().map(|i| i.name.clone()).collect();
            let k = port(&ins, input, "input")?;
            match from {
                None => {
                    let wired: Vec<_> = g
                        .connections
                        .iter()
                        .filter(|c| c.to_node == self.id && c.to_input == k)
                        .map(|c| c.id)
                        .collect();
                    for c in wired {
                        g.remove_connection(c);
                    }
                }
                Some(from) => {
                    let outs: Vec<String> = node_of(g, from)?.outputs.iter().map(|o| o.name.clone()).collect();
                    let o = match output {
                        Some(o) => port(&outs, o, "output")?,
                        None if outs.is_empty() => {
                            return Err(OperationFailed::new_err("That node has no output"));
                        }
                        None => 0,
                    };
                    if from == self.id {
                        return Err(OperationFailed::new_err("A node cannot be wired into itself"));
                    }
                    g.add_connection(from, o, self.id, k);
                }
            }
            Ok(())
        })
    }

    /// Its parameters' names: settings (`seed`, `name`), its inputs' values
    /// by their ports' names (`count`, `b`), a compound's promoted ones.
    fn parms(&self) -> PyResult<Vec<String>> {
        with_graph(self.graph, |g| Ok(names(node_of(g, self.id)?)))
    }

    fn parm(&self, name: &str) -> PyResult<IceParm> {
        with_graph(self.graph, |g| place(node_of(g, self.id)?, name).map(|_| ()))?;
        Ok(IceParm {
            node: *self,
            name: name.into(),
        })
    }

    fn eval_parm(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        let v = with_graph(self.graph, |g| get(node_of(g, self.id)?, name))?;
        to_py(py, &v)
    }

    /// Several parameters set at once: `{"seed": 3, "count": 20000}`.
    fn set_parms(&self, values: &Bound<'_, pyo3::types::PyDict>) -> PyResult<()> {
        let mut all = vec![];
        for (k, v) in values.iter() {
            all.push((k.extract::<String>()?, from_py(&v)?));
        }
        with_graph(self.graph, |g| {
            for (k, v) in all {
                put(g, self.id, &k, v)?;
            }
            Ok(())
        })
    }

    /// Taken out with its wires. The root stays.
    fn destroy(&self) -> PyResult<()> {
        with_graph(self.graph, |g| {
            if g.root() == Some(self.id) {
                return Err(OperationFailed::new_err("The root stays: every ICE graph has one"));
            }
            node_of(g, self.id)?;
            g.remove_node(self.id);
            Ok(())
        })
    }

    fn __repr__(&self) -> PyResult<String> {
        with_graph(self.graph, |g| {
            let n = node_of(g, self.id)?;
            Ok(format!("<xms.IceNode {} ({})>", n.name, type_name(&n.node_type)))
        })
    }
}

/// A parameter of an ICE node.
#[pyclass(module = "xms", name = "IceParm", frozen)]
pub struct IceParm {
    node: IceNode,
    name: String,
}

#[pymethods]
impl IceParm {
    #[getter]
    fn name(&self) -> String {
        self.name.clone()
    }

    fn node(&self) -> IceNode {
        self.node
    }

    fn eval(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.node.eval_parm(py, &self.name)
    }

    /// Set (a number, a tuple for a vector, a name for a choice).
    fn set(&self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let x = from_py(v)?;
        with_graph(self.node.graph, |g| put(g, self.node.id, &self.name, x))
    }

    fn __repr__(&self) -> String {
        format!("<xms.IceParm {}>", self.name)
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<IceGraph>()?;
    m.add_class::<IceNode>()?;
    m.add_class::<IceParm>()?;
    m.add_function(wrap_pyfunction!(ice_types, m)?)?;
    Ok(())
}
