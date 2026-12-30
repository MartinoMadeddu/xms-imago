# Node Graph

You build a scene in Imago by wiring operators together in the Node Graph.
Each operator takes what comes in from above, changes it, and passes it on.
The operator with the **View** flag is the scene you see in the Viewer.

![The trees-on-a-mountain example: Ground feeds Mountain, and Mountain and Library feed Forest](img/node-graph-overview.png)

## Quick start

1. Choose **File > Examples > ICE > Instancing: trees on a mountain**, and
   open it as a new graph.
2. Click in the Node Graph and press **Tab**. Type `transform` and press
   **Enter** to add a Transform operator.
3. Drag from the bottom of **Forest** to the top of **Transform** to wire them.
4. Click the circle on the right of **Transform** to give it the View flag.
   The Viewer now shows the forest through Transform.
5. Select Transform and change its parameters in the **Parameters** pane.

## Adding operators

| To | Do this |
|---|---|
| Add an operator | Press **Tab** or right-click the canvas, type to search, then press **Enter** |
| Add one wired below another | Right-click the upper operator's output |
| Add a Backdrop | **Tab**, then type `backdrop` (see [Backdrops](#backdrops)) |

The menu groups operators by category: Create, File, Modify, Primitives,
Materials, Lights, Render, Animation, and so on, with your compounds at the
top. Operators are coloured by category; groom operators are grey green,
and Interactive Groom wears the light band of a node with a graph inside,
as ICE operators do. Every operator has its own page in the
[Node Reference](reference/nodes.json). You can also add operators from the
[Tools bar](layout.md#tools-bar).

A **Placeholder** stands in for an operator that doesn't exist yet: name it,
give it inputs and outputs, and describe what it should do. Data passes
through it unchanged.

## Wiring

| To | Do this |
|---|---|
| Wire two operators | Drag from an output to an input, or from an empty input to an output |
| Move a wire to another input | Drag it from the input it is in |
| Move every wire of an output | **Ctrl**+drag the output |
| Remove a wire | Right-click it, or click it and press **Delete** |
| Cut wires | Hold **X** and drag a line across them: every wire it crosses comes off |
| Insert an operator into a wire | **Shift**+drag the operator onto the wire, and let go when the wire lights up |
| Take an operator out of its wires | **Shift**+drag it away; the operators above and below it stay wired |

An operator with one input takes a wire dropped anywhere along its top edge.
Ports and wires are coloured by the kind of data they carry: see
[Data type colours](#data-type-colours).

## Selecting, moving and framing

| To | Do this |
|---|---|
| Select | Click an operator, or drag a box around several |
| Add to the selection | **Shift**+click |
| Move | Drag a selected operator |
| Pan | Middle-drag, or **Shift**+drag the canvas |
| Frame everything | **F** or **A** |
| Tidy the layout | **Ctrl+L** (Cmd+L on macOS): the nodes in rows, top to bottom |
| Copy, paste, duplicate | **Ctrl+C**, **Ctrl+V**, **Ctrl+D**. Paste also works between two Imago windows |
| Delete | **Delete** or **Backspace**. The operators above and below stay wired to each other |
| Bypass | **D** with the pointer over the graph: the selected operators bypassed, or all back on when every one already is |
| Rename | Select it and edit **Name** at the top of its Parameters |

Hold the middle button on an operator to see its type, inputs, outputs and
how long it took to cook.

Press **P** over the Node Graph to show the Parameters over the graph, at its
top right. Drag their left or bottom edge to resize them; press **P** again to
hide them.

## Operator buttons

![Forest with the View flag; Mountain bypassed and its buttons labelled](img/node-graph-buttons.png)

| Button | Does |
|---|---|
| **Bypass** (ring, left) | Passes the first input through unchanged |
| **Freeze** (snowflake) | Keeps the result as it is, even when something above changes |
| **Ghost** (square) | Draws the result as a grey wireframe beside the scene |
| **View** (circle, right) | Shows this operator's result in the Viewer, Scene Explorer and Primitive Inspector |

One operator always has the View flag. You can also drag an operator out of
the graph and drop it onto the Viewer or the Image Viewer, or flick it
towards one, to view it there. The operator stays where it was; only the
View flag moves.

Image operators have rounded ends, so 2D work stands apart from 3D. They have
no Freeze or Ghost button.

## Going inside

ICE graphs, MaterialX graphs and compounds hold a graph of their own.

- To go in, select the operator and press **Enter** or **↓**, or click the
  arrow at its bottom right.
- To come back out, press **↑**.

Double-clicking an operator with a graph inside also goes in. On any other
operator, double-clicking opens its Parameters in a floating window. You can
change this in **File > Settings > General**.

Wiring, selecting and keys work the same way inside these graphs. See
[ICE](ice.md), [MaterialX](materialx.md) and [Compounds](compounds.md).

## Backdrops

A backdrop is a coloured box with a title that sits behind operators. Use it
to group part of a graph and note what it does. It is not an operator, so
nothing is wired to it.

![A Solid backdrop titled Forest, around the scatter operators](img/node-graph-backdrop.png)

1. Select the operators you want to group.
2. Press **Tab** and add a **Backdrop**. It's drawn around them.
3. Type its **Title** and **Description** in the Parameters pane.

| To | Do this |
|---|---|
| Move it with everything on it | Drag its title bar |
| Resize it | Drag an edge or a corner |
| Change its look | **Colour**, **Solid** (filled instead of see-through) and **Text Size** in its Parameters |
| Delete it | Select it and press **Delete**. The operators on it stay |

## When operators cook

Each operator's result is kept until the operator, or something it reads,
changes. Selecting, redrawing and playing back cook nothing again; changing a
parameter cooks that operator and everything below it. Kept results use up to
about 3 GB of memory.

## The bar

A dark bar runs across the top of the graph, as in an ICE graph: where you
are at the left (Scene, then the compounds entered, with ↑ Up and, for a
locked compound, Make Editable), and at the right what the ports' colours
mean: scene in (green), scene out (brown), material (purple). **?** lists
the keys. Tidy is **Ctrl+L**, framing **F** or **A**.

## Data type colours

| Colour | Data |
|---|---|
| Teal-green | Float |
| Blue | Integer, Boolean |
| Yellow | Vector 2 and 3, position, texture coordinates |
| Dark yellow | Vector 4, quaternion |
| Orange | Colour |
| Purple | Matrix, material, shader |
| Red-beige | String, file name, token |
| Pink-magenta | MaterialX closures, ICE arrays (a groom node's Strands too) |
| Dark grey | Execute, or not known yet |

In a MaterialX graph, nodes are coloured by kind: shaders purple, textures
blue, procedurals orange, geometry teal. A wire between types that don't fit
together is red. See [MaterialX](materialx.md).

## See also

- [Parameters](parameters.md): editing the selected operator
- [Compounds](compounds.md): turning part of a graph into one reusable operator
- [Keyboard and mouse](shortcuts.md): every shortcut in one place
- [Node Reference](reference/nodes.json): every operator
