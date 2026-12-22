//! The graph as the engine sees it. The editor's graph (positions, names,
//! selection) is turned into this before compiling.

use xms_geo::Context;

use super::types::{Ty, Value};

/// Nodes by position in `nodes`; wires point at a node's position and output.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub op: Op,
    /// One per input of `op`, in order.
    pub inputs: Vec<Input>,
}

/// What an input takes: a wire from another node's output, or its own value.
#[derive(Clone, Debug)]
pub enum Input {
    Wire { node: usize, output: usize },
    Value(Value),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// A value along a ramp: its In (a float, 0 to 1 along it) through the
    /// ramp's keys, a float or a colour (see `crate::ramp`).
    Ramp(crate::ramp::RampOp),
    /// The graph's end. Its inputs are Execute ports, run in order; it runs
    /// over every element of `context`.
    Root {
        context: Context,
    },
    /// An attribute of the geometry, by name (`P` is the points). `context`:
    /// where the attribute is read from; None, the graph's own context (or
    /// Object). From another context, each element reads the elements it
    /// touches: a corner its point or its face, a face its corners or points, a
    /// point the faces or corners around it; where it touches several, `resample`
    /// makes them one value. With an input (Geometry: paths on a reference
    /// input, Get Reference's), the attribute is read from that prim instead,
    /// element by element: it has the same topology (a rest and an animated
    /// mesh, a mesh and its copy); a position, normal or vector is taken into
    /// the graph's space.
    GetData {
        name: String,
        context: Option<Context>,
        resample: Resample,
    },
    /// Set an attribute: input 0 is the value. Its output is an Execute, to
    /// wire into the root. `context`: where the attribute is written; None, the
    /// graph's own. Into another context, each element there takes the values
    /// of the graph's elements it touches (a face its points, a point the faces
    /// around it), made one by `resample`.
    SetData {
        name: String,
        context: Option<Context>,
        resample: Resample,
    },
    /// A value given when the graph runs (time, a promoted parameter);
    /// `default` when none is given. Changing it does not recompile.
    Parameter {
        name: String,
        default: Value,
    },
    Constant(Value),
    Math(Math),
    /// A random value between input 0 (min) and input 1 (max), the same each
    /// time for the same seed and element. Input 2 (an int) is a count: 0 gives
    /// one value per element; more gives an array of that many (in a graph's
    /// one-value part: an Object graph, or from one-value inputs). Input 3, the
    /// Seed: unwired, each value is drawn for its element (its index in an
    /// array); wired, an int, one for all (every value moves) or one per
    /// element (`ptIndex`, an `id`, a face's index read from its points:
    /// elements of one seed get one value). `seed` is mixed in.
    Random {
        seed: u32,
    },
    /// The values of an attribute each element touches in `context` (its own
    /// when `None`), kept, not made one (with an input, Geometry, read from
    /// that prim of the same topology, as Get Data's): a face's points'
    /// positions, its point numbers (`ptIndices`, Point `ptIndex`), a point's
    /// faces (`faceIndices`). A list per element, worked on by maths item by
    /// item and by the array nodes (size, an item, sum, average); in an Object
    /// graph the one list is an array.
    GetArrayData {
        name: String,
        context: Option<Context>,
    },
    /// Arrays one after the other (single values count as one element), all of
    /// one type: every wired input, in order; the free one is not.
    Concat,
    /// What arrays give: their size, an element, their sum or average.
    Array(ArrayOp),
    /// A vector (or a rotation) from its parts: numbers, or a smaller vector
    /// and a number (see `Compose`). Per element, one value, or arrays element
    /// by element.
    Compose(Compose),
    /// A vector (or a rotation) taken apart (see `Decompose`): one output per
    /// part.
    Decompose(Decompose),
    /// Places on the mesh's polygons, spread evenly by area: input 0 (an int)
    /// of them, the same for the same seed. `weight`: the name of a per-face or
    /// per-point float that scales how many land where (0 none, 2 twice as
    /// many); empty, none. In an Object graph. Four outputs, each an array: 0
    /// the positions (USD's `point3f[]`), 1 the normals there (the mesh's, or
    /// each face's own), 2 and 3 each place as its Polygon and Param UV (see
    /// `Loc`), for Get Data at them.
    Scatter {
        seed: u32,
        weight: String,
    },
    /// An attribute read at places on a surface, Houdini's `primuv`: input 0
    /// the Polygon (an int: a face's, or a curve's, number), input 1 its Param UV
    /// (the parametric coordinates on it, see `Loc`). A point's or a corner's
    /// attribute is blended from the corners the place is made from, a face's
    /// is that face's, the object's its one value. `P` is the points; `N` the
    /// normals, or the face's own when there are none. `context`: where the
    /// attribute is read from; `None`, the first that has it (point, corner,
    /// face, object). Read on input 2, a Geometry (Get Reference's paths), when
    /// there is one (a prim of the same topology: rest places on an animated
    /// mesh); else on the surface the Polygon was found on (Closest Point's);
    /// else on the graph's own geometry. `bary` is the place's weights on the
    /// first three of those corners. The app's Get Data with its Polygon
    /// wired.
    GetDataAt {
        name: String,
        context: Option<Context>,
    },
    /// The nearest places on the meshes and curves of a reference input,
    /// Houdini's `xyzdist`: input 0 their paths (Get Reference; a group names
    /// the meshes below it), input 1 the origin (a 3D vector: per element, P;
    /// one; or, in an Object graph, an array), input 2 the radius searched
    /// within (a number for all or per element; 0, anywhere). The meshes are
    /// taken into the graph's space; a curve is searched along its control
    /// points. Three outputs: 0 each place's Polygon (numbered across the
    /// meshes in order), 1 how far each is, 2 its Param UV; for Get Data and Get
    /// Array Data at them, or to store. Nothing within the radius: Polygon
    /// -1 (it reads as zero), at the radius's distance.
    ClosestPoint,
    /// The box around the prims of a reference input, in the graph's space:
    /// input 0 their paths (Get Reference; a group names the meshes, curves
    /// and points below it). Two outputs, one value each: 0 its low corner,
    /// 1 its high corner. Nothing there: both zero. To frame a camera on a
    /// prim, centre a thing on another, size by another.
    GetBounds,
    /// The points nearest each origin, Houdini's `nearpoints`: input 0 the
    /// prims searched (Get Reference's paths; a group names those below it),
    /// unwired the graph's own points; input 1 the origin (a 3D vector: per
    /// element, P, or one); input 2 the radius searched within (a number for
    /// all or per element; 0, anywhere); input 3 how many (an int; 0, every
    /// one within the radius). Two outputs, a list per element (one origin:
    /// an array), nearest first: 0 the points' numbers (the graph's own
    /// `ptIndex`; across the reference prims in order), 1 how far each is. A
    /// point searching its own points finds itself first, at 0.
    NearPoints,
    /// An attribute at elements by their numbers, Houdini's `point()` and
    /// `prim()`: `name`, in `context` (None: where the attribute is, points
    /// first); input 0 the numbers (an int, or a list per element: Near
    /// Points' Points), input 1 if any the prims (Get Reference's paths;
    /// numbered across them in order, as Near Points numbers them), else the
    /// graph's own. A value per number, a list where they are; a position,
    /// normal or vector taken into the graph's space; a number no element has
    /// reads as zero. (The editor's Get Data, its Index wired and no Param
    /// UV.)
    GetDataAtIndex {
        name: String,
        context: Option<Context>,
    },
    /// An attribute's list at the element input 0 numbers (an int per
    /// element, or one), of the prims input 1 names if any (numbered across
    /// them in order), else of the graph's own: a list stored per element
    /// (Set Data of a list), or the one value of any other attribute, as a
    /// list. `context`: as Get Data at an Index's. (The editor's Get Array
    /// Data, its Index wired and no Param UV.)
    GetArrayDataAtIndex {
        name: String,
        context: Option<Context>,
    },
    /// At places on a surface (a Polygon and Param UV per element, as Get Data at
    /// them takes, its Geometry too), the values of the face (or curve) each is
    /// on, kept as a list: its points' (P, `ptIndices` their numbers), its
    /// corners' (uv), the face's own (a list of one). `triP` is the points of
    /// the corners the place is made from (three on a triangle, four on a quad,
    /// all of a larger polygon, two on a curve) and `bary` their weights:
    /// `triP` by `bary`, summed, is the place. The app's Get Array Data with
    /// its Polygon wired.
    GetArrayDataAt {
        name: String,
        context: Option<Context>,
    },
    /// Random rotations: each one's +Y turned along input 0 (a normal), then
    /// turned at random in its own frame up to input 1 (a vector of degrees)
    /// about each axis, either way; the same for the same seed. In any context,
    /// one per element (N per point, per face); an array as long as the normals
    /// when they are an array (Scatter's), or of input 2's count. Input 3, the
    /// Seed, as Random's. What a PointInstancer's `orientations` takes, and an
    /// `orient` attribute.
    RandomOrientation {
        seed: u32,
    },
    /// Paths on the operator's reference input number `input` (from 1): all of
    /// them, or (`paths`) those listed that are there, in the list's order. An
    /// array; none wired, none. (The app turns its rows, which may hold
    /// patterns, into this list.)
    GetReference {
        input: usize,
        paths: Option<Vec<String>>,
    },
    /// Make a point instancer: an Execute, run from the root, in an Object
    /// graph. Its inputs are USD's PointInstancer's: 0 the positions (an array
    /// of 3D vectors), 1 the prototypes (an array of paths), 2 which prototype
    /// each takes (`protoIndices`: an int for all, or an array; -1, picked at
    /// random, the same for the same seed), 3 the orientations (a rotation for
    /// all, or an array), 4 the scales (a number or a 3D vector, for all or an
    /// array). `path`: the instancer prim's path; relative, beside the
    /// primitive the graph runs on.
    Instancer {
        path: String,
        seed: u32,
    },
    /// Add points to the stage: an Execute, run from the root, in an Object
    /// graph. A `Points` prim at `path` (relative: beside the primitive the
    /// graph runs on), a point at each of input 0's positions (an array of 3D
    /// vectors, Scatter on Surface's), with input 1's widths (a number for all,
    /// or an array; 0, none: the Viewer's own size).
    AddPoints {
        path: String,
    },
}

