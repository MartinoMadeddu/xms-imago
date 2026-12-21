# Editing primitives

A stage comes in as primitives: each mesh, curves or points prim stays a
separate piece with its own path, material and purpose, passed from operator
to operator without being copied. This page covers the operators that change
prims: their values, their place in the hierarchy and their names.

| Operator | Does |
|---|---|
| [Set Attribute](#set-attribute) | Sets a value on prims: a primvar or the prim's own attribute |
| [Edit Primitive](#edit-primitive) | Edits prims as what they are, in a form of their values |
| [Interactive Edit Session](#interactive-edit-session) | Keeps what you do with the Viewer's handles, as steps |
| [Reparent](#reparent) | Moves prims under another prim |
| [Rename, Duplicate](#rename-and-duplicate) | Renames prims, or copies them beside themselves |
| [Delete Attribute, Rename Attribute](#delete-and-rename-attributes) | Removes or renames primvars |
| **Pick Primitives** | Marks the prims matching a pattern as picked, for the operators after it |
| **Prune Primitives** | Removes the prims its Prims Location lists, or keeps only those |
| **Unpack** | Merges every primitive into one plain mesh |

## Which prims an operator works on

Most operators have a **Prims Location** tab: a list of paths, patterns
(`/set/*`, `/set/**`) or collections (`%trees`). See
[Prims Location](parameters.md#prims-location). An empty list means every
primitive (or the ones Pick Primitives picked).

- **Transform** moves each chosen primitive by its placement. The geometry
  isn't copied.
- **Edit Poly** and the **UV** operators edit a single chosen primitive where
  it is: same path, material and placement. Several are merged into one first.
- **ICE** runs its graph on each chosen primitive, in the primitive's own
  space.
- Every other primitive passes through untouched.

## Set Attribute

Set Attribute sets one value per row on the prims its Prims Location names.
Here a path names that prim alone, of any type, so `kind` on `/forest` is one
value on `/forest`, not one on each mesh below it.

![Set Attribute's rows setting a primvar and a purpose on the pines](img/primitives-set-attribute.png)

| Context | Written as | Use it for |
|---|---|---|
| **Object** | `primvars:name`, constant | Data for shaders, inherited by the prims below: `displayColor`, a shader variation |
| **Property** | The prim's own attribute or metadata | `visibility`, `purpose`, `active`, `kind`, `instanceable`, `doubleSided`, `subdivisionScheme`, a camera's `focalLength`, `userProperties:*` |

**Pick** beside the name offers the common names with their types and allowed
values. Type any other name and choose its type: `bool`, `int`, `float`,
`double`, `string`, `token`, `float2`–`float4`, `color3f`, `asset`, or an
array (`1, 2, 3`; `(1, 0, 0), (0, 1, 0)`). When two rows set the same name,
the later one wins.

| Name | Effect in Imago |
|---|---|
| `visibility` = `invisible` | Hides the prim and everything below it |
| `active` off | Removes the prim and everything below it from the scene |
| `purpose` | Which Scene Explorer purpose toggle shows it |
| `documentation` | The prim's note, written as `doc` |
| `customData:<key>` | An entry of its `customData`, for tools; `:` in the key nests it |
| Any Object value | An Object attribute: the Primitive Inspector shows it, ICE reads it |

Values set on a group reach the prims below it as USD inherits them:
visibility and active always, purpose from the nearest prim that has one, an
Object value where the prim has none of its own. The Primitive Inspector's
**Properties** tab says where each value comes from.

**Keys.** ◇ beside a row keys its value at the playhead. Numbers, vectors and
colours blend between keys; the rest hold the earlier key's value. Metadata
can't be animated: a keyed row's first value is written.

Values per point, face or corner are ICE's job: see [ICE graphs](ice.md).

## Edit Primitive

Edit Primitive edits prims already in the scene, as what they are. The
quickest way to add one: select prims in the Scene Explorer and press
**Enter** (or right-click, **Edit Selected**). It's added after the viewed
operator, with its form in Parameters.

![Edit Primitive on the front camera: the changed Focal length marked with a pencil](img/primitives-edit-primitive.png)

Its **Type** follows the first prim named, and its form shows that prim's
values:

| Type | The form |
|---|---|
| Every type | Translate, Rotate, Scale, Visibility, Purpose, Active, Kind |
| Mesh | Double sided, Subdivision |
| Curves | Type, Basis, Wrap |
| Camera | Projection, focal length, filmback and offset, clipping, f-stop, focus distance |
| Light | Its UsdLux values, and under **Renderers** each renderer's own settings for lights (none chosen to start with, as on the Light operator); a value changed is written, the others stay the light's own or the renderer's default |
| RenderSettings | Camera, resolution, pixel aspect, data window, motion blur and depth of field off |

Made from a light or a camera (**Edit Selected** in the Viewer or the
Scene Explorer), the operator is named after it and takes its colour: editing
`/LGT_alpha_glow/Area_003` gives a yellow **edit_Area_003**. Each light or
camera gets its own: another `Area_003`, at `/LGT_kick/Area_003`, gets
**edit_Area_003_2** after it. A name typed by hand is kept.

**Only what you change is an override.** A changed value is marked with a
pencil, with a reset arrow beside it; the **Overrides** group lists them, with
**Revert all**. Everything else follows the prim, so a value the file
animates still comes through. Overrides can be keyed.

Overrides are absolute: an overridden Translate puts the prim there, under its
parent. To move prims *by* an amount, use Transform.

With an Edit Primitive selected, the Viewer's handles (**W**, **E**, **R**)
work on the first prim it names, and a drag overrides only the part it
changes.

## Interactive Edit Session

An Interactive Edit Session keeps what you do to prims in the Viewer: drag
the handles, type in the Selection bar, or use its Hide, Show and Deactivate.

- The first edit adds a session after the operator with the View flag, and
  moves the flag to it. Later edits go into it while it has the flag.
- Edits to the same prims gather into one **step** ("Move /pine"); selecting
  other prims starts a new step.
- Each step can be switched off, renamed, reordered or deleted. Values are
  absolute: the last step to set a value wins.

![An Interactive Edit Session's steps in Parameters](img/primitives-edit-session.png)

| Button | Does |
|---|---|
| **Freeze** | Makes the steps that are on one step; steps that are off are dropped |
| **Explode** | Replaces the session with one Edit Primitive per step, in order |

Sessions aren't keyed: they're for laying out a scene. To animate, use Edit
Primitive or Transform.

## Reparent

Reparent moves prims under another prim, each with everything below it.

| Parameter | Does |
|---|---|
| **Parent Location** | The new parent: a prim of the scene, or a new path made as an Xform |
| **Move** | **Primitives** (those its Prims Location names) or **Whole scene** |
| **Keep World Position** | On (default): what moves stays where it was. Off: it keeps its own transform and follows the new parent |

A name the new parent already has gets a number added (`set1`).

## Rename and Duplicate

**Rename** renames the prims its Prims Location names: **Find** is replaced by
**Replace**, then **Prefix** and **Suffix** are added. Characters USD doesn't
allow become `_`, and a name a sibling has gets a number.

**Duplicate** copies the prims its Prims Location names, beside them.

| Parameter | Does |
|---|---|
| **Copies** | How many |
| **Name** | Each copy's name: `{name}` is the prim's, `{n}` the copy's number (`{name}_{n}` gives `crate_1`, `crate_2`) |
| **Translate**, **Rotate**, **Scale** | How far each copy is from the one before, so 3 copies 2 apart in X sit at 2, 4 and 6 |

## Delete and rename attributes

**Delete Attribute** removes primvars from the geometry. **Names** takes words
separated by spaces or commas: `*` matches any run of characters, `?` one, and
`^` keeps a name (`* ^st` removes all but `st`). **Context** limits it to
Point, Face, Corner or Object attributes. Points are never removed.

**Rename Attribute** renames each word of **From** to the word in its place in
**To** (`Cd uv` to `displayColor st`). A `*` in both keeps what it matched:
`uv*` to `st*` makes `uv1` into `st1`.

Both list the attributes coming in, with how many primitives have each.

## How they're written

[Write USD](write-usd.md) writes each change over the file:

| Change | Written as |
|---|---|
| Set Attribute, Edit Primitive, Edit Session | The values as the prim's own attributes and metadata |
| A moved prim | Its own transform; prims below a moved group keep theirs |
| Reparent, Rename | A prim at the new path referencing the file's, the old one deactivated |
| Duplicate | A prim per copy referencing the original, with its transform |
| A removed attribute | Blocked (`primvars:Cd = None`); a rename writes the new name and blocks the old |

## Limits

- Reparent doesn't carry relationships to prims outside what moved, other
  than material bindings (light linking, skeleton bindings).
- Reparent and Rename don't move a collection's paths with the prims.
- Edit Primitive has no Material type yet.
- Arrays, dictionaries and most relationships aren't listed in the
  Properties tab.
