//! Ready-made graphs, one for each area of the program. Picking one from the
//! Examples menu replaces the current graph.

use glam::Vec3;

use crate::core::poly::{ExtrudeMode, PolyMesh, PolyOp, PolyOpKind, PolySelection, SelSource, SubLevel};
use crate::example_files;
use crate::ice::IceGraphStore;
use crate::node_graph::NodeGraphState;
use crate::types::{IceGraphId, IceGraphNodeType, MergeMode, NodeId, NodeType, RetimeMode, DEFAULT_WRITE_PATH};

pub struct Example {
    /// In the Examples menu, or kept out of it.
    pub shown: bool,
    /// Its group in the Examples menu (for those not shown: the group it had).
    pub group: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    /// Builds the graph and returns a line telling the user what to look at.
    pub build: fn(&mut NodeGraphState, &mut IceGraphStore) -> String,
}

mod features;
mod rigs;
use features::*;
use rigs::*;

/// The Examples menu's groups, by type, in order.
pub const GROUPS: [&str; 9] = [
    "Modelling",
    "USD",
    "ICE",
    "Paint",
    "Groom",
    "Shading",
    "Animation",
    "Rigging",
    "Rendering",
];

/// Every example graph: those `shown` are in the Examples menu, the others
/// are kept (and tested) out of it, to bring back if needed.
pub const EXAMPLES: &[Example] = &[
    Example { shown: true, group: "Modelling", name: "Edit Poly: goblet", build: goblet,
        hint: "Edge loops, transforms and subdivision, with the early operations collapsed" },
    Example { shown: true, group: "Modelling", name: "Edit Poly: sea mine", build: sea_mine,
        hint: "Eleven operations with three rounds of subdivision: about ten thousand polygons from one cube" },
    Example { shown: true, group: "Modelling", name: "UV: unwrap the sea mine", build: uv_mine,
        hint: "Conformal (LSCM) unwrap of ten thousand polygons. Open the UV Editor pane to see the charts" },
    Example { shown: true, group: "Modelling", name: "UV: UDIM tiles", build: uv_udim,
        hint: "A body and two hands made of separate pieces, unwrapped over three UDIM tiles: each hand keeps its fingers on its own tile" },
    Example { shown: false, group: "USD", name: "Composition: a street", build: street,
        hint: "A stage composed from four files: a sublayer, references, a variant set and an override in the root layer" },
    Example { shown: true, group: "USD", name: "Variants: teapot or vehicle", build: variant_stages,
        hint: "A variant set made from two stages: /asset's model set, the teapot or the car kit's vehicle, each a Load USD referenced below /asset. The vehicle has its own wheels set: Variant Select chooses in both" },
    Example { shown: false, group: "USD", name: "Open assets: teapot and car kit", build: open_assets,
        hint: "Two CC0 models from the USD Working Group's assets: the PolyHaven teapot with its materials, and the mini car kit's vehicles, merged. Files that ship with the program" },
    Example { shown: true, group: "USD", name: "Edit Primitive", build: edit_primitive,
        hint: "The Cameras scene edited after it is made: the Front camera's lens overridden to 85 mm, and the /set group moved back, its shapes with it. Each Edit Primitive's form shows its prim's values; the overridden ones are marked" },
    Example { shown: true, group: "ICE", name: "Instancing", build: ice_instancing,
        hint: "Cubes, spheres and the DeLorean scattered on a grid by an ICE graph: Scatter on Surface, Get Reference twice joined by Concatenate Arrays, Random Orientation and Random Value into an Instancer" },
    Example { shown: true, group: "ICE", name: "Instancing: trees on a mountain", build: mountain_forest,
        hint: "A mountain made in ISL, and pines and stones scattered on it in ICE: pines below the tree line and on gentle slopes, stones above it" },
    Example { shown: true, group: "ICE", name: "Shrink-wrap", build: ice_shrink_wrap,
        hint: "A subdivided cube wrapped onto a squashed sphere by an ICE graph: Closest Point on Surface on the reference input, P read there, blended from where each point was" },
    Example { shown: true, group: "ICE", name: "Point deformer", build: ice_binding_alembic,
        hint: "1,000 spheres over a pig's head bound to the head at rest and carried by its animation, Alembic caches from Houdini loaded as USD, in two ICE graphs as Houdini's capture and deform: Capture stores each point's place on the rest head (Polygon and Param UV) and where it is in the frame there; Deform builds that frame on the animated head and puts the point back through it" },
    Example { shown: true, group: "ICE", name: "Point deformer (snippets)", build: snippet_point_deform,
        hint: "Bind simple point deformer in two ISnippets, code instead of nodes: Capture binds each sphere point to the pig's head at rest (closest_point_on_surface, a frame from intrinsic:triP and intrinsic:bary), Deform carries it by the animated head" },
    Example { shown: true, group: "ICE", name: "Hair deformed by guides", build: ice_guide_deform,
        hint: "9,534 hairs carried by 314 animated guides, Alembic caches from Houdini loaded as USD: each hair bound to the guide nearest its root, each point read on that guide at its u along the hair, moved and turned with it" },
    Example { shown: true, group: "ICE", name: "Hair deformed by guides (snippets)", build: snippet_guide_deform,
        hint: "Bind simple hair deform by guides in two ISnippets: GuideBind stores each hair's nearest guide, per curve; GuideDeform reads the guide at each point's u along its hair, at rest and animated, and moves and turns the point with it" },
    Example { shown: true, group: "ICE", name: "Hair deformed by skin", build: ice_rigid_hair,
        hint: "9,534 hairs carried rigidly by the animated pig's head, Alembic caches from Houdini loaded as USD: each hair bound once, at its root, to the head at rest (RootBind, per curve); its move made per curve each frame (Carry), one matrix, and every point put through it (Deform)" },
    Example { shown: true, group: "ICE", name: "Hair deformed by skin (snippets)", build: snippet_rigid_hair,
        hint: "Bind rigid hair deform by skin in three ISnippets: RootBind binds each hair's root to the head at rest, per curve; Carry makes its move each frame, one matrix; Deform puts every point through its curve's move" },
    Example { shown: true, group: "ICE", name: "Snippets: roughen and relax", build: snippet_roughen_relax,
        hint: "A sphere roughened by OSL's Perlin noise, then relaxed towards its nearest points: two Snippet operators, code instead of nodes (noise(), near_points(), get_data())" },
    Example { shown: true, group: "Groom", name: "Hair on the pig's head", build: groom_pig_head,
        hint: "The groom toolset on the pig's head at rest: a scalp density painted on its crown, the 314 guide curves of a Houdini groom styled in a Groom Brushes node, and Generate Curves growing hair from the density shaped by them, then a second Groom Brushes node to touch the hair up. Select a Groom Brushes node and brush in the Viewer" },
    Example { shown: true, group: "Paint", name: "A meadow scattered in ICE", build: paint_meadow,
        hint: "Hills (a grid lifted by noise in an ISnippet), painted: density where the meadow is, biome IDs (grass, fern, rock). The Meadow ICE graph scatters on the painted density (Scatter on Surface's Weight) and picks each instance's prototype by the biome read there (Get Data at its Polygon and Param UV). Select Paint and paint in the Viewer" },
    Example { shown: true, group: "Paint", name: "A stone path in Mesh Colors", build: paint_stone_path,
        hint: "A low-poly ground (12 by 12 polygons) painted in Mesh Colors: a path narrower than one polygon winds across it, stones down its middle, flowers along its edges, scattered in ICE by the painted density and biome. The detail is the samples', not the points'. Select Paint and paint in the Viewer" },
    Example { shown: true, group: "Shading", name: "MaterialX: four materials", build: materialx_shaders,
        hint: "Four spheres with MaterialX materials: a gold standard_surface, a red open_pbr_surface, a standard_surface reading a texture through an image node, and blue open_pbr_surface glass. Textured shading shows each one's colour, highlight and transmission. Double-click a MaterialX node to open its graph. Write USD is viewed" },
    Example { shown: true, group: "Shading", name: "Material bindings", build: material_bindings,
        hint: "Four shapes in one Merge, three materials bound to them by row under /root/materials, and a second Material Binding giving a fourth shape the textured ground material by Location. Write USD is viewed" },
    Example { shown: true, group: "Animation", name: "Keys: a bouncing ball", build: keys_bounce,
        hint: "A sphere keyed to bounce along the grid: open the Curve Editor to see its curves, press Play" },
    Example { shown: true, group: "Animation", name: "Mocap tools", build: mocap_tools,
        hint: "The example take split, pruned, smoothed, held in place, mirrored and looped" },
    Example { shown: true, group: "Animation", name: "Retarget onto a character", build: retarget_character,
        hint: "The example take on a 342-joint character in the pose its skin was bound in, then Reach: feet where the actor's are, within human limits" },
    Example { shown: true, group: "Rigging", name: "Rig: full human", build: rig_human,
        hint: "The example character's mesh given a new deform skeleton: guides for a whole human fitted to it (in the Full Human compound), joints built for Unreal, a hard bind along the surface, a range of motion, and smooth weights baked from the hard skin delta-mushed. Skin plays the range of motion with the baked weights" },
    Example { shown: true, group: "Rigging", name: "Rig: car (DeLorean)", build: rig_car,
        hint: "The DeLorean's body and four wheels fitted to the model's own primitives: steering, suspension, a drive; each of its 43 primitives bound whole to a joint and moved with its materials" },
    Example { shown: true, group: "Rendering", name: "DeLorean: lit and rendered", build: delorean_render,
        hint: "The DeLorean under a dome (a sky HDR) and a blue rect light, a camera, Render Commons, Arnold's Render Settings and AOVs, Write USD and a Render Command" },
    Example { shown: false, group: "USD stages", name: "Curves and points", build: strands,
        hint: "BasisCurves of every basis (linear, Bezier, Catmull-Rom, a periodic B-spline), 600 strands of grass and a spiral of points of growing width" },
    Example { shown: false, group: "USD stages", name: "Point instancer: a forest", build: forest,
        hint: "4,900 pines and stones from one PointInstancer, drawn by GPU instancing. The Transform after it moves the placements, not the shared meshes" },
    Example { shown: false, group: "USD stages", name: "Native instances: a hall of tables", build: hall,
        hint: "64 instanceable references to one table: five meshes, shared by every table" },
    Example { shown: false, group: "USD stages", name: "Variant set: cube or sphere", build: variant_shapes,
        hint: "A variant set made in Imago: /asset's shape set, a cube and a sphere, one per input of a Variant in Create. Change Shown, or right-click /asset in the Scene Explorer for Variant Select" },
    Example { shown: false, group: "USD stages", name: "Purposes: street lamps", build: lamps,
        hint: "Lamps with render, proxy and guide geometry. Switch them with the render, proxy and guide toggles of the Scene Explorer" },
    Example { shown: false, group: "ICE", name: "ICE graph: spherify", build: spherify,
        hint: "A subdivided cube pushed onto a sphere by an ICE graph. Select the ICE node and press the down arrow to go inside, the up arrow to come back" },
    Example { shown: false, group: "ICE", name: "Cage deform by near points", build: ice_cage_deform,
        hint: "A sphere inside a cube carried by the cube's points, a cage deformer in two ICE operators: CageCapture stores, once, each sphere point's 8 nearest cage points and their weights as lists (Near Points into Set Data); CageDeform reads them every frame (Get Array Data), the cage points at rest and moved at those Indices (Get Data), and moves the point by their moves. Move the cage's points in MoveCorner (Edit Poly) and the sphere follows smoothly" },
    Example { shown: true, group: "ICE", name: "Snippets: stick to a surface", build: snippet_stick,
        hint: "A subdivided cube stuck onto a squashed sphere wired into Reference 1: a Snippet operator with closest_point_on_surface(), its ground a geometry parameter (its References)" },
    Example { shown: false, group: "Basics", name: "Shapes", build: primitives,
        hint: "Cube, sphere and grid, each moved with a Transform and joined with Merge" },
    Example { shown: false, group: "Basics", name: "USD import", build: usd,
        hint: "Two example USD files loaded, moved and merged" },
    Example { shown: false, group: "Modelling", name: "Edit Poly: tower", build: tower,
        hint: "Inset, extrude and bevel stacked on the top face of a cube" },
    Example { shown: false, group: "Modelling", name: "Edit Poly: panels", build: panels,
        hint: "Every cell of a grid inset and extruded on its own" },
    Example { shown: false, group: "Modelling", name: "Edit Poly: bridge", build: bridge,
        hint: "Two cubes joined with Bridge, the selection made by a box rule" },
    Example { shown: false, group: "Modelling", name: "Edit Poly: bolt", build: bolt,
        hint: "Chamfer, slice, hinge, outline and vertex extrude: the second set of Edit Poly operations" },
    Example { shown: true, group: "Modelling", name: "Wrap: a base head onto a scan", build: wrap_head_onto_scan,
        hint: "A clean base head's topology fitted onto a bust scan, as R3DS Wrap does: Wrap Landmarks (found, corrected side by side in the Viewer), Align Scan (the scan onto the base), Wrap" },
    Example { shown: true, group: "Modelling", name: "Edit UV islands", build: uv_edit,
        hint: "A box unwrapped, then islands moved, turned and scaled in a UV Edit node" },
    Example { shown: false, group: "USD", name: "USD: heavy model", build: usd_heavy,
        hint: "A 460,000 triangle model as 43 primitives. Select the Load USD node for its materials and textures; open the UV Editor for its UVs" },
    Example { shown: true, group: "USD", name: "USD: pick and edit", build: usd_pick,
        hint: "One wheel picked out of the model and moved. Only the picked primitive goes through the Transform and Edit Poly nodes" },
    Example { shown: false, group: "USD", name: "Open assets: carbon frame bike (download)", build: open_bike,
        hint: "A 135,648-triangle bike with 31 materials, CC BY-SA, fetched into the examples folder when the example opens, with its licence shown first" },
    Example { shown: false, group: "USD", name: "Open assets: elephant with monochord (download)", build: open_elephant,
        hint: "A small textured model from Songs of Cultures, CC BY-SA, fetched into the examples folder when the example opens" },
    Example { shown: true, group: "USD", name: "USD: prune", build: usd_prune,
        hint: "The model cut down to its wheels and callipers with a path pattern" },
    Example { shown: true, group: "USD", name: "USD: set attribute", build: usd_set_attribute,
        hint: "Values set on prims: the wheels made invisible, the model's root made a component asset. Add a Write USD node to see them written" },
    Example { shown: true, group: "USD", name: "Gather Assets: a shot", build: gather_shot,
        hint: "A shot's caches and camera gathered from its folder, each referenced at /shot/{type}/{asset}, latest version unless kept. Select Gather Assets for the items" },
    Example { shown: false, group: "USD stages", name: "Cameras", build: cameras,
        hint: "Three shapes and two cameras, one perspective, one orthographic from above. Choose one in the Viewer's camera menu to look through it" },
    Example { shown: false, group: "USD stages", name: "USD: material binding", build: usd_material_binding,
        hint: "Two Material operators wired into a Material Binding: car paint on the whole model, chrome on the wheels (the later row wins). Textured mode shows them" },
    Example { shown: true, group: "Animation", name: "Local Animation and Merge Animation", build: local_animation,
        hint: "Two animations on frames of their own, merged as they are and lined up in time" },
    Example { shown: true, group: "Animation", name: "Clip basics", build: clip_basics,
        hint: "Test clip renamed, trimmed, retimed and given a start timecode. Select each node to see the timeline follow" },
    Example { shown: false, group: "Animation & Mocap", name: "FBX import", build: fbx_import,
        hint: "A real two-character mocap take loaded from FBX" },
    Example { shown: true, group: "Animation", name: "T-pose and export", build: tpose,
        hint: "Auto T-pose, a manual fix, proxy skin and Write FBX" },
    Example { shown: false, group: "Animation & Mocap", name: "Retarget", build: retarget,
        hint: "A character of the example take driving the test skeleton, which rests in another pose" },
    Example { shown: true, group: "Animation", name: "Body Collide: into the car", build: body_collide,
        hint: "A captured actor walks through a car and sits in it for six minutes, kept out of the seat, the floor and himself. Opens solved" },
    Example { shown: true, group: "Animation", name: "Body Collide: obstacle course", build: body_collide_course,
        hint: "The first 20 seconds of the car take on a course of boxes, each one a case the solver handles: a kerb, a pole, a wall, a door walked through, a seat and a ledge. Opens solved" },
    Example { shown: true, group: "Animation", name: "Mocap split (example takes)", build: mocap_example,
        hint: "The mocap split graph, pointed at the example folder with a two-character take" },
    Example { shown: false, group: "Animation & Mocap", name: "Mocap split", build: mocap_blank,
        hint: "Folder of takes, split per character, animation and skinned T-pose written per character" },
    Example { shown: false, group: "FBX and characters", name: "Load FBX: what a file holds", build: fbx_studio,
        hint: "A small studio: two meshes with their materials and UVs, a camera that dollies in, a light. Select Load FBX to see them listed" },
    Example { shown: false, group: "FBX and characters", name: "Novasci clip onto the character", build: novasci_retarget,
        hint: "A CC0 mocap clip on the Mixamo skeleton (ComeHere1, 93 frames) retargeted onto the 342-joint character. The other clips of the pack are fetched when an example asks for one" },
    Example { shown: false, group: "FBX and characters", name: "Novasci clip: thumbs up (download)", build: novasci_download,
        hint: "A clip of the pack that is not in the repository: the program offers to fetch it, saying where from and under which licence" },
    Example { shown: true, group: "Animation", name: "Capture and Skin", build: capture_skin,
        hint: "The character's mesh weighted again by proximity to its bones, and its skin put on the retargeted take by joint name" },
    Example { shown: false, group: "FBX and characters", name: "Mocap folder: retarget, skin, collide, write", build: mocap_pipeline,
        hint: "A folder of raw takes, each actor placed and retargeted onto a skinned character, kept out of the set by Body Collide, and written as skinned FBX. Write FBX with All files solves and writes every take" },
    Example { shown: true, group: "Animation", name: "Human Limits", build: human_limits,
        hint: "An elbow turned the wrong way by Fix Pose, put back by the Body Collide node's human pass" },
    Example { shown: true, group: "Rigging", name: "Rig: human leg", build: rig_human_leg,
        hint: "A spine and the left leg on the example character's mesh, hard bound, the thigh's region moved (Envelope), put through its range of motion, weights baked, played by Skin" },
    Example { shown: true, group: "Rigging", name: "Rig: human arm and hand", build: rig_human_arm,
        hint: "A spine, the left arm and the left hand with five fingers on the example character's mesh, with baked weights" },
    Example { shown: true, group: "Rigging", name: "Rig: spine and neck", build: rig_human_spine,
        hint: "Five spine joints, two neck joints and the head on the example character's mesh, with baked weights" },
    Example { shown: true, group: "Rigging", name: "Rig: tractor (mini car kit)", build: rig_tractor,
        hint: "The mini car kit's tractor: a body, four wheels of two sizes (the fronts steer) and its shovel on a hinge, fitted to the kit's primitives" },
    Example { shown: true, group: "Rigging", name: "Rig: aeroplane", build: rig_aeroplane,
        hint: "Ailerons, flaps, elevators, a rudder, a three-bladed propeller with pitch and folding landing gear, on Rig Proxy's shapes" },
    Example { shown: true, group: "Rigging", name: "Rig: helicopter", build: rig_helicopter,
        hint: "A four-bladed main rotor and a two-bladed tail rotor, spinning, blades pitching, on Rig Proxy's shapes" },
    Example { shown: true, group: "Rigging", name: "Rig: tank", build: rig_tank,
        hint: "A turret, a gun, five road wheels a side and two treads of 64 links that run round with the wheels, on Rig Proxy's shapes" },
    Example { shown: true, group: "Rigging", name: "Rig: gears and a piston", build: rig_machine,
        hint: "Three meshing gears, each turning the other way by the ratio of their radii, and a piston's rod sliding through its stroke" },
    Example { shown: true, group: "Rigging", name: "Rig: robot arm", build: rig_robot_arm,
        hint: "Six axes, a turntable, three hinges within their limits, a flange and a gripper, on Rig Proxy's shapes" },
    Example { shown: true, group: "Rigging", name: "Rig: quadruped", build: rig_quadruped,
        hint: "A horse-sized animal: spine, neck, head and tail chains and four five-joint legs, on Rig Proxy's shapes" },
    Example { shown: true, group: "Rigging", name: "Rig: tentacle", build: rig_tentacle,
        hint: "A chain of sixteen joints along a curve, sweeping and curling" },
    Example { shown: true, group: "Modelling", name: "Attributes: normals, tangents, UVs", build: attributes,
        hint: "A cube and a ball: hard normals and tangents made, an attribute renamed and one deleted; then one mesh (Unpack), unwrapped, its UVs moved (UV Transform)" },
    Example { shown: true, group: "USD", name: "Organise: copies, names, parents, collections", build: organise_scene,
        hint: "Duplicate, Rename, Reparent, Collection, Interactive Edit Session, Set Variable, Layer Break, Pass Through, a Placeholder and a compound, on a small set written by Write USD" },
    Example { shown: true, group: "USD", name: "Load VDB: a level-set sphere", build: volume,
        hint: "An OpenVDB file as a USD Volume: its grids listed, its box drawn" },
    Example { shown: true, group: "ICE", name: "ICE: noise and maths", build: ice_terrain,
        hint: "A grid made a terraced island: Perlin, Simplex and Cell Noise, Distance, Sine, Cosine, Exponential, Negate, Power, Square Root, Floor, Minimum, Maximum" },
    Example { shown: true, group: "ICE", name: "ICE: logic and conversions", build: ice_planet,
        hint: "A sphere banded and grooved by tests on latitude and longitude: comparisons, And, Or, Not, If, To Integer, To Float, To Vector, Modulo, Round, Ceiling, Sign" },
    Example { shown: true, group: "ICE", name: "ICE: rotations, matrices and arrays", build: ice_twist,
        hint: "A tower relaxed by Near Points and Array Average, twisted (Rotation from Axis and Angle, Euler Angles), tapered by a Ramp, moved by a matrix, coloured by a Colour Ramp; every constant type, a Parameter and a compound" },
    Example { shown: true, group: "Animation", name: "Time Warp and Blend", build: time_warp_blend,
        hint: "The test walk slowed, another sped up backwards, blended one into the other" },
    Example { shown: true, group: "Rendering", name: "Lights and light linking", build: lights,
        hint: "Point, sphere, disk, cylinder and distant lights on three shapes, two links in a Light Linker, Render Commons, Render Settings and Render Variables" },
    Example { shown: true, group: "Rendering", name: "Rray: displacement", build: features::rray_displacement,
        hint: "A cube subdivided into a ball, displaced by a checker image through a MaterialX displacement node, under the sky; Rray dices it in raster space (Subdivision Pixels, set per prim by a Geometry Render Settings). Switch the Viewer to Rray" },
    Example { shown: true, group: "Rendering", name: "Compositing: a slate", build: image_slate,
        hint: "Every image operator: the sky loaded, reformatted and graded, a card cropped, blurred, moved and merged over it, a matte shuffled into a layer and deleted, written as EXR and PNG" },
];

impl Example {
    /// Build the example, lay its graph out and bring it into view.
    pub fn load(&self, graph: &mut NodeGraphState, subnets: &mut IceGraphStore) -> String {
        let before: std::collections::HashSet<crate::types::IceGraphId> = subnets.subnets.keys().copied().collect();
        let message = (self.build)(graph, subnets);
        // ICE graphs built here: none of their nodes drawn over another.
        for (id, sub) in subnets.subnets.iter_mut() {
            if !before.contains(id) {
                crate::ice::ui::spread(sub);
            }
        }
        let (selected, many) = (graph.selected_node, graph.selected_nodes.clone());
        graph.auto_layout();
        graph.selected_node = selected;
        graph.selected_nodes = many;
        message
    }
}

// Helpers

fn p(x: f32, y: f32) -> egui::Pos2 {
    egui::pos2(x, y)
}

/// View the last operator: its output is the scene. Select `focus`.
fn finish(graph: &mut NodeGraphState, last: NodeId, focus: NodeId) {
    // Merge and Material Binding keep an input free, as when wired by hand.
    let ids: Vec<NodeId> = graph.nodes.iter().map(|n| n.id).collect();
    for id in ids {
        graph.keep_an_input_free(id);
    }
    graph.view_flag = Some(last);
    graph.view_output = 0;
    graph.selected_node = Some(focus);
    graph.selected_nodes = vec![focus];
}

/// View and select a clip operator.
fn view(graph: &mut NodeGraphState, node: NodeId) {
    finish(graph, node, node);
}

fn transform(t: [f32; 3], r: [f32; 3], s: [f32; 3]) -> NodeType {
    NodeType::Transform {
        translation: Vec3::from_array(t),
        rotation: Vec3::from_array(r),
        scale: Vec3::from_array(s),
        pivot: Default::default(),
        order: Default::default(),
    }
}

fn edit_poly(ops: Vec<PolyOp>, pending: PolySelection) -> NodeType {
    NodeType::EditPoly {
        ops,
        pending,
        edit: None,
        auto_collapse: false,
    }
}

fn picked(polys: Vec<u32>) -> PolySelection {
    PolySelection::picked_polys(polys)
}

fn missing_examples() -> &'static str {
    if example_files::dir().is_some() {
        ""
    } else {
        " The examples folder was not found: put it next to the program."
    }
}

// Basics

fn primitives(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(40.0, 20.0));
    let sphere = g.add_node("Sphere".into(), NodeType::sphere(0.6, 24), p(250.0, 20.0));
    let grid = g.add_node("Grid".into(), NodeType::grid(8, 8, 5.0), p(460.0, 20.0));
    let cube_x = g.add_node(
        "MoveCube".into(),
        transform([-1.2, 0.5, 0.0], [0.0, 30f32.to_radians(), 0.0], [1.0, 1.0, 1.0]),
        p(40.0, 120.0),
    );
    let sph_x = g.add_node(
        "MoveSphere".into(),
        transform([1.2, 0.6, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
        p(250.0, 120.0),
    );
    let m1 = g.add_node("Merge".into(), NodeType::merge(), p(145.0, 220.0));
    let m2 = g.add_node("MergeFloor".into(), NodeType::merge(), p(300.0, 320.0));
    g.add_connection(cube, 0, cube_x, 0);
    g.add_connection(sphere, 0, sph_x, 0);
    g.add_connection(cube_x, 0, m1, 0);
    g.add_connection(sph_x, 0, m1, 1);
    g.add_connection(m1, 0, m2, 0);
    g.add_connection(grid, 0, m2, 1);
    finish(g, m2, cube_x);
    "Shapes: select a Transform node and change its values in Parameters.".into()
}

/// A ball keyed to bounce: four keys of height, cycled; forward motion on two
/// keys, cycled with offset so it keeps going; a squash on contact.
fn keys_bounce(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::keys::{Infinity, Tangent};
    crate::graph_io::clear(g);
    g.scene = crate::node_graph::SceneRange {
        start: 1,
        end: 96,
        fps_num: 24,
        fps_den: 1,
        ..Default::default()
    };
    let ball = g.add_node("Ball".into(), NodeType::sphere(0.4, 24), p(40.0, 20.0));
    let grid = g.add_node("Floor".into(), NodeType::grid(8, 8, 12.0), p(260.0, 20.0));
    let mv = g.add_node(
        "Bounce".into(),
        transform([-4.0, 0.4, 0.0], [0.0; 3], [1.0; 3]),
        p(40.0, 120.0),
    );
    let merge = g.add_node("Merge".into(), NodeType::merge(), p(150.0, 220.0));
    g.add_connection(ball, 0, mv, 0);
    g.add_connection(mv, 0, merge, 0);
    g.add_connection(grid, 0, merge, 1);
    // Height: down on 1 and 25, up on 13. Sharp at the floor, eased at the top.
    for (f, v) in [(1.0, 0.4), (13.0, 2.6), (25.0, 0.4)] {
        g.set_key_value(mv, "translation/1", f, v);
    }
    // Forward: a metre a bounce, on and on.
    for (f, v) in [(1.0, -4.0), (25.0, -3.0)] {
        g.set_key_value(mv, "translation/0", f, v);
    }
    // Squash on contact: flat on 1 and 25, round by 4 and 22.
    for (f, v) in [(1.0, 0.7), (4.0, 1.0), (22.0, 1.0), (25.0, 0.7)] {
        g.set_key_value(mv, "scale/1", f, v);
    }
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == mv) {
        for c in &mut n.channels {
            match c.path.as_str() {
                "translation/1" => {
                    c.post = Infinity::Cycle;
                    for k in &mut c.keys {
                        if k.value < 1.0 {
                            k.in_type = Tangent::Linear;
                            k.out_type = Tangent::Linear;
                            k.broken = true;
                        } else {
                            k.in_type = Tangent::Flat;
                            k.out_type = Tangent::Flat;
                        }
                    }
                }
                "translation/0" => {
                    c.post = Infinity::CycleOffset;
                    for k in &mut c.keys {
                        k.in_type = Tangent::Linear;
                        k.out_type = Tangent::Linear;
                    }
                }
                _ => c.post = Infinity::Cycle,
            }
        }
    }
    finish(g, merge, mv);
    "Keys: Bounce's translate X and Y and scale Y are keyed. Press Play, or open the Curve Editor (Window menu) with Bounce selected: Y is cycled, X cycled with offset so the ball keeps going. Select a key there and pick a tangent type, or drag it.".into()
}

/// Two Local Animations of different lengths at different times, merged as they
/// are (Merge: the widest range) and lined up (Merge Animation).
fn local_animation(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::keys::Tangent;
    crate::graph_io::clear(g);
    g.scene = crate::node_graph::SceneRange {
        start: 1,
        end: 72,
        fps_num: 24,
        fps_den: 1,
        ..Default::default()
    };
    let cube = g.add_node(
        "Cube".into(),
        NodeType::CreateCube {
            size: 0.8,
            location: "/cube".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );
    let place_c = g.add_node(
        "PlaceCube".into(),
        transform([-1.5, 0.4, 0.0], [0.0; 3], [1.0; 3]),
        p(40.0, 120.0),
    );
    let rise = g.add_node(
        "Rise".into(),
        NodeType::LocalAnimation {
            start: 1,
            end: 24,
            inherited: serde_json::Value::Null,
        },
        p(40.0, 220.0),
    );
    let ball = g.add_node(
        "Ball".into(),
        NodeType::CreateSphere {
            radius: 0.4,
            segments: 24,
            location: "/ball".into(),
            xform: Default::default(),
        },
        p(300.0, 20.0),
    );
    let place_b = g.add_node(
        "PlaceBall".into(),
        transform([1.0, 0.4, 0.0], [0.0; 3], [1.0; 3]),
        p(300.0, 120.0),
    );
    let roll = g.add_node(
        "Roll".into(),
        NodeType::LocalAnimation {
            start: 49,
            end: 60,
            inherited: serde_json::Value::Null,
        },
        p(300.0, 220.0),
    );
    g.add_connection(cube, 0, place_c, 0);
    g.add_connection(place_c, 0, rise, 0);
    g.add_connection(ball, 0, place_b, 0);
    g.add_connection(place_b, 0, roll, 0);
    let merge = g.add_node("AsTheyAre".into(), NodeType::merge(), p(40.0, 330.0));
    g.add_connection(rise, 0, merge, 0);
    g.add_connection(roll, 0, merge, 1);
    let lined = g.add_node(
        "LinedUp".into(),
        NodeType::MergeAnimation {
            align: crate::types::AnimAlign::First,
            match_rate: false,
            inputs: 2,
        },
        p(300.0, 330.0),
    );
    g.add_connection(rise, 0, lined, 0);
    g.add_connection(roll, 0, lined, 1);
    g.sync_inherited();
    // The cube rises 2 m over its 23 frames; the ball rolls 3 m over 11.
    for (f, v) in [(0.0, 0.4), (23.0, 2.4)] {
        g.set_key_value(rise, "inherited/translation/1", f, v);
    }
    for (f, v) in [(0.0, 1.0), (11.0, 4.0)] {
        g.set_key_value(roll, "inherited/translation/0", f, v);
    }
    for (f, v) in [(0.0, 0.0), (11.0, -7.5)] {
        g.set_key_value(roll, "inherited/rotation/2", f, v);
    }
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == roll) {
        for c in &mut n.channels {
            for k in &mut c.keys {
                k.in_type = Tangent::Linear;
                k.out_type = Tangent::Linear;
            }
        }
    }
    finish(g, lined, lined);
    "Rise keys the cube's Transform on frames 1 to 24, Roll the ball's on 49 to 60, each on frames of its own. AsTheyAre merges them as they are: select it, the timeline shows frames 1 to 60. LinedUp (viewed) starts both on frame 1; set its Align to Stretch and the ball rolls over the cube's 23 frames.".into()
}

