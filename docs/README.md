# XMS | Imago Help

These pages are Imago's documentation: the website at
[martinomadeddu.github.io/xms-imago](https://martinomadeddu.github.io/xms-imago/),
and **Help > Documentation** in Imago. Each `##` heading below is a part of
the contents; each listed page is a page, and a page indented under another
sits under it.

## Getting started

- [Welcome](welcome.md): what Imago is and where to start
- [Download and install](install.md): builds, requirements, building from
  source
- [Your first scene](getting-started.md): a ten-minute tour on the
  trees-on-a-mountain example
- [Glossary](glossary.md): Imago's words in one place
- [About XMS | Imago](../README.md): the program, how it is built, credits

## Interface

- [Interface overview](interface.md): the window and its panes at a glance
  - [Panes and layouts](layout.md): docking, tabs, the Tools and Selection
    bars, saved layouts
  - [Node Graph](node-graph.md): adding, wiring and organising operators,
    backdrops
  - [Parameters](parameters.md): editing an operator, colours, Prims Location
  - [Viewer](viewer.md): selecting, handles, shading, the light and camera
    tools, attributes, Export Movie
  - [Scene Explorer and Primitive Inspector](scene-explorer.md): the scene
    as a tree and as a spreadsheet
  - [Files and variables](files.md): graphs, the file browser, `$` and `{}`
    variables
  - [Settings](settings.md): File > Settings, themes, `imago.env`
  - [Undo and History](undo.md): steps, branches, the History pane
  - [Viewer navigation](navigation.md): the navigation styles
- [Compounds](compounds.md): turning part of a graph into one reusable
  operator, promoting and referencing parameters

## Scene and USD

- [USD in Imago](usd.md): loading stages, modes, payloads, big stages,
  Alembic, volumes
  - [Gather Assets](gather.md): a shot's caches, camera and assets from a
    folder pattern or a manifest, versions, Refresh and Apply
  - [Shapes and instancing](shapes-and-instancing.md): Cube, Sphere, Grid,
    the Transform group, Merge, instancers
  - [Editing primitives](primitives.md): Set Attribute, Edit Primitive, the
    Interactive Edit Session, Reparent, Rename, Duplicate
  - [Collections and variants](collections-and-variants.md): named sets of
    prims, choosing and making variants
  - [Materials](materials.md): materials in the Viewer, Material, Material
    Binding
  - [Cameras and lights](cameras-and-lights.md): the Camera and Light
    operators, light linking
  - [Writing USD](write-usd.md): Write USD, frames, Flatten, Layer Break, the
    scene's axes and unit

## Modelling

- [Edit Poly](edit-poly.md): polygon modelling in one operator
- [Wrap](wrap.md): fitting a clean mesh onto a scan
- [UV](uv.md): unwrapping, islands, the UV Editor
- [Paint](paint.md): painting attributes on geometry
- [Groom](groom.md): curves grown on a skin: Interactive Groom, the groom operators, grooming in ICE, painted maps (being built)

## Procedural: ICE

- [ICE graphs](ice.md): per-point, per-face and per-corner work as nodes
  - [Reading and writing data](ice-data.md): Get Data, Set Data, contexts,
    intrinsics, lists
  - [Scattering and instancing](ice-scattering.md): reference inputs,
    Scatter on Surface, Add Points, the Instancer
  - [Places and neighbours](ice-places.md): Closest Point on Surface, Near
    Points, binding deformers
  - [ISL](isl.md): the ICE Scripting Language
  - [ISL functions](isl-functions.md): every ISL function, with examples
  - [ICE Node Reference](reference/ice-nodes.json): every ICE node

## Animation and characters

- [Keys, timeline and Curve Editor](keys.md): keying, the timeline, curves,
  Local Animation, Merge Animation
- [Clips and mocap](mocap.md): Load FBX, clip operators, writing FBX for an
  engine
  - [Characters and retargeting](retargeting.md): Characterize, Retarget,
    Reach, skin weights
  - [Body Collide](body-collide.md): keeping a captured character out of a
    set and out of itself
- [Rigging](rigging.md): guides, skeletons, binding and weights
  - [Rigging machines and creatures](rigging-machines.md): vehicles, gears,
    animal legs, chains

## Look development and rendering

- [MaterialX](materialx.md): materials as MaterialX graphs
- [Rendering](render.md): Render Commons, Render Settings, AOVs, motion blur
  - [Image Viewer and live rendering](image-viewer.md): rendering in Imago,
    IPR, layers, snapshots
  - [Rray](rray.md): Imago's built-in path tracer
  - [Renderers](renderers.md): setting up Arnold, renderer definitions
  - [Batch and farm rendering](render-farm.md): RenderNode, Render Command,
    the command line
  - [Images and compositing](image-operators.md): Load Image and the image
    operators
- [Colour](colour.md): OpenColorIO, views and displays

## Scripting

- [Python](python.md): scripting Imago with the `xms` module
- [Python reference](python-reference.md): every function and class of `xms`

## Reference

- [Node Reference](reference/nodes.json): every operator, its inputs,
  outputs and parameters
- [Menus](menus.md): every menu and item
- [Keyboard and mouse](shortcuts.md): every shortcut, by pane
- [Command line and environment](command-line.md): the `xms` command,
  environment variables, where settings are kept
- [Operators: specification](../XMS_CORE_OPS_SPEC.md): the operators Imago
  has and plans

## For developers

- [Architecture](../ARCHITECTURE.md): the program's parts and how they fit
- [Design philosophy](../DESIGN_PHILOSOPHY.md): how the program should work,
  and why
- [Vocabulary](dev/vocabulary.md): the words Imago uses, and why each was
  chosen
- [Geometry](dev/geometry.md): how geometry is held and passed between
  operators
- [Builds and releases](dev/releases.md): binaries, versions, making a
  release
- [Examples](dev/examples.md): examples kept out of the menu, the regression
  suite
- [Native Arnold](dev/arnold-native.md): how rendering with Arnold in Imago
  was built
- [Renderer definitions](dev/renderer-definitions.md): the plan behind
  renderer definition files
- [Native edits](dev/native-edits.md): a plan not yet agreed
- [The Python API plan](dev/python-api.md): the plan the `xms` module is
  built from
- [Compounds: the design](dev/compounds.md): definitions, instances,
  links and cooking
- [Body Collide: notes](dev/body-collide.md): how it works in full, and
  what was measured
- [Rigging: notes](dev/rigging.md): autofit, weights, and what was measured
- [MaterialX: notes](dev/materialx.md): the built-in library, the USD
  network, the checks before rendering
- [Rray: the plan](dev/rray.md): how Rray came into Imago, and what's next
- [Paint: the plan](dev/paint.md): Mesh Colors and what comes next for
  painting
- [Groom](dev/groom.md): planned, not built yet
- [Gather Database](dev/gather-database.md): planned, not built yet
- [Deadline](dev/deadline.md): planned, not built yet

## Release notes

- [Changes](../CHANGELOG.md): what changed in each version

Day-by-day changes are in [LOGS.md](../LOGS.md); how to work on Imago with an
AI assistant is in [LLM_instructions.md](../LLM_instructions.md). Links
between pages point to the `.md` files, and to headings by their anchor
(`cameras-and-lights.md#lights`), so they work on GitHub and in the HTML alike.
`cargo run -p xms-docs` makes the HTML in `docs/html`; `sh site/build.sh`
makes the website in `_site`.
