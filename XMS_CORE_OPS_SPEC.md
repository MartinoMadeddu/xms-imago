# XMS Core Operator Specification

**Status:** Draft v0.6 (04/11/2026), checked against `main` at 341aff0 with
Edit Primitive's curves, the Primitive Inspector's edited values, colour
management, faster loading and playback, and the Image Viewer's 1:1
**Scope:** The minimum operator set needed to load, modify, author and render
OpenUSD scenes. **Principle:** One operator per USD concept (prims, properties,
composition arcs, collections, render prims). Operators edit a USD scene; they
do not translate it into a separate scene format.

Words follow `docs/dev/vocabulary.md`: a node of the scene graph is an **operator**,
its settings are **parameters** (in the Parameters pane), an object in the stage
is a **primitive** (prim for short). Each operator below has a **Status** in
Imago today:

| Status | Meaning |
|---|---|
| **Done** | The operator exists and works as described |
| **Partial** | It exists, with less than described (what is missing is listed) |
| **Read only** | Imago reads and keeps this from USD files, but no operator authors it yet |
| **Not yet** | Neither |

---

## 1. Conventions

### 1.1 What flows between operators

Every operator input and output carries one of three things (`EvalResult`):

| Kind | Meaning | Made by |
|---|---|---|
| **Primitives** | USD primitives, each with its path, geometry (`Geo`), placement, material binding and purpose. Prims read from a file keep their stage and what they were loaded as, so changes are written back as opinions over the file | Load USD, Cube, Sphere, Grid, Load FBX (Geometry output), Merge, Transform, Edit Poly, Prune |
| **Plain mesh** | One mesh with no path: not yet a primitive | Unpack, Merge set to Flatten, ICE on a plain mesh |
| **Clip** | A skeleton and its animation (FBX takes, mocap) | Load FBX (Clip, Rest), Test Clip, the animation and mocap operators |

There is no separate "packed" state: "packed" was dropped from the vocabulary,
and everything that has a path is a primitive. FBX meshes come in as primitives
too; only clips stay outside USD for now.

The scene is what the operator with the **view flag** puts out (the viewed
output, for operators with several). There is no Output operator: one operator
always has the view flag, as Houdini's display flag. The Viewer draws that
scene, the Scene Explorer lists it as its tree and the Primitive Inspector shows
it.

### 1.2 Merge rule

Status: **Done** (any number of inputs, one kept free).

The **first input drives** the result. Merge has a **Mode**: Auto (by the first
input), Primitives, Flatten.

- First input **primitives** (Auto): the inputs are merged as primitives, each
  keeping its path. A plain mesh among them becomes a primitive at `/mesh`.
- First input a **plain mesh or a clip** (Auto): everything is flattened into
  one plain mesh, as Unpack does.
- On a path two inputs have, the **later input is stronger**, as an `over` on
  the same path: its prim takes the first one's place, and what it leaves unset
  (material, stage, purpose) is read from the first. A shape put on the path of
  a file's prim is written as a change to that prim.

### 1.3 Targeting model

All targeting reduces to two parameter types:

| Type | Used by | Status | Description |
|---|---|---|---|
| **Primitive Location** | Create operators (Cube, Sphere, Grid) | **Done** | One path that sets where the new prim is, e.g. `/root/char/geo`. Typed text is made a valid USD path. Parents on the path are Xforms |
| **Primitive Locations** | Operators that work on a subset of the scene | **Done** on Transform, Edit Poly, Prune | An ordered list, one path per row, in the operator's **Prims Location** tab (second tab of the Parameters pane). Each row shows how many incoming prims it matches. Filled by typing, by **+ Add Location** (the rows selected in the Scene Explorer), by Pick (the paths coming in), or by dragging prims from the Scene Explorer onto the operator, its tab or + Add Location. Several rows can be selected and dragged at once (Ctrl/Cmd, Shift) |

List entries accept:

| Entry | Status |
|---|---|
| Absolute paths: `/root/char/geo/head`. A path takes that prim **and everything below it** | **Done** |
| Wildcards: `*` any run of characters within a name, `?` one character, `**` any number of levels: `/root/*/*/glass`, `/set/**/lamp*`. `/` takes everything | **Done** |
| Collection references (section 8): `%name` takes the collection's members | **Done** |
| Exclusion entries (proposed: prefix `-`) | Not yet |

Rules:

- An **empty list means every primitive**: the operator works as it would with
  no list. Exception: Prune with an empty list prunes nothing.
- The list belongs to its operator. The operators after it see the primitives as
  they came in, not the list.
- Pick Primitives, the older way of choosing prims for the operators below it,
  stays for older graphs. An operator with an empty list still works on what an
  upstream Pick chose.
- The operators that have the Prims Location tab are listed by
  `core::locations::takes_locations`. Each subset-aware operator in this spec
  adds itself there.
- An operator that sets a value on a prim **names** prims instead
  (`core::locations::names_prims`, Set Attribute): a path is that prim alone, of
  any type (a group, a camera, a light as well as a mesh), so a value on a group
  is one opinion on the group. `/set/*` names the children of `/set`, `/set/**`
  `/set` and everything below it. **Done**

> One convention covers Prune, Material Assign, Set Attribute, Variant Select
> and every other subset-aware operator.

### 1.4 Compounds

Status: **Done** for the scene graph and ICE (`docs/dev/compounds.md`).

- Any operator network can be wrapped in a **Compound** (Make Compound), and an
  ICE network in an ICE compound; definitions are `.icd` files in a library.
- Compounds expose chosen parameters (Promote, Promote Group) and are dived
  into as ICE graphs are: double-click, or ↓ and ↑. Locked, a compound follows
  its definition; Make Editable gives the instance its own copy.
- **Nested compounds are supported.**
- References: any parameter can follow another operator's of its kind; spare
  parameters can be added to any operator.
- Not yet: materials as compounds (section 9), Ramp, Viewer tools inside
  compounds, shipped compounds.

### 1.5 Operator definition template

Each operator below is described with: **Purpose**, **Inputs**, **Parameters**,
**Targeting** (Primitive Location / Primitive Locations / none), **USD mapping**
and **Status**.

---

## 2. Stage I/O

