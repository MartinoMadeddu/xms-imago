# Compounds

A **compound** packs part of a graph into one operator (in the scene graph) or
one node (in an ICE graph), with its own ports and parameters. Saved as a
**definition** (an `.icd` file) in a library, it's listed in the add menu and
can be placed in any graph; each one placed is an **instance**.

![A compound in the Node Graph, its promoted parameters in Parameters](img/compounds-instance.png)

## Make a compound

1. Select operators (or ICE nodes).
2. Press **Tab** or right-click, and choose **Organise > Make Compound**
   (in ICE: **Compounds > Make Compound**).

The selection is replaced by one **Compound**. The wires that crossed the
selection now go to its ports: inside, a **Compound Input** stands for each
port coming in and a **Compound Output** for each going out. Rename them to
rename the ports.

A new compound is **editable**: its definition is its own, kept in the graph.

## Go inside

| To | Do this |
|---|---|
| Go inside | Select it and press **↓** or **Enter**, or click its arrow |
| Come back out | **↑**, or click a step in the bar above the graph |

Inside, every pane works on the inside: the Viewer shows its Compound Output,
the Scene Explorer its scene. Undo inside undoes what was done inside; leaving
is one step of the graph outside. Saving or opening a graph goes back out
first.

## Promote parameters

Inside an editable compound, right-click a parameter and choose **Promote…**.
Give it a label, a group and a range. It becomes a parameter of the compound,
set on each instance; inside, it's drawn orange and follows that parameter.

![Promote… on a parameter inside a compound](img/compounds-promote.png)

- **Promote Group**, on a group's title, promotes each of its parameters into
  a group of that name.
- **Remove Promotion** makes a parameter its own again.
- Numbers, vectors, text, switches, choices and whole lists (a Prims Location
  tab, an ICE Get Reference's paths) can be promoted.
- A compound inside a compound: promote the inner instance's parameter again,
  and the outer one drives it.

## References

Any parameter can follow another, in the same operator or another:

1. Right-click the parameter to follow, **Copy as Reference**.
2. Right-click the parameter that should follow it, **Paste as Reference**.

The second is drawn orange with 🔗 in place of its key diamond. Changing
either changes both; if the first is keyed, the second follows its animation.
**Remove Reference** makes it its own again. A keyed parameter can't follow
another.

## Spare parameters

**+ Spare Parameter**, at the end of any operator's Parameters, adds a
parameter of your own: Float, Integer, Toggle, Text, 2D, 3D or 4D Vector,
Colour, Choice, Dropdown or Text List, in a group you name. Reference it from
other parameters, or promote it. Right-click it for **Remove Spare
Parameter**.

## Save to the library

**Save as Definition…** in a compound's Parameters writes it as an `.icd` file,
with its **Name**, **Category**, **Icon**, **Help** and **Author**. Saved in a
library folder, the instance then follows the file and is **locked**.

| On a locked instance | Does |
|---|---|
| **Make Editable** | Gives this instance its own copy, to change |
| **Revert to Latest Definition** | Drops that copy: it follows the library again |

A locked compound's inside is read-only and drawn faded. Saving a new version
updates the other instances of that name. The Parameters pane says when an
instance's definition has changed.

**Where definitions are found**, the first of a name winning:

1. `$JOB/compounds/`, the project's
2. Your own: `compounds/` in the config folder (`~/.config/xms/compounds` on
   Linux, `%APPDATA%\xms\compounds` on Windows)
3. Every folder in `XMS_COMPOUNDS`
4. The ones Imago ships: `compounds/` beside the program

The add menu's **Compounds** lists them by category, with where each came
from.

**A missing definition** keeps the instance, its ports, wires and values: what
comes into its first input goes straight out, and its Parameters say which
definition is missing.

## Compounds in ICE

ICE compounds work the same way: **Compounds > Make Compound** in the ICE add
menu, **↓** to go inside, **Save as Definition…**, **Make Editable**.

- Its ports are its Compound Input and Compound Output nodes. Its inputs hold
  values, as any ICE node's, used while nothing is wired in.
- Right-click a node, or an input in its parameters, and choose **Promote
  Input** to make that input a port of the compound.
- Right-click a node's setting (a seed, an attribute's name, a count) and
  choose **Promote**: inside a compound it becomes a parameter of the
  compound; at the top of the ICE graph, a parameter of the ICE operator.
- A compound costs nothing at run time: its nodes are put in its place before
  the graph runs.

Inside a locked scene compound, the ICE graphs of its operators are locked too.

## Variables inside

| Variable | Is |
|---|---|
| `$OPNAME` | Each inner operator's own name |
| `{instance}` | The instance's name |

Two instances of one definition make the same prim paths unless their
locations differ. Put `{instance}` in a path (`/lights/{instance}/key`) to keep
them apart.

## Limits

- Promoting isn't an undo step inside the compound (leaving it is).
- Spare parameters can't be added to ICE or MaterialX nodes, and there are no
  buttons yet.
- Pinning an instance to a version, and collecting a graph's definitions into
  a project, aren't built yet.

How compounds are built is in [Compounds: the design](dev/compounds.md).
