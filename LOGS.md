# Logs

What changed in XMS | Imago and when, newest last: one dated line per change,
ending with who made it. Write a line here with every change; how the program
should work goes in `DESIGN_PHILOSOPHY.md`, not here.

- 10/10/2026: file created, from the decisions taken so far.
- 10/10/2026: `claude_project_instructions.md` added: checks an AI assistant
  runs before working here, and how changes are delivered.
- 10/10/2026: the delivery loop (patch on top of `main`, "Download all", one
  block of commands) written into the instruction files.
- 10/10/2026: one instruction file for AI assistants, `LLM_instructions.md`, in
  place of `claude_project_instructions.md`, `CLAUDE.md`, `AGENTS.md` and
  `.github/copilot-instructions.md`.
- 10/10/2026: "Martino's project" added: other work builds on his and does not
  overwrite it; his new code is read before every change and its decisions
  written here.
- 10/10/2026: from Martino's commits of 09/10/2026 and 10/10/2026 (composed
  stages, `Geo`, local-space prims, edits as opinions, Write USD, ICE editor,
  theme): "One geometry model" added, and points added to "The graph is the
  program", "The same words for the same things", "Files go out as they came in"
  and "Heavy data stays light".
- 10/10/2026: copy and paste between sessions, and adding a file or template to
  the scene open instead of opening it (Simon).
- 10/10/2026: in the delivery loop, push before `cargo run`, so a program left
  open does not hold a change back from Martino.
- 10/10/2026: from a talk between Martino and Simon: each feature brings its
  template and demo files, with a download offered for models too big to
  package; Imago keeps its own paradigm, XSI is a reference; a button style
  setting proposed.
- 10/10/2026: loading a template or opening a file asks to save unsaved changes
  first, as closing does (Simon).
- 10/10/2026: the + buttons removed: opening a file or template asks whether to
  add or open as new; opening as new still asks to save first (Simon).
- 11/10/2026: read from Martino's commits: `ARCHITECTURE.md` added (pointed to
  under "Martino's project"); nodes coloured by add-menu category, the ICE node
  teal.
- 12/10/2026: Load FBX reads everything a file holds; skin weights by joint
  name, after KineFX; characters taken in their bind pose; one human solver
  shared by Body Collide, Reach and Human Limits (Simon).
- 12/10/2026: the Placeholder node, for asking for a node in the graph itself;
  Write FBX solves Body Collide upstream for each file it writes (Simon).
- 12/10/2026: read from Martino's commits: `VOCABULARY.md` and the vocabulary
  applied across the program and docs; pointed to under "The same words for the
  same things", and this file brought into it.
- 12/10/2026: "Like any other program" added: a menu bar at the top left, and
  questions before losing changes or writing over a file (Simon). FBX only for
  meshes and characters, the `.xmsclip` and `.xmsmesh` formats removed; the rest
  pose is the skeleton, so a Transform carries through Retarget (Simon).
- 13/10/2026: from Martino's eframe rework, stage 0: "One shell, being replaced"
  added; Bevy kept to the shell files. The Gaffer credit removed and the
  contexts named Object, Point, Face, Corner, as Martino decided (11/10 and
  12/10/2026).
- 13/10/2026: eframe rework, stage 0b: the program's state gathered into
  `AppState`, which Bevy holds as one resource; the template-opens-solved test
  removed (a known mismatch with the shipped solve, Martino).
- 13/10/2026: eframe rework, stage 1: the interface and the per-frame state work
  are plain functions; an eframe shell runs them (`XMS_SHELL=eframe`), Bevy
  still the default until the Viewer is drawn with wgpu.
- 13/10/2026: eframe rework, stage 2a: the Viewer's 3D view on wgpu in the
  eframe shell (grid, shaded, wireframe, hidden line, boxes, curves and points,
  instancing, navigation); textures, overlays and picking to follow.
- 13/10/2026: Viewer on wgpu: reversed, infinite depth as Bevy had, so the grid
  stays behind models; polygon edges drawn as instanced lines at every copy, so
  Wireframe and Hidden Line work on instancers too.
- 13/10/2026: eframe rework, stage 2b: Textured mode on wgpu (colour and
  emissive textures with their mip chains, opacity, cut-out), on instanced
  copies too; F/G/Z/. and A/H framing and the origin label in the eframe Viewer.
- 13/10/2026: eframe rework, stage 3: Edit Poly's picking, box selection,
  Q/W/E/R manipulators and Delete in the wgpu Viewer, with its wireframe and
  selection overlay; clip skeletons drawn over everything. The eframe shell now
  does everything the Bevy one does.
- 13/10/2026: eframe rework done: Bevy removed (its systems, `shell.rs`, the old
  viewport drawing, the dependencies); eframe is the only shell. `NamedMesh`
  renamed `Prim`, the `Subnet*` types `IceGraph*`, the ICE node `NodeType::Ice`
  (graphs saved with `Subnet` still load).
- 13/10/2026: curves in the Primitive Inspector: control points as points,
  segments as edges, one face per curve (Martino).
- 13/10/2026: a face's or an edge's points are one array attribute, `indices`,
  in the Primitive Inspector (Martino).
- 13/10/2026: the Corner tab lists polygon corners with `ptIndex`, the point
  each belongs to (Martino).
- 14/10/2026: egui and eframe 0.36, egui_dock 0.21, wgpu 30. Text as clean at 1x
  as under Bevy; menus stay open while used (Martino).
- 14/10/2026: the scheme is egui's style for the system's light and dark modes
  alike (Imago started white otherwise); text unhinted, its weight a setting of
  the scheme (Martino).
- 14/10/2026: text weight 50 in Light, 80 in Dark and ADHD; one selection blue,
  also around selected nodes, at least 3 pixels wide at any zoom; in Light, tabs
  behind darker than the panel (Martino).
- 14/10/2026: in Light, the box dragged to select (nodes, Edit Poly components)
  in the selection blue (Martino).
- 14/10/2026: shapes are primitives at a Primitive Location, written to USD as
  `def`s under Xforms with a `defaultPrim`; Merge merges primitives when its
  first input is primitives (Auto, Primitives, Flatten), the second input
  stronger on the same path; Scatter Points and Copy to Points removed for ICE
  (Martino).
- 14/10/2026: the Corner tab gives each corner's `faceIndex` and
  `localCornerIndex`, the Face tab each polygon's `firstCorner`; corners stay
  numbered across the mesh, as in USD (Martino).
- 14/10/2026: the points of an edge or a face are `ptIndices` in the Primitive
  Inspector, not `indices`: what they index is in the name, as in `ptIndex`
  (Martino).
- 14/10/2026: results kept between evaluations, keyed by parameters and what is
  wired in; Edit Poly keyed by its operations only; Retarget and Reach on every
  core (Simon).
- 14/10/2026: the Scene Explorer lists the scene at the view flag as its tree,
  with no row per operator; the Primitive Inspector shows the row selected
  there, or the whole scene at the view flag (Martino).
- 14/10/2026: the Output node removed; one operator always has the view flag,
  which picks the output too; the Operator Stack starts at the viewed operator;
  graphs with Output open with the view on what was wired into it (Martino).
- 14/10/2026: the diagram of a primitive's parts (`docs/imago_geo_parts_v3`)
  shown in the README, ARCHITECTURE and VOCABULARY, its labels brought to
  `ptIndices` (Martino).
- 14/10/2026: Primitive Locations in a Prims Location tab on Transform, Edit
  Poly and Prune: paths with `*`, `?` and `**`, a count per row, filled from the
  Scene Explorer by + Add Location or by dragging prims onto the operator
  (Martino).
- 14/10/2026: several rows selected in the Scene Explorer (Ctrl/Cmd, Shift),
  dragged onto operators together and shown together in the Primitive Inspector;
  Primitive Location fields grey, in the code font (Martino).
- 15/10/2026: `XMS_CORE_OPS_SPEC.md` (v0.3) added at the root, pointed to under
  "Martino's project": the operator set Imago aims for, with Set Attribute
  (Object and Property rows) the one operator that sets values on primitives.
  "The graph is the program" in fewer words, and the principles without the
  names of other programs (Martino).
- 15/10/2026: Set Attribute, on branch `core/usd-scene`: Object and Property
  rows, the common Properties offered with their values, on the prims its Prims
  Location tab names (any prim of a stage); values on prims without geometry
  kept as opinions in the stage tree; Write USD writes them all (Martino).
- 15/10/2026: Set Attribute on the Xforms Imago makes above a shape
  (`/root/asset/geo`), and what is set on a group inherited below it in Imago as
  in USD: visibility, active, purpose, Object values (Martino).
- 15/10/2026: a Properties tab in the Primitive Inspector: the selected prims
  themselves (groups, cameras and lights too), Name, Value and From, From saying
  whether a value comes from the file, Imago, a Set Attribute operator or a
  group above (Martino).
- 15/10/2026: Go to Operator on a Properties row: the operator a value comes
  from (the Load USD of the file, the shape that made the prim, the Set
  Attribute that set it, on the prim or on the group above) is selected
  (Martino).
- 15/10/2026: what a file authors beyond geometry is read and listed: `kind`,
  `instanceable`, single-valued attributes, from openusd through the scene layer
  to the stage tree. Purpose follows USD: the nearest prim that has one wins,
  whether the file authors it or Set Attribute set it; only visibility and
  purpose are inherited among Properties (Martino).
- 15/10/2026: point instancers read as points primitives (one point per
  instance, `orient`, `scale`, `protoIndex`, `id`); the Primitive Inspector
  lists instanced geometry once, in its own space, with its copies counted
  (Martino).
- 15/10/2026: a point instancer's points are the source of its copies: what
  moves them moves the copies, and Write USD writes its arrays (`positions`,
  `orientations`, `scales`, `protoIndices`, `ids`). The Scene Explorer lists an
  instancer once (Martino).
- 15/10/2026: the Scene Explorer shows each prim's type in a column at the
  right; the Primitive Inspector's scroll bar is dragged (Martino).
- 15/10/2026: the Material operator, on branch `core/usd-scene`: a
  UsdPreviewSurface with fixed inputs and a texture file per input, named by the
  operator, drawn on a sphere when viewed; its output a material for Material
  Binding, which puts it under `/materials` (Martino).
- 15/10/2026: Material Binding: materials on numbered inputs on its left, put
  under its Material Library Location as Material prims; each Prims Location row
  binds the input of its number or a chosen one, the later row winning; written
  as `def Material`s under Scopes and `material:binding` (Martino).
- 15/10/2026: a Material's output on its right, material sockets purple;
  Material Binding's rows on a Bindings tab, its Material column listing the
  materials wired in and Location, a material of the scene by its path on a line
  under the row (Martino).
- 15/10/2026: Merge takes any number of inputs, one always free, as Material
  Binding; the Material output in the middle of its right side; the "Material
  bindings" template, from Martino's graph (Martino).
- 16/10/2026: Load USD modes, on branch `core/usd-scene`: Sublayer, Reference
  and Payload; the file's default prim (or a named one) at a Primitive Location,
  `/root` by default, its paths rebased; Write USD writes the reference or
  payload on that prim with the axis and unit transform where needed (Martino).
- 16/10/2026: cameras: a camera is a primitive with no geometry holding a
  UsdGeomCamera's values; Load USD gives a file's, the Camera operator makes
  one, Transform moves them, Write USD writes them; the Viewer draws them and
  looks through one from its 🎥 menu, the whole gate shown; navigating leaves the
  camera where it was (Martino).
- 16/10/2026: the camera's name larger, at the top of the gate; Filmback Presets
  a drop-down, with the ALEXA Mini 16:9, Mini Open Gate and Mini LF Open Gate
  filmbacks (Martino).
- 16/10/2026: the Camera operator has a colour of its own, dark grey, as the ICE
  node has teal: cameras are not shapes (Martino).
