# Changelog

What each release of XMS | Imago brought, newest first. A release is a tag
on `main` (`v0.2.0`); see [docs/dev/releases.md](docs/dev/releases.md). Day-to-day
changes, one line each, are in [LOGS.md](LOGS.md); between releases, note the
ones worth announcing under **Unreleased**, and move them under the new
version's heading when you tag it.

## [Unreleased]

## [0.7.1] - 2026-12-31

0.7.0 was tagged but not released (its tests failed); 0.7.1 is that
release, with those failures fixed.

Grooming moves onto ICE: **Interactive Groom** builds a groom as layers in
one node, from a toolbar, its graph an ICE graph you can open; the groom
operators are ICE nodes too, and settings can be painted per curve (maps).
The scene groom operators stay, running the same code.

### Added
- Interactive Groom's layers can be dragged to reorder them, and Delete
  over the tree deletes the selected one; up, down and delete have a line
  of their own under the toolbar.
- With Show > Curves off, the Viewer cooks grooms without their hair, so
  combing guides and spines is quick; Curves back on works the groom out
  with every change.
- Interactive Groom's Parameters are leaner: a toolbar of operator
  buttons (coloured: make, shape, utilities) in place of Add Layer, no
  description or Spare Parameter, the session buttons under the tree.
- A map's **Paint** button makes a Paint Attribute above the operator set
  to paint the map's attribute (1 where unpainted) and selects it; once
  there, the button is pink and selects it.
- Groom operators read settings per curve from attributes (maps), each
  with a map button beside its slider: the attribute's name in its place,
  the slider a multiplier below:
  Scraggle's and Frizz's Amount, Lift's and Bend's Degrees, Length's
  Multiplier, Clump's Tightness and Stray Pull, each times the attribute at
  the curve's root (on the curves, else painted on the skin).
- The ICE groom works on curves brought in through References: with
  nothing before it, a groom node works on Reference 1's curves, and a Get
  Reference wired into a groom node's Strands, Guides or Spines brings the
  curves it reads. One set of groom tools, on curves from anywhere.
- **D** over the Node Graph bypasses the selected operators (or turns them
  all back on when every one is bypassed).
- Curve Shading is on in a new Viewer, and Clump's Stray Pull starts at
  0.7.
- Stray Pull at 1 brings strays' tips almost onto their clump's spine tip.
- Interactive Groom: a Groom Brushes after Generate Spines (or any node
  after the first in a Guides or Spines chain) works on what came before
  it; the spines no longer vanish. Groom nodes' unwired Length and
  Tightness inputs no longer show beside the node's own setting.
- Clump keeps each hair on its side of the spine: the hair takes the
  spine's shape with its root's offset carried along the spine's frames,
  closing along the Profile, rather than each point pulled straight at the
  spine (which sent hairs past it and back). Strays turn the way their
  three nearest clumps go instead of going back to where they were.
  Variance is 0 to start with.
- An ICE graph made editable from an Interactive Groom brushes as the
  groom does: select its Groom Brushes node and brush in the Viewer; its
  guides and spines show there too.
- Groom Brushes' Draw has **Mirror** (X by default): each curve drawn is
  drawn again across the skin.
- Generate Curves greys Guides and Radius while no guides come in (a
  guides sub-layer, Guide Curves or an ICE node's Guides), with a note
  either way, as Clump greys its spine settings.
- Interactive Groom's guides button offers Groom Brushes (by hand) or
  Generate Curves (grown, with the layer's Density, Length, Length Map and
  Points); the clump button Groom Brushes or Generate Spines. Both are a
  small dark button on every line.
- The Viewer draws the ICE Interactive Groom's guides and spines, as it
  did Interactive Groom (Layers)': each Generate Curves layer's guides and
  each Clump layer's spines, wired or grown, while Show Guides or Show
  Spines is on.
- ICE graphs have a dark bar across the top: where you are (Scene, the
  operator, the compounds entered), the context it runs in and the data
  types' colours, arrays named strands in a groom, in at most half the
  bar and smaller as it narrows. The Interactive Session pane and windows
  have it too. **Ctrl+L** tidies the graph: the nodes in columns from the
  Execution Ports, then framed.
- A new Interactive Groom starts with a Generate Curves layer, and its
  graph is tidied each time a layer is added or deleted.
- Groom nodes' Strands ports and wires are pink, an array's colour (they
  were the float's, from the engine's placeholder).
- Generate Spines (and Clump's grown spines) keep to where the hair is:
  within the spacing of its roots, Reach now adding to that and 0 by
  default, so no ring of spines around the hair.
- The groom's foundation (`xms_geo::roots`): roots on a skin by a painted
  density that keep their place and key (polygon and its candidate there) as
  the count or the paint changes, the skin's frame at a root, and
  rotation-minimising frames along a curve, and what a curve keeps of its
  root (`rootPolygon`, `rootIndex`, `rootParamUV`, `id`, `rootNormal`,
  `rootTangent`). Not used by an operator yet; see `docs/dev/groom.md`.
- **Generate Curves**, in a new Groom category: about Count curves grown on
  each skin (the picked meshes, or every one) where a painted Density
  allows, straight along its normals, Length by map, Width, Points, Seed;
  each keeps its root. With curves on its second input, Guide Curves, each
  new curve takes the blended shape of the nearest guides (Guides, Radius),
  turned with the skin, Length a multiplier of theirs.
- **Clump**, in the Groom category: hairs pulled together around the curves
  wired into its Clump Curves input, each joining the spine whose root is
  nearest (Tightness, a Profile ramp, Clump Radius Only with Radius,
  Preserve Length, Stray, Variance); each hair is given `clumpId`. Its
  Shape tab curls the spines (Curl Radius, Frequency, Profile), flattens
  the clumps along the skin's normal (Flatness, Flat Profile) and twists
  them (Twist, Variance). With nothing wired into Clump Curves, clumps grow
  on the hair's skin (Count, Density), each spine the mean of the hairs
  rooted nearest it.
- The Viewer's **Show** menu: Meshes, Bones, Curves, Guides & Spines and
  Lights, each Viewer its own; All shows everything; what is hidden is not
  picked. Export Movie moved to File > Export Movie and the timeline's
  right-click menu, where its Movie menu was.
- Interactive Groom: **Groom Brushes** is a layer, brushed in the Viewer
  as the Groom Brushes node (plant, draw, comb, snake…), its strokes kept in
  the groom's graph; a guides sub-layer starts as one, to plant guides by
  hand. **Make Editable ICE Graph** now makes an ICE operator of its own
  beside the Interactive Groom, which stays as it was.
- Interactive Session windows are windows of their own, as Parameters
  windows: one per Interactive Groom, as many as wanted, nothing docked
  changing when one opens. Groom nodes are grey green, the old groom
  brown mixed with ICE's teal: in the scene graph, Interactive Groom too,
  and in ICE graphs. Interactive Groom wears the light band of a node with
  a graph inside, as ICE operators do.
- Interactive Groom is locked, as an ISnippet: double-click opens its
  Parameters. Its ICE graph shows in the new **Interactive Session** pane
  (Window menu, or Open ICE Groom Graph in its
  Parameters), following the Interactive Groom selected or displayed.
  **Make Editable ICE Graph** turns it into an ordinary ICE operator.
- Generate Spines has Generate Curves' whole panel (it is Generate Curves
  with the spine preset), plus Within and Reach. A Clump whose spines come
  from elsewhere has its Count and Density greyed, with a note.
- **Interactive Groom** is built on ICE: its layers are an ICE graph's
  groom nodes, shown as a layer tree in its Parameters (eye, reorder,
  delete, guides and clump sub-layers, each layer's parameters). Editing
  the tree edits the graph and the other way round.
- Grooming in ICE: groom nodes pass curves to each other (a **Strands**
  output; Generate Curves' **Guides**, Clump's **Spines** and each node's
  own **Strands** input), so guides and spines can be made and changed
  procedurally; **Generate Spines** is a groom node too. The groom made in
  ICE is drawn at its Look's widths.
- **Grooming in ICE**: the groom operators are ICE nodes (Groom category),
  run as Executes of an Object graph on the skin: Generate Curves grows the
  groom, the others work on it with the scene operators' own code, and the
  curves come out as a prim beside the skin. Every groom node has a
  wireable **Blend**; Length and Tightness take wires too.
- The layer-stack Interactive Groom is now called **Interactive Groom
  (Layers)**, and is no longer in the Add menu: scenes that have one still
  load and run it, until they are converted to Interactive Groom.
- Clump spines are drawn by level: a deep saturated blue, then green and
  purple at half width. Preserve Length is off to start with.
- Bend turns each segment towards the skin in its own plane, so hairs side
  by side bend alike, without the tips fanning or twisting.
- Viewer: hair thinner than a pixel covers only its share of the pixel,
  the parts picked at random so overlapping hairs add up: fine hair looks
  as light as it is up close, and a groom keeps its volume far away.
- Grown clump spines (Clump's own, and Generate Spines with its new
  **Reach**) grow only where the hair is, Count counting them there.
- **Bend**: curves curled smoothly towards the skin (or away), where along
  them set by a profile, lengths kept.
- Clump strays follow their clump loosely (**Stray Pull**) instead of
  staying where they were, so they sit smoothly among the clumped hair.
- **Collide**: hair kept out of its skin, using a grid of distances to
  the skin made once and kept (as Houdini's push by VDB), the rest of each
  hair following its push and its length kept.
- Interactive Groom keeps each layer's result: changing a layer runs only
  it and the layers below it, and the Viewer (spines, guides, brushing,
  Visualise Mask) reuses what the stack already made.
- Groom operators run on all the machine's cores: Generate Curves (and
  Generate Spines), Clump, Scraggle, Frizz, Lift and Length.
- Clump: Tightness starts at 1, and Preserve Length no longer crumples
  the tips: the clumped curve is trimmed or extended along itself to the
  hair's length, rather than each segment re-laid from the root.
- Interactive Groom: Visualise Mask works on the selected layer, and a
  layer's Show Guides or Show Spines turned off hides them in the Viewer.
- Interactive Groom: a Clump layer added below another is set up as the
  next sub-clump level, and sub-clump spines are drawn paler.
- Sub-clumps: Clump has **ID Attribute** (`clumpId`, `clumpId2`…) and
  **Within** (the level above's), so smaller clumps stay inside bigger
  ones; Generate Spines has Within too.
- Interactive Groom: a Clump layer's sub-layers start from its grown
  spines (a **Spines (grown)** line, its eye to turn it off), so Lift,
  Length or Groom Brushes there change the clumps Clump makes.
- **Generate Spines**: clump spines grown from the hair, to comb, lift or
  trim before wiring into Clump's Clump Curves. Clump grows its own spines
  with the same code, so the two match.
- Generate Curves blends guides cleanly: a guide's flow no longer turns at
  random from polygon to polygon (its shape is carried by the skin's normal
  alone), curves no longer jump where the nearest guides change, and
  blended curves keep the guides' length.
- Interactive Groom's layer tree is dark with light text, as the fields
  you type in, when dark fields are on.
- Interactive Groom: the Viewer's brushes work on the selected Groom
  Brushes layer or sub-layer, and its guides and spines are drawn as the
  operator nodes'. The tree has room for five lines and a deeper indent
  for sub-layers, and any layer can be selected by clicking its name.
- Interactive Groom's layers are shown as a tree, as in XGen's Interactive
  Groom Editor, and Generate Curves and Clump layers take **sub-layers**
  (guides, clump spines) made by a stack of their own.
- **Interactive Groom**: groom operators as a stack of layers in one
  node, run top to bottom, each on or off, reordered, with its own
  parameters shown when clicked. Sub-layers, brushing on a layer, weights
  and Explode come next.
- Groom Brushes has a **Draw** tool: drag on the skin to draw a curve
  there, root to tip, lifted off it by **Draw Lift**. It is kept on the
  active layer as a planted curve is.
- Interactive Groom is now **Groom Brushes**: the same node, renamed to
  make room for an Interactive Groom that holds a whole groom as layers.
  Graphs saved with it open as Groom Brushes.
- **Length**, in the Groom category: curves longer or shorter, scaled about
  their roots or trimmed and extended at their tips (Mode), by a
  Multiplier, varied per curve between Min and Max (Variance); with a
  Masking tab.
- **Lift**, in the Groom category: curves turned rigidly about their roots
  by degrees, towards the skin's normal (stopping upright) or towards the
  skin (stopping flat), lengths kept; with a Masking tab.
- **Draw Curves**, in the Groom category: curves drawn by hand on a skin in
  the Viewer, root to tip, lifted off it (Lift, Points, Width; Undo Last,
  Clear): quick flow curves for Generate Curves' guides. Strokes are kept
  as places on the skin, so the curves follow it. Its Prims Location picks
  the skins it draws on. Its Lift is in degrees and turns each curve
  rigidly about its root (its length kept), scaled by its Masking tab.
- Show Guides on Generate Curves and Show Spines on Clump, on to start
  with: while the operator is in the network displayed (and Show > Guides
  & Spines is on), the Viewer draws the guides (yellow) or the clumps'
  spines, wired in or grown (cyan), flat and wider than the hair, among it.
  The Viewer's Attributes colour `clumpId` with a colour per clump.
- The Viewer's "0,0,0" at the origin is an overlay to turn on (Settings >
  Viewer > Overlays > Origin): it was drawn over everything.
- **Curve Shading**, in the Viewer's Shading menu: curves drawn as ribbons
  at their widths, turned to the camera, at least a pixel wide, lit as hair
  (along the tangent, rounder across, darker at the root), in the shaded
  modes. Settings > Viewer can start it on, and sets its Hair Colour,
  Highlight, Highlight Width and Root Darkening.
- A Masking tab on Clump, Scraggle and Frizz: layers of sources (a float
  attribute on the curves or painted on their skin and read at each root,
  a noise, a ramp along the curves, a random share), combined (Multiply,
  Add, Subtract, Max, Min), each inverted and weakened at will; the
  operator then acts by that much at each point. Visualise Mask colours
  the curves in the Viewer by it, black to orange, while the operator is
  selected: the Viewer can now colour curves point by point. The Viewer's
  Attributes colour curves along their length too, not as dots. **Groom Mask** makes a mask once and writes it on the curves by
  name, for other operators' Masking tabs to read.
- Generate Curves' Look tab: Width and a Width Profile ramp along each
  curve, by default thinning to the tip. Its curves record the skin they
  grew on (`groomSkin`). The pig's
  head example clumps its hair around 300 spines grown from the same guides.
- **Scraggle** and **Frizz**, in the Groom category: a broad smooth noise
  that breaks up the flow (Amount, Frequency, Correlation, Profile,
  Preserve Length), and a fine jitter along each curve (Amount, Frequency,
  Profile, Frizzy for a share of curves). A Profile is a ramp along each
  curve, root to tip: operators' Parameters can now have ramps, with the
  widget ICE and MaterialX use. Roots stay; each curve's
  randomness follows its id. The pig's head example uses both.
- **Interactive Groom**, in the Groom category: curves styled by hand in the
  Viewer while it is selected, with Comb, Length, Cut, Smooth, Lift and
  Delete; B turns the brush on and Q off, B and a drag sizes it, as
  Paint's. Plant plants a curve where a skin is clicked (the scene's
  meshes, or a second input, Skin): along its normal (Plant Length, Plant
  Points), or shaped as the curves around it (Plant Shape Blend); with no
  curves coming in, into a curves prim of its own beside the skin. Snake
  grabs one curve by a point and moves it as a snake under water: its root
  stays and its segments keep their lengths; pushed in it coils, pulled
  away it straightens; a small ring for its cursor, the point it grabs and
  its curve lit. Snake Comb does it to every curve in the brush, less
  towards its edge. Groom operators are a warm brown in the graph. Older graphs' Groom Session nodes open as it. Strokes are kept in layers (On,
  Weight, Add Layer, Clear, Freeze) as offsets in each curve's root frame,
  by its root, so more curves or a changed skin upstream keep the styling.
  A stroke is one step of the history.