/// What Compose makes, and from what (see `Op::Compose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Compose {
    /// X and Y: a 2D vector.
    Vec2,
    /// X, Y and Z: a 3D vector.
    Vec3,
    /// X, Y, Z and W: a 4D vector.
    Vec4,
    /// A 2D vector and Z: a 3D vector.
    Vec2Z,
    /// A 3D vector and W: a 4D vector.
    Vec3W,
    /// I, J, K and the real part: a rotation (a quaternion, as USD's `quatf`),
    /// made unit.
    Quat,
    /// Three axes and an origin: a matrix (a frame).
    Matrix,
}

impl Compose {
    pub const ALL: [Compose; 7] = [
        Compose::Vec2,
        Compose::Vec3,
        Compose::Vec4,
        Compose::Vec2Z,
        Compose::Vec3W,
        Compose::Quat,
        Compose::Matrix,
    ];

    /// Its inputs: name and type.
    pub fn inputs(self) -> &'static [(&'static str, Ty)] {
        match self {
            Compose::Vec2 => &[("X", Ty::Float), ("Y", Ty::Float)],
            Compose::Vec3 => &[("X", Ty::Float), ("Y", Ty::Float), ("Z", Ty::Float)],
            Compose::Vec4 => &[("X", Ty::Float), ("Y", Ty::Float), ("Z", Ty::Float), ("W", Ty::Float)],
            Compose::Vec2Z => &[("XY", Ty::Vec2), ("Z", Ty::Float)],
            Compose::Vec3W => &[("XYZ", Ty::Vec3), ("W", Ty::Float)],
            Compose::Quat => &[
                ("I", Ty::Float),
                ("J", Ty::Float),
                ("K", Ty::Float),
                ("Real", Ty::Float),
            ],
            Compose::Matrix => &[
                ("X Axis", Ty::Vec3),
                ("Y Axis", Ty::Vec3),
                ("Z Axis", Ty::Vec3),
                ("Origin", Ty::Vec3),
            ],
        }
    }

    /// What it makes.
    pub fn output(self) -> Ty {
        match self {
            Compose::Vec2 => Ty::Vec2,
            Compose::Vec3 | Compose::Vec2Z => Ty::Vec3,
            Compose::Vec4 | Compose::Vec3W => Ty::Vec4,
            Compose::Quat => Ty::Quat,
            Compose::Matrix => Ty::Mat4,
        }
    }

    /// As its dropdown names it.
    pub fn label(self) -> &'static str {
        match self {
            Compose::Vec2 => "Floats to 2D Vector",
            Compose::Vec3 => "Floats to 3D Vector",
            Compose::Vec4 => "Floats to 4D Vector",
            Compose::Vec2Z => "2D Vector and Float to 3D Vector",
            Compose::Vec3W => "3D Vector and Float to 4D Vector",
            Compose::Quat => "Floats to Rotation (i, j, k, real)",
            Compose::Matrix => "Axes and Origin to Matrix",
        }
    }
}

