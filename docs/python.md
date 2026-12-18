# Python

Imago is scripted in Python through the `xms` module: build and change
graphs, set and key parameters, read the scenes and images operators put
out, build ICE graphs, write and render, and add your own menus.

This page is how to use it. Every function and class, with its arguments,
what it returns and what it raises, is in the [Python
reference](python-reference.md).

![The Script Editor: a script building a scene, its output below](img/python-script-editor.png)

## Running a script

| Where | How |
|---|---|
| **In the window** | The **Script Editor** (**Window > Script Editor**; ⧉ opens it in a window of its own) |
| **Without the window** | `xms --python script.py -- args` |
| **At startup** | An `init.py` in one of the startup folders (below) |

**In the Script Editor:**

| To | Do this |
|---|---|
| Run the selection, or everything | **Ctrl+Enter**, or ▶ **Run** |
| Run everything | **Run all** |
| Open a file | **Load** |
| Try an example | **File > Examples > Python** |

- `xms` is already imported, and what one run defines the next one sees: run
  a function's `def` once, then call it.
- What a script prints, and an error's traceback, show in the output below.
- A run is one undo step: **Ctrl+Z** undoes everything it changed.
- The text is saved with the graph.

**Without the window:**

```sh
xms --python publish.py -- sh010 1001 1100
```

- The script runs on a graph of its own, empty until it calls
  `xms.open(path)`; nothing is drawn.
- What comes after `--` is `sys.argv[1:]`: here `["sh010", "1001", "1100"]`.
- The exit code is 0 when it ends well, 1 when it raises (the traceback is
  printed), or the number given to `sys.exit(n)`: a farm or pipeline step
  can tell.

**At startup:** when the window opens, these run in order, each on its own:

1. `~/.xms/init.py`
2. `$JOB/xms/init.py`
3. `init.py` in each folder of `XMS_PYTHONPATH` (separated as `PATH` is)

Each folder is put on `sys.path` first, so an `init.py` can import the
modules beside it. This is where a studio's callbacks and menus go. One that
raises is told in the Script Editor's output, and the next one runs.

## The Python Imago ships with

- **Python 3.13 and NumPy 2.3** (the VFX Reference Platform for 2026), in
  `python/` beside the program. Nothing to install.
- Python starts only when a script runs or there is a startup script:
  opening Imago is no slower for it. The title shows which Python it has:
  `XMS | Imago 0.6.8 - py3.13`.
- **Other packages:** put them in a folder on `XMS_PYTHONPATH` (or
  `PYTHONPATH`), installed with the shipped Python's own pip, so they are
  built for it:

  ```sh
  <imago>/python/bin/python3 -m pip install --target ~/xms-packages requests
  export XMS_PYTHONPATH=~/xms-packages
  ```

  On Windows, `<imago>\python\python.exe -m pip …`, and
  `set XMS_PYTHONPATH=…`.

## A first script

```python
import xms

root = xms.node("/")                       # the scene graph
cube = root.create_node("Cube")            # Cube1
cube.parm("size").set(2)

move = root.create_node("Transform", "Lift")
move.set_input(0, cube)
move.parm("translate").set((0, 1, 0))
move.parm("translate_y").set(3)            # one channel of it

merge = root.create_node("Merge")
merge.set_input(0, move)
merge.set_view_flag()                      # what the Viewer shows

print([n.name() for n in xms.nodes()])     # ['Cube1', 'Lift', 'Merge1']
```

Run in the Script Editor, the operators appear in the Node Graph and the
Viewer shows the lifted cube. Ctrl+Z takes it all away.

## Operators

- **The scene graph** is `xms.node("/")`; its `create_node(type, name)`
  makes operators. An operator is found by its path or its name:
  `xms.node("/Merge1")`, `xms.node("Merge1")`.
- **Types are the add menu's names**, without spaces: `Cube`, `LoadUSD`,
  `Merge`, `Transform`, `Camera`, `DomeLight`, `RenderSettings`,
  `WriteUSD`, `ICreationEngine`, `Grade`. A light of the menu is the one
  Light operator, of that type: `DomeLight` makes a Light set to Dome, and
  its `type()` says `DomeLight`. A compound is made by its definition's name
  (`"Frame Camera"`); `xms.compounds()` lists them.