fn usd(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let shapes = g.add_node(
        "Shapes".into(),
        NodeType::load_usd(example_files::path(example_files::SHAPES_USD)),
        p(40.0, 20.0),
    );
    let table = g.add_node(
        "Table".into(),
        NodeType::load_usd(example_files::path(example_files::TABLE_USD)),
        p(300.0, 20.0),
    );
    let lift = g.add_node(
        "OnTable".into(),
        transform([0.0, 0.77, 0.0], [0.0, 0.0, 0.0], [0.35, 0.35, 0.35]),
        p(40.0, 120.0),
    );
    let merge = g.add_node("Merge".into(), NodeType::merge(), p(170.0, 220.0));
    g.add_connection(shapes, 0, lift, 0);
    g.add_connection(lift, 0, merge, 0);
    g.add_connection(table, 0, merge, 1);
    finish(g, merge, shapes);
    format!(
        "USD import: three shapes from one file, a table from another.{}",
        missing_examples()
    )
}

// Modelling

fn tower(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    // Polygon 3 is the top face of the cube; it keeps its index through
    // inset, extrude and bevel.
    let top = || picked(vec![3]);
    let group = ExtrudeMode::Group;
    let ops = vec![
        PolyOp::new(
            top(),
            PolyOpKind::Inset {
                amount: 0.12,
                by_polygon: false,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Extrude {
                height: 0.7,
                mode: group,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Bevel {
                height: 0.15,
                outline: 0.12,
                mode: group,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Extrude {
                height: 0.5,
                mode: group,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Bevel {
                height: 0.45,
                outline: -0.3,
                mode: group,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Inset {
                amount: 0.05,
                by_polygon: false,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Extrude {
                height: -0.2,
                mode: group,
            },
        ),
    ];
    let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(180.0, 20.0));
    let ep = g.add_node("Tower".into(), edit_poly(ops, top()), p(180.0, 130.0));
    g.add_connection(cube, 0, ep, 0);
    finish(g, ep, ep);
    "Edit Poly tower: seven live operations on the top face. Change their values in Parameters.".into()
}

fn panels(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    // The 36 cells keep their indices; new polygons are added after them.
    let cells = || picked((0..36).collect());
    let every_other = || picked((0..36).filter(|c| (c / 6 + c % 6) % 2 == 0).collect());
    let ops = vec![
        PolyOp::new(
            cells(),
            PolyOpKind::Inset {
                amount: 0.05,
                by_polygon: true,
            },
        ),
        PolyOp::new(
            cells(),
            PolyOpKind::Extrude {
                height: 0.08,
                mode: ExtrudeMode::ByPolygon,
            },
        ),
        PolyOp::new(
            every_other(),
            PolyOpKind::Bevel {
                height: 0.25,
                outline: -0.08,
                mode: ExtrudeMode::ByPolygon,
            },
        ),
    ];
    let grid = g.add_node("Grid".into(), NodeType::grid(6, 6, 3.0), p(180.0, 20.0));
    let ep = g.add_node("Panels".into(), edit_poly(ops, every_other()), p(180.0, 130.0));
    g.add_connection(grid, 0, ep, 0);
    finish(g, ep, ep);
    "Edit Poly panels: by-polygon inset and extrude on every cell, a bevel on every other one.".into()
}

fn goblet(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let cube = PolyMesh::from_mesh(&crate::node_graph::nodes::create_cube(1.0));
    // The four upright edges: one of them, grown into its ring.
    let up = cube
        .edges()
        .into_iter()
        .find(|e| (cube.verts[e[0] as usize] - cube.verts[e[1] as usize]).y.abs() > 0.9)
        .unwrap_or([0, 1]);
    let mut ring = PolySelection {
        level: SubLevel::Edge,
        edges: vec![up],
        ..Default::default()
    };
    ring.expand_edges(&cube, true);
    // Connect renumbers the polygons: find the top face on the mesh it
    // leaves. From there on the face keeps its index.
    let connect = PolyOp::new(ring.clone(), PolyOpKind::Connect { segments: 2 });
    let mut cut = cube.clone();
    connect.apply(&mut cut);
    let top_index = (0..cut.polys.len()).find(|q| cut.normal(*q).y > 0.9).unwrap_or(0) as u32;
    let top = || picked(vec![top_index]);
    let group = ExtrudeMode::Group;
    // Foot and stem, collapsed.
    let mut ops = vec![
        connect,
        PolyOp::new(
            top(),
            PolyOpKind::Transform {
                translate: [0.0; 3],
                rotate: [0.0, 0.0, 0.0, 1.0],
                scale: [0.3, 1.0, 0.3],
                falloff: 0.0,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Extrude {
                height: 0.7,
                mode: group,
            },
        ),
    ];
    crate::core::poly::collapse_all(&mut ops);
    // The cup, live.
    ops.push(PolyOp::new(
        top(),
        PolyOpKind::Bevel {
            height: 0.6,
            outline: 0.5,
            mode: group,
        },
    ));
    ops.push(PolyOp::new(
        top(),
        PolyOpKind::Extrude {
            height: 0.5,
            mode: group,
        },
    ));
    ops.push(PolyOp::new(
        top(),
        PolyOpKind::Inset {
            amount: 0.1,
            by_polygon: false,
        },
    ));
    ops.push(PolyOp::new(
        top(),
        PolyOpKind::Extrude {
            height: -0.9,
            mode: group,
        },
    ));
    ops.push(PolyOp::new(
        PolySelection {
            source: SelSource::All,
            ..Default::default()
        },
        PolyOpKind::Subdivide { iterations: 2 },
    ));
    let node = g.add_node("Cube".into(), NodeType::cube(1.0), p(180.0, 20.0));
    let ep = g.add_node("Goblet".into(), edit_poly(ops, top()), p(180.0, 130.0));
    g.add_connection(node, 0, ep, 0);
    finish(g, ep, ep);
    "Edit Poly goblet: three collapsed operations for the foot and stem, five live ones for the cup. Restore brings the collapsed ones back.".into()
}

fn bridge(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    // The two faces that look at each other: their centres lie in this box.
    let facing = PolySelection {
        source: SelSource::InBox {
            min: [-0.1, 0.4, -0.1],
            max: [0.1, 2.1, 0.1],
        },
        ..Default::default()
    };
    let ops = vec![
        PolyOp::new(facing, PolyOpKind::Bridge),
        PolyOp::new(
            PolySelection {
                level: SubLevel::Edge,
                source: SelSource::InBox {
                    min: [-0.6, 0.4, -0.6],
                    max: [0.6, 2.1, 0.6],
                },
                ..Default::default()
            },
            PolyOpKind::Connect { segments: 3 },
        ),
    ];
    // Two cubes, each a primitive of its own.
    let a = g.add_node(
        "Lower".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/lower".into(),
            xform: Default::default(),
        },
        p(60.0, 20.0),
    );
    let b = g.add_node(
        "Upper".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/upper".into(),
            xform: Default::default(),
        },
        p(300.0, 20.0),
    );
    let lift = g.add_node(
        "Lift".into(),
        transform([0.0, 2.5, 0.0], [0.0, 45f32.to_radians(), 0.0], [1.0, 1.0, 1.0]),
        p(300.0, 120.0),
    );
    let m = g.add_node("Merge".into(), NodeType::merge(), p(180.0, 220.0));
    let ep = g.add_node("Bridge".into(), edit_poly(ops, Default::default()), p(180.0, 320.0));
    g.add_connection(b, 0, lift, 0);
    g.add_connection(a, 0, m, 0);
    g.add_connection(lift, 0, m, 1);
    g.add_connection(m, 0, ep, 0);
    finish(g, ep, ep);
    "Edit Poly bridge: the selection is a box rule, so it still works when the Lift node turns the upper cube.".into()
}

fn sea_mine(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let all = || PolySelection {
        source: SelSource::All,
        ..Default::default()
    };
    // One round of subdivision turns the cube into 24 quads. They keep the
    // indices 0 to 23 through every inset, extrude and bevel that follows.
    let plates = || picked((0..24).collect());
    let long = || picked((0..24).filter(|q| q % 2 == 0).collect());
    let short = || picked((0..24).filter(|q| q % 2 == 1).collect());
    let each = ExtrudeMode::ByPolygon;
    // The hull, collapsed.
    let mut ops = vec![
        PolyOp::new(all(), PolyOpKind::Subdivide { iterations: 1 }),
        PolyOp::new(
            all(),
            PolyOpKind::Transform {
                translate: [0.0, 1.2, 0.0],
                rotate: [0.0, 0.0, 0.0, 1.0],
                scale: [2.4, 2.4, 2.4],
                falloff: 0.0,
            },
        ),
        PolyOp::new(
            plates(),
            PolyOpKind::Inset {
                amount: 0.06,
                by_polygon: true,
            },
        ),
        PolyOp::new(
            plates(),
            PolyOpKind::Extrude {
                height: -0.05,
                mode: each,
            },
        ),
        PolyOp::new(
            plates(),
            PolyOpKind::Inset {
                amount: 0.07,
                by_polygon: true,
            },
        ),
    ];
    crate::core::poly::collapse_all(&mut ops);
    // Horns and ports, live.
    ops.push(PolyOp::new(
        plates(),
        PolyOpKind::Bevel {
            height: 0.12,
            outline: -0.05,
            mode: each,
        },
    ));
    ops.push(PolyOp::new(
        long(),
        PolyOpKind::Bevel {
            height: 0.55,
            outline: -0.07,
            mode: each,
        },
    ));
    ops.push(PolyOp::new(
        long(),
        PolyOpKind::Bevel {
            height: 0.06,
            outline: 0.05,
            mode: each,
        },
    ));
    ops.push(PolyOp::new(
        short(),
        PolyOpKind::Inset {
            amount: 0.04,
            by_polygon: true,
        },
    ));
    ops.push(PolyOp::new(
        short(),
        PolyOpKind::Extrude {
            height: -0.12,
            mode: each,
        },
    ));
    ops.push(PolyOp::new(all(), PolyOpKind::Subdivide { iterations: 2 }));
    let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(180.0, 20.0));
    let ep = g.add_node("SeaMine".into(), edit_poly(ops, long()), p(180.0, 130.0));
    g.add_connection(cube, 0, ep, 0);
    finish(g, ep, ep);
    "Edit Poly sea mine: about ten thousand polygons. Change the height of the horns in operation 7, or lower the last Subdivide to see the cage.".into()
}

fn bolt(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let top = || picked(vec![3]);
    let all_edges = PolySelection {
        level: SubLevel::Edge,
        source: SelSource::All,
        ..Default::default()
    };
    let top_corners = PolySelection {
        level: SubLevel::Vertex,
        source: SelSource::InBox {
            min: [-2.0, 1.7, -2.0],
            max: [2.0, 3.0, 2.0],
        },
        ..Default::default()
    };
    let ops = vec![
        // Head: a slab, its edges taken off.
        PolyOp::new(
            PolySelection {
                source: SelSource::All,
                ..Default::default()
            },
            PolyOpKind::Transform {
                translate: [0.0, 0.2, 0.0],
                rotate: [0.0, 0.0, 0.0, 1.0],
                scale: [1.6, 0.4, 1.6],
                falloff: 0.0,
            },
        ),
        PolyOp::new(all_edges, PolyOpKind::Chamfer { amount: 0.06 }),
        // Shank: inset the top, pull it up, cut it into rings.
        PolyOp::new(
            top(),
            PolyOpKind::Inset {
                amount: 0.35,
                by_polygon: false,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Extrude {
                height: 1.5,
                mode: ExtrudeMode::Group,
            },
        ),
        PolyOp::new(Default::default(), PolyOpKind::Slice { axis: 1, offset: 0.8 }),
        PolyOp::new(Default::default(), PolyOpKind::Slice { axis: 1, offset: 1.2 }),
        PolyOp::new(Default::default(), PolyOpKind::Slice { axis: 1, offset: 1.6 }),
        // Tip: narrower, a spike on each corner, and a lid hinged open.
        PolyOp::new(top(), PolyOpKind::Outline { amount: -0.08 }),
        PolyOp::new(
            top_corners,
            PolyOpKind::ExtrudeVertex {
                height: 0.15,
                width: 0.08,
            },
        ),
        PolyOp::new(
            top(),
            PolyOpKind::Hinge {
                angle: 50.0,
                segments: 5,
                edge: 0,
            },
        ),
    ];
    let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(180.0, 20.0));
    let ep = g.add_node("Bolt".into(), edit_poly(ops, top()), p(180.0, 130.0));
    g.add_connection(cube, 0, ep, 0);
    finish(g, ep, ep);
    "Edit Poly bolt: chamfer, slice, outline, vertex extrude and hinge. Change the hinge angle in the last operation."
        .into()
}

// Lighting & Rendering

/// Martino's DeLorean scene: the car, a camera, a dome lit by the examples' sky
/// and a blue rect light, merged; Render Commons and Karma's Render Settings
/// after them, then Write USD and a husk Render Command. The layer and the
/// frames go to the temporary folder.
fn delorean_render(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::camera::Camera;
    use crate::core::light::{Light, LightType};
    use crate::core::properties::Value;
    use crate::core::render::{CommandSettings, RendererSettings, SceneSettings};
    let car = load_delorean(g);
    // Load USD's Y-up and metres toggle on.
    if let Some(NodeType::LoadUsd { convert, .. }) = g.nodes.iter_mut().find(|n| n.id == car).map(|n| &mut n.node_type)
    {
        *convert = true;
    }
    let camera = g.add_node(
        "Camera".into(),
        NodeType::Camera {
            location: "/scene/camera".into(),
            xform: crate::types::Xform::at([0.0, 3.0, 11.6], [-12.0, 0.0, 0.0]),
            camera: Camera {
                focal_length: 50.0,
                horizontal_aperture: 23.76,
                vertical_aperture: 13.37,
                clipping_range: [1.0, 1_000_000.0],
                ..Default::default()
            },
        },
        p(420.0, 20.0),
    );
    let shot = g.add_node(
        "Merge".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 3,
        },
        p(300.0, 120.0),
    );

    let mut dome = Light::new(LightType::Dome);
    dome.set("inputs:intensity", Value::Float(0.1));
    dome.set(
        "inputs:texture:file",
        Value::Asset(example_files::path(example_files::SKY_HDR)),
    );
    dome.set("inputs:texture:format", Value::Token("latlong".into()));
    let dome = g.add_node("DomeLight".into(), NodeType::light(dome), p(640.0, 120.0));
    let mut rect = Light::new(LightType::Rect);
    rect.set("inputs:color", Value::Color3f([0.2502537, 0.46810228, 0.63512963]));
    rect.set("inputs:exposure", Value::Float(5.0));
    rect.set("inputs:normalize", Value::Bool(true));
    let rect = g.add_node(
        "RectLight".into(),
        NodeType::Light {
            location: "/lights/rect".into(),
            // Angles worked out in the order lights turned in before they had one.
            xform: crate::types::Xform {
                order: crate::types::RotationOrder::before_orders(),
                ..crate::types::Xform::at([3.2311358, 2.9668941, 2.390841], [-55.98229, 52.89807, 49.75959])
            },
            light: rect,
        },
        p(860.0, 120.0),
    );
    let lit = g.add_node(
        "Merge2".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 4,
        },
        p(420.0, 240.0),
    );

    let dir = std::env::temp_dir().join("xms_lighting_rendering");
    let at = |f: &str| dir.join(f).to_string_lossy().to_string();
    let scene = g.add_node(
        "RenderCommons".into(),
        NodeType::RenderCommons {
            scene: SceneSettings {
                motion_blur: false,
                depth_of_field: false,
                output: at("render/beauty.$F4.exr"),
                ..Default::default()
            },
        },
        p(420.0, 360.0),
    );
    let mut arnold = RendererSettings::for_renderer("arnold");
    for (k, v) in [
        ("arnold:global:AA_samples", Value::Int(4)),
        ("arnold:global:GI_diffuse_depth", Value::Int(2)),
        ("arnold:global:GI_transmission_depth", Value::Int(8)),
    ] {
        arnold.values.insert(k.into(), v);
    }
    arnold.aovs.insert(
        "arnold".into(),
        ["RGBA", "diffuse", "specular", "transmission", "emission", "P", "Z", "N"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
    );
    let settings = g.add_node(
        "RenderSettings".into(),
        NodeType::RenderSettings { renderer: arnold },
        p(420.0, 460.0),
    );
    let write = g.add_node(
        "WriteUSD".into(),
        NodeType::write_usd(at("delorean_arnold.usda")),
        p(420.0, 560.0),
    );
    let render = g.add_node(
        "RenderCommand".into(),
        NodeType::RenderCommand {
            command: CommandSettings {
                custom_range: true,
                start: 1,
                end: 1,
                ..Default::default()
            },
        },
        p(420.0, 660.0),
    );

    g.add_connection(car, 0, shot, 0);
    g.add_connection(camera, 0, shot, 1);
    g.add_connection(shot, 0, lit, 0);
    g.add_connection(dome, 0, lit, 1);
    g.add_connection(rect, 0, lit, 2);
    g.add_connection(lit, 0, scene, 0);
    g.add_connection(scene, 0, settings, 0);
    g.add_connection(settings, 0, write, 0);
    g.add_connection(write, 0, render, 0);
    finish(g, settings, render);
    format!("The DeLorean lit by a dome (the examples' sky) and a blue rect light, through Camera at 1920 by 1080. The Image Viewer renders it with Arnold, in Imago; the Render Command runs a command line on the written stage (kick, or husk: pick in its presets) and writes {}.{}",
        at("render/beauty.0001.exr"), missing_examples())
}

// USD

fn load_delorean(g: &mut NodeGraphState) -> NodeId {
    crate::graph_io::clear(g);
    g.add_node(
        "DeLorean".into(),
        NodeType::load_usd(example_files::path(example_files::DELOREAN_USD)),
        p(180.0, 20.0),
    )
}

fn usd_heavy(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    let load = load_delorean(g);
    finish(g, load, load);
    format!("USD: 43 primitives, 461,595 triangles. The Parameters of the Load USD node list its materials and textures. The UV Editor tab shows its UVs.{}", missing_examples())
}

fn usd_pick(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    let load = load_delorean(g);
    let pick = g.add_node(
        "PickWheel".into(),
        NodeType::PickPrims {
            pattern: "Wheel_Front_L".into(),
        },
        p(180.0, 110.0),
    );
    let lift = g.add_node(
        "PullOut".into(),
        transform([0.6, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
        p(180.0, 200.0),
    );
    let edit = g.add_node(
        "EditWheel".into(),
        edit_poly(vec![], PolySelection::default()),
        p(180.0, 290.0),
    );
    g.add_connection(load, 0, pick, 0);
    g.add_connection(pick, 0, lift, 0);
    g.add_connection(lift, 0, edit, 0);
    finish(g, edit, pick);
    format!("USD pick: the front left wheel is picked by a path pattern, pulled out by the Transform, and is what the Edit Poly node edits. The other 42 primitives pass through untouched.{}", missing_examples())
}

fn usd_prune(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    let load = load_delorean(g);
    let prune = g.add_node(
        "WheelsOnly".into(),
        NodeType::PrunePrims {
            pattern: String::new(),
            keep: true,
        },
        p(180.0, 110.0),
    );
    // What it keeps is in its Prims Location tab: every prim with Wheel or
    // Calliper in its name, at any depth.
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == prune) {
        n.locations = vec!["/**/*Wheel*".into(), "/**/*Calliper*".into()];
    }
    g.add_connection(load, 0, prune, 0);
    finish(g, prune, prune);
    format!("USD prune: only the primitives its Prims Location tab lists are kept. Switch Matches to \"Remove\" for the car without its wheels.{}", missing_examples())
}

fn gather_shot(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::gather::{self, Override, Source};
    crate::graph_io::clear(g);
    let ground = g.add_node("Ground".into(), NodeType::grid(10, 10, 12.0), p(40.0, -80.0));
    let shot = g.add_node(
        "Shot".into(),
        NodeType::SetVariable {
            vars: vec![crate::core::vars::Variable::new("shot", "sh010")],
        },
        p(40.0, 20.0),
    );
    // The shot's folder, its {shot} from the Set Variable above.
    let pattern = |shot: &str| {
        format!(
            "{}/{shot}/cache/{{type}}/{{asset}}/v{{version}}/{{asset}}.usda",
            example_files::path(example_files::SHOT_DIR)
        )
    };
    let mut node = NodeType::gather_assets(Source::Folder {
        pattern: pattern("{shot}"),
    });
    // Gathered once, as Refresh and Apply would: the boat kept at v001.
    let here = Source::Folder {
        pattern: pattern("sh010"),
    };
    if let NodeType::GatherAssets {
        snapshots, overrides, ..
    } = &mut node
    {
        if let Ok(items) = gather::gather(&here, "asset") {
            gather::keep(snapshots, gather::query(&here), items);
        }
        overrides.push(Override {
            key: "boat".into(),
            pin: Some(1),
            ..Default::default()
        });
    }
    let gathered = g.add_node("GatherShot".into(), node, p(40.0, 120.0));
    g.add_connection(ground, 0, shot, 0);
    g.add_connection(shot, 0, gathered, 0);
    finish(g, gathered, gathered);
    format!(
        "Gather Assets reads sh010's cache folder, over a ground: the hero and the boat in two versions, a rock, the camera. The boat is kept at v001, so it shows Newer. Set the Shot variable to sh020: not gathered for it, until Refresh.{}",
        missing_examples()
    )
}

fn usd_set_attribute(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::properties::{SetContext, Value};
    use crate::core::set_attribute::SetRow;
    let load = load_delorean(g);
    // Every prim with Wheel in its name, at any depth: invisible.
    let hide = g.add_node(
        "HideWheels".into(),
        NodeType::SetAttribute {
            rows: vec![SetRow {
                context: SetContext::Property,
                name: "visibility".into(),
                value: Value::Token("invisible".into()),
                keys: vec![],
            }],
        },
        p(180.0, 110.0),
    );
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == hide) {
        n.locations = vec!["/**/*Wheel*".into()];
    }
    // The root prim, a group with no geometry: one opinion on it.
    let asset = g.add_node(
        "Asset".into(),
        NodeType::SetAttribute {
            rows: vec![
                SetRow {
                    context: SetContext::Property,
                    name: "kind".into(),
                    value: Value::Token("component".into()),
                    keys: vec![],
                },
                SetRow {
                    context: SetContext::Object,
                    name: "displayColor".into(),
                    value: Value::Color3f([0.75, 0.75, 0.78]),
                    keys: vec![],
                },
            ],
        },
        p(180.0, 200.0),
    );
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == asset) {
        n.locations = vec!["/*".into()];
    }
    g.add_connection(load, 0, hide, 0);
    g.add_connection(hide, 0, asset, 0);
    finish(g, asset, asset);
    format!("USD set attribute: HideWheels makes every prim with Wheel in its name invisible; Asset sets kind and a displayColor on the root prim, a group: one opinion each, on the group. Add a Write USD node after Asset to see them written.{}", missing_examples())
}

fn usd_material_binding(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::material::PreviewSurface;
    let load = load_delorean(g);
    let paint = g.add_node(
        "CarPaint".into(),
        NodeType::Material {
            surface: PreviewSurface {
                diffuse_color: [0.45, 0.02, 0.02],
                metallic: 0.6,
                roughness: 0.3,
                clearcoat: 1.0,
                ..Default::default()
            },
        },
        p(-60.0, 90.0),
    );
    let chrome = g.add_node(
        "Chrome".into(),
        NodeType::Material {
            surface: PreviewSurface {
                diffuse_color: [0.9, 0.9, 0.9],
                metallic: 1.0,
                roughness: 0.08,
                ..Default::default()
            },
        },
        p(-60.0, 170.0),
    );
    let looks = g.add_node(
        "Looks".into(),
        NodeType::MaterialBinding {
            library: crate::types::material_library(),
            inputs: 3,
            bindings: vec![],
            options: vec![],
        },
        p(180.0, 110.0),
    );
    // Row 1, the whole model, gets input 1; row 2, the wheels, input 2.
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == looks) {
        n.locations = vec!["/*".into(), "/**/*Wheel*".into()];
    }
    g.add_connection(load, 0, looks, 0);
    g.add_connection(paint, 0, looks, 1);
    g.add_connection(chrome, 0, looks, 2);
    finish(g, looks, looks);
    format!("USD material binding: CarPaint and Chrome go under /materials; row 1 of the Bindings tab binds input 1 to the whole model, row 2 input 2 to the wheels, the later row winning. Switch the Viewer to Textured to see them, and add a Write USD node to write them.{}", missing_examples())
}

/// Shapes and two cameras: a perspective one at the front, an orthographic one
/// above, all in one Merge.
fn cameras(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::camera::{Camera, Projection};
    crate::graph_io::clear(g);
    let cube = g.add_node(
        "Cube".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/set/cube".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 32,
            location: "/set/sphere".into(),
            xform: Default::default(),
        },
        p(260.0, 20.0),
    );
    let grid = g.add_node(
        "Grid".into(),
        NodeType::CreateGrid {
            rows: 10,
            cols: 10,
            size: 6.0,
            location: "/set/ground".into(),
            xform: Default::default(),
        },
        p(480.0, 20.0),
    );
    let place = |g: &mut NodeGraphState, id: NodeId, t: [f32; 3]| {
        let move_it = g.add_node(
            format!("Place{}", id.0),
            NodeType::Transform {
                translation: Vec3::from(t),
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            p(0.0, 0.0),
        );
        g.add_connection(id, 0, move_it, 0);
        move_it
    };
    let cube_at = place(g, cube, [-1.0, 0.5, 0.0]);
    let sphere_at = place(g, sphere, [1.0, 0.5, 0.0]);
    for (id, x) in [(cube_at, 40.0), (sphere_at, 260.0)] {
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == id) {
            n.position = p(x, 110.0);
        }
    }
    let front = g.add_node(
        "Front".into(),
        NodeType::Camera {
            location: "/cameras/front".into(),
            xform: crate::types::Xform::at([0.0, 1.6, 5.5], [-12.0, 0.0, 0.0]),
            camera: Camera {
                focal_length: 35.0,
                horizontal_aperture: 36.0,
                vertical_aperture: 24.0,
                ..Default::default()
            },
        },
        p(700.0, 20.0),
    );
    // Orthographic: its gate, in tenths of a scene unit, is what it sees (8 m across).
    let top = g.add_node(
        "Top".into(),
        NodeType::Camera {
            location: "/cameras/top".into(),
            xform: crate::types::Xform::at([0.0, 10.0, 0.0], [-90.0, 0.0, 0.0]),
            camera: Camera {
                projection: Projection::Orthographic,
                horizontal_aperture: 80.0,
                vertical_aperture: 60.0,
                ..Default::default()
            },
        },
        p(920.0, 20.0),
    );
    let merge = g.add_node(
        "Merge".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 5,
        },
        p(480.0, 220.0),
    );
    for (k, src) in [cube_at, sphere_at, grid, front, top].into_iter().enumerate() {
        g.add_connection(src, 0, merge, k);
    }
    finish(g, merge, front);
    "Cameras: Front, a 35 mm lens on a full-frame gate, and Top, orthographic, 8 m across. Choose one in the Viewer's camera menu (Perspective) or press Look through on the operator; navigating leaves it.".into()
}

/// A variant set made in Imago: on /asset, `shape`, its variants a cube and a
/// sphere (Variant in Create), over a ground grid.
fn variant_shapes(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::variant::VariantMode;
    crate::graph_io::clear(g);
    let ground = g.add_node(
        "Ground".into(),
        NodeType::CreateGrid {
            rows: 10,
            cols: 10,
            size: 6.0,
            location: "/set/ground".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );
    let cube = g.add_node(
        "Cube".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/asset/cube".into(),
            xform: Default::default(),
        },
        p(260.0, 20.0),
    );
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 32,
            location: "/asset/sphere".into(),
            xform: Default::default(),
        },
        p(480.0, 20.0),
    );
    // Each sits on the ground.
    let mut lifted = vec![];
    for (id, x) in [(cube, 260.0), (sphere, 480.0)] {
        let lift = g.add_node(
            "Lift".into(),
            NodeType::Transform {
                translation: Vec3::new(0.0, 0.5, 0.0),
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            p(x, 110.0),
        );
        g.add_connection(id, 0, lift, 0);
        lifted.push(lift);
    }
    let variant = g.add_node(
        "Variant".into(),
        NodeType::Variant {
            mode: VariantMode::Create,
            choices: vec![],
            location: "/asset".into(),
            set: "shape".into(),
            names: vec!["cube".into(), "sphere".into()],
            selected: "cube".into(),
        },
        p(260.0, 220.0),
    );
    g.add_connection(ground, 0, variant, 0);
    g.add_connection(lifted[0], 0, variant, 1);
    g.add_connection(lifted[1], 0, variant, 2);
    finish(g, variant, variant);
    "Variant set: /asset has the set shape, its variants cube and sphere, one per input after the ground. Change Shown on the Variant, or right-click /asset in the Scene Explorer (Variant Select). Write USD writes the set with both variants.".into()
}

/// A variant set made from stages: on /asset, `model`, its variants the teapot
/// and the car kit's vehicle, each referenced below /asset (Variant in Create).
fn variant_stages(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::variant::VariantMode;
    use crate::usd_scene::LoadMode;
    crate::graph_io::clear(g);
    let mut loads = vec![];
    for (name, file, at, x) in [
        ("Teapot", example_files::TEAPOT_USD, "/asset/teapot", 40.0),
        ("Vehicle", example_files::CAR_KIT_USD, "/asset/vehicle", 300.0),
    ] {
        let id = g.add_node(
            name.into(),
            NodeType::LoadUsd {
                path: example_files::path(file),
                mode: LoadMode::Reference,
                location: at.into(),
                prim: String::new(),
                convert: false,
                mask: vec![],
                payloads: Default::default(),
            },
            p(x, 20.0),
        );
        loads.push(id);
    }
    let variant = g.add_node(
        "Variant".into(),
        NodeType::Variant {
            mode: VariantMode::Create,
            choices: vec![],
            location: "/asset".into(),
            set: "model".into(),
            names: vec!["teapot".into(), "vehicle".into()],
            selected: "teapot".into(),
        },
        p(170.0, 130.0),
    );
    g.add_connection(loads[0], 0, variant, 1);
    g.add_connection(loads[1], 0, variant, 2);
    finish(g, variant, variant);
    format!("Variant set from stages: /asset has the set model, its variants the teapot and the car kit's vehicle, each a Load USD referencing its file below /asset. Change Shown, or right-click /asset in the Scene Explorer (Variant Select); the vehicle's own wheels set is chosen the same way. Write USD writes the set, each variant a reference to its file. {BOXES}{}", missing_examples())
}

