# Collections and variants

A **collection** is a named set of prims that any operator can name at once.
A **variant set** is a choice a prim offers between versions of itself. Both
are written as USD has them.

## Collections

The **Collection** operator makes a named set of prims, written as USD's
`CollectionAPI`.

![A Collection gathering the forest's pines, listed in the Scene Explorer](img/collections-collection.png)

| Parameter | Does |
|---|---|
| **Name** | What `%name` calls it: letters, digits and `_` (`$OPNAME` by default) |
| **Collection Location** | The prim it's written on (`/collections` by default, made as a Scope if missing) |
| **Includes**, **Excludes** | Paths, patterns (`*`, `?`, `**`) or `%other` collections |
| **Explicit Only** | Off: an include takes its prim and everything below it, and the nearest include or exclude above a prim decides. On: only the prims named |

Patterns are matched against the scene coming in, so the collection holds
paths. A collection of the same name on the same prim is replaced.
Collections in loaded files are read too.

**Using one.** Type `%name` in any Prims Location list (Transform, Set
Attribute, Material Binding, Prune, Edit Primitive, ICE…) to take its
members, or **Pick** it from the list. In the Scene Explorer a collection is a
row under the prim holding it: click it to select its members, or drag it into
a Prims Location list.

## Variants

A prim with variant sets shows `variants` in the Scene Explorer, and its
Properties tab has a `variant:<set>` row for each set.

### Choosing a variant

Right-click a prim in the Scene Explorer, **Variant Select ▸ set ▸ variant**.
This adds a **Variant** operator in **Select** mode after the viewed operator,
or adds the choice to the viewed one.

The stage is composed again with the choice. Everything done to it above is
carried over:

| Prim | After the choice |
|---|---|
| Not changed by the variant | As it came |
| Changed by the variant | The new prim, keeping its placement, material, purpose and Set Attribute and Edit Primitive values. Geometry edits (Edit Poly, UV, ICE) are not carried over, and the panel says so |
| Brought by the variant | Added |
| Not in the chosen variant | Removed |

Going back to an earlier choice is instant. Put a Variant before any Reparent
of the same stage.

### Making a variant set

The **Variant** operator in **Create** mode makes a variant set from its
inputs, one variant per input after the scene.

| Parameter | Does |
|---|---|
| **Primitive Location** | The prim the set is on |
| **Variant Set** | The set's name |
| Each input's name | The variant's name |
| **Shown** | The variant the scene continues with |

A variant is what its input has below the location: shapes, meshes, or a
Load USD in Reference or Payload mode with its Primitive Location below the
Variant's (`/asset/car` for `/asset`). Write USD writes the set with every
variant, so the file switches as Imago does.

See the examples **Variant set: cube or sphere** and **Variant set: teapot or
vehicle** in **File > Examples > USD stages**.

## Limits

- Pattern collections (`membershipExpression`) and properties as members are
  not read.
- `%name` isn't resolved in the Primitive Inspector's list of operators
  touching a prim.
- A variant holds no sublayers: a sublayered stage in a variant is written as
  references to its prims.
