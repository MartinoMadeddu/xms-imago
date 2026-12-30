//! Examples made so every operator and every ICE node is in one: the image
//! operators, the scene's organising and attribute operators, lights and
//! light linking, volumes, time warps and blends, and three ICE graphs of
//! maths, logic, rotations, matrices and arrays.

use xms_ice::{ArrayOp, Compose, Decompose, Math, Value};

use super::{edit_poly, finish, ice_add, ice_value, missing_examples, p, transform};
use crate::core::poly::{PolyOp, PolyOpKind, PolySelection, SelSource};
use crate::example_files;
use crate::ice::{IceGraph, IceGraphStore};
use crate::node_graph::NodeGraphState;
use crate::types::{IceGraphNodeType, MergeMode, NodeId, NodeType};

/// Where the examples here write their files: a folder of the system's
/// temporary folder.
fn out(file: &str) -> String {
    std::env::temp_dir()
        .join("xms_examples")
        .join(file)
        .to_string_lossy()
        .to_string()
}

fn located(g: &mut NodeGraphState, id: NodeId, locations: &[&str]) {
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == id) {
        n.locations = locations.iter().map(|s| s.to_string()).collect();
    }
}

fn merge(g: &mut NodeGraphState, name: &str, ins: &[NodeId], at: egui::Pos2) -> NodeId {
    let m = g.add_node(
        name.into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: ins.len() as u32 + 1,
        },
        at,
    );
    for (k, i) in ins.iter().enumerate() {
        g.add_connection(*i, 0, m, k);
    }
    m
}

fn chain(g: &mut NodeGraphState, ids: &[NodeId]) {
    for w in ids.windows(2) {
        g.add_connection(w[0], 0, w[1], 0);
    }
}

// Image

/// The examples' sky as a plate, graded, with a lower-third card laid over
/// it: every image operator once.
pub(super) fn image_slate(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::image_ops::{Fit, Grade, MergeOp};
    crate::graph_io::clear(g);
    let plate = g.add_node(
        "Plate".into(),
        NodeType::LoadImage {
            path: example_files::path(example_files::SKY_HDR),
            colour: String::new(),
        },
        p(40.0, 20.0),
    );
    let size = g.add_node(
        "HD".into(),
        NodeType::Reformat {
            width: 1280,
            height: 720,
            fit: Fit::Fill,
            filter: Default::default(),
            preserve_bbox: false,
            black_outside: true,
            clamp: false,
        },
        p(40.0, 100.0),
    );
    let grade = g.add_node(
        "Grade".into(),
        NodeType::ColourCorrect {
            grade: Grade {
                exposure: -0.5,
                contrast: 1.15,
                saturation: 1.2,
                ..Default::default()
            },
            layers: String::new(),
        },
        p(40.0, 180.0),
    );
    let card = g.add_node(
        "Card".into(),
        NodeType::Constant {
            colour: [0.02, 0.03, 0.06, 0.75],
            width: 1280,
            height: 720,
        },
        p(300.0, 20.0),
    );
    let third = g.add_node(
        "LowerThird".into(),
        NodeType::Crop {
            x: 60,
            y: 560,
            width: 720,
            height: 110,
            frame: false,
        },
        p(300.0, 100.0),
    );
    let soft = g.add_node(
        "SoftEdge".into(),
        NodeType::Blur {
            size: [6.0; 2],
            gaussian: true,
        },
        p(300.0, 180.0),
    );
    let slide = g.add_node(
        "SlideIn".into(),
        NodeType::Transform2D {
            translate: [-20.0, 0.0],
            rotate: 0.0,
            scale: [1.0; 2],
            pivot: [640.0, 360.0],
            filter: Default::default(),
        },
        p(300.0, 260.0),
    );
    let unpremult = g.add_node(
        "Unpremultiply".into(),
        NodeType::Premultiply { undo: true },
        p(300.0, 340.0),
    );
    let warm = g.add_node(
        "Warm".into(),
        NodeType::ColourCorrect {
            grade: Grade {
                gain: [1.3, 1.0, 0.8],
                ..Default::default()
            },
            layers: String::new(),
        },
        p(300.0, 420.0),
    );
    let premult = g.add_node(
        "Premultiply".into(),
        NodeType::Premultiply { undo: false },
        p(300.0, 500.0),
    );
    let over = g.add_node(
        "Over".into(),
        NodeType::ImageMerge {
            inputs: 3,
            op: MergeOp::Over,
            mix: 1.0,
            bounds: Default::default(),
        },
        p(160.0, 580.0),
    );
    let matte = g.add_node(
        "CardMatte".into(),
        NodeType::Shuffle {
            sources: ["2:A".into(), "2:A".into(), "2:A".into(), "2:A".into()],
            to: "card".into(),
        },
        p(160.0, 660.0),
    );
    let exr = g.add_node(
        "WriteEXR".into(),
        NodeType::WriteImage {
            path: out("slate.exr"),
            colour: String::new(),
            frames: Default::default(),
            start: 1,
            end: 1,
        },
        p(160.0, 740.0),
    );
    let drop = g.add_node(
        "DropMatte".into(),
        NodeType::DeleteChannels {
            pattern: "card.*".into(),
            keep: false,
        },
        p(160.0, 820.0),
    );
    let png = g.add_node(
        "WritePNG".into(),
        NodeType::WriteImage {
            path: out("slate.png"),
            colour: String::new(),
            frames: Default::default(),
            start: 1,
            end: 1,
        },
        p(160.0, 900.0),
    );
    chain(g, &[plate, size, grade]);
    chain(g, &[card, third, soft, slide, unpremult, warm, premult]);
    g.add_connection(grade, 0, over, 0);
    g.add_connection(premult, 0, over, 1);
    g.add_connection(over, 0, matte, 0);
    g.add_connection(premult, 0, matte, 1);
    chain(g, &[matte, exr, drop, png]);
    finish(g, png, over);
    format!(
        "Compositing: the examples' sky (Load Image) made HD (Reformat, Fill) and graded (Colour Correct); a dark card (Constant) cropped to a lower third (Crop), its edge softened (Blur), slid in (Transform 2D), warmed unpremultiplied (Unpremultiply, Colour Correct, Premultiply) and laid over the plate (Image Merge, Over). CardMatte (Shuffle) puts the card's alpha in a layer of its own, card, which WriteEXR keeps and DropMatte (Delete Channels) takes out before WritePNG. The Image Viewer shows the viewed node; press Write on a Write Image to write {}.{}",
        out("slate.exr"),
        missing_examples()
    )
}

