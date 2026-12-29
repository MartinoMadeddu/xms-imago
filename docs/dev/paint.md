# Paint: the plan

How painting is built and where it is going: Mesh Colors, layering, placing
by hand. For using the Paint Attribute operator as it is today, see
[Paint](../paint.md).

**Partly built.** The Paint Attribute operator in point mode, its brush and its file
are in Imago (0.5.3); Mesh Colors are being built (their data and reading,
step 1 below, are in). Written 10 November 2026 from Martino's brief;
updated 27 November 2026: environment work first (density and IDs for
scatters), one brush shared with [Groom](groom.md), and the environment
workflow below; updated 22 December 2026: Mesh Colors in detail, their data
on the geometry, resolution by density.

Mesh Colors are Cem Yuksel's work, with John Keyser and Donald H. House: see
[Credits](#credits) for the papers.

## What it is for

A Paint Attribute operator and its brush: values painted on geometry in the Viewer,
read by whatever samples the surface. Environment work, scatters, groom,
crowds and deformers read the same painted map at their own positions
(scatter points, curve roots, crowd agents): one map, several readers.

## Two ways to store it

- **Point mode:** one value per point, on any primitive with points (meshes,
  curves, point clouds). It is an ordinary point attribute: ICE reads it as
  any other, and Write USD writes it as a `vertex` primvar every program
  reads. On a mesh it is Mesh Colors at resolution 0, so it shares their
  file format.
- **Mesh Colors mode** (Yuksel, Keyser, House 2010): values per face in the
  face's own parameters, no UVs and no images. Samples sit on the corners,
  the edges and inside the faces; neighbouring faces share their corner and
  edge samples, so the map has no seams. Paint Attribute always starts in
  point mode; Mesh Colors is switched on where it is needed.

Mesh Colors fit Imago's surface places (`Loc`, what Closest Point on Surface
and Scatter on Surface give): both use barycentric coordinates on a triangle
and a bilinear patch on a quad. A painted value is read at a place the way an
attribute is today.

## Mesh Colors data

In `xms_geo::mesh_colors`.

- **Levels:** a face at level `r` has `R = 2^r` segments along each edge.
  Level 0 is its corners alone, point mode.
- **Resolution by density:** each face's level comes from its mean edge
  length in the world and a **Density** (samples per unit length), rounded
  up to a power of 2, up to a **Max Level** (7: 128 segments). Changing
  either resamples what was painted; nothing is repainted. Later, a brush
  smaller than the samples under it raises those faces' level as it paints.
- **Shared samples, no seams:** a corner's sample is the point's, shared by
  every face around it. An edge's samples are stored at the coarsest level
  of its faces; a finer face blends between them where it has more, so both
  read the same along the edge. The rest are the face's own.
- **The grids follow Imago's places** (a face and its Param UV): a triangle
  in barycentrics, `(i, j)` at `u = i/R, v = j/R`; a quad as an `R × R`
  bilinear grid; a face of five corners or more as one grid per edge, from
  the edge to the face's middle (one sample), `u` going round the face.
- **In memory:** a `Layout` (the levels, each edge's and face's offsets),
  shared by every channel at the same levels, and one flat buffer of values
  per channel: the points', then the edges', then the faces'.
