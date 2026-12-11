# Writing USD

**Write USD** writes what the graph changed as a `.usda` layer over the files
it loaded. Opened on its own, by Imago or any other USD program, the layer
gives what Imago shows.

## Write a layer

1. Add a **Write USD** (Add menu, **File**) at the end of the graph.
2. Set its **Path**.
3. Press **Write**.

The panel then says what was written, and lists anything it couldn't write,
with the reason.

![Write USD's Parameters after a write, listing what it wrote](img/write-usd.png)

The layer:

- sublayers the files of sublayered stages, strongest first;
- references or payloads the files loaded that way, on their prims;
- holds only what changed, as overrides. A stage nothing touched gives a
  layer with its header alone.

## What's written

| Changed in Imago | Written as |
|---|---|
| A prim moved | Its own transform, so it still follows its parents |
| Points moved | `points`, and `extent` to match |
| Polygons or curves changed | The topology arrays |
| Primvars added or changed | `primvars:` with their type, interpolation and indices |
| An attribute removed | Blocked (`= None`) |
| A prim pruned | `active = false` |
| Set Attribute, Edit Primitive values | The prim's attributes and metadata |
| A point instancer's points | `positions`, `orientations`, `scales`, `protoIndices`, `ids` |
| A material bound | `def Material` with its shaders, and `rel material:binding` |
| A shape, camera or light made in Imago | A new prim (`def Mesh`, `def Camera`, `def RectLight`…) with all its values |
| Render settings | `def RenderSettings`, `RenderProduct` and `RenderVar` prims. See [Rendering](render.md) |

The layer's `defaultPrim` is the first root prim of the first stage, or the
first prim made in Imago.

## Frames

**Frames** writes the scene's range by default, or the current frame, or a
range and step of its own. A step of 0.5 writes samples between frames, for
motion blur.

Each frame is cooked and compared with the stage. What changes is written as
time samples, what doesn't as one value. If nothing above Write USD changes
over time, one frame is written. Relationships and `uniform` values can't be
animated in USD: the first frame's is written, and the panel says so.

## Flatten

With **Flatten** on, Write USD writes one file of the whole scene: every
file and every change composed into it, with no sublayers, references or
payloads, so it opens without the files it came from. A path ending in `.usdc`
writes binary.

## The scene's axes, unit and rate

**File > Settings > Scene** sets the scene's up axis (Y or Z), unit and frame
rate, saved with the graph. Every layer Imago writes says them, so a show's
convention is kept whatever its files are in.

![The Scene settings: up axis, unit and frame rate](img/write-usd-scene-settings.png)

- **Axes and unit.** USD doesn't convert a sublayered or referenced file's
  axes or unit. So Imago puts each stage where it shows it with a transform
  before its root prims' own: `xformOp:transform:toScene`.
- **Rate.** A file at another rate is read at the same second, as USD
  retimes it: a 25 fps cache in a 24 fps scene has its time code 25 at frame
  24. Load USD and Write USD say when a stage isn't at the scene's rate.

## Layer Break

**Layer Break** passes the scene on unchanged, but a Write USD below it writes
only what the operators *after* it change. Use it to write a layer meant to
go over another: a shot over its assets, lighting over layout.

![A Layer Break between the forest and the lights, so Write USD writes only the lights](img/write-usd-layer-break.png)

| | |
|---|---|
| **Left out** | Everything the scene had at the Layer Break, and the files loaded above it |
| **Written** | Changes after it as overrides; prims made after it; prims removed after it deactivated |
| **Which one** | The nearest Layer Break above the Write USD on each input |

The Viewer, Scene Explorer and renders still see the whole scene.

## Limits

- Changes inside a native instance aren't written: USD keeps instances
  read-only. Edit the prototype, or make the instance a prim of its own.
- A stage whose prims were all pruned writes nothing.
- Flattened, native instances are written as copies, and value clips aren't
  baked in.
- `.abc` files can't be written.