/// The Cameras scene, edited after it is made: Edit Primitive on
/// /cameras/front (Camera) overriding its focal length, and on /set (Xform,
/// the group Imago made above the shapes) moving it back with what is below it.
fn edit_primitive(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use crate::core::edit_primitive::EditKind;
    cameras(g, store);
    let merge = g.view_flag.expect("the cameras scene is viewed");
    let edit = |kind: EditKind, edits: &[(&str, serde_json::Value)]| NodeType::EditPrimitive {
        kind,
        edits: edits.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
    };
    let lens = g.add_node(
        "Lens".into(),
        edit(EditKind::Camera, &[("focalLength", serde_json::json!(85.0))]),
        p(480.0, 320.0),
    );
    let back = g.add_node(
        "MoveSet".into(),
        edit(EditKind::Xform, &[("translate", serde_json::json!([0.0, 0.0, -1.5]))]),
        p(480.0, 420.0),
    );
    for (id, at) in [(lens, "/cameras/front"), (back, "/set")] {
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == id) {
            n.locations = vec![at.into()];
        }
    }
    g.add_connection(merge, 0, lens, 0);
    g.add_connection(lens, 0, back, 0);
    finish(g, back, lens);
    "Edit Primitive: the Cameras scene edited after it is made. Lens overrides the Front camera's focal length (85, marked with a pencil in its form; the rest of its lens is the camera's own). MoveSet moves /set, the group above the shapes, 1.5 back: the shapes move with it. Select either to see its prim's form; change a value to override it, ↺ to give it back.".into()
}

/// Martino's material bindings graph: shapes at Primitive Locations under
/// /root/asset, one Merge, Transforms by location, and two Material Bindings:
/// the first puts four materials under /root/materials and binds three by row,
/// the second binds the first one's ground material by Location.
fn material_bindings(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::material::{BindTo, PreviewSurface};
    use crate::core::uv::UvMethod;
    crate::graph_io::clear(g);
    let colour = |c: [f32; 3]| NodeType::Material {
        surface: PreviewSurface {
            diffuse_color: c,
            ..Default::default()
        },
    };
    let locate = |g: &mut NodeGraphState, id: NodeId, rows: &[&str]| {
        if let Some(n) = g.nodes.iter_mut().find(|n| n.id == id) {
            n.locations = rows.iter().map(|r| r.to_string()).collect();
        }
    };
    let transform = |t: [f32; 3], r: [f32; 3], s: [f32; 3]| NodeType::Transform {
        translation: Vec3::from(t),
        rotation: Vec3::from(r),
        scale: Vec3::from(s),
        pivot: Default::default(),
        order: Default::default(),
    };

    // The shapes.
    let cube = g.add_node(
        "Cube".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/root/asset/cube".into(),
            xform: Default::default(),
        },
        p(80.0, -620.0),
    );
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 32,
            location: "/root/asset/sphere".into(),
            xform: Default::default(),
        },
        p(310.0, -620.0),
    );
    let grid = g.add_node(
        "Grid".into(),
        NodeType::CreateGrid {
            rows: 10,
            cols: 10,
            size: 2.0,
            location: "/root/asset/grid".into(),
            xform: Default::default(),
        },
        p(545.0, -620.0),
    );
    let grid_uv = g.add_node(
        "UVUnwrap".into(),
        NodeType::UvUnwrap {
            method: UvMethod::Conformal,
            angle: 66.0,
            margin: 0.02,
            axis: 1,
            tiles: 1,
        },
        p(545.0, -530.0),
    );
    let sphere2 = g.add_node(
        "Sphere2".into(),
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 32,
            location: "/root/asset/sphere_2".into(),
            xform: Default::default(),
        },
        p(760.0, -620.0),
    );
    let turn = g.add_node(
        "Transform".into(),
        transform([-2.65, 0.0, 1.97], [0.0, -1.5009831, 0.0], [1.0; 3]),
        p(760.0, -530.0),
    );
    let sphere2_uv = g.add_node(
        "UVUnwrap2".into(),
        NodeType::UvUnwrap {
            method: UvMethod::Box,
            angle: 66.0,
            margin: 0.02,
            axis: 1,
            tiles: 1,
        },
        p(760.0, -440.0),
    );
    // One Merge for all four, where chaining Merges was needed before.
    let merge = g.add_node(
        "Merge".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 4,
        },
        p(395.0, -340.0),
    );
    // Each Transform moves the primitive its Prims Location tab names.
    let move_sphere = g.add_node(
        "MoveSphere".into(),
        transform([-2.32, 0.0, 0.0], [0.0; 3], [1.0; 3]),
        p(395.0, -230.0),
    );
    locate(g, move_sphere, &["/root/asset/sphere"]);
    let move_grid = g.add_node(
        "MoveGrid".into(),
        transform([0.0, 0.0, 3.0], [0.0; 3], [1.0, 1.0, 1.35]),
        p(395.0, -130.0),
    );
    locate(g, move_grid, &["/root/asset/grid"]);

    // The materials, on the first Material Binding's side.
    let plastic = g.add_node("basePlastic".into(), colour([0.55, 0.18, 0.18]), p(60.0, 35.0));
    let metal = g.add_node("baseMetal".into(), colour([0.0, 0.18, 0.18]), p(60.0, 130.0));
    let ground = g.add_node(
        "ground".into(),
        NodeType::Material {
            surface: PreviewSurface {
                textures: [(
                    "diffuseColor".to_string(),
                    concat!(env!("CARGO_MANIFEST_DIR"), "/assets/splash.png").to_string(),
                )]
                .into(),
                ..Default::default()
            },
        },
        p(60.0, 225.0),
    );
    let spare = g.add_node("test_placeHolder".into(), colour([0.207, 0.307, 0.097]), p(60.0, 320.0));
    // Rows 1 to 3 bind inputs 1 to 3; input 4 goes into the library unbound.
    let bind = g.add_node(
        "MaterialBinding".into(),
        NodeType::MaterialBinding {
            library: "/root/materials".into(),
            inputs: 5,
            bindings: vec![],
            options: vec![],
        },
        p(395.0, 115.0),
    );
    locate(g, bind, &["/root/asset/cube", "/root/asset/sphere", "/root/asset/grid"]);
    // A material already in the scene, bound by Location.
    let bind_ground = g.add_node(
        "MaterialBinding2".into(),
        NodeType::MaterialBinding {
            library: crate::types::material_library(),
            inputs: 1,
            bindings: vec![BindTo::Path("/root/materials/ground".into())],
            options: vec![],
        },
        p(395.0, 300.0),
    );
    locate(g, bind_ground, &["/root/asset/sphere_2"]);
    let write = g.add_node(
        "WriteUSD".into(),
        NodeType::write_usd(
            std::env::temp_dir()
                .join("xms_material_bindings.usda")
                .to_string_lossy()
                .to_string(),
        ),
        p(395.0, 420.0),
    );

    g.add_connection(grid, 0, grid_uv, 0);
    g.add_connection(sphere2, 0, turn, 0);
    g.add_connection(turn, 0, sphere2_uv, 0);
    for (k, src) in [cube, sphere, grid_uv, sphere2_uv].into_iter().enumerate() {
        g.add_connection(src, 0, merge, k);
    }
    g.add_connection(merge, 0, move_sphere, 0);
    g.add_connection(move_sphere, 0, move_grid, 0);
    g.add_connection(move_grid, 0, bind, 0);
    for (k, m) in [plastic, metal, ground, spare].into_iter().enumerate() {
        g.add_connection(m, 0, bind, k + 1);
    }
    g.add_connection(bind, 0, bind_ground, 0);
    g.add_connection(bind_ground, 0, write, 0);
    finish(g, write, bind);
    "Material bindings: four shapes in one Merge; MaterialBinding puts basePlastic, baseMetal, ground and test_placeHolder under /root/materials and binds the first three to the cube, the sphere and the grid by row; MaterialBinding2 binds ground to the second sphere by Location. Switch the Viewer to Textured to see them; Write USD writes them to the temporary folder.".into()
}

/// Three MaterialX operators bound to three spheres: a metal standard_surface,
/// an OpenPBR plastic, and a standard_surface whose colour is an image.
fn materialx_shaders(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use xms_matx::{Graph, Value};
    let lib = crate::materialx::lib();
    crate::graph_io::clear(g);
    let f = |x: f32| Value::Floats(vec![x]);
    let rgb = |r: f32, gr: f32, b: f32| Value::Floats(vec![r, gr, b]);

    // Gold: a metal standard_surface.
    let mut gold = Graph::standard_surface(lib);
    let s = gold.surface_shader().expect("a new graph has its surface");
    gold.set_value(s, "base_color", rgb(1.0, 0.766, 0.336));
    gold.set_value(s, "metalness", f(1.0));
    gold.set_value(s, "specular_roughness", f(0.25));
    // Red plastic: an OpenPBR surface.
    let mut red = Graph::new();
    let o = red
        .add(lib, "open_pbr_surface", [0.0, 0.0])
        .expect("open_pbr_surface is in the library");
    let m = red
        .add(lib, "surfacematerial", [320.0, 0.0])
        .expect("surfacematerial is in the library");
    red.connect(lib, o, "out", m, "surfaceshader")
        .expect("a surface shader goes into a material");
    red.set_value(o, "base_color", rgb(0.6, 0.05, 0.05));
    red.set_value(o, "specular_roughness", f(0.4));
    // Glass: an OpenPBR surface that lets light through, tinted blue.
    let mut glass = Graph::open_pbr_surface(lib);
    let o = glass.surface_shader().expect("a new graph has its surface");
    glass.set_value(o, "transmission_weight", f(1.0));
    glass.set_value(o, "transmission_color", rgb(0.55, 0.8, 1.0));
    glass.set_value(o, "specular_roughness", f(0.05));
    // Textured: an image into a standard_surface's colour.
    let mut textured = Graph::standard_surface(lib);
    let s = textured.surface_shader().expect("a new graph has its surface");
    let img = textured
        .add(lib, "image", [-320.0, 0.0])
        .expect("image is in the library");
    textured.set_value(
        img,
        "file",
        Value::String(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/splash.png").into()),
    );
    textured
        .connect(lib, img, "out", s, "base_color")
        .expect("an image goes into a colour");
    textured.set_value(s, "specular_roughness", f(0.5));

    let sphere = |name: &str| NodeType::CreateSphere {
        radius: 0.5,
        segments: 48,
        location: format!("/root/{name}"),
        xform: Default::default(),
    };
    let shift = |x: f32| NodeType::Transform {
        translation: Vec3::new(x, 0.0, 0.0),
        rotation: Vec3::ZERO,
        scale: Vec3::ONE,
        pivot: Default::default(),
        order: Default::default(),
    };
    let a = g.add_node("GoldSphere".into(), sphere("gold"), p(60.0, -420.0));
    let a_at = g.add_node("Left".into(), shift(-1.3), p(60.0, -330.0));
    let b = g.add_node("RedSphere".into(), sphere("red"), p(290.0, -420.0));
    let c = g.add_node("TexturedSphere".into(), sphere("textured"), p(520.0, -420.0));
    let c_uv = g.add_node(
        "UVUnwrap".into(),
        NodeType::UvUnwrap {
            method: crate::core::uv::UvMethod::Box,
            angle: 66.0,
            margin: 0.02,
            axis: 1,
            tiles: 1,
        },
        p(520.0, -330.0),
    );
    let c_at = g.add_node("Right".into(), shift(1.3), p(520.0, -240.0));
    let d = g.add_node("GlassSphere".into(), sphere("glass"), p(750.0, -420.0));
    let d_at = g.add_node("FarRight".into(), shift(2.6), p(750.0, -330.0));
    let merge = g.add_node(
        "Merge".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 4,
        },
        p(290.0, -140.0),
    );
    let gold = g.add_node("Gold".into(), NodeType::MaterialX { graph: gold }, p(60.0, 35.0));
    let red = g.add_node("RedPlastic".into(), NodeType::MaterialX { graph: red }, p(60.0, 130.0));
    let textured = g.add_node(
        "Textured".into(),
        NodeType::MaterialX { graph: textured },
        p(60.0, 225.0),
    );
    let glass = g.add_node("Glass".into(), NodeType::MaterialX { graph: glass }, p(60.0, 320.0));
    let bind = g.add_node(
        "MaterialBinding".into(),
        NodeType::MaterialBinding {
            library: "/root/materials".into(),
            inputs: 5,
            bindings: vec![],
            options: vec![],
        },
        p(290.0, 80.0),
    );
    if let Some(n) = g.nodes.iter_mut().find(|n| n.id == bind) {
        n.locations = vec![
            "/root/gold".into(),
            "/root/red".into(),
            "/root/textured".into(),
            "/root/glass".into(),
        ];
    }
    let write = g.add_node(
        "WriteUSD".into(),
        NodeType::write_usd(
            std::env::temp_dir()
                .join("xms_materialx.usda")
                .to_string_lossy()
                .to_string(),
        ),
        p(290.0, 400.0),
    );

    g.add_connection(a, 0, a_at, 0);
    g.add_connection(c, 0, c_uv, 0);
    g.add_connection(c_uv, 0, c_at, 0);
    g.add_connection(d, 0, d_at, 0);
    for (k, src) in [a_at, b, c_at, d_at].into_iter().enumerate() {
        g.add_connection(src, 0, merge, k);
    }
    g.add_connection(merge, 0, bind, 0);
    for (k, m) in [gold, red, textured, glass].into_iter().enumerate() {
        g.add_connection(m, 0, bind, k + 1);
    }
    g.add_connection(bind, 0, write, 0);
    finish(g, write, gold);
    "MaterialX: Gold (standard_surface, metal), RedPlastic (open_pbr_surface), Textured (an image into a standard_surface) and Glass (open_pbr_surface, transmission) bound to four spheres under /root/materials. Textured shading shows each one's colour, its highlight as broad as it is rough, and the glass see-through and tinted. Double-click a MaterialX node, or select it and press ↓, to open its graph; the Viewer shows what it can of each shader. Write USD writes them as MaterialX networks to the temporary folder.".into()
}

// UV

fn uv_mine(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    sea_mine(g, store);
    let ep = g
        .nodes
        .iter()
        .find(|n| matches!(n.node_type, NodeType::EditPoly { .. }))
        .map(|n| n.id)
        .expect("sea mine has an Edit Poly node");
    let uv = g.add_node(
        "Unwrap".into(),
        NodeType::UvUnwrap {
            method: crate::core::uv::UvMethod::Conformal,
            angle: 50.0,
            margin: 0.01,
            axis: 1,
            tiles: 1,
        },
        p(180.0, 240.0),
    );
    g.add_connection(ep, 0, uv, 0);
    finish(g, uv, uv);
    "UV unwrap: open the UV Editor pane from the Panes menu. Lower the chart angle for more charts with less distortion.".into()
}

fn uv_udim(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let cube = g.add_node("Box".into(), NodeType::cube(1.0), p(260.0, 20.0));
    let sphere = g.add_node("Ball".into(), NodeType::sphere(0.5, 16), p(40.0, 20.0));
    let body = g.add_node(
        "Body".into(),
        transform([0.0, 1.5, 0.0], [0.0; 3], [1.6, 3.0, 1.0]),
        p(480.0, 110.0),
    );
    g.add_connection(cube, 0, body, 0);
    let mut last = body;
    // Two hands: a palm with three fingers beside it, well away from the body.
    for (h, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let x = side * 3.0;
        let col = 40.0 + h as f32 * 220.0;
        let palm = g.add_node(
            format!("Palm{}", h + 1),
            transform([x, 1.5, 0.0], [0.0; 3], [1.0, 1.0, 0.5]),
            p(col, 110.0),
        );
        g.add_connection(sphere, 0, palm, 0);
        let mut hand = palm;
        for f in 0..3 {
            let row = 200.0 + f as f32 * 90.0;
            let finger = g.add_node(
                format!("Finger{}_{}", h + 1, f + 1),
                transform([x - 0.3 + f as f32 * 0.3, 2.35, 0.0], [0.0; 3], [0.2, 0.7, 0.2]),
                p(col + 110.0, row),
            );
            let merge = g.add_node(
                format!("Hand{}_{}", h + 1, f + 1),
                NodeType::Merge {
                    mode: MergeMode::Flatten,
                    inputs: 2,
                },
                p(col, row + 45.0),
            );
            g.add_connection(cube, 0, finger, 0);
            g.add_connection(hand, 0, merge, 0);
            g.add_connection(finger, 0, merge, 1);
            hand = merge;
        }
        let join = g.add_node(
            format!("Join{}", h + 1),
            NodeType::Merge {
                mode: MergeMode::Flatten,
                inputs: 2,
            },
            p(480.0, 300.0 + h as f32 * 100.0),
        );
        g.add_connection(last, 0, join, 0);
        g.add_connection(hand, 0, join, 1);
        last = join;
    }
    let uv = g.add_node(
        "Unwrap".into(),
        NodeType::UvUnwrap {
            method: crate::core::uv::UvMethod::Conformal,
            angle: 60.0,
            margin: 0.02,
            axis: 1,
            tiles: 3,
        },
        p(480.0, 500.0),
    );
    g.add_connection(last, 0, uv, 0);
    finish(g, uv, uv);
    "UDIM tiles: nine separate pieces over three tiles. The body has the most surface and takes 1001. Each hand keeps its palm and fingers together. Change the tile count on the Unwrap node.".into()
}

fn uv_edit(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    use crate::core::uv::{IslandEdit, UvMethod};
    crate::graph_io::clear(g);
    let cube = g.add_node("Box".into(), NodeType::cube(1.0), p(180.0, 20.0));
    let size = g.add_node(
        "Stretch".into(),
        transform([0.0, 0.5, 0.0], [0.0, 0.0, 0.0], [2.0, 1.0, 1.0]),
        p(180.0, 110.0),
    );
    let uv = g.add_node(
        "Unwrap".into(),
        NodeType::UvUnwrap {
            method: UvMethod::Conformal,
            angle: 45.0,
            margin: 0.03,
            axis: 1,
            tiles: 1,
        },
        p(180.0, 200.0),
    );
    let edit = g.add_node(
        "Arrange".into(),
        NodeType::UvEdit {
            edits: vec![
                IslandEdit {
                    island: 0,
                    offset: [0.0, 0.0],
                    rotate: 90.0,
                    scale: [1.0, 1.0],
                },
                IslandEdit {
                    island: 3,
                    offset: [0.05, 0.1],
                    rotate: 0.0,
                    scale: [0.6, 0.6],
                },
            ],
        },
        p(180.0, 290.0),
    );
    g.add_connection(cube, 0, size, 0);
    g.add_connection(size, 0, uv, 0);
    g.add_connection(uv, 0, edit, 0);
    finish(g, edit, edit);
    "UV edit: open the UV Editor pane. Click an island to select it, drag to move it; its values are in Parameters."
        .into()
}

// Animation & mocap

fn clip_basics(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let x = 180.0;
    let clip = g.add_node(
        "TestClip".into(),
        NodeType::TestClip {
            seconds: 4.0,
            fps_num: 30,
            fps_den: 1,
        },
        p(x, 20.0),
    );
    let rename = g.add_node(
        "Rename".into(),
        NodeType::RenameJoints {
            find: "Left".into(),
            replace: "L_".into(),
            strip_namespace: true,
            prefix: "hero_".into(),
        },
        p(x, 110.0),
    );
    let trim = g.add_node("Trim".into(), NodeType::TrimClip { head: 15, tail: 15 }, p(x, 200.0));
    let retime = g.add_node(
        "To24fps".into(),
        NodeType::Retime {
            fps_num: 24,
            fps_den: 1,
            mode: RetimeMode::Resample,
        },
        p(x, 290.0),
    );
    let tc = g.add_node(
        "Timecode".into(),
        NodeType::SetTimecode {
            hours: 10,
            minutes: 0,
            seconds: 0,
            frames: 0,
            drop_frame: false,
        },
        p(x, 380.0),
    );
    g.add_connection(clip, 0, rename, 0);
    g.add_connection(rename, 0, trim, 0);
    g.add_connection(trim, 0, retime, 0);
    g.add_connection(retime, 0, tc, 0);
    view(g, tc);
    g.selected_node = Some(trim);
    g.selected_nodes = vec![trim];
    "Clip basics: select each node in turn. The timeline shows that node's range, rate and timecode. Space plays."
        .into()
}

fn fbx_import(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let load = g.add_node(
        "Take".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::TAKE_FBX),
            take: 0,
        },
        p(180.0, 20.0),
    );
    let trim = g.add_node(
        "Trim".into(),
        NodeType::TrimClip { head: 120, tail: 120 },
        p(180.0, 120.0),
    );
    g.add_connection(load, 0, trim, 0);
    view(g, trim);
    format!(
        "FBX import: a motion capture take of two people, 120 fps, a second trimmed off each end. Space plays.{}",
        missing_examples()
    )
}

fn tpose(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let x = 180.0;
    let clip = g.add_node(
        "TestClip".into(),
        NodeType::TestClip {
            seconds: 2.0,
            fps_num: 30,
            fps_den: 1,
        },
        p(x, 20.0),
    );
    let pose = g.add_node(
        "TPose".into(),
        NodeType::AutoTPose {
            set_hip_height: true,
            hip_height: 95.0,
        },
        p(x, 110.0),
    );
    let arm = |joint: &str, z: f32| crate::core::anim::PoseEdit {
        joint: joint.into(),
        rotation: [0.0, 0.0, z],
        translation: [0.0; 3],
    };
    let fix = g.add_node(
        "FixPose".into(),
        NodeType::FixPose {
            edits: vec![arm("Take01:LeftArm", -20.0), arm("Take01:RightArm", 20.0)],
        },
        p(x, 200.0),
    );
    let skin = g.add_node("ProxySkin".into(), NodeType::ProxySkin { thickness: 1.6 }, p(x, 290.0));
    let write = g.add_node(
        "WriteTPose".into(),
        NodeType::WriteFbx {
            path: DEFAULT_WRITE_PATH.replace(".fbx", "_tpose.fbx"),
            mesh: true,
        },
        p(x, 380.0),
    );
    g.add_connection(clip, 0, pose, 0);
    g.add_connection(pose, 0, fix, 0);
    g.add_connection(fix, 0, skin, 0);
    g.add_connection(skin, 0, write, 0);
    view(g, skin);
    g.selected_node = Some(fix);
    g.selected_nodes = vec![fix];
    "T-pose and export: the Fix Pose node lowers both arms. Set a path on WriteTPose and press Write to export.".into()
}

fn mocap_tools(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let x = 180.0;
    let load = g.add_node(
        "Take".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::TAKE_FBX),
            take: 0,
        },
        p(x, 20.0),
    );
    let split = g.add_node(
        "OneCharacter".into(),
        NodeType::SplitSkeleton {
            picks: vec![crate::types::SplitPick::Character(0)],
        },
        p(x, 100.0),
    );
    let prune = g.add_node(
        "NoFingers".into(),
        NodeType::PruneJoints {
            words: "thumb, index, middle, ring, pinky, end".into(),
        },
        p(x, 180.0),
    );
    let trim = g.add_node("Trim".into(), NodeType::TrimClip { head: 120, tail: 240 }, p(x, 260.0));
    let smooth = g.add_node(
        "Smooth".into(),
        NodeType::SmoothClip {
            radius: 4,
            amount: 1.0,
            translations: true,
        },
        p(x, 340.0),
    );
    let place = g.add_node(
        "InPlace".into(),
        NodeType::InPlace {
            keep_height: true,
            to_root: false,
        },
        p(x, 420.0),
    );
    let floor = g.add_node("Floor".into(), NodeType::FloorClip { height: 0.0 }, p(x, 500.0));
    let mirror = g.add_node("Mirror".into(), NodeType::MirrorClip, p(x, 580.0));
    let lp = g.add_node("Loop".into(), NodeType::LoopClip { blend: 30 }, p(x, 660.0));
    for (a, b) in [
        (load, split),
        (split, prune),
        (prune, trim),
        (trim, smooth),
        (smooth, place),
        (place, floor),
        (floor, mirror),
        (mirror, lp),
    ] {
        g.add_connection(a, 0, b, 0);
    }
    view(g, lp);
    g.selected_node = Some(smooth);
    g.selected_nodes = vec![smooth];
    format!(
        "Mocap tools: one node per step. Put the view flag on any of them to see the clip at that point.{}",
        missing_examples()
    )
}

fn retarget(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let load = g.add_node(
        "Take".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::TAKE_FBX),
            take: 0,
        },
        p(40.0, 20.0),
    );
    let split = g.add_node(
        "OneCharacter".into(),
        NodeType::SplitSkeleton {
            picks: vec![crate::types::SplitPick::Character(0)],
        },
        p(40.0, 110.0),
    );
    let skel = g.add_node(
        "TargetSkeleton".into(),
        NodeType::TestClip {
            seconds: 1.0,
            fps_num: 30,
            fps_den: 1,
        },
        p(300.0, 110.0),
    );
    let ret = g.add_node("Retarget".into(), NodeType::Retarget, p(170.0, 220.0));
    let skin = g.add_node(
        "ProxySkin".into(),
        NodeType::ProxySkin { thickness: 1.6 },
        p(170.0, 320.0),
    );
    g.add_connection(load, 0, split, 0);
    g.add_connection(split, 0, ret, 0);
    g.add_connection(skel, 0, ret, 1);
    g.add_connection(ret, 0, skin, 0);
    view(g, skin);
    g.selected_node = Some(ret);
    g.selected_nodes = vec![ret];
    format!("Retarget: a captured performance on the 19-joint test skeleton, which rests with its arms down. Space plays.{}", missing_examples())
}

fn body_collide(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let take = g.add_node(
        "Take".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::RAGDOLL_TAKE),
            take: 0,
        },
        p(40.0, 20.0),
    );
    // Characterize before Car: side by side above Body Collide, in the order of its inputs.
    let who = g.add_node(
        "Characterize".into(),
        NodeType::Characterize { picks: vec![] },
        p(40.0, 85.0),
    );
    let car = g.add_node(
        "Car".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::RAGDOLL_SET),
            take: 0,
        },
        p(300.0, 20.0),
    );
    let body = g.add_node(
        "BodyCollide".into(),
        NodeType::Ragdoll {
            settings: Default::default(),
            view: Default::default(),
            limits: Default::default(),
        },
        p(170.0, 150.0),
    );
    g.add_connection(take, 0, who, 0);
    g.add_connection(who, 0, body, 0);
    // The car's geometry: Load FBX's second output.
    g.add_connection(car, 1, body, 1);
    view(g, body);
    g.selected_node = Some(body);
    g.selected_nodes = vec![body];
    format!("Body Collide: the actor walks through the car at frame 1341 and is seated by 1473. Scrub to frame 3000: hips on the seat, feet in the footwell. Bypass the node to see the capture. Display: Hulls shows the shapes that collide. Characterize shows which joint is which part.{}", missing_examples())
}

/// The obstacles of the Body Collide course: name, centre and size in metres,
/// turn about the vertical in degrees, the frames of the take it meets, and the
/// case it shows.
pub const COURSE: &[(&str, [f32; 3], [f32; 3], f32, (usize, usize), &str)] = &[
    ("kerb",    [1.56, 0.045,  0.45], [0.50, 0.09, 0.45],   0.0, (0, 45),    "standing on a kerb the capture did not have: knees bend, feet stay flat on it"),
    ("pole",    [2.03, 1.10,  -0.02], [0.05, 2.20, 0.05],   0.0, (40, 75),   "a thin pole the left arm swings into: the arm is carried round it"),
    ("wall",    [2.66, 1.00,  -0.55], [0.20, 2.00, 1.00],   0.0, (75, 100),  "a wall at a turn the right arm swings into: the arm is folded in, clear of the wall and of the body"),
    ("door",    [2.07, 1.00,  -1.25], [0.04, 2.00, 1.00], 113.0, (90, 125),  "a closed door the capture walks straight through: no way round it, so collisions fade out before it, he passes as captured, and they fade back in after, with nothing thrown"),
    ("seat",    [0.50, 0.20,  -1.15], [0.60, 0.40, 0.60],   0.0, (180, 600), "a block higher than the car seat in the capture: stood on, then sat on; feet and hips stay on top"),
    ("ledge",   [0.95, 0.66,  -1.20], [0.20, 0.08, 0.50],   0.0, (300, 600), "a ledge where the seated leg comes to rest: the leg lies on top of it instead of through it"),
];

/// Body Collide on a course of boxes, each one a case the solver handles, met
/// one after the other along the first 20 seconds of the car take.
fn body_collide_course(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let take = g.add_node(
        "Take".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::RAGDOLL_TAKE),
            take: 0,
        },
        p(40.0, 20.0),
    );
    // The walk, the climb and the first minutes seated: 600 frames.
    let trim = g.add_node(
        "First20s".into(),
        NodeType::TrimClip {
            head: 0,
            tail: COURSE_TAIL,
        },
        p(40.0, 100.0),
    );
    g.add_connection(take, 0, trim, 0);
    let mut set: Option<NodeId> = None;
    for (k, (name, centre, size, turn, _, _)) in COURSE.iter().enumerate() {
        let x = 300.0 + k as f32 * 150.0;
        let cube = g.add_node(
            name.to_string(),
            NodeType::CreateCube {
                size: 1.0,
                location: format!("/course/{name}"),
                xform: Default::default(),
            },
            p(x, 20.0),
        );
        let place = g.add_node(
            format!("Place_{name}"),
            transform(*centre, [0.0, turn.to_radians(), 0.0], *size),
            p(x, 100.0),
        );
        g.add_connection(cube, 0, place, 0);
        set = Some(match set {
            None => place,
            Some(prev) => {
                let merge = g.add_node(format!("Course{k}"), NodeType::merge(), p(x, 180.0));
                g.add_connection(prev, 0, merge, 0);
                g.add_connection(place, 0, merge, 1);
                merge
            }
        });
    }
    let body = g.add_node(
        "BodyCollide".into(),
        NodeType::Ragdoll {
            settings: Default::default(),
            view: Default::default(),
            limits: Default::default(),
        },
        p(170.0, 260.0),
    );
    g.add_connection(trim, 0, body, 0);
    if let Some(set) = set {
        g.add_connection(set, 0, body, 1);
    }
    view(g, body);
    let cases: Vec<String> = COURSE
        .iter()
        .map(|(n, _, _, _, (a, b), what)| format!("{n} ({}-{}): {what}", 1200 + a, 1200 + b))
        .collect();
    format!("Body Collide on an obstacle course. Bypass the node to see the capture go through the boxes; Display: Hulls shows the shapes that collide. Frame by frame: {}.{}", cases.join("; "), missing_examples())
}

