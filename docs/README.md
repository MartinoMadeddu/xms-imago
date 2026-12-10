# XMS | Imago Help

These pages are the contents of Imago's documentation: the website at
[martinomadeddu.github.io/xms-imago](https://martinomadeddu.github.io/xms-imago/),
and **Help > Documentation** in Imago (the same pages, made on your machine).
Each `##` heading is a part of it, each page listed is a page, and a page
indented under another sits under it.

## Getting started

- [Welcome](welcome.md): what Imago is, and where to start
- [Download and install](install.md): the builds, what they need, building from
  source
- [About XMS | Imago](../README.md): the program, how it is built, credits
- [Examples](examples.md): ready-made graphs for every area of the program
- [Vocabulary](vocabulary.md): Imago's words, and the ones other programs use
  for the same things

## Interface

- [Interface](interface.md): dockable panes, saved layout, theme, primitive
  inspector, the file browser (sequences, UDIM), wires and selection in every
  graph, data type colours, Export Movie (the Viewer as an MP4), Settings
  - [Menus](menus.md): every menu and every item in it
  - [Keyboard and mouse](shortcuts.md): every key, by where it works
  - [Viewer navigation](navigation.md): the seven navigation styles, framing
    keys
  - [Undo](undo.md): what is undone, steps, branches, the History pane
- [Compounds](compounds.md): a piece of graph as one reusable operator, made
  from a selection with Make Compound, gone inside, saved as an `.icd` file
  definition in a library; promotion, references

## Scene and USD

- [USD](usd.md): composed stages, primitives and instancing, the Scene
  Explorer and the Viewer, volumes (Load VDB), Write USD, light linking,
  the Interactive Edit Session

## Modelling

- [Edit Poly](edit-poly.md): polygon modelling in one node
- [Wrap](wrap.md): one mesh's topology fitted onto another's shape, as R3DS
  Wrap does: landmarks found or set side by side, the scan aligned, the base
  wrapped
- [UV](uv.md): unwrapping, island editing, the UV Editor pane
- [Paint](paint.md): painting attributes on geometry, read in ICE for
  scatters, groom, crowds and deformers

## Procedural: ICE

- [ICE graphs](ice.md): Get Data, Set Data and maths run by the Execution
  Ports over every point, face or corner, compiled and run in parallel
  - [ISL](isl.md): the ICE Scripting Language, code run per point, face or
    corner in a Snippet node or an ISnippet: OSL's syntax with ICE's geometry
  - [ISL functions](isl-functions.md): every ISL function, with examples
  - [ICE node reference](reference/ice-nodes.json): every node of an ICE
    graph's Add menu, its inputs, outputs and settings, made from the program
    itself
- [Groom](groom.md): planned work, not built yet: curves planted, brushed,
  grown and modified

## Animation and characters

- [Animation and mocap](mocap.md): clips, the timeline, batch export to FBX
- [Keys and the Curve Editor](keys.md): keying any operator's numbers, the
  scene's range on the timeline, curves, tangents and infinity, Local
  Animation and Merge Animation
- [Body Collide](body-collide.md): keeping a captured character out of a set
  and out of itself
- [Rigging](rigging.md): guides fitted to a mesh, a deform skeleton for
  Unreal, HumanIK or Maya with joint limits, hard bind, envelopes, range of
  motion, delta mush and baked weights

## Look development and rendering

- [MaterialX](materialx.md): the MaterialX node library and the MaterialX
  operator, surfaces and volumes, renderers' own shaders as nodes
- [Rendering](render.md): Render Commons, Render Settings (Arnold, Rray,
  Custom, renderer definition files, AOVs, the Log tab), Render Variables;
  rendering with Arnold in Imago (IPR, every AOV in the Image Viewer, in the
  Viewer), snapshots, renderers found on this machine; the xms command line
  for farms
  - [Rray](rray.md): Rray, the pure-Rust path tracer, rendering in Imago, on
    its way to being Imago's native renderer; its own command line and viewer
    at [rust-rray](https://github.com/MartinoMadeddu/rust-rray)
- [Colour](colour.md): OpenColorIO, `$OCIO`'s config or Imago's own, the
  Viewer's and the Image Viewer's displays and views

## Scripting

- [Python](python.md): scripting Imago in Python: the Script Editor,
  `xms --python`, startup scripts, operators and parameters, keys, reading
  scenes and images, ICE graphs, menus, recipes
- [Python reference](python-reference.md): every function and class of the
  `xms` module, its arguments, what it returns and raises

## Reference

- [Node reference](reference/nodes.json): every operator of the Add menu, its
  inputs, outputs and parameters, made from the program itself
- [Command line and environment](command-line.md): the `xms` command, the
  environment variables Imago reads, where it keeps its settings
- [Operators: specification](../XMS_CORE_OPS_SPEC.md): the operators Imago
  has and plans, as specified

## For developers

- [Geometry](geometry.md): how geometry is held and passed between nodes, and
  how edits are found. For anyone writing a node
- [Architecture](../ARCHITECTURE.md): the program's parts and how they fit
- [Design philosophy](../DESIGN_PHILOSOPHY.md): how the program should work,
  and why
- [Builds and releases](releases.md): where the binaries come from, versions,
  making a release
- [Native Arnold](arnold-native.md): the plan behind rendering with Arnold in
  Imago, its steps and findings
- [Renderer definitions](renderer-definitions.md): the plan behind renderer
  definition files
- [Native edits](native-edits.md): a plan not yet agreed: what Imago computes
  sent to the renderer natively
- [The Python API plan](python-api.md): the plan the `xms` module is built
  from, its steps and what is still to come
- [Gather Database](gather-database.md): planned, not built yet: one operator
  asking a pipeline what belongs to a shot and bringing it in
- [Deadline](deadline.md): planned, not built yet: submitting from the
  RenderNode to a Deadline 10 farm

## Release notes

- [Changes](../CHANGELOG.md): what changed in each version, and what is not
  released yet

What changed and when, day by day, is in [LOGS.md](../LOGS.md); how to work on
Imago with an AI assistant in [LLM_instructions.md](../LLM_instructions.md).
A link on these pages to another page is to its `.md` file, and to a heading
by its anchor as GitHub writes it (`usd.md#big-stages-boxes-first`), so it
works on GitHub and in the HTML alike. `cargo run -p xms-docs` makes the HTML
in `docs/html`, `sh site/build.sh` the website in `_site`.
