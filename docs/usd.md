# USD in Imago

Every scene in Imago is USD. Load USD brings files in with their
composition resolved, operators change the prims, and Write USD writes what
changed as a layer over the original files. Nothing is baked: geometry stays
in its own space and each prim keeps what the file says about it.

![A USD stage loaded, its prims in the Scene Explorer and the Load USD Parameters](img/usd-load.png)

## Quick start

1. Choose **File > Import > USD...** and pick a `.usda`, `.usdc`, `.usdz` or
   `.abc` file. A **Load USD** operator reading it is added.
2. Open rows in the [Scene Explorer](scene-explorer.md) to draw prims as
   geometry instead of boxes.
3. Add operators after it to change the scene: Transform, Set Attribute,
   Edit Primitive, Material Binding.
4. Add a **Write USD**, set its path and press **Write** to save your changes
   as a layer. See [Writing USD](write-usd.md).

## The USD pages

| Page | Covers |
|---|---|
| [Gather Assets](gather.md) | A shot's caches, camera and assets from a folder pattern or a manifest, each referenced at its location, versions kept or latest |
| [Shapes and instancing](shapes-and-instancing.md) | Cube, Sphere, Grid, Merge, the Transform group, point instancers and native instances |
| [Editing primitives](primitives.md) | Set Attribute, Edit Primitive, the Interactive Edit Session, Reparent, Rename, Duplicate, attributes |
| [Collections and variants](collections-and-variants.md) | Named sets of prims, choosing and making variant sets |
| [Materials](materials.md) | Materials in the Viewer, the Material operator, Material Binding |
| [Cameras and lights](cameras-and-lights.md) | Cameras, the Light operator, light linking |
| [Writing USD](write-usd.md) | Write USD, Layer Break, the scene's axes, unit and rate |

## Loading a file

**Load USD** reads `.usda`, `.usdc`, `.usdz` and Alembic `.abc` files, with
sublayers, references, payloads, inherits, specializes and variants resolved.
What you see is what any USD viewer shows.

Its **Mode** says how the file comes into the scene:

| Mode | In Imago | Written by Write USD as |
|---|---|---|
| **Sublayer** | The whole stage, at the file's own paths | The file in the layer's `subLayers` |
| **Reference** | The file's default prim (or the one named in **Prim**), with everything below it, at the **Primitive Location** (`/root` by default) | A prim at that location with `prepend references` to the file |
| **Payload** | As Reference | `prepend payload`, so other programs can load it on demand |

To bring in many files at once, such as every cache of a shot, use
[Gather Assets](gather.md).

The prims above a Primitive Location are made as Xforms. Bindings and
prototypes inside a referenced prim follow it to its new paths.

**Stacking layers.** Load USDs in Sublayer mode wired straight into each other
form one layer stack: the lowest is the strongest. Use this for a model, then
its shaders, then overrides, composed as USD composes them. Anything else
wired in between is merged as separate prims instead.

**Population Mask** lists prim paths to read: only those prims, what is below
them and their parents are read, so a big stage loads faster. Empty reads
everything.

**The Parameters** show what the stage holds: prim and triangle counts, up
axis and unit, prims by type, materials and textures, cameras, lights and
skeletons, and a **Not read in full** list for anything not handled yet.

## Units and axes

Imago works in Y-up metres. A stage is read as authored by default, so a Z-up
stage in centimetres lies on its side, 100 times too big, and Load USD says
so. Turn on **Y-up metres** to correct its placement; the points stay as
authored. Layers Imago writes always place the stage correctly in the scene's
own axes and unit. See [Writing USD](write-usd.md#the-scenes-axes-unit-and-rate).

## Big stages

A stage loads in two passes, so Imago stays usable:

1. **Boxes first.** The hierarchy and a box per prim. The Viewer and Scene
   Explorer show the stage, and Transform, Prune and Set Attribute already work.
2. **The whole stage.** Meshes, primvars and materials, built on every core.
   Load USD says *Shown as boxes; reading the geometry…* until it's done.

**Render meshes are read when needed.** While the Scene Explorer's **render**
toggle is off (the default), render-purpose geometry stays as boxes and isn't
read, which skips most of a production set. Turning **render** on, rendering,
or writing USD reads them in the background.

**Payloads.** Load USD's **Payloads** is **Load All** (the default) or
**Load None**. An unloaded payload is drawn as its box and marked *unloaded* in
the Scene Explorer. Right-click a row to **Load Payload** or **Unload
Payload**; each choice is kept as a rule in the operator, saved with the
graph. This affects only what Imago reads: renders load every payload.

## Animation

The timeline plays the file's animation through the whole graph: transforms,
visibility, points, primvars, point instancers, cameras and lights. A stage at
another frame rate is read at the same second, as USD retimes it. Load USD
shows the stage's time range; **Use as Scene Range** makes it the scene's.

## Alembic

Alembic (`.abc`) files open as USD layers: load one directly, or sublayer or
reference it from a `.usda`. Meshes, subdivision surfaces, curves, points,
cameras, face sets, UVs, primvars, visibility and instances are read, with their
time samples. NURBS patches and lights are not read yet, and `.abc` files
can't be written.

## Volumes

**Load VDB** puts an OpenVDB file, or a numbered sequence, in the scene as a
USD `Volume`, with one field per grid. Imago reads each grid's name, type, voxel
size and bounds, not the voxels: the Viewer draws its box, and the renderer
reads the file. Shade it with a MaterialX `ai_standard_volume`; see
[MaterialX](materialx.md#renderers-shaders).

## Limits

- A layer offset on a reference, and several references on one prim, are not
  read.
- Where two stages have a prim at one path, Imago shows the stronger one only.
- Topology that changes over time, skeletal animation, skinning, blend shapes
  and value clips are not read yet.
- Per-face material subsets, creases and holes are kept in the file but not
  shown. NURBS surfaces and implicit shapes are not read.
- Volume prims inside a loaded stage render but are not drawn in the Viewer.
