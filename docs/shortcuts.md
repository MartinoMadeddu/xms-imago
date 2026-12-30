# Keyboard and mouse

Every shortcut in Imago, by where it works. **Ctrl** is **Cmd** on macOS. A
pane's keys work while the pointer is over that pane. While you type in a
field, only that field's keys work.

## Everywhere

| Key | Does |
|---|---|
| Ctrl+N | New graph |
| Ctrl+O | Open a graph |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save As |
| Ctrl+Q | Quit |
| Ctrl+Z | Undo (in a text field: undo the typing) |
| Ctrl+Shift+Z, Ctrl+Y | Redo |
| S, tapped alone | Key every number of the selected operator at the playhead (Ctrl+S saves and keys nothing). See [Keys](keys.md) |
| Space | Play or pause (in the Houdini navigation style, only a tap with no mouse button used while it was held) |
| Left, Right | The previous or next frame |
| Home, End | The first or last frame |
| Ctrl+= or Ctrl++, Ctrl+- | The interface bigger or smaller |
| Ctrl+0 | The interface size back to Auto |
| Esc | Closes a popup, cancels a wire being drawn, leaves a field without keeping what was typed |

In a menu, ↓ and ↑ move through the items found by its search field, and Enter
takes one.

## Viewer

The camera's keys depend on the navigation style chosen in File > Settings >
Viewer: see [Viewer navigation](navigation.md). In every style the wheel
zooms.

| Key or mouse | Does |
|---|---|
| F, G, Z or . | Frame the selection (an Edit Poly node's selected elements, or its whole mesh) |
| A or H | Frame everything shown |
| Q | Select tool |
| W | Move tool |
| E | Rotate tool |
| R | Scale tool |
| Click | Select a prim |
| Shift+click | Add a prim to the selection |
| Ctrl+click | Take a prim from the selection |
| Drag a box | Select every prim it touches, behind others too; Shift adds, Ctrl takes away |
| Middle-button drag, with Move, Rotate or Scale | Moves by the handle last dragged, anywhere in the Viewer (not in the Blender style, whose middle button is the camera's) |
| Shift+Enter | An Edit Primitive on the selected prims |
| Right-click, without dragging | The Viewer's menu. See [Menus](menus.md#the-viewers-menus) |

The framing keys do nothing while a navigation key (Ctrl, Alt, Cmd, Space or
S) is held.

### Editing polygons (Edit Poly selected)

| Key or mouse | Does |
|---|---|
| Click | Replaces the selection |
| Shift+click | Adds to it |
| Ctrl+click | Takes away from it |
| Q, W, E, R | Select, Move, Rotate, Scale |
| Delete | Adds a Delete operation on the selection: it and the polygons that use it go |

See [Edit Poly](edit-poly.md).

### Painting (Paint selected)

| Key or mouse | Does |
|---|---|
| Drag | Paints |
| [ | The brush smaller |
| ] | The brush bigger |
| B held, drag across | Sizes the brush |

See [Paint](paint.md).

## Node Graph

| Key or mouse | Does |
|---|---|
| Tab, or right-click the canvas | Add an operator: type to search, Enter adds |
| Right-click an output | Add an operator wired below it |
| Drag from an output to an input | Wire them |
| Drag from a wired input | Move the wire |
| Ctrl+drag an output | Move all its wires |
| Right-click a wire, or click it and Delete | Remove it |
| Shift+drag an operator onto a wire | Insert it into the wire |
| Shift+drag an operator | Take it out of its wires |
| Middle-drag, or Shift+drag the canvas | Pan |
| Drag a box | Select; Shift+click adds |
| Delete or Backspace | Delete the selection |
| D | Bypass the selection, or turn it all back on when every one is bypassed |
| Ctrl+L | Tidy: the nodes in rows, top to bottom |
| F or A | Frame every operator |
| Ctrl+C, Ctrl+V, Ctrl+D | Copy, paste, duplicate |
| Enter or ↓ | Go into an ICE graph, MaterialX graph or compound |
| ↑ | Come back out |
| Double-click | Go inside, or open a floating Parameters window. See [Settings](settings.md#general) |
| P | Show or hide the Parameters over the graph |
| Esc | Cancel a wire being drawn |
| Middle button held on an operator | Show its type, inputs, outputs and cook time |

ICE and MaterialX graphs use the same keys; Ctrl+L tidies an ICE graph
too (right to left from its Execution Ports). In ISL code, **Ctrl+Enter** applies the code.

In an Interactive Groom's layer tree, drag a layer to reorder it, and
press Delete or Backspace with the pointer over the tree to delete the
selected layer. See [Node Graph](node-graph.md).

## Scene Explorer

| Key or mouse | Does |
|---|---|
| Click | Selects a row |
| Ctrl+click, Shift+click | Adds rows |
| Enter | An Edit Primitive on the selection |
| F | Brings the selected prim into view, opening the rows above it |
| Right-click a row | Its menu. See [Menus](menus.md#the-scene-explorers-menu) |

## Primitive Inspector

| Key | Does |
|---|---|
| Enter | An Edit Primitive on the selected row's prim |

## Timeline

| Key or mouse | Does |
|---|---|
| Space | Play or pause |
| Left, Right | Previous or next frame |
| Home, End | First or last frame |
| Right-click | Key all, or delete the keys, at the frame. See [Menus](menus.md#the-timelines-menu) |
| Double-click the range slider | Views the whole range |

## Curve Editor

| Key or mouse | Does |
|---|---|
| Click a key; drag a box | Selects keys; Shift toggles, Ctrl takes away |
| A | Frames every key |
| F | Frames the selected keys |
| I | Inserts a key on the curve under the pointer |
| Delete or Backspace | Deletes the selected keys |
| Ctrl+C, Ctrl+V | Copy keys, and paste them at the playhead, keeping their spacing |
| Wheel | Zooms about the pointer; Shift+wheel frames only, Ctrl+wheel values only |
| Alt+right-drag | Zooms |

See [The Curve Editor](keys.md#the-curve-editor).

## UV Editor

| Key or mouse | Does |
|---|---|
| F | Frames the UVs |
| Wheel | Zooms |

See [UV](uv.md).

## Parameters

| Key or mouse | Does |
|---|---|
| Enter, or leaving the field | Keeps what was typed |
| Esc | Leaves the field without keeping it |
| Drag a number | Changes it |
| Alt+drag one of two values side by side (U and V) | Moves both |
| Right-click a parameter's label, while probing | Promotes it. See [Compounds](compounds.md) |
| $ in a field that takes variables | Lists the variables |

## Not done yet

- Keys cannot be changed: there is no key map to edit. The Viewer's camera
  keys follow the navigation style chosen.
