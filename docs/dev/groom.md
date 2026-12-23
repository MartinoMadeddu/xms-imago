# Groom (plan)

**Being built,** on the `core/groom` branch, in the order below. Written 27
November 2026 from Martino's brief and the workshop that followed (two
mockups, XGen Interactive Groom, Softimage's Hair and ICE strands, Houdini's
groom); updated 23 December 2026: one Generate Curves operator in place of
Hair Generate and Plant Curves, the foundation first, the deformer left to
Martino.

## The aim

Procedural as Houdini, artist friendly and interactive as XGen. A groom is
built from a few chunky operators an artist reads at a glance, each opening
into more control when wanted: brushes where an artist wants their hands,
ICE where a TD wants the wiring.

## Curves are curves

There are no "guides" and no "hair": every groom is BasisCurves, and what a set
of curves does depends on the input it is wired into. Four hundred styled curves
wired into Generate Curves' Guide Curves input guide; the same curves wired into
a Clump effect are the clump centres; 200,000 generated curves can be brushed as
directly as 400. A brush works on any curves.

## The operators

| Operator | What it does | Built as |
|---|---|---|
| **Paint** | the maps on the skin: density, length, clump, masks ([Paint](paint.md)) | native operator, its own file |
| **Generate Curves** | grows curves on the skin from the painted density: shaped by guide curves when some are wired in, else along the normals or a painted direction | native operator (it makes curves) |
| **Interactive Interactive Groom** | plants curves and brushes them, in layers; owns its data | native operator (it keeps data) |
| **Groom Modify** | the procedural effects, in order, in one pass over the points | one operator holding an ICE graph of compounds |

A head reads: Skin, Paint, Generate Curves (the guides, grown along the
normals), Interactive Interactive Groom (style them), Generate Curves (the full
groom, guided by them), Groom Modify, Interactive Interactive Groom (touch-up),
Material. One
short column per region (scalp, brows, lashes, body), merged before the
material.

### Interactive Interactive Groom

As the Interactive Edit Session, interactive while used and procedural after.

- **Its curves:** planted by its own Plant brush (on the skin, by the
  painted density or freely), brought in on its input, or both.
- **Brushes,** on the shared brush of [Paint](paint.md): Comb, Length, Cut,
  Smooth, Lift (puff), Clump, Twist, Plant, Delete; radius, strength, a
  falloff curve, Mirror X, on the surface. They act on all curves, the
  selected ones, or those inside a painted mask.
- **Layers** of strokes, listed in its Parameters as the Interactive Edit
  Session's steps: each can be turned off, weighted, reordered and keyed.
  **Freeze** merges them into one; **Explode** makes each a Sculpt Layer
  operator in the graph.
- **A layer keeps offsets, not curves:** each curve's change relative to its
  root, in the skin's local frame at that root, by curve ID. A change
  upstream (more density, a repainted map, an animated skin) shows through,
  and the styling stays on the curves that remain.
- **Curves that are new** (added upstream) have no strokes. As an option,
  they take those of their nearest neighbours at rest, so raising the
  density does not leave unbrushed curves among brushed ones.
- **No effects stack inside it.** Procedural effects are Groom Modify's.
- **Its data** is a file beside the graph, as Paint's, so the graph stays
  light.

### Generate Curves

One operator for planting and for interpolating: what it does follows what
is wired in.

- **Inputs:** the skin (its main input, with its painted maps) and Guide
  Curves (any curves); more as they come (a part mask, an exclusion).
- **Guide Curves wired in:** each new curve takes its shape from the guides
  near its root (nearest N, weighted by distance, within a radius, across a
  part only where the mask allows).
- **Nothing wired in:** each curve grows straight from its root, along the
  skin's normal there, or a painted direction when one is chosen.
- **Parameters:** count, or a density with the painted map (Mesh Colors or
  points, read where each root lands); length and width by map; points per
  curve; seed.
- **On each curve:** its stable ID, its root's place on the skin (face and
  Param UV) and the frame there, for the brushes, the effects and the
  deformer.
- **Stable IDs (a hard rule):** each curve's ID comes from where its root sits
  on the skin, not its order. Changing the count keeps the IDs of the roots that
  stay; added roots get new ones; removed roots take their strokes with them.
  Without this, a touch-up Interactive Interactive Groom after it would put every
  stroke on the wrong curve.

### Groom Modify

