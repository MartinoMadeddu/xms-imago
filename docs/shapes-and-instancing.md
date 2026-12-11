# Shapes and instancing

Everything in the scene is a primitive: a mesh, curves or points prim with a
path. Shapes make one each, Merge puts scenes together, and instancing keeps
one copy of a prototype's geometry however many times it is drawn.

## Shapes

**Cube**, **Sphere** and **Grid** (Add menu, **Create**) each make one
primitive at their **Primitive Location**: `/cube`, `/sphere`, `/grid`, or any
path you type, such as `/terrain/ground`. The prims above it on the path are
made as Xforms.

What you type is made a valid USD path: empty parts are dropped and
characters a USD name can't hold become `_`. **Used as…** under the field shows
the result.

![A Grid's Parameters with its Primitive Location and Transform group](img/shapes-grid.png)

## The Transform group

Every operator that makes a prim (Cube, Sphere, Grid, Camera, Light) has a
**Transform** group that places it:

| Parameter | Does |
|---|---|
| **Translate** | Moves the prim |
| **Rotate** | Turns it, in degrees |
| **Rotate Order** | The order the three turns are applied in (XYZ by default) |
| **Scale** | Scales it. Not on cameras, dome lights or distant lights |
| **Pivot** | The point it scales and turns about |

The shape's points stay in its own space: only its transform changes. A
light's size is its own parameter (a rect light's width, a sphere light's
radius): Scale scales the light on top of it.

The Viewer's handles move a shape through these parameters while nothing after
its operator has moved it. Otherwise the move goes into an
[Interactive Edit Session](primitives.md#interactive-edit-session).

## Merge

**Merge** joins any number of inputs, in order. Wiring its last input adds
another, so one is always free.

| Mode | Does |
|---|---|
| **Auto** | Goes by the first input: primitives stay primitives; a plain mesh or a clip is flattened |
| **Primitives** | Every input's primitives side by side, each keeping its path |
| **Flatten** | Everything as one plain mesh, as **Unpack** does |

When two inputs have a prim at the same path, the later input wins: its
primitive takes the first one's place. What it doesn't say comes from the
first, so a shape put at the path of a loaded prim keeps that prim's
material, and is written as a change to it.

## Instancing

Native instances and point instancers keep their instancing. A prototype's
geometry is held once, and each copy is only a placement.

![The forest: one pine and one stone prototype drawn at thousands of points](img/shapes-instancing.png)

| | Native instance | Point instancer |
|---|---|---|
| **In the scene** | One primitive per mesh, under the instance's path | A points primitive at the instancer's path, one point per copy, plus one primitive per prototype mesh |
| **Move every copy** | Transform the instances | Transform the instancer, or change its points |
| **Move one copy** | Transform that instance | Change that point (ICE, Transform through Prims Location) |
| **Edit the shape** | Edit Poly or a UV operator on one instance makes it a mesh of its own | Edit the prototype: every copy changes |

**A point instancer's points.** Its points carry the instancer's arrays as
Point attributes: `P` from `positions`, plus `orient`, `scale`, `protoIndex`
and `id`. Anything that changes them (an ICE graph, a Transform) moves the
copies. Select the instancer in the Scene Explorer to see one row per copy in
the Primitive Inspector's **Point** tab.

**Prototypes** are prims like any other: a material bound, a Set Attribute
value or an Edit Poly on a prototype changes every copy. A prototype inside a
native instance is read-only, as USD keeps it.

**Nested instancers** (grass tufts scattered by a field, each tuft its own
instancer of blades) are drawn through the outer one, up to four levels deep.

**In the Viewer**, a mesh with many copies is drawn in one go, in its
material's colour. One with 64 copies or fewer is drawn copy by copy with
its full material and textures.

## Draw modes

A prim can ask to be drawn as a box or as axes instead of its geometry:

| `model:drawMode` | Drawn as |
|---|---|
| `bounds`, `cards` | Its bounding box |
| `origin` | Axes at its origin |
| `default` | Its geometry |

It applies to everything below the prim, the nearest one deciding, and to
every copy of an instanced prim. Set it with Set Attribute
(`model:drawMode` and `model:applyDrawMode`) or an ICE Instancer's **Draw
Mode**. Right-click a Scene Explorer row to choose for the Viewer only,
without changing the scene.

## Limits

- Point instancers nested more than four deep are listed in Load USD's **Not
  read in full**.
- An instancer's `invisibleIds` are kept but not listed; `velocities` and
  `accelerations` are not read.
- Unpack and Merge in Flatten mode make a plain mesh with no path yet, so
  Write USD can't write it.