### 2.1 Load USD
- **Purpose:** Open a layer from disk and output its stage as primitives.
- **Inputs:** none
- **Parameters:** file path; load mode (`open`, `reference`, `payload`,
  `sublayer`); population mask (optional); load payloads on/off
- **Targeting:** Primitive Location (mount location when loaded as reference or
  payload)
- **USD mapping:** `UsdStage::Open`, references, payloads, sublayers
- **Status:** **Partial.** A **Population Mask** (rows of paths: those prims,
  below and above them, the rest not read; Write USD leaves the rest as the file
  has it). Opens `.usda`, `.usdc` and `.usdz` composed
  (sublayers, references, payloads, inherits, specializes, variants), one
  primitive per mesh, curves or points prim, with materials, purposes and
  instancing; cameras, lights and skeletons are listed. **Modes:** Sublayer (the
  whole stage at its paths, written as a sublayer), Reference and Payload (the
  file's default prim, or a named one, at a Primitive Location, `/root` by
  default, its paths rebased; written as `references` or `payload` on that prim,
  with the axis and unit transform where the file's differ from the layer's).
  Every time sample is read: the timeline plays the file's animation through
  the graph. Alembic (`.abc`) opens as a USD layer, as `usdAbc` makes it. The
  file's `renderSettingsPrimPath` is read. A big stage is read boxes first,
  each value read once; a frame of a stage where only transforms and geometry
  move is made from those prims alone. Not yet: `open` as its own mode, payload
  control, layer offsets.

### 2.2 Write USD (Save / Export Layer)
- **Purpose:** Write the authored result to disk.
- **Inputs:** scene
- **Parameters:** file path; format (`usda`, `usdc`, `usdz`); flatten on/off;
  target layer (root, session, specific sublayer)
- **Targeting:** none
- **USD mapping:** `Export`, `Flatten`, `Save`
- **Status:** **Partial.** Write USD writes an **override layer** (`.usda`): it
  sublayers each stage's file and holds only what changed (moved prims, changed
  points, topology and primvars, blocked attributes, pruned prims deactivated,
  material binding and purpose, Set Attribute's and Edit Primitive's values, a
  group's transform on the group). Prims made in Imago are written as `def`s
  under `def Xform` parents, with a `defaultPrim`; Reparent's moves as
  references to the file's prims at their new paths, the old ones deactivated;
  the RenderSettings rendered named in `renderSettingsPrimPath`. The scene's
  range is written by default, what changes as `timeSamples`. **Flatten**: one
  file of the whole scene, the stages and Imago's changes composed into it (the
  override layer flattened, as `UsdStage::Flatten`), time samples kept, `.usda`
  or `.usdc`. Not yet: `usdz`, choosing the target layer; a flattened native
  instance is written as copies (openusd's flatten).

### 2.3 Sublayer
- **Purpose:** Add layers to the layer stack.
- **Inputs:** scene
- **Parameters:** ordered layer list; insert position; layer offset/scale
- **Targeting:** none
- **USD mapping:** `subLayerPaths`
- **Status:** **Read only** (sublayers are resolved on load).

### 2.4 Cache / Freeze
- **Purpose:** Bake an upstream result so it stops recomputing.
- **Inputs:** scene
- **Parameters:** cache on/off; invalidate
- **Targeting:** none
- **Status:** **Partial**, as a flag rather than an operator: Freeze on any
  operator's title holds its result through changes upstream (saved with the
  graph; the result itself is not, so it cooks once when the graph is opened).
  Every operator's result is otherwise kept until it or something above it
  changes (keyed by parameters and inputs). Not yet: keeping a frozen result on
  disk.

### 2.5 Layer Break
- **Purpose:** Write USD below it writes only what comes after it (Solaris'
  Layer Break).
- **Inputs:** scene
- **Parameters:** none
- **Targeting:** none
- **USD mapping:** the layers above stripped from the written layer
- **Status:** **Done.** Write USD writes its layer less the layer at the
  nearest Layer Break on each way up (through Merges): opinions there already
  left out, the stages' files above it not sublayered, prims gone since
  deactivated. The Viewer and renders see everything. Not yet: a Layer Break
  inside a compound.

---

## 3. Prim Creation

All operators in this section take a **Primitive Location**. Parents on the path
are created as Xforms.

### 3.1 Create Prim
- **Purpose:** Generic prim creation.
- **Parameters:** name; schema type; specifier (`def`, `over`, `class`); applied
  API schemas
- **USD mapping:** `DefinePrim`, `OverridePrim`, `CreateClassPrim`
- **Status:** **Not yet.**

### 3.2 Xform / Scope
- **Purpose:** Grouping prims (Xform has a transform, Scope does not).
- **Status:** **Partial.** Xforms are made implicitly for the parents of a
  Primitive Location. No operator authors one on its own, and there is no Scope.

### 3.3 Basic Primitives
Cube, Sphere, Cylinder, Cone, Capsule, Plane.
- **Parameters:** size/radius/height/axis; transform; subdivision hint
- **USD mapping:** `UsdGeomCube`, `UsdGeomSphere`, `UsdGeomCylinder`,
  `UsdGeomCone`, `UsdGeomCapsule`, `UsdGeomPlane`
- **Status:** **Partial.** Cube, Sphere and Grid (the Plane) exist as
  **shapes**: they make `Mesh` prims, so Edit Poly, the UV operators and ICE can
  edit them. Not yet: Cylinder, Cone, Capsule, and an option to author the
  implicit `UsdGeom` schemas instead of a mesh. Implicit shapes in files are not
  read yet.

### 3.4 Mesh / BasisCurves / Points
- **Purpose:** Author or import explicit geometry.
- **Parameters:** points; face counts/indices (mesh); curve basis/type/wrap
  (curves); widths; normals; subdivision scheme
- **USD mapping:** `UsdGeomMesh`, `UsdGeomBasisCurves`, `UsdGeomPoints`
- **Status:** **Partial.** All three are read with their primvars, kept as
  authored, shown in the Primitive Inspector (Point, Edge, Face, Corner, Object,
  with the intrinsics) and written back by Write USD. Edit Primitive (6.6) sets
  curves' type, basis and wrap and a mesh's `doubleSided` and
  `subdivisionScheme`. Explicit geometry comes from files, shapes and ICE;
  there is no operator that authors raw points or indices.