/// Frames cut from the end of the car take for the course: 600 remain.
const COURSE_TAIL: u32 = 8000 - 600;

// FBX and characters

fn fbx_studio(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let load = g.add_node(
        "Studio".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::STUDIO_FBX),
            take: 0,
        },
        p(180.0, 20.0),
    );
    finish(g, load, load);
    g.view_output = 1;
    format!("Load FBX: its Geometry output (the second) is viewed: a floor and a crate, with their materials. Click its view flag to go round its outputs. The properties list the meshes, materials, camera and light, and what is not read in full.{}", missing_examples())
}

/// Take, one character of it, the character file and a Retarget of the one onto
/// the other's rest pose. Returns (split, character, retarget).
fn take_onto_character(g: &mut NodeGraphState) -> (NodeId, NodeId, NodeId) {
    let take = g.add_node(
        "Take".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::TAKE_FBX),
            take: 0,
        },
        p(40.0, 20.0),
    );
    let split = g.add_node(
        "OneActor".into(),
        NodeType::SplitSkeleton {
            picks: vec![crate::types::SplitPick::Character(0)],
        },
        p(40.0, 110.0),
    );
    let who = g.add_node(
        "Character".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::CHARACTER_FBX),
            take: 0,
        },
        p(300.0, 20.0),
    );
    let ret = g.add_node("Retarget".into(), NodeType::Retarget, p(170.0, 220.0));
    g.add_connection(take, 0, split, 0);
    g.add_connection(split, 0, ret, 0);
    // The character in the pose its skin was bound in: its Rest output.
    g.add_connection(who, 2, ret, 1);
    (split, who, ret)
}

/// A Novasci clip (Mixamo skeleton) onto the 342-joint character.
fn novasci_onto_character(g: &mut NodeGraphState, clip: &str) -> NodeId {
    crate::graph_io::clear(g);
    let take = g.add_node(
        "Clip".into(),
        NodeType::LoadFbx {
            path: example_files::path(clip),
            take: 0,
        },
        p(40.0, 20.0),
    );
    let who = g.add_node(
        "Character".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::CHARACTER_FBX),
            take: 0,
        },
        p(300.0, 20.0),
    );
    let ret = g.add_node("Retarget".into(), NodeType::Retarget, p(170.0, 160.0));
    g.add_connection(take, 0, ret, 0);
    g.add_connection(who, 2, ret, 1);
    view(g, ret);
    ret
}

fn novasci_retarget(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    novasci_onto_character(g, example_files::NOVASCI_CLIP);
    format!("A Novasci clip (CC0, 66 joints on the Mixamo skeleton, a T-pose on frame 1) retargeted onto the 342-joint character: the joints are matched by the part of the body they are, so the two conventions meet. Put the view flag on Clip to see the source. The clips in examples/mocap/novasci ship with the program; the rest of the pack is fetched when asked for.{}", missing_examples())
}

fn novasci_download(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    novasci_onto_character(g, "mocap/novasci/ThumbsUp1.fbx");
    format!("ThumbsUp1 is not in the repository: the program asked to fetch it from the pack's page, under CC0, into the examples folder. Once it is there, this graph reads it like any file; Not now leaves the Clip node pointing at a file that is missing.{}", missing_examples())
}

fn retarget_character(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let (split, _, ret) = take_onto_character(g);
    let reach = g.add_node(
        "Reach".into(),
        NodeType::Reach {
            settings: Default::default(),
        },
        p(170.0, 320.0),
    );
    g.add_connection(ret, 0, reach, 0);
    g.add_connection(split, 0, reach, 1);
    view(g, reach);
    g.selected_node = Some(reach);
    g.selected_nodes = vec![reach];
    format!("Retarget onto a character: one actor of the example take on a 342-joint character, read with its skin and bind pose from Load FBX's Rest output. Reach then puts the feet where the actor's are, scaled to the character, and the human pass keeps the knees right. Put the view flag on Retarget to compare. Space plays.{}", missing_examples())
}

fn capture_skin(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let (split, who, ret) = take_onto_character(g);
    let reach = g.add_node(
        "Reach".into(),
        NodeType::Reach {
            settings: Default::default(),
        },
        p(170.0, 320.0),
    );
    let cap = g.add_node("Capture".into(), NodeType::Capture { falloff: 6.0 }, p(430.0, 220.0));
    let skin = g.add_node("Skin".into(), NodeType::Skin, p(300.0, 420.0));
    g.add_connection(ret, 0, reach, 0);
    g.add_connection(split, 0, reach, 1);
    g.add_connection(who, 1, cap, 0);
    g.add_connection(who, 2, cap, 1);
    g.add_connection(cap, 0, skin, 0);
    g.add_connection(who, 2, skin, 1);
    g.add_connection(reach, 0, skin, 2);
    view(g, skin);
    g.selected_node = Some(skin);
    g.selected_nodes = vec![skin];
    format!("Capture and Skin: the character's mesh weighted again by proximity to its bones (Capture), then that skin put on the retargeted take by joint name (Skin). Bypass Capture to use the weights the file came with. Space plays.{}", missing_examples())
}

/// The whole mocap pipeline, per actor: a folder of raw takes, split, each
/// actor placed (a Transform, still at zero), retargeted onto a skinned
/// character in its bind pose, feet put where the actor's are, kept out of the
/// set and out of itself, and written as FBX with the character's mesh and
/// skin.
fn mocap_pipeline(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let takes = g.add_node(
        "Takes".into(),
        NodeType::LoadFbxDir {
            dir: example_files::path(example_files::TAKES_DIR),
            index: 0,
            take: 0,
        },
        p(300.0, 20.0),
    );
    let split = g.add_node(
        "Actors".into(),
        NodeType::SplitSkeleton {
            picks: vec![
                crate::types::SplitPick::Character(0),
                crate::types::SplitPick::Character(1),
            ],
        },
        p(300.0, 120.0),
    );
    let who = g.add_node(
        "Character".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::CHARACTER_FBX),
            take: 0,
        },
        p(40.0, 20.0),
    );
    let set = g.add_node(
        "Set".into(),
        NodeType::LoadFbx {
            path: example_files::path(example_files::STUDIO_FBX),
            take: 0,
        },
        p(560.0, 20.0),
    );
    let place_set = g.add_node(
        "PlaceSet".into(),
        NodeType::Transform {
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            pivot: Default::default(),
            order: Default::default(),
        },
        p(700.0, 120.0),
    );
    g.add_connection(takes, 0, split, 0);
    g.add_connection(set, 1, place_set, 0);
    let mut first_collide = None;
    for k in 0..2usize {
        let x = 120.0 + k as f32 * 400.0;
        let n = k + 1;
        let place = g.add_node(
            format!("Place{n}"),
            NodeType::Transform {
                translation: Vec3::ZERO,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                pivot: Default::default(),
                order: Default::default(),
            },
            p(x, 240.0),
        );
        let ret = g.add_node(format!("Retarget{n}"), NodeType::Retarget, p(x, 340.0));
        let reach = g.add_node(
            format!("Reach{n}"),
            NodeType::Reach {
                settings: Default::default(),
            },
            p(x, 440.0),
        );
        let body = g.add_node(
            format!("BodyCollide{n}"),
            NodeType::Ragdoll {
                settings: Default::default(),
                view: Default::default(),
                limits: Default::default(),
            },
            p(x, 540.0),
        );
        let write = g.add_node(
            format!("Write{n}"),
            NodeType::WriteFbx {
                path: "{dir}/retargeted/{file}_{char}.fbx".into(),
                mesh: true,
            },
            p(x, 640.0),
        );
        g.add_connection(split, k, place, 0);
        g.add_connection(place, 0, ret, 0);
        g.add_connection(who, 2, ret, 1);
        g.add_connection(ret, 0, reach, 0);
        // The feet go where the placed actor's are.
        g.add_connection(place, 0, reach, 1);
        g.add_connection(reach, 0, body, 0);
        g.add_connection(place_set, 0, body, 1);
        g.add_connection(body, 0, write, 0);
        first_collide.get_or_insert(body);
    }
    let body = first_collide.unwrap();
    view(g, body);
    g.selected_node = Some(body);
    g.selected_nodes = vec![body];
    format!("Mocap folder: each take in the Takes folder is split into its actors; each actor is placed in the set (Place1, Place2: Transform, at zero), retargeted onto Character (its Rest output: bind pose and skin), its feet put where the actor's are (Reach), kept out of Set and out of itself (Body Collide), and written with the character's mesh and skin to {{dir}}/retargeted. Set is a stand-in: point it at your own set, and move it with PlaceSet. Press Solve on a Body Collide node to see one take; Write FBX with All files solves and writes every take in the folder.{}", missing_examples())
}

fn human_limits(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let walk = g.add_node(
        "Walk".into(),
        NodeType::TestClip {
            seconds: 2.0,
            fps_num: 30,
            fps_den: 1,
        },
        p(40.0, 20.0),
    );
    let fix = g.add_node(
        "BendBack".into(),
        NodeType::FixPose {
            edits: vec![crate::core::anim::PoseEdit {
                joint: "Take01:LeftForeArm".into(),
                rotation: [80.0, 0.0, 0.0],
                translation: [0.0; 3],
            }],
        },
        p(40.0, 110.0),
    );
    let lim = g.add_node(
        "HumanLimits".into(),
        NodeType::HumanLimits {
            limits: Default::default(),
        },
        p(170.0, 220.0),
    );
    g.add_connection(walk, 0, fix, 0);
    g.add_connection(fix, 0, lim, 0);
    g.add_connection(walk, 0, lim, 1);
    view(g, lim);
    g.selected_node = Some(lim);
    g.selected_nodes = vec![lim];
    "Human Limits: Fix Pose bends the left elbow 80 degrees the wrong way; Human Limits, against the walk before it, bends it back the way a human elbow goes and keeps the hand where it was. Put the view flag on BendBack to see the broken arm.".into()
}

// Martino: composed USD stages and ICE

/// One Load USD node on a stage example, viewed and selected.
fn stage(g: &mut NodeGraphState, name: &str, file: &str) -> NodeId {
    crate::graph_io::clear(g);
    let load = g.add_node(
        name.into(),
        NodeType::load_usd(example_files::path(file)),
        p(180.0, 20.0),
    );
    finish(g, load, load);
    load
}

const BOXES: &str = "The Scene Explorer lists the stage: each closed prim is drawn as its bounding box until it is opened, or tick Show all geometry.";

/// Two CC0 models from the USD Working Group's assets, merged.
fn open_assets(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let teapot = g.add_node(
        "Teapot".into(),
        NodeType::load_usd(example_files::path(example_files::TEAPOT_USD)),
        p(40.0, 20.0),
    );
    let cars = g.add_node(
        "CarKit".into(),
        NodeType::load_usd(example_files::path(example_files::CAR_KIT_USD)),
        p(300.0, 20.0),
    );
    let place = g.add_node(
        "PlaceCars".into(),
        transform([1.5, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
        p(300.0, 120.0),
    );
    let merge = g.add_node("Merge".into(), NodeType::merge(), p(170.0, 220.0));
    g.add_connection(cars, 0, place, 0);
    g.add_connection(teapot, 0, merge, 0);
    g.add_connection(place, 0, merge, 1);
    finish(g, merge, merge);
    format!("Two models published under CC0 by the USD Working Group: the PolyHaven teapot (2,472 triangles, two materials with textures: Textured mode shows them) and the mini car kit (six vehicles with variants, read as the stage composes them). Both ship with the program, in examples/usd, with their licences beside them. {BOXES}{}", missing_examples())
}

fn open_bike(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    stage(g, "Bike", example_files::BIKE_USDZ);
    format!("Carbon Frame Bike by Robert Schweier and prefrontal cortex, CC BY-SA 4.0: 331 meshes, 135,648 triangles, 31 materials, in a 27 MB usdz that is not in the repository. The program asked to fetch it, saying where from and under which licence; Not now leaves the node pointing at a file that is missing. {BOXES}{}", missing_examples())
}

fn open_elephant(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    stage(g, "Elephant", example_files::ELEPHANT_USDC);
    format!("Vietnamese Elephant with Monochord from Songs of Cultures by A.MUSE, CC BY-SA 4.0: three meshes, two textured materials, fetched into the examples folder with its textures when the example opens. {BOXES}{}", missing_examples())
}

fn street(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    stage(g, "Street", crate::examples_stage::STREET);
    format!("A street from four files: the road and pavements from a sublayer, three tables referenced from table.usda, the shapes on them in the variant \"cafe\", and an override in the root layer that moves the south pavement. {BOXES}{}", missing_examples())
}

fn strands(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    stage(g, "Strands", crate::examples_stage::STRANDS);
    format!("Curves as USD has them: linear, Bezier, Catmull-Rom and a closed B-spline, 600 strands of grass, and points whose width grows along a spiral. {BOXES}{}", missing_examples())
}

fn forest(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let load = g.add_node(
        "Forest".into(),
        NodeType::load_usd(example_files::path(crate::examples_stage::FOREST)),
        p(180.0, 20.0),
    );
    let turn = g.add_node(
        "Turn".into(),
        transform([0.0; 3], [0.0, 0.35, 0.0], [1.0; 3]),
        p(180.0, 130.0),
    );
    g.add_connection(load, 0, turn, 0);
    finish(g, turn, load);
    format!("4,900 trees and stones from one PointInstancer: three meshes, each drawn once per copy by GPU instancing. The Transform turns the whole forest by moving the placements; the shared meshes are not copied. {BOXES}{}", missing_examples())
}

fn hall(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    stage(g, "Hall", crate::examples_stage::TABLES);
    format!("64 tables, each an instanceable reference to table.usda: the five meshes of the table are read once and placed 64 times. {BOXES}{}", missing_examples())
}

fn lamps(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    stage(g, "Lamps", crate::examples_stage::LAMPS);
    format!("Each lamp has render geometry, a proxy of blocks and a guide showing its cone of light. With proxy on, the proxy is drawn in place of the render geometry; switch render, proxy and guide in the Scene Explorer. {BOXES}{}", missing_examples())
}

fn spherify(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let id = store.create_subnet("Spherify".into());
    if let Some(sub) = store.get_mut(id) {
        // Get P → Normalize → Multiply (by 1.2) → Set P → Execution Ports.
        let root = sub.root().expect("every ICE graph has a root");
        let get = sub.add_node("P".into(), IceGraphNodeType::get("P"), p(80.0, 200.0));
        let norm = sub.add_node(
            "Normalize".into(),
            IceGraphNodeType::Math {
                op: xms_ice::Math::Normalize,
            },
            p(220.0, 200.0),
        );
        let grow = sub.add_node(
            "Scale".into(),
            IceGraphNodeType::Math {
                op: xms_ice::Math::Multiply,
            },
            p(360.0, 200.0),
        );
        let set = sub.add_node("Set P".into(), IceGraphNodeType::set("P"), p(500.0, 200.0));
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == grow) {
            n.inputs[1].value = Some(xms_ice::Value::Float(1.2));
        }
        sub.add_connection(get, 0, norm, 0);
        sub.add_connection(norm, 0, grow, 0);
        sub.add_connection(grow, 0, set, 0);
        sub.add_connection(set, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.position = p(660.0, 200.0);
        }
    }
    let all = || PolySelection {
        source: SelSource::All,
        ..Default::default()
    };
    let cube = g.add_node("Cube".into(), NodeType::cube(1.0), p(180.0, 20.0));
    let dense = g.add_node(
        "Subdivide".into(),
        edit_poly(vec![PolyOp::new(all(), PolyOpKind::Subdivide { iterations: 3 })], all()),
        p(180.0, 130.0),
    );
    let tree = g.add_node(
        "Spherify".into(),
        NodeType::Ice {
            id,
            name: "Spherify".into(),
            references: 1,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        p(180.0, 240.0),
    );
    g.add_connection(cube, 0, dense, 0);
    g.add_connection(dense, 0, tree, 0);
    finish(g, tree, tree);
    "ICE graph: every point of the subdivided cube is set to unit length (Normalize), then scaled by 1.2 (Multiply), and written back as P (Set Data, run by the ExecutionPorts node). Select the Spherify node and press the down arrow to go inside; the up arrow comes back. Change Multiply's B in its parameters.".into()
}

/// An ICE graph's node, named as adding it from the menu names it.
fn ice_add(sub: &mut crate::ice::IceGraph, t: IceGraphNodeType, at: egui::Pos2) -> NodeId {
    let name = crate::types::subnet_node_label(&t).to_string();
    sub.add_node(name, t, at)
}

/// What input `input` of ICE node `id` holds while nothing is wired to it.
fn ice_value(sub: &mut crate::ice::IceGraph, id: NodeId, input: usize, v: xms_ice::Value) {
    if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == id) {
        n.inputs[input].value = Some(v);
    }
}

/// A shrink-wrap: a subdivided cube (2 m) as the scene, a sphere squashed by a
/// Transform on Reference 1. Inside, per point: Closest Point on Surface on the
/// reference finds the nearest place on the sphere (where the Viewer shows it:
/// the squash is taken into the cube's space), a Get Data wired to its
/// Polygon and Param UV reads P there, and Linear Interpolate blends from where the
/// point was by Blend (1: on the surface).
fn ice_shrink_wrap(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use xms_ice::{Math, Value};
    crate::graph_io::clear(g);
    let id = store.create_subnet("ShrinkWrap".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let surface = ice_add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec![],
            },
            p(40.0, 80.0),
        );
        let pos = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(40.0, 220.0));
        let near = ice_add(&mut *sub, IceGraphNodeType::ClosestPoint, p(260.0, 120.0));
        let there = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(480.0, 120.0));
        let blend = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Lerp }, p(700.0, 200.0));
        ice_value(&mut *sub, blend, 2, Value::Float(1.0));
        let set = ice_add(&mut *sub, IceGraphNodeType::set("P"), p(920.0, 200.0));
        sub.add_connection(surface, 0, near, 0);
        sub.add_connection(pos, 0, near, 1);
        sub.add_connection(near, xms_ice::CLOSEST_POLYGONS, there, crate::ice::READ_INDEX);
        sub.add_connection(near, xms_ice::CLOSEST_PARAM_UVS, there, crate::ice::READ_PARAM_UV);
        sub.add_connection(pos, 0, blend, 0);
        sub.add_connection(there, 0, blend, 1);
        sub.add_connection(blend, 0, set, 0);
        sub.add_connection(set, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.position = p(1140.0, 200.0);
        }
    }
    let all = || PolySelection {
        source: SelSource::All,
        ..Default::default()
    };
    let cube = g.add_node("Cube".into(), NodeType::cube(2.0), p(40.0, 20.0));
    let dense = g.add_node(
        "Subdivide".into(),
        edit_poly(vec![PolyOp::new(all(), PolyOpKind::Subdivide { iterations: 3 })], all()),
        p(40.0, 130.0),
    );
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 1.0,
            segments: 32,
            location: "/target/sphere".into(),
            xform: Default::default(),
        },
        p(300.0, 20.0),
    );
    let squash = g.add_node(
        "Squash".into(),
        transform([0.0; 3], [0.0, 0.0, 20f32.to_radians()], [1.6, 0.7, 1.1]),
        p(300.0, 130.0),
    );
    let wrap = g.add_node(
        "ShrinkWrap".into(),
        NodeType::Ice {
            id,
            name: "ShrinkWrap".into(),
            references: 1,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        p(160.0, 250.0),
    );
    g.add_connection(cube, 0, dense, 0);
    g.add_connection(sphere, 0, squash, 0);
    g.add_connection(dense, 0, wrap, 0);
    g.add_connection(squash, 0, wrap, 1);
    finish(g, wrap, wrap);
    "ICE shrink-wrap: every point of the subdivided cube goes to the nearest place on the squashed sphere wired into Reference 1. Go inside the ShrinkWrap node (down arrow): Closest Point on Surface searches the reference (Get Reference) from each P, a Get Data with its Polygon and Param UV wired reads P there, and Linear Interpolate blends from the cube by its T (1: on the sphere; try 0.5). Move or turn the Squash: the cube follows it where the Viewer shows it.".into()
}

/// An ISnippet of example `name` (`ice::SNIPPET_EXAMPLES`), named
/// `label`, at `at`.
fn snippet_op(g: &mut NodeGraphState, store: &mut IceGraphStore, name: &str, label: &str, at: egui::Pos2) -> NodeId {
    let text = crate::ice::SNIPPET_EXAMPLES
        .iter()
        .find(|(n, _, _)| *n == name)
        .map_or(crate::ice::SNIPPET, |(_, _, text)| *text);
    let id = store.create_snippet(label.into(), text);
    g.add_node(
        label.into(),
        NodeType::Ice {
            id,
            name: label.into(),
            references: 1,
            params: Default::default(),
            snippet: true,
            groom: false,
        },
        at,
    )
}

/// Two Snippet operators on a sphere: roughened by OSL's Perlin noise, then
/// relaxed towards each point's nearest points.
fn snippet_roughen_relax(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 1.0,
            segments: 48,
            location: "/shapes/sphere".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );
    let rough = snippet_op(g, store, "Snippet: roughen (noise)", "Roughen", p(40.0, 140.0));
    let relax = snippet_op(g, store, "Snippet: relax (near points)", "Relax", p(40.0, 260.0));
    g.add_connection(sphere, 0, rough, 0);
    g.add_connection(rough, 0, relax, 0);
    finish(g, relax, rough);
    "Snippets: Roughen pushes each point of the sphere out by noise(\"perlin\", P * Frequency), the value an OSL shader gets there; Relax moves each towards the middle of its nearest points (near_points, then get_data at their numbers). Select either for its code and parameters: change Amount, or Weight, or the code itself and press Ctrl+Enter. Bypass Relax to see the noise alone.".into()
}

/// A Snippet operator sticking a subdivided cube onto a squashed sphere, its
/// ground a geometry parameter: the prims on Reference 1.
fn snippet_stick(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let all = || PolySelection {
        source: SelSource::All,
        ..Default::default()
    };
    let cube = g.add_node("Cube".into(), NodeType::cube(2.0), p(40.0, 20.0));
    let dense = g.add_node(
        "Subdivide".into(),
        edit_poly(vec![PolyOp::new(all(), PolyOpKind::Subdivide { iterations: 3 })], all()),
        p(40.0, 130.0),
    );
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 1.0,
            segments: 32,
            location: "/target/sphere".into(),
            xform: Default::default(),
        },
        p(300.0, 20.0),
    );
    let squash = g.add_node(
        "Squash".into(),
        transform([0.0; 3], [0.0, 0.0, 20f32.to_radians()], [1.6, 0.7, 1.1]),
        p(300.0, 130.0),
    );
    let stick = snippet_op(g, store, "Snippet: stick (closest point)", "Stick", p(160.0, 250.0));
    g.add_connection(cube, 0, dense, 0);
    g.add_connection(sphere, 0, squash, 0);
    g.add_connection(dense, 0, stick, 0);
    g.add_connection(squash, 0, stick, 1);
    finish(g, stick, stick);
    "Snippet: every point of the subdivided cube goes onto the nearest place of the squashed sphere wired into Reference 1. Select Stick for its code: closest_point_on_surface(@P, ground, face, uv, hit) searches ground, a geometry parameter whose References are Reference 1's prims; Weight blends from the cube (try 0.5).".into()
}

/// An Alembic cache of the examples loaded as USD (`example_files::path`),
/// referenced at `location`, `prim` its prim to reference (none: its root).
fn load_abc(g: &mut NodeGraphState, name: &str, file: &str, prim: &str, location: &str, x: f32) -> NodeId {
    g.add_node(
        name.into(),
        NodeType::LoadUsd {
            path: example_files::path(file),
            mode: crate::usd_scene::LoadMode::Reference,
            location: location.into(),
            prim: prim.into(),
            convert: false,
            mask: vec![],
            payloads: Default::default(),
        },
        p(x, 20.0),
    )
}

/// Frames `start` to `end` at 25 fps.
fn frames(g: &mut NodeGraphState, start: i64, end: i64) {
    g.scene = crate::node_graph::SceneRange {
        start,
        end,
        fps_num: 25,
        fps_den: 1,
        ..Default::default()
    };
}

/// Wrap: a base head's topology fitted onto a bust scan, in three steps:
/// landmarks, the scan aligned onto the base by them, the base wrapped.
fn wrap_head_onto_scan(g: &mut NodeGraphState, _store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    let scan = load_abc(g, "Scan", example_files::WRAP_SCAN_USD, "", "/scan", 240.0);
    let base = load_abc(
        g,
        "Base",
        example_files::WRAP_BASE_USD,
        example_files::WRAP_BASE_PRIM,
        "/base",
        40.0,
    );
    let marks = g.add_node(
        "WrapLandmarks".into(),
        NodeType::WrapLandmarks {
            settings: Default::default(),
        },
        p(140.0, 140.0),
    );
    let align = g.add_node(
        "AlignScan".into(),
        NodeType::AlignScan {
            settings: Default::default(),
        },
        p(240.0, 240.0),
    );
    let wrap = g.add_node(
        "Wrap".into(),
        NodeType::Wrap {
            settings: Default::default(),
        },
        p(140.0, 340.0),
    );
    g.add_connection(base, 0, marks, 0);
    g.add_connection(scan, 0, marks, 1);
    g.add_connection(scan, 0, align, 0);
    g.add_connection(marks, 0, align, 1);
    g.add_connection(base, 0, wrap, 0);
    g.add_connection(align, 0, wrap, 1);
    g.add_connection(align, 1, wrap, 2);
    finish(g, wrap, marks);
    "Wrap: a base head's topology (Base, a clean head and neck of 6,422 points) fitted onto a bust scan (Scan, 120,000 triangles with its hair, shoulders and colour), as R3DS Wrap does it, in three operators. WrapLandmarks pairs 12 points of the Base with their places on the Scan, found by shape; selected, the Viewer shows the two side by side with the pairs numbered: drag a number to correct it, click the Base then the Scan to add one, Delete to take one away, or Clear and set them all by hand. AlignScan moves, turns and scales the Scan onto the Base by them: the Base stays where it is, at its size. Wrap bends the Base through the landmarks and pulls it onto the aligned Scan in passes, smoothed less at each. Both files are USD stages, drawn as boxes until opened in the Scene Explorer (or with Show all geometry ticked).".into()
}

/// `ice_binding_alembic` in two ISnippets: Capture binds each sphere point to
/// the head at rest, Deform carries it by the animated head.
fn snippet_point_deform(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    frames(g, 1001, 1025);
    let rest = load_abc(g, "RestHead", example_files::PIG_REST_ABC, "", "/rest", 40.0);
    let anim = load_abc(g, "AnimatedHead", example_files::PIG_ANIM_ABC, "", "/anim", 240.0);
    let spheres = load_abc(g, "Spheres", example_files::PIG_SPHERES_ABC, "", "/spheres", 440.0);
    let capture = snippet_op(
        g,
        store,
        "Snippet: capture (bind to a surface)",
        "Capture",
        p(300.0, 220.0),
    );
    let deform = snippet_op(
        g,
        store,
        "Snippet: deform (by a bound surface)",
        "Deform",
        p(300.0, 330.0),
    );
    let result = g.add_node("Result".into(), NodeType::merge(), p(300.0, 440.0));
    g.add_connection(spheres, 0, capture, 0);
    g.add_connection(rest, 0, capture, 1);
    g.add_connection(capture, 0, deform, 0);
    g.add_connection(anim, 0, deform, 1);
    g.add_connection(deform, 0, result, 0);
    g.add_connection(anim, 0, result, 1);
    finish(g, result, capture);
    "Snippets: Bind simple point deformer, as Houdini's capture and deform, in two ISnippets on the same Alembic caches: the spheres (Spheres, at /spheres) over the pig's head at rest (RestHead, at /rest) and animated (AnimatedHead, at /anim). Capture (kept: it cooks once) binds each point to the nearest place on the head at rest: closest_point_on_surface gives the face and Param UV, frame() builds a matrix there from intrinsic:triP and intrinsic:bary (get_array_data at the face and Param UV), and the point in it is stored (bindPoly, bindParamUV, bindLocal). Deform, every frame, builds the same frame on the animated head and puts the point back through it. Select either for its code. Space plays frames 1001 to 1025.".into()
}

/// `ice_rigid_hair` in three ISnippets: Root Bind and Carry per curve, Carry
/// Points per point.
fn snippet_rigid_hair(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    frames(g, 1001, 1025);
    let rest = load_abc(g, "RestHead", example_files::PIG_REST_ABC, "", "/rest", 40.0);
    let anim = load_abc(g, "AnimatedHead", example_files::PIG_ANIM_ABC, "", "/anim", 240.0);
    let hair = load_abc(
        g,
        "Hair",
        example_files::HAIR_ABC,
        "/ASSET/groom/pighead/GRM_hair",
        "/hair",
        440.0,
    );
    let bound = snippet_op(g, store, "Snippet: root bind (curves)", "RootBind", p(440.0, 120.0));
    let moved = snippet_op(g, store, "Snippet: carry (curves)", "Carry", p(440.0, 220.0));
    let carried = snippet_op(
        g,
        store,
        "Snippet: carry points (by their curve)",
        "Deform",
        p(300.0, 320.0),
    );
    let result = g.add_node("Result".into(), NodeType::merge(), p(300.0, 420.0));
    g.add_connection(hair, 0, bound, 0);
    g.add_connection(rest, 0, bound, 1);
    g.add_connection(bound, 0, moved, 0);
    g.add_connection(anim, 0, moved, 1);
    g.add_connection(moved, 0, carried, 0);
    g.add_connection(carried, 0, result, 0);
    g.add_connection(anim, 0, result, 1);
    finish(g, result, bound);
    "Snippets: Bind rigid hair deform by skin, in three ISnippets on the same Alembic caches: the groom (Hair, at /hair) and the pig's head at rest (RestHead, at /rest) and animated (AnimatedHead, at /anim). RootBind, per curve (its context pinned to face; kept: it cooks once), finds the place on the head at rest nearest the hair's first point and stores it with the inverse of the frame there (bindPoly, bindParamUV, bindInverse). Carry, per curve, every frame, multiplies the frame at that place on the animated head by the inverse: the curve's move (carry). Deform, per point, reads its curve's carry (get_data(@carry, \"face\")) and puts the point through it, so each hair moves as one piece. Space plays frames 1001 to 1025.".into()
}

