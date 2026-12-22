# Scattering and instancing

An ICE graph in the **Object** context runs once per primitive, with arrays as
its values: where to put a thousand copies, which prototype each one is, how
each is turned and scaled. The **Instancer** turns them into a USD point
instancer.

## The forest, node by node

The **Forest** graph of **File > Examples > ICE > Instancing: trees on a
mountain** scatters pines and stones on the mountain.

![The Forest graph: Scatter on Surface into the Instancer](img/ice-forest-graph.png)

| Node | Does |
|---|---|
| **Scatter on Surface** | 5,000 places on the mountain, more where its `density` attribute is higher |
| **Get Data** `pine` | Reads `pine` at each place (1 below the tree line, 0 above) |
| **Greater Than** 0.5, **If** | Turns it into 0 (pine) or 1 (stone) |
| **Get Reference** | The prototypes: `/library/pine` and `/library/stone` from the Library on Reference 1 |
| **Random Orientation** | Stands each copy on the surface's normal, turned at random |
| **Random Value** | A size from 0.8 to 1.6 for each copy |
| **Instancer** | Makes the point instancer `/scatter/forest` from all of these |

The Execution Ports is set to **Object**.

## Reference inputs

After its **Scene** input, an ICE operator has numbered **Reference** inputs
(Reference 1, Reference 2…), always one free. Wire in anything that gives
prims: a Load USD of an asset file, shapes, another branch of the graph.

**Get Reference** lists prims on one of them, by path, as an array: all of
them, or those its rows name, in order. Its rows work like a [Prims
Location](parameters.md#prims-location) tab: type a path or pattern, pick from
the prims there, or drop them from the Scene Explorer.

## Scatter on Surface

Scatter on Surface puts **Count** places on the primitive's polygons, spread
evenly by area, or along its curves, spread evenly by length along each curve
as the Viewer draws it. The same **Seed** gives the same places.

| Input or output | Is |
|---|---|
| **Count** | How many places |
| **Weight** | An attribute name: a number per face or point scaling how many land where. 0: none, 2: twice as many. Painted as Mesh Colors, by the value where each place lands |
| **Positions** | Where each place is: the Instancer's Positions |
| **Normals** | The surface's normal there. On curves with no `N`: the tangent along the curve |
| **Face Index**, **Param UV** | Each place on the surface, to read any attribute there with Get Data (see [Places](ice-places.md#places-on-a-surface)) |

## Add Points

Add Points adds the places to the stage as points: wire Scatter's
**Positions** into it, and it into the root. A Points primitive is made at its
**Primitive Location**, shown in the Viewer and the Scene Explorer and written
to USD as `Points`, placed as the primitive the graph runs on. The primitive
the graph runs on stays as it was. Like the Instancer, it runs in an Object
graph.

When **Positions** come straight from a Scatter on Surface, the points carry
the primitive's attributes, read where each point landed: numbers and vectors
(`N`, colours, rest positions) blended there, ints and bools (IDs) from the
nearest point, a face's from its face, roles kept (`N` stays a normal).
Scattered on curves, each point also gets `curveu`: how far along its curve it
landed. Text attributes and lists are not carried.

| Input or setting | Is |
|---|---|
| **Positions** | Where each point is: an array of 3D vectors |
| **Widths** | Each point's width: one for all, or an array. 0: none written, the Viewer's own size |
| **Primitive Location** | Where the points are added: a path (`/root/points`), or a name alone, beside the primitive (`scattered` on `/set/ground` is `/set/scattered`). A path already there is numbered |

## Randomness

| Node | Gives |
|---|---|
| **Random Value** | A value between **Min** and **Max**: a number, an integer (Max included) or a vector. With a **Count**, an array of that many (wire in an array, such as Scatter's Positions, to get one per element) |
| **Random Orientation** | A rotation with +Y along **Normals**, then turned at random up to **Random Rotation** degrees about each axis |

Each element gets its own value, the same every time for the same **Seed**. Wire
an integer into the **Seed** input to choose what each value is drawn for:
elements sharing a seed share a value (each point of one face, a stable `id`
when points get reordered). Two Random nodes on one seed still differ.

## Arrays

In an Object graph a value can be an array. Maths works element by element (an
array times 2 doubles each; two arrays add element by element).

| Node | Does |
|---|---|
| **Array Size** | How many it holds |
| **Select in Array** | One element, by index |
| **Array Sum**, **Array Average** | One value from all of them |
| **Concatenate Arrays** | Joins arrays of one type, one after another: the paths of two Get References, the positions of two scatters |

## The Instancer

The **Instancer** (an Execute: wire it into the Execution Ports) makes a point
instancer.

| Input | Takes |
|---|---|
| **Positions** | An array of positions: Scatter's |
| **Prototypes** | Paths from a Get Reference |
| **Proto Indices** | Which prototype each copy is: one for all, or an array. −1 picks at random |
| **Orientations** | A rotation for all, or an array: Random Orientation's |
| **Scales** | A number or vector for all, or an array |

| Parameter | Does |
|---|---|
| **Primitive Location** | Where the instancer is made. A name alone puts it beside the prim the graph runs on: `forest` on `/terrain/ground` is `/terrain/forest` |
| **Draw Mode** | **Geometry**, **Bounding Box** or **Origin**: how viewports draw each copy |

The prototypes are shared, not copied: each prim of a prototype is drawn at
every instance. [Write USD](write-usd.md) writes a `PointInstancer`, with each
prototype taken from a file written as a reference to that file, so the layer
stays small. See [Instancing](shapes-and-instancing.md#instancing) for what
you can do with it after.

## Get Bounds

**Get Bounds** (Geometry) gives the **Min** and **Max** corners of the box
around a reference's prims, in the graph's space: to scatter in a volume, or
frame a camera on something.

## Limits

- Arrays don't meet per-point values, and aren't written as attributes.
- A prototype from a file changed after the Instancer is written whole rather
  than as a reference with changes.
- Prototypes that are themselves instanced aren't supported.
