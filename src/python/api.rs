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
    "Something asked of Imago could not be done."
);
pyo3::create_exception!(
    xms,
    InvalidNode,
    PyException,
    "An operator that is not there (any more)."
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
fn with<R>(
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

fn to_py(py: Python<'_>, v: &serde_json::Value) -> PyResult<Py<PyAny>> {
    Ok(py.import("json")?.call_method1("loads", (v.to_string(),))?.unbind())
}

fn from_py(v: &Bound<'_, PyAny>) -> PyResult<serde_json::Value> {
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
    crate::node_graph::ui::default_name(t)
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

/// An operator of the scene graph, or (`id` none) the scene graph itself.
#[pyclass(module = "xms", name = "Node", frozen, eq, hash)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Node {
    id: Option<NodeId>,
}

impl Node {
    fn of(id: NodeId) -> Node {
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

/// A parameter's value as shown: keyed at the playhead, referenced, set, or
/// its default.
fn value(g: &NodeGraphState, id: NodeId, d: &Decl) -> PyResult<serde_json::Value> {
    let n = g
        .nodes
        .iter()
        .find(|n| n.id == id)
        .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
    let missing = || InvalidParm::new_err(format!("{}: {} has no value", n.name, d.name));
    match &d.source {
        Source::Path(path) => g.shown_value(id, path).ok_or_else(missing),
        Source::Light(attr) => match &n.node_type {
            NodeType::Light { light, .. } => light.value(attr).map(|v| parms::value_json(&v)).ok_or_else(missing),
            _ => Err(missing()),
        },
        Source::Renderer(attr) => match &n.node_type {
            NodeType::RenderSettings { renderer } => {
                let set = renderer.values.get(attr).cloned();
                let default = crate::core::renderers::definition(&renderer.renderer)
                    .and_then(|def| def.params.iter().find(|p| p.name == *attr).map(|p| p.default_value()));
                set.or(default).map(|v| parms::value_json(&v)).ok_or_else(missing)
            }
            _ => Err(missing()),
        },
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
    /// Its name: unique in its graph. Set, another's name is numbered.
    #[getter]
    fn name(&self) -> PyResult<String> {
        match self.id {
            None => Ok(String::new()),
            Some(id) => with(|g, _, _| node_name(g, id)),
        }
    }

    #[setter]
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

    /// `/` for the scene graph, `/Merge1` for an operator in it.
    #[getter]
    fn path(&self) -> PyResult<String> {
        Ok(format!("/{}", self.name()?))
    }

    /// Its type, as the add menu names it (`LoadUSD`, `DomeLight`); `""`
    /// for the scene graph.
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

    /// The scene graph's operators (of the scene graph only).
    fn children(&self) -> PyResult<Vec<Node>> {
        if self.id.is_some() {
            return Ok(vec![]);
        }
        with(|g, _, _| Ok(g.nodes.iter().map(|n| Node::of(n.id)).collect()))
    }

    /// A new operator of type `type` (the add menu's name: `LoadUSD`,
    /// `Merge`, `DomeLight`), named `name` or numbered (`Merge2`), right of
    /// those there. Made in the scene graph.
    #[pyo3(signature = (r#type, name = None))]
    fn create_node(&self, py: Python<'_>, r#type: &str, name: Option<&str>) -> PyResult<Node> {
        if self.id.is_some() {
            return Err(OperationFailed::new_err(
                "Operators are made in the scene graph: xms.node(\"/\").create_node(…)",
            ));
        }
        let t = of_type(r#type)?;
        with(|g, _, _| {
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

    /// What comes into each input: the operator, or `None`.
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

    /// Its inputs' names, in order.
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

    /// The operators its output feeds.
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

    /// Input `input` (its number, or its name) fed by output `output` of
    /// `node`; `None`, unwired. Merge and its kind keep an input free.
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

    /// Viewed: what the Viewer shows and a headless render cooks.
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

    fn is_viewed(&self) -> PyResult<bool> {
        let id = self.own()?;
        with(|g, _, _| Ok(g.view_flag == Some(id)))
    }

    /// Bypassed: what comes in goes through it unchanged.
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

    /// Deleted, its wires with it (the view flag passed up, as in the graph).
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

    /// Its public parameters' names.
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

    /// Parameter `name` (`focal_length`, or one channel: `translate_x`).
    fn parm(&self, name: &str) -> PyResult<Parm> {
        with(|g, _, _| self.decl(g, name))?;
        Ok(Parm {
            node: self.own()?,
            name: name.into(),
        })
    }

    /// Parameter `name` of several values (`translate`), as a whole.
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

    /// Parameter `name`'s value as shown (keyed at the playhead, referenced).
    fn eval_parm(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        self.parm(name)?.eval(py)
    }

    /// Several parameters set at once: `{"focal_length": 50, "f_stop": 2.8}`.
    fn set_parms(&self, values: &Bound<'_, PyDict>) -> PyResult<()> {
        for (k, v) in values.iter() {
            let name: String = k.extract()?;
            self.parm(&name)?.set(&v)?;
        }
        Ok(())
    }

    /// Run it: Write USD and Write Image write, Render Command runs (to its
    /// end unless `wait` is false). `frames`: an iterable of frames, written
    /// as one range from the first to the last; none, its own.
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

/// A write or a render run by `execute`.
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
    /// To its end; an error when it failed.
    fn wait(&mut self) -> PyResult<()> {
        self.finish()
            .map_err(|e| OperationFailed::new_err(format!("{}: {e}", self.node)))
    }

    #[getter]
    fn done(&self) -> bool {
        self.done
    }

    /// 0 when it went well, 1 when not; `None` while running.
    #[getter]
    fn exit_code(&self) -> Option<i32> {
        self.done.then_some(if self.ok { 0 } else { 1 })
    }

    /// What it said.
    #[getter]
    fn log(&self) -> String {
        self.log.clone()
    }

    fn __repr__(&self) -> String {
        format!("<xms.Job {} {}>", self.node, if self.done { "done" } else { "running" })
    }
}

// PARAMETERS

/// A parameter of an operator, by its Python name (a channel of one:
/// `translate_x`).
#[pyclass(module = "xms", name = "Parm")]
pub struct Parm {
    node: NodeId,
    name: String,
}

#[pymethods]
impl Parm {
    #[getter]
    fn name(&self) -> String {
        self.name.clone()
    }

    /// Its label in Parameters.
    #[getter]
    fn label(&self) -> PyResult<String> {
        with(|g, _, _| Ok(Node::of(self.node).decl(g, &self.name)?.0.label))
    }

    fn node(&self) -> Node {
        Node::of(self.node)
    }

    /// Its value as shown: keyed at the playhead, referenced, set, or its
    /// default. Several values: a list.
    fn eval(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let v = with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            channel(value(g, self.node, &d)?, k, &self.name)
        })?;
        to_py(py, &v)
    }

    /// Set (one value, or a tuple or list for several; a choice by its name).
    fn set(&self, v: &Bound<'_, PyAny>) -> PyResult<()> {
        let x = from_py(v)?;
        with(|g, _, _| {
            let (d, k) = Node::of(self.node).decl(g, &self.name)?;
            let x = match k {
                None => x,
                Some(k) => {
                    let mut all = value(g, self.node, &d)?;
                    match all.get_mut(k) {
                        Some(slot) => *slot = x,
                        None => return Err(InvalidParm::new_err(format!("{} has no channel {k}", d.name))),
                    }
                    all
                }
            };
            put(g, self.node, &d, x)
        })
    }

    fn __repr__(&self) -> String {
        format!("<xms.Parm {}>", self.name)
    }
}

// THE MODULE

/// The operator named by path or name (`/Merge1`, `Merge1`; `/` the scene
/// graph).
#[pyfunction]
fn node(path: &str) -> PyResult<Node> {
    with(|g, _, _| Ok(Node { id: find(g, path)? }))
}

/// The scene graph's operators, of type `type` when given.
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
#[pyfunction]
fn selected_nodes() -> PyResult<Vec<Node>> {
    with(|g, _, _| Ok(g.selected_nodes.iter().map(|id| Node::of(*id)).collect()))
}

/// A graph file opened, in place of the one there.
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

/// A new, empty graph, in place of the one there.
#[pyfunction]
fn new() -> PyResult<()> {
    with(|g, subnets, at| {
        *g = NodeGraphState::default();
        *subnets = IceGraphStore::default();
        *at = None;
        Ok(())
    })
}

/// The graph saved: to `path`, or the file it was opened from or last saved
/// to.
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

/// The file the graph was opened from or saved to; `None` for a new one.
#[pyfunction]
fn path() -> PyResult<Option<String>> {
    with(|_, _, at| Ok(at.as_ref().map(|p| p.display().to_string())))
}

/// Changes made in it one step of History (`with xms.undo_group("…"):`).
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

fn say(s: &str) {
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

/// `@xms.on_node_created` (any operator) or `@xms.on_node_created("LoadUSD")`
/// (of a type): the function called with each operator made in the window
/// or by a script (not one read from a file).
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

/// `@xms.on_save`: the function called with the path before the graph is
/// saved; raising (`xms.OperationFailed("…")`) stops the save.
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

/// A menu in the window's menu bar, after Help.
#[pyclass(module = "xms", name = "Menu")]
struct Menu {
    name: String,
}

#[pymethods]
impl Menu {
    /// Item `label` calling `f` (no arguments), with a `shortcut` (`Ctrl+Shift+P`)
    /// when given. One of the same label replaced.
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
        let tmp = std::env::temp_dir().join(format!("xms-python-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let source = format!("TMP = {:?}\n{script}", tmp.display().to_string());
        assert_eq!(run_source(&source), 0, "the script failed (its traceback above)");
    }

    /// The window's side: an editor run keeps its namespace, callbacks fire
    /// for operators made by scripts and in the window, `on_save` may stop
    /// a save, menu items run. One test, as these are shared by all runs.
    #[test]
    fn the_window_runs_scripts_callbacks_and_menus() {
        use super::*;
        let mut graph = NodeGraphState::default();
        let mut subnets = IceGraphStore::default();
        let mut path = None;
        let mut go = |src: &str| run_in(&mut graph, &mut subnets, &mut path, src, "<test>");
        assert!(go(r#"
made = []
@xms.on_node_created
def any_made(node):
    made.append(node.name)
@xms.on_node_created("Merge")
def merge_made(node):
    made.append("merge " + node.name)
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
    made.append(node.name)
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
assert (cube.name, move.name, merge.name) == ("Cube1", "Lift", "Merge1"), (cube.name, move.name, merge.name)
assert cube.type() == "Cube" and cube.path == "/Cube1"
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
assert [n.name for n in xms.nodes(type="Merge")] == ["Merge1"]
other = root.create_node("Merge")
assert other.name == "Merge2"
other.name = "Lift"
assert other.name == "Lift1", other.name
other.destroy()
try:
    other.name
    raise SystemExit("a destroyed operator still answers")
except xms.InvalidNode:
    pass
path = os.path.join(TMP, "built.xms")
xms.save(path)
xms.new()
assert xms.nodes() == []
xms.open(path)
assert [n.name for n in xms.nodes()] == ["Cube1", "Lift", "Merge1"]
assert xms.node("/Lift").eval_parm("translate") == [1, 5, 3]
assert xms.node("Cube1").eval_parm("size") == 2.5
assert xms.node("Merge1").inputs()[1] == xms.node("Cube1")
assert xms.path() == path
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
assert cam.parm("focal_length").label == "Focal Length"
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
assert job.done and job.exit_code == 0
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
