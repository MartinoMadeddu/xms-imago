# Renderers

Each renderer Imago knows is described by a **definition**: a JSON file of its
settings, its per-prim settings and its standard AOVs. Rray's and Arnold's are
built in. You can edit them, add a renderer of your own, and pin a project's
definitions for its farm.

## Setting up Arnold

1. Install the Arnold SDK (7 or later).
2. In **File > Settings > Renderers**, set the **Arnold Folder** to it.
3. Restart Imago once on Linux, so Arnold's libraries are found.

Imago sets `ARNOLD_PATH` and Arnold's plugin path for itself, so nothing else
needs setting. Without a licence, images are watermarked.

![File > Settings > Renderers: Arnold found, its version and folder](img/renderers-settings.png)

On macOS, programs opened from the Dock don't see variables set in a shell
profile: set the folders in Settings, not the environment.

## Is a renderer installed?

The Render Settings' renderer menu, its **Log** tab and **File > Settings >
Renderers** say, for each renderer:

| Check | Says |
|---|---|
| **In Imago** | Whether it loads and starts in Imago, and its version ("Arnold 7.5.0.0 in Imago") or why not |
| **Folder** | Where it's installed: the **Arnold Folder**, the **Houdini Folder** (for husk) |
| **Command line** | Whether its programs are on the `PATH` (husk, kick) |
| **Against Arnold** | Which settings of the definition Arnold doesn't have, and which defaults differ from Arnold's own (most on purpose) |

No renderer is ever hidden, so you can make settings for another machine. When
a later Arnold is found, the options it added, dropped or changed are listed.

## Renderer definitions

Definitions are read in this order, each over the one before:

| Where | Is |
|---|---|
| **Built in** | Rray's and Arnold's, compiled into Imago |
| **The project's** | The `.json` files in `$JOB/renderers`: a show pins its own, and the farm renders with them |
| **Yours** | Your renderers folder: `$XMS_RENDERERS`, else `renderers` in Imago's config folder (`~/.config/xms/renderers` on Linux and macOS, `%APPDATA%\xms\renderers` on Windows) |

| Button (Render Settings' Log tab, or Settings > Renderers) | Does |
|---|---|
| **Make editable copy** | Writes the built-in definition into your folder, and opens it |
| **Revert** | Puts yours aside, back to the built-in one |
| **Reload** | Reads the definitions again |

A definition that doesn't read is listed with why, and the built-in one is
used. A setting an operator has that the definition no longer lists is still
written, and listed.

### A definition

```json
{
  "name": "rray",
  "label": "Rray",
  "namespace": "rray",
  "about": "One line on the renderer, shown in the panel.",
  "params": [
    { "name": "rray:spp", "type": "int", "default": 64, "min": 1, "max": 65536,
      "group": "Sampling", "label": "Samples", "help": "Samples per pixel." }
  ],
  "aovs": [
    { "name": "beauty", "sourceName": "color", "sourceType": "raw", "dataType": "color4f",
      "group": "Beauty", "label": "Beauty", "default": true }
  ]
}
```

| Key | Holds |
|---|---|
| `params` | Its settings: name, type, default, range, choices, group, label, help. `"optional": true` adds a tick: written only while ticked |
| `geometry` | Settings per prim, for Geometry Render Settings, in the same shape |
| `lights` | Settings per light, on the Light operator's tab for the renderer, in the same shape. `"types": ["DomeLight"]` keeps one to those types |
| `aovs` | Its standard AOVs. `format`, `multiSampled` and `extras` set more on each RenderVar |
| `folder` | Where it's installed: `{ "label": "Houdini Folder", "variable": "HFS" }` |
| `detect` | How to find it on the command line: `env`, `programs`, `files` |
| `shaders` | Its own shader nodes for MaterialX graphs (see [MaterialX](materialx.md#renderers-shaders)) |

Types: `bool`, `int`, `float`, `double`, `string`, `token`, `asset`, `float2`,
`float3`, `float4`, `color3f`.

## Arnold and Karma notes

- **Arnold** reads its options from `arnold:global:` attributes on the
  RenderSettings prim, named as Arnold names them (`AA_samples`,
  `GI_diffuse_depth`). The settings listed follow the usual Arnold render
  settings: Sampling, Ray Depth, Subdivision, Textures, System, Ignore.
- **Karma's** definition (`assets/renderers/karma.json`) isn't built in for
  now. Copy it into your renderers folder to bring its settings back. Its
  settings are written as `karma:global:` and `karma:object:` attributes, as
  Houdini's Karma Render Settings writes them.

The plan behind definitions is in [Renderer
definitions](dev/renderer-definitions.md).