/// `ice_guide_deform` in two ISnippets: Guide Bind per curve, Guide Deform per
/// point.
fn snippet_guide_deform(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    frames(g, 1001, 1050);
    let guides = "/ASSET/groom/pighead/GRM_guide";
    let rest = load_abc(
        g,
        "RestGuides",
        example_files::GUIDES_REST_ABC,
        guides,
        "/restGuides",
        40.0,
    );
    let anim = load_abc(
        g,
        "AnimatedGuides",
        example_files::GUIDES_ANIM_ABC,
        guides,
        "/animGuides",
        240.0,
    );
    let hair = load_abc(
        g,
        "Hair",
        example_files::HAIR_ABC,
        "/ASSET/groom/pighead/GRM_hair",
        "/hair",
        440.0,
    );
    let both = g.add_node("Guides".into(), NodeType::merge(), p(140.0, 120.0));
    let bound = snippet_op(g, store, "Snippet: guide bind (curves)", "GuideBind", p(440.0, 120.0));
    let carried = snippet_op(g, store, "Snippet: guide deform", "GuideDeform", p(300.0, 220.0));
    let result = g.add_node("Result".into(), NodeType::merge(), p(300.0, 320.0));
    g.add_connection(rest, 0, both, 0);
    g.add_connection(anim, 0, both, 1);
    g.add_connection(hair, 0, bound, 0);
    g.add_connection(rest, 0, bound, 1);
    g.add_connection(bound, 0, carried, 0);
    g.add_connection(both, 0, carried, 1);
    g.add_connection(carried, 0, result, 0);
    g.add_connection(anim, 0, result, 1);
    finish(g, result, carried);
    "Snippets: Bind simple hair deform by guides, in two ISnippets on the same Alembic caches: the hair (Hair, at /hair) and the guides at rest (RestGuides) and animated (AnimatedGuides). GuideBind, per curve (kept: it cooks once), stores the guide nearest each hair's first point (guide), by closest_point_on_surface on the rest guides. GuideDeform, per point, reads its curve's guide at the point's u along the hair ((intrinsic:ptIndex - intrinsic:firstCorner) / (intrinsic:corners - 1)) on the rest and the animated guides, both on Reference 1 at their own paths, and moves the point with the guide there, turned as the guide's direction there turned. Space plays frames 1001 to 1050.".into()
}

/// A point deformer on Alembic caches Martino wrote from Houdini: 1,000
/// spheres scattered over a pig's head (266,000 points) bound to the head at
/// rest and carried by the animated head, frames 1001 to 1025 at 25 fps. Each
/// `.abc` is loaded as USD, referenced at a Primitive Location. Capture, per
/// point, on the rest head: Closest Point on Surface's Polygon and Param UV,
/// the frame there (`frame_at`) and the point in it, stored; Deform, per point,
/// on the animated head: the frame at the stored Polygon and Param UV, the
/// point put back through it (see `capture_subnet`, `deform_subnet`).
fn ice_binding_alembic(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    crate::graph_io::clear(g);
    g.scene = crate::node_graph::SceneRange {
        start: 1001,
        end: 1025,
        fps_num: 25,
        fps_den: 1,
        ..Default::default()
    };
    let load = |g: &mut NodeGraphState, name: &str, file: &str, location: &str, x: f32| {
        g.add_node(
            name.into(),
            NodeType::LoadUsd {
                path: example_files::path(file),
                mode: crate::usd_scene::LoadMode::Reference,
                location: location.into(),
                prim: String::new(),
                convert: false,
                mask: vec![],
                payloads: Default::default(),
            },
            p(x, 20.0),
        )
    };
    let rest = load(g, "RestHead", example_files::PIG_REST_ABC, "/rest", 40.0);
    let anim = load(g, "AnimatedHead", example_files::PIG_ANIM_ABC, "/anim", 240.0);
    let spheres = load(g, "Spheres", example_files::PIG_SPHERES_ABC, "/spheres", 440.0);
    let deform = capture_and_deform(
        g,
        store,
        spheres,
        (rest, "/rest/geo/pighead"),
        (anim, "/anim/geo/pighead"),
        p(300.0, 220.0),
    );
    let result = g.add_node("Result".into(), NodeType::merge(), p(300.0, 440.0));
    g.add_connection(deform, 0, result, 0);
    g.add_connection(anim, 0, result, 1);
    finish(g, result, deform);
    "Bind simple point deformer, in two ICE operators as Houdini's capture and deform, on Alembic caches from Houdini loaded as USD: the spheres scattered over the pig's head (Spheres, at /spheres), the head at rest (RestHead, at /rest) and animated (AnimatedHead, at /anim). Capture (kept: it cooks once, and again only when what it reads or its graph changes) binds each point to the head at rest: inside it (down arrow), Closest Point on Surface gives the nearest place as its Polygon and Param UV, a frame is built there from the corners the place is made from (intrinsic:triP and intrinsic:bary, Get Array Data with the Polygon and Param UV wired) and the point is put in it; the Polygon, Param UV and the point in the frame are stored (bindPoly, bindParamUV, bindLocal). Deform, every frame, reads them and builds the same frame on the animated head (Get Array Data with its Geometry wired too), putting the point back through it: no search. Space plays frames 1001 to 1025.".into()
}

/// A cage deformer, as a simple Houdini Point Deform (no rotations), in two
/// ICE operators as Houdini's capture and deform: a cube of 2 m at rest
/// (/cageRest) and the same cube with a corner moved by Edit Poly (/cage); a
/// sphere inside it the scene. CageCapture (on the rest cage alone, so it cooks
/// once) stores, per point, the rest cage's 8 nearest points (`cageIndex`, a
/// list) and their weights (`cageWeight`, `1 - d / (1.01 × the farthest's
/// d)`). CageDeform (on both cages), every frame: Get Array Data reads the
/// two lists, two Get Data at those Indices read the cage points at rest and
/// moved, and the point is moved by their moves averaged by the weights.
fn ice_cage_deform(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use xms_ice::{ArrayOp, Math, Value};
    crate::graph_io::clear(g);
    let cube = |g: &mut NodeGraphState, name: &str, location: &str, x: f32| {
        g.add_node(
            name.into(),
            NodeType::CreateCube {
                size: 2.0,
                location: location.into(),
                xform: Default::default(),
            },
            p(x, 20.0),
        )
    };
    let rest = cube(g, "CageAtRest", "/cageRest", 40.0);
    let moved = cube(g, "Cage", "/cage", 240.0);
    // One corner of the cage pulled out and up.
    let corner = PolySelection {
        level: SubLevel::Vertex,
        source: SelSource::InBox {
            min: [0.9, 0.9, 0.9],
            max: [1.1, 1.1, 1.1],
        },
        ..Default::default()
    };
    let pull = PolyOp::new(
        corner.clone(),
        PolyOpKind::Transform {
            translate: [0.6, 0.9, 0.6],
            rotate: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            falloff: 0.0,
        },
    );
    let move_corner = g.add_node("MoveCorner".into(), edit_poly(vec![pull], corner), p(240.0, 130.0));
    g.add_connection(moved, 0, move_corner, 0);
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 0.8,
            segments: 32,
            location: "/sphere".into(),
            xform: Default::default(),
        },
        p(440.0, 20.0),
    );
    let lattice = g.add_node("Lattice".into(), NodeType::merge(), p(140.0, 240.0));
    g.add_connection(rest, 0, lattice, 0);
    g.add_connection(move_corner, 0, lattice, 1);
    let reference = |sub: &mut crate::ice::IceGraph, path: &str, y: f32| {
        ice_add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec![path.into()],
            },
            p(40.0, y),
        )
    };
    let math = |sub: &mut crate::ice::IceGraph, op: Math, x: f32, y: f32| {
        ice_add(&mut *sub, IceGraphNodeType::Math { op }, p(x, y))
    };
    let array = |sub: &mut crate::ice::IceGraph, op: ArrayOp, x: f32, y: f32| {
        ice_add(&mut *sub, IceGraphNodeType::Array { op }, p(x, y))
    };
    // The Set Datas into the root (it keeps a port free as each is wired).
    let finish_graph = |sub: &mut crate::ice::IceGraph, sets: &[NodeId], at: egui::Pos2| {
        let root = sub.root().expect("every ICE graph has a root");
        for (k, s) in sets.iter().enumerate() {
            sub.add_connection(*s, 0, root, k);
        }
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.position = at;
        }
    };
    // CageCapture, per point, once: the rest cage's 8 nearest points and
    // their weights, stored as lists.
    let capture = store.create_subnet("CageCapture".into());
    if let Some(sub) = store.get_mut(capture) {
        let at_rest = reference(&mut *sub, "/cageRest", 40.0);
        let pos = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(40.0, 160.0));
        let near = ice_add(&mut *sub, IceGraphNodeType::NearPoints, p(260.0, 80.0));
        sub.add_connection(at_rest, 0, near, 0);
        sub.add_connection(pos, 0, near, 1);
        ice_value(&mut *sub, near, 3, Value::Int(8));
        // 1 - d / (1.01 × the farthest's d): from 1 at the point to about 0
        // at the farthest, so one coming into or leaving the eight weighs
        // nothing.
        let farthest = array(&mut *sub, ArrayOp::Element, 480.0, 200.0);
        sub.add_connection(near, xms_ice::NEAR_DISTANCES, farthest, 0);
        ice_value(&mut *sub, farthest, 1, Value::Int(8));
        let reach = math(&mut *sub, Math::Multiply, 700.0, 200.0);
        sub.add_connection(farthest, 0, reach, 0);
        ice_value(&mut *sub, reach, 1, Value::Float(1.01));
        let ratio = math(&mut *sub, Math::Divide, 920.0, 160.0);
        sub.add_connection(near, xms_ice::NEAR_DISTANCES, ratio, 0);
        sub.add_connection(reach, 0, ratio, 1);
        let weight = math(&mut *sub, Math::Subtract, 1140.0, 160.0);
        ice_value(&mut *sub, weight, 0, Value::Float(1.0));
        sub.add_connection(ratio, 0, weight, 1);
        let keep_index = ice_add(&mut *sub, IceGraphNodeType::set("cageIndex"), p(1360.0, 60.0));
        sub.add_connection(near, xms_ice::NEAR_POINTS, keep_index, 0);
        let keep_weight = ice_add(&mut *sub, IceGraphNodeType::set("cageWeight"), p(1360.0, 160.0));
        sub.add_connection(weight, 0, keep_weight, 0);
        finish_graph(&mut *sub, &[keep_index, keep_weight], p(1580.0, 100.0));
    }
    // CageDeform, per point, every frame: no search.
    let deform = store.create_subnet("CageDeform".into());
    if let Some(sub) = store.get_mut(deform) {
        let at_rest = reference(&mut *sub, "/cageRest", 40.0);
        let cage = reference(&mut *sub, "/cage", 400.0);
        let stored = |sub: &mut crate::ice::IceGraph, name: &str, y: f32| {
            ice_add(
                &mut *sub,
                IceGraphNodeType::GetArrayData {
                    name: name.into(),
                    context: None,
                },
                p(40.0, y),
            )
        };
        let index = stored(&mut *sub, "cageIndex", 220.0);
        let weight = stored(&mut *sub, "cageWeight", 300.0);
        let pos = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(40.0, 520.0));
        // Where the captured points are at rest and moved, and how far each
        // moved.
        let read = |sub: &mut crate::ice::IceGraph, on: NodeId, y: f32| {
            let n = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(260.0, y));
            sub.add_connection(index, 0, n, crate::ice::READ_INDEX);
            sub.add_connection(on, 0, n, crate::ice::READ_GEOMETRY);
            n
        };
        let (was, now) = (read(&mut *sub, at_rest, 40.0), read(&mut *sub, cage, 160.0));
        let shift = math(&mut *sub, Math::Subtract, 480.0, 100.0);
        sub.add_connection(now, 0, shift, 0);
        sub.add_connection(was, 0, shift, 1);
        // Their moves averaged by the weights.
        let weighed = math(&mut *sub, Math::Multiply, 700.0, 160.0);
        sub.add_connection(shift, 0, weighed, 0);
        sub.add_connection(weight, 0, weighed, 1);
        let total = array(&mut *sub, ArrayOp::Sum, 920.0, 160.0);
        sub.add_connection(weighed, 0, total, 0);
        let weights = array(&mut *sub, ArrayOp::Sum, 920.0, 300.0);
        sub.add_connection(weight, 0, weights, 0);
        let some = math(&mut *sub, Math::Add, 1140.0, 300.0);
        sub.add_connection(weights, 0, some, 0);
        ice_value(&mut *sub, some, 1, Value::Float(1e-6));
        let offset = math(&mut *sub, Math::Divide, 1360.0, 200.0);
        sub.add_connection(total, 0, offset, 0);
        sub.add_connection(some, 0, offset, 1);
        let out = math(&mut *sub, Math::Add, 1580.0, 300.0);
        sub.add_connection(pos, 0, out, 0);
        sub.add_connection(offset, 0, out, 1);
        let set = ice_add(&mut *sub, IceGraphNodeType::set("P"), p(1800.0, 300.0));
        sub.add_connection(out, 0, set, 0);
        finish_graph(&mut *sub, &[set], p(2020.0, 300.0));
    }
    let ice = |id: IceGraphId, name: &str| NodeType::Ice {
        id,
        name: name.into(),
        references: 1,
        params: Default::default(),
        snippet: false,
        groom: false,
    };
    let c = g.add_node("CageCapture".into(), ice(capture, "CageCapture"), p(440.0, 300.0));
    g.add_connection(sphere, 0, c, 0);
    g.add_connection(rest, 0, c, 1);
    let d = g.add_node("CageDeform".into(), ice(deform, "CageDeform"), p(440.0, 410.0));
    g.add_connection(c, 0, d, 0);
    g.add_connection(lattice, 0, d, 1);
    let result = g.add_node("Result".into(), NodeType::merge(), p(440.0, 520.0));
    g.add_connection(d, 0, result, 0);
    g.add_connection(move_corner, 0, result, 1);
    finish(g, result, move_corner);
    "Cage deform by near points: a sphere (Sphere, at /sphere) inside a 2 m cube carried by the cube's points, as a simple Houdini Point Deform (no rotations) in two ICE operators, capture and deform. The cage at rest is CageAtRest (/cageRest); Cage (/cage) is the same cube with a corner pulled by MoveCorner's Edit Poly. CageCapture (on the rest cage alone: it cooks once) stores per point the rest cage's 8 nearest points (cageIndex, a list per point, from Near Points) and their weights (cageWeight, 1 - d / (1.01 x the farthest's d)). CageDeform (on both cages, merged as Lattice), every frame and with no search: Get Array Data reads the two lists, two Get Data with cageIndex as their Index read those points at rest and moved, and the point moves by their moves averaged by the weights. Move the cage's points in MoveCorner and the sphere follows smoothly.".into()
}

/// Hair carried by its guides, on Alembic caches Martino wrote from Houdini:
/// 9,534 hairs and 314 guides of 13 points each over the pig's head, the
/// guides at rest and animated (frames 1001 to 1050 at 25 fps). Each curves
/// prim is referenced from its `.abc` at the root. GuideBind (per curve)
/// stores the guide nearest each hair's first point (`guide`, a
/// Polygon of the rest guides). GuideDeform (per point) reads that guide at
/// the point's u along its hair (`(intrinsic:ptIndex - intrinsic:firstCorner) / (intrinsic:corners - 1)`, as
/// a curve's Param UV counts segments) on the rest and the animated guides, and
/// carries the point by it: moved with it, turned as its direction there
/// turned.
fn ice_guide_deform(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use crate::core::geo::Context;
    use xms_ice::{ArrayOp, Math, Value};
    crate::graph_io::clear(g);
    g.scene = crate::node_graph::SceneRange {
        start: 1001,
        end: 1050,
        fps_num: 25,
        fps_den: 1,
        ..Default::default()
    };
    let get = |name: &str, context: Option<Context>| IceGraphNodeType::GetData {
        name: name.into(),
        context,
        resample: Default::default(),
    };
    let set_root = |sub: &mut crate::ice::IceGraph, set: NodeId, context: Context, at: egui::Pos2| {
        let root = sub.root().expect("every ICE graph has a root");
        sub.add_connection(set, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.node_type = IceGraphNodeType::Root { context };
            n.position = at;
        }
    };
    let reference = |sub: &mut crate::ice::IceGraph, path: &str, y: f32| {
        ice_add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec![path.into()],
            },
            p(40.0, y),
        )
    };
    // GuideBind, per curve: the guide nearest its first point.
    let bind = store.create_subnet("GuideBind".into());
    if let Some(sub) = store.get_mut(bind) {
        let rest = reference(&mut *sub, "/restGuides", 40.0);
        let pts = ice_add(
            &mut *sub,
            IceGraphNodeType::GetArrayData {
                name: "P".into(),
                context: Some(Context::Point),
            },
            p(40.0, 160.0),
        );
        let first = ice_add(
            &mut *sub,
            IceGraphNodeType::Array { op: ArrayOp::Element },
            p(260.0, 160.0),
        );
        sub.add_connection(pts, 0, first, 0);
        ice_value(&mut *sub, first, 1, Value::Int(0));
        let near = ice_add(&mut *sub, IceGraphNodeType::ClosestPoint, p(480.0, 80.0));
        sub.add_connection(rest, 0, near, 0);
        sub.add_connection(first, 0, near, 1);
        let set = ice_add(&mut *sub, IceGraphNodeType::set("guide"), p(700.0, 80.0));
        sub.add_connection(near, xms_ice::CLOSEST_POLYGONS, set, 0);
        set_root(&mut *sub, set, Context::Face, p(920.0, 80.0));
    }
    // GuideDeform, per point.
    let deform = store.create_subnet("GuideDeform".into());
    if let Some(sub) = store.get_mut(deform) {
        let rest = reference(&mut *sub, "/restGuides", 40.0);
        let anim = reference(&mut *sub, "/animGuides", 640.0);
        let guide = ice_add(&mut *sub, get("guide", Some(Context::Face)), p(260.0, 340.0));
        // u along the hair: its point's number over the segments.
        let index = ice_add(&mut *sub, get("intrinsic:ptIndex", None), p(40.0, 260.0));
        let first = ice_add(
            &mut *sub,
            get("intrinsic:firstCorner", Some(Context::Face)),
            p(40.0, 360.0),
        );
        let corners = ice_add(&mut *sub, get("intrinsic:corners", Some(Context::Face)), p(40.0, 460.0));
        let k = ice_add(
            &mut *sub,
            IceGraphNodeType::Math { op: Math::Subtract },
            p(260.0, 260.0),
        );
        sub.add_connection(index, 0, k, 0);
        sub.add_connection(first, 0, k, 1);
        let segments = ice_add(
            &mut *sub,
            IceGraphNodeType::Math { op: Math::Subtract },
            p(260.0, 460.0),
        );
        sub.add_connection(corners, 0, segments, 0);
        ice_value(&mut *sub, segments, 1, Value::Float(1.0));
        let u = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Divide }, p(480.0, 300.0));
        sub.add_connection(k, 0, u, 0);
        sub.add_connection(segments, 0, u, 1);
        let uv = ice_add(
            &mut *sub,
            IceGraphNodeType::Compose {
                op: xms_ice::Compose::Vec2,
            },
            p(480.0, 400.0),
        );
        sub.add_connection(u, 0, uv, 0);
        ice_value(&mut *sub, uv, 1, Value::Float(0.0));
        // On a guide (`on`: its Geometry): the place at u, and the direction
        // of the segment it is on.
        let guide_at = |sub: &mut crate::ice::IceGraph, on: NodeId, y: f32| -> (NodeId, NodeId) {
            let read = |sub: &mut crate::ice::IceGraph, t: IceGraphNodeType, dy: f32| {
                let n = ice_add(&mut *sub, t, p(700.0, y + dy));
                sub.add_connection(guide, 0, n, crate::ice::READ_INDEX);
                sub.add_connection(uv, 0, n, crate::ice::READ_PARAM_UV);
                sub.add_connection(on, 0, n, crate::ice::READ_GEOMETRY);
                n
            };
            let here = read(&mut *sub, IceGraphNodeType::get("P"), 0.0);
            let segment = read(
                &mut *sub,
                IceGraphNodeType::GetArrayData {
                    name: "intrinsic:triP".into(),
                    context: None,
                },
                100.0,
            );
            let end = |sub: &mut crate::ice::IceGraph, i: i32| {
                let e = ice_add(
                    &mut *sub,
                    IceGraphNodeType::Array { op: ArrayOp::Element },
                    p(920.0, y + 100.0 * i as f32 + 100.0),
                );
                sub.add_connection(segment, 0, e, 0);
                ice_value(&mut *sub, e, 1, Value::Int(i));
                e
            };
            let (a, b) = (end(&mut *sub, 0), end(&mut *sub, 1));
            let d = ice_add(
                &mut *sub,
                IceGraphNodeType::Math { op: Math::Subtract },
                p(1140.0, y + 150.0),
            );
            sub.add_connection(b, 0, d, 0);
            sub.add_connection(a, 0, d, 1);
            let dir = ice_add(
                &mut *sub,
                IceGraphNodeType::Math { op: Math::Normalize },
                p(1360.0, y + 150.0),
            );
            sub.add_connection(d, 0, dir, 0);
            (here, dir)
        };
        let (rest_at, rest_dir) = guide_at(&mut *sub, rest, 40.0);
        let (anim_at, anim_dir) = guide_at(&mut *sub, anim, 640.0);
        // The turn from the rest direction to the animated one: (rest × anim,
        // 1 + rest · anim), made unit.
        let axis = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Cross }, p(1580.0, 300.0));
        sub.add_connection(rest_dir, 0, axis, 0);
        sub.add_connection(anim_dir, 0, axis, 1);
        let dot = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Dot }, p(1580.0, 420.0));
        sub.add_connection(rest_dir, 0, dot, 0);
        sub.add_connection(anim_dir, 0, dot, 1);
        let real = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Add }, p(1800.0, 420.0));
        sub.add_connection(dot, 0, real, 0);
        ice_value(&mut *sub, real, 1, Value::Float(1.0));
        let parts = ice_add(
            &mut *sub,
            IceGraphNodeType::Decompose {
                op: xms_ice::Decompose::Vec3,
            },
            p(1800.0, 300.0),
        );
        sub.add_connection(axis, 0, parts, 0);
        let turn = ice_add(
            &mut *sub,
            IceGraphNodeType::Compose {
                op: xms_ice::Compose::Quat,
            },
            p(2020.0, 340.0),
        );
        for i in 0..3 {
            sub.add_connection(parts, i, turn, i);
        }
        sub.add_connection(real, 0, turn, 3);
        // The point's offset from the rest guide, turned, from the animated one.
        let pos = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(1800.0, 160.0));
        let offset = ice_add(
            &mut *sub,
            IceGraphNodeType::Math { op: Math::Subtract },
            p(2020.0, 160.0),
        );
        sub.add_connection(pos, 0, offset, 0);
        sub.add_connection(rest_at, 0, offset, 1);
        let turned = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Rotate }, p(2240.0, 250.0));
        sub.add_connection(turn, 0, turned, 0);
        sub.add_connection(offset, 0, turned, 1);
        let carried = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Add }, p(2460.0, 450.0));
        sub.add_connection(anim_at, 0, carried, 0);
        sub.add_connection(turned, 0, carried, 1);
        let set = ice_add(&mut *sub, IceGraphNodeType::set("P"), p(2680.0, 450.0));
        sub.add_connection(carried, 0, set, 0);
        set_root(&mut *sub, set, Context::Point, p(2900.0, 450.0));
    }
    let load = |g: &mut NodeGraphState, name: &str, file: &str, prim: &str, location: &str, x: f32| {
        g.add_node(
            name.into(),
            NodeType::LoadUsd {
                path: example_files::path(file),
                mode: crate::usd_scene::LoadMode::Reference,
                location: location.into(),
                prim: prim.into(),
                convert: false,
                mask: vec![],
                payloads: Default::default(),
            },
            p(x, 20.0),
        )
    };
    let guides = "/ASSET/groom/pighead/GRM_guide";
    let rest = load(
        g,
        "RestGuides",
        example_files::GUIDES_REST_ABC,
        guides,
        "/restGuides",
        40.0,
    );
    let anim = load(
        g,
        "AnimatedGuides",
        example_files::GUIDES_ANIM_ABC,
        guides,
        "/animGuides",
        240.0,
    );
    let hair = load(
        g,
        "Hair",
        example_files::HAIR_ABC,
        "/ASSET/groom/pighead/GRM_hair",
        "/hair",
        440.0,
    );
    let both = g.add_node("Guides".into(), NodeType::merge(), p(140.0, 120.0));
    let ice = |id: IceGraphId, name: &str| NodeType::Ice {
        id,
        name: name.into(),
        references: 1,
        params: Default::default(),
        snippet: false,
        groom: false,
    };
    let bound = g.add_node("GuideBind".into(), ice(bind, "GuideBind"), p(440.0, 120.0));
    let carried = g.add_node("GuideDeform".into(), ice(deform, "GuideDeform"), p(300.0, 220.0));
    let result = g.add_node("Result".into(), NodeType::merge(), p(300.0, 320.0));
    g.add_connection(rest, 0, both, 0);
    g.add_connection(anim, 0, both, 1);
    g.add_connection(hair, 0, bound, 0);
    g.add_connection(rest, 0, bound, 1);
    g.add_connection(bound, 0, carried, 0);
    g.add_connection(both, 0, carried, 1);
    g.add_connection(carried, 0, result, 0);
    g.add_connection(anim, 0, result, 1);
    finish(g, result, carried);
    "Hair carried by its guides, three Alembic caches from Houdini loaded as USD: the hair (Hair, at /hair), the guides at rest (RestGuides) and animated (AnimatedGuides). GuideBind (per curve, kept: it cooks once, and again only when what it reads or its graph changes) stores the guide nearest each hair's first point as `guide`, a Polygon of the rest guides (Closest Point on Surface). Inside GuideDeform (down arrow), per point: the point's u along its hair ((intrinsic:ptIndex - intrinsic:firstCorner) / (intrinsic:corners - 1)) is where it reads its guide, Get Data and Get Array Data with that Polygon and Param UV wired, on the rest and the animated guides; the point is moved with the guide there and turned as the guide's direction there turned. Space plays frames 1001 to 1050.".into()
}

/// A frame at a place on a surface, as the binding deformers build it, laid
/// out from row `y` of ICE graph `sub`: the corners the place (Polygon
/// `prim`, Param UV `uv`, each a node's output) is made from (`triP`) and their
/// weights (`bary`), read on Geometry `on` (none: the surface the Polygon was
/// found on); the origin, triP by bary summed; tangent p1 - p0, normal (p1 -
/// p0) × (p2 - p0), both normalised; bitangent normal × tangent; composed into
/// a matrix. The matrix's node and the origin's.
fn frame_at(
    sub: &mut crate::ice::IceGraph,
    prim: (NodeId, usize),
    uv: (NodeId, usize),
    on: Option<NodeId>,
    y: f32,
) -> (NodeId, NodeId) {
    use xms_ice::{ArrayOp, Math, Value};
    let read = |sub: &mut crate::ice::IceGraph, name: &str, x: f32, y: f32| {
        let n = ice_add(
            &mut *sub,
            IceGraphNodeType::GetArrayData {
                name: name.into(),
                context: None,
            },
            p(x, y),
        );
        sub.add_connection(prim.0, prim.1, n, crate::ice::READ_INDEX);
        sub.add_connection(uv.0, uv.1, n, crate::ice::READ_PARAM_UV);
        if let Some(g) = on {
            sub.add_connection(g, 0, n, crate::ice::READ_GEOMETRY);
        }
        n
    };
    let tri = read(&mut *sub, "intrinsic:triP", 480.0, y);
    let bary = read(&mut *sub, "intrinsic:bary", 480.0, y + 100.0);
    let weighted = ice_add(&mut *sub, IceGraphNodeType::Math { op: Math::Multiply }, p(700.0, y));
    sub.add_connection(tri, 0, weighted, 0);
    sub.add_connection(bary, 0, weighted, 1);
    let origin = ice_add(&mut *sub, IceGraphNodeType::Array { op: ArrayOp::Sum }, p(920.0, y));
    sub.add_connection(weighted, 0, origin, 0);
    let corner = |sub: &mut crate::ice::IceGraph, k: i32| {
        let c = ice_add(
            &mut *sub,
            IceGraphNodeType::Array { op: ArrayOp::Element },
            p(700.0, y + 200.0 + 70.0 * k as f32),
        );
        sub.add_connection(tri, 0, c, 0);
        ice_value(&mut *sub, c, 1, Value::Int(k));
        c
    };
    let (p0, p1, p2) = (corner(&mut *sub, 0), corner(&mut *sub, 1), corner(&mut *sub, 2));
    let math = |sub: &mut crate::ice::IceGraph, op: Math, a: NodeId, b: Option<NodeId>, x: f32, dy: f32| {
        let n = ice_add(&mut *sub, IceGraphNodeType::Math { op }, p(x, y + dy));
        sub.add_connection(a, 0, n, 0);
        if let Some(b) = b {
            sub.add_connection(b, 0, n, 1);
        }
        n
    };
    let e1 = math(&mut *sub, Math::Subtract, p1, Some(p0), 920.0, 200.0);
    let e2 = math(&mut *sub, Math::Subtract, p2, Some(p0), 920.0, 300.0);
    let tangent = math(&mut *sub, Math::Normalize, e1, None, 1140.0, 160.0);
    let cross = math(&mut *sub, Math::Cross, e1, Some(e2), 1140.0, 260.0);
    let normal = math(&mut *sub, Math::Normalize, cross, None, 1360.0, 260.0);
    let bitangent = math(&mut *sub, Math::Cross, normal, Some(tangent), 1580.0, 260.0);
    let m = ice_add(
        &mut *sub,
        IceGraphNodeType::Compose {
            op: xms_ice::Compose::Matrix,
        },
        p(1800.0, y + 160.0),
    );
    sub.add_connection(tangent, 0, m, 0);
    sub.add_connection(normal, 0, m, 1);
    sub.add_connection(bitangent, 0, m, 2);
    sub.add_connection(origin, 0, m, 3);
    (m, origin)
}

