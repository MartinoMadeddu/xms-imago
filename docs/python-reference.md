# The Python API: reference

Every function and class of the `xms` module. For a start, and for what
the names and values are, read [the guide](python.md) first.

*Written from the module's docstrings, what `help()` shows in the Script
Editor: `cargo test --bin xms-imago python_reference -- --ignored` writes
it again. Do not edit it by hand.*

## Contents

- [The `xms` module](#the-xms-module): Graphs and operators, Frames, Variables, Types and compounds, In the window
- Classes: [`Node`](#node), [`Parm`](#parm), [`Job`](#job), [`Scene`](#scene), [`Prim`](#prim), [`Image`](#image), [`IceGraph`](#icegraph), [`IceNode`](#icenode), [`IceParm`](#iceparm), [`Variables`](#variables), [`Menu`](#menu), [`UndoGroup`](#undogroup)
- [Exceptions](#exceptions)

## The `xms` module

### Graphs and operators

#### xms.node(path)

The operator at `path`, or the scene graph itself for `"/"`.

**Args**

- `path`: The operator's path (`"/Merge1"`) or its name alone (`"Merge1"`); `"/"` is the scene graph, whose `create_node` makes operators.

**Returns**

- `Node`: The operator.

**Raises**

- `InvalidNode`: No operator has that path.

#### xms.nodes(type=None)

The scene graph's operators, in the order they were made.

**Args**

- `type`: Only operators of this type (`"LoadUSD"`, `"DomeLight"`), as `Node.type()` names them. All of them when None.

**Returns**

- `list[Node]`: The operators.

#### xms.selected_nodes()

The operators selected in the Node Graph.

Headless, nothing is selected: an empty list.

**Returns**

- `list[Node]`: The selected operators, the one shown in Parameters first.

#### xms.open(path)

Open a graph file in place of the graph there.

Its operators, ICE graphs, variables and Script Editor text replace the
current graph's; unsaved changes are lost. In the window, it is one step of
History.

**Args**

- `path`: The `.xms` file.

**Raises**

- `OperationFailed`: The file cannot be read.

#### xms.new()

Start a new, empty graph in place of the one there.

Unsaved changes are lost.

#### xms.save(path=None)

Save the graph.

The `on_save` callbacks run first; one of them raising stops the save.

**Args**

- `path`: The `.xms` file to save to. None: the file the graph was opened from or last saved to.

**Raises**

- `OperationFailed`: The graph has never been saved and no path is given, an `on_save` callback refused, or the file cannot be written.

#### xms.path()

The file the graph was opened from or last saved to.

**Returns**

- `str | None`: Its path; None for a graph never saved.

#### xms.undo_group(label)

Group changes into one step of History, as a `with` block.

```python
with xms.undo_group("Light rig"):
    ...
```

In the window, every change a script makes in one run is already one step
of History, so this changes nothing yet; it is there so scripts written
with it keep working when finer steps come.

**Args**

- `label`: The step's name in History.

### Frames

#### xms.frame()

The playhead's frame.

**Returns**

- `float`: The frame (whole unless the playhead is between frames).

#### xms.set_frame(frame)

Move the playhead to `frame`.

What is cooked from then on (`eval`, `scene`, `image` without a frame,
`execute`) is at that frame. In the window, the Timeline follows.

**Args**

- `frame`: The frame.

#### xms.frame_range()

The scene's frame range, as the Timeline and Settings > Scene have it.

**Returns**

- `tuple[int, int]`: The first and last frames.

#### xms.set_frame_range(start, end, fps=None)

Set the scene's frame range, and its rate when given.

**Args**

- `start`: The first frame.
- `end`: The last frame, not before `start`.
- `fps`: Frames a second (`24`, `25`, `23.976`; the NTSC rates are kept exact, 24000/1001). The rate is unchanged when None.

**Raises**

- `OperationFailed`: `end` is before `start`, or `fps` is not above 0.

#### xms.fps()

The scene's rate.

**Returns**

- `float`: Frames a second (`23.976…` for 24000/1001).

### Variables

#### xms.variables

The graph's own variables and `$JOB` (File > Variables), as
`xms.variables`.

They are saved with the graph, and every path parameter and `xms.expand`
puts them in. `JOB` is the graph's own `$JOB`, before the environment's.
`xms.variables["SHOT"]` reads one (`KeyError` when there is none),
`xms.variables["SHOT"] = "sh010"` sets one, `"SHOT" in xms.variables`
asks whether there is one.

```python
xms.variables["SHOT"] = "sh010"
xms.variables.set("SEQ", "sq01")
print(xms.variables.names(), "SHOT" in xms.variables)
```

#### xms.expand(text, frame=None)

Put the variables into `text`, as a path parameter does.

Every variable a path parameter knows is put in: `$JOB` and the graph's own
(File > Variables), `$GNAME` and `$GDIR` (the graph's file), `$F`, `$F4`
(the frame, padded), `$FSTART`, `$FEND`, `$FPS`, and the environment's.
Per-operator ones (`$OPNAME`) are not, there being no operator.

```python
xms.expand("$JOB/render/$SHOT/$GNAME.$F4.exr", frame=1001)
```

**Args**

- `text`: The text, variables written `$NAME` or `${NAME}`.
- `frame`: The frame for `$F`; the playhead's when None.

**Returns**

- `str`: The text with its variables put in.

### Types and compounds

#### xms.node_types()

The operator types `create_node` makes.

The add menu's entries without spaces (`Cube`, `LoadUSD`, `DomeLight`,
`Grade`), each once; compounds are listed by `compounds()`.

**Returns**

- `list[str]`: The types' names, in the add menu's order.

#### xms.compounds(context='scene')

The compound definitions in the library, by name.

`create_node` takes these names: `root.create_node("Frame Camera")` places
a scene compound, `ice.create_node(name)` an ICE one.

**Args**

- `context`: `"scene"` for the scene graph's compounds, `"ice"` for ICE graphs'.

**Returns**

- `list[str]`: Their names, sorted.

**Raises**

- `OperationFailed`: `context` is neither `"scene"` nor `"ice"`.

#### xms.ice_types()

The ICE node types `IceGraph.create_node` makes.

Each is the ICE add menu's entry with its words capitalised
(`ScatterOnSurface`, `RandomValue`, `GetData`, `Multiply`), then the ICE
compounds by their definitions' names.

**Returns**

- `list[str]`: The types' names.

### In the window

#### xms.on_node_created(type=None)

Call a function for every operator made from now on, as a decorator.

```python
@xms.on_node_created
def any_made(node): ...

@xms.on_node_created("LoadUSD")
def load_made(node):
    node.parm("location").set("/root/$OPNAME")
```

The function is called with the new `Node`, for operators made from the
add menu, the Tools bar, a paste or a script; not for those read from a
file. It is replaced when defined again (the same name in the same file),
so running a script twice does not call it twice. An error it raises is
printed to the Script Editor's output.

**Args**

- `type`: Only operators of this type (`"LoadUSD"`); all of them when used bare.

**Returns**

- The decorator (bare: the function itself).

#### xms.on_save(f)

Call a function before the graph is saved, as a decorator.

```python
@xms.on_save
def check_version(path):
    if "_v" not in path:
        raise xms.OperationFailed("Save with a version: _v###")
```

The function is called with the path the graph is about to be saved to,
from the window (File > Save) and from `xms.save`. Raising stops the save,
and the message is shown as the reason. It is replaced when defined again
(the same name in the same file).

**Args**

- `f`: The function, taking the path.

**Returns**

- The function itself.

#### xms.menu(name)

A menu of the window's menu bar, made when first asked for.

Scripts' menus come after Help, in the order they were first asked for.

```python
xms.menu("Studio").add("Publish", publish, shortcut="Ctrl+Shift+P")
```

**Args**

- `name`: The menu's name.

**Returns**

- `Menu`: The menu, to `add` items to.

## Node

An operator of the scene graph, or the scene graph itself.

Got with `xms.node("/Merge1")`, `xms.nodes()`, or made with
`xms.node("/").create_node("Cube")`. Two `Node`s are equal when they are the
same operator. An operator deleted (in the window, or by `destroy`) raises
`InvalidNode` when used.

```python
root = xms.node("/")
cube = root.create_node("Cube")
cube.parm("size").set(2)
cube.set_view_flag()
```

#### node.name()

The operator's name, unique in the scene graph (`Merge1`); empty for the
scene graph. `set_name` renames it.

**Returns**

- `str`: The name.

#### node.set_name(name)

Rename it. A name another operator has is numbered: `KeyLight`
becomes `KeyLight1`.

**Args**

- `name`: The new name, one word.

**Raises**

- `OperationFailed`: The name is empty.

#### node.path()

The operator's path: `/Merge1`, or `/` for the scene graph.

#### node.type()

The operator's type, as the add menu names it.

The type `create_node` takes to make another: `LoadUSD`, `Merge`,
`DomeLight` (one Light operator, of type Dome), `RenderSettings`; a
compound's definition name (`Frame Camera`).

**Returns**

- `str`: The type.

#### node.children()

The operators in it: the scene graph's, for `xms.node("/")`.

**Returns**

- `list[Node]`: The operators; empty for an operator.

#### node.create_node(type, name=None)

Make an operator in the scene graph.

Called on the scene graph (`xms.node("/")`). The operator is placed to
the right of the others in the Node Graph. `on_node_created` callbacks
run.

**Args**

- `type`: The add menu's name for it: `Cube`, `LoadUSD`, `Merge`, `DomeLight`, `RenderSettings`, `ICreationEngine`, `Grade`…; or a compound's definition name (`xms.compounds()`).
- `name`: Its name; its type's, numbered (`Cube1`), when None. A name taken is numbered.

**Returns**

- `Node`: The new operator.

**Raises**

- `OperationFailed`: No such type (the message suggests near names), or this is not the scene graph.

#### node.inputs()

What is wired into each of its inputs.

**Returns**

- `list[Node | None]`: For each input in order, the operator wired there, or None.

#### node.input_names()

Its inputs' names, in order (`Scene`, `Mask`; `Input 1`, `Input 2` on a
Merge).

**Returns**

- `list[str]`: The names.

#### node.outputs()

The operators its output is wired into.

**Returns**

- `list[Node]`: Each operator once.

#### node.set_input(input, node, output=0)

Wire an operator into one of its inputs, or unwire it.

A Merge grows an input when its last is wired, as in the window.

```python
merge.set_input(0, cube)
grade.set_input("Mask", roto)
merge.set_input(1, None)        # unwired
```

**Args**

- `input`: The input's number (from 0) or name (`"Scene"`).
- `node`: The operator wired in; None to unwire the input.
- `output`: Which of `node`'s outputs, from 0.

**Raises**

- `OperationFailed`: No such input or output, or the operator itself.

#### node.set_view_flag(on=True)

Set the view flag: what the Viewer shows and a headless render cooks.

Only one operator has it: setting it on one takes it off the other.

**Args**

- `on`: True to set it, False to take it off.

#### node.is_viewed()

Whether it has the view flag.

**Returns**

- `bool`: True when the Viewer shows it.

#### node.set_bypass(on=True)

Bypass the operator: what comes into its first input goes through
unchanged.

**Args**

- `on`: True to bypass, False to stop.

#### node.is_bypassed()

Whether it is bypassed.

**Returns**

- `bool`: True when bypassed.

#### node.destroy()

Delete the operator and its wires.

Its view flag goes to the operator its first input comes from, as in the
window. The `Node` raises `InvalidNode` from then on.

#### node.parms()

The names of its parameters reached from Python.

Each is a declared, stable name (`focal_length`, `translate`), not the
label in Parameters; a compound's are its promoted parameters' names.

**Returns**

- `list[str]`: The names, in Parameters' order.

#### node.parm(name)

One of its parameters, by name.

A parameter of several numbers is reached whole (`translate`) or by one
channel: `translate_x`, `translate_y`, `translate_z`; a colour's
`colour_r`, `colour_g`, `colour_b`, `colour_a`.

**Args**

- `name`: The parameter's name (`parms()` lists them).

**Returns**

- `Parm`: The parameter.

**Raises**

- `InvalidParm`: It has no parameter of that name (the message lists those it has).

#### node.parm_tuple(name)

A parameter of several values, as a whole: `parm_tuple("translate")`.

The same as `parm(name)` for a whole parameter; there for scripts
written
the Houdini way.

**Args**

- `name`: The parameter's name.

**Returns**

- `Parm`: The parameter.

**Raises**

- `InvalidParm`: It has no parameter of that name.

#### node.eval_parm(name, frame=None)

A parameter's value: `node.parm(name).eval(frame)` in one call.

**Args**

- `name`: The parameter's name, or one channel's (`translate_x`).
- `frame`: The frame; the playhead's when None.

**Returns**

- `The value`: a number, bool or str, or a list for several numbers.

**Raises**

- `InvalidParm`: No such parameter.

#### node.ice_graph()

Its ICE graph, for an ICE operator (`ICreationEngine`) or an `ISnippet`.

```python
ice = xms.node("ICreationEngine1").ice_graph()
scatter = ice.create_node("ScatterOnSurface")
```

**Returns**

- `IceGraph`: The graph, its nodes made, set and wired from Python.

**Raises**

- `OperationFailed`: It is not an ICE operator.

#### node.scene(frame=None)

Cook the scene it outputs, at a frame, for reading.

Cooked as Write USD cooks it (the USD stages it reads are read first),
without moving the playhead; the `Scene` keeps it as it was then.

```python
scene = xms.node("Merge1").scene(frame=1001)
for prim in scene.traverse(type="Mesh"):
    print(prim.path(), prim.bound())
```

**Args**

- `frame`: The frame; the playhead's when None.

**Returns**

- `Scene`: Its primitives.

**Raises**

- `OperationFailed`: It outputs nothing at that frame, or an image.

#### node.image(frame=None)

Cook the image an image operator outputs, at a frame, for reading.

```python
img = xms.node("Grade1").image(frame=1001)
rgba = img.pixels("R", "G", "B", "A")
```

**Args**

- `frame`: The frame; the playhead's when None.

**Returns**

- `Image`: Its pixels.

**Raises**

- `OperationFailed`: It outputs nothing at that frame, or a scene.

#### node.set_parms(values)

Set several parameters at once.

```python
cam.set_parms({"focal_length": 50, "f_stop": 2.8,
               "translate": (0, 1.7, 12)})
```

**Args**

- `values`: A dict of parameter names to values, as `Parm.set` takes them.

**Raises**

- `InvalidParm`: A name it does not have, or a value a parameter cannot hold. Those before it in the dict are set.

#### node.execute(frames=None, wait=True)

Run the operator: Write USD and Write Image write, Render Command
renders.

The graph is cooked at each frame, as File > Write does. With `wait`, it
returns when done; without, at once, the `Job` telling how it goes (in
the
window, a long write then does not freeze it).

```python
job = xms.node("WriteUSD1").execute(frames=range(1001, 1101))
print(job.exit_code(), job.log())
```

**Args**

- `frames`: Any iterable of frames (`range(1001, 1101)`, `[1001, 1100]`), written as one range from the lowest to the highest; the operator's own frames when None.
- `wait`: True to return when done.

**Returns**

- `Job`: The run.

**Raises**

- `OperationFailed`: It is not an operator that runs, or (waiting) the run failed: its log is in the message.

## Parm

A parameter of an operator, or one channel of one.

Got with `node.parm("focal_length")`, `node.parm("translate_x")` or
`node.parm_tuple("translate")`. Values are Python numbers, bools and
strings; a parameter of several numbers takes and gives a list or tuple; a
choice is set by its name.

```python
t = cam.parm_tuple("translate")
t.set((0, 1.7, 12))
t.set_keyframe(1001)
print(t.eval(frame=1050))
```

#### parm.name()

Its name, as `Node.parm` takes it (`focal_length`, `translate_x`).

#### parm.label()

Its label in Parameters (`Focal Length`).

#### parm.node()

The operator it belongs to.

**Returns**

- `Node`: The operator.

#### parm.eval(frame=None)

Its value as the operator sees it at a frame.

Keyed: the curve's value there. Referenced: the value it follows. Else
the
value set, or its default.

**Args**

- `frame`: The frame; the playhead's when None.

**Returns**

- A number, bool or str; a list for several numbers.

#### parm.set(v)

Set its value.

As in Parameters: keyed, it is keyed at the playhead with the value;
referenced, the parameter it follows is set.

```python
cam.parm("focal_length").set(35)
cam.parm("translate").set((0, 1.7, 12))
light.parm("type").set("Dome")
```

**Args**

- `v`: A number, bool or str; a tuple or list for several numbers; a choice by its name.

**Raises**

- `InvalidParm`: A value it cannot hold.

#### parm.set_keyframe(frame, value=None)

Key it at a frame.

```python
p.set_keyframe(1001, 0.0)
p.set_keyframe(1100)            # its value at 1100, keyed
```

Every number of a parameter of several is keyed. A light's or render
setting's value at its default is keyed too.

**Args**

- `frame`: The frame.
- `value`: The value: a number, or a tuple for several. Its value at that frame when None.

**Raises**

- `InvalidParm`: It is not a number (a string, a choice, a path), or `value` has the wrong count of numbers.
- `OperationFailed`: It follows another parameter: `unreference` it first.

#### parm.keyframes()

Its keys, in frame order.

**Returns**

- `list[tuple[float, value]]`: `(frame, value)` for each frame any of its numbers is keyed at; for several numbers the value is a list, each number at that frame.

#### parm.is_keyed()

Whether any of its numbers is keyed.

**Returns**

- `bool`: True when keyed.

#### parm.delete_keyframes(frame=None)

Delete its keys at a frame, or all of them.

With none left, it keeps the value it had at the playhead.

**Args**

- `frame`: The frame whose keys go; all of them when None.

#### parm.reference(other)

Make it follow another parameter, as Parameters' Reference does.

It takes the other's value from then on, at every frame, until
`unreference`. Number by number: a single number follows a single
number,
three follow three (`translate` follows another `translate`).

**Args**

- `other`: The parameter followed (of this operator or another).

**Raises**

- `InvalidParm`: Either is not a number, or their counts of numbers differ.
- `OperationFailed`: The reference cannot be made (the message says why).

#### parm.unreference()

Stop following another parameter, keeping the value it had.

#### parm.is_referenced()

Whether any of its numbers follows another parameter.

**Returns**

- `bool`: True when referenced.

#### parm.type()

The kind of value it holds.

**Returns**

- `str`: `bool`, `int`, `float`, `string`, or a tuple's kind and size: `float3`, `int2`, `colour3`, `colour4`.

#### parm.default()

Its default: the value a new operator of its type has.

**Returns**

- The default value.

#### parm.revert_to_default()

Set it back to its default, its keys and reference gone.

## Job

A write or render run by `Node.execute`.

```python
job = node.execute(wait=False)
...
job.wait()
print(job.exit_code(), job.log())
```

#### job.wait()

Wait for it to end.

**Raises**

- `OperationFailed`: It failed: its log is in the message.

#### job.done()

Whether it has ended.

#### job.exit_code()

How it ended: 0 when it went well, 1 when not; None while it runs.

#### job.log()

What it has said so far: one line per frame written, and any error.

## Scene

The scene an operator output at one frame: its primitives and the groups
above them, from `Node.scene`.

It is kept as it was cooked: changing the graph afterwards does not change
it. `len(scene)` is how many primitives it has (groups not counted).

```python
scene = xms.node("Merge1").scene(frame=1001)
print(len(scene), scene.paths())
rock = scene.prim("/root/island/rockA")
```

#### scene.frame()

The frame it was cooked at.

#### scene.prim(path)

The primitive at a path.

**Args**

- `path`: Its path (`/root/island/rockA`); a group's path gives the group.

**Returns**

- `Prim`: The primitive.

**Raises**

- `OperationFailed`: Nothing is at that path.

#### scene.has_prim(path)

Whether something is at a path.

**Args**

- `path`: The path.

**Returns**

- `bool`: True for a primitive or a group.

#### scene.traverse(root='/', type=None)

The primitives at and below a path, parents first.

Groups above the primitives are there too (type `Xform`, or their
stage's).

```python
for mesh in scene.traverse("/root/island", type="Mesh"):
    ...
```

**Args**

- `root`: Where to start; the whole scene for `"/"`.
- `type`: Only primitives of this USD type: `Mesh`, `BasisCurves`, `Points`, `Camera`, `DomeLight` (and the other lights), `Material`, `Volume`, `PointInstancer`, `Xform`.

**Returns**

- `list[Prim]`: The primitives, sorted by path.

#### scene.paths()

The paths of its primitives with geometry or a role of their own
(meshes,
curves, points, cameras, lights, materials…), not the groups above them.

**Returns**

- `list[str]`: The paths, as cooked.

#### scene.write_usd(file)

Write it to a USD file, as a renderer is given it.

One layer of what the operator output at its frame: geometry, cameras,
lights and materials as Imago writes them for Rray or Arnold; not a
flattening of the stages it read.

**Args**

- `file`: The `.usda` or `.usd` file.

**Raises**

- `OperationFailed`: The file cannot be written.

## Prim

One primitive of a `Scene`, or a group above some.

```python
rock = scene.prim("/root/island/rockA")
pts = rock.attribute("P")            # NumPy, N×3 float32
lo, hi = rock.bound()
```

#### prim.path()

Its path: `/root/island/rockA`.

#### prim.name()

The last part of its path: `rockA`.

#### prim.type()

Its USD type.

**Returns**

- `str`: `Mesh`, `BasisCurves`, `Points`, `Camera`, a light's (`DomeLight`, `RectLight`…), `Material`, `Volume`, `PointInstancer`, a render prim's (`RenderSettings`…); a group's `Xform` (or its stage's type).

#### prim.parent()

The group it is in.

**Returns**

- `Prim | None`: The group; None for a primitive at the root.

#### prim.children()

The primitives and groups directly below it.

**Returns**

- `list[Prim]`: Sorted by path.

#### prim.attribute_names()

The names `attribute` takes.

**Returns**

- `list[str]`: `P` (its points), `N` and `uv` when it has them, its primvars, then what Set Attribute set on it (`visibility`, `kind`…).

**Raises**

- `OperationFailed`: It is a group, which has no geometry.

#### prim.attribute(name)

An attribute's values.

Geometry comes as NumPy arrays of float32, one row per element:

- `P`: its points where they are drawn (world space, as the Primitive
  Inspector shows them), N×3. A mesh's, a curve's control points, a
```python
  point
```

  cloud's.
- `N`: normals, N×3.
- `uv`: texture coordinates, one per triangle corner, N×2.
- a primvar: N×width, or N for one number each.

What Set Attribute set (`visibility`, `kind`) comes as a Python value.

**Args**

- `name`: The attribute (`attribute_names()` lists them).

**Returns**

- numpy.ndarray, or a Python value.

**Raises**

- `OperationFailed`: It has no such attribute (the message lists those it has), it is a group, or NumPy cannot be imported.

#### prim.world_transform()

Where it is placed in the world.

**Returns**

- `numpy.ndarray`: 4×4, float64, for column vectors: `m @ (x, y, z, 1)` (the translation in the last column).

**Raises**

- `OperationFailed`: It is a group.

#### prim.bound()

Its bounding box where it is drawn (world space).

A group's is that of everything below it.

**Returns**

- `tuple | None`: `((xmin, ymin, zmin), (xmax, ymax, zmax))`; None with no points.

#### prim.point_count()

How many points it has (a curve's control points, a point cloud's
points).

**Returns**

- `int`: The count.

**Raises**

- `OperationFailed`: It is a group.

#### prim.purpose()

Its USD purpose: `default`, `render`, `proxy` or `guide`.

#### prim.visible()

Whether it is drawn: its `visibility` is not `invisible`.

## Image

The image an image operator output at one frame, from `Node.image`.

```python
img = xms.node("Grade1").image(frame=1001)
w, h = img.size()
rgba = img.pixels("R", "G", "B", "A")    # NumPy, h × w × 4 float32
```

#### img.frame()

The frame it was cooked at.

#### img.size()

Its size.

**Returns**

- `tuple[int, int]`: `(width, height)`, in pixels.

#### img.channel_names()

Its channels' names.

**Returns**

- `list[str]`: `R`, `G`, `B`, `A`, then any others (`diffuse.R`, `Z`).

#### img.colour_space()

The colour space its pixels are in: `ACEScg`, Imago's working space,
unless it was loaded in another and not converted.

#### img.pixels(*channels)

Its pixels, as a NumPy array.

```python
rgb = img.pixels("R", "G", "B")
print(rgb[0, 0])                  # the first row's first pixel
```

**Args**

- `*channels`: The channels wanted, by name; all of them when none.

**Returns**

- `numpy.ndarray`: height × width × channels, float32, the first row first, as stored.

**Raises**

- `OperationFailed`: No such channel (the message lists them), or NumPy cannot be imported.

## IceGraph

An ICE operator's graph, from `Node.ice_graph`.

```python
ice = xms.node("ICreationEngine1").ice_graph()
scatter = ice.create_node("ScatterOnSurface")
inst = ice.create_node("Instancer", "trees")
inst.set_input("Positions", scatter)
ice.root().set_input(0, inst)
```

Changes recook the ICE operator, as edits in its graph do in the window.

#### ice.owner()

The ICE operator it belongs to.

**Returns**

- `Node`: The operator.

#### ice.nodes()

Its nodes, the root among them.

**Returns**

- `list[IceNode]`: In the order they were made.

#### ice.node(name)

Its node of a name.

**Args**

- `name`: The node's name (`Scatter_on_Surface1`).

**Returns**

- `IceNode`: The node.

**Raises**

- `InvalidNode`: No node has that name.

#### ice.root()

Its root, Execution Ports: what is wired into it is what the graph does.

**Returns**

- `IceNode`: The root.

#### ice.create_node(type, name=None)

Make a node in the graph.

**Args**

- `type`: The ICE add menu's entry, its words capitalised: `ScatterOnSurface`, `RandomValue`, `GetData`, `SetData`, `Multiply`, `Instancer`, `Snippet`…; or an ICE compound's definition name. `xms.ice_types()` lists them.
- `name`: Its name; when None, its type's as the window names it (`Random_Value1`). A name taken is numbered.

**Returns**

- `IceNode`: The new node.

**Raises**

- `OperationFailed`: No such type (the message suggests near names).

## IceNode

A node of an ICE graph.

Its parameters are its settings (`seed`, `name`, `context`, `text`…), the
values of its inputs by their ports' names (`count`, `b`) and, for an ICE
compound, its promoted parameters. ICE has no keys: they are set, not
keyed or referenced.

```python
rand = ice.create_node("RandomValue")
rand.set_parms({"seed": 7})
mult = ice.create_node("Multiply")
mult.set_input(0, rand)
```

#### ice_node.name()

Its name, unique in its graph (`Random_Value1`).

#### ice_node.set_name(name)

Rename it.

**Args**

- `name`: The new name, kept to letters, digits and `_`.

**Raises**

- `OperationFailed`: Another node of the graph has that name.

#### ice_node.type()

Its type, as `IceGraph.create_node` takes it (`RandomValue`).

**Returns**

- `str`: The type.

#### ice_node.graph()

The graph it is in.

**Returns**

- `IceGraph`: The graph.

#### ice_node.input_names()

Its inputs' names, in order (`Positions`; the root's `Port 1`,
`Port 2`).

**Returns**

- `list[str]`: The names.

#### ice_node.output_names()

Its outputs' names, in order.

**Returns**

- `list[str]`: The names.

#### ice_node.inputs()

What is wired into each of its inputs.

**Returns**

- `list[IceNode | None]`: For each input in order, the node wired there, or None.

#### ice_node.set_input(input, node, output=None)

Wire a node into one of its inputs, or unwire it.

The root keeps one Execute port free, as in the window: wiring its last
adds another.

```python
inst.set_input("Positions", scatter)
ice.root().set_input(0, setter)
mult.set_input(1, None)            # unwired
```

**Args**

- `input`: The input's number (from 0) or name (`"Positions"`, or its Python name `"positions"`).
- `node`: The node wired in (of the same graph); None to unwire.
- `output`: Which of `node`'s outputs, by number or name; its first when None.

**Raises**

- `OperationFailed`: No such input or output, a node of another graph, or a node wired into itself.

#### ice_node.parms()

Its parameters' names.

**Returns**

- `list[str]`: Its settings, then its inputs' values by their ports' names, then (an ICE compound) its promoted parameters.

#### ice_node.parm(name)

One of its parameters.

**Args**

- `name`: The parameter's name (`parms()` lists them).

**Returns**

- `IceParm`: The parameter.

**Raises**

- `InvalidParm`: It has no such parameter.

#### ice_node.eval_parm(name)

A parameter's value: `node.parm(name).eval()` in one call.

**Args**

- `name`: The parameter's name.

**Returns**

- A number, bool or str, or a list for a vector or colour.

**Raises**

- `InvalidParm`: It has no such parameter.

#### ice_node.set_parms(values)

Set several parameters at once: `{"seed": 3, "count": 20000}`.

**Args**

- `values`: A dict of parameter names to values.

**Raises**

- `InvalidParm`: A name it does not have, or a value it cannot hold.

#### ice_node.destroy()

Delete it and its wires. The root cannot be deleted.

**Raises**

- `OperationFailed`: It is the root.

## IceParm

A parameter of an ICE node, from `IceNode.parm`.

#### ice_parm.name()

Its name, as `IceNode.parm` takes it.

#### ice_parm.node()

The ICE node it belongs to.

**Returns**

- `IceNode`: The node.

#### ice_parm.eval()

Its value.

**Returns**

- A number, bool or str, or a list for a vector or colour.

#### ice_parm.set(v)

Set its value, kept to the kind it holds: `2` sets a Float to 2.0,
`(0, 1, 0)` a Vector3, a name a choice (`"Point"` for a context).

**Args**

- `v`: The value.

**Raises**

- `InvalidParm`: A value it cannot hold.

## Variables

The graph's own variables and `$JOB` (File > Variables), as
`xms.variables`.

They are saved with the graph, and every path parameter and `xms.expand`
puts them in. `JOB` is the graph's own `$JOB`, before the environment's.
`xms.variables["SHOT"]` reads one (`KeyError` when there is none),
`xms.variables["SHOT"] = "sh010"` sets one, `"SHOT" in xms.variables`
asks whether there is one.

```python
xms.variables["SHOT"] = "sh010"
xms.variables.set("SEQ", "sq01")
print(xms.variables.names(), "SHOT" in xms.variables)
```

#### xms.variables.get(name)

A variable's value.

**Args**

- `name`: Its name, without `$`.

**Returns**

- `str | None`: Its value (it can hold other variables: `$JOB/assets`); None when there is no such variable.

#### xms.variables.set(name, value)

Make a variable, or give it a new value.

**Args**

- `name`: Its name: letters, digits and `_`, not starting with a digit.
- `value`: Its value; it can hold other variables (`$JOB/assets`).

**Raises**

- `OperationFailed`: Not a variable's name.

#### xms.variables.remove(name)

Delete a variable.

**Args**

- `name`: Its name.

**Returns**

- `bool`: True when there was one.

#### xms.variables.names()

The variables' names.

**Returns**

- `list[str]`: `JOB` first when set, then in the order they were made.

## Menu

A menu of the window's menu bar, from `xms.menu(name)`.

#### menu.add(label, f, shortcut=None)

Add an item to the menu, or replace the item of the same label.

```python
xms.menu("Studio").add("Publish Layout", publish_layout,
                       shortcut="Ctrl+Shift+P")
```

The function runs with the graph like any script, its output and errors
in
the Script Editor's output. The shortcut works when no field is being
typed
in.

**Args**

- `label`: The item's label.
- `f`: The function it calls, taking no arguments.
- `shortcut`: `Ctrl`, `Shift`, `Alt` and a key joined by `+` (`"Ctrl+Shift+P"`, `"Alt+F5"`); `Ctrl` is Cmd on a Mac.

**Raises**

- `OperationFailed`: `f` is not a function.

## UndoGroup

What `xms.undo_group(label)` gives: a `with` block grouping changes into
one step of History.

## Exceptions

All three are Python exceptions (`Exception`), caught as `xms.InvalidParm` and so on.

#### xms.OperationFailed

Something asked of Imago could not be done: a file not read or written, a type that does not exist, a run that failed. The message says what.

#### xms.InvalidNode

An operator or ICE node that is not there, or no longer: deleted, or a path that names nothing.

#### xms.InvalidParm

A parameter an operator does not have, or a value it cannot hold.