/// What Decompose takes apart, and into what (see `Op::Decompose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Decompose {
    /// A 2D vector into X and Y.
    Vec2,
    /// A 3D vector into X, Y and Z.
    Vec3,
    /// A 4D vector into X, Y, Z and W.
    Vec4,
    /// A 3D vector into a 2D vector (XY) and Z.
    Vec3Z,
    /// A 4D vector into a 3D vector (XYZ) and W.
    Vec4W,
    /// A rotation into its I, J, K and real part.
    Quat,
    /// A rotation into its axis and its angle, in degrees.
    AxisAngle,
    /// A matrix into its three axes and its origin.
    Matrix,
}

impl Decompose {
    pub const ALL: [Decompose; 8] = [
        Decompose::Vec2,
        Decompose::Vec3,
        Decompose::Vec4,
        Decompose::Vec3Z,
        Decompose::Vec4W,
        Decompose::Quat,
        Decompose::AxisAngle,
        Decompose::Matrix,
    ];

    /// What it takes.
    pub fn input(self) -> Ty {
        match self {
            Decompose::Vec2 => Ty::Vec2,
            Decompose::Vec3 | Decompose::Vec3Z => Ty::Vec3,
            Decompose::Vec4 | Decompose::Vec4W => Ty::Vec4,
            Decompose::Quat | Decompose::AxisAngle => Ty::Quat,
            Decompose::Matrix => Ty::Mat4,
        }
    }

