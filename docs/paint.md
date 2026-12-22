# Paint

The **Paint Attribute** operator (Add menu, **Paint**) paints values on a
prim's points in the Viewer: a density for scattering, an ID for which
prototype grows where, a mask. Each channel is an ordinary point attribute,
so ICE reads it like any other and Write USD writes it as a primvar.

![Painting a density channel on the mountain, shown as a heat map](img/paint-overview.png)

## Quick start

1. Add a **Paint Attribute** after the mesh you want to paint.
2. Keep it selected, and click a channel in its **Channels** group.
3. Pick a brush tool, then paint in the Viewer with the left mouse button.
4. Read the channel in an ICE graph after it, with **Get Data**.

## Channels

Each channel is a point attribute on every prim painted.

| Kind | Holds | Shown in the Viewer as |
|---|---|---|
| **Float** | A value from 0 to 1: density, a mask, a weight | A heat map |
| **ID** | A whole number: a region, a variant, a prototype | Each ID in its own colour |

Click a channel's radio button to paint it; the Viewer shows the active one.
For an ID channel, type the names of IDs 1, 2, 3… in order. Its **Weight**
toggle (on by default) also paints a float channel, `<name>_weight`, raised
where an ID is painted and lowered where it's erased, so painting IDs alone can
also place instances.

## Resolution

**Mode** sets how finely the values are kept:

- **Points:** a value per point. What Paint Attribute has always done.
- **Mesh Colors:** a grid of samples on each polygon, finer than its points,
  with no UVs (Cem Yuksel's Mesh Colors). Each polygon's grid is sized from
  the polygon in the world: **Density** is samples per unit length, and
  **Max Level** the finest a polygon gets (level 5: 32 segments along each
  edge). Neighbouring polygons share their edges' samples, so there are no
  seams. On curves and points it is still a value per point.

Paint Attribute starts in Points; switch to Mesh Colors where you need the
detail. The brush then paints the samples, so a stroke can be finer than the
points. Changing Density or Max Level resamples what is painted. What was
painted per point is where Mesh Colors start. When the mesh comes in
remodelled (another Grid size, a few polygons changed), each sample reads the
paint where it is on the mesh that was painted, so nothing is lost; what was
painted stays as it was until you paint on the new mesh. The point attributes are made
in both modes (in Mesh Colors, the samples on the points). The Viewer draws
each painted polygon as its grid of samples, while painting too.

## Brush tools

The tools are square buttons in the Parameters and down the Viewer's left
side.

| Tool | Does |
|---|---|
| **Add** | Raises values towards 1 |
| **Subtract** | Lowers values towards 0 |
| **Set** | Moves values towards **Value** (an ID channel: to **ID**) |
| **Smooth** | Moves values towards their neighbours' average (floats only) |
| **Random** | A float towards a random value between **Min** and **Max**; an ID to one of the channel's at random. Each point keeps its pick for the stroke |
| **Flood** | Click a prim to fill all of it with **Value** (or **ID**) |
| **Erase** | Back to the channel's default |

| Parameter | Does |
|---|---|
| **Radius** | The brush's size, in scene units |
| **Strength** | How much one dab changes |
| **Mirror X** | Also paints the other side of the prim's own X = 0 |
| **Slope Limit** | Paints only where the surface is no steeper than this; 90° paints everywhere |

The brush settings belong to the Viewer, not to the graph.

## Keys

| Key | Does |
|---|---|
| **[** and **]** | Smaller and larger brush |
| **B** + left-drag | Resizes the brush |
| **Shift** while painting | Smooths (float channels) |
| **Q**, **W**, **E**, **R** | The selection tools, brush off |
| **B** | The brush again |

Each stroke is one undo step.

## Reading paint in ICE

Use **Get Data** on the channel's name, at each point or at a place on the
surface. The example **Paint: a meadow scattered in ICE**
(**File > Examples > Paint**) scatters grass, ferns and rocks:

| Operator | Does |
|---|---|
| **Terrain** | A Grid made into hills |
| **Paint** | `density` (Float) along a winding valley; `biome` (ID: 1 grass, 2 fern, 3 rock) |
| **Meadow** (ICE) | Scatters points weighted by `density`, picks each point's prototype from `biome`, and instances them |

![The meadow example: the biome channel and what it scatters](img/paint-meadow.png)

The ICE graph cooks again when a stroke ends, not during it, so painting
stays fast.

In Mesh Colors mode, what is read at a place on the surface comes from the
samples there, finer than the points: Get Data at a place (a float blended,
an ID from the nearest sample), Scatter on Surface's **Weight** (each place
kept by the value where it lands, not the average over its polygon) and the
attributes Add Points carries. Read at the points, a channel is its value
at each point, as in Points mode.

The example **Paint: a stone path in Mesh Colors** shows it: a low-poly
ground (12 by 12 polygons, each 2.5 across) with a path about a metre wide
painted in Mesh Colors, narrower than one polygon, stones down its middle
and flowers along its edges, scattered by the Path ICE graph. In Points mode
the same path would be whole polygons.

## Where the paint is kept

Paint is not stored in the graph file. Each Paint Attribute keeps its values
in an `.mcol` file in a `paint/` folder beside the graph, named by what it
holds, and written when the graph is saved. Files the graph no longer uses
are deleted after a save.

If the mesh's topology changes, the painted values are carried over to the
new mesh by closest point.

Write USD writes a channel as a primvar at the points, which every program
reads. In Mesh Colors mode it also writes, on the mesh, each polygon's level
and every sample (`xms:meshColors:<name>`), so the layer holds the full
detail itself.

## Limits

- In Points mode detail follows the mesh's density; Mesh Colors paint finer
  (see Resolution). See [Paint: the plan](dev/paint.md).
- No colour or direction channels yet.
- Not yet: layering over an attribute made upstream, placing instances by
  hand, tablet pressure.
