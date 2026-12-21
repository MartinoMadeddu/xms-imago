# Command line and environment

## The xms command

The program is `xms-<version>` in the download (`xms-<version>.exe` on
Windows), `xms-imago` when built from source. Below, `xms` stands for it.

```
xms                                        the window
xms scene.xms                              the window, the scene opened
xms --headless scene.xms --render 1-100    render in Imago (Arnold or Rray)
xms --headless scene.xms --write 1-100     write the scene (Write USD nodes)
xms --headless scene.xms --run 1-100       run the Render Command nodes
xms --headless scene.xms --tx              make .tx files of the textures
xms --python script.py -- sh010            a Python script, no window
```

`--python` runs a script with the `xms` module, no window: its arguments are
`sys.argv[1:]` (after `--`); it ends with the script's exit code (1 when it
raises, `sys.exit(n)`'s), with the Python 3.13 Imago ships with; see [the
Python guide](python.md).

`--headless` runs Imago without its window, for a farm or a script:

```
xms --headless scene.xms (--render | --write | --run | --tx) [1-100 | 12 | 1-100x2] [--node NAME]
```

| Option | Does |
|---|---|
| `--render` | Cooks the graph frame by frame as in the window, ICE deformers and every operator included, and renders each frame in Imago's process with the renderer the Render Settings name: Arnold, loaded once, or Rray. No scene description is kept; the images are the Render Settings' products |
| `--write` | Each Write USD writes its layer, as pressing Write does: the scene description for another renderer or a farm |
| `--run` | Each Render Command runs, as pressing Run does (its Write USD written first when it says so), and is waited for |
| `--tx` | Each texture Arnold reads in the scene made a `.tx` by Arnold's `maketx`, only when the texture is newer: once before a farm job, so the machines do not all make them |
| Frames | `12`, `1-100`, or `1-100x2` (every other frame). None: the scene's range |
| `--node NAME` | Only the Write USD or Render Command of that name. With `--render`, what comes into the **RenderNode** of that name, not the view flag's; with `--write`, a RenderNode in Scene Description mode writes too |

One of `--render`, `--write`, `--run` or `--tx` is needed. Imago prints what
it does line by line, with the time since it started, and a progress line
after each frame or node, `Imago progress: 40%` (a farm manager's pattern:
`Imago progress: (\d+)%`). It ends with code 0 when everything was written,
1 when anything failed. How to run it on a farm is in [Batch and farm
rendering](render-farm.md#on-a-farm).

## Environment variables

| Variable | What Imago does with it |
|---|---|
| `ARNOLD_PATH` | The Arnold SDK's folder, when none is set in File > Settings > Renderers (Arnold Folder). On Linux, Imago starts itself again with the SDK's `bin` on `LD_LIBRARY_PATH`, as Arnold's plugins need |
| `ARNOLD_PLUGIN_PATH` | Arnold's plugin folders: Imago puts the SDK's `plugins` first (its USD reader among them) and keeps the rest |
| `JOB` | The project folder, `$JOB` in paths, when the graph sets none (File > Variables...); with neither, the graph's folder. Its `compounds` folder is a compound library, its `renderers` folder holds the project's renderer definitions |
| `OCIO` | The OpenColorIO config the Viewer and the Image Viewer use (a file, or an `ocio://` built-in); unset, or one that does not load, Imago's own. See [Colour](colour.md) |
| `XMS_COMPOUNDS` | More compound libraries, a list of folders as `PATH` is written. See [Compounds](compounds.md) |
| `XMS_RENDERERS` | Your renderer definitions' folder, in place of `renderers` in Imago's settings folder. See [Renderer definitions](renderers.md#renderer-definitions) |
| `XMS_RENDERER_SHADERS` | `1`: the renderers' own shaders in MaterialX graphs for every graph, as Shaders > Load from SDK (File > Settings > Renderers) does for one. See [MaterialX](materialx.md) |
| `XMS_EXAMPLES` | The examples folder, looked in before the one beside the program |
| `XMS_PYTHONPATH` | Folders of Python modules and startup scripts (`init.py`), separated as `PATH` is. See [Python](python.md) |
| `XMS_CACHE_DIR` | Where Body Collide keeps its solves, in place of the system's cache folder. See [Body Collide](body-collide.md#long-takes) |
| `XMS_TIMINGS` | Anything but `0`: each step slower than it should be is printed, with its time. `all`: every step from 1 ms, to see where a frame's time goes |

The variables of a graph's own (`$OPNAME`, `$GNAME`, `$GDIR`, `$JOB`, `$F`,
`$F4`, `$FSTART`, `$FEND`, `$N`, `$FPS`, `$T`, and those File > Variables...
and Set Variable add) are in [Files and variables](files.md#variables). To set environment
variables for Imago in a file, see [imago.env](settings.md#imagoenv).

## Where Imago keeps its settings

In its settings folder: `~/.config/xms` on Linux and macOS
(`$XDG_CONFIG_HOME/xms` when that is set), `%APPDATA%\xms` on Windows.

| File or folder | Holds |
|---|---|
| `layout.json` | The panes' layout, and whether it is locked |
| `default_layout.json` | The layout saved with Window > Layout > Save current as default |
| `theme.json` | The colour scheme, edited or not |
| `interface.txt` | The interface size |
| `icons.txt` | The icons' weight |
| `imago.env` | Your environment variables for Imago. See [imago.env](settings.md#imagoenv) |
| `viewer_defaults.txt` | The shading and Show all geometry a new Viewer starts with |
| `double_click.txt` | What double-clicking an operator does |
| `scripting_area.txt` | The Script Editor and Snippet editors' colours |
| `navigation.txt` | The Viewer's navigation style, and whether the zoom drag is inverted |
| `viewer_overlays.txt` | Which overlays show over the Viewer |
| `colour.txt` | Each pane's display and view: the Image Viewer's, and the Viewer's when it has its own |
| `movie.txt` | Export Movie's codec, size and quality last chosen |
| `viewport_render.json` | Each renderer's Viewport Render Settings |
| `image_viewer_command.txt` | The Image Viewer's command line, for renderers that don't render in Imago |
| `arnold_options.txt` | Arnold's options as last found, to list what a new Arnold changed |
| `arnold_analytics.txt` | Whether Arnold's Autodesk Analytics is on (File > Settings > Renderers) |
| `renderer_folders.txt` | Where renderers are installed: the Arnold Folder and Houdini Folder of File > Settings > Renderers |
| `renderers/` | Your renderer definitions |
| `compounds/` | Your compound library |
| `recent.json` | File > Open Recent's list |
| `last_dir.txt` | The folder the file browser opened last |
| `script_editor_before_example.py` | What the Script Editor held before an example was opened in it |
| `clipboard.json` | The nodes copied last, for a later session: the system clipboard can lose them when the program that copied them closes |

## Limits

- No `--help` or `--version`: `xms --headless` with something missing or
  wrong says what, and the version is beside the name in the window.
