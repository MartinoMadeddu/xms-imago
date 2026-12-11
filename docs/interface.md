# Interface

![Imago's window in the Light theme, each part named: the menus, the graph's
file and the layout lock along the top; the Viewer, Image Viewer, Node Graph, UV
Editor, Curve Editor and Parameters; the Primitive Inspector, Scene Explorer,
Operator Stack (since removed) and History; the Timeline along the
bottom](xms_interface.png)

## Top bar

![The top bar: the wordmark, the menus with Window under the mouse, the graph's
file with unsaved changes, the padlock](xms_menu_bar.png)

The logo, the menus, the graph's file name (a dot before it while unsaved;
hover for the path) and the layout padlock.

| Menu | Holds |
|---|---|
| File | New, Open, Open Recent, Save, Save As, Variables, Settings, Import (Graph, FBX, USD, MaterialX), Quit, and the [Examples](examples.md) |
| Edit | Undo, Redo, Copy, Paste, Delete, Select All, for the root scene graph |
| Window | The panes, Dock floating panes, Reset layout, Layout, Save and Load layout, Theme |
| Help | Documentation: these pages, in your browser |

Shortcuts are Ctrl on Linux and Windows, Cmd on macOS: New N, Open O, Save S,
Save As Shift+S, Quit Q.

## Panes