/// The groom over the pig's head carried rigidly by the animated head, on
/// Alembic caches Martino wrote from Houdini (frames 1001 to 1025 at 25 fps).
/// Everything is per curve but the last step. RootBind, once: the place on the
/// head at rest nearest the hair's first point and the inverse of the frame
/// there (`frame_at`), stored on the curve (`bindPoly`, `bindParamUV`,
/// `bindInverse`). Carry, every frame: the frame at that place on the animated
/// head by the inverse, the curve's move from rest (`carry`). Deform, per
/// point: the point through its curve's `carry`, so the hair moves as one
/// piece.
fn ice_rigid_hair(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use crate::core::geo::Context;
    use xms_ice::{ArrayOp, Math, Value};
    crate::graph_io::clear(g);
    g.scene = crate::node_graph::SceneRange {
        start: 1001,
        end: 1025,
        fps_num: 25,
        fps_den: 1,
        ..Default::default()
    };
    let reference = |sub: &mut crate::ice::IceGraph, path: &str| {
        ice_add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec![path.into()],
            },
            p(40.0, 40.0),
        )
    };
    let set_root = |sub: &mut crate::ice::IceGraph, sets: &[NodeId], context: Context, at: egui::Pos2| {
        let root = sub.root().expect("every ICE graph has a root");
        for (port, set) in sets.iter().enumerate() {
            sub.add_connection(*set, 0, root, port);
        }
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.node_type = IceGraphNodeType::Root { context };
            n.position = at;
        }
    };
    let math = |sub: &mut crate::ice::IceGraph, op: Math, at: egui::Pos2| {
        ice_add(&mut *sub, IceGraphNodeType::Math { op }, at)
    };
    // RootBind, per curve, once.
    let root_bind = store.create_subnet("RootBind".into());
    if let Some(sub) = store.get_mut(root_bind) {
        let surface = reference(&mut *sub, "/rest/geo/pighead");
        let pts = ice_add(
            &mut *sub,
            IceGraphNodeType::GetArrayData {
                name: "P".into(),
                context: Some(Context::Point),
            },
            p(40.0, 160.0),
        );
        let first = ice_add(
            &mut *sub,
            IceGraphNodeType::Array { op: ArrayOp::Element },
            p(260.0, 160.0),
        );
        sub.add_connection(pts, 0, first, 0);
        ice_value(&mut *sub, first, 1, Value::Int(0));
        let near = ice_add(&mut *sub, IceGraphNodeType::ClosestPoint, p(260.0, 40.0));
        sub.add_connection(surface, 0, near, 0);
        sub.add_connection(first, 0, near, 1);
        let prim = (near, xms_ice::CLOSEST_POLYGONS);
        let uv = (near, xms_ice::CLOSEST_PARAM_UVS);
        let (frame, _) = frame_at(&mut *sub, prim, uv, None, 40.0);
        let inverse = math(&mut *sub, Math::Invert, p(2020.0, 200.0));
        sub.add_connection(frame, 0, inverse, 0);
        let stored = [
            ("bindPoly", prim, 400.0),
            ("bindParamUV", uv, 500.0),
            ("bindInverse", (inverse, 0), 600.0),
        ];
        let sets: Vec<NodeId> = stored
            .into_iter()
            .map(|(name, (from, out), y)| {
                let set = ice_add(&mut *sub, IceGraphNodeType::set(name), p(2240.0, y));
                sub.add_connection(from, out, set, 0);
                set
            })
            .collect();
        set_root(&mut *sub, &sets, Context::Face, p(2460.0, 500.0));
    }
    // Carry, per curve, every frame.
    let carry = store.create_subnet("Carry".into());
    if let Some(sub) = store.get_mut(carry) {
        let surface = reference(&mut *sub, "/anim/geo/pighead");
        let stored = |sub: &mut crate::ice::IceGraph, name: &str, y: f32| {
            ice_add(&mut *sub, IceGraphNodeType::get(name), p(260.0, y))
        };
        let prim = stored(&mut *sub, "bindPoly", 80.0);
        let uv = stored(&mut *sub, "bindParamUV", 180.0);
        let inverse = stored(&mut *sub, "bindInverse", 600.0);
        let (frame, _) = frame_at(&mut *sub, (prim, 0), (uv, 0), Some(surface), 40.0);
        let moved = math(&mut *sub, Math::Multiply, p(2020.0, 300.0));
        sub.add_connection(frame, 0, moved, 0);
        sub.add_connection(inverse, 0, moved, 1);
        let set = ice_add(&mut *sub, IceGraphNodeType::set("carry"), p(2240.0, 300.0));
        sub.add_connection(moved, 0, set, 0);
        set_root(&mut *sub, &[set], Context::Face, p(2460.0, 300.0));
    }
    // Deform, per point: through its curve's carry.
    let deform = store.create_subnet("Deform".into());
    if let Some(sub) = store.get_mut(deform) {
        let m = ice_add(
            &mut *sub,
            IceGraphNodeType::GetData {
                name: "carry".into(),
                context: Some(Context::Face),
                resample: Default::default(),
            },
            p(40.0, 40.0),
        );
        let pos = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(40.0, 160.0));
        let carried = math(&mut *sub, Math::TransformPoint, p(260.0, 100.0));
        sub.add_connection(m, 0, carried, 0);
        sub.add_connection(pos, 0, carried, 1);
        let set = ice_add(&mut *sub, IceGraphNodeType::set("P"), p(480.0, 100.0));
        sub.add_connection(carried, 0, set, 0);
        set_root(&mut *sub, &[set], Context::Point, p(700.0, 100.0));
    }
    let load = |g: &mut NodeGraphState, name: &str, file: &str, prim: &str, location: &str, x: f32| {
        g.add_node(
            name.into(),
            NodeType::LoadUsd {
                path: example_files::path(file),
                mode: crate::usd_scene::LoadMode::Reference,
                location: location.into(),
                prim: prim.into(),
                convert: false,
                mask: vec![],
                payloads: Default::default(),
            },
            p(x, 20.0),
        )
    };
    let rest = load(g, "RestHead", example_files::PIG_REST_ABC, "", "/rest", 40.0);
    let anim = load(g, "AnimatedHead", example_files::PIG_ANIM_ABC, "", "/anim", 240.0);
    let hair = load(
        g,
        "Hair",
        example_files::HAIR_ABC,
        "/ASSET/groom/pighead/GRM_hair",
        "/hair",
        440.0,
    );
    let ice = |id: IceGraphId, name: &str| NodeType::Ice {
        id,
        name: name.into(),
        references: 1,
        params: Default::default(),
        snippet: false,
        groom: false,
    };
    let bound = g.add_node("RootBind".into(), ice(root_bind, "RootBind"), p(440.0, 120.0));
    let moved = g.add_node("Carry".into(), ice(carry, "Carry"), p(440.0, 220.0));
    let carried = g.add_node("Deform".into(), ice(deform, "Deform"), p(300.0, 320.0));
    let result = g.add_node("Result".into(), NodeType::merge(), p(300.0, 420.0));
    g.add_connection(hair, 0, bound, 0);
    g.add_connection(rest, 0, bound, 1);
    g.add_connection(bound, 0, moved, 0);
    g.add_connection(anim, 0, moved, 1);
    g.add_connection(moved, 0, carried, 0);
    g.add_connection(carried, 0, result, 0);
    g.add_connection(anim, 0, result, 1);
    finish(g, result, carried);
    "Bind rigid hair deform by skin: the groom (Hair, at /hair) carried rigidly by the pig's head, Alembic caches from Houdini loaded as USD, the head at rest (RestHead, at /rest) and animated (AnimatedHead, at /anim). Everything is done per curve but the last step. RootBind, per curve (kept: it cooks once), finds the place on the head at rest nearest each hair's first point (Closest Point on Surface), builds the frame there (intrinsic:triP and intrinsic:bary, Get Array Data with the Polygon and Param UV wired) and stores the place and the frame's inverse on the curve (bindPoly, bindParamUV, bindInverse). Carry, per curve, every frame, builds the same frame on the animated head and multiplies it by the inverse: the curve's move from rest (carry). Deform, per point, reads its curve's carry (Get Data, context Face) and puts the point through it, so each hair moves as one piece. Space plays frames 1001 to 1025.".into()
}

/// The Capture ICE graph of the binding deformers, per point: the place on the
/// mesh at `rest` (on Reference 1) nearest it (Closest Point on Surface), the
/// frame there (`frame_at`), and the point in that frame (its offset from the
/// origin through the frame's transpose), stored as `bindPoly`, `bindParamUV` and
/// `bindLocal`.
fn capture_subnet(store: &mut IceGraphStore, rest: &str) -> IceGraphId {
    use xms_ice::Math;
    let id = store.create_subnet("Capture".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let surface = ice_add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec![rest.into()],
            },
            p(40.0, 40.0),
        );
        let pos = ice_add(&mut *sub, IceGraphNodeType::get("P"), p(40.0, 160.0));
        let near = ice_add(&mut *sub, IceGraphNodeType::ClosestPoint, p(260.0, 80.0));
        sub.add_connection(surface, 0, near, 0);
        sub.add_connection(pos, 0, near, 1);
        let prim = (near, xms_ice::CLOSEST_POLYGONS);
        let uv = (near, xms_ice::CLOSEST_PARAM_UVS);
        let (frame, origin) = frame_at(&mut *sub, prim, uv, None, 40.0);
        let offset = ice_add(
            &mut *sub,
            IceGraphNodeType::Math { op: Math::Subtract },
            p(2020.0, 200.0),
        );
        sub.add_connection(pos, 0, offset, 0);
        sub.add_connection(origin, 0, offset, 1);
        let back = ice_add(
            &mut *sub,
            IceGraphNodeType::Math { op: Math::Transpose },
            p(2020.0, 100.0),
        );
        sub.add_connection(frame, 0, back, 0);
        let local = ice_add(
            &mut *sub,
            IceGraphNodeType::Math {
                op: Math::TransformVector,
            },
            p(2240.0, 150.0),
        );
        sub.add_connection(back, 0, local, 0);
        sub.add_connection(offset, 0, local, 1);
        let stored = [
            ("bindPoly", prim, 400.0),
            ("bindParamUV", uv, 500.0),
            ("bindLocal", (local, 0), 600.0),
        ];
        for (port, (name, (from, out), y)) in stored.into_iter().enumerate() {
            let set = ice_add(&mut *sub, IceGraphNodeType::set(name), p(2460.0, y));
            sub.add_connection(from, out, set, 0);
            sub.add_connection(set, 0, root, port);
        }
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.position = p(2680.0, 500.0);
        }
    }
    id
}

/// The Deform ICE graph of the binding deformers, per point: the place Capture
/// stored (`bindPoly`, `bindParamUV`) read on the mesh at `moving` (on Reference 1,
/// of the rest mesh's topology), the frame there, and the point put back
/// through it from where it was in the rest frame (`bindLocal`).
fn deform_subnet(store: &mut IceGraphStore, moving: &str) -> IceGraphId {
    use xms_ice::Math;
    let id = store.create_subnet("Deform".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let surface = ice_add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec![moving.into()],
            },
            p(40.0, 40.0),
        );
        let stored = |sub: &mut crate::ice::IceGraph, name: &str, y: f32| {
            ice_add(&mut *sub, IceGraphNodeType::get(name), p(260.0, y))
        };
        let prim = stored(&mut *sub, "bindPoly", 80.0);
        let uv = stored(&mut *sub, "bindParamUV", 180.0);
        let local = stored(&mut *sub, "bindLocal", 600.0);
        let (frame, _) = frame_at(&mut *sub, (prim, 0), (uv, 0), Some(surface), 40.0);
        let carried = ice_add(
            &mut *sub,
            IceGraphNodeType::Math {
                op: Math::TransformPoint,
            },
            p(2020.0, 300.0),
        );
        sub.add_connection(frame, 0, carried, 0);
        sub.add_connection(local, 0, carried, 1);
        let set = ice_add(&mut *sub, IceGraphNodeType::set("P"), p(2240.0, 300.0));
        sub.add_connection(carried, 0, set, 0);
        sub.add_connection(set, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.position = p(2460.0, 300.0);
        }
    }
    id
}

/// Two ICE operators binding `scene` to the reference `rest` and carrying it by
/// `moving`: Capture (cooked once and kept, as nothing it reads moves) and Deform
/// after it.
/// Deform's node.
fn capture_and_deform(
    g: &mut NodeGraphState,
    store: &mut IceGraphStore,
    scene: NodeId,
    rest: (NodeId, &str),
    moving: (NodeId, &str),
    at: egui::Pos2,
) -> NodeId {
    let ice = |id: IceGraphId, name: &str| NodeType::Ice {
        id,
        name: name.into(),
        references: 1,
        params: Default::default(),
        snippet: false,
        groom: false,
    };
    let capture = capture_subnet(store, rest.1);
    let deform = deform_subnet(store, moving.1);
    let c = g.add_node("Capture".into(), ice(capture, "Capture"), at);
    let d = g.add_node("Deform".into(), ice(deform, "Deform"), at + egui::vec2(0.0, 110.0));
    g.add_connection(scene, 0, c, 0);
    g.add_connection(rest.0, 0, c, 1);
    g.add_connection(c, 0, d, 0);
    g.add_connection(moving.0, 0, d, 1);
    d
}

/// Martino's instancing graph: a 40 m grid as the scene; a cube and a sphere
/// (lifted to sit on the ground) on Reference 1, the DeLorean on Reference 2.
/// Inside, per Object: Scatter on Surface (240 places) gives the positions;
/// Random Orientation turns each up along the normals and at random about them;
/// Random Value scales each, as many as the positions; two Get References
/// joined by Concatenate Arrays are the prototypes; the Instancer makes
/// /root/instancer.
fn ice_instancing(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use xms_ice::Value;
    crate::graph_io::clear(g);
    // Its default prim at /protos/delorean: one prototype.
    let car = g.add_node(
        "DeLorean".into(),
        NodeType::LoadUsd {
            path: example_files::path(example_files::DELOREAN_USD),
            mode: crate::usd_scene::LoadMode::Reference,
            location: "/protos/delorean".into(),
            prim: String::new(),
            convert: false,
            mask: vec![],
            payloads: Default::default(),
        },
        p(520.0, 20.0),
    );
    let id = store.create_subnet("Instancing".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        // Each node named as adding it from the menu names it.
        let add = |sub: &mut crate::ice::IceGraph, t: IceGraphNodeType, at: egui::Pos2| {
            let name = crate::types::subnet_node_label(&t).to_string();
            sub.add_node(name, t, at)
        };
        let set = |sub: &mut crate::ice::IceGraph, id: NodeId, input: usize, v: Value| {
            if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == id) {
                n.inputs[input].value = Some(v);
            }
        };
        let scatter = add(
            &mut *sub,
            IceGraphNodeType::Scatter {
                seed: 7,
                weight: String::new(),
            },
            p(60.0, 120.0),
        );
        set(&mut *sub, scatter, 0, Value::Int(240));
        let shapes = add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec!["/protos/cube".into(), "/protos/sphere".into()],
            },
            p(60.0, 360.0),
        );
        let car = add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 2,
                paths: vec!["/protos/delorean".into()],
            },
            p(60.0, 460.0),
        );
        let join = add(&mut *sub, IceGraphNodeType::Concat, p(300.0, 400.0));
        let turn = add(
            &mut *sub,
            IceGraphNodeType::RandomOrientation { seed: 3 },
            p(300.0, 120.0),
        );
        let size = add(&mut *sub, IceGraphNodeType::Random { seed: 5 }, p(300.0, 260.0));
        set(&mut *sub, size, 0, Value::Float(0.6));
        set(&mut *sub, size, 1, Value::Float(1.4));
        let inst = add(
            &mut *sub,
            IceGraphNodeType::Instancer {
                path: "/root/instancer".into(),
                seed: 11,
                draw_mode: crate::types::DrawMode::Default,
            },
            p(560.0, 220.0),
        );
        sub.add_connection(scatter, xms_ice::SCATTER_NORMALS, turn, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, size, 2);
        sub.add_connection(shapes, 0, join, 0);
        sub.add_connection(car, 0, join, 1);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, inst, 0);
        sub.add_connection(join, 0, inst, 1);
        sub.add_connection(turn, 0, inst, 3);
        sub.add_connection(size, 0, inst, 4);
        sub.add_connection(inst, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.node_type = IceGraphNodeType::Root {
                context: crate::core::geo::Context::Object,
            };
            n.position = p(800.0, 220.0);
        }
    }
    let ground = g.add_node(
        "Ground".into(),
        NodeType::CreateGrid {
            rows: 20,
            cols: 20,
            size: 40.0,
            location: "/root/ground".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );
    let cube = g.add_node(
        "Cube".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/protos/cube".into(),
            xform: Default::default(),
        },
        p(240.0, 20.0),
    );
    let sphere = g.add_node(
        "Sphere".into(),
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 24,
            location: "/protos/sphere".into(),
            xform: Default::default(),
        },
        p(380.0, 20.0),
    );
    let shapes = g.add_node(
        "Shapes".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 2,
        },
        p(300.0, 120.0),
    );
    // On the ground: each instance stands where it is placed.
    let lift = g.add_node(
        "OnTheGround".into(),
        transform([0.0, 0.5, 0.0], [0.0; 3], [1.0; 3]),
        p(300.0, 220.0),
    );
    let ice = g.add_node(
        "Instancing".into(),
        NodeType::Ice {
            id,
            name: "Instancing".into(),
            references: 2,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        p(240.0, 340.0),
    );
    g.add_connection(cube, 0, shapes, 0);
    g.add_connection(sphere, 0, shapes, 1);
    g.add_connection(shapes, 0, lift, 0);
    g.add_connection(ground, 0, ice, 0);
    g.add_connection(lift, 0, ice, 1);
    g.add_connection(car, 0, ice, 2);
    finish(g, ice, ice);
    format!("ICE instancing: 240 cubes, spheres and DeLoreans on a 40 m grid, each turned at random about the ground's normal and scaled from 0.6 to 1.4. Go inside the Instancing node (down arrow): Scatter on Surface gives the positions and normals, two Get References joined by Concatenate Arrays the prototypes. The cars are past the Viewer's triangle budget, so they are drawn as boxes (right-click /root/instancer in the Scene Explorer to choose).{}", missing_examples())
}

/// Hills painted with a meadow's density and its biomes, the meadow
/// scattered and instanced in ICE from the paint.
/// A mountain made in ISL, and the forest's pine and stone scattered on it in
/// ICE: pines below the tree line on gentle slopes, stones above it and on
/// the steep ground.
fn mountain_forest(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use xms_ice::Value;
    crate::graph_io::clear(g);
    let ground = g.add_node(
        "Ground".into(),
        NodeType::CreateGrid {
            rows: 160,
            cols: 160,
            size: 80.0,
            location: "/terrain/ground".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );
    // The mountain, and where things grow on it: `pine` is 1 where pines
    // stand, 0 where stones lie.
    let mountain_id = store.create_snippet(
        "Mountain".into(),
        r#"// A mountain: a peak with ridged noise, and the tree line.
snippet mountain (
    float height    = 22  [[ string label = "Height" ]],
    float tree_line = 9   [[ string label = "Tree Line" ]]
)
{
    float r2 = @P.x * @P.x + @P.z * @P.z;
    float peak = exp(-r2 / 500);
    float ridges = 1 - abs(noise(@P * 0.06) * 2 - 1);
    @P.y = height * peak * (0.6 + 0.4 * ridges) + 2 * noise(@P * 0.15 + 1.3) - 1;
    float n = noise(@P * 0.3 + 7.1);
    float @pine = 1 - step(tree_line, @P.y + 3 * n);
    float @density = @pine * (0.4 + 0.6 * n) + (1 - @pine) * 0.25;
}
"#,
    );
    let mountain = g.add_node(
        "Mountain".into(),
        NodeType::Ice {
            id: mountain_id,
            name: "Mountain".into(),
            references: 1,
            params: Default::default(),
            snippet: true,
            groom: false,
        },
        p(40.0, 110.0),
    );
    g.add_connection(ground, 0, mountain, 0);
    let library = g.add_node(
        "Library".into(),
        NodeType::load_usd(example_files::path(crate::examples_stage::PINE_AND_STONE)),
        p(320.0, 20.0),
    );

    // The forest in ICE: scattered by the density, each copy a pine or a
    // stone by `pine` where it stands (1 to 0, the pine; 0 to 1, the stone).
    let id = store.create_subnet("Forest".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let add = |sub: &mut crate::ice::IceGraph, t: IceGraphNodeType, at: egui::Pos2| {
            let name = crate::types::subnet_node_label(&t).to_string();
            sub.add_node(name, t, at)
        };
        let set = |sub: &mut crate::ice::IceGraph, id: NodeId, input: usize, v: Value| {
            if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == id) {
                n.inputs[input].value = Some(v);
            }
        };
        let scatter = add(
            &mut *sub,
            IceGraphNodeType::Scatter {
                seed: 5,
                weight: "density".into(),
            },
            p(60.0, 120.0),
        );
        set(&mut *sub, scatter, 0, Value::Int(5000));
        let pine = add(
            &mut *sub,
            IceGraphNodeType::GetData {
                name: "pine".into(),
                context: Some(crate::core::geo::Context::Point),
                resample: Default::default(),
            },
            p(300.0, 300.0),
        );
        let is_pine = add(
            &mut *sub,
            IceGraphNodeType::Math {
                op: xms_ice::Math::Greater,
            },
            p(440.0, 300.0),
        );
        set(&mut *sub, is_pine, 1, Value::Float(0.5));
        let index = add(
            &mut *sub,
            IceGraphNodeType::Math {
                op: xms_ice::Math::Select,
            },
            p(580.0, 300.0),
        );
        set(&mut *sub, index, 1, Value::Int(0));
        set(&mut *sub, index, 2, Value::Int(1));
        let library = add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec!["/library/pine".into(), "/library/stone".into()],
            },
            p(60.0, 420.0),
        );
        let turn = add(
            &mut *sub,
            IceGraphNodeType::RandomOrientation { seed: 3 },
            p(300.0, 120.0),
        );
        let size = add(&mut *sub, IceGraphNodeType::Random { seed: 9 }, p(300.0, 200.0));
        set(&mut *sub, size, 0, Value::Float(0.8));
        set(&mut *sub, size, 1, Value::Float(1.6));
        let inst = add(
            &mut *sub,
            IceGraphNodeType::Instancer {
                path: "/scatter/forest".into(),
                seed: 11,
                draw_mode: crate::types::DrawMode::Default,
            },
            p(760.0, 220.0),
        );
        sub.add_connection(scatter, xms_ice::SCATTER_NORMALS, turn, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, size, 2);
        sub.add_connection(scatter, xms_ice::SCATTER_POLYGONS, pine, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_PARAM_UVS, pine, 1);
        sub.add_connection(pine, 0, is_pine, 0);
        sub.add_connection(is_pine, 0, index, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, inst, 0);
        sub.add_connection(library, 0, inst, 1);
        sub.add_connection(index, 0, inst, 2);
        sub.add_connection(turn, 0, inst, 3);
        sub.add_connection(size, 0, inst, 4);
        sub.add_connection(inst, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.node_type = IceGraphNodeType::Root {
                context: crate::core::geo::Context::Object,
            };
            n.position = p(1000.0, 220.0);
        }
    }
    let forest = g.add_node(
        "Forest".into(),
        NodeType::Ice {
            id,
            name: "Forest".into(),
            references: 1,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        p(180.0, 200.0),
    );
    g.add_connection(mountain, 0, forest, 0);
    g.add_connection(library, 0, forest, 1);
    finish(g, forest, mountain);
    format!("Trees on a mountain. The Mountain ISnippet lifts the grid into a peak and sets two point attributes: pine (1 below the tree line, 0 above) and density. The Forest ICE graph (down arrow to go in) scatters 5,000 copies by the density, reads pine where each stands, and picks 0 or 1 by it (Greater, Select) as the Instancer's Proto Indices: the pine or the stone of the Library, the forest's own from the Point instancer stage. {BOXES}{}", missing_examples())
}

fn paint_stone_path(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use crate::core::paint::{self, Channel, Mode, PaintData, Resolution};
    use xms_ice::Value;
    crate::graph_io::clear(g);
    let ground = g.add_node(
        "Ground".into(),
        NodeType::CreateGrid {
            rows: 12,
            cols: 12,
            size: 30.0,
            location: "/terrain/ground".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );

    // Painted already, as Mesh Colors: a path about a metre wide winding
    // across the ground (each polygon is 2.5 across), stones down its middle,
    // flowers along its edges.
    let eval = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
        store
            .get(sid)
            .map(|s| s.evaluate(mesh, t))
            .unwrap_or_else(|| mesh.clone())
    };
    let channels = vec![
        Channel::float("density"),
        Channel::id("biome", &["stone", "flower"]),
        Channel::float("biome_weight"),
    ];
    let resolution = Resolution {
        mode: Mode::MeshColors,
        density: 8.0,
        max_level: 5,
    };
    let mut data = PaintData::new("stone_path");
    if let Some(crate::types::EvalResult::Named(prims)) = g.eval_node_out(ground, 0, &mut Default::default(), &eval) {
        if let Some(p) = prims.first() {
            let geo = paint::geo_of(p);
            let world = p.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
            if let Some(layout) = paint::layout_of(&geo, world, &resolution) {
                let at = paint::Surface::samples(&geo, world, &layout);
                // How far each sample is from the path's middle.
                let off: Vec<f32> = at
                    .world
                    .iter()
                    .map(|q| (q[2] - 4.5 * (q[0] * 0.22).sin() - 1.5 * (q[0] * 0.07).cos()).abs())
                    .collect();
                let density: Vec<f32> = off
                    .iter()
                    .map(|&d| {
                        if d < 0.45 {
                            1.0
                        } else {
                            (0.6 * (1.0 - (d - 0.45) / 0.9)).max(0.0)
                        }
                    })
                    .collect();
                let biome: Vec<f32> = off.iter().map(|&d| if d < 0.5 { 1.0 } else { 2.0 }).collect();
                let weight = density.clone();
                for (c, v) in channels.iter().zip([density, biome, weight]) {
                    data.set_samples(&p.path, &geo, c, &layout, std::sync::Arc::new(v));
                }
                data.rehash();
            }
        }
    }
    let paint = g.add_node(
        "Paint_Attribute".into(),
        NodeType::PaintAttribute {
            channels,
            active: 0,
            data,
            resolution,
        },
        p(40.0, 110.0),
    );
    g.add_connection(ground, 0, paint, 0);

    // The prototypes: a flat stone, a flower.
    let stone = g.add_node(
        "Stone".into(),
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 8,
            location: "/library/stone".into(),
            xform: crate::types::Xform {
                translate: [0.0, 0.03, 0.0],
                scale: [0.35, 0.08, 0.28],
                ..Default::default()
            },
        },
        p(320.0, 20.0),
    );
    let flower = g.add_node(
        "Flower".into(),
        NodeType::CreateCube {
            size: 1.0,
            location: "/library/flower".into(),
            xform: crate::types::Xform {
                translate: [0.0, 0.15, 0.0],
                scale: [0.05, 0.3, 0.05],
                ..Default::default()
            },
        },
        p(460.0, 20.0),
    );
    let library = g.add_node(
        "Library".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 2,
        },
        p(390.0, 110.0),
    );
    g.add_connection(stone, 0, library, 0);
    g.add_connection(flower, 0, library, 1);

    // The path in ICE: scattered by the painted density, read where each
    // place lands (the samples there, finer than the polygons), each
    // instance's prototype the biome read there (1, 2 to 0, 1).
    let id = store.create_subnet("Path".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let add = |sub: &mut crate::ice::IceGraph, t: IceGraphNodeType, at: egui::Pos2| {
            let name = crate::types::subnet_node_label(&t).to_string();
            sub.add_node(name, t, at)
        };
        let set = |sub: &mut crate::ice::IceGraph, id: NodeId, input: usize, v: Value| {
            if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == id) {
                n.inputs[input].value = Some(v);
            }
        };
        let scatter = add(
            &mut *sub,
            IceGraphNodeType::Scatter {
                seed: 7,
                weight: "density".into(),
            },
            p(60.0, 120.0),
        );
        set(&mut *sub, scatter, 0, Value::Int(2500));
        let biome = add(
            &mut *sub,
            IceGraphNodeType::GetData {
                name: "biome".into(),
                context: Some(crate::core::geo::Context::Point),
                resample: Default::default(),
            },
            p(300.0, 300.0),
        );
        let index = add(
            &mut *sub,
            IceGraphNodeType::Math {
                op: xms_ice::Math::Subtract,
            },
            p(500.0, 300.0),
        );
        set(&mut *sub, index, 1, Value::Int(1));
        let library = add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec!["/library/stone".into(), "/library/flower".into()],
            },
            p(60.0, 420.0),
        );
        let turn = add(
            &mut *sub,
            IceGraphNodeType::RandomOrientation { seed: 3 },
            p(300.0, 120.0),
        );
        let size = add(&mut *sub, IceGraphNodeType::Random { seed: 5 }, p(300.0, 200.0));
        set(&mut *sub, size, 0, Value::Float(0.6));
        set(&mut *sub, size, 1, Value::Float(1.4));
        let inst = add(
            &mut *sub,
            IceGraphNodeType::Instancer {
                path: "/scatter/path".into(),
                seed: 11,
                draw_mode: crate::types::DrawMode::Default,
            },
            p(720.0, 220.0),
        );
        sub.add_connection(scatter, xms_ice::SCATTER_NORMALS, turn, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, size, 2);
        sub.add_connection(scatter, xms_ice::SCATTER_POLYGONS, biome, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_PARAM_UVS, biome, 1);
        sub.add_connection(biome, 0, index, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, inst, 0);
        sub.add_connection(library, 0, inst, 1);
        sub.add_connection(index, 0, inst, 2);
        sub.add_connection(turn, 0, inst, 3);
        sub.add_connection(size, 0, inst, 4);
        sub.add_connection(inst, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.node_type = IceGraphNodeType::Root {
                context: crate::core::geo::Context::Object,
            };
            n.position = p(960.0, 220.0);
        }
    }
    let path = g.add_node(
        "Path".into(),
        NodeType::Ice {
            id,
            name: "Path".into(),
            references: 1,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        p(220.0, 200.0),
    );
    g.add_connection(paint, 0, path, 0);
    g.add_connection(library, 0, path, 1);
    finish(g, path, paint);
    "Paint: a stone path in Mesh Colors. A low-poly ground (12 by 12 polygons, each 2.5 across) painted by Paint in Mesh Colors mode (Density 8, Max Level 5): a path about a metre wide, narrower than a polygon, stones (biome 1) down its middle and flowers (biome 2) along its edges. The Path ICE graph (down arrow to go in) scatters 2,500 instances by the density, read where each lands, and picks stone or flower by the biome there. In Points mode the path would be whole polygons. Select Paint and paint with the left button.".into()
}

/// The groom toolset on the pig's head: a scalp density painted on its
/// crown; the Houdini groom's guides, styled in a Groom Brushes node; Generate
/// Curves growing hair from the density, shaped by them; a Groom Brushes node to
/// touch it up.
fn groom_pig_head(g: &mut NodeGraphState, _store: &mut IceGraphStore) -> String {
    use crate::core::paint::{Channel, PaintData};
    crate::graph_io::clear(g);
    let head = load_abc(g, "Head", example_files::PIG_REST_ABC, "", "/rest", 40.0);
    let guides = load_abc(
        g,
        "Guides",
        example_files::HAIR_ABC,
        "/ASSET/groom/pighead/GRM_guide",
        "/guides",
        320.0,
    );

    // Painted already, as an artist would have: the scalp, where the skin
    // faces up and back, fading towards the snout and the jaw.
    let channels = vec![Channel::float("density")];
    let mut data = PaintData::new("pighead_scalp");
    let pass = |_: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, _: &[crate::ice::Reference]| mesh.clone();
    if let Some(crate::types::EvalResult::Named(prims)) = g.eval_node_out(head, 0, &mut Default::default(), &pass) {
        for p in prims.iter().filter(|p| !p.mesh.indices.is_empty()) {
            let geo = crate::core::paint::geo_of(p);
            *data.values_mut(&p.path, &geo, &channels[0]) = scalp(&geo);
        }
        data.rehash();
    }
    let paint = g.add_node(
        "Scalp".into(),
        NodeType::PaintAttribute {
            channels,
            active: 0,
            data,
            resolution: Default::default(),
        },
        p(40.0, 120.0),
    );
    g.add_connection(head, 0, paint, 0);

    let style = g.add_node(
        "Style_Guides".into(),
        NodeType::GroomBrushes {
            session: Default::default(),
        },
        p(320.0, 120.0),
    );
    g.add_connection(guides, 0, style, 0);
    g.add_connection(head, 0, style, 1);

    let hair = g.add_node(
        "Hair".into(),
        NodeType::GenerateCurves {
            settings: crate::core::groom::Generate {
                location: "hair".into(),
                count: 20000,
                density: "density".into(),
                length: 1.0,
                width: 0.004,
                points: 8,
                guides: 3,
                ..Default::default()
            },
        },
        p(180.0, 220.0),
    );
    g.add_connection(paint, 0, hair, 0);
    g.add_connection(style, 0, hair, 1);

    let touch = g.add_node(
        "Touch_Up".into(),
        NodeType::GroomBrushes {
            session: Default::default(),
        },
        p(180.0, 400.0),
    );
    let scraggle = g.add_node(
        "Scraggle".into(),
        NodeType::Scraggle {
            settings: crate::core::groom_fx::Scraggle {
                amount: 0.03,
                frequency: 3.0,
                ..Default::default()
            },
        },
        p(180.0, 280.0),
    );
    let frizz = g.add_node(
        "Flyaways".into(),
        NodeType::Frizz {
            settings: crate::core::groom_fx::Frizz {
                amount: 0.015,
                frequency: 8.0,
                fraction: 0.2,
                ..Default::default()
            },
        },
        p(180.0, 340.0),
    );
    // The clumps' spines: fewer curves grown the same way, from the same
    // guides, so they flow as the hair does.
    let spines = g.add_node(
        "Clump_Spines".into(),
        NodeType::GenerateCurves {
            settings: crate::core::groom::Generate {
                location: "clumps".into(),
                count: 300,
                density: "density".into(),
                length: 1.0,
                width: 0.004,
                points: 8,
                guides: 3,
                seed: 7,
                ..Default::default()
            },
        },
        p(420.0, 220.0),
    );
    g.add_connection(paint, 0, spines, 0);
    g.add_connection(style, 0, spines, 1);
    let clump = g.add_node(
        "Clump".into(),
        NodeType::Clump {
            settings: crate::core::groom_clump::Clump {
                tightness: 0.7,
                stray: 0.05,
                ..Default::default()
            },
        },
        p(180.0, 250.0),
    );
    g.add_connection(hair, 0, clump, 0);
    g.add_connection(spines, 0, clump, 1);
    g.add_connection(clump, 0, scraggle, 0);
    g.add_connection(scraggle, 0, frizz, 0);
    g.add_connection(frizz, 0, touch, 0);
    finish(g, touch, style);
    "Groom: hair on the pig's head, with the groom toolset. Head loads the pig's head at rest (/rest) and Scalp has its density painted already on the crown: select Scalp to paint more or less. Guides loads the 314 guide curves of a Houdini groom (/guides); Style_Guides, a Groom Brushes node, is selected: drag over them in the Viewer to comb, lengthen, cut, smooth, lift or delete (the tool in its Parameters; B turns the brush on, Q off, B and a drag across sizes it). Hair, Generate Curves, grows about 20,000 curves on the head where the density allows, each taking the blended shape of its 3 nearest guides, turned with the skin; Length is a multiplier of theirs. Clump pulls the hair together around Clump_Spines, 300 curves grown the same way so they flow as the hair does; Scraggle breaks up its flow with a broad noise, and Flyaways frizzes one curve in five. Touch_Up, a second Groom Brushes node, brushes the hair itself: its strokes stay on their curves when the guides or the count change.".into()
}

