# Scene Explorer and Primitive Inspector

The **Scene Explorer** shows the scene as a tree of prims. The **Primitive
Inspector** shows the selected prims' data as a spreadsheet. Both show the
scene of the operator with the View flag, unless the tab is set to follow
something else (see [What a tab follows](layout.md#what-a-tab-follows)).

## Scene Explorer

![The Scene Explorer with the forest's instancer opened](img/scene-explorer.png)

| To | Do this |
|---|---|
| Select a prim | Click its row. **Ctrl**+click or **Shift**+click to add |
| Bring the selected prim into view | **F**, which also opens the rows above it |
| Edit the selected prims | **Enter** adds an Edit Primitive on them |
| Load or unload a payload | Right-click the row |
| Choose a variant | Right-click the row, **Variant Select** |
| Change how the Viewer draws a prim | Right-click the row, **Draw in the Viewer as** Geometry, Bounding Box or Origin |

A point instancer lists its instances only when you open its **Instances**
row. Prims from several stages at one path show as one row.

### What the Viewer draws

Opening and closing rows decides what the Viewer draws in full:

- A **closed** prim is drawn as one box around everything below it.
- An **open** prim leaves the choice to its children. A mesh, curves or points
  prim whose parent is open is drawn as geometry.
- The tick box at the right of a row draws that prim and everything below it
  as geometry.
- **Show all geometry**, in the header, draws everything.

Opening and closing rows never cooks the graph again.

### Purposes

The **guide**, **proxy** and **render** toggles in the header choose which
purposes are drawn. By default proxies are shown and guides and render
geometry are hidden. Render geometry with no proxy is drawn as its box, so
nothing goes missing. Prims with no purpose are always drawn.

## Primitive Inspector

![The Primitive Inspector's Properties tab on the ground mesh: each property, its value and where it comes from](img/scene-explorer-inspector.png)

| Tab | Shows |
|---|---|
| **Point**, **Edge**, **Face**, **Corner**, **Object** | The geometry's attributes in that context, then its intrinsic values. **Show** chooses All, Stored or Intrinsics. The number in brackets is how many attributes the context holds |
| **Properties** | The selected prims themselves, with where each value comes from |
| **Joint**, **Bone** | A clip's joints and bones at the current frame |

The geometry is only read when a geometry tab is open, so a huge stage costs
nothing until then.

### The Properties tab

| Row | Shows |
|---|---|
| **type**, **purpose**, **material:binding**, **visibility** | The prim's own, or inherited from above |
| **Local Transform** | Its transform under its parent, as T, R and S |
| **Parent to World**, **Local to World** | Its parent's and its own world transform |
| Constant primvars | Renderer settings such as `primvars:arnold:subdiv_iterations`, its own or inherited from a prim above (`inherited: /group`). The nearest prim above wins |
| Mesh schema values | `subdivisionScheme`, `interpolateBoundary`, `orientation` and others. When the file doesn't set them, USD's default, marked **schema default** |

The **From** column says where each value comes from: the file, an operator,
or a prim above. Right-click a row and choose **Go to Operator** to select the
operator that set it.