Viewer, Image Viewer, Node Graph, Curve Editor, UV Editor, Scene Explorer,
History, Parameters, Primitive Inspector, Light Linker (a tab beside the Scene Explorer, bottom left; see [USD](usd.md#light-linking)),
Script Editor (Python, closed to start with; see [Python](python.md)),
each a tab, and the Tools, Selection and Timeline bars. **Window > Layout** has four layouts (xms_xsi_layout, the
default; xms_3split_layout; xms_2split_layout; xms_4split_layout) and **Save
current as default**. Imago opens in the default layout, and File > New and
Reset layout go back to it. xms_xsi_layout is after XSI: the Tools bar down
the left, the Selection bar down the right, the Viewer over the Scene
Explorer (History a tab behind it), and the Node Graph, wide, its Parameters
over it on **P**; no Parameters pane (Window > Parameters docks one).

The **Tools and Selection bars** are not tabs: they sit down the window's
sides, fixed in place and width, in the panes' grey, each titled along its
top as a pane's tab bar: **Operators** on the left, **Selection Tool** on
the right. The **Timeline** is a bar too, along the window's bottom between
the side bars (they reach the bottom), as tall as its rows, with no title. Window > Tools, Window > Selection and Window >
Timeline show and hide them in any layout, and a layout saved keeps whether
each is shown (one saved with the Timeline as a tab shows its bar).

| To | Do this |
|---|---|
| Move a pane | Drag its tab onto one of the five squares over a pane: the middle one stacks it, the others split |
| Dock along a side of the window | Drag the tab to that edge |
| Float or dock a pane | Double-click its tab, or drop it off the squares |
| Maximise a pane | F12 over it, as XSI's: it alone fills the area (the bars stay); F12 again, the layout back (kept and saved as it was). Not a floating one. On a Mac, Fn+F12 when F12 is the system's |
| Show a closed pane | Tick it in the Window menu |
| Show another pane in a tab | Right-click the tab > **Pane** |
| Open another tab beside it | Right-click the tab > **New Tab**, or the **+** of the tab bar |
| Keep a layout | Window > Save layout... and Load layout... |

Most panes can be open in several tabs at once. One of a kind: the Viewer,
History, Image Viewer and Script Editor.

- **Tools** (a bar) lists the add menu's categories down the left, each a
  button in the colour its operators have (File, Create, Primitives, Lights,
  Modify, … then Organise). A click opens a box beside it of the category's
  operators; Esc, a click away or on the category again closes it. **Drag**
  an operator onto the Node Graph: it is added where it is let go, and
  dropped on a wire (which lights), goes into it, as a node dragged there
  with Shift does. Drag it **into the Viewer** (outlined while over it): it
  is added after the operator shown (the view flag's), its first input
  wired (a light goes in line); one with no input (a camera, a Cube) is
  merged with it
  by a new Merge, shown, so it is in the scene at once. **Click** one: it is added after the selected operator,
  fed by it and feeding what it fed, the view flag passed on where it was
  (an operator with no input, a Cube, goes beside it, on its own; with
  nothing selected, in the middle of the graph). Either way it is selected.
- **Selection** (a bar, after XSI's main command panel) shows what is
  selected in
  the Viewer or the Scene Explorer, not an operator:
  - **Edits go into**: where a move goes. A prim made in Imago (a Cube, Sphere,
    Grid, Camera or Light) that nothing after its operator moved: that operator
    (click to select it), its Transform group. Anything else (a loaded prim, one
    a Transform, Reparent or Edit Primitive moved after it, one an Interactive
    Edit Session already moves): the Interactive Edit Session, or the one the
    first edit will put in after the viewed operator. Hide, Show and Deactivate
    always go into the Interactive Edit Session. **Interactive Edit Session
    only** puts every move there too, as an override on top.
  - **Select**: the big arrow (the Select tool), and what a click or a box
    in the Viewer selects, as usdview's: the **Prims**, their **Models**
    (the nearest prim above of kind component, else assembly or group),
    their **Instances** (a point instancer's instance, or the nearest
    instanceable prim above), their **Prototypes** (the prototype a point
    instancer's instance is a copy of); or their **Top** prim.
  - **Transform**: the Select, Move, Rotate and Scale tools (Q W E R), and
    the selected prims' Scale, Rotate and Translate, **Local** (under their
    parents) or **Global** (in the world). Typing or dragging a value sets
    it on every selected prim; a field showing – differs between them. A
    prim whose operator holds its transform shows that operator's own
    values, in its Rotate Order; no Scale for a camera, a dome or a distant
    light.
  - **Main Parameters**: the few values of the selected prims' type most
    often changed, the first one's shown: a light's Intensity, Exposure,
    Colour and Normalize; a camera's Focal Length, f-Stop and Focus
    Distance. A change sets it on every selected prim of that type: on
    the Light or Camera operator that made it, as a move does; a file's
    prims into the Interactive Edit Session. Other types show none.
  - **Edit**: Edit Selected (an Edit Primitive naming them, as Enter in the
    Scene Explorer, or Shift+Enter over the Viewer), Hide, Show and
    Deactivate (into the Interactive Edit Session).

  With no operator selected that has handles of its own (Transform, Cube,
  Sphere, Grid, Camera, Light, Edit Primitive, Edit Poly), the selected
  prims get the Viewer's handles too, on the first of them, each moving
  about its own pivot. One prim whose operator holds its transform: that
  operator's handles, about its Pivot, writing into it. Several: each prim
  whose operator holds its transform moves in that operator, the rest in
  the Interactive Edit Session. Up to 256 prims. See
  [Interactive Edit Session](usd.md#interactive-edit-session).

  The handles follow the Selection bar's **Global** (the world's axes) or
  **Local** (the prim's own, turned with it); Scale is always along the
  prim's own axes. As in Maya, with Move, Rotate or Scale a **middle-button
  drag anywhere** in the Viewer moves by the handle last dragged, drawn
  yellow: the centre at first (the screen's plane; scaling evenly), Y for
  Rotate. Not in the Blender navigation style, whose middle button is the
  camera's.
- **Right-click** in the Viewer (without dragging) opens a menu. On a prim,
  selecting it if it is not: Edit Primitive, Go to Operator (and to what
  moved it, when another), Show in Scene Explorer, Inspect, Select (Parent,
  Children, Model, Prototype), Hide, Show, Isolate (only these drawn in this
  Viewer; nothing in the scene changes), Reset Transform, Move Pivot (to the
  centre or the bottom of its box, the prim staying put; for a prim whose
  operator holds its transform), Bind Material (a row of the Material
  Binding upstream, one put in when there is none), Go to Material, Look
  Through (a camera), Light Links (a light), Frame Selected. On empty space:
  Frame All, Select All, Select None, Show All (ends Isolate and shows the
  hidden), Shading, Camera, and Create: a shape, light or camera where the
  ground was clicked, merged into the scene viewed.
- **P** over the Node Graph: its **Parameters** over the graph at its top
  right, under its buttons, in a thin border with no title, as in Houdini's
  network editor, 480 wide and half the graph's height at first; P again
  hides them. Drag their left edge, bottom edge or bottom left corner to size them, in width and height; the graph shows
  under the rest. They show the selection, as a Parameters pane does. Clicks
  and the wheel over them are theirs, not the graph's.

- **Node Graph** tabs each have their own view: panned, zoomed and inside
  an ICE or MaterialX graph each their own way. The one last clicked in is the
  one the Parameters show the nodes of. Compounds are entered by all at once.
- **Curve Editor, UV Editor** tabs each have their own view, and follow as a
  Parameters tab does (below).
- **Light Linker** tabs each choose their own Light Linker operator.

A Parameters tab **follows** the selection (S), the **display flag** (D), or
is **pinned** to one operator (P): its tab shows the letter in a circle, at
its right before its cross; click the letter to change it. Pinned keeps the operator it shows now,
whatever is selected (pick Pinned again to follow the selection), and the tab
names it: "Parameters · Transform1". A pin is kept with the layout, for
the compound it was made in; an operator deleted leaves a button to follow the
selection again. Two tabs side by side, one pinned, one following the
selection, compare two operators. Curve Editor and UV Editor tabs follow the
same way. Scene Explorer and Primitive Inspector tabs follow too, but start on
the display flag (D): the scene the Viewer shows. Set to the selection or
pinned, a tab lists or inspects that operator's scene instead; the prims
selected, the rows opened and the draw modes chosen are the same in every tab
(they are by path), so a prim clicked in one is selected in the Viewer and the
others. Other panes have no letter.

A pane of one of a kind, open in a tab, is greyed in the menus. Unticking a
pane in the Window menu closes all its tabs.

The padlock locks the layout: tabs can't be moved, closed or added, panes
still resize. A hidden Viewer is not drawn.

## Files

A graph is an **`.xms`** file, plain JSON, every ICE and MaterialX graph in it.
Older `.json` graphs open too.

- **Open or pick an example** over a graph with nodes asks whether to **Add**
  it beside them or **Open as new**.
- A graph opened is framed, as F does.
- Anything that replaces the graph asks first when it has unsaved changes:
  Save, Don't save or Cancel.
- Nothing is written over an existing file without asking: Save As, Save
  layout, Write FBX and Write USD say what is there and offer Replace or
  Cancel.
- The file browser lists numbered files as one sequence (`shot.####.exr
  1-120`), and with **UDIM** on, tiles as one `<UDIM>` path. Each entry shows
  its size (a sequence's, all its files), when it last changed and its owner
  (files keep who owns them, not who changed them last). A click picks, a
  double-click opens a folder or a file; picking a folder to choose one, the
  button uses it. Rows span the window, the name from the left and the
  columns at the right edge, following it as the window is resized. It opens
  in the middle and can be moved. **Show hidden** lists the files and folders
  whose names start with a dot, hidden otherwise; kept until Imago closes.

![Picking an example over a graph with nodes](xms_add_or_open.png)

### Variables

Paths and command lines can hold variables, put in when they are used:

- **Operator names are unique in their graph** (the top graph, or a
  compound's inside), so a path to one (from Python) is by them. One made
  from a menu or the Tools bar is numbered: `LoadUSD1`, `Merge1`, `Merge2`,
  the lowest number free. A name typed in Parameters is one word (spaces,
  `/`, `.` and `:` become `_`), taken when the field is left; another
  operator's, it is numbered (`Teapot1`). A file of an older Imago keeps
  its names; one repeated gets a number. Nodes in an ICE graph the same
  (`Add1`, `Scatter2`; the Execution Ports keep their name).
- **`$NAME`, built in:** `$OPNAME` (the operator's name), `$GNAME` and `$GDIR`
  (the graph's file name and folder), `$JOB` (the project), `$F`, `$F4`,
  `$FSTART`, `$FEND`, `$FPS`, the graph's own from **File > Variables**, then
  the environment. `$GDIR/usd/$GNAME.usda`.
- **`{name}`, down the wires:** what the operators above publish for those below
  them: Write USD's `{usd}`, Render Settings' `{renderer}` and `{delegate}`,
  Camera's `{camera}`, a Set Variable's rows. The nearest one wins. Each
  operator's **Graph Variables** tab lists what reaches it.

Typing `$` or `{` in a field lists what it can take. `${F4}_v2` sets a name
apart; `$$` is a `$`.

## Node graph

| To | Do this |
|---|---|
| Add a node | Right-click or Tab: type to search, Enter adds |
| Add one after another | Right-click an output |
| Wire | Drag from an output to an input. A node of one input takes the wire anywhere across its top (in an ICE graph, along its input's row), not only on the dot |
| Rewire | Drag from a wired input; Ctrl+drag an output moves all its wires |
| Remove a wire | Right-click it, or click it and Delete |
| Put a node into a wire | Drag it over the wire with Shift held (the wire lights), let go: what fed the wire feeds its first input, its first output goes where the wire went. Without Shift, nothing joins |
| Take a node out of its wires | Drag it with Shift held: past a few pixels its wires come off, and what fed its first input feeds what its first output fed, so the others stay joined. Let go over another wire, it goes in there |
| Unplug a port | Click it, then click the canvas |
| Select, move | Click a node, or drag a box; Shift+click adds. Drag a node from anywhere on it (its buttons and ports aside) to move it. Rename it in its Parameters' Name |
| Frame, tidy | F or A; Tidy in the header |
| Copy, paste | Ctrl+C, Ctrl+V, also between windows and sessions (MaterialX nodes: between MaterialX graphs of this session) |
| Duplicate | Ctrl+D: the selected nodes, beside them; the clipboard left as it is |
| Go into an ICE or MaterialX graph, or a compound | Select it and press ↓ or Enter, or click the arrow at its bottom right; ↑ goes back |
| Open an operator's Parameters in a window | Double-click it: its Parameters in a window of their own, pinned to it, titled with its name, moved by its title bar, closed by its cross or with it; one per operator, never docked. One holding a graph (ICE, MaterialX, a compound) is gone into instead, as File > Settings > General has it to start with. A node in an ICE or MaterialX graph the same: its window shows while its graph is open (an ICE compound is gone into) |

Wires, ports and selection work the same in the scene, ICE and MaterialX
graphs. In a MaterialX graph, a node goes into a wire by the types its
inputs and outputs take, not only its first.

| Add menu | Nodes |
|---|---|
| Create | Cube, Sphere, Grid, Camera, Test Clip |
| Placeholder | Placeholder |
| Organise | Set Variable, Pass Through, Compound Input, Compound Output, Backdrop, and Make Compound (see [Compounds](compounds.md)) |
| File | Load USD, Write USD, Layer Break, Load Image, Load VDB, Load FBX, Load FBX Folder, Write FBX |
| Image | Image Merge, Colour Correct, Shuffle, Delete Channels, Constant, Crop, Reformat, Transform 2D, Blur, Defocus, Invert, Premultiply, Unpremultiply, Write Image |
| Modify | Transform, Edit Poly, Wrap, Normals, Tangents, Merge, ICreationEngine, ISnippet |
| Primitives | Pick Primitives, Prune Primitives, Set Attribute, Edit Primitive, Interactive Edit Session, Reparent, Rename, Duplicate, Collection, Delete Attribute, Rename Attribute, Variant, Unpack |
| Materials | Material, MaterialX, Material Binding |
| Lights | Dome Light, Rect Light, Point Light, Sphere Light, Disk Light, Cylinder Light, Distant Light, Light Linker |
| Paint | Paint |
| Render | Render Commons, Render Settings, Render Variables |
| System Commands | Render Command |
| UV | UV Unwrap, UV Transform, UV Edit |
| Animation | Local Animation, Merge Animation, Rename Joints, Trim, Retime, Set Timecode, Time Warp, Blend, Loop, Mirror, Smooth, In Place, Floor, Prune Joints |
| Mocap | Split Characters, Characterize, Retarget, Reach, Human Limits, Capture, Skin, Auto T-Pose, Fix Pose, Proxy Skin, Body Collide |
| Rigging | Spine Guide, Neck Guide, Arm Guide, Hand Guide, Leg Guide, Animal Leg Guide, Chain Guide, Body Guide, Hinge Guide, Rotor Guide, Piston Guide, Wheel Guide, Gear Guide, Tread Guide, Build Skeleton, Hard Bind, Envelope, Range of Motion, Delta Mush, Bake Weights, Rigid Bind, Rigid Skin, Rig Proxy |

Each is in the [Node reference](reference/nodes.json), with its inputs,
outputs and parameters.

Image operators have round ends, as Illusion's and Shake's, so the 2D reads
apart from the 3D: name and type centred, no freeze or ghost. Colour Correct and Blur take a **Mask** on their right
side (a violet arrow): their change only where the mask's alpha is (its red
when it has none), the image as it came elsewhere, matched by place in the
frame. Load Image is larger: the frame it reads, through the Image Viewer's
view, then the file, its size and colour space.

### Backdrops

A **Backdrop** (Tab > Organise, or type "backdrop") is a titled, coloured box
behind operators, to group a part of the graph and say what it does, as
Gaffer's and Nuke's. It is drawn around the selected operators, with room
around them, or where the menu was opened when none is selected. It is not an
operator: nothing cooks it or wires to it.

- **Its title band** selects it and, dragged, moves it with the operators
  (those whose middle is on it) and the backdrops inside it.
- **Its edges and corners** resize it, as a window's: an edge moves that
  side, a corner its two. The rest of it is the canvas: a marquee starts on
  it, a click there clears the selection.
- **Selected,** the Parameters pane edits its **Title**, **Description**
  (shown under the title), **Colour** (any, or one of seven swatches),
  **Solid** (filled with its colour, its band a shade darker, instead of
  seen through; off to start with) and **Text Size** (its title's and
  description's, 1 as made). Selected, it is outlined.
- **Delete** removes it and leaves what is on it.

Backdrops are saved with the graph (compounds' too) and every change is a
step of History. F frames them with the operators.

### Data type colours

A port and its wires are coloured by the data they carry, the same in every
graph (`src/type_colours.rs`):

| Colour | Type |
|---|---|
| Teal-green | Float |
| Blue | Integer, Boolean |
| Yellow | Vector 2 and 3, position, texture coordinates |
| Dark yellow | Vector 4, quaternion |
| Orange | Colour |
| Purple | Matrix; material and shader |
| Red-beige | String, file name, token |
| Pink-magenta | MaterialX closures; ICE arrays |
| Dark grey | Execute, and not known yet |

### MaterialX graphs

Nodes coloured by kind: shaders purple, textures blue, procedurals orange,
geometry teal. Tab adds a node (the shaders first, then the library by group
or by search). Dropping a wire on a node's body lists the inputs that take it;
a wire between types that don't join is red. See [MaterialX](materialx.md).

## Parameters

The selected operator's name and its parameters,
in groups, with explanations in the tooltips.

- **A typed value takes effect on Enter** or when the field is left, as one
  undo step; Escape leaves it as it was. Dragging a number changes it live;
  Shift held, finely.
- **A colour swatch** opens the colour picker, after Gaffer's, just left of
  the pointer: a wheel (hue around, saturation out from the middle) and a
  value bar beside it; rows R G B and H S V (and A, for a colour with
  alpha), each a number and a bar; the colour as it was and as it is;
  **Cancel** puts it back, **OK** or the cross keeps it. It changes live.
  Values are the scene's (ACEScg): typed, they go past 1 (an emission, a
  light), the bars stopping at 1. What it draws goes through the Viewer's
  view, as the Viewer shows it. Everywhere a colour is set: Parameters,
  MaterialX, ramps, lights, the Selection bar.
- **Alt held** (Option on macOS), dragging one number of a row (X, Y, Z; a
  colour's or a vector's parts) moves the others by as much: a uniform scale,
  a move along all three axes. Shift and Alt together, finely.
- **Right-click a row** to Promote it inside a compound, or Copy and Paste as
  Reference; **+ Spare Parameter** adds one of the operator's own (see
  [Compounds](compounds.md)).
- **Prims Location**, on the operators that work on primitives, lists the
  Primitive Locations they work on: a path takes
  that prim and below, `*`, `?` and `**` match names and levels, `%name` a
  collection's members (see [USD](usd.md#collections)), and each row counts its
  matches (red when none). An empty list means everything. Rows dragged from
  the Scene Explorer join the list.

## Node buttons

| Button | Does |
|---|---|
| Bypass (ring, left) | Passes the first input through unchanged |
| Freeze (snowflake) | Keeps the result as it is while what is above changes (not on image operators) |
| Ghost (square) | Draws the output as a grey wireframe beside the scene (not on image operators) |
| View (circle, an eye when on) | Makes the output the scene the Viewer, Scene Explorer and Primitive Inspector show; again, the next output |

There is no Output node: one operator always has the view flag. Holding the
middle button on a node shows its type, inputs, outputs and cook time.

**Dropping a node on a viewer** views it too: drag it out of the graph and
let go of it over the Viewer or the Image Viewer (it lights up, with "View"
and the node's name), or throw it at one: let go with a quick flick once out
of the graph, towards it. The node goes back to where it was; only the view
flag moves. A fast drag inside the graph is a move as before.

![MoveCube ghosted (its cube is the pink wireframe in the Viewer), MoveSphere
frozen and viewed, with the middle button held on it](xms_node_flags.png)

## Name patterns

Fields choosing joints by name (Prune Joints, Fix Pose, Rename Joints) take
comma-separated regular expressions, case ignored, matching anywhere in the
name. **Pick** lists the names coming in; under the field, how many match.

## Viewer

**An image operator with the view flag** (Load Image, Grade, Merge of
images…) turns the Viewer into an image view, as the Image Viewer shows it:
the image with the Image Viewer's controls (layer, channel, exposure, gamma,
Reset, Fit, 1:1), zoomed by the wheel about the pointer, panned by a drag,
fitted by a double-click or F, through the Viewer's own View and Display
(Settings > Viewer, also in its row), saved from its right-click menu as in
the Image Viewer. Renders and snapshots stay the Image Viewer's. The Image
Viewer then hides its render row (RenderSettings, camera, IPR, Render, Stop,
Log, ⚙): there is no scene to render; it stays while a render runs, to stop
it. It turns back into the 3D view when a scene's operator gets
the view flag, its camera and selection as they were. Each Viewer keeps its
own zoom.

A Viewer can be open more than once: add one from a tab bar's **+**.
Each has its own camera, look-through, shading and Arnold render; only one
Viewer renders with Arnold at a time, so turning it on in one turns it off
in the other. The overlays (Settings > Viewer) are shared. Each Viewer holds
the scene on the GPU again, so a second one costs that memory twice.

- **Shading** at the top: Wireframe, Hidden Line Removal, Shaded,
  Textured or **Random ID** (each primitive shaded a colour of its own, from
  its path, the same every time: which is which at a glance), per Viewer. Hidden Line Removal whenever Imago starts: the choice
  is not kept. Under them,
  **Wireframe on Shaded** draws the polygons' edges over Shaded and Textured,
  in a dark grey, and **Points** every point (of meshes and curves) as a dark
  blue dot, as Houdini's Display Points does, hidden behind what is in front
  (4 million at most). Both are off whenever Imago starts.
- **🎥** at the top lists the scene's cameras to look through; navigating
  leaves the camera where it is. A light is looked through from the Light
  tool.
- **Click** a primitive to select it (Shift+click adds, Ctrl+click takes
  away, as Houdini, Maya and XSI). The operator that made it (a Load USD
  for a file's prim, a light, a camera, a shape) is selected in the Node
  Graph too, unless one with a Viewer tool of its own is (Paint Attribute,
  Edit Poly, UV Edit, Wrap). The other way too: a light, camera or shape
  operator selected in the Node Graph selects its prim. **Drag a box** to
  select every primitive it touches, behind others too (Shift adds, Ctrl
  takes away). Curves and points are picked by their lines, the pointer near
  one, as lights and cameras are. F frames the selection,
  A everything (F frames the prims selected, and those below them). A
  selected prim is outlined by its box (hidden behind what is in front) and
  its wireframe is drawn over it, in the Viewer's selection blue, whatever the
  shading. A box over a scatter selects its instances, each outlined by its
  prototype's box; past 2,000 boxes, one box goes around each instancer's
  selected instances, and one around the selected prims.
- A selected Transform, Camera or Edit Primitive has handles: W move, E rotate,
  R scale, Q select. A drag is one undo step.
- Past 20 million triangles a frame, the heaviest prims are drawn as boxes,
  and the Viewer says so.

![The move handles on MoveSphere; the grid, clicked, outlined](xms_gizmo.png)

### Show all geometry

A square button with a cube right under **A** is the Scene Explorer's **Show
all geometry**, the same toggle: on, every composed stage is drawn as
geometry; off, a closed prim is drawn as the box around what is below it.
Either one turns the other. Under it, a square with a grid is **Wireframe on
Shaded** (the Shading menu's): the polygons' edges over Shaded, Textured
and Random ID; greyed in Hidden Lines and Wireframe, which draw edges
already, and turned off when either is chosen.

### Lights drawn

A square button with a light bulb under **A**, the same size, draws the lights' shapes, in the
scene and over a render (Arnold or Rray), so they can be seen and picked
without leaving the render. On to start with; off, the lights are neither drawn
nor picked.

### Light tool

With one light selected, a column of square buttons under the light bulb
places it by a click on a surface, as Solaris' light placement does:

- **Specular**: the light's highlight on the point clicked (the light on the
  view ray reflected about the surface).
- **Diffuse**: the light along the surface's normal, lighting the point the
  most.
- **Aim**: the light where it is, turned to the point.
- **Look Through** (the eye): the Viewer sees from the light, a square view
  (a spot's as wide as its cone, others 90 degrees). Navigating moves the
  light, aimed where you look, as Houdini's. Off: back to the view you had.

The light keeps its distance to the point. A drag slides the point over the
surface; Shift and a drag up or down moves the light nearer or further.
Clicked again, a button is off; Q, W, E or R too. A press on a light or a
camera nearer than any surface, or on nothing, selects as usual: a click or
a box. A light an operator made is
moved in that operator (its Translate and Rotate), a file's in the
Interactive Edit Session.

### Camera tool

With one camera selected, a column of square buttons at the Viewer's left:

- **Lock View** (the lock): the Viewer looks through the camera, and
  navigating moves it (orbit, pan, dolly), as the Light tool's Look Through.
  Off: the camera stays put; the Viewer still looks through it, and
  navigating leaves it.
- **Focus Point** (the crosshair): a click on a surface sets the camera's
  focus distance to that point's depth along its view, to 3 decimals, in
  scene units. A drag slides the point over the surfaces, live. Nothing is
  picked; a press on nothing selects as usual.
- **DoF View** (the stack): three see-through planes in front of the camera,
  the size of its view there: in focus (green), and the near and far ends of
  what is sharp (orange). By the thin lens, from Focal Length, F-Stop and
  Focus Distance; the circle of confusion is the film back's diagonal /
  1500 (0.029 mm full frame). F-Stop 0: no depth of field, the focus plane
  alone; past the hyperfocal distance the far end is infinity. Looked
  through, the distances are written instead.

A camera an operator made is changed in that operator, a file's in the
Interactive Edit Session.

### Display Attribute

**A**, at the Viewer's top left under its bar, draws attributes over the prims,
each as its type is, as Houdini's visualizers and Gaffer's viewer show them; it
is lit while they are shown. Click it and the **Attributes** box opens to its
right, one grey shape with the A, set off from the buttons under it by the
gap between them; the buttons stay where they are. Click it again to close it. Tick **Show
attributes**, add one with **+ Attribute**, and type its name or pick it from
⏷: the attributes of the prims shown, and intrinsics (point, face and corner
numbers, face normals and areas, each face's points, `curveu`, curve lengths).

| Attribute | Drawn as |
|---|---|
| Float, boolean | The surface coloured through a ramp (Grey, or Heat: black, red, yellow, white), over the values shown unless **Min** or **Max** is ticked and typed. One value everywhere: a flat colour, and the Viewer says "all 0.5" |
| Colour (`displayColor`, Cd) | The surface in its own colour |
| 2D vector (UVs) | The surface red by u and green by v, each its place in its tile |
| 3D vector, normal | A line from each element along it, its length times **×**, coloured by the way it points |
| Integer, text, a list, anything else | A label over each element |

Where an element is drawn follows its context: a point at the point, a face at
its centre (coloured, the whole face), a corner a little towards its face's
centre, the object at its box's centre. On points and curves, colours are
coloured points. Several attributes may be listed: the first that colours a
prim colours it, lines and labels add up.

**On:** Selected (the default: the prims selected, and those below them) or
All. Colours and lines are hidden behind surfaces as the scene is. Labels are
too, behind the surfaces of the prims attributes are shown on (up to 2 million
triangles; other prims do not hide them yet), and every label in front of
them is drawn, however close to others. A label is its text alone, as in
Houdini, with a dark shadow so it reads on any surface, coloured by its
context, as XSI's are: a point's green, just right of it; a face's lilac and
a corner's amber, centred on theirs; the object's white. A list is a column
rising from its element, a value a line, six at most and how many more. Within limits, on both: a million lines, 20 million coloured
corners, and labels on screen only, nearest the camera first, at most 5,000 (made from
200,000 at most, 20,000 tested a frame). Past a limit the Viewer
says what it left out. The attributes listed are saved with the graph file;
**Show attributes** is off whenever Imago starts or a graph is opened.

### Manipulators

Transform's handles turn about its pivot (its translation plus Pivot); a camera's move and rotate;
Edit Primitive's work on the first prim it names, in its parents' space, and
override Translate, Rotate or Scale alone. World axes only, no snapping yet.

### Paint

With a Paint Attribute operator selected (and not bypassed), the Viewer shows its
active channel on the prims it paints: a float as a heat map (grey for 0,
through red and orange, to pale yellow for 1), an ID in its palette
colours. The left button paints with the brush set in its Parameters (Add,
Subtract, Set, Smooth, Flood, Erase; Radius, Strength, Value or ID, Mirror
X, Slope Limit); `[` and `]` size it, and a ring shows it on the surface.
Hold Shift to smooth while painting (float channels); hold B and drag
with the left button to size the brush. Over the Viewer, Q, W, E and R
pick Select, Move, Rotate and Scale (shown in the Selection bar) whatever
is selected, and turn the brush off; B or a brush button turns it on
again, as does selecting a Paint Attribute operator. Flood is a brush
too: a click fills the prim under it with the Value. The brush's tools are
also a column of square buttons at the Viewer's left, under the A, the
same brush as the Parameters' buttons. Only the
colours change during a stroke; what reads the paint cooks when it ends,
and Undo takes the stroke back. The values are saved beside the graph in
`paint/<name>.<hash>.mcol`, not in the graph file. See [Paint](paint.md).

### The Viewer's triangle budget

20 million triangles and segments a frame, every copy counted. A prim set to
Geometry in the Scene Explorer is always drawn as geometry.

## Export Movie

The **Movie** menu at the top of the Viewer writes the timeline's frames, as
the Viewer shows them, to an MP4 through ffmpeg (which must be installed and on
the PATH): H.264 or H.265, the Viewer's size or 1280, 1920 or 3840 wide, three
qualities. Frames go through the camera looked through and the Viewer's View
and Display. Stop keeps the frames so far.

![The Movie menu over the helicopter rig](xms_export_movie.png)

## imago.env

Environment variables Imago sets for itself as it starts, as Houdini's
`houdini.env`: `NAME = value` lines, `#` comments, `$NAME` and `${NAME}` for
another variable. Read in order, each over the ones before:

1. the one Imago ships beside the program (`assets/imago.env` in the
   repository, all of it commented examples),
2. yours: `~/.config/xms/imago.env` (`%APPDATA%\xms\imago.env` on Windows),
3. the project's: `$JOB/imago.env`, when `JOB` is set by then.

A variable already set where Imago is started wins over the files, unless
the value names it: `PATH = $PATH:/tools/bin` adds to it. Imago prints each
variable it set, and the file, as it starts. They are set inside Imago's
process, so what is read when used follows them (`JOB`, plugin and shader
paths, most renderers' variables); what the system reads only as a process
starts (`LD_LIBRARY_PATH`) does not.

## Settings

**File > Settings** opens the Settings window, a page per part of Imago
listed down its left:

- **General:** what a double-click on an operator does: **Parameters
  window** (its Parameters in a window, pinned to it), **Go inside** (into
  an ICE, MaterialX or compound's graph), or **Go inside, else Parameters
  window** (into one that holds a graph, the window of the others; the
  default). Enter and ↓ always go inside.
- **Scene:** the up axis, unit and frames a second every layer Imago writes
  says, saved with the graph (Imago itself works in Y-up metres; see
  [USD](usd.md#the-scenes-axes-unit-and-rate)).
- **Viewer:** **Start with**: the shading (Hidden Lines to start with) and
  Show all geometry (off) a new Imago's Viewer has; the navigation style
  and zoom drag (see [Viewer navigation](navigation.md)), and the View and
  Display the scene is shown in: the Image Viewer's (As Image Viewer, to start with) or its own (see
  [Colour](colour.md)). Its **Overlays** tab shows info over the Viewer, at
  its top right: **FPS** (frames drawn in the last second, and the last
  frame's time; low while nothing moves, as the Viewer draws only on a
  change), **Memory** (what Imago holds, as the system counts it),
  **Camera** (the camera looked through, its focal length and aperture, or
  the Viewer's own and its field of view; the frame), **Selection** (prims
  selected, and the meshes, points and triangles in and below them) and
  **Render** (how Arnold's or Rray's render in the Viewer goes, and for how
  long). Its **Renderers** tab holds each renderer's **Viewport Render
  Settings**: what it renders the Viewer with when the scene has no Render
  Settings of its own.
- **Renderers:** each renderer as found on this machine and what is wrong
  with it (options its version does not have), the **Arnold Folder** and
  **Houdini Folder** (`$ARNOLD_PATH`, `$HFS` inside Imago), its Definition
  (where it comes from and the defaults that are not the renderer's own on
  its tooltip), Make editable copy, Revert to built-in, Reload
  (see [Rendering](render.md#renderer-definitions)); and **Load Shader
  Definitions from SDK**, saved with the graph (`XMS_RENDERER_SHADERS=1` for
  every graph): the renderers' own shaders in MaterialX graphs (see
  [MaterialX](materialx.md#renderers-shaders)). Under Arnold, **Autodesk
  Analytics**: off unless turned on (`ARNOLD_ADP_DISABLE=1` as Imago starts;
  on Rocky Linux 8 it aborts Imago while rendering), from the next start,
  `ARNOLD_ADP_DISABLE` in the environment over it.
- **Interface:** the Theme (the schemes and Edit colours, as Window >
  Theme has them, and the Scripting area's look), and the size of everything but the Viewer's picture: Auto (from
  the screen's height) or 60% to 160%, also Ctrl+= and Ctrl+-, Ctrl+0 for Auto.
  **Icons:** the weight of the icons, Regular (the default) or Light, each
  shown beside its choice. They are [Phosphor](https://phosphoricons.com)'s,
  shipped with Imago: on operators, ICE nodes, Scene Explorer rows, menus,
  the History, the Timeline's transport and every button. A state that is on
  shows its icon filled in, in either weight (the view flag's eye, a key set
  at the playhead).

![File > Settings > Interface: Auto, 90% on a screen 1080 pixels tall](xms_interface_size.png)

### Interface size

Auto is 80% on screens under 1000 points tall, 90% under 1400, 100% above, on
top of the system's own scaling.

## Theme

Window > Theme: **Light** (the default) and **Dark**. **Edit colours...** sets a scheme's six colours,
its text weight, **Dark fields** (typed fields dark in every theme) and **1995
tabs**; it is saved as you edit.

**Scripting area** (Settings > Interface): how ISL snippets and the Script
Editor are drawn. **Dark** (the default) draws them as the Dark theme even in
Light, **Light** as Light even in Dark, **As the theme** as the rest of
Imago. The small half-circle button at the top right of a snippet and of the
Script Editor switches between Dark and As the theme. Kept between sessions.

![The Light theme](xms_theme_light.png)

![The Dark theme](xms_theme_dark.png)

## Scene Explorer

The scene at the view flag as a tree, as usdview shows a stage; prims of several
stages under one path are one row. Click a row to show it in the Primitive
Inspector (Ctrl+click, Shift+click for more). Opening and closing rows decides
what the Viewer draws as geometry or boxes, and the guide, proxy and render
toggles which purposes (render starts off, as in usdview: render geometry
without a proxy is drawn as its box, and is read only once render is on).
Right-click a row to load or unload its payload (see
[USD](usd.md), Payloads), or to draw it as Geometry, Bounding Box,
Origin or as the scene says. Enter adds an Edit Primitive on the selection; F
brings the selected prim into view, opening the rows above it. A
point instancer lists its instances only when its Instances row is opened. See
[USD](usd.md#the-scene-explorer-and-the-viewer).

## Primitive Inspector

The scene at the view flag as a spreadsheet: the selected row and below it, or
everything.

| Tab | Rows |
|---|---|
| Point, Edge, Face, Corner, Object | The geometry's attributes in that context, then its `intrinsic:` values (**Show**: All, Stored or Intrinsics). In brackets, how many attributes the context holds; how many points, faces and corners there are is in the Object tab (`intrinsic:pointCount`…). A list per element (ICE's lists stored with Set Data) is one cell, `[3, 7, 12]` |
| Properties | The selected prims themselves: type, purpose, binding, visibility, what the file authors and what operators set, with where each comes from; right-click, **Go to Operator**. Its transforms as Solaris lists them, T, R (degrees, X then Y then Z) and S at the frame shown: **Local Transform** (its own under its parents, from the operator that last set it: an Interactive Edit Session, Edit Primitive, Transform or Reparent after the operator that made it, else that operator or the Load USD), **Parent to World** and **Local to World**. Constant primvars (a renderer's settings, `primvars:arnold:subdiv_iterations`) as the file authors them on it, and those it inherits from the prims above it, the nearest prim's, from the file or Set Attribute (`inherited: /group`). A mesh's schema values it does not author (`subdivisionScheme`, `interpolateBoundary`, `faceVaryingLinearInterpolation`, `triangleSubdivisionRule`, `orientation`, `doubleSided`), as USD reads them: **schema default** |
| Joint, Bone | A clip's joints and bones at the current frame |

The geometry is only read when a geometry tab is opened, so a huge stage costs
nothing until then.

## When the graph is cooked

Each operator's result is kept, as in Houdini, until the operator or something
it reads changes (its cook key: its parameters and its inputs' keys). Selecting,
redrawing and playing cook nothing again; changing a parameter cooks that
operator and what is below it. Results are kept up to about 3 GB. The window
redraws only when something happens, so an idle Imago costs nothing.

`XMS_TIMINGS=1` prints each step of a load or frame over 20 ms,
`XMS_TIMINGS=all` every step over 1 ms.

## Not done yet

- The Edit menu acts on the root scene graph, not inside an ICE graph.
- Manipulators use world axes only, with no snapping.
- Clicking a primitive selects it, not the operator that made it.
