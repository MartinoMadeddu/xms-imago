# XMS | Imago Help

XMS | Imago is a node-based 3D application written in Rust, for Linux, macOS
and Windows. A scene is one graph of operators on USD, and nothing is baked:
change any operator and everything after it follows. It models, unwraps,
scatters, rigs, cleans motion capture, shades with MaterialX and renders with
Arnold or Rray, its own path tracer, live in the Viewer.

![Imago's window: a shot of Spring shaded in the Viewer, a rock moved, the
move a step of the Interactive Edit Session at the end of the Node
Graph](xms_edit_session.png)

## Start here

1. [Download and install](install.md) Imago, or build it from source.
2. Open an example: **File > Examples**, then a category. Each is a graph
   ready to look at, and a line under its header says what to look at. See
   [Examples](examples.md).
3. Learn the window: the [Interface](interface.md), its [Menus](menus.md),
   the [Keyboard and mouse](shortcuts.md), and how to move the Viewer's
   camera in the [navigation](navigation.md) style you know (Maya, Houdini,
   XSI, Blender, Max, Modo or Unreal).
4. Look up any operator in the [Node reference](reference/nodes.json): what
   it does, its inputs and outputs, every parameter with its default.

## What it does

| Area | Pages |
|---|---|
| The scene: USD stages, primitives, instancing, variants, edits made in the Viewer | [USD](usd.md) |
| Polygon modelling, fitting a base mesh to a scan, UVs and UDIMs, painting attributes | [Edit Poly](edit-poly.md), [Wrap](wrap.md), [UV](uv.md), [Paint](paint.md) |
| Procedural work over every point, face or corner, as nodes or code | [ICE graphs](ice.md), [ISL](isl.md), [ISL functions](isl-functions.md) |
| Reusable pieces of graph | [Compounds](compounds.md) |
| Clips, keys and curves, motion capture clean-up, collisions | [Animation and mocap](mocap.md), [Keys and the Curve Editor](keys.md), [Body Collide](body-collide.md) |
| Characters and machines rigged from guides | [Rigging](rigging.md) |
| Materials, lights, rendering in Imago or on a farm, colour | [MaterialX](materialx.md), [Rendering](render.md), [Rray](rray.md), [Colour](colour.md) |

## How Imago works

- **One graph, cooked.** Operators are nodes in the Node Graph, wired output
  to input. The **view flag** says which one the Viewer shows; what is
  upstream of it cooks, each operator again only when what it reads
  changes.
- **Edits go back to their operator.** A move made with the Viewer's handles
  is written into the operator that set the transform, or into the
  Interactive Edit Session at the end of the graph: the graph stays the
  scene. See [Interactive Edit Session](usd.md#interactive-edit-session).
- **Every change to the scene can be undone.** Each is a step in the History,
  with branches; the interface (camera, layout, playhead) is not. See
  [Undo](undo.md).
- **What you see is what is rendered.** The Viewer draws the scene the graph
  makes, and renders it live with Arnold or Rray from its menu at the top
  right. See [Rendering](render.md).

Imago's words, and why each was chosen over the ones other programs use, are
in the [Vocabulary](vocabulary.md).

## Help and feedback

- The source, and the place to report a problem:
  [github.com/MartinoMadeddu/xms-imago](https://github.com/MartinoMadeddu/xms-imago)
  ([issues](https://github.com/MartinoMadeddu/xms-imago/issues)).
- What changed in each version: [Changes](../CHANGELOG.md).
- The version you run is beside the name at the top left of Imago's window:
  click it to copy it, for a bug report.