// Primitives

/// Shapes laid out as a set: copies, names, a parent, a collection, edits
/// kept in a session, a variable, a layer break and a placeholder for what
/// is not made yet.
pub(super) fn organise_scene(g: &mut NodeGraphState, subnets: &mut IceGraphStore) -> String {
    use crate::core::interactive_edit_session::{record, Step};
    crate::graph_io::clear(g);
    let floor = g.add_node("Floor".into(), NodeType::grid(10, 10, 8.0), p(40.0, 20.0));
    let cube = g.add_node("Crate".into(), NodeType::cube(1.0), p(240.0, 20.0));
    let ball = g.add_node("Ball".into(), NodeType::sphere(0.35, 24), p(440.0, 20.0));
    let lift = g.add_node(
        "OnTheFloor".into(),
        transform([0.0, 0.5, 0.0], [0.0; 3], [1.0; 3]),
        p(240.0, 100.0),
    );
    let set = merge(g, "Set", &[floor, lift, ball], p(240.0, 180.0));
    g.add_connection(cube, 0, lift, 0);
    let shot = g.add_node(
        "Shot".into(),
        NodeType::SetVariable {
            vars: vec![crate::core::vars::Variable::new("shot", "sh010")],
        },
        p(240.0, 260.0),
    );
    let copies = g.add_node(
        "Balls".into(),
        NodeType::Duplicate {
            copies: crate::core::rename::Copies {
                count: 4,
                translate: [0.9, 0.0, 0.0],
                ..Default::default()
            },
        },
        p(240.0, 340.0),
    );
    located(g, copies, &["/sphere"]);
    let rename = g.add_node(
        "Rename".into(),
        NodeType::Rename {
            find: "sphere".into(),
            replace: "ball".into(),
            prefix: String::new(),
            suffix: String::new(),
        },
        p(240.0, 420.0),
    );
    located(g, rename, &["/sphere*"]);
    let parent = g.add_node(
        "UnderSet".into(),
        NodeType::Reparent {
            parent: "/set".into(),
            mode: crate::core::reparent::ReparentMode::WholeScene,
            keep_world: true,
        },
        p(240.0, 500.0),
    );
    let balls = g.add_node(
        "BallsCollection".into(),
        NodeType::Collection {
            name: "balls".into(),
            location: crate::core::collections::DEFAULT_LOCATION.into(),
            includes: vec!["/set/ball*".into()],
            excludes: vec![],
            explicit_only: false,
        },
        p(240.0, 580.0),
    );
    let mut steps: Vec<Step> = vec![];
    record(
        &mut steps,
        "Move",
        &[("/set/ball_2".into(), "translate", serde_json::json!([1.8, 1.2, 0.0]))],
    );
    record(
        &mut steps,
        "Hide",
        &[("/set/ball_4".into(), "visibility", serde_json::json!("invisible"))],
    );
    let session = g.add_node(
        "InteractiveEditSession".into(),
        NodeType::InteractiveEditSession { steps },
        p(240.0, 660.0),
    );
    let layer = g.add_node("LayerBreak".into(), NodeType::LayerBreak, p(240.0, 740.0));
    let lookdev = g.add_node("Lookdev".into(), NodeType::PassThrough, p(240.0, 820.0));
    let groom = g.add_node(
        "Groom".into(),
        NodeType::Placeholder {
            inputs: vec!["Scene".into()],
            outputs: vec!["Scene".into()],
            description: "Fur on the balls: not made yet. What comes in goes on.".into(),
            unknown: None,
        },
        p(240.0, 900.0),
    );
    let write = g.add_node(
        "WriteUSD".into(),
        NodeType::write_usd(out("{shot}_layout.usda")),
        p(240.0, 980.0),
    );
    chain(
        g,
        &[
            set, shot, copies, rename, parent, balls, session, layer, lookdev, groom, write,
        ],
    );
    // Duplicate and Rename as a compound of their own: its Compound Input and
    // Compound Output inside.
    let packed = g.make_compound(subnets, &[copies, rename], "Copies").ok();
    if let Some(c) = packed {
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == c) {
            n.name = "Copies".into();
        }
    }
    finish(g, write, packed.unwrap_or(session));
    format!(
        "Organise: a floor, a crate and a ball merged as a Set; Shot (Set Variable) gives {{shot}}, sh010, to every operator below it. Copies, a compound (double-click it: Compound Input and Compound Output inside), holds Balls (Duplicate: four more balls, 0.9 m apart) and Rename (sphere to ball); UnderSet (Reparent) puts the whole scene under /set; BallsCollection makes %balls of /set/ball*; the Interactive Edit Session keeps two steps done in the Viewer (ball_2 moved, ball_4 hidden). WriteUSD writes {} with only what is after LayerBreak; Lookdev (Pass Through) and Groom (a Placeholder) hand the scene on.",
        out("sh010_layout.usda")
    )
}