    /// Its outputs: name and type, in order.
    pub fn outputs(self) -> &'static [(&'static str, Ty)] {
        match self {
            Decompose::Vec2 => &[("X", Ty::Float), ("Y", Ty::Float)],
            Decompose::Vec3 => &[("X", Ty::Float), ("Y", Ty::Float), ("Z", Ty::Float)],
            Decompose::Vec4 => &[("X", Ty::Float), ("Y", Ty::Float), ("Z", Ty::Float), ("W", Ty::Float)],
            Decompose::Vec3Z => &[("XY", Ty::Vec2), ("Z", Ty::Float)],
            Decompose::Vec4W => &[("XYZ", Ty::Vec3), ("W", Ty::Float)],
            Decompose::Quat => &[
                ("I", Ty::Float),
                ("J", Ty::Float),
                ("K", Ty::Float),
                ("Real", Ty::Float),
            ],
            Decompose::AxisAngle => &[("Axis", Ty::Vec3), ("Angle", Ty::Float)],
            Decompose::Matrix => &[
                ("X Axis", Ty::Vec3),
                ("Y Axis", Ty::Vec3),
                ("Z Axis", Ty::Vec3),
                ("Origin", Ty::Vec3),
            ],
        }
    }

    /// As its dropdown names it.
    pub fn label(self) -> &'static str {
        match self {
            Decompose::Vec2 => "2D Vector to Floats",
            Decompose::Vec3 => "3D Vector to Floats",
            Decompose::Vec4 => "4D Vector to Floats",
            Decompose::Vec3Z => "3D Vector to 2D Vector and Float",
            Decompose::Vec4W => "4D Vector to 3D Vector and Float",
            Decompose::Quat => "Rotation to Floats (i, j, k, real)",
            Decompose::AxisAngle => "Rotation to Axis and Angle",
            Decompose::Matrix => "Matrix to Axes and Origin",
        }
    }
}

/// Operations on an array (see `Op::Array`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ArrayOp {
    /// How many it holds.
    Size,
    /// The element at input 1 (clamped to the array; zero when empty).
    Element,
    Sum,
    Average,
}

impl ArrayOp {
    pub const ALL: [ArrayOp; 4] = [ArrayOp::Size, ArrayOp::Element, ArrayOp::Sum, ArrayOp::Average];
    pub fn arity(self) -> usize {
        if self == ArrayOp::Element {
            2
        } else {
            1
        }
    }
}

