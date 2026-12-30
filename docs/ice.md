# ICE graphs

An **ICreationEngine** operator (ICE for short; Add menu, **Modify**) holds a
graph of nodes that runs over every point, face, corner or object of each
primitive coming in, and sets its attributes. Use it to deform, colour,
scatter, instance, bind one surface to another: anything that works element by
element.

![The Forest ICE graph of the mountain example: Scatter on Surface into the Instancer](img/ice-forest-graph.png)

## Quick start

1. Add an **ICreationEngine** after the geometry you want to change.
2. Select it and press **↓** (or **Enter**, or click its arrow) to go inside.
3. Press **Tab** (or right-click) to add nodes: type a name, **Enter** adds it.
4. Wire a **Set Data** into the **Execution Ports** node.
5. Press **↑** to come back out.

The example **File > Examples > ICE > ICE graph: spherify** pushes a cube onto
a sphere with four nodes: Get Data `P` → Normalize → Multiply → Set Data `P`.

## How a graph runs

Every graph ends in an **Execution Ports** node (dark grey). Its inputs are
**Execute** ports, run in order from top to bottom; there's always a free one
for the next.

The graph runs once for every element of its **context**, set in the Execution
Ports' parameters:

| Context | Runs once per | Use it for |
|---|---|---|
| **Point** (default) | Point | Moving points, point colours, deformers |
| **Face** | Polygon (or curve) | Per-face values, a face's centre |
| **Corner** | Polygon corner | UVs, per-corner normals |
| **Object** | Primitive | Scattering and instancing: values are arrays |

A Get Data with the attribute's name reads it; a Set Data writes it. A later
port sees what an earlier one set. See [Reading and writing
data](ice-data.md).

An ICE operator runs on every primitive coming in, or those its **Prims
Location** tab lists, in the primitive's own space. Its numbered **Reference**
inputs bring in other prims to read, search or instance (see
[Scattering and instancing](ice-scattering.md#reference-inputs)).

## Working in a graph

| To | Do this |
|---|---|
| Add a node | **Tab** or right-click, then type, or pick from a category |
| Wire | Drag from an output to an input, or from an empty input to an output |
| Remove a wire | Click it, then **Delete**; or drag it off its input |
| Cut wires | Hold **X** and drag a line across them |
| Delete a node | **Delete**: the nodes before and after it stay wired to each other |
| Select several | Drag a box |
| Go into a compound | Select it and press **↓** or **Enter** |
| Come back out | **↑**, or click a step in the bar above the graph |

The dark bar above the graph shows where you are (Scene, the ICE
operator, the compounds entered), the context the graph runs in (in the
middle, in green), and at its right the colours of the data types, as the ports and
wires wear them, in at most half the bar: smaller as the window narrows,
the dots alone when narrower still. **Ctrl+L** tidies the graph: the nodes
in columns, right to left from the Execution Ports, each level with the
nodes it feeds, then framed.

Moving, panning and selecting cook nothing. The graph runs again only when
something that reaches the Execution Ports changes.

**Inputs hold values.** An input with nothing wired uses its own value, set in
the Parameters pane. A value takes the type of what it meets: a 1 added to a
vector is (1, 1, 1).

**Types are colours.** Ports and wires are coloured by type, as everywhere in
Imago (see [Data type colours](node-graph.md#data-type-colours)). Arrays are
pink-magenta whatever they hold. Hover a port to see what flows there.

**Errors show on the node.** A graph that doesn't fit together (a vector added
to a boolean, a missing attribute) leaves the primitive unchanged. The node
where it broke gets a red ring, and why is written along the top of the
canvas.

## The nodes

Every node is in the [ICE Node Reference](reference/ice-nodes.json), by
category:

| Category | Nodes |
|---|---|
| **Data Access** | Get Data, Set Data, Get Array Data, Get Reference, Parameter |
| **Constants** | Scalar, Integer, 2D, 3D and 4D Vector, Boolean, Rotation, Matrix |
| **Math** | Add, Multiply, Linear Interpolate, Length, Normalize, Distance…; Compose and Decompose; Ramp and Colour Ramp; rotations |
| **Logic** | Comparisons, And, Or, Not, If |
| **Matrix** | Compose and Decompose Matrix, Invert, Transpose, Transform Point and Vector |
| **Noise** | Perlin, Simplex and Cell Noise (the same values a shader gets) |
| **Random** | Random Value, Random Orientation |
| **Geometry** | Scatter on Surface, Closest Point on Surface, Near Points, Get Bounds, Instancer |
| **Groom** | Generate Curves, Groom Brushes, Generate Spines, Clump, Scraggle, Frizz, Lift, Bend, Length, Collide, Groom Mask, grey green as groom operators: see [Grooming in ICE](groom.md#grooming-in-ice). A Get Reference wired into a groom node's Strands, Guides or Spines brings curves in |
| **Arrays** | Array Size, Select in Array, Array Sum, Array Average, Concatenate Arrays |
| **Convert** | To Integer, To Float, To Vector |
| **Snippets** | Snippet, and ready-made ones: roughen, relax, stick, the binding deformers |
| **Compounds** | Compound Input, Compound Output, and every compound in the library |

**If** gives one value where its Condition holds and another where it
doesn't. Both sides are worked out for every element.

**Ramp** and **Colour Ramp** map a value from 0 to 1 through keys: a width
along a curve, a falloff by distance, a colour by height. Click the ramp to add
a key, drag to move it, right-click to remove it.

## The ICE pages

| Page | Covers |
|---|---|
| [Reading and writing data](ice-data.md) | Get Data and Set Data, contexts, intrinsics, lists, reading other prims |
| [Scattering and instancing](ice-scattering.md) | Reference inputs, Scatter on Surface, randomness, arrays, the Instancer |
| [Places and neighbours](ice-places.md) | Places on a surface, Closest Point on Surface, Near Points, binding deformers |
| [ISL](isl.md) | Writing a graph as code in a Snippet |
| [Compounds](compounds.md#compounds-in-ice) | Packing nodes into one, and promoting settings |

## Snippets

A **Snippet** node holds code in [ISL](isl.md), the ICE Scripting Language.
It runs as fast as the nodes it stands for. An **ISnippet** operator (Add
menu, **Modify**) is an ICE operator holding one snippet, edited from its
Parameters.

## Compounds and parameters

Select nodes and choose **Compounds > Make Compound** from the add menu to pack
them into one node. The wires that crossed the selection become its ports. See
[Compounds in ICE](compounds.md#compounds-in-ice).

To set a node's value from outside the graph, right-click it in the node's
parameters and choose **Promote**. At the top of the graph it becomes a
parameter of the ICE operator; inside a compound, a parameter of the compound.
A **Parameter** node does the same by name.

## Speed

The graph is compiled and run in parallel batches. It reads only the
attributes it uses and writes only those it sets; everything else is shared
with what came in. What doesn't change from element to element is worked out
once. A million points moved by `P + N × amount` take about a millisecond.

An ICE operator's result is kept while its input, references, parameters and
graph stay the same, so a capture on a rest mesh cooks once.

## Limits

- Prototypes that are themselves instanced aren't supported.
- No per-face scattering yet (a count per face, each stable on its own).
- No neighbours in the same context (a point's neighbouring points through its
  faces).
- No ray casts.
- Closest Point on Surface can't search the graph's own surface.
- Cubic curves are searched along their control points, not the curve drawn.