/// One mesh of two shapes, its UVs moved, normals and tangents made, an
/// attribute renamed and one taken away.
pub(super) fn attributes(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::geo::Context;
    crate::graph_io::clear(g);
    let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(40.0, 20.0));
    let ball = g.add_node("Ball".into(), NodeType::sphere(0.45, 24), p(240.0, 20.0));
    let up = g.add_node(
        "OnTop".into(),
        transform([0.0, 0.95, 0.0], [0.0; 3], [1.0; 3]),
        p(240.0, 100.0),
    );
    g.add_connection(ball, 0, up, 0);
    let both = merge(g, "Merge", &[cube, up], p(140.0, 180.0));
    if let Some(NodeType::Merge { mode, .. }) = g.nodes.iter_mut().find(|n| n.id == both).map(|n| &mut n.node_type) {
        *mode = MergeMode::Primitives;
    }
    let one = g.add_node("Unpack".into(), NodeType::UnpackPrims, p(140.0, 820.0));
    let uv = g.add_node(
        "Unwrap".into(),
        NodeType::UvUnwrap {
            method: crate::core::uv::UvMethod::Conformal,
            angle: 66.0,
            margin: 0.02,
            axis: 1,
            tiles: 1,
        },
        p(140.0, 340.0),
    );
    let place = g.add_node(
        "UVTransform".into(),
        NodeType::UvTransform {
            offset: [1.0, 0.0],
            rotate: 90.0,
            scale: [0.5; 2],
        },
        p(140.0, 420.0),
    );
    let normals = g.add_node(
        "HardEdges".into(),
        NodeType::Normals {
            context: Context::Corner,
            weighting: Default::default(),
            cusp: 40.0,
        },
        p(140.0, 500.0),
    );
    let tangents = g.add_node(
        "Tangents".into(),
        NodeType::Tangents {
            context: Context::Point,
            from: Default::default(),
            uv: String::new(),
            bitangents: true,
        },
        p(140.0, 580.0),
    );
    let rename = g.add_node(
        "RenameAttribute".into(),
        NodeType::RenameAttribute {
            from: "tangents bitangents".into(),
            to: "T B".into(),
            context: None,
        },
        p(140.0, 660.0),
    );
    let delete = g.add_node(
        "DeleteAttribute".into(),
        NodeType::DeleteAttribute {
            names: "B".into(),
            context: None,
        },
        p(140.0, 740.0),
    );
    chain(g, &[both, normals, tangents, rename, delete, one, uv, place]);
    finish(g, delete, normals);
    "Attributes: a cube and a ball side by side (Merge, Primitives). HardEdges (Normals per corner) keeps edges sharper than 40° hard; Tangents makes tangents and bitangents along U of their UVs; RenameAttribute names them T and B; DeleteAttribute takes B away: select a node and look in the Primitive Inspector for its attributes. After it, Unpack makes the two one mesh, unwrapped, and UVTransform moves the layout to the second UDIM tile, turned and halved: view UVTransform and open the UV Editor.".into()
}

// Lights and rendering

/// Shapes on a floor under five kinds of light, two of them linked off, and
/// the render's own variables.
pub(super) fn lights(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::light::{Light, LightType};
    use crate::core::light_link::Link;
    use crate::core::properties::Value as P;
    use crate::core::render::{VarRow, Variables};
    use crate::types::Xform;
    crate::graph_io::clear(g);
    let floor = g.add_node("Floor".into(), NodeType::grid(10, 10, 10.0), p(40.0, 20.0));
    let cube = g.add_node(
        "Cube".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/cube".into(),
            xform: Xform::at([-1.2, 0.5, 0.0], [0.0, 25.0, 0.0]),
        },
        p(240.0, 20.0),
    );
    let ball = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 0.6,
            segments: 32,
            location: "/sphere".into(),
            xform: Xform::at([1.2, 0.6, 0.0], [0.0; 3]),
        },
        p(440.0, 20.0),
    );
    let light = |kind: Option<LightType>, values: &[(&str, P)]| {
        let mut l = match kind {
            Some(k) => Light::new(k),
            None => Light::point(),
        };
        for (k, v) in values {
            l.set(k, v.clone());
        }
        l
    };
    let lights: Vec<(&str, Light, [f32; 3], [f32; 3])> = vec![
        (
            "PointLight",
            light(
                None,
                &[
                    ("inputs:intensity", P::Float(30.0)),
                    ("inputs:color", P::Color3f([1.0, 0.8, 0.6])),
                ],
            ),
            [0.0, 2.5, 1.5],
            [0.0; 3],
        ),
        (
            "SphereLight",
            light(
                Some(LightType::Sphere),
                &[("inputs:intensity", P::Float(20.0)), ("inputs:radius", P::Float(0.25))],
            ),
            [-2.5, 1.5, 1.0],
            [0.0; 3],
        ),
        (
            "DiskLight",
            light(
                Some(LightType::Disk),
                &[
                    ("inputs:intensity", P::Float(60.0)),
                    ("inputs:color", P::Color3f([0.5, 0.7, 1.0])),
                ],
            ),
            [2.5, 3.0, 2.5],
            [-45.0, 45.0, 0.0],
        ),
        (
            "CylinderLight",
            light(
                Some(LightType::Cylinder),
                &[("inputs:intensity", P::Float(15.0)), ("inputs:length", P::Float(3.0))],
            ),
            [0.0, 3.0, -2.0],
            [0.0; 3],
        ),
        (
            "DistantLight",
            light(Some(LightType::Distant), &[("inputs:intensity", P::Float(2.0))]),
            [0.0; 3],
            [-50.0, 30.0, 0.0],
        ),
    ];
    let mut ids = vec![floor, cube, ball];
    for (k, (name, l, at, turn)) in lights.into_iter().enumerate() {
        let id = g.add_node(
            name.into(),
            NodeType::Light {
                location: format!("/lights/{name}"),
                xform: Xform::at(at, turn),
                light: l,
            },
            p(40.0 + 200.0 * k as f32, 120.0),
        );
        ids.push(id);
    }
    let lit = merge(g, "Merge", &ids, p(240.0, 220.0));
    let links = g.add_node(
        "LightLinker".into(),
        NodeType::LightLinker {
            links: vec![
                Link {
                    light: "/lights/DistantLight".into(),
                    prim: "/sphere".into(),
                    lights: Some(false),
                    shadows: None,
                },
                Link {
                    light: "/lights/DiskLight".into(),
                    prim: "/cube".into(),
                    lights: None,
                    shadows: Some(false),
                },
            ],
        },
        p(240.0, 300.0),
    );
    let commons = g.add_node(
        "RenderCommons".into(),
        NodeType::RenderCommons {
            scene: crate::core::render::SceneSettings {
                output: out("lights/beauty.$F4.exr"),
                ..Default::default()
            },
        },
        p(240.0, 380.0),
    );
    let settings = g.add_node(
        "RenderSettings".into(),
        NodeType::RenderSettings {
            renderer: Default::default(),
        },
        p(240.0, 460.0),
    );
    let row = |name: &str, source: &str, ty: &str| VarRow {
        name: name.into(),
        source_name: source.into(),
        data_type: ty.into(),
        ..Default::default()
    };
    let vars = g.add_node(
        "RenderVariables".into(),
        NodeType::RenderVariables {
            vars: Variables {
                product: String::new(),
                replace: false,
                rows: vec![row("N", "N", "normal3f"), row("depth", "Z", "float")],
            },
        },
        p(240.0, 540.0),
    );
    chain(g, &[lit, links, commons, settings, vars]);
    finish(g, vars, links);
    "Lights: a cube and a sphere on a floor under a point, a sphere, a disk, a cylinder and a distant light. LightLinker's table: the distant light does not light the sphere, and the disk light casts no shadow from the cube (the Light Linker pane shows the same links). Render Commons and Render Settings make the render; RenderVariables adds N and depth to its product's AOVs. Switch the Viewer to Rray to see it lit.".into()
}

