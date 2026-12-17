# Materials

The Viewer draws each primitive with its material and textures. The
**Material** operator makes a simple surface material and **Material Binding**
puts materials in the scene and binds them to prims. For full shading
networks, use [MaterialX](materialx.md).

## Materials in the Viewer

In **Textured** mode the Viewer shows each material's colour, opacity,
colour texture and emissive texture, and:

- **Roughness** as the key light's highlight: small and bright on a smooth
  surface, broad and faint on a rough one. A roughness texture is read too,
  for its grey.
- **Transmission** (OpenPBR's `transmission_weight`, standard_surface's
  `transmission`, an FBX's transmission factor) as see-through glass tinted
  by its transmission colour: a quick look, not a refraction.

A MaterialX material whose colour is made in its graph (noise, a ramp,
maths, colour correction, images mixed or moved) has that colour **baked**
into a texture over the UV square, by the evaluator Rray renders with: 256
pixels a side at once, then at **Texture Size** once the graph stops
changing. An image straight into the colour is shown as it is, not baked.
A graph that reads more than the UV (the position, the normal, a primvar),
uses a node the evaluator doesn't have, or reads a UDIM texture shows its
first texture instead, and its Parameters say why under **Shader**.

Metallic tints the highlight only, and normal maps are read, not drawn yet.
**File > Examples > Shading > MaterialX: four materials** shows a metal, a
plastic, a textured surface and glass side by side.

![The pine and stone in Textured mode](img/materials-textured.png)

| | |
|---|---|
| **Formats** | PNG, JPEG, TIFF, `.tx`, TGA, HDR and OpenEXR. EXR and HDR are shown as linear light |
| **.exr** | Read at the size shown: a mipmapped EXR (maketx, OIIO) reads only that level, any other is made smaller as it is decoded, so a large EXR doesn't need the memory of its full size. The first part with R, G and B is shown (else Y, as grey) |
| **.tx** | maketx's and txmake's textures: only the level shown is read (a 16K texture shown at 1024 reads its 1024 level), in 8 or 16 bits, half or float, planar or not; alpha stored multiplied in is divided out |
| **Loading** | Textures decode in the background: a surface shows its plain colour until its texture is ready, and **loading N** shows beside the Viewer menu |
| **Paths** | Variables are put in (`$JOB`, `$GDIR`, the graph's own, the environment's); a relative path is from the graph's folder |
| **Not shown** | A texture that can't be read (not found, or a format the Viewer doesn't read) leaves its surface its plain colour; **N not shown** beside the Viewer menu lists each and why on hover |
| **Size** | Images over **Texture Size** (1024 pixels a side by default) are reduced to it, and all of them kept within **Texture Memory**: both in Settings > Viewer |
| **Opacity** | Below one is blended; opacity read from the colour texture's alpha cuts out |
| **Turn off** | **Textures** in the Viewer menu shows plain grey |

**UDIM tiles.** A texture path with `<UDIM>` in place of the tile number
(`body.<UDIM>.exr`) reads every tile from 1001 to 1999, each shown where its
UVs fall. A missing tile is grey. In the file browser, turn on **Collapse
sequences** and **UDIM** to see the tiles as one entry.

## Making materials

The **Material** operator (Add menu, **Materials**) makes a UsdPreviewSurface
material.

![The Material operator's Parameters, with a texture on the diffuse colour](img/materials-material.png)

| Group | Parameters |
|---|---|
| **Surface** | Diffuse and emissive colour, metallic, roughness, opacity, opacity threshold, IOR, clearcoat and clearcoat roughness |
| **Textures** | An image for diffuse, emissive, metallic, roughness, opacity, normal and occlusion. A value fed by a texture is greyed out |

- The material is named after its operator: rename the node to rename it.
- Viewed on its own, it's shown on a sphere.
- It puts out a material, not a scene: wire it into a Material Binding.
- Colour textures are read as sRGB, the rest as raw values.

## Binding materials

**Material Binding** (Add menu, **Materials**) takes the scene on its top
input and materials on its left, one per input. Material sockets are purple.
Wiring the last input adds another.

![Material Binding with two materials wired in and its Bindings tab](img/materials-binding.png)

| Parameter | Does |
|---|---|
| **Material Library Location** | Where the wired materials go (`/materials` by default), each by its operator's name: `/materials/Bark` |
| **Bindings** tab | One row per binding: a path (that prim and everything below it) and a material |
| **Material** column | The input with the row's number, another input, or **Location**: a material already in the scene, by path (type it, pick it, or drop it from the Scene Explorer) |
| **Purpose** column | **All** (every render), **Preview** (the Viewer) or **Full** (final renders) |
| **⬇** | On: stronger than the bindings of the prims below |

When two rows take the same prim, the later row wins. A row on a group binds
each primitive below it. A point instancer's prototypes are bound, not the
instancer itself.

Select a material in the Scene Explorer to see its inputs in the Primitive
Inspector. **Go to Operator** selects the operator that made it, or the
Material Binding that bound it.

## Limits

- Normal, metallic and occlusion maps aren't shown in the Viewer. A metal
  is drawn with its colour, not as a mirror: there is no reflection.
- Only the colour is baked from a MaterialX graph: its roughness and
  transmission are its values or its first texture.
- A file's preview and full bindings, and its binding strengths, aren't read:
  the Viewer draws a file's binding as All.
- A row on a group binds each prim below it, not the group itself.
- Materials read from a file can't be edited yet. To change one, use
  **→ MaterialX** in its Load USD's Parameters (see
  [MaterialX](materialx.md#from-a-usd-stage)).