- **Names** are unique, numbered as the menu numbers them (`Merge1`,
  `Merge2`). A name you give that is taken is numbered too.
  `node.name()` reads it and `node.set_name("KeyLight")` renames.
- **Everything is a call,** as in Houdini's `hou`: `node.name()`,
  `node.path()`, `parm.label()`, `prim.path()`, `job.exit_code()`. Nothing
  is read as an attribute.
- **Wires:** `node.set_input(input, other)`, the input by number (from 0)
  or by name (`"Scene"`, `"Mask"`); `None` unwires it. `inputs()`,
  `input_names()` and `outputs()` read them back.
- **Flags:** `set_view_flag()`, `set_bypass(True)`; `destroy()` deletes,
  wiring what came in to what it fed, as the window's Delete does.
- **`Node` objects** stay valid while the operator is there, through
  renames; once it is deleted they raise `InvalidNode`.

## Parameters

```python
cam = root.create_node("Camera")
print(cam.parms())                         # ['location', 'translate', …]

cam.parm("focal_length").set(35)
cam.parm("translate").set((0, 1.7, 12))    # several numbers: a tuple
cam.parm("translate_z").set(10)            # or one channel
cam.set_parms({"f_stop": 2.8, "focus_distance": 10})

print(cam.parm("focal_length").eval())     # 35.0
print(cam.parm("translate").type())        # float3
```