- The example **Groom: Hair on the pig's head**: a painted scalp, the
  guides of a Houdini groom styled in a Interactive Groom, about 20,000 curves
  grown by Generate Curves shaped by them, and a Interactive Groom to touch the
  hair up.
- `intrinsic:frameNormal` and `intrinsic:frameBitangent` on curves: each
  point's frame along its curve, from its root's normal, without spinning.

### Fixed
- An ICE groom node's **Blend** does what it says: at 0.5 the layer gives
  half its change, at 0 none (it changed nothing before).
- Curves brought into the ICE groom from a Reference are put into the
  skin's space (they were left where they were).

## [0.6.12] - 2026-12-23

### Changed
- Releases are built for Apple silicon Macs only. Intel Macs stop at macOS
  26; Imago still builds on them from source (`build-macos.sh`, as the
  README says).

## [0.6.11] - 2026-12-22

### Added
- Paint Attribute's Resolution: Mode (Points, Mesh Colors), Density and
  Max Level. In Mesh Colors mode a painted polygon mesh gets each channel as
  Mesh Colors at levels from its polygons' sizes; filled from the points
  until the brush paints samples.
- Example **Paint: a stone path in Mesh Colors**: a path narrower than a
  polygon painted on a low-poly ground, stones and flowers scattered along
  it in ICE.
- Write USD writes Mesh Colors on each mesh: per channel its polygons'
  levels and every sample (`xms:meshColors:<name>:levels`,
  `xms:meshColors:<name>`), beside the point primvar renderers read.
- ICE reads Mesh Colors at places, finer than the points: Get Data at a
  place (on the primitive and on reference inputs), Scatter on Surface's
  Weight (each place kept by the value where it lands) and what Add Points
  carries.
- Mesh Colors are faster to cook and draw: the paint read on a remodelled
  mesh or at other levels, the layouts, and the Viewer's grids are kept
  while nothing they come from changes, so a stroke only works out the
  colours again; the grids are drawn with a vertex per grid point (about a
  third of the data sent before) and the mesh's smooth normals; a
  remodelled mesh is searched once for all its channels.
- Mesh Colors follow a remodelled mesh: each sample reads the paint at the
  closest place on the mesh painted, so changing a Grid's rows and columns
  keeps the strokes. The polygons painted are saved with them (`.mcol`
  version 3; earlier versions still open). `xms_ice::closest_places`.
- The Viewer draws Mesh Colors painted with Paint Attribute as each
  polygon's grid of samples, while painting too (a Mesh Colors stroke drew
  the surface grey until it was let go).
- Paint Attribute in Mesh Colors mode paints the samples themselves: a
  stroke finer than the points. The samples are kept per channel and saved
  (`.mcol` version 2; version 1 files still open), and resampled when
  Density or Max Level change.
- Mesh Colors' data (`xms_geo::mesh_colors`), the first step of painting
  finer than the points: a grid of samples per face at its own level, shared
  along edges with no seams, read at places (blended, or nearest for IDs),
  kept on the geometry so it goes down the operators. Not painted yet; see
  `docs/dev/paint.md`.
- Add Points, an ICE node: adds points to the stage, a Points primitive at
  its Primitive Location with a point at each position given (Scatter on
  Surface's), with widths; written to USD as `Points`. Points from a
  scatter carry the scattered primitive's attributes, blended where each
  landed (ints and bools from the nearest point), and `curveu` on curves.
- Scatter on Surface scatters on curves too, evenly by length along each
  curve as drawn; its Normals there are the curves' `N`, else their tangent.

### Changed
- A cubic curve's `intrinsic:curveu` and `intrinsic:length` follow the curve
  as the Viewer draws it (Bézier, B-spline, Catmull-Rom), not its control
  points joined by straight lines. On a closed curve the way back to the
  first point counts, so its last point is short of 1.
- Closest Point on Surface searches curves along the curve as drawn, its U
  by length as `intrinsic:curveu`; values read at a place on a curve are
  weighed by the curve's basis, so `P` read there is the place found.
- USD is read and written by openusd 0.9, upstream's latest (about 390 changes
  since 0.8, among them time samples read one at a time and interpolated as C++
  USD does, and large usdc arrays read in place). Imago's fork (branch `xms`) is
  now upstream with one change, formats a program registers once read by every
  stage; the fork's own fix for slow animated usdc is no longer needed, as
  upstream reads a cache of n frames in n reads. Building from source needs Rust
  1.96.

### Fixed
- Generate Curves and Interactive Groom's Plant grew curves into a
  left-handed skin (as from Alembic), not out of it, and Paint's brush faced
  into it: their normals ignored the mesh's orientation. They are now made
  by the code the Normals node uses, which honors it, and a skin's own `normals` (from a Normals node, say) are used when it has
  them.
- A search on curves (Closest Point on Surface, Get Data at a place) could
  hang the first time a curve was read from several threads at once.
- Sliders in the Parameters (the Grid's Rows, Columns and Size, and every
  other row of a number on a slider) take a typed number past the slider's
  end, and keep one already past it: an example's grid was resized as soon
  as it was clicked. Never below the slider's start.
- Paint Attribute in Points mode: painting a prim that came in remodelled
  no longer wipes what was painted before (a stroke started from the
  channel's default rather than the values carried to its points).
- While Paint Attribute is selected, the Viewer shows the paint on a prim
  that came in remodelled (what the operator puts out), not nothing.
- The Primitive Inspector shows points' and curves' `N` (it was counted on
  the Point tab but not drawn), and `N` on them stays a normal through the
  mesh tools.

## [0.6.10] - 2026-12-21

41 docs screenshots from the running program; the Python API all calls, as
in hou; a macOS app bundle; the examples' ICE graphs tidy.

### Fixed
- The examples' ICE graphs no longer draw nodes over each other (the forest,
  the meadow, the point and hair deformers, the cage deform, the twist):
  nodes built in code are moved down out of any node above them, and a test
  checks every example.
- A label too long for its column is cut at its end with "…", its whole
  name in the tooltip, not clipped at its start; Settings > Renderers'
  "Load Shader Definitions from SDK" is now "Load from SDK", in Shaders.
- A new graph, or an example opened as new, no longer keeps the backdrops of
  the graph before (they stayed drawn, and could not be selected until
  clicked on their title).

### Documentation
- 41 screenshots taken from the running program in place of their grey
  placeholders: the mountain example's Viewer, Node Graph, ICE graph,
  backdrops, lights, Light Linker, cameras, collections, Set Attribute and
  compounds; Edit Poly, UV, Wrap, Edit Primitive, Interactive Edit Session,
  keys and Local Animation; Settings, themes and the window labelled.

### Added
- macOS: `./build-macos.sh --app` also makes `target/release/xms-imago.app` and
  starts Imago through it, so macOS knows it as an app: its name and icon in
  the Dock, and listed for screen recording and Claude's computer use. Its
  errors still print in the terminal.

### Changed
- Python: everything in `xms` is called, as in Houdini's `hou`. What were
  read as attributes are methods now: `node.name()`, `node.path()`,
  `parm.name()`, `parm.label()`, `prim.path()`, `prim.name()`,
  `prim.purpose()`, `prim.visible()`, `scene.frame()`, `img.frame()`,
  `img.colour_space()`, `job.done()`, `job.exit_code()`, `job.log()`, and
  the ICE nodes' and parameters' `name()`. Rename with
  `node.set_name("KeyLight")`, not `node.name = "KeyLight"`. Scripts that
  read these as attributes need the brackets added.

## [0.6.9] - 2026-12-18

Gather Assets, fast image sequence playback, motion blur on curves in Rray,
and animated binary USD loading far faster.

### Added
- Image sequences play fast: while the timeline plays a viewed Load Image,
  its frames are read ahead on threads of their own (the beauty only, ready
  for the GPU) and kept to loop from memory; the timeline marks the frames
  kept, the title shows the frames shown a second, and the UI no longer
  waits on each frame. **Proxy** (Full, ½, ¼) in the Image Viewer and the
  Viewer, and **Playback Cache** in File > Settings > Viewer. Only for 2D:
  viewing anything else lets the frames go, and 3D work is untouched.
- Rray blurs deforming curves: hair and fur moving during the shutter blur,
  as meshes do (Rray at its `main`, after 0.4.1).
- **Gather Assets** (Add menu, File): a shot's caches, camera and assets
  from a folder pattern (`.../{type}/{asset}/v{version}/{asset}.usd`) or a
  JSON or CSV manifest, each referenced at `/shot/{type}/{asset}` at its
  latest version or one kept. A snapshot is saved in the graph for each
  query, so `$SHOT` picks its own; Refresh shows what changed and Apply
  takes it. Items can be turned off, kept at a version, moved, or added by
  hand. See the **Gather Assets: a shot** example and
  [docs/gather.md](docs/gather.md).

### Fixed
- Animated binary USD (`.usdc`) loads far faster: openusd decoded every time
  sample of an attribute each time any one of them was read, so reading a
  cache of n frames cost about n times n decodes. Each attribute's samples
  are now decoded once (openusd at its `xms` branch, 845df90).

## [0.6.8] - 2026-12-18

Node graphs: delete keeps a chain joined, wires drawn backwards, cut with
X, and wires that bend well left to right.

### Changed
- Left-to-right wires (ICE, MaterialX, the Node Graph's side ports) bend
  smoothly: nodes stacked above each other get an S, not a kinked diagonal,
  and a wire going back left loops out and round into its input instead of
  hooking through the nodes.
- A wire being drawn from a side output (or backwards into a side input)
  bends as it will once connected, across into the pointer, not down into
  it as into the top of an operator; over an input, as that input takes it.
- Deleting a node keeps the chain it was in joined: what fed it feeds what
  it fed (several deleted in a row join the ends of the run). In the Node
  Graph, ICE and MaterialX graphs.

### Added
- Wires can be drawn backwards: drag from an empty input to an output. In
  the Node Graph, ICE and MaterialX graphs.
- Hold **X** and drag a line across wires to cut them: every wire it
  crosses comes off. In the Node Graph, ICE and MaterialX graphs.

## [0.6.7] - 2026-12-17

Rray 0.4.1: eyes and anything else behind glass lit by the dim side of an
HDRI. EXR textures read at the size shown, and Render starts by itself once
the scene's geometry is read.

### Fixed
- Rray 0.4.1: an iris behind its cornea (anything behind glass) went black
  when lit by the dim side of an HDRI, its key light behind; it is lit.
- The Image Viewer's Render no longer stops the first time because the
  scene's render geometry is still being read: it says **Loading renderable
  geometry** and starts by itself once it is read (Stop cancels). The Viewer
  says it starts by itself too, as it did.
- Textured mode reads OpenEXR textures at the size it shows: a mipmapped
  one (maketx, OIIO) reads only the level shown, any other is made smaller
  as it is decoded. An 8K scan-line EXR loads in about half the time and in
  36 MB, where it needed 1.5 GB, and a mipmapped one in a twentieth of a
  second. Only the first part with a colour is decoded.
- Textures needing more than 512 MB while decoded (8K EXRs, 16K PNGs) are
  shown, where they were refused.

## [0.6.6] - 2026-12-17

Textured mode shows materials: textures sized to a memory budget, roughness
as the highlight, transmission as tinted glass, MaterialX colours baked from
their graphs, and `.tx` and TGA textures. New MaterialX materials start
with OpenPBR.

### Added
- Settings > Viewer, **Textures**: **Texture Size** (512, 1024, 2048; 1024
  by default, 2048 before) and **Texture Memory** (1024 MB): over it, the
  largest textures are shown a size smaller until all fit, and decoded images
  no longer shown are let go. The Memory overlay shows what textures take.
- Textured mode shows roughness, as the key light's highlight (its size and
  strength; a roughness texture too), and transmission, as see-through glass
  tinted by its colour, for OpenPBR, standard_surface, USD and FBX
  materials. The MaterialX example has a glass sphere for it, and is named
  **MaterialX: four materials**.
- Textured mode bakes a MaterialX material's colour when its graph makes
  it (noise, ramps, maths, colour correction, mixed or moved images), with
  Rray's MaterialX evaluator over the UV: 256 pixels at once, Texture Size
  once the graph stops changing. A graph that reads more than the UV shows
  its first texture, and its Parameters say why.

### Fixed
- Textured mode reads `.tx` textures at the level it shows (the file's own
  smaller copy, not the whole image made smaller: much less memory and
  time for large ones), planar ones too (txmake's, `maketx --separate`),
  which were refused, and with their alpha divided out as maketx stores it.
- Textured mode reads TGA textures: formats are found by the file's
  extension first (TGA has no signature to find it by).
- Errors Imago shows are printed to the terminal too, each once: a panel's
  errors and textures the Viewer can't read.
- Textured mode: texture paths have their variables put in (`$JOB`,
  `$GDIR`…) and relative ones are read from the graph's folder, as
  renderers read them; a texture that can't be read says so (**N not shown**
  beside the Viewer menu, each and why on hover), where it was silent.

