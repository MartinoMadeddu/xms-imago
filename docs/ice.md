# ICE graphs

An **ICreationEngine** operator (ICE for short; Modify → ICreationEngine in the
add menu) holds an **ICE graph**: a graph of its own that runs on every
primitive coming in (or those its **Prims Location** tab lists, as for
Transform), in the primitive's own space, and sets its attributes. Loosely
modelled after Softimage ICE and Houdini VOPs. Select the ICE operator and
press ↓ or Enter (or click the arrow at its bottom right) to open its graph;
↑ comes back.

## How a graph runs

Every ICE graph ends in an **Execution Ports** node, named ExecutionPorts and
drawn dark grey (as MaterialX's material, where a graph ends), Softimage's
ICETree under another name. Its inputs are **Execute ports**, run in order, top
to bottom; a free one is always there for the next. The tree runs **over every
element of its context**: Point by default, or Face, Corner or Object (set it in
the tree's parameters).

- **Get Data** reads an attribute of the geometry: `P` is the points, any other
  name is an attribute (`N`, `Cd`, your own). Read in the tree's context, it is
  one value per element; an Object attribute is one value for all of them.
- **Get Data across contexts.** A Get Data's **Context** says where the
  attribute is read from: **Auto** (the graph's own context, or Object), or
  Point, Face, Corner or Object. Read from another context, each element reads
  the elements it touches, and when it touches several, **Resample** makes them
  one value (Average, Sum, Min, Max): reading across contexts resamples, from
  points to faces, faces to points:

  | Graph runs per | Reads per | Each element gets |
  |---|---|---|
  | Corner | Point | its point's value |
  | Corner | Face | its face's value |
  | Face | Point | its points' values, made one (a face's centre: P, Average) |
  | Face | Corner | its corners' values, made one |
  | Point | Face | the faces around it, made one (Sum of a face heat; Max for the hottest) |
  | Point | Corner | the corners on it, made one (a UV seam's two UVs averaged) |
  | Object | any | every element's value, made one (the centre of all the points) |

  On curves a face is a curve and its corners are its control points. A boolean
  made one is true if any is (Min: if all are). Under the title the node shows
  where it reads from: `face.heat (sum)`.
- **Every attribute the Primitive Inspector lists can be read**: its
  **Attributes** list, in a Get Data's parameters, shows those of the geometry
  the graph last ran on, by context, with their kind; picking one sets the name
  and the context. The list is made when it is opened, not as the graph runs.
- **Intrinsics**, what a primitive has from its topology and points rather
  than stored, are read like stored attributes, by names that all start with
  `intrinsic:`, so one is never taken for a stored attribute (and a stored one
  never hides one). They are read only: Set Data refuses them. The one list
  (`xms_geo::intrinsics`) is what ICE reads, the Primitive Inspector shows and
  this table lists:

  | Context | Name | Type | What |
  |---|---|---|---|
  | Point | `intrinsic:ptIndex` | Integer | its own number (on points too) |
  | Point | `intrinsic:curveu` | Float | how far along its curve, by length, 0 to 1 (curves only) |
  | Point | `intrinsic:faceIndices` | list of Integer | the faces it is on (Get Array Data) |
  | Point | `intrinsic:tangent` | 3D Vector | its tangent: along U of the texture coordinates on a mesh (else its edges), along the curve on curves |
  | Face | `intrinsic:faceIndex` | Integer | its own number |
  | Face | `intrinsic:corners` | Integer | its corners (a curve's control points) |
  | Face | `intrinsic:firstCorner` | Integer | its first corner; the others follow it |
  | Face | `intrinsic:N` | 3D Vector | its normal (polygons only) |
  | Face | `intrinsic:area` | Scalar | its area (polygons only) |
  | Face | `intrinsic:length` | Scalar | its length along its control points (curves only; closed when periodic) |
  | Face | `intrinsic:ptIndices` | list of Integer | its points, corner by corner (Get Array Data) |
  | Corner | `intrinsic:ptIndex` | Integer | the point it is at |
  | Corner | `intrinsic:faceIndex` | Integer | the face it is a corner of |
  | Corner | `intrinsic:localCornerIndex` | Integer | its place in that face (0 for the first) |
  | Object | `intrinsic:pointCount`, `intrinsic:faceCount`, `intrinsic:cornerCount` | Integer | how many points, faces (polygons or curves), corners |
  | Object | `intrinsic:boundsMin`, `intrinsic:boundsMax` | 3D Vector | the low and high corners of the box around its points, in its own space |
  | Object | `intrinsic:transform` | Matrix | where it is placed in the world |
  | Object | `intrinsic:typeName`, `intrinsic:path` | Token | Mesh, BasisCurves or Points, and its path: in the Primitive Inspector, not read by ICE yet (tokens) |
  | At a place | `intrinsic:triP`, `intrinsic:bary` | lists | the points a place is made from and their weights (below) |

  Made when a graph that reads them runs, once per run. Per point, Get Data
  `intrinsic:firstCorner` (Context Face, Resample Min) gives the first corner
  of the first face around each point; the Object's are one value for every
  element. Short names work for stored attributes: `P` the points, `N` the
  normals, `uv` the first texture coordinates. Quaternions read as their four
  numbers; tokens are not read yet. Graphs saved before intrinsics had the
  prefix read them by the new names when opened (a name the graph sets itself
  stays its own).
- **A prim's placement and a camera's lens,** given by the ICE operator to
  each prim it runs on as Object attributes, to read and set: `transform`
  (Matrix, where it is placed in the world: set, the prim is moved there; a
  point instancer's copies keep theirs), and on a camera `focalLength`,
  `horizontalAperture`, `verticalAperture` and `focusDistance` (Scalar; set,
  the camera's). They are taken off again after: not written as primvars. So
  a graph can move a camera, a light or a mesh, as the shipped **Frame
  Camera** compound does.
- **Get Bounds** (Geometry): the box around the prims of a reference input
  (its **Geometry**, Get Reference's paths; a group names those below it),
  in the graph's space: its **Min** and **Max** corners, one value each, both
  zero when there is nothing. In ISL, `get_bounds(geometry, min, max)`.
- **Set Data** writes an attribute, for every element; a new name makes a new
  attribute. Its Execute output goes into the Execution Ports. A Get Data of an
  attribute set by an earlier port reads the new values. Its **Context** says
  where the attribute is written: **Auto** (the graph's own context), or Point,
  Face, Corner or Object. Written into another context, each element there takes
  the values of the graph's elements it touches (the same table as Get Data's,
  the other way round: a graph per point writing per face gives each face its
  points' values), made one by **Resample**. A name lives in one context: writing
  it in one takes it out of the others, as USD has one primvar of a name. The
  points stay per point. Booleans reach the primitive's primvars as 0 and 1.
- **Set Data of a list** (a list per element: Near Points' Points or Distances,
  a Get Array Data, maths on them) stores a **list attribute**, in the graph's
  own context: every element as many items as the longest list, the shorter
  ones padded (an int with -1, which no element has, so a Get Data at it reads
  zero; anything else with zero, which weighs nothing). It is USD's
  `elementSize`: Write USD writes `float[] primvars:cageWeight (elementSize = 8,
  interpolation = "vertex")`. A later graph reads it with **Get Array Data**
  (Get Data refuses it), a list per element of that length that meets other
  stored lists of the same length item by item: a capture stores once what a
  deform reads every frame, with no search (the "Cage deform by near points"
  example). Loaded from USD, float lists come back as lists; int ones are not
  read yet.
- **Constants** (Scalar, Integer, 2D, 3D and 4D Vector, Boolean, Rotation,
  Matrix) and **Math** (Add, Subtract, Multiply, Divide, Minimum, Maximum,
  Linear Interpolate, Negate, Absolute Value, Sine, Cosine, Dot Product, Cross
  Product, Length, Normalize, Distance) work on what they are given.
  **Distance** is how far apart two positions (or any two vectors of one size)
  are. Add takes two floats or two vectors (an int meeting a float is taken as a
  float); Multiply also scales a vector by a float.
- **Logic.** **Less Than**, **Less Than or Equal**, **Greater Than** and
  **Greater Than or Equal** compare two numbers (an int meeting a float is a
  float); **Equal** and **Not Equal** two values of one type (booleans,
  numbers, vectors). Each gives a Boolean per element. **And**, **Or** and
  **Not** combine booleans. **If** gives If True where its Condition holds and
  If False where it does not, element by element, of any type (the two of one;
  an unwired one takes the type of the other): move only the points above a
  height, keep the others where they are. Both sides are worked out for every
  element, and If picks between them.
- **OSL's maths:** Square Root, Power, Exponential, Logarithm, Floor,
  Ceiling, Round, Sign (-1, 0 or 1), Modulo (never negative for a positive B;
  ints too), Tangent, Arcsine, Arccosine and Arctangent of Y over X, on
  numbers: what snippets call `sqrt`, `pow`, `floor`, `mod`, `atan2`…
- **Snippet:** code in a node, in ISL, the ICE Scripting Language (OSL's syntax and
  types, ICE's attributes: [ISL](isl.md)), lowered into these
  same nodes when the graph compiles, so it runs as fast as they do. Its
  parameters are its input ports (a wire takes a parameter's place), its
  `output` parameters its output ports, then an Execute, for the root: the
  attributes it sets. **Run Over** is the context its body runs over (the
  graph's own unless set): what it declares (`float @test = 0.1;`) is made
  there, per Object one value on each primitive. Among other nodes, what it
  sets goes into that context, made one there from the graph's. The text is applied with Ctrl+Enter or by leaving
  it; changing its parameters keeps the wires of those still there, by name.
  What is wrong, with its line and column, shows under the text and on the
  node. A `geometry` parameter with nothing wired reads what its
  **References** row names, as a Get Reference: Reference 1's prims unless
  set. **Make Compound** makes the snippet a compound of its own, its free
  parameters its ports, to save as a definition. The add menu has examples:
  roughen (noise), relax (near points), stick (closest point).
- **ISnippet**, in the scene graph's add menu (yellow, as the Snippet node
  is): an ICE operator holding one snippet, locked inside. Its Parameters
  tab has the snippet's code, Run Over, References and parameters; its
  reference inputs are what its `geometry` parameters read. **Make ICE
  Graph** puts an ICreationEngine beside it, wired as it is, holding the nodes
  the snippet runs: to see how it works, or to carry on in nodes.
  Examples > ICE has two: roughen and relax, and stick to a
  surface.
- **Convert:** To Integer (a float cut towards zero, as ISL's `int()`;
  Round, Floor or Ceiling it first to choose), To Float, To Vector (a number
  in X, Y and Z).
- **Noise:** Perlin Noise, Simplex Noise (both about -1 to 1) and Cell Noise
  (0 to 1, one value per unit cube) of a position: OSL's own, ported, so a
  value made here is the one an OSL shader gets at the same place.

  ```c
  snippet lift (float amount = 0.1 [[ string label = "Amount" ]])
  {
      if (@P.y > 0)
          @P += normalize(@N) * amount;
  }
  ```
- **Compose** makes a vector from its parts, as its **Makes** says: Floats to
  2D, 3D or 4D Vector (X, Y, Z, W), 2D Vector and Float to 3D Vector (XY, Z), 3D
  Vector and Float to 4D Vector (XYZ, W), Floats to Rotation (I, J, K, Real;
  made unit). An int is taken as a number. Per element, one value, or the
  graph's arrays element by element. Changing what it makes changes its inputs;
  the wires into those still there stay.
- **Ramp** and **Colour Ramp** (Math) map their **In**, 0 to 1 along the
  ramp, through its keys: a float (a width along a curve's u, a falloff by
  distance, a remap) or a colour, RGB (colour by age, by height). Its
  parameters: **Gives** (Float or Colour: changed, the keys stay, a float key
  its grey, a colour key the mean of R, G and B), then the ramp: a curve with
  its keys as points, or a gradient bar with a handle under each key. Click for
  a key, drag one to move it (between its neighbours), right-click it to take
  it away; under it the interpolation (Step, Linear, Smooth, Cubic: through the
  keys, Catmull-Rom; Monotone Cubic, no higher or lower than its keys), Flip,
  Reset, and a row per key with its position and its value (a colour picker
  and R, G, B). Before the first key, the first's value; after the last, the
  last's. An int In is taken as a float; per element, one value, or an array
  element by element.
- **Decompose** takes a vector apart, an output per part, as its **From** says:
  2D, 3D or 4D Vector to Floats (X, Y, Z, W), 3D Vector to 2D Vector and Float
  (XY, Z), 4D Vector to 3D Vector and Float (XYZ, W), Rotation to Floats (I, J,
  K, Real), Rotation to Axis and Angle (a unit axis, the angle in degrees). Each
  output can be wired on its own; the node is worked out once. Changing From
  changes its input and outputs; the wires to those still there stay.
- **Matrices.** A Matrix is a 4×4 transform, as USD's `matrix4d`: its columns
  are its X, Y and Z axes and its origin. **Compose Matrix** makes one from
  three axes and an origin (a frame: tangent, normal, bitangent and a position);
  **Decompose Matrix** takes one apart into them. **Multiply** combines two (the
  right one applies first), **Invert Matrix** inverts one, **Transpose Matrix**
  transposes it (for a frame whose axes are unit and at right angles, its turn's
  inverse, cheaper than inverting: take the offset from its origin first).
  **Transform Point** puts a position through a matrix (turned, scaled, moved),
  **Transform Vector** a direction (turned and scaled, not moved). Get Data and
  Set Data read and write `matrix4d` attributes (a matrix per point, say); read
  at a place on a reference mesh, a matrix is the nearest corner's, taken into
  the graph's space.
- **Rotations.** A Rotation constant, and Rotation from Axis and Angle, Rotation
  from Euler Angles (degrees, X then Y then Z) and Rotate Vector. Multiply
  combines two rotations, Linear Interpolate blends them along the shortest arc,
  Normalize makes one unit again. An attribute of USD's `quatf` type (an
  instancer's `orientations`, say) reads and writes as a rotation.
- **Random Value** gives a value between Min and Max (numbers, ints or vectors;
  ints include Max), different for each element and the same every time for the
  same Seed. With a Count, it gives an array of that many instead. Its **Seed
  input** says what each value is drawn for: unwired, the element's own number
  (`intrinsic:ptIndex` per point, `intrinsic:faceIndex` per face, its index in an array); wired, an
  int per element draws each for its seed, so elements sharing a seed share a
  value (each point of a face, with the face's index read from its corners; a
  stable `id` when points are reordered), and one int for all moves every value
  at once. The node's own Seed is mixed in, so two Random nodes on one seed
  still differ.
- **Scatter on Surface** puts a Count of places on the primitive's polygons,
  spread evenly by area, the same places for the same Seed. A Weight attribute
  (a number per face or per point) scales how many land where: 0 none there, 2
  twice as many. In an Object graph (one array for the whole primitive) it gives
  three arrays: **Positions** (where they are: what a PointInstancer's
  `positions` takes), **Normals** (the surface's there: the mesh's normals, or
  each face's own), and each place as its **Face Index** and **Param UV** (see below),
  to read anything else there with a Get Data wired to them. Each place is its
  own hash of the seed: made in parallel, the same every time.
- **A place on a surface is a Face Index and a Param UV**, as Houdini's `xyzdist`
  and `primuv` have it: the Face Index (a Polygon) is a face's (or a curve's) number, counted
  across the Geometry's prims in order, and the Param UV its parametric coordinates
  on it, by Houdini's rules. On a **triangle**, u and v are the weights of
  corners 1 and 2 (corner 0's is 1 - u - v); a **quad** is a bilinear patch
  (`P0 (1-u)(1-v) + P1 (1-u) v + P2 u v + P3 u (1-v)`); a polygon of **five
  corners or more** is a fan around the average of its corners, each edge adding
  1/n to u and v going from 0 on the edge to 1 at the middle; on a **curve**, u
  goes from 0 at its first point to 1 at its last, each segment adding 1/(n -
  1), and v is 0. They are an int and a 2D vector like any other: store them
  with Set Data (`bindPoly`, `bindParamUV`) and read there again, frame after frame,
  without searching (a binding deformer's capture, then its deform).
- **Closest Point on Surface** finds, for each **Origin** (a 3D vector: `P` per
  point, one for all, or an array in an Object graph), the nearest place on the
  meshes of a reference input: its **Geometry** is their paths, from Get
  Reference (a group names the meshes below it; an instanced mesh counts once
  per copy). Its **Radius** limits the search (a number for all or per element;
  0 searches without a limit). The meshes are taken from where they are in the
  world into the space of the primitive the graph runs on, so what is read there
  lines up with the primitive where the Viewer shows both. It gives each place's
  **Face Index** and **Param UV**, and the **Distance** to it. Nothing within the
  radius: Face Index -1, which reads as zero, at the radius's distance
  (use the Distance to blend: Linear Interpolate from `P` to the place found by
  `1 - Distance / Radius`). A BVH over the meshes' faces, cut into the triangles
  their Param UVs are made on (a quad's two, a larger polygon's fan around its middle,
  a curve's segments), is made with rray's builder once per run of the graph,
  the first time it is searched, so a graph per
  point searches it from every thread at once. What it makes possible:
  shrink-wraps, sticking points to a body, falloffs by distance to a surface.
  Curves on the reference input are searched too, along their control points
  joined by straight lines; a curve is a primitive like a face, so Get Array
  Data there (`P`, context Point) gives the curve's points as a list. Hair is
  carried by its guides this way (the "Bind simple hair deform by guides"
  example).
- **Near Points** finds, for each **Origin** (a 3D vector: `P` per point,
  or one for all), the nearest points, Houdini's `nearpoints`: of the prims
  its **Geometry** names (Get Reference's paths, taken into the graph's space
  as Closest Point on Surface's meshes are), or, unwired, of the graph's own
  points. Up to its **Count** (0: every one within the Radius), within its
  **Radius** (0: anywhere; a point at the radius is in), nearest first. It
  gives a list per element (one origin: an array): the **Points**' numbers
  (the graph's own `ptIndex`; numbered across the reference prims in order)
  and their **Distances**. Select in Array, Array Size, Sum and Average make
  one value of each; maths works item by item, the two lists together. A
  point searching its own points finds itself first, at 0: Select in Array 1
  is its nearest other. The points are put in a k-d tree (kiddo's, built in
  parallel) once per run, the first time they are searched. What it makes
  possible: smoothing and relaxing by neighbours, clumping hair to its
  nearest guides, falloffs by distance to points. (In the snippet language to
  come: `nearpoints()`.)
- **Get Data at an Index.** Wire an **Index** alone (no Param UV) into a Get
  Data and it reads its attribute at the elements that Index numbers,
  Houdini's `point()` and `prim()`: an int, or a list per element (Near
  Points' Points), giving a value per number, a list that meets the
  Distances item by item. Its **Context** says what the numbers count
  (Auto: where the attribute is, points first): points, faces, corners. On
  the prims its **Geometry** names they are numbered across them in order, as
  Near Points numbers them; unwired, the graph's own. P, normals and vectors
  are taken into the graph's space; a number no element has reads as zero.
  The "Cage deform by near points" example carries a sphere by the points of
  a cube around it this way.
- **Get Array Data at an Index.** Its Index wired alone (an int per element,
  or one), it reads the list the element numbered holds: a stored list's items,
  or another attribute's one value as a list of one, of its Geometry's prims or
  the graph's own, its Context as Get Data's.
- **Tangent** (Geometry) is a Get Data of **`intrinsic:tangent`**: each point's
  tangent (each corner's, read per Corner), as the Tangents operator makes it
  (`docs/geometry.md`): on a mesh along U of its texture coordinates (`st`,
  else any), along its edges when it has none, square to its normals; on
  curves along the curve. In a snippet, `@intrinsic:tangent`:

  ```
  snippet comb () {
      @P += @intrinsic:tangent * 0.01;
  }
  ```
- **`intrinsic:curveu`** is made from the topology on curves' points: how far along its
  curve each point is, by length, from 0 to 1. A curve's Param UV counts segments,
  not length: on curves of evenly spaced points the two agree.
- **Get Data at a Polygon and Param UV.** Wire a Polygon and Param UV (Closest Point on
  Surface's, Scatter on Surface's, or stored attributes) into a Get Data's
  **Index** and **Param UV** inputs and it reads its attribute there instead of
  per element, Houdini's `primuv()` (unwired, it reads as above; graphs saved
  when it read at **Samples** open with the Polygon and Param UV wired in their
  place, and those saved when an Index without a Param UV read at the place
  (0, 0) of its Polygon keep doing so, the Param UV given that value): `uv`, a
  colour, or any other, `P` and `N` too. On a reference mesh it reads that
  mesh's attribute, taken into the graph's space by its role: a position moved,
  a normal turned, a vector turned. A point's or a corner's attribute is
  blended from the corners the place is made from, a face's is that face's, the
  object's its one value. It reads on its **Geometry** when one is wired, else
  on the prims the Polygon was found on (Closest Point's), else on the
  geometry the graph runs on.
- **Random Orientation** gives a rotation with its +Y turned along **Normals**,
  then turned at random up to **Random Rotation** degrees about each axis,
  either way; the same for the same Seed, and with a **Seed input** as Random
  Value's. It works in any context: per point (`N` per point into Normals, and
  Set Data `orient`), per face, or, in an Object graph, as an array as long as
  the normals given (Scatter's normals) or of its Count: wire that into the
  Instancer's Orientations. Large arrays are made in parallel.
- **Reference inputs.** After its **Scene** input, the ICreationEngine operator
  has numbered **Reference** inputs (Reference 1, Reference 2…), one always
  free: wire anything that gives primitives into them (a Load USD of an asset
  file, shapes, another branch of the graph). **Get Reference** lists prims on
  one of them, by path, as an array: all of them, or those its rows name, in the
  rows' order. Its rows work as a Prims Location tab: type a path or a pattern
  (`*`, `?`, `**`), pick from the prims wired there (groups too), add the prims
  selected in the Scene Explorer, or drop them from it.
- **Instancer** (an Execute, in an Object graph) makes a point instancer, as
  USD's `PointInstancer`, from inputs named after its attributes: **Positions**
  (an array of 3D vectors: Scatter's), **Prototypes** (paths, from Get
  Reference: the prims of that reference input, not those at the same paths
  on another), **Proto Indices** (an int for all, or an array; -1 picks one at
  random for each, the same for the same Seed), **Orientations** (a rotation for
  all, or an array: Random Orientation's) and **Scales** (a number or a 3D
  vector, for all or an array: Random Value with a Count gives one). Its
  **Primitive Location** is where the instancer is made: `/root/instancer` to
  start with, any path, or a name alone, beside the primitive the graph runs on
  (`scatter` on `/set/ground` is `/set/scatter`; not under it, since USD has no
  prims under a mesh); a path already there is numbered. The node shows the
  instancer's name, not its whole path. It comes out of the operator as Imago
  keeps a file's point instancer: a points prim, one point per instance with
  `protoIndex`, `orient`, `scale` and `id`, and its prototypes under it,
  `<path>/Prototypes/<name>/…`, each prim of a prototype drawn at its instances,
  sharing its geometry and material (nothing is copied). A prototype's prims
  keep their placement within it, so a prototype made at its file's origin sits
  on each instance. Write USD writes it as a `PointInstancer` with its
  `prototypes`, and its prototype prims below it: a prototype taken from a
  file (Load USD), as the file has it, is a reference to the file's prim
  (`prepend references = @./tree.usda@</assets/tree>`), placed where its stage
  has it, so the layer stays small and follows the file; one changed (Edit Poly
  on it, another material) is written whole. Its **Draw Mode** (Geometry,
  Bounding Box, Origin) says how viewports draw the prototypes: written as USD's
  `model:drawMode` on each prototype (with `model:applyDrawMode` and kind
  component), so usdview and Houdini draw them so too, and the Viewer draws them
  so: one box or origin per instance, around the whole prototype.
- **Arrays.** In an Object graph (one value per primitive) a value can be an
  array: Random Value with a Count makes one, and maths works on arrays element
  by element (an array times 2 doubles each element; two arrays add element by
  element). Array Size, Select in Array, Array Sum and Array Average turn one
  back into a single value. **Concatenate Arrays** joins arrays of one type one
  after the other (the paths of two Get References, the positions of two
  scatters; a single value joins as one element), keeping one input free for the
  next. Arrays do not yet meet per-point values, or get written as attributes;
  the node that tries says so. An array's ports and wires are pink-magenta
  whatever it holds; hover over a port to see what flows there ("3D vector",
  "array of ints", "array of paths").
- **Get Array Data** reads an attribute as a **list per element**, every value
  it touches kept rather than made one as Get Data's Resample does: per face,
  `intrinsic:ptIndices` (its point numbers, in order), or `P` from Point (its
  points' positions); per point, `intrinsic:faceIndices` (the faces around it); a corner's is a
  list of one. Maths works on a list item by item, a per-element value meeting
  each item (each point's x plus the face's own id), and lists of one context
  meet each other. Array Size, Select in Array (an index for all, or one per
  element), Array Sum and Array Average make one value of each element's list.
  In an Object graph it reads every value, as the graph's array (`P`: every
  point). A list is not written as an attribute, and does not meet Concatenate
  Arrays or Random yet.
- **Get Data from another prim.** Get Data and Get Array Data also take a
  **Geometry** input: paths from Get Reference, on one of the operator's
  reference inputs. Wired, they read from that prim instead of the geometry the
  graph runs on (the first one the paths name), taken into the graph's space
  (positions moved, normals and vectors turned):

  | Polygon, Param UV | Geometry | Reads |
  |---|---|---|
  | — | — | the attribute of each element, as above |
  | wired | — | at those places, on the prims they were found on (or the graph's own) |
  | wired | wired | at those places, on the Geometry's prims: places found on a rest mesh read on its animated copy |
  | — | wired | the Geometry's attribute element by element, in the Context set (across contexts as Get Data reads across): an attribute transfer by name |

  Element by element (and a Polygon and Param UV) takes prims of the **same
  topology**: the same counts per context, the same faces (a rest mesh and its
  animated copy; a mesh and the copy a branch of the graph changed); Get Data
  says so when the counts differ. Between meshes of different topology, Closest
  Point on Surface and a Get Data at its Polygon and Param UV transfer by place.
- **The corners a place is made from.** A place is a blend of some of its
  face's corners: a triangle's three, a quad's four, all of a larger polygon's,
  a curve's segment's two. Read at a Polygon and Param UV, two names give them
  whatever the mesh holds: **`intrinsic:triP`** (Get Array Data: those corners'
  points, in the graph's space) and **`intrinsic:bary`** (Get Array Data: their
  weights, a list; Get Data: the first three, as a 3D vector). A list of
  `intrinsic:triP` and one of `intrinsic:bary`
  meet item by item: multiply them and Array Sum is the place, as P read there
  is; Select in Array 0, 1 and 2 gives three corners in order, for a frame's
  edges (tangent `p1 - p0`, normal `(p1 - p0) × (p2 - p0)`, both normalised,
  bitangent normal × tangent).
- **Get Array Data at a Polygon and Param UV.** Wired through its **Index** and
  **Param UV** inputs, a Get Array Data reads, at each place, the values of the
  **face** (or curve) it is on, kept as a list: its points' positions (`P`),
  their numbers (`intrinsic:ptIndices`), its corners' UVs (`uv`); a face's own attribute
  is a list of one. Lists read at the same Polygons meet in maths (a face's
  `P` and `uv`, item by item, on a rest mesh and its animated copy); Array Size,
  Select in Array, Sum and Average make one value of each. One place per
  element (Closest Point's, per point) gives a list per element; one place for
  all, an array. An array of places (Scatter's) would give a list each: not
  yet.
- **A Count takes an array.** Random Value's and Random Orientation's Count is
  an int, or an array wired in (Scatter's positions): as many as it holds, so
  there is no Array Size between them.

Right-click or Tab on the canvas to add a node: type to find it (↓ and ↑ through
what is found, Enter adds), or pick it from its category, as in the scene graph
and MaterialX graphs. A node is named after what it is (Get Data, Set Data,
Add); the attribute a Get or Set Data reads or writes shows under its title
(`self.P`). Drag from an output to an input to wire them. Click a wire to select
it and Delete takes it off; click a port with wires then the empty canvas to
unplug it; drag from an input to pick its wire up and move or unplug it; drag a
box on the canvas to select several nodes (see [Node
graph](interface.md#node-graph)).

**Ports and wires are coloured by type**, as everywhere in XMS (see [Data type
colours](interface.md#data-type-colours)): Scalar teal-green, Integer and
Boolean blue, 2D and 3D Vector yellow, 4D Vector (a quaternion, a rotation) dark
yellow; Execute, and what the graph has not run on yet, dark grey. The types are
worked out, as the graph is drawn, on the geometry the graph last ran on (a Get
Data is the type of the attribute it reads), for every node, wired into the
Execution Ports or not.

**Inputs hold values.** An input with nothing wired to it uses its own value,
set in the Parameters pane (with its type: Scalar, Integer, 3D Vector, Boolean).
A value meets the type of what it is combined with: a 1 added to a vector is the
vector (1, 1, 1).

**Errors show on the node.** A graph that does not fit together (a vector added
to a boolean, an attribute that is not there, a per-face attribute read in a
per-point tree) leaves the primitive unchanged; the node where it broke gets a
red ring, and why is written along the top of the canvas.

## Compounds

Nodes of an ICE graph can be packed into one **compound** node (see
[Compounds](compounds.md)): select them, open the add menu (right-click or Tab)
and choose **Compounds > Make Compound**, or type to search for it. The wires
that crossed the selection become its ports: a **Compound Input** inside for
each output wired in, holding the value of the input it fed, and a **Compound
Output** for each output wired out (from a Set Data: an Execute, for the
Execution Ports). The compound is drawn lavender; its inputs hold values, as any
node's, used while nothing is wired in. Its definition's **Name** takes
variables when entered (`$OPNAME` is the compound's own name), as a scene
compound's does.

- **Go inside:** select it and press ↓ or Enter, or click its arrow. The bar
  over the graph shows the way back (the ICE operator, the compounds entered,
  **↑ Up**, or ↑). The graph keeps running with the inside as it is edited.
- **Ports** are the Compound Input and Compound Output nodes inside, top to
  bottom, by name: add or rename one there, and the compound's port follows
  when you come back out. A Compound Input's value is the port's, for while
  nothing is wired to it. Right-click a node (Promote Input, then the input) or an input's rows
  in its parameters (Promote Input) to promote an input holding a value:
  inside a compound, it becomes a port of the compound (a Compound Input);
  at the top of the ICE operator's graph, a parameter of the operator (a
  Parameter node, set in the operator's parameters, and from there promoted
  or referenced in the scene graph). Both are named after the node and the
  input, hold its value and are wired in. Inside a locked compound (an ICE one,
  or the scene compound the operator is in) the entry is greyed out.
- **Save as Definition…** in its parameters writes it as an `.icd` file; saved
  in a library folder, it is listed under **Compounds** in every ICE graph's add
  menu and the instance follows the file, locked. A locked compound's inside is
  read-only (a change is put back) until **Make Editable**, in its parameters or
  the bar over its inside. **Revert to Latest Definition** drops an instance's
  own copy.
- **Run as its nodes:** before a graph runs, every compound is replaced by its
  nodes (compounds inside compounds too), so a compound costs nothing over the
  nodes it holds. A compound whose definition cannot be found, or one inside
  itself, stops the graph with a red ring on it, saying why. A node inside a
  compound that breaks the graph rings the compound; go inside, and the ring is
  on that node.

**Settings are promoted too:** right-click a node's setting in its parameters
(a seed, an Instancer's Primitive Location, an attribute's name, a count) and
**Promote**. At the top of the ICE operator's graph it becomes a parameter of
the operator, set in its parameters (and from there promoted or referenced in
the scene graph); inside a compound, a parameter of the compound, set on each
instance (a compound inside it can promote that row again, however deep). The
setting follows its parameter, as a reference follows its source, drawn
orange; **Remove Promotion** makes it its own again. A promoted seed replaces
the node's seed: two nodes following one Seed draw the same numbers, so
promote one seed for each when they should differ. Settings are promoted by
the node's name, so nodes are named apart (a second Get Reference is
Get_Reference2); renaming the node keeps them. In a graph from before, of two
nodes of one name the one promoted is renamed. Switches and choices promote (a choice
with its options); a row of a list (Get Reference's paths) promotes the whole
list. Right-click a group's title for **Promote Group**: each of its settings
promoted into a group of that name; **Remove Group Promotion** takes them back. A setting promoted
alone goes in a group of its own group's name too.

**Parameter** (Data Access) is a value the ICE operator gives, by name: the
operator's parameters list every Parameter node of its graph (and of its
compounds), each at its default until set there. The operator keeps a value
for each, so a scene compound holding it can promote it, and another operator
reference it, as any number of an operator's parameters.

## Fast

Moving, panning, zooming or selecting in an ICE graph cooks nothing, and neither
does putting a node down: only a change to what reaches the Execution Ports (a
value, a wire, a node wired in) runs it again, so the graph stays as quick to
work in on a heavy model as the scene graph. A run keeps the geometry it ran on
(its columns shared, not copied); the editor works out port types and Get Data's
list from it, not the run.

In the scene graph an ICE operator's result is kept as any operator's: kept
while what comes in, its references, its parameters and its graph stay the same,
so a capture on rest meshes is cooked once without freezing it.

The graph is compiled, then run in parallel batches of 4,096 elements:

- only the attributes the graph reads are read, a batch at a time;
- only the attributes it sets get new values; every other attribute stays shared
  with what came in;
- what does not change from element to element (constants, Object attributes,
  maths on those) is worked out once.

A million points moved by a graph like P + N × heat × amount take about a
millisecond.

## Try it

Examples → ICE → **ICE graph: spherify**: Get Data P → Normalize → Multiply
(B = 1.2) → Set Data P, run by the Execution Ports. Change Multiply's B in its
parameters.

## Not yet

- A prototype from a file changed after the Instancer written as a reference
  with its changes over it: today it is written whole, its material binding
  pointing at the material in the reference's scene, which is only in the layer
  when that scene is also in the operator's Scene
- Prototypes that are themselves instanced
- Scattering per face (a count per face, each face's places stable on their own)
- Lists per element meeting Concatenate Arrays or Random; Set Data of a list
  into another context; Get Array Data at a list of Indices (a list each)
- Neighbours in the same context (a point's neighbouring points, through the
  faces)
- Closest Point on the graph's own surface; ray casts (Raycast on Surface); Get
  Array Data on an array of places; Near Points from an array of origins (a
  list each)
- Cubic curves searched along the curve they draw (today along their control
  points), and a curve's Param UV by length as an option (Houdini's `primuvconvert`)
- Reading at a place on a reference mesh in the editor's types: the port shows
  its type once the graph has run on that mesh
- ISL: loops over a count per element ([ISL](isl.md), Not in ISL yet)
- A ramp in ISL, and a Ramp on lists per element

## Tests

`cargo test -p xms-ice` (the engine), `cargo test ice::` (the editor's graph on
the engine),
`cargo test -p xms-ice --release ice_engine_speed -- --ignored --nocapture` (its
speed).
