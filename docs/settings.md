# Settings

**File > Settings** has a page for each part of Imago. Your choices are kept
between sessions, except the Scene page, which is saved with the graph.

![File > Settings, Renderers page](img/settings-window.png)

## General

**Double-click** sets what double-clicking an operator does:

| Choice | Does |
|---|---|
| **Go inside, else Parameters window** (default) | Goes into ICE, MaterialX and compound graphs; opens a floating Parameters window for anything else |
| **Go inside** | Always goes into an operator's graph |
| **Parameters window** | Always opens a floating Parameters window |

**Enter** and **↓** always go inside.

## Scene

The up axis, unit and frame rate that layers Imago writes declare. Saved with
the graph. Imago itself always works in Y-up metres. See
[Writing USD](write-usd.md#the-scenes-axes-unit-and-rate).

## Viewer

| Tab | Holds |
|---|---|
| **General** | The shading, Curve Shading and Show all geometry a new Viewer starts with, Curve Shading's hair colour, highlight and root darkening, your [navigation style](navigation.md) and zoom direction, **Textures** and **Playback** (below), and the colour View and Display: the Image Viewer's, or the Viewer's own (see [Colour](colour.md)) |
| **Overlays** | Information shown at the Viewer's top right: **FPS**, **Memory** (and what the scene's textures take on the GPU), **Camera**, **Selection** and **Render** |
| **Renderers** | Each renderer's **Viewport Render Settings**: what it renders the Viewer with when the scene has no Render Settings of its own |

**Textures**, for [Textured](materials.md#materials-in-the-viewer) mode:

| Setting | Does |
|---|---|
| **Texture Size** | 512, 1024 (default) or 2048: the largest side a texture is shown at. Smaller loads quicker and takes less memory; changing it reads every texture again |
| **Texture Memory** | The GPU memory the scene's textures may take (default 1024 MB). Over it, the largest are shown a size smaller, then the next, until all fit; images no longer shown are let go |

**Playback**, for [image sequences](image-operators.md#load-image):

| Setting | Does |
|---|---|
| **Playback Cache** | The memory a sequence's frames may take while it plays, read ahead of the playhead and kept to loop (default a quarter of the computer's memory). Only while a Load Image is viewed: anything else viewed lets them go. Under it, how much is kept now |

## Renderers

Each renderer Imago knows, with a check when it's found on this machine and
any problems with it.

| Setting | Does |
|---|---|
| **Arnold Folder** | Where the Arnold SDK is installed (`$ARNOLD_PATH` when empty) |
| **Houdini Folder** | Where Houdini is installed (`$HFS` when empty), for Karma |
| **Definition** | **Make editable copy** of a renderer's definition, **Revert** your copy, **Reload**. Hover for where it comes from. See [Rendering](renderers.md#renderer-definitions) |
| **Autodesk Analytics** | Arnold's analytics in Imago. Off unless turned on; takes effect when Imago next starts. `ARNOLD_ADP_DISABLE`, set before Imago starts, overrides it |
| **Shaders > Load from SDK** | Shows the renderers' own shaders in MaterialX graphs. Saved with the graph. See [MaterialX](materialx.md#renderers-shaders) |

## Interface

| Setting | Does |
|---|---|
| **Theme** | **Light** (the default) or **Dark**, as in **Window > Theme**. **Edit colours...** changes a theme's colours, text weight, dark typed fields and tab style |
| **Scripting area** | How ISL snippets and the Script Editor look: **Dark** (the default) in every theme, **Light**, or **As the theme**. The small half-circle button at the top right of each editor switches between Dark and As the theme |
| **Size** | The size of everything except the Viewer's picture: **Auto** (from your screen's height) or 60% to 160%. **Ctrl+=** and **Ctrl+-** change it, **Ctrl+0** returns to Auto |
| **Icons** | **Regular** (the default) or **Light** icons |

![The Light and Dark themes side by side](img/settings-themes.png)

## imago.env

`imago.env` files set environment variables as Imago starts, so a project or
studio can configure Imago in one place.

```
# NAME = value. Lines starting with # are comments.
JOB = /jobs/myshow
ARNOLD_PLUGIN_PATH = $ARNOLD_PLUGIN_PATH:/studio/arnold/plugins
OCIO = /studio/ocio/config.ocio
```

Imago reads them in this order, each overriding the ones before:

1. The one shipped next to the program (all examples, commented out).
2. Yours: `~/.config/xms/imago.env` (`%APPDATA%\xms\imago.env` on Windows).
3. The project's: `$JOB/imago.env`, once `JOB` is set.

- A variable already set before Imago starts wins over the files, unless the
  value adds to it, as `PATH = $PATH:/tools/bin` does.
- `$NAME` and `${NAME}` insert another variable.
- Imago prints each variable it sets, and which file set it, when it starts.
- Variables the system reads only as a program starts, such as
  `LD_LIBRARY_PATH`, have no effect here.

See [Command line and environment](command-line.md#environment-variables)
for the variables Imago reads.
