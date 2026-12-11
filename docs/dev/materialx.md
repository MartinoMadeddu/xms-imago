# MaterialX: notes

How MaterialX is built into Imago and written to USD. For using it, see
[MaterialX](../materialx.md).

## The node library

MaterialX's own libraries are part of Imago, in the crate `crates/xms-matx`:
MaterialX 1.39, copied unchanged from the MaterialX repository into
`crates/xms-matx/libraries` (version, commit and licence in
`libraries/SOURCE.md`) and compiled into the program, so nothing is installed
beside it.

| Library | What it has |
|---|---|
| stdlib | the standard nodes: maths, conditionals, channels, textures (`image`, `tiledimage`), procedurals (`noise3d`, `checkerboard`), geometry (`texcoord`, `normal`, `position`), compositing, colour adjustment, `surfacematerial` |
| pbrlib | the closures shaders are made of: BSDFs, EDFs, VDFs, `surface`, `layer`, `mix` |
| bxdf | the surface shaders: `standard_surface`, `open_pbr_surface`, `UsdPreviewSurface` (and `UsdUVTexture`, `UsdPrimvarReader`), `gltf_pbr`, `disney_principled`, the Lama nodes, Rray Hair (`rray_hair`), and the translation nodes between them |
| cmlib | colour space conversions |
| nprlib | non-photorealistic nodes (`gooch_shade`, ...) |
| lights | light shaders |

MaterialX's libraries are 824 node definitions of 226 nodes. A node has one definition per set of
types it works on: `add` is `ND_add_float`, `ND_add_color3`, `ND_add_color3FA`
(a colour plus a float) and more. In a graph it is one `add` node; which
definition it is follows from what is connected to it (a colour into `in1` makes
it `ND_add_color3`) and, when nothing decides, from what it feeds. With nothing
connected it is its first definition. A node whose definitions are versioned
uses its default version: `standard_surface` is 1.0.1.

Each input carries what the library says about it: its type, its default,
whether it is uniform (set once per material, as a file name is), the geometric
property read when nothing is connected (`UV0` for a texture coordinate), its
choices (an address mode's `constant`, `clamp`, `periodic`, `mirror`), and its
label, folder, limits and documentation as the library writes them. The
MaterialX operator's parameters are laid out from these.

The crate also holds the graph itself (`Graph`: nodes, the values set on them
and their connections, connecting with the definitions picked), the graph as a
MaterialX document and back (`document`), the material as a USD MaterialX
network (`usd`), and what the Viewer shows of it (`preview`). It has no
interface code; its tests run on their own (`cargo test -p xms-matx`).

To move to a newer MaterialX: copy the same files over those in
`crates/xms-matx/libraries`, change the version and commit in `SOURCE.md`, and
run `cargo test -p xms-matx`.

## In USD

Write USD writes a MaterialX operator's material as a MaterialX shading network,
as usdMtlx makes from a `.mtlx` file and Hydra render delegates read:

```
def Material "Gold"
{
    token outputs:mtlx:surface.connect = </root/materials/Gold/standard_surface1.outputs:out>

    def Shader "standard_surface1"
    {
        uniform token info:id = "ND_standard_surface_surfaceshader"
        color3f inputs:base_color = (1, 0.766, 0.336)
        float inputs:metalness = 1
        float inputs:specular_roughness = 0.25
        token outputs:out
    }
}
```

Every node the material reads is a Shader under it, its `info:id` its
definition, with the inputs set on it (values, or `.connect` to the shader they
read) and its outputs. A `volumematerial` gives the Material its
`outputs:mtlx:volume`, beside the surface of a `surfacematerial` in the same
graph.

A renderer's shaders are written as its USD reader reads them, as Solaris
writes them: `uniform token info:id = "arnold:standard_volume"` (the
definition's `context` and the shader's own name), the renderer's parameter
names as inputs, and the Material's terminal in the renderer's render context,
which other renderers leave alone:

```
def Material "smoke"
{
    token outputs:arnold:volume.connect = </materials/smoke/ai_standard_volume1.outputs:out>

    def Shader "ai_standard_volume1"
    {
        uniform token info:id = "arnold:standard_volume"
        float inputs:density = 2.5
        uniform string inputs:density_channel = "density"
        token outputs:out
    }
}
```

The UsdPreviewSurface family is written as USD has it, so every USD tool reads
it: `info:id = "UsdPreviewSurface"`, `"UsdUVTexture"`,
`"UsdPrimvarReader_float2"`, `"UsdTransform2d"`; their outputs `surface` and
`result` where MaterialX says `out`; tokens for their string inputs (`wrapS`,
with MaterialX's `periodic` written as USD's `repeat`), `normal3f` for the
normal; and a material whose surface is a UsdPreviewSurface connected by
`outputs:surface`, not `outputs:mtlx:surface`. Nodes the material does not read
are not written. A texture's colour space is its file input's `colorSpace`
(its own, else the document's for a colour texture), which renderers read:

```
uniform asset inputs:file = @tex/wood.png@ (colorSpace = "srgb_texture")
```

A UsdUVTexture says sRGB and raw by its `sourceColorSpace` (`"sRGB"`, `"raw"`)
as USD has it, another space by `colorSpace`; both are read back from a stage.
Array inputs (`float[]`, `color3f[]`, `int[]`, `string[]`) are written and read
back whole (a colour array three numbers a colour, as MaterialX keeps them). A
graph with nothing going into its `surfacematerial` is written as the grey the
Viewer shows. The Primitive Inspector lists the surface
shader's definition and what is set on it.

## Checked before rendering

A renderer reading a broken network can fail with it, and Arnold, rendering in
Imago's own process, takes Imago with it. So before Arnold renders in Imago (a
render, IPR, `--render`), the materials' graphs are checked, and a scene with
a material that would fail is not rendered: the Viewer and the Log say which
material, which node and what to fix. What is checked, of the nodes a material
reads:

- a node whose definition is in no library, or is one the file defined itself;
- a wire from a node not in the graph, or from an output its node does not have;
- a wire between types that do not join (drawn red);
- a loop;
- a MaterialX node Arnold's own MaterialX libraries do not define (read from the
  `.mtlx` files in its SDK): one of a newer MaterialX.

The MaterialX operator's Parameters pane lists the same problems while the
graph is open. A network that passes can still fail in the renderer (an OSL
shader of its own going wrong); this catches what can be seen from the graph.

## Renderer shaders in definitions

A renderer definition says how (its `shaders` block, see [renderer
definitions](renderer-definitions.md)):

```json
"shaders": { "prefix": "ai_", "context": "arnold", "shipped": "arnold_shaders.mtlx",
             "sdk": "$ARNOLD_PATH/materialx/arnold/nodedefs.mtlx" }
```

## Tests

Every example material of MaterialX 1.39 (50 files, 65 materials) is read whole
by the tests, every wire between types that join: the files are in
`crates/xms-matx/tests/examples`.
