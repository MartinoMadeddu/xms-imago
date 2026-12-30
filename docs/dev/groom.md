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

### Groom Brushes

The node first planned as Interactive Groom, renamed: curves styled by hand
in the Viewer, in layers of offsets kept by each curve's root (Comb,
Length, Cut, Smooth, Lift, Delete, Plant, Draw, Snake, Snake Comb). See
`core::groom_session` and the user docs. Saved graphs with
`InteractiveGroom` or `GroomSession` open as Groom Brushes.

### Interactive Groom (the container)

Agreed on 28/12/2026. One node, saved as `GroomStack`, shown as
"Interactive Groom": the XGen layer-stack way of working, kept procedural.

- **Its layers are real operators,** each a `NodeType` stored inside it
  (`core::groom_stack`), with the same parameters as on its own. They run
  top to bottom on what comes in; the node's Skin input goes to the layers
  that take one (Groom Brushes).
- **The layer list,** in its Parameters: each layer on or off, moved up or
  down, renamed, taken out; **Add Layer** offers the groom operators.
  Clicking a layer shows its own parameters below the list.
- **Sub-layers for second inputs (done):** an operator with a second
  input (Generate Curves' Guide Curves, Clump's Clump Curves) gets an icon
  on its line ("add guides layer", "add clump layer") that adds a sub-layer:
  a small stack of its own, starting with one Groom Brushes. A sub-layer
  belongs to one parent, so it can't be shared (accepted). Sub-layers run
  on the Skin input (or the node's first input) and are one level deep.
- **The panel** follows XGen's Interactive Groom Editor: toolbar (Add
  Layer; up, down, delete), the layers as a tree with an eye per line, the
  selected layer's parameters below.
- **Draw** is a tool in Groom Brushes, sharing Draw Curves' code (done); the
  Draw Curves node stays.
- **The selected layer's Viewer tools (done):** brushing, Draw and Plant
  work on the selected layer as on the node alone.
- **Weights (to come),** and Groom Brushes as a sculpt layer anywhere in the
  stack.
- **Explode (to come):** the layers made real nodes in the graph, wired as
  the stack ran them.
- **ICE grooming** (a Yeti-like node-based groom) is being thought about
  separately and is not part of this.

Order: Draw in Groom Brushes; the container running one chain with the
skin wired in; sub-layers; the selected layer's Viewer tools; weights;
Explode.

### Grooming as an ICE graph

Agreed on 29/12/2026. Grooming moves onto ICE, so users can build their
own groom tools and nodes with it.

- **One implementation, two faces.** Each groom operator's maths stays
  once in Rust (`core::groom_*`, on all cores) and is shown both as a scene
  operator and as a grey green ICE node (Generate Curves, Generate Spines,
  Groom Brushes, Clump, Scraggle, Frizz, Lift, Bend, Length, Collide,
  Groom Mask). Neither is a copy of the other.
