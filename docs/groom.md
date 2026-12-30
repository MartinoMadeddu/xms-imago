# Groom

Hair, fur and grass as curves grown on a skin. Being built: see
[Groom: the plan](dev/groom.md).

There is one set of groom tools, used two ways that run the same code:

- **Interactive Groom** (the way to start): the groom as layers in one
  node, built from a toolbar, its graph an ICE graph you can open. See
  [Interactive Groom](#interactive-groom).
- **The groom operators** in the scene graph, one node each, wired as in
  Houdini: Draw Curves, Generate Curves, Generate Spines, Groom Brushes,
  Clump, Scraggle, Frizz, Lift, Bend, Length, Collide and Groom Mask. The
  same operators are ICE nodes too (see [Grooming in ICE](#grooming-in-ice)).

Settings such as Clump's Tightness can be painted per curve: see
[Maps](#maps-settings-painted-per-curve).

The example **Groom: Hair on the pig's head** uses both. Head loads the
pig's head at rest and Scalp has a density painted on its crown already.
Guides loads the 314 guide curves of a Houdini groom, and Style_Guides, a
Groom Brushes, styles them. Hair, a Generate Curves, grows about 20,000
curves where the density allows, shaped by the styled guides. Touch_Up, a
second Groom Brushes node, brushes the hair itself.

## Generate Curves

Grows curves on each skin coming in on its **Skin** input: the meshes its
Prims Location tab picks, or every mesh. Each skin's curves are a
BasisCurves prim at **Primitive Location** (a name alone puts them beside the
skin: `hair` on `/head/scalp` is `/head/hair`), placed as the skin is.

| Setting | Is |
|---|---|
| **Primitive Location** | Where each skin's curves go, numbered when taken |
| **Count** | About how many curves on each skin, spread by area |
| **Density** | A float attribute on the skin, 0 to 1: how many grow where. Painted in Mesh Colors, it is read where each root lands. Empty: evenly |
| **Length** | Each curve's length, in the scene's units |
| **Length Map** | A float attribute on the skin scaling the length where each curve grows |
| **Points** | Points along each curve, its root first |
| **Seed** | Which roots: the same seed, the same roots |

Its **Look** tab is how the curves render: **Width**, each curve's width at
its root, and **Width Profile**, a ramp of it along the curve, root to tip,
by default thinning to the tip. The curves also record the skin they grew
on (`groomSkin`), for what reads the skin at their roots.

The count is about Count, not exactly: more curves, or a repainted density,
keep the curves already there, at their places and with their numbers, so
what is done to them later (brushing, effects) stays on them.

With nothing on **Guide Curves**, the second input, the curves grow straight
along the skin's normals. With curves wired in there (the guides: another
Generate Curves', an Alembic groom, any curves), each new curve takes the
shape of the **Guides** nearest its root, within **Radius** (0: any
distance), blended by distance. Each guide is turned the least that takes
the skin's normal at its root to the normal at the new curve's root, so
hair turns with the head and keeps the guides' flow, whatever way the
skin's polygons happen to run. The blend fades each guide out smoothly
before the next guide takes over, so curves don't jump where the nearest
guides change, and each segment keeps the guides' length, so guides that
point apart don't blend into short curves. **Length** is then a
multiplier of the guides' lengths (1: as the guides), and the Length Map
still scales it. A curve with no guide within Radius grows along the normal.

| Setting | Is |
|---|---|
| **Guides** | How many of the nearest guides each curve blends (3) |
| **Radius** | Only guides whose roots are this close; 0: any |

Each curve keeps its root, per curve (face context): `rootPolygon` and
`rootIndex` (the polygon of the skin it grows from and its number there:
together, the curve's key), `rootParamUV` (its place on that polygon), `id`
(a number for seeds), `rootNormal` and `rootTangent` (the skin's frame
there). Along each curve, ICE reads `intrinsic:frameNormal` and
`intrinsic:frameBitangent`: a frame from the root's normal that does not spin
about the curve.

## Draw Curves

Curves drawn by hand on a skin: quick flow curves to guide Generate Curves.
Wire the skin in, select the node and drag over the skin in the Viewer
(**B** turns the tool on, **Q**, **W**, **E** or **R** off). Each stroke is
a curve, its root where the drag began, its tip where it ended, along the
skin under it.

| Setting | Is |
|---|---|
| **Primitive Location** | Where the curves go: a name beside the skin (`guides`), or a path |
| **Lift** | Degrees each curve is turned up off the skin, rigidly about its root, its length kept: 0 lying on it, 90 upright (5 to start) |
| **Points** | Points along each curve, evenly spaced, the root first |
| **Width** | Their width |

Its **Masking** tab scales each curve's lift by the mask at its root (a
map painted on the skin, a noise, a random share). Its **Prims Location**
tab picks the skins it draws on (all meshes coming in
when it picks none). **Undo Last** and **Clear** take curves away; each stroke is also a step of
the history. A stroke is kept as places on the skin, not positions, so the
curves follow the skin if it is remodelled in place or deforms. They carry
their roots' places and frames: wire the node into Generate Curves' Guide
Curves, or into a Groom Brushes node to style them further.

## Interactive Groom

Interactive Groom builds a groom as layers, on the skin wired into it, and
keeps them as an ICE graph inside it: each layer is a groom node, the
layers' order the Execution Ports'. The node is locked, as an ISnippet is:
double-click opens its Parameters, not its graph. A new one starts with a
Generate Curves layer. In the Node Graph it is grey green, as the groom
operators are, with the light band of a node with a graph inside.

Its Parameters show the layers as a tree, and editing the tree edits the
graph:

- **The toolbar** above the tree has a button per groom operator, each
  adding it after the selected layer (or at the bottom) and wiring it in,
  coloured by what it does: grey green for those that make curves
  (Generate Curves, Groom Brushes), blue grey for those that shape them
  (Clump, Scraggle, Frizz, Lift, Bend, Length), sand for utilities
  (Collide, Groom Mask). Hover one for its name. Up, down and delete are
  on a line of their own under it, past a rule, at the right. The
  Parameters carry no description or spare parameters: the layers are the
  node.
- The **eye** turns a layer off: the groom passes by it.
- The **arrows** reorder the layers, or **drag a layer** up or down the
  tree (a line marks where it goes); the **bin**, or **Delete** with the
  pointer over the tree, deletes the selected one (with its sub-layers).
- **Click a layer** to select its node (in the graph too): its inputs
  (Blend: how much of its change is kept) and its parameters show below
  the tree. Some of its settings can be painted per curve: see
  [Maps](#maps-settings-painted-per-curve).
- **Sub-layers.** Generate Curves' line has a **guides** button, a choice
  of two, each feeding its Guides: **Groom Brushes**, empty (select it and
  Plant or Draw guides on the skin in the Viewer), or **Generate Curves**,
  50 guides grown where the layer's Density lets hair grow, its Length,
  Length Map and Points copied over. Clump's **clump** button offers the
  same two for its Spines: **Groom Brushes**, empty, to draw spines by
  hand, or **Generate Spines**, the spines this Clump would grow. Select a
  sub-layer and a toolbar button adds a node after it in that chain (a
  Lift, a Scraggle), so guides and spines are shaped before they are used.
  A chain starts from what its first node needs: Generate Spines from the
  groom as it is at its layer, Groom Brushes or a guides Generate Curves
  from nothing; the nodes after work on what it made.
- Lines that aren't groom nodes (a Set Data wired into the ports in the
  graph) show in italics.

Under the tree:

- **Open ICE Groom Graph** opens its graph in the ICE editor in a window of
  its own, as a double-click opens a Parameters window: one per
  Interactive Groom, as many as wanted, each pinned to its groom. Edit the
  graph there: the layers follow. Its dark bar names the groom, its
  context (Object, in green) and the colours of the data types, the
  strands (an array of curves) pink; Ctrl+L tidies the graph, as adding or
  deleting a layer does too.
- **Make Editable ICE Graph** copies its groom into an ordinary ICE
  operator beside it, wired as it is and displayed, double-click going
  inside. The Interactive Groom stays as it was.

And around it:

- **The Interactive Session pane** (Window menu) shows its graph docked:
  the graph of the Interactive Groom selected, else the one displayed. Open
  as many as wanted; pin one to a groom as any pane.
- **Brushing.** Add a **Groom Brushes** layer (or select a guides or
  spines sub-layer that is one) and, with the Interactive Groom selected,
  the Viewer's brushes work on it as on a Groom Brushes node: Comb, Length,
  Cut, Plant, Draw, Snake and the rest, on the curves reaching that layer.
  Its strokes are kept in the layer, in the Interactive Groom's graph.
- **Quick combing.** With **Show > Curves** off in the Viewer, the Viewer
  cooks Interactive Grooms (and ICE graphs with groom nodes) with their
  groom left out: combing or planting guides and spines runs only the
  groom up to their layer, as the guides and spines drawn need. Turn
  Curves back on and the whole groom is worked out once, with every
  change. Renders and exports always cook the whole groom.
- **Curves brought in:** wire curves you already have into its
  **Reference 1** and start with a shaping layer (Clump, Scraggle…) in
  place of Generate Curves: see [Grooming in ICE](#grooming-in-ice).

Anything done in the graph shows in the tree, and the other way round.

A Clump whose spines come from a clump sub-layer (or, as a scene operator,
from its Clump Curves input) has its **Count** and **Density** greyed, with
a note: they don't count then, the sub-layer's Generate Spines sets them.
A Generate Curves the other way round: with no guides coming in (no guides
sub-layer, nothing in Guide Curves) its **Guides** and **Radius** are
greyed, as they work only with guides; with guides, a note says where they
come from and that Length scales theirs.

Not yet: Explode.

## Grooming in ICE

The groom operators are ICE nodes too, in the **Groom** category of an ICE
graph's node list (grey green, as groom nodes in the scene graph). Each is an
Execute: wire it into the Execution Ports, set to **Object**, in an ICE
operator on the skin.

- **Generate Curves** grows the groom's curves on the skin, with all the
  scene operator's parameters. The groom nodes after it work on those
  curves: Clump, Scraggle, Frizz, Lift, Bend, Length, Collide, Groom Mask,
  each with the scene operator's parameters and Masking tab, run by the
  same code (as fast).
- The Execute ports run top to bottom, so their order is the groom's.
  Ordinary ICE ports between them (a Set Data on the skin, say) run where
  they sit.
- At the end the curves are a prim of their own beside the skin, at
  Generate Curves' **Primitive Location**, as Add Points' points are.
- **Wireable inputs:** every groom node has **Blend**, how much of its
  change is kept (0: none, 1: all). Generate Curves' **Length** and Clump's
  **Tightness** take a wire too, multiplying the node's own: a Random Value
  or a noise there gives a different groom per object. Unwired they are 1,
  so the panels show only the node's own setting. A value wired in is one
  for the whole groom for now; for values per curve, use
  [Maps](#maps-settings-painted-per-curve).
- **Curves brought in:** the groom can start from curves you already have
  (imported, drawn, made by other operators) rather than Generate Curves.
  Wire them into the Interactive Groom's **Reference 1**: a groom node with
  nothing before it (Clump, Scraggle, Groom Brushes after something…) works
  on Reference 1's curves. In the ICE graph, a **Get Reference** wired into
  a groom node's Strands (or Guides, Spines) brings the curves of the
  reference and paths it reads, as wanted: guides or spines of your own.
  Several curves prims are joined (their points and curves; their other
  attributes dropped), and the result goes at the first one's path,
  numbered if that path is taken.
- **Side chains:** a chain feeding Guides or Spines starts from what its
  first node needs: Generate Spines from the groom as it is there, Groom
  Brushes or a guides Generate Curves from nothing. Nodes after the first
  (a Groom Brushes after Generate Spines, to comb or plant more) work on
  what it made.
- Each step's curves are kept between runs, so a change late in the graph
  runs only the steps after it.

**Guides and spines between groom nodes.** Every groom node also has a
**Strands** output: the curves it makes, for another groom node. Generate
Curves' **Guides** and Clump's **Spines** take one, and so does every groom
node's own **Strands** input: wired there, its Strands output works on
those curves (wired into the Execution Ports it works on the groom
instead). So a second Generate Curves with a low count, through a Lift
and a Scraggle, into the main Generate Curves' Guides gives it guides you
shape procedurally; and **Generate Spines** (the hair wired into its
Strands) through a Scraggle into a Clump's Spines gives it spines you
change before it clumps:

```
Generate Curves (20) ─► Lift ─► Generate Curves (75 000).Guides
Generate Curves.Strands ─► Generate Spines ─► Scraggle ─► Clump.Spines
```

Brushing works in an ICE graph made editable too: select a Groom Brushes
node in it and brush in the Viewer, as on a layer. The Viewer draws an
Interactive Groom's (or such a graph's) guides (yellow, what reaches a
Generate Curves node's Guides) and spines (blue, green, purple by level:
those wired into a Clump node's Spines, or those it grows), for each node
whose Show Guides or Show Spines is on, while the groom is displayed.

Not yet: values wired in per curve (maps read them per curve from
attributes meanwhile).

## Interactive Groom (Layers)

Interactive Groom (Layers) is no longer in the Add menu; scenes that have
one still load and run it. The first Interactive Groom, it holds groom
operators as a stack of layers in one node,
run top to bottom on what comes in. Wire a scene with the skin into its
first input (and the skin alone into **Skin**, for Groom Brushes layers),
then build the groom in its Parameters. They look like XGen's Interactive
Groom Editor: a toolbar, the layers as a tree, and the selected layer's
parameters below.

- **Add Layer** adds Generate Curves, Groom Brushes, Clump, Scraggle, Frizz,
  Lift, Bend, Length, Collide or Groom Mask after the selected layer (or at the bottom).
- The **arrows** and **bin** on the right of the toolbar move the selected
  layer up or down, or delete it.
- The **eye** on each line shows or hides the layer: hidden layers are
  skipped.
- **Click a layer** to select it: its own parameters show below the tree,
  the same as on the operator alone. Its name can be changed there.

**Sub-layers.** Generate Curves and Clump take curves on a second input
(guides, clump spines). Their line has a **guides** or **clump** button
that adds a sub-layer, a Groom Brushes, shown indented under the layer.
The sub-layers run on the skin (the Skin input, or the node's first input
without one) and their curves go to the layer's second input. Add any
operator among them by selecting a sub-layer first: a sparse Generate
Curves under Clump, say, gives it its spines.

A Clump layer's sub-layers always start with a **Spines (grown)** line:
the spines the Clump grows itself, by its own Count, Density and Seed. The
sub-layers below it work on those spines, so a Lift there lifts the
clumps and a Groom Brushes combs them. Turn its eye off to start the
sub-layers from the skin instead, for spines planted or drawn by hand. The arrow on the layer's
line folds them away. With no sub-layers, or none shown, Clump grows its
own spines and Generate Curves grows straight curves.

A typical stack: Generate Curves, Clump (with a sparse Generate Curves
clump layer), Scraggle, Length.

**Brushing a layer.** Select a Groom Brushes layer (or sub-layer) with the
Interactive Groom node selected, and the Viewer's brushes work on it as on
a Groom Brushes node: comb, plant, draw, snake and the rest, on the curves
the layers above it make. In a guides or clump sub-layer, Plant and Draw
make the guides or spines by hand. Like the operator nodes, a Generate
Curves layer draws its guides (yellow) and a Clump layer its spines
(blue, green or purple by level) while their Show Guides or Show Spines is on.

The tree has room for five lines; clicking its empty part selects no
layer, so Add Layer adds at the bottom of the stack.

Not yet: layer weights, and Explode.

## Groom Brushes

Curves styled by hand. Wire curves in (a Generate Curves, say), select the
node, and drag over the curves in the Viewer. The brush is a circle on the
screen; it reaches the curves behind as well as those in front. As Paint's:
**B** turns the brush on (it is on when the node is selected), **Q**, **W**,
**E** or **R** off; **B** held and a drag left or right sizes it; **[** and
**]** make it smaller or larger.

| Tool | Does |
|---|---|
| **Comb** | Pulls the points along the drag, more towards the tips; each segment keeps its length |
| **Length** | Longer dragging right, shorter dragging left |
| **Cut** | Shorter, however you drag |
| **Smooth** | Evens out kinks |
| **Lift** | Up along the root's normal dragging up, down dragging down |
| **Delete** | Takes the curves out |
| **Plant** | A click on the skin plants a curve there |
| **Draw** | A drag on the skin draws a curve there, root to tip |
| **Snake Comb** | Snake on every curve in the brush, less towards its edge |
| **Snake** | Grabs one curve by the point nearest the pointer and moves it, as a snake under water |

Strength is how much each dab does.

**Snake** moves one curve at a time. Its cursor is a small ring, not the
brush's; the point it would grab (the nearest within about 40 pixels) is
lit with its curve before you press. That point is grabbed and follows the
pointer, a little behind, so the curve moves as if under water. Its root
stays and every segment keeps its length. Pushed towards the skin it coils
along its own path; pulled away it straightens, even past its length. The
points past the grabbed one trail after it. Strength is how closely it
follows.

**Snake Comb** is Snake on every curve in the brush: each one with a point
inside the ring is grabbed by its point nearest the pointer, lit, and moves
with the drag as Snake's does; those towards the ring's edge move less.

**Plant** plants a curve where you click on a mesh coming in: on the first
input, or on the second, **Skin**, for a skin alone (the example wires the
head in there). Wire in just a scene with a mesh to plant curves by hand:
with no curves coming in, the node makes a curves prim of its own beside the
skin (`curves`, placed as the skin is). With curves coming in, a planted
curve joins those whose roots are nearest and takes what its nearest curve
carries (widths, say).

| Setting | Is |
|---|---|
| **Plant Shape** | Normal: straight along the skin's normal. Blend: the blended shape and length of the 3 curves nearest, turned to the skin at its root, as Generate Curves does with guides |
| **Plant Length** | How long a curve planted along the normal is |
| **Plant Points** | Its points, the root first |

**Draw** draws a curve on the skin as Draw Curves does: press where its
root goes and drag to its tip, the stroke shown as you go. Let go and the
curve is laid along the stroke, **Draw Points** points evenly along it,
lifted off the skin by **Draw Lift** (degrees, turned rigidly about the
root; it applies to the curves drawn next, not to those drawn before), and
drawn again across the skin by **Mirror** (X by default, in the skin's
space; Off for one), each kept as a planted curve is: on the active layer, joining the
curves rooted nearest it, or a curves prim of the node's own beside the
skin when none come in. Unlike Draw Curves, which keeps its strokes as
places on the skin, Draw keeps the curve where it was drawn.

A planted or drawn curve is the layer's: it goes when the layer is off or cleared,
and takes strokes as any other curve. It is kept where it was planted: a
skin that moves later does not carry it yet.

What you brush is kept in **layers**, not as curves: per curve, how each
point moved, in the frame at its root, by its key (`rootPolygon` and
`rootIndex`). So more curves, a repainted density or a moving skin upstream
keep the styling on the curves that are still there. Curves without those
keys are known by their number. Strokes go to the active layer; each layer
can be turned off or weighted (0 to 2). **Add Layer** makes a new one,
active; **Clear** empties the active one; **Freeze** makes the layers that
are on one layer doing the same. Each stroke is one step of the history.

## Scraggle

Broad, smooth noise that breaks up the flow and too-perfect clumps: each
point moves by a 3D noise of where it is. **Amount** is how far at most,
**Frequency** the noise's waves per unit of the scene (low for broad bends,
high for kinks). **Correlation** 1 bends neighbouring curves together; 0
gives each its own. **Profile** is a ramp of Amount along each curve, the
root at its left and the tip at its right (by default none at the root, all
at the tip); the root itself never moves. **Preserve
Length** keeps each segment's length, so curves bend and do not stretch.

## Length

Curves made longer or shorter, their roots kept, and their number of points.

| Setting | Is |
|---|---|
| **Mode** | **Scale**: the whole curve scaled about its root, its curls growing with it. **Trim/Extend**: the tip cut back, or carried on along its last direction, the shape kept |
| **Multiplier** | Every curve's length times this |
| **Min**, **Max** | Each curve's own multiplier is picked between these (by its `id`) |
| **Variance** | 0: every curve times Multiplier; 1: each times its own between Min and Max; between, part way |

Its **Masking** tab scales each curve's change by the mask at its root.

## Bend

Curves curled smoothly towards the skin, as hair bends under its weight:
each segment is turned towards the skin a little more than the one
before, in the plane of itself and the skin's normal, and stops if it
points straight at the skin. As each segment turns in its own plane,
hairs side by side (a clump's, a curl's) bend alike, without twisting. Lift turns a whole curve rigidly; Bend curls it.

| Parameter | What it does |
|---|---|
| **Bend** | Degrees the tip turns in all: positive towards the skin, negative away |
| **Profile** | How much of the bend is done by each place along the curve, root left, tip right. The straight ramp bends evenly; keep it low then rising to bend only the ends |
| **Variance**, **Seed** | Each curve's bend varied at random |

Lengths are kept. A strong bend can take hair into the skin: put Collide
after it. It has a Masking tab, and is an Interactive Groom layer too.

## Lift

Curves turned rigidly about their roots, their lengths and shapes kept:
**Lift**, in degrees, towards the skin's normal at each root (stopping
upright) or, negative, towards the skin (stopping flat). How far a curve
leans is read from its root to its tip. The normal is the curve's
`rootNormal` (grown and drawn curves have it); up when it has none. Its
**Masking** tab scales each curve's lift by the mask at its root.

## Frizz

Fine, fast jitter along each curve, square to it: frizz, static, broken
ends. **Amount** is how far at most, **Frequency** its waves per unit of a
curve's length (a curve needs points enough to show them). **Profile** as
Scraggle's.
**Frizzy** is the share of curves frizzed: 1 all of them, 0.1 one in ten
for flyaways. Each curve's frizz is its own, by its `id`, and stays with it.

## Sub-clumps

Hair usually clumps at two or three sizes: big clumps, smaller clumps
within them, and smaller still. Each level is a Clump, big first:

```
Generate Curves → Clump (big) → Clump (medium) → Clump (small) → …
```

Each smaller level's spines grow from hair already pulled into the bigger
clumps, so they follow them. To keep each sub-clump inside its clump (one
straddling two blurs the gap between them, which is what makes clumping
read), set on the smaller Clump:

- **ID Attribute**: where its clump numbers go: `clumpId2` (the big level
  keeps `clumpId`), `clumpId3` for a third.
- **Within**: the level above's ID Attribute (`clumpId`). Each hair then
  joins only spines in its own big clump, and grown spines give every big
  clump at least one sub-clump. A hair in a big clump with no spine of its
  own is left alone.

In Interactive Groom, a Clump layer added below other Clump layers sets
this up itself: the second gets `clumpId2` within `clumpId`, the third
`clumpId3` within `clumpId2`. Spines are drawn by level: big clumps
blue, the second level green at half width, the third purple at half
width, so the levels read apart.

Generate Spines has **Within** too, for spines you make yourself. Display
Attribute colours every `clumpId…` level at random per clump.

## Collide

Hair kept out of its skin, as Houdini's push by VDB. Collide makes a grid
of distances to the skin (inside negative, outside positive) once and
keeps it while the skin is unchanged; each hair point closer than
**Offset**, or inside, is pushed out the way away from the skin. The root
stays.

| Parameter | What it does |
|---|---|
| **Offset** | How far off the skin hair must stay |
| **Follow** | How much of a point's push the rest of the hair takes on: 0 moves only that point, 1 moves all beyond it, so the hair bends over the skin rather than kinking |
| **Resolution** | The grid's cells along the skin's longest side: more follows the skin closer and takes longer to make (once per skin) |
| **Preserve Length** | Each hair brought back to its length after |

The skin is found as Clump finds it (`groomSkin`, else the mesh beside the
curves). Put it late, after Clump and Scraggle, to bring back hair they
pulled under the skin. It has a Masking tab, and is an Interactive Groom
layer too.

## Generate Spines

Clump spines grown from the hair: Generate Curves set for spines, the hair
coming in taking the place of its guides. It has Generate Curves' whole panel (Generate and
Look tabs), plus **Within** and **Reach**. Each spine's root is planted on
the hair's skin (**Count**, **Density**, **Seed**), only where the hair is:
within the spacing of the hair's roots (plus **Reach**, 0 by default),
Count counting spines there, and its shape is the
blend of the **Hairs Blended** hairs rooted nearest it, so spines flow as
the hair does. **Points** 0 gives them as many points as the hair.

Out come the scene's meshes and the spines, not the hair. Put operators
after it to change the spines (Groom Brushes to comb them, Lift, Length,
Scraggle) and wire the result into Clump's **Clump Curves**, with the hair
into Clump's first input:

```
Generate Curves ──┬──────────────────────────────► Clump
                  └─► Generate Spines ─► Lift ─► (Clump Curves)
```

## Clump

Hairs pulled together around spines: the curves wired into its second
input, **Clump Curves**, or, with none wired in, spines grown on the hair's
skin: **Count** of them where the skin's **Density** attribute allows
(evenly when empty), each the blend of the hairs rooted nearest it, so
they flow as the hair does. The skin is the one Generate Curves grew the
hair on (it records it on the curves, `groomSkin`), else the mesh beside
them. They grow only where the hair is, and a clump's Radius beyond it,
so hair grown on part of the skin (by a density) gets clumps there only,
Count counting them there. To change the spines (comb, lift, trim them), make them with
**Generate Spines** instead and wire it into Clump Curves: with the same
Count, Density and Seed it makes exactly the spines Clump grows itself. Each hair joins the spine whose root is nearest its
own and takes the spine's shape: each point goes to the spine's point as
far along it, plus the hair's root's offset from the spine's root carried
along the spine (in frames that turn with it), so a hair that starts south
of the spine stays south of it. That offset closes along the Profile: the
hair meets the spine where the Profile reaches 1. The root stays.

| Setting | Is |
|---|---|
| **Tightness** | How far each hair takes its clump's shape: 0 not at all, 1 fully |
| **Profile** | How far the hair has closed on its spine along it, root to tip: 0 at its own offset, 1 on the spine (by default open at the root, closed at the tip) |
| **Clump Radius Only** | On: hairs whose roots are further than **Radius** from every spine's root are left alone. Off: every hair joins its nearest spine |
| **Preserve Length** | Each hair keeps its length: the clumped curve is trimmed or extended along itself to the hair's own length, so hairs aren't stretched onto a longer spine or shrunk onto a shorter one. Off to start with: it can twist the tips, and is being reworked |
| **Stray** | The share of hairs left out of their clump: strays aren't shaped, but turn the way the three nearest clumps go, blended by how near their roots are, each keeping the stray at its own place, and are drawn back along the Profile towards their own clump's spine |
| **Stray Pull** | How far (0.7 to start with): 0 leaves strays where they were; 1 turns them fully and brings their tips almost onto their spine's tip (each stray from 70% of it to all of it) |
| **Variance** | Each clump's tightness varied at random, by up to this share (0 to start with) |

**Show Spines** (Clump's tab, on to start with) draws the spines it clumps
around, wired in or grown and curled as its Shape has them, blue (green, then
purple, for sub-clump levels), while
it is in the network displayed (it, or a node it feeds, has the display
flag) and the Viewer's **Show > Guides & Spines** is on. They are flat and
three pixels wide, so they stand out among the hair that hides them where
it is in front, as XGen draws guides; and drawn where the operator used
them: operators after it that move the hair leave them where they were.
Generate Curves' **Show Guides** draws its guide curves in yellow the same
way. Turn either off to hide one operator's among several. Neither is
saved, nor changes what the operator makes. The Viewer's Attributes show
`clumpId` with a colour per clump: each hair its clump's.

Each hair is given its clump's number, `clumpId` (-1 when left alone), for
shading or later operators.

Clump's **Shape** tab gives the clumps their own shape:

| Setting | Is |
|---|---|
| **Curl Radius**, **Curl Frequency**, **Curl Profile** | Each spine coiled round its own path, that far from it, that many turns per unit of its length, by the ramp along it; its hairs follow |
| **Flatness**, **Flat Profile** | Each clump flattened along the skin's normal at its spine's root, 0 round to 1 flat: a ribbon lying on the skin |
| **Twist** | The hairs turned round their spine, this many degrees at the tip |
| **Variance** | Each clump's curl and twist varied at random |

## Maps: settings painted per curve

Some settings can be read per curve from an attribute: Scraggle's and
Frizz's **Amount**, Lift's and Bend's degrees, Length's **Multiplier**,
Clump's **Tightness** and **Stray Pull**. Each has a map button beside its
slider. Click it and the slider gives way to the attribute's name, filled
with the setting's (`tightness`, `strayPull`); each curve then reads that
attribute at its root (on the curves, else painted on the skin) and the
slider, now on a row below, multiplies it. Click the map button again for
one value for every curve.

**Paint**, beside the attribute's name, makes a Paint Attribute above the
operator (on the wire into its first input: the skin, for an Interactive
Groom), named `Paint_<attribute>`, set to paint that attribute (1 where
nothing is painted, so the setting starts as it was), and selects it:
paint, and the curves follow. Once there is one, the button is pink and
selects it. One Paint Attribute per setting.

## Masking

Clump, Scraggle and Frizz each have a **Masking** tab: where the operator
acts, and how much. The operator runs as it would; then each point goes
between where it was and where the operator put it by the mask's value
there, 0 to 1 (with Preserve Length on, each curve's segments then keep
their lengths). No mask: everywhere, all the way.

**Visualise Mask** shows the mask in the Viewer while the operator is
selected: the curves drawn are coloured by it, black where the mask is 0
(the operator does nothing) to orange where it is 1 (all of it). It is not saved, and changes
nothing the operator makes.

A mask is a stack of layers. The first one on sets the value; each after
combines with it (**Multiply**, **Add**, **Subtract**, **Max**, **Min**).
Each can be **Invert**ed and weakened (**Strength**, 0 as if it were not
there). A layer reads one of:

| Source | Is |
|---|---|
| **Attribute** | A float attribute: on the curves (per point or per curve), else painted on their skin (Mesh Colors or per point), read exactly at each curve's root |
| **Noise** | A noise in space, eased between **Low** and **High**: at each root (whole curves), or **Per Point** |
| **Along Curve** | A ramp along each curve, root to tip |
| **Random** | A share of the curves (**Fraction**), picked by their ids |

**Groom Mask** makes a mask once, from the same layers, and writes it on
the curves as a float attribute per point (**Name**, `mask` by default).
Other operators' Masking tabs read it by that name as an Attribute layer,
so one mask ("crown", say) serves many operators without being built in
each.

A painted map needs no transfer: grown curves keep their place on the skin
(`rootPolygon`, `rootParamUV`) and which skin it is (`groomSkin`), so the
mask reads the paint there, as it is now.

## Ramps

A ramp in the Parameters is a small curve of a value along 0 to 1, for a
groom along each curve from the root (left) to the tip (right). Click for a
key, drag one to move it, right-click it to take it away; under it, how it
goes between keys (Step, Linear, Smooth, Cubic) and each key's place and
value. It is the ramp ICE's Ramp node and MaterialX's ramp use.