/// The scalp's density on the pig's head, per point: where the skin faces
/// up, more towards the back of the head, fading out at the edges.
fn scalp(geo: &crate::core::geo::Geo) -> Vec<f32> {
    let pts = geo.points();
    let normals = crate::core::paint::point_normals(geo, pts);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for q in pts {
        for a in 0..3 {
            lo[a] = lo[a].min(q[a]);
            hi[a] = hi[a].max(q[a]);
        }
    }
    let (h, d) = (hi[1] - lo[1], hi[2] - lo[2]);
    pts.iter()
        .zip(&normals)
        .map(|(q, n)| {
            let up = ((n.y - 0.15) / 0.5).clamp(0.0, 1.0);
            let high = ((q[1] - lo[1]) / h.max(1e-6) - 0.45).clamp(0.0, 0.3) / 0.3;
            let back = (1.0 - (q[2] - lo[2]) / d.max(1e-6) - 0.15).clamp(0.0, 0.5) / 0.5;
            (up * high * (0.4 + 0.6 * back)).clamp(0.0, 1.0)
        })
        .collect()
}

fn paint_meadow(g: &mut NodeGraphState, store: &mut IceGraphStore) -> String {
    use crate::core::paint::{Channel, PaintData};
    use xms_ice::Value;
    crate::graph_io::clear(g);
    let ground = g.add_node(
        "Ground".into(),
        NodeType::CreateGrid {
            rows: 160,
            cols: 160,
            size: 60.0,
            location: "/terrain/ground".into(),
            xform: Default::default(),
        },
        p(40.0, 20.0),
    );
    let hills_id = store.create_snippet(
        "Hills".into(),
        r#"// Hills: the grid lifted by noise, broad and fine.
snippet hills (
    float height = 9    [[ string label = "Height" ]],
    float scale  = 0.035 [[ string label = "Frequency" ]]
)
{
    @P.y = height * noise(@P * scale) + 1.5 * noise(@P * 0.2 + 3.7) - 5;
}
"#,
    );
    let hills = g.add_node(
        "Hills".into(),
        NodeType::Ice {
            id: hills_id,
            name: "Hills".into(),
            references: 1,
            params: Default::default(),
            snippet: true,
            groom: false,
        },
        p(40.0, 110.0),
    );
    g.add_connection(ground, 0, hills, 0);

    // Painted already, as an artist would have: density along a winding
    // valley, thinning on the slopes; grass in the middle of it, ferns towards
    // its edges, rocks at them.
    let eval = |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
        store
            .get(sid)
            .map(|s| s.evaluate(mesh, t))
            .unwrap_or_else(|| mesh.clone())
    };
    let channels = vec![
        Channel::float("density"),
        Channel::id("biome", &["grass", "fern", "rock"]),
        Channel::float("biome_weight"),
    ];
    let mut data = PaintData::new("meadow");
    if let Some(crate::types::EvalResult::Named(prims)) = g.eval_node_out(hills, 0, &mut Default::default(), &eval) {
        if let Some(p) = prims.first() {
            let geo = crate::core::paint::geo_of(p);
            let pts = geo.points().to_vec();
            let valley = |x: f32, z: f32| (-(x + 6.0 + 7.0 * (z * 0.09).sin()).powi(2) / 60.0).exp();
            let density: Vec<f32> = pts
                .iter()
                .map(|q| (valley(q[0], q[2]) * 1.25 - 0.05 - (q[1] - 1.0).max(0.0) * 0.15).clamp(0.0, 1.0))
                .collect();
            let biome: Vec<f32> = pts
                .iter()
                .zip(&density)
                .map(|(q, d)| {
                    if *d > 0.6 {
                        1.0
                    } else if *d > 0.3 || q[1] < -1.0 {
                        2.0
                    } else {
                        3.0
                    }
                })
                .collect();
            *data.values_mut(&p.path, &geo, &channels[0]) = density;
            *data.values_mut(&p.path, &geo, &channels[1]) = biome;
            data.rehash();
        }
    }
    let paint = g.add_node(
        "Paint_Attribute".into(),
        NodeType::PaintAttribute {
            channels,
            active: 0,
            data,
            resolution: Default::default(),
        },
        p(40.0, 200.0),
    );
    g.add_connection(hills, 0, paint, 0);

    // The prototypes: grass blades, a fern, a rock.
    let proto = |g: &mut NodeGraphState, name: &str, t: NodeType, at: egui::Pos2| g.add_node(name.into(), t, at);
    let grass = proto(
        g,
        "Grass",
        NodeType::CreateCube {
            size: 1.0,
            location: "/library/grass".into(),
            xform: crate::types::Xform {
                translate: [0.0, 0.4, 0.0],
                scale: [0.06, 0.8, 0.06],
                ..Default::default()
            },
        },
        p(320.0, 20.0),
    );
    let fern = proto(
        g,
        "Fern",
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 12,
            location: "/library/fern".into(),
            xform: crate::types::Xform {
                translate: [0.0, 0.15, 0.0],
                scale: [1.2, 0.4, 1.2],
                ..Default::default()
            },
        },
        p(460.0, 20.0),
    );
    let rock = proto(
        g,
        "Rock",
        NodeType::CreateSphere {
            radius: 0.5,
            segments: 8,
            location: "/library/rock".into(),
            xform: crate::types::Xform {
                translate: [0.0, 0.1, 0.0],
                scale: [1.0, 0.6, 0.8],
                ..Default::default()
            },
        },
        p(600.0, 20.0),
    );
    let library = g.add_node(
        "Library".into(),
        NodeType::Merge {
            mode: MergeMode::Auto,
            inputs: 3,
        },
        p(460.0, 110.0),
    );
    g.add_connection(grass, 0, library, 0);
    g.add_connection(fern, 0, library, 1);
    g.add_connection(rock, 0, library, 2);

    // The meadow in ICE: scattered by the painted density, each instance's
    // prototype the biome read where it stands (1, 2, 3 to 0, 1, 2).
    let id = store.create_subnet("Meadow".into());
    if let Some(sub) = store.get_mut(id) {
        let root = sub.root().expect("every ICE graph has a root");
        let add = |sub: &mut crate::ice::IceGraph, t: IceGraphNodeType, at: egui::Pos2| {
            let name = crate::types::subnet_node_label(&t).to_string();
            sub.add_node(name, t, at)
        };
        let set = |sub: &mut crate::ice::IceGraph, id: NodeId, input: usize, v: Value| {
            if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == id) {
                n.inputs[input].value = Some(v);
            }
        };
        let scatter = add(
            &mut *sub,
            IceGraphNodeType::Scatter {
                seed: 7,
                weight: "density".into(),
            },
            p(60.0, 120.0),
        );
        set(&mut *sub, scatter, 0, Value::Int(6000));
        let biome = add(
            &mut *sub,
            IceGraphNodeType::GetData {
                name: "biome".into(),
                context: Some(crate::core::geo::Context::Point),
                resample: Default::default(),
            },
            p(300.0, 300.0),
        );
        let index = add(
            &mut *sub,
            IceGraphNodeType::Math {
                op: xms_ice::Math::Subtract,
            },
            p(500.0, 300.0),
        );
        set(&mut *sub, index, 1, Value::Int(1));
        let library = add(
            &mut *sub,
            IceGraphNodeType::GetReference {
                input: 1,
                paths: vec!["/library/grass".into(), "/library/fern".into(), "/library/rock".into()],
            },
            p(60.0, 420.0),
        );
        let turn = add(
            &mut *sub,
            IceGraphNodeType::RandomOrientation { seed: 3 },
            p(300.0, 120.0),
        );
        let size = add(&mut *sub, IceGraphNodeType::Random { seed: 5 }, p(300.0, 200.0));
        set(&mut *sub, size, 0, Value::Float(0.7));
        set(&mut *sub, size, 1, Value::Float(1.3));
        let inst = add(
            &mut *sub,
            IceGraphNodeType::Instancer {
                path: "/scatter/meadow".into(),
                seed: 11,
                draw_mode: crate::types::DrawMode::Default,
            },
            p(720.0, 220.0),
        );
        sub.add_connection(scatter, xms_ice::SCATTER_NORMALS, turn, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, size, 2);
        sub.add_connection(scatter, xms_ice::SCATTER_POLYGONS, biome, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_PARAM_UVS, biome, 1);
        sub.add_connection(biome, 0, index, 0);
        sub.add_connection(scatter, xms_ice::SCATTER_POSITIONS, inst, 0);
        sub.add_connection(library, 0, inst, 1);
        sub.add_connection(index, 0, inst, 2);
        sub.add_connection(turn, 0, inst, 3);
        sub.add_connection(size, 0, inst, 4);
        sub.add_connection(inst, 0, root, 0);
        if let Some(n) = sub.nodes.iter_mut().find(|n| n.id == root) {
            n.node_type = IceGraphNodeType::Root {
                context: crate::core::geo::Context::Object,
            };
            n.position = p(960.0, 220.0);
        }
    }
    let meadow = g.add_node(
        "Meadow".into(),
        NodeType::Ice {
            id,
            name: "Meadow".into(),
            references: 1,
            params: Default::default(),
            snippet: false,
            groom: false,
        },
        p(240.0, 290.0),
    );
    g.add_connection(paint, 0, meadow, 0);
    g.add_connection(library, 0, meadow, 1);
    finish(g, meadow, paint);
    "Paint: a meadow. Hills made by the Hills ISnippet (noise), painted by Paint: density along the valley, biome 1 grass, 2 fern, 3 rock. The Meadow ICE graph (down arrow to go in) scatters 6,000 instances by the density (Scatter on Surface, Weight density), reads the biome where each stands (Get Data at its Polygon and Param UV), less 1, as the Instancer's Proto Indices into the Library's grass, fern and rock. Select Paint and paint with the left button: [ and ] size the brush; the meadow follows when the stroke ends.".into()
}

fn mocap_example(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::mocap_split_example(g);
    let dir = example_files::path(example_files::TAKES_DIR);
    for n in &mut g.nodes {
        if let NodeType::LoadFbxDir { dir: d, .. } = &mut n.node_type {
            *d = dir.clone();
        }
    }
    format!(
        "Mocap split on the example take: two characters, split into one clip each.{}",
        missing_examples()
    )
}

fn mocap_blank(g: &mut NodeGraphState, _: &mut IceGraphStore) -> String {
    crate::graph_io::mocap_split_example(g);
    "Example loaded. Select the Takes node and choose a folder.".into()
}

#[cfg(test)]
mod tests {

    /// The groom example grows about 20,000 hairs on the pig's head.
    #[test]
    fn groom_pig_head_grows_hair() {
        let mut g = crate::node_graph::NodeGraphState::default();
        let mut store = crate::ice::IceGraphStore::default();
        super::groom_pig_head(&mut g, &mut store);
        let pass = |_: crate::types::IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone();
        let out = g.view_flag.unwrap();
        let Some(crate::types::EvalResult::Named(prims)) = g.eval_node_out(out, 0, &mut Default::default(), &pass)
        else {
            panic!("no scene");
        };
        let hair = prims.iter().find(|p| p.path.ends_with("hair")).expect("the hair");
        let n = crate::core::paint::geo_of(hair).count(crate::core::geo::Context::Face);
        assert!((15000..25000).contains(&n), "{n} curves");
    }