// Volumes

pub(super) fn volume(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let vdb = g.add_node(
        "LoadVDB".into(),
        NodeType::LoadVdb {
            path: example_files::path(example_files::SPHERE_VDB),
            location: crate::core::volume::DEFAULT_LOCATION.into(),
        },
        p(40.0, 20.0),
    );
    let place = g.add_node(
        "Place".into(),
        transform([0.0, 1.0, 0.0], [0.0; 3], [1.0; 3]),
        p(40.0, 100.0),
    );
    g.add_connection(vdb, 0, place, 0);
    finish(g, place, vdb);
    format!(
        "Load VDB: a level-set sphere from an OpenVDB file, a USD Volume with a field for its grid, its box drawn in the Viewer. Select LoadVDB for what the file holds: each grid's name, type, class, voxel size and box. Renderers read the voxels from the file.{}",
        missing_examples()
    )
}

// Animation

pub(super) fn time_warp_blend(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let clip = || NodeType::TestClip {
        seconds: 4.0,
        fps_num: 30,
        fps_den: 1,
    };
    let walk = g.add_node("Walk".into(), clip(), p(40.0, 20.0));
    let back = g.add_node("Walk2".into(), clip(), p(300.0, 20.0));
    let slow = g.add_node(
        "SlowMotion".into(),
        NodeType::TimeWarp {
            speed: 0.5,
            reverse: false,
        },
        p(40.0, 100.0),
    );
    let rev = g.add_node(
        "Backwards".into(),
        NodeType::TimeWarp {
            speed: 1.5,
            reverse: true,
        },
        p(300.0, 100.0),
    );
    let blend = g.add_node(
        "Blend".into(),
        NodeType::BlendClips { blend: 20, align: true },
        p(170.0, 200.0),
    );
    g.add_connection(walk, 0, slow, 0);
    g.add_connection(back, 0, rev, 0);
    g.add_connection(slow, 0, blend, 0);
    g.add_connection(rev, 0, blend, 1);
    super::frames(g, 1, 300);
    finish(g, blend, blend);
    "Time Warp and Blend: the test walk at half speed (SlowMotion), then at one and a half times backwards (Backwards), joined over 20 frames by Blend, the second lined up where the first ends. Press Space; select each node for its clip on the timeline.".into()
}

// ICE

/// What goes into an ICE node's input: a wire from an output, a value, or
/// what it has.
enum In {
    W(NodeId),
    O(NodeId, usize),
    V(Value),
    /// What it has.
    D,
}

fn f(x: f32) -> In {
    In::V(Value::Float(x))
}

fn put(sub: &mut IceGraph, t: IceGraphNodeType, ins: Vec<In>) -> NodeId {
    let id = ice_add(sub, t, p(0.0, 0.0));
    for (k, i) in ins.into_iter().enumerate() {
        match i {
            In::W(n) => sub.add_connection(n, 0, id, k),
            In::O(n, o) => sub.add_connection(n, o, id, k),
            In::V(v) => ice_value(sub, id, k, v),
            In::D => {}
        }
    }
    id
}

fn m(sub: &mut IceGraph, op: Math, ins: Vec<In>) -> NodeId {
    put(sub, IceGraphNodeType::Math { op }, ins)
}

fn constant(sub: &mut IceGraph, v: Value) -> NodeId {
    put(sub, IceGraphNodeType::Constant { value: v }, vec![])
}