- **Step 1, groom nodes in ICE (Object context):** each is an Execute,
  run in order by the Execution Ports on the curves the graph runs on, as
  Set Data is. Skin from a Get Reference; Guides and Spines as strands
  inputs; each numeric parameter a port that takes a wire (unwired: the
  panel's value). Ramps, Shape and the **Masking tab stay** on the node.
  Every groom node gets a **Blend** (0 to 1, wireable): how much of its
  change is kept (the old step 7's weights). Each step's result is kept
  between runs, as Interactive Groom (Layers) keeps its layers', so a
  late change runs only that step and those after.
- **Step 2, Interactive Groom on ICE (done; brushing done in step 3 of 30/12/2026: Groom Brushes a groom node; the Viewer finds what reaches the selected layer by a run stopped there, `ice::groom_input`, `groom_ice::stop_at`; strokes queued, `viewer::take_ice_sessions`, and written into the graph after the Viewer):** `NodeType::Ice { groom: true }`, an Object graph; `properties::groom_graph` the tree (lines from the root's ports and the chains into Guides and Spines; `on` on `IceGraphNodeType::Groom`, off passing the groom by; a side chain whose Strands is unwired starts from the groom as it is at its layer). the node holds an ICE graph
  (Object context). Its layer tree is a view: a line per Execute port in
  order, the eye on or off, up and down reorder the ports, sub-layers the
  nodes wired into second inputs (Spines (grown) included). Viewer tools
  follow the selected node. Old scenes convert on load.
- **Step 3, the Groom Session panel:** the same graph, in ICE's look
  (mockup: Imago groom session graph, second artboard).
- **Step 4, Explode, with a choice:** as one ICE operator (the same
  graph), or as scene operators (one node per step, sub-layers as their
  own chains into second inputs; wired values become an ICE operator
  before the node that reads them, writing an attribute). A test checks
  all three give the same curves.
- **Step 5, curve points in Face context:** ICE on curves in Face context
  reads and writes the curve's points as an ordered array, with intrinsics
  (root, root normal, position along, length), for per-curve tools written
  in ICE. Slower than the built-in operators (ICE interprets per curve);
  the built-in ones keep their speed.
- **Speed:** a groom node calls the same Rust as its scene operator; ICE's
  own cost in Object context is a few calls per prim.
- **The first Interactive Groom is kept** as **Interactive Groom
  (Layers)** (`NodeType::GroomStack`), out of the Add menu since
  30/12/2026; scenes with one still load. To convert on load, then remove.

Where it stands on 30/12/2026 (all done unless said):

- **One set of tools, two ways.** The scene groom operators stay in the
  Add menu, for Houdini users; Interactive Groom and ICE are the way the
  docs steer to. Both run the same Rust (`core::groom_*`).
- **Colours.** Groom operators, in the scene graph and in ICE, are grey
  green (`node_graph::ui::GROOM_COLOUR`, #7F9483); Interactive Groom too,
  with the light band of a node with a graph inside.
- **Interactive Groom's Parameters:** a toolbar of operator buttons by
  family (make, shape, utilities; `groom_graph::Family`), up, down and
  delete on a line of their own, the tree (drag to reorder, Delete to
  delete), Open ICE Groom Graph and Make Editable ICE Graph under it. No
  description or spare parameters. A new one starts with Generate Curves.
- **Sub-layers:** guides by Groom Brushes or Generate Curves (copying the
  layer's Density, Length, Length Map, Points); spines by Groom Brushes or
  Generate Spines. A side chain starts from what its first node needs
  (`groom_ice::chain_head`).
- **Curves brought in** through References: a shaping node with nothing
  before it takes Reference 1's curves; a Get Reference wired into a
  Strands, Guides or Spines socket brings the curves it reads
  (`groom_ice::reference_curves`). Left: replacing the original prim in
  place, and keeping attributes when several prims are joined.
- **Maps:** settings read per curve from an attribute at the root
  (`groom_mask::Maps`): Scraggle and Frizz Amount, Lift and Bend degrees,
  Length Multiplier, Clump Tightness and Stray Pull. A map button beside
  the slider (`Form::mapped`), the slider a multiplier when mapped, and
  Paint making a `Paint_<attribute>` Paint Attribute above (one per
  setting).
- **Viewer:** guides and spines of an ICE groom drawn; brushing in any ICE
  graph with groom nodes; Show > Curves off cooks grooms without their
  hair (`groom_ice::Light`), so combing guides and spines is quick.
- **ICE editor:** the dark bar (where, context in green, data type
  legend scaled to half the bar), Ctrl+L tidies (`ice::ui::tidy`), groom
  Strands wires pink.
- **Clump:** each hair keeps its side of the spine (its root offset
  carried along the spine's frames, closing by the Profile); strays turn
  with the three nearest clumps and, at Stray Pull 1, come almost onto
  their spine's tip. Variance 0 and Stray Pull 0.7 to start with. Spines
  only where the hair is (the roots' spacing plus Reach).
- **Left:** Explode (step 4), curve points in Face context (step 5),
  values wired in per curve, converting Interactive Groom (Layers) on
  load, Blend where a layer changes the point count.

### Clump spines and sub-clumps

Agreed on 29/12/2026.

- **Generate Spines** is Generate Curves' code with spine defaults
  (`groom::spines_preset`), the hair taking the guides' place. Clump grows
  its own spines with the same code (`groom_clump::spine_settings`), so
  Clump alone and Clump fed by an unmodified Generate Spines match
  (test `grown_spines_match_generate_spines`).
- **In Interactive Groom,** a Clump layer's sub-layers start with a fixed
  **Spines (grown)** line: Generate Spines on the hair coming into the
  layer, by the Clump's Count, Density and Seed. Eye on: the sub-layers
  modify the grown spines. Eye off: they start from the skin (hand-made
  spines).
- **Spine ids** come from their roots' places, as Generate Curves', so
  combing spines survives a change of Count.
- **Sub-clumps:** each level is a Clump, big first. Clump gets **ID
  Attribute** (default `clumpId`) and **Within** (the level above's id
  attribute): each hair joins only spines of its own parent clump, and
  Generate Spines (and Clump's own growing) gives every parent clump at
  least one spine. A Clump layer added below another in Interactive Groom
  defaults to the next level (`clumpId2` within `clumpId`, and so on).
  Lower levels' spines are drawn paler.

### Speed

Groom operators run per curve on all cores (`groom_fx::each_curve`, and
`each_curve_with` when a curve gives something back, as Clump's clump;
`grow_at` and `Guides::new` on rayon). A closure given to them must be
`Fn + Sync`: per-curve scratch (kd-tree query buffers) lives inside it or
in `map_init`.

Interactive Groom keeps each layer's output (`groom_stack::cache`, 24 at
most, most recent first). A layer's key chains what came into the stack
(`fingerprint`: prim paths, places, picks, the identity of their shared
geometry with its size and end points), the skin, and the serde of every
layer down to it, so a change runs only that layer and those below. The
node graph's cook cache hands on the same shared geometry while upstream
is unchanged, which is what makes the fingerprint hold.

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
