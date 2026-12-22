# Places and neighbours

These nodes find things on other geometry: the nearest place on a surface,
the nearest points. With them a graph can shrink-wrap one mesh onto another,
stick points to a body, carry hair with its guides, or relax a mesh.

| Node | Finds |
|---|---|
| **Closest Point on Surface** | The nearest place on a reference's meshes and curves |
| **Near Points** | The nearest points, of a reference or the graph's own |
| **Get Data** at a place | Any attribute at a place, blended from the corners around it |

## Places on a surface

A place on a surface is a **Face Index** and a **Param UV**:

| On a | Face Index is | Param UV is |
|---|---|---|
| Triangle | The face's number | The weights of corners 1 and 2 (corner 0's is 1 − u − v) |
| Quad | The face's number | A position on its bilinear patch |
| Larger polygon | The face's number | A position on a fan of triangles around its middle |
| Curve | The curve's number | u from 0 at its first point to 1 at its last; v is 0 |

They're an integer and a 2D vector like any other, so you can store them with
Set Data and read there again frame after frame without searching: the capture
and deform of a binding deformer.

## Closest Point on Surface

For each **Origin** (`P` per point, or an array), Closest Point on Surface
finds the nearest place on the meshes of its **Geometry** (paths from a Get
Reference).

| Input or output | Is |
|---|---|
| **Origin** | Where to search from |
| **Geometry** | The prims to search: meshes and curves |
| **Radius** | Searches only this far. 0: no limit |
| **Face Index**, **Param UV** | The place found. Nothing in the radius: Face Index −1 |
| **Distance** | How far it is |

The meshes are taken into the graph's space, so what's read there lines up
with what the Viewer shows.

Curves are searched along the curve the Viewer draws (Bézier, B-spline and
Catmull-Rom as well as linear), not along their control points. On a curve,
U of Param UV is how far along it the place is, by length, as
`intrinsic:curveu`, and V is 0. A value read there is the control points'
values weighed by the curve's basis, so `P` read there is the place found.

![The shrink-wrap example: a cube wrapped onto a squashed sphere](img/ice-places-shrink-wrap.png)

To shrink-wrap, read `P` at the place found and set it: see **File > Examples >
ICE > Shrink-wrap**. To blend by distance, use Linear Interpolate from `P` to
the place found by `1 − Distance / Radius`.

## Reading at a place

Wire a Face Index and Param UV into a Get Data's **Index** and **Param UV**
inputs and it reads its attribute there: `P`, `N`, `uv`, a colour, anything.

- A point or corner attribute is blended from the corners around the place.
- A face attribute is that face's.
- It reads on its **Geometry** when one is wired, else on the prims the place
  was found on, else on the graph's own.

Get Array Data at a place gives the face's values as a list: its points'
positions, their numbers, its corners' UVs.

**The corners a place is made from.** Two names read at a place give its
corners and their weights, whatever the face: `intrinsic:triP` (those corners'
points) and `intrinsic:bary` (their weights). Multiply them and Array Sum is
the place. Selecting corners 0, 1 and 2 gives a frame's edges, to carry a
point with the surface.

## Near Points

For each **Origin**, Near Points finds the nearest points: of the prims its
**Geometry** names, or, unwired, of the graph's own points.

| Input or output | Is |
|---|---|
| **Count** | Up to how many. 0: every one within the Radius |
| **Radius** | How far. 0: anywhere |
| **Points** | Their numbers, nearest first, as a list |
| **Distances** | How far each is, as a list |

A point searching its own points finds itself first, at distance 0: **Select
in Array** 1 is its nearest neighbour. Read anything at the points found by
wiring Points into a Get Data's **Index**.

Use it to relax and smooth by neighbours, clump hair to its nearest guides, or
fall off by distance to points.

## The binding deformers

The examples in **File > Examples > ICE** build deformers from these nodes,
each as nodes and as snippets:

| Example | Does |
|---|---|
| **Point deformer** | Binds spheres to a head at rest and carries them with its animation |
| **Hair deformed by guides** | Carries 9,534 hairs with 314 animated guides |
| **Hair deformed by skin** | Carries hairs rigidly with the head they grow from |
| **Cage deform by near points** | Carries a sphere with the points of a cube around it |

Each has a **capture** step that stores places once (on the rest mesh) and a
**deform** step that reads them every frame.

## Limits

- Closest Point on Surface can't search the graph's own surface.
- Cubic curves are searched along their control points.
- Near Points takes one origin per element, not an array of them.
- Get Array Data doesn't read at an array of places (Scatter's).
