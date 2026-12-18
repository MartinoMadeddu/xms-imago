# MaterialX

The **MaterialX** operator (Add menu, **Materials**) holds a graph of MaterialX
nodes and puts out a material, as the [Material](materials.md#making-materials)
operator does. Wire it into a Material Binding to put it in the scene. Every
node of MaterialX 1.39 is built into Imago: nothing to install.

![A MaterialX graph: a standard_surface reading a wood texture, its inputs in Parameters](img/materialx-graph.png)

## Quick start

1. Add a **MaterialX** operator. A new one is an `open_pbr_surface` (OpenPBR,
   MaterialX's own surface, `standard_surface`'s successor) wired into a
   `surfacematerial`. `standard_surface` is still there, from the node menu.
2. Select it and press **↓** (or **Enter**) to go inside.
3. Select `open_pbr_surface1` and set its inputs in the Parameters pane.
4. Press **↑**, and wire the MaterialX operator's output into a **Material
   Binding**.

**File > Examples > Shading > MaterialX: four materials** has a gold
`standard_surface`, a red `open_pbr_surface`, a textured one and blue
OpenPBR glass.

## Working in the graph

| To | Do this |
|---|---|
| Add a node | **Tab** or right-click. Surface shaders, `surfacematerial` and image nodes come first, then every node by group, or type to search |
| Wire | Drag from an output to an input, or from an empty input to an output |
| Remove a wire | Click it and press **Delete**, or right-click it, or ✕ beside the input in Parameters |
| Cut wires | Hold **X** and drag a line across them |
| Delete a node | **Delete**: the nodes before and after it stay wired, where the types allow |
| Insert a node into a wire | **Shift**-drag it over the wire and let go |
| Take a node out of its wires | **Shift**-drag it away: the chain closes up |

**Types follow the wires.** A MaterialX node has a version for each set of
types: an `add` given a colour becomes a colour `add`, a colour plus a float
another. The node changes as you wire it. A wire no version takes is refused,
and the canvas says why; a wire left between types that no longer join is
drawn red.

**Colours.** Nodes are coloured by kind: shaders purple, textures blue,
procedurals orange, geometry teal, maths grey, the material dark grey. Ports
and wires are coloured by type, as everywhere in Imago (see [Data type
colours](node-graph.md#data-type-colours)).

**Parameters.** The selected node's inputs, grouped by the library's folders
(Base, Specular, Coat… for `open_pbr_surface`): sliders, colour swatches, file
fields with 📂. A connected input shows what it reads (`← image1`); ↺ puts an
input back to its default. Tick **Advanced** for the inputs MaterialX marks as
advanced.

## Ramps

A **`ramp`** (Procedural 2D) shows its keys as a ramp instead of its forty
inputs, as **Colour** (a gradient bar) or **Float** (a curve):

- Click the bar or curve to add a key, drag to move it, right-click to remove
  it.
- Under it: the interpolation (Linear, Smooth, Step), **Flip**, **Reset**, and
  a row per key.
- Two to ten keys, as MaterialX takes.

Arnold's **`ai_ramp_rgb`** and **`ai_ramp_float`** have the same ramp, with as
many keys as you like and Arnold's interpolations (Step, Linear, Cubic,
Monotone Cubic).

## Texture colour spaces

A texture's file has a **Colour Space** under it, for the renderer to convert
from:

| Choice | Means |
|---|---|
| **Auto** | The document's, else the renderer's rule: 8-bit files sRGB, float files linear |
| `srgb_texture` | sRGB: colour textures painted on screen |
| `acescg`, `lin_rec709`, `lin_displayp3` | Linear colour |
| `raw` | Data, not converted: roughness, normals, masks |

Every colour space of the [colour config](colour.md) is listed too.

## Renderers' shaders

Some shading MaterialX has no node for, such as a volume read from VDB grids.
For that, a renderer's own shaders are nodes too, under the renderer in the add
menu (**Arnold > Volume**). Only that renderer renders them.

- **Shipped:** Arnold's `ai_standard_volume`: density, scattering,
  transparency and emission, each read from a grid by name. Wire it into a
  `volumematerial` and bind it to a [Load VDB](usd.md#volumes).
- **From the SDK:** with **Load Shader Definitions from SDK** on (File >
  Settings > Renderers > Shaders, saved with the graph), every shader of
  Arnold's own MaterialX definitions is offered: about 140, named with the
  `ai_` prefix (`ai_standard_surface`). `XMS_RENDERER_SHADERS=1` turns it on
  for every graph.

A node whose definition isn't loaded (a graph made with the SDK's shaders,
opened without them) is kept with its values and wires, but can't be edited.

## MaterialX files

| To | Do this |
|---|---|
| Import a `.mtlx` | **File > Import > MaterialX…**: a MaterialX operator for each material in it |
| Replace a graph with a file's | **Load .mtlx…** in the operator's Parameters |
| Save a graph | **Save .mtlx…**: any MaterialX tool reads it |

Node graphs in a file are laid out flat, texture paths are made absolute from
the file's folder, included files are read, and colour spaces are kept. Every
example material of MaterialX 1.39 is read whole. Looks, material assignments
and nodes a file defines itself are not read.

## From a USD stage

Load USD reads a stage's materials as MaterialX graphs when their shaders are
MaterialX ones, UsdPreviewSurface ones, or Arnold shaders Imago has a node for.
In Load USD's Parameters:

| Button | Does |
|---|---|
| **→ MaterialX** (per material) | A MaterialX operator with its network, to edit |
| **→ MaterialX + Bind All** | One MaterialX operator per material, and a Material Binding binding them as the stage did |

Wired into a Material Binding whose library location is the material's parent
(`/root/Looks` for `/root/Looks/wood`), the copy takes the place of the
stage's material on every prim bound to it. A UsdPreviewSurface network comes
in as a `standard_surface` and `image` nodes.

## In USD and in renders

Write USD writes the material as a MaterialX shading network, which renderers
read directly. UsdPreviewSurface networks are written as plain USD, so every
USD tool reads them, and Arnold's shaders as Arnold's USD reader expects.

Before Arnold renders in Imago, every material's graph is checked: a network
that would crash Arnold (a missing definition, a loop, a wire between types
that don't join) isn't rendered, and the Viewer and Log say which material,
node and why. The operator's Parameters list the same problems.

## In the Viewer

The Viewer draws a material's colour, roughness, metalness, opacity and
emission, from `standard_surface`, `open_pbr_surface`, `UsdPreviewSurface` or
`gltf_pbr`. An input fed by a graph shows the first texture up that graph. Other
shaders show grey.

## Limits

- The Viewer shows the surface shader's values and the first texture behind
  each, not the whole graph (procedurals, maths, layers).
- The Viewer takes 8-bit textures as sRGB and float ones as linear, whatever
  their Colour Space.
- Node graph interfaces are laid out flat; no compounds in MaterialX graphs.
- A stage's material can't be edited in place: → MaterialX makes a copy.
- No copy and paste of nodes inside a graph yet.

How the library is built in and the USD network written is in [MaterialX:
notes](dev/materialx.md).
