# XMS | Imago: the Python API

## What works now (step 1)

Imago ships with its own Python 3.13, nothing to install: 3.13 is the VFX
Reference Platform's for CY2026, and its CY2027 draft keeps it. It is
[python-build-standalone](https://github.com/astral-sh/python-build-standalone)'s
build, pinned in `ci/python.txt`, in `python/` beside the program (on
Windows its DLLs beside the program too). Imago starts it only when a
script runs, or when there is a startup script; opening the window is not
slower. The version shows after Imago's, in the title and by the wordmark:
`0.5.25 - py3.13`.

Building: the build scripts and the workflows fetch that Python once into
`target/python` (`ci/python.sh`; `build.ps1` on Windows) and build with it
(`PYO3_CONFIG_FILE`); `build.rs` points the program at it, beside it or
where it was fetched. Python is the default feature: `cargo build` by hand
links whatever Python 3 PyO3 finds, and `--no-default-features` builds
without (then `--python` says so). Scripts run headless:

```sh
xms --python publish.py -- sh010     # sys.argv[1:] == ["sh010"]
```

```python
import xms

root = xms.node("/")                        # the scene graph
cube = root.create_node("Cube")             # Cube1: numbered, as from the menu
move = root.create_node("Transform", "Lift")
move.set_input(0, cube)
move.parm_tuple("translate").set((0, 1, 0))
move.parm("translate_y").set(2)             # one channel
merge = root.create_node("Merge")
merge.set_input(0, move)                    # by number, or by name: "Scene"
merge.set_view_flag()

w = root.create_node("WriteUSD")
w.set_input(0, merge)
w.set_parms({"path": "$GDIR/out.usda", "flatten": True})
w.execute(frames=range(1, 11))              # a Job, done

xms.save("/tmp/lift.xms")
```

- **The module:** `node(path_or_name)`, `nodes(type=None)`, `selected_nodes()`,
  `open(path)`, `new()`, `save(path=None)`, `path()`, `undo_group(label)`,
  `__version__`; errors `OperationFailed`, `InvalidNode`, `InvalidParm`.
- **`Node`:** `name` (set: numbered when taken), `path`, `type()`,
  `children()` and `create_node(type, name=None)` on `/`, `inputs()`,
  `input_names()`, `outputs()`, `set_input(input, node, output=0)` (`None`
  unwires; Merge and its kind keep an input free), `set_view_flag(on=True)`,
  `is_viewed()`, `set_bypass(on=True)`, `is_bypassed()`, `destroy()`,
  `parms()`, `parm(name)`, `parm_tuple(name)`, `eval_parm(name)`,
  `set_parms(dict)`, `execute(frames=None, wait=True)`.
- **`Parm`:** `name`, `label`, `node()`, `eval()` (keyed at the playhead,
  referenced), `set(v)`. Several values are lists (set from a tuple or list);
  one channel is `name_x`, `_y`, `_z` (`_r`, `_g`, `_b` for colours); a
  choice is its name (`"Reference"`, `"Custom"`).
- **`execute`:** Write USD and Write Image write (every stage read first, as
  `--write` does); Render Command runs, to its end unless `wait=False`
  (`job.wait()`). `frames`: written as one range, first to last. The `Job`:
  `done`, `exit_code`, `log`, `wait()`.
- **Operator types** are the add menu's names, without spaces: `LoadUSD`,
  `Merge`, `DomeLight`, `RenderSettings`, `ColourCorrect`, `Unpremultiply`.
- **Parameters** are declared per operator (`src/python/parms.rs`), with
  Python names from the interface, never Rust's fields: the Create operators,
  Transform, Merge, Camera, Light, Load USD, Write USD, Render Command,
  RenderNode, Render Settings, Load Image, Write Image and every Image
  operator. A light's are its USD attributes, `inputs:` off, snake_case
  (`intensity`, `texture_file`, `shaping_cone_angle`); Render Settings' are
  its renderer's settings, namespace off (Rray's `samples_per_pixel`,
  Arnold's `aa_samples`). Another
  operator's say they are not reached yet.

## What works now (step 2): in the window

- **The Script Editor:** a pane (Window > Script Editor; not in the
  layouts it comes with), or a window of its own (the ⧉ beside it), as a
  double-clicked node's Parameters: it floats over the layout and does not
  dock into it. Python typed or loaded from a file, run on the open graph: Run (or
  Ctrl+Enter) runs the selection, or all of it with none; Run all, all of
  it. What scripts print and their tracebacks show under it (Clear output).
  What one run defines, the next sees; `xms` is imported. A run is one step
  of History, as any change made in one frame. The text belongs to the
  graph: saved in its file, back when it is opened, gone with File > New.
  Changing it makes the graph unsaved (not a step of History), so closing
  asks first. Load and Save read and write the file named beside them. The code is
  coloured as VS Code colours Python (Dark+ on a dark field, Light+ on a light
  one), and drawn dark in every theme unless set otherwise (the button at its
  top right, or Settings > Interface > Scripting area); no line history yet.
- **Startup scripts,** when the window opens, in order: `$HOME/.xms/init.py`,
  `$JOB/xms/init.py`, then `init.py` in each folder on `XMS_PYTHONPATH`.
  Each folder goes on `sys.path` first, so an `init.py` can import its
  neighbours. One that raises is told in the Script Editor's output and the
  next runs. Python starts only when there is one, or when a script is
  first run.
- **Callbacks and menus:**

  ```python
  @xms.on_node_created("LoadUSD")      # or @xms.on_node_created: any type
  def default_location(node):
      node.parm("location").set("/root/$OPNAME")

  @xms.on_save
  def check_version(path):
      if "_v" not in path:
          raise xms.OperationFailed("Save with a version number: _v###")

  xms.menu("Studio").add("Publish Layout", publish_layout,
                         shortcut="Ctrl+Shift+P")
  ```

  `on_node_created` hears operators made from a menu, the Tools bar, a
  paste or a script, not those read from a file. `on_save` hears
  saves from the window and `xms.save`; raising stops the save, the message
  shown as the reason. It sees the path, not the graph. A script's menus go
  after Help, in the order added; an item of the same label is replaced.
  A shortcut is `Ctrl`, `Shift`, `Alt` and a key joined by `+` (`Ctrl` is
  Cmd on a Mac), pressed with no field being typed in. Callbacks and menus
  last until Imago closes. Running a script again replaces them: a menu
  item of the same label, a callback of the same name from the same file.
  A lambda has no name, so each run adds another.

## What works now (step 3): keys, references, frames and variables

```python
cam = xms.node("Camera1")
t = cam.parm_tuple("translate")
t.set_keyframe(1001, (0, 1.7, 12))
t.set_keyframe(1100, (0, 1.7, 4))
print(t.eval(frame=1050), t.keyframes())     # [(1001.0, [0, 1.7, 12]), …]
cam.parm("translate_y").set_keyframe(1001)   # one channel, its value there
cam.parm("focal_length").reference(xms.node("Camera2").parm("focal_length"))

xms.set_frame_range(1001, 1100, fps=23.976)
xms.set_frame(1050)
xms.variables["SHOT"] = "sh010"
print(xms.expand("$JOB/render/$SHOT/$GNAME.$F4.exr"))
```

- **On a parameter:** `eval(frame=None)`, `set`, `set_keyframe(frame,
  value=None)` (the value it has there when none), `keyframes()`,
  `is_keyed()`, `delete_keyframes(frame=None)` (all with none),
  `reference(other)`, `unreference()` (keeping the value it had),
  `is_referenced()`, `type()` (`float`, `int`, `bool`, `string`, `float3`,
  `colour3`…), `default()`, `revert_to_default()` (its keys and reference
  gone too). `eval_parm(name, frame=None)` on a node.
- **As in Parameters:** `set` on a keyed parameter keys it at the playhead;
  on one that follows another, it sets the one followed. A light's or render
  setting's value is keyed from its default as well.
- **Numbers only** are keyed and referenced: a string, a choice or a path
  says so (`InvalidParm`). A parameter of several numbers references one
  of as many.
- **Time:** `frame()`, `set_frame(f)`, `frame_range()`,
  `set_frame_range(start, end, fps=None)` (`23.976` and the like are
  NTSC's 24000/1001), `fps()`.
- **Variables:** `xms.variables` is the graph's own and `$JOB` (File >
  Variables): `get`, `set`, `remove`, `names()`, and `variables["SHOT"]`.
  `xms.expand(text, frame=None)` puts in every variable, `$F4`, `$GNAME` and
  the graph's own included.

## What works now (step 4): scenes and images

```python
scene = xms.node("Merge1").scene(frame=1001)
for prim in scene.traverse("/root/island", type="Mesh"):
    print(prim.path, prim.type(), prim.bound())

rock = scene.prim("/root/island/rockA")
pts = rock.attribute("P")                    # NumPy, N×3 float32
print(pts.mean(axis=0), rock.attribute_names(), rock.world_transform())
scene.write_usd("/tmp/check.usda")

img = xms.node("Grade1").image(frame=1001)
beauty = img.pixels("R", "G", "B", "A")      # NumPy, height × width × 4
print(img.size(), img.channel_names(), img.colour_space)
```

- **`node.scene(frame=None)`** cooks what the operator outputs at that frame
  (the playhead's), as Write USD cooks it, the stages it reads read first,
  and keeps it as it was: a `Scene`. Not the playhead moved, not the
  window's cook.
- **A `Scene`:** `traverse(root="/", type=None)` (the primitives and the
  groups above them, parents first; `type` a USD type: `Mesh`,
  `BasisCurves`, `Points`, `Camera`, `DomeLight`, `Material`, `Xform`…),
  `prim(path)`, `has_prim(path)`, `paths()` (those with geometry or a role
  of their own), `write_usd(file)` (one layer, as a renderer is given it),
  `frame`, `len(scene)`.
- **A `Prim`:** `path`, `name`, `type()`, `parent()`, `children()`,
  `attribute_names()`, `attribute(name)`, `world_transform()`, `bound()`,
  `point_count()`, `purpose`, `visible`. A group has no geometry: its
  `attribute` says so; its `bound` is what is below it.
- **Attributes as NumPy arrays (float32):** `P` where it is drawn (world
  space, as the Primitive Inspector shows it), `N`, `uv` (one per triangle
  corner), and primvars (N×width, or N for one number each). What Set
  Attribute set (`visibility`, `kind`…) comes as a Python value.
  `world_transform()` is a 4×4 float64 array for column vectors
  (`m @ p`).
- **`node.image(frame=None)`,** for an image operator: an `Image` with
  `size()`, `channel_names()`, `colour_space` (`ACEScg` unless loaded in
  another) and `pixels(*channels)` (height × width × channels, float32, the
  first row first; all channels with none).
- **NumPy 2.3** (the VFX Reference Platform's for CY2026) ships with Imago's
  Python, pinned in `ci/python.txt` beside it.

## What works now (step 5): ICE graphs and compounds

```python
root = xms.node("/")
eng = root.create_node("ICreationEngine")
eng.set_input(0, xms.node("Grid1"))
ice = eng.ice_graph()
scatter = ice.create_node("ScatterOnSurface")
scatter.set_parms({"seed": 3})
inst = ice.create_node("Instancer", "trees")
inst.set_input("Positions", scatter)        # a port by name or number
ice.root().set_input(0, inst)

fc = root.create_node("Frame Camera")       # a compound, by its definition's name
fc.parm("padding").set(1.2)
fc.parm("padding").set_keyframe(1001)
print(xms.compounds(), xms.compounds("ice"), xms.ice_types())
```

- **`node.ice_graph()`,** for an ICE operator or an ISnippet: an
  `IceGraph` with `nodes()`, `node(name)`, `root()` (Execution Ports),
  `create_node(type, name=None)` and `owner()`. A new ICE operator from
  `create_node` gets its graph at once, as in the window the frame after.
- **ICE node types** by the ICE add menu's entries, each word capitalised:
  `ScatterOnSurface`, `RandomValue`, `GetData`, `Multiply`, `Tangent`;
  compounds by their definitions' names. `xms.ice_types()` lists them.
  New nodes are named as the window names them (`Random_Value1`).
- **An `IceNode`:** `name`, `set_name`, `type()`, `graph()`,
  `input_names()`, `output_names()`, `inputs()`,
  `set_input(input, node, output=None)` (ports by number or name; `node`
  None unwires; the root keeps one Execute port free), `parms()`,
  `parm(name)`, `eval_parm`, `set_parms`, `destroy()` (not the root).
- **Its parameters:** its settings by declared names (`seed`, `name`,
  `context`, `value`, `text`…), then its inputs' values by their ports'
  names (`count`, `b`), and an ICE compound's promoted parameters. Values
  keep their kind: `2` sets a Float to 2.0, `(0, 1, 0)` a Vector3. ICE
  parameters are not keyed or referenced: ICE has no keys.
- **Compounds:** `create_node` takes a scene compound's definition name
  (`Frame Camera`); its `type()` is that name. Its promoted parameters are
  parameters like any other, by the definition's names: set, keyed,
  referenced, reverted; a Choice set by its value or its label.
  `xms.compounds(context="scene")` lists the library's (`"ice"` for ICE
  graphs').

Not yet, as below: the operators inside a compound (editing an editable
one's graph from Python), Make Compound and Save as Definition, variant
sets and time samples on prims, the Scene Explorer's selection, the `pip`
module. `undo_group` is there and does nothing: in the window a script's
changes are one step of History anyway, made as they are in one frame.

---

# The plan

*Agreed 2 December 2026 (review points settled the same day). For whoever builds it: read this whole file, then `LLM_instructions.md`, `ARCHITECTURE.md` and `VOCABULARY.md` in the repository. Put a copy in the repository as `docs/python-api.md`, and turn its examples into the API's documentation once built.*

## The aim

Python scripting for **automation and pipeline tools**: building and changing graphs, querying the scenes operators make, writing and rendering, all from the same API:
- **inside Imago,** in a Script Editor and at startup, with callbacks and menus
- **headless,** from the command line (`xms --python`), for farms and publishing
- **as a module** in any Python (`import xms`), for pipeline tools and tests

## Decisions

0. **The module is called `xms`:** `import xms`, then `xms.node()`, `xms.open()` and so on, short like Houdini's `hou` and Nuke's `nuke`. The `pip` package is `xms-imago`; it installs the module `xms`.

1. **Houdini's shape** (`hou`), written the Python way (snake_case, PEP 8):
   - operators are found by path or name and created inside their parent
   - parameters are reached through methods: `node.parm("name").set(v)`, `node.parm_tuple("translate").set((x, y, z))`, `node.eval_parm("name")`
   - no `[]` on nodes
2. **The scene an operator outputs can be queried** (Gaffer's idea), with **attributes and pixels as NumPy arrays** (Houdini's `pointFloatAttribValues`, made direct).
3. **Names, not internals:** scripts address operators by name or path and parameters by their names. Rust's types never reach Python, so internal changes don't break scripts.
4. **One undo step per script action** (or per `with xms.undo_group("…")`), through the same history as the interface.
5. **Built with PyO3, for Python 3.13** (the VFX Reference Platform), with no C++. One crate gives both the embedded interpreter and the `pip` module.
6. **Long work runs as `Job`s** (writes, renders, cooks), so scripts in the interface never freeze it.
7. **One style only:** Houdini's. No Nuke-style `[]` layer on top: one way to write everything, one set of docs.
8. **A declared parameter-name table per operator:** each operator lists its public parameters (Python name, label, type, channels). The Parameters panel and the API read the same table, so a Rust field renamed never breaks a script. Names are never derived from Rust fields.
9. **Operator types by the add menu's names:** `create_node("DomeLight")` makes the one Light operator with its Type set to Dome, as the add menu's entry does. There is one Light operator, not one per type; the same for other menu entries that are an operator with a preset.

## How it reads

### Graphs and operators

```python
import xms

xms.open("/shows/isl/sh010/layout_v002.xms")
root = xms.node("/")                     # the scene graph's top level

load = root.create_node("LoadUSD", "island")
load.parm("path").set("$JOB/assets/island/island.usda")
load.parm("mode").set("Reference")
load.parm("location").set("/root/island")

light = root.create_node("DomeLight")
light.parm("intensity").set(1.5)
light.parm("texture").set("$JOB/hdri/kloofendal_4k.exr")

merge = root.create_node("Merge")
merge.set_input(0, load)
merge.set_input(1, light)
merge.set_view_flag(True)

xms.node("/RenderSettings1").parm("camera").set("/root/camera")
xms.save()                               # or xms.save("…_v003.xms")
```

- **Paths:** `/` is the scene graph, `/Merge1` an operator in it, `/Compound1/Merge2` one inside a compound, `/ICreationEngine1/ice/Scatter1` a node inside an ICE graph. `xms.node("Merge1")` finds by name too.
- **On a node:** `name`, `path`, `type()`, `inputs()`, `outputs()`, `set_input(i, node, output=0)`, `set_view_flag()`, `set_bypass()`, `destroy()`, `move_to_good_position()`, `children()`, `create_node()`, `layout_children()`.

### Parameters

```python
cam = xms.node("Camera1")
cam.parm("focal_length").set(35)
cam.parm_tuple("translate").set((0, 1.7, 12))
cam.parm("translate_x").set(0.5)           # one channel, as Houdini's tx
print(cam.eval_parm("focal_length"))
print(cam.parm_tuple("translate").eval(frame=1050))

t = cam.parm_tuple("translate")
t.set_keyframe(1001, (0, 1.7, 12))
t.set_keyframe(1100, (0, 1.7, 4))

cam.parm("focal_length").reference(xms.node("Camera2").parm("focal_length"))
cam.set_parms({"focal_length": 50, "f_stop": 2.8})   # several at once, one undo step
```

- **On a parameter:** `eval(frame=None)`, `set`, `set_keyframe`, `keyframes()`, `delete_keyframes()`, `reference(other)`, `unreference()`, `is_referenced()`, `name`, `label`, `type()`, `default()`, `revert_to_default()`.
- **On a node:** `parms()`, `parm(name)`, `parm_tuple(name)`, `eval_parm(name)`, `set_parms(dict)`.

### The scene an operator outputs

```python
scene = xms.node("Merge1").scene(frame=1001)
for prim in scene.traverse("/root/island", type="Mesh"):
    print(prim.path, prim.type, prim.bound())

rock = scene.prim("/root/island/rockA")
pts = rock.attribute("P")                  # NumPy, N×3 float32
print(pts.shape, pts.mean(axis=0))
print(rock.attribute_names(), rock.world_transform())
scene.write_usd("/tmp/check.usda")         # what this operator sees, flattened
```

**On a prim:** `path`, `type`, `children()`, `attribute(name)`, `attribute_names()`, `transform(frame=)`, `world_transform()`, `bound()`, `purpose`, `visible`, `variant_sets()`.

### Variables, frames and time

```python
xms.set_frame_range(1001, 1100, fps=24)
xms.set_frame(1050)
print(xms.frame(), xms.frame_range(), xms.fps())
xms.variables.set("SHOT", "sh010")       # user variables (File → Variables)
print(xms.expand("$JOB/render/$SHOT/$GNAME.$F4.exr"))
```

### Writing and rendering

```python
xms.node("WriteUSD1").execute()                             # its own frames
xms.node("WriteUSD1").execute(frames=range(1001, 1011))
xms.node("WriteImage1").execute(frames=[1001])
job = xms.node("RenderCommand1").execute(frames=xms.frame_range(), wait=False)
job.wait()
print(job.exit_code, job.log_path)
```

### Finding and changing in bulk

```python
for n in xms.nodes(type="LoadUSD"):
    n.parm("path").set(n.eval_parm("path").replace("_v001", "_v002"))

with xms.undo_group("Bypass selection"):
    for n in xms.selected_nodes():
        n.set_bypass(True)
```

### ICE graphs, compounds and images

```python
ice = xms.node("ICreationEngine1").ice_graph()
scatter = ice.create_node("ScatterOnSurface")
scatter.set_parms({"count": 20000, "seed": 3})
inst = ice.create_node("Instancer", "trees")
inst.set_input("Locations", scatter)
ice.root().set_input(0, inst)

rocks = root.create_node("studio::RockScatter")      # a compound, by definition name
rocks.parm("density").set(0.4)

img = xms.node("ImageMerge1").image(frame=1001)
beauty = img.pixels("R", "G", "B", "A")              # NumPy, H×W×4 float32
print(img.size(), img.channel_names(), img.colour_space)
```

### Callbacks and menus

```python
@xms.on_node_created("LoadUSD")
def default_location(node):
    node.parm("location").set("/root/$OPNAME")

@xms.on_save
def check_version(path):
    if "_v" not in path:
        raise xms.OperationFailed("Save with a version number: _v###")

xms.menu("Studio").add("Publish Layout", publish_layout, shortcut="Ctrl+Shift+P")
```

### Undo

```python
with xms.undo_group("Set up lights"):
    ...                                    # one step in History
xms.undo(); xms.redo()
```

## Where scripts run

- **Inside Imago:**
  - **A Script Editor pane:** an input with syntax colouring and history, an output, errors with their line.
  - **Startup scripts,** read in order: `$HOME/.xms/init.py`, `$JOB/xms/init.py`, then each folder on `XMS_PYTHONPATH`. They're the place for callbacks and menus, as Nuke's `init.py` and `menu.py`.
  - **Scripts run on the interface thread,** like Nuke's and Houdini's; long work goes through `Job`s.
- **Headless:** the flags match the headless runs Imago already has (`headless.rs`); new ones are added beside them, not as another scheme.
  ```sh
  xms --python publish.py -- sh010              # a script, no window; arguments after --
  xms --render layout_v003.xms --node RenderCommand1 --frames 1001-1100
  xms --write layout_v003.xms --node WriteUSD1 --frames 1001-1100
  ```
  Exit codes and logs suited to farms (Deadline, Tractor, OpenCue).
- **As a module:** `pip install xms-imago`, then `import xms` in any Python 3.13: the same API, no window, Imago's library loaded.

## The objects

| Object | What it is |
|---|---|
| `xms` (module) | the session: `open`, `save`, `node`, `nodes`, `selected_nodes`, `frame`, `set_frame`, `frame_range`, `variables`, `expand`, `undo_group`, `undo`, `redo`, callbacks, `menu` |
| `Node` | an operator, or a node in an ICE graph |
| `Parm`, `ParmTuple` | one parameter, or one with several channels |
| `Scene`, `Prim` | the scene an operator outputs, and one primitive of it |
| `Image` | the image an image operator outputs |
| `IceGraph` | an ICE graph inside an ICreationEngine |
| `Job` | a running write, render or cook |
| `OperationFailed`, `InvalidNode`, `InvalidParm` | errors scripts can catch |

Also on the module: `selected_prims()` and `select_prims(paths)` (the Scene Explorer's and Viewer's selection), `viewer_camera()` (the active Viewer's camera: its transform, focal length, and the prim looked through, if any), and `__version__`.

## How it's built

- **A crate `xms-python`** (PyO3) holding the Python module:
  - **embedded** in the program for the Script Editor, startup scripts and `xms --python`
  - **built as a wheel** for `pip install`
- **The API goes through what the interface uses:** graph edits through the same commands and history; cooking through the cook cache; writes and renders through the same code as their buttons. Nothing a script does bypasses undo or the cook cache.
- **NumPy without copies** where the data allows: attribute columns and pixel channels are handed over as read-only arrays over Imago's own memory, copied only when written.
- **Type stubs** (`xms.pyi`), so editors complete and check scripts.
- **Python 3.13,** and NumPy 2.x, as the VFX Reference Platform asks for.

## Steps

0. **Before step 1:** check `history.rs`. If history is snapshots, one undo step per action is direct; if not, `undo_group` needs a transaction around graph edits. Settle it first.

1. **The core, and headless runs:**
   - `open`, `save`, `node`, `nodes`, `create_node`, `destroy`, `set_input`, `set_view_flag`
   - parameters: `parm`, `parm_tuple`, `eval`, `set`, `set_parms`
   - `execute` for Write USD, Write Image and Render Command, with `Job`
   - `xms --python`, `--render`, `--write`
   - `undo_group`

   This alone covers most farm and publish scripts. *Done.*
2. **The Script Editor and startup scripts,** callbacks, `menu`. *Done.*
3. **Keyframes and referencing;** frames and variables. *Done.*
4. **Scene queries** (`scene`, `Prim`, attributes as NumPy) and images (`image`, pixels as NumPy). *Done.*
5. **ICE graphs and compounds** from Python. *Done.*
6. **The `pip` module,** with type stubs and documentation generated from them. It needs Imago's core as a library without the interface: a crate `xms-core` (graph, cook, USD, writing, rendering) split from the program, which the program and the wheel both use. That split is real work, so it comes last; steps 1 to 5 run embedded and headless without it.

**Tests** for each step, in Rust (calling the API through PyO3) and in Python (`pytest` over `import xms`):
- build a graph, save it, open it, check it
- parameters set, keyed, referenced, undone
- `execute` writes the files it should
- scene queries return the prims and attribute arrays expected

## Later

- **A `Node` subclass per operator type,** with typed shortcuts, generated from the operator list for editor completion.
- **Python operators:** an operator whose cook is a Python function, for quick pipeline glue (like Houdini's Python SOP). It would be slow, so it's for small data only.
- **Python panels:** custom panes drawn from Python, for studio tools.

## Versions and failures

- **`xms.__version__`** is Imago's version. A name the API drops is deprecated first: it keeps working for one minor release, with a warning saying what replaces it.
- **A startup script that raises** is logged (the error with its file and line, in the Script Editor's output and the log) and the next one runs: a broken script never stops Imago from starting.

## Rules to follow

- **The repository's `LLM_instructions.md`.** In particular:
  - Rust: clean and idiomatic, less is better, prefer the standard library
  - **no thin delegating wrappers**
- **Python naming:** PEP 8 snake_case; names match Imago's interface (operator types, parameter names, Scene, Prim); errors are Python exceptions with clear messages.
- **Every change comes with** tests, docs (`docs/python-api.md`) and a line in `LOGS.md`.
- **No "Co-Authored-By: Claude" line** in any commit.