- **On the geometry:** channels live on the `Geo`, by name, beside its
  attributes, so they go down the operators with it. Each also sets its
  values at the points as the point attribute of the same name, so whatever
  does not read Mesh Colors (the Viewer's colours, USD, older ICE reads)
  sees what it sees today. A channel whose topology no longer matches (an
  operator changed the faces) is no longer read.
- **Size:** 100,000 quads at level 4 are about 25 million samples, about
  100 MB per float channel: what Max Level is for.
- **Channels:**
  - float: density, weights, length;
  - colour;
  - int (ID): region masks, variants, agent types. Read at the nearest
    sample, never interpolated (between regions 3 and 7 is not region 5),
    and never smoothed;
  - direction (combing, flow): in the surface's local frame, so it follows
    a deformation. The frames are shared with the curve deformer.
- **For the groom:** curves grow from places on the skin, read the way
  Scatter's places are, so density, length, clumping and later direction
  painted in Mesh Colors reach the groom through the same read, and follow
  the skin when it deforms (the values are on the faces, not at positions).

## Reading it (ICE)

The face and its place come from the closest point on the triangle BVH; the
small triangle of samples holding the place gives the value, interpolated
from its three samples. ICE reads it as an attribute: at a place, or at a
point (the corner's sample).

## The brush

One brush, shared: Paint first, then the Interactive Interactive Groom's brushes and
the Scatter Session's, later sculpting. What it does (hit, falloff, symmetry,
strokes, undo, what it shows) is written once, so all of them are as fast.

- **Speed:** while a stroke is painted, only the painted values and their
  colours in the Viewer change, on the GPU; nothing below the Paint Attribute operator
  cooks. What reads the paint (a scatter, a groom) cooks when the stroke ends,
  or, as an option, at a few frames a second while it is painted.
- **Hit:** a ray against the triangle BVH.
- **Samples under it:** each sample's position in the world, made from its
  face's corners, in a k-d tree (`KdPointTree`), searched within the radius.
- **Operations:** add, subtract, set, smooth, random, flood, erase. Random
  paints a float towards a random value between Min and Max, or an ID at
  random among the channel's; each point keeps its pick for the stroke.
  Flood is a click: the prim under the brush filled.
- **Controls:** a falloff, mirror in X, a radius in the world, masking by
  the angle of the normal (Slope Limit). Mixing masks, weights and
  densities is ICE's job, not the brush's.
- **Keys:** `[` and `]` size the brush, B with a left drag too; Shift
  smooths while painting a float; Q, W, E, R pick the selection tools (the
  brush off), B the brush again. The brush's tools are square buttons in
  the Parameters and down the Viewer's left.
- **ID channels:** names typed in order, ID 1 first; a name added at the
  end is the next ID. **Weight** (on by default) paints the float channel
  `<name>_weight` along with the IDs: raised where an ID is painted,
  lowered where it is erased, so painting biomes alone can place instances.
- **Shown** in the Viewer as colours while painting, with the value under
  the cursor.
- **Undo:** each stroke's changes, kept in memory.

## The Paint Attribute operator

- Its result is the geometry with the attribute: an operator like any
  other, its output an override.
- **It keeps its own layer, not the result:** the values painted and how
  strongly each sample was painted. Over an attribute made upstream (an ICE
  base map: procedural base, painted correction), the two are blended when
  it cooks, so a change upstream still shows through. The strength is also
  what tells "painted 0" from "not painted" for set and erase.
- **Blend modes:** replace (by the strength), add, subtract, multiply, min,
  max.
- It keeps values, not the strokes that made them.

## Its file

One file per Paint Attribute operator, holding all its channels:

- **`.mcol`:** `XMSMCOL1`, then deflate (`flate2`, fast level): per prim,
  the topology hash, the points at rest (for carrying values over) and each
  channel's values. Point mode only for now; Mesh Colors will add the
  resolutions per face. `flate2` rather than `lz4_flex`, which is only
  pulled in by another crate, not one of Imago's own dependencies.
- **Named by its content:** a hash in the name, so the same paint is the
  same file, two machines never clash, and a file a farm render may be
  reading is never written over. The operator keeps the path it was given
  when it was made (`paint/<stem>.<hash>.mcol` beside the graph), so
  renaming the operator does not lose its file. After a save, the files of
  its operators' stems that the graph no longer names are deleted (another
  graph's stems are left alone).
- **Written** to a temporary file then renamed (never half written), when
  the graph is saved, not with every stroke: strokes go into memory.
- **The topology hash** is of the faces' counts and indices, not the
  points', which move when deformed or animated. When it does not match the
  mesh, the values are resampled to the new mesh from the stored positions
  at rest, through the closest point: never applied as they are.

## In USD

- **Point mode:** a `vertex` primvar, as any attribute Imago writes.
- **Mesh Colors:** the values at the points as an ordinary primvar, so
  another program has an approximation rather than nothing; and on the mesh
  itself, per channel, its polygons' levels and every sample
  (`xms:meshColors:<name>:levels`, `xms:meshColors:<name>`), plain
  attributes renderers leave alone, for Imago to read back.
- The graph file and the layers stay light: neither holds the painted
  values.

## Rendering it

What paint is mostly for (scatter density, groom, crowds) is read in Imago,
and only what it made reaches USD. A painted shading mask is baked for the
renderers at export (Ptex or a UV texture, by the renderer's definition):
renderers do not read `.mcol`.

## The Viewer

First, each painted face drawn split into its grid of samples, with colours
at its points: exact, simple, fast enough for an asset being painted. Mesh
Color Textures (Yuksel 2017) only if that proves slow: the colours packed in
a texture the GPU filters (4D texture coordinates, triangles in pairs, mip
levels down to point colours), in a float or half-float format, so the
border texel of a diagonal edge (`c3 = c1 + c2 − c0`) is stored as it is,
values never changed to fit 0 to 1.

## The environment workflow

No Scatter operator, by choice: scattering and instancing are an ICE
graph, as in the ICE instancing examples. A ground dressed with a meadow
reads: terrain, Paint, an ICE graph (the prototypes from a library on its
second input), its material. The example **Paint: a meadow scattered in
ICE** (File > Examples > Paint) is this:

- **Terrain:** a Grid made into hills by an ISL Snippet (noise).
- **Paint:** **density** (Float) along a winding valley; **biome** (ID: 1
  grass, 2 fern, 3 rock). The Viewer shows the active channel: a float as
  a heat map, an ID in its palette colours.
- **Meadow (ICE):** Scatter on Surface weighted by `density`; Get Data
  `biome` at each point's polygon and UV, less 1, into the Instancer's
  Proto Indices; Get Reference for the three prototypes; random
  orientation and scale; Instancer to `/scatter/meadow`. The meadow cooks
  again when a stroke ends.
- **Surface Masks** (later): slope, height, curvature, cavity, noise,
  distance to a curve, as ICE compounds; attributes a Paint Attribute channel can be
  laid over.
- **Placing by hand** (later, open): brushes to place, move, rotate, scale
  and delete instances, keeping its edits when the ICE graph upstream
  changes. Whether that is a session operator or something in ICE is still
  to decide. It needs stable instance IDs (from each instance's place on
  the ground, the same hard rule as the groom's curves).

## Order to do it in

1. **Done: the shared brush and Paint in point mode.** A float and an ID
   channel; add, subtract, set, smooth, flood and erase; falloff, mirror in
   X, masking by slope; the heat map and ID palette in the Viewer; the
   `.mcol` named by its content, written atomically when the graph is
   saved, earlier ones deleted; the channels as point attributes (primvars
   in USD); random; ID channels' companion weights.
2. **ICE reading it:** shown by the meadow example. Left: stable instance
   IDs, and compounds that make the meadow graph shorter to build.
3. **Layering** over an upstream attribute, with the blend modes, and the
   Surface Masks compounds.
4. **Placing by hand:** placing, moving and deleting instances by brush.
5. **Mesh Colors**, in small steps:
   1. **Done:** the data on the geometry, filled from point values, read at
      places (blended, or nearest for IDs), resampled to other levels.
   2. **Done:** Mode (Points, Mesh Colors), Density and Max Level on Paint
      Attribute; the levels chosen per face; the point attribute still made.
      Points is always the default.
   3. **Done:** the brush on samples: each sample where it is in the world,
      searched as points are (add, subtract, set, smooth, random, flood,
      erase, undo, as on points); the samples kept per channel with the
      levels they were painted at, resampled when the density changes, and
      saved in `.mcol` version 2. Left: finding the samples under the brush
      through the faces' BVH rather than a k-d tree of every sample, for
      very big meshes.
   4. **Done:** the Viewer: painted faces drawn as their grids, coloured
      from the samples, while a stroke is painted too. Left: making only the
      stroked faces' colours again and sending only them to the GPU (the
      grids themselves are kept).
   5. **Done:** `.mcol` version 3: the levels, samples and the polygons
      painted (versions 1 and 2 still read). A remodelled mesh reads each of
      its samples at the closest place on the mesh painted (points at rest
      and polygons); what was painted is kept until a stroke on the new
      mesh.
   6. **Done:** ICE reading the full detail at places: Get Data (on the
      graph's own primitive and on reference inputs: the groom's read of
      the skin), Scatter on Surface's Weight (candidates by each polygon's
      area and highest sample, each kept as its value is to that highest),
      Add Points.
   7. USD, written: on each mesh, per channel, its polygons' levels
      (`uniform uchar[] xms:meshColors:<name>:levels`) and every sample
      (`float[] xms:meshColors:<name>`), beside the point primvar renderers
      read. In the layer itself rather than a path to the `.mcol`: those are
      named by their content and the older ones deleted when the graph is
      saved, so a layer written earlier would lose its file. Left: Load USD
      reading them back.
6. **The other channels** (colour, direction), raising the level where the
   brush paints finer, **Mesh Color Textures** if needed, **baking** for the
   renderers, Rray reading `.mcol` itself.

## Left for later, or to find out

- **Distance along the surface** (geodesic), to stop paint crossing thin
  gaps: a project of its own. Masking by the normal's angle stops most of it.
- **Tablet pressure:** winit may not pass a pen's pressure on macOS; to
  check before it is promised.

## References

- Yuksel, Keyser, House. "Mesh Colors." ACM Transactions on Graphics 29(2),
  2010.
- Yuksel. "Mesh Color Textures." HPG 2017.
  <https://www.cemyuksel.com/research/meshcolors/mesh_color_textures.pdf>

## Credits

Mesh Colors, and the Mesh Color Textures this plan may use, are the work of
Cem Yuksel and his co-authors. Their papers, from [Mesh
Colors](https://www.cemyuksel.com/research/meshcolors/):

- Cem Yuksel, John Keyser, Donald H. House. [Mesh
  Colors](https://www.cemyuksel.com/research/meshcolors/meshcolors_tog.pdf).
  ACM Transactions on Graphics 29(2), 2010
  ([doi](http://doi.acm.org/10.1145/1731047.1731053)); first a [technical
  report](https://www.cemyuksel.com/research/meshcolors/meshcolors_techreport.pdf),
  Texas A&M University, 2008.
- Cem Yuksel. [Hardware Accelerated Mesh
  Colors](https://www.cemyuksel.com/research/meshcolors/hw_meshcolors_i3d2016_poster_abstract.pdf).
  I3D 2016, research poster.
- Cem Yuksel. [Mesh Colors with Hardware Texture
  Filtering](https://www.cemyuksel.com/research/meshcolors/hw_meshcolors_siggraph2016_talk.pdf).
  SIGGRAPH 2016 Talks.
- Cem Yuksel. [Mesh Color
  Textures](https://www.cemyuksel.com/research/meshcolors/mesh_color_textures.pdf).
  High-Performance Graphics 2017.
- Cem Yuksel, Sylvain Lefebvre, Marco Tarini. [Rethinking Texture
  Mapping](https://www.cemyuksel.com/research/meshcolors/Rethinking_Texture_Mapping_STAR.pdf).
  Computer Graphics Forum 38(2), Eurographics 2019.
- Agatha Mallett, Larry Seiler, Cem Yuksel. [Patch Textures: Hardware
  Implementation of Mesh
  Colors](https://www.cemyuksel.com/research/meshcolors/patchtextures_hpg2019.pdf).
  High-Performance Graphics 2019; and [Patch Textures: Hardware Support for
  Mesh
  Colors](https://www.cemyuksel.com/research/meshcolors/patchtextures_tvcg2020.pdf),
  IEEE TVCG 2020.