/// Each node one column right of the furthest that feeds it, the root last,
/// a column's nodes one under the other.
fn lay_out(sub: &mut IceGraph) {
    let ids: Vec<NodeId> = sub.nodes.iter().map(|n| n.id).collect();
    let mut depth: std::collections::HashMap<NodeId, usize> = ids.iter().map(|i| (*i, 0)).collect();
    for _ in 0..ids.len() {
        let mut moved = false;
        for n in &sub.nodes {
            let d = n
                .inputs
                .iter()
                .filter_map(|i| i.connected_output)
                .map(|(from, _)| depth[&from] + 1)
                .max()
                .unwrap_or(0);
            if d > depth[&n.id] {
                depth.insert(n.id, d);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let mut rows: std::collections::HashMap<usize, f32> = Default::default();
    for n in sub.nodes.iter_mut() {
        let d = depth[&n.id];
        let y = rows.entry(d).or_insert(40.0);
        n.position = p(60.0 + 210.0 * d as f32, *y);
        *y += 110.0;
    }
}

/// An ICE operator on `input` running graph `id`.
fn ice_op(g: &mut NodeGraphState, id: crate::types::IceGraphId, name: &str, input: NodeId, at: egui::Pos2) -> NodeId {
    let op = g.add_node(
        name.into(),
        NodeType::Ice {
            id,
            name: name.into(),
            references: 1,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        at,
    );
    g.add_connection(input, 0, op, 0);
    op
}

fn all() -> PolySelection {
    PolySelection {
        source: SelSource::All,
        ..Default::default()
    }
}

/// A grid made a terrain by noise and maths.
pub(super) fn ice_terrain(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let id = store.create_subnet("Terrain".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let pos = put(sub, IceGraphNodeType::get("P"), vec![]);
        let xyz = put(
            sub,
            IceGraphNodeType::Decompose { op: Decompose::Vec3 },
            vec![In::W(pos)],
        );
        let freq = constant(sub, Value::Float(0.6));
        let q = m(sub, Math::Multiply, vec![In::W(pos), In::W(freq)]);
        let perlin = m(sub, Math::Perlin, vec![In::W(q)]);
        let q2 = m(sub, Math::Multiply, vec![In::W(q), f(2.0)]);
        let simplex = m(sub, Math::Simplex, vec![In::W(q2)]);
        let half = m(sub, Math::Multiply, vec![In::W(simplex), f(0.5)]);
        let hills = m(sub, Math::Add, vec![In::W(perlin), In::W(half)]);
        let q4 = m(sub, Math::Multiply, vec![In::W(q), f(4.0)]);
        let cells = m(sub, Math::CellNoise, vec![In::W(q4)]);
        let rocks = m(sub, Math::Multiply, vec![In::W(cells), f(0.15)]);
        let centre = constant(sub, Value::Vec3([0.0; 3]));
        let d = m(sub, Math::Distance, vec![In::W(pos), In::W(centre)]);
        let d3 = m(sub, Math::Multiply, vec![In::W(d), f(3.0)]);
        let wave = m(sub, Math::Sin, vec![In::W(d3)]);
        let d03 = m(sub, Math::Multiply, vec![In::W(d), f(0.3)]);
        let neg = m(sub, Math::Negate, vec![In::W(d03)]);
        let decay = m(sub, Math::Exp, vec![In::W(neg)]);
        let rip = m(sub, Math::Multiply, vec![In::W(wave), In::W(decay)]);
        let ripple = m(sub, Math::Multiply, vec![In::W(rip), f(0.3)]);
        let angle = m(sub, Math::Atan2, vec![In::O(xyz, 2), In::O(xyz, 0)]);
        let a3 = m(sub, Math::Multiply, vec![In::W(angle), f(3.0)]);
        let d2 = m(sub, Math::Multiply, vec![In::W(d), f(2.0)]);
        let turn = m(sub, Math::Add, vec![In::W(a3), In::W(d2)]);
        let arms = m(sub, Math::Cos, vec![In::W(turn)]);
        let spiral = m(sub, Math::Multiply, vec![In::W(arms), f(0.1)]);
        let size = m(sub, Math::Abs, vec![In::W(hills)]);
        let sharp = m(sub, Math::Pow, vec![In::W(size), f(1.5)]);
        let tall = m(sub, Math::Multiply, vec![In::W(sharp), f(1.6)]);
        let near = m(sub, Math::Divide, vec![In::W(d), f(5.5)]);
        let root2 = m(sub, Math::Sqrt, vec![In::W(near)]);
        let fall = m(sub, Math::Subtract, vec![f(1.0), In::W(root2)]);
        let falloff = m(sub, Math::Max, vec![In::W(fall), f(0.0)]);
        let island = m(sub, Math::Multiply, vec![In::W(tall), In::W(falloff)]);
        let h1 = m(sub, Math::Add, vec![In::W(island), In::W(rocks)]);
        let h2 = m(sub, Math::Add, vec![In::W(h1), In::W(ripple)]);
        let h = m(sub, Math::Add, vec![In::W(h2), In::W(spiral)]);
        let h8 = m(sub, Math::Multiply, vec![In::W(h), f(8.0)]);
        let fl = m(sub, Math::Floor, vec![In::W(h8)]);
        let steps = m(sub, Math::Divide, vec![In::W(fl), f(8.0)]);
        let terraced = m(sub, Math::Lerp, vec![In::W(h), In::W(steps), f(0.6)]);
        let top = m(sub, Math::Min, vec![In::W(terraced), f(1.4)]);
        let moved = put(
            sub,
            IceGraphNodeType::Compose { op: Compose::Vec3 },
            vec![In::O(xyz, 0), In::W(top), In::O(xyz, 2)],
        );
        let set = put(sub, IceGraphNodeType::set("P"), vec![In::W(moved)]);
        sub.add_connection(set, 0, root, 0);
        lay_out(sub);
    }
    let grid = g.add_node("Grid".into(), NodeType::grid(120, 120, 12.0), p(40.0, 20.0));
    let op = ice_op(g, id, "Terrain", grid, p(40.0, 120.0));
    finish(g, op, op);
    "ICE: noise and maths. A grid lifted per point: Perlin and Simplex Noise for hills, Cell Noise for rocks; Distance from the centre for a ripple (Sine, damped by Exponential of its Negate) and a falloff (Square Root, Maximum); Arctangent of Y over X for a spiral (Cosine); Absolute Value and Power sharpen the hills; Floor and Linear Interpolate terrace them; Minimum caps them. Double-click Terrain to see the graph; change Freq or any value in its parameters.".into()
}

/// A sphere's surface banded, capped and grooved by tests on its latitude
/// and longitude.
pub(super) fn ice_planet(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let id = store.create_subnet("Planet".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let pos = put(sub, IceGraphNodeType::get("P"), vec![]);
        let len = m(sub, Math::Length, vec![In::W(pos)]);
        let dir = m(sub, Math::Normalize, vec![In::W(pos)]);
        let xyz = put(
            sub,
            IceGraphNodeType::Decompose { op: Decompose::Vec3 },
            vec![In::W(dir)],
        );
        let lat = m(sub, Math::Asin, vec![In::O(xyz, 1)]);
        let colat = m(sub, Math::Acos, vec![In::O(xyz, 1)]);
        let lon = m(sub, Math::Atan2, vec![In::O(xyz, 2), In::O(xyz, 0)]);
        // Bands of latitude, every other one raised, not at the poles.
        let lat5 = m(sub, Math::Multiply, vec![In::W(lat), f(5.0)]);
        let fl = m(sub, Math::Floor, vec![In::W(lat5)]);
        let band = m(sub, Math::ToInt, vec![In::W(fl)]);
        let two = constant(sub, Value::Int(2));
        let odd = m(sub, Math::Mod, vec![In::W(band), In::W(two)]);
        let even = m(sub, Math::Equal, vec![In::W(odd), In::V(Value::Int(0))]);
        let north = m(sub, Math::Less, vec![In::W(colat), f(0.45)]);
        let south = m(sub, Math::GreaterOrEqual, vec![In::W(colat), f(2.69)]);
        let caps = m(sub, Math::Or, vec![In::W(north), In::W(south)]);
        let open = m(sub, Math::Not, vec![In::W(caps)]);
        let ridge = m(sub, Math::And, vec![In::W(even), In::W(open)]);
        let raised = m(sub, Math::Select, vec![In::W(ridge), f(0.05), f(0.0)]);
        let capped = m(sub, Math::Select, vec![In::W(caps), f(0.08), f(0.0)]);
        // A groove round the equator.
        let off = m(sub, Math::Abs, vec![In::W(lat)]);
        let equator = m(sub, Math::LessOrEqual, vec![In::W(off), f(0.08)]);
        let groove = m(sub, Math::Select, vec![In::W(equator), f(-0.04), f(0.0)]);
        // Each band but the first leans out a little more.
        let other = m(sub, Math::NotEqual, vec![In::W(band), In::V(Value::Int(0))]);
        let bandf = m(sub, Math::ToFloat, vec![In::W(band)]);
        let lean = m(sub, Math::Multiply, vec![In::W(bandf), f(0.006)]);
        let leaning = m(sub, Math::Select, vec![In::W(other), In::W(lean), f(0.0)]);
        // The eastern half's bands stepped, by longitude.
        let east = m(sub, Math::Greater, vec![In::W(lon), f(0.0)]);
        let lon6 = m(sub, Math::Multiply, vec![In::W(lon), f(6.0)]);
        let c6 = m(sub, Math::Cos, vec![In::W(lon6)]);
        let c62 = m(sub, Math::Multiply, vec![In::W(c6), f(2.0)]);
        let ceil = m(sub, Math::Ceil, vec![In::W(c62)]);
        let stepped = m(sub, Math::Multiply, vec![In::W(ceil), f(0.01)]);
        let lon12 = m(sub, Math::Multiply, vec![In::W(lon), f(12.0)]);
        let s12 = m(sub, Math::Sin, vec![In::W(lon12)]);
        let s122 = m(sub, Math::Multiply, vec![In::W(s12), f(2.0)]);
        let round = m(sub, Math::Round, vec![In::W(s122)]);
        let grain = m(sub, Math::Multiply, vec![In::W(round), f(0.006)]);
        let ridges = m(sub, Math::Select, vec![In::W(east), In::W(stepped), In::W(grain)]);
        // Lobes by the sign of a wave; a swell to the north (Tangent), and a
        // rise from pole to pole (Logarithm).
        let lon2 = m(sub, Math::Multiply, vec![In::W(lon), f(2.0)]);
        let s2 = m(sub, Math::Sin, vec![In::W(lon2)]);
        let sign = m(sub, Math::Sign, vec![In::W(s2)]);
        let lobes = m(sub, Math::Multiply, vec![In::W(sign), f(0.01)]);
        let half = m(sub, Math::Multiply, vec![In::W(lat), f(0.4)]);
        let tan = m(sub, Math::Tan, vec![In::W(half)]);
        let swell = m(sub, Math::Multiply, vec![In::W(tan), f(0.03)]);
        let c1 = m(sub, Math::Add, vec![In::W(colat), f(1.0)]);
        let log = m(sub, Math::Log, vec![In::W(c1)]);
        let rise = m(sub, Math::Multiply, vec![In::W(log), f(0.02)]);
        let mut sum = len;
        for part in [raised, capped, groove, leaning, ridges, lobes, swell, rise] {
            sum = m(sub, Math::Add, vec![In::W(sum), In::W(part)]);
        }
        let radius = m(sub, Math::ToVector, vec![In::W(sum)]);
        let moved = m(sub, Math::Multiply, vec![In::W(dir), In::W(radius)]);
        let set = put(sub, IceGraphNodeType::set("P"), vec![In::W(moved)]);
        sub.add_connection(set, 0, root, 0);
        lay_out(sub);
    }
    let ball = g.add_node("Sphere".into(), NodeType::sphere(1.0, 128), p(40.0, 20.0));
    let op = ice_op(g, id, "Planet", ball, p(40.0, 120.0));
    finish(g, op, op);
    "ICE: logic and conversions. A sphere's points tested by where they are: latitude (Arcsine) cut into bands (Floor, To Integer), every other one raised (Modulo, Equal), not at the poles (Arccosine; Less Than, Greater Than or Equal, Or, Not, And); a groove at the equator (Less Than or Equal), bands leaning out more by number (Not Equal, To Float); the eastern half (Greater Than) stepped (Ceiling) and the western grained (Round); lobes (Sign), a swell to the north (Tangent) and a rise towards the south pole (Logarithm). Each If (Select) chooses. The new radius, a vector (To Vector), scales the direction (Length, Normalize). Double-click Planet to see the graph.".into()
}

/// A tower relaxed by its neighbours, twisted, tapered by a ramp, leaned
/// and moved by a matrix, coloured by a ramp.
pub(super) fn ice_twist(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use xms_ice::ramp::{Interp, Key, Ramp, RampOp};
    crate::graph_io::clear(g);
    let id = store.create_subnet("Twist".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let pos = put(sub, IceGraphNodeType::get("P"), vec![]);
        // Relaxed: each point halfway to the average of its six nearest.
        let six = constant(sub, Value::Int(6));
        // Geometry unwired: the graph's own points.
        let near = put(
            sub,
            IceGraphNodeType::NearPoints,
            vec![In::D, In::W(pos), f(0.0), In::W(six)],
        );
        let theirs = put(sub, IceGraphNodeType::get("P"), vec![In::O(near, 0)]);
        let average = put(
            sub,
            IceGraphNodeType::Array { op: ArrayOp::Average },
            vec![In::W(theirs)],
        );
        let count = put(sub, IceGraphNodeType::Array { op: ArrayOp::Size }, vec![In::O(near, 0)]);
        let countf = m(sub, Math::ToFloat, vec![In::W(count)]);
        let amount = m(sub, Math::Divide, vec![f(3.0), In::W(countf)]);
        let relaxed = m(sub, Math::Lerp, vec![In::W(pos), In::W(average), In::W(amount)]);
        let xyz = put(
            sub,
            IceGraphNodeType::Decompose { op: Decompose::Vec3 },
            vec![In::W(relaxed)],
        );
        // Twist: degrees per metre and taper as a 2D vector, times the
        // operator's Twist parameter.
        let shape = constant(sub, Value::Vec2([120.0, 0.6]));
        let parts = put(
            sub,
            IceGraphNodeType::Decompose { op: Decompose::Vec2 },
            vec![In::W(shape)],
        );
        let twist = put(
            sub,
            IceGraphNodeType::Parameter {
                name: "twist".into(),
                default: Value::Float(1.0),
            },
            vec![],
        );
        let per = m(sub, Math::Multiply, vec![In::O(parts, 0), In::W(twist)]);
        let angle = m(sub, Math::Multiply, vec![In::O(xyz, 1), In::W(per)]);
        let up = constant(sub, Value::Vec3([0.0, 1.0, 0.0]));
        let turn = m(sub, Math::AxisAngle, vec![In::W(up), In::W(angle)]);
        let none = constant(sub, Value::Quat([0.0, 0.0, 0.0, 1.0]));
        let tilt_by = constant(sub, Value::Vec3([0.0, 0.0, 8.0]));
        let tilt = m(sub, Math::Euler, vec![In::W(tilt_by)]);
        let r1 = m(sub, Math::Multiply, vec![In::W(none), In::W(turn)]);
        let r2 = m(sub, Math::Multiply, vec![In::W(tilt), In::W(r1)]);
        let twisted = m(sub, Math::Rotate, vec![In::W(r2), In::W(relaxed)]);
        // Tapered: the height, 0 at the bottom and 1 at the top (the box is
        // a unit cube; Tall scales its prim), through a ramp.
        let along = m(sub, Math::Add, vec![In::O(xyz, 1), f(0.5)]);
        let ramp = put(
            sub,
            IceGraphNodeType::Ramp {
                ramp: RampOp::Float(Ramp {
                    keys: vec![
                        Key { pos: 0.0, value: 0.0 },
                        Key { pos: 0.6, value: 0.3 },
                        Key { pos: 1.0, value: 1.0 },
                    ],
                    interp: Interp::Linear,
                }),
            },
            vec![In::W(along)],
        );
        let thin = m(sub, Math::Multiply, vec![In::W(ramp), In::O(parts, 1)]);
        let s = m(sub, Math::Subtract, vec![f(1.0), In::W(thin)]);
        let by = put(
            sub,
            IceGraphNodeType::Compose { op: Compose::Vec3 },
            vec![In::W(s), f(1.0), In::W(s)],
        );
        let tapered = m(sub, Math::Multiply, vec![In::W(twisted), In::W(by)]);
        // Moved by a frame: its origin a 4D vector's XYZ times its W.
        let place = constant(sub, Value::Vec4([0.0, 0.2, 0.0, 1.5]));
        let place_parts = put(
            sub,
            IceGraphNodeType::Decompose { op: Decompose::Vec4W },
            vec![In::W(place)],
        );
        let origin = m(sub, Math::Multiply, vec![In::O(place_parts, 0), In::O(place_parts, 1)]);
        let frame = put(
            sub,
            IceGraphNodeType::Compose { op: Compose::Matrix },
            vec![
                In::V(Value::Vec3([1.0, 0.0, 0.0])),
                In::V(Value::Vec3([0.0, 1.0, 0.0])),
                In::V(Value::Vec3([0.0, 0.0, 1.0])),
                In::W(origin),
            ],
        );
        let yours = constant(sub, crate::ice::identity());
        let both = m(sub, Math::Multiply, vec![In::W(yours), In::W(frame)]);
        let axes = put(
            sub,
            IceGraphNodeType::Decompose { op: Decompose::Matrix },
            vec![In::W(both)],
        );
        let moved = m(sub, Math::Add, vec![In::W(tapered), In::O(axes, 3)]);
        let on = constant(sub, Value::Bool(true));
        let result = m(sub, Math::Select, vec![In::W(on), In::W(moved), In::W(pos)]);
        let set = put(sub, IceGraphNodeType::set("P"), vec![In::W(result)]);
        // Coloured by height.
        let colour = put(
            sub,
            IceGraphNodeType::Ramp {
                ramp: RampOp::Colour(Ramp {
                    keys: vec![
                        Key {
                            pos: 0.0,
                            value: [0.1, 0.2, 0.6, 1.0],
                        },
                        Key {
                            pos: 0.5,
                            value: [0.9, 0.8, 0.3, 1.0],
                        },
                        Key {
                            pos: 1.0,
                            value: [0.8, 0.15, 0.1, 1.0],
                        },
                    ],
                    interp: Interp::Linear,
                }),
            },
            vec![In::W(along)],
        );
        let paint = put(sub, IceGraphNodeType::set("displayColor"), vec![In::W(colour)]);
        sub.add_connection(set, 0, root, 0);
        sub.add_connection(paint, 0, root, 1);
        // The twist itself as a compound: its Compound Inputs and Output
        // inside.
        let _ = crate::ice::compound::make_compound(sub, &[up, turn, none, tilt_by, tilt, r1, r2, twisted], "Twist");
        lay_out(sub);
    }
    let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(40.0, 20.0));
    let tall = g.add_node(
        "Tall".into(),
        transform([0.0; 3], [0.0; 3], [0.8, 3.0, 0.8]),
        p(40.0, 100.0),
    );
    let dense = g.add_node(
        "Subdivide".into(),
        edit_poly(vec![PolyOp::new(all(), PolyOpKind::Subdivide { iterations: 4 })], all()),
        p(40.0, 180.0),
    );
    g.add_connection(cube, 0, tall, 0);
    g.add_connection(tall, 0, dense, 0);
    let op = ice_op(g, id, "Twist", dense, p(40.0, 280.0));
    if let Some(NodeType::Ice { params, .. }) = g.nodes.iter_mut().find(|n| n.id == op).map(|n| &mut n.node_type) {
        params.insert("twist".into(), serde_json::json!(1.5));
    }
    finish(g, op, op);
    "ICE: rotations, matrices and arrays. A tall box relaxed (Near Points, Count an Integer: Get Data at the Points, Array Average, Array Size), twisted about Y by its height (Rotation from Axis and Angle, from a 2D Vector and the operator's Twist, a Parameter), leaned (Rotation from Euler Angles, after a Rotation constant), tapered by a Ramp, moved by a frame (a 4D Vector's XYZ and W; a Matrix constant times Compose Matrix; Decompose Matrix's origin), switched on by a Boolean (If), and coloured by a Colour Ramp into displayColor. The twist is a compound: double-click it for its Compound Inputs and Output. Set Twist in the operator's parameters.".into()
}

// Rray

/// A cube subdivided into a ball and displaced by the checker image through
/// a MaterialX displacement, under the sky, Rray dicing it in raster space.
pub(super) fn rray_displacement(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::light::{Light, LightType};
    use crate::core::properties::{SetContext, Value as P};
    use crate::core::set_attribute::SetRow;
    use crate::types::Xform;
    use xms_matx::{Graph, Value};
    crate::graph_io::clear(g);
    let lib = crate::materialx::lib();
    let f = |x: f32| Value::Floats(vec![x]);

    let cube = g.add_node(
        "Cube".into(),
        NodeType::CreateCube {
            size: 2.0,
            location: "/root/ball".into(),
            xform: Xform::at([0.0, 1.0, 0.0], [0.0, 30.0, 0.0]),
        },
        p(40.0, 20.0),
    );
    let uv = g.add_node(
        "UVUnwrap".into(),
        NodeType::UvUnwrap {
            method: crate::core::uv::UvMethod::Box,
            angle: 66.0,
            margin: 0.02,
            axis: 1,
            tiles: 1,
        },
        p(40.0, 100.0),
    );
    let subd = g.add_node(
        "SubD".into(),
        NodeType::SetAttribute {
            rows: vec![SetRow {
                context: SetContext::Property,
                name: "subdivisionScheme".into(),
                value: P::Token("catmullClark".into()),
                keys: vec![],
            }],
        },
        p(40.0, 180.0),
    );
    located(g, subd, &["/root/ball"]);
    let floor = g.add_node("Floor".into(), NodeType::grid(10, 10, 12.0), p(240.0, 20.0));
    let mut sky = Light::new(LightType::Dome);
    sky.set(
        "inputs:texture:file",
        P::Asset(example_files::path(example_files::SKY_HDR)),
    );
    sky.set("inputs:texture:format", P::Token("latlong".into()));
    let sky = g.add_node("Sky".into(), NodeType::light(sky), p(440.0, 20.0));
    let scene = merge(g, "Merge", &[subd, floor, sky], p(240.0, 260.0));

    // The material: an OpenPBR surface, and the checker into a displacement.
    let mut graph = Graph::new();
    let surface = graph
        .add(lib, "open_pbr_surface", [0.0, 0.0])
        .expect("open_pbr_surface is in the library");
    let material = graph
        .add(lib, "surfacematerial", [320.0, 0.0])
        .expect("surfacematerial is in the library");
    graph
        .connect(lib, surface, "out", material, "surfaceshader")
        .expect("a surface shader goes into a material");
    graph.set_value(surface, "base_color", Value::Floats(vec![0.8, 0.78, 0.74]));
    graph.set_value(surface, "specular_roughness", f(0.35));
    let image = graph.push(
        "checker".into(),
        "image".into(),
        "ND_image_float".into(),
        [-320.0, 220.0],
    );
    graph.set_value(
        image,
        "file",
        Value::String(example_files::path(example_files::CHECKER_PNG)),
    );
    let displacement = graph
        .add(lib, "displacement", [0.0, 220.0])
        .expect("displacement is in the library");
    graph
        .connect(lib, image, "out", displacement, "displacement")
        .expect("a float goes into a displacement");
    graph.set_value(displacement, "scale", f(0.08));
    graph
        .connect(lib, displacement, "out", material, "displacementshader")
        .expect("a displacement goes into a material");
    let checker = g.add_node("CheckerDisplace".into(), NodeType::MaterialX { graph }, p(40.0, 340.0));
    let bind = g.add_node(
        "MaterialBinding".into(),
        NodeType::MaterialBinding {
            library: "/root/materials".into(),
            inputs: 2,
            bindings: vec![],
            options: vec![],
        },
        p(240.0, 340.0),
    );
    located(g, bind, &["/root/ball"]);
    g.add_connection(cube, 0, uv, 0);
    g.add_connection(uv, 0, subd, 0);
    g.add_connection(scene, 0, bind, 0);
    g.add_connection(checker, 0, bind, 1);

    // Rray dices the ball in raster space: faces about 2 pixels across, from
    // the Viewer's view when the IPR starts.
    let mut values = std::collections::BTreeMap::new();
    values.insert("primvars:rray:subdivPixels".to_string(), P::Float(2.0));
    let dicing = g.add_node(
        "Dicing".into(),
        NodeType::GeometryRenderSettings { values },
        p(240.0, 420.0),
    );
    located(g, dicing, &["/root/ball"]);
    let settings = g.add_node(
        "RenderSettings".into(),
        NodeType::RenderSettings {
            renderer: Default::default(),
        },
        p(240.0, 500.0),
    );
    g.add_connection(bind, 0, dicing, 0);
    g.add_connection(dicing, 0, settings, 0);
    finish(g, settings, checker);
    "Rray: displacement. A cube, box-unwrapped and tagged Catmull-Clark (SubD), becomes a ball; CheckerDisplace, a MaterialX material, wires the checker image into a displacement node (scale 0.08) and that into the material's displacementshader. Dicing, a Geometry Render Settings, gives the ball Rray's Subdivision Pixels 2: Rray subdivides it until its faces are about 2 pixels across, seen from the Viewer when the IPR starts (restart it after zooming in for more detail). Switch the Viewer to Rray.".into()
}