/// Resampling: how the values an element touches in another context become
/// one (a face reading its points, a point the faces around it). A face
/// reading its points' positions gets their average, by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Resample {
    #[default]
    Average,
    Sum,
    Min,
    Max,
}

impl Resample {
    pub const ALL: [Resample; 4] = [Resample::Average, Resample::Sum, Resample::Min, Resample::Max];
}

/// Maths, on any type it makes sense for: `Add` adds floats or vectors,
/// `Multiply` also scales a vector by a float.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Math {
    Add,
    Subtract,
    Multiply,
    Divide,
    Min,
    Max,
    /// a, b, t.
    Lerp,
    Negate,
    Abs,
    Sin,
    Cos,
    Dot,
    Cross,
    Length,
    Normalize,
    /// A vector (input 1) turned by a rotation (input 0).
    Rotate,
    /// A rotation about an axis (input 0) by an angle in degrees (input 1).
    AxisAngle,
    /// A rotation from Euler angles in degrees (X, then Y, then Z).
    Euler,
    /// How far apart two positions are.
    Distance,
    /// A matrix's inverse.
    Invert,
    /// A matrix's transpose: its inverse, for a frame (an orthonormal one, its
    /// translation aside).
    Transpose,
    /// A position (input 1) through a matrix (input 0): turned, scaled and
    /// moved.
    TransformPoint,
    /// A direction (input 1) through a matrix (input 0): turned and scaled, not
    /// moved.
    TransformVector,
    /// Comparisons of two numbers (ints or floats): a boolean.
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    /// Whether two values of one type (booleans, numbers, vectors) are the
    /// same, or not.
    Equal,
    NotEqual,
    /// Booleans combined, or turned over.
    And,
    Or,
    Not,
    /// If: input 1 where the condition (input 0, a boolean) holds, input 2
    /// where it does not; any type, the two of one.
    Select,
    /// OSL's functions of one number: square root, e to the power, natural
    /// logarithm, down, up and to the nearest whole number, -1, 0 or 1 by the
    /// sign, tangent and the inverse sine and cosine (radians, as Sine's).
    Sqrt,
    Exp,
    Log,
    Floor,
    Ceil,
    Round,
    Sign,
    Tan,
    Asin,
    Acos,
    /// Input 0 to the power of input 1.
    Pow,
    /// The remainder of input 0 divided by input 1, with input 1's sign (OSL's
    /// `mod`, never negative for a positive divisor); of ints too.
    Mod,
    /// The angle of (input 1, input 0) as y over x (OSL's `atan2(y, x)`).
    Atan2,
    /// OSL's noises of a point (`crate::noise`): Perlin's and simplex's
    /// signed, about -1 to 1; cell noise's one value from 0 to 1 per unit cube.
    Perlin,
    Simplex,
    CellNoise,
    /// Conversions: a number or boolean as an int (a float cut towards zero,
    /// as OSL's `int()`: Round, Floor or Ceil first to choose), as a float,
    /// or a number as a vector (all three the same).
    ToInt,
    ToFloat,
    ToVector,
}

impl Math {
    /// Every operation, in the order the add menu lists them.
    pub const ALL: [Math; 52] = [
        Math::Add,
        Math::Subtract,
        Math::Multiply,
        Math::Divide,
        Math::Min,
        Math::Max,
        Math::Lerp,
        Math::Negate,
        Math::Abs,
        Math::Sin,
        Math::Cos,
        Math::Dot,
        Math::Cross,
        Math::Length,
        Math::Normalize,
        Math::Distance,
        Math::Rotate,
        Math::AxisAngle,
        Math::Euler,
        Math::Invert,
        Math::Transpose,
        Math::TransformPoint,
        Math::TransformVector,
        Math::Less,
        Math::LessOrEqual,
        Math::Greater,
        Math::GreaterOrEqual,
        Math::Equal,
        Math::NotEqual,
        Math::And,
        Math::Or,
        Math::Not,
        Math::Select,
        Math::Sqrt,
        Math::Pow,
        Math::Exp,
        Math::Log,
        Math::Floor,
        Math::Ceil,
        Math::Round,
        Math::Sign,
        Math::Mod,
        Math::Tan,
        Math::Asin,
        Math::Acos,
        Math::Atan2,
        Math::Perlin,
        Math::Simplex,
        Math::CellNoise,
        Math::ToInt,
        Math::ToFloat,
        Math::ToVector,
    ];

