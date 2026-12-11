# Edit Poly

**Edit Poly** (Add menu, **Modify**) models polygons in one operator: it holds
an ordered list of operations (extrude, bevel, bridge…), each on the selection
it was made with. Wire a mesh into it and work in the Viewer.

While an Edit Poly is selected, the Viewer shows it with a wireframe and its
selection, whichever operator has the View flag.

![Edit Poly on a stone: polygons selected and extruded, the operation list in Parameters](img/edit-poly-overview.png)

## Quick start

1. Select the Edit Poly operator.
2. Choose a selection level: **Vertex**, **Edge**, **Border**, **Polygon** or
   **Element**.
3. Click or drag a box in the Viewer to select.
4. Press an operation's button (say **Extrude**), then adjust its values in
   the list.
5. Press **W**, **E** or **R** to move, rotate or scale the selection.

## Selecting

| Level | Selects |
|---|---|
| **Vertex**, **Edge**, **Polygon** | One component at a time |
| **Border** | A whole open border at a time |
| **Element** | A whole connected piece at a time |

| In the Viewer | Does |
|---|---|
| Click | Replaces the selection |
| **Shift**+click | Adds |
| **Ctrl**+click | Removes |
| Drag | Box-selects |

Only the side facing the camera can be picked. **Grow**, **Shrink**,
**Invert** and **Clear** change the selection; at Edge level, **Loop** and
**Ring** extend it.

A selection can also be a rule, kept as the rule so it still works when the
mesh coming in changes:

| Source | Selects |
|---|---|
| **Picked** | What you click or box-select (kept as component numbers) |
| **All** | Everything at the level |
| **By normal** | Polygons facing within an angle of a direction |
| **In box** | Components inside a box |

## Operations

Each operation works on the selection that was active when it was added.

| Operation | Level | Does |
|---|---|---|
| **Extrude** | Polygon | Raises the selection, as a group, along local normals or by polygon |
| **Bevel** | Polygon | Extrudes, then grows or shrinks the outline |
| **Inset** | Polygon | Adds a ring of polygons inside the selection |
| **Outline** | Polygon | Grows or shrinks the selection's outline in its plane |
| **Hinge** | Polygon | Turns the selection about one of its edges, in segments |
| **Bridge** | Polygon, Edge, Border | Joins two openings or two groups with quads; both need the same edge count |
| **Flip** | Polygon | Reverses the normals |
| **Detach** | Polygon | Makes the selection a separate piece |
| **Tessellate** | Polygon | Splits each polygon into quads |
| **Triangulate** | Polygon | Splits polygons into triangles |
| **Connect** | Edge, Vertex | Adds edges between selected edges (with segments) or two vertices |
| **Chamfer** | Vertex, Edge | Cuts corners or edges back |
| **Extrude vertex** | Vertex | Raises each vertex into a spike |
| **Extrude edge** | Edge | Raises edges; open edges grow new polygons |
| **Insert vertex** | Edge | Splits each edge into segments |
| **Turn** | Edge | Turns the edge shared by two triangles |
| **Remove** | Edge, Vertex | Removes without leaving a hole |
| **Cap** | Any | Fills open borders (only the selected ones at Edge or Border level) |
| **Weld** | Any | Merges selected vertices closer than a threshold |
| **Collapse** | Any | Collapses each connected part of the selection to a point |
| **Break** | Any | Gives each polygon around the selected vertices its own copy |
| **Delete** | Any | Deletes the selection and the polygons using it (**Delete** key) |
| **Transform** | Any | Moves, rotates and scales about the selection's centre; **Falloff** above zero makes a soft selection |
| **Make planar** | Any | Flattens along X, Y, Z or the best-fitting plane |
| **Relax** | Any | Moves vertices towards their neighbours' average |
| **Slice** | Any | Cuts new edges where an axis plane crosses the selection |
| **Subdivide** | Whole mesh | Catmull-Clark subdivision |

## The operation list

Each live operation in the list has:

| Control | Does |
|---|---|
| Checkbox | Turns it on or off |
| Selection button | Edits its selection; the Viewer shows the mesh as it enters that operation |
| ↑ ↓ | Moves it up or down |
| Collapse | Freezes it |
| ✕ | Removes it |

## Moving the selection

| Key | Tool |
|---|---|
| **Q** | Select |
| **W** | Move |
| **E** | Rotate |
| **R** | Scale |

The handle sits at the centre of the selection, on world axes. Move and Scale
have a centre handle too, for moving in the screen plane and scaling evenly.

Each drag is kept as a Transform operation. Further drags on the same
selection update it; a scale after a rotation starts a new one.

## Collapsing

| Mode | Does |
|---|---|
| **Keep live** | Operations stay editable. Collapse them one by one, or with **Collapse all** |
| **Auto-collapse** | Adding an operation collapses the ones before it |

A collapsed operation is frozen and hidden, but still applied in order, and
replayed when the mesh coming in changes. Collapsed operations show as one
line with a **Restore** button. Collapsing a disabled operation removes it.

## Limits

- UVs don't pass through Edit Poly: unwrap after it (see [UV](uv.md)).
- Not yet: interactive cut and quickslice, extrude along a curve, target weld,
  attach, edge split, smoothing a selection, preserving UVs, material IDs,
  local handle axes.