- 16/10/2026: nested point instancers (in another instancer's prototype) drawn
  through the outer one at each of its copies, down to four deep, following its
  points; Moana's corals and grass come in whole (Martino).
- 16/10/2026: an instancer's prototypes are listed where the hierarchy has them,
  also inside native instances, so the Scene Explorer no longer lists part of a
  stage twice; drawn prims the hierarchy does not have are reported in "Not read
  in full" (Martino).
- 16/10/2026: a prim of the scene (an instancer whose prototypes are not drawn,
  a camera) is always listed in its stage's tree, with the groups above it:
  Moana's island is listed once (Martino).
- 16/10/2026: `core/props.rs` split in two, named for what each is:
  `core/properties.rs` (values, the properties Imago knows, opinions,
  inheritance), read by the Viewer, Load and Write USD and the Primitive
  Inspector, and `core/set_attribute.rs`, the operator (Martino).
- 16/10/2026: Delete and Backspace delete the selected nodes only when no text
  is being typed and the pointer is over the graph itself: typing a file name in
  the file browser no longer deletes the Write USD or Write FBX node (Martino).
- 16/10/2026: on branch `core/gui-work`: the Parameters pane's values dark grey
  with light, almost white text (fields, drop-downs, checkboxes, the buttons
  beside them), labels and titles as the theme has them (Martino).
- 16/10/2026: on `core/gui-work`: dark fields only where you type (text and
  number fields, through `ui.field(..)`); buttons, drop-downs and checkboxes
  back to the theme's look (Martino).
- 16/10/2026: on `core/gui-work`: dark fields are a choice, off by default:
  "Dark fields" in the colour editor (saved in `theme.json`, kept across presets
  and Reset), `DARK_FIELD_BG=1` or `0` to override it for a run. Off, the
  Parameters pane looks as before (Martino).
- 16/10/2026: on `core/materialx`: shading graphs are MaterialX graphs: a
  MaterialX operator with a graph kind of its own, of MaterialX's nodes read
  from its libraries (vendored in `crates/xms-matx`, MaterialX 1.39); the
  Material operator stays as the quick UsdPreviewSurface; compounds come after,
  at the scene-graph level (Martino).
- 16/10/2026: on `core/materialx`: the MaterialX operator: its graph inside it
  (saved as its `.mtlx` document), edited as the ICE graph is, connecting
  picking the nodes' definitions, parameters from the library, written by Write
  USD as a MaterialX network, shown in the Viewer by its surface shader
  (Martino).
- 16/10/2026: on `core/materialx`: a node with a graph inside (ICE, MaterialX)
  sits on a dark grey plate with squarer corners and an arrow, so it reads as
  one you can go into; the add menu opens with a search line; in a MaterialX
  graph wires are selected and deleted, maths are a neutral grey, the material
  dark grey, a node's colour never follows its types (Martino).
- 16/10/2026: on `core/materialx`: the plate under nodes with a graph inside
  replaced by a light grey band as wide as the selection's, the selection going
  around it; the arrow kept (Martino).
- 16/10/2026: on `core/materialx`: MaterialX read from anywhere: `.mtlx` files
  imported (node graphs laid out flat, fileprefix and includes followed, tested
  on every MaterialX example) and written; a stage's material made into a
  MaterialX operator with → MaterialX; the UsdPreviewSurface family written as
  USD has it (Martino).
- 16/10/2026: on `core/materialx`: the add menus' search, in the scene graph and
  in MaterialX graphs alike: ↓ and ↑ move a highlight through what is found,
  Enter adds it (Martino).
- 17/10/2026: ICE refactor, stage 1 (Martino, branch `core/ice-refactor`): the
  engine as a library (`src/ice/engine/`): graph, compiler, batched parallel
  executor. A graph reads only the attribute columns it uses and writes new
  columns only for the attributes it sets; values that do not vary per element
  are computed once; parameters change without compiling again.
- 17/10/2026: the geometry model and the ICE engine are crates: `crates/xms-geo`
  (`Geo`, depending on nothing) and `crates/xms-ice` (on `xms-geo` only), both
  fully optimised in development builds. The app reaches the model as
  `core::geo` and converts it with `GeoMesh`. The engine stays free of the app:
  no interface or node-editor code goes into it (Martino).
- 17/10/2026: ICE refactor, stage 2 (Martino): the ICE operator runs on the
  engine. ICE graphs end in an ICE Tree (ordered Execute ports, a context); Get
  Data and Set Data read and write attributes by name; inputs hold their own
  values; errors show on the node. The old engine is gone, and old ICE graphs
  are not converted (Martino: the old ICE is not kept). Scatter and copy to
  points come back as structural nodes.
- 17/10/2026: on `core/ice-refactor`: the ICE operator takes Primitive
  Locations; ICE ports and wires coloured by the types the last run found; nodes
  named after what they are; the ICE graph's add menu with the search and arrow
  keys of every graph; editing in an ICE graph cooks only when what it computes
  changes (Martino).
- 17/10/2026: on `core/ice-refactor`: Get Data reads across contexts (its
  Context: Auto, Point, Face, Corner, Object; Several: Average, Sum, Min, Max),
  in the engine, with the topology's maps made once per run; Get Data lists the
  attributes of the geometry coming in. Get Array Data next (Martino).
- 17/10/2026: on `core/ice-refactor`: Get Data reads what the topology gives
  under the Primitive Inspector's names (a face's `corners`, `firstCorner`, `N`,
  `area`; a corner's `ptIndex`, `faceIndex`, `localCornerIndex`), made when run;
  putting a node down that reaches nothing no longer cooks; port types and the
  Attributes list are worked out by the editor from the last run's geometry, the
  list only when opened (Martino: placing a Get Data lagged on the DeLorean).
- 17/10/2026: on `core/ice-refactor`: Set Data has a Context too (Auto, Point,
  Face, Corner, Object) and Several, writing into another context the way Get
  Data reads across; a name is held in one context; boolean attributes reach the
  primvars as 0 and 1 (Martino). What the topology gives stays derived, not
  stored: it is the topology, and a stored copy would go stale when the topology
  changes; a graph that wants it kept writes it with Set Data.
- 17/10/2026: on `core/ice-refactor`: a placed primitive keeps its primvars
  where it is drawn (`place_mesh` dropped them), so attributes ICE writes on a
  placed prim (the DeLorean's) show in the Primitive Inspector; corner values
  turn with a mirrored polygon (Martino: Set Data `foo` did not show).
- 18/10/2026: Templates moved to the bottom of the File menu, under the usual
  commands, with its categorised submenu (Simon).
- 18/10/2026: openly licensed example files: four Novasci clips (CC0) and the
  USD Working Group's teapot and mini car kit in the repository; the other 17
  clips, the carbon frame bike and the elephant (CC BY-SA 4.0) fetched on demand
  by a dialog that names the source, the licence and the size (Simon: "ask if we
  want to download it").
- 18/10/2026: the templates as the regression suite, with a baseline in
  `tests/regression/templates.json`, run by a GitHub workflow after every build
  with a report of what to fix (Simon).
- 18/10/2026: the regression suite skips the templates whose example files are
  fetched on demand when they are not there (the release build's tests ran
  without them and failed); the release workflow fetches them first, as the test
  workflow does.
- 18/10/2026: the top bar laid out so the program's name, the menus and the
  file's name read apart: what is clickable looks it (Simon: "everything is in
  the same font and looks clickable").
- 18/10/2026: handles in the Viewer for the selected Transform and Camera nodes,
  on Edit Poly's manipulator maths; clicking a primitive selects it in the Scene
  Explorer (Simon: "viewer gizmos for everything that should have one"). The
  Shapes and lift templates had their rotations written in degrees where radians
  were read: fixed.
- 18/10/2026: the Viewer draws curves and points as one instanced line mesh per
  primitive (held once however many copies), and splits any mesh or list of
  copies into buffers under 128 MB, so a big groom or mesh no longer crashes it.
  A texture larger than the GPU takes starts from its first smaller copy that
  fits.
- 18/10/2026: the Primitive Inspector opens on Properties each session and makes
  the geometry only for a geometry tab (counts from the primitives as they are
  until then); a stage's primitives keep their attributes in their geometry, the
  mesh view made lean (`to_mesh_lean`), the rows made when asked;
  `XMS_TIMINGS=1` times the steps of a load (Martino: Moana takes over a minute
  to show as boxes).
- 18/10/2026: the Viewer's box of each mesh and each point instancer is measured
  once and remembered; the remembered boxes are swept for meshes that are gone
  only when they have doubled (sweeping on every insert made Moana's first frame
  quadratic, 19 s). `XMS_TIMINGS` splits opening the stage (openusd) from
  translating it (xms-usd).
- 18/10/2026: a stage's geometry is made after its walk, once per source prim
  and on every core (Moana: 240,000 meshes), instead of prim by prim as the walk
  meets them.
- 18/10/2026: a USD stage is read in the background in two passes over one open
  stage: boxes first (each mesh, curves or points as the box of its `extent`, or
  of its points when it has none), then the whole stage, which replaces them and
  cooks everything downstream again. The program stays in use meanwhile; Write
  USD waits until it is done (Martino: "rare that within the first 2 minutes you
  need the meshes").
- 18/10/2026: the program waits while a stage's first pass (prims, properties,
  boxes) is read, as a load always did, with no panel of its own; it is in use
  again once the boxes show, the geometry following in the background (Martino).
- 18/10/2026: read Martino's commits of 18/10/2026 (USD read in two passes, lean
  meshes, buffers under 128 MB, boxes remembered); his log lines are his. Node
  graph: freeze and ghost flags on the title (ghost, not template: a template is
  a ready-made graph), middle button held on a node for its information, cook
  time per node; only the left button moves nodes (Simon: the node graph
  "Houdini-like").
- 18/10/2026: keys on any number of any operator, by its path in the saved
  parameters; the scene range on the timeline, saved with the graph; the Graph
  Editor (tangent types, break and unify, weighted handles, infinity, insert,
  copy, paste, snap); S keys the selected operator; a keyed number edited in
  Parameters or with a handle is keyed at the playhead (Simon: "animatable
  parameters... a curve editor copying Maya's").
- 18/10/2026: Local Animation (keys on the operator before it, on local frames
  from Start to End), time ranges carried through the graph (a Merge shows the
  widest), Merge Animation (first, last, middle, frame to frame, stretch,
  shrink, match rate) (Simon: "local animation... inherited through the flow").
- 19/10/2026: one set of data type colours for every graph (`type_colours`):
  float teal-green (Houdini VOPs'), integer and boolean blue, vector yellow,
  vector 4 / quaternion / rotation dark yellow, colour orange, matrix light
  purple (lighter than materials' purple), string desaturated orange-pink
  (Houdini VOPs'), material and shader purple, closures pink, execute and
  unknown dark grey (Martino).
- 19/10/2026: float and string colours taken from Houdini VOPs (picked off
  Martino's screenshot): float 85, 210, 197; string 204, 178, 153 (OpInput's).
- 19/10/2026: the ICE graph's root is ICE Execution Ports (its type), named
  ICEExectPorts, drawn dark grey as MaterialX's material, where a graph ends; a
  root named ICE Tree is renamed when read (Martino).
- 19/10/2026: one way to work with wires and selection in every graph
  (`graph_ports`): click a port with wires, then the empty canvas, to unplug it;
  box select and Shift+click in ICE and MaterialX graphs, the selection moved
  and deleted together; a wire selected and deleted in ICE graphs as in
  MaterialX's; the string colour a little more saturated, nearer Houdini's
  (Martino).
- 19/10/2026: wires unplugged or moved in one motion in every graph: dragging
  from an input picks its wire up, its end following the pointer, into another
  input or, let go of over the canvas, nowhere; Ctrl+drag from an output picks
  up all its wires, a plain drag from an output still drawing a new one, since
  an output feeds any number of inputs; a dragged wire let go of over no input
  is gone (Martino).
- 19/10/2026: in the scene graph, a wire is picked up from an input found by
  where the press was (the node's title under the socket took the drag and moved
  the node) (Martino).
- 19/10/2026: Pass Through, an organising operator: one input handed on
  unchanged; narrower, square-cornered and without an icon, so it reads as
  layout rather than as a step (Martino).
- 19/10/2026: a node's name is one word: a space typed becomes an underscore,
  and names made by the menu, templates or older files have theirs made
  underscores; scene and ICE graphs (Martino: the name is the operator's name in
  the graph).
- 19/10/2026: UDIM textures: a `<UDIM>`/`<udim>` path reads its tiles, laid out
  in one image as in UV space, the Viewer scaling each material's UVs to it;
  OpenEXR, TIFF, TGA and HDR read, float images encoded from linear light; the
  file browser collapses sequences into one entry and, with UDIM on, UDIM tiles
  into their `<UDIM>` path (`core::sequences`) (Martino).
- 19/10/2026: README, docs index, UV, USD, ops spec and vocabulary brought up to
  date with the day's work: UDIM tiles and image formats, the file browser's
  sequences, wires and selection in every graph, data type colours, one-word
  node names.
- 20/10/2026: rendering as USD has it, three operators: RenderScene Settings
  (what is rendered: the RenderSettings prim, named by the layer, and a
  RenderProduct), Render Settings (a renderer's settings from a JSON definition,
  Karma and Arnold to start, or Custom with settings named under the renderer's
  namespace, `rray:spp`; its standard AOVs ticked as RenderVars) and Render
  Variables (RenderVars row by row). Render Settings finds the RenderSettings
  prim in the scene rather than through a wire: named, else first, else a file's
  (an `over`), else made. Filtering and bit depth stay per RenderVar or the
  renderer's (Martino: "familiarity, people are used to have the renderer
  settings in render settings").
- 20/10/2026: Render Settings' Renderer is a drop-down; a Custom renderer's
  settings are written only once it has a name, the rows kept as the name is
  typed; Arnold's clamp Max Value starts at 10 (Martino).
- 20/10/2026: Render Command runs a command line on the system (husk on the
  layer the Write USD above writes, `$USD`): only when Run is pressed, never on
  cook, since cooking happens all the time; in the background with Stop ending
  everything it started, its output and progress in its panel. Named for
  rendering; a general Shell Command can come later (Martino). The image
  streamed into the Viewer comes later.
- 20/10/2026: Render Command's output in a Console tab beside its Parameters,
  black as a terminal, opened by Run; a Console pane of its own can come later
  (Martino). Every RenderVar carries `driver:parameters:aov:name`, its name in
  the image: husk reports a RenderVar without one (Martino's husk run).
- 20/10/2026: `driver:parameters:aov:name` is written as a `string`, as Houdini
  writes it: husk did not find it as a `token` (Martino's husk run).
- 20/10/2026: Render Command makes the folders the products write into before
  running (Make Output Folders, on): husk rendered but could not write into a
  `render/` that did not exist (Martino).
- 20/10/2026: Karma's AOVs taken from what Houdini 20.5 writes (Martino's
  flattened stage): the beauty is the LPE `C.*[LO]`, not raw `C`; every
  RenderVar carries its format, `multiSampled`, `clearValue` and `karma:filter`;
  P is `ray:hitP`, UV the `st` primvar. A renderer definition can give
  RenderVars these (`format`, `multiSampled`, `extras`, `var_defaults`).
- 20/10/2026: Karma's settings taken from Houdini 20.5's RenderSettings prim
  (Martino's stage): the ray limits are `karma:object:` floats, not
  `karma:global:`; convergence is `convergence_mode` (`Variance`); 128 path
  traced samples; pixel filter, bucket order, light sampling, ray bias added.
  The first husk render from Imago wrote its image (Martino).
- 20/10/2026: the Image Viewer, a pane of its own on a crate of its own
  (`xms-image`), knowing nothing of the scene, so rray can render into it later:
  every layer and channel of an EXR, exposure, gamma, the values under the
  pointer. Its top bar renders the scene the view flag shows (RenderSettings and
  camera menus, Render, Stop) through the Render Command machinery, hidden: a
  temporary layer, husk, snapshots read as they come; no Write USD or Render
  Command in the graph (Martino). The Viewer is the 3D scene; the Image Viewer,
  images (the vocabulary had one pane for both).
- 20/10/2026: the Image Viewer keeps snapshots, as Houdini's render view: Snap
  keeps the active image, a menu, slider and − + go back and forth, each renamed
  or let go; rendering again shows the active render (Martino). In `xms-image`,
  so any image source has them.
- 20/10/2026: the Active Render is last on the Image Viewer's slider, the newest
  snapshot beside it; the temporary layers and renders are deleted when Imago
  closes, and those an Imago that crashed left behind when one starts (Martino).
- 21/10/2026: status lines (found, written, failed) dark green and dark red on
  light groups, light ones on dark groups, chosen by the group's luminance, so
  they read in every theme; the Image Viewer and MaterialX parameters use the
  same (Martino: too bright to read).
- 21/10/2026: Dark fields on in the Light preset, off in Dark and ADHD; choosing
  a preset takes its setting, Reset keeps it (Martino).
- 21/10/2026: a System Commands category in the add menu, Render Command in it,
  its nodes black with green text as a 90s terminal; the Camera node mid grey,
  lighter than before (Martino).
- 21/10/2026: the Camera node's text dark, as the other nodes' (Martino).
- 21/10/2026: lights, as UsdLux has them: primitives with no geometry, a file's
  read with every value, and one Light operator with a Type (Dome, Rect, Point,
  Sphere, Disk, Cylinder, Distant), the add menu listing an entry per type, each
  the same operator set to it (Martino). Its parameters come from
  `assets/usdlux.json`, written from OpenUSD's schemas (USD has no node library
  for lights, as MaterialX has for shaders: its schemas are the definitions). A
  point light is a sphere light treated as a point, as in USD. Shapes in the
  Viewer next, then lighting.
- 21/10/2026: lights drawn in the Viewer as their shapes, in their colour: a
  dome's sphere (at most 12 m, its guide radius being a kilometre), a rect and a
  disk with the way they emit, a point's star, a sphere, a cylinder, a distant
  light's parallel arrows; picked by their lines, as cameras now are by their
  pyramid; a light's texture fields browse for the file (Martino).
- 21/10/2026: the dome drawn as a dome, half a sphere over a ground circle with
  the compass's points, 1 m across on a new Light operator; the XMS part of the
  Templates menu, Lighting & Rendering, with Martino's DeLorean render scene,
  lit by a sky made for the examples (Martino).
- 21/10/2026: the Image Viewer's command line is yours to change, in ⚙, with
  presets husk, kick and Custom and tokens ($USD, $IMAGE, $F, $SETTINGS,
  $CAMERA, $DELEGATE), an option whose token stands for nothing left out; Render
  Command gains a kick preset, and a one-frame preset turns Run Per Frame on
  (Martino).
- 21/10/2026: RenderScene Settings renamed Render Commons (RenderCommons as a
  node, like RenderSettings and RenderCommand), graphs saved with the old name
  still opening; the Image Viewer's ⚙ a floating window, its preset menu closing
  the ⚙ menu before (Martino).
- 21/10/2026: the ICE operator is named ICreationEngine (menu, node and
  parameters), and the ICE graph's root Execution Ports (node ExecutionPorts);
  their types stay `NodeType::Ice` and `IceGraphNodeType::Root`, and a root
  saved as ICEExectPorts is renamed when read (Martino).
- 21/10/2026: husk wrote its snapshots as `_part` files beside the image, which
  the Image Viewer did not read, so only the finished frame came in: the husk
  line gains `--snapshot-suffix ""`, and the viewer reads the image or its
  `_part`, whichever is newer (Martino).
- 22/10/2026: ICE step 1 toward scattering and instancing (Martino): rotations
  (a `Quat` type, made from axis and angle or Euler angles, applied to vectors;
  `quatf` attributes read as rotations), Random Value (per element, or an array
  of a count, stable for a seed), and arrays in a graph's one-value part (an
  Object graph), worked on element by element, with Array Size, Select in Array,
  Sum and Average.
- 22/10/2026: ICE step 2 toward scattering and instancing: Scatter on Surface
  (an array of locations on the polygons, by area or by a weight attribute,
  stable for a seed; in Object graphs) and Get Data at Location (any attribute
  blended at the locations, `P` and `N` included); an int meeting a float is a
  float. Every value type, rotations included, can be chosen for an input's own
  value.
- 22/10/2026: ICE step 3 toward scattering and instancing: the ICE operator's
  extra inputs are general, numbered Reference inputs, one kept free (Martino:
  not "Prototypes": other ICE tools will gather other data through them); Get
  Reference lists the paths of the primitives on one, by pattern. Arrays have
  their own colour on ports and wires; hovering a port names what flows there.
- 22/10/2026: ICE step 4: the Instancer (an Execute in Object graphs) makes
  instances of reference prims at scattered locations, up along the surface,
  turned and scaled at random; the ICE operator gives them as prims under the
  primitive, one per prototype prim, drawn at every instance (sharing its
  geometry). Get Reference lists prims by rows as Primitive Locations do, picked
  from the reference input's hierarchy (Martino). The operator's first input is
  called Scene.
- 22/10/2026: ICE instancing as USD has it (Martino): Scatter on Surface gives
  Positions, Normals and Surface Samples (a surface sample, not a USD type, read
  by Get Data at Samples; "location" is Imago's word for a prim path); Random
  Orientation makes the orientations, up along the normals and turned at random;
  the Instancer's inputs are a PointInstancer's attributes (positions,
  prototypes, proto indices, orientations, scales) and its Path is chosen,
  beside the primitive when relative (USD has no prims under a mesh); it makes a
  point instancer as a file's is kept (a points prim, its prototypes under it in
  Prototypes), which Write USD writes as a `PointInstancer`. Scattering is made
  in parallel. Per-face scattering waits.
- 22/10/2026: Concatenate Arrays rather than Add joining arrays (Add stays
  element by element: positions plus offsets must not silently become a longer
  array); Random Value and Random Orientation take a Seed input, unwired the
  element's own number, so they work per point and per face as well as in Object
  graphs; `ptIndex` per point and `faceIndex` per face are read like any
  attribute (Martino).
- 22/10/2026: the Viewer's draw modes, as USD's `model:drawMode` has them
  (geometry, bounding box, origin): authored (Set Attribute, an ICE Instancer's
  Draw Mode on its prototypes) or chosen for the Viewer alone with a right-click
  in the Scene Explorer; a triangle budget of 20 million a frame, past which the
  heaviest are drawn as their boxes, one draw for every copy, and the Viewer
  says so. Instances are not prims: a point instancer's row gives their count
  and, opened, lists them, built only then; an instance is picked and outlined
  by its path, `/forest/trees[12]`. The Scene Explorer lists prims made in Imago
  as the tree of their paths (a point instancer was listed twice, once as a
  group of its prototypes) (Martino).
- 22/10/2026: Get Array Data: a list per element (a face's ptIndices, its
  points' P, a point's faceIndices), worked on item by item by maths and made
  one by the array nodes, held as offsets and items in a batch, so graphs
  without lists pay nothing; in an Object graph, every value as the graph's
  array. A Count takes an array's length (Scatter's positions into Random
  Value's Count), rather than Random Orientation getting its Positions back: an
  input that is ignored in every context but one would mislead. Geometry nodes
  (Scatter on Surface, the Instancer) orange (Martino).
- 22/10/2026: the Instancer's path is its Primitive Location, as every
  operator's is, `/root/instancer` to start with; the node shows the instancer's
  name, not the whole path; Geometry nodes a darker, quieter orange (Martino).
- 22/10/2026: ICE's value nodes (constants, maths, random, arrays) take
  MaterialX's cyan-green, so one kind of node has one colour in both graphs;
  Compose builds vectors and rotations from their parts, one node with a Makes
  menu rather than a node per shape (Martino).
- 22/10/2026: Decompose beside Compose, one node each with a menu of shapes,
  rather than a node per shape (Houdini's floattovec, vectofloat…) or one
  Convert doing both ways (its ports would change at both ends); Rotation to
  Axis and Angle among them. A node can have several outputs in general: lowered
  once, every output kept (Martino).
- 22/10/2026: the ICE: instancing template, Martino's: cubes, spheres and the
  DeLorean scattered on a grid with every new node (Scatter's three outputs,
  Random Orientation, a Count from an array, Concatenate Arrays, the Instancer);
  Compose before Decompose in the menu (Martino).
- 22/10/2026: the triangle budget counts curves and points too, by the line
  segments they are drawn with (a groom costs as a heavy mesh does); a made
  instancer's Prototypes start closed in the Scene Explorer (Martino).
- 22/10/2026: graph files keep every ICE node's graph (a `trees` list beside the
  nodes, the shape copy and paste already used); a file from before opens with
  empty ICE graphs, as it did. A change inside an ICE graph now counts as
  unsaved. The format stays JSON: readable, diffable, and versioned by serde's
  defaults (Martino).
- 22/10/2026: a point instancer's prototype drawn as a box (or origin) is one
  box per instance, around all its prims, not one per prim; the budget boxes a
  prototype's prims together (Martino).
- 23/10/2026: USD stages are read as authored, as USD composes them and every
  renderer reads them: no unit or up-axis conversion by default (Martino:
  Solaris, Gaffer and Katana do not convert either; converting made Imago show
  what Karma did not). Load USD has a **Y-up metres** option, off by default;
  turning it on or off reads the stage again; the conversion stays in the
  placement, and Write USD carries it over as before.
- 23/10/2026: scene-graph ports are named for what passes through them: every
  operator that makes or works on a scene (shapes, Load USD, Prune, Pick,
  Unpack, Set Attribute, Transform, Merge, Edit Poly, the UV operators,
  ICreationEngine, Write USD) takes a **Scene** and gives a **Scene**, as the
  lights, render and Material Binding operators already did. FBX, clip and mocap
  operators keep their names (Martino).
- 23/10/2026: variables (Martino): `$` for both kinds, an operator's own first
  (`$OPNAME`, `$USD`…), then the graph's (`$GNAME` the graph's name, `$GDIR` its
  folder, `$JOB`, the frames), then the environment; one expander (`core::vars`)
  for paths and command lines. Text passed on to a renderer (Render Settings'
  Output Image) is never expanded by Imago. Scene data per prim (`@name`…) and
  variables in ICE graphs come later. Graphs are saved as `.xms`; `.json` graphs
  still open.
- 23/10/2026: File > Variables: the graph's own variables and `$JOB`, saved in
  its `.xms` and in the history as any change; a value can hold variables (read
  up to eight deep, so one naming itself stops), after the built-ins and before
  the environment. Variables work in FBX, texture and MaterialX file paths too,
  put in when read and when written to USD (renderers read `$JOB` as it is).
  Typing `$` in a field lists what it can take, with their values. ICE reads
  none yet (Martino).
- 23/10/2026: `$OPNAME` works wherever an operator's text is read (while it
  cooks, while its panel is drawn, while what it writes is written), not only in
  a Render Command's line. Variables also go into every Primitive Location, Set
  Attribute's names and text, the render operators' text (Output Image keeps
  `$F`, `$F4`, `$T` for the renderer) and a Render Command's folder and
  environment. File > Variables is one table, Variable, Result, Description, the
  graph's own then the built-in ones; a variable of the graph's has a
  description (Martino). `$JOB`'s row sits with the graph's own, above +
  Variable, since it is typed there (Martino).
- 23/10/2026: ICE spatial queries (Martino): Closest Point on Surface (Geometry
  from Get Reference, an Origin, a Radius; Surface Samples and Distance out) on
  a reference input's meshes, taken from the world into the space of the
  primitive the graph runs on; Get Data at Samples reads a reference mesh's
  attributes there, moved by their role; Get Array Data at Samples gives the
  lists of each sample's face. The BVH is rray's binned-SAH builder with a point
  query, in `xms-ice`'s `spatial`; built once per run, on first use. A kd-tree
  waits for closest points on points.
- 23/10/2026: Get Data and Get Array Data take a Samples input: unwired they
  read per element as before, wired they read at those samples (the engine's Get
  Data at Samples and Get Array Data at Samples, kept as its own ops); their
  Context picks which elements at the sample. One node to learn per kind of read
  (Martino). Graphs saved with the separate nodes open as these. Copy and paste
  works in ICE graphs, and Cmd+V works at all: egui gives it as a Paste event,
  not a V key.
- 23/10/2026: ICE matrices and frames (Martino): a Matrix type (4×4, USD's
  `matrix4d`, axes and origin as its columns) with Compose and Decompose Matrix,
  Multiply, Invert and Transpose Matrix, Transform Point and Transform Vector,
  read and written as attributes; Distance between positions; `triP` and `bary`
  read at any surface sample. Separate nodes first, to show a binding deformer
  can be built by hand; a Surface Frame operator can come later.
- 23/10/2026: attribute transfer without a node of its own (Martino): Get Data
  and Get Array Data take a Geometry input beside Samples; samples and Geometry
  read the samples' faces and weights on that prim (rest samples on the animated
  mesh), Geometry alone reads its attribute element by element (the same
  topology, checked). The BVH of a surface is made only when it is searched, so
  reading from a prim costs no tree.
- 23/10/2026: matrix ports and wires take the materials' purple (the light
  purple was hard to see on the grey); ICE arrays take the closures'
  pink-magenta (no ICE graph carries a closure; silver read as a selected wire),
  so they no longer read as matrices (Martino).
- 23/10/2026: two ICE templates show the spatial nodes (Martino): a shrink-wrap
  (Closest Point on Surface onto a squashed sphere) and a binding deformer built
  node by node (a frame from each sample's triangle on a rest grid, the same
  frame on a waving copy), so the network can be read.
- 25/10/2026: variables in two kinds, told apart by how they are written
  (Martino): `$NAME` built in, the same for every operator (`$GNAME`, `$GDIR`,
  `$JOB`, `$OPNAME`, the frames, the graph's own from File > Variables, the
  environment), and `{name}` an operator's own, lower case (Render Command's
  `{usd}`, the Image Viewer's `{image}`, Write FBX's `{file}`, as Write FBX
  already wrote them). One expander for both; `{x}` that is no operator's is
  left alone (JSON, `find -exec {}`); `$USD` and the like from older graphs
  still read. Typing `{` in an operator's line lists its own, `$` the built-ins.
- 25/10/2026: `{name}` comes down the wires (Martino): an operator publishes its
  variables on its output (Write USD `{usd}`, Render Commons `{settings}` and
  `{camera}`, Render Settings `{renderer}` and `{delegate}`, Camera `{camera}`,
  and **Set Variable**, rows of its own), and every operator below reads them;
  the nearest wins, the first input first; read from parameters, never by
  cooking. A Render Command's `{usd}` is what comes down, not a search for the
  Write USD above. The other direction, context variables set below that change
  how what is above cooks (Katana's graph state, Gaffer's context: shots,
  variants, wedges, a time warp), is wanted for multi-shot lighting and comes
  later; `$NAME` is where it would fit.
- 25/10/2026: what comes down the wires is shown in a **Graph Variables** tab
  every operator has, beside Parameters and Prims Location, not in a group under
  its parameters: the same place on every node, empty when nothing comes
  (Martino).
- 25/10/2026: the Parameters pane's tabs are drawn as index-card tabs
  (`form::tabs`), old-school bevel and all, the open one raised over the others
  and joined to its page, blue along its top: they read as tabs, not buttons.
  Only those tabs; the panes' own tabs and the rest of the interface stay as
  they are (Martino).
- 25/10/2026: by default the Parameters pane's tabs look like the panes' tabs,
  from the same style (`theme::dock_style`), for one look across the interface,
  but each as wide as its title, short as 1995's, not sharing the width
  (Martino); the index-card tabs are the colour editor's **1995 tabs** switch,
  off by default, a switch like Dark fields: not a colour, kept by Reset and by
  choosing a preset (Martino).
- 26/10/2026: rules for code and comments in `LLM_instructions.md`:
  documentation required, files ordered by importance, no divider comments,
  comments describe the code as it stands, no planning stages in code,
  `TODO(perf)` and `TODO(rayon)` for work left for later, rustfmt at 120 columns
  (`rustfmt.toml`) and prose wrapped at 80 (Martino).
- 26/10/2026: on `core/code-refactor`: the code formatted by rustfmt (120
  columns, `rustfmt.toml`), which the GitHub workflow now checks; Markdown and
  doc comments wrapped at 80 columns; divider comments made plain comments
  (Martino).
- 26/10/2026: lights are made at `/lights/$OPNAME` by default, named after their
  operator whatever their type; the Graph Editor is the Curve Editor, as "graph"
  is the scene graph or an ICE graph (Martino).
- 26/10/2026: the view flag's eye drawn larger, filling its square, in one
  saturated blue in every theme so it stands out on the title; the empty circle
  unchanged (Martino).
- 26/10/2026: the Linux release is linked against glibc 2.28 with cargo-zigbuild, so it runs on Rocky Linux 8 and RHEL 8 (Simon); the build fails if it needs a newer glibc. One patch per reply, everything not yet on main folded into it (Simon).
- 27/10/2026: layouts (Martino): Window > Layout holds the three Imago comes with, named by their files (xms_main_layout, xms_2split_layout, xms_4split_layout, in `assets/layouts`), and Save current as default. Imago always opens in the default layout (the one saved as default, else xms_main_layout), its tabs in front as saved, and File > New goes back to it: the layout and the tabs in front when Imago closed are not kept, only the lock. Opening a graph leaves the layout as it is; choosing a layout keeps the lock.
- 27/10/2026: compounds (Martino, `docs/compounds.md`): one system for the scene graph and ICE graphs, a definition's context saying which; definitions are `.icd` files found in a library (`$JOB/compounds`, the user's, `XMS_COMPOUNDS`, then the shipped ones), the first of a name winning; instances locked by default. Promotion and references are one link, kept on the target operator beside its keys and applied where keys are, so a link adds nothing to the history. A missing definition keeps its instance, ports and values, drawn as missing. Inside a compound `$OPNAME` stays each operator's own; the instance gives `{instance}`. Shipped compounds are files beside the program, as Houdini's digital assets and Gaffer's resources are, so they can be read and copied into a project; renderer definitions and layouts stay built in. The word is **Promote**; reading across ICE contexts is **Resample** (was Several), and `reduce` in saved ICE graphs still reads.
- 27/10/2026: scene compound instances (Martino, `docs/compounds.md`): Make Compound packs a selection into an editable Compound operator, the crossing wires its ports (a Compound Input and Compound Output operator inside for each). Going inside puts the instance's graph in the program's place, the outer graph, its ICE graphs and history set aside, so every pane works on the inside as on any graph, and undo inside is the inside's; leaving an editable instance keeps the graph as its definition and is one step outside. A locked inside is read-only: a change is put back. An instance cooks a copy of its definition's graph sharing the outer cook cache, so equal instances cook once. Saving, opening or closing goes back out first.
- 27/10/2026: compounds (Martino): right-click and Tab open the add menu over operators too (a right-clicked operator is selected); Make Compound is an action among Organise's operators, found by search; inside a locked compound the graph is at half strength; Revert to Latest Definition drops an instance's own copy for the library's. References and promotion (step 3): a reference is kept on the operator that follows, beside its keys, and applied where keys are, so nothing is written to the graph and the cook key follows the source; typing over it makes the number its own. Promote is on the Keys list's right-click menu until every row knows its path; promotions made inside are the definition's when an editable compound is left.
- 27/10/2026: Tab opens the add menu again (egui's own Tab focus is let go); a locked compound's graph has a dark layer over it with a line saying so. Every number's row in the parameters has the references and Promote menu (Martino): rather than every row being told its path, a right-clicked row's number becomes a probe value while the parameters are drawn, found by path in the operator's parameters and put back before anything cooks, so every row drawn by the form's number widgets has it, old and new.
- 27/10/2026: every number field and slider of an operator's parameters goes through `form::number` and `form::slider`, so each has the references and Promote menu; a row showing its number another way (Transform's rotation in degrees) is found by what its probe changed, and a right-click never moves a slider. Make Compound, and the library's compounds, are found by the add menu's search like the operators, ↓, ↑ and Enter included (Martino).
- 27/10/2026: references stay joined (Martino): a value typed, dragged or moved with a handle over a number that follows goes to the number at the end of its chain (keyed there when that one is keyed), so both change and the reference stays; Remove Reference is the only way to take it away. Loops are refused number by number, so two numbers of one operator can follow each other one way. A reference reads the number at the end of its chain once (it used to work out its source's whole parameters, references and all, which grew exponentially with references on one operator and stalled the program). A probed row is always put back, found or not. Numbers that follow are drawn on desaturated orange, in their rows and in the Keys list: an operator with references has its rows found by the same probe, one a quiet frame, kept until it or its references change.
- 27/10/2026: a reference between two numbers of one operator goes both ways (Martino): editing the number followed was put back, since what the operator showed was worked out with the edit already in it, so the number following it looked changed too and sent the old value back. What was shown is now worked out with the operator's own parameters in place.
- 27/10/2026: right-clicking Merge's Inputs stalled the program (Martino): the probe value standing in for the number set off what a change to it does, and the Merge made 7,777,777 inputs before the value was put back. A probed row's change sets nothing off now (`form::probe_put`).
- 27/10/2026: typed values take effect on Enter or on leaving the field, not as they are typed (Martino), as in Houdini, Maya, Katana and Nuke: a value cooks once and is one undo step, and a half-typed number never reaches what follows it (references, promoted parameters). Number fields and sliders' boxes use egui's `update_while_editing(false)`; text fields go through `form::typed`, which keeps the text being typed aside until then. Dragging and sliding stay live, and search lines follow each letter. The Parameters pane's fields are salted by the operator shown, so a value typed when another operator is selected is not put in its field.
- 27/10/2026: ICE compounds (Martino, compounds step 5): Make Compound in an ICE graph packs nodes into a Compound node, its ports Compound Input and Compound Output nodes inside; an ICE compound's input ports hold values as any ICE input does, which is what it offers to set (Softimage's exposed ports), rather than promoted parameters. The engine never sees a compound: each is flattened into the graph it is in before it runs, compounds inside compounds first, a definition inside itself refused. Going inside keeps the outer graph with the inside, and what runs, saves and hashes is the outer graph with the inside folded back in, so edits inside show at once and nothing is lost if the graph is saved while inside. The Parameter node is a value its ICE operator sets by name (`NodeType::Ice::params`), so a scene compound can promote it like any number.
- 27/10/2026: the Ramp parameter (compounds step 6) waits until something needs it (Martino); ICE compounds were finished first. Inside an editable ICE compound, Promote Input on a node's right-click menu makes an input a port. A graph that breaks keeps the way to the node that broke (`IceGraph::broke`: the compound, then the node inside), so the compound is ringed outside and the node inside. Each ICE operator keeps a value for every Parameter node of its graph (`keep_params`, when the graphs change), so they can be promoted and referenced as soon as they exist.
- 27/10/2026: ICE and compounds, smoothed (Martino): Promote Input is on an ICE node's right-click menu and on an input's rows in its parameters, greyed out with how to get there outside an editable compound. Scene compounds (and their Compound Input and Output) are the Dark theme's node grey in every theme (`theme::raised_in`). A compound's definition Name takes variables when entered, `$OPNAME` its own name. The ICE and MaterialX canvases follow the theme (`theme::canvas`): light grey in Light, as before, the scene graph's dark in the dark themes, their fine grid kept.
- 27/10/2026: promotion everywhere one can go inside (Martino): in an ICE graph, Promote Input makes a port inside an ICE compound and, at the top of the ICE operator's graph, a parameter of the operator (a Parameter node wired in), which the scene graph can then promote or reference. Inside a scene compound the promoted numbers are drawn orange, as references are: they follow the compound's parameter. A promoted value reaches an inner compound's promoted parameter even when the inner instance has saved no value for it (`compounds::put` makes a missing key of a map), so promotion works however deep. Inside a locked scene compound its ICE graphs are locked too: the inside is compared with how it was entered every frame, ICE graphs included, and the ICE canvas is darkened with Promote Input greyed out.
- 27/10/2026: every setting promotable (Martino): text rows are probed as number rows are (`form::PROBE_TEXT`), so paths and names get the right-click menu and promote into scene compounds. An ICE node's settings (a seed, an Instancer's Primitive Location, a name) promote to the graph's `parameters`: the ICE operator's at the top of its graph, the compound's inside one, set on each instance; their values are put in the settings before the graph runs, so a promoted setting follows its parameter as a reference does, drawn orange. A promoted seed replaces the node's seed rather than multiplying it: a seed is hashed, so any other seed is already another look, and a product would be 0 for the default seed and collide (2 × 3 = 3 × 2); nodes that should differ each get a seed of their own. Switches and lists wait.
- 29/10/2026: promotion fixes (Martino): an ICE node's Seed (and Get Reference's Input, and Integer and 4D values) went through a plain number field the right-click probe did not see; every one goes through `form::number` now. A text row probed is found by the probe text anywhere in what the row makes of it (a location makes it a path), and its menu carries its text, so a text value an operator keeps only once set (an ICE operator's promoted Primitive Location, a compound's promoted value) promotes as text, its default the text shown, rather than as a number.
- 29/10/2026: promotion made solid (Martino): a probed row puts the whole operator back (its name and Prims Location too), not only its parameters, so a row of the operator's own that is not a parameter can never keep the probe (an ICE operator was renamed `xmsprobe7777777` by finding its rows, and its promotion, made by that name, then pointed at nothing). A node's name, a port's, a Parameter node's are never probed. Promotions inside a compound follow the operator when it is renamed, as an ICE graph's do. An operator's own parameter (an ICE operator's, a compound's) is promoted under its own name.
- 29/10/2026: lists, groups, switches and choices promoted (Martino): a row of a list of text (Primitive Locations, Get Reference's paths) promotes the whole list, a parameter of its own type (`ParameterType::List`), and a scene operator's Prims Location tab promotes whole (`compounds::LOCATIONS`): a location list is one thing to set, not rows to link one by one. Switches and choices are probed as numbers and text are, found by what changed; a choice keeps its options (`ParameterType::Choice`, `Parameter::choices`). A group's title right-clicked has Promote Group and Remove Group Promotion: every row of the group is found, then each is promoted on its own, into a group of the same name, so a group is a batch of ordinary promotions and nothing new to keep in step.
- 29/10/2026: Promote Group fixed (Martino): while a group's rows are found, each operator is put back after every probe as a right-click's is (`form::seeking`), so a found text row no longer kept the probe text and a number its probe-time value; an ICE operator's parameter it keeps only once set promotes with the parameter's default and options (`keys_ui::kept_default`), so a choice at its default promotes too. A list's add button is probed as one of its rows (`form::probe_list`), so an empty Primitive Locations list is found and promotes whole.
- 29/10/2026: one way to promote (Martino): a row promoted on its own goes in a group named after the group it is in (`form::row_group`), as Promote Group puts it, in ICE and in scene compounds, so promoting row by row or by group ends the same. A switch or choice of an ICE operator kept only once set is found by its key appearing (`changed_at` compares maps of other keys), so Promote Group takes it too.
- 29/10/2026: an ICE operator's choice promoted with its group (Martino): an ICE operator's values map is left out of its parameters while empty (every value at the graph's default), so a choice probed there was found as the whole map; a key on one side alone is now followed down to the value in it.
- 29/10/2026: spare parameters (Martino): any operator can be given parameters of its own (+ Spare Parameter), to be referenced and promoted. They are the promoted parameters' kind (`compounds::Parameter`, a value kept only once it is not the default) on the operator, found by `spare/<name>` wherever a parameter's path is read or set, so references, promotion and probing take them with no system of their own. And a rule for every window and row: where there are a few set options to pick from, they are a drop-down (or side-by-side buttons), never typed.
- 29/10/2026: popups where you are (Martino): a popup window opens just left of the pointer, its top right corner there, on the frame it opens (`menus::at_pointer`), not in the window's corner; the dialogs that stop to ask and the file browser stay in the middle, as nothing is pointed at for them. Spare parameters gain Dropdown, a choice always shown as a drop-down.
- 29/10/2026: ICE nodes named apart (Martino): a node added to an ICE graph takes `name2`, `name3`… when its name is taken, as its settings are promoted by name; two Get Reference nodes of one name were why their Primitive Locations would not promote (refused, and Promote Group said nothing). A node of a graph from before that shares its name is renamed when one of its settings is promoted.
- 29/10/2026: references of every kind (Martino): a reference follows any value of its own kind (`links::same_kind`), not only a number: text, switches, choices, vectors, text lists, the Prims Location rows, spare parameters. It is applied by putting the source's value at the target's path (`compounds::put`, as promotion does), one link at a time and kept only when the operator can still hold it, so a choice never takes text that is none of its options. Values kept beside an operator's parameters (spare parameters, the Prims Location tab) are set from their source once a frame, both ways, as the parameters' are when edited.
- 29/10/2026: time samples (Martino): a stage is read once with every time sample (`xms_usd::SceneOptions::all_samples`), and shown at any frame by making the stage at that time code from its translation (`usd_stage::Timed::at`), its still geometry shared; a time code is a frame. Load USD cooks again at each frame only when its stage changes over time. Write USD writes a range: each frame cooked and written as a layer of its own, then the frames put together, a value the same at every frame written once and the others as `timeSamples`. A prim edited at any frame is written at every frame, so what the file animates is never seen through in between. Override layers stay the way a scene is handed on: a renderer reads the references, sublayers and samples.
- 29/10/2026: Alembic, read by our own crate (Martino): `xms-alembic` reads `.abc` files in pure Rust, depending on nothing, written from the Alembic library's source (with `ogawa-rs` as a second reference, not a dependency). It knows Alembic only (objects, properties, samples, the AbcGeom schemas, values as written); turning that into USD is `xms-usd`'s, as an `openusd` layer format in Imago's fork of `openusd`, so an `.abc` opens, sublayers and references as USD has it, as `usdAbc` makes it in USD. It is tested on files other programs wrote (OpenUSD's `usdAbc` test files).
- 29/10/2026: Imago's fork of openusd (Martino): `xms-usd` uses `MartinoMadeddu/openusd`, branch `xms`, which is openusd 0.8.0 with one change: a program can register file formats beyond usda, usdc and usdz (`sdf::LayerRegistry::register_format`), looked up after the built-in ones, as C++ registers `SdfFileFormat` plugins. It is kept small so it can be offered upstream.
- 29/10/2026: openusd 0.8 (Martino): `xms-usd` moved from openusd 0.7 to 0.8, where values are `vt::Value` (was `sdf::Value`), matrices `gf::Mat4d`, and an attribute's samples in a range `time_samples_in`; nothing Imago does with USD changed.
- 29/10/2026: Alembic files open as USD (Martino): `xms-usd`'s `alembic` module is an `openusd` layer format, registered before a stage opens, that turns what `xms-alembic` reads into a layer as `usdAbc` does (a transform and its one shape one prim, instance sources as instanceable root `over`s that their instances reference, seconds as time codes at the file's frame rate), so Load USD opens an `.abc` and a `.usda` sublayers or references one as any layer. It is checked against `usdAbc`'s own test baselines. The translation skips a root `over` no layer defines, as USD's traversal does.
- 29/10/2026: A template on Alembic caches (Martino): "ICE: binding deformer on Alembic" binds 1,000 spheres (266,000 points) to a pig's head at rest and carries them with its animation, three `.abc` files from Houdini in `examples/alembic`, so a real cache is part of what the templates' tests run. Its Bind graph is the binding deformer's, made by one function for both templates (`bind_subnet`), its reference paths given.
- 29/10/2026: Closest Point on Surface searches curves (Martino): a reference input's curves are searched as their segments, a sample on one being its two points and their weights and its face the curve, so everything that reads samples reads curves too. Hair is carried by its guides with nodes ICE already had: each hair's root stored per curve, the guide nearest it found once for the whole hair (each point bound to its own nearest guide would kink the hairs that cross from one guide to another, a third of them in Martino's groom), and point k carried by the guide's point k, moved and turned with it ("ICE: hair carried by guides on Alembic"). Checked here against a direct computation on the groom's caches.
- 30/10/2026: A place on a surface is a Polygon and a Param UV, as in Houdini (Martino), named in Imago's words: not Houdini's primitive, since in Imago a primitive is a prim, and Polygon rather than Face, which is to become Polygon too: Closest Point on Surface and Scatter on Surface give each place as a Polygon (a face's or a curve's number, across the Geometry's prims in order) and its Param UV by Houdini's rules (barycentric on a triangle, bilinear on a quad, a fan around the middle of a larger polygon, by segment on a curve), and Get Data and Get Array Data read at a Polygon and Param UV wired in. One search for polygons and curves, one kind of place, no type of its own: an int and a 2D vector, so a binding is stored as attributes once (Capture) and read every frame without searching (Deform), Houdini's capture and deform. `triP` and `bary` are now the corners a place is made from, however many (three, four, n, two). `curveu` is made from the topology on curves (by length). Older graphs open with their Samples wires turned into Polygon and Param UV wires.
- 30/10/2026: An ICE operator's result is kept as any operator's, its graph part of its key (the graph's own content and the compounds in it), so a capture on rest meshes cooks once and is not frozen by hand; a freeze node at the end of an ICE graph was not added: it would be a second way to keep a result, and one that goes stale when the rest mesh changes. A graph run with another key than the one known keeps nothing, so an edit is never hidden by an older result. (Martino)
- 30/10/2026: The binding templates are three, named for what they do (Martino): Bind simple point deformer (the spheres on the pig's head; the hand-built one on a waving grid is gone, its explanation moved here), Bind simple hair deform by guides, and Bind rigid hair deform by skin, done per curve wherever the value is the same for every point of a hair (Martino): RootBind stores, once, the place nearest the hair's root on the head at rest and the inverse of the frame there (`bindInverse`); Carry, every frame, makes the curve's move from rest as one matrix (the frame on the animated head by `bindInverse`, `carry`); Deform puts each point through its curve's `carry`. No per-point capture and no `bindLocal`: a hair's points share their root's frame, so building it per point did the same work thirteen times. (Martino)
- 30/10/2026: Rigging, first step (Simon): a regeneratable rig, as mGear's: guide locators per component placed on the mesh, the joints built from them, the weights made from the joints, each a step of its own (Rig Guide, Build Skeleton, Hard Bind, Envelope, Range of Motion, Delta Mush, Bake Weights), so changing a guide builds everything after it again. The deform rig comes first; the guides keep what a control rig will need (each locator's role, the poles, the heel, the ends, the limits), so one can be built on them later without placing anything again. Autofit is on by default and every locator can be moved after it. Choosing a target (Unreal, HumanIK, Maya) sets the names, axes, rotation order and root joint, and each of those can then be changed on its own. The Maya target follows mGear's naming rule but is called Maya: it is the target, not the tool. Every joint has a canonical frame (X to the child, Y to the pole) in which its limits and the range of motion are written, so they hold on any target. Joints have realistic limits, which can be turned off. The weights go hard bind (0 or 1, grown along the surface, not through space), envelopes (where regions meet, moved by hand), a range of motion from the limits (each joint alone, then whole-body poses), a delta mush of the hard skin over it, and smooth weights baked from that mush, the technique Simon asked for. Human components (spine, neck and head, arm, hand, leg) and a Full Human compound first; mechanical and animal components follow.
- 30/10/2026: Rigging, machines and animals (Simon): nine more components (animal leg, chain, body, hinge, rotor, piston, wheel, gear, tread) and thirteen templates in all, one for every kind of rig discussed and a few more (a tractor, a robot arm, a tentacle), the DeLorean among them as the car. A machine is rigged as a human is, guides then a skeleton then a range of motion, but its pieces are rigid: Rigid Bind gives each primitive whole to a joint and Rigid Skin moves it by its placement, so a production model keeps its geometry, materials and textures and costs one matrix per piece a frame. Machine parts are fitted to the primitives they name, by their bounds, rather than autofitted from a body. Mechanical relations (a wheel's spin over its radius, a meshing gear's ratio, a tread's links round their loop) are the range of motion's, written once and shared by every machine; driving them on any clip is a control rig's work, left for later. Rig Proxy gives a skeleton without a mesh shapes to be seen on, so a rig can be tried before there is a model. A wheel's steering is the one right-side motion that is not mirrored: both wheels turn the same way.
- 02/11/2026: Intrinsics are one list, named `intrinsic:…` (Martino): what a primitive has from its topology and points, read only, kept in `xms_geo::intrinsics` with its context, type, the prims that have it and what it is, so ICE, the Primitive Inspector and the docs read the same names and the same values. The prefix keeps an intrinsic from ever being taken for a stored attribute, or hidden by one; Set Data refuses it, and USD never gets one written. Imago's names stay its own (camelCase, Point, Face, Corner, Object), USD's only where USD is read or written. The Object has intrinsics too (counts, bounds, transform; its type and path in the Inspector until ICE reads tokens); curves have their length. Graphs saved before read the old names as the new ones. (Martino)
- 02/11/2026: The Primitive Inspector shows the intrinsics from the same list ICE reads, by the same names (Martino): stored attributes first, then `intrinsic:…` with their headings coloured apart, and a Show dropdown for All, Stored or Intrinsics. Its tabs are Imago's contexts, USD's interpolations only in their tooltips. A curve's control points are its corners here too, as ICE counts them; the Object tab has the path, type, counts, bounds and transform of each primitive. (Martino)
- 02/11/2026: Edit Primitive edits the prims already in the scene as what they are (Martino): one operator, its Type set from the first prim named, its form that type's (the Camera's and Light's as their operators have them, the Xform section on every type) with the prim's values. Only a value changed is an override, applied, keyed and written; the rest follows the prim, so the file's changes and animation still come through. Per-parameter override states belong to Edit Primitive alone, not to every operator as in Solaris: the other operators' parameters are simply their values. Materials stay with Material Binding. (Martino)
- 02/11/2026: Edit Primitive is one key away (Martino): Enter over the Scene Explorer's selection or a selected Properties row, or right-click Edit Selected, adds one naming those prims after the viewed operator, viewed and selected; one that overrides nothing yet is reused rather than stacked. (Martino)
- 02/11/2026: Edit Primitive has the Viewer's handles, on its first prim, in that prim's parents' space, a drag overriding only the part dragged; and a group of a file it moves is written as the group's own transform (`Opinions::transform` in the stage tree), the prims below keeping theirs, so the file's hierarchy is what the layer edits. (Martino)
- 02/11/2026: A prim selected in the Viewer is selected in the Scene Explorer without opening its parents (Martino): the rows above a selected prim are marked in a lighter grey, so where it is shows without the tree being unfolded. (Martino)
- 03/11/2026: The Scene Explorer is the scene's one tree (Martino): prims of several stages, or of a stage and Imago, that share a path are one row, what each has below it under it, as USD composes them; not one tree per loader. (Martino)
- 03/11/2026: Which RenderSettings is rendered is decided in one place (Martino): Render Commons' Primitive Location, a new prim or one of a file's (then written as an over with its values, and named); without a Render Commons, the one the loaded file names, which Write USD names again in its layer. Render Settings and Render Variables follow it, with no location of their own. Keeping a file's settings and changing a few is Edit Primitive's, not a mode of Render Commons: per-parameter overrides stay Edit Primitive's alone. The Scene Explorer marks the one rendered. (Martino)
- 03/11/2026: Edit Primitive has a RenderSettings type (Martino): Render Commons' values by their USD names, a file's prim showing what it authors, written as an over of the overrides alone. Keeping a stage's render settings and changing a few is done there, not by a mode of Render Commons. (Martino)
- 03/11/2026: Reparent moves prims under another as USD has it written (Martino): a file's prim is a reference to it at its new path, deactivated at its old one, so the file stays as it is and what comes after sees the new paths; a prim Imago made is written whole there. Keep World Position is on by default. (Martino)
- 03/11/2026: Keying with S is a tap of S alone (Martino): S held with Cmd or Ctrl, before or after it, is saving, and a mouse button down while S is held is navigating; neither keys. (Martino)
- 03/11/2026: Edit Primitive's Curves type has the curves' Type, Basis and Wrap, by USD's tokens (Martino): what the Viewer draws and Write USD writes follow them. (Martino)
- 03/11/2026: The Primitive Inspector lists what a prim is as it is now (Martino): a camera's lens, a light's values and curves' type, basis and wrap once each, from the Edit Primitive overriding them when one does, not as the file authored them. (Martino)
- 03/11/2026: XMS_CORE_OPS_SPEC (v0.5) and ARCHITECTURE brought up to date with compounds, time samples, Alembic, intrinsics, Edit Primitive, Reparent, the Scene Explorer's one tree and the RenderSettings rendered (Martino)
- 03/11/2026: VOCABULARY lists each concept, its name and why, without the names it replaced (Martino)
- 04/11/2026: Colour is managed by OpenColorIO, through the pure-Rust `ocio` crate (Martino): `$OCIO`'s config when it names one, else Imago's own, built in, so nothing needs setting up. Imago's is a part of the ACES CG config, with Un-tone-mapped first so the Viewer looks as it did until ACES is chosen. The scene stays in USD's default colour space, linear Rec.709; the Viewer runs OpenColorIO's own shader for the view on the GPU, the Image Viewer the same transform on the CPU from the image's own space. (Martino)
- 04/11/2026: Colour is shown with two menus, View then Display, as Houdini, Gaffer and Nuke have them (Martino). ACEScg is Imago's working and rendering space: renders are read as ACEScg; the scene's colours stay as USD authors them (linear Rec.709) and are turned into ACEScg on the way to the display, not taken as ACEScg. ACES 1.0 - SDR Video is the default view, sRGB the default display (Rec.1886 and Display P3 offered). (Martino)
- 04/11/2026: Imago's settings have a home, File > Settings, one window with a page per part of the program (Martino). The Viewer's colour (View, Display) is its first page, so the Viewer's top bar stays clear; the Image Viewer keeps its View and Display in its top bar, as image viewers do, with ACES 1.0 SDR on Rec.1886 its default. (Martino)
- 04/11/2026: The Viewer finds each prim's draw, and each draw's GPU mesh, by key rather than by searching the list (Martino): a stage of thousands of prims no longer costs the square of their number every frame it plays. (Martino)
- 04/11/2026: The Viewer packs every draw's copies into a few shared buffers each frame, not one buffer per prim (Martino), so a stage of thousands of prims sends a handful of buffers to the GPU as it plays. (Martino)
- 04/11/2026: A deforming mesh costs the Viewer only what moved (Martino): its drawable geometry is made on every core, and its points and normals are written into the GPU buffers it had the frame before, its triangles kept. (Martino)
- 04/11/2026: Playing a stage costs what moves in it (Martino): when only transforms and geometry change, a frame is the stage as first read with those prims made again, not the whole stage walked; anything else falls back to the walk, and the two can be compared as it plays. A mesh's drawable surface is made with one list of the faces around each point, not one per point, giving the same triangles and normals. (Martino)
- 04/11/2026: Loading a stage reads each value once (Martino): the full pass takes from the boxes pass every prim's transform, visibility and purpose, and the points it read for a box, instead of reading them from the stage again. (Martino)
- 04/11/2026: The Image Viewer shows an image at 1:1, one image pixel per screen pixel, with H or the 1:1 button, and its zoom reads in screen pixels, so 100% is 1:1 on a high-density screen too (Martino)
- 04/11/2026: The reference documents say how a stage loads and plays as fast as it does, and how colour is managed, where each part is described (Martino)
- 03/11/2026: Export Movie is the Viewer's picture, not a render (Simon): the timeline's frames drawn again at the movie's size, through the camera looked through or the Viewer's own and through its View and Display, read back and encoded by ffmpeg (H.264 or H.265 in an MP4), the playhead given back after. ffmpeg is run, not linked, as any other program would: no codec is built into Imago, and the encoders are the ones every studio already has. Called Export Movie, not playblast or flipbook, after what it makes.
- 03/11/2026: The Viewer first (Simon): what can be manipulated in the Viewer is, with a handle for every parameter one can stand for; a node's Viewer picture is its main output, the most useful output first; a node with data coming in never shows nothing; a compound shows what it is for.
- 05/11/2026: A test that stops making progress fails, naming the template and operator it was on, instead of hanging the run for hours; CI's test steps stop after an hour (Martino)
- 05/11/2026: The timeline fills its pane, with the controls animators expect (Simon): view in and out on a range slider along the bottom, as Maya's and Houdini's, the track showing and playing only them (Export Movie writes them too); frames or timecode for any range; a playback speed apart from the rate (real time, a rate of its own, every frame). The scene's range and rate sit at the slider's ends, the clip's when a clip is shown.
- 05/11/2026: The Timeline's pane is as tall as its rows, no taller (Simon): docked above or below other panes it keeps to that height whatever the window's size, and the room goes to the panes above. Its height is worked out from its rows, not corrected from the last frame's, so it settles at once; a pane may be dragged down to 80 points (egui_dock's 175 kept the Timeline tall).
- 05/11/2026: The interface has one size, the screen's by default (Simon): egui's zoom over everything laid out in points, Auto from the screen's height in the system's points (80% under 1000, 90% under 1400, else 100%) so a laptop is not crowded by controls drawn for a 4K monitor, or a size of the user's in File > Settings > Interface and with Ctrl+= / Ctrl+- / Ctrl+0, as browsers have it. Widgets are drawn sleek and flat, as the tools Imago sits beside: 12-point text, 18-point controls, 3-point corners, thin slider rails with round handles, floating scroll bars, a 22-point tab bar. Nothing they do changed.
- 05/11/2026: Nothing filled once (a `OnceLock`) waits on rayon from inside a rayon task (Simon): a thread waiting in `rayon::join` runs other tasks meanwhile, and one asking for the same lock on that thread never returns. A surface's search index is so built on its one thread when first asked for by an ICE batch, in parallel otherwise. The rigid hair template hung now and then this way, the watchdog catching it on CI; a test now cooks it forty times on eight threads.
- 05/11/2026: A surface's search index is made before the work searching it is split, in parallel, never by a rayon task (Martino): Closest Point on Surface's surfaces are made searchable before an ICE graph's batches start (and before a large uniform search), so the index keeps all cores and no batch can wait on a lock its own thread is filling. A test searches a 28,800-triangle surface from ten batches 300 times on eight threads: it hangs without this, and runs in seconds with it. (Martino)
- 05/11/2026: The documentation is also HTML pages to read in a browser, as OpenMoonRay's and Gaffer's are (Martino): made from the Markdown, which stays the one source, by xms-docs (the README as the Overview, the User Guide in docs/README.md's order, the reference after), opened from Help > Documentation and shipped in every release. One plain column of reading, the contents on the left, the page's headings on the right, a search over every section; nothing fetched, so it opens from the disk. Its test fails on a link or image that leads nowhere. (Martino)
- 05/11/2026: The documentation's Overview is a short page of its own, as OpenMoonRay's About page is (Martino): docs/overview.md, the icon, why Imago was made in two lines, and its structure, crates and libraries as a few bullets; the README stays the long introduction on GitHub. (Martino)
- 05/11/2026: The documentation's name at the top is in Anisette (Martino), from a licensed copy installed or put in site/fonts (it cannot be shipped), else Michroma; a switch beside the search turns night mode on or off, remembered for every page. (Martino)
- 06/11/2026: The log moved from DESIGN_PHILOSOPHY.md to LOGS.md at the root, so the design philosophy is only how Imago should work; VOCABULARY.md moved to docs/vocabulary.md; ARCHITECTURE.md cut to its main decisions; attributions taken out of the design philosophy, architecture and vocabulary; FETCH_HEAD, committed by mistake, removed. (Martino)
- 06/11/2026: The Interface page cut from 1,025 lines to about 270: what each part does and how to use it, without what no longer holds (the old add menu, Output node mentions), with 6 of its 18 screenshots kept, the current ones; 6 pictures no other page used removed. (Martino)
- 06/11/2026: The Interface page opens with a screenshot of the window in the Light theme, each part named with an arrow; the Theme section shows the window in Light and Dark, the new Dark grab replacing the old one in the README and on the website too; in the HTML documentation a picture opens at full size when clicked. (Martino)
- 06/11/2026: The README is the short overview the documentation opens with (what Imago is, why, its structure, crates and libraries, and the credits), docs/overview.md folded into it; the long README kept as docs/readme_backup.md. (Martino)
- 06/11/2026: The README has Get it (the website, the Releases page, the documentation) and How to build. (Martino)
- 06/11/2026: The README shows Imago in the Light theme after the About, its Credits read as one line, and the instructions say it is the front page, kept short: features, how-tos and screenshots go in docs/. (Martino)
- 06/11/2026: The README shows shot 03_035_A of Blender Studio's Spring in Imago, credited (CC BY 4.0), with links to the USD Working Group's Sample Assets and the download. (Martino)
- 06/11/2026: Variant operator, Select mode: a stage's variant sets are read as it loads (names only) and shown in the Scene Explorer and Properties tab; choosing a variant composes the stage again with a session layer and carries over what was done above; Write USD writes the choices; right-click a prim for Variant Select. (Martino)
- 06/11/2026: Variant operator, Create mode: a variant set made on a prim, a variant per input after the scene (prims made in Imago); Select and the Scene Explorer choose among its variants, the Properties tab lists it, Write USD writes the variantSet with every variant. A template, Variant set: cube or sphere. (Martino)
- 06/11/2026: Variant Create takes stages: a Load USD referenced or payloaded below the Variant's Primitive Location is a variant, whole, its own variant sets still chosen by Select; Write USD writes it as its arc inside the variant, with its edits. A template, Variant set: teapot or vehicle. (Martino)
- 06/11/2026: Versions: one for the whole program (0.2.0), in the root `Cargo.toml`, which every crate takes; pushes to `main` are pre-release builds of it, a pushed tag `v<version>` (checked against `Cargo.toml`) is a release with its `CHANGELOG.md` section as notes; Imago shows `0.2.0 · build N (commit)` top left and writes it into saved graphs. (Martino)
- 06/11/2026: The instructions for AI assistants and the README say how builds, versions and releases work: a push is a build, a tag is a release, the version is changed by hand only when asked, and the changelog's Unreleased takes what is worth announcing. (Martino)
- 06/11/2026: Downloads named with the version, and a build of `main` with its number too (`xms-0.2.0-linux-x86_64.tar.gz`, `xms-0.2.0-build155-…`), as are the folder inside and the program (`xms-0.2.0`), so versions sit side by side; the website finds the latest release's files by platform. (Martino)
- 06/11/2026: Imago 0.2.1: the version set to 0.2.1 and its changelog section written, for the release with versioned downloads. (Martino)
- 06/11/2026: Load Image: an image, or a sequence (`####`, `$F4`, variables), as an Image output (`EvalResult::Image`, shared); viewed, the Image Viewer shows it as the Viewer shows a scene, in its colour space (Automatic: EXR/HDR in the rendering space, others sRGB); images read are kept up to about 1 GB (`core::image_file`). (Martino)
- 06/11/2026: Colour of images, as in Nuke: files are read with their values as stored (`xms-image` no longer decodes sRGB itself, which with the colour space made a double transform); Load Image converts their colour (`R`, `G`, `B`) from its colour space into the scene's (ACEScg) once as it reads (`Colour::convert`), and the Image Viewer only applies its view; a display space (`sRGB - Display`) undoes the view; files opened from ⚙ start in the space their kind is usually in. (Martino)
- 06/11/2026: Load Image sequences: a frame picked in the file browser becomes the sequence (`plate.0012.exr` to `plate.$F4.exr`, when other frames are beside it; `####` to `$F4`); the sequence's frames on disk (`image_file::sequence_range`, the folder listed again only when it changed) in its Parameters with Use as Scene Range, and on the timeline when selected. (Martino)
- 06/11/2026: Imago 0.2.2: the version set to 0.2.2 and its changelog section written (Load Image, sequences, image colour). (Martino)
- 07/11/2026: Changing an image's colour space is immediate: Load Image keeps the file's pixels as read and passes on the space they are in (`EvalResult::Image(image, space)`), so another space reads and converts nothing; the Image Viewer turns them through its view in one go, the display transform now applied on every core. (Martino)
- 07/11/2026: The Image Viewer draws on the GPU, as Gaffer and COPs do: the shown layer uploaded once as floats (`image_gpu`), the colour transform from the image's space to the view OpenColorIO's shader (`Colour::shader` takes a `from` space; `viewer::gpu::colour_shader` and `colour_group` shared with the Viewer), exposure, gamma and channel shader values; a change of any of them is immediate at any size; images past the GPU's largest texture keep the CPU path. (Martino)
- 07/11/2026: Raw no longer switches the Image Viewer's view off: OCIO passes a data space (Raw) through untouched, view and all; raw values are now shown as if in the rendering space through the view chosen, and the Raw view alone shows them as stored (`xms_colour::Colour` display transforms). (Martino)
- 07/11/2026: Image operators (Image category): Image Merge (B with each A over it, 14 operations, mix, bounds), Colour Correct, Shuffle, Delete Channels, Constant, Crop, Reformat, Transform 2D, Blur, Premultiply and Unpremultiply, Write Image (EXR every channel as floats, PNG/JPEG/TIFF/TGA 8-bit straight alpha, in a colour space, a frame or a range); they compute in the rendering space, alpha premultiplied, inputs brought there once (`core::image_ops`, `xms_image::write`); the Image Viewer shows any of them viewed. (Martino)
- 07/11/2026: Imago 0.2.3: the version set to 0.2.3 and its changelog section written (image operators, the Image Viewer on the GPU, colour fixes). (Martino)
- 07/11/2026: Native Arnold rendering planned (docs/arnold-native.md: Arnold loading Imago's USD itself, in Imago's process, edits live by prim path, behind a renderer interface rray fits next). Step 1, prototypes/arnold: a dependency-free Rust program, outside Imago's build, opening libai from $ARNOLD_PATH at run time, loading a layer with AiSceneLoad, rendering progressively and changing a light found by its prim path while it renders. (Martino)
- 07/11/2026: Native Arnold, Step 2: crates/xms-render, the renderer interface (Renderer: load, render, live, edit, poll, stop; Change by kind; Live, a renderer on its own thread applying edits live or reloading, edits that come together merged, events per pass) and the Arnold backend (lights', shaders' and Render Settings' attributes, transforms, visibility and points by prim path, checked against each node's parameters; the products' frame tokens put in; MaterialX's libraries for Arnold's USD reader), tested against a stand-in renderer; an example to run it by hand. Step 1's findings in docs/arnold-native.md. (Martino)
- 08/11/2026: Native Arnold, Step 3: Live in the Image Viewer. Arnold started from ARNOLD_PATH (the renderer definition's live.sdk) loads the scene once; each change to the graph goes to it while it renders, by prim path (src/live.rs: lights' values, MaterialX shaders' inputs, moves, visibility, points, Render Settings), anything else writing the layer again and loading it (written only then: Live::edit takes the writing as a closure); the image read after each pass. MaterialX's libraries written for Arnold's USD reader. (Martino)
- 08/11/2026: Live: on by default, a toggle telling Render to render live (Render and Stop start and stop it); each pass's image shown as it is done, kept whole by the Arnold backend at the end of the pass (Arnold writes its EXR through the next); the live session moved to crate::live::Session, belonging to no pane, for the Viewer to render in later. (Martino)
- 08/11/2026: Native Arnold, Step 4: pixels in memory. xms_render::Pixels, the image a renderer fills bucket by bucket; Imago's own display driver installed in Arnold (a node type, xms_imago_pixels, its methods as repr(C) tables), the beauty sent to it beside the products' files; the Image Viewer shows the image refining as buckets come in. The per-pass EXR copies are gone. (Martino)
- 08/11/2026: Rendering in Imago: Live is now IPR, on by default (in passes, edits sent as you work); off, Render renders once in Imago at the Render Settings' samples, bucket by bucket (Arnold's progressive hint off). Only the part of the image that changed goes to the GPU (Pixels::take, a live texture written by region). Arnold's AOVs carry a format, half for colour, float for data, as Karma's. (Martino)
- 08/11/2026: Image Viewer: snapshots of a render in Imago show what they kept again (the live texture only drawn while the active image is shown; the view's copy brought up to date at once when a render is done); RGB, R, G, B, A, L in one menu; exposure and gamma as E and G. (Martino)
- 08/11/2026: Rendering in Imago: every AOV comes into the Image Viewer again (Imago's Arnold driver takes all the outputs, each a layer in memory, named as in an EXR); the GPU keeps the layer shown up to date. (Martino)
- 08/11/2026: Imago 0.2.5: rendering in Imago with Arnold (IPR, final renders, every AOV, bit depth), the Image Viewer's tidier bar. Imago on the farm (headless, the scene sent to Arnold frame by frame as live edits) planned in docs/arnold-native.md. (Martino)
- 08/11/2026: Native Arnold, Step 5: rendering in the Viewer. The Viewer's menu Imago or Arnold: Arnold renders live (IPR) through the Viewer's camera at the pane's size, each move sent as an edit (a camera of Imago's own in Arnold); the overlays drawn over the render. One live session for the program, shared with the Image Viewer; Pixels read by each pane for what changed. (Martino)
- 08/11/2026: Viewer: the Viewport/Arnold menu at its top right; the navigation style in File > Settings > Viewer (the ? stays at the top left); the Viewer shows the Image Viewer's colour (As Image Viewer, on by default), or its own from Settings. (Martino)
- 08/11/2026: Snapshots shared by the Image Viewer and the Viewer (xms_image::snaps, by id): the Viewer's bar behind the 📷 at its bottom left, hidden to start with, snaps Arnold's render there and shows any snapshot in place of the scene. The Viewport/Arnold menu keeps its size. (Martino)
- 08/11/2026: Renderer definitions, steps 1 and 2 (docs/renderer-definitions.md): each renderer looked for on this machine, in Imago (Arnold loaded, its version; the Arnold Folder in File > Settings > Renderers before $ARNOLD_PATH) and as a command line (detect: env, programs, files); shown in the menu, the panel and Settings, never hidden; Render falls back to the command line and the Viewer's Arnold is greyed when Arnold does not load. Definitions built in, then yours (core::renderers): Make editable copy (with from), what yours lacks, Revert to built-in, Reload; settings no longer in a definition kept by name. (Martino)
- 09/11/2026: Arnold's own options read from Arnold itself once found (xms_render::arnold::installed: the options node's parameters, types, defaults, enums; Arnold started once, shared with rendering) and listed under All Options in Render Settings, written only when changed. Renderer folders as variables: the Arnold Folder and a Houdini Folder in File > Settings > Renderers set $ARNOLD_PATH and $HFS inside Imago, their bin on command lines' PATH. (Martino)
- 09/11/2026: Arnold's options no longer listed in Render Settings: the definition is checked against them instead (settings Arnold does not have, defaults not Arnold's own) and the options are kept with Arnold's version, a new version's added, dropped and changed options listed. arnold.json closer to Houdini's Arnold ROP: indirect specular blur, low light threshold, nested dielectrics, autobump in SSS, indirect clamp, max subdivisions, textures (auto TX, existing TX, automip, unmipped), bucket scanning, abort on error, more Ignore toggles. (Martino)
- 09/11/2026: Imago 0.2.6. (Martino)
- 09/11/2026: Stop ends a command line's whole group with KILL after TERM: with Arnold loaded in Imago, what Imago started could ignore TERM and outlive Stop (the failing stop test). Arnold is not looked for in tests. (Martino)
- 09/11/2026: Render Settings: a Log tab with the renderer as found and its definition in full (source, checks against Arnold, Make editable copy, Revert, Reload); under the renderer only its version and a red line pointing to the Log. The Viewer's Arnold note goes when Viewport is chosen. Point instancer copies confirmed rendering in Arnold. (Martino)
- 09/11/2026: Image Viewer: with IPR off, the buckets being rendered outlined in orange (Pixels::rendering, from the Arnold driver's PrepareBucket). README and docs (render, interface, docs index, arnold-native, CHANGELOG 0.2.6) brought up to date with rendering in Imago. (Martino)
- 09/11/2026: Arnold's Max Value (AA_sample_clamp) defaults to Arnold's own, 1e30 (no clamping), not 10. (Martino)
- 09/11/2026: Headless Imago (src/headless.rs): xms --headless scene.xms --render 1-100 (or 12, 1-100x2, the scene's range): cooked per frame, Arnold loaded once, each frame sent live with Change::Frame (Arnold's frame and the products' names, Event::Images), products written and checked; Event::Note for what does not stop a render. Project renderer definitions from $JOB/renderers between the built-in ones and yours. (Martino)
- 09/11/2026: The xms command line: --render renders with a light layer in the temp folder (points that only moved sent in memory before the first bucket, Live::load_then; relative products from the scene's folder, Config::outputs), --write and --run through Write USD and Render Command, --tx with maketx on the textures Arnold reads, --node; 'Imago progress: N%' lines and exit codes for farm managers. Auto-generate TX off by default. Documented in README and render.md. (Martino)
- 09/11/2026: Imago 0.2.7. (Martino)
- 09/11/2026: Arnold's warnings and errors into Imago (AiMsgRegisterCallback): the Image Viewer's Log while it renders in Imago, printed headless, and a layer that does not load says Arnold's reason. (Martino)
- 09/11/2026: An Arnold Folder set in Settings, not the environment: ARNOLD_PATH and ARNOLD_PLUGIN_PATH (its plugins, the USD reader) set for Arnold before it starts, as a shell would. (Martino)
- 09/11/2026: Curves' and points' points sent live as Arnold names them (points, not vlist); each edit Arnold cannot take live says why in the Log (no node of that name, point counts, motion blur keys), and points sent in memory are said too. (Martino)
- 09/11/2026: Override layers (Write USD, rendering in Imago) repeat their stages' timeCodesPerSecond and framesPerSecond: a 25 fps file under Imago's layer was read at USD's 24, so Arnold rendered other times than Imago showed. (Martino)
- 09/11/2026: Curves' widths (set by ICE) listed in the Primitive Inspector: they were written but not shown, as only free points' widths were. (Martino)
- 09/11/2026: Curves whose points moved are written with their counts, type, basis and wrap: USD's Alembic reader could lay the file's curves out otherwise than Imago, joining Imago's points into other curves (a ball of random strands in Arnold). (Martino)
- 09/11/2026: Curves' widths set per curve (ICE) written per point, as Arnold reads them, and no longer blocked when the file had them per point (the block came after and took them away: Arnold's default width, a ball of blocks). (Martino)
- 09/11/2026: Imago 0.2.8. (Martino)
- 09/11/2026: Linux: Imago starts itself again with Arnold's bin on LD_LIBRARY_PATH when it is not there, so Arnold's plugins (usd_proc.so) load: Arnold's USD reader, 'unknown format' without it. (Martino)
- 09/11/2026: Arnold's plugin loading in the Log too (AI_LOG_PLUGINS): which plugins it loaded, or why its USD reader did not load. (Martino)
- 09/11/2026: Docs brought up to date with the day: ARCHITECTURE (7b, rendering in Imago; the module map), README (Arnold, the command line), render.md (the Log, curves' widths), arnold-native.md (Linux and Alembic hair findings), CHANGELOG. (Martino)
- 09/11/2026: Merge and composition as USD has them: stages sublayered strongest first (the later input), a prim another stage took the place of left under it rather than deactivated, the scene's up axis, unit and rate (File > Settings > Scene, with the graph) in every layer with each stage corrected to them (xformOp:transform:toScene before its own ops), stages of another rate read at the same second as USD retimes them. (Martino)
- 09/11/2026: Imago 0.2.9. (Martino)
- 09/11/2026: Imago 0.2.10 (0.2.9 again: its release failed on GitHub's side). (Martino)
- 09/11/2026: Rendering in Imago (and headless): a prim whose points moved keeps them out of the layer even when a deformer also set an attribute; what it copied unchanged is the file's again (not written), and the Log names what is written besides. (Martino)
- 09/11/2026: Plan (not yet agreed): native edits, what Imago computes sent to the renderer as its own data when rendering in Imago, USD kept for the files (docs/native-edits.md). (Martino)
- 09/11/2026: ICE Closest Points: nearest points by count and radius (0: anywhere), of reference prims or the graph's own, a list per element of point numbers and distances; KdPointTree in xms-ice's spatial over kiddo 6.3. (Martino)
- 10/11/2026: ICE: Closest Points renamed Near Points (nearpoints() in the snippet language to come; graphs saved with ClosestPoints still open); Get Data at Points, a point attribute at point numbers (Houdini's point()); template Point deform by near points, a simple Point Deform carrying the pig's spheres by the head's points. (Martino)
- 10/11/2026: ICE: no Get Data at Points after all: Get Data's and Get Array Data's Polygon input is their Index; an Index alone reads at the elements it numbers in the node's Context (GetDataAtIndex in the engine), with a Param UV at a place; files of layout 1 keep reading at the place (0, 0). Template Cage deform by near points (a sphere in a cube) instead of the pig head one. (Martino)
- 10/11/2026: ICE: Closest Point on Surface's Polygon output named Face Index, Scatter on Surface's too to match. (Martino)
- 10/11/2026: ICE: lists stored with Set Data (Attr::element_size, fixed length, padded; USD elementSize written and read for floats); Get Array Data at an Index alone; Cage deform template as CageCapture and CageDeform. Imago 0.2.11. (Martino)
- 10/11/2026: Arnold ended before the program exits (live::end on closing, on_exit, after --headless; arnold::end when only asked about): no heap corruption at "releasing resources". (Martino)
- 10/11/2026: Primitive Inspector: list attributes listed as one array per row (Part.lists, array_text keeps decimals unless all whole); the context tabs count attributes by name (Summary.attributes), Edge with no count, edge_count dropped. (Martino)
- 10/11/2026: Load VDB (core::volume, Prim.volume): grids' metadata read with OpenVDB-rs (pinned git rev, read only, no voxels), Volume with OpenVDBAsset fields written by Write USD (fieldIndex for duplicate names, point data not a field), its box in the Viewer, its grids in the Properties tab; docs/usd.md Volumes. (Martino)
- 10/11/2026: MaterialX volumes: network writes a volumematerial's volume (Graph::first), Arnold shaders as ai_ nodes (libraries/arnold/arnold_defs.mtlx, ours, from kick -info standard_volume) written as arnold:<shader> on the arnold render context, read back (def_of_usd_id, read_network volume); Arnold group in the add menu, volumematerial in its first rows; docs/materialx.md Arnold's shaders. (Martino)
- 10/11/2026: Renderer shaders: xms_matx::Library::with_renderer (prefix, context, label; definitions renamed ND_<prefix>..., group <Label>/<group>, target, ldx_hide), Graph::missing (definitions a document names that the library lacks, kept and written back), Input::parse (choices by name or number); renderer definitions' "shaders" block, Arnold's shipped ai_standard_volume moved to assets/renderers/arnold_shaders.mtlx; Settings > Renderers > Load Shader Definitions from SDK (SceneRange.renderer_shaders) and XMS_RENDERER_SHADERS; nested renderer menus in the MaterialX add menu. (Martino)
- 10/11/2026: Imago 0.2.12: version set, changelog section written (Load VDB, volume shading, renderers' shaders from their SDKs, Primitive Inspector lists, Arnold ending cleanly); README, ARCHITECTURE and docs index brought up to date. (Martino)
- 10/11/2026: Display Attribute: viewer::attributes (settings, looks by type, ranges, ramps, coloured corners, vector lines, labels drawn nearest first, limits), the Viewer's vertices with a packed colour (VERTEX_FLOATS 9, Unorm8x4 at location 9), Geometry::coloured, Scene.dots and labels, the Attributes menu in the Viewer's bar; docs/interface.md. (Martino)
- 10/11/2026: Display Attribute: the A button at the Viewer's bottom left (above the snapshots) in place of the bar's menu; labels hidden behind the surfaces of the prims shown on (viewer::occlusion, a BVH of their triangles, rays from the eye), smaller. (Martino)
- 10/11/2026: Viewer: the A button at the top left under the bar; labels back to 10 pt; shading mode and attributes not saved (Shaded at start, display.txt and display_attributes.json no longer written); the selected prims' edges drawn in the selection colour in every mode. (Martino)
- 10/11/2026: Viewer: Display Attribute's list saved with the graph file (graph_io::save, display_attributes; not in to_json, so not in compounds or history), Show attributes off on open; the selection in theme::selection() blue, its boxes depth tested; F frames the prims selected. (Martino)
- 10/11/2026: Viewer: the selection in a bright blue of its own (edit::SELECTION, the old yellow's values as blue), not the interface's selection colour. (Martino)
- 10/11/2026: Dark themes: the Viewer's Hidden Line and Wireframe wires grey (150) when the viewport's background is dark, white on Light's; the Primitive Inspector's TEXT_IDX (row numbers, headers) a brighter blue, 140 170 215. (Martino)
- 10/11/2026: Viewer: box selection of prims (pick::prims_in_rect, 2D overlap of each triangle or glyph line with the box; SceneHierarchy::select_boxed, Ctrl adds, Shift removes); edit::draw_marquee, the SELECTION blue, for it and Edit Poly's box. Scene graph: selected nodes in xsi::VIEW_FLAG; graph_ports::draw_marquee's dark fill unmultiplied (was premultiplied, so added a bright blue), the scene graph using it. (Martino)
- 10/11/2026: Graphs: theme::graph_selection (halfway between theme::selection and the view flag's blue) for nodes, wires, ports and the marquee in the scene graph, ICE and MaterialX; graph_ports::draw_marquee one look for all, its light flag and theme::marquee_light gone. (Martino)
- 10/11/2026: Graphs: theme::graph_selection a quarter of the way from theme::selection to the view flag's blue (was halfway, the previous commit: the version to go back to if wanted); the marquee back to graph_ports::draw_marquee(light) and theme::marquee_light as before that commit, ICE and MaterialX passing light false as the scene graph does. (Martino)
- 10/11/2026: Imago 0.3.0: version, changelog (what is new, and the 0.2 series in short). (Martino)
- 10/11/2026: ICE snippets, step 1 (branch core/ice-snippets): Math gains Less, LessOrEqual, Greater, GreaterOrEqual, Equal, NotEqual, And, Or, Not and Select (If), typed in math_ty, run in exec::math, the condition never taking or giving its neighbours' type (Math::is_condition); the editor's Logic category. Masked stores are not an engine instruction: a store under an if is a Select with the old value, made by the snippet's lowering. docs/ice-snippets.md: the design (v4). (Martino)
- 10/11/2026: ICE snippets, the language and the node: xms_ice::lang (lex, parse, lower: a syntax tree worked through once into engine nodes, each variable and attribute holding its current value; if joined by Select; constant loops unrolled up to LOOP_LIMIT; functions inlined; get_data/get_array_data/near_points/closest_point_on_surface/random/get_reference as their nodes; reads of an attribute share one Get Data); Math gains OSL's Sqrt, Pow, Exp, Log, Floor, Ceil, Round, Sign, Mod, Tan, Asin, Acos, Atan2; compile::attribute_type public. The app's IceGraphNodeType::Snippet { text, run_over }: ports from lang::ports, resync_by_name, expand_snippets after engine() (in evaluate and refresh_types), errors with line and column, the text editor in its parameters. (Martino)
- 11/11/2026: ICE snippets, the second half: xms_ice::noise (OSL's perlin, simplex and cell noise ported from oslnoise.h and simplexnoise.cpp, BSD-3-Clause, checked against oslnoise_test.cpp's values) as Math::Perlin, Simplex, CellNoise and the language's noise/snoise/cellnoise; IceGraphNodeType::Snippet gains references (SnippetReference: an unwired geometry parameter's Get Reference, made in expand_snippets); the Snippet operator (ice::NEW_SNIPPET, IceGraphStore::create_snippet, IceGraph::lone_snippet; its pane draws the inner node's); compound::snippet_compound (Make Compound, free parameters promoted as ports); Ctrl or Cmd+Enter applies; a parameter's [[ metadata ]] no longer read as an array's []; SNIPPET_EXAMPLES in the add menu, two templates. (Martino)
- 11/11/2026: ISnippet: NodeType::Ice gains snippet (serde default false): labelled ISnippet, yellow (SNIPPET_COLOUR, the Snippet node's too), not dived into (dive_of), its snippet drawn only with its Parameters tab (PanelIo::snippet_here). Make ICE Graph: IceGraph::snippet_nodes (the lowering's engine nodes back as editor nodes: editor_type, reads' sockets, values, Constants for parameters, Get References, laid out by depth) into a new ICreationEngine wired as the ISnippet (properties::ui::make_ice_graph). (Martino)
- 11/11/2026: ISnippet's pane: Make ICE Graph under the code, in place of Make Compound (which would unlock it; ice::ui::in_isnippet_id, make_ice_graph_id); the inner node's Name not shown; a reference's paths titled "<name>: Prims on Reference n" (locations_tab's title); a geometry parameter holds no value, so no stray Inputs row. (Martino)
- 11/11/2026: A geometry parameter's default is its reference input (lang::Port::reference, reference_of; lowering makes its Get Reference; `= 0` refused); SnippetReference loses input; ice::snippet_reference. Plan::surface_inputs: a surface whose paths one Get Reference gives searches that reference input alone (compile Lower::from_input, surface(); exec Env::surface) — two inputs with prims at the same path were searched together. ISnippet: Make Compound beside Make ICE Graph, both making an ICreationEngine beside it (IceGraph::snippet_as_compound). (Martino)
- 11/11/2026: The snippets' language named ISL, the ICE Scripting Language: docs/isl.md (the reference, after VEX's language page) and docs/isl-functions.md (every function, its signatures and an example, by kind), listed in docs/README.md for the HTML docs; docs/ice-snippets.md (the design) removed, its history kept in the project's design docs; ARCHITECTURE, vocabulary, ice.md and comments name ISL. (Martino)
- 11/11/2026: The Viewer's selection (wireframe, boxes, the box dragged) in the scene graph's selection blue, theme::graph_selection (viewer::edit::selection); its own was sRGB 0.2, 0.75, 1.0, to go back to if wanted. (Martino)
- 11/11/2026: The Viewer's selection back to its own blue, its saturation a quarter less (HSV: sRGB 0.2, 0.75, 1.0 to 0.4, 0.8125, 1.0); the graphs' blue was too dark there. (Martino)
- 11/11/2026: Display Attribute: viewer::attributes::button opens into a box (open state in egui temp data) holding menu's settings, instead of a MenuButton; README: ISL and Display Attribute bullets, The command line before Get it. (Martino)
- 11/11/2026: Viewer picking: curves (BasisCurves) and points picked by their drawn lines (viewer::pick::strand_lines, screen_box, near_line), by click and by box. (Martino)
- 11/11/2026: Viewer: display::wire_over / points toggles (Wireframe on Shaded, Points: scene::point_dots, under attribute dots); attributes::draw_labels through arrange (no overlap, hidden cells, sizes from monospace glyphs), mesh point normals in places. (Martino)
- 11/11/2026: Display Attribute labels: no facing test (winding is not to be trusted: leftHanded meshes), no overlap culling, no box: text with a shadow; attributes::visible tests one label per 4 px square once hidden. (Martino)
- 11/11/2026: Display Attribute labels: coloured by context (label_colour), placed by it (label_min: points right, the rest centred), lists as columns (COLUMN 6); places gives a lift (a quarter of a face's reach) so a curved face's centre is not hidden by its own face; the object's never hidden. (Martino)
- 11/11/2026: Imago 0.3.1: version, changelog (ISL and snippets, the Viewer). (Martino)
- 11/11/2026: ICE Instancer: Instances::prototypes_input (the Get Reference's input, InstancerPlan::protos_input); nodes::instanced searches that reference alone. (Martino)
- 11/11/2026: Graphs: Shift+drag a node onto a wire puts it in (NodeGraphState / IceGraph::insert_on_wire, can_insert_on_wire; drop_on_wire lit while dragging). Not MaterialX: its inputs are named and typed. (Martino)
- 11/11/2026: Transform: pivot and order (types::RotationOrder, USD's names, glam's reversed intrinsic Euler; serde default ZYX for old graphs, XYZ new); nodes::transform_about; meshes moved with place_mesh. (Martino)
- 11/11/2026: Material Binding: BindOptions per row (BindPurpose, stronger); Prim::bindings (core::material::Bindings) for preview/full and strengths; usd_write::more_bindings; PrimEdit::bindings. (Martino)
- 11/11/2026: Set Attribute: SetRow::keys (RowKey; value_at, set_key, remove_key), applied in keying::animated_at; properties::Value arrays (IntArray…TokenArray, items, array, list_text, parse_list; Object arrays as Attr::lists). (Martino)
- 11/11/2026: Load USD: population mask (NodeType::LoadUsd::mask; xms_usd::SceneOptions::mask and in_mask in the translator's walk; usd_scene's Way and StageTree::mask, load_cached_with/load_stage take it). (Martino)
- 11/11/2026: Write USD: Flatten (WriteUsd::flatten; the override layer written beside the file, then xms_usd::flatten: openusd's Stage::flatten exported by extension). (Martino)
- 11/11/2026: Graphs: Shift+drag pulls a node out of its wires (pull_out, once a drag past PULL_OUT pixels), bridging its first input to what its first output fed. (Martino)
- 11/11/2026: MaterialX: Load MaterialX taken out again (a .mtlx is loaded into the MaterialX operator's graph, Load .mtlx...); import::def_of takes a nodedef the library does not have by its node and types (1.38's ND_normalmap). (Martino)
- 11/11/2026: USD numbers: properties::usda_number / usda_float write an exponent past 1e15 and under 1e-6 (usd_write's num, num64 and Value::usda use them). (Martino)
- 11/11/2026: Imago 0.3.2: version, changelog. (Martino)
- 11/11/2026: Rename and Duplicate operators (core::rename): reparent::moved and copied make any moves or copies; Moved::copy leaves a copied file prim active in Write USD. (Martino)
- 11/11/2026: Delete Attribute and Rename Attribute operators (core::attribute_edit): name words with * ? and ^; renames pair From and To, * kept; points never touched. (Martino)
- 11/11/2026: MaterialX graphs: Shift+drag into a wire (Graph::inserted: first free input that takes it, first output that fits) and out (Graph::pull_out, closed up by type). (Martino)
- 12/11/2026: Set Attribute: documentation and customData:<key> metadata, written by Write USD (Spec::custom, nested by :). (Martino)
- 12/11/2026: MaterialX check before Arnold renders (xms_matx::check, materialx::check): bad nodes, wires, loops and definitions Arnold's SDK lacks refuse the render with a message. (Martino)
- 12/11/2026: Motion blur: Camera shutter (shutter:open/close), live::motion cooks the scene at the shutter's open and close, live::write_scene writes them as time samples (Arnold, Image Viewer, headless); the view camera takes the layer camera's shutter; velocities/accelerations written as the schema's. (Martino)
- 12/11/2026: Instancer prototypes from files written as references (InstancedBy::file, ProtoFile); file instancers' prototypes take edits (read_only only for instance proxies). (Martino)
- 12/11/2026: Variant Create takes a sublayered stage's prims below its location; Write USD writes each prim just below it as a reference to the file's, placed as shown (sublayered_in_variant). (Martino)
- 12/11/2026: Camera shutter -0.25 to 0.25 by default; Motion Blur and Depth of Field off also set Arnold's ignore_motion_blur / ignore_dof (render::turned_off), so a file's animation stops blurring. (Martino)
- 12/11/2026: File browser: Size, Modified and Owner columns (libc on unix for local time and owner names); folders open on a double-click; the window floats, opening in the middle. (Martino)
- 12/11/2026: ICE: a snippet's Run Over is where it sets: a lone snippet's graph runs over it (its root's context), one among other nodes sets into it. (Martino)
- 12/11/2026: Release 0.3.3. (Martino)
- 12/11/2026: Normals and Tangents operators (xms_geo::frames, core::frames): normals per point/corner/face with weighting and cusp angle, curve normals by parallel transport; tangents from UV or edges, per point/corner, bitangents; curve tangents. (Martino)
- 12/11/2026: Live Arnold layer stays light on every reload: files' prims changed by deformers/graphs are the file's in the layer; points (PointKeys with motion blur) and primvars (user data, widths as radius) go in memory (Change::PointKeys, Change::Primvars, Live::edit's light reload). (Martino)
- 12/11/2026: ICE Tangent: intrinsic:tangent (Point on meshes and curves, Corner on meshes, xms_geo::frames), a Geometry menu entry, @intrinsic:tangent in ISL. (Martino)
- 12/11/2026: Release 0.3.4. (Martino)
- 16/11/2026: Graph files: FORMAT_VERSION; a newer layout refused with which Imago saved it; unknown operators open as Placeholders keeping the original (Placeholder::unknown) and are written back on saving and copying. (Martino)
- 16/11/2026: Collections: Collection operator (core::collections, CollectionAPI written on its holder, a Scope made where none), files' collections read (xms-usd, StageNode::collections), `%name` in Prims Location lists (resolved in the cook and panels), Scene Explorer rows selecting members. (Martino)
- 16/11/2026: Light Linker operator (core::light_link, properties::light_link): grid of lights by prims, Light and Shadow per cell, written as lightLink/shadowLink collections; collections now nearest-rule as USD (collections::simplify, put, expand_rows). (Martino)
- 16/11/2026: Light Linker as a table: a row per link (lights, prims), Light and Shadow as columns of toggles, right-click for as it comes in and whole columns; + Add Link from the selection. (Martino)
- 16/11/2026: Light Linker: starts with one empty row, Light and Shadow on by default, prims dropped on the node get a link each (light_link::add_prim). (Martino)
- 16/11/2026: Light Linker pane (light_linker.rs, Pane::LightLinker, a tab behind the Node Graph): the linker's table big, the lights coming in beside it to show one's rows and take dropped prims; NodeGraphState::light_linker, add_light_linker. (Martino)
- 16/11/2026: Light Linker pane a tab beside the Scene Explorer (bottom left) in the main and built layouts; its fields sized so remove stays in view; pickers show ⏷. (Martino)
- 16/11/2026: Release 0.3.5. (Martino)
- 16/11/2026: Texture colour spaces: xms_matx Node::spaces and Graph::colorspace (space_of), read and written in .mtlx (document, import's input/node/nodegraph/document colorspace) and USD (colorSpace metadata, UsdUVTexture sourceColorSpace), from_usd and to_scene read colorSpace on any input; Colour Space menu under a texture's file in the MaterialX parameters. (Martino)
- 16/11/2026: Ramp widget (ramp.rs: Ramp<T>, Interp Step/Linear/Smooth/Cubic, colour_ramp bar and float_ramp curve; keys kept in order while dragged) and MaterialX's ramp edited with it (xms_matx::ramp read/write of num_intervals, intervalN, colorN, interpolation). (Martino)
- 16/11/2026: Ramp widget: a row per key (number selecting its handle, position, colour picker and RGBA or value, remove); MaterialX's ramp as Colour or Float (keys as greys). (Martino)
- 16/11/2026: ICE Ramp and Colour Ramp (xms_ice::ramp: the ramp model moved there with RampOp, Op::Ramp, Ins::Ramp evaluating sorted keys per batch; IceGraphNodeType::Ramp with Gives Float/Colour and the ramp widget, alpha hidden for ICE's RGB). (Martino)
- 17/11/2026: Arnold ramps in the ramp widget (xms_matx::ramp read_arnold/write_arnold of position, color/value, interpolation arrays; ai_ramp_rgb color written as color3f[]); Interp::MonotoneCubic (Fritsch-Butland) for Arnold and ICE. (Martino)
- 17/11/2026: USD arrays read whole: ShaderValue Floats{width}/Ints/Strings (xms-usd shader_value), UsdValue FloatArray/IntArray/TextArray into MaterialX array inputs, authored arrays as Set Attribute's. (Martino)
- 17/11/2026: Arnold renders with Imago's colour management: xms_render ColourManager (color_manager_ocio: config, color_space_linear, color_space_narrow) set on the options after load unless the scene has one; live::colour_manager writes Imago's config beside the scene; xms_colour space_named/texture_space. (Martino)
- 17/11/2026: Release 0.3.6. (Martino)
- 23/11/2026: The binding deformers as ISnippets (SNIPPET_EXAMPLES capture, deform, root bind, carry, carry points, guide bind, guide deform; three templates, tested against their ICE graphs); ISL matrix(x, y, z, origin) as Compose Matrix, a vector by a number as Multiply/Divide without spreading it, intrinsics typed by xms_geo::intrinsics when not on the snippet's geometry. (Martino)
- 23/11/2026: Layer Break (NodeType::LayerBreak, a pass-through): Write USD cooks the nearest on each way up (main::layer_breaks: every input of a Merge, the first of others) at its frames and writes usd_write::frames_layer_above, its layer less theirs (Spec::subtract after merging frames), their sublayers stripped, prims gone since deactivated. Enter dives into the selected ICE, MaterialX or compound node. (Martino)
- 23/11/2026: Alt-drag moves a row's numbers together (form::together, moved_together: xyz_fields, uv, value fields, ICE Vec4, MaterialX floats); a lone input takes a carried wire across the node's top (scene graph) or its row (ICE). (Martino)
- 23/11/2026: Tabs as instances (layout::Tab {id, pane}, read from a pane's name too and numbered on load; Pane::multiple for Parameters, Scene Explorer, Primitive Inspector); a tab's Pane and New Tab menus and the tab bar's + (egui_dock context_menu, add_popup); the first Parameters tab alone draws the row and group menus. (Martino)
- 23/11/2026: A Parameters tab follows the selection, the display flag or a pin (layout::Follows on Tab, None its pane's way; level_of the compounds entered; tabs equal by id): shown_by picks the operator, put as the selection while the tab draws at scene level; follow_bar over the tab, Follows in its menu, the title says it. (Martino)
- 23/11/2026: Follows chosen from an icon dropdown on the tab (Panes::follows_menu, an Area over the tab before its cross, a sublayer of the tab's layer), not a row over the pane nor the tab's menu; the title names a pinned operator. (Martino)
- 23/11/2026: Most panes open twice (Pane::multiple: not Viewer, Timeline, History, Operator Stack, Image Viewer). Node Graph tabs: GraphView (pan, zoom, drags, wires, menus) and GraphNavigation swapped in while drawn, the tab last pressed in the program's (TabStates::active_graph); Curve and UV Editor tabs their own state beyond the first and Follows (Panes::follow/unfollow shared with Parameters); Light Linker keeps its state by its tab. (Martino)
- 23/11/2026: Follows shown as an icon in the tab title (🔗 selection, 👁 display flag, 📌 pinned) and changed from the tab's right-click menu (Follows); the dropdown over the tab gone. (Martino)
- 23/11/2026: Follows shown as S, D or P in a thin circle at the tab's right before its cross (follows_mark, painted on the tab's layer), in place of the emoji. (Martino)
- 23/11/2026: The tab's circled letter is the Follows menu (Panes::follows_mark, a frameless menu button in an Area over the tab); Follows gone from the tab's right-click menu. (Martino)
- 23/11/2026: Release 0.3.7. (Martino)
- 24/11/2026: Phosphor Light icons: the font in assets/fonts (MIT, its licence beside it), installed after egui's fonts (icons::install), each icon a named constant (src/icons.rs, tested present in the font); every operator's icon one of them (types::node_type_icon). (Martino)
- 24/11/2026: Phosphor Regular shipped beside Light, Regular the default; icons::Weight chosen in File > Settings > Interface (icons.txt in the config folder), both fonts loaded, each its own family for the preview; ICE nodes' icons (subnet_node_icon) and the Scene Explorer's (prim and stage icons, made prims, render prims) on Phosphor. (Martino)
- 24/11/2026: The tab bar's + on the bar's own grey (theme::dock_style add_tab_bg_fill); xms_2split_layout's Primitive Inspector a tab behind the Scene Explorer, bottom left (tested); no grid on the scene graph, ICE and MaterialX graphs keep theirs. (Martino)
- 24/11/2026: Operator Stack removed (scene_explorer's OperatorStack, its pane, refresh and draw; draw_properties without it); Pane::Retired reads it from layouts saved with it, its tabs taken away on load (layout::retired), the shipped layouts without it; the scene graph's grid back, every 25 points (8 pixels at least). (Martino)
- 24/11/2026: The tab bar's + and the bar behind it on the front tab's grey (tab_bar.bg_fill was the near-white it had copied); Show hidden in the file browser (file_browser::hidden, kept for the session). (Martino)
- 24/11/2026: Release 0.3.8. (Martino)
- 24/11/2026: core/usd: box select fast on big scenes. Copies tried in parallel, box first (apart skipped, all inside taken, triangles only across the edge); an instance's point found from the prototype's points made once per prim, not by going through every point for each copy (instancing::points_of, hidden ids a set); the selection kept as a set, with its prims, the prims above it and a revision made at each change (SceneHierarchy::reselected), so is_selected, in_scope, the Scene Explorer and the Viewer's scene key no longer go through it every frame; outlines made once per selection, one box per instance, one around each instancer's past pick::OUTLINES (2,000). (Martino)
- 24/11/2026: core/usd: render meshes read when needed. xms-usd SceneOptions::skip_render_meshes keeps render-purpose meshes, curves and points (own or inherited purpose, a stack in the walk) as their boxes in the full pass, a native prototype met first from a render instance walked again in full for an instance of another purpose; the count in the notes. usd_scene::RENDER_MESHES (off, on in tests) is part of a read's Way; read_render_meshes turns it on for the session and reads again the stages read without it (the Scene Explorer's render toggle, headless); ready_to_render gates Write USD, the Image Viewer, IPR and the Viewer's Arnold, which also refuse a stage their own cook started reading. SceneHierarchy: render off by default (show_render), boxes_purpose draws render geometry without a proxy as its box (draw_modes). (Martino)
- 24/11/2026: core/usd: Scene Explorer and Primitive Inspector follow (Pane::follows Display). A tab not on the display flag lists its operator's scene as its own rows (SceneHierarchy::rows_of, kept in TabStates::explorers by revision and operator), swapped in while drawn (swap_rows, rows opened taken from the shared map); the selection, expansion and draw modes stay the program's. NodeGraphState::evaluate_scene_at; Panes::scene_of_tab. (Martino)
- 24/11/2026: core/usd: payloads. xms-usd SceneOptions::load_none (InitialLoadSet::LoadNone) and load_rules (Stage::load / unload, in order, as it opens); a prim not loaded under a loaded parent is rs::Prim::unloaded, its kind the box of its extentsHint (else extent), not walked below; the count in the notes. usd_scene::Payloads (none, rules; set takes over the rules at and below a path) on LoadUsd, in the read's Way, StageTree::payloads, StageNode::unloaded; load_stage and load_cached_with take it. The Viewer draws an unloaded payload as Bounds (draw_modes); SceneHierarchy::is_unloaded marks its row, Load / Unload Payload on its right-click (payload_request), main::set_payloads puts the rule on the Load USD that read it (prim_inspector::load_of), at its path in the file. Load USD's Payloads group lists the rules. (Martino)
- 24/11/2026: Icons: the interface's own symbols to Phosphor (icons.rs constants: trash, folder-open, x, caret up/down for lists and every dropdown, undo/redo arrows, play/stop, timeline transport, camera/video-camera, gear, file browser, history kinds, Add Node categories, light linker, lock, check/x status marks, crosshair, pencil override mark); Phosphor-Fill.ttf shipped as its own family (icons::filled, fill_family) for states on: the view flag's eye, a key at the playhead; #![allow(dead_code)] gone from icons.rs, three unused icons taken out. Kept as text: arrows in sentences, the joint dots the Scene Explorer paints, the compound icon field. (Martino)
- 24/11/2026: USD: a layer of materials and overs listed. xms-usd walks root prims no layer defines (Translator::undefined: listed, materials read, everything else a group: not drawn), where it skipped them; load_phased falls back to the root layer alone only when the composed stage has no prims, not when it draws nothing (the old reader drew a mesh under an over root over the composed stage); load_stage gives a stage with nothing to draw as one primitive with no geometry at its top prim, as loaded (no edit), carrying the tree for the Scene Explorer and Write USD. (Martino)
- 24/11/2026: Node graph wheel: zoom when the pointer is over the canvas's area (ui.rect_contains_pointer), not only when the canvas is hovered: a node took the hover and the wheel stopped. Node Graph, ICE and MaterialX graphs; a test drives egui frames with the pointer over a node and a wheel event (fails on the old check). (Martino)
- 24/11/2026: Release 0.3.9. (Martino)
- 24/11/2026: core/ui-work: Tools pane (tools.rs, Pane::Tools, one of a kind, not in the main layout). The add menu's catalog in coloured bands (node_graph::ui::category_colours), folded on a click on the title (session only); a row clicked: NodeGraphState::add_after_selected (fed by the selected one's first output, feeding what it fed, moved down, the view flag passed on; no input: beside it; nothing selected: the middle of the view, canvas_size kept as drawn); dragged: tools::DraggedOperator, a ghost under the pointer, the Node Graph lights the wire under it and takes it on release (dnd_release_payload), into the wire, selected. Layout xms_xsi_layout (layout::xsi_dock, written to json). (Martino)
- 24/11/2026: core/ui-work: Tools as category buttons alone (their colours), a click opening a box (egui::Area beside the button) of its operators to drag or click, closed by Esc, a click away or the button again; xms_xsi_layout with the Tools the whole height (split first), no Parameters pane, History behind the Scene Explorer. P over the Node Graph in use, an operator selected: Panes::parameters_over, an egui::Window inside the graph drawing a Parameters tab of its own (TabStates::parameters_over). (Martino)
- 25/11/2026: core/ui-work: Edit Session and the Selection bar. core::edit_session: Step (name, on, prims: path -> overrides as Edit Primitive's), apply (each step on, each prim through edit_primitive::edit as Xform), record (into the last step when it is on with the same prims, else a new "Verb /path"; another verb renames it "Edit"; nothing when the steps already give every value), freeze, explode, places (edit_primitive::handles per path). NodeType::EditSession (Primitives). node_graph::session: session_at_view, session_for_edits (after the view flag's output, in its wires, the flag moved, the selection kept), record_edits, explode_session (Edit Primitives in its place, flag and selection on the last). Parameters: the steps table (on, name, prims, up/down, delete), Freeze, Explode. History names the step changed. Gizmo: SESSION target from the selected prims (hierarchy.selected_prims, up to MAX_PRIMS = 256) when the selected operator has no handles of its own; Drag keeps the places; a drag that moves nothing writes nothing; each prim about its own pivot in its parents' space (prim_values). selection_bar.rs, Pane::Selection (one of a kind, not in the main layout; xsi_dock down the right, json written from it): target, PickMode (Prim, Model by kind, Top; Viewer click and box), tools, S/R/T DragValues Local or Global (typed puts a world value back under the parents), Edit Selected, Hide, Show, Deactivate into the session. Icons CURSOR, EYE_SLASH. Tools-bar commits replayed onto 0.3.9. (Martino)
- 25/11/2026: core/ui-work: P over the Node Graph puts its Parameters down the graph's right, under its buttons, in a thin border and no title, after Houdini's network editor, in place of the floating window. Panes::graph_split narrows the canvas only (ICE graphs too), so F and the wheel work in what is left; parameters_over draws the Parameters there, its left edge dragged to size it (TabStates::parameters_width, 380 first, 220 at least). P toggles it with or without a selection. Checked on screen under Xvfb (GL): opening, sizing, framing. (Martino)
- 25/11/2026: core/ui-work: the Tools and Selection are bars, not tabs: egui Panels left (142) and right (236), exact size, not resizable, filled as the top bar (theme::c(58, 58, 58)), drawn before the dock. layout::Bars on Layout; to_json_with writes "bars"; bars_of reads them, or Tools/Selection tabs of layouts written before; from_json takes those tabs out (without_bars); Pane::is_bar, no tab of them from + or Pane menus (may_add, may_become); is_open/show/hide of a bar set its flag, so Window ticks them. xms_xsi_layout written again with bars on, the Timeline between them. P's Parameters now an Area (Order::Middle) over the canvas at its top right, sized by the left edge, bottom edge and bottom left corner (TabStates::parameters_height, 120 at least), the canvas whole again under it; the area takes clicks and the wheel. Selection bar: S/R/T fields fitted to the bar (they pushed it wider), no -0.0, header text in the top bar's colours. Checked on screen under Xvfb. (Martino)
- 25/11/2026: core/ui-work: the side bars in the panes' grey (visuals panel_fill), not the top bar's; the Selection bar as wide as the Tools (142). (Martino)
- 25/11/2026: core/ui-work: the Selection bar 190 wide. (Martino)
- 25/11/2026: core/ui-work: the Selection bar no longer goes off the window with a long prim path selected: the path and the session's name cut short, nothing wider than the bar. (Martino)
- 25/11/2026: core/ui-work: the side bars keep their width whatever they show: their contents drawn in a child Ui of the bar's rectangle, clipped to it (main::fixed), so a long value (Global) no longer widens the Selection bar; it is 200 wide. (Martino)
- 25/11/2026: Release 0.3.10. (Martino)
- 26/11/2026: CI builds again: the arnold_live example's reload closure gives (light layer, edits, whole layer) as Live::edit now takes. Two old xms-ice tests brought up to date: the Face-context get_data hint needs a point @N on the quads; a list set with Set Data is stored as a list attribute (since 0.2.11), not refused. (Martino)
- 26/11/2026: Arnold in the Viewer no longer stops on a note: the scene's own colour manager (or none in Arnold) was taken as a failure and the viewport render stopped; notes now go in the render log and the render goes on. (Martino)
- 26/11/2026: Edit Session steps: buttons and count laid out right to left, the name field the rest, the same width on every row, a long name cut off (hover shows it). P's Parameters open at half the graph's height. F over the Scene Explorer: the first selected prim's rows above opened (SceneHierarchy::reveal_selected) and its row scrolled to the middle (focus, looked for over up to 30 frames while a stage's rows are made again). (Martino)
- 26/11/2026: Selection no longer slows Imago: the selected prims' places (for the handles and the Selection bar, asked every frame, each looked up through the whole scene after evaluating it) kept while the viewed output's cook key, the time and the selection are the same (gizmo::scene_places). (Martino)
- 26/11/2026: The Viewer's picture is drawn again only when what it is drawn from changed (camera, size, background, scene generation, display, the frame's overlay lines, a snapshot), not on every repaint of the window: panning the graph or typing in a pane no longer redraws a dense wireframe. A live render or a movie capture still draws every frame. (Martino)
- 26/11/2026: The Viewer draws its first 60 frames whatever they show: the window's first frames can be lost before it is on screen, and the picture was kept black until the camera moved. (Martino)
- 26/11/2026: Release 0.3.11. (Martino)
- 26/11/2026: Prims dragged from the Scene Explorer onto an operator (Material Binding, Light Linker, any with a Prims Location tab) are taken again: the payload could be gone in the frame the button was let go (egui drops it at the end of a pass, and a frame can run two), so nothing was added. The prims carried are kept while over the operator and taken from there on release. Checked on screen. (Martino)
- 26/11/2026: Selection bar closer to XSI's: Select is the big arrow (the Select tool) with Prim, Model and Top down its side; Transform is S, R and T side by side, each its X, Y and Z down, a column's head its tool; the fields stay, empty, with nothing selected. 180 wide. Tidy lays out what comes in from a node's side (a Material Binding's materials) left to right: side-only nodes left out of the rows, placed left of what they feed, stacked about its row by slot, what feeds them further left, moved left past nodes already there. The templates' layout test checks side wires run from the left. (Martino)
- 26/11/2026: Selection bar as the mockup after XSI's MCP: the big Select arrow on the left, Prim, Model and Top down its right; the four tool buttons back; T, R and S stacked, each X, Y and Z fields down beside a tall button that picks its tool; the fields kept, empty, with nothing selected; Global, Local. (Martino)
- 26/11/2026: Select modes named as usdview's: Prims, Models; Instances added (a point instancer's instance, else the nearest instanceable prim at or above, else the prim); Top kept. The big arrow as tall as the four. xms_xsi_layout: the Viewer and Scene Explorer column 48% of the width (was 45%), the Node Graph still the widest. (Martino)
- 26/11/2026: Prototypes select mode (usdview's): a point instancer's instance picks the top of the prototype its point uses, under the instancer (the highest prim above the mesh the stage marks a prototype). xms_xsi_layout is the default layout (DEFAULT_PRESET) when none is saved as default; its sizes as Martino set them (the Viewer column 46.5%, the Viewer 62.5% of it, the Timeline below 89.5%), and P's Parameters shown in it: Bars::parameters, kept in a layout's "bars" and set on the graph when a layout is set (Layout::bars_set). P's Parameters work over a MaterialX graph too. (Martino)
- 26/11/2026: Selection bar: the Select arrow a fixed 52 square (it grew with the modes, squeezing them onto two lines); the modes one line each, cut short if ever too long. (Martino)
- 26/11/2026: The Viewer draws again when the render or snapshot behind it goes (back to the viewport after rendering, it kept the last render until the camera moved): the kind of background is part of what the picture is drawn from. The handles and the Selection bar evaluate the scene with ICE run (they left it out, and what they cooked was kept for everyone: an ICE Instancer's instances could vanish from the Viewer and the render until the graph changed). (Martino)
- 26/11/2026: xms_main_layout renamed xms_3split_layout, after xms_2split and xms_4split; the hover texts and docs name xms_xsi_layout as the default. (Martino)
- 26/11/2026: Viewer overlay info (viewer::info), at its top right in a dark box: FPS (frames drawn over the last second, the last frame's ms) and Memory (resident size: /proc/self/statm on Linux, task_info on macOS, read at most twice a second); redrawn twice a second while one is on. Chosen in File > Settings > Viewer > Overlays (the Viewer page now has General and Overlays tabs), kept in viewer_overlays.txt. File > Settings is one item opening the window, no submenu of pages. The macOS code checked for aarch64-apple-darwin. (Martino)
- 26/11/2026: Viewer overlays Camera (the camera looked through: name, focal length, aperture; or Perspective and its field of view; the frame), Selection (prims selected, and the meshes, points and triangles in them and below; counted again only when the graph's revision or the selection changes) and Render (Arnold's status in the Viewer and the time since it started, Session::elapsed). Settings: its pages, and the Viewer page's General and Overlays, as Parameters' tabs (form::tabs) in place of the blue buttons; the Interface page has the Theme schemes and Edit colours (theme::settings). (Martino)
- 26/11/2026: Settings: the pages listed down the left again; Parameters' tabs only inside a page (the Viewer's General and Overlays). (Martino)
- 26/11/2026: Arnold's clamp Max Value starts at 0, meaning no clamping: a setting with unset_at (render::Param) is not written at that value, so Arnold's own default (1e30) applies, and no one sees or types 1e30. The Viewer starts in Hidden Line Removal (Shaded in tests). (Martino)
- 26/11/2026: Release 0.4.0. (Martino)
- 26/11/2026: Multiple Viewers: Pane::Viewer may open twice; TabStates keeps main_viewer (the app's Viewer) and viewers by tab id; viewer::Own holds mode, look and arnold, swapped into the globals around each Viewer's draw (swap_in/swap_out), Arnold kept to one slot; ViewerGpus keyed by slot, dropped with keep_only; toolbar Areas and the A and snapshot boxes salted by tab. (Martino)
- 26/11/2026: prim_inspector::xform_by: the operator that last set a prim's own transform (Edit Session, Edit Primitive, Transform of a placed prim, Reparent keeping the world, after its maker; else the maker), with whether the Selection bar may write there. Properties rows Local Transform, Parent to World, Local to World. (Martino)
- 26/11/2026: types::Xform (translate, rotate in degrees, scale, pivot, order; flattened into CreateCube/Sphere/Grid, Camera, Light, so old Camera/Light saves and their keys read as before, order defaulting to ZYX when unsaved). Shapes placed by it (Placement::One). xform_group in properties::form. gizmo::sources and SESSION_ONLY: a single sourced prim's handles are its operator's; selection_bar::Holder shows and writes the operator's own values (typed_held, in its order). The template test every_template_builds OOMs in a 7 GB sandbox on ICE: instancing, before this change too. (Martino)
- 26/11/2026: node_graph::without_ice(): a guard and a pass-through evaluator; while it lives eval_node_out keeps nothing in `cooked` (thread-local SKIPPING). Every pass-through outside tests uses it. Template test counts points per prim (points_of). Several prims dragged: Target/Drag `held`, each into its operator via write, the rest via record_edits. (Martino)
- 26/11/2026: gizmo::thicken: the handles' lines copied half a pixel apart across them, 3 px wide. Shift+Enter over a Viewer tab: edit_primitives on the selection. (Martino)
- 26/11/2026: manip: axes(frame), hit_handle/drag_delta/ring_point take a frame; drag_delta `anywhere` for middle drags. gizmo::Target.frame (the prim's world rotation), Drag.frame/middle; space read from the Selection bar's temp data; PolyTool.last per tool. viewer::menu: context_menu on the Viewer's response, Opened, PANE request taken in main by Layout::bring, Isolate filters scene::build's prims, frame_request; Xform::set_pivot keeps the matrix. (Martino)
- 27/11/2026: Release 0.5.0. (Martino)
- 27/11/2026: README: two new screenshots (xms_front.png: two Viewers, Arnold live and Hidden Line Removal; xms_edit_session.png: a move in the Edit Session), key points Editing in the Viewer and Inspection. (Martino)
- 27/11/2026: Release 0.5.1. (Martino)
- 27/11/2026: README: the earlier front screenshot back as docs/xms_3split_layout.png, after the two new ones. (Martino)
- 27/11/2026: Plans: docs/groom.md (Groom Session, Hair Generate, Groom Modify as an ICE stack, curves are curves, stable IDs); docs/paint.md updated for environment work first (Surface Masks, Paint, Scatter, Scatter Session) and one shared brush. (Martino)
- 27/11/2026: Paint operator in point mode: float and ID channels, the shared brush, the heat map and palette in the Viewer, the .mcol file beside the graph; template Paint: a meadow scattered in ICE; docs/paint.md: scattering stays in ICE, no Scatter operator. (Martino)
- 27/11/2026: Paint: brush tools as square icon buttons in Parameters and down the Viewer's left; Paint category orchid; meadow Hills snippet fixed. (Martino)
- 27/11/2026: Paint: smaller icon-only brush buttons; Flood a click-to-fill brush op; Shift smooths while painting; History names paint steps. (Martino)
- 28/11/2026: Viewer: Q/W/E/R always pick the selection tools; Paint: B turns the brush back on, B + left drag sizes it. (Martino)
- 28/11/2026: Release 0.5.2. (Martino)
- 28/11/2026: Side bars titled Operators and Selection Tool; Mesh Colors credits (Cem Yuksel et al., papers linked) in README and docs/paint.md; README: Paint key point, screenshots one large and two side by side. (Martino)
- 28/11/2026: Templates renamed Examples (templates.rs → examples.rs, the example files module → example_files.rs, docs/examples.md, regression baseline examples.json); grouped by type with a shown flag, 27 shown and 49 kept out of the menu; new example Instancing: trees on a mountain (stage/pine_and_stone.usda); README: xms_edit_session large. (Martino)
- 28/11/2026: Examples: street, open assets and ICE Instancing out of the menu; DeLorean lit and rendered loads Y-up and metres; Paint: ID names typed at the end, unnamed IDs show their number. (Martino)
- 28/11/2026: ICE Get Reference keeps a path repeated by a later row (Proto Indices count rows); Primitive Inspector shows ints as whole numbers. (Martino)
- 28/11/2026: Paint: Random brush op (float between Min and Max, ID among the channel's IDs), Brush low/high/seed, a new seed per stroke. (Martino)
- 28/11/2026: Paint: Channel.weight (ID channels, on by default) and its <name>_weight float channel painted along by weight_brush; menus::menu opens a sibling menu on hover while one is open. (Martino)
- 28/11/2026: hold_menu: press-hold-release picks in dropdowns and menus (raw input rewritten in raw_input_hook; ComboBox show_ui_hold and menus::menu register openers); new Paint operators start with density only. (Martino)
- 28/11/2026: Viewer: Hidden Line Removal renamed Hidden Lines. (Martino)
- 28/11/2026: Release 0.5.3. (Martino)
- 28/11/2026: Paint: clean_files deletes superseded .mcol files of the graph's stems after a save; docs/paint.md updated. (Martino)
- 28/11/2026: ICE Math To Integer/To Float/To Vector, ISL int(); Karma definition out of the built-ins, Arnold default, DeLorean example on Arnold; operators dropped into the Viewer (add_after_shown). (Martino)
- 29/11/2026: Wrap operator (core::wrap): Base fitted onto Scan, landmarks found (aligned by principal axes and similarity ICP, farthest point sampling, RBF warp, smoothed closest-point passes), moved with the Viewer's Move handle; example Wrap: a sphere onto a head; docs/wrap.md. (Simon)
- 29/11/2026: ADHD theme removed (theme::Preset: Light and Dark); a saved ADHD scheme loads as Dark; docs, site and its screenshot updated. (Simon)
- 28/11/2026: docs/rray.md: plan for rray as Imago's preview renderer (draft). (Martino)
- 29/11/2026: docs/rray.md: decisions; step 0: rray-usd on the openusd fork (rust-rray branch xms); rray-gui's interactive scheme noted. (Martino)
- 29/11/2026: rray step 1: crate xms-rray (Rray behind xms_render::Renderer, rray from its xms branch), assets/renderers/rray.json built in, live sessions start rray. (Martino)
- 29/11/2026: live::session_for restarts the session when the renderer changes (Image Viewer used Arnold for rray); Viewer renderer menu: rray (live::viewer_renderer); Rray takes the Viewer's view live. (Martino)
- 29/11/2026: Render Settings write xms:renderer, settings_list reads it (Image Viewer rendered Rray settings with Arnold or the command line); Rray previews never black or cancelled; Viewport Render Settings per renderer (live::viewport_settings, viewport_render.json, Settings > Renderers); Rray as the name shown. (Martino)
- 29/11/2026: Rray: adaptive preview size, load log into Imago's renderer log, headless --render with Rray (live::write_products). (Martino)
- 30/11/2026: Arnold through the Viewer: only the beauty to Imago's driver (no product files, no other AOVs), region and pixel aspect reset (slow navigation with Render Commons). (Martino)
- 30/11/2026: Release 0.5.4. (Martino)
- 30/11/2026: Release 0.5.5: 0.5.4 rebased onto Simon's Wrap, one clean tag on main. (Martino)
- 30/11/2026: README Structure: Wrap out, points cut to two lines. (Martino)
- 30/11/2026: Rray core pass 1 (rust-rray xms): DistantLight fallback 50000, Default Light (rray:defaultLight), depth of field, near clip, bump/heighttonormal. (Martino)
- 30/11/2026: Rray caustics-off after diffuse bounces only (metal interreflections); render time frozen when done, shown in the Image Viewer. (Martino)
- 30/11/2026: Rray progressive passes (RenderJob::progressive, pass_targets) for interactive renders; shutter from the only camera, disableMotionBlur; rray:motionBlur, rray:depthOfField. (Martino)
- 30/11/2026: Rray IPR as Arnold's: no fast preview, quick full-integrator pass scaled, progressive passes in 64 px spiral buckets, rray:progressive; Restart IPR in the Viewer menu. (Martino)
- 30/11/2026: Rray versioned and released as Imago is (0.3.4, CHANGELOG, release workflow, -version); xms merged into Rray main, Imago follows main. (Martino)
- 30/11/2026: Rray light linking (lightLink, shadowLink, dome; Rray 0.3.6). Release 0.5.6. (Martino)
- 30/11/2026: Rray native edits 4a, part 1: scene kept for IPR, transforms, visibility, lights, settings applied live (Session::apply). (Martino)
- 30/11/2026: Rray native edits 4a, part 2: points, point keys, primvars (mesh rebuilt), shader values (material recompiled) live. (Martino)
- 30/11/2026: Viewer: light bulb button while rendering draws the lights over the render (off by default). (Martino)
- 30/11/2026: Lights button always in the Viewer (on by default); Main Parameters in the Selection Tool bar (lights, cameras); Edit Session renamed Interactive Edit Session; Edit Primitive panel scan kept between frames. (Martino)
- 30/11/2026: Release 0.5.7. (Martino)
- 30/11/2026: Rray IPR: a file's light values changed no longer load the scene again (taken as attributes). (Martino)
- 30/11/2026: Release 0.5.8. (Martino)
- 01/12/2026: Documentation as DCC help, and the website: contents in parts as a tree with breadcrumbs (docs/README.md), node reference for every operator and ICE node recorded from their panels (properties::form recording, src/docs_reference.rs, docs/reference/*.json, tests fail when stale), pages Welcome, Download and install, Menus, Keyboard and mouse, Command line and environment; site/build.sh builds the docs (xms-docs --standalone), the magazine page removed; macOS settings folder corrected to ~/.config/xms in render.md and renderers/README.md. (Simon)
- 01/12/2026: Build scripts install what the build needs and is missing on every run, all platforms (no --deps needed; Rust updated when older than rust-version; Homebrew installed on macOS for ffmpeg; --no-build); site/build.sh installs Rust when missing. (Simon)
- 30/11/2026: Rray AOVs (Rray 0.3.7): the standard set ticked in the Render Settings, shown in the Image Viewer's AOV list. (Martino)
- 01/12/2026: Rray default renderer; Rray AOVs by bucket (Rray 0.3.8) and orange bucket outlines; Viewer A box opens to the right, square buttons one size; snapshot bar half the Viewer, fixed. (Martino)
- 01/12/2026: Viewer A and Attributes box one shape, a gap off the buttons; snapshot slider wider, a bar with ticks. (Martino)
- 01/12/2026: Attributes box: spacing and round corners back, 8 px off the buttons; A and light buttons exactly square. (Martino)
- 01/12/2026: Rray 0.3.9: shadow terminator fixed; textures and HDRIs through Imago's OCIO config (xms-rray hands it over); light button matches the A. (Martino)
- 01/12/2026: CI fixed: node reference no longer depends on whether Arnold is found on the machine; cargo fmt over the repo. (Martino)
- 01/12/2026: Paint operator renamed Paint Attribute (serde alias Paint). (Martino)
- 01/12/2026: Release 0.5.9. (Martino)
- 01/12/2026: Rray hair (Rray 0.3.10, chiang_hair_bsdf) and the hair_combined AOV in Rray's Render Settings. (Martino)
- 01/12/2026: Rray subsurface random walk (Rray 0.3.11): Subsurface Walk setting, open-mesh warning in the log. (Martino)
- 01/12/2026: Node references out of CI (ignored tests, written by hand before a release). (Martino)
- 01/12/2026: Release 0.5.10. (Martino)
- 01/12/2026: Build scripts start Imago after the build by default (--no-run not to, --run still taken); README and Download and install say ./build.sh, ./build-macos.sh, build.bat alone. (Simon)
- 01/12/2026: Wrap aligns onto the part of the scan the base is (own orientation and principal axes, at the scan's size and smaller against its top, refined by trimmed closest points both ways, scored for size); pull smoothed by weight; last steps eased along the surface before the snap; example Wrap: a base head onto a scan (examples/wrap/: DEGUIDER's base head, a Hitem3D bust scan decimated to 120k). (Simon)
- 01/12/2026: An example for every operator and ICE node: new Attributes: normals, tangents, UVs; Organise: copies, names, parents, collections; Load VDB: a level-set sphere (examples/vdb/sphere.vdb, the vdb crate's test data, MIT); ICE: noise and maths; ICE: logic and conversions; ICE: rotations, matrices and arrays; Time Warp and Blend; Lights and light linking; Compositing: a slate (src/examples/features.rs); Envelope added to Rig: human leg; 25 kept-out examples shown again (USD prims, clip and mocap, Body Collide, every rig, Instancing, Snippets: stick to a surface, Edit UV islands); regression baselines for the new ones; docs/examples.md tables follow the menu; every_example_builds_something_to_look_at counts a volume's grids and an image's pixels. (Simon)
- 01/12/2026: IPR: equal stage trees made anew by SetAttribute / Edit Primitive no longer reload the scene (light edits from its operator fast again). (Martino)
- 02/12/2026: IPR: an empty prim made anew each cook (Collection's holder, groups) no longer reloads the scene. (Martino)
- 02/12/2026: Selection Tool: Main Parameters of a light or camera set on its Light / Camera operator, not the Interactive Edit Session; Rray IPR: only a finished pass goes under the next render, Bucket Order (random, default; spiral), Rray 0.3.13. (Martino)
- 02/12/2026: Rray IPR: the quick pass always runs (full size when quick), so orbiting a light scene no longer lags and ghosts. (Martino)
- 02/12/2026: Release 0.5.11. (Martino)
- 02/12/2026: An operator dragged into the Viewer goes after the one shown; one with no input (light, camera, Cube) is merged with it by a new Merge, shown (NodeGraphState::add_after_shown). (Martino)
- 02/12/2026: Light operator: optional input, in line (input merged with the light, as Merge Primitives). (Martino)
- 02/12/2026: Light tool in the Viewer (viewer/light_tool.rs): Specular, Diffuse, Aim placement by a click on a surface (pick::surface_at). (Martino)
- 02/12/2026: Viewer and Edit Poly: Shift adds, Ctrl takes away (click and box); prims an operator made select it in the Node Graph (select_makers); Light tool leaves clicks on lights and cameras to selection. (Martino)
- 02/12/2026: Light tool: a press on nothing gives way to selection, so a box selects. (Martino)
- 02/12/2026: Release 0.5.12. (Martino)
- 02/12/2026: Load USD in line: input; Sublayer chains composed as one layer stack (xms-usd SceneOptions::under, an anonymous root naming them; NodeGraphState::stacked_under; StageTree::under, written as subLayers); otherwise merged. (Martino)
- 02/12/2026: F frames lights and cameras; Viewer selection selects any prim's maker (Load USD too), not while a Viewer-tool operator is selected; load_of by path, no re-read. (Martino)
- 02/12/2026: Rray 0.3.15 (displacement, raster-space subdivision): rray.json Subdivision Pixels, Dicing Camera; docs/python-api.md, the agreed Python API plan. (Martino)
- 02/12/2026: Example Rray: displacement (examples/textures/checker.png, make_checker.py); Renderer::through gives the Viewer's view before a load, xms-rray dices from it once per IPR (Rray 0.3.17). (Martino)
- 02/12/2026: Release 0.5.13. (Martino)
- 02/12/2026: Wrap in three operators: Wrap Landmarks (pairs found where base and scan agree, or set by hand; Viewer shows base and scan side by side with numbered dots and dotted lines, click base then scan to add, drag to slide, Delete, Esc; src/viewer/landmarks.rs), Align Scan (scan onto base by the landmarks, least squares, Scale option), Wrap (Landmarks input, no alignment unless Move Base onto Scan, on for saved graphs); Wrap's Viewer handle gone; Transform's prim move shared as nodes::moved_by; docs/wrap.md rewritten, docs/xms_wrap.png removed. (Simon)
- 03/12/2026: Release 0.5.14 (the regression baseline has Rray: displacement, from Simon's Wrap update). (Martino)
- 03/12/2026: Look Through lights (Camera::of_light, seeable; navigating moves the light: Viewer::drive_light, light_tool::place_light); openusd 0.1.4 removed, the fallback reader on xms_usd::openusd (0.8); node references checked: current (Simon's Wrap commit made them). (Martino)
- 03/12/2026: Look Through a light moved to the Light tool (eye button), camera menu cameras only; Node Graph selection selects the prims operators made (select_made_prims, prim_inspector::made_path). (Martino)
- 03/12/2026: Geometry Render Settings operator (NodeType::GeometryRenderSettings, core::render::geometry_rows, properties::render::geometry_rows); Definition::geometry; rray.json and arnold.json geometry lists. (Martino)
- 03/12/2026: Rray Subdivision Pixels per prim (geometry list) and a Global Override in Render Settings (Rray 0.3.18); Geometry Render Settings rows one line, greyed until ticked; example and its baseline (10 nodes). (Martino)
- 03/12/2026: Per-prim Subdivision Pixels read by Rray IPR (Rray 0.3.19: arrays of one); Param::optional and the Global Override tick; ticked_row with form::check and choice_widget. (Martino)
- 03/12/2026: Choices of more than two options as drop-downs (form::choices_as); drop-downs grey (hold_menu::HoldCombo). (Martino)
- 03/12/2026: Rray settings Bucket Size, Texture Footprint, Max Level, Curves, Threads (Rray 0.3.20; xms-rray rebuilds its pool); Bucket Order spiral, Filter Width 1 by default; drop-downs the grey of their lists. (Martino)
- 03/12/2026: Rray Texture Cache (MB) setting (rray:textureCache, Rray 0.3.21). (Martino)
- 03/12/2026: Release 0.5.15 (node reference made again). (Martino)
- 03/12/2026: Primitive Inspector lists curves' UVs in their own context. (Martino)
- 03/12/2026: Rray Hair material (rray_hair) with presets; Rray Hair Bounces and Curve Attributes settings (Rray 0.3.22). (Martino)
- 03/12/2026: IPR: shader inputs set for the first time applied live; Rray's previous scene let go before a reload (out of memory on big grooms). (Martino)
- 03/12/2026: Rray loads on a thread of its own, so each reload's USD stage is freed (memory grew at every IPR reload). (Martino)
- 03/12/2026: Rray Hair settings group: Soft Bounces and Far Field against hair noise (Rray 0.3.24). (Martino)
- 04/12/2026: Release 0.5.16 (Rray 0.3.24; node reference made again). (Martino)
- 04/12/2026: Rray's Soft Bounces and Far Field per prim, in Geometry Render Settings (Rray 0.3.25). (Martino)
- 04/12/2026: Rray Hair's Medulla, set by the Fur and Grey presets (Rray 0.3.26). (Martino)
- 04/12/2026: Rray Hair Samples; Ctrl+D duplicates nodes in every graph; copy and paste in MaterialX graphs; the file browser opens at the field's path. (Martino)
- 04/12/2026: Rray's hair settings named Hair Extra Samples, Hair Soft Bounces, Hair Far Field. (Martino)
- 04/12/2026: Release 0.5.17 (Rray 0.3.27; node reference made again). (Martino)
- 04/12/2026: Rray renders the Image Viewer through the Render Settings' camera again; Rray's MaterialX libraries bundled (Rray Hair grey in release builds). (Martino)
- 04/12/2026: Rray's Adaptive Sampling in Render Settings (Rray 0.3.29). (Martino)
- 04/12/2026: Rray Render Settings laid out again (Adaptive Sampling on by default, Ray Bounces, overrides); Threads 0 / N / -N. (Martino)
- 04/12/2026: Rray's Hair Extra Samples removed (no gain at equal time; Rray 0.3.31). (Martino)
- 04/12/2026: Release 0.5.18 (Rray 0.3.31; node reference made again). (Martino)
- 05/12/2026: Write USD makes names and paths valid USD (FBX materials broke flattened writes); Load FBX brings materials as Material prims and gives same-named nodes their own paths. (Martino)
- 05/12/2026: Load USD's MaterialX + Bind All: every material as a MaterialX operator, bound by one Material Binding. (Martino)
- 06/12/2026: Image Viewer in Imago renders its chosen camera, else the Viewer's view; the Viewer's render takes over cleanly after it; FBX test counts the Material prims. (Martino)
- 06/12/2026: Geometry Render Settings writes Scheme on every prim below a group; Properties list inherited primvars and where from. (Martino)
- 06/12/2026: Image Viewer: right-click Save Raw Image (EXR) and Save Image (as shown). (Martino)
- 06/12/2026: Rray 0.3.36: subsurface closer to Arnold, authored colours taken as the working space. (Martino)
- 06/12/2026: Rray 0.3.37 (its lock fixed). (Martino)
- 06/12/2026: Release 0.5.19 (Rray 0.3.37; node reference made again). (Martino)
- 06/12/2026: Release 0.5.20 (Rray 0.3.38: HDRI sun no longer capped). (Martino)
- 07/12/2026: → MaterialX (+ Bind All) makes standard MaterialX nodes from a UsdPreviewSurface network, wired. (Martino)
- 07/12/2026: → MaterialX + Bind All wires as the graph does (drawn and cooked). (Martino)
- 07/12/2026: Viewer right-click picks nothing (selection's menu, else the scene's); Create > Camera from View. (Martino)
- 07/12/2026: ICE sets a prim's transform and a camera's lens; Get Bounds / get_bounds; Frame Camera compound. (Martino)
- 07/12/2026: Viewer Camera tool (Lock View, Focus Point, DoF View); Create > Camera at the origin. (Martino)
- 07/12/2026: Rray 0.3.40: lens in millimetres, depth of field as the DoF View shows it. (Martino)
- 07/12/2026: Release 0.5.21. (Martino)
- 07/12/2026: Frame Camera test ignores the build stamp (failed on release). (Martino)
- 07/12/2026: Release 0.5.22. (Martino)
- 07/12/2026: An image's unsaid colour space is the rendering space (ACEScg), on screen and in conversions. (Martino)
- 07/12/2026: Viewer in the working space (ACEScg): one working space across Imago. (Martino)
- 07/12/2026: Image operators' multi-value parameters on one line. (Martino)
- 07/12/2026: Image operators drawn with round ends; Mask input on Colour Correct and Blur; Load Image with its preview. (Martino)
- 07/12/2026: Nodes move from anywhere on them; no rename by double-click; image operators centred, no freeze/ghost. (Martino)
- 07/12/2026: Double-click opens an operator's Parameters in a floating window; Settings > General chooses (or Go inside). (Martino)
- 08/12/2026: Parameters windows plain (title bar, cross, not docked); double-click: Go inside, else Parameters window. (Martino)
- 08/12/2026: Double-click defaults to Go inside, else Parameters window. Release 0.5.23. (Martino)
- 08/12/2026: F12 maximises the pane under the pointer; first node no longer jumps to the middle. (Martino)
- 08/12/2026: The Timeline a fixed bar along the bottom, no title. (Martino)
- 08/12/2026: Colour picker after Gaffer's (wheel, value bar, RGB/HSV/A rows, Cancel and OK). (Martino)
- 08/12/2026: Picker OK/Cancel close it; side bars reach the bottom, the Timeline between them; System Cmds. (Martino)
- 08/12/2026: Render operator (Imago Render, Scene Description, Custom; Local Submit; headless --node); Random ID shading; Show all geometry square; Write USD path $GDIR/$OPNAME.usda. (Martino)
- 08/12/2026: Rray writes its AOVs into its EXRs; RenderNode named so; Wireframe on Shaded square, off in Hidden Lines and Wireframe. (Martino)
- 08/12/2026: Half float AOVs toggle and EXR compression drop-down; Rray's EXRs follow both. (Martino)
- 08/12/2026: Local Submit refuses unsaved changes; files written report half channels and compression; AOV rows show their format. (Martino)
- 08/12/2026: Half float on and ZIPS compression by default. (Martino)
- 08/12/2026: Rray 0.3.41, Subsurface Guiding in Rray's Render Settings. (Martino)
- 08/12/2026: Rray 0.3.42, subsurface guiding always on; the Global Override taken out. (Martino)
- 08/12/2026: Rray 0.3.43, subsurface keeps its colour (as Arnold's). (Martino)
- 08/12/2026: Rray 0.3.44, subsurface at small radii keeps its colour (no warm tilt). (Martino)
- 08/12/2026: Release 0.5.24: RenderNode, colour picker, half float AOVs and EXR compression, Rray 0.3.44 subsurface. (Martino)
- 09/12/2026: Parameters windows for ICE and MaterialX nodes; wider P; Open frames; MaterialX no auto-dive; Scene Explorer tick boxes. (Martino)
- 09/12/2026: Settings > Viewer Start with (shading, Show all geometry); filled geometry toggles; MaterialX window stops growing. (Martino)
- 09/12/2026: Drop-downs edged in Dark schemes; D over the Viewer opens Settings > Viewer. (Martino)
- 09/12/2026: Rray 0.3.45 light path expressions; Light Group on lights; Light Paths AOVs. (Martino)
- 09/12/2026: Rray 0.3.46 Light Groups AOV, an AOV per light group adding up to the beauty. (Martino)
- 09/12/2026: Image operators: sliders and colour squares; Invert, Defocus; Reformat formats, black outside, clamp, preserve bbox. (Martino)
- 09/12/2026: Bar sliders on image ops; picker no longer closes on first drag; Reformat Fit None; Write Image matches the Image Viewer. (Martino)
- 09/12/2026: Image operators: dark grey slider bars; changed parameters dotted with a reset button. (Martino)
- 09/12/2026: Unique operator names in each graph (LoadUSD1, Merge1…), ready for the Python API. (Martino)
- 09/12/2026: Unique ICE node names, numbered from 1 as operators are. (Martino)
- 09/12/2026: Python API step 1: the xms module and xms --python, behind the python feature. (Martino)
- 09/12/2026: Python API step 2: Script Editor, startup scripts, callbacks and script menus. (Martino)
- 09/12/2026: Script Editor: callbacks replaced when run again, a floating-window button, the Python version by Imago's. (Martino)
- 09/12/2026: Script Editor: its own window, filling its space, its script saved with the graph. (Martino)
- 09/12/2026: Release 0.5.25: Python API steps 1 and 2, unique names, image ops, LPEs and Light Groups; README on Python. (Martino)
- 10/12/2026: Gather Database and Deadline plans in docs; CI tests with the python feature. (Martino)
- 10/12/2026: Python 3.13 shipped with Imago: ci/python.sh, build.rs, build scripts, workflows; python the default feature. (Martino)
- 10/12/2026: Release 0.5.26: Python 3.13 shipped with Imago; Gather Database and Deadline plans. (Martino)
- 10/12/2026: code colouring in ISL snippets and the Script Editor, as VS Code's Dark+ and Light+, and the line of a snippet that does not parse underlined as it is typed (`src/code_colours.rs`). (Claude)
- 10/12/2026: Scripting area (Settings > Interface): snippets and the Script Editor drawn as Dark (the default), Light or as the theme; a button at their top right switches Dark and as the theme. The theme's visuals made one function (`theme::visuals`). (Claude)
- 10/12/2026: Python API steps 3 and 4: keys, references, frames, variables; scene and image queries as NumPy; NumPy 2.3.5 shipped. (Martino)
- 10/12/2026: Python API step 5: ICE graphs (create, wire, set) and compounds by definition name, promoted parameters. (Martino)
- 10/12/2026: Arnold: Autodesk's analytics window (privacy settings) no longer opens when Imago starts Arnold (`AiADPDisableDialogWindow` before `AiBegin`). (Claude)
- 10/12/2026: Backdrops in the node graph (Tab > Organise > Backdrop): a titled, coloured box around the selected operators, moved by its title with what is on it, resized by its corner; title, description and colour in Parameters; saved with the graph and in History (`node_graph/backdrop.rs`). (Claude)
- 10/12/2026: Backdrops resize from each edge and corner, as a window. (Claude)
- 10/12/2026: Arnold: Autodesk's analytics (ADP) off in Imago's process (`ARNOLD_ADP_DISABLE=1` unless set): its worker thread aborted renders on Rocky Linux 8 (`free(): invalid pointer` in `libAdpIPC.so`). (Claude)
- 10/12/2026: Python docs: guide and generated reference, every docstring rewritten, a test for undocumented names; five example scripts under File > Examples > Python. (Martino)
- 10/12/2026: Arnold: Autodesk Analytics in File > Settings > Renderers > Arnold, off unless turned on: `ARNOLD_ADP_DISABLE` set as Imago starts, before Arnold is loaded (set before `AiBegin` it came too late), the environment's over it. (Claude)
- 10/12/2026: Release 0.6.0: Python scripting (steps 1 to 5, shipped Python 3.13 and NumPy, guide and reference), backdrops, code colouring; CHANGELOG lines for backdrops, code colouring and the Arnold analytics fixes. (Martino)
- 10/12/2026: Primitive Inspector, Properties: constant primvars the file authors (renderers' settings, `primvars:arnold:*`), on the prim and inherited from the prims above it, the nearest prim's; a mesh's unauthored schema values as schema defaults, as Houdini lists them. (Claude)
- 11/12/2026: imago.env: environment variables set as Imago starts, from the shipped file, the user's and $JOB's (the environment's over them unless a value adds to it); Arnold prints ARNOLD_ADP_DISABLE as the process has it and as it started with it. (Claude)
- 11/12/2026: Backdrops: Solid (filled with their colour) and Text Size in Parameters, outlined when selected. Settings > Renderers: each renderer's checks and errors only, where its definition comes from on the Definition tooltip; Viewport Render Settings moved to Viewer > Renderers. (Claude)
- 11/12/2026: Arnold: Threads -1 by default (every core but one, as Rray), so Imago stays responsive while it renders. (Claude)
- 11/12/2026: Release 0.6.1: inherited primvars in the Primitive Inspector, imago.env, solid backdrops and Text Size, Settings tidied (Viewport Render Settings in Viewer > Renderers), Arnold Threads -1. (Claude)
- 11/12/2026: Image Viewer: sRGB switch removed (the GPU path never used it; OCIO's View and Display do the work), sRGB's curve kept as the no-config fallback. (Martino)
- 11/12/2026: The Viewer shows the viewed image operator's image (Image Viewer controls, its own GPU slot per tab); nodes dropped or thrown onto the Viewer or Image Viewer get the view flag and go back where they were. (Martino)
- 11/12/2026: The Viewer's image saved from its right-click menu; the Image Viewer hides its render row while an image operator is viewed (kept while a render runs). (Martino)
- 11/12/2026: Documentation overhaul, batch 1: Getting started and Interface rewritten for artists coming from other 3D software, shorter and in tables (Welcome, Install, Your first scene, Examples, Glossary); interface.md is a short overview and the panes have their own pages (Panes and layouts, Node Graph, Parameters, Viewer, Scene Explorer and Primitive Inspector, Files and variables, Settings); Menus, Shortcuts, Navigation and Undo tidied; plans and developer notes moved to docs/dev/ (the vocabulary's reasoning among them), readme_backup.md removed; screenshots in docs/img/, labelled placeholders until taken; the docs' style written into LLM_instructions.md. (Claude)
- 11/12/2026: Documentation overhaul, batch 2: usd.md split into USD in Imago, Shapes and instancing, Editing primitives, Collections and variants, Materials, Cameras and lights and Writing USD; Edit Poly, Wrap, UV and Paint rewritten (Paint's Mesh Colors plan moved to docs/dev/paint.md); links and the Node Reference's category guide repointed; labelled screenshot placeholders. (Claude)
- 11/12/2026: Documentation overhaul, batch 3: ice.md split into ICE graphs, Reading and writing data, Scattering and instancing (the Forest graph node by node) and Places and neighbours; ISL rewritten around the Mountain snippet; isl-functions.md gains get_bounds and int in its index; Compounds rewritten for users, the design notes moved to docs/dev/compounds.md (source comments repointed); the ICE Node Reference's intro links the new pages; labelled screenshot placeholders. (Claude)
- 11/12/2026: Documentation overhaul, batch 4: keys.md takes the timeline (Keys, timeline and Curve Editor); mocap.md split into Clips and mocap and Characters and retargeting (Characterize, the conventions table, Retarget, Reach, Human Limits, Capture, Skin); Body Collide shortened for users; Rigging split into Rigging and Rigging machines and creatures; measurements and full workings moved to docs/dev/body-collide.md and docs/dev/rigging.md; the four still-valid screenshots moved into docs/img; the Node Reference's Animation and Mocap categories point to the new pages; uv.md's UV Editor is under the Window menu. (Claude)
- 11/12/2026: Documentation overhaul, batch 5: render.md split into Rendering, Image Viewer and live rendering, Renderers, Batch and farm rendering, and Images and compositing; rray.md rewritten for users, its plan moved to docs/dev/rray.md; MaterialX shortened, its library, USD network and checks moved to docs/dev/materialx.md; Colour rewritten; links, the Node Reference's Image and System Commands categories, and Settings' renderers-folder hint repointed. (Claude)
- 11/12/2026: Documentation overhaul, batch 6: python.md tidied (running a script as tables, no other software named); command-line.md lists XMS_PYTHONPATH, XMS_CACHE_DIR and the settings files it missed (imago.env, viewer_defaults, double_click, scripting_area, image_viewer_command, arnold_options, arnold_analytics, script_editor_before_example); the 46 docs/xms_*.png no page uses deleted. (Claude)
- 11/12/2026: docs/examples.md removed (File > Examples describes each example itself); its example files, credits and the fetched-on-demand table moved to docs/dev/examples.md, the download dialog's screenshot to docs/img/examples-download.png; links to it taken out of Welcome, Your first scene, Menus and the contents. (Claude)
- 11/12/2026: Release 0.6.2: the documentation rewritten (Getting started, Interface, USD, Modelling, ICE, Animation, Rendering, Scripting; a page per area, tables, labelled screenshot placeholders; plans and notes in docs/dev/; Examples page and unused screenshots removed); the Viewer shows image operators and saves its image; nodes dropped or thrown onto a viewer get the view flag; the Image Viewer's sRGB switch removed. (Claude)
- 14/12/2026: Colour picker on the compositing nodes' Gain, Offset and Colour rows no longer closes when the row splits into R, G, B (or joins back): the swatch's id comes from the row's name, not egui's widget count. (Claude)
- 14/12/2026: Motion blur and depth of field: Render Commons turns them off for Rray too (rray:motionBlur, rray:depthOfField written off, as Arnold's ignore flags); Rray's Camera group removed, its two switches moved to Global Override as optional overrides; hints and docs (render.md, rray.md) say so. (Claude)
- 15/12/2026: Release 0.6.3: Render Commons is the one place to turn motion blur and depth of field off, Rray included (Rray's Camera group moved to Global Override); the compositing nodes' colour picker stays open when a row splits into R, G, B. (Claude)
- 15/12/2026: Renderer settings on lights: definitions get a `lights` list (a setting's `types` keeps it to some UsdLux types), the Light operator a Renderers tab per renderer with ticked rows, kept across a type change; Arnold's list added (names unconfirmed), Rray none yet; docs (cameras-and-lights.md, renderers.md). (Claude)
- 15/12/2026: Light operator's Renderers: none chosen to start with (a light shows only USD's values), Rray always listed (no settings yet, says so), a chosen renderer clicked again hides its settings. (Claude)
- 16/12/2026: Edit Primitive's Light type gets the Renderers group (definitions' `lights` for the light's type, Rray listed, none chosen to start with); changed values are overrides written on the light, as its USD values are. Docs (primitives.md, cameras-and-lights.md). (Claude)
- 16/12/2026: Edit Primitive of a light or camera: the Light (yellow) or Camera (grey) colour, and named edit_<prim> when made from the Viewer, Scene Explorer or Selection bar (its own or an earlier edit_ name replaced, a typed one kept); its Type set from the prim on making. (Claude)
- 16/12/2026: Edit Selected on another light or camera: its own Edit Primitive (an empty one editing a light or camera is reused only for the same paths), lights of one name numbered edit_Area_003_2, _3. (Claude)
- 16/12/2026: Release 0.6.4: renderers' settings on lights (Light operator and Edit Primitive, Arnold's list), Edit Primitives of lights and cameras coloured and named after them, one each; docs test anchor fixed. (Claude)
- 16/12/2026: Rray's definition gets Volume Bounces (rray:volumeDepth, Ray Bounces group) for its volumes; docs/rray.md says volumes render. (Claude)
- 16/12/2026: Rray Volume (rray_volume) added to the MaterialX library (bxdf/rray_volume.mtlx, Rray's copy the same) with presets Smoke, Soot, Steam, Cloud, Dust; docs/rray.md. (Claude)
- 16/12/2026: Rray Volume: emission inputs (emission mode none/channel/blackbody, emission, colour, channels, temperature scale, Kelvin, physical); its presets removed; docs/rray.md. (Claude)
- 16/12/2026: Release 0.6.5: Rray 0.4.0's volumes (Rray Volume, ai_standard_volume read, fire), Volume Bounces. (Claude)
- 17/12/2026: Rray Volume's Multiple Scattering renamed Multiple Scatter Approx (both mtlx copies); volumes picked, box-selected, outlined and framed in the Viewer by their box's edges (pick.rs glyph_lines, has_glyph). (Claude)
- 17/12/2026: New MaterialX materials start with open_pbr_surface (Graph::open_pbr_surface), first in the node menu; docs/materialx.md. (Claude)
- 17/12/2026: Viewer textures: Texture Size and Texture Memory settings (viewport/textures.rs size(), budget(), fit(), release_unused(); upload_texture skips top levels), Memory overlay line; normals by the cofactor matrix in shaders.wgsl; docs (settings.md, materials.md). (Claude)
- 17/12/2026: Textured mode: texture paths expanded and resolved from $GDIR (material.rs texture_path); textures that fail keep why (textures.rs Failed(reason), failures()) and show as N not shown by the Viewer menu. (Claude)
- 17/12/2026: TGA textures read in the Viewer (format by extension first, textures.rs read_why); errors to the terminal too (src/errors.rs report(), from status_label's Bad lines and texture failures), the rule in LLM_instructions.md. (Claude)
- 17/12/2026: Viewer material record: Look gains transmission, its colour, and roughness, metallic and normal maps (types.rs, Default); xms-matx preview reads transmission for OpenPBR and standard_surface; scene.rs look_draw() and a Shade per copy (location 10, INSTANCE_FLOATS 28); shaders.wgsl draws a roughness-sized Blinn-Phong key highlight (roughness map at binding 4) and tinted see-through transmission; the MaterialX example gains glass. (Claude)
- 17/12/2026: Textured mode bakes a MaterialX graph's base_color over UV (new src/viewport/bake.rs: rray_mtlx compile_in into ACEScg, UV-only check, run per texel with rayon; 256 px on its own thread, Texture Size on one worker taking the newest after 250 ms); textures.rs claim()/finish()/forget()/failed() so bakes share the texture cache; Material::from_graph sets the baked colour map under xms_matx Preview's new color_weight; the MaterialX panel says when and why a colour isn't baked; rray-mtlx a direct dependency. (Claude)
- 17/12/2026: .tx textures: textures.rs read_tiff() with the tiff crate (now a direct dependency) reads the smallest mip level at least Texture Size, planar TIFFs put together chunk by chunk (read_planes; tiff 0.10 reads one plane only), alpha with ExtraSamples 1 unpremultiplied; test files made with maketx in tests/textures. (Claude)
- 17/12/2026: Release 0.6.6: Textured mode's materials (texture budget, roughness highlight, transmission, baked MaterialX colour, .tx and TGA), OpenPBR by default, volumes picked in the Viewer. (Claude)
- 17/12/2026: EXR textures read at the size shown (textures.rs read_exr(): exr block API, the first part with R,G,B, its mip level picked, other images box-averaged block by block into the output; exr a direct dependency); the image crate's 512 MB limit lifted for full decodes (ImageReader no_limits). 8K scan-line half EXR: 2.0 s / 1.55 GB before, 1.1 s / 36 MB after; mipmapped 0.06 s. (Claude)
- 17/12/2026: Image Viewer: Render pressed while render meshes or stages are read waits (ImageViewerState.waiting, usd_scene::loading_for_render) and starts by itself; Stop cancels; ready_to_render's messages no longer say try again (Write USD adds write again). (Claude)
- 17/12/2026: Release 0.6.7: Rray 0.4.1 (environment through glass by MIS: irises lit from an HDRI's dim side), EXR textures at the size shown, Render waits for the render geometry. (Claude)
- 18/12/2026: Node graphs: delete_selected pulls each node out of its wires first (pull_out), so a chain stays joined (scene, ICE, MaterialX); dragging an empty input carries it (the carrying list Ctrl+drag uses) to an output, a wire drawn backwards; Escape drops it. (Claude)
- 18/12/2026: Node graph wires: graph_ports::wire_h (handles from the distance across and up/down; two joined curves for a wire going back left) used by ICE and MaterialX, graph_ports::across for the Node Graph's side ports; graph_ports::Cut: X held and a line dragged cuts the wires it crosses (lines_cross), in all three graphs, the box selection held off meanwhile. (Claude)
- 18/12/2026: Node Graph: the wire being drawn from a side output ends going across (or as the input under the pointer takes it), and one drawn backwards into a side input leaves the pointer going across. (Claude)
- 18/12/2026: Release 0.6.8: node graph work (delete keeps a chain joined, wires drawn backwards, X cuts wires, left-to-right and side wires bend well). (Claude)
- 18/12/2026: README Structure: Compounds and Images lines. (Claude)
- 18/12/2026: Rray pinned to main after 0.4.1 (ca936f8): motion blur on deforming curves; Imago already writes curves' points at shutter open and close. (Claude)
- 18/12/2026: Sequence playback (plan steps 1 and 2): xms_image::read_packed (beauty only, packed RGBA half or bytes, averaged down by the proxy, decoded on the caller's thread; full-size EXR halves copied as bits); src/playback_cache.rs (own threads, read-ahead from the playhead round the loop, budget, stand-in Images whose pixels image_gpu finds by packed_for and writes into a reused Rgba16Float/Rgba8Unorm texture); views take frames from it while playing (image_viewer playing_frame), timeline set_transport/holding and a green kept bar, thumbnails and the Parameters panel read nothing while playing; Proxy menus and Settings > Viewer > Playback. (Claude)
- 18/12/2026: Gather Assets step 1a: src/core/gather.rs (folder pattern walker with {fields}, {version} digits and repeated fields matching; JSON/CSV manifests; grouping into items with versions; Refresh changes; resolve with Off, Pin, Location overrides and items added by hand; snapshots per expanded query); NodeType::GatherAssets cooked by load_stage per item and Merge, cook key on the files' stamps and the frame when one moves; its panel; examples/shot and the Gather Assets: a shot example; docs/gather.md. (Claude)
- 18/12/2026: Release 0.6.9. (Claude)
- 18/12/2026: Python: the #[getter]s of Node, Parm, Job, Scene, Prim, Image, IceNode and IceParm made methods, Node's name setter made set_name(); tests, assets/python scripts, docstring examples, the guide and the reference updated; reference.py no longer sorts properties first. (Claude)
- 21/12/2026: build-macos.sh --app: an Imago.app wrapper (Info.plist, icon from assets/icon.png with sips and iconutil, a program that execs the built binary where it is), started with open -W --stdout/--stderr to the terminal. Not run on a Mac here. (Claude)
- 21/12/2026: build-macos.sh --app makes xms-imago.app (its program xms-imago), not Imago.app. (Claude)
- 21/12/2026: 41 docs screenshots taken in Imago on macOS (Light theme, cropped to their panes, the window and the operator buttons labelled), placeholders replaced, a few captions matched to what is shown; graph_io::clear clears backdrops and the selected one, with a test. (Claude)
- 21/12/2026: ice::ui::spread moves overlapping nodes down (node_size from layout), run on the ICE graphs an example builds; test every_example_ice_graph_has_no_overlapping_nodes; form rows cut a long label with an ellipsis and name it in the tooltip; Settings label renamed, docs updated. (Claude)
- 21/12/2026: Release 0.6.10. (Claude)
- 22/12/2026: openusd 0.9: fork branch xms reset to upstream main plus one commit (process-wide sdf::LayerRegistry::register_format, test in tests/process_formats.rs); time-samples commit 845df90 dropped, upstream reads n frames in linear time (ignored test xms-usd/tests/animated_usdc_speed.rs); vt::Array in place of Vec, usdc under sdf, FileFormat::write takes FileFormatArgs; rust-version 1.96. (Claude)
- 22/12/2026: xms_geo::curve: curves evaluated by basis and wrap (polyline, moved from strands.rs, which now calls it) and measured along what is drawn (length_and_u); intrinsic:curveu and intrinsic:length use it. (Claude)
- 22/12/2026: xms_geo::curve::Drawn (u by length, step_at, basis weights incl. pinned phantoms and periodic); xms-ice surface searches curves along Drawn's line (built in parallel, lazily), uv_of gives curveu-style u, weights by basis; tests weights_put_a_place_back_on_the_drawn_curve, a_cubic_curve_is_searched_as_drawn. (Claude)
- 22/12/2026: Scatter on Surface on curves: Surfaces::scatter by segment length of the drawn line (one draw per place), compile allows Curves, Normals fall back to intrinsic:tangent; test curves_are_scattered_along_their_length_as_drawn. (Claude)
- 22/12/2026: Add Points ICE node: xms_ice::Op::AddPoints (Execute, Object graphs; positions array, widths) -> Ran::points (AddedPoints); the ICE operator makes a Points prim per node beside/at its path (made_path, shared with instanced); test add_points_adds_the_scattered_points. ice-nodes.json not regenerated. (Claude)
- 22/12/2026: Add Points carries the scattered primitive's attributes when Positions are wired straight from Scatter on Surface (PointsPlan::carried, AtLocation reads; first of a name by point, corner, face, object; P, lists, tokens skipped), curveu from each place's U on curves; AddedPoints::attributes set on the points prim, widths over them; tests added_points_carry_the_surface_attributes, points_added_on_curves_carry_curveu. (Claude)
- 22/12/2026: primvars_view keeps N for points and curves (only a polygon mesh's view holds normals); the inspector's Point tab shows an N primvar when the view has no normals; from_mesh gives an N primvar Role::Normal; test points_and_curves_keep_their_normals_in_the_view (not run here). (Claude)
- 22/12/2026: Mesh Colors step 1: xms_geo::mesh_colors (Layout: levels per face, edges at their faces' coarsest level, finer faces blend; MeshColors: from_points, value_at, nearest_at, resampled; level_for by density and max level); Geo keeps channels by name (mesh_colors, set_mesh_colors sets the point attribute too, unread once the topology changes); docs/dev/paint.md Mesh Colors plan in detail. (Claude)
- 22/12/2026: Mesh Colors step 2: Paint Attribute's resolution (core::paint::Resolution: Mode, Density, Max Level dropdown); apply puts each channel on a polygon mesh as Mesh Colors from the point values at levels from world size (paint::levels); test mesh_colors_mode_puts_mesh_colors_on_the_mesh (not run here). (Claude)
- 22/12/2026: Mesh Colors step 3: the brush paints samples (Surface::samples: sample positions and normals in the world, KdPointTree; dab/flood unchanged); PrimPaint keeps levels and samples (set_samples, samples_for resamples at other levels); .mcol XMSMCOL2 with levels and samples, XMSMCOL1 still read; Viewer targets keep a layout per resolution; Paint Attribute always starts in Points. Test painted_samples_come_out_and_are_kept (compiled, not run here). (Claude)
- 22/12/2026: Mesh Colors step 4: Layout::grid (each face's grid as small triangles, wound as the face; test a_grid_covers_its_face); PaintShow carries levels with sample values (kept and stroke); viewer::scene::sample_grids draws them coloured (floats blended, IDs nearest). (Claude)
- 22/12/2026: Mesh Colors carried to a remodelled mesh: PrimPaint keeps the polygons painted (set_samples), samples_for transfers through xms_ice::closest_places on the mesh at rest (blended; nearest for IDs); apply reads the paint as painted, the point attribute from the corner samples; .mcol XMSMCOL3; test mesh_colors_follow_a_remodelled_mesh (compiled, not run here). (Claude)
- 22/12/2026: Form::slider and slider_u32 use SliderClamping::Never and keep the range's start as a floor (typed values past the end kept); the Viewer's paint show falls back to the prim's own Mesh Colors or point attribute (PaintShow::channel) when the values kept are not of its points. (Claude)
- 22/12/2026: Points strokes on a remodelled prim start from the carried values (PrimPaint::values_on), not the default, which wiped the old strokes on commit; test painting_a_remodelled_prim_keeps_what_was_painted (compiled, not run here). (Claude)
- 22/12/2026: Mesh Colors caching: paint::memo keeps transfers and resamples (keyed by the painted values' Arc, kept alive, topology, levels, points, ID-ness; last 16), layout_of keeps layouts (last 8), viewer::scene::grids keeps each mesh's grid geometry and places (last 4) so a stroke only recolours. (Claude)
- 22/12/2026: Mesh Colors speed: measured (xms-ice/tests/mesh_colors_speed.rs, ignored: 160x160 grid 20 across at density 10 is 103k samples, every step under 15 ms, the remodel search 42 ms); the Viewer's cost was a vertex per triangle corner (~615k, 22 MB a dab): sample_geometry draws a vertex per grid point with smooth normals, colours written into a kept buffer; places_on keeps the remodel search for all channels; MeshColors::value_with/nearest_with. (Claude)
- 22/12/2026: Mesh Colors step 6: exec Source and MeshCol carry the attribute's MeshColors (point floats and ints); at_location and at_sample read them at places (ints nearest); scatter_painted weights by the value where a place lands (candidates by area x highest sample, accepted by value/highest, the same for a seed); test mesh_colors_are_read_at_places. (Claude)
- 22/12/2026: Mesh Colors step 7 (writing): usd_write::mesh_colors writes per channel uniform uchar[] xms:meshColors:<name>:levels and float[] xms:meshColors:<name> on the mesh (in the layer, not an asset path: .mcol files are content-named and cleaned on save); test mesh_colors_are_written_on_the_mesh (compiled, not run here). Reading back next. (Claude)
- 22/12/2026: example Paint: a stone path in Mesh Colors (paint_stone_path: 12x12 grid 30 across, Mesh Colors density 8 max level 5, samples painted from their world positions, Path ICE graph scattering stones and flowers by density and biome). (Claude)
- 22/12/2026: curves' drawn lines made one after another, not in parallel inside their OnceLock (a rayon task waiting in it could run another asking for the same lock on the same thread); regress::all prints each example's name to stderr (--nocapture shows where a run is). (Claude)
- 22/12/2026: Python test a_graph_is_built_saved_and_opened_again compares real paths (macOS's temp folder /var is a link to /private/var, and xms.open canonicalises). (Claude)
- 22/12/2026: Release 0.6.11. (Claude)
- 23/12/2026: release workflow drops the macos-x86_64 build (Intel Macs stop at macOS 26; the job kept failing for want of a hosted Mac runner); install and release docs updated; ci/python.sh still knows Intel Macs for building from source. (Claude)
- 23/12/2026: README says Intel Macs build from source; Release 0.6.12. (Claude)
- 23/12/2026: groom plan agreed (docs/dev/groom.md): one Generate Curves operator (guides wired in: interpolated; else along the normals or a painted direction) in place of Hair Generate and Plant Curves; the foundation first (root places, stable IDs, frames); the deformer is Martino's; branch core/groom. (Claude)
- 23/12/2026: groom step 0a: xms_geo::roots (roots: about Count roots, per-polygon candidate sequences kept by density, key = polygon + candidate number, Root::id a hash of it; root_frame: the skin's normal, tangent along U; curve_frames: double-reflection rotation-minimising frames); 6 tests. (Claude)
- 23/12/2026: groom step 0b: roots::put_roots (rootPolygon, rootIndex, rootParamUV, id, rootNormal, rootTangent per curve), roots::frames_along (from rootNormal, else up), intrinsic:frameNormal and intrinsic:frameBitangent on curves; test curves_keep_their_roots_and_frames_start_there. (Claude)
- 23/12/2026: groom step 1: Generate Curves (core::groom: grow from xms_geo::roots, density and length map read as Mesh Colors or blended point values, straight along the skin's smoothed normals, widths, put_roots; generate adds a BasisCurves prim per picked skin beside it); Groom category in the add menu; docs/groom.md; tests curves_grow_from_the_skin, curves_are_added_beside_their_skin (compiled, not run here). (Claude)
- 23/12/2026: groom step 2: Generate Curves guided (core::groom::Guides: guides into the skin's space, shapes in the skin's frame at the closest place to their roots, resampled by length; blended by 1/d^2 over the nearest Guides within Radius; rebuilt in each root's frame; Length a multiplier); settings default for older graphs; test curves_follow_their_guides. (Claude)
- 23/12/2026: groom step 3a: Groom Session (core::groom_session: layers of offsets per curve key in the root frame, deleted keys, styled, keep_curves, freeze, keep_stroke; viewer/groom.rs: screen-space brush Comb, Length, Cut, Smooth, Lift, Delete with live writes, one history step per stroke; panel; cook key ignores the brush); tests strokes_are_kept_by_key_in_the_root_frame, deleting_and_freezing. (Claude)
- 23/12/2026: groom example: Groom group in the Examples menu; groom_pig_head (Head, Scalp painted by examples::scalp from normals and height, Guides from groom_hair.abc GRM_guide, Style_Guides and Touch_Up Groom Sessions, Hair Generate Curves 20,000 at width 0.004 guided by 3); test groom_pig_head_grows_hair; docs/groom.md trailing blank line. (Claude)
- 23/12/2026: groom: Groom Session renamed Interactive Groom (NodeType::InteractiveGroom, serde alias GroomSession); its brush shares Paint's on and off (B on, Q W E R off, on when newly selected) and B and a drag sizes it; viewer/groom.rs end_stroke. (Claude)
- 23/12/2026: groom: Interactive Groom Plant (groom::plant: one curve at a face and place, blended from Guides or along the normal; groom_session: Planted kept per layer by curves prim path, numbered below 0 for keys of their own, with_planted adds them with their nearest curve's attributes, styled takes the prim's path, freeze merges them, zero rootTangent read as missing; viewer: skins from both inputs, plant_at on click; Skin input; Plant Length; the example wires Head into Style_Guides' Skin); test planted_curves_join_and_take_strokes. (Claude)
- 23/12/2026: groom: Plant without curves coming in (Session::made: a curves prim per skin, apply adds it placed as the skin, widths 0.01; empty_curves; viewer all_targets so strokes reach them); Plant Shape (Normal by default, Blend), Plant Points; test planting_on_a_bare_skin_makes_its_curves. (Claude)
- 23/12/2026: groom: Interactive Groom Snake (groom_session::snake: straight past reach, else FABRIK from the current pose with the root fixed, tail following; viewer: grab_nearest on press, snake_step each frame with Strength as follow rate, repaint while held); Groom category colour warm brown (#D2A087 at 80%); test snake_keeps_its_lengths. (Claude)
- 24/12/2026: groom: Snake's cursor a small ring (SNAKE_RING), the point it would grab (within SNAKE_REACH) and its curve lit before and during the drag (light; hover cache by the node's cook key); Viewer::shown; Guides.roots and Planted::key taken out (unused). (Claude)
- 24/12/2026: groom: Snake Comb (Tool::SnakeComb, listed after Comb; viewer: Grab list in place of one, grabs() picks one curve for Snake or each in the brush with falloff for Snake Comb, snake_step over them, up to LIT curves lit). (Claude)
- 26/12/2026: groom: Scraggle and Frizz operators (core::groom_fx: each_curve with RMF frames and ids, on_curves, scraggle by 3D Perlin of position with per-curve offset by correlation, frizz by Perlin along arc length in the frame's normal and bitangent, keep_lengths); in the pig example; Interactive Groom's cook key includes its made prims; tests scraggle_keeps_roots_and_lengths, frizz_picks_its_curves. (Claude)
- 26/12/2026: ramps in operators' Parameters: Rows::ramp with ramp::float_ramp; groom_fx::ramp and ramp_at; Scraggle and Frizz Root and Tip replaced by a Profile ramp. (Claude)
- 26/12/2026: groom: Clump operator (core::groom_clump: Spines in the hair's space with a k-d tree of roots, nearest spine per hair, pull to the spine's point at the same fraction of length by tightness, profile ramp and per-clump variance, strays, radius only, preserve length, clumpId); in the pig example with Clump_Spines; test hairs_meet_their_spine. (Claude)
- 26/12/2026: fix: paint::point_normals honors left-handed meshes (curves grew into the pig's head); paint::skin_normals uses a skin's own normals (point, or corner averaged) else those; groom uses it; test curves_grow_out_of_a_left_handed_skin. (Claude)
- 26/12/2026: normals: paint::point_normals now xms_geo::frames::Polygons::point_normals (the Normals node's), one way for a Geo's normals; the viewport's MeshData::compute_normals and landmarks' are still their own (on the view's turned polygons). (Claude)
- 26/12/2026: groom: Clump's Shape tab (Shape: Spines::curled in RMF frames from rootNormal, flatness along the root normal and twist in the plane square to the spine, per-clump variance; form::tabs in the panel); test flatness_and_curl. (Claude)
- 26/12/2026: groom: Generate Curves Look tab (width_profile ramp into per-point widths) and groomSkin on its curves (groom::skin_of finds it, else the mesh beside); Clump grows spines when none are wired (grown: roots by count and density on the skin, each the mean of the nearest hairs of its point count, rooted there, the skin's normal from root_frame); test clumps_grow_on_the_skin. (Claude)
- 26/12/2026: groom: Masking (core::groom_mask: Mask of Layers, values per point with skin reads at roots by groomSkin, blend with preserve length, masked; on Clump, Scraggle, Frizz; mask_tab in the panel; on_curves passes the prim and scene); tests layers_combine, random_and_blend, a_mask_painted_on_the_skin. (Claude)
- 26/12/2026: groom: Visualise Mask (Mask::show, not saved nor cooked; viewer/groom_mask.rs draws the operator's curves in the overlay coloured by the mask on its input, kept by cook keys); fix: a second mask layer's Source menu was the first's (same id), each layer now in its own id scope. (Claude)
- 26/12/2026: groom: Groom Mask operator (groom_mask::GroomMask, write: the mask's values as a point float attribute by name; Visualise Mask on it too); test groom_mask_is_read_by_name. (Claude)
- 26/12/2026: viewport: curves coloured point by point (strands::coloured_lines, Geometry::coloured_strands, scene::StrandColours in Inputs and the scene key); Visualise Mask colours the curves drawn (Viewer::mask_colours) in place of overlay lines over them, which flickered; test coloured_lines_blend_along_the_curve. (Claude)
- 27/12/2026: viewport: Display Attribute colours curves along them (attributes::Drawn::strands per control point, from point, per-curve or object values; scene draws them coloured, Visualise Mask first); test curves_are_coloured_along_them. (Claude)
- 27/12/2026: viewport: Curve Shading (display::curve_shading, Shading menu, Settings > Viewer curve_shading; strands::ribbons and Geometry::ribbons, Kind::Ribbons, MeshDraw::ribbon; gpu ribbons pipeline; vs_ribbon turns two vertices per point to the eye at least a pixel wide, fs_ribbon Kajiya-Kay with roundness and root darkening); shaders validated with naga 30. (Claude)
- 27/12/2026: viewport: ribbons follow curves' widths (read from the widths primvar, where curves keep them; MeshData::widths is points'); Curve Shading's HairLook (colour, highlight, highlight width as a power, root darkening) in Settings > Viewer, kept in curve_shading.txt, passed in the ribbons' instance shade; test ribbons_follow_the_widths_primvar. (Claude)
- 27/12/2026: groom: Draw Curves operator (core::draw_curves: strokes as skin places, resampled evenly, lifted along the normal by distance along the skin, put_roots, groomSkin; viewer/draw_curves.rs: drag on a skin with B on, the stroke drawn on screen, its places found at release); test a_stroke_is_a_curve_on_the_skin. (Claude)
- 27/12/2026: groom: Draw Curves' Lift 0.1 to start and a Prims Location tab (the viewer tool draws on the picked skins); Show Guides (Generate) and Show Spines (Clump, groom_clump::shown_spines) drawn on top while selected (Viewer::aux_lines); test spines_shown. (Claude)
- 28/12/2026: groom: Show Guides and Show Spines on by default, drawn as flat unlit ribbons 3 pixels wide among the hair (scene Inputs aux, AUX shade, vs_ribbon/fs_ribbon shade.w) in place of on-top lines; groom_clump::clump_colour, a colour per clump for spines and for clumpId in Display Attribute (Look::Clump); shown_spines gives each spine's clump number. (Claude)
- 28/12/2026: viewer: Show menu in place of Movie (viewer::Show per Viewer: meshes, bones, curves, guides; Lights drives lights_hidden; scene and picking skip what it hides; in the scene key); Export Movie moved to File and the timeline's right-click menu (movie::menu, take_asked). (Claude)
- 28/12/2026: groom: guides and spines shown for every Generate Curves and Clump upstream of the display node with its toggle on, not the selected one (aux_curves walks from view_flag; skips bypassed; one key over their cook keys). (Claude)
- 28/12/2026: groom: spines one colour (cyan, SPINE), clumpId keeps a colour per clump; viewer: the origin label an overlay setting (info::Shown::origin, off to start). (Claude)
- 28/12/2026: groom: Lift operator (groom_fx::lift: a rigid turn about the root towards the root normal, stopping upright or flat; lifted, lift_curves with the mask at each root; Visualise Mask); Draw Curves' lift in degrees (lift_degrees, 5 to start), rigid, after resampling, masked by a Masking tab; tests lift_is_rigid and the draw test lifted 45 degrees. (Claude)
- 28/12/2026: groom: Length operator (groom_fx::Length, LengthMode Scale and TrimExtend, lengthen, along_to resampling the same count, length_curves with per-curve factor from multiplier, min, max and variance, masked at roots; Visualise Mask); test length_both_ways. (Claude)
- 28/12/2026: groom: Interactive Groom renamed Groom Brushes (NodeType::GroomBrushes, serde aliases InteractiveGroom and GroomSession; the coming container will save as GroomStack). (Claude)
- 28/12/2026: groom: Groom Brushes Draw tool (Tool::Draw, Brush.draw_lift; draw_curves::drawn lays a stroke's places on the skin and lifts it; viewer skin_hit, home and keep_curve shared with Plant). (Claude)
- 28/12/2026: groom: Interactive Groom container (NodeType::GroomStack, core::groom_stack with StackLayer holding a NodeType, kinds, add, shift, remove, layer_inputs; evaluated as one chain with the Skin input to Groom Brushes layers; properties::groom_stack layer list; groom panels moved into ui::groom_rows to be shared); spec recorded in docs/dev/groom.md; test layers_add_shift_and_remove. (Claude)
- 28/12/2026: groom: Interactive Groom sub-layers (StackLayer.sub and open, At paths, add_sub, sub_kind, run() feeding sub-stacks to second inputs) and an XGen-like tree panel (toolbar, framed rows with eye, fold, tree lines, selected layer's parameters below). (Claude)
- 28/12/2026: groom: Interactive Groom step 6 (groom_stack brushes, brushes_mut, input_of, key_before; viewer groom tool brushes the selected Groom Brushes layer on what the layers above make; aux_curves draws stack guides and spines); tree panel fixes (labels no longer selectable so rows select, 5-row room, empty click deselects, tab indent). (Claude)
- 28/12/2026: groom: Guides::blend reworked (shapes kept in skin space with root normals, turned by the least rotation between normals instead of the per-polygon U tangent frame; Franke-Little Shepard weights over count+1 neighbours; segment lengths blended); Interactive Groom tree follows dark fields. (Claude)
- 29/12/2026: groom: Generate Spines (NodeType::GenerateSpines, groom::spines_preset, spines, generate_spines); Clump's grown spines use it (groom_clump::spine_settings); test grown_spines_match_generate_spines; spine and sub-clump spec in docs/dev/groom.md. (Claude)
- 29/12/2026: groom: Interactive Groom Spines (grown) (StackLayer.grown; groom_stack sub_start, second_input used by run, input_of and aux; tree grown_row). (Claude)
- 29/12/2026: groom: sub-clumps (Clump id_attribute, within; Spines groups and nearest_in, within(); Generate within and missing_parents; grow_guided split into roots_of and grow_at; Display Attribute colours clumpId*); test sub_clumps_stay_within. (Claude)
- 29/12/2026: groom: Interactive Groom sub-clump defaults (GroomStack::add sets id_attribute and within below other Clumps; test clumps_below_clumps_are_sub_levels); paler SPINE_SUB for Clumps with Within. (Claude)
- 29/12/2026: groom: Clump tightness default 1.0; Preserve Length via lengthen(TrimExtend) to the hair's length instead of keep_lengths; Visualise Mask for the selected Interactive Groom layer (input_of); aux key includes stack layers' show toggles. (Claude)
- 29/12/2026: groom: multi-core (groom_fx each_curve on rayon, each_curve_with returning a value per curve for Clump's ids; grow_at and Guides::new on par_iter; reader Send + Sync). (Claude)
- 29/12/2026: groom: Interactive Groom layer cache (groom_stack::run keys each layer by fingerprint of its input, skin and base chained with each layer's serde; grown spines cached likewise; 24 results kept, most recent first). (Claude)
- 29/12/2026: groom: Collide (core::groom_collide: Sdf built from closest_places on a grid, signed by the skin normal, trilinear, gradient for the push; kept per skin; collide() with Follow carry; NodeType::Collide wired, layer kind; groom_fx::curve_starts); test hair_comes_out_of_the_skin. (Claude)
- 29/12/2026: groom: Bend (groom_fx Bend, bend, bend_curves; NodeType::Bend wired, layer kind; test bend_curls_towards_the_skin); Clump stray_pull (strays pulled loosely, unshaped). (Claude)
- 29/12/2026: groom: spines only where the hair is (Generate.reach; groom::where_hair filters roots by distance to hair roots and rescales Count; Clump uses its radius as reach). (Claude)
- 29/12/2026: viewer: sub-pixel hair (vs_ribbon passes pixel coverage as negative shade.w; fs_ribbon outputs it as alpha; ribbons pipeline via pipeline_full with alpha_to_coverage, no blend, colour-only writes). (Claude)
- 29/12/2026: viewer: thin hair picks its samples at random per fragment (fs_ribbon sample_mask via hair_mask; alpha to coverage off) so overlapping hairs accumulate; floor 0.15. (Claude)
- 29/12/2026: groom: spine colours by clump level (clump_level; SPINE blue, SPINE_2 green, SPINE_3 purple, half width via vertex alpha in vs_ribbon); Clump preserve_length default false; bend() per segment towards -normal in its own plane, capped at pointing straight there. (Claude)
- 29/12/2026: viewer: level 1 spines a deeper, saturated blue (SPINE [0, 0.04, 0.9]). (Claude)
- 29/12/2026: groom: plan for grooming as an ICE graph recorded in docs/dev/groom.md; GroomStack shown as Interactive Groom (Layers), kept unchanged. (Claude)
- 30/12/2026: groom: groom nodes in ICE, step 1 (IceGraphNodeType::Groom holding core::groom_ice::GroomOp; groom_ice::run splits the Execution Ports into engine stretches and groom steps, wired values by a SetData run to object attributes, Blend, per-step cache; prim_beside makes the curves prim; take_groom in the ICE operator); test groom_steps_match_the_scene_operators. (Claude)
- 30/12/2026: groom: ICE groom nodes pass strands (groom_ice sockets/Takes; Strands output; node_step and strands_in evaluate wired groom chains once each; Guides into generate, Spines into clump; GenerateSpines as a groom node); prim_beside keeps widths (to_mesh, not lean). (Claude)
- 30/12/2026: groom: Interactive Groom on ICE (NodeType::Ice groom flag, made as an Object graph; IceGraphNodeType::Groom on; groom_ice run skips off nodes and starts side chains from the groom; properties::groom_graph tree over the graph); test the_tree_edits_the_graph. (Claude)
- 30/12/2026: groom: Generate Spines shares Generate Curves' panel (groom_rows arm for both, spines adds Within, Reach, Points from 0); Clump Count and Density greyed when its spines come in (spines_wired temp flag set by the scene node panel, the layer tree and the ICE node panel). (Claude)
- 30/12/2026: groom: Interactive Groom locked (dive_of none), Pane::InteractiveSession drawing the selected-else-displayed groom's graph with draw_subnet_graph, layout::FLOAT to open a pane floating, Make Editable ICE Graph (groom flag off). (Claude)
- 30/12/2026: groom: Interactive Session windows through parameter_windows (session_request_id, pinned Tab of Pane::InteractiveSession, no scroll area), the pane honouring a pinned tab; layout::FLOAT gone (it changed the focused tab bar); Interactive Groom node colour #8E6855. (Claude)
- 30/12/2026: groom: Groom Brushes as an ICE groom node (from nothing too; guides chains start empty); Viewer brushes an Interactive Groom's selected Groom Brushes layer (ice_layer, selected, edit_session, ice_targets over groom_input with the run stopped at the node; ICE_SESSIONS applied by main after the Viewer); guides sub-layer adds Groom Brushes; Make Editable ICE Graph copies into a new ICE operator (make_editable_groom). (Claude)
- 30/12/2026: groom: Interactive Groom node colour #7F9483 (groom brown mixed with ICE teal); Interactive Groom (Layers) out of the node catalog, the type kept so saved scenes load. (Claude)
- 30/12/2026: groom: GROOM_COLOUR #7F9483 for the Groom category, Interactive Groom and ICE groom nodes (pal::GROOM). (Claude)
- 30/12/2026: groom: Interactive Groom drawn with the light band of a node with a graph inside (banded), no arrow as it is locked. (Claude)
- 30/12/2026: groom: Generate Spines roots within the hair roots' median spacing (root_spacing) plus Reach, Reach default 0. (Claude)
- 30/12/2026: ice: ice::ui::bar, the dark bar over an ICE graph with crumbs (Root now Scene) and a data type legend; draw_ice_bar and the Interactive Session pane use it. (Claude)
- 30/12/2026: groom: Viewer guides and spines of an ICE Interactive Groom (groom_mask ice_aux, ice::groom_at stopping at each node and catching its Guides and Spines, CAUGHT_STRANDS). (Claude)
- 30/12/2026: groom: guides_wired (temp generate_guides_wired) set by the scene node panel, groom_graph and the ICE node panel; Generate Curves greys Guides and Radius without guides, notes either way. (Claude)
- 30/12/2026: groom: guides button a menu (Ask::AddSub(id, grown)): Groom Brushes, or Generate Curves guides copying density, length, length map, points. (Claude)
- 30/12/2026: groom: sub-layer buttons as dark buttons with a Popup::menu, clump offering Groom Brushes (Spines by hand) or Generate Spines; a Groom Brushes heading a side chain starts from nothing. (Claude)
- 30/12/2026: groom: Brush.mirror (groom_session::Mirror, X default) for Draw; the viewer draws the stroke and its mirror in the skin's space. (Claude)
- 30/12/2026: ice: bar on ink::FIELD with Context in the middle and Tidy (ice::ui::tidy, columns by longest path to the root, frame via ice_frame_request); strands_out colours groom Strands as arrays; groom_graph::start adds Generate Curves to a new Interactive Groom. (Claude)
- 30/12/2026: ice: bar text BAR_TEXT/BAR_DIM (light whatever the theme); lay_out split from tidy; groom_graph tidies after Add, AddSub, Delete and on start. (Claude)
- 30/12/2026: ice: bar painted legend scaled to half the bar, context centred in the gap, Tidy button replaced by Ctrl+L (tidy_key); viewer brushing and guides/spines for any Ice node, not only groom: true. (Claude)
- 30/12/2026: groom: clump() by about_spine (root offset transported in curve_frames, closing by profile, lerped by tightness); strays blend the 3 nearest spines (nearest_k_in) without closing; Clump variance default 0. (Claude)
- 30/12/2026: groom: chain_head decides a side chain's start (GroomBrushes head from nothing); strays lerp the 3-spine blend toward their own spine closing 0.9 by profile, pull 0.7-1; doubles_a_setting hides unwired Length/Tightness inputs on groom nodes. (Claude)
- 30/12/2026: settings curve_shading default true; Clump stray_pull default 0.7. (Claude)
- 30/12/2026: node graph: D toggles bypass on the selection (all on, or all off when all are bypassed). (Claude)
- 30/12/2026: groom: reference_curves (curves prims of a reference into skin space, joined); Get Reference into a Strands/Guides/Spines socket; a curve-working node with nothing before it takes Reference 1's curves; depth-0 node uses its own Strands when nothing before. (Claude)
- 30/12/2026: groom: groom_mask::Maps (setting -> attribute) on Scraggle, Frizz, Lift, Bend, Length, Clump; per-curve multipliers read at roots (scraggle_mapped, frizz_mapped, clump_mapped). (Claude)
- 30/12/2026: properties: Form::mapped (map toggle, attribute field camel cased from the label, Paint button, multiplier row; PAINT_REQUEST/PAINTED temp data) on the mapped groom settings. (Claude)
- 30/12/2026: properties: paint_above/paint_for: PAINTED set before the panel, PAINT_REQUEST taken after it; a Paint_<attr> PaintAttribute inserted on the first input's wire, default 1. (Claude)
- 30/12/2026: properties: Form::mapped row laid out horizontally (map and Paint buttons in line). (Claude)
- 30/12/2026: ice: the bar's context word green (BAR_CONTEXT). (Claude)
- 30/12/2026: groom: groom_graph toolbar (Family make/shape/utility, family_colours) replacing Add Layer; rows(ui, g, under) draws the session buttons under the tree; no description or spare_rows on Interactive Groom. (Claude)
- 30/12/2026: groom: groom_ice::Light (thread-local) set by the Viewer's scene cook while Show > Curves is off; IceGraph::evaluate skips the groom then (not when stopping at a node); ICE cook keys hash light(). (Claude)
- 30/12/2026: groom: toolbar buttons 30 px, hover the operator's name; up/down/delete 18 px; Open ICE Groom Graph. (Claude)
- 30/12/2026: groom: layer tree drag (Ask::MoveTo, drop line), Delete/Backspace over the tree, edit buttons on their own row under a separator. (Claude)
- 30/12/2026: docs: groom.md intro (one set of tools, two ways), Interactive Groom section reorganised (toolbar, tree, under the tree, around it), stale lines fixed; shortcuts (D, Ctrl+L, layer tree), viewer Show > Curves, node-graph colours, ice Groom row. (Claude)
- 30/12/2026: node graph: the dark bar taken back out (Tidy, Frame, ? and the message line back); groom toolbar buttons 30 px again. (Claude)
- 30/12/2026: release: Imago 0.7.0 (CHANGELOG section, Cargo.toml and Cargo.lock). (Claude)
- 31/12/2026: groom: Blend and reference_curves wrote positions to "P", not the points attribute, so neither changed anything: fixed (points_mut). Layout tests count the Interactive Session pane (not laid out by default). Regression baseline: Hair on the pig's head added. (Claude)
- 31/12/2026: release: Imago 0.7.1 (0.7.0's notes folded in, as 0.7.0 was not released; Cargo.toml and Cargo.lock). (Claude)
