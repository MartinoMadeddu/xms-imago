# Examples and example files

Examples are at the bottom of the File menu (**File > Examples**):
ready-made graphs, by type. Picking one asks whether to add it to the
current graph, beside the nodes already there, or open it as a new graph;
opening as new asks to save unsaved changes first (see
[Interface](interface.md#files)). On an empty graph it opens straight away.
A line under the header then says what to look at.

Every operator of the Node Graph's Add menu and every ICE node is in at
least one example of the menu: the [Node reference](reference/nodes.json) and
the [ICE node reference](reference/ice-nodes.json) say what each does, an
example shows it working.

**File > Examples > Python** holds example scripts instead of graphs: one
picked goes into the Script Editor, to read and run (see
[Python](python.md#the-example-scripts)).

They were called templates, by author, before 0.5.3. Some of the old ones
are kept out of the menu (listed at the end): still built and tested, to
bring back if needed (`shown` in `src/examples.rs`).

## Modelling

| Example | Shows |
|---|---|
| Edit Poly: goblet | Edge loops, transforms and subdivision, with the early operations collapsed |
| Edit Poly: sea mine | Eleven operations with three rounds of subdivision: about ten thousand polygons from one cube |
| UV: unwrap the sea mine | Conformal (LSCM) unwrap of ten thousand polygons. Open the UV Editor pane to see the charts |
| UV: UDIM tiles | A body and two hands made of separate pieces, unwrapped over three UDIM tiles: each hand keeps its fingers on its own tile |
| Wrap: a base head onto a scan | A clean base head's topology fitted onto a bust scan (`examples/wrap/`), as R3DS Wrap does: Wrap Landmarks (found, corrected side by side in the Viewer), Align Scan (the scan onto the base), Wrap. See [Wrap](wrap.md) |
| Edit UV islands | A box unwrapped, then islands moved, turned and scaled in a UV Edit node |
| Attributes: normals, tangents, UVs | A cube and a ball: hard normals and tangents made, an attribute renamed and one deleted; then one mesh (Unpack), unwrapped, its UVs moved (UV Transform) |

## USD

| Example | Shows |
|---|---|
| Variants: teapot or vehicle | A variant set made from two stages: /asset's model set, the teapot or the car kit's vehicle, each a Load USD referenced below /asset. The vehicle has its own wheels set: Variant Select chooses in both |
| Edit Primitive | The Cameras scene edited after it is made: the Front camera's lens overridden to 85 mm, and the /set group moved back, its shapes with it. Each Edit Primitive's form shows its prim's values; the overridden ones are marked |
| USD: pick and edit | One wheel picked out of the model and moved. Only the picked primitive goes through the Transform and Edit Poly nodes |
| USD: prune | The model cut down to its wheels and callipers with a path pattern |
| USD: set attribute | Values set on prims: the wheels made invisible, the model's root made a component asset. Add a Write USD node to see them written |
| Organise: copies, names, parents, collections | Duplicate, Rename, Reparent, Collection, Interactive Edit Session, Set Variable, Layer Break, Pass Through, a Placeholder and a compound, on a small set written by Write USD |
| Load VDB: a level-set sphere | An OpenVDB file as a USD Volume: its grids listed, its box drawn |

## ICE

| Example | Shows |
|---|---|
| Instancing | Cubes, spheres and the DeLorean scattered on a grid by an ICE graph: Scatter on Surface, Get Reference twice joined by Concatenate Arrays, Random Orientation and Random Value into an Instancer |
| Instancing: trees on a mountain | A mountain made in ISL, and pines and stones scattered on it in ICE: pines below the tree line and on gentle slopes, stones above it |
| Shrink-wrap | A subdivided cube wrapped onto a squashed sphere by an ICE graph: Closest Point on Surface on the reference input, P read there, blended from where each point was |
| Point deformer | 1,000 spheres over a pig's head bound to the head at rest and carried by its animation, Alembic caches from Houdini loaded as USD, in two ICE graphs as Houdini's capture and deform: Capture stores each point's place on the rest head (Polygon and Param UV) and where it is in the frame there; Deform builds that frame on the animated head and puts the point back through it |
| Point deformer (snippets) | Bind simple point deformer in two ISnippets, code instead of nodes: Capture binds each sphere point to the pig's head at rest (closest_point_on_surface, a frame from intrinsic:triP and intrinsic:bary), Deform carries it by the animated head |
| Hair deformed by guides | 9,534 hairs carried by 314 animated guides, Alembic caches from Houdini loaded as USD: each hair bound to the guide nearest its root, each point read on that guide at its u along the hair, moved and turned with it |
| Hair deformed by guides (snippets) | Bind simple hair deform by guides in two ISnippets: GuideBind stores each hair's nearest guide, per curve; GuideDeform reads the guide at each point's u along its hair, at rest and animated, and moves and turns the point with it |
| Hair deformed by skin | 9,534 hairs carried rigidly by the animated pig's head, Alembic caches from Houdini loaded as USD: each hair bound once, at its root, to the head at rest (RootBind, per curve); its move made per curve each frame (Carry), one matrix, and every point put through it (Deform) |
| Hair deformed by skin (snippets) | Bind rigid hair deform by skin in three ISnippets: RootBind binds each hair's root to the head at rest, per curve; Carry makes its move each frame, one matrix; Deform puts every point through its curve's move |
| Snippets: roughen and relax | A sphere roughened by OSL's Perlin noise, then relaxed towards its nearest points: two Snippet operators, code instead of nodes (noise(), near_points(), get_data()) |
| Snippets: stick to a surface | A subdivided cube stuck onto a squashed sphere wired into Reference 1: a Snippet operator with closest_point_on_surface(), its ground a geometry parameter (its References) |
| ICE: noise and maths | A grid made a terraced island: Perlin, Simplex and Cell Noise, Distance, Sine, Cosine, Exponential, Negate, Power, Square Root, Floor, Minimum, Maximum |
| ICE: logic and conversions | A sphere banded and grooved by tests on latitude and longitude: comparisons, And, Or, Not, If, To Integer, To Float, To Vector, Modulo, Round, Ceiling, Sign |
| ICE: rotations, matrices and arrays | A tower relaxed by Near Points and Array Average, twisted (Rotation from Axis and Angle, Euler Angles), tapered by a Ramp, moved by a matrix, coloured by a Colour Ramp; every constant type, a Parameter and a compound |

## Paint

| Example | Shows |
|---|---|
| A meadow scattered in ICE | Hills (a grid lifted by noise in an ISnippet), painted: density where the meadow is, biome IDs (grass, fern, rock). The Meadow ICE graph scatters on the painted density (Scatter on Surface's Weight) and picks each instance's prototype by the biome read there (Get Data at its Polygon and Param UV). Select Paint and paint in the Viewer |

## Shading

| Example | Shows |
|---|---|
| MaterialX: three shaders | Three spheres with MaterialX materials: a gold standard_surface, a red open_pbr_surface, and a standard_surface reading a texture through an image node. Double-click a MaterialX node to open its graph. Write USD is viewed |
| Material bindings | Four shapes in one Merge, three materials bound to them by row under /root/materials, and a second Material Binding giving a fourth shape the textured ground material by Location. Write USD is viewed |

## Animation

| Example | Shows |
|---|---|
| Keys: a bouncing ball | A sphere keyed to bounce along the grid: open the Curve Editor to see its curves, press Play |
| Mocap tools | The example take split, pruned, smoothed, held in place, mirrored and looped |
| Retarget onto a character | The example take on a 342-joint character in the pose its skin was bound in, then Reach: feet where the actor's are, within human limits |
| Local Animation and Merge Animation | Two animations on frames of their own, merged as they are and lined up in time |
| Clip basics | Test clip renamed, trimmed, retimed and given a start timecode. Select each node to see the timeline follow |
| T-pose and export | Auto T-pose, a manual fix, proxy skin and Write FBX |
| Body Collide: into the car | A captured actor walks through a car and sits in it for six minutes, kept out of the seat, the floor and himself. Opens solved |
| Body Collide: obstacle course | The first 20 seconds of the car take on a course of boxes, each one a case the solver handles: a kerb, a pole, a wall, a door walked through, a seat and a ledge. Opens solved |
| Mocap split (example takes) | The mocap split graph, pointed at the example folder with a two-character take |
| Capture and Skin | The character's mesh weighted again by proximity to its bones, and its skin put on the retargeted take by joint name |
| Human Limits | An elbow turned the wrong way by Fix Pose, put back by the Body Collide node's human pass |
| Time Warp and Blend | The test walk slowed, another sped up backwards, blended one into the other |

## Rigging

| Example | Shows |
|---|---|
| Rig: full human | The example character's mesh given a new deform skeleton: guides for a whole human fitted to it (in the Full Human compound), joints built for Unreal, a hard bind along the surface, a range of motion, and smooth weights baked from the hard skin delta-mushed. Skin plays the range of motion with the baked weights |
| Rig: car (DeLorean) | The DeLorean's body and four wheels fitted to the model's own primitives: steering, suspension, a drive; each of its 43 primitives bound whole to a joint and moved with its materials |
| Rig: human leg | A spine and the left leg on the example character's mesh, hard bound, the thigh's region moved (Envelope), put through its range of motion, weights baked, played by Skin |
| Rig: human arm and hand | A spine, the left arm and the left hand with five fingers on the example character's mesh, with baked weights |
| Rig: spine and neck | Five spine joints, two neck joints and the head on the example character's mesh, with baked weights |
| Rig: tractor (mini car kit) | The mini car kit's tractor: a body, four wheels of two sizes (the fronts steer) and its shovel on a hinge, fitted to the kit's primitives |
| Rig: aeroplane | Ailerons, flaps, elevators, a rudder, a three-bladed propeller with pitch and folding landing gear, on Rig Proxy's shapes |
| Rig: helicopter | A four-bladed main rotor and a two-bladed tail rotor, spinning, blades pitching, on Rig Proxy's shapes |
| Rig: tank | A turret, a gun, five road wheels a side and two treads of 64 links that run round with the wheels, on Rig Proxy's shapes |
| Rig: gears and a piston | Three meshing gears, each turning the other way by the ratio of their radii, and a piston's rod sliding through its stroke |
| Rig: robot arm | Six axes, a turntable, three hinges within their limits, a flange and a gripper, on Rig Proxy's shapes |
| Rig: quadruped | A horse-sized animal: spine, neck, head and tail chains and four five-joint legs, on Rig Proxy's shapes |
| Rig: tentacle | A chain of sixteen joints along a curve, sweeping and curling |

## Rendering

| Example | Shows |
|---|---|
| DeLorean: lit and rendered | The DeLorean under a dome (a sky HDR) and a blue rect light, a camera, Render Commons, Arnold's Render Settings and AOVs, Write USD and a Render Command (kick or husk) |
| Lights and light linking | Point, sphere, disk, cylinder and distant lights on three shapes, two links in a Light Linker, Render Commons, Render Settings and Render Variables |
| Compositing: a slate | Every image operator: the sky loaded, reformatted and graded, a card cropped, blurred, moved and merged over it, a matte shuffled into a layer and deleted, written as EXR and PNG |

## Kept out of the menu

- Composition: a street (USD)
- Open assets: teapot and car kit (USD)
- Curves and points (USD stages)
- Point instancer: a forest (USD stages)
- Native instances: a hall of tables (USD stages)
- Variant set: cube or sphere (USD stages)
- Purposes: street lamps (USD stages)
- ICE graph: spherify (ICE)
- Cage deform by near points (ICE)
- Shapes (Basics)
- USD import (Basics)
- Edit Poly: tower (Modelling)
- Edit Poly: panels (Modelling)
- Edit Poly: bridge (Modelling)
- Edit Poly: bolt (Modelling)
- USD: heavy model (USD)
- Open assets: carbon frame bike (download) (USD)
- Open assets: elephant with monochord (download) (USD)
- Cameras (USD stages)
- USD: material binding (USD stages)
- FBX import (Animation & Mocap)
- Retarget (Animation & Mocap)
- Mocap split (Animation & Mocap)
- Load FBX: what a file holds (FBX and characters)
- Novasci clip onto the character (FBX and characters)
- Novasci clip: thumbs up (download) (FBX and characters)
- Mocap folder: retarget, skin, collide, write (FBX and characters)

## Example files

In the `examples` folder:

| File | Content |
|---|---|
| `takes/S3_12point5_002.fbx` | A real motion capture take: two characters ("Skeleton 001" and "Skeleton 002"), 136 bones, 728 frames at 120 fps |
| `DeLorean.usdz` | A production-size model: 43 mesh prims, 461,595 triangles, 30 materials, 40 textures. By VTX (https://sketchfab.com/VTX_car), CC BY-NC-SA 4.0: no commercial use. See `examples/CREDITS.md` |
| `shapes.usda` | Three meshes: pyramid, prism, octahedron |
| `table.usda` | A table: a top and four legs, five meshes |
| `stage/street.usda`, `stage/street_base.usda` | A street: the base as a sublayer, references to `table.usda` and `shapes.usda`, a variant set, an override |
| `stage/strands.usda` | BasisCurves of each basis, grass strands, a Points prim with widths |
| `stage/forest.usda` | A PointInstancer of 4,900 copies of two prototypes |
| `stage/tables.usda` | 64 instanceable references to `table.usda` |
| `stage/lamps.usda` | Three lamps with render, proxy and guide purposes |
| `hdri/sky.hdr` | A sky for dome lights, 256 by 128, latlong: blue zenith, warm horizon, a sun 35 degrees up. Made by `hdri/make_sky.py` |
| `mocap/novasci/*.fbx` | Four clips of the Novasci Free Motion Pack on the Mixamo skeleton (66 joints, 30 fps): ComeHere1, HandsOnHead, Celebrate1, GoAwayAngry. CC0. See `examples/mocap/novasci/README.md` |
| `usd/teapot/Teapot.usd` | The USD Working Group's teapot, 2,472 triangles, with its texture. See `examples/usd/teapot/README_source.md` |
| `usd/mini_car_kit/` | The USD Working Group's mini car kit: vehicles assembled from parts with variant sets. See `examples/usd/mini_car_kit/README_source.md` |
| `wrap/base_head.usdz` | A clean base head and neck, 6,422 points, by DEGUIDER, CC BY 4.0. See `examples/CREDITS.md` |
| `wrap/head_scan.usdz` | A bust scan, 120,000 triangles, with hair, shoulders and colour |
| `vdb/sphere.vdb` | A level-set sphere, one float grid: the vdb crate's test data, MIT. See `examples/CREDITS.md` |

The FBX file holds skeletons and animation only, no meshes.

Every example file in the repository is under a licence that allows it to be
passed on; `examples/CREDITS.md` names each one's author and licence.

### Example files fetched on demand

Some files a template or a saved graph names are not in the repository: too big,
or under a licence that asks for a credit beside the file. When such a graph
opens, a dialog says which files are missing, who made them, under which
licence, how big they are and where they come from, and offers to download them
into the examples folder, to open the page for a download by hand, or Not now
(Esc). The download runs in the background with a progress bar; the loaders see
the new file by its date, so the graph cooks with it at once. A file declined is
not asked about again until another graph is opened.

![The download dialog](xms_download.png)

| File | Source | Licence | Size |
|---|---|---|---|
| `mocap/novasci/*.fbx`, the 17 clips not in the repository | [Novasci Free Motion Pack 1](https://github.com/J-Beardmore/FreeMotionPack1) | CC0 1.0 | 0.3 to 0.6 MB each |
| `usd/carbon_frame_bike/CarbonFrameBike.usdz` | [USD Working Group assets](https://github.com/usd-wg/assets) | CC BY-SA 4.0 | 27 MB |
| `usd/elephant/SoC-ElephantWithMonochord.usdc` and two textures | [USD Working Group assets](https://github.com/usd-wg/assets) | CC BY-SA 4.0 | 2 MB |

The table is `SOURCES` in `src/examples.rs`: a file's path under the examples
folder, its URL and its size in bytes, so the dialog can say how much it will
fetch.

### The templates as a regression suite

Every template is also a test. `cargo test --release regression` builds each
one, cooks it at its view flag and compares what comes out (primitives, copies,
points, triangles, materials, cameras; for a clip its frames, joints, rate, skin
and where the hips end; which files were missing) with the baseline in
`tests/regression/examples.json`. A number that moves fails the test and names
the template, the field and both values. When the change is intended,
`XMS_REGRESS_UPDATE=1 cargo test --release regression` writes the baseline
again; commit it. The GitHub workflow `.github/workflows/tests.yml` runs the
suite after every build and writes the report (failed tests, the differences,
the slowest cooks, build warnings) in the job summary.

The program looks for the folder in this order: the folder named by the
`XMS_EXAMPLES` environment variable, next to the program, the root of the source
tree when run with `cargo run`, the working folder. If it is not found, the
template still loads and its message says so.

The USD files are generated by the program. To make them again:

    cargo test write_example_files -- --ignored
