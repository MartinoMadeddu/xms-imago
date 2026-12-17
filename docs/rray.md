# Rray

**Rray** is Imago's built-in path tracer: always there, nothing to install, no
licence. It renders live in the Viewer and the Image Viewer, and final frames
from the command line. It's the default renderer in Render Settings.

![The mountain rendered live with Rray in the Viewer](img/start-mountain-render.png)

Rray is also a standalone renderer, with its own command line and viewer:
[github.com/MartinoMadeddu/rust-rray](https://github.com/MartinoMadeddu/rust-rray).

## What it renders

| | |
|---|---|
| **Geometry** | Meshes, subdivision surfaces, curves, points, native instances and point instancers |
| **Materials** | MaterialX (OpenPBR, Standard Surface, closure graphs), UsdPreviewSurface, bump maps, displacement |
| **Hair** | MaterialX's `chiang_hair_bsdf`, and **Rray Hair** (`rray_hair`): melanin and dye, roughness along and around, a diffuse layer, per-strand variation, medulla, presets |
| **Volumes** | **Rray Volume** (`rray_volume`): Color the colour it ends up after many bounces (Rray works out the albedo), Density, Transparency Color, two phase lobes, Multiple Scatter Approx (fast, approximate multiple scattering), emission (blackbody from a temperature grid, physical or art-directed, or a grid × a colour). Arnold's `ai_standard_volume` is read too, its emission included |
| **Subsurface** | A random walk inside closed meshes. Open meshes shade as diffuse, with a warning |
| **Lights** | Every UsdLux light, light linking. With no lights, a default sun and sky (**Default Light**) |
| **Camera** | Depth of field, motion blur (Render Commons turns them off) |
| **Colour** | Textures and HDRIs through Imago's colour config, as Arnold reads them |

## Settings

In Render Settings, with Rray chosen:

| Group | Settings |
|---|---|
| **Sampling** | Samples, Adaptive Sampling and its threshold, Light and Dome Samples, Sampler, Indirect Clamp, Path Regularization, Transmissive Shadows, **Progressive**, Bucket Order and Size |
| **Ray Bounces** | Bounces, Hair Bounces, Volume Bounces (scattering in volumes, 0: lit directly only) |
| **Global Override** | Subdivision Pixels, Subsurface Walk, Hair Soft Bounces, Hair Far Field, Motion Blur, Depth of Field: ticked, they apply to every prim |
| **Subdivision** | Dicing Camera, Max Level |
| **Lighting** | Default Light, Light Groups |
| **Filter** | Pixel Filter, Filter Width |
| **Textures** | Texture Footprint, Texture Cache |
| **Geometry** | Curves, Curve Attributes |
| **System** | Threads |

**Per prim**, Geometry Render Settings' Rray tab sets subdivision (scheme,
**Pixels**, **Level**), **Opaque Shadows**, and the hair settings.

**Subdivision by size on screen.** **Pixels** sets a subdivision mesh's level
from its size on screen, measured from the **Dicing Camera**, else the Viewer's
view when the render starts. Levels are chosen when a render starts and kept
while the camera moves; **Restart IPR** chooses again.

## AOVs

Beauty, Direct, Indirect, Emission, Background, Diffuse, Specular,
Transmission, SSS, Coat, Sheen, Diffuse Albedo, Hair Combined, the direct and
indirect diffuse and specular, Light Groups, Position, Normal, Rest Position and
Depth (Z). Split at the first surface, they add up to the beauty. Up to 16
light path expressions (see [Rendering](render.md#render-settings)).

## Live rendering

- A quick 1-sample pass first (smaller while it's slow), then passes of more
  samples in buckets from the centre, over the last image.
- Moves, visibility, lights, shader values, settings, and changed points and
  primvars update in memory. Adding or removing prims, or rewiring a material,
  loads the scene again.
- **Restart IPR**, in the Viewer's renderer menu, renders from the start.

## Limits

- No denoiser, no Cryptomatte.
- No mesh lights or skinned meshes (UsdSkel) yet.
- Volumes (Load VDB) render, shaded by Rray Volume or `ai_standard_volume`,
  fire included. A volume's emission lights what is near it only through
  bounces (it is not sampled as a light): noisy close to fire.
- SSS, coat and sheen AOVs aren't split into direct and indirect.

How Rray came into Imago, and what's next, is in [Rray: the plan](dev/rray.md).