- **Names are declared, not labels:** each operator lists its parameters'
  Python names (`parms()`), and they do not change when a label does. They
  are snake_case: `focal_length`, `samples_per_pixel`. A light's are its USD
  attributes without `inputs:` (`intensity`, `texture_file`); a render
  setting's are its renderer's, without the namespace (Rray's
  `samples_per_pixel`, Arnold's `aa_samples`); a compound's are its
  promoted parameters' names.
- **Channels:** a parameter of several numbers is reached whole
  (`translate`) or one at a time: `translate_x`, `_y`, `_z`; a colour's
  `colour_r`, `_g`, `_b`, `_a`.
- **Values:** numbers, bools and strings; several numbers as a list (set
  from a list or tuple); a choice by its name (`"Dome"`, `"Reference"`).
  Paths can hold variables (`$JOB/assets/rock.usd`).
- **What `eval` gives** is what the operator sees: the key's curve where it
  is keyed, the followed parameter's value where it is referenced, else the
  value set, else the default. `eval(frame=1050)` is at another frame.
- **Not every operator** has its parameters reached from Python yet; those
  that do not say so (`InvalidParm`).

## Keys and references

```python
t = cam.parm("translate")
t.set_keyframe(1001, (0, 1.7, 12))
t.set_keyframe(1100, (0, 1.7, 4))
print(t.eval(frame=1050))
print(t.keyframes())                       # [(1001.0, [0, 1.7, 12]), …]

cam.parm("focal_length").set_keyframe(1001)   # its value there, keyed

other = root.create_node("Camera")
other.parm("focal_length").reference(cam.parm("focal_length"))
```

- **Keyed parameters behave as in Parameters:** `set` on one keys it at the
  playhead. `delete_keyframes()` takes them all away, `delete_keyframes(f)`
  one frame's.
- **A reference** makes a parameter follow another, at every frame, until
  `unreference()`, which keeps the value it had.
- **`revert_to_default()`** sets it back, its keys and reference gone;
  `default()` says what that is.
- Only numbers are keyed and referenced: a string, a choice or a path says
  so.

## Frames and variables

```python
xms.set_frame_range(1001, 1100, fps=24)
xms.set_frame(1050)
print(xms.frame(), xms.frame_range(), xms.fps())

xms.variables["SHOT"] = "sh010"            # File > Variables
xms.variables["JOB"] = "/jobs/island"
print(xms.expand("$JOB/render/$SHOT/$GNAME.$F4.exr", frame=1001))
```

- `xms.variables` is the graph's own variables and `$JOB`, saved with it.
  Every path parameter puts them in when the graph cooks, and so does
  `xms.expand`.
- `xms.expand` knows the same variables a path does: the graph's, `$GNAME`
  and `$GDIR` (its file), `$F` and `$F4` (the frame, padded), `$FSTART`,
  `$FEND`, `$FPS`, and the environment's.

## Reading what operators output

```python
scene = xms.node("Merge1").scene(frame=1001)
for mesh in scene.traverse(type="Mesh"):
    print(mesh.path, mesh.point_count(), mesh.bound())

rock = scene.prim("/root/island/rockA")
P = rock.attribute("P")                    # NumPy: N×3 float32
print(P.mean(axis=0))

img = xms.node("Grade1").image(frame=1001)
rgb = img.pixels("R", "G", "B")            # NumPy: height × width × 3
print(img.size(), rgb.mean(axis=(0, 1)))
```

- **`node.scene(frame)` cooks** the operator's output at that frame, as
  Write USD cooks it, without moving the playhead. The `Scene` keeps it as
  it was: change the graph and ask again for the new one.
- **Primitives and groups:** `traverse(root, type)` walks them parents
  first; `prim(path)` gets one; `parent()` and `children()` move about. A
  group has no geometry of its own; its `bound()` is everything below it.
- **Attributes come as NumPy arrays** of float32: `P` (where the points are
  drawn, world space), `N`, `uv`, and the primvars. `world_transform()` is
  a 4×4 array for column vectors (`m @ p`).
- **`scene.write_usd(path)`** writes what the operator outputs to a `.usda`,
  as Imago gives it to a renderer.
- **`node.image(frame)`**, for image operators: `pixels(*channels)` as a
  height × width × channels array, `channel_names()`, `size()`,
  `colour_space` (Imago works in ACEScg).

## ICE graphs

```python
grid = root.create_node("Grid")
eng = root.create_node("ICreationEngine")
eng.set_input(0, grid)

ice = eng.ice_graph()
rand = ice.create_node("RandomValue")
rand.set_parms({"seed": 7})
setter = ice.create_node("SetData")
setter.parm("name").set("Cd")
ice.root().set_input(0, setter)            # into Execution Ports
print(xms.ice_types())                     # what create_node makes
```

- **`node.ice_graph()`** for an ICE operator or an ISnippet. Its nodes are
  made by the ICE add menu's names, each word capitalised:
  `ScatterOnSurface`, `RandomValue`, `GetData`, `SetData`, `Multiply`.
- **Wires** by number or by port name: `inst.set_input("Positions",
  scatter)`. The root keeps one Execute port free, as in the window.
- **Parameters** are a node's settings (`seed`, `name`, `context`, `text`),
  the values of its inputs by their ports' names (`count`, `b`), and an ICE
  compound's promoted parameters. Values keep their kind: `2` sets a Float
  to 2.0, `(0, 1, 0)` a Vector3. ICE has no keys.
- New nodes are named as the window names them (`Random_Value1`).

## Writing and rendering

```python
w = root.create_node("WriteUSD")
w.set_input(0, merge)
w.set_parms({"path": "$GDIR/out/$SHOT.usda", "flatten": True})
job = w.execute(frames=range(1001, 1101))
print(job.exit_code(), job.log())
```

- `execute` runs Write USD, Write Image and Render Command, as File > Write
  and Local Submit do; `frames` is any iterable of frames (written as one
  range, lowest to highest), the operator's own when left out.
- It waits by default. `execute(wait=False)` returns at once: the `Job`'s
  `done`, `exit_code` and `log` say how it goes, and `wait()` waits.

## Files

```python
xms.open("/jobs/island/sh010/light_v003.xms")
...
xms.save()                                 # where it was opened from
xms.save("/jobs/island/sh010/light_v004.xms")
print(xms.path())
```

`open` and `new` replace the graph there, unsaved changes lost.

## In the window: callbacks and menus

```python
@xms.on_node_created("LoadUSD")
def default_location(node):
    node.parm("location").set("/root/$OPNAME")

@xms.on_save
def check_version(path):
    if "_v" not in path:
        raise xms.OperationFailed("Save with a version number: _v###")

def bypass_selected():
    for n in xms.selected_nodes():
        n.set_bypass(not n.is_bypassed())

xms.menu("Studio").add("Bypass Selected", bypass_selected,
                       shortcut="Ctrl+Shift+B")
```

- **`on_node_created`** is told each operator made from the add menu, the
  Tools bar, a paste or a script (not those read from a file); with a type,
  only those.
- **`on_save`** is told the path before every save; raising stops it, the
  message shown as the reason.
- **`menu(name).add(label, f, shortcut)`** adds an item to a menu after Help.
- A callback defined again (the same name in the same file) replaces the
  first: running a script twice does not call it twice. Lambdas have no
  name, so each run adds another. Put these in a startup script so they are
  there every session.

## Errors

Imago's errors are Python exceptions, with a message saying what and, where
it can, what there is instead:

- **`xms.InvalidNode`:** an operator that is not there (deleted, or a path
  naming nothing).
- **`xms.InvalidParm`:** a parameter it does not have (the message lists
  those it has), or a value it cannot hold.
- **`xms.OperationFailed`:** anything else that could not be done: a type
  that does not exist (with near names suggested), a file not read, a
  failed write.

```python
try:
    xms.node("Key").parm("intensity").set(3)
except xms.InvalidNode:
    print("No Key light in this graph")
```

## Undo

In the window, all a script run changes is one step of History: Ctrl+Z
takes it all back. `with xms.undo_group("…"):` is accepted
and changes nothing yet; finer steps come later.

## Recipes

**Every light brighter by a stop:**

```python
for n in xms.nodes():
    if n.type().endswith("Light"):
        p = n.parm("intensity")
        p.set(p.eval() * 2)
```

**A shot's USD for each of several shots:**

```python
write = xms.node("WriteUSD1")
for shot in ["sh010", "sh020", "sh030"]:
    xms.variables["SHOT"] = shot           # the path holds $SHOT
    write.execute()
```

**Points to a CSV, through NumPy:**

```python
import numpy as np
P = xms.node("Scatter1").scene().prim("/scatter/points").attribute("P")
np.savetxt(xms.expand("$GDIR/points.csv"), P, delimiter=",")
```

**A camera moved in, keyed:**

```python
cam = xms.node("Camera1")
t = cam.parm("translate")
t.set_keyframe(1001, (0, 1.7, 12))
t.set_keyframe(1100, (0, 1.7, 4))
cam.parm("focal_length").set_keyframe(1001, 35)
cam.parm("focal_length").set_keyframe(1100, 50)
```

**A render's average colour:**

```python
img = xms.node("LoadImage1").image()
print(img.pixels("R", "G", "B").mean(axis=(0, 1)))
```

## The example scripts

File > Examples > Python puts one in the Script Editor and opens it; text
the editor held is kept in the config folder first
(`script_editor_before_example.py`), and the output says where. They are in
`assets/python/` in the repository, and are run by the tests.

- **Build a scene:** three shapes on a ground, a camera and a light,
  merged and viewed. Run it on a new graph.
- **Keys and references:** a camera push-in keyed over two seconds, and a
  witness camera whose lens follows it.
- **Read the scene:** the viewed operator's primitives, points and bounds,
  through NumPy.
- **ICE: noise colour:** an ICE graph built from Python: a grid coloured by
  Perlin noise through a Colour Ramp.
- **A studio menu:** an Examples menu after Help (with a shortcut), and a
  callback giving new cameras the show's lens.

## Limits

- The operators inside a compound, and Make Compound or Save as Definition
  from Python.
- Variant sets and time samples on primitives; the Scene Explorer's
  selection.
- Parameters of some operators (each says so when asked).
- The module can't be used outside Imago yet (`pip install xms-imago`).

The plan the module is built from is [The Python API
plan](dev/python-api.md).