    /// New IDs painted and their prototypes added: instances of them.
    #[test]
    fn new_ids_get_their_prototypes() {
        use crate::core::geo::Context;
        let mut g = crate::node_graph::NodeGraphState::default();
        let mut store = crate::ice::IceGraphStore::default();
        super::paint_meadow(&mut g, &mut store);
        for n in &mut g.nodes {
            if let crate::types::NodeType::PaintAttribute { data, .. } = &mut n.node_type {
                let p = data.prims.values_mut().next().unwrap();
                let v = std::sync::Arc::make_mut(p.values.get_mut("biome").unwrap());
                for (i, x) in v.iter_mut().enumerate() {
                    *x = (i % 5 + 1) as f32;
                }
                let d = std::sync::Arc::make_mut(p.values.get_mut("density").unwrap());
                d.iter_mut().for_each(|x| *x = 1.0);
                data.rehash();
            }
        }
        let meadow = g.nodes.iter().find_map(|n| match &n.node_type {
            crate::types::NodeType::Ice { id, name, .. } if name == "Meadow" => Some(*id),
            _ => None,
        });
        if let Some(sub) = store.get_mut(meadow.unwrap()) {
            for n in &mut sub.nodes {
                if let IceGraphNodeType::GetReference { paths, .. } = &mut n.node_type {
                    paths.push("/library/grass".into());
                    paths.push("/library/fern".into());
                }
            }
        }
        let eval = |sid, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
            store
                .get(sid)
                .map(|s| s.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let (_, _, scene) = g.evaluate_scene(&eval).unwrap();
        let crate::types::EvalResult::Named(prims) = scene else {
            panic!()
        };
        let inst = prims.iter().find(|p| p.instancing.is_some()).expect("an instancer");
        let ig = inst.geo.as_ref().unwrap();
        let idx = ig
            .attr(Context::Point, "protoIndex")
            .unwrap()
            .column
            .ints()
            .unwrap()
            .to_vec();
        let mut count = [0usize; 6];
        idx.iter().for_each(|i| count[(*i as usize).min(5)] += 1);
        assert_eq!(inst.instancing.as_ref().map(|r| r.len()), Some(5));
        assert!(count[3] > 500 && count[4] > 500, "IDs 4 and 5: {count:?}");
    }

    /// The mountain: hills, and both the pine and the stone scattered on it.
    #[test]
    fn the_mountain_has_pines_and_stones() {
        use crate::core::geo::Context;
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        super::mountain_forest(&mut g, &mut store);
        let eval = |sid, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
            store
                .get(sid)
                .map(|s| s.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let (_, _, scene) = g.evaluate_scene(&eval).unwrap();
        let crate::types::EvalResult::Named(prims) = scene else {
            panic!()
        };
        let inst = prims.iter().find(|p| p.instancing.is_some()).expect("an instancer");
        let ig = inst.geo.as_ref().unwrap();
        let idx = ig
            .attr(Context::Point, "protoIndex")
            .unwrap()
            .column
            .ints()
            .unwrap()
            .to_vec();
        let pines = idx.iter().filter(|i| **i == 0).count();
        let stones = idx.iter().filter(|i| **i == 1).count();
        assert!(
            pines > 500 && stones > 100,
            "{pines} pines, {stones} stones of {}",
            idx.len()
        );
    }

    /// A graph with a Paint operator saved and opened again: its values in
    /// their own file beside it, named by their hash, read back the same.
    #[test]
    fn paint_is_saved_beside_the_graph() {
        let mut g = crate::node_graph::NodeGraphState::default();
        let mut store = crate::ice::IceGraphStore::default();
        super::paint_meadow(&mut g, &mut store);
        let painted = |g: &crate::node_graph::NodeGraphState| {
            g.nodes
                .iter()
                .find_map(|n| match &n.node_type {
                    crate::types::NodeType::PaintAttribute { data, .. } => Some(data.clone()),
                    _ => None,
                })
                .unwrap()
        };
        let before = painted(&g);
        assert!(!before.prims.is_empty());
        let dir = std::env::temp_dir().join(format!("xms_paint_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("meadow.xms");
        crate::graph_io::save(&g, &store, &file).unwrap();
        assert!(dir.join(before.file_name().unwrap()).is_file());
        let json = std::fs::read_to_string(&file).unwrap();
        assert!(
            json.len() < 200_000,
            "the values are not in the graph: {} bytes",
            json.len()
        );
        let (mut back, mut back_store) = (
            crate::node_graph::NodeGraphState::default(),
            crate::ice::IceGraphStore::default(),
        );
        crate::graph_io::load(&mut back, &mut back_store, &file).unwrap();
        let after = painted(&back);
        assert_eq!(after.hash, before.hash);
        assert_eq!(after.prims, before.prims);
        assert!(!after.missing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The meadow: the paint goes on the ground, the scatter follows the
    /// density (none where it is 0) and its prototypes follow the biome.
    #[test]
    fn the_meadow_follows_its_paint() {
        use crate::core::geo::Context;
        let mut g = crate::node_graph::NodeGraphState::default();
        let mut store = crate::ice::IceGraphStore::default();
        super::paint_meadow(&mut g, &mut store);
        let eval = |sid, mesh: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
            store
                .get(sid)
                .map(|s| s.evaluate(mesh, t))
                .unwrap_or_else(|| mesh.clone())
        };
        let (_, _, scene) = g.evaluate_scene(&eval).unwrap();
        let crate::types::EvalResult::Named(prims) = scene else {
            panic!()
        };
        let ground = prims.iter().find(|p| p.path == "/terrain/ground").unwrap();
        let geo = ground.geo.as_ref().unwrap();
        let ys = geo.points().iter().map(|q| q[1]);
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        assert!(hi - lo > 2.0, "the hills are flat: {lo} to {hi}");
        let density = geo
            .attr(Context::Point, "density")
            .unwrap()
            .column
            .floats()
            .unwrap()
            .to_vec();
        assert!(
            density.iter().any(|d| *d > 0.9) && density.iter().any(|d| *d < 0.01),
            "{:?}",
            density
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(*d), b.max(*d)))
        );
        let inst = prims.iter().find(|p| p.instancing.is_some()).expect("an instancer");
        let ig = inst.geo.as_ref().unwrap();
        assert!(ig.point_count() > 3000, "{} instances", ig.point_count());
        let idx = ig
            .attr(Context::Point, "protoIndex")
            .unwrap()
            .column
            .ints()
            .unwrap()
            .to_vec();
        for k in 0..3 {
            assert!(idx.iter().any(|i| *i == k), "prototype {k} used");
        }
        // Each instance stands where there is density: on the valley.
        let pts = ig.points();
        let tree = xms_ice::spatial::KdPointTree::build(geo.points());
        let mut near = vec![];
        let bare = pts
            .iter()
            .filter(|p| {
                tree.near(**p, 1, 0.0, &mut near);
                density[near[0].0 as usize] < 0.01
            })
            .count();
        assert!(bare * 50 < pts.len(), "{bare} of {} on bare ground", pts.len());
    }

    /// How deep the skin goes into each box of the course, in the capture and
    /// after Body Collide, and over which frames: (frames touched, worst
    /// depth).
    fn course_depths(clip: &crate::core::anim::AnimData) -> Vec<(usize, f32, usize)> {
        let skin = clip.skin.as_ref().unwrap();
        COURSE
            .iter()
            .map(|(_, c, s, turn, _, _)| {
                let (c, h) = (Vec3::from_array(*c), Vec3::from_array(*s) * 0.5);
                let back = glam::Quat::from_rotation_y(-turn.to_radians());
                let (mut frames, mut worst, mut worst_at) = (0, 0.0f32, 0);
                let head = crate::core::human::Human::of(clip).get(crate::core::human::Slot::Head);
                for f in 0..clip.frames {
                    let w = clip.world_pose(f);
                    let (mut pos, _) = skin.deformed(&w);
                    // The body mesh has no head: its crown, about 12 cm above the head joint.
                    if let Some(j) = head {
                        pos.push(w[j].transform_point3(Vec3::ZERO) + Vec3::Y * 0.12);
                    }
                    let mut deepest = 0.0f32;
                    for p in pos.iter().rev().step_by(3) {
                        let d = (back * (*p - c)).abs();
                        if d.x < h.x && d.y < h.y && d.z < h.z {
                            deepest = deepest.max((h - d).min_element());
                        }
                    }
                    if deepest > 0.005 {
                        frames += 1;
                    }
                    if deepest > worst {
                        worst = deepest;
                        worst_at = f;
                    }
                }
                (frames, worst, worst_at)
            })
            .collect()
    }

    /// The course is built from its table: its boxes, the take, the set.
    /// Whether the result shipped with the examples still matches (so the
    /// example opens solved) is checked by `solve_the_course`, run by hand:
    /// any change to the take, the course or the solver changes the key, and a
    /// stale shipped result is not a reason to stop a build.
    #[test]
    fn the_course_is_built_from_its_table() {
        let t = EXAMPLES.iter().find(|t| t.name.ends_with("obstacle course")).unwrap();
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        (t.build)(&mut g, &mut store);
        let cubes = g
            .nodes
            .iter()
            .filter(|n| matches!(n.node_type, NodeType::CreateCube { .. }))
            .count();
        assert_eq!(cubes, COURSE.len());
        if example_files::existing(example_files::RAGDOLL_TAKE).is_none() {
            return;
        }
        let body = g
            .nodes
            .iter()
            .find(|n| matches!(n.node_type, NodeType::Ragdoll { .. }))
            .unwrap()
            .id;
        let (clip, set) = g.ragdoll_inputs(body);
        let (clip, set) = (clip.unwrap(), set.unwrap());
        assert_eq!(clip.frames, 600);
        assert_eq!(set.indices.len() / 3, 12 * COURSE.len());
    }

    /// Solves the course, prints what each box does, and with XMS_SHIP set puts
    /// the result with the examples:
    /// `cargo test --release course -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn solve_the_course() {
        let t = EXAMPLES.iter().find(|t| t.name.ends_with("obstacle course")).unwrap();
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        (t.build)(&mut g, &mut store);
        let body = g
            .nodes
            .iter()
            .find(|n| matches!(n.node_type, NodeType::Ragdoll { .. }))
            .unwrap()
            .id;
        let (clip, set) = g.ragdoll_inputs(body);
        let (clip, set) = (clip.unwrap(), set.unwrap());
        println!("clip {} frames, set {} triangles", clip.frames, set.indices.len() / 3);
        let t0 = std::time::Instant::now();
        crate::ragdoll::solve_now(clip.clone(), Some(set.clone()), Default::default()).unwrap();
        let key = crate::ragdoll::key(&clip, Some(&set), &Default::default());
        let solved = crate::ragdoll::solved(key).unwrap();
        println!("solved in {:.0} s: {:?}", t0.elapsed().as_secs_f32(), solved.report);
        let out = g.eval_anim(body).unwrap();
        if std::env::var("XMS_PROBE").is_ok() {
            let skin = clip.skin.as_ref().unwrap();
            for f in [0usize, 120, 125, 130, 135, 140] {
                let (pos, _) = skin.deformed(&clip.world_pose(f));
                let top = pos
                    .iter()
                    .fold(Vec3::splat(f32::MIN), |a, p| if p.y > a.y { *p } else { a });
                println!("PROBE f{f} top of head {top:?}");
            }
        }
        let (before, after) = (course_depths(&clip), course_depths(&out));
        for (k, (name, _, _, _, range, _)) in COURSE.iter().enumerate() {
            println!(
                "{name:<8} {range:?}  capture: {} frames, {:.1} cm deep at {}  solved: {} frames, {:.1} cm deep at {}",
                before[k].0,
                before[k].1 * 100.0,
                before[k].2,
                after[k].0,
                after[k].1 * 100.0,
                after[k].2
            );
        }
        // Poses for pictures: the capture and the result at the deepest frame
        // of the capture in each box, as raw little-endian floats.
        if let Ok(dir) = std::env::var("XMS_DUMP") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let skin = clip.skin.as_ref().unwrap();
            let faces: Vec<u8> = skin
                .faces
                .iter()
                .flat_map(|f| {
                    let tri = crate::core::anim::SkinMesh::is_tri(f);
                    let mut v = vec![f[0], f[1], f[2]];
                    if !tri {
                        v.extend([f[0], f[2], f[3]]);
                    }
                    v
                })
                .flat_map(|i| (i as u32).to_le_bytes())
                .collect();
            std::fs::write(dir.join("faces.bin"), faces).unwrap();
            let head = crate::core::human::Human::of(&clip).get(crate::core::human::Slot::Head);
            let mut index = String::new();
            for f in (0..clip.frames).step_by(5) {
                for (tag, c) in [("capture", &clip), ("solved", &out)] {
                    let w = c.world_pose(f);
                    let (pos, _) = c.skin.as_ref().unwrap().deformed(&w);
                    let bytes: Vec<u8> = pos
                        .iter()
                        .flat_map(|p| p.to_array())
                        .flat_map(|x| x.to_le_bytes())
                        .collect();
                    std::fs::write(dir.join(format!("{tag}_{f}.bin")), bytes).unwrap();
                    let h = head.map(|j| w[j].transform_point3(Vec3::ZERO)).unwrap_or_default();
                    index.push_str(&format!("{tag} {f} {} {} {}\n", h.x, h.y, h.z));
                }
            }
            std::fs::write(dir.join("index.txt"), index).unwrap();
        }
        if std::env::var("XMS_SHIP").is_ok() {
            let to = example_files::dir().unwrap().join(example_files::RAGDOLL_SOLVED);
            std::fs::copy(
                crate::ragdoll::file_of(key).unwrap(),
                to.join(format!("{key:016x}.rag")),
            )
            .unwrap();
        }
    }

    use super::*;
    use crate::types::IceGraphId;

    /// The mocap folder example, run as a batch on a copy of the example take:
    /// every actor solved and written with the character's skin. Takes minutes:
    /// `cargo test --release pipeline_example -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn pipeline_example_writes_every_actor() {
        let Some(take) = example_files::existing(example_files::TAKE_FBX) else {
            return;
        };
        let dir = std::env::temp_dir().join("xms_pipeline_example");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&take, dir.join("take.fbx")).unwrap();
        let t = EXAMPLES.iter().find(|t| t.name.starts_with("Mocap folder")).unwrap();
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        (t.build)(&mut g, &mut store);
        for n in &mut g.nodes {
            if let NodeType::LoadFbxDir { dir: d, .. } = &mut n.node_type {
                *d = dir.to_string_lossy().to_string();
            }
        }
        let targets = crate::batch::write_nodes(&g);
        let progress = std::sync::Mutex::new(crate::batch::Progress::default());
        let t0 = std::time::Instant::now();
        crate::batch::run(&g, &targets, true, &progress);
        let p = progress.lock().unwrap();
        println!("{:#?}\n{:?}", p.log, t0.elapsed());
        assert_eq!((p.written, p.failed), (2, 0));
        for actor in ["Skeleton_001", "Skeleton_002"] {
            let out = dir.join("retargeted").join(format!("take_{actor}.fbx"));
            let a = crate::fbx_loader::load_fbx(out.to_str().unwrap(), 0).unwrap().anim;
            assert_eq!(a.joints.len(), 342, "{actor}");
            assert!(
                a.skin.as_ref().map(|s| s.positions.len()).unwrap_or(0) > 30_000,
                "{actor}: skinned"
            );
            assert_eq!(a.frames, 728);
        }
    }

    /// The DeLorean render: the car, a camera and two lights merged, then the
    /// render chain in order, viewed at Render Settings; its dome drawn a metre
    /// across and lit by the sky in the examples.
    #[test]
    fn the_delorean_render_is_a_chain_to_husk() {
        let t = EXAMPLES.iter().find(|t| t.group == "Rendering").unwrap();
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        (t.build)(&mut g, &mut store);
        let lights: Vec<_> = g
            .nodes
            .iter()
            .filter_map(|n| match &n.node_type {
                NodeType::Light { light, .. } => Some(light.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(lights.len(), 2);
        let dome = lights
            .iter()
            .find(|l| l.kind == crate::core::light::LightType::Dome)
            .unwrap();
        assert_eq!(dome.float("guideRadius"), 1.0);
        assert!(
            matches!(dome.value("inputs:texture:file"), Some(crate::core::properties::Value::Asset(f)) if f.ends_with("sky.hdr"))
        );
        let id = |f: fn(&NodeType) -> bool| g.nodes.iter().find(|n| f(&n.node_type)).unwrap().id;
        let (scene, settings, write, render) = (
            id(|t| matches!(t, NodeType::RenderCommons { .. })),
            id(|t| matches!(t, NodeType::RenderSettings { .. })),
            id(|t| matches!(t, NodeType::WriteUsd { .. })),
            id(|t| matches!(t, NodeType::RenderCommand { .. })),
        );
        let above = |n: NodeId| {
            g.nodes.iter().find(|x| x.id == n).unwrap().inputs[0]
                .connected_output
                .map(|(a, _)| a)
        };
        assert_eq!(
            (above(settings), above(write), above(render)),
            (Some(scene), Some(settings), Some(write))
        );
        assert_eq!(g.view_flag, Some(settings));
        // What comes down to the render: the layer, from the writer; Arnold's
        // delegate, from the settings.
        let from = |name: &str| {
            g.from_above(render)
                .into_iter()
                .find(|a| a.name == name)
                .map(|a| (a.value, a.from))
        };
        assert_eq!(from("usd").map(|u| u.1), Some(write));
        assert_eq!(from("delegate"), Some(("HdArnoldRendererPlugin".to_string(), settings)));
        if example_files::existing(example_files::SKY_HDR).is_some() {
            let bytes = std::fs::read(example_files::path(example_files::SKY_HDR)).unwrap();
            assert!(bytes.starts_with(b"#?RADIANCE"));
        }
    }

    /// No ICE node drawn over another, in any example's ICE graphs.
    #[test]
    fn every_example_ice_graph_has_no_overlapping_nodes() {
        let mut bad = vec![];
        for t in EXAMPLES {
            let mut g = NodeGraphState::default();
            let mut store = IceGraphStore::default();
            t.load(&mut g, &mut store);
            for sub in store.subnets.values() {
                let rect =
                    |n: &crate::ice::IceGraphNode| egui::Rect::from_min_size(n.position, crate::ice::ui::node_size(n));
                for (i, a) in sub.nodes.iter().enumerate() {
                    for b in &sub.nodes[..i] {
                        if rect(a).shrink(2.0).intersects(rect(b).shrink(2.0)) {
                            bad.push(format!("{} / {}: {} over {}", t.name, sub.name, a.name, b.name));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn every_example_is_laid_out_in_clear_rows() {
        use crate::node_graph::ui::{NODE_HEIGHT, NODE_WIDTH};
        for t in EXAMPLES {
            let mut g = NodeGraphState::default();
            t.load(&mut g, &mut IceGraphStore::default());
            assert!(g.frame_request, "{}", t.name);
            // No node on top of another.
            for (i, a) in g.nodes.iter().enumerate() {
                for b in &g.nodes[..i] {
                    let apart = (a.position.x - b.position.x).abs() >= NODE_WIDTH + 20.0
                        || (a.position.y - b.position.y).abs() >= NODE_HEIGHT + 20.0;
                    assert!(apart, "{}: {} overlaps {}", t.name, a.name, b.name);
                }
            }
            // Every wire runs downwards; into a node's side (a Material
            // Binding's materials), from the left.
            let node = |id| g.nodes.iter().find(|n| n.id == id).unwrap();
            for c in &g.connections {
                let (from, to) = (node(c.from_node).position, node(c.to_node));
                if crate::node_graph::ui::side_input(to, c.to_input) {
                    assert!(to.position.x > from.x, "{}: a side wire runs leftwards", t.name);
                } else {
                    assert!(to.position.y > from.y, "{}: a wire runs upwards", t.name);
                }
            }
        }
    }

    #[test]
    fn a_chain_lays_out_as_a_straight_line() {
        let mut g = NodeGraphState::default();
        let a = g.add_node("A".into(), NodeType::cube(1.0), p(500.0, 300.0));
        let b = g.add_node("B".into(), transform([0.0; 3], [0.0; 3], [1.0; 3]), p(-80.0, 10.0));
        let c = g.add_node("C".into(), transform([0.0; 3], [0.0; 3], [1.0; 3]), p(200.0, 40.0));
        g.add_connection(a, 0, b, 0);
        g.add_connection(b, 0, c, 0);
        g.auto_layout();
        let x: Vec<f32> = [a, b, c]
            .iter()
            .map(|id| g.nodes.iter().find(|n| n.id == *id).unwrap().position.x)
            .collect();
        assert!(x.iter().all(|v| (v - x[0]).abs() < 0.5), "{x:?}");
    }

    /// Fails the run, naming what it was on, when the test holding the
    /// returned mark stays on one thing for `limit`, rather than letting it
    /// hang. Written past the test's captured output, so a run that never
    /// ends still says where it stopped. Ends with the mark.
    fn watchdog(limit: std::time::Duration) -> std::sync::Arc<std::sync::Mutex<(String, std::time::Instant)>> {
        let mark = std::sync::Arc::new(std::sync::Mutex::new((String::new(), std::time::Instant::now())));
        let watched = std::sync::Arc::downgrade(&mark);
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let Some(mark) = watched.upgrade() else { return };
            let Ok((what, since)) = mark.lock().map(|m| m.clone()) else {
                return;
            };
            if since.elapsed() > limit {
                use std::io::Write;
                let _ = writeln!(std::io::stderr(), "stuck for {}s on {what}", limit.as_secs());
                std::process::exit(101);
            }
        });
        mark
    }

    /// How many points a result has, counted, not merged: a scene of
    /// instances merged into one mesh is millions of points.
    /// Points, or what stands for them: a volume's grids, an image's pixels.
    fn points_of(r: crate::types::EvalResult) -> usize {
        match r {
            crate::types::EvalResult::Named(prims) => prims
                .iter()
                .map(|p| {
                    p.mesh.vertices.len()
                        + p.mesh.points.len()
                        + p.mesh.curve_points.len()
                        + p.volume.as_ref().map_or(0, |v| v.grids.len())
                })
                .sum(),
            crate::types::EvalResult::Image(img, _) => img.width * img.height,
            r => {
                let m = r.into_mesh();
                m.vertices.len() + m.points.len() + m.curve_points.len()
            }
        }
    }

    /// The shot example cooks each item at its location, the boat at the
    /// version kept; another shot has no snapshot, so nothing comes in.
    #[test]
    fn gather_assets_references_the_shot() {
        let mut g = NodeGraphState::default();
        let mut store = IceGraphStore::default();
        gather_shot(&mut g, &mut store);
        let eval = |_: IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone();
        let v = g.view_flag.unwrap();
        let Some(crate::types::EvalResult::Named(prims)) =
            g.eval_node_out(v, 0, &mut std::collections::HashMap::new(), &eval)
        else {
            panic!("no primitives")
        };
        let paths: Vec<&str> = prims.iter().map(|p| p.path.as_str()).collect();
        for at in [
            "/shot/chars/hero",
            "/shot/props/boat",
            "/shot/props/rock",
            "/shot/cameras/shotcam/cam",
        ] {
            assert!(paths.contains(&at), "{at} not in {paths:?}");
        }
        // Written as references to each file, at the version kept.
        let out = std::env::temp_dir().join(format!("xms-gather-write-{}/shot.usda", std::process::id()));
        crate::usd_write::write_override(&prims, &out, &Default::default()).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        for file in [
            "hero/v002/hero.usda",
            "boat/v001/boat.usda",
            "rock/v001/rock.usda",
            "shotcam/v001/shotcam.usda",
        ] {
            assert!(text.contains(file), "{file} referenced in {text}");
        }
        assert!(text.contains("references") && !text.contains("hero/v001"), "{text}");
        let _ = std::fs::remove_dir_all(out.parent().unwrap());
        let NodeType::GatherAssets {
            source,
            overrides,
            location,
            added,
            snapshots,
            ..
        } = &g.nodes.iter().find(|n| n.id == v).unwrap().node_type
        else {
            unreachable!()
        };
        let _o = g.reading(g.nodes.iter().find(|n| n.id == v).unwrap());
        let items = &crate::core::gather::snapshot(snapshots, source)
            .expect("gathered for sh010")
            .items;
        let r = crate::core::gather::resolve(items, overrides, location, added);
        let boat = r.iter().find(|r| r.key == "boat").unwrap();
        assert!(boat.file.ends_with("v001/boat.usda") && boat.status == crate::core::gather::Status::Newer);
        assert!(r
            .iter()
            .find(|r| r.key == "hero")
            .unwrap()
            .file
            .ends_with("v002/hero.usda"));
        drop(_o);
        // Another shot: not gathered for it.
        let shot = g.nodes.iter().find(|n| n.name == "Shot").unwrap().id;
        if let Some(NodeType::SetVariable { vars }) =
            g.nodes.iter_mut().find(|n| n.id == shot).map(|n| &mut n.node_type)
        {
            vars[0].value = "sh020".into();
        }
        let out = g.eval_node_out(v, 0, &mut std::collections::HashMap::new(), &eval);
        assert!(
            matches!(out, Some(crate::types::EvalResult::Named(p)) if p.iter().all(|p| !p.path.starts_with("/shot")))
        );
    }

    #[test]
    fn every_example_builds_something_to_look_at() {
        // The file-based examples need the examples folder of the repository.
        assert!(example_files::dir().is_some(), "examples folder not found");
        let mark = watchdog(std::time::Duration::from_secs(600));
        let on = |what: String| {
            if let Ok(mut m) = mark.lock() {
                *m = (what, std::time::Instant::now());
            }
        };

        for t in EXAMPLES {
            on(format!("example {}", t.name));
            assert!(!t.shown || GROUPS.contains(&t.group), "{}", t.name);
            let mut g = NodeGraphState::default();
            let mut store = IceGraphStore::default();
            // Twice: an example has to replace whatever was there.
            (t.build)(&mut g, &mut store);
            let message = (t.build)(&mut g, &mut store);
            // An example whose example files are fetched on demand and are not
            // on this machine (FBX or USD): nothing to cook, as the regression
            // check skips it too.
            let not_fetched: Vec<String> = crate::downloads::file_paths(&g)
                .into_iter()
                .filter(|f| !std::path::Path::new(f).is_file())
                .collect();
            if !not_fetched.is_empty() && not_fetched.iter().all(|f| example_files::downloadable(f).is_some()) {
                continue;
            }
            assert!(
                !message.is_empty() && !message.contains("not found"),
                "{}: {message}",
                t.name
            );
            // One operator viewed, and it is there.
            assert!(
                g.view_flag.is_some_and(|v| g.nodes.iter().any(|n| n.id == v)),
                "{}",
                t.name
            );

            let eval = |sid: IceGraphId,
                        mesh: &crate::core::geo::Geo,
                        template: &[crate::ice::Reference]|
             -> crate::core::geo::Geo {
                store
                    .get(sid)
                    .map(|sg| sg.evaluate(mesh, template))
                    .unwrap_or_else(|| mesh.clone())
            };
            // Every node cooks: a clip or a mesh with vertices.
            for n in &g.nodes {
                // The blank mocap example has no folder yet.
                if t.name == "Mocap split" {
                    break;
                }
                // A material is not geometry: Material Binding puts it on some.
                // Nor is a camera or a light: a primitive with no geometry.
                if matches!(
                    n.node_type,
                    NodeType::WriteFbx { .. }
                        | NodeType::Material { .. }
                        | NodeType::MaterialX { .. }
                        | NodeType::Camera { .. }
                        | NodeType::Light { .. }
                ) {
                    continue;
                }
                on(format!("example {}, operator {}", t.name, n.name));
                let clip = (0..n.outputs.len().max(1)).any(|o| g.eval_anim_out(n.id, o).is_some());
                let mesh = (0..n.outputs.len().max(1))
                    .map(|o| {
                        // Counted, not merged: a scene of instances merged
                        // into one mesh is millions of points.
                        g.eval_node_out(n.id, o, &mut std::collections::HashMap::new(), &eval)
                            .map(points_of)
                            .unwrap_or(0)
                    })
                    .max()
                    .unwrap_or(0);
                assert!(clip || mesh > 0, "{}: node {} gives nothing", t.name, n.name);
            }
            // The scene at the view flag is something to look at.
            on(format!("example {}, the viewed operator", t.name));
            let v = g.view_flag.unwrap();
            let scene = g
                .eval_node_out(v, g.viewed_output(), &mut std::collections::HashMap::new(), &eval)
                .map(|r| match r {
                    crate::types::EvalResult::Anim(_) => 1,
                    r => points_of(r),
                });
            assert!(
                t.name == "Mocap split" || scene.unwrap_or(0) > 0,
                "{}: the viewed operator gives nothing",
                t.name
            );
            assert!(g.selected_node.is_some(), "{}", t.name);
        }
    }

    /// The rigid hair example cooked again and again on eight of rayon's
    /// threads, where it used to hang now and then: a thread filling a
    /// surface's search index waited in `rayon::join`, ran another batch
    /// meanwhile, and that batch waited for the same index on the same
    /// thread. Fails by the watchdog rather than hanging.
    #[test]
    fn the_rigid_hair_example_cooks_without_hanging() {
        let mark = watchdog(std::time::Duration::from_secs(120));
        let t = EXAMPLES.iter().find(|t| t.name == "Hair deformed by skin").unwrap();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(8).build().unwrap();
        pool.install(|| {
            for k in 0..40 {
                if let Ok(mut m) = mark.lock() {
                    *m = (format!("cook {k}"), std::time::Instant::now());
                }
                let mut g = NodeGraphState::default();
                let mut store = IceGraphStore::default();
                (t.build)(&mut g, &mut store);
                let eval = |sid: IceGraphId,
                            mesh: &crate::core::geo::Geo,
                            template: &[crate::ice::Reference]|
                 -> crate::core::geo::Geo {
                    store
                        .get(sid)
                        .map(|sg| sg.evaluate(mesh, template))
                        .unwrap_or_else(|| mesh.clone())
                };
                let v = g.view_flag.unwrap();
                let out = g.eval_node_out(v, 0, &mut std::collections::HashMap::new(), &eval);
                assert!(out.is_some(), "cook {k}");
            }
        });
    }

    #[test]
    fn uv_examples_give_layouts_in_the_unit_square() {
        for name in ["UV: unwrap the sea mine", "Edit UV islands"] {
            let t = EXAMPLES.iter().find(|t| t.name == name).unwrap();
            let mut g = NodeGraphState::default();
            (t.build)(&mut g, &mut IceGraphStore::default());
            let node = g.selected_node.unwrap();
            let eval = |_: IceGraphId, mesh: &crate::core::geo::Geo, _: &[crate::ice::Reference]| mesh.clone();
            let mesh = g
                .eval_node(node, &mut std::collections::HashMap::new(), &eval)
                .unwrap()
                .into_mesh();
            assert_eq!(mesh.uvs.len(), mesh.indices.len(), "{name}");
            assert!(
                mesh.uvs.iter().all(|uv| uv[0].is_finite() && uv[1].is_finite()),
                "{name}"
            );
            let (_, islands) = crate::core::uv::islands(&mesh);
            if name == "UV: unwrap the sea mine" {
                assert!(mesh
                    .uvs
                    .iter()
                    .all(|uv| uv[0] > -1e-3 && uv[0] < 1.001 && uv[1] > -1e-3 && uv[1] < 1.001));
                assert!(islands > 20 && islands < 2000, "{islands} islands");
                assert!(
                    crate::core::uv::coverage(&mesh) > 0.2,
                    "{}",
                    crate::core::uv::coverage(&mesh)
                );
            } else {
                assert_eq!(islands, 6);
            }
        }
    }

    #[test]
    fn the_ice_example_puts_every_point_on_a_sphere() {
        let t = EXAMPLES.iter().find(|t| t.name == "ICE graph: spherify").unwrap();
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        (t.build)(&mut g, &mut store);
        let eval = |sid: IceGraphId,
                    mesh: &crate::core::geo::Geo,
                    template: &[crate::ice::Reference]|
         -> crate::core::geo::Geo {
            store
                .get(sid)
                .map(|sg| sg.evaluate(mesh, template))
                .unwrap_or_else(|| mesh.clone())
        };
        let mesh = g
            .eval_node(g.selected_node.unwrap(), &mut std::collections::HashMap::new(), &eval)
            .unwrap()
            .into_mesh();
        assert!(mesh.vertices.len() > 300 && !mesh.indices.is_empty());
        for v in &mesh.vertices {
            let r = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((r - 1.2).abs() < 1e-4, "{r}");
        }
    }

    /// Added to a scene that has nodes already, the ICE example keeps its
    /// tree: its copy of the tree gives the same sphere. An example's prims at
    /// node `at` (its view flag when `None`), cooked: each prim's points where
    /// the Viewer shows them (placed), and no graph broke.
    fn ice_points(
        name: &str,
        at: Option<&str>,
        change: impl FnOnce(&mut NodeGraphState, &mut IceGraphStore),
    ) -> Vec<(String, Vec<Vec3>)> {
        let t = EXAMPLES.iter().find(|t| t.name == name).unwrap();
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        t.load(&mut g, &mut store);
        change(&mut g, &mut store);
        let eval = |sid: IceGraphId,
                    mesh: &crate::core::geo::Geo,
                    template: &[crate::ice::Reference]|
         -> crate::core::geo::Geo {
            store
                .get(sid)
                .map(|sg| sg.evaluate(mesh, template))
                .unwrap_or_else(|| mesh.clone())
        };
        let node = match at {
            Some(a) => {
                g.nodes
                    .iter()
                    .find(|n| n.name == a || n.name == format!("{a}1"))
                    .unwrap()
                    .id
            }
            None => g.view_flag.unwrap(),
        };
        let Some(crate::types::EvalResult::Named(prims)) =
            g.eval_node(node, &mut std::collections::HashMap::new(), &eval)
        else {
            panic!("{name}: no prims")
        };
        for sg in store.subnets.values() {
            assert!(
                sg.error.lock().unwrap().is_none(),
                "{name}: {:?}",
                sg.error.lock().unwrap()
            );
        }
        prims
            .iter()
            .map(|p| {
                let m = p.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
                (
                    p.path.clone(),
                    p.mesh
                        .vertices
                        .iter()
                        .chain(&p.mesh.curve_points)
                        .map(|v| m.transform_point3(Vec3::from_array(*v)))
                        .collect(),
                )
            })
            .collect()
    }

    /// The shrink-wrap puts every point of the cube on the squashed sphere,
    /// where the Viewer shows it.
    #[test]
    fn the_shrink_wrap_example_wraps_onto_the_squashed_sphere() {
        let prims = ice_points("Shrink-wrap", None, |_, _| {});
        assert_eq!(prims.len(), 1);
        let squash = glam::Mat4::from_scale_rotation_translation(
            Vec3::new(1.6, 0.7, 1.1),
            glam::Quat::from_rotation_z(20f32.to_radians()),
            Vec3::ZERO,
        );
        let back = squash.inverse();
        for w in &prims[0].1 {
            // On the sphere of radius 1 before the squash: between its
            // facets (32 segments) and its round.
            let r = back.transform_point3(*w).length();
            assert!((0.98..=1.0001).contains(&r), "{w}: {r}");
        }
    }

    /// Edit Primitive's example: the Front camera with an 85 mm lens, the
    /// rest of it its own; the shapes under /set moved back with it, the
    /// cameras not.
    #[test]
    fn the_edit_primitive_example_overrides_a_lens_and_moves_a_group() {
        let t = EXAMPLES.iter().find(|t| t.name == "Edit Primitive").unwrap();
        let (mut g, mut store) = (NodeGraphState::default(), IceGraphStore::default());
        t.load(&mut g, &mut store);
        let pass = |_: IceGraphId, m: &crate::core::geo::Geo, _: &[crate::ice::Reference]| m.clone();
        let Some(crate::types::EvalResult::Named(prims)) =
            g.eval_node(g.view_flag.unwrap(), &mut Default::default(), &pass)
        else {
            panic!("primitives")
        };
        let at = |path: &str| prims.iter().find(|p| p.path == path).unwrap();
        let front = at("/cameras/front").camera.as_deref().unwrap();
        assert_eq!((front.focal_length, front.horizontal_aperture), (85.0, 36.0));
        let z = |path: &str| match at(path).place {
            crate::types::Placement::One(m) => m.w_axis.z,
            _ => 0.0,
        };
        assert!((z("/set/cube") + 1.5).abs() < 1e-5, "{}", z("/set/cube"));
        assert!((z("/cameras/front") - 5.5).abs() < 1e-5);
    }

    /// The binding deformer on the Alembic pig's head: the spheres move with
    /// the animated head; bound to the head at rest and carried by it too,
    /// every point stays where it was.
    #[test]
    fn the_alembic_binding_example_carries_the_spheres_with_the_head() {
        let name = "Point deformer";
        let spheres = |prims: &[(String, Vec<Vec3>)]| {
            prims
                .iter()
                .find(|(p, _)| p.starts_with("/spheres"))
                .unwrap_or_else(|| panic!("no spheres in {:?}", prims.iter().map(|(p, _)| p).collect::<Vec<_>>()))
                .1
                .clone()
        };
        let start = spheres(&ice_points(name, Some("Spheres"), |_, _| {}));
        assert_eq!(start.len(), 266_000);
        let carried = spheres(&ice_points(name, None, |_, _| {}));
        let still = spheres(&ice_points(name, None, |g, store| {
            // Deform carried by the rest head.
            let id = |name: &str| {
                g.nodes
                    .iter()
                    .find(|n| n.name == name || n.name == format!("{name}1"))
                    .unwrap()
                    .id
            };
            let (rest, deform) = (id("RestHead"), id("Deform"));
            g.add_connection(rest, 0, deform, 1);
            for sg in store.subnets.values_mut().filter(|sg| sg.name == "Deform") {
                for n in sg.nodes.iter_mut() {
                    if let IceGraphNodeType::GetReference { paths, .. } = &mut n.node_type {
                        if paths.iter().any(|p| p == "/anim/geo/pighead") {
                            *paths = vec!["/rest/geo/pighead".into()];
                        }
                    }
                }
            }
        }));
        let most = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0f32, f32::max);
        assert_eq!(carried.len(), start.len());
        assert!(
            most(&still, &start) < 1e-3,
            "carried by the rest head: {}",
            most(&still, &start)
        );
        // The animated head is up to 1.43 from the rest head (frame 1001).
        let moved = most(&carried, &start);
        assert!(moved > 0.1 && moved < 3.0, "{moved}");
    }

    /// The cage deformer: the sphere follows the moved corner, most near it,
    /// least on the far side; with the rest cage as the moved one too, every
    /// point stays where it was.
    #[test]
    fn the_cage_example_carries_the_sphere_with_its_corner() {
        let name = "Cage deform by near points";
        let sphere = |prims: &[(String, Vec<Vec3>)]| {
            prims
                .iter()
                .find(|(p, _)| p == "/sphere")
                .unwrap_or_else(|| panic!("no sphere in {:?}", prims.iter().map(|(p, _)| p).collect::<Vec<_>>()))
                .1
                .clone()
        };
        let start = sphere(&ice_points(name, Some("Sphere"), |_, _| {}));
        let carried = sphere(&ice_points(name, None, |_, _| {}));
        let still = sphere(&ice_points(name, None, |_, store| {
            for sg in store.subnets.values_mut().filter(|sg| sg.name == "CageDeform") {
                for n in sg.nodes.iter_mut() {
                    if let IceGraphNodeType::GetReference { paths, .. } = &mut n.node_type {
                        if paths.iter().any(|p| p == "/cage") {
                            *paths = vec!["/cageRest".into()];
                        }
                    }
                }
            }
        }));
        let most = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0f32, f32::max);
        assert_eq!((carried.len(), still.len()), (start.len(), start.len()));
        assert!(
            most(&still, &start) < 1e-5,
            "carried by the rest cage: {}",
            most(&still, &start)
        );
        // The corner moved by (0.6, 0.9, 0.6), about 1.24: the sphere less.
        let moved = most(&carried, &start);
        assert!(moved > 0.2 && moved < 1.24, "{moved}");
        // Most near the corner, least on the far side.
        let nearest = |to: Vec3| {
            (0..start.len())
                .min_by(|&a, &b| (start[a] - to).length().total_cmp(&(start[b] - to).length()))
                .unwrap()
        };
        let (near, far) = (nearest(Vec3::ONE), nearest(-Vec3::ONE));
        let by = |i: usize| (carried[i] - start[i]).length();
        assert!(by(near) > 2.0 * by(far), "near {} far {}", by(near), by(far));
    }

    /// Hair carried by its guides: moved with the animated guides; carried by
    /// the guides at rest, every point stays where it was.
    #[test]
    fn the_guide_example_carries_the_hair_with_its_guides() {
        let name = "Hair deformed by guides";
        let hair = |prims: &[(String, Vec<Vec3>)]| {
            prims
                .iter()
                .find(|(p, _)| p == "/hair")
                .unwrap_or_else(|| panic!("no hair in {:?}", prims.iter().map(|(p, _)| p).collect::<Vec<_>>()))
                .1
                .clone()
        };
        let start = hair(&ice_points(name, Some("Hair"), |_, _| {}));
        assert_eq!(start.len(), 9534 * 13);
        let carried = hair(&ice_points(name, None, |_, _| {}));
        let still = hair(&ice_points(name, None, |_, store| {
            for sg in store.subnets.values_mut().filter(|sg| sg.name == "GuideDeform") {
                for n in sg.nodes.iter_mut() {
                    if let IceGraphNodeType::GetReference { paths, .. } = &mut n.node_type {
                        if paths.iter().any(|p| p == "/animGuides") {
                            *paths = vec!["/restGuides".into()];
                        }
                    }
                }
            }
        }));
        let most = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0f32, f32::max);
        assert_eq!(carried.len(), start.len());
        assert!(
            most(&still, &start) < 1e-4,
            "carried by the rest guides: {}",
            most(&still, &start)
        );
        // At frame 1001 the guides are up to 0.07 from rest; a hair, turned
        // with its guide, up to 0.13.
        let moved = most(&carried, &start);
        assert!(moved > 0.02 && moved < 0.5, "{moved}");
    }

    /// Hair carried rigidly by the head: each hair moves as one piece (its
    /// points as far apart as they were), and carried by the head at rest,
    /// every point stays where it was.
    #[test]
    fn the_rigid_hair_example_carries_each_hair_as_one_piece() {
        let name = "Hair deformed by skin";
        let hair = |prims: &[(String, Vec<Vec3>)]| {
            prims
                .iter()
                .find(|(p, _)| p == "/hair")
                .unwrap_or_else(|| panic!("no hair in {:?}", prims.iter().map(|(p, _)| p).collect::<Vec<_>>()))
                .1
                .clone()
        };
        let start = hair(&ice_points(name, Some("Hair"), |_, _| {}));
        assert_eq!(start.len(), 9534 * 13);
        let carried = hair(&ice_points(name, None, |_, _| {}));
        let still = hair(&ice_points(name, None, |g, store| {
            let id = |name: &str| {
                g.nodes
                    .iter()
                    .find(|n| n.name == name || n.name == format!("{name}1"))
                    .unwrap()
                    .id
            };
            let (rest, carry) = (id("RestHead"), id("Carry"));
            g.add_connection(rest, 0, carry, 1);
            for sg in store.subnets.values_mut().filter(|sg| sg.name == "Carry") {
                for n in sg.nodes.iter_mut() {
                    if let IceGraphNodeType::GetReference { paths, .. } = &mut n.node_type {
                        *paths = vec!["/rest/geo/pighead".into()];
                    }
                }
            }
        }));
        let most = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| (*a - *b).length()).fold(0.0f32, f32::max);
        assert_eq!(carried.len(), start.len());
        assert!(
            most(&still, &start) < 1e-4,
            "carried by the rest head: {}",
            most(&still, &start)
        );
        // At frame 1001 the head is up to 1.65 from rest, a hair up to 1.23.
        let moved = most(&carried, &start);
        assert!(moved > 0.1 && moved < 3.0, "{moved}");
        let bent = (0..start.len() / 13)
            .flat_map(|c| (0..13).flat_map(move |i| (0..i).map(move |j| (c * 13 + i, c * 13 + j))))
            .map(|(i, j)| ((carried[i] - carried[j]).length() - (start[i] - start[j]).length()).abs())
            .fold(0.0f32, f32::max);
        assert!(bent < 1e-4, "a hair bent by {bent}");
    }

    /// The snippet deformers give what their ICE graphs give: the same points,
    /// carried the same way.
    #[test]
    fn the_snippet_deformers_carry_as_their_ice_graphs_do() {
        let pairs = [
            ("Point deformer", "Point deformer (snippets)", "/spheres"),
            ("Hair deformed by guides", "Hair deformed by guides (snippets)", "/hair"),
            ("Hair deformed by skin", "Hair deformed by skin (snippets)", "/hair"),
        ];
        for (ice, snippet, prim) in pairs {
            let of = |name: &str| -> Vec<Vec3> {
                let prims = ice_points(name, None, |_, _| {});
                prims
                    .into_iter()
                    .filter(|(p, _)| p.starts_with(prim))
                    .flat_map(|(_, pts)| pts)
                    .collect()
            };
            let (a, b) = (of(ice), of(snippet));
            assert!(!a.is_empty(), "{ice}: nothing at {prim}");
            assert_eq!(a.len(), b.len(), "{snippet}");
            let most = a.iter().zip(&b).map(|(a, b)| (*a - *b).length()).fold(0.0f32, f32::max);
            assert!(most < 1e-3, "{snippet}: up to {most} from {ice}");
        }
    }

    #[test]
    fn the_ice_example_added_to_a_scene_still_spherifies() {
        let t = EXAMPLES.iter().find(|t| t.name == "ICE graph: spherify").unwrap();
        let (mut other, mut theirs) = (NodeGraphState::default(), IceGraphStore::default());
        t.load(&mut other, &mut theirs);
        let mut store = IceGraphStore::default();
        let mut g = NodeGraphState::default();
        g.add_node("Cube".into(), NodeType::cube(1.0), p(0.0, 0.0));
        let added = crate::graph_io::add_graph(&mut g, &mut store, &other, &theirs);
        assert_eq!(added, other.nodes.len());
        let ice = g
            .nodes
            .iter()
            .find(|n| matches!(n.node_type, NodeType::Ice { .. }))
            .unwrap()
            .id;
        let eval = |sid: IceGraphId,
                    mesh: &crate::core::geo::Geo,
                    template: &[crate::ice::Reference]|
         -> crate::core::geo::Geo {
            store
                .get(sid)
                .map(|sg| sg.evaluate(mesh, template))
                .unwrap_or_else(|| mesh.clone())
        };
        let mesh = g
            .eval_node(ice, &mut std::collections::HashMap::new(), &eval)
            .unwrap()
            .into_mesh();
        for v in &mesh.vertices {
            let r = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((r - 1.2).abs() < 1e-4, "{r}");
        }
    }

    #[test]
    fn modelling_examples_give_valid_meshes() {
        for (name, verts_at_least) in [
            ("Edit Poly: tower", 30),
            ("Edit Poly: panels", 300),
            ("Edit Poly: goblet", 300),
            ("Edit Poly: bridge", 20),
            ("Edit Poly: sea mine", 8000),
            ("Edit Poly: bolt", 60),
        ] {
            let t = EXAMPLES.iter().find(|t| t.name == name).unwrap();
            let mut g = NodeGraphState::default();
            (t.build)(&mut g, &mut IceGraphStore::default());
            let ep = g
                .nodes
                .iter()
                .find(|n| matches!(n.node_type, NodeType::EditPoly { .. }))
                .unwrap()
                .id;
            let eval = |_: IceGraphId, mesh: &crate::core::geo::Geo, _: &[crate::ice::Reference]| mesh.clone();
            let mesh = g
                .eval_node(ep, &mut std::collections::HashMap::new(), &eval)
                .unwrap()
                .into_mesh();
            let poly = PolyMesh::from_mesh(&mesh);
            assert!(
                poly.verts.len() >= verts_at_least,
                "{name}: {} vertices",
                poly.verts.len()
            );
            for q in &poly.polys {
                assert!(q.len() >= 3);
                assert_eq!(
                    q.iter().collect::<std::collections::HashSet<_>>().len(),
                    q.len(),
                    "{name}"
                );
            }
            if name != "Edit Poly: panels" {
                assert!(poly.is_closed(), "{name} is open");
            }
            if name == "Edit Poly: goblet" {
                // It stands upright: taller than wide, centred on the axis.
                let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for v in &poly.verts {
                    lo = lo.min(*v);
                    hi = hi.max(*v);
                }
                assert!(hi.y - lo.y > 1.8 && hi.y - lo.y > hi.x - lo.x, "{lo} {hi}");
                assert!((lo.x + hi.x).abs() < 0.05 && (lo.z + hi.z).abs() < 0.05, "{lo} {hi}");
            }
        }
    }
}
