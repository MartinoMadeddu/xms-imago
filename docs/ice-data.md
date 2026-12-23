# Reading and writing data

**Get Data** reads an attribute, **Set Data** writes one. Between them, maths
and logic nodes work on the values, one element at a time.

![Get Data P, through maths, into Set Data P](img/ice-data-get-set.png)

## Get Data

Get Data reads an attribute by name: `P` is the points, `N` the normals, `uv`
the first texture coordinates, or any attribute the geometry has. Its
**Attributes** list shows every attribute of the geometry the graph last ran
on, by context; picking one sets the name and context.

Read in the graph's own context, it gives one value per element. An Object
attribute is one value for all of them.

### Reading across contexts

A Get Data's **Context** says where the attribute is read from: **Auto** (the
graph's own context, or Object), **Point**, **Face**, **Corner** or
**Object**. Read from another context, each element reads the elements it
touches, and **Resample** makes them one value (**Average**, **Sum**, **Min**
or **Max**).

| Graph runs per | Reads per | Each element gets |
|---|---|---|
| Corner | Point | Its point's value |
| Corner | Face | Its face's value |
| Face | Point | Its points' values, made one (`P`, Average: the face's centre) |
| Face | Corner | Its corners' values, made one |
| Point | Face | The faces around it, made one (Max for the hottest) |
| Point | Corner | The corners on it, made one (a UV seam's two UVs averaged) |
| Object | Any | Every element's value, made one (Average of `P`: the centre) |

On curves, a face is a curve and its corners are its control points. The node
shows where it reads from under its title: `face.heat (sum)`.

## Set Data

Set Data writes an attribute for every element; a new name makes a new
attribute. Wire its Execute output into the Execution Ports.

Its **Context** says where it's written. Written into another context, each
element there takes the values of the graph's elements it touches, made one by
**Resample**. A name lives in one context only: writing it in one removes it
from the others, as USD has one primvar of a name. Booleans are written as 0
and 1.

## Intrinsics

Intrinsics are what a primitive has from its topology rather than stored. Read
them like attributes, by names starting with `intrinsic:`. They're read only.

| Context | Name | Type | Is |
|---|---|---|---|
| Point | `intrinsic:ptIndex` | Integer | The point's number |
| Point | `intrinsic:curveu` | Float | How far along its curve as drawn, by length, 0 to 1 |
| Point | `intrinsic:faceIndices` | List of Integer | The faces it's on |
| Point | `intrinsic:tangent` | 3D Vector | Its tangent: along U of the UVs on a mesh, along the curve on curves |
| Point | `intrinsic:frameNormal` | 3D Vector | Curves: the normal of the curve's frame there, started from its `rootNormal` (else up) and carried along without spinning |
| Point | `intrinsic:frameBitangent` | 3D Vector | Curves: the frame's third axis, square to the curve and `frameNormal` |
| Face | `intrinsic:faceIndex` | Integer | The face's number |
| Face | `intrinsic:corners` | Integer | How many corners |
| Face | `intrinsic:firstCorner` | Integer | Its first corner |
| Face | `intrinsic:N` | 3D Vector | Its normal |
| Face | `intrinsic:area` | Scalar | Its area |
| Face | `intrinsic:length` | Scalar | A curve's length |
| Face | `intrinsic:ptIndices` | List of Integer | Its points, corner by corner |
| Corner | `intrinsic:ptIndex` | Integer | The point it's at |
| Corner | `intrinsic:faceIndex` | Integer | The face it belongs to |
| Corner | `intrinsic:localCornerIndex` | Integer | Its place in that face |
| Object | `intrinsic:pointCount`, `faceCount`, `cornerCount` | Integer | How many of each |
| Object | `intrinsic:boundsMin`, `boundsMax` | 3D Vector | The box around its points |
| Object | `intrinsic:transform` | Matrix | Where it's placed in the world |

The **Tangent** node (Geometry) is a Get Data of `intrinsic:tangent`.

## Moving prims and cameras

Each prim gets these Object attributes while the graph runs. Set them to change
the prim itself; they aren't written out as primvars.

| Attribute | On | Set it to |
|---|---|---|
| `transform` | Every prim | Move the prim |
| `focalLength`, `horizontalAperture`, `verticalAperture`, `focusDistance` | Cameras | Change the lens |

The shipped **Frame Camera** compound moves a camera this way.

## Lists

**Get Array Data** reads an attribute as a list per element, keeping every
value it touches instead of making one: a face's points' positions, a point's
faces (`intrinsic:faceIndices`).

Maths works on a list item by item; a single value meets every item. **Array
Size**, **Select in Array**, **Array Sum** and **Array Average** turn a list
back into one value.

**Set Data of a list** stores a list attribute: every element gets as many
items as the longest list, the shorter ones padded. Write USD writes it with
USD's `elementSize`. Read it later with Get Array Data. This is how a capture
stores what a deform reads every frame, with no search: see the example
**Cage deform by near points**.

## Reading at an index

Wire an **Index** into a Get Data and it reads the attribute at the element
with that number, instead of the current one. An index per element gives a
value each; a list of indices (Near Points' Points) gives a list. **Context**
says what the numbers count. A number no element has reads as zero.

## Reading other prims

Get Data and Get Array Data take a **Geometry** input: paths from a Get
Reference. Wired, they read from that prim instead, with positions, normals
and vectors taken into the graph's space.

| Index, Param UV | Geometry | Reads |
|---|---|---|
| — | — | The attribute of each element |
| Wired | — | At those places, on the prims they were found on |
| Wired | Wired | At those places on the Geometry: places found on a rest mesh, read on its animated copy |
| — | Wired | The Geometry's attribute element by element: a transfer by name |

Reading element by element needs the **same topology** on both sides (a rest
mesh and its animated copy). Between different meshes, transfer by place
instead: see [Places and neighbours](ice-places.md).

## Types

| Type | Is |
|---|---|
| **Scalar**, **Integer**, **Boolean** | A number, a whole number, true or false |
| **2D**, **3D**, **4D Vector** | Two to four numbers |
| **Rotation** | A quaternion. USD's `quatf` attributes (an instancer's `orientations`) read as rotations |
| **Matrix** | A 4×4 transform, as USD's `matrix4d`: its columns are its axes and origin |
| **Array** | Many values in an Object graph, or a list per element |

An integer meeting a float is taken as a float.

## Limits

- Tokens and strings aren't read.
- Integer lists loaded from USD aren't read back as lists.
- A list can't be set into another context, or meet Concatenate Arrays or
  Random.
