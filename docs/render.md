# Rendering

Imago renders in two ways:

- **In Imago,** with Rray (built in) or Arnold (from its SDK): live in the
  Viewer, or in the Image Viewer, or from the command line.
- **Through a USD layer,** for any renderer: Write USD writes the scene and its
  render settings, and a command (husk, kick, a farm) renders it.

Either way, what to render is set by the same operators, in the Add menu's
**Render** category. They author USD's render prims: a **RenderSettings** prim,
a **RenderProduct** per image, a **RenderVar** per AOV.

![The DeLorean example: Render Commons, Render Settings and its AOVs, rendering in the Image Viewer](img/render-overview.png)

## Quick start

1. Choose **Rray** at the top right of the Viewer: the scene renders live,
   through the Viewer's camera. Choose **Viewport** to stop.
2. For a final frame, add **Render Commons** (camera, resolution, output file)
   and **Render Settings** (renderer, samples, AOVs) after your scene.
3. Press **Render** in the [Image Viewer](image-viewer.md).

**File > Examples > Rendering > DeLorean: lit and rendered** has it all: a dome
and a rect light, a camera, Render Commons, Render Settings with AOVs, Write USD
and a Render Command.

## The render operators

| Operator | Sets |
|---|---|
| [Render Commons](#render-commons) | What's rendered, whatever renders it: camera, resolution, output file |
| [Render Settings](#render-settings) | How a renderer renders it: the renderer, its settings, the AOVs |
| [Geometry Render Settings](#geometry-render-settings) | A renderer's settings per prim: subdivision, displacement, visibility |
| [Render Variables](#render-variables) | AOVs row by row, for any renderer |

Each takes the scene and hands it on with its render prims added or changed,
so they can sit anywhere in the graph. Render Settings and Render Variables
don't need a Render Commons before them.

For rendering a sequence or on a farm (RenderNode, Render Command, the command
line), see [Batch and farm rendering](render-farm.md).

## Render Commons

Makes the RenderSettings prim (`/Render/Settings`) and a RenderProduct
(`/Render/Products/beauty`).

| Parameter | Does |
|---|---|
| **Primitive Location** | The RenderSettings prim: a new path, or **Pick** one from a loaded file |
| **Camera** | The camera to render through. Empty: the first camera in the scene |
| **Resolution** | With presets: HD 720, HD 1080, 2K DCI, UHD, 4K DCI, square |
| **Pixel Aspect** | The pixels' width over their height |
| **Aspect Conform** | How the camera's aperture meets the image's shape: Expand Aperture, Crop Aperture, and others |
| **Overscan** | How much is rendered beyond the frame on each side (0.1 is 10%) |
| **Motion Blur**, **Depth of Field** | Turn each off for everything, in every renderer: the one place to do it. The camera's shutter and f-stop are left as they are |
| **Purposes** | Which purposes render: default, render, proxy, guide |
| **Output Image** | The file: `$JOB/render/$GNAME.$F4.exr`. The frame (`$F4`) is put in by the renderer |
| **EXR Compression** | ZIPS by default; None, RLE, ZIP, PIZ, PXR24, B44, B44A, DWAA, DWAB |

**Which RenderSettings renders.** One prim, decided in one place: Render
Commons' when there is one (the Scene Explorer marks it `· rendered`), else the
one a loaded file names, else the first made in Imago. To keep a loaded file's
settings and change a few, use [Edit Primitive](primitives.md#edit-primitive)
on it instead.

## Render Settings

Choose the **Renderer**: **Rray** (the default, always there; see
[Rray](rray.md)), **Arnold**, any renderer with a definition file, or
**Custom**. Each renderer keeps its own values, so switching back and forth
loses nothing.

| Tab | Holds |
|---|---|
| **Settings** | The renderer's settings by group (Sampling, Ray Depth, System…). A changed one has a dot after its label; **Reset to defaults** restores them. Hover for the attribute's name |
| **AOVs** | The renderer's standard AOVs as checkboxes, by group. **All**, **None**, **Defaults** |
| **Log** | Where the renderer's definition comes from, whether it's installed, and checks against it. See [Renderers](renderers.md) |

**Extra Settings** adds settings the definition doesn't list, as name, type and
value rows. **Custom** renders with a renderer named by you: its settings are
rows you make, written under its name (`spp` becomes `rray:spp`).

**AOVs.** Each ticked AOV becomes a RenderVar on the product. **Half float**
(on by default) writes colour AOVs as 16-bit half floats; whole-number AOVs
(IDs) keep their type. Each row shows its format.

**Light path expressions.** A RenderVar of source type `lpe` holds the light
along the paths it matches: `C<RD>L` is direct diffuse, `C.*<L.'key'>` the
lights in group `key`. A light's **Light Group** (in its Contribution group)
puts it in a group. Rray reads up to 16.

**Light Groups** (Rray's Lighting group): the beauty split into an AOV per
light group, plus `emission`. They add up to the beauty.

The Viewer renders with Rray until Arnold is chosen. Karma's settings are not
listed for now; copy `assets/renderers/karma.json` into your renderers folder
to bring them back. husk renders Karma through a Render Command either way.

## Geometry Render Settings

A renderer's settings per prim: a tab per renderer whose definition has some
(Rray, Arnold), with their groups (Subdivision, Displacement, Visibility,
Shape, Volume…).

- **Tick a setting to set it.** Unticked, prims keep what they have.
- It works on the prims its **Prims Location** names, as Set Attribute does.
  Settings that are primvars (`primvars:rray:subdivLevel`) reach the prims
  below a group.
- The Primitive Inspector shows what each mesh inherits, and from where.

| Renderer | Settings |
|---|---|
| **Rray** | Subdivision scheme, **Pixels** (subdivision by size on screen), **Level**, **Opaque Shadows**, hair settings |
| **Arnold** | Subdivision, displacement, ray visibility, shape and volume settings |

## Render Variables

Adds or overrides a product's RenderVars, row by row.

| Parameter | Does |
|---|---|
| **Product** | The product: a path, or picked. Empty: the RenderSettings' first |
| **Replace** | On: the product holds only these RenderVars, in this order. Off: added to its own |
| **+ From a renderer** | Fills a row from any renderer's standard AOVs |

Each row: **On**, **Name** (the AOV's name in the image), **Source Name** (an
AOV, an LPE, a primvar), **Source Type** (raw, lpe, primvar, intrinsic), **Data
Type** (color4f, float, normal3f…) and **Extras** for what a renderer reads
beyond those (`driver:parameters:aov:format`, `arnold:filter`).

## Motion blur

What moves blurs over the camera's **Shutter** (Camera operator: open and close
in frames, −0.25 to 0.25 by default; both 0, no blur). Render Commons' **Motion
Blur** off turns it off for everything, in every renderer: it writes USD's
`disableMotionBlur`, and Arnold's and Rray's own switches. **Depth of Field**
off does the same for focus. A renderer's Render Settings can turn either off
for that renderer alone (Arnold's **Ignore**, Rray's **Global Override**), not
back on.

A render from Imago cooks the scene at the shutter's open and close as well as
the frame, so keyed transforms, rigs, deformers and ICE all blur. Particles
whose count changes blur by a `velocities` point attribute (and
`accelerations`), which an ICE graph can set.

## In the scene

Render prims are prims with no geometry, like cameras: the Scene Explorer lists
them (⚙ RenderSettings, 🖼 RenderProduct, 📑 RenderVar) and the Primitive
Inspector shows their attributes. Write USD writes them under a `/Render` Scope
and names the RenderSettings prim in the layer, so husk or kick render it as it
is:

```usda
#usda 1.0
(
    renderSettingsPrimPath = "/Render/Settings"
)

def Scope "Render"
{
    def RenderSettings "Settings"
    {
        uniform int2 resolution = (1920, 1080)
        rel camera = </camera>
        rel products = </Render/Products/beauty>
    }
}
```

## The rendering pages

| Page | Covers |
|---|---|
| [Image Viewer and live rendering](image-viewer.md) | Rendering in Imago, IPR, layers, snapshots |
| [Rray](rray.md) | Imago's built-in path tracer |
| [Renderers](renderers.md) | Arnold and other renderers, their definitions, where they're found |
| [Batch and farm rendering](render-farm.md) | RenderNode, Render Command, the command line, farms |
| [Images and compositing](image-operators.md) | Load Image and the image operators |
| [Colour](colour.md) | OpenColorIO, views and displays |

## Limits

- A loaded file's products and RenderVars aren't read as relationships.
- No camera or resolution per product.
- Settings can't change over time.
- Velocities aren't made from the points' motion (an ICE graph can set them).