### 3.5 Camera
- **Parameters:** projection; focal length; horizontal/vertical aperture;
  clipping range; focus distance; f-stop; shutter open/close
- **USD mapping:** `UsdGeomCamera`
- **Status:** **Partial.** Cameras are primitives with no geometry
  (`Prim::camera`): a file's, read with every value above but the shutter, and
  the **Camera** operator's, at a Primitive Location with Translate and Rotate.
  Transform moves them; Edit Primitive (6.6) edits any camera's lens and
  transform, a file's written as its own attributes; Write USD writes the
  operator's as `def Camera` and a file's moved camera as its transform; a
  pruned one is deactivated. A file's animated lens plays from its time samples
  (apertures and clipping range read at the start time). The Viewer draws them
  and looks through any of them (its camera menu), showing the whole gate. Not
  yet: shutter, gate offsets and depth of field in the Viewer.

### 3.6 Lights
Rect, Disk, Sphere, Cylinder, Distant, Dome, Portal.
- **Parameters:** intensity; exposure; color/temperature; shaping (cone, focus);
  texture (dome); size
- **USD mapping:** `UsdLux*` schemas, `LightAPI`, `ShapingAPI`, `ShadowAPI`
- **Status:** **Partial.** Lights are primitives with no geometry
  (`Prim::light`, `core::light`): a file's, read with every value (LightAPI's,
  each type's, cone shaping), moved by Transform and written back, and the
  **Light** operator's: one operator with a Type (Dome, Rect, Point, Sphere,
  Disk, Cylinder, Distant), an add-menu entry per type, its parameters laid out
  from `assets/usdlux.json` (OpenUSD's schemas), written as `def DomeLight` and
  so on with every value; drawn in the Viewer as their shapes, in their colour,
  picked by them. Edit Primitive (6.6) edits any light's values, a file's
  written as its own attributes. Not yet: lighting with them, Portal,
  ShapingAPI and ShadowAPI in the operator.

### 3.7 Point Instancer
- **Parameters:** prototypes (relationship); proto indices; positions;
  orientations; scales; velocities; angular velocities; ids
- **USD mapping:** `UsdGeomPointInstancer`
- **Status:** **Partial.** Instancers and native instances are read and drawn by
  GPU instancing, and Transform moves their placements. Nested instancers (in
  another's prototype) are drawn through the outer one at each of its copies,
  down to four deep, and follow its points. Authored by ICE's Instancer
  (positions, prototypes, proto indices, orientations, scales, at a path
  chosen), kept as a file's are and written as a `PointInstancer` with its
  prototypes below it (see `docs/ice.md`); a prototype taken from a file
  unchanged is a reference to the file's prim. A file instancer's prototypes
  take edits as any prim (an `over`, every copy changing). Not yet: a
  prototype from a file changed after the Instancer written as a reference
  with its changes over it.

---

## 4. Hierarchy Editing

All operators in this section take **Primitive Locations**.

| Operator | Purpose | Key parameters | Status |
|---|---|---|---|
| **Merge** | Combine scenes (rule in 1.2) | Mode (Auto, Primitives, Flatten); later input stronger on the same path | **Done** (any number of inputs; the conflict rule not yet a parameter) |
| **Reparent / Graft** | Move prims under a new parent | Parent Location; Move (Primitives, Whole scene: every root prim); Keep World Position | **Done** (Reparent): a name the Parent has gets a number; what comes after sees the new paths; a file's prim is written as a `def` referencing it at its new path, deactivated at the old one, a binding to a material outside it written again. Not yet: other relationships to prims outside a moved prim (light linking, skeleton bindings), reparenting to the root |
| **Rename** | Rename prims | find/replace; pattern; prefix/suffix | **Done**: the prims the Prims Location tab names; a name a sibling has gets a number; written as Reparent writes a move |
| **Duplicate** | Copy prims | count; naming pattern; per-copy transform | **Done**: Copies, Name (`{name}_{n}`), Translate, Rotate, Scale per copy in the parent's space; a file's prim copied is a `def` referencing it, the original left active |
| **Prune / Delete** | Remove prims | Matches: Remove / Keep only (the invert) | **Done** (Prune Primitives; written as `active = false`) |
| **Isolate** | Keep only the selected subtree | include ancestors on/off | Covered by Prune set to Keep only |
| **Set Active**, **Set Kind**, **Set Purpose**, **Set Visibility** | Activate prims; assign kind, purpose, visibility | | Not separate operators: each is a **Property** row of Set Attribute (6.1): `active`, `kind`, `purpose`, `visibility`. **Done** through Set Attribute |

Imago operators not in the original list:

| Operator | Purpose | Status |
|---|---|---|
| **Pick Primitives** | Choose prims for the operators after it, by regular expression | **Done**, kept for older graphs; Primitive Locations replace it |
| **Edit Primitive** | Edit prims as what they are, with overrides (6.6) | **Done** |
| **Unpack** | Every primitive as one plain mesh | **Done** |

---

## 5. Composition Arcs

All take **Primitive Locations** (targets) unless noted. Arc strength follows
USD's LIVRPS ordering: Local, Inherits, VariantSets, References, Payloads,
Specializes.

Status for the whole section: **Read only**, but for references and payloads to
a file. Every arc is resolved when a file is loaded (what usdview shows, Imago
shows). Load USD's Reference and Payload modes author one reference or payload
to its file's prim (2.1); there is no operator yet adding an arc to a prim
already in the scene.

| Operator | Purpose | Key parameters |
|---|---|---|
| **Reference** | Add reference arc | asset path; target prim; layer offset; list-edit op (prepend/append/explicit) |
| **Payload** | Add payload arc | asset path; target prim; load on/off |
| **Load / Unload Payload** | Control payload population | list; load rule |
| **Inherit** | Add inherit arc to a class | class path |
| **Specialize** | Add specialize arc | source path |
| **Variant Set** | Define a variant set and its variants | set name; variant names; per-variant edits (sub-network). **Done**: the Variant operator's Create mode, its variants new prims and referenced stages (5.1) |
| **Variant Select** | Choose a variant | set name; variant name. **Done**: the Variant operator's Select mode (5.1) |

> **Open question:** do list-edit operations (prepend/append/delete/explicit)
> need to be exposed on every arc operator, or only in an advanced tab? (A third
> tab next to Parameters and Prims Location would fit the Parameters pane as it
> is.)

### 5.1 Variant

One operator, its **Mode** Select or Create. **Done.**

- A stage's variant sets are read as it loads, names and selections only
  (`StageNode::variants`); the Scene Explorer marks the prims that have them,
  and the Properties tab lists them.
- Select's choices are rows of prim, variant set and variant, from dropdowns;
  a Scene Explorer row's right-click (Variant Select) adds one.
- The stage is composed again with the choices in a session layer, cached by
  choice. Prims outside the switched prim, or inside it but left unchanged,
  pass through with their edits; prims the variant changed keep placement,
  material, purpose and set values, and say what reshaped geometry was lost;
  prims it brings are added unless pruned above.
- Write USD writes the choices as `variants` on `over`s.
- Create makes a set on the prim at its Primitive Location (an Xform when no
  stage has it), a variant per input after the scene, each what its input
  has below the location: prims made in Imago, and stages referenced or
  payloaded there, whole; the scene goes on with the one shown. The
  set travels with the shown prims (`Opinions::variant_set`), so Select and the
  Scene Explorer choose among its variants, and Write USD writes `variantSets`,
  the selection and every variant: made prims as `def`s, stages as their
  arcs with their edits as `over`s, inside the variant.
- A sublayered stage goes in with what it has below the location, written as
  references to the file's prims just below it, placed where Imago shows them.
- Not yet: a variant's arc on the prim holding the set itself (its stage's
  Primitive Location the set's).

---

## 6. Properties & Attributes

All take **Primitive Locations**.

**What the scene graph writes, and what ICE writes.** Scene-graph operators
author light opinions: one value per primitive, which keep the override layer
small. Values per point, per face or per corner are ICE's, once it is
refactored: changing them rewrites the primitive's whole arrays, and Write USD
writes them in full. Geometry operators (Edit Poly, the UV operators) still
change topology, points and UVs, which is what they are for.

Attribute contexts in Imago map to USD interpolations: Object = `constant`,
Point = `vertex`, Face = `uniform`, Corner = `faceVarying`. `varying` is read as
Point and has no context of its own yet. Every Imago attribute is a primvar
(`primvars:name`), apart from the built-in `points`, `normals` and `widths`.

### 6.1 Set Attribute
- **Purpose:** One value per primitive, for anything the scene graph sets on a
  prim: a primvar the renderer sees, or a property of the prim. The only "set"
  operator of the scene graph: it does what USD's Set Attribute, Set Primvar,
  Set Metadata, Set Active, Set Kind, Set Purpose, Set Visibility and
  Subdivision Scheme do.
- **Parameters:** a list of rows, one value each, so one operator can set
  several things on the same prims. Each row: context; name; value type; value;
  time (default value, or a sample at the current frame).
- **Context:**

  | Context | Written as | Use |
  |---|---|---|
  | **Object** | `primvars:name`, `interpolation = "constant"` | Data for rendering: shaders read it by name, and on a group it reaches every prim below that does not set its own (`displayColor`, a shader variation id) |
  | **Property** | the prim's own attribute or metadata, `name` as typed | What the prim is and how it is used: schema properties (`visibility`, `purpose`, `subdivisionScheme`, `doubleSided`, a camera's `focalLength`, a light's `intensity`), metadata (`active`, `kind`, `instanceable`), and data that is not for rendering (asset ids, `userProperties:*`). Not seen by shaders, not inherited, on any prim type |

- **Property presets:** the name field offers the common ones, each with its
  type and, where USD fixes them, its values:

  | Property | Values | Written as |
  |---|---|---|
  | `visibility` | `inherited`, `invisible` | attribute (`token`), may be time-sampled |
  | `purpose` | `default`, `render`, `proxy`, `guide` | attribute (`uniform token`) |
  | `active` | on, off | metadata |
  | `kind` | `component`, `subcomponent`, `group`, `assembly` | metadata |
  | `instanceable` | on, off | metadata |
  | `subdivisionScheme` | `catmullClark`, `loop`, `bilinear`, `none` | attribute (`uniform token`) on meshes: the subdivision the renderer does, as opposed to Edit Poly's Subdivide, which changes the mesh |
  | `doubleSided` | on, off | attribute (`uniform bool`) |

  Any other name can be typed, with its value type chosen.
- **Value types:** `bool`, `int`, `float`, `double`, `string`, `token`,
  `float2`/`float3`/`float4`, `color3f`, `asset`; arrays `int[]`, `float[]`,
  `float3[]`, `color3f[]`, `string[]`, `token[]`.
- **USD mapping:** `UsdGeomPrimvarsAPI::CreatePrimvar` (Object);
  `UsdAttribute::Set` or `UsdPrim::SetMetadata` (Property, chosen by the name)
- **Notes:**
  - Object values show in the Primitive Inspector's Object tab, as Object
    attributes do. Property values show in its Properties tab, with where each
    comes from: the file, Imago, the Set Attribute operator that set it, or the
    group it is inherited from.
  - Both contexts reach prims without geometry (an Xform, a camera, a light, a
    material): their values are opinions in the stage's tree
    (`StageTree::opinions`), written by Write USD as `over`s on their path. The
    Xforms Imago makes above a shape's Primitive Location take values too: each
    primitive below carries them (`Prim::above`), and Write USD writes them once
    on the Xform.
  - Values per point, face or corner are not offered: they are ICE's (see
    above).
  - Arbitrary metadata beyond the presets (`customData`, `documentation`) can
    come later as more Property names.
- **Status:** **Partial.** Rows of Object and Property values, the presets
  above, every value type, on the prims its Prims Location tab names (any prim
  of a stage) or, with none, on every primitive coming in (or the picked ones).
  In Imago: an Object value is an Object attribute of the primitive's `Geo`;
  `purpose` is the primitive's purpose; `active` off takes the prim, and what is
  below it, out of the scene; `visibility` invisible hides it, and what is below
  it, in the Viewer. Write USD writes them all (`primvars:name` constant,
  attributes, `uniform` where the schema has it, metadata). Values on a group
  are inherited below it in Imago as in USD: visibility, active, purpose where a
  primitive has none, Object values where it has no attribute of that name
  (shown in the Primitive Inspector). Arrays; keys on a row (a value a frame,
  written as time samples); `documentation` (the prim's `doc`) and
  `customData:<key>` entries, nested by `:`. Not yet: inherited Object values
  read by ICE.

### 6.2 Set Relationship
- **Parameters:** relationship name; target list; list-edit op
- **Status:** **Not yet** (material binding is the only relationship written,
  when it changed).

### 6.3 Transform
- **Parameters:** translate; rotate (with order); scale; pivot; xformOp stack
  order; reset xform stack
- **USD mapping:** `UsdGeomXformable` xformOps
- **Status:** **Partial.** Translate, Rotate, Scale, **Rotate Order** (the six
  of USD's `rotateXYZ`…: XYZ turns about X first, about the world's axes, the
  default; graphs saved before it keep turning as ZYX) and **Pivot** (scale and
  rotation about it, as USD's translate, pivot, rotate, scale, inverse pivot),
  on the prims its Prims Location tab lists (or every prim). Moves placements,
  not points; instanced copies move as matrices; clips move too. Written back as one
  `xformOp:transform` that keeps the prim following its parents;
  `!resetXformStack!` is read and kept. Edit Primitive (6.6) sets a prim's own
  transform absolutely, a group's moving what is below it. Not yet: authoring
  separate xformOps.

### 6.4 Attribute Delete / Rename
- **Parameters:** attribute name pattern; new name
- **Status:** **Done.** Delete Attribute takes away the attributes a pattern
  names (words, `*` and `?`, `^` to keep one), in one context or any; Rename
  Attribute renames each word of From to the word of To in its place, a `*` in
  both keeping what it matched (`uv*` to `st*`); a new name replaces one there
  was. Both on the primitives' geometry, the Prims Location tab's or every
  one; `points` is never touched. Write USD writes what went as blocked
  (`= None`), a rename as the new name written and the old one blocked.

### 6.5 ICE (programmable operator)
- **Purpose:** Programmable operator for deformers and primvar manipulation:
  where values per point, face and corner are written.
- **Status:** **Partial.** The ICE operator holds an ICE graph that runs per
  primitive, in its own space, on the ICE engine (`crates/xms-ice`): an
  Execution Ports node runs Set Data nodes over every point, face, corner or the
  object; Get Data, constants and maths feed them (see `docs/ice.md`). Get Data
  reads across contexts (a face its points, a point the faces around it, made
  one by average, sum, min or max) and lists every attribute of the geometry
  coming in, with what the topology gives under the Primitive Inspector's names
  (a face's corners, first corner, normal, area; a corner's point, face and
  place in it). Set Data writes into any context in the same way (a face from
  its points, a point from the faces around it). Arrays and lists (Get Array
  Data), Scatter on Surface and the Instancer, and spatial queries: Closest
  Point on Surface searches a reference input's meshes (taken into the graph's
  space, a BVH over their faces and curves) and Get Data and Get Array Data read
  there, at a Polygon and Param UV (Houdini's `primuv`), and from another prim of
  the same topology through their Geometry input (attribute transfer by
  element, or places read on an animated copy). What the topology and points
  give are **intrinsics**, one list (`xms_geo::intrinsics`) named
  `intrinsic:…` (`intrinsic:area`, `intrinsic:pointCount`, an Object's counts,
  bounds and transform, a curve's length), which Get Data reads, Set Data
  refuses and the Primitive Inspector lists. ICE compounds (1.4). ICE results
  are kept as other operators' are, keyed by their graph. Not yet: neighbours,
  closest points on points, ray casts, snippets. A graph file keeps each ICE
  node's graph.

### 6.6 Edit Primitive
- **Purpose:** Edit prims already in the scene as what they are: one operator
  for every kind of prim, its form that kind's (Solaris' Camera Edit, Light
  Edit and Edit Properties in one).
- **Parameters:** Type (Xform, Mesh, Curves, Points, Camera, Light,
  RenderSettings; set from the first prim named); the form of that type with
  the prim's values. Every type but RenderSettings has the Xform section
  (Translate, Rotate, Scale, Visibility, Purpose, Active, Kind); Mesh adds
  Double sided and Subdivision; Curves Type, Basis and Wrap; Camera the lens
  and gate; Light its UsdLux values; RenderSettings Render Commons' values by
  their USD names.
- **Overrides:** a value changed is an override (✎, ↺ to give it back, an
  Overrides group with Revert all), the only thing applied, saved and keyed;
  the rest follows the prim. Only Edit Primitive has overrides: every other
  operator's parameters are its values.
- **Targeting:** Primitive Locations, naming prims (a group, a camera, a light
  as well as a primitive). **Edit Selected** (Enter or right-click in the Scene
  Explorer or the Properties tab) adds one on the selected prims.
- **USD mapping:** `over`s with the overridden attributes, metadata and
  `xformOp:transform`; a file's RenderSettings as an `over` of the overrides.
- **Status:** **Done**, with the Viewer's handles on its first prim. Not yet:
  materials, Points' own values.

---

## 7. Time & Animation

| Operator | Purpose | Key parameters | Status |
|---|---|---|---|
| **Time Shift / Retime** | Offset or scale time | offset; scale; hold/loop | Partial: Retime, Time Warp, Trim, Loop and Set Timecode exist **for clips**; not yet for USD time samples |
| **Set Time Samples** | Author samples | attribute; sample list | Not a separate operator: keys on any operator, and the file's own samples, are written by Write USD over the scene's range |
| **Resample** | Interpolate to a new sample set | rate; interpolation (held/linear) | Partial: Retime (Resample) for clips |
| **Motion Blur Attrs** | Velocity, acceleration, shutter | velocities attr; accelerations attr; shutter open/close | Partial, not an operator: the Camera's Shutter (`shutter:open`, `shutter:close`); renders from Imago sample the scene at the shutter's open and close; a Point attribute `velocities` or `accelerations` is written as the schema's. Not yet: velocities computed from the points |
| **Keys** | Any operator's numbers set by frame | channels of keys; tangents; infinity | **Done** as channels on any operator, shaped in the Curve Editor (`core::keys`, `docs/keys.md`); cooked at the playhead; S tapped alone keys the selected operator. Write USD writes what they animate as time samples over the range |
| **Local Animation** | Key the parameters of the operator before it, on frames of its own | start; end | **Done** (`node_graph::local`) |
| **Merge Animation** | Merge, each input moved in time | align (frame to frame, first, last, middle, stretch, shrink); match rate | **Done** for animated parameters; for clips, only input A's is put out, retimed by Stretch and Shrink |

A stage's time samples are read over its range (transforms, visibility, points
and primvars, instancers, cameras' lenses, lights' values), Alembic's too.
Topology that changes over time, skeletal animation, skinning, blend shapes and
value clips from USD are not read yet. Imago's mocap operators
(Split Characters, Retarget, Reach, Body Collide, Capture, Skin…) work on clips
and stay outside this spec, as do the rigging operators (Rig Guide, Build
Skeleton, Hard Bind, Envelope, Range of Motion, Delta Mush, Bake Weights,
Rigid Bind, Rigid Skin, Rig Proxy; see `docs/rigging.md`).

---

## 8. Collections & Linking

Status: **8.1 and 8.2 done**, 8.3 not yet. Collections are the third kind of
Primitive Locations entry (1.3): `%name`.

### 8.1 Create Collection
- **Parameters:** name; Collection Location (`/collections`); include list; exclude
  list (paths, patterns, `%other`); Explicit Only (`explicitOnly`, else
  `expandPrims`)
- **USD mapping:** `UsdCollectionAPI`
- **Done**: the **Collection** operator; collections read from files; listed
  in the Scene Explorer under the prim holding them, selecting their members. Not yet:
  `expandPrimsAndProperties`, `membershipExpression`. See `docs/usd.md`

### 8.2 Light Linking / Shadow Linking
- **Targeting:** Primitive Locations of the lights
- **Parameters:** include collection; exclude collection
- **USD mapping:** `collection:lightLink`, `collection:shadowLink` on
  `UsdLuxLightAPI`
- **Done**: the **Light Linker**, a table of links: lights and prims (paths,
  patterns, `%collection`), Light and Shadow on, off or as they come in;
  files' links are where it starts from. See `docs/usd.md`

### 8.3 Material Binding by Collection
- **Parameters:** collection; material; binding strength
- **USD mapping:** `UsdShadeMaterialBindingAPI::Bind(collection, ...)`

---

## 9. Materials

Materials are **read**: UsdPreviewSurface, OpenPBR and Standard Surface, with
the texture behind each input, listed in Load USD's parameters and drawn in the
Viewer (colour, emissive, opacity textures; PNG, JPEG, TIFF, TGA, HDR, OpenEXR;
UDIM tiles from a `<UDIM>` path). Bindings stay with their prims and are written
back when changed. The Material operator makes a UsdPreviewSurface (9.1);
Material Binding puts materials in the scene and binds them (9.2).

### 9.1 Create Material
- A **compound operator**: contains other operators, and you can dive into the
  graph inside.
- Nested compounds are supported.
- **Outputs:** surface, displacement, volume
- **USD mapping:** `UsdShadeMaterial`, with a shading network underneath
- **Status:** **Partial.** The **Material** operator is the simple form: a
  UsdPreviewSurface with fixed inputs (diffuse and emissive colour, metallic,
  roughness, opacity, opacity threshold, IOR, clearcoat) and a texture file per
  input (diffuse, emissive, metallic, roughness, opacity, normal, occlusion).
  Its output is one material, named by the operator; viewed, it is drawn on a
  sphere. Written as a `Material` with a `UsdPreviewSurface`, a `UsdUVTexture`
  per file and a `UsdPrimvarReader_float2` for `st`. The graph form is the
  **MaterialX** operator (9.4), which puts out the same material; the Material
  operator stays as the quick form.

### 9.2 Material Assign (Mat Bindings)
In Imago: **Material Binding**.
- **Inputs:** the scene, on top; one port per material, on the left, numbered
  (the materials feed into the operator)
- **Material Library Location:** where the plugged materials go in the scene,
  `/materials` by default, each by its operator's name. Two materials with one
  name are reported.
- **Parameters:** an ordered **binding list**. Each row is a numbered entry
  holding a location pattern, as in a Prims Location tab:

  ```
  1  /root/char/geo/head
  2  /root/char/geo/body
  3  /root/*/*/glass
  4  (empty row for the next entry)
  ```
- **Per-row options:** material: the input of the same number by default, any
  input with a material, or Location: a material already in the scene, by path,
  on a line under the row (typed, picked or dropped); strength
  (`strongerThanDescendants` / `weakerThanDescendants`); purpose (`allPurpose`,
  `preview`, `full`)
- **USD mapping:** `UsdShadeMaterialBindingAPI`
- **Status:** **Partial.** Material Binding: the scene on top, a material input
  per number on the left (one always free), the Material Library Location, and
  its rows on its Bindings tab (same matching rules, a count per row, drag and
  drop from the Scene Explorer), each with a Material column. The later row
  wins. Written as `def Material`s under Scopes and `material:binding` on each
  primitive; each row's purpose (All, Preview, Full: `material:binding`,
  `:preview`, `:full`, the later row winning for each) and strength
  (`bindMaterialAs`), the Viewer drawing the preview binding. Not yet: a binding
  on a group kept as one inherited opinion, collections, files' purpose
  bindings and strengths read.

> **Rule (recommended):** when two rows match the same prim, the **later row
> wins**, as the later input wins in Merge.

### 9.3 Material Variants
- Uses Variant Set / Variant Select (section 5) scoped to a material.
- **Status:** **Not yet.**

### 9.4 Shading Nodes
- MaterialX standard library nodes
- Studio OSL-backed nodes (wrapped as nodedefs)
- OpenPBR surface
- **Output nodes:** Surface, Displacement, Volume
- **Status:** **Partial.** The **MaterialX** operator holds a graph of these, a
  graph kind of its own (see [MaterialX](docs/materialx.md)): MaterialX 1.39's
  libraries (stdlib, pbrlib, bxdf with standard_surface, open_pbr_surface,
  UsdPreviewSurface and gltf_pbr, cmlib, nprlib, lights), 824 definitions of 226
  nodes, each node's definition chosen from the types connected to it. Edited in
  the Node Graph pane, its nodes' parameters laid out from their definitions;
  saved as its MaterialX document; written by Write USD as a MaterialX shading
  network (`outputs:mtlx:surface`, each shader's `info:id` its definition);
  shown in the Viewer by its surface shader's values and textures. `.mtlx` files
  imported (each material an operator, node graphs laid out flat; every
  MaterialX example reads) and written; a stage's MaterialX and
  UsdPreviewSurface materials made into MaterialX operators. Not yet: the whole
  graph as a Viewer shader, nodes a `.mtlx` file defines itself. OpenPBR is read
  and shown.

---

## 10. Geometry Editing

All take **Primitive Locations** where they edit prims.

| Operator | Purpose | Key parameters | Status |
|---|---|---|---|
| **Edit Poly** | Polygon modelling in one operator | a stack of operations, each on its own selection | **Done**: Extrude, Bevel, Inset, Transform, Delete, Remove, Weld, Collapse, Connect, Cap, Bridge, Detach, Break, Flip, Make Planar, Relax, Tessellate, Subdivide, Chamfer, Extrude Vertex/Edge, Outline, Hinge, Slice, Insert Vertex, Triangulate, Turn. Several listed prims are edited merged as one for now |
| **Subdivide** | Subdivision/tessellation | levels; scheme | Partial: Edit Poly's Subdivide and Tessellate change the mesh. The subdivision the renderer does is Set Attribute's `subdivisionScheme` (6.1) |
| **Normals** | Compute or fix normals | angle threshold; weighting | **Done**: per Point, Corner (Cusp Angle) or Face; Area, Angle or Uniform weighting; curves per point (parallel transport). **Tangents** too: along U of the texture coordinates or the edges, per Point or Corner, Bitangents; along curves. See `docs/dev/geometry.md` |
| **UV Project** | Generate UVs | projection type; axis; scale | Partial: UV Unwrap (Conformal/LSCM, Box, Planar; UDIM tiles), UV Transform, UV Edit. These still merge their input into one mesh and are to be moved to Primitive Locations |
| **Boolean** | Mesh booleans | operation; inputs A/B | Not yet |
| **Smooth** | Relax geometry | iterations; strength | Partial: Edit Poly's Relax |
| **Mesh to Points** / **Points to Mesh** | Convert representation | per-vertex or per-face | Not yet (ICE graphs can scatter and copy to points) |
| **Subdivision Scheme** | Set scheme on meshes | `catmullClark`, `loop`, `bilinear`, `none` | Not a separate operator: Set Attribute's `subdivisionScheme` (6.1), or Edit Primitive's Subdivision (6.6), written for the renderer. The scheme is read and kept |
| **Crease / Corner** | Author crease and corner data | indices; sharpness | Not yet (creases and holes in files are kept, not shown) |

---

## 11. Rendering

Status for the section: **Partial.** Three operators author the UsdRender prims
a renderer reads (11.1 to 11.3), in the **Render** category of the add menu;
Write USD writes them. Render Command (11.4) runs husk, or any command line, on
the layer Write USD writes; nothing renders inside Imago yet. The plan for
rendering inside Imago is rray as its render delegate (see `ARCHITECTURE.md`).

The render prims are primitives with no geometry (`Prim::render`,
`core::render`), listed in the Scene Explorer and the Primitive Inspector, not
drawn. Each operator takes the scene on one input and hands it on with its
render prims added or changed. A render prim that comes from a file is changed
with an `over`; relationships on it are appended (`append rel`) since Imago does
not read the file's targets.

Colour is managed with OpenColorIO (`docs/colour.md`): `$OCIO`'s config, else
Imago's own (a subset of ACES CG v2.2.0), ACEScg the working and rendering
space. The scene's colours stay USD's linear Rec.709. The Viewer (File >
Settings > Viewer) and the Image Viewer (its top bar) each show it through a
View and a Display. Not yet: texture colour spaces (`sourceColorSpace`), looks,
exposure.

### 11.1 Render Settings
In Imago: **Render Commons** (what is rendered) and **Render Settings** (how a
renderer renders it).

**Render Commons**
- **Primitive Location:** `/Render/Settings` by default, or one of a file's
  RenderSettings (Pick): the prim rendered, which the layer names
  (`renderSettingsPrimPath`). A file's is written as an `over` with these
  values. Without a Render Commons, the prim the loaded file names is
  rendered, and named again by Write USD. Keeping a file's settings and
  changing a few is Edit Primitive's (6.6). The Scene Explorer marks the one
  rendered.
- **Parameters:** camera (the relationship; empty: the first camera coming in,
  picked from a list); resolution, with presets; pixel aspect ratio; aspect
  ratio conform policy; overscan, as `dataWindowNDC` from -overscan to 1 +
  overscan; motion blur and depth of field on or off (`disableMotionBlur`,
  `disableDepthOfField`); included purposes; the product's path and output
  image.
- **Makes:** a RenderProduct (`/Render/Products/beauty`) with `productName` and
  `productType = "raster"`, in the settings' `products`. Filtering and bit depth
  are per RenderVar, or the renderer's own settings: not here.

**Render Settings**
- **Finds** the RenderSettings prim of the scene coming in, without following
  wires: the one rendered (Render Commons'), else the first made in Imago, else
  the one a loaded file names, else a file's first (changed with an `over`),
  else it makes one at its Primitive Location (`/Render/Settings`).
- **Renderer:** Karma, Arnold, any renderer with a definition file, or
  **Custom**. A definition is a JSON file: the renderer's namespace and its
  settings (namespaced attribute name, type, default, group, label, help, range,
  choices), and its standard AOVs (name, `sourceName`, `sourceType`, `dataType`,
  group, whether ticked by default). Karma's and Arnold's come with Imago
  (`assets/renderers`); files in the renderers folder (`$XMS_RENDERERS`, else
  `renderers` in Imago's config folder) add renderers or replace one of the same
  name.
- **Settings tab:** the definition's settings, by group, written as namespaced
  attributes on the RenderSettings prim (`karma:global:bucketsize`,
  `arnold:global:AA_samples`). Every setting is written, changed or not. Extra
  rows add settings the definition does not list, under its namespace unless the
  name has one.
- **Custom:** a name field for the renderer, used as the namespace; its settings
  are rows of name, type and value (`rray` with `spp` and `bounce` writes
  `rray:spp` and `rray:bounce`).
- **AOVs tab:** the renderer's standard AOVs as checkboxes, by group (the beauty
  ticked). Each ticked AOV is a RenderVar beside the product
  (`/Render/Products/Vars/<name>`), added to its `orderedVars`.
- **USD mapping:** `UsdRenderSettings`, renderer settings as namespaced
  attributes on it.
- **Status:** **Partial.** Not yet: settings that change over time, a file's
  camera relationship read (a file's RenderSettings shows USD's fallback).
  Karma's settings and AOVs are those Houdini 20.5's Karma Render Settings
  writes (checked against a Houdini stage); a few AOVs not in that stage are
  marked unconfirmed. Rendered with husk from Imago: done (Martino, 20/10/2026).

### 11.2 Render Product
- **Parameters:** output path (`productName`); product type; ordered render vars
- **USD mapping:** `UsdRenderProduct`
- **Status:** **Partial.** Made by Render Commons (output path, `raster`), its
  RenderVars added by Render Settings' AOVs tab and Render Variables. Not yet: a
  camera or resolution override per product, several products from one operator.

### 11.3 Render Var
In Imago: **Render Variables**.
- **Product:** a path, picked from the products coming in. Empty: the
  RenderSettings prim's first product, else the first coming in, else
  `/Render/Products/beauty` (made, and added to the scene's RenderSettings
  prim).
- **Rows:** one RenderVar each: on or off, name, `sourceName` (empty: the name),
  `sourceType` (raw, lpe, primvar, intrinsic), `dataType`, and extras: other
  attributes the renderer reads on it, picked or typed
  (`driver:parameters:aov:format`, `arnold:filter`, `arnold:width`). A row can
  be filled from any renderer's standard AOVs.
- **Replace:** on, the product holds these RenderVars alone, in order; off, they
  are added to its own, a row replacing the RenderVar of its name. A row turned
  off is taken off the product.
- **USD mapping:** `UsdRenderVar`, at `<product's parent>/Vars/<name>`, with
  `driver:parameters:aov:name` (husk needs it)
- **Status:** **Partial.** Not yet: RenderVars shared by name between products
  listed as such.

### 11.4 Render
- **Purpose:** Trigger the render.
- **Parameters:** frame range; output mode (local / farm); denoise on/off
- **Inputs:** scene (must contain Render Settings)
- **Status:** **Partial**, as **Render Command**: a command line run on the
  system when Run is pressed (never on cook), after a Write USD: `{usd}` is its
  layer as it comes down the wires, written first if asked (any `{name}` from
  above reads too: Render Settings' `{delegate}`, a Set Variable's); the
  built-ins `$F`, `$F4`, `$FSTART`, `$FEND`, `$N` with the run's frames,
  `$OPNAME` and the rest (`$USD` and `$NAME` from older graphs still read);
  presets for husk (Karma CPU and XPU, Arnold); the scene range or its own, once
  or per frame; folder and environment variables; run in the background with
  Stop (ending what it started), its progress in the panel and its output in a
  Console tab. The **Image Viewer** pane renders the scene the view flag shows
  without either operator: its RenderSettings and camera menus, Render and Stop,
  husk run on a temporary layer, the image read again as husk saves it, shown
  through its View and Display (OpenColorIO, ACES 1.0 SDR on Rec.1886 by
  default, from ACEScg or the colour space chosen), fitted or at 1:1 (H).
  Not yet:
  rendering inside Imago (rray), denoise, farm submission. Renders from Imago
  sample what moves at the camera's shutter for motion blur.

---

## 12. Flow Utilities

| Operator | Purpose | Status |
|---|---|---|
| **Switch / Conditional** | Select an input by index or expression | Not yet |
| **Null / Dot** | Organisational pass-through | **Done** as **Pass Through**: one input, one output, the scene handed on unchanged; drawn narrower and square-cornered (Organise in the add menu) |
| **Compound / Subgraph** | Encapsulate a network (section 1.4) | **Done** (Compound, Compound Input, Compound Output; ICE compounds) |
| **Python Script** | Run Python against the stage | Not yet |
| **Expression** | Drive parameter values | Not yet |
| **Placeholder** | An operator that does not exist yet: named inputs and outputs, data passed through, and a description of what it should do, saved with the graph | **Done** |
| **Bypass** (on every operator) | Hand the first input on unchanged | **Done** |
| **View flag** (on every operator) | Which operator's output is the scene; replaces an Output operator | **Done** |

---

## 13. Minimum Viable Operator Set

Enough for a complete load, edit, bind, render loop:

| # | Operator | Status |
|---|---|---|
| 1 | Load USD | Partial (Sublayer, Reference, Payload, population mask; no layer offsets) |
| 2 | Create Prim | Not yet (Cube, Sphere, Grid exist) |
| 3 | Merge | Done |
| 4 | Transform | Partial (one `xformOp:transform`, not separate xformOps) |
| 5 | Set Attribute (Object, Property) | Done (time samples by keys on a row; arrays) |
| 6 | Prune | Done |
| 7 | Reference | Partial (Load USD's Reference and Payload modes) |
| 8 | Variant Select | Done (Variant, Select: the stage composed again, edits above carried over; Create: a set made from its inputs, new prims and referenced stages) |
| 9 | Material Assign | Partial (Material Binding: no group bindings or collections yet) |
| 10 | Light | Partial (Light operator, every type; files' lights read, moved and edited with Edit Primitive; drawn and picked in the Viewer; no lighting yet) |
| 11 | Camera | Partial (Camera operator, file cameras edited with Edit Primitive, looked through in the Viewer) |
| 12 | Render Settings | Partial (Render Commons, Render Settings with Karma, Arnold and Custom, Render Variables) |
| 13 | Render | Partial (Render Command runs husk on the written layer) |
| 14 | Write USD (Save) | Partial (override layer in `usda`, time samples over the range) |
