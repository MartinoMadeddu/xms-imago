# Interface overview

Imago's window is made of panes you can dock, stack and float. This page
names each part; each has its own page.

![Imago's window with each part labelled](img/interface-window.png)

| Part | What it's for | Page |
|---|---|---|
| **Menu bar** | File, Edit, Window and Help, the graph's file name and the layout lock | [Menus](menus.md) |
| **Tools bar** (left) | The operators by category: click to add, or drag into the Node Graph or Viewer | [Panes and layouts](layout.md#tools-bar) |
| **Viewer** | The scene, drawn or rendered live; selecting and moving prims | [Viewer](viewer.md) |
| **Node Graph** | The operators and their wires | [Node Graph](node-graph.md) |
| **Parameters** | The selected operator's settings | [Parameters](parameters.md) |
| **Scene Explorer** | The scene as a tree of prims | [Scene Explorer](scene-explorer.md) |
| **Primitive Inspector** | The selected prims' attributes and properties as a spreadsheet | [Primitive Inspector](scene-explorer.md#primitive-inspector) |
| **Selection bar** (right) | Tools and values for what is selected in the Viewer | [Panes and layouts](layout.md#selection-bar) |
| **Timeline** (bottom) | Frames, playback and keys | [The timeline](keys.md#the-timeline) |
| **History** | Every change, to undo or go back to | [Undo and History](undo.md) |
| **Image Viewer** | Renders, snapshots and images | [Image Viewer](image-viewer.md) |
| **Curve Editor** | Keys and their curves | [Keys, timeline and Curve Editor](keys.md#the-curve-editor) |
| **UV Editor** | UVs and islands | [UV](uv.md) |
| **Light Linker** | Which lights light which prims | [Light linking](cameras-and-lights.md#light-linking) |
| **Script Editor** | Python scripts | [Python](python.md) |

## How the parts work together

- The operator with the **View** flag in the Node Graph decides what the
  Viewer, Scene Explorer and Primitive Inspector show.
- Selecting an operator shows its settings in **Parameters**.
- Selecting a prim in the Viewer selects it in the Scene Explorer, and
  selects the operator that made it in the Node Graph.

## Where to go next

- [Panes and layouts](layout.md): arrange the window and save layouts.
- [Settings](settings.md): theme, interface size, renderers.
- [Keyboard and mouse](shortcuts.md): every shortcut.
