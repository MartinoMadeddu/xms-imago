# Colour

Imago manages colour with OpenColorIO. One config serves the whole program:
the Viewer, the Image Viewer, renders and written images.

![The Image Viewer's View and Display menus](img/colour-menus.png)

## The config

| Config | Used when |
|---|---|
| **`$OCIO`** | It names a config that loads: a `.ocio` file, an `.ocioz` archive, or a built-in one by its URI (`ocio://studio-config-v4.0.0_aces-v2.0_ocio-v2.5`) |
| **Imago's own** | Otherwise. Built in, nothing to set up |

Imago's own is a part of the ACES CG config (ACES 1.3, OCIO 2.4):

| | |
|---|---|
| **Working space** | ACEScg |
| **Displays** | **sRGB - Display** (default), **Rec.1886 Rec.709 - Display** (broadcast monitors), **Display P3 - Display** |
| **Views** | **ACES 1.0 - SDR Video** (default), **Un-tone-mapped**, **Raw** |
| **Colour spaces** | ACES2065-1, ACEScg, ACEScct, Linear Rec.709 (sRGB), Linear P3-D65, sRGB Encoded Rec.709 (sRGB), Raw |

When `$OCIO` names a config that doesn't load, Imago's own is used, and an
**OCIO** mark beside the colour menus says why. The config is read when Imago
starts.

## The working space

Imago has one working space: the config's `rendering` role, ACEScg in Imago's
own. The scene's colours (materials, `displayColor`, lights) are taken as in
it, as typed. The Viewer draws in it, and renders are in it.

**Textures.** A float file (EXR, HDR, a dome's HDRI) is taken as already in
the working space; an 8-bit file as sRGB, converted into it. A texture's own
[Colour Space](materialx.md#texture-colour-spaces) overrides that for the
renderers.

## Viewer and Image Viewer

| | Viewer | Image Viewer |
|---|---|---|
| **View and Display** | The Image Viewer's, while **As Image Viewer** (File > Settings > Viewer) is on; else its own, set there | The menus in its top bar. Default: ACES 1.0 - SDR Video on Rec.1886 Rec.709 |
| **Draws** | The scene in linear light, in half floats, so light over 1 is kept. Overlays go through the transform too | An image from its colour space: the rendering space for renders, or another chosen in ⚙ |
| **Runs** | On the GPU | Exposure before the transform, gamma after |

Export Movie writes the Viewer's frames through its View and Display.

## Renders

Arnold and Rray render with Imago's colour management, so a render is in the
space the Image Viewer takes it to be. Imago gives Arnold an OCIO colour manager
with:

| | |
|---|---|
| **Config** | The one Imago uses |
| **Rendering space** | The config's `rendering` role (ACEScg) |
| **8-bit textures' space** | sRGB texture: what an 8-bit texture with no colour space of its own is taken to be |

A scene that gives Arnold its own colour manager in its Render Settings keeps
it, and the render says so. Live, Image Viewer and command-line renders all do
the same.

## Limits

- The Viewer ignores a texture's own colour space: it takes 8-bit files as
  sRGB and float files as linear.
- USD's `renderingColorSpace`, and colour spaces on values, aren't read.
- No looks, and no exposure or gamma in the Viewer.
- The config can't be chosen inside Imago: it's `$OCIO`, or Imago's own.
- Overlays go through the view transform, so a tone-mapping view changes
  their colours.
