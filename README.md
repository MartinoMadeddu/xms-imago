# About XMS | Imago

![The XMS | Imago icon](assets/icon.png)

XMS | Imago is a node-based 3D application written in Rust. A scene is one
graph of operators on USD, and nothing is baked: change any node and
everything after it follows.

Developed to have a fast, easy to build application that can run on all main
OSs, non destructive procedural workflow with USD scene at its core with
advanced crossdata manipulation access via the Integrated Creation Engine (ICE)
and fast mocap processing tools.

<p><img src="docs/xms_edit_session.png" width="100%" alt="A shot of Spring
shaded, a rock moved in the Viewer: the move is a step of the Interactive Edit
Session at the end of the Node Graph, its Parameters open over the graph"></p>

<p><img src="docs/xms_front.png" width="49%" alt="The same shot in two
Viewers: Arnold rendering live through the shot's camera on the left, Hidden
Line Removal on the right, the Operators bar down the left and the Selection
Tool bar down the right, the Node Graph below">
<img src="docs/xms_3split_layout.png" width="49%" alt="The same shot in the
three-split layout: the forest seen through the shot's camera in the Viewer,
its stage in the Scene Explorer, and Render Commons' Parameters on the
right"></p>

The scene is a shot of [Spring](https://studio.blender.org/projects/spring/pages/about/),
© Blender Studio, under CC BY 4.0, as USD: from the [USD Working Group's
Sample Assets](https://lf-aswf.atlassian.net/wiki/spaces/WGUSD/pages/11274584/Sample+Assets),
downloaded from
[download.blender.org/institute/sybren/usd](https://download.blender.org/institute/sybren/usd/).

## Structure

One program, a few crates of its own, and open libraries under them.

- **The Scene Graph:** operators on a USD scene, each cooked when what it reads
  changes and kept between frames.
- **ICE:** graphs per point, face or object, compiled into plans and run over
  attribute columns in parallel batches.
- **ISL:** ICE as code, OSL's syntax with ICE's attributes, compiled into
  the same plans as the nodes. See [ISL](docs/isl.md).
- **Compounds:** part of a graph packed into one operator or ICE node,
  parameters promoted, kept in a library. See [Compounds](docs/compounds.md).
- **Editing in the Viewer:** the Selection bar and handles, as XSI and
  Maya have them; a move goes back to the operator that set it.
- **Inspection:** the Primitive Inspector lists a prim's every value, its
  local and world transforms among them, with the operator that set each.
- **Paint:** attributes painted in the Viewer, read in ICE for scattering
  and instancing. See [Paint](docs/paint.md).
- **Edit Poly:** a whole modelling session in one node.
- **Rigging-Mocap:** procedural rigging, and ragdoll mo-cap clean up.
- **The Viewer and the Image Viewer:** wgpu, colour managed with OpenColorIO.
- **Images:** 2D operators in the graph: load, grade, merge, reformat and
  write. See [Images and compositing](docs/image-operators.md).
- **[Display Attribute](docs/viewer.md#showing-attributes):** any
  attribute drawn over the prims in the Viewer: ramps, colours, lines, labels.
- **Rendering:** UsdRender prims from the graph; Arnold and
  [Rray](docs/rray.md), our path tracer, live in Imago, others by command line.
- **Shading:** MaterialX graphs, surfaces and volumes, with a renderer's own
  shaders as nodes (Arnold's, from its SDK); OpenVDB volumes as USD Volumes.

Its crates:

- `xms-scene`: the scene, USD-shaped, path-keyed and time-sampled, with change
  tracking.
- `xms-usd`: USD stages into that scene.
- `xms-geo`: the geometry, a topology and typed attribute columns, shared
  copy-on-write.
- `xms-ice`: the ICE engine, and ISL.
- `xms-matx`: the MaterialX node libraries, and renderers' shaders as nodes.
- `xms-image`: renders and images as layers of float channels, and the
  snapshots both viewers share.
- `xms-render`: rendering in Imago: the renderer interface, live edits by prim
  path, the pixels as they come, and the Arnold backend.
- `xms-rray`: Rray behind that interface.
- `xms-alembic`: Alembic caches.
- `xms-colour`: colour management.
- `ragdoll`: collision cleanup for motion capture.
- `xms-docs`: these pages.

Built on:

- [egui](https://github.com/emilk/egui) for the interface, and
  [wgpu](https://wgpu.rs) for the Viewer.
- [openusd](https://github.com/MartinoMadeddu/openusd), pure-Rust OpenUSD
  (Imago's fork).
- [ocio](https://crates.io/crates/ocio), pure-Rust OpenColorIO.
- [rayon](https://github.com/rayon-rs/rayon), to use every core.
- [OpenVDB-rs](https://github.com/OxidePicturesAlliance/vdb), a Rust port of
  OpenVDB, to read VDB files.
- [kiddo](https://github.com/sdd/kiddo), k-d trees, for ICE's Near Points.
- [ufbx](https://github.com/ufbx/ufbx) for FBX, and
  [image](https://github.com/image-rs/image) for PNG, JPEG, OpenEXR and more.
- [Rray](https://github.com/MartinoMadeddu/rust-rray), Martino's pure-Rust
  path tracer (USD, MaterialX, OpenPBR), built into Imago. It has its own
  command line (`rray scene.usda -o beauty.exr`) and viewer (`rray-gui`).
- [Arnold](https://www.autodesk.com/products/arnold), loaded from your SDK
  when Imago runs (nothing to build against it), to render in Imago.
- Houdini's husk, to render through a Render Command.

## The command line

```
xms                                        the window
xms scene.xms                              the window, the scene opened
xms --headless scene.xms --render 1-100    render in Imago (Arnold or Rray)
xms --headless scene.xms --write 1-100     write the scene (Write USD nodes)
xms --headless scene.xms --run 1-100       run the Render Command nodes
xms --headless scene.xms --tx              make .tx files of the textures
```

`--render` cooks the graph frame by frame, ICE deformers included, and renders
each frame in Imago's process with the renderer the Render Settings name:
Arnold, loaded once, the deformed points sent in memory; or Rray. No scene
description is kept, and the images are the Render Settings' products. `--write` and `--run` write the scene for husk,
kick or a farm through the graph's Write USD and Render Command nodes. Frames
are `12`, `1-100` or `1-100x2`; `--node NAME` picks one node. For a farm it
prints `Imago progress: 40%` lines and ends with code 1 when anything failed.
See [The xms command line](docs/render-farm.md#the-command-line).

**Rray** needs nothing: it is built in. **Arnold** is loaded from your Arnold
SDK when Imago runs, nothing to build:
set its folder in File > Settings > Renderers (or `$ARNOLD_PATH`). On Linux,
Imago puts the SDK's `bin` on the library path itself, as Arnold's plugins
need. Without a licence, Arnold's images are watermarked.

## Python (in progress)

A Python API is being built, a step at a time: the `xms` module, after
Houdini's `hou` and Nuke's `nuke`. Imago ships with its own Python 3.13 (the
VFX Reference Platform's for CY2026), nothing to install, and runs scripts
without a window,

```
xms --python publish.py -- sh010           a script, its arguments after --
```

and in the window: a Script Editor (Window > Script Editor), startup
scripts (`~/.xms/init.py`, `$JOB/xms/init.py`, `XMS_PYTHONPATH`),
callbacks on new operators and saves, and menus of your own. Operators are
made, wired, set, keyed and referenced by their parameters' Python names;
graphs opened and saved; Write USD, Write Image and Render Command run; an
operator's scene and image read, attributes and pixels as NumPy arrays;
ICE graphs built and compounds placed; five example scripts under File >
Examples > Python. A `pip` module comes next. How to use it:
[Python](docs/python.md); every function: [the
reference](docs/python-reference.md).

## Get it

- **Documentation and website:** [martinomadeddu.github.io/xms-imago](https://martinomadeddu.github.io/xms-imago/):
  the user guide, and a page for every operator.
- **Download:** binaries for Linux, macOS (Apple silicon) and Windows on the
  [Releases page](https://github.com/MartinoMadeddu/xms-imago/releases): the latest
  release (a version, for example 0.2.0), or the newest build of `main` (a
  pre-release, "Build N"). See [Builds and releases](docs/dev/releases.md) and the
  [changelog](CHANGELOG.md).
- **Offline:** the same pages as Markdown in [docs/](docs/README.md), or
  **Help > Documentation** in Imago.

## How to build

```
git clone https://github.com/MartinoMadeddu/xms-imago
cd xms-imago
./build.sh          # Linux
./build-macos.sh    # macOS
build.bat           # Windows
```

On an Intel Mac there is no download, but `./build-macos.sh` builds Imago
there as on Apple silicon.

Each script installs whatever the build needs and is missing, every time,
builds, and starts Imago: the system packages, Xcode's command line tools or
Visual Studio's C++ Build Tools, Rust with rustup (brought up to date when
older than Imago needs), ffmpeg. `--no-run` builds without starting it,
`--debug` makes a debug build, and `--no-build` only installs.

By hand, with [Rust](https://rustup.rs) 1.96 or newer (`rustup update` brings
it), `cargo run --release`; on Ubuntu or Debian, first:

```
sudo apt install build-essential pkg-config libasound2-dev libudev-dev libx11-dev libxkbcommon-x11-0
```

Export Movie needs [ffmpeg](https://ffmpeg.org) on the PATH. `cargo test
--release` runs the tests, and `cargo run -p xms-docs` makes the HTML
documentation in `docs/html`.

## Credits

XMS | Imago was created by [Martino Madeddu](https://github.com/MartinoMadeddu)
and developed by [Simon Legrand](https://github.com/srlegrand) and [Martino
Madeddu](https://github.com/MartinoMadeddu).

The example files' authors and licences are in
[examples/CREDITS.md](examples/CREDITS.md). ICE's noises are ported from
[Open Shading Language](https://github.com/AcademySoftwareFoundation/OpenShadingLanguage),
Copyright (c) 2009-present Contributors to the Open Shading Language project,
BSD-3-Clause (the licence is in `crates/xms-ice/src/noise.rs`). The icons are
[Phosphor Icons](https://phosphoricons.com), Regular, Light and Fill weights, MIT
(the licence is in `assets/fonts/Phosphor-LICENSE.txt`). Paint's Mesh Colors
are Cem Yuksel, John Keyser and Donald H. House's ([the
papers](https://www.cemyuksel.com/research/meshcolors/); see
[Paint](docs/dev/paint.md#credits)).