### Changed
- Normals in the Viewer turn with a prim scaled differently along its axes
  (the cofactor matrix), as they did not.
- A new MaterialX material starts with an `open_pbr_surface` (OpenPBR) in
  place of a `standard_surface`, and OpenPBR comes first in its node menu.
- Rray Volume's Multiple Scattering is named **Multiple Scatter Approx**: it
  approximates, it does not trace the bounces.
- Volumes are picked in the Viewer by their box's edges, as lights by their
  shape (what is inside stays clickable), selected by a box across them,
  outlined when selected, and framed.

## [0.6.5] - 2026-12-16

Volumes in Rray (0.4.0): VDB smoke, clouds and fire, shaded by Rray Volume
or Arnold's `ai_standard_volume`, with Volume Bounces.

### Added
- Rray renders volumes (Load VDB), shaded by `ai_standard_volume`; its
  Render Settings get **Volume Bounces** (`rray:volumeDepth`), scattering in
  volumes counted apart from Bounces.
- **Rray Volume** (`rray_volume`) in the MaterialX library: Color the colour
  a volume ends up, Density, Transparency Color, two phase lobes, fast
  Multiple Scattering, emission (blackbody from a temperature grid, or a
  grid × a colour). The same `rray_volume.mtlx` as Rray's.

## [0.6.4] - 2026-12-16

Renderers' own settings on lights, in the Light operator and in Edit
Primitive, and Edit Primitives that read as the lights and cameras they edit.

### Added
- An Edit Primitive editing a light or a camera takes the Light or Camera
  operator's colour, and one made from the Viewer or Scene Explorer is named
  after it: `edit_Area_003` for `/LGT_alpha_glow/Area_003`. Each light or
  camera gets its own operator; one of the same name elsewhere is
  `edit_Area_003_2`.
- Renderers' own settings on lights: the Light operator's Renderers group
  has a choice per renderer whose definition lists settings for lights
  (`lights`), and Rray; none is chosen to start with, so a light shows only
  USD's values. Settings are ticked to write them. Arnold's: Samples, Volume
  Samples, Max Bounces, contributions, Volumetric Shadows, and the rect, disk
  and dome lights' own. Rray has none yet.
- Edit Primitive's Light type has the same Renderers group, so a file's
  lights get renderers' settings too: a value changed is an override.

## [0.6.3] - 2026-12-15

One place to turn motion blur and depth of field off, and a colour picker
that stays open.

### Changed
- Render Commons is the one place to turn motion blur and depth of field off,
  for every renderer: off there now turns them off in Rray too, depth of field
  included. Rray's Camera group is gone; its Motion Blur and Depth of Field
  are in Global Override, ticked to turn them off for Rray alone.

### Fixed
- A colour picker opened from a Gain, Offset or Colour row (Colour Correct
  and the other compositing nodes) stays open when the colour stops being a
  grey and the row splits into red, green and blue, and back.

## [0.6.2] - 2026-12-11

The documentation rewritten for artists coming from any 3D software, and
images shown in the Viewer.

### Added
- The Viewer shows an image operator's image when it has the view flag, as
  the Image Viewer does (its controls, zoom and pan, through the Viewer's
  View and Display, saved from its right-click menu), and turns back into
  the 3D view for a scene's operator. The Image Viewer hides its render row
  then (nothing to render), keeping it while a render runs, to stop it.
- A node dropped on the Viewer or the Image Viewer, dragged out of the graph
  and let go of there, or thrown at one, gets the view flag and goes back to
  where it was.

### Changed
- The documentation's Getting started and Interface parts are rewritten:
  shorter pages in tables, a ten-minute first scene on the trees-on-a-mountain
  example, a glossary, and a page per pane (Node Graph, Parameters, Viewer,
  Scene Explorer and Primitive Inspector, Files and variables, Settings,
  Panes and layouts). Plans and developer notes moved to `docs/dev/`.
- The USD guide is split into a page per area: USD in Imago (loading),
  Shapes and instancing, Editing primitives, Collections and variants,
  Materials, Cameras and lights, Writing USD. Edit Poly, Wrap, UV and Paint
  are rewritten the same way; Paint's plan (Mesh Colors) moved to
  `docs/dev/paint.md`.
- ICE's guide is split into ICE graphs, Reading and writing data, Scattering
  and instancing (the trees-on-a-mountain Forest graph node by node), and
  Places and neighbours. ISL and Compounds are rewritten; the compounds
  design notes moved to `docs/dev/compounds.md`. ISL functions gains
  `get_bounds`.
- Animation and characters are rewritten: Keys, timeline and Curve Editor
  (the timeline moved here), Clips and mocap, Characters and retargeting
  (Characterize and the skeleton conventions read), Body Collide, Rigging,
  and Rigging machines and creatures. Measurements and the full workings of
  Body Collide and Rigging moved to `docs/dev/`.
- Look development and rendering are rewritten: MaterialX, Rendering, Image
  Viewer and live rendering, Rray, Renderers, Batch and farm rendering, Images
  and compositing, Colour. Rray's plan and MaterialX's internals moved to
  `docs/dev/`.
- Python and Command line tidied (more environment variables and settings
  files listed); the 46 old screenshots no page used any more are deleted.
- The Examples page is gone from the documentation: File > Examples says
  what each shows. Its list of example files and their licences moved to
  `docs/dev/examples.md`.
- Image Viewer: the sRGB switch is gone. It did nothing since images are
  shown through the colour config's View and Display; without a config,
  sRGB's curve is always used.

## [0.6.1] - 2026-12-11

What a mesh inherits shown as Houdini shows it, an `imago.env` for the
environment Imago starts with, solid backdrops, and a tidier Settings.

### Added
- Primitive Inspector, Properties: constant primvars the file authors
  (renderers' settings such as `primvars:arnold:subdiv_iterations`), on the
  prim and inherited from the prims above it, the nearest one's, with where
  each comes from; a mesh's schema values it does not author
  (`subdivisionScheme`, `interpolateBoundary`, `orientation`…) as schema
  defaults.
- `imago.env`: environment variables Imago sets as it starts, from the file
  it ships, yours (`~/.config/xms/imago.env`) and the project's
  (`$JOB/imago.env`); the environment Imago is started in wins unless a
  value adds to it (`PATH = $PATH:/tools/bin`).
- Backdrops: **Solid** (filled with their colour) and **Text Size** in
  Parameters; a selected backdrop is outlined.

### Changed
- File > Settings > Renderers shows each renderer's checks and errors only;
  where its definition comes from and its defaults are on the Definition
  row's tooltip. The Viewport Render Settings moved to File > Settings >
  Viewer > Renderers.
- Arnold renders on every core but one by default (Threads -1, as Rray), so
  Imago stays responsive while it renders.
- Arnold prints, as it starts, `ARNOLD_ADP_DISABLE` as Imago's process has
  it and as the process was started with it: to tell why Autodesk's
  analytics may still run with it set inside Imago.

## [0.6.0] - 2026-12-10

Python scripting, with the Python 3.13 and NumPy Imago now ships with: the
`xms` module builds, keys and reads graphs, scenes, images and ICE graphs,
in the Script Editor, at startup or without a window (`xms --python`),
documented by a guide and a full reference, with example scripts; and
backdrops in the node graph. It closes the 0.5 releases, which brought
Rray's LPEs and Light Groups, the 2D operators' round (Invert, Defocus,
Reformat) and unique operator and ICE node names.

### Added
- Python scripting, step 3: keys (`set_keyframe`, `keyframes`,
  `delete_keyframes`, `is_keyed`; `eval(frame=)`), references (`reference`,
  `unreference`), `default` and `revert_to_default`, `type`; the scene's
  frames and rate (`frame`, `set_frame`, `frame_range`, `set_frame_range`,
  `fps`); `xms.variables` and `xms.expand`.
- Python scripting, step 4: `node.scene(frame=)` (primitives, groups,
  attributes as NumPy arrays, bounds, transforms, `write_usd`) and
  `node.image(frame=)` (pixels as NumPy arrays). NumPy 2.3.5 ships with
  Imago's Python.
- Python scripting, step 5: `node.ice_graph()`, ICE nodes made by the ICE
  add menu's names (`xms.ice_types()`), wired and set (settings, inputs'
  values, promoted parameters); compounds made by their definitions' names
  (`xms.compounds()`), their promoted parameters set, keyed and referenced.
  A new ICE operator from Python gets its graph at once.
- Python documentation: a guide (`docs/python.md`: running scripts, the
  shipped Python, operators, parameters, keys, frames and variables,
  reading scenes and images, ICE, callbacks and menus, errors, recipes) and
  a reference of every function and class (`docs/python-reference.md`),
  written from the module's docstrings, which `help()` shows in the Script
  Editor. Every docstring rewritten: what it does, its arguments, what it
  returns and raises. A test fails when a public name has none; the
  guide's examples are run by the tests.
- Five example Python scripts under File > Examples > Python, put in the
  Script Editor to read and run: build a scene, keys and references, read
  the scene, an ICE graph, a studio menu.
- `xms.node_types()`: the operator types `create_node` makes.
- Code colouring in ISL snippets and the Script Editor, as VS Code colours
  them; a snippet's parse errors underlined. Settings > Interface >
  Scripting area: Dark, Light or as the theme, also from a button at the top
  right of each editor.
- Backdrops in the node graph (Tab > Organise > Backdrop): a titled,
  coloured box around the selected operators, moved by its title with what
  is on it, resized from each edge and corner as a window; title,
  description and colour in Parameters; saved with the graph and in
  History.
- Settings > Renderers: Autodesk Analytics, off unless turned on
  (`ARNOLD_ADP_DISABLE` set as Imago starts, before Arnold is loaded).

### Fixed
- Python: `eval(frame=)` of a parameter referencing a keyed one read the
  followed one at the playhead, not at that frame.
- Python: two ICE add menu entries of one label (Maths' Tangent and
  Geometry's) now both reachable; the second is `GeometryTangent`.
- Arnold: Autodesk's analytics (privacy settings) window no longer opens
  when Imago starts Arnold, and its worker thread no longer aborts renders
  (seen on Rocky Linux 8: `free(): invalid pointer` in `libAdpIPC.so`).

## [0.5.26] - 2026-12-10

### Added
- Two plans in the documentation, not built yet: Gather Database
  (`docs/gather-database.md`) and submitting to Deadline
  (`docs/deadline.md`). The Python API's page is listed in the index.

### Changed
- Imago ships with its own Python 3.13 (python-build-standalone's, pinned in
  `ci/python.txt`), in `python/` beside the program: scripts run with
  nothing to install. Python is the default feature; the build scripts and
  the workflows fetch it once into `target/python` (`ci/python.sh`) and
  build with it, the tests on GitHub too. It starts only when a script
  runs, so opening Imago is no slower. `--no-default-features` builds
  without.

## [0.5.25] - 2026-12-09

### Added
- Python scripting, step 1 (`docs/dev/python-api.md`): the `xms` module, run
  with `xms --python script.py -- args` (no window; the script's exit code).
  Operators found by name or path, made by the add menu's names
  (`create_node("DomeLight")`), wired, viewed, bypassed, deleted; their
  parameters by declared Python names (`parm`, `parm_tuple`, `eval_parm`,
  `set_parms`, channels as `translate_x`), lights' and render settings'
  from their definitions; graphs opened and saved; Write USD, Write Image
  and Render Command run (`execute`, a `Job`). Built with `--features
  python` (PyO3, Python 3.13); without it, Imago builds as before.
- Python scripting, step 2: a Script Editor pane (Window > Script Editor:
  run the selection or all of it with Ctrl+Enter, the output and errors
  under it, the text saved with the graph); startup scripts
  (`~/.xms/init.py`, `$JOB/xms/init.py`, `XMS_PYTHONPATH`);
  `xms.on_node_created`, `xms.on_save` (raising stops the save) and
  `xms.menu(name).add(label, fn, shortcut=None)`, menus after Help.
  A callback defined again (same name, same file) replaces the first.
  Window > Script Editor's ⧉ opens it in a window of its own, as a
  double-clicked node's Parameters (not a pane, so not docked). Built with
  Python, the version says which: `0.5.24 - py3.13`.
- Image operators: Invert (All, RGB or one channel) and Defocus (a disc,
  Size and Aspect: bright points become discs), both with a Mask input.
- Reformat: a Format list of common sizes (HD, UHD, DCI, Scope, Flat, PAL,
  NTSC, squares), Black outside, Clamp and Preserve bounding box.
- Reformat Fit None (Crop): not scaled, centred, a crop both ways.
- Rray 0.3.45: light path expression AOVs. A RenderVar of Source Type
  `lpe` renders the light along the paths it matches (`C<RD>L`,
  `C.*<L.'key'>`); the Rray AOVs list a Light Paths group (diffuse and
  specular, direct and indirect).
- Lights: Light Group (Contribution), written as `primvars:arnold:aov`:
  Rray's and Arnold's light group for LPEs.
- Rray 0.3.46: Light Groups AOV (Lighting): an AOV per light group, named
  after its Light Group or, with none, the light; with `emission`'s they
  add up to the beauty.
- Double-click a node in an ICE or MaterialX graph: its Parameters in a
  window, as an operator's (an ICE compound is gone into, as File >
  Settings > General says). Shown while its graph is open.
- Settings > Viewer, Start with: the shading (Hidden Lines to start with)
  and Show all geometry a new Imago's Viewer has.
- D over the Viewer opens Settings at its Viewer page.

### Changed
- README: a Python (in progress) section.
- Operator names are unique in their graph, for a Python API to come: one
  from a menu or the Tools bar numbered (`LoadUSD1`, `Merge1`, `Merge2`, the
  lowest free); a name typed taken when its field is left, numbered when
  another has it; `/`, `.` and `:` made `_` as spaces are. Older files keep
  their names, a repeat numbered. The examples' operators of a default name
  are numbered too (the regression baseline written again).
- ICE nodes the same: unique in their graph, numbered from the add menu
  (`Add1`, `Scatter2`; it was `Add`, `Add2`), a name typed taken when its
  field is left. A compound made from a selection or a snippet is numbered
  as one placed (`Lift1`), and so is what its promoted ports are called
  after (`Add1 B`).
- Image operators' numbers have a slider beside their field (a typed value
  may go past it); colours (Gain, Offset, Constant) are one value and a
  slider with a square for the picker, red, green and blue apart once they
  differ; sizes and corners side by side, not one above the other.
