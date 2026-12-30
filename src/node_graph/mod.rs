pub mod backdrop;
pub mod compound;
pub mod from_above;
pub mod keying;
pub mod links;
pub mod local;
pub mod nodes;
pub mod session;
pub mod spare;
pub mod thumbs;
pub mod ui;

use crate::types::{BodyView, ConnectionId, EvalResult, IceGraphId, MeshData, NodeId, NodeType};
use nodes::evaluate_node_type;
use std::collections::HashMap;

/// What each ICE graph computes, as the app last said (`know_ice`): an ICE
/// operator whose graph is listed is kept between evaluations as any other
/// operator is; one not listed cooks every time. `stale`: a graph ran with
/// another key than the one listed (changed since it was said): nothing more
/// is kept until the keys are said again.
#[derive(Clone, Default)]
pub struct IceKeys(std::sync::Arc<std::sync::Mutex<IceKeysInner>>);

#[derive(Default)]
struct IceKeysInner {
    keys: HashMap<IceGraphId, u64>,
    stale: bool,
}

impl IceKeys {
    fn get(&self, id: IceGraphId) -> Option<u64> {
        self.0.lock().ok()?.keys.get(&id).copied()
    }
    fn stale(&self) -> bool {
        self.0.lock().map_or(true, |k| k.stale)
    }
    /// Graph `id` ran (with key `ran`, when it did): stale when it is listed
    /// with another key.
    fn ran(&self, id: IceGraphId, ran: Option<u64>) {
        if let (Ok(mut k), Some(ran)) = (self.0.lock(), ran) {
            if k.keys.get(&id).is_some_and(|listed| *listed != ran) {
                k.stale = true;
            }
        }
    }
}

/// What frozen nodes hold: per node, the freeze it is on (a new one each time
/// it is frozen, so what is below sees a new result) and its results by output.
/// Shared by copies of the graph, as `Cooked` is.
#[derive(Clone, Default)]
pub struct Frozen(std::sync::Arc<std::sync::Mutex<FrozenInner>>);

#[derive(Default)]
struct FrozenInner {
    nodes: HashMap<NodeId, (u64, HashMap<usize, Option<EvalResult>>)>,
    next: u64,
}

impl Frozen {
    /// The freeze a node is on, made when first asked.
    fn epoch(&self, id: NodeId) -> u64 {
        let Ok(mut f) = self.0.lock() else { return 0 };
        if let Some(e) = f.nodes.get(&id) {
            return e.0;
        }
        f.next += 1;
        let e = f.next;
        f.nodes.insert(id, (e, HashMap::new()));
        e
    }
    fn get(&self, id: NodeId, output: usize) -> Option<Option<EvalResult>> {
        self.0.lock().ok()?.nodes.get(&id)?.1.get(&output).cloned()
    }
    fn put(&self, id: NodeId, output: usize, r: &Option<EvalResult>) {
        let Ok(mut f) = self.0.lock() else { return };
        f.next += 1;
        let next = f.next;
        f.nodes
            .entry(id)
            .or_insert((next, HashMap::new()))
            .1
            .insert(output, r.clone());
    }
    /// Let go of what a node held: it is thawed, or frozen anew.
    fn forget(&self, id: NodeId) {
        if let Ok(mut f) = self.0.lock() {
            f.nodes.remove(&id);
        }
    }
}

/// How long each node took to cook the last time it did, its own work only (not
/// what is above it), in milliseconds. Shown on middle-click.
#[derive(Clone, Default)]
pub struct CookTimes(std::sync::Arc<std::sync::Mutex<HashMap<NodeId, f64>>>);

impl CookTimes {
    pub fn get(&self, id: NodeId) -> Option<f64> {
        self.0.lock().ok()?.get(&id).copied()
    }
    fn put(&self, id: NodeId, ms: f64) {
        if let Ok(mut t) = self.0.lock() {
            t.insert(id, ms);
        }
    }
}

/// Results of one evaluation pass, per node output socket.
pub type EvalCache = HashMap<(NodeId, usize), Option<EvalResult>>;

/// What the graph has cooked, kept between evaluations, as Houdini keeps a
/// node's result until the node or something above it changes. Found by a key
/// made from the node's parameters and the keys of what is wired into it
/// (`NodeGraphState::cook_key`), so an output is cooked again only when
/// something it depends on changed: moving the playhead, selecting a node or
/// redrawing the window cooks nothing. Copies of the graph (undo steps, a batch
/// writing a folder) share it; results are shared, not copied.
#[derive(Clone, Default)]
pub struct Cooked(std::sync::Arc<std::sync::Mutex<CookedInner>>);

#[derive(Default)]
struct CookedInner {
    entries: HashMap<u64, (Option<EvalResult>, usize, u64)>,
    bytes: usize,
    clock: u64,
}

impl Cooked {
    /// Most results kept, and about how much memory they may hold.
    const MAX_ENTRIES: usize = 256;
    const MAX_BYTES: usize = 3 << 30;

    fn get(&self, key: u64) -> Option<Option<EvalResult>> {
        let mut c = self.0.lock().ok()?;
        c.clock += 1;
        let now = c.clock;
        let e = c.entries.get_mut(&key)?;
        e.2 = now;
        Some(e.0.clone())
    }

    fn put(&self, key: u64, result: &Option<EvalResult>) {
        let Ok(mut c) = self.0.lock() else { return };
        let size = result.as_ref().map(approx_bytes).unwrap_or(0);
        c.clock += 1;
        let now = c.clock;
        if let Some(old) = c.entries.insert(key, (result.clone(), size, now)) {
            c.bytes -= old.1;
        }
        c.bytes += size;
        // The least recently used go first.
        while c.entries.len() > Self::MAX_ENTRIES || (c.bytes > Self::MAX_BYTES && c.entries.len() > 1) {
            let Some((&old, _)) = c.entries.iter().filter(|(k, _)| **k != key).min_by_key(|(_, e)| e.2) else {
                break;
            };
            if let Some(e) = c.entries.remove(&old) {
                c.bytes -= e.1;
            }
        }
    }

    /// How many results are kept (for tests).
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.0.lock().map(|c| c.entries.len()).unwrap_or(0)
    }
}

/// About how much memory a result holds, for the cache's budget.
fn approx_bytes(r: &EvalResult) -> usize {
    let mesh = |m: &MeshData| {
        m.vertices.len() * 12
            + m.indices.len() * 4
            + m.normals.len() * 12
            + m.uvs.len() * 8
            + m.polys.len() * 32
            + m.points.len() * 12
    };
    match r {
        EvalResult::Single(m) => mesh(m),
        EvalResult::Named(prims) => prims.iter().map(|p| mesh(&p.mesh)).sum::<usize>() + prims.len() * 256,
        EvalResult::Anim(a) => {
            a.tracks.iter().map(|t| t.len()).sum::<usize>() * 48
                + a.skin.as_ref().map(|s| s.positions.len() * 64).unwrap_or(0)
        }
        EvalResult::Material(_) => 1024,
        EvalResult::Image(img, _) => img.channels.iter().map(|c| c.values.len() * 4).sum::<usize>() + 256,
    }
}

/// When a file was last changed, and its size: a file written again is read
/// again.
fn file_stamp(path: &str) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(path.trim()).ok()?;
    Some((m.modified().ok()?, m.len()))
}

// GRAPH DATA STRUCTURES

#[derive(Clone)]
pub struct InputSocket {
    pub name: String,
    pub connected_output: Option<(NodeId, usize)>,
}

#[derive(Clone)]
pub struct OutputSocket {
    pub name: String,
}

#[derive(Clone)]
pub struct GraphNode {
    pub id: NodeId,
    pub name: String,
    pub node_type: NodeType,
    pub position: egui::Pos2,
    pub inputs: Vec<InputSocket>,
    pub outputs: Vec<OutputSocket>,
    /// A bypassed node hands its first input on unchanged.
    pub bypassed: bool,
    /// A frozen node keeps the result it had when it was frozen: what is above
    /// it can change without it, or what is below it, cooking again. Saved; a
    /// graph opened with a frozen node cooks it once, then holds.
    pub frozen: bool,
    /// A ghosted node's output is drawn in the Viewer as a grey wireframe
    /// beside the scene, to line things up against. Saved.
    pub ghost: bool,
    /// Keys on its parameters, one channel per animated number (see
    /// `core::keys`). Saved.
    pub channels: Vec<crate::core::keys::Channel>,
    /// Primitive Locations (the Prims Location tab): the primitives the
    /// operator works on. Empty: every primitive (`core::locations`).
    pub locations: Vec<String>,
    /// Numbers of its parameters following another operator's (`links`).
    /// Saved.
    pub links: Vec<links::Link>,
    /// Parameters added to it from its Parameters with + (`spare`). Saved.
    pub spare: spare::Spare,
}

#[derive(Clone)]
pub struct Connection {
    pub id: ConnectionId,
    pub from_node: NodeId,
    pub from_output: usize,
    pub to_node: NodeId,
    pub to_input: usize,
}

// NODE GRAPH STATE

/// How far below the selected operator one added after it goes, in the
/// graph's units.
const AFTER: f32 = 110.0;

