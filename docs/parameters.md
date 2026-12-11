# Parameters

The Parameters pane shows the selected operator's settings, in groups. Hover
over any parameter for an explanation.

![Parameters of a Transform operator, with a value being dragged](img/parameters-pane.png)

## Editing values

| To | Do this |
|---|---|
| Type a value | Type it and press **Enter**, or click away. **Esc** cancels |
| Drag a number | Drag it left or right. Hold **Shift** for fine steps |
| Change X, Y and Z together | Hold **Alt** (**Option** on macOS) while dragging one of them |
| Use a variable | Type `$` or `{` in a field to list what it accepts. See [Files and variables](files.md#variables) |
| Rename the operator | Edit **Name** at the top |
| Open the Parameters in a floating window | Double-click the operator (see [Node Graph](node-graph.md#going-inside)) |

Each finished edit is one undo step: a drag counts as one step when you let
go.

## Colours

Click a colour swatch to open the colour picker: a hue and saturation wheel,
a value bar, and R G B and H S V rows (plus A for colours with alpha). It
shows the colour before and after. **OK** keeps the change, **Cancel** puts
the old colour back.

Colours are in the scene's working space (ACEScg). You can type values above
1, for emission or lights; the bars stop at 1.

![The colour picker](img/parameters-colour-picker.png)

## Prims Location

Operators that work on existing prims have a **Prims Location** tab listing
the prims they act on.

| Write | To match |
|---|---|
| `/set/table` | That prim and everything below it |
| `/set/*` | Every child of `/set`, and everything below them |
| `/set/**/leg?` | `leg1`, `legA` and so on, at any depth under `/set` |
| `%name` | The members of a collection. See [Collections](collections-and-variants.md#collections) |
| *(nothing)* | Everything |

Each row shows how many prims it matches, in red when none. Drag rows from
the Scene Explorer to add them.

## Joint name patterns

Fields that choose joints by name, in Prune Joints, Fix Pose and Rename
Joints, take comma-separated regular expressions. Case is ignored and a
pattern matches anywhere in the name. **Pick** lists the names coming in, and
the field shows how many match.

## Compounds and spare parameters

Right-click a parameter to **Promote** it to the compound you're inside, or
to **Copy** and **Paste as Reference**. **+ Spare Parameter** adds a
parameter of your own. See [Compounds](compounds.md).
