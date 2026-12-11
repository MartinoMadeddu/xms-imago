# Files and variables

## Graph files

A graph is saved as an **`.xms`** file: plain JSON holding every operator,
ICE graph and MaterialX graph. Older `.json` graphs open too.

- Opening a graph or an example over a graph that has operators asks whether
  to **Add** it beside them or **Open as new**.
- Anything that would replace unsaved work asks first: **Save**,
  **Don't save** or **Cancel**.
- Nothing is overwritten without asking: Save As, Save layout, Write FBX and
  Write USD offer **Replace** or **Cancel**.
- Paint strokes are saved beside the graph, in a `paint/` folder.

![Add or open: choosing what to do with an example over an existing graph](img/files-add-or-open.png)

## The file browser

![The file browser listing an image sequence and UDIM tiles](img/files-browser.png)

- Numbered files show as one sequence: `shot.####.exr 1-120`.
- With **UDIM** on, texture tiles show as one `<UDIM>` path.
- Each entry shows its size, when it last changed and its owner.
- Click to pick, double-click to open a folder or a file.
- **Show hidden** lists files and folders whose names start with a dot.

## Operator names

Operator names are unique within their graph.

- A new operator is numbered: `LoadUSD1`, `Merge2`.
- A name is one word. Spaces, `/`, `.` and `:` become `_`.
- Typing a name that is already taken adds a number: `Teapot1`.

ICE nodes follow the same rules inside their graph.

## Variables

Paths and command lines can hold variables, filled in when they are used.

**`$NAME` variables** are the same everywhere in the graph:

| Variable | Holds |
|---|---|
| `$OPNAME` | The operator's name |
| `$GNAME`, `$GDIR` | The graph file's name and folder |
| `$JOB` | The project folder: set in **File > Variables**, else the `JOB` environment variable, else the graph's folder |
| `$F`, `$F4` | The frame, and the frame padded to four digits |
| `$FSTART`, `$FEND`, `$FPS` | The scene's first and last frame, and its rate |
| Your own | Variables you add in **File > Variables**, saved with the graph |
| Anything else | The environment variable of that name |

**`{name}` variables** come down the wires: operators above publish them for
the operators below. Write USD publishes `{usd}`, Render Settings
`{renderer}` and `{delegate}`, Camera `{camera}`, and a Set Variable its own
rows. The nearest one above wins. Each operator's **Graph Variables** tab
lists what reaches it.

Examples: `$GDIR/usd/$GNAME.usda`, `renders/{camera}.$F4.exr`.

Type `$` or `{` in a field to list what it accepts. Write `${F4}_v2` to keep a
variable apart from the text after it, and `$$` for a dollar sign.
