# Menus

Every menu in Imago, and every item in it. Shortcuts are Ctrl on Linux and
Windows, Cmd on macOS. Most items say more in their tooltip: hold the pointer
over them.

## The menu bar

Along the top of the window: the logo and name, the version (click it to copy
it, for a bug report), the menus, the graph's file name (a dot before it while
unsaved; hover for the path) and the layout padlock.

### File

| Item | Shortcut | Does |
|---|---|---|
| New | Ctrl+N | An empty graph, in the default layout. Asks to save unsaved changes first |
| Open... | Ctrl+O | Opens a saved graph (`.xms`) |
| Open Recent | | The graphs opened or saved last; one no longer there is greyed, "(missing)". **Clear the list** empties it |
| Save | Ctrl+S | Saves to the graph's file; not saved yet, asks where |
| Save As... | Ctrl+Shift+S | Saves to a new file |
| Variables... | | The graph's own variables and `$JOB`, saved with it, for paths and command lines. See [Variables](interface.md#variables) |
| Settings... | | The Settings window, a page per part of Imago: Scene, Viewer, Renderers, Interface. See [Settings](interface.md#settings) |
| Import > Graph... | | Adds the nodes of a saved graph beside these |
| Import > FBX... | | Adds a Load FBX node reading the file |
| Import > USD... | | Adds a Load USD node reading the file |
| Import > MaterialX... | | Adds a MaterialX operator for each material of a `.mtlx` file |
| Quit | Ctrl+Q | Closes Imago, asking to save unsaved changes first |
| Examples | | Ready-made graphs by area: Modelling, USD, ICE, Paint, Shading, Animation, Rigging, Rendering. Picking one asks whether to add it to this graph or open it as new. See [Examples](examples.md) |

An imported file's node goes to the right of the nodes there, selected, the
graph framed on it.

### Edit

For the root scene graph. An ICE or MaterialX graph has its own keys (see
[Keyboard and mouse](shortcuts.md)).

| Item | Shortcut | Does |
|---|---|---|
| Undo | Ctrl+Z | Undoes the last step. See [Undo](undo.md) |
| Redo | Ctrl+Shift+Z, Ctrl+Y | Does it again |
| Copy | Ctrl+C | Copies the selected nodes, for this window or another Imago |
| Paste | Ctrl+V | The nodes copied last, in this window or another |
| Duplicate | Ctrl+D | The selected nodes, beside them (in any graph) |
| Delete | Del | Deletes the selected nodes, or the wire selected |
| Select All | | Selects every node of the graph |

### Window

| Item | Does |
|---|---|
| Viewer, Node Graph, Scene Explorer, Parameters, Primitive Inspector, Timeline, UV Editor, History, Curve Editor, Image Viewer, Light Linker, Tools, Selection | Ticked: the pane is open. Unticking one closes all its tabs. A floating pane says "(floating)". See [Panes](interface.md#panes) |
| Dock floating panes | Docks every floating pane back into the window |
| Reset layout | Back to the default layout: the one saved as default, else xms_xsi_layout |
| Layout > xms_3split_layout, xms_xsi_layout, xms_2split_layout, xms_4split_layout | The layouts Imago comes with |
| Layout > Save current as default | Imago opens with this layout, its tabs in front as they are now; File > New and Reset layout go back to it |
| Layout > Forget saved default | xms_xsi_layout is the default again |
| Save layout... | Writes this layout to a `.json` file |
| Load layout... | Replaces this layout with one from a file |
| Theme > Light, Dark | The colour scheme: Light (light greys and black text, after Softimage XSI) or Dark (neutral dark greys with strong text contrast). An edited one says "(edited)". See [Theme](interface.md#theme) |
| Theme > Edit colours... | The colour editor: each colour of the scheme, kept between sessions |

While the layout is locked (the padlock), the items that change it are greyed.

### Help

| Item | Does |
|---|---|
| Documentation | These pages in your browser: made again from the Markdown beside the program first, so they are as it is now |

## Tab menus

Right-click a pane's tab:

| Item | Does |
|---|---|
| Pane | Shows another pane in this tab. A pane of one of a kind (Viewer, Timeline, History, Image Viewer) open in another tab is greyed |
| New Tab | Opens another tab beside it, of the pane picked |

The **+** at the end of a tab bar does what New Tab does. A Parameters, Curve
Editor, UV Editor, Scene Explorer or Primitive Inspector tab has a letter at
its right: click it to choose what it follows (S the selection, D the display
flag, P pinned). See [Panes](interface.md#panes).

## The Viewer's menus

### Top left

| Menu | Holds |
|---|---|
| ? | Shows or hides the navigation keys of the current style, over the Viewer |
| Display mode (Hidden Lines, Wireframe, Shaded, Textured) | How meshes are drawn, per Viewer. **Wireframe on Shaded**: the polygons' edges over Shaded and Textured. **Points**: every point as a dot, hidden behind what is in front |
| Camera (Perspective, or the camera looked through) | **Perspective**, the Viewer's own camera, or a camera of the scene to look through. Navigating leaves the camera where it was. A light is looked through from the Light tool; a camera locked from the Camera tool moves as you navigate |
| Movie | **Export Movie**: Codec (H.264, H.265), Size (Viewer size, 1280 wide (720p), 1920 wide (1080p), 3840 wide (UHD)), Quality (High, Medium, Small file), then **Export Movie…**, which asks where. While a movie is made: its progress and **Stop**, which keeps the frames so far. See [Export Movie](interface.md#export-movie) |

### Top right

| Item | Does |
|---|---|
| Viewport | The scene drawn by Imago's viewport (wgpu: Metal on macOS, Vulkan or DirectX 12 elsewhere), as you work |
| Arnold | Rendered live (IPR) through the Viewer's camera, each change and move sent to Arnold. Greyed when Arnold cannot render in Imago here, saying why |
| Rray | Rendered live through the Viewer's camera by Rray, built into Imago: a quick pass while moving, then the full render. Without Render Settings in the scene, the Viewport Render Settings of File > Settings > Viewer > Renderers |
| Restart IPR | Renders again from the start with the same renderer, the scene written and loaded anew |

See [Rendering](render.md).

### Right-click with a selection

A right-click that does not drag picks nothing: what is under the cursor is
not selected. With prims selected, it opens their menu:

| Item | Does |
|---|---|
| Edit Primitive (Shift+Enter) | An Edit Primitive naming the selected prims, after the viewed operator |
| Go to Operator: *name* | Selects the operator the prim comes from |
| Go to what moved it: *name* | Selects the operator that moved it last, when another |
| Show in Scene Explorer | Brings the Scene Explorer to the front, on the prim |
| Inspect | The Primitive Inspector, on what is selected |
| Select > Parent, Children, Model, Prototype | Selects the prims' parents, their children, their models (the nearest prim above of kind component, else assembly or group), or the prototypes of a point instancer's instances |
| Hide, Show | Hides or shows the selected prims, into the Interactive Edit Session |
| Isolate | Only these, and what is below them, drawn in this Viewer. Nothing in the scene changes; Show All ends it |
| Reset Transform | Translate and rotate back to 0, scale to 1 |
| Move Pivot > To Centre, To Bottom | The pivot to the centre or the bottom of the prim's box, the prim staying put. For a prim whose operator holds its transform |
| Bind Material > *material* | Binds a material of the scene: a row of the Material Binding upstream, one put in when there is none |
| Go to Material: *name* | Selects the operator of the material bound |
| Look Through | For a camera or a light (not a dome): the Viewer looks through it |
| Light Links | For a light: brings the Light Linker to the front |
| Frame Selected (F) | Brings the selection into view |

### Right-click with nothing selected

| Item | Does |
|---|---|
| Frame All (A) | Brings everything into view |
| Select All, Select None | Selects every prim, or none |
| Show All | Ends Isolate, and shows every hidden prim (into the Interactive Edit Session) |
| Shading > Wireframe, Hidden Lines, Shaded, Textured | As the display mode menu |
| Camera > Perspective, *the scene's cameras* | As the camera menu |
| Create > Cube, Sphere, Grid | The shape where the ground was clicked, merged into the scene viewed |
| Create > Rect Light, Point Light, Sphere Light, Disk Light, Dome Light, Distant Light | A light there |
| Create > Camera | A camera at the origin, looking down -Z |
| Create > Camera from View | A camera where the Viewer's perspective camera is, seeing what it sees: its place and turn, the same vertical field of view, its gate the view's shape, focused where the view orbits. Merged into the scene viewed |

## The Node Graph's menus

| Where | Holds |
|---|---|
| Right-click the canvas, or Tab over it | The Add menu: a search field (type: what is found is listed, ↓ and ↑ move through it, Enter adds), then **Compounds** (the library's compounds, by category) and the operators by category. Each operator is in the [Node reference](reference/nodes.json). Over a node, it is selected first; **Make Compound**, under Organise, packs the selection into one compound |
| Right-click an output | The Add menu: the operator added is wired under that output |
| Right-click a wire | Removes it |
| Header: **Tidy** | Lays the nodes out in rows, top to bottom, and brings them into view |
| Header: **Frame** | Brings every node into view (F or A over the graph) |
| Header: **?** | The graph's keys and mouse, in a tooltip |
| Inside a compound: **↑ Up** | Back out to the graph the compound is in (↑ does it too) |
| Inside a compound: **Make Editable** | A copy of the definition for this instance alone, to change here. See [Compounds](compounds.md) |

ICE and MaterialX graphs have the same Add menu of their own nodes (Tab or a
right-click). See [ICE graphs](ice.md) and [MaterialX](materialx.md).

## The Scene Explorer's menu

Right-click a row:

| Item | Does |
|---|---|
| Edit Selected | An Edit Primitive naming it, after the viewed operator: its form shows the prim's values (Enter does it too) |
| Variant Select > *set* > *variant* | For a prim with variant sets: the variant chosen, kept in a Variant operator in Select mode (the one viewed when it is one, else one added after it) |
| Load Payload, Unload Payload | The payload here and those below it loaded or unloaded, kept in its Load USD operator's Payloads |
| Draw in the Viewer as: Geometry, Bounding Box, Origin | How the Viewer draws it |
| Draw in the Viewer as: As the scene says | The prim's `model:drawMode`, or the one above it; geometry when none says |

See [The Scene Explorer and the Viewer](usd.md#the-scene-explorer-and-the-viewer).

## The Timeline's menu

Right-click the timeline:

| Item | Does |
|---|---|
| Key all at frame *n* (S) | Keys every number of the selected operator at that frame |
| Delete keys at frame *n* | Deletes the selected operator's keys there; greyed when it has none |

Along the timeline: First frame (Home), previous key, previous frame (Left),
play and pause (Space), next frame (Right), next key, last frame (End),
**Loop**, the ruler in frames or timecode, the playback speed, and the scene's
rate. See [Animation and mocap](mocap.md) and [Keys and the Curve
Editor](keys.md).

## Other panes

- **History:** **Selected node** shows only the steps that changed the
  selected node; right-click a step to pin it. See [Undo](undo.md).
- **Image Viewer:** its channel, colour and view menus are in
  [Rendering](render.md#image-viewer).
- **Curve Editor:** its keys, tangents and infinity are in [Keys and the
  Curve Editor](keys.md).
- **UV Editor:** see [UV](uv.md).
- **Light Linker:** see [Light linking](usd.md#light-linking).

## Not done yet

- Menus and their shortcuts cannot be changed: there is no key map to edit.