    pub fn arity(self) -> usize {
        match self {
            Math::Lerp | Math::Select => 3,
            Math::Not
            | Math::Sqrt
            | Math::Exp
            | Math::Log
            | Math::Floor
            | Math::Ceil
            | Math::Round
            | Math::Sign
            | Math::Tan
            | Math::Asin
            | Math::Acos
            | Math::Perlin
            | Math::Simplex
            | Math::CellNoise
            | Math::Negate
            | Math::Abs
            | Math::Sin
            | Math::Cos
            | Math::Length
            | Math::Normalize
            | Math::Euler
            | Math::Invert
            | Math::Transpose
            | Math::ToInt
            | Math::ToFloat
            | Math::ToVector => 1,
            _ => 2,
        }
    }

    /// Whether input `i` is a condition (If's): a boolean, which neither takes
    /// nor gives the type of the values it meets.
    pub fn is_condition(self, i: usize) -> bool {
        self == Math::Select && i == 0
    }
}

impl Op {
    /// How many inputs a node of this kind has. The root has as many as its
    /// node lists.
    pub fn arity(&self) -> Option<usize> {
        match self {
            Op::Root { .. } => None,
            Op::Parameter { .. } | Op::Constant(_) => Some(0),
            // A Geometry, a Polygon and Param UV (and a Geometry), or nothing.
            Op::GetData { .. }
            | Op::GetArrayData { .. }
            | Op::GetDataAt { .. }
            | Op::GetArrayDataAt { .. }
            | Op::GetDataAtIndex { .. }
            | Op::GetArrayDataAtIndex { .. } => None,
            Op::SetData { .. } => Some(1),
            Op::Math(m) => Some(m.arity()),
            Op::Random { .. } => Some(4),
            // As many as it has.
            Op::Concat => None,
            Op::Array(a) => Some(a.arity()),
            Op::Compose(c) => Some(c.inputs().len()),
            Op::Decompose(_) => Some(1),
            Op::Scatter { .. } => Some(1),
            Op::ClosestPoint => Some(3),
            Op::GetBounds => Some(1),
            Op::NearPoints => Some(4),
            Op::RandomOrientation { .. } => Some(4),
            Op::GetReference { .. } => Some(0),
            Op::Instancer { .. } => Some(5),
            Op::AddPoints { .. } => Some(2),
            Op::Ramp(_) => Some(1),
        }
    }
}

/// Scatter on Surface's outputs (see `Op::Scatter`).
pub const SCATTER_POSITIONS: usize = 0;
pub const SCATTER_NORMALS: usize = 1;
pub const SCATTER_POLYGONS: usize = 2;
pub const SCATTER_PARAM_UVS: usize = 3;

/// Closest Point on Surface's outputs (see `Op::ClosestPoint`).
pub const CLOSEST_POLYGONS: usize = 0;
pub const CLOSEST_DISTANCE: usize = 1;
pub const CLOSEST_PARAM_UVS: usize = 2;

/// Get Bounds' outputs (see `Op::GetBounds`).
pub const BOUNDS_MIN: usize = 0;
pub const BOUNDS_MAX: usize = 1;

/// Near Points' outputs (see `Op::NearPoints`).
pub const NEAR_POINTS: usize = 0;
pub const NEAR_DISTANCES: usize = 1;

impl Op {
    /// Get Data of an attribute in the graph's own context.
    pub fn get(name: &str) -> Op {
        Op::GetData {
            name: name.into(),
            context: None,
            resample: Resample::Average,
        }
    }

    /// Set Data of an attribute in the graph's own context.
    pub fn set(name: &str) -> Op {
        Op::SetData {
            name: name.into(),
            context: None,
            resample: Resample::Average,
        }
    }
}

impl Graph {
    pub fn add(&mut self, op: Op, inputs: Vec<Input>) -> usize {
        self.nodes.push(Node { op, inputs });
        self.nodes.len() - 1
    }
}

/// A wire from output 0 of `node`.
pub fn wire(node: usize) -> Input {
    Input::Wire { node, output: 0 }
}