/// A node's name as the graph keeps it: no white space, each space (or tab) an
/// underscore, as it is typed. A name is how an operator is found and what a
/// material is called, so it is one word.
pub fn node_name(name: &str) -> String {
    // One word: spaces, and what a path to it would split on (`/`, `.`, `:`),
    // made underscores
    name.chars()
        .map(|c| {
            if c.is_whitespace() || matches!(c, '/' | '.' | ':') {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// `base`'s stem (its trailing digits off) with the lowest number from 1
/// that no name in `taken` has: `Merge` → `Merge1`, then `Merge2`.
pub fn numbered_name(base: &str, taken: &[&str]) -> String {
    let stem = base.trim_end_matches(|c: char| c.is_ascii_digit());
    let stem = if stem.is_empty() { "Node" } else { stem };
    (1..)
        .map(|k| format!("{stem}{k}"))
        .find(|n| !taken.contains(&n.as_str()))
        .unwrap()
}

/// `base` as it is when no name in `taken` has it, else numbered
/// (`numbered_name`).
pub fn free_name(base: &str, taken: &[&str]) -> String {
    if !base.is_empty() && !taken.contains(&base) {
        base.to_string()
    } else {
        numbered_name(base, taken)
    }
}

/// What one Node Graph tab looks at and is in the middle of doing: where it
/// is panned and zoomed, and its drags, wires and menus. A graph holds the view
/// of the tab last used; another tab's is swapped in while it is drawn
/// (`swap_view`), so two tabs look at the graph each their own way.
#[derive(Clone, Default)]
pub struct GraphView {
    pub pan_offset: egui::Vec2,
    pub zoom: f32,
    pub tab_menu_screen_pos: Option<egui::Pos2>,
    pub tab_menu_canvas_pos: Option<egui::Pos2>,
    pub marquee_start: Option<egui::Pos2>,
    pub renaming_node: Option<NodeId>,
    pub rename_buffer: String,
    pub dragging_node: Option<NodeId>,
    pub drag_offset: egui::Vec2,
    pub connecting_from: Option<(NodeId, usize)>,
    pub carrying: Vec<(NodeId, usize)>,
    pub wire_dragged: bool,
    pub pressed_input: Option<(NodeId, usize)>,
    pub unplug: Option<crate::graph_ports::Picked<NodeId, usize>>,
    pub drop_on_wire: Option<ConnectionId>,
    pub pulled_out: bool,
    pub info_node: Option<NodeId>,
    pub frame_request: bool,
}

#[derive(Clone)]
pub struct NodeGraphState {
    /// Operators made since last asked (`add_node`: from the menus, the
    /// Tools bar, a paste, a script; not a file read), for Python's
    /// `on_node_created`.
    pub created: Vec<NodeId>,
    pub nodes: Vec<GraphNode>,
    pub connections: Vec<Connection>,
    pub next_node_id: usize,
    pub next_connection_id: usize,
    pub selected_node: Option<NodeId>,
    pub dragging_node: Option<NodeId>,
    pub drag_offset: egui::Vec2,
    pub connecting_from: Option<(NodeId, usize)>,
    pub pan_offset: egui::Vec2,
    pub renaming_node: Option<NodeId>,
    pub rename_buffer: String,
    pub tab_menu_screen_pos: Option<egui::Pos2>,
    pub tab_menu_canvas_pos: Option<egui::Pos2>,
    pub zoom: f32,
    /// The size of the graph's canvas as last drawn: where the middle of the
    /// view is, for an operator added with nothing selected.
    pub canvas_size: egui::Vec2,
    pub selected_nodes: Vec<NodeId>,
    pub marquee_start: Option<egui::Pos2>,
    pub selected_connection: Option<ConnectionId>,
    /// A port clicked to unplug: a click on the empty canvas takes its wires
    /// off (`graph_ports`).
    pub unplug: Option<crate::graph_ports::Picked<NodeId, usize>>,
    /// The inputs whose wires were picked up off an output (Ctrl+drag): let go
    /// of on another output they go there, anywhere else they are gone.
    pub carrying: Vec<(NodeId, usize)>,
    /// The wire being drawn was dragged (from an output, or picked up off an
    /// input), not clicked: let go of over no input, it is gone.
    pub wire_dragged: bool,
    /// The input the left button went down on, while it is held: dragged far
    /// enough, its wire is picked up. Found from where the press was, as the
    /// title under the socket would otherwise take the drag.
    pub pressed_input: Option<(NodeId, usize)>,
    /// The wire a node dragged with Shift held is over: let go of there, the
    /// node goes into it (`insert_on_wire`).
    pub drop_on_wire: Option<ConnectionId>,
    /// The node being dragged was pulled out of its wires this drag
    /// (`pull_out`, Shift held): it is not pulled again until let go of.
    pub pulled_out: bool,
    pub graph_version: u64,
    /// The operator whose output is the scene: what the Viewer draws, the Scene
    /// Explorer lists and the Primitive Inspector shows. One operator always
    /// has it while the graph has any (see `repair_view_flag`).
    pub view_flag: Option<NodeId>,
    /// Which output of that operator is viewed, for operators with several
    /// (Load FBX: Clip, Geometry, Rest). Clicking the flag again moves on.
    pub view_output: usize,
    /// Output socket the add-node menu was opened from: the new node goes under
    /// it, wired to it.
    pub menu_from: Option<(NodeId, usize)>,
    /// Bring every node into view on the next frame.
    pub frame_request: bool,
    /// Results kept between evaluations (see `Cooked`).
    pub cooked: Cooked,
    /// What frozen nodes hold.
    pub frozen: Frozen,
    /// What each ICE graph computes, for keeping ICE operators' results.
    pub ice_keys: IceKeys,
    /// How long each node last took to cook.
    pub cook_times: CookTimes,
    /// The node a middle-click is held on: its information is shown.
    pub info_node: Option<NodeId>,
    /// The playhead, in seconds, as the timeline has it: keyed parameters are
    /// cooked at the frame it falls on.
    pub time: f64,
    /// The time an input is being cooked at, when Merge Animation moves it in
    /// time (see `node_graph::local`).
    pub eval_time: local::EvalTime,
    /// The scene's frame range and rate, saved with the graph: the timeline's
    /// range when what is selected is not a clip, and the rate keys are set in.
    pub scene: SceneRange,
    /// The graph's own variables and `$JOB` (File > Variables), saved with it.
    pub variables: crate::core::vars::Variables,
    /// The Script Editor's text, saved with the graph (not part of History).
    pub script: String,
    /// For the graph inside a compound: what comes into the instance's ports,
    /// read by its Compound Input operators (`compound::Fed`).
    pub fed: Option<std::sync::Arc<compound::Fed>>,
    /// When it is the graph inside a compound being looked at: the way back,
    /// whether it is locked, and what its pane asked for (`compound::Inside`).
    pub inside: compound::Inside,
    /// Operators the add menu's Make Compound asked to pack, carried out by
    /// the pane (it holds the ICE graphs they take with them).
    pub make_compound_request: Option<Vec<NodeId>>,
    /// Boxes behind operators, titled and coloured (`backdrop`). Saved, and
    /// part of History.
    pub backdrops: Vec<backdrop::Backdrop>,
    /// The backdrop selected, by its place in `backdrops`: its Parameters
    /// show while no operator is selected.
    pub selected_backdrop: Option<usize>,
}

/// The scene's frames (first, last and rate) and the up axis and unit its
/// layers are written in (File > Settings > Scene). Frame `f` is at `f / fps`
/// seconds. Imago itself is always Y-up metres: these say what every layer
/// written states (`upAxis`, `metersPerUnit`, `timeCodesPerSecond`), and what
/// each stage is checked against.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SceneRange {
    pub start: i64,
    pub end: i64,
    pub fps_num: u32,
    pub fps_den: u32,
    #[serde(default)]
    pub up_axis: UpAxis,
    #[serde(default = "metres")]
    pub meters_per_unit: f64,
    /// Renderers' shaders from their SDKs' own MaterialX definitions (File >
    /// Settings > Renderers), not only those Imago ships. On for every graph
    /// when `XMS_RENDERER_SHADERS=1` (`crate::materialx::renderer_shaders`).
    #[serde(default)]
    pub renderer_shaders: bool,
}

fn metres() -> f64 {
    1.0
}

/// The axis a scene's layers say is up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UpAxis {
    #[default]
    Y,
    Z,
}

impl UpAxis {
    pub const ALL: [UpAxis; 2] = [UpAxis::Y, UpAxis::Z];

    /// As USD writes it (`upAxis`).
    pub fn token(self) -> &'static str {
        match self {
            UpAxis::Y => "Y",
            UpAxis::Z => "Z",
        }
    }
}

impl Default for SceneRange {
    fn default() -> Self {
        SceneRange {
            start: 1,
            end: 120,
            fps_num: 24,
            fps_den: 1,
            up_axis: UpAxis::Y,
            meters_per_unit: 1.0,
            renderer_shaders: false,
        }
    }
}

impl SceneRange {
    /// A stage's time range and time codes per second as the scene's frames
    /// (at its own rate, a time code is a frame): 23.976 is 24000/1001. The up
    /// axis and unit are the default ones: keep the scene's with `..`.
    pub fn from_stage(start: f64, end: f64, rate: f64) -> SceneRange {
        let (fps_num, fps_den) = if (rate - rate.round()).abs() < 1e-6 {
            (rate.round().max(1.0) as u32, 1)
        } else if ((rate * 1001.0) - (rate * 1001.0).round()).abs() < 1e-2 {
            ((rate * 1001.0).round() as u32, 1001)
        } else {
            ((rate * 1000.0).round().max(1.0) as u32, 1000)
        };
        SceneRange {
            start: start.min(end).floor() as i64,
            end: start.max(end).ceil() as i64,
            fps_num,
            fps_den,
            ..Default::default()
        }
    }

    /// From the scene's layers to Imago's space (Y-up metres): what a
    /// placement in Imago is, in a layer, the inverse of times it.
    pub fn axes(&self) -> glam::Mat4 {
        crate::usd_scene::axes(self.up_axis.token(), Some(self.meters_per_unit))
    }

    pub fn fps(&self) -> f64 {
        self.fps_num as f64 / self.fps_den.max(1) as f64
    }
    pub fn seconds(&self, frame: f64) -> f64 {
        frame / self.fps().max(1e-9)
    }
    pub fn frame(&self, seconds: f64) -> f64 {
        seconds * self.fps()
    }
}

impl Default for NodeGraphState {
    fn default() -> Self {
        let s = Self {
            created: vec![],
            nodes: vec![],
            connections: vec![],
            next_node_id: 0,
            next_connection_id: 0,
            selected_node: None,
            canvas_size: egui::vec2(800.0, 600.0),
            dragging_node: None,
            drag_offset: egui::Vec2::ZERO,
            connecting_from: None,
            pan_offset: egui::Vec2::ZERO,
            renaming_node: None,
            rename_buffer: String::new(),
            tab_menu_screen_pos: None,
            tab_menu_canvas_pos: None,
            zoom: 1.0,
            selected_nodes: vec![],
            marquee_start: None,
            selected_connection: None,
            unplug: None,
            carrying: vec![],
            wire_dragged: false,
            pressed_input: None,
            drop_on_wire: None,
            pulled_out: false,
            graph_version: 0,
            view_flag: None,
            view_output: 0,
            menu_from: None,
            frame_request: true,
            cooked: Cooked::default(),
            frozen: Frozen::default(),
            ice_keys: IceKeys::default(),
            cook_times: CookTimes::default(),
            info_node: None,
            time: 0.0,
            eval_time: Default::default(),
            scene: SceneRange::default(),
            variables: Default::default(),
            script: String::new(),
            fed: None,
            inside: Default::default(),
            make_compound_request: None,
            backdrops: vec![],
            selected_backdrop: None,
        };
        s
    }
}

/// Counts changes to what the graph evaluates to or shows. Systems that cook
/// the graph run when this changes, not on every frame.
#[derive(Default)]
pub struct GraphRevision(pub u64);

/// Every prim of the scene the primitives make, in order: the hierarchy of the
/// stages they come from (groups, cameras and lights too), the Xforms Imago
/// makes above primitives made outside a stage, and the primitives.
pub fn scene_paths(prims: &[crate::types::Prim]) -> Vec<String> {
    let mut trees: Vec<&std::sync::Arc<crate::usd_scene::StageTree>> = vec![];
    for p in prims {
        if let Some(t) = &p.stage {
            if !trees.iter().any(|x| std::sync::Arc::ptr_eq(x, t)) {
                trees.push(t);
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut paths = vec![];
    for n in trees.iter().flat_map(|t| t.nodes.iter()) {
        if seen.insert(n.path.clone()) {
            paths.push(n.path.clone());
        }
    }
    for p in prims.iter().filter(|p| p.stage.is_none()) {
        for path in crate::core::properties::parents(&p.path)
            .into_iter()
            .chain([p.path.clone()])
        {
            if seen.insert(path.clone()) {
                paths.push(path);
            }
        }
    }
    for p in prims {
        if seen.insert(p.path.clone()) {
            paths.push(p.path.clone());
        }
    }
    paths
}

impl NodeGraphState {
    /// Its view (`GraphView`) and `v` swapped.
    pub fn swap_view(&mut self, v: &mut GraphView) {
        macro_rules! swap {
            ($($f:ident),*) => {
                $(std::mem::swap(&mut self.$f, &mut v.$f);)*
            };
        }
        swap!(
            pan_offset,
            zoom,
            tab_menu_screen_pos,
            tab_menu_canvas_pos,
            marquee_start,
            renaming_node,
            rename_buffer,
            dragging_node,
            drag_offset,
            connecting_from,
            carrying,
            wire_dragged,
            pressed_input,
            unplug,
            drop_on_wire,
            pulled_out,
            info_node,
            frame_request
        );
    }

    /// A new tab's view: where this one is panned and zoomed, nothing under
    /// way.
    pub fn view(&self) -> GraphView {
        GraphView {
            pan_offset: self.pan_offset,
            zoom: self.zoom,
            ..Default::default()
        }
    }

    /// Hash of everything evaluation and display depend on: nodes with their
    /// parameters, wires, the view flag and the selection. Node positions,
    /// panning and drags in progress are left out.
    pub fn content_hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        struct W(std::collections::hash_map::DefaultHasher);
        impl std::io::Write for W {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.write(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut w = W(Default::default());
        for n in &self.nodes {
            n.id.0.hash(&mut w.0);
            n.name.hash(&mut w.0);
            let _ = serde_json::to_writer(&mut w, &n.node_type);
            for i in &n.inputs {
                i.connected_output.map(|(id, out)| (id.0, out)).hash(&mut w.0);
            }
            n.outputs.len().hash(&mut w.0);
            n.bypassed.hash(&mut w.0);
            (n.frozen, n.ghost).hash(&mut w.0);
            if !n.channels.is_empty() {
                let _ = serde_json::to_writer(&mut w, &n.channels);
            }
            n.locations.hash(&mut w.0);
            n.links.hash(&mut w.0);
            if !n.spare.is_empty() {
                let _ = serde_json::to_writer(&mut w, &n.spare);
            }
        }
        for c in &self.connections {
            (c.from_node.0, c.from_output, c.to_node.0, c.to_input).hash(&mut w.0);
        }
        // Keyed parameters change with the playhead: so does the scene.
        if self.nodes.iter().any(|n| !n.channels.is_empty()) {
            self.frame().to_bits().hash(&mut w.0);
        }
        let _ = serde_json::to_writer(&mut w, &self.scene);
        self.view_flag.map(|n| n.0).hash(&mut w.0);
        self.view_output.hash(&mut w.0);
        self.selected_node.map(|n| n.0).hash(&mut w.0);
        for n in &self.selected_nodes {
            n.0.hash(&mut w.0);
        }
        w.0.finish()
    }

    // ✅ Increment version whenever graph changes
    pub(crate) fn mark_dirty(&mut self) {
        self.graph_version = self.graph_version.wrapping_add(1);
    }

    /// An operator added: names are unique in a graph (a path to one, from
    /// Python, is by them). Given its type's default name (from the menus,
    /// the Tools bar), it is numbered: `LoadUSD1`, `Merge2`; given a name of
    /// its own, that, numbered only when another has it.
    pub fn add_node(&mut self, name: String, node_type: NodeType, pos: egui::Pos2) -> NodeId {
        let name = node_name(&name);
        let taken: Vec<&str> = self.nodes.iter().map(|n| n.name.as_str()).collect();
        let name = if name == ui::default_name(&node_type) {
            numbered_name(&name, &taken)
        } else {
            free_name(&name, &taken)
        };
        let id = self.add_node_named(name, node_type, pos);
        self.created.push(id);
        id
    }

    /// An operator added with a name kept as it is when free (a file read
    /// back: its names as saved), else numbered.
    pub fn add_node_kept(&mut self, name: String, node_type: NodeType, pos: egui::Pos2) -> NodeId {
        let name = node_name(&name);
        let taken: Vec<&str> = self.nodes.iter().map(|n| n.name.as_str()).collect();
        let name = free_name(&name, &taken);
        self.add_node_named(name, node_type, pos)
    }

    /// The name another operator here than `except` does not have, from
    /// `base` (`free_name`). Python's renames.
    #[cfg_attr(not(feature = "python"), allow(dead_code))]
    pub fn free_name(&self, base: &str, except: NodeId) -> String {
        let taken: Vec<&str> = self
            .nodes
            .iter()
            .filter(|n| n.id != except)
            .map(|n| n.name.as_str())
            .collect();
        free_name(&node_name(base), &taken)
    }

    fn add_node_named(&mut self, name: String, node_type: NodeType, pos: egui::Pos2) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id += 1;
        let (inputs, outputs) = Self::create_sockets(&node_type);
        self.nodes.push(GraphNode {
            id,
            name,
            node_type,
            position: pos,
            inputs,
            outputs,
            bypassed: false,
            frozen: false,
            ghost: false,
            channels: vec![],
            links: vec![],
            locations: vec![],
            spare: Default::default(),
        });
        // The first operator of a graph is viewed: there is always one.
        if self.view_flag.is_none() {
            self.view_flag = Some(id);
            self.view_output = 0;
        }
        self.mark_dirty();
        id
    }

    pub fn create_sockets(t: &NodeType) -> (Vec<InputSocket>, Vec<OutputSocket>) {
        let i = |n: &str| InputSocket {
            name: n.into(),
            connected_output: None,
        };
        let o = |n: &str| OutputSocket { name: n.into() };
        match t {
            // A scene passes from operator to operator: what makes one gives a
            // Scene, what works on one takes a Scene and gives a Scene.
            NodeType::CreateCube { .. } | NodeType::CreateSphere { .. } | NodeType::CreateGrid { .. } => {
                (vec![], vec![o("Scene")])
            }
            // In line when wired: over the Load USDs above it, one layer stack.
            NodeType::LoadUsd { .. } | NodeType::GatherAssets { .. } => (vec![i("Scene")], vec![o("Scene")]),
            NodeType::LoadFbxMesh { .. } => (vec![], vec![o("Mesh")]),
            NodeType::LoadImage { .. } | NodeType::Constant { .. } => (vec![], vec![o("Image")]),
            // B, then the images laid over it: A, A2, A3…, one kept free.
            NodeType::ImageMerge { inputs, .. } => (
                (0..(*inputs).max(2) as usize)
                    .map(|k| InputSocket {
                        name: match k {
                            0 => "B".into(),
                            1 => "A".into(),
                            k => format!("A{k}"),
                        },
                        connected_output: None,
                    })
                    .collect(),
                vec![o("Image")],
            ),
            NodeType::Shuffle { .. } => (vec![i("Image"), i("Second")], vec![o("Image")]),
            // The image, and a mask on the right side.
            NodeType::ColourCorrect { .. }
            | NodeType::Blur { .. }
            | NodeType::Invert { .. }
            | NodeType::Defocus { .. } => (vec![i("Image"), i("Mask")], vec![o("Image")]),
            NodeType::DeleteChannels { .. }
            | NodeType::Crop { .. }
            | NodeType::Reformat { .. }
            | NodeType::Transform2D { .. }
            | NodeType::Premultiply { .. }
            | NodeType::WriteImage { .. } => (vec![i("Image")], vec![o("Image")]),
            NodeType::LoadFbx { .. } => (vec![], vec![o("Clip"), o("Geometry"), o("Rest")]),
            NodeType::PickPrims { .. }
            | NodeType::PrunePrims { .. }
            | NodeType::UnpackPrims
            | NodeType::WriteUsd { .. }
            | NodeType::LayerBreak
            | NodeType::SetAttribute { .. }
            | NodeType::EditPrimitive { .. }
            | NodeType::InteractiveEditSession { .. }
            | NodeType::Reparent { .. }
            | NodeType::Rename { .. }
            | NodeType::Duplicate { .. }
            | NodeType::DeleteAttribute { .. }
            | NodeType::Normals { .. }
            | NodeType::Tangents { .. }
            | NodeType::Collection { .. }
            | NodeType::LightLinker { .. }
            | NodeType::PaintAttribute { .. }
            | NodeType::RenameAttribute { .. } => (vec![i("Scene")], vec![o("Scene")]),
            // Create: the scene, then a variant per input, one kept free.
            NodeType::Variant { mode, names, .. } => (
                std::iter::once(i("Scene"))
                    .chain(
                        (1..=match mode {
                            crate::core::variant::VariantMode::Select => 0,
                            crate::core::variant::VariantMode::Create => names.len().max(1),
                        })
                            .map(|k| InputSocket {
                                name: names
                                    .get(k - 1)
                                    .filter(|n| !n.trim().is_empty())
                                    .cloned()
                                    .unwrap_or_else(|| format!("variant{k}")),
                                connected_output: None,
                            }),
                    )
                    .collect(),
                vec![o("Scene")],
            ),
            NodeType::Material { .. } | NodeType::MaterialX { .. } => (vec![], vec![o("Material")]),
            // A light: in line when wired (what comes in, and the light).
            NodeType::Light { .. } => (vec![i("Scene")], vec![o("Scene")]),
            NodeType::Camera { .. } | NodeType::LoadVdb { .. } => (vec![], vec![o("Scene")]),
            NodeType::RenderCommons { .. }
            | NodeType::RenderSettings { .. }
            | NodeType::RenderVariables { .. }
            | NodeType::GeometryRenderSettings { .. }
            | NodeType::RenderCommand { .. }
            | NodeType::SetVariable { .. } => (vec![i("Scene")], vec![o("Scene")]),
            // A compound's ports are its definition's, as last seen.
            NodeType::Compound { inputs, outputs, .. } => (
                inputs.iter().map(|n| i(n)).collect(),
                outputs.iter().map(|n| o(n)).collect(),
            ),
            NodeType::CompoundInput { name } => (vec![], vec![o(name)]),
            NodeType::CompoundOutput { name } => (vec![i(name)], vec![o(name)]),
            NodeType::GenerateCurves { .. } => (vec![i("Skin"), i("Guide Curves")], vec![o("Scene")]),
            NodeType::GenerateSpines { .. } => (vec![i("Hair")], vec![o("Spines")]),
            NodeType::GroomBrushes { .. } | NodeType::GroomStack { .. } => {
                (vec![i("Scene"), i("Skin")], vec![o("Scene")])
            }
            NodeType::Scraggle { .. }
            | NodeType::Frizz { .. }
            | NodeType::GroomMask { .. }
            | NodeType::Lift { .. }
            | NodeType::Collide { .. }
            | NodeType::Bend { .. }
            | NodeType::Length { .. } => (vec![i("Scene")], vec![o("Scene")]),
            NodeType::Clump { .. } => (vec![i("Scene"), i("Clump Curves")], vec![o("Scene")]),
            NodeType::DrawCurves { .. } => (vec![i("Skin")], vec![o("Scene")]),
            NodeType::MaterialBinding { inputs, .. } => (
                std::iter::once(i("Scene"))
                    .chain((1..=(*inputs).max(1)).map(|k| InputSocket {
                        name: format!("Material {k}"),
                        connected_output: None,
                    }))
                    .collect(),
                vec![o("Scene")],
            ),
            NodeType::Transform { .. } => (vec![i("Scene")], vec![o("Scene")]),
            NodeType::LocalAnimation { .. } => (vec![i("Input")], vec![o("Output")]),
            NodeType::MergeAnimation { inputs, .. } => (
                (0..(*inputs).max(2) as usize)
                    .map(|k| InputSocket {
                        name: if k < 26 {
                            ((b'A' + k as u8) as char).to_string()
                        } else {
                            (k + 1).to_string()
                        },
                        connected_output: None,
                    })
                    .collect(),
                vec![o("Result")],
            ),
            // Scenes A, B, C… then numbers past Z, into one Scene.
            NodeType::Merge { inputs, .. } | NodeType::RenderNode { inputs, .. } => (
                (0..(*inputs).max(2) as usize)
                    .map(|k| InputSocket {
                        name: if k < 26 {
                            ((b'A' + k as u8) as char).to_string()
                        } else {
                            (k + 1).to_string()
                        },
                        connected_output: None,
                    })
                    .collect(),
                vec![o("Scene")],
            ),
            NodeType::Placeholder { inputs, outputs, .. } => (
                inputs
                    .iter()
                    .map(|n| InputSocket {
                        name: n.clone(),
                        connected_output: None,
                    })
                    .collect(),
                outputs.iter().map(|n| OutputSocket { name: n.clone() }).collect(),
            ),
            // The scene, then references numbered from 1, one kept free.
            NodeType::Ice { references, .. } => (
                std::iter::once(i("Scene"))
                    .chain((1..=(*references).max(1)).map(|k| InputSocket {
                        name: format!("Reference {k}"),
                        connected_output: None,
                    }))
                    .collect(),
                vec![o("Scene")],
            ),
            NodeType::PassThrough => (vec![i("In")], vec![o("Out")]),
            NodeType::TestClip { .. } => (vec![], vec![o("Clip")]),
            NodeType::RenameJoints { .. }
            | NodeType::TrimClip { .. }
            | NodeType::Retime { .. }
            | NodeType::SetTimecode { .. }
            | NodeType::AutoTPose { .. }
            | NodeType::FixPose { .. }
            | NodeType::ProxySkin { .. }
            | NodeType::WriteFbx { .. }
            | NodeType::MirrorClip
            | NodeType::SmoothClip { .. }
            | NodeType::InPlace { .. }
            | NodeType::TransformClip { .. }
            | NodeType::LoopClip { .. }
            | NodeType::TimeWarp { .. }
            | NodeType::PruneJoints { .. }
            | NodeType::Calamari { .. }
            | NodeType::FloorClip { .. } => (vec![i("Clip")], vec![o("Clip")]),
            NodeType::Ragdoll { .. } => (vec![i("Clip"), i("Collider")], vec![o("Clip")]),
            NodeType::BlendClips { .. } => (vec![i("First"), i("Next")], vec![o("Clip")]),
            NodeType::Retarget => (vec![i("Motion"), i("Skeleton")], vec![o("Clip")]),
            NodeType::Characterize { .. } => (vec![i("Clip")], vec![o("Clip")]),
            NodeType::Reach { .. } => (vec![i("Clip"), i("Goal")], vec![o("Clip")]),
            NodeType::HumanLimits { .. } => (vec![i("Clip"), i("Reference")], vec![o("Clip")]),
            NodeType::Capture { .. } => (vec![i("Geometry"), i("Skeleton")], vec![o("Geometry")]),
            NodeType::Skin => (vec![i("Geometry"), i("Rest"), i("Clip")], vec![o("Clip")]),
            NodeType::RigGuide { .. } => (vec![i("Mesh"), i("Guides")], vec![o("Guides")]),
            NodeType::BuildSkeleton { .. } => (vec![i("Guides")], vec![o("Skeleton")]),
            NodeType::HardBind | NodeType::Envelope { .. } => (vec![i("Geometry"), i("Skeleton")], vec![o("Geometry")]),
            NodeType::RangeOfMotion { .. } => (vec![i("Skeleton")], vec![o("Clip")]),
            NodeType::RigidBind { .. } => (vec![i("Geometry"), i("Skeleton")], vec![o("Geometry")]),
            NodeType::RigidSkin => (vec![i("Geometry"), i("Rest"), i("Clip")], vec![o("Geometry")]),
            NodeType::RigProxy => (vec![i("Skeleton")], vec![o("Geometry")]),
            NodeType::DeltaMush { .. } | NodeType::BakeWeights { .. } => {
                (vec![i("Geometry"), i("Rest"), i("Clip")], vec![o("Geometry")])
            }
            NodeType::Wrap { .. } => (
                vec![i("Base"), i("Scan"), i("Landmarks")],
                vec![o("Wrapped"), o("Landmarks")],
            ),
            NodeType::WrapLandmarks { .. } => (vec![i("Base"), i("Scan")], vec![o("Landmarks")]),
            NodeType::AlignScan { .. } => (vec![i("Scan"), i("Landmarks")], vec![o("Scan"), o("Landmarks")]),
            NodeType::UvUnwrap { .. } | NodeType::UvTransform { .. } | NodeType::UvEdit { .. } => {
                (vec![i("Scene")], vec![o("Scene")])
            }
            NodeType::LoadFbxDir { .. } => (vec![], vec![o("Clip")]),
            NodeType::EditPoly { .. } => (vec![i("Scene")], vec![o("Scene")]),
            NodeType::SplitSkeleton { picks } => (
                vec![i("Clip")],
                (0..picks.len())
                    .map(|n| OutputSocket {
                        name: format!("Char {}", n + 1),
                    })
                    .collect(),
            ),
        }
    }

    pub fn add_connection(&mut self, from: NodeId, from_out: usize, to: NodeId, to_in: usize) {
        self.connections.retain(|c| !(c.to_node == to && c.to_input == to_in));
        let id = ConnectionId(self.next_connection_id);
        self.next_connection_id += 1;
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == to) {
            if let Some(inp) = n.inputs.get_mut(to_in) {
                inp.connected_output = Some((from, from_out));
            }
        }
        self.connections.push(Connection {
            id,
            from_node: from,
            from_output: from_out,
            to_node: to,
            to_input: to_in,
        });
        self.mark_dirty();
    }

    /// `node` taken out of the wires it is in, as Houdini's shake does: what
    /// fed its first input feeds what its first output fed, and every wire to
    /// or from it goes. Whether any wire went.
    pub fn pull_out(&mut self, node: NodeId) -> bool {
        let fed = self
            .nodes
            .iter()
            .find(|n| n.id == node)
            .and_then(|n| n.inputs.first())
            .and_then(|i| i.connected_output);
        let feeds: Vec<(NodeId, usize)> = self
            .connections
            .iter()
            .filter(|c| c.from_node == node && c.from_output == 0)
            .map(|c| (c.to_node, c.to_input))
            .collect();
        let wires: Vec<ConnectionId> = self
            .connections
            .iter()
            .filter(|c| c.from_node == node || c.to_node == node)
            .map(|c| c.id)
            .collect();
        for cid in &wires {
            self.remove_connection(*cid);
        }
        if let Some((from, out)) = fed {
            for (to, input) in feeds {
                self.add_connection(from, out, to, input);
            }
        }
        !wires.is_empty()
    }

    /// Whether `node` can go into wire `cid`: not one of its ends, with an
    /// input and an output, its first input free.
    pub fn can_insert_on_wire(&self, node: NodeId, cid: ConnectionId) -> bool {
        let Some(c) = self.connections.iter().find(|c| c.id == cid) else {
            return false;
        };
        let Some(n) = self.nodes.iter().find(|n| n.id == node) else {
            return false;
        };
        c.from_node != node
            && c.to_node != node
            && !n.outputs.is_empty()
            && n.inputs.first().is_some_and(|i| i.connected_output.is_none())
    }

    /// `node` put into wire `cid`, as Houdini does: what fed the wire feeds
    /// its first input, and its first output feeds where the wire went.
    /// Nothing changes when it cannot go there (`can_insert_on_wire`).
    pub fn insert_on_wire(&mut self, node: NodeId, cid: ConnectionId) -> bool {
        if !self.can_insert_on_wire(node, cid) {
            return false;
        }
        let Some(c) = self.connections.iter().find(|c| c.id == cid).cloned() else {
            return false;
        };
        self.remove_connection(cid);
        self.add_connection(c.from_node, c.from_output, node, 0);
        self.add_connection(node, 0, c.to_node, c.to_input);
        true
    }

    pub fn remove_connection(&mut self, cid: ConnectionId) {
        if let Some(c) = self.connections.iter().find(|c| c.id == cid) {
            let (tn, ti) = (c.to_node, c.to_input);
            if let Some(n) = self.nodes.iter_mut().find(|n| n.id == tn) {
                if let Some(inp) = n.inputs.get_mut(ti) {
                    inp.connected_output = None;
                }
            }
        }
        self.connections.retain(|c| c.id != cid);
        self.mark_dirty();
    }

    pub fn delete_selected(&mut self) {
        // A backdrop selected: it goes, what is on it stays.
        if let Some(i) = self.selected_backdrop.take().filter(|_| self.selected_nodes.is_empty()) {
            if i < self.backdrops.len() {
                self.backdrops.remove(i);
            }
            return;
        }
        // Delete selected connection first (if any), nodes take priority if both set
        if !self.selected_nodes.is_empty() {
            let to_delete: Vec<NodeId> = self.selected_nodes.drain(..).collect();
            // The viewed operator going: the view moves to what came into it.
            let next_view = self
                .view_flag
                .filter(|v| to_delete.contains(v))
                .and_then(|v| self.nodes.iter().find(|n| n.id == v))
                .and_then(|n| n.inputs.iter().find_map(|i| i.connected_output))
                .map(|(src, _)| src)
                .filter(|src| !to_delete.contains(src));
            for nid in &to_delete {
                // Taken out of its wires first, so what fed it feeds what it
                // fed: a chain stays joined across it (and across a run of
                // deleted nodes, taken out one after the other).
                self.pull_out(*nid);
                self.nodes.retain(|n| n.id != *nid);
            }
            if self.selected_node.map(|id| to_delete.contains(&id)).unwrap_or(false) {
                self.selected_node = None;
            }
            self.repair_view_flag(next_view);
            self.selected_connection = None;
        } else if let Some(cid) = self.selected_connection.take() {
            self.remove_connection(cid);
        }
        self.mark_dirty();
    }

    /// Edit the prims at `paths` of the viewed scene: an Edit Primitive naming
    /// them, wired after the operator with the view flag, viewed and selected.
    /// The viewed operator is reused when it is an Edit Primitive with nothing
    /// overridden yet. Its id; `None` with nothing viewed or no path.
    pub fn edit_primitives(&mut self, paths: &[String]) -> Option<NodeId> {
        let view = self.view_flag?;
        if paths.is_empty() {
            return None;
        }
        let output = self.view_output;
        // Not one editing a light or a camera, named after it, for another:
        // each light gets its own, even two of the same name.
        let reuse = self.nodes.iter().find(|n| n.id == view).is_some_and(|n| {
            matches!(&n.node_type, NodeType::EditPrimitive { edits, kind }
                if edits.is_empty()
                    && (!matches!(
                        kind,
                        crate::core::edit_primitive::EditKind::Light
                            | crate::core::edit_primitive::EditKind::Camera
                    ) || n.locations == paths))
        });
        let id = if reuse {
            view
        } else {
            let at = self
                .nodes
                .iter()
                .find(|n| n.id == view)
                .map(|n| n.position + egui::vec2(0.0, 110.0))
                .unwrap_or_default();
            let id = self.add_node(
                "EditPrimitive".into(),
                NodeType::EditPrimitive {
                    kind: Default::default(),
                    edits: Default::default(),
                },
                at,
            );
            self.add_connection(view, output, id, 0);
            id
        };
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
            n.locations = paths.to_vec();
        }
        self.edit_named_after(id, paths);
        self.view_flag = Some(id);
        self.view_output = 0;
        self.selected_node = Some(id);
        self.selected_nodes = vec![id];
        Some(id)
    }

    /// An Edit Primitive with nothing overridden yet, made to edit `paths`:
    /// its Type the first prim's, and, editing a light or a camera, named
    /// after it (`edit_Area_003` for `/LGT/Area_003`), so the graph reads as
    /// what it edits. A name typed by hand is kept; only its own
    /// (`EditPrimitive2`) or one given here before is replaced.
    fn edit_named_after(&mut self, id: NodeId, paths: &[String]) {
        use crate::core::edit_primitive::{survey, EditKind};
        let Some(n) = self.nodes.iter().find(|n| n.id == id) else {
            return;
        };
        let NodeType::EditPrimitive { edits, .. } = &n.node_type else {
            return;
        };
        if !edits.is_empty() {
            return;
        }
        let own = ui::default_name(&n.node_type);
        let auto = n
            .name
            .strip_prefix(&own)
            .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
            || n.name.starts_with("edit_");
        let (_skip, pass) = without_ice();
        let scene = n
            .inputs
            .first()
            .and_then(|i| i.connected_output)
            .and_then(|(src, out)| self.eval_node_out(src, out, &mut Default::default(), &pass));
        let Some(EvalResult::Named(prims)) = scene else {
            return;
        };
        let list = crate::core::collections::resolved(paths, &prims);
        let (_, first, _) = survey(&prims, &list, EditKind::default());
        let Some(first) = first else {
            return;
        };
        let leaf = paths
            .first()
            .and_then(|p| p.rsplit('/').find(|s| !s.is_empty()))
            .map(str::to_string);
        let name = match (first, leaf) {
            (EditKind::Light | EditKind::Camera, Some(leaf)) if auto => {
                // Two lights of one name in different places: `edit_Area_003`,
                // then `edit_Area_003_2`.
                let base = node_name(&format!("edit_{leaf}"));
                let taken: Vec<&str> = self
                    .nodes
                    .iter()
                    .filter(|n| n.id != id)
                    .map(|n| n.name.as_str())
                    .collect();
                let mut name = base.clone();
                let mut k = 2;
                while taken.contains(&name.as_str()) {
                    name = format!("{base}_{k}");
                    k += 1;
                }
                Some(name)
            }
            _ => None,
        };
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
            if let NodeType::EditPrimitive { kind, .. } = &mut n.node_type {
                *kind = first;
            }
            if let Some(name) = name.filter(|s| !s.is_empty()) {
                n.name = name;
            }
        }
    }

    /// Choose a variant (Variant Select, a Scene Explorer row's right-click):
    /// the viewed operator takes it when it is a Variant in Select, its choice
    /// of that prim's set replaced; else a Variant choosing it is added after
    /// the viewed operator, viewed and selected. Its id.
    pub fn choose_variant(&mut self, choice: crate::core::variant::Choice) -> Option<NodeId> {
        use crate::core::variant::VariantMode;
        let view = self.view_flag?;
        let output = self.view_output;
        let reuse = self.nodes.iter().find(|n| n.id == view).is_some_and(|n| {
            matches!(
                &n.node_type,
                NodeType::Variant {
                    mode: VariantMode::Select,
                    ..
                }
            )
        });
        let id = if reuse {
            view
        } else {
            let at = self
                .nodes
                .iter()
                .find(|n| n.id == view)
                .map(|n| n.position + egui::vec2(0.0, 110.0))
                .unwrap_or_default();
            let id = self.add_node("Variant".into(), NodeType::variant(VariantMode::Select), at);
            self.add_connection(view, output, id, 0);
            id
        };
        if let Some(NodeType::Variant { choices, .. }) =
            self.nodes.iter_mut().find(|n| n.id == id).map(|n| &mut n.node_type)
        {
            choices.retain(|c| !(c.prim == choice.prim && c.set == choice.set));
            choices.push(choice);
        }
        self.view_flag = Some(id);
        self.view_output = 0;
        self.selected_node = Some(id);
        self.selected_nodes = vec![id];
        Some(id)
    }

    /// A Light Linker wired after the operator with the view flag, viewed and
    /// selected (the Light Linker pane's button). Its id; `None` with nothing
    /// viewed.
    pub fn add_light_linker(&mut self) -> Option<NodeId> {
        let view = self.view_flag?;
        let output = self.view_output;
        let at = self
            .nodes
            .iter()
            .find(|n| n.id == view)
            .map(|n| n.position + egui::vec2(0.0, 110.0))
            .unwrap_or_default();
        let id = self.add_node(
            "LightLinker".into(),
            NodeType::LightLinker {
                links: vec![crate::core::light_link::Link::new("", "")],
            },
            at,
        );
        self.add_connection(view, output, id, 0);
        self.view_flag = Some(id);
        self.view_output = 0;
        self.selected_node = Some(id);
        self.selected_nodes = vec![id];
        Some(id)
    }

    /// The Light Linker the Light Linker pane edits: the one selected, else
    /// `kept` (the last it edited) while it is one, else the nearest above
    /// the viewed operator (it too), else the first of the graph.
    pub fn light_linker(&self, kept: Option<NodeId>) -> Option<NodeId> {
        let is = |id: NodeId| {
            self.nodes
                .iter()
                .any(|n| n.id == id && matches!(n.node_type, NodeType::LightLinker { .. }))
        };
        if let Some(id) = self.selected_node.filter(|id| is(*id)) {
            return Some(id);
        }
        if let Some(id) = kept.filter(|id| is(*id)) {
            return Some(id);
        }
        let mut at = self.view_flag;
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = at {
            if !seen.insert(id) {
                break;
            }
            if is(id) {
                return Some(id);
            }
            at = self
                .nodes
                .iter()
                .find(|n| n.id == id)
                .and_then(|n| n.inputs.first())
                .and_then(|i| i.connected_output)
                .map(|(src, _)| src);
        }
        self.nodes
            .iter()
            .find(|n| matches!(n.node_type, NodeType::LightLinker { .. }))
            .map(|n| n.id)
    }

    // 👁️ NEW - VIEW FLAG SYSTEM

    /// Put the view flag on an operator. On the operator that has it already,
    /// the view moves on to its next output, for operators with several (Load
    /// FBX: Clip, Geometry, Rest). The flag never goes off: one operator is
    /// always viewed, as Houdini's display flag.
    /// An operator added after the selected one, as a click in the Tools
    /// pane adds it (as Shake's tool tabs did): below it, fed by its first
    /// output, and feeding what that output fed, the view flag following it
    /// on where the selected one had it. One with no input (a Cube) goes
    /// beside it, on its own. Nothing selected: in the middle of the view.
    /// The operator made is selected.
    pub fn add_after_selected(&mut self, node_type: NodeType) -> NodeId {
        let name = ui::default_name(&node_type);
        let after = self
            .selected_node
            .and_then(|s| self.nodes.iter().find(|n| n.id == s))
            .map(|n| (n.id, n.position, !n.outputs.is_empty()));
        let middle = egui::pos2(
            (self.canvas_size.x / 2.0 - self.pan_offset.x) / self.zoom,
            (self.canvas_size.y / 2.0 - self.pan_offset.y) / self.zoom,
        );
        let pos = match after {
            Some((_, p, _)) => p + egui::vec2(0.0, AFTER),
            None => middle - egui::vec2(80.0, 25.0),
        };
        let id = self.add_node(name, node_type, pos);
        if let Some((from, p, has_out)) = after {
            let goes_in = self
                .nodes
                .iter()
                .find(|n| n.id == id)
                .is_some_and(|n| !n.inputs.is_empty() && !n.outputs.is_empty());
            if goes_in && has_out {
                // What the selected one's first output fed, the new one feeds,
                // moved down out of its way.
                let fed: Vec<Connection> = self
                    .connections
                    .iter()
                    .filter(|c| c.from_node == from && c.from_output == 0)
                    .cloned()
                    .collect();
                for c in &fed {
                    self.remove_connection(c.id);
                    self.add_connection(id, 0, c.to_node, c.to_input);
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == c.to_node) {
                        if n.position.y < pos.y + AFTER {
                            n.position.y += AFTER;
                        }
                    }
                }
                self.add_connection(from, 0, id, 0);
                if self.view_flag == Some(from) {
                    self.set_view_flag(id);
                }
            } else if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                n.position = p + egui::vec2(220.0, 0.0);
            }
        }
        self.selected_node = Some(id);
        self.selected_nodes = vec![id];
        self.selected_connection = None;
        id
    }

    /// An operator dropped in the Viewer: after the operator shown (the view
    /// flag's). One with no input (a light, a camera, a primitive) is merged
    /// with it by a new Merge, which is then shown: it is in the scene at once.
    pub fn add_after_shown(&mut self, node_type: NodeType) -> NodeId {
        if self.view_flag.is_some() {
            self.selected_node = self.view_flag;
        }
        let shown = self
            .view_flag
            .and_then(|v| self.nodes.iter().find(|n| n.id == v))
            .filter(|n| !n.outputs.is_empty())
            .map(|n| (n.id, n.position));
        let id = self.add_after_selected(node_type);
        let source = self
            .nodes
            .iter()
            .find(|n| n.id == id)
            .is_some_and(|n| n.inputs.is_empty() && !n.outputs.is_empty());
        let Some((from, at)) = shown.filter(|_| source) else {
            return id;
        };
        let merge = self.add_node(
            "Merge".into(),
            NodeType::Merge {
                mode: Default::default(),
                inputs: 2,
            },
            at + egui::vec2(0.0, AFTER),
        );
        // What the shown one fed, the Merge feeds, moved down out of its way.
        let fed: Vec<Connection> = self
            .connections
            .iter()
            .filter(|c| c.from_node == from && c.from_output == 0)
            .cloned()
            .collect();
        for c in &fed {
            self.remove_connection(c.id);
            self.add_connection(merge, 0, c.to_node, c.to_input);
            if let Some(n) = self.nodes.iter_mut().find(|n| n.id == c.to_node) {
                if n.position.y < at.y + 2.0 * AFTER {
                    n.position.y += AFTER;
                }
            }
        }
        self.add_connection(from, 0, merge, 0);
        self.add_connection(id, 0, merge, 1);
        self.keep_an_input_free(merge);
        self.set_view_flag(merge);
        self.selected_node = Some(id);
        self.selected_nodes = vec![id];
        id
    }

    /// For a Load USD in Sublayer mode wired straight to others (bypassed ones
    /// passed over): their files, weaker in order down the chain. `None` when
    /// it is not wired, or something else is in the chain (then what comes
    /// in is merged with its stage).
    fn stacked_under(&self, node: &GraphNode, node_type: &NodeType) -> Option<Vec<String>> {
        use crate::usd_scene::LoadMode;
        if node.bypassed
            || !matches!(node_type, NodeType::LoadUsd { mode: LoadMode::Sublayer, path, .. } if !path.trim().is_empty())
        {
            return None;
        }
        let mut at = node.inputs.first()?.connected_output.map(|(src, _)| src)?;
        let mut under = vec![];
        let mut seen = std::collections::HashSet::new();
        loop {
            if !seen.insert(at) {
                return None;
            }
            let n = self.nodes.iter().find(|n| n.id == at)?;
            if !n.bypassed {
                let NodeType::LoadUsd {
                    mode: LoadMode::Sublayer,
                    path,
                    ..
                } = &n.node_type
                else {
                    return None;
                };
                let path = crate::core::vars::expand(path.trim(), &[]);
                if !path.is_empty() {
                    under.push(path);
                }
            }
            match n.inputs.first().and_then(|i| i.connected_output) {
                Some((src, _)) => at = src,
                None => break,
            }
        }
        (!under.is_empty()).then_some(under)
    }

    pub fn set_view_flag(&mut self, node_id: NodeId) {
        let outputs = self
            .nodes
            .iter()
            .find(|n| n.id == node_id)
            .map(|n| n.outputs.len())
            .unwrap_or(0);
        if self.view_flag == Some(node_id) {
            if outputs > 1 {
                self.view_output = (self.view_output + 1) % outputs;
            }
        } else {
            self.view_flag = Some(node_id);
            self.view_output = 0;
        }
    }

    /// Keep one operator viewed while the graph has any. When the viewed one is
    /// gone (deleted, or never set in a file), the view goes to `prefer` if it
    /// is there, else to the last operator nothing is wired from: the end of
    /// the last chain.
    pub fn repair_view_flag(&mut self, prefer: Option<NodeId>) {
        let exists = |id: NodeId| self.nodes.iter().any(|n| n.id == id);
        if self.view_flag.is_some_and(exists) {
            return;
        }
        let end = self
            .nodes
            .iter()
            .rev()
            .find(|n| !self.connections.iter().any(|c| c.from_node == n.id))
            .or(self.nodes.last())
            .map(|n| n.id);
        let next = prefer.filter(|p| exists(*p)).or(end);
        self.view_flag = next;
        self.view_output = 0;
    }

    /// The output of the viewed operator that is viewed, within the outputs it
    /// has.
    pub fn viewed_output(&self) -> usize {
        let n = self
            .view_flag
            .and_then(|id| self.nodes.iter().find(|n| n.id == id))
            .map(|n| n.outputs.len())
            .unwrap_or(1);
        if self.view_output < n {
            self.view_output
        } else {
            0
        }
    }

    /// Lay the graph out top to bottom: each node on the row above the first
    /// node that uses it. Rows are centred on one another and a chain of single
    /// inputs comes out as a straight line. What comes in from the side (a
    /// Material Binding's materials) is laid out left to right instead: to the
    /// left of the node it feeds, on its row, several stacked about it, and
    /// what feeds them further left.
    pub fn auto_layout(&mut self) {
        const DX: f32 = 205.0;
        const DY: f32 = 100.0;
        let n = self.nodes.len();
        if n == 0 {
            return;
        }
        let index: HashMap<NodeId, usize> = self.nodes.iter().enumerate().map(|(i, node)| (node.id, i)).collect();
        let mut parents: Vec<Vec<usize>> = vec![vec![]; n];
        let mut children: Vec<Vec<usize>> = vec![vec![]; n];
        // Into an input on a node's side: (source, node, slot).
        let mut side_wires: Vec<(usize, usize, usize)> = vec![];
        for (i, node) in self.nodes.iter().enumerate() {
            for (slot, input) in node.inputs.iter().enumerate() {
                if let Some(src) = input.connected_output.and_then(|(id, _)| index.get(&id).copied()) {
                    if src == i {
                        continue;
                    }
                    if ui::side_input(node, slot) {
                        side_wires.push((src, i, slot));
                    } else if !parents[i].contains(&src) {
                        parents[i].push(src);
                        children[src].push(i);
                    }
                }
            }
        }
        // Side nodes: used only from the side, or only by side nodes. They
        // are left out of the rows, and placed to the left afterwards.
        let mut side = vec![false; n];
        loop {
            let mut changed = false;
            for i in 0..n {
                if side[i] {
                    continue;
                }
                let fed_side = side_wires.iter().any(|w| w.0 == i);
                let main_kids: Vec<usize> = children[i].clone();
                let all_side = main_kids.iter().all(|c| side[*c]);
                if (fed_side || !main_kids.is_empty()) && all_side && (fed_side || main_kids.iter().any(|c| side[*c])) {
                    side[i] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        // The rows are of the rest.
        let side_parents: Vec<Vec<usize>> = parents.clone();
        for i in 0..n {
            if side[i] {
                parents[i].clear();
                children[i].clear();
            } else {
                parents[i].retain(|p| !side[*p]);
                children[i].retain(|c| !side[*c]);
            }
        }
        // Row: as low as it can go, straight above the first node that
        // uses it, so a branch sits beside the chain it joins instead of
        // every source crowding the top row. The pass count bounds a loop.
        let mut above = vec![0usize; n]; // rows between a node and the bottom
        for _ in 0..n {
            let mut moved = false;
            for i in 0..n {
                let want = children[i].iter().map(|c| above[*c] + 1).max().unwrap_or(0);
                if want > above[i] && want <= n {
                    above[i] = want;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let depth = above.iter().copied().max().unwrap_or(0);
        let row: Vec<usize> = above.iter().map(|a| depth - a).collect();
        let rows = row.iter().copied().max().unwrap_or(0) + 1;
        let mut by_row: Vec<Vec<usize>> = vec![vec![]; rows];
        // Start from the order the nodes already have, left to right.
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|a, b| {
            self.nodes[*a]
                .position
                .x
                .total_cmp(&self.nodes[*b].position.x)
                .then(a.cmp(b))
        });
        for i in order.into_iter().filter(|i| !side[*i]) {
            by_row[row[i]].push(i);
        }

        let mut x = vec![0.0f32; n];
        for members in &by_row {
            for (k, i) in members.iter().enumerate() {
                x[*i] = (k as f32 - (members.len() as f32 - 1.0) * 0.5) * DX;
            }
        }
        // Pull each node towards the middle of its neighbours on the row
        // above, then below, keeping nodes of a row apart.
        let settle = |members: &mut Vec<usize>, x: &mut Vec<f32>, toward: &Vec<Vec<usize>>| {
            let want: HashMap<usize, f32> = members
                .iter()
                .map(|i| {
                    let near = &toward[*i];
                    (
                        *i,
                        if near.is_empty() {
                            x[*i]
                        } else {
                            near.iter().map(|j| x[*j]).sum::<f32>() / near.len() as f32
                        },
                    )
                })
                .collect();
            members.sort_by(|a, b| want[a].total_cmp(&want[b]).then(a.cmp(b)));
            let mut placed: Vec<f32> = vec![];
            for i in members.iter() {
                let at = placed.last().map(|p| want[i].max(p + DX)).unwrap_or(want[i]);
                placed.push(at);
            }
            // Spread evenly about where the row wanted to be.
            let shift =
                members.iter().zip(&placed).map(|(i, p)| want[i] - p).sum::<f32>() / members.len().max(1) as f32;
            for (i, p) in members.iter().zip(&placed) {
                x[*i] = p + shift;
            }
        };
        for _ in 0..3 {
            for r in 1..rows {
                settle(&mut by_row[r], &mut x, &parents);
            }
            for r in (0..rows.saturating_sub(1)).rev() {
                settle(&mut by_row[r], &mut x, &children);
            }
        }
        for r in 1..rows {
            settle(&mut by_row[r], &mut x, &parents);
        }
        let mut y: Vec<f32> = row.iter().map(|r| *r as f32 * DY).collect();
        // The side nodes, left of what they feed: a node's side sources by
        // slot, stacked about its row; what feeds them further left. Moved
        // left again while they would sit on a node already placed.
        let mut placed: Vec<bool> = side.iter().map(|s| !s).collect();
        let free = |x: &Vec<f32>, y: &Vec<f32>, placed: &Vec<bool>, at: (f32, f32)| {
            !(0..n).any(|j| placed[j] && (x[j] - at.0).abs() < DX * 0.9 && (y[j] - at.1).abs() < DY * 0.9)
        };
        let mut todo: Vec<(usize, Vec<usize>)> = vec![];
        for c in 0..n {
            let mut fed: Vec<(usize, usize)> = side_wires
                .iter()
                .filter(|w| w.1 == c && side[w.0])
                .map(|w| (w.2, w.0))
                .collect();
            fed.sort();
            fed.dedup_by_key(|f| f.1);
            if !fed.is_empty() {
                todo.push((c, fed.into_iter().map(|f| f.1).collect()));
            }
        }
        // What feeds side nodes from above, as more to their left.
        let mut queue: Vec<(usize, Vec<usize>)> = todo;
        let mut k = 0;
        while k < queue.len() {
            let (c, sources) = queue[k].clone();
            k += 1;
            let m = sources.len() as f32;
            for (j, s) in sources.iter().enumerate() {
                if placed[*s] {
                    continue;
                }
                let mut at = (x[c] - DX, y[c] + (j as f32 - (m - 1.0) * 0.5) * DY);
                while !free(&x, &y, &placed, at) {
                    at.0 -= DX;
                }
                x[*s] = at.0;
                y[*s] = at.1;
                placed[*s] = true;
                let up: Vec<usize> = side_parents[*s]
                    .iter()
                    .copied()
                    .filter(|p| side[*p] && !placed[*p])
                    .collect();
                if !up.is_empty() {
                    queue.push((*s, up));
                }
            }
        }
        let left = x.iter().copied().fold(f32::MAX, f32::min);
        let top = y.iter().copied().fold(f32::MAX, f32::min);
        for (i, node) in self.nodes.iter_mut().enumerate() {
            node.position = egui::pos2((x[i] - left + 40.0).round(), (y[i] - top + 20.0).round());
        }
        self.frame_request = true;
    }

    /// Paths of the packed primitives on an output socket, with whether each is
    /// picked. Kept until the graph changes: the properties panel asks every
    /// frame.
    pub fn eval_packed(
        &self,
        id: NodeId,
        output: usize,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<Vec<(String, bool)>> {
        type Kept = (u64, usize, usize, Option<Vec<(String, bool)>>);
        static LAST: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
        let key = self.content_hash();
        if let Ok(last) = LAST.lock() {
            if let Some((k, i, o, value)) = &*last {
                if *k == key && *i == id.0 && *o == output {
                    return value.clone();
                }
            }
        }
        let value = match self.eval_node_out(id, output, &mut HashMap::new(), eval_subnet) {
            Some(EvalResult::Named(prims)) => Some(prims.iter().map(|p| (p.path.clone(), p.picked)).collect()),
            _ => None,
        };
        if let Ok(mut last) = LAST.lock() {
            *last = Some((key, id.0, output, value.clone()));
        }
        value
    }

    /// Every prim path of the scene an output puts out: the prims of its stages
    /// (groups, cameras and lights among them), in stage order, then the
    /// primitives made outside a stage. What an operator whose locations name
    /// prims of any kind (Set Attribute) can name.
    pub fn eval_scene_paths(
        &self,
        id: NodeId,
        output: usize,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<Vec<String>> {
        type Kept = (u64, usize, usize, Option<Vec<String>>);
        static LAST: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
        let key = self.content_hash();
        if let Ok(last) = LAST.lock() {
            if let Some((k, i, o, value)) = &*last {
                if *k == key && *i == id.0 && *o == output {
                    return value.clone();
                }
            }
        }
        let value = match self.eval_node_out(id, output, &mut HashMap::new(), eval_subnet) {
            Some(EvalResult::Named(prims)) => Some(scene_paths(&prims)),
            _ => None,
        };
        if let Ok(mut last) = LAST.lock() {
            *last = Some((key, id.0, output, value.clone()));
        }
        value
    }

    /// The collections of the scene an output puts out, for a Properties
    /// panel (`%name` rows). Kept until the graph changes.
    pub fn eval_collections(
        &self,
        id: NodeId,
        output: usize,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Vec<crate::core::collections::Held> {
        type Kept = (u64, usize, usize, Vec<crate::core::collections::Held>);
        static LAST: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
        let key = self.content_hash();
        if let Ok(last) = LAST.lock() {
            if let Some((k, i, o, value)) = &*last {
                if *k == key && *i == id.0 && *o == output {
                    return value.clone();
                }
            }
        }
        let value = crate::core::collections::gather_in(
            self.eval_node_out(id, output, &mut HashMap::new(), eval_subnet)
                .as_ref(),
        );
        if let Ok(mut last) = LAST.lock() {
            *last = Some((key, id.0, output, value.clone()));
        }
        value
    }

    /// The paths of the lights of the scene an output puts out, for a Light
    /// Linker's panel. Kept until the graph changes.
    pub fn eval_light_paths(
        &self,
        id: NodeId,
        output: usize,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Vec<String> {
        type Kept = (u64, usize, usize, Vec<String>);
        static LAST: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
        let key = self.content_hash();
        if let Ok(last) = LAST.lock() {
            if let Some((k, i, o, value)) = &*last {
                if *k == key && *i == id.0 && *o == output {
                    return value.clone();
                }
            }
        }
        let value = match self.eval_node_out(id, output, &mut HashMap::new(), eval_subnet) {
            Some(EvalResult::Named(prims)) => crate::core::light_link::light_paths(&prims),
            _ => vec![],
        };
        if let Ok(mut last) = LAST.lock() {
            *last = Some((key, id.0, output, value.clone()));
        }
        value
    }

    /// What reaches a render operator's input: the cameras, products and
    /// RenderSettings prim of the scene (`core::render::context`), for its
    /// Properties panel. Kept until the graph changes.
    pub fn eval_render_context(
        &self,
        id: NodeId,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> crate::core::render::Context {
        type Kept = (u64, usize, crate::core::render::Context);
        static LAST: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
        let key = self.content_hash();
        if let Ok(last) = LAST.lock() {
            if let Some((k, i, value)) = &*last {
                if *k == key && *i == id.0 {
                    return value.clone();
                }
            }
        }
        let value = self
            .nodes
            .iter()
            .find(|n| n.id == id)
            .and_then(|n| n.inputs.first())
            .and_then(|s| s.connected_output)
            .and_then(|(src, out)| self.eval_node_out(src, out, &mut HashMap::new(), eval_subnet))
            .map(|r| crate::core::render::context(&r))
            .unwrap_or_default();
        if let Ok(mut last) = LAST.lock() {
            *last = Some((key, id.0, value.clone()));
        }
        value
    }

    /// Freeze a node at its result now, or let it cook again. Freezing takes
    /// the results as they are now, where they are cooked; an output not cooked
    /// yet is taken the first time it is asked for.
    pub fn toggle_frozen(&mut self, node_id: NodeId) {
        let Some(n) = self.nodes.iter().find(|n| n.id == node_id) else {
            return;
        };
        let (freezing, outputs) = (!n.frozen, n.outputs.len().max(1));
        self.frozen.forget(node_id);
        if freezing {
            for k in 0..outputs {
                if let Some(r) = self.cook_key(node_id, k).and_then(|key| self.cooked.get(key)) {
                    self.frozen.put(node_id, k, &r);
                }
            }
        }
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == node_id) {
            n.frozen = freezing;
        }
    }

    /// Draw a node's output as a grey wireframe in the Viewer, or stop.
    pub fn toggle_ghost(&mut self, node_id: NodeId) {
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == node_id) {
            n.ghost = !n.ghost;
        }
    }

    pub fn toggle_bypass(&mut self, node_id: NodeId) {
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == node_id) {
            n.bypassed = !n.bypassed;
        }
        self.mark_dirty();
    }

    pub fn has_view_flag(&self, node_id: NodeId) -> bool {
        self.view_flag == Some(node_id)
    }

    /// The operator the Viewer shows: the one with the view flag.
    pub fn get_viewport_node(&self) -> Option<NodeId> {
        self.view_flag
    }

    /// What the Viewer shows, before anything is merged: packed primitives keep
    /// their materials. The viewed output of the viewed operator.
    pub fn evaluate_for_viewport_packed(
        &self,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<EvalResult> {
        let id = self.view_flag?;
        self.eval_node_out(id, self.viewed_output(), &mut HashMap::new(), eval_subnet)
    }

    /// The operator the Viewer shows.
    pub fn display_source(&self) -> Option<NodeId> {
        self.view_flag
    }

    /// Clip produced by one node, if it produces animation. Clip operators
    /// never go through subnets, so no subnet evaluator is needed.
    pub fn eval_anim(&self, id: NodeId) -> Option<std::sync::Arc<crate::core::anim::AnimData>> {
        self.eval_anim_out(id, 0)
    }

    /// Clip on one output socket of a node.
    pub fn eval_anim_out(&self, id: NodeId, output: usize) -> Option<std::sync::Arc<crate::core::anim::AnimData>> {
        let passthrough = |_: IceGraphId, mesh: &crate::core::geo::Geo, _: &[crate::ice::Reference]| mesh.clone();
        let mut cache = HashMap::new();
        match self.eval_anim_node(id, output, &mut cache, &passthrough)? {
            EvalResult::Anim(a) => Some(a),
            _ => None,
        }
    }

    /// Like `eval_node`, but stops as soon as a branch is known not to be
    /// animation, so asking a mesh node for its clip does not cook the mesh.
    fn eval_anim_node(
        &self,
        id: NodeId,
        output: usize,
        cache: &mut EvalCache,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<EvalResult> {
        let node = self.nodes.iter().find(|n| n.id == id)?;
        match &node.node_type {
            _ if node.bypassed => {
                let (src, out) = node.inputs.first()?.connected_output?;
                self.eval_anim_node(src, out, cache, eval_subnet)
            }
            t if t.is_anim() => self.eval_node_out(id, output, cache, eval_subnet),
            NodeType::Placeholder { .. } => {
                let (src, out) = node.inputs.get(output)?.connected_output?;
                self.eval_anim_node(src, out, cache, eval_subnet)
            }
            NodeType::PassThrough => {
                let (src, out) = node.inputs.first()?.connected_output?;
                self.eval_anim_node(src, out, cache, eval_subnet)
            }
            // Transform passes a clip on when it is given one; so do the
            // operators that place things in time, and a compound whose graph
            // gives one (Full Human's guides).
            NodeType::Transform { .. }
            | NodeType::LocalAnimation { .. }
            | NodeType::MergeAnimation { .. }
            | NodeType::Compound { .. } => match self.eval_node_out(id, output, cache, eval_subnet) {
                Some(r @ EvalResult::Anim(_)) => Some(r),
                _ => None,
            },
            _ => None,
        }
    }

    // Recursive bottom-up evaluator — follows the full chain.
    pub fn eval_node(
        &self,
        id: NodeId,
        cache: &mut EvalCache,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<EvalResult> {
        self.eval_node_out(id, 0, cache, eval_subnet)
    }

    /// What each ICE graph computes now (`IceGraphStore::cook_keys`): ICE
    /// operators are kept by it. Said before cooking, after the ICE graphs may
    /// have changed.
    pub fn know_ice(&self, subnets: &crate::ice::IceGraphStore) {
        if let Ok(mut k) = self.ice_keys.0.lock() {
            k.keys = subnets.cook_keys();
            k.stale = false;
        }
    }

    /// The key an output's result is kept under: the node's parameters, whether
    /// it is bypassed, which output, and the keys of what is wired into it.
    /// Files read are keyed by when they were last written; Body Collide by the
    /// solves finished so far; an ICE operator by what its graph computes
    /// (`know_ice`). None for what cannot be keyed (an ICE operator whose
    /// graph's key is not known, and what comes after one).
    pub fn cook_key(&self, id: NodeId, output: usize) -> Option<u64> {
        self.cook_key_depth(id, output, 0)
    }

    fn cook_key_depth(&self, id: NodeId, output: usize, depth: usize) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        if depth > 256 {
            return None;
        }
        let node = self.nodes.iter().find(|n| n.id == id)?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // A frozen node is what it held: nothing above it counts.
        if node.frozen {
            ("frozen", id.0, output, self.frozen.epoch(id)).hash(&mut h);
            return Some(h.finish());
        }
        if let NodeType::Ice { id: graph, .. } = &node.node_type {
            ("ice", self.ice_keys.get(*graph)?).hash(&mut h);
            // Cooked with its groom left out, for a Viewer hiding curves:
            // kept apart from the whole groom.
            crate::core::groom_ice::light().hash(&mut h);
        }
        // `$OPNAME` in its paths is its name; `{name}` what comes down to it
        // (keyed through the inputs' keys).
        let _operator = self.reading(node);
        // Operators that place things in time are keyed by what they cook.
        if !node.bypassed {
            if let Some(k) = self.time_key(node, output, depth) {
                return k;
            }
        }
        // Keyed parameters as at the playhead.
        let animated = self.animated_type(node);
        match &*animated {
            // Edit Poly's result is its operations on its input. The selection
            // being built, and which operation is open, change only what the
            // Viewer shows: picking polygons cooks nothing again.
            NodeType::EditPoly { ops, .. } => ("EditPoly", serde_json::to_string(ops).ok()?).hash(&mut h),
            // Which landmark is selected changes only the Viewer.
            NodeType::WrapLandmarks { settings } => ("WrapLandmarks", settings.key()).hash(&mut h),
            // The brush changes only the Viewer.
            NodeType::GroomBrushes { session } => (
                "GroomBrushes",
                serde_json::to_string(&(&session.layers, &session.made)).ok()?,
            )
                .hash(&mut h),
            // Text with variables reads what they are: its name for $OPNAME
            // (the others change the revision).
            other => {
                let text = serde_json::to_string(other).ok()?;
                if text.contains('$') {
                    node.name.hash(&mut h);
                }
                text.hash(&mut h)
            }
        }
        (node.bypassed, output).hash(&mut h);
        node.locations.hash(&mut h);
        match &node.node_type {
            // Its path with its variables put in: the file it reads.
            NodeType::LoadFbx { path, .. } | NodeType::LoadFbxMesh { path } => {
                let path = crate::core::vars::expand(path.trim(), &[]);
                (file_stamp(&path), &path).hash(&mut h)
            }
            // The file of this frame: a sequence cooks again at each frame.
            NodeType::LoadImage { path, colour } => {
                let path = crate::core::image_file::path_at(path, self.frame().round() as i64);
                (file_stamp(&path), &path, colour).hash(&mut h)
            }
            NodeType::LoadVdb { path, .. } => {
                let path = crate::core::image_file::path_at(path, self.frame().round() as i64);
                (file_stamp(&path), &path).hash(&mut h)
            }
            // A stage read in the background gives more when its boxes,
            // then the whole of it, are read.
            // Its path with its variables put in: the file it reads.
            NodeType::LoadUsd { path, convert, .. } => {
                let path = crate::core::vars::expand(path.trim(), &[]);
                (file_stamp(&path), &path, crate::usd_scene::generation()).hash(&mut h);
                // A stage that changes over time: at each frame.
                if crate::usd_scene::animated(&path, *convert) {
                    self.frame().to_bits().hash(&mut h);
                }
            }
            // The files it loads, as Load USD's: at each frame when one moves.
            NodeType::GatherAssets {
                source,
                location,
                overrides,
                added,
                snapshots,
                ..
            } => {
                let items = crate::core::gather::snapshot(snapshots, source).map_or(&[][..], |s| &s.items[..]);
                crate::usd_scene::generation().hash(&mut h);
                let mut moves = false;
                for r in crate::core::gather::resolve(items, overrides, location, added) {
                    (file_stamp(&r.file), &r.file).hash(&mut h);
                    moves |= r.status.loads() && crate::usd_scene::animated(&r.file, false);
                }
                if moves {
                    self.frame().to_bits().hash(&mut h);
                }
            }
            NodeType::LoadFbxDir { dir, index, .. } => {
                let file = crate::fbx_loader::list_fbx(dir).get(*index as usize).cloned();
                file.as_ref()
                    .and_then(|f| file_stamp(&f.to_string_lossy()))
                    .hash(&mut h);
                file.hash(&mut h);
            }
            NodeType::Ragdoll { .. } => crate::ragdoll::generation().hash(&mut h),
            // The stage it composes again is read in the background too.
            NodeType::Variant { .. } => crate::usd_scene::generation().hash(&mut h),
            // The mesh skinned at the playhead.
            NodeType::DeltaMush { .. } | NodeType::RigidSkin => self.frame().to_bits().hash(&mut h),
            // A material is named by its operator.
            NodeType::Material { .. } | NodeType::MaterialX { .. } => node.name.hash(&mut h),
            // A compound by the definition it cooks (a locked one follows the
            // library's), and the name `{instance}` reads inside.
            NodeType::Compound { .. } => {
                compound::with_definition(&node.node_type, |d| d.hash()).hash(&mut h);
                node.name.hash(&mut h);
            }
            // What came into the instance's port: its key, or nothing to key.
            NodeType::CompoundInput { name } => match self.fed.as_ref().and_then(|f| f.port(name)) {
                Some(p) if p.result.is_some() => p.key?.hash(&mut h),
                _ => 0u8.hash(&mut h),
            },
            _ => {}
        }
        // Inside a compound, every operator reads what the instance gives.
        if let Some(fed) = &self.fed {
            fed.above.hash(&mut h);
        }
        for input in &node.inputs {
            match input.connected_output {
                Some((src, out)) => self.cook_key_depth(src, out, depth + 1)?.hash(&mut h),
                None => 0u8.hash(&mut h),
            }
        }
        Some(h.finish())
    }

    /// Evaluate one output socket of a node. Each input is taken from the
    /// output socket it is wired to.
    pub fn eval_node_out(
        &self,
        id: NodeId,
        output: usize,
        cache: &mut EvalCache,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<EvalResult> {
        if let Some(cached) = cache.get(&(id, output)) {
            return cached.clone();
        }
        // A frozen node gives what it held, cooking once if it holds nothing
        // yet (just frozen, or a graph just opened).
        if self.nodes.iter().any(|n| n.id == id && n.frozen) {
            if let Some(kept) = self.frozen.get(id, output) {
                cache.insert((id, output), kept.clone());
                return kept;
            }
            let result = self.cook(id, output, cache, eval_subnet);
            self.frozen.put(id, output, &result);
            return result;
        }
        // Cooked before, and nothing it depends on changed since.
        let key = self.cook_key(id, output);
        if let Some(kept) = key.and_then(|k| self.cooked.get(k)) {
            cache.insert((id, output), kept.clone());
            return kept;
        }
        let result = self.cook(id, output, cache, eval_subnet);
        // An ICE operator's graph ran with the key it was kept by.
        if let Some(NodeType::Ice { id: graph, .. }) = self.nodes.iter().find(|n| n.id == id).map(|n| &n.node_type) {
            self.ice_keys.ran(*graph, crate::ice::ran(*graph));
        }
        // Not what was cooked with ICE left out: kept, it would be what
        // everyone is given, the Viewer too.
        if let Some(k) = key.filter(|_| !self.ice_keys.stale() && !SKIPPING.with(|s| s.get())) {
            self.cooked.put(k, &result);
        }
        result
    }

    fn cook(
        &self,
        id: NodeId,
        output: usize,
        cache: &mut EvalCache,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<EvalResult> {
        let node = self.nodes.iter().find(|n| n.id == id)?;
        // Operators that place things in time.
        if !node.bypassed {
            match &node.node_type {
                NodeType::LocalAnimation { .. } => {
                    let r = self.cook_local(node, cache, eval_subnet);
                    cache.insert((id, output), r.clone());
                    return r;
                }
                NodeType::MergeAnimation { .. } => {
                    let r = self.cook_merge_animation(node, eval_subnet);
                    cache.insert((id, output), r.clone());
                    return r;
                }
                _ => {}
            }
        }
        self.cook_as(id, output, cache, eval_subnet, None)
    }

    /// Cook an output, with `as_type` in place of the node's parameters when
    /// given (Local Animation's): that result is not kept as the node's own.
    pub(crate) fn cook_as(
        &self,
        id: NodeId,
        output: usize,
        cache: &mut EvalCache,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
        as_type: Option<&NodeType>,
    ) -> Option<EvalResult> {
        let node = self.nodes.iter().find(|n| n.id == id)?;
        let own = as_type.is_none();
        // Keyed parameters at the playhead.
        let animated = match as_type {
            Some(t) => std::borrow::Cow::Borrowed(t),
            None => self.animated_type(node),
        };
        let node_type: &NodeType = &animated;

        // A placeholder hands each input to the output of the same number;
        // a Pass Through its one input to its one output.
        if matches!(
            *node_type,
            NodeType::Placeholder { .. } | NodeType::PassThrough | NodeType::CompoundOutput { .. }
        ) {
            let result = node
                .inputs
                .get(output)
                .and_then(|s| s.connected_output)
                .and_then(|(src, out)| self.eval_node_out(src, out, cache, eval_subnet));
            if own {
                cache.insert((id, output), result.clone());
            }
            return result;
        }

        // Inside a compound, a Compound Input gives what came into the
        // instance's port of its name.
        if let NodeType::CompoundInput { name } = node_type {
            let result = self.fed_port(name);
            if own {
                cache.insert((id, output), result.clone());
            }
            return result;
        }
        // A compound instance cooks the graph inside it, fed its inputs.
        if matches!(node_type, NodeType::Compound { .. }) && !node.bypassed {
            let started = std::time::Instant::now();
            let _operator = self.reading(node);
            let result = self.cook_compound(node, node_type, output, cache, eval_subnet);
            self.cook_times.put(id, started.elapsed().as_secs_f64() * 1000.0);
            if own {
                cache.insert((id, output), result.clone());
            }
            return result;
        }

        // Load USD over Load USDs (Sublayer, wired straight one to the next):
        // one layer stack, those above not cooked, each file read once.
        if let Some(under) = self.stacked_under(node, node_type) {
            let NodeType::LoadUsd {
                path,
                mode,
                location,
                prim,
                convert,
                mask,
                payloads,
            } = node_type
            else {
                unreachable!()
            };
            let path = crate::core::vars::expand(path.trim(), &[]);
            let frame = self.node_frame(node);
            let result = crate::usd_scene::cooking_at(frame, self.scene.fps(), || {
                nodes::load_stage_over(
                    &path,
                    &under,
                    *convert,
                    &Default::default(),
                    mask,
                    payloads,
                    *mode,
                    location,
                    prim,
                )
                .map(EvalResult::Named)
            });
            if own {
                cache.insert((id, output), result.clone());
            }
            return result;
        }

        // An ICE operator's inputs keep their numbers (its references are
        // read by number): one with nothing wired is no primitives.
        let ice = matches!(node_type, NodeType::Ice { .. });
        // An image operator's Mask: kept aside, applied to what it makes.
        let mask_at = node_type
            .takes_mask()
            .then(|| node.inputs.iter().position(|s| s.name == "Mask"))
            .flatten();
        let mask = mask_at
            .and_then(|k| node.inputs[k].connected_output)
            .and_then(|(src, out)| self.eval_node_out(src, out, cache, eval_subnet));
        let inputs: Vec<EvalResult> = node
            .inputs
            .iter()
            .enumerate()
            .filter(|(k, _)| Some(*k) != mask_at)
            .map(|(_, s)| s)
            .filter_map(|s| {
                let r = s
                    .connected_output
                    .and_then(|(src, out)| self.eval_node_out(src, out, cache, eval_subnet));
                if ice {
                    Some(r.unwrap_or(EvalResult::Named(vec![])))
                } else {
                    r
                }
            })
            .collect();
        // Its own time: from when its inputs are in.
        let started = std::time::Instant::now();
        // `$OPNAME` in its text is its name while it cooks; `{name}` what
        // comes down the wires to it.
        let _operator = self.reading(node);
        // Its Prims Location list, `%name` rows put in from the collections
        // coming in.
        let locs = crate::core::collections::resolved_in(&node.locations, inputs.first());

        let result = if node.bypassed {
            node.inputs
                .first()
                .and_then(|s| s.connected_output)
                .and_then(|(src, out)| self.eval_node_out(src, out, cache, eval_subnet))
        } else if let NodeType::MaterialBinding {
            library,
            bindings,
            options,
            ..
        } = node_type
        {
            // Each input by its number: the scene, then one material each.
            let mut ports: Vec<Option<EvalResult>> = vec![];
            for s in &node.inputs {
                ports.push(
                    s.connected_output
                        .and_then(|(src, out)| self.eval_node_out(src, out, cache, eval_subnet)),
                );
            }
            let materials: Vec<_> = ports
                .iter()
                .skip(1)
                .map(|r| match r {
                    Some(EvalResult::Material(m)) => Some(m.clone()),
                    _ => None,
                })
                .collect();
            Some(crate::core::material::bind(
                ports.first().and_then(|r| r.as_ref()),
                &materials,
                library,
                &locs,
                bindings,
                options,
            ))
        } else if crate::core::rig::node::is_rig(node_type) {
            // Each input by its port: a Rig Guide's mesh and guides are both
            // optional.
            let ports: Vec<Option<EvalResult>> = node
                .inputs
                .iter()
                .map(|s| {
                    s.connected_output
                        .and_then(|(src, out)| self.eval_node_out(src, out, cache, eval_subnet))
                })
                .collect();
            crate::core::rig::node::cook(node_type, &ports, self.now())
        } else if let NodeType::Reparent {
            parent,
            mode,
            keep_world,
        } = node_type
        {
            // The whole scene needs no locations.
            inputs
                .first()
                .map(|r| crate::core::reparent::reparent(r, &locs, parent, *mode, *keep_world))
        } else if let NodeType::Rename {
            find,
            replace,
            prefix,
            suffix,
        } = node_type
        {
            inputs
                .first()
                .map(|r| crate::core::rename::rename(r, &locs, find, replace, prefix, suffix))
        } else if let NodeType::Duplicate { copies } = node_type {
            inputs.first().map(|r| crate::core::rename::duplicate(r, &locs, copies))
        } else if let NodeType::Variant {
            mode: crate::core::variant::VariantMode::Create,
            location,
            set,
            names,
            selected,
            ..
        } = node_type
        {
            // Each input by its number: the scene, then one variant each.
            let mut ports: Vec<Option<EvalResult>> = vec![];
            for s in &node.inputs {
                ports.push(
                    s.connected_output
                        .and_then(|(src, out)| self.eval_node_out(src, out, cache, eval_subnet)),
                );
            }
            let made = crate::core::variant::create(
                ports.first().and_then(|r| r.as_ref()),
                ports.get(1..).unwrap_or_default(),
                location,
                set,
                names,
                selected,
            );
            crate::core::variant::noted(node.id, made.notes);
            Some(made.result)
        } else if let NodeType::Variant { choices, .. } = node_type {
            // The stage composed again at the frame cooked, when it changes
            // over time.
            let frame = self.node_frame(node);
            let first = inputs.first();
            crate::usd_scene::cooking_at(frame, self.scene.fps(), || {
                first.map(|r| {
                    let s = crate::core::variant::select(r, choices);
                    crate::core::variant::noted(node.id, s.notes);
                    s.result
                })
            })
        } else if crate::core::locations::takes_locations(node_type) && crate::core::locations::is_set(&locs) {
            // The operator works on the primitives its Prims Location tab
            // lists; what comes after it sees the picks that came in.
            use crate::core::locations;
            let first = inputs.first()?;
            match node_type {
                NodeType::PrunePrims { keep, .. } => Some(locations::prune(first, &locs, *keep)),
                // Set Attribute names prims, groups and other prims without
                // geometry among them: it reads the list itself.
                NodeType::SetAttribute { rows } => Some(crate::core::set_attribute::set_attributes(first, rows, &locs)),
                NodeType::GeometryRenderSettings { values } => {
                    Some(crate::core::render::geometry_settings(first, values, &locs))
                }
                NodeType::EditPrimitive { kind, edits } => {
                    Some(crate::core::edit_primitive::edit(first, &locs, *kind, edits))
                }
                t => {
                    let mut targeted = inputs.clone();
                    targeted[0] = locations::target(first, &locs);
                    evaluate_node_type(t, &targeted, eval_subnet, output).map(|r| locations::restore_picks(r, first))
                }
            }
        } else {
            // A stage that changes over time, at the frame cooked.
            let frame = self.node_frame(node);
            crate::usd_scene::cooking_at(frame, self.scene.fps(), || {
                evaluate_node_type(node_type, &inputs, eval_subnet, output)
            })
        };
        // A material is named by its operator; its files' variables are put
        // in as it cooks (renderers read `$JOB` as it is).
        let result = match (node_type, result) {
            (NodeType::Material { surface }, Some(EvalResult::Material(_))) => {
                Some(EvalResult::Material(std::sync::Arc::new(
                    crate::core::material::Material::new(&node.name, &surface.with_variables_put_in()),
                )))
            }
            (NodeType::MaterialX { graph }, Some(EvalResult::Material(_))) => Some(EvalResult::Material(
                std::sync::Arc::new(crate::core::material::Material::from_graph(
                    &node.name,
                    &crate::materialx::with_variables_put_in(graph),
                )),
            )),
            (_, r) => r,
        };
        // Masked: the change only where the mask is.
        let result = match (&mask, result, inputs.first()) {
            (
                Some(EvalResult::Image(m, mspace)),
                Some(EvalResult::Image(after, space)),
                Some(EvalResult::Image(b, bspace)),
            ) if !node.bypassed => {
                use crate::core::image_ops as ops;
                match (ops::working(b, bspace), ops::working(m, mspace)) {
                    (Ok(b), Ok(m)) => Some(EvalResult::Image(
                        std::sync::Arc::new(ops::masked(&b, &after, &m)),
                        space,
                    )),
                    _ => Some(EvalResult::Image(after, space)),
                }
            }
            (_, r, _) => r,
        };
        // A point instancer's copies follow its points, whatever moved them.
        let result = result.map(crate::core::instancing::sync);
        self.cook_times.put(id, started.elapsed().as_secs_f64() * 1000.0);
        if own {
            cache.insert((id, output), result.clone());
        }
        result
    }

    // The scene
    /// The scene at the view flag: the operator it is read from, its name, and
    /// what its viewed output puts out. The Viewer draws it, the Scene Explorer
    /// lists it, the Primitive Inspector shows it.
    pub fn evaluate_scene(
        &self,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<(NodeId, String, EvalResult)> {
        self.evaluate_scene_at(self.display_source()?, eval_subnet)
    }

    /// `evaluate_scene` for operator `id`: its first output, or the one viewed
    /// when it has the view flag. For a Scene Explorer or Primitive Inspector
    /// tab following the selection or a pin.
    pub fn evaluate_scene_at(
        &self,
        id: NodeId,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> Option<(NodeId, String, EvalResult)> {
        let name = self.nodes.iter().find(|n| n.id == id)?.name.clone();
        let output = if self.view_flag == Some(id) {
            self.viewed_output()
        } else {
            0
        };
        let result = self.eval_node_out(id, output, &mut HashMap::new(), eval_subnet)?;
        Some((id, name, result))
    }

    /// Clips the viewport should draw: the viewed node's clip, or one per
    /// output when the viewed node is a Split.
    pub fn display_clips(&self) -> Vec<std::sync::Arc<crate::core::anim::AnimData>> {
        let Some(id) = self.get_viewport_node() else {
            return vec![];
        };
        let Some(node) = self.nodes.iter().find(|n| n.id == id) else {
            return vec![];
        };
        let clips: Vec<_> = match &node.node_type {
            NodeType::SplitSkeleton { picks } => (0..picks.len()).filter_map(|o| self.eval_anim_out(id, o)).collect(),
            _ => self.eval_anim_out(id, self.viewed_output()).into_iter().collect(),
        };
        // Body Collide can show the bodies it collides instead of the skin.
        let bodies = self.body_collide_node().and_then(|n| match &n.node_type {
            NodeType::Ragdoll { settings, view, .. } => Some((*view, settings.detail)),
            _ => None,
        });
        match bodies {
            Some((view @ (BodyView::Pieces | BodyView::Hulls), detail)) => clips
                .into_iter()
                .map(|c| {
                    let key = format!("bodies:{view:?}:{detail}");
                    crate::core::anim::memo(&key, Some(&c), || {
                        Some(crate::ragdoll::calamari(&c, view == BodyView::Hulls, detail))
                    })
                    .unwrap_or(c)
                })
                .collect(),
            _ => clips,
        }
    }

    /// The Body Collide node the viewed clip comes through, if any: the viewed
    /// node itself or the nearest one upstream along clips.
    fn body_collide_node(&self) -> Option<&GraphNode> {
        let mut id = self.display_source()?;
        let mut node = self.nodes.iter().find(|n| n.id == id)?;
        for _ in 0..64 {
            if !node.node_type.passes_clips() {
                return None;
            }
            if matches!(node.node_type, NodeType::Ragdoll { .. }) && !node.bypassed {
                return Some(node);
            }
            id = node.inputs.first()?.connected_output?.0;
            node = self.nodes.iter().find(|n| n.id == id)?;
        }
        None
    }

    /// The mesh the viewed clip was kept out of, to draw with it: the collider
    /// of the Ragdoll node that is viewed, or of the nearest one upstream of
    /// the viewed node.
    pub fn display_collider(&self) -> Option<std::sync::Arc<MeshData>> {
        let node = self.body_collide_node()?;
        let (src, out) = node.inputs.get(1)?.connected_output?;
        let passthrough = |_: IceGraphId, mesh: &crate::core::geo::Geo, _: &[crate::ice::Reference]| mesh.clone();
        self.eval_node_out(src, out, &mut HashMap::new(), &passthrough)
            .map(|r| r.shared_mesh())
    }

    /// The clip and the collider that reach a Ragdoll node.
    pub fn ragdoll_inputs(
        &self,
        id: NodeId,
    ) -> (
        Option<std::sync::Arc<crate::core::anim::AnimData>>,
        Option<std::sync::Arc<MeshData>>,
    ) {
        let Some(node) = self.nodes.iter().find(|n| n.id == id) else {
            return (None, None);
        };
        let passthrough = |_: IceGraphId, mesh: &crate::core::geo::Geo, _: &[crate::ice::Reference]| mesh.clone();
        let mut cache = HashMap::new();
        let input = |k: usize, cache: &mut EvalCache| {
            node.inputs
                .get(k)
                .and_then(|s| s.connected_output)
                .and_then(|(src, out)| self.eval_node_out(src, out, cache, &passthrough))
        };
        let clip = match input(0, &mut cache) {
            Some(EvalResult::Anim(a)) => Some(a),
            _ => None,
        };
        let collider = match input(1, &mut cache) {
            Some(EvalResult::Anim(_)) | None => None,
            Some(r) => Some(r.shared_mesh()),
        };
        (clip, collider)
    }

    /// Merge, Material Binding and the ICE operator keep an input free: wiring
    /// the last one adds another.
    pub fn keep_an_input_free(&mut self, id: NodeId) {
        let Some(node) = self.nodes.iter_mut().find(|n| n.id == id) else {
            return;
        };
        let full = node.inputs.last().is_some_and(|s| s.connected_output.is_some());
        let n = node.inputs.len() as u32;
        match &mut node.node_type {
            // Its inputs after the scene are materials.
            NodeType::MaterialBinding { inputs, .. } if full && n > 1 => *inputs = n,
            NodeType::Merge { inputs, .. }
            | NodeType::MergeAnimation { inputs, .. }
            | NodeType::ImageMerge { inputs, .. }
            | NodeType::RenderNode { inputs, .. }
                if full =>
            {
                *inputs = n + 1
            }
            // The geometry, then its references: one more reference.
            NodeType::Ice { references, .. } if full => *references = n,
            // Create's variants: one more.
            NodeType::Variant {
                mode: crate::core::variant::VariantMode::Create,
                names,
                ..
            } if full && n > 1 => {
                while names.len() < n as usize {
                    let k = names.len() + 1;
                    names.push(format!("variant{k}"));
                }
            }
            _ => return,
        }
        self.sync_sockets(id);
    }

    /// The materials coming into a Material Binding, by input (its name, if a
    /// material is wired there), and those of the scene coming in, by path:
    /// what its rows can bind.
    pub fn binding_inputs(
        &self,
        id: NodeId,
        eval_subnet: &impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
    ) -> (
        Vec<Option<std::sync::Arc<crate::core::material::Material>>>,
        Vec<String>,
    ) {
        let Some(node) = self.nodes.iter().find(|n| n.id == id) else {
            return (vec![], vec![]);
        };
        let mut cache = HashMap::new();
        let mut eval = |k: usize| {
            node.inputs
                .get(k)
                .and_then(|s| s.connected_output)
                .and_then(|(src, out)| self.eval_node_out(src, out, &mut cache, eval_subnet))
        };
        let scene = eval(0)
            .map(|r| crate::core::material::scene_materials(&r))
            .unwrap_or_default();
        let materials = (1..node.inputs.len())
            .map(|k| match eval(k) {
                Some(EvalResult::Material(m)) => Some(m),
                _ => None,
            })
            .collect();
        (materials, scene)
    }

    /// Make a node's sockets match its type again after its parameters changed
    /// the socket count, and drop wires to sockets that are gone.
    pub fn sync_sockets(&mut self, id: NodeId) {
        let Some(node) = self.nodes.iter_mut().find(|n| n.id == id) else {
            return;
        };
        let (inputs, outputs) = Self::create_sockets(&node.node_type);
        let same = |a: &[String], b: &[String]| a == b;
        let names_in: Vec<String> = inputs.iter().map(|s| s.name.clone()).collect();
        let had_in: Vec<String> = node.inputs.iter().map(|s| s.name.clone()).collect();
        let names_out: Vec<String> = outputs.iter().map(|s| s.name.clone()).collect();
        let had_out: Vec<String> = node.outputs.iter().map(|s| s.name.clone()).collect();
        if same(&names_in, &had_in) && same(&names_out, &had_out) {
            return;
        }
        // Names follow; wires stay on the sockets that are still there.
        let (count_in, count_out) = (inputs.len(), outputs.len());
        let kept: Vec<Option<(NodeId, usize)>> = node.inputs.iter().map(|s| s.connected_output).collect();
        node.inputs = inputs;
        for (k, s) in node.inputs.iter_mut().enumerate() {
            s.connected_output = kept.get(k).copied().flatten();
        }
        node.outputs = outputs;
        let dead: Vec<ConnectionId> = self
            .connections
            .iter()
            .filter(|c| {
                (c.from_node == id && c.from_output >= count_out) || (c.to_node == id && c.to_input >= count_in)
            })
            .map(|c| c.id)
            .collect();
        for cid in dead {
            self.remove_connection(cid);
        }
        self.mark_dirty();
    }
}
#[cfg(test)]
mod unique_names {
    use super::*;

    #[test]
    fn operators_from_the_menus_are_numbered_and_names_never_repeat() {
        let mut g = NodeGraphState::default();
        let at = egui::pos2(0.0, 0.0);
        let merge = || NodeType::merge();
        let a = g.add_node(ui::default_name(&merge()), merge(), at);
        let b = g.add_node(ui::default_name(&merge()), merge(), at);
        let name = |g: &NodeGraphState, id| g.nodes.iter().find(|n| n.id == id).unwrap().name.clone();
        assert_eq!((name(&g, a), name(&g, b)), ("Merge1".into(), "Merge2".into()));
        // A name of its own kept; taken, numbered from its stem
        let t = g.add_node("Teapot".into(), NodeType::cube(1.0), at);
        let t2 = g.add_node("Teapot".into(), NodeType::cube(1.0), at);
        let m = g.add_node("Merge2".into(), merge(), at);
        assert_eq!(
            (name(&g, t), name(&g, t2), name(&g, m)),
            ("Teapot".into(), "Teapot1".into(), "Merge3".into())
        );
        // The lowest number free
        g.nodes.retain(|n| n.id != a);
        let c = g.add_node(ui::default_name(&merge()), merge(), at);
        assert_eq!(name(&g, c), "Merge1");
        // Kept as saved when free; a repeat numbered
        let k = g.add_node_kept("Merge".into(), merge(), at);
        let k2 = g.add_node_kept("Merge".into(), merge(), at);
        assert_eq!((name(&g, k), name(&g, k2)), ("Merge".into(), "Merge4".into()));
        assert_eq!(g.free_name("Teapot", t), "Teapot");
        assert_eq!(g.free_name("Teapot", k), "Teapot2");
        assert_eq!(node_name("a b/c.d:e"), "a_b_c_d_e");
        let mut names: Vec<&str> = g.nodes.iter().map(|n| n.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), g.nodes.len());
    }
}

#[cfg(test)]
mod cook_tests {
    use super::*;
    use std::sync::Arc;

    fn pass(_: IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]) -> crate::core::geo::Geo {
        m.clone()
    }

    /// A Pass Through hands on what comes in, geometry or a clip, unchanged;
    /// with nothing in, nothing comes out.
    #[test]
    fn a_pass_through_changes_nothing() {
        assert_eq!(node_name("Pass Through\tnode"), "Pass_Through_node");
        let mut g = NodeGraphState::default();
        let p = |y: f32| egui::pos2(0.0, y);
        let cube = g.add_node("Cube".into(), NodeType::cube(2.0), p(0.0));
        let via = g.add_node("Via".into(), NodeType::PassThrough, p(100.0));
        assert_eq!(
            (g.nodes[1].inputs.len(), g.nodes[1].outputs.len()),
            (1, 1),
            "one input, one output"
        );
        assert!(g.eval_node(via, &mut Default::default(), &pass).is_none());
        g.add_connection(cube, 0, via, 0);
        let a = g.eval_node(cube, &mut Default::default(), &pass).unwrap().into_mesh();
        let b = g.eval_node(via, &mut Default::default(), &pass).unwrap().into_mesh();
        assert_eq!(a.vertices, b.vertices);
        let walk = g.add_node(
            "Walk".into(),
            NodeType::TestClip {
                seconds: 0.5,
                fps_num: 30,
                fps_den: 1,
            },
            p(200.0),
        );
        let clip_via = g.add_node("Clip via".into(), NodeType::PassThrough, p(300.0));
        assert_eq!(
            g.nodes.iter().find(|n| n.id == clip_via).unwrap().name,
            "Clip_via",
            "a space typed is an underscore"
        );
        g.add_connection(walk, 0, clip_via, 0);
        let (w, v) = (
            g.eval_anim(walk).unwrap(),
            g.eval_anim(clip_via).expect("the clip comes through"),
        );
        assert_eq!(w.joints.len(), v.joints.len());
    }

    /// A result is cooked once and handed out again until the node or something
    /// above it changes; what does not depend on the change is not cooked
    /// again.
    #[test]
    fn results_are_kept_until_what_they_depend_on_changes() {
        let mut g = NodeGraphState::default();
        let p = |y: f32| egui::pos2(0.0, y);
        let walk = g.add_node(
            "Walk".into(),
            NodeType::TestClip {
                seconds: 0.7,
                fps_num: 30,
                fps_den: 1,
            },
            p(0.0),
        );
        let place = g.add_node(
            "Place".into(),
            NodeType::Transform {
                translation: glam::Vec3::ZERO,
                rotation: glam::Vec3::ZERO,
                scale: glam::Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            p(100.0),
        );
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: String::new(),
                xform: Default::default(),
            },
            p(200.0),
        );
        g.add_connection(walk, 0, place, 0);

        let a = g.eval_anim(place).unwrap();
        let cube_a = g.eval_node(cube, &mut Default::default(), &pass).unwrap();
        // Asked again: the same result, not a new one.
        assert!(Arc::ptr_eq(&a, &g.eval_anim(place).unwrap()));
        assert!(g.cooked.len() >= 3);

        // A parameter changed: that node is cooked again, its input is not.
        let walk_before = g.eval_anim(walk).unwrap();
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == place) {
            if let NodeType::Transform { translation, .. } = &mut n.node_type {
                translation.x = 1.0;
            }
        }
        let b = g.eval_anim(place).unwrap();
        assert!(!Arc::ptr_eq(&a, &b));
        assert!(Arc::ptr_eq(&walk_before, &g.eval_anim(walk).unwrap()));
        // Changing it back finds the first result again.
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == place) {
            if let NodeType::Transform { translation, .. } = &mut n.node_type {
                translation.x = 0.0;
            }
        }
        assert!(Arc::ptr_eq(&a, &g.eval_anim(place).unwrap()));
        // Bypassing is a change too.
        g.nodes.iter_mut().find(|n| n.id == place).unwrap().bypassed = true;
        assert!(Arc::ptr_eq(&walk_before, &g.eval_anim(place).unwrap()));
        // The unrelated branch was never cooked again.
        let cube_b = g.eval_node(cube, &mut Default::default(), &pass).unwrap();
        assert_eq!(cube_a.prim_paths(), cube_b.prim_paths());
        // A copy of the graph (an undo step, a batch) finds the same results.
        let copy = g.clone();
        assert!(Arc::ptr_eq(&walk_before, &copy.eval_anim(walk).unwrap()));
    }

    /// An ICE operator is kept as any other operator once its graph's key is
    /// known: cooked once while nothing it reads changes, again when its graph
    /// or what comes in does; not kept while its graph's key is not known, nor
    /// when its graph ran with another key than the one known.
    #[test]
    fn an_ice_operator_is_kept_while_nothing_it_reads_changes() {
        use std::cell::Cell;
        let mut subnets = crate::ice::IceGraphStore::default();
        let sid = subnets.create_subnet("Lift".into());
        let mut g = NodeGraphState::default();
        let cube = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        let ice = g.add_node(
            "Lift".into(),
            NodeType::Ice {
                id: sid,
                name: "Lift".into(),
                references: 1,
                params: Default::default(),
                snippet: false,
                groom: false,
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(cube, 0, ice, 0);
        let runs = Cell::new(0);
        let cook = |g: &NodeGraphState, subnets: &crate::ice::IceGraphStore| {
            let eval = |id: IceGraphId, m: &crate::core::geo::Geo, refs: &[crate::ice::Reference]| {
                runs.set(runs.get() + 1);
                subnets
                    .get(id)
                    .map(|sg| sg.evaluate(m, refs))
                    .unwrap_or_else(|| m.clone())
            };
            g.eval_node(ice, &mut Default::default(), &eval)
        };
        // Its graph's key not known: cooked every time.
        cook(&g, &subnets);
        cook(&g, &subnets);
        assert_eq!(runs.get(), 2);
        // Known: cooked once, then kept.
        g.know_ice(&subnets);
        cook(&g, &subnets);
        cook(&g, &subnets);
        assert_eq!(runs.get(), 3);
        let flip = |subnets: &mut crate::ice::IceGraphStore| {
            let sg = subnets.get_mut(sid).unwrap();
            for n in &mut sg.nodes {
                if let crate::types::IceGraphNodeType::Root { context } = &mut n.node_type {
                    *context = match context {
                        crate::core::geo::Context::Point => crate::core::geo::Context::Face,
                        _ => crate::core::geo::Context::Point,
                    };
                }
            }
        };
        // Its graph changed, and said: cooked again.
        flip(&mut subnets);
        g.know_ice(&subnets);
        cook(&g, &subnets);
        cook(&g, &subnets);
        assert_eq!(runs.get(), 4);
        // Changed again but not said: it runs with another key than the one
        // known, and what it gives is not kept.
        flip(&mut subnets);
        g.cooked = Default::default();
        cook(&g, &subnets);
        cook(&g, &subnets);
        assert_eq!(runs.get(), 6);
        // What comes in changed: cooked again.
        g.know_ice(&subnets);
        cook(&g, &subnets);
        if let NodeType::CreateCube { size, .. } = &mut g.nodes.iter_mut().find(|n| n.id == cube).unwrap().node_type {
            *size = 2.0;
        }
        cook(&g, &subnets);
        assert_eq!(runs.get(), 8);
    }

    /// A frozen node keeps its result while what is above it changes, and what
    /// is below it is not cooked again; thawed, it follows again. Freezing it
    /// anew takes the result as it is then. Saved and read back.
    /// Enter or Edit Selected: an Edit Primitive naming the prims, wired
    /// after the viewed operator, viewed and selected; asked again while it
    /// overrides nothing, the same one names the new prims.
    #[test]
    fn editing_selected_prims_adds_an_edit_primitive_after_the_view() {
        let mut g = NodeGraphState::default();
        let cube = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        g.view_flag = Some(cube);
        assert!(g.edit_primitives(&[]).is_none());
        let edit = g.edit_primitives(&["/cube".to_string()]).expect("added");
        assert_ne!(edit, cube);
        assert_eq!((g.view_flag, g.selected_node), (Some(edit), Some(edit)));
        assert!(g.connections.iter().any(|c| c.from_node == cube && c.to_node == edit));
        let node = g.nodes.iter().find(|n| n.id == edit).unwrap();
        assert_eq!(node.locations, vec!["/cube".to_string()]);
        assert!(node.position.y > 0.0, "below the operator it follows");
        // Nothing overridden yet: the same one, naming the new selection.
        assert_eq!(g.edit_primitives(&["/other".to_string()]), Some(edit));
        assert_eq!(g.nodes.len(), 2);
        // Something overridden: a new one after it.
        if let Some(NodeType::EditPrimitive { edits, .. }) =
            g.nodes.iter_mut().find(|n| n.id == edit).map(|n| &mut n.node_type)
        {
            edits.insert("translate".into(), serde_json::json!([0.0, 1.0, 0.0]));
        }
        let next = g.edit_primitives(&["/cube".to_string()]).unwrap();
        assert_ne!(next, edit);
        assert!(g.connections.iter().any(|c| c.from_node == edit && c.to_node == next));
    }

    /// Editing a light: the Edit Primitive is a Light edit named after it; a
    /// mesh's keeps its own name.
    #[test]
    fn an_edit_of_a_light_is_named_after_it() {
        use crate::core::edit_primitive::EditKind;
        use crate::core::light::{Light, LightType};
        let mut g = NodeGraphState::default();
        let lamp = g.add_node(
            "Area_003".into(),
            NodeType::light(Light::new(LightType::Rect)),
            egui::pos2(0.0, 0.0),
        );
        g.view_flag = Some(lamp);
        let edit = g.edit_primitives(&["/lights/Area_003".to_string()]).unwrap();
        let n = g.nodes.iter().find(|n| n.id == edit).unwrap();
        assert_eq!(n.name, "edit_Area_003");
        assert!(matches!(
            n.node_type,
            NodeType::EditPrimitive {
                kind: EditKind::Light,
                ..
            }
        ));
        // Two lights of one name in different places: an operator each.
        let mut g = NodeGraphState::default();
        let at = |at: &str| {
            let mut t = NodeType::light(Light::new(LightType::Rect));
            if let NodeType::Light { location, .. } = &mut t {
                *location = at.into();
            }
            t
        };
        let a = g.add_node("A".into(), at("/LGT_alpha_glow/Area_003"), egui::pos2(0.0, 0.0));
        let b = g.add_node("B".into(), at("/LGT_kick/Area_003"), egui::pos2(300.0, 0.0));
        let both = g.add_node("Merge".into(), NodeType::merge(), egui::pos2(0.0, 200.0));
        g.add_connection(a, 0, both, 0);
        g.add_connection(b, 0, both, 1);
        g.view_flag = Some(both);
        let first = g.edit_primitives(&["/LGT_alpha_glow/Area_003".to_string()]).unwrap();
        let again = g.edit_primitives(&["/LGT_alpha_glow/Area_003".to_string()]).unwrap();
        assert_eq!(first, again, "the same light: the same operator");
        let second = g.edit_primitives(&["/LGT_kick/Area_003".to_string()]).unwrap();
        assert_ne!(first, second, "a light each");
        let name = |id: NodeId| g.nodes.iter().find(|n| n.id == id).unwrap().name.clone();
        assert_eq!(
            (name(first), name(second)),
            ("edit_Area_003".into(), "edit_Area_003_2".into())
        );
        let mut g = NodeGraphState::default();
        let cube = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        g.view_flag = Some(cube);
        let edit = g.edit_primitives(&["/cube".to_string()]).unwrap();
        assert!(g
            .nodes
            .iter()
            .find(|n| n.id == edit)
            .unwrap()
            .name
            .starts_with("EditPrimitive"));
    }

    #[test]
    fn a_frozen_node_keeps_its_result() {
        let mut g = NodeGraphState::default();
        let p = |y: f32| egui::pos2(0.0, y);
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: "/cube".into(),
                xform: Default::default(),
            },
            p(0.0),
        );
        let place = g.add_node(
            "Place".into(),
            NodeType::Transform {
                translation: glam::Vec3::ZERO,
                rotation: glam::Vec3::ZERO,
                scale: glam::Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            p(100.0),
        );
        let after = g.add_node(
            "After".into(),
            NodeType::Transform {
                translation: glam::Vec3::Y,
                rotation: glam::Vec3::ZERO,
                scale: glam::Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            p(200.0),
        );
        g.add_connection(cube, 0, place, 0);
        g.add_connection(place, 0, after, 0);
        let size = |g: &NodeGraphState| match g.eval_node(after, &mut Default::default(), &pass) {
            Some(EvalResult::Named(p)) => crate::viewport::bounds::world_bounds(&p[0])
                .map(|b| b.1.x - b.0.x)
                .unwrap(),
            _ => panic!(),
        };
        let set_size = |g: &mut NodeGraphState, v: f32| {
            if let NodeType::CreateCube { size, .. } = &mut g.nodes.iter_mut().find(|n| n.id == cube).unwrap().node_type
            {
                *size = v;
            }
        };
        assert!((size(&g) - 1.0).abs() < 1e-5);
        g.toggle_frozen(place);
        let before = g.eval_node(after, &mut Default::default(), &pass);
        set_size(&mut g, 3.0);
        assert!(
            (size(&g) - 1.0).abs() < 1e-5,
            "frozen: the cube's change does not reach"
        );
        // What is below it was not cooked again.
        let again = g.eval_node(after, &mut Default::default(), &pass);
        match (before, again) {
            (Some(EvalResult::Named(a)), Some(EvalResult::Named(b))) => assert!(Arc::ptr_eq(&a[0].mesh, &b[0].mesh)),
            _ => panic!(),
        }
        // Saved and read back: still frozen, cooks once, then holds.
        let mut h = NodeGraphState::default();
        crate::graph_io::from_json(
            &mut h,
            &mut Default::default(),
            &crate::graph_io::to_json(&g, &Default::default()),
        )
        .unwrap();
        assert!(h.nodes.iter().any(|n| n.name == "Place" && n.frozen));
        g.toggle_frozen(place);
        assert!((size(&g) - 3.0).abs() < 1e-5, "thawed");
        g.toggle_frozen(place);
        set_size(&mut g, 2.0);
        assert!((size(&g) - 3.0).abs() < 1e-5, "frozen again at the size it had then");
        assert!(g.cook_times.get(cube).is_some());
    }

    /// The ghost flag is saved, and the information shown for a node says what
    /// its output holds.
    #[test]
    fn ghost_is_saved_and_info_describes_outputs() {
        let mut g = NodeGraphState::default();
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: "/cube".into(),
                xform: Default::default(),
            },
            egui::pos2(0.0, 0.0),
        );
        g.toggle_ghost(cube);
        let mut h = NodeGraphState::default();
        crate::graph_io::from_json(
            &mut h,
            &mut Default::default(),
            &crate::graph_io::to_json(&g, &Default::default()),
        )
        .unwrap();
        assert!(h.nodes[0].ghost && !h.nodes[0].frozen);
        let lines = crate::node_graph::ui::output_info(&g.eval_node(cube, &mut Default::default(), &pass));
        assert_eq!(lines[0], "1 primitive");
        assert!(lines[1].ends_with("12 triangles"), "{lines:?}");
        assert_eq!(lines.last().unwrap(), "First: /cube");
        assert_eq!(crate::node_graph::ui::output_info(&None), ["Nothing"]);
    }

    /// Merge takes any number of inputs, keeping one free, and merges them all,
    /// the later stronger.
    /// An operator added after the selected one (a click in the Tools pane):
    /// fed by it, feeding what it fed, moved below it, selected, the view
    /// flag passed on. One with no input goes beside it, on its own; with
    /// nothing selected, in the middle of the view.
    #[test]
    fn an_operator_clicked_in_the_tools_goes_after_the_selected_one() {
        let mut g = NodeGraphState::default();
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: String::new(),
                xform: Default::default(),
            },
            egui::pos2(0.0, 0.0),
        );
        let end = g.add_node("End".into(), NodeType::PassThrough, egui::pos2(0.0, 60.0));
        g.add_connection(cube, 0, end, 0);
        g.view_flag = Some(cube);
        g.selected_node = Some(cube);
        let a = g.add_after_selected(NodeType::PassThrough);
        let mut pairs: Vec<(NodeId, NodeId)> = g.connections.iter().map(|c| (c.from_node, c.to_node)).collect();
        pairs.sort_by_key(|(from, _)| from.0);
        assert_eq!(pairs, [(cube, a), (a, end)]);
        assert_eq!((g.selected_node, g.selected_nodes.clone()), (Some(a), vec![a]));
        assert_eq!(g.view_flag, Some(a), "the view flag passed on");
        let y = |g: &NodeGraphState, id: NodeId| g.nodes.iter().find(|n| n.id == id).unwrap().position.y;
        assert!(
            y(&g, a) > y(&g, cube) && y(&g, end) > y(&g, a),
            "below it, what it fed moved down"
        );
        // No input: beside it, nothing wired.
        let wires = g.connections.len();
        let sphere = g.add_after_selected(NodeType::CreateSphere {
            radius: 0.5,
            segments: 16,
            location: String::new(),
            xform: Default::default(),
        });
        assert_eq!(g.connections.len(), wires);
        assert_eq!(y(&g, sphere), y(&g, a));
        // Nothing selected: the middle of the view.
        g.selected_node = None;
        g.pan_offset = egui::vec2(100.0, 50.0);
        g.zoom = 2.0;
        g.canvas_size = egui::vec2(800.0, 600.0);
        let free = g.add_after_selected(NodeType::PassThrough);
        let at = g.nodes.iter().find(|n| n.id == free).unwrap().position;
        assert_eq!(at, egui::pos2(150.0 - 80.0, 125.0 - 25.0));
    }

    #[test]
    fn a_node_goes_into_a_wire_as_houdini_puts_it() {
        let mut g = NodeGraphState::default();
        let p = |x: f32| egui::pos2(x, 0.0);
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: String::new(),
                xform: Default::default(),
            },
            p(0.0),
        );
        let a = g.add_node("A".into(), NodeType::PassThrough, p(100.0));
        let b = g.add_node("B".into(), NodeType::PassThrough, p(200.0));
        g.add_connection(cube, 0, a, 0);
        let wire = g.connections[0].id;
        // Not into a wire it ends, nor a node with no input.
        assert!(!g.can_insert_on_wire(a, wire));
        assert!(!g.insert_on_wire(cube, wire));
        assert!(g.insert_on_wire(b, wire));
        let pairs: Vec<(NodeId, NodeId)> = g.connections.iter().map(|c| (c.from_node, c.to_node)).collect();
        assert_eq!(pairs, [(cube, b), (b, a)]);
        // Its first input now taken: not into another wire.
        let next = g.connections[0].id;
        let c = g.add_node("C".into(), NodeType::PassThrough, p(300.0));
        assert!(g.insert_on_wire(c, next));
        assert!(!g.can_insert_on_wire(c, g.connections[0].id));
        // Pulled out again: what fed it feeds what it fed, every one.
        let d = g.add_node("D".into(), NodeType::PassThrough, p(400.0));
        g.add_connection(c, 0, d, 0);
        assert!(g.pull_out(c));
        let mut pairs: Vec<(NodeId, NodeId)> = g.connections.iter().map(|c| (c.from_node, c.to_node)).collect();
        pairs.sort_by_key(|(_, to)| to.0);
        assert_eq!(pairs, [(b, a), (cube, b), (cube, d)]);
        assert!(!g.pull_out(c), "no wires left");
    }

    /// Deleting a node in a chain keeps the chain joined: what fed it feeds
    /// what it fed. Two deleted in a row join the ends of the run.
    #[test]
    fn deleting_a_node_in_a_chain_keeps_it_joined() {
        let mut g = NodeGraphState::default();
        let p = |y: f32| egui::pos2(0.0, y);
        let ids: Vec<NodeId> = (0..5)
            .map(|k| g.add_node(format!("N{k}"), NodeType::PassThrough, p(k as f32 * 100.0)))
            .collect();
        for w in ids.windows(2) {
            g.add_connection(w[0], 0, w[1], 0);
        }
        let pairs = |g: &NodeGraphState| {
            let mut v: Vec<(NodeId, NodeId)> = g.connections.iter().map(|c| (c.from_node, c.to_node)).collect();
            v.sort_by_key(|(f, _)| f.0);
            v
        };
        g.selected_nodes = vec![ids[1]];
        g.delete_selected();
        assert_eq!(pairs(&g), [(ids[0], ids[2]), (ids[2], ids[3]), (ids[3], ids[4])]);
        g.selected_nodes = vec![ids[2], ids[3]];
        g.delete_selected();
        assert_eq!(pairs(&g), [(ids[0], ids[4])]);
        let last = g.nodes.iter().find(|n| n.id == ids[4]).unwrap();
        assert_eq!(last.inputs[0].connected_output, Some((ids[0], 0)));
    }

    #[test]
    fn merge_takes_any_number_of_inputs() {
        let mut g = NodeGraphState::default();
        let p = |x: f32| egui::pos2(x, 0.0);
        let shapes: Vec<NodeId> = ["/a", "/b", "/c"]
            .iter()
            .enumerate()
            .map(|(k, at)| {
                g.add_node(
                    format!("S{k}"),
                    NodeType::CreateCube {
                        size: 1.0,
                        location: at.to_string(),
                        xform: Default::default(),
                    },
                    p(k as f32 * 200.0),
                )
            })
            .collect();
        let merge = g.add_node("Merge".into(), NodeType::merge(), egui::pos2(0.0, 200.0));
        for (k, s) in shapes.iter().enumerate() {
            g.add_connection(*s, 0, merge, k);
            g.keep_an_input_free(merge);
        }
        let node = g.nodes.iter().find(|n| n.id == merge).unwrap();
        let names: Vec<&str> = node.inputs.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["A", "B", "C", "D"], "one input kept free");
        let Some(EvalResult::Named(prims)) = g.eval_node(merge, &mut Default::default(), &pass) else {
            panic!("primitives")
        };
        let paths: Vec<&str> = prims.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(paths, vec!["/a", "/b", "/c"]);
    }

    /// Material Binding takes the scene on input 0 and one material per input
    /// after it, by number; wiring the last material input adds another.
    #[test]
    fn material_binding_binds_by_input_number() {
        let mut g = NodeGraphState::default();
        let p = |y: f32| egui::pos2(0.0, y);
        let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(0.0));
        let red = g.add_node(
            "Red".into(),
            NodeType::Material {
                surface: Default::default(),
            },
            p(100.0),
        );
        let blue = g.add_node(
            "Blue".into(),
            NodeType::Material {
                surface: Default::default(),
            },
            p(200.0),
        );
        let bind = g.add_node(
            "Bind".into(),
            NodeType::MaterialBinding {
                library: "/looks".into(),
                inputs: 1,
                bindings: vec![],
                options: vec![],
            },
            p(300.0),
        );
        assert_eq!(
            g.nodes.iter().find(|n| n.id == bind).unwrap().inputs.len(),
            2,
            "the scene and one material"
        );
        g.add_connection(cube, 0, bind, 0);
        g.add_connection(red, 0, bind, 1);
        g.keep_an_input_free(bind);
        g.add_connection(blue, 0, bind, 2);
        g.keep_an_input_free(bind);
        assert_eq!(
            g.nodes.iter().find(|n| n.id == bind).unwrap().inputs.len(),
            4,
            "one material input kept free"
        );
        // Row 2 binds input 2: blue on the cube; red is put in the scene too.
        g.nodes.iter_mut().find(|n| n.id == bind).unwrap().locations = vec![String::new(), "/cube".into()];
        let Some(EvalResult::Named(prims)) = g.eval_node(bind, &mut Default::default(), &pass) else {
            panic!("primitives")
        };
        assert_eq!(prims[0].material.as_deref(), Some("/looks/Blue"));
        let made: Vec<&str> = prims
            .iter()
            .filter(|p| p.shading.is_some())
            .map(|p| p.path.as_str())
            .collect();
        assert_eq!(made, vec!["/looks/Red", "/looks/Blue"]);
    }

    /// A material's name is its operator's: renaming the node cooks it again.
    #[test]
    fn a_material_is_named_by_its_operator() {
        let mut g = NodeGraphState::default();
        let id = g.add_node(
            "car paint".into(),
            NodeType::Material {
                surface: Default::default(),
            },
            egui::pos2(0.0, 0.0),
        );
        let name = |g: &NodeGraphState| match g.eval_node(id, &mut Default::default(), &pass) {
            Some(EvalResult::Material(m)) => m.name.clone(),
            _ => panic!("a material"),
        };
        assert_eq!(name(&g), "car_paint");
        // Renamed: cooked again under the new name.
        let key = g.cook_key(id, 0);
        g.nodes.iter_mut().find(|n| n.id == id).unwrap().name = "Chrome".into();
        assert_ne!(key, g.cook_key(id, 0));
        assert_eq!(name(&g), "Chrome");
    }

    /// Picking polygons in Edit Poly changes what the Viewer shows, not the
    /// node's result: its key stays. A new operation changes it.
    #[test]
    fn edit_poly_is_keyed_by_its_operations() {
        let mut g = NodeGraphState::default();
        let cube = g.add_node(
            "Cube".into(),
            NodeType::CreateCube {
                size: 1.0,
                location: String::new(),
                xform: Default::default(),
            },
            egui::pos2(0.0, 0.0),
        );
        let ep = g.add_node(
            "EditPoly".into(),
            NodeType::EditPoly {
                ops: vec![],
                pending: Default::default(),
                edit: None,
                auto_collapse: false,
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(cube, 0, ep, 0);
        let key = g.cook_key(ep, 0).unwrap();
        let set =
            |g: &mut NodeGraphState,
             f: &dyn Fn(&mut Vec<crate::core::poly::PolyOp>, &mut crate::core::poly::PolySelection)| {
                if let Some(n) = g.nodes.iter_mut().find(|n| n.id == ep) {
                    if let NodeType::EditPoly { ops, pending, .. } = &mut n.node_type {
                        f(ops, pending);
                    }
                }
            };
        set(&mut g, &|_, pending| pending.polys.push(2));
        assert_eq!(g.cook_key(ep, 0), Some(key));
        set(&mut g, &|ops, pending| {
            ops.push(crate::core::poly::PolyOp::new(
                pending.clone(),
                crate::core::poly::PolyOpKind::Delete,
            ))
        });
        assert_ne!(g.cook_key(ep, 0), Some(key));
    }

    /// A file written again is read again; a solve finishing changes what Body
    /// Collide puts out.
    #[test]
    fn files_and_solves_are_part_of_the_key() {
        let dir = std::env::temp_dir().join("xms_cook_key_test");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("take.fbx");
        let clip = crate::core::anim::create_test_clip(0.5, crate::core::anim::FrameRate::new(30, 1));
        crate::fbx_writer::write_fbx(&file, &clip, true, false).unwrap();
        let mut g = NodeGraphState::default();
        let load = g.add_node(
            "Load".into(),
            NodeType::LoadFbx {
                path: file.to_string_lossy().to_string(),
                take: 0,
            },
            egui::pos2(0.0, 0.0),
        );
        let body = g.add_node(
            "Body".into(),
            NodeType::Ragdoll {
                settings: Default::default(),
                view: Default::default(),
                limits: Default::default(),
            },
            egui::pos2(0.0, 100.0),
        );
        g.add_connection(load, 0, body, 0);
        let (k_load, k_body) = (g.cook_key(load, 0).unwrap(), g.cook_key(body, 0).unwrap());
        // Written again, longer: another key.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let longer = crate::core::anim::create_test_clip(0.8, crate::core::anim::FrameRate::new(30, 1));
        crate::fbx_writer::write_fbx(&file, &longer, true, false).unwrap();
        assert_ne!(g.cook_key(load, 0), Some(k_load));
        let k_body2 = g.cook_key(body, 0).unwrap();
        assert_ne!(k_body2, k_body);
        // A solve finished or was cleared somewhere: Body Collide is asked again.
        crate::ragdoll::clear(0x5eed_0000_0000_0001);
        assert_ne!(g.cook_key(body, 0), Some(k_body2));
    }
}

thread_local! {
    /// Set while this thread cooks with ICE left out (`without_ice`).
    static SKIPPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While it lives, what this thread cooks is not kept for everyone.
pub struct SkipIce(bool);

impl Drop for SkipIce {
    fn drop(&mut self) {
        SKIPPING.with(|s| s.set(self.0));
    }
}

/// An evaluator that leaves ICE out (what comes in goes out), for a quick
/// look at a scene where the ICE graphs are not at hand (a form listing
/// paths): what was cooked for real is read as kept, and nothing cooked
/// while the guard lives is kept for everyone. Keep the guard as long as the
/// evaluator is used.
pub fn without_ice() -> (
    SkipIce,
    impl Fn(IceGraphId, &crate::core::geo::Geo, &[crate::ice::Reference]) -> crate::core::geo::Geo,
) {
    let was = SKIPPING.with(|s| s.replace(true));
    (
        SkipIce(was),
        |_: IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone(),
    )
}

#[cfg(test)]
mod without_ice_tests {
    use super::*;

    /// What is cooked with ICE left out is not kept for everyone; what is
    /// cooked for real is, and is read back while the guard lives.
    #[test]
    fn a_cook_without_ice_is_not_kept() {
        let mut g = NodeGraphState::default();
        let cube = g.add_node("Cube".into(), NodeType::cube(1.0), egui::pos2(0.0, 0.0));
        let key = g.cook_key(cube, 0).unwrap();
        {
            let (_skip, pass) = without_ice();
            assert!(g.eval_node_out(cube, 0, &mut Default::default(), &pass).is_some());
        }
        assert!(g.cooked.get(key).is_none(), "not kept");
        let real = |_: IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone();
        g.eval_node_out(cube, 0, &mut Default::default(), &real);
        assert!(g.cooked.get(key).is_some(), "kept once the guard is gone");
    }
}
