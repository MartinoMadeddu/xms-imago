# Batch and farm rendering

For sequences, other renderers and farms, Imago either renders a saved graph
without its window, or writes the scene as a USD layer for another renderer to
read.

| To | Use |
|---|---|
| Render a range with Rray or Arnold, from the graph | A **RenderNode** in Imago Render mode, or `xms --headless --render` |
| Write the scene for another renderer or a farm | A **RenderNode** in Scene Description mode, a **Write USD**, or `xms --headless --write` |
| Run husk, kick or any command on that layer | A **Render Command**, or `xms --headless --run` |

## RenderNode

**RenderNode** (Add menu, **System Commands**) renders what comes into it when
**Local Submit** is pressed, or from the command line; never while the graph
cooks. Its inputs are merged as Merge's.

| Parameter | Does |
|---|---|
| **Mode** | **Imago Render**: Rray or Arnold, as the Render Settings say, to the products' files. **Scene Description**: the scene written as a `.usda` layer (`$GDIR/$OPNAME.usda`) for another command |
| **Frames** | Scene Range, Current Frame, or Custom (Start, End, Step) |
| **Local Submit** | Renders, in the background, the graph **as saved**: save first |

## Render Command

**Render Command** (Add menu, **System Commands**, drawn as a green-on-black
terminal) runs a command line: husk on the layer a Write USD writes, say.

```
… ─► Render Settings ─► Write USD ─► Render Command
```

It runs only when **Run** is pressed.

![A Render Command running husk, its Console tab showing the output](img/render-farm-command.png)

| Parameter | Does |
|---|---|
| **Write First** | Writes the Write USD's layer before running (on) |
| **Make Output Folders** | Makes the folders the render products write to (on) |
| **Command** | The command line. **Presets**: husk with Karma CPU or XPU, husk with Arnold, one husk per frame, Arnold's kick, and `echo` to try the variables |
| **Frames** | The scene's range, or a custom one |
| **Run Per Frame** | Runs the line once per frame. Off: once for the whole range (husk renders ranges itself) |
| **Folder**, **Environment** | Where it runs, and variables added for it (`HOUDINI_PATH`, licences) |

The line under Command shows it with its variables put in:

| Variable | Is |
|---|---|
| `{usd}` | The layer of the Write USD above it |
| `{delegate}`, `{renderer}`, `{settings}`, `{camera}` | From the Render Settings and Render Commons above it |
| `$F`, `$F4`… | The frame being rendered, padded to that many digits |
| `$FSTART`, `$FEND`, `$N` | The run's frames |
| `$JOB`, `$GNAME`, `$OPNAME`… | Imago's variables: see [Variables](files.md#variables) |

Put quotes around `"{usd}"` for paths with spaces. The program must be on the
`PATH` Imago started with, or given by its full path.

The **Console** tab shows what it prints: errors and warnings in amber, the
last 400 lines, with **Copy**. Its progress is read from the percentages the
command prints. **Stop**, or closing Imago, ends the command and everything it
started.

## The command line

The `xms` command renders, writes or runs a saved graph without its window:

```
xms --headless scene.xms --render 1-100    render in Imago (Arnold or Rray)
xms --headless scene.xms --write 1-100     the Write USD nodes write
xms --headless scene.xms --run 1-100       the Render Command nodes run
xms --headless scene.xms --tx              .tx files of the scene's textures
```

All options are in [Command line and environment](command-line.md).

- **`--render`** cooks the graph frame by frame, as in the window, and renders
  each frame in Imago's process. Nothing is cached between frames, and only a
  light temporary layer is written.
- **`--write`** writes each Write USD's layer, for another renderer or a farm.
- **`--run`** runs each Render Command and waits for it.
- **`--tx`** makes Arnold's `.tx` textures, only where the texture is newer.

## On a farm

- Use one task per frame, or per chunk (`--render 1-10`) when the graph is
  heavy, so Arnold, textures and stages load once per chunk.
- Run `--tx` once before the job, so the machines don't all make the same
  `.tx` files.
- Imago prints a progress line after each frame, `Imago progress: 40%`: use
  `Imago progress: (\d+)%` as the farm manager's progress pattern.
- It exits with 0 when everything was written, 1 when anything failed.
- An ICE graph that depends on earlier frames (a simulation) cooks from the
  start on each task: write it out with `--write` first, or render it as one
  chunk.

## Limits

- Render Commands can't be queued, or sent to a farm from Imago yet.
- A husk render isn't streamed into the Viewer.
