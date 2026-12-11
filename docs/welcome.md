# Welcome to XMS | Imago

Imago is a node-based 3D application for Linux, macOS and Windows. You build
a scene as a graph of operators on USD, and nothing is baked: change any
operator and everything after it updates. Imago models, unwraps, scatters,
rigs, cleans up motion capture, shades with MaterialX, and renders with
Arnold or Rray, its own path tracer, live in the Viewer.

![A shot of Spring in Imago: a rock moved in the Viewer, the move a step of the Interactive Edit Session in the Node Graph](xms_edit_session.png)

## Start here

1. [Download and install](install.md) Imago.
2. Follow [Your first scene](getting-started.md), a ten-minute tour.
3. Open **File > Examples**: ready-made graphs for every area, each saying
   what to look at.
4. Learn the [Interface](interface.md) and pick your
   [navigation style](navigation.md).
5. Look up any operator in the [Node Reference](reference/nodes.json).

## How Imago works

- **The graph is the scene.** Operators are wired output to input in the
  Node Graph. The operator with the **View** flag is what the Viewer shows.
  An operator cooks again only when something it reads changes.
- **Edits go back into the graph.** Moving a prim with the Viewer's handles
  writes the move into the operator that made it, or into an Interactive
  Edit Session at the end of the graph. See
  [Interactive Edit Session](primitives.md#interactive-edit-session).
- **Every change to the scene can be undone,** with branches. See
  [Undo and History](undo.md).
- **What you see is what renders.** The Viewer can render the scene live with
  Arnold or Rray. See [Rendering](render.md).

## What it does

| Area | Pages |
|---|---|
| USD stages, primitives, instancing, variants, materials, cameras and lights, writing layers | [USD in Imago](usd.md) |
| Polygon modelling, fitting a mesh to a scan, UVs, painting attributes | [Edit Poly](edit-poly.md), [Wrap](wrap.md), [UV](uv.md), [Paint](paint.md) |
| Procedural work per point, face or corner, as nodes or code | [ICE graphs](ice.md), [ISL](isl.md) |
| Reusable pieces of graph | [Compounds](compounds.md) |
| Keys, curves, motion capture, retargeting, collisions | [Keys](keys.md), [Clips and mocap](mocap.md), [Retargeting](retargeting.md), [Body Collide](body-collide.md) |
| Characters and machines rigged from guides | [Rigging](rigging.md) |
| Materials, lights, rendering, colour | [MaterialX](materialx.md), [Rendering](render.md), [Rray](rray.md), [Images](image-operators.md), [Colour](colour.md) |
| Scripting | [Python](python.md) |

## Help and feedback

- Report a problem at
  [github.com/MartinoMadeddu/xms-imago/issues](https://github.com/MartinoMadeddu/xms-imago/issues).
- The version you run is next to the name at the top left of the window.
  Click it to copy it into a bug report.
- What changed in each version: [Changes](../CHANGELOG.md).