- Image operators' sliders: a thin dark grey bar on a thin rail, as the
  snapshots bar's, not a round knob.
- Image operators: a parameter off its default has a dot by its name and a
  reset button at the end of its row, as Render Settings' have.
- Write Image, Automatic, for PNG, JPEG, TIFF and TGA: as the Image Viewer
  shows it (its display and view baked in), so the file matches the screen;
  it was sRGB-encoded with no view, brighter and harsher than the screen.
- Node Graph, P: its Parameters 100 wider to start with (480).
- File > Open frames the graph, as F does.
- Scene Explorer: the geometry toggle is Imago's checkbox, filled when on,
  further from the right edge; Show all geometry's box the same.

### Fixed
- An image operator's colour picker closed on the first drag on its
  wheel: the row's layout changed as the channels parted, and the picker
  with it.
- Dark schemes: drop-downs barely showed on the panel; they have a lighter
  grey edge, as Light's darker one (Light unchanged).
- Putting down a MaterialX operator from the add menu with Enter went
  inside it: the Enter was seen again by the graph.
- Scene Explorer: a selected row hid its geometry toggle.
- A MaterialX node's Parameters window grew wider every frame.

## [0.5.24] - 2026-12-08

### Added
- Rray 0.3.42: its subsurface walk guided towards its way out (Dwivedi, as
  Cycles'), always: cleaner skin, the same result.
- Render Settings, AOVs tab, Product: Half float (on to start with), the
  ticked AOVs written as half floats (their `driver:parameters:aov:format`),
  else as floats. Rray's files follow it too.
- Render Commons, Output: EXR Compression (None to DWAB; ZIPS, one line at
  a time, to start with), on the product for Arnold and Karma; Rray's
  files written so.
- RenderNode operator: renders what comes into it (its inputs merged, as
  Merge's) on Local Submit or from the command line. Mode: Imago Render (the
  Render Settings' renderer, to their products; Local Submit renders the
  saved file in the background, `xms --headless … --render … --node NAME`),
  Scene Description (the .usda written to its Scene Description path, also
  by `--write --node NAME`), Custom (nothing yet). Frames as Write USD's.
- Viewer shading: Random ID, each primitive a colour of its own.
- Viewer: Show all geometry as a square under the A, the Scene Explorer's
  toggle; Wireframe on Shaded as a square under it.
- F12 over a pane, as XSI's: it fills the area alone; F12 again, the layout
  as it was.
- Colour picker, after Gaffer's, everywhere a colour is set: a hue and
  saturation wheel, a value bar, R G B, H S V (and A) rows, each a number and
  a bar; was and now; Cancel and OK. Typed values go past 1, the bars stop
  at 1; drawn through the Viewer's view. It replaces egui's.

### Fixed
- Rray 0.3.43: subsurface keeps the colour asked. Skin lost 7, 11 and 12% of
  red, green and blue under SSS (it went orange, and blurred less than
  Arnold's); now within 2% of the same surface shaded diffuse, as Arnold's.
- Rray 0.3.44: subsurface at small radii (0.001) no longer goes warm: its
  walk started a scene-sized step under the skin and lost blue most.
- RenderNode: Local Submit with changes not saved says so and waits (it
  renders the file as saved, so they were not rendered). Each file written
  says its channels, half floats and compression in the console; each AOV's
  row shows its format (color3h with Half float).
- Rray's images written to disk (headless, RenderNode) hold its AOVs, as
  Arnold's: `diffuse.R`… beside the beauty. Only the beauty was written.
- Wireframe on Shaded turns off when Hidden Lines or Wireframe is chosen
  (edges drawn twice).
- Colour picker: OK and Cancel close it (they kept it open).
- Tools bar: System Commands reads System Cmds, inside the bar.
- Node graph: the first operator put down in a new graph jumped to the
  middle (a framing asked of the empty graph waited for it).

### Changed
- Write USD: its file starts as `$GDIR/$OPNAME.usda`.
- The Timeline is a bar, as the Tools and Selection: fixed along the
  window's bottom between them (they reach the bottom), as tall as its
  rows, no title; Window > Timeline shows
  and hides it. A layout saved with it as a tab shows the bar.

## [0.5.23] - 2026-12-08

### Added
- Image operators: round ends, as Illusion's and Shake's, the 2D apart from
  the 3D. Colour Correct and Blur take a Mask on their right side: their
  change only where its alpha is. Load Image is larger, its frame shown
  (through the Image Viewer's view), its file, size and colour space under
  it.
- Node graph: a double-click on an operator opens its Parameters in a
  window of their own, pinned to it and titled with its name, moved by its
  title bar and closed by its cross (one per operator, closed when it is
  deleted, never docked), as 90s programs had them. Going inside an ICE,
  MaterialX or compound's graph: Enter, ↓, or the arrow at its bottom right.
- File > Settings > General: what a double-click on an operator does:
  Parameters window, Go inside, or Go inside, else Parameters window (the
  default).

### Changed
- Node graph: a node moves when dragged from anywhere on it (its buttons and
  ports aside), Load Image's preview included; it moved by its top half only.
  A double-click on a node's lower half no longer renames it (its
  Parameters' Name does). Image operators: name and type centred in the
  top half, the bypass and view buttons in from the ends, no freeze or
  ghost.
- Viewer: draws in the working space (ACEScg), as renders and the Image
  Viewer: one working space in Imago. Typed colours are taken as ACEScg (as
  Rray and Arnold take them; they were linear Rec.709, less saturated than
  rendered); an 8-bit texture is converted from sRGB, a float one (EXR) is
  taken as already in it, as the renderers' Auto rule. A Rray render in the
  Viewer showed desaturated so too.

### Fixed
- Image operators' Parameters: a value of several numbers (Gain, Offset, a
  Constant's Colour, Translate, Scale, Pivot, Blur's Size) on one line, R G B
  (A) or X Y, as everywhere in Imago. They were one under the other.
- Image Viewer: an image with no colour space of its own (a render, Load
  Image on Automatic for an EXR, an image operator's) showed as linear
  Rec.709, not the rendering space (ACEScg) it is: less saturated than
  chosen as ACEScg, and than a saved PNG. The image operators' conversions
  (an 8-bit file into the working space, Write Image out of it) went to
  linear Rec.709 too. Now ACEScg everywhere; the Viewer keeps its own.

## [0.5.22] - 2026-12-07

### Fixed
- A test failed on every release: it compared the shipped Frame Camera
  with the build's, version stamp included.

## [0.5.21] - 2026-12-07

### Added
- Frame Camera compound (Cameras, in the add menu): each camera of the
  Scene moved along the way it looks until the Target's box fits its view,
  centred and focused there; Padding for room around it. An ICE snippet
  inside.
- ICE: a prim's placement (`transform`) and a camera's lens (`focalLength`,
  `horizontalAperture`, `verticalAperture`, `focusDistance`) as Object
  attributes to read and set: a graph can move a camera, a light, a mesh.
  Get Bounds (ISL `get_bounds`): the box around a reference's prims.
- Viewer, right-click, Create > Camera from View: a Camera operator where
  the Viewer's perspective camera is, seeing what it sees (its place and
  turn, field of view, the view's shape, focused where it orbits), merged
  into the scene viewed. In the scene's up axis and units.
- Viewer, Camera tool (one camera selected, buttons at the left): Lock View
  (look through it, navigating moves it), Focus Point (a click or drag on a
  surface sets its focus distance to that depth), DoF View (planes in focus
  and at the near and far ends of what is sharp, by the thin lens).

### Changed
- Create > Camera: at the origin, looking down -Z. It was set back and
  raised.
- Viewer, right-click: picks nothing. With prims selected, their menu;
  without, the scene's (Create, framing, shading). It selected what was
  under the cursor.
- Load USD's → MaterialX and → MaterialX + Bind All: a UsdPreviewSurface
  network comes in as standard MaterialX nodes, wired as it was:
  `standard_surface` (USD's defaults kept), `image` for each texture (colour
  space, wrap, a channel through `separate4`, a normal map through
  `normalmap`), `geompropvalue` for a primvar reader, a 2D transform as its
  math. It was USD's own nodes, which some renderers and the editor don't
  take. Displacement and occlusion are left out.

### Fixed
- Rray 0.3.40: depth of field takes the lens in millimetres on any stage.
  On a metre scene the blur was 100 times too strong; renders now match the
  Viewer's DoF View.
- → MaterialX + Bind All: its wires were only half made (the inputs knew
  them, the graph didn't): none were drawn, the binding cooked without its
  materials, and its dropdown still listed them. Now wired as a hand-made
  wire is: Load USD into the binding, each material into its own input,
  what read the Load USD from the binding, and a free input after.

## [0.5.20] - 2026-12-06

### Fixed
- Rray 0.3.38: a dome HDRI's sun lit about a quarter too dimly (its values
  were capped at 65504 as the map was read; a float EXR's sun goes far
  past). Rray's key light from an HDRI now matches Arnold's; a small sun is
  also 5 times less noisy at the same samples.

## [0.5.19] - 2026-12-06

### Changed
- Rray 0.3.33 to 0.3.37, subsurface (skin) much closer to Arnold: less
  noise at the same samples; light goes in by a rough refraction; the
  subsurface radius per channel goes as far as authored (it was converted
  as a colour, red's shortened by a quarter). Colours typed in materials,
  lights and colour primvars are taken as the working space (ACEScg), as
  Arnold takes them: they were taken as Rec.709 and converted, paler.
  Saturated colours render more saturated in Rray than before.

### Added
- Image Viewer: right-click the image to save it. Save Raw Image writes
  every layer and channel as rendered (OpenEXR); Save Image writes it as
  shown, exposure, view and display transform baked in (PNG, JPEG, TIFF).
  A snapshot shown is the one saved.
- Load USD: **→ MaterialX + Bind All** beside Materials: every material
  with a network made a MaterialX operator, all wired into one Material
  Binding after the Load USD, a row per primitive bound to its own, as in
  the stage. What read the Load USD reads the binding.
- Load FBX: the file's materials come in as Material prims under
  `/materials` (`/fbx_materials` when the file has a node there), each a
  UsdPreviewSurface of its colour, roughness, metalness, opacity, emission
  and colour and emission textures, bound by path.

### Fixed
- Write USD: what is written is valid USD whatever it came from. A prim
  name that isn't a USD name is made one (unique among its siblings) and
  the bindings and connections to it follow; a property name likewise; a
  binding or connection to something that isn't a USD path is left out.
  Each said in the write's notes. An FBX's material was written as a
  binding to its name (`<Body Mat.001>`): the layer didn't open.
- Load FBX: nodes of one name under one parent get names of their own
  (`Body`, `Body_2`) and their children follow them; children of a
  renamed node were put under the first.
- Geometry Render Settings on a group: its Scheme (`subdivisionScheme`, and
  any other value that isn't a primvar) did nothing, as USD doesn't inherit
  it. It is now written on every prim below the group too.
- Primitive Inspector, Properties: the primvars a prim inherits from the
  groups above it are listed (`inherited: /group`, with the operator);
  Geometry Render Settings is named as what set a value, not Set Attribute.
- Image Viewer, rendering in Imago: its chosen camera is the one rendered
  (it was always the Render Settings'); a scene with no camera renders
  through the Viewer's view, not one the renderer made up. The Viewer's
  render then takes over cleanly: it was left on that camera.

## [0.5.18] - 2026-12-04

### Added
- Rray Render Settings: Adaptive Sampling (on), Adaptive Min Samples (12)
  and Adaptive Threshold under Sampling: a pixel stops once clean, Samples
  (now 24) the most it takes. Rray 0.3.29, 0.3.30.

### Removed
- Rray's Hair Extra Samples (Render Settings and per prim): at equal time
  more camera samples cleaned grooms better. Rray 0.3.31.

### Changed
- Rray Render Settings laid out again: Sampling (Adaptive Sampling first),
  then Ray Bounces (Bounces, Hair Bounces). Subsurface Walk, Hair Soft
  Bounces and Hair Far Field moved to Global Override: on unless ticked and set off (a prim's own hair
  settings still win). The Hair group is gone.
- Rray's Threads: 0 every core, N that many, -N every core but N; -1 by
  default (one left for Imago).

### Fixed
- Rray in the Image Viewer (or to disk) renders through the Render
  Settings' camera again, not the Viewer's last view; it dices from that
  camera too.
- Rray Hair rendered as plain grey in builds made on another machine: Rray
  now carries its MaterialX libraries in the build. Rray 0.3.28.

## [0.5.17] - 2026-12-04

### Added
- Rray: Hair Extra Samples, in Render Settings' Hair group and per prim in
  Geometry Render Settings: light samples on hair the camera sees, times
  the usual. Rray 0.3.27.
- Ctrl+D (Cmd+D) duplicates the selected nodes, beside them, in the
  network, ICE and MaterialX graphs (the clipboard left as it is).
- MaterialX graphs: copy and paste (Ctrl+C, Ctrl+V), the nodes and the
  wires among them, under the pointer, into any MaterialX graph.
- The file browser opens where a path field's path is, its file picked;
  an empty field: the last folder visited, as before.
- Rray Render Settings: the Hair group's settings named Hair Extra
  Samples, Hair Soft Bounces and Hair Far Field.
- Rray Hair: Medulla (Look), fur's scattering core: softer, brighter,
  less glassy fur. The Fur and Grey presets set it. Rray 0.3.26.
- Geometry Render Settings (Rray): a Hair group, Hair Soft Bounces and
  Hair Far Field per prim, over Render Settings'. Rray 0.3.25.

## [0.5.16] - 2026-12-04

### Added
- Rray Render Settings: a Hair group with Hair Bounces, Soft Bounces
  (hair widened after the first bounce: no fireflies) and Far Field (each
  strand averaged across its width: less than half the noise on a test
  groom, about 5% darker), Hair Bounces (10). Both on. Rray 0.3.24.
- Curve Attributes (Used, All) under Rray's Geometry settings.
- Rray Hair (`rray_hair`) in the MaterialX library: hair and fur in the
  way of 3Delight's shader. Melanin or dye, Specular Color, roughness
  along and around, Synthetic Fiber, a Diffuse layer for dirt, variation
  per strand; presets (Blonde, Brunette, Black, Red, Grey, Fur, Doll) in
  its parameters. Rray 0.3.22.

### Fixed
- IPR with Rray: a shader input set for the first time (a slider first
  moved, a preset) is applied live, as a change to one already set; it
  loaded the scene again. The scene loaded before is let go before the
  next loads, so two big grooms are never in memory at once (it ran out
  of memory). Rray 0.3.23.
- IPR with Rray: each reload kept the USD stage it read (Rray frees it
  when the loading thread ends, and Imago loaded on its renderer's
  thread, which never ends), so memory grew by a groom at every reload.
  Rray now loads on a thread of its own.
- Primitive Inspector: curves' and points' UVs are listed where they
  are, by name (they were counted as Corner but not shown).

## [0.5.15] - 2026-12-03

### Added

- Rray's Render Settings: Bucket Size, Texture Footprint, Texture Cache
  (MB), Max Level (subdivision cap), Curves (off: hair, fur, grass left
  out) and Threads (0: every core but one), as its command line has them
  (Rray 0.3.20, 0.3.21). Max Level and Curves are read when the render or
  IPR starts; Threads rebuilds the IPR's threads when it changes.
- docs/reference/nodes.json made again: Geometry Render Settings in it.

- Geometry Render Settings operator (Render): renderers' settings per prim,
  a tab each, Rray first then Arnold, as Solaris' Render Geometry Settings.
  Tick a setting to set it on the prims its Prims Location names (as Set
  Attribute). Read from each definition's new `geometry` list: Rray's
  subdivision scheme and level and opaque shadows; Arnold's subdivision,
  displacement, ray visibility, shape and volume settings.

- Look Through a light (not a dome): the Light tool's eye button (or the
  light's right-click menu), off back to the view you had. A square view, a
  spot's as wide as its cone. Navigating moves the light, aimed where you
  look, as Houdini's (its operator, or a file's light in the Interactive
  Edit Session). The Viewer's camera menu lists cameras only.
- Selecting a light, camera or shape operator in the Node Graph selects the
  prim it made in the Viewer and Scene Explorer (the other way already
  did).

### Changed

- Rray's Bucket Order is a spiral by default again. Its Filter Width shows
  its default, 1 (box's own; Mitchell's is 4), not 0.
- Drop-downs' buttons are the grey of their open list.
- A choice of more than two options is a drop-down everywhere in the
  parameters (Rray's Sampler, Arnold's subdivision Type…); two stay side
  by side. Drop-downs are grey, a shade under the panel, not white.
- Rray's Subdivision Pixels is per prim, in Geometry Render Settings' Rray
  tab (`primvars:rray:subdivPixels`, inherited below); in Render Settings
  it moved to a Global Override group, off by default, over every prim's
  own (Rray 0.3.18). The Rray: displacement example sets it per prim.
- Geometry Render Settings: each value beside its tick, greyed out until
  ticked, with Render Settings' ticks and choices.
- Render Settings: a definition's setting may be `optional`: a tick beside
  its value, written only while ticked. Rray's Global Override Subdivision
  Pixels is one (off by default, 2 when ticked).
- openusd 0.1.4 is gone: the fallback root-layer reader (`usd_scene.rs`,
  `usda_text.rs`, `usd_loader.rs`) reads through Imago's openusd 0.8
  (`xms_usd::openusd`), as everything else does. One openusd, one version.

### Fixed

- Rray IPR ignored Subdivision Pixels set per prim: Imago writes a
  constant primvar as an array of one, which Rray did not read (Rray
  0.3.19).

## [0.5.14] - 2026-12-03

### Added

- Wrap Landmarks: pairs of points, a point of the Base and its place on the
  Scan, found by shape (where the two meshes agree) or set by hand. Selected,
  the Viewer draws the Base and the Scan side by side, each pair numbered on
  both with a dotted line between: click the Base then the Scan to add a
  pair, drag a number to slide it, Delete to take one away, Esc to drop one
  begun. Find Again and Clear in its parameters.
- Align Scan: the Scan moved, turned and (Scale) scaled onto the Base by the
  landmarks, least squares. The Base keeps its place and size.

### Changed

- Wrap takes a Landmarks input and fits the Base where it is onto the
  aligned Scan; it no longer moves the Base onto the Scan or edits landmarks
  in the Viewer. Move Base onto Scan (on in graphs saved before) does it as
  it did. The example is now Wrap Landmarks, Align Scan and Wrap.

## [0.5.13] - 2026-12-02

### Added

- Rendering example "Rray: displacement": a cube subdivided into a ball,
  displaced by a checker through a MaterialX displacement, diced in
  raster space. `examples/textures/checker.png` (made by
  `make_checker.py`) ships with the examples.
- Rray dices from the Viewer's view when no Dicing Camera is named: a
  renderer is told the view before it loads (`Renderer::through`), and
  Rray keeps that view for the IPR session (Rray 0.3.17).

- Rray displacement and raster-space subdivision (Rray 0.3.15): Render
  Settings' Subdivision Pixels (`rray:subdivPixels`) and Dicing Camera
  (`rray:dicingCamera`). See docs/rray.md.
- docs/dev/python-api.md: the Python API plan, agreed, for later.
- Load USD in line: an optional input. Load USDs in Sublayer mode wired one
  to the next are one layer stack (the lowest strongest), composed by
  openusd from a root layer in memory: model, shaders and overrides compose
  as USD has them, each file read once. Write USD writes them as
  `subLayers`. Anything else wired in is merged with the stage.

### Changed

- A prim selected in the Viewer selects the operator that made it, of any
  kind: a Load USD for a file's prim too, not only lights, cameras and
  shapes. Not while Paint Attribute, Edit Poly, UV Edit or Wrap is
  selected, so their tools stay.

### Fixed

- F frames a selected light or camera (by its drawn shape); it framed
  nothing.
- Finding a file's prim's Load USD read its file again for a stack's
  strongest: now by path, nothing read.

## [0.5.12] - 2026-12-02

### Added

- Light tool: with one light selected, square buttons at the Viewer's left
  place it by a click on a surface: Specular (its highlight there), Diffuse
  (along the normal), Aim (turned to it). A drag slides the point; Shift
  and a drag sets the distance. Into the light's operator, or a file's
  light into the Interactive Edit Session.

### Changed

- Viewer and Edit Poly: Shift adds to the selection, Ctrl takes away, a
  click and a box alike, as Houdini, Maya and XSI (were Ctrl adds, Shift
  takes away). A prim an operator made (a light, a camera, a shape)
  selected in the Viewer selects that operator in the Node Graph too.
- Light tool: a press on a light or a camera nearer than any surface, or
  on nothing, selects as usual (a click or a box), the tool still on.
- An operator dragged into the Viewer goes after the one shown (the view
  flag's), not the selected one, in line. One with no input (a camera, a
  Cube) is merged with it by a new Merge, which is shown: it is in the
  scene at once, ready to move.
- The Light operator has an optional input: wired, it passes on what comes
  in with the light added, so lights go in line instead of into a Merge.
  Unwired, as before.

## [0.5.11] - 2026-12-02

### Added

- An example for every operator and every ICE node in File > Examples:
  Attributes: normals, tangents, UVs; Organise: copies, names, parents,
  collections; Load VDB: a level-set sphere (`examples/vdb/sphere.vdb`);
  ICE: noise and maths; ICE: logic and conversions; ICE: rotations,
  matrices and arrays; Time Warp and Blend; Lights and light linking;
  Compositing: a slate. Rig: human leg has an Envelope. 25 examples kept out
  of the menu are back in it: the USD prims operators, clip basics, T-pose
  and export, Body Collide, Capture and Skin, Human Limits, every rig,
  Instancing, Snippets: stick to a surface, Edit UV islands.

### Changed

- Wrap fits onto the part of the scan the base is (a head onto a bust with
  its shoulders and hair), not only onto a whole scan: aligned in its own
  orientation or by principal axes, at the scan's size and smaller against
  its top, refined by closest points both ways. Its pull is smoothed by
  weight and its last steps keep polygons from folding into the scan's
  creases. Its example is now Wrap: a base head onto a scan
  (`examples/wrap/`); the sphere onto the pig's head is gone.
- The build scripts start Imago after the build (`--no-run` not to;
  `--run` is still taken).

### Fixed

- Selection Tool: Main Parameters of a light or camera an operator made
  go on that operator (as a move does), not into an Interactive Edit
  Session. A file's prims still go into the session.
- Rray IPR: a pass cut short no longer goes under the next one, so old
  buckets don't pile up while orbiting. Buckets render in random order
  (Bucket Order, `rray:bucketOrder`; spiral still there). Needs Rray
  0.3.13.
- Rray IPR: orbiting a light scene (a small object, much background) lagged
  and ghosted: the quick pass was skipped once full size was quick, and the
  final's first pass, cut short each move, left the old image under it. The
  quick pass now always runs.
- IPR (Rray and Arnold): a light moved or changed from its operator, with
  a SetAttribute or Edit Primitive on a file below it, reloaded the whole
  scene: their stage tree is made anew each cook. Equal trees are now the
  same: only the light's edit goes.
- IPR: an empty Xform or Scope an operator makes again each cook (the
  Collection operator's holder, a group, a location's parents) no longer
  reloads the whole scene on every upstream change.

## [0.5.10] - 2026-12-01

### Changed

- The node and ICE node references are no longer checked in CI (every
  panel change failed the build): `XMS_DOCS_UPDATE=1 cargo test --
  --ignored` writes them again, by hand, before a release.

### Added

- Rray renders subsurface by random walk (Rray 0.3.11): light goes into
  a closed mesh and comes out elsewhere. An open mesh shades as diffuse,
  with a warning in the log. Subsurface Walk (Render Settings, Rray) off:
  the old diffuse look, faster.
- Rray renders hair (Rray 0.3.10): a MaterialX `chiang_hair_bsdf` material
  on curves. New Rray AOV: Hair Combined, all the hair's light (the beauty
  minus it, the hair's shading gone).

## [0.5.9] - 2026-12-01

### Added

- Node reference: a page for every operator of the Add menu (118) and every
  ICE node (95), with its inputs, outputs and every parameter by tab and
  group, its type, default and tooltip, and the choices it is shown after.
  Made from the program: a test draws every panel and fails when
  `docs/reference/` no longer matches.
- Pages: Welcome, Download and install, Menus (every item), Keyboard and
  mouse (every key), Command line and environment (options, environment
  variables, the settings folder's files).
- Rray renders AOVs (Rray 0.3.7): diffuse, specular, transmission, SSS,
  coat, sheen, direct, indirect, emission, background, diffuse albedo, P,
  N, rest P and Z. Tick them in the Render Settings' AOVs; the Image
  Viewer lists them when the render finishes. They add up to the beauty.

### Changed

- The Paint operator is now Paint Attribute (what it makes: point
  attributes). Files saved with Paint still open.
- The Viewer's A and its Attributes box are one grey shape, rounded as
  before; the box sits 8 px off the buttons under the A, its spacing as
  before. The A and light buttons are exactly square, one size (the bulb's
  was a little wider).
- The snapshot bar's slider is wider (the menu and name a third
  narrower), a vertical bar to drag, a tick at each snapshot.
- The Viewer's light button now matches the A exactly (its grey was 2 px
  bigger).
- Rray reads textures and HDRIs through Imago's OCIO config, as Imago and
  Arnold (Rray 0.3.9): an HDRI with no colour space is ACEScg, as Arnold
  reads it; Rray took it as linear Rec.709, so its colours were duller.
- Rray is the default renderer: a Render Settings operator put down, the
  Viewer's renderer menu and `--render` without Render Settings use it,
  Arnold installed or not. Files saved with Arnold keep Arnold.
- Rray's AOVs fill in bucket by bucket as the beauty does, as Arnold's
  (Rray 0.3.8); they came when the render finished.
- Rray renders outline their buckets in orange in the Image Viewer when
  IPR is off, as Arnold's.
- The Viewer's **A** opens the Attributes box to its right; the light
  button under it no longer moves. Both buttons are the same square.
- The Viewer's snapshot bar, open, is half the Viewer's width and keeps it
  between the active render and a snapshot.
- The build scripts (`build.sh`, `build-macos.sh`, `build.bat`/`build.ps1`)
  install whatever the build needs and is missing every time, then build:
  no `--deps` to ask for it (still taken). Rust is brought up to date only
  when older than Imago needs; on macOS Homebrew is installed for ffmpeg.
  `--no-build` only installs. `site/build.sh` installs Rust when it is not
  there.
- The website is the documentation, as a DCC's help: the contents down the
  left as a tree in parts (Getting started, Interface, Scene and USD,
  Modelling, Procedural: ICE, Animation and characters, Look development and
  rendering, Reference, For developers, Release notes), where the page is
  above it, a search over every page. The magazine page is gone; the
  downloads are on Download and install.

### Fixed

- Rray: a smooth low-poly mesh (Imago's Sphere) no longer looks faceted
  along its shadow edge (Rray 0.3.9, the shadow terminator).

## [0.5.8] - 2026-11-30

### Fixed

- Rray in IPR: a light from a file loaded the scene again (seconds) when
  its Intensity, Exposure or Colour changed. Now only its attributes, as
  when it moves.

## [0.5.7] - 2026-11-30

### Added

- A light bulb button in the Viewer: the lights drawn (and picked) or not,
  in the scene and over a render. On to start with.
- Main Parameters in the Selection Tool bar: a light's Intensity, Exposure,
  Colour and Normalize, a camera's Focal Length, f-Stop and Focus Distance,
  set on every selected prim of that type in the Interactive Edit Session.
- Rray in IPR takes edits in memory, as Arnold does: moving, hiding or
  showing objects, lights' attributes and the Render Settings no longer
  load the scene again; only Rray's top-level BVH or its lights are rebuilt.
  Deformers (points, primvars) rebuild only that mesh; a shader's values
  recompile only that material.

### Changed

- Edit Session is now Interactive Edit Session (old files still open), and
  the planned Interactive Groom Interactive Interactive Groom: sessions of edits
  made by hand are called interactive.

### Fixed

- An Edit Primitive selected made the interface sluggish on a big scene:
  its Parameters looked through every prim at every frame. Now only when
  what comes in, its locations or its Type change.

## [0.5.6] - 2026-11-30

### Added

- Rray renders light links (Rray 0.3.6): the Light Linker's `lightLink` and
  `shadowLink` collections, the dome's too.
- Rray: depth of field from the camera's f-stop and focus distance, the
  near clipping plane, and bump maps (MaterialX `bump`, `heighttonormal`).
- Rray renders interactively as Arnold's IPR: a quick pass at 1 sample with
  the full lighting (smaller while slow, skipped once quick enough), then
  passes of 2, 4, 8 … samples, each in big buckets from the centre over the
  last image. Progressive in Rray's Render Settings, on; off: buckets.
- Restart IPR in the Viewer's renderer menu: renders again from the start.
- Rray: Motion Blur and Depth of Field in Render Settings, on by default; off
  renders an instant, or every camera sharp.
- Rray: Default Light in Render Settings, on by default. Rray's sun and sky
  light a scene with no lights; any light turns them off. Off: never.

### Changed

- Imago uses Rray from its `main` (Rray 0.3.4 on), not its `xms` branch.
  Rray now has its own versions, changelog and releases.

### Fixed

- Rray rendered no motion blur when the Render Settings named no camera: it
  now takes the scene's one camera's shutter, as Imago does, and follows
  Disable Motion Blur.
- Rray: with Path Regularization off, a polished metal's interreflections went
  black (smooth reflections were dropped after any rough bounce). Now only
  after a diffuse one, as Arnold's caustics off.
- The render's time stops when it finishes or is stopped, and stays until
  the next one starts. The Image Viewer shows it too.
- Rray: a DistantLight with no intensity written got 1, not USD's 50000, so
  Blender's sun could render nearly black.

## [0.5.5] - 2026-11-30

### Changed

- 0.5.4 rebased onto Wrap and the theme change, so one tag on `main` has
  both: Rray, Wrap, the ADHD theme. No other changes.

## [0.5.4] - 2026-11-30

### Added

- Wrap (Modify): one mesh's topology fitted onto another's shape, as R3DS
  Wrap does, its landmarks found rather than clicked: aligned as a whole,
  warped through the landmarks, pulled onto the scan in passes. Move any
  landmark with the Viewer's Move handle. Example: Wrap: a sphere onto a
  head. See [docs/wrap.md](docs/wrap.md).
- Rray, the pure-Rust path tracer, renders in Imago: pick Rray in Render
  Settings and render in the Image Viewer or the Viewer. Built in, nothing to
  install. A quick preview first (a quarter size, 1 sample), then the full
  render in buckets. Edits load the scene again for now. Its settings
  (samples, bounces, sampler, clamp, filter) are in Render Settings.
- Headless `--render` renders with Rray when the scene's Render Settings
  name it, each product's file written from Rray's image (EXR, or PNG,
  JPEG, TIFF by the name).
- Rray's previews get smaller while they take long (a heavy scene, the
  camera moving), down to a sixteenth of the size, and back up when quick.
- Rray's load (timings, triangles, warnings) in Imago's renderer log.
- Viewport Render Settings (File > Settings > Renderers), one per renderer
  that renders in the Viewer: used when the scene has no Render Settings, so
  Arnold renders in the Viewer without one too.
- The Viewer's renderer menu has Rray beside Arnold: rendered live through
  the Viewer's camera, following it as it moves.
- ICE: To Integer, To Float and To Vector (a Convert category). ISL:
  `int()` (a float cut towards zero), `float()` of a boolean, and an
  assignment of a float to an int.
- Operators dragged from the Operators bar into the Viewer: added after
  the selected operator, else after the one shown, first input wired.

### Changed

- The ADHD theme is gone: Light and Dark remain. A saved ADHD scheme opens
  as Dark.
- Karma's renderer definition is kept out of the built-in ones for now
  (`assets/renderers/karma.json` stays; copy it into your renderers folder
  to bring its settings back). Arnold is the default renderer. husk still
  renders through the Render Command. The DeLorean example renders with
  Arnold.
- Paint: saving deletes the operator's earlier `.mcol` files, those the
  graph no longer names.
- docs/paint.md: Random, ID weights, the keys, the file clean-up.

### Fixed

- Arnold in the Viewer was slow to navigate with Render Commons in the scene:
  it wrote the products' files and every AOV each pass. Through the Viewer it
  now renders only the beauty into Imago's image, over the whole view with
  square pixels (not the products' overscan or pixel aspect).
- The Image Viewer rendered a Rray Render Settings with Arnold, or ran a
  command line (code 127): a RenderSettings prim's renderer was guessed from
  its attributes. Each Render Settings operator now names it
  (`xms:renderer`), the last one's on a prim shared.
- Rray in the Viewer went black while the camera moved: each preview showed
  its empty buffer first. Previews now show only when done, and one in flight
  is never cancelled (the newest view starts after it).
- The Image Viewer rendered with Arnold when Render Settings picked rray:
  the session already running was kept whatever the renderer. A session of
  another renderer is now stopped and the chosen one started.

### Documentation

- README, ARCHITECTURE, docs/render.md and docs/rray.md: Rray in Imago,
  on its way to being Imago's native renderer, its command line and viewer,
  and its repository.

## [0.5.3] - 2026-11-28

### Changed

- Templates are now **Examples** (File > Examples), in the code too, by
  type (Modelling, USD, ICE, Paint, Shading, Animation, Rigging,
  Rendering) rather than by author: 24 in the menu. The other 52 are kept
  out of it, still built and tested, to bring back if needed.

### Fixed

- ICE Get Reference: a path named by two rows is kept for each (the
  Instancer's Proto Indices count rows), so IDs painted for prototypes added
  as new rows get them. Before, the repeat was dropped and those IDs fell
  on the last prototype.
- The Primitive Inspector shows int and bool attributes as whole numbers.
- Paint: an ID channel's names can be typed at the end (a trailing comma
  is kept while typing); a name added at the end is the next ID, and an ID
  with no name shows its number and colour.

### Added

- Paint: an ID channel's companion weight (Weight, on by default): each
  stroke on the IDs also paints the float channel `<name>_weight`, raised
  where an ID is painted and lowered where it is erased, so painting biomes
  alone can place instances. Multiply it with a density in ICE, or use it
  alone.
- Paint: a Random brush. On a float channel it paints towards random values
  between Min and Max (0 to 1); on an ID channel it picks one of the
  channel's IDs at random. Each point keeps its pick for the stroke.
- Example **Instancing: trees on a mountain**: a mountain made in ISL, and
  the forest's pine and stone scattered on it in ICE by the tree line.

### Interface

- The Viewer's Hidden Line Removal is now called Hidden Lines.
- Dropdowns and menus open on the press: hold, move to an option and let
  go to pick it. A quick click still opens them.
- A new Paint operator has one channel, density.
- The menu bar: with one menu open, moving onto another opens it, no click
  needed.
- The side bars have titles along their tops: Operators on the left,
  Selection Tool on the right.

### Documentation

- Credits for Mesh Colors: Cem Yuksel, John Keyser and Donald H. House,
  with links to the papers, in the README and docs/paint.md.
- The README: Paint among the key points; the Edit Session screenshot
  large, the other two side by side under it.

## [0.5.2] - 2026-11-28

### Added

- Paint: a new operator painting attributes on the points of the prims it
  is given, a float channel (a heat map in the Viewer) or an ID channel (a
  palette). Its brush adds, subtracts, sets, smooths, floods and erases,
  with falloff, mirror in X and a slope limit. Its values are saved beside
  the graph in a compressed `.mcol` file named by its content, and carried
  over to new points when the mesh changes.
- Template Paint: a meadow scattered in ICE: hills, a painted density and
  biome, and an ICE graph scattering grass, fern and rock by them.
- The brush's tools as small square icon buttons, in Paint's Parameters and
  as a column at the Viewer's left while a Paint operator is selected.
- Paint: Shift smooths while painting a float channel. Flood is a brush op:
  click the prim to fill. Strokes and floods are named in the History
  ("Paint: paint density on /terrain/ground").
- Over the Viewer, Q, W, E and R always pick Select, Move, Rotate and
  Scale, shown in the Selection bar; with a Paint operator selected they
  turn the brush off and B turns it on again. B and a left drag size the
  brush.

### Changed

- The Paint category's colour is orchid, apart from Create's green.

### Fixed

- The meadow template's Hills snippet failed (`Expected a type, found
  @P`): its code was not inside `snippet hills ( ) { }`. The ground is now
  hilly, with Height and Frequency as parameters.

## [0.5.1] - 2026-11-27

### Documentation

- The README shows the new interface: two Viewers, Arnold live in one, and
  a move kept in an Edit Session. New key points: editing in the Viewer and
  the Primitive Inspector.

## [0.5.0] - 2026-11-27

### Interface

- A Viewer can be open more than once, each with its own camera,
  look-through, shading and Arnold render (one renders at a time). The
  overlays are shared.
- The Primitive Inspector's Properties list a prim's Local Transform, Parent
  to World and Local to World, the first with the operator that last set it.
- Cube, Sphere, Grid, Camera and Light have a Transform group: Translate,
  Rotate, Rotate Order, Scale (not for a camera, dome or distant light) and
  Pivot. A light's size stays its width, height or radius.
- Moving a prim made in Imago from the Viewer or the Selection bar writes
  into the operator that made it, while nothing after it moved the prim;
  else into the Edit Session, as before. Edit Session only, in the bar, puts
  every move there. Several prims dragged at once go the same way, each
  where it is held.
- Shift+Enter over the Viewer: an Edit Primitive on the selected prims, as
  Enter in the Scene Explorer.
- The Viewer's handles are drawn three pixels wide.
- The handles turn with the prim in Local space (the Selection bar's Global
  and Local); Scale is always along its own axes.
- Maya's middle-button drag: with Move, Rotate or Scale, a middle drag
  anywhere in the Viewer moves by the handle last dragged, drawn yellow.
- A right-click menu in the Viewer: on a prim, editing, its operators,
  selecting around it, Hide, Show, Isolate, Reset Transform, Move Pivot,
  Bind Material, Look Through, Light Links, Frame; on empty space, framing,
  selecting, Show All, Shading, Camera, and Create at the clicked point.

### Fixes

- Forms that look at the scene with ICE left out (Edit Primitive, Rename,
  Reparent, Variant, Rig, Material Binding's lists, the Light Linker, the
  Image Viewer) no longer leave that scene in the cook cache for the Viewer
  to show: ICE instances could vanish after selecting such an operator.
- The template test counts points rather than merging every instance into
  one mesh, which ran out of memory on ICE: instancing.

### Changed

- A Cube, Sphere or Grid is placed by its transform, its points in its own
  space, as a loaded prim is: a Transform after it moves its placement, and
  Write USD writes an `xformOp:transform` rather than moved points. Where it
  is drawn is the same.

## [0.4.0] - 2026-11-26

### Interface

- **The Viewer starts in Hidden Line Removal.**
- **Viewer overlays**: FPS, Memory, Camera, Selection and Render at the
  Viewer's top right, chosen in File > Settings > Viewer > Overlays.
- **Settings**: Parameters' tabs inside its pages, and the Theme on its
  Interface page.
- **File > Settings** opens the Settings window directly.
- **Selection bar closer to XSI's**: the big Select arrow with what a click
  picks beside it; the tools; Translate, Rotate and Scale stacked, X, Y and
  Z down each beside a button for its tool, always shown.
- **xms_xsi_layout is the default layout**, with the graph's Parameters (P)
  shown; a layout keeps whether they are.
- **Select modes as usdview's**: Prims, Models, Instances and Prototypes,
  and Imago's Top.
- **P's Parameters over a MaterialX graph** too.
- **Tidy lays materials out left to right** into a Material Binding, as
  they are wired, instead of above it.

### Rendering

- **Arnold's clamp Max Value is 0 for no clamping**, not 1e30: at 0
  nothing is written and Arnold's own default applies.

### Fixes

- **Prims dropped from the Scene Explorer onto an operator** (Material
  Binding, Light Linker, any with Prims Location) are taken again.
- **ICE instances no longer vanish** from the Viewer and the render after
  selecting.
- **The Viewer comes back from a render** at once, not on the next camera
  move.
- **xms_main_layout is now xms_3split_layout.**

## [0.3.11] - 2026-11-26

### Interface

- **F over the Scene Explorer** brings the selected prim into view, opening
  the rows above it.
- **P's Parameters** open at half the graph's height.
- **Edit Session steps** fit the Parameters, their names all as wide.

### Viewer

- **Selecting no longer slows Imago**: the selection's places are kept
  between frames, not looked up through the whole scene each frame.
- **The Viewer is drawn only when its picture changes**: panning the graph
  or typing in a pane no longer redraws a dense wireframe.

### Rendering

- **Arnold in the Viewer keeps rendering** when the scene brings its own
  OCIO colour manager: that note had stopped it, as if it were an error.

## [0.3.10] - 2026-11-25

### Interface

- **Tools pane**: the operators' categories as coloured buttons down a
  column, after XSI's tool bars; a click opens a box of the category's
  operators, to drag onto the Node Graph (onto a wire to go into it), as in
  Shake, or click to add after the selected operator. New layout
  **xms_xsi_layout** has it down the left.
- **P over the Node Graph** shows the selected operator's Parameters over
  the graph at its top right, in a thin border, as Houdini's network editor
  does; drag their left edge, bottom edge or corner to size them.
- **Tools and Selection bars** down the window's sides: fixed, not tabs.
  Window shows and hides them; layouts keep them.
- **Selection bar**: what is selected in the Viewer, after XSI's main command
  panel: what a click picks (prim, model, top), the move, rotate and scale
  tools, the selection's scale, rotation and translation (local or global)
  to type in, and Edit Selected, Hide, Show, Deactivate. Down the right of
  xms_xsi_layout.
- **Prims selected get the Viewer's handles** when the selected operator has
  none of its own: drag to move, rotate or scale them, each about its own
  pivot.

### USD

- **Edit Session**: what you do to prims from the Viewer and the Selection
  bar goes into one operator, put in after the one viewed on the first edit,
  as steps: one per selection edited, absolute values, the last to set one
  wins. Switch steps off, rename, reorder or delete them; Freeze makes them
  one, Explode puts them in the graph as Edit Primitives.

## [0.3.9] - 2026-11-24

### USD

- **Layers with nothing to draw are read**: a layer of materials and `over`s
  (a look-dev layer for another's prims) showed nothing; it is now listed
  whole in the Scene Explorer, as Solaris lists it. What is under an `over`
  root is listed but not drawn, as USD draws only defined prims.
- **Payloads**: Load USD loads all of a stage's payloads, or none (Payloads >
  Load None), and a Scene Explorer row's right-click loads or unloads one,
  kept as a rule on the Load USD. An unloaded payload is drawn as the box of
  its `extentsHint`, and nothing below it is read: a set of payloaded assets
  opens in a fraction of the time.
- **Render meshes are read when they are needed**: the Scene Explorer's
  render toggle now starts off, as in usdview, and while it is off a stage's
  render-purpose meshes are kept as their boxes and not read. On a production
  set, reading those meshes was more than half of the load. Render geometry
  without a proxy is drawn as its box, so nothing disappears; prims with no
  purpose are drawn as always. Turning render on, rendering, or Write USD
  reads them.

### Interface

- **Phosphor icons everywhere**: the buttons, menus, History, Timeline
  transport, file browser and Add Node categories now use the same Phosphor
  icons as the operators, in place of emoji and Unicode symbols. Phosphor's
  Fill weight ships too: the view flag's eye and a key at the playhead are
  drawn filled in.
- **The Scene Explorer and the Primitive Inspector follow**, as Parameters
  does: the display flag (D, the default), the selection (S) or a pin (P).
  Two Scene Explorers can list two operators' scenes side by side; a prim
  selected in either is selected everywhere.

### Viewer

- **Box select is fast on big scenes**: a box over a scatter of a million
  instances takes a moment, not seconds, and the selection no longer slows
  every frame after it. Past 2,000 outlines, one box goes around each
  instancer's selected instances.

### Node graph

- **The wheel zooms over a node too**: in the Node Graph, ICE and MaterialX
  graphs it stopped while the pointer was on a node.

## [0.3.8] - 2026-11-24

### Interface

- **Show hidden** in the file browser: files and folders whose names start
  with a dot.
- **The Operator Stack is gone**: the node graph is the chain of operators.
  Layouts saved with it load, its tabs left out.
- **The scene graph's grid** is twice as dense.
- **Phosphor icons**: every operator's, ICE node's and Scene Explorer row's
  icon is now one of Phosphor's, one drawing style throughout, shipped with
  Imago as fonts. File > Settings > Interface > Icons: Regular (the default)
  or Light. The interface's own buttons follow.

## [0.3.7] - 2026-11-23

### USD

- **Layer Break**, as Solaris': a Write USD below it writes only what the
  operators after it change. The opinions above it, and the files of the
  stages loaded above it, are left out; prims gone since are deactivated. The
  Viewer and renders still see everything.

### Interface

- **Tabs are instances**: right-click a tab for **Pane** (what it shows
  instead) and **New Tab** (another beside it), or use the **+** of a tab bar.
  Parameters, Scene Explorer and Primitive Inspector can be open in several
  tabs. Layouts saved before load as they were.
- **Most panes open twice**: Node Graph tabs each with their own view and
  graph (the one last clicked in drives the Parameters), Curve Editor and UV
  Editor tabs each with their own view and Follows, Light Linker tabs each
  their own operator. One of a kind: Viewer, Timeline, History, Operator
  Stack, Image Viewer.
- **A Parameters tab follows** the selection, the display flag, or is pinned
  to one operator: its tab shows which, S, D or P in a circle before its
  cross; click the letter to change it. A pinned tab names its
  operator ("Parameters · Transform1").
- **Alt-drag a number of a row** (X, Y, Z, a vector's parts; Option on macOS)
  and the others move by as much. Shift, egui's finer dragging, still works
  with it.
- **A node of one input takes a wire anywhere across its top** (in an ICE
  graph, along the input's row), not only on the port's dot.
- **Enter** goes inside the selected ICE, MaterialX or compound node, as ↓ and
  a double-click do, in the scene graph and in ICE graphs.

### ICE

- **The binding deformers as snippets**: Templates > Martino > ICE has the
  point deformer, the hair deformed by guides and the rigid hair deformed by
  skin as ISnippets, code instead of nodes, carrying as their ICE graphs do.
  Their snippets are in the add menu.
- **ISL**: `matrix(x, y, z, origin)` makes a frame from its axes; a list of
  vectors times a list of numbers is item by item; intrinsics read on another
  geometry (`intrinsic:triP` on a mesh, from a point cloud) are typed by
  themselves.

## [0.3.6] - 2026-11-17

### Rendering

- **Renders in Imago's colour space**: Arnold is given Imago's OCIO config
  (`$OCIO`'s, or Imago's own), its rendering space (ACEScg) and sRGB texture
  for untagged 8-bit textures, so renders match the Viewer and Image Viewer. A
  scene with its own colour manager keeps it.

### ICE

- **Ramp** and **Colour Ramp** nodes: In, 0 to 1, through a float curve or a
  colour gradient of keys (Step, Linear, Smooth, Cubic), edited with the ramp
  widget in their parameters.

### MaterialX

- **Arrays read from USD**: a shader's array inputs (`float[]`, `color3f[]`,
  `int[]`, `token[]`) are read whole, not their first value: Arnold's ramps,
  and MaterialX's array inputs, come back from a stage as they were written.
- **Ramp widget**: MaterialX's `ramp` node edited as a gradient bar with its
  keys as handles (click to add, drag, right-click to remove), or as a float
  curve (keys as greys); its interpolation, Flip and Reset, and a row per key
  with its position and colour picker (or value). Arnold's `ai_ramp_rgb` and
  `ai_ramp_float` (SDK definitions) edited the same way, their colours written
  as `color3f[]`; Monotone Cubic interpolation (Arnold's, and ICE's ramps).
- **Texture colour spaces**: a Colour Space under a texture's file (Auto,
  `srgb_texture`, `lin_rec709`, `acescg`, `raw`, or any of the OCIO config's),
  kept from `.mtlx` files (input, node, node graph and document `colorspace`)
  and USD stages (`colorSpace`, UsdUVTexture's `sourceColorSpace`), written
  back to both, so the renderer converts each texture as it should.

## [0.3.5] - 2026-11-16

### USD

- **Collections**: the Collection operator makes a named set of prims on a
  Collection Location (`/collections`), paths or patterns included and
  excluded, written as a USD collection; files' collections are read. `%name`
  in any Prims Location list takes its members. The Scene Explorer lists them
  under the prim holding them; clicking one selects its members.
- **Light linking**: the Light Linker operator, a table of links: each row's
  lights and prims (or collections), with Light and Shadow toggles (prims
  dropped on the node get a link each), written as the lights' `lightLink` and
  `shadowLink`, which Arnold reads.
- **Light Linker pane**: the table big, beside the lights coming in; a light
  clicked shows its links alone, prims dropped on it get links for it.

### Files

- **Graph files from a newer Imago**: a newer layout is refused, saying which
  Imago saved it; an operator this Imago does not have opens as a Placeholder
  with its wires and is written back as it was on saving.

## [0.3.4] - 2026-11-12

### Rendering

- **Arnold in Imago writes nothing big**: a file's primitive a deformer or
  ICE graph changed stays the file's in the layer, its points and primvars
  sent in memory (with motion blur, as keys), on every reload too: a material
  changed, a prim added, a frame. A heavy groom no longer goes to disk.
- IPR's status says Arnold is loading and preparing the scene, not a guess at
  textures.

### Geometry

- **Tangent** in ICE (Geometry), and `@intrinsic:tangent` in snippets: the
  tangent per point (or corner), as the Tangents operator makes it.
- **Normals**: made per Point (smooth), Corner (hard past a cusp angle) or
  Face, weighed by area, angle or evenly; on curves, what ribbons face.
- **Tangents**: along U of the texture coordinates (or the edges) on meshes,
  per Point or Corner, with Bitangents; along curves.

## [0.3.3] - 2026-11-12

### USD

- **Rename** renames prims: part of the name replaced, a prefix or suffix
  added.
- **Duplicate** copies prims beside themselves, with what is below them, each
  copy a step further moved, turned and scaled.
- **Delete Attribute** and **Rename Attribute** take primvars away or rename
  them, by name pattern; Write USD blocks what went.
- **Set Attribute** sets `documentation` (the prim's `doc`) and
  `customData:<key>` entries, a `:` in the key nesting them.
- **Variant** (Create) takes a **sublayered stage**: what it has below the
  set's prim, written as references to the file's prims, since a variant
  holds no sublayer.

### Instancing

- An ICE Instancer's **prototype taken from a file** is written as a
  reference to the file's prim, not its geometry, while it is as the file has
  it.
- A **file instancer's prototypes take edits**: Edit Poly, materials,
  Set Attribute on one write an `over` on it, every copy changing.

### Rendering

- **Motion blur** for what moves in Imago: renders from Imago (Arnold, the
  Image Viewer's husk, `xms --render`) cook the scene at the camera's shutter
  open and close too, written as time samples. The Camera operator has a
  **Shutter**, -0.25 to 0.25 to start with; a Point attribute `velocities`
  or `accelerations` is written as the schema's. Render Commons' Motion Blur
  off turns blur off for everything, a file's animation included (Arnold's
  `ignore_motion_blur` too).

### ICE

- An **ISnippet** (or Snippet) set to **Run Over** Object, Face or Corner
  sets its attributes there, not per point.

### Interface

- The **file browser** shows each entry's size, date and owner; a folder
  opens on a double-click, a click picks it; the window can be moved.

### MaterialX

- Materials are **checked before Arnold renders in Imago**: a node of no
  library, a wire from nothing or between types that do not join, a loop, a
  node Arnold's MaterialX does not define. The render is not started and the
  problems are said, where Arnold could fail and take Imago with it.

### Graphs

- Shift+drag a node into or out of a wire in MaterialX graphs too, by type.

## [0.3.2] - 2026-11-11

USD work in the scene graph: Transform, Material Binding, Set Attribute, Load
USD and Write USD each do what USD lets them; and the graphs take a node into
a wire, and out of one, with Shift.

### USD

- **Transform: Rotate Order and Pivot.** USD's six orders (XYZ, about X first,
  for new Transforms; graphs saved before keep turning as they did, ZYX), and
  scale and rotation about the Pivot, where the Viewer's handles are. A mesh
  moved in place keeps its primvars; a mirroring scale turns its faces round.
- **Material Binding: purpose and strength per row.** All, Preview or Full
  (`material:binding`, `:preview`, `:full`; the Viewer draws the preview one),
  and ⬇ for `bindMaterialAs = "strongerThanDescendants"`.
- **Set Attribute: keys and arrays.** ◇ beside a row keys its value at the
  playhead, written by Write USD as `timeSamples`; arrays (`int[]`, `float[]`,
  `float3[]`, `color3f[]`, `string[]`, `token[]`) typed between commas.
- **Load USD: Population Mask.** Rows of prim paths: only those prims, what is
  below them and their parents are read; a big stage is read quicker.
- **Write USD: Flatten.** One file of the whole scene, the stages and Imago's
  changes composed into it, time samples kept, `.usda` or `.usdc`.
- **Numbers** very large or very small are written with an exponent (`1e30`).

### Graphs and the rest

- **A node into a wire, and out of one:** in the scene and ICE graphs, Shift
  held, a node dragged over a wire goes into it; dragged a few pixels, it comes
  out of the wires it is in, what fed it joined to what it fed.
- **ICE Instancer:** prototypes given by a Get Reference are that input's
  prims alone.
- **MaterialX files of an older MaterialX** load: a definition renamed since
  (1.38's `ND_normalmap`) is found by its node and types.

## [0.3.1] - 2026-11-11

ICE gets a language: **ISL**, the ICE Scripting Language, code that compiles
into ICE's own nodes, as a node in ICE graphs or an operator in the scene
graph. And the Viewer reads data better: labels as Houdini draws them, points
and wireframe over the shading, curves you can click.

### ISL and snippets

- **ISL, the ICE Scripting Language:** OSL's syntax and types with ICE's
  attributes (`@P += normalize(@N) * amount;`): `if`, loops of a known count,
  functions, and the ICE nodes as functions (`get_data`, `get_array_data`,
  `near_points`, `closest_point_on_surface`, `random`, `noise`). Not a second
  engine: a snippet is lowered into ICE's nodes and runs as fast as they do.
  Its parameters are its ports; errors show with their line. See
  [ISL](docs/isl.md) and [its functions](docs/isl-functions.md), in the HTML
  documentation too.
- **Snippet node** in ICE graphs, three examples in the add menu (roughen,
  relax, stick); **Make Compound** turns one into a compound with its
  parameters as ports; Ctrl+Enter applies the code, on macOS too.
- **ISnippet:** a snippet as a scene-graph operator (Houdini's Attribute
  Wrangle, Imago's way), yellow, its code, Run Over, References and parameters
  in its Parameters tab. **Make ICE Graph** puts beside it an ICreationEngine
  holding the nodes it runs. Two templates: Snippets: roughen and relax,
  Snippets: stick to a surface.
- **References:** a snippet's geometry parameters default to its reference
  inputs (`geometry ground = 1`, or `= get_reference(1, "/set/ground*")`).
  Get Reference on one input searches that input alone: Closest Point, Near
  Points and Get Data no longer find prims at the same paths on another.
- **New ICE nodes:** OSL's noise, ported and checked against its own values
  (Perlin, Simplex and Cell Noise; BSD-3-Clause); logic (Less Than…Not Equal,
  And, Or, Not, and **If**, a value or another per element); OSL's maths
  (Square Root, Power, Exponential, Logarithm, Floor, Ceiling, Round, Sign,
  Modulo, Tangent, Arcsine, Arccosine, Arctangent of Y over X).

### The Viewer

- **Display Attribute's labels as Houdini's:** the text alone with a dark
  shadow, no box, coloured by context as XSI's (points green, just right of
  them; faces lilac and corners amber, centred); a list as a column. Every
  label in front of a surface is drawn: a left-handed mesh no longer loses
  most of its labels, a curved face's centre is no longer hidden by its own
  face, and a dense prim in front (a groom) no longer uses up the labels
  before the rest are reached.
- **Display Attribute's A** opens into a box holding its settings, over the
  picture, and closes again, as a Snippet's code does.
- **Points** and **Wireframe on Shaded**, under the shading modes: every point
  of meshes and curves as a dot, as Houdini's Display Points, and the
  polygons' edges over Shaded and Textured.
- **Curves and points selectable:** clicked near one of their lines, or
  touched by a box, at every copy.
- **The selection** in the Viewer's own blue, a quarter less saturated, so it
  reads on the geometry without glaring.
- **README:** ISL and Display Attribute among Imago's main parts.

## [0.3.0] - 2026-11-10

A milestone: the Viewer becomes a place to look at data, not only shapes, and
the 0.2 series (rendering with Arnold in Imago, volumes, renderers' shaders,
the scene's units and rate) is gathered into one release.

### New in 0.3.0

- **Display Attribute** (the Viewer's **A** button, top left): attributes drawn
  over the prims, each as its type asks. Floats as colours through a ramp
  (automatic range, or Min and Max typed), colours and UVs as themselves,
  vectors and normals as lines, integers, text and lists as labels hidden
  behind what is in front; intrinsics (point, face and corner numbers,
  normals, areas) from a list. Several at once, on the Selected prims or All,
  within limits the Viewer says it reached. The list is saved with the graph,
  Show off when it opens.
- **Box selection in the Viewer:** drag a box to select every prim it touches
  (a mesh's triangles, a light's or camera's lines), behind others too; Ctrl
  adds, Shift takes away, as in Edit Poly.
- **Selection you can see:** a selected prim's wireframe drawn over it in a
  bright blue of the Viewer's own, whatever the shading, its box hidden behind
  what is in front; **F** frames the prims selected.
- **The Viewer starts Shaded**; its shading is no longer kept between sessions.
- **Graphs (scene graph, ICE, MaterialX):** one selection blue for selected
  nodes, wires and picked ports; the box dragged to select nodes is the same in
  all three, and see-through in the dark themes (it was a bright wash).
- **Dark themes:** Hidden Line Removal and Wireframe's wires a mid grey, not
  white; the Primitive Inspector's row numbers and intrinsics' headers a
  brighter blue.

### The 0.2 series in short

- **Rendering with Arnold in Imago** (0.2.5 to 0.2.9): loaded from your SDK at
  run time, nothing to build; IPR into the Image Viewer, every AOV bucket by
  bucket, or live in the Viewer; changes sent to Arnold as you work; the
  `xms` command line headless for farms (`--render`, `--write`, `--run`,
  `--tx`); Arnold's log in Imago; it ends cleanly when Imago quits (0.2.12).
- **Shading** (0.2.12): MaterialX graphs put out volumes as well as surfaces;
  a renderer's own MaterialX definitions (Arnold's 140 shaders, from its SDK)
  offered as nodes, turned on in File > Settings > Renderers.
- **Volumes** (0.2.12): Load VDB brings OpenVDB files and sequences in as USD
  Volumes, a field per grid, rendered by Arnold with `ai_standard_volume`.
- **The scene's up axis, unit and rate** (0.2.9), saved with the graph, and
  composition as USD has it: a Merge's later input the stronger.
- **ICE** (0.2.11): Near Points (a k-d tree over the points), Get Data at an
  index, lists stored per element and read back: capture once, deform every
  frame.
- **Images** (0.2.2, 0.2.3): Load Image and image operators (Merge, Colour
  Correct, Shuffle, Crop, Reformat, Blur, Write Image…) in ACEScg; the Image
  Viewer on the GPU.
- **Releases** (0.2.1): versioned downloads side by side, the version and
  build shown in Imago and written into saved graphs.

## [0.2.12] - 2026-11-10

- **Renderers' shaders from their SDKs:** File > Settings > Renderers > **Load Shader Definitions from SDK** (saved with the graph; `XMS_RENDERER_SHADERS=1` turns it on for every graph) offers every shader of a renderer's own MaterialX definitions in MaterialX graphs: Arnold's 140, as `ai_standard_surface`, `ai_image`…, under Arnold in the add menu. Generalised through the renderer definitions' `shaders` block, so other renderers shipping MaterialX definitions work the same way. A node whose definition is not loaded is kept, values and wires, and written out as it was.
- **Volume shading:** MaterialX graphs can put out a volume (`volumematerial`, beside a surface), and have Arnold's `standard_volume` as a node, `ai_standard_volume`, under Arnold in the add menu: written to USD as Arnold reads it (`arnold:standard_volume`, `outputs:arnold:volume`), so a Load VDB volume renders with its density, scatter and emission; read back from a stage too.
- **Load VDB:** an OpenVDB file or sequence in the scene as a USD Volume, a field per grid; its box in the Viewer, its grids in the Primitive Inspector; Write USD writes it for Arnold and any renderer to read the file (read with OpenVDB-rs, a Rust port of OpenVDB).
- **Primitive Inspector:** list attributes (ICE's lists stored with Set Data) shown, one `[a, b, c]` cell per row; the Point, Face, Corner and Object tabs count the attributes they hold, not the elements (those are intrinsics, in the Object tab).
- **Arnold ends cleanly** when Imago closes or quits (and after `--headless`): the live render stopped and let go before Arnold releases its resources, no more heap corruption ("Incorrect checksum for freed object") at exit.

## [0.2.11] - 2026-11-10

- **Near Points** (ICE): the points nearest each origin, of reference prims or the graph's own, up to a count within a radius (0: anywhere), as a list per point of their numbers and distances: neighbours for smoothing, relaxing, clumping. A k-d tree over the points (kiddo).
- **Get Data at an Index** (ICE): Get Data and Get Array Data's Polygon input is now their **Index**; wired alone, a Get Data reads at the elements it numbers (Houdini's `point()`, `prim()`: Near Points' Points), with a Param UV at a place as before. Graphs saved before keep reading at the place (0, 0). The **Cage deform by near points** template carries a sphere by a cube's points with them.
- ICE: Closest Point on Surface's and Scatter on Surface's **Polygon** output is now **Face Index** (wires and saved graphs unchanged).
- **Lists stored with Set Data** (ICE): a list per element (Near Points' lists, a Get Array Data) is kept as a list attribute, every element as many items as the longest (the shorter padded: -1 for an int, else zero), written to USD with its `elementSize`, read back with Get Array Data: a capture once, a deform every frame with no search. The Cage deform template is now two operators, CageCapture and CageDeform.
- **Get Array Data at an Index** (ICE): its Index wired alone, the list the numbered element holds.
- **Lighter render layers:** a deformed prim's points stay in memory even when the deformer also set an attribute (only that attribute is written, and the Log names it); attributes a deformer copied unchanged are no longer written.

## [0.2.10] - 2026-11-09

- 0.2.9 again: its release failed on GitHub's side.

## [0.2.9] - 2026-11-09

- **Composition as USD has it:** a later input of a Merge is the stronger in the layers Imago writes too (its stage sublayered first), whichever order the inputs come in, and a prim another stage's prim took the place of is no longer deactivated (which took both away).
- **The scene's up axis, unit and rate** (File > Settings > Scene, saved with the graph): every layer says them, each stage put where Imago shows it by a transform before its root prims' own (`xformOp:transform:toScene`); a stage of another rate is read at the same second, as USD retimes it, with a warning in Load USD, Write USD and the render's Log.
- **Arnold on Linux:** Imago starts with Arnold's `bin` on the library path, so Arnold's USD reader loads (it was "unknown format"); Arnold's plugin loading is in the Log.

## [0.2.8] - 2026-11-09

- **Frame rates:** Imago's USD layers repeat their files' `timeCodesPerSecond`, so a 25 fps file renders (and is written) at the frames Imago shows.
- **Arnold's log in Imago:** its warnings and errors in the Image Viewer's Log (printed headless), and the reason when a scene does not load; the Log also says which changes went to Arnold live and which made it load the scene again.
- **Arnold from the Arnold Folder in Settings** (nothing in the environment, as on Linux): `ARNOLD_PATH` and its plugins (the USD reader) set for Arnold before it starts.
- **Hair in Arnold:** curves deformed in ICE render as Imago shows them: their points sent live, written with their counts, and widths set per curve written per point and no longer blocked by the file's. Curves' widths are listed in the Primitive Inspector.

## [0.2.7] - 2026-11-09

- **The xms command line, headless:** `--render` (Arnold in Imago: the graph cooked each frame, ICE deformers too, Arnold loaded once, deformed points sent in memory, no scene description kept, the products written), `--write` (the Write USD nodes), `--run` (the Render Command nodes), `--tx` (`.tx` files of the scene's textures), `--node`; progress lines for farm managers and an exit code.
- **Rendering in Imago writes a light layer:** points that only moved (deformers, animation) go to Arnold in memory, not into the layer.
- **Auto-generate TX** is off by default in Arnold's settings.
- **Project renderer definitions:** `$JOB/renderers`, between the built-in ones and yours, so a show pins its own.

## [0.2.6] - 2026-11-09

- **Arnold in the Viewer:** the menu at the Viewer's top right, Viewport or Arnold: Arnold renders live (IPR) through the Viewer's camera at the pane's size, each change and each move of the view sent as you work, the wireframe and handles drawn over it.
- **Snapshots in both viewers:** one set for the program. The Viewer's bar (📷, bottom left, hidden to start with) snaps its render and shows any snapshot; compare them in the Image Viewer.
- **Renderers found on this machine:** each, each way it runs (Arnold in Imago with its version; husk, kick as command lines), shown in the renderer menu, the Render Settings panel and File > Settings > Renderers, never hidden. **Arnold Folder** and **Houdini Folder** there set `$ARNOLD_PATH` and `$HFS` inside Imago, for programs opened from the Finder or the Dock.
- **Your renderer definitions:** Make editable copy, Revert to built-in, Reload; what a later built-in definition has that yours lacks; settings kept by name. The definition is checked against Arnold's own options, and a new Arnold's changes are listed.
- **Arnold settings as Houdini's ROP:** indirect specular blur, low light threshold, nested dielectrics, indirect clamp, max subdivisions, textures (auto TX and more), bucket scanning, more Ignore toggles.
- **Viewer:** its colour as the Image Viewer's by default (File > Settings > Viewer), where its navigation style now is too.
- **Render Settings:** a Log tab for the renderer as found and its definition; under the renderer only its version, and a red line when the Log has something to say.
- **Image Viewer:** with IPR off, the buckets being rendered are outlined in orange.
- **Stop** ends everything a command line started, even with Arnold loaded.
- **Arnold's Max Value** (sample clamp) defaults to Arnold's own: no clamping.

## [0.2.5] - 2026-11-08

- **Rendering in Imago with Arnold:** Render renders in Imago itself, Arnold loaded from your SDK (`ARNOLD_PATH`) at run time, nothing to build. The image comes into the Image Viewer bucket by bucket, every AOV of it, through Imago's own display driver in Arnold; the products' files are written as before.
- **IPR**, on by default: in passes, and each change to the graph (a light, a MaterialX shader's inputs, a move, hiding a prim, moved points, Render Settings) goes to Arnold while it renders, the scene written again only when it must be. Off: once, each bucket at the Render Settings' samples.
- **Bit depth:** Arnold's AOVs carry a format, half for colour, float for data, as Karma's.
- **Image Viewer:** RGB, R, G, B, A, L in one menu; exposure and gamma as E and G; snapshots of a render in Imago keep what they took.

## [0.2.3] - 2026-11-07

- **Image operators:** Image Merge (B with each A over it: Over, Plus, Multiply, Screen, In, Out and more), Colour Correct, Shuffle, Delete Channels, Constant, Crop, Reformat, Transform 2D, Blur, Premultiply and Unpremultiply, and Write Image (EXR with every channel, or PNG, JPEG, TIFF; a frame or a range). They work in ACEScg with premultiplied alpha.
- **Image Viewer on the GPU:** a change of colour space, view, exposure or channel shows at once, at any image size.
- **Colour:** changing an image's colour space reads nothing again; Raw goes through the view chosen, and the Display menu is greyed while the Raw view is on.

## [0.2.2] - 2026-11-06

- **Load Image:** an image or a sequence (`plate.$F4.exr`) into the graph, brought from its colour space into ACEScg as Nuke's Read does; viewed, the Image Viewer shows it through its view, every layer of an EXR. Picking one frame of a sequence takes the sequence; Use as Scene Range sets the timeline to its frames.
- **Image colour as in Nuke:** image files are read as stored, so 8-bit images are no longer decoded twice.

## [0.2.1] - 2026-11-06

- Downloads, their folders and the program are named with the version
  (`xms-0.2.1-linux-x86_64.tar.gz`, `xms-0.2.1`), and builds of `main` with
  their number too (`xms-0.2.1-build160-…`), so versions sit side by side.
- A release is published only when every platform built.
- Imago shows its version and build beside its name (click to copy it, for a
  bug report), and writes it into saved graphs.
- The website's download buttons fetch the latest release's files.

## [0.2.0] - 2026-11-06

The first versioned release: everything up to now, in short.

- **One program, one window:** the eframe and wgpu shell, with a Viewer of its
  own (shaded, textured, wireframe, instancing, Edit Poly's tools) and an
  Image Viewer that runs renders and shows them as they arrive.
- **USD:** composed stages read in the background (boxes first, then the
  whole stage), as authored, with an option to turn them to Y-up metres; Load
  USD as sublayer, reference or payload; Set Attribute, Prune, variants
  (select and create), material binding, lights, cameras, render settings;
  Write USD writes what changed as an override layer.
- **ICE:** a compiled, batched engine (`xms-ice`) running on every core:
  Get and Set Data across contexts, maths, rotations, arrays, Random, Scatter
  on Surface, reading at locations, reference inputs, and the Instancer.
- **Compounds:** scene-graph and ICE compounds, promoted parameters, a
  shipped library.
- **Rendering:** Render Command (husk, kick), Render Settings, products and
  variables; snapshots in the Image Viewer.
- **Colour:** views and displays, as Houdini, Gaffer and Nuke show them.
- **Files:** graphs saved as `.xms` (`.json` still opens), Alembic opened as
  USD, FBX in and out, MaterialX shading graphs.
- **Animation and mocap:** clips, retargeting, capture and skin, Body
  Collide, rigging's first step.
- **Variables:** `$GNAME`, `$GDIR`, `$JOB`, the frames, `$OPNAME`, and each
  operator's own `{name}`.
- **Builds:** Linux (glibc 2.28), macOS (Apple silicon and Intel), Windows;
  the documentation as HTML in every package.
