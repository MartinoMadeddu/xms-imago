# Glossary

The words Imago uses, in one place. Imago keeps one word for one thing.

## The graph

| Term | Meaning |
|---|---|
| **Operator** | A node of the Node Graph. It takes the scene coming in, changes it, and passes it on |
| **Node** | Any element of a graph: an operator, an ICE node, a MaterialX node |
| **Scene graph** | The Node Graph's top-level graph, which builds the scene |
| **Parameters** | An operator's settings, edited in the [Parameters](parameters.md) pane |
| **View flag** | Marks the operator whose result the Viewer, Scene Explorer and Primitive Inspector show. One operator always has it |
| **Bypass, Freeze, Ghost** | An operator's other flags: pass the input through, keep the result as it is, draw it as a grey wireframe. See [Node Graph](node-graph.md#operator-buttons) |
| **Compound** | Part of a graph packed into one reusable operator. See [Compounds](compounds.md) |
| **Backdrop** | A titled, coloured box behind operators, to group and label them |
| **Example** | A ready-made graph under **File > Examples** |
| **Data type colour** | The colour of a port and its wires, by the data they carry |

## The scene

| Term | Meaning |
|---|---|
| **Primitive** (prim) | An object in the USD stage: a mesh, a camera, a light, a group |
| **Shapes** | The Cube, Sphere and Grid operators' meshes |
| **Primitive Location** | The USD path where an operator puts what it makes, such as `/set/box1` |
| **Prims Location** | The tab listing which prims an operator works on. Paths may use `*`, `?` and `**`; empty means everything |
| **Edit Primitive** | The operator that changes prims already in the scene. A value changed there is an **override** |
| **Interactive Edit Session** | The operator that collects moves, hides and shows made in the Viewer on prims that no other operator owns |
| **Scene range** | A graph's first frame, last frame and rate |

## Geometry

| Term | Meaning |
|---|---|
| **Attribute** | Data stored on geometry, per element. Written to USD as primvars |
| **Context** | Where an attribute's values live: **Object** (one for the prim), **Point**, **Face** or **Corner** |
| **Intrinsic** | A value a prim has from its shape rather than stored, named `intrinsic:…` (`intrinsic:ptIndex`, `intrinsic:area`). Read only |

## Procedural

| Term | Meaning |
|---|---|
| **ICE** (ICreationEngine) | The operator that holds an ICE graph |
| **ICE graph** | A graph of nodes run over every point, face or corner. See [ICE graphs](ice.md) |
| **ISL** | The ICE Scripting Language. See [ISL](isl.md) |
| **Snippet**, **ISnippet** | ISL code: a Snippet node inside an ICE graph, or an ISnippet operator in the scene graph |
| **Resample** | How values read or written across contexts are combined: Average, Sum, Min, Max |

## Animation

| Term | Meaning |
|---|---|
| **Keyed** | A parameter set by frame. Its curve is a **channel**, its points are **keys** |
| **Curve Editor** | The pane that shapes channels. See [Keys, timeline and Curve Editor](keys.md) |
| **Local Animation** | An operator that keys the operator wired into it on frames of its own |
| **View in, view out** | The part of the range the timeline shows and plays |
| **Export Movie** | Writing the Viewer's animation to an MP4 |

## Shading and rendering

| Term | Meaning |
|---|---|
| **Material** | The operator making a simple material |
| **MaterialX** | The operator making a material from a MaterialX graph. See [MaterialX](materialx.md) |
| **Material Binding** | The operator that binds materials to prims |
| **Render Commons** | What is rendered, whatever renders it: camera, resolution, motion blur, output image |
| **Render Settings** | A renderer's own settings |
| **Render Variables** | Extra outputs (AOVs) a render writes, as USD RenderVars |
| **Render Command** | Runs a render command on the system when you press **Run** |
| **Renderer definition** | A file describing a renderer's settings for Imago |
| **Layer Break** | Write USD writes nothing above this point |
| **View, Display** | How the scene's colours are shown on screen, from the OpenColorIO config. See [Colour](colour.md) |
