# Panes and layouts

Every part of the window is a pane in a tab. Move, stack, split and float
them, then save the arrangement as a layout.

![Dragging a tab: the five drop squares over a pane](img/layout-docking.png)

## Arranging panes

| To | Do this |
|---|---|
| Move a pane | Drag its tab onto one of the five squares over a pane: the middle square stacks it, the others split |
| Dock it along a window edge | Drag the tab to that edge |
| Float or dock a pane | Double-click its tab, or drop it away from the squares |
| Maximise a pane | Press **F12** with the pointer over it. Press again to restore (**Fn+F12** on a Mac where F12 is a system key) |
| Open a closed pane | Tick it in the **Window** menu |
| Show another pane in a tab | Right-click the tab and choose **Pane** |
| Open a new tab | Click **+** at the end of a tab bar, or right-click a tab and choose **New Tab** |
| Dock all floating panes | **Window > Dock floating panes** |
| Lock the layout | Click the padlock at the top right. Panes still resize, but tabs can't be moved, closed or added |

Most panes can be open in several tabs at once. The Viewer can be too, each
with its own camera and shading, though each copy holds the scene on the GPU
again. History, Image Viewer and Script Editor are one of a kind.

## What a tab follows

Parameters, Curve Editor, UV Editor, Scene Explorer and Primitive Inspector
tabs show a letter at the right of their tab. Click it to choose what the tab
follows:

| Letter | Follows |
|---|---|
| **S** | The selected operator |
| **D** | The operator with the View flag (the default for Scene Explorer and Primitive Inspector) |
| **P** | One operator, pinned. The tab shows its name, such as "Parameters · Transform1" |

Two Parameters tabs side by side, one pinned and one following the
selection, let you compare two operators.

## Layouts

**Window > Layout** holds the layouts Imago ships with. Imago opens in
**xms_xsi_layout**: the Tools bar down the left, the Selection bar down the
right, the Viewer above the Scene Explorer, and a wide Node Graph. In this
layout, press **P** over the Node Graph to show the Parameters over it.

| To | Do this |
|---|---|
| Make this layout the one Imago opens with | **Window > Layout > Save current as default** |
| Go back to the shipped default | **Window > Layout > Forget saved default** |
| Return to the default layout | **Window > Reset layout** (File > New does too) |
| Save or load a layout file | **Window > Save layout...**, **Load layout...** |

## Tools bar

The bar down the left lists the operator categories, each in its colour.
Click a category to open a box of its operators, then:

- **Click** an operator to add it after the selected operator, wired in.
  With nothing selected, it goes in the middle of the graph.
- **Drag** it into the Node Graph to drop it there. Dropped on a wire, it
  goes into the wire.
- **Drag** it into the Viewer to add it after the viewed operator, wired and
  shown at once.

**Window > Tools** shows or hides the bar.

## Selection bar

The bar down the right acts on the prims selected in the Viewer or Scene
Explorer.

![The Selection bar with a light selected](img/layout-selection-bar.png)

| Section | Holds |
|---|---|
| **Edits go into** | Which operator a move is written into: the operator that made the prim, or the Interactive Edit Session. **Interactive Edit Session only** sends every move there |
| **Select** | The Select tool, and what a click selects: **Prims**, their **Models**, **Instances**, **Prototypes** or **Top** prims |
| **Transform** | The Select, Move, Rotate and Scale tools (**Q W E R**), and the selection's Translate, Rotate and Scale, in **Local** or **Global** space. A field showing **–** differs between the selected prims |
| **Main Parameters** | The most used values of the selected type: a light's Intensity, Exposure, Colour and Normalize; a camera's Focal Length, f-Stop and Focus Distance |
| **Edit** | **Edit Selected** (an Edit Primitive on them), **Hide**, **Show**, **Deactivate** |

See [Interactive Edit Session](primitives.md#interactive-edit-session) for where
edits are kept. **Window > Selection** shows or hides the bar.
