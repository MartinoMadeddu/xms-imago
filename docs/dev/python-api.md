# XMS | Imago: the Python API (plan)

*The plan the `xms` module is built from. To use the module, read [the
guide](../python.md); every function and class is in [the
reference](../python-reference.md).*

## Where it stands

Steps 1 to 5 of the plan below are built (marked *Done*): scripts in the
window and headless, operators and parameters, keys and references, frames
and variables, scenes and images as NumPy arrays, ICE graphs and compounds,
callbacks and menus. Step 6, `pip install xms-imago`, is to come.

**The Python Imago ships with:** Python 3.13 and NumPy 2.3 (the VFX
Reference Platform's for CY2026; its CY2027 draft keeps Python at 3.13),
[python-build-standalone](https://github.com/astral-sh/python-build-standalone)'s
build pinned in `ci/python.txt`, in `python/` beside the program (on Windows
its DLLs beside the program too).

**Building:** the build scripts and the workflows fetch that Python once
into `target/python` (`ci/python.sh`; `build.ps1` on Windows), NumPy with
it, and build with it (`PYO3_CONFIG_FILE`); `build.rs` points the program at
it, beside it or where it was fetched. Python is the default feature:
`cargo build` by hand links whatever Python 3 PyO3 finds, and
`--no-default-features` builds without (then `--python` says so).

**The API's documentation** is its docstrings (`///` comments in
`src/python/*.rs`, what `help()` shows). `docs/python-reference.md` is
written from them by `cargo test --bin xms-imago python_reference --
--ignored`; the test `every_python_name_is_documented` fails when a public
name has none or is not placed on the page (`src/python/reference.py`), and
`the_guide_runs` and `the_examples_run` run the guide's code and the shipped
example scripts (`assets/python/`).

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
    print(prim.path(), prim.type(), prim.bound())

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
print(job.exit_code(), job.log())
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
print(img.size(), img.channel_names(), img.colour_space())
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