One scene operator holding an ICE graph of effect compounds, run in one
pass over the points: 15 effects cost one copy of the groom, not 15.

- **For an artist:** its Parameters list the effects in order (on, mix,
  up, down, remove) and, below, each effect's promoted parameters. **+
  Effect** adds one of the shipped compounds; nothing needs wiring.
- **For a TD:** **Open ICE Graph** shows the compounds wired in order, to
  change or add to.
- **The shipped effects,** each an ICE compound with ramps and painted maps
  as inputs: Clump (by clump curves on an input, by size, a root-to-tip
  profile), Frizz, Cut, Length, Curl, Noise, Scraggle, Flyaways, Bend.

## Speed while brushing

The curves a brush touches, and a light preview of what is grown from them
(about one in ten), update with every dab; the rest updates when the stroke
ends. XGen grows every hair on the GPU while brushing; that is for later.
Nothing below the session re-cooks during a stroke.

## Animation

Curves are bound to rest places on the skin (a face and its Param UV) and
follow it as it deforms, with a frame along each curve so a twist or a lift
turns with the skin. The deformer is Martino's work (the "Hair deformed by
skin" examples do it today); the groom gives it the root places and frames
it needs.

## In USD and in renders

The groom goes to USD as BasisCurves with widths and the attributes the effects
leave (for shading: root and tip colour, a random per curve), and to Arnold as
curves. Interactive Interactive Grooms' and Paint's files stay beside the graph;
only what they made reaches USD.

## Before it starts

- **Done:** [Paint](paint.md) with its shared brush, and Mesh Colors read at
  any place on the skin (also through a reference input): the read at a
  curve's root.
- **Done:** each point's nearest curve and a place along it, curves measured
  as drawn.
- **Done:** roots on the skin that keep their key, the skin's frame at a
  root, frames along a curve from it (`xms_geo::roots`;
  `intrinsic:frameNormal` and `intrinsic:frameBitangent` in ICE), and what a
  curve keeps of its root (`rootPolygon`, `rootIndex`, `rootParamUV`, `id`,
  `rootNormal`, `rootTangent`).
- **Not yet:** neighbours along a curve; a brush on curves.
- **Later:** ICE that makes curves (Add Points makes points): then Generate
  Curves can be a compound too, and TDs can write their own generators.

## Order to do it in

Each step is several small patches.

0. **Done:** **Foundation:** each curve's root place on the skin (face and Param UV)
   and a stable ID from it: the face and the root's place in that face's own
   sequence of candidates, so raising the density adds IDs and keeps those
   there (as Scatter on Surface does with Mesh Colors). A frame at each root
   from the skin, and a parallel-transport frame along each curve, in
   `xms-geo`. Both readable in ICE.
1. **Done:** **Generate Curves, planting:** nothing wired into Guide Curves:
   curves grown from the painted density along the normals; length by map,
   width, points per curve, seed; IDs, root places and frames on each curve.
   Left: a painted direction, width by map.
2. **Done:** **Generate Curves, guided:** guide curves wired in, each shape
   taken in the skin's frame at its root and blended (nearest N, by the
   inverse of distance squared, within a radius), rebuilt in each new curve's
   root frame; Length a multiplier then. Left: a part mask.
3. **Started:** **Interactive Interactive Groom:** the brush on curves (Comb,
   Length, Cut, Smooth, Lift, Delete; `core::groom_session`,
   `viewer/groom.rs`), layers of offsets by key with Freeze. Left: Plant,
   Explode, its file beside the graph (kept in the node for now), only the
   curves in front, then Clump and Twist, and new curves taking their
   neighbours' strokes (the touch-up case).
4. **Groom Modify** and the first effects: Clump, Frizz, Cut, Length, Noise;
   then more.
5. **Speed:** a light preview while brushing, a GPU preview if needed.

The deformer on an animated skin is Martino's, alongside.

## Left out for now

- **Simulation.**
- **Cards and feathers** from the same tools.
- **An effects stack inside the Interactive Interactive Groom:** Groom Modify is
  where effects go.

## References

- Autodesk, Maya: XGen Interactive Grooming (brushes, sculpt layers,
  modifier stacks).
- Autodesk, Softimage 2014: Hair (guide and render hairs, styling
  operators, freezing the stack); ICE strands and Melena (hair as ICE
  compounds).
- SideFX, Houdini: Guide Groom, Hair Generate, Guide Process, Guide Deform.
