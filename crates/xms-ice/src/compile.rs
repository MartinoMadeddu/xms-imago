//! Graph to plan.
//!
//! Every value is given a register in one of two programs. The **uniform**
//! program runs once per evaluation, on registers one element long: constants,
//! parameters, Object attributes and maths on nothing but those. The **batch**
//! program runs per batch of elements: what varies per element. A uniform value
//! a batch instruction needs is broadcast into a batch register once, at the
//! start of each batch.
//!
//! Only what reaches the root is compiled, so a node left unwired costs
//! nothing, and only the attributes the compiled nodes read are read.

use std::collections::{HashMap, HashSet};

use xms_geo::{Column, Context, Geo, Role, POINTS};

use super::graph::{
    ArrayOp, Compose, Decompose, Graph, Input, Math, Op, Resample, BOUNDS_MAX, BOUNDS_MIN, CLOSEST_DISTANCE,
    CLOSEST_PARAM_UVS, NEAR_DISTANCES, SCATTER_NORMALS, SCATTER_PARAM_UVS, SCATTER_POLYGONS, SCATTER_POSITIONS,
};
use super::surface::Reference;
use super::types::{Ty, Value};
use xms_geo::intrinsics::{self, BARY, TRI_P};

/// A plan: what to read, the two programs, what to write. Made once per graph
/// (and geometry layout); run as often as wanted, with new parameter values
/// each time.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The elements the graph runs over.
    pub context: Context,
    pub(crate) reads: Vec<Read>,
    pub(crate) params: Vec<(String, Value)>,
    pub(crate) uniform: Program,
    pub(crate) batch: Program,
    pub(crate) writes: Vec<Write>,
    /// Instancers, made from uniform registers once the plan has run.
    pub(crate) instancers: Vec<InstancerPlan>,
    /// Add Points nodes, made the same way.
    pub(crate) points: Vec<PointsPlan>,
    /// Surfaces Closest Point on Surface and Near Points search: the
    /// uniform register of each one's paths (Get Reference's), made into a BVH
    /// (or a k-d tree of its points) when first run.
    pub(crate) surfaces: Vec<usize>,
    /// The reference input each surface's paths are on, when one Get
    /// Reference gives them: only that input's prims are searched, though
    /// another has prims at the same paths. `None`: every input's.
    pub(crate) surface_inputs: Vec<Option<usize>>,
}

/// An Add Points node as the plan runs it: its path, and the uniform registers
/// of its positions and widths.
#[derive(Clone, Debug)]
pub(crate) struct PointsPlan {
    pub path: String,
    pub positions: usize,
    pub widths: usize,
    /// The primitive's attributes read at the places (when the positions are
    /// a Scatter on Surface's): each one's name, role and uniform register.
    pub carried: Vec<(String, xms_geo::Role, usize)>,
}

/// An Instancer as the plan runs it: the uniform registers holding its inputs.
#[derive(Clone, Debug)]
pub(crate) struct InstancerPlan {
    pub path: String,
    pub seed: u32,
    pub positions: usize,
    pub protos: usize,
    /// The reference input the prototypes are paths on, when one Get
    /// Reference gives them.
    pub protos_input: Option<usize>,
    pub index: usize,
    pub orient: usize,
    pub scale: usize,
}

impl Plan {
    /// The attributes the plan reads, with their context.
    pub fn reads(&self) -> impl Iterator<Item = (&str, Context)> {
        self.reads.iter().map(|r| (r.name.as_str(), r.context))
    }

    /// The attributes the plan sets.
    pub fn writes(&self) -> impl Iterator<Item = &str> {
        self.writes.iter().map(|w| w.name.as_str())
    }

    /// Instructions per batch: what each element costs.
    pub fn batch_len(&self) -> usize {
        self.batch.code.len()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Read {
    /// The column's name in the `Geo` (`points` for `P`).
    pub name: String,
    /// The context the attribute is in: the plan's own, Object, or another one
    /// read across (see `Op::GetData`).
    pub context: Context,
    /// How the values an element touches across contexts become one.
    pub resample: Resample,
    /// Made from the topology when run (`derived`), not a stored column.
    pub derived: bool,
    /// Read at surface samples (Get Data at Samples, Scatter's weight and
    /// outputs), not element by element: no mapping between contexts is made
    /// for it.
    pub at_location: bool,
    /// Read at samples of a surface, mesh by mesh: of the graph's own geometry
    /// (`Some(None)`), or of surface `k` (`Some(Some(k))`): by Get Data at
    /// Samples on Closest Point's samples, and by Get Array Data at Samples.
    /// `name` is then the name as given (each mesh finds its own column).
    pub sampled: Option<Option<usize>>,
    /// Read from surface `k`'s first prim instead of the geometry run on,
    /// element by element (the same topology): Get Data and Get Array Data with
    /// a Geometry. `name` is then the name as given.
    pub from: Option<usize>,
}

#[derive(Clone, Debug)]
pub(crate) struct Write {
    pub name: String,
    pub ty: Ty,
    pub role: Role,
    /// Where it is written: the plan's context, or another one, each of whose
    /// elements takes the plan's elements it touches, made one.
    pub context: Context,
    pub resample: Resample,
    /// A list per element: written as a list attribute, as many items for
    /// each as the longest list, the shorter ones padded (an int with -1, no
    /// element; anything else with zero).
    pub list: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Program {
    pub code: Vec<Ins>,
    /// The type of each register.
    pub regs: Vec<Ty>,
}

#[derive(Clone, Debug)]
pub(crate) enum Ins {
    Const {
        dst: usize,
        value: Value,
    },
    /// Parameter number `index` of the plan.
    Param {
        dst: usize,
        index: usize,
    },
    /// Read number `read`: the batch's elements, or element 0 in the uniform
    /// program.
    Load {
        dst: usize,
        read: usize,
    },
    /// Uniform register `from`, spread over a batch register.
    Broadcast {
        dst: usize,
        from: usize,
    },
    Math {
        op: Math,
        dst: usize,
        args: [usize; 3],
    },
    /// A float through a ramp: a float, or a colour (Vec3).
    Ramp {
        ramp: std::sync::Arc<crate::ramp::RampOp>,
        dst: usize,
        src: usize,
    },
    /// An int as a float, where an int meets a float.
    ToFloat {
        dst: usize,
        src: usize,
    },
    /// Random values between `args[0]` and `args[1]`: one per element, or, when
    /// `array`, an array of `args[2]` (an int; `NO_COUNT`, as many as the keys
    /// in `args[3]`) of them. `key`: what each is drawn for.
    Random {
        dst: usize,
        seed: u32,
        args: [usize; 4],
        array: bool,
        key: Key,
    },
    /// Arrays (or single values) one after the other.
    Concat {
        dst: usize,
        srcs: Vec<usize>,
    },
    /// Read number `read` as lists: what each element touches in the read's
    /// context, every value kept. `flat`: in the one-value program, the one
    /// element's list as an array.
    LoadList {
        dst: usize,
        read: usize,
        flat: bool,
    },
    /// An array's size, element `args[1]`, sum or average.
    Array {
        op: ArrayOp,
        dst: usize,
        args: [usize; 2],
    },
    /// A vector from its parts, in `args` (as many as `op` takes).
    Compose {
        op: Compose,
        dst: usize,
        args: [usize; 4],
    },
    /// A vector taken apart, into `dsts` (as many as `op` gives).
    Decompose {
        op: Decompose,
        dsts: [usize; 4],
        src: usize,
    },
    /// `count` (a register) places on the surface; `weight`, a read scaling how
    /// many land where.
    Scatter {
        dst: usize,
        seed: u32,
        count: usize,
        weight: Option<usize>,
    },
    /// Read number `read` at the surface samples in register `loc`.
    AtLocation {
        dst: usize,
        read: usize,
        loc: usize,
    },
    /// The samples of surface `surface` nearest the positions in `origin`,
    /// within the distances in `radius` (0: anywhere), into `dst`, and how far
    /// each is into `dist`.
    /// The box around a surface's points, in the graph's space: its low and
    /// high corners, one value each (zero when it has none).
    Bounds {
        min: usize,
        max: usize,
        surface: usize,
    },
    Closest {
        dst: usize,
        dist: usize,
        surface: usize,
        origin: usize,
        radius: usize,
    },
    /// The points of surface `points` (`None`: the graph's own) nearest the
    /// positions in `origin`, `count` of them (0: all within the radius),
    /// within `radius` (0: anywhere): their numbers into `dst`, how far each
    /// is into `dist`, a list per element, nearest first (`flat`: one origin's,
    /// as an array).
    NearPoints {
        dst: usize,
        dist: usize,
        points: Option<usize>,
        origin: usize,
        radius: usize,
        count: usize,
        flat: bool,
    },
    /// Read `read`, a list stored per element (`size` items each, the
    /// attribute's `element_size`), of the graph's own geometry: a list per
    /// element (one element, an Object graph's: its items as an array).
    LoadStored {
        dst: usize,
        read: usize,
        size: usize,
    },
    /// Read `read` at the element numbered by `at` (an int per element), of
    /// `surface` (`None`: the graph's own): that element's list (`size` items:
    /// a stored list's, or the one value of another attribute).
    ListAtIndex {
        dst: usize,
        read: usize,
        surface: Option<usize>,
        at: usize,
        size: usize,
    },
    /// Read `read` at the element numbers in `at` (ints, or a list per
    /// element), of `surface` (`None`: the graph's own; numbered across its
    /// meshes in order): into `dst`, a list where they are.
    LoadAtIndex {
        dst: usize,
        read: usize,
        surface: Option<usize>,
        at: usize,
    },
    /// Read number `read` (a `sampled` one) at the samples in `loc`, on surface
    /// `surface` (`None`: the graph's own geometry).
    AtSurface {
        dst: usize,
        read: usize,
        loc: usize,
        surface: Option<usize>,
    },
    /// Read number `read` as lists at the samples in `loc`: the values of the
    /// face each is on (its points', its corners'). `flat`: one sample, its
    /// list as an array.
    ListAt {
        dst: usize,
        read: usize,
        loc: usize,
        surface: Option<usize>,
        flat: bool,
    },
    /// The weights of the samples in `loc` on the corners they are made from:
    /// the first three (a triangle's) as a 3D vector each, or (`list`) all of
    /// them, a list each.
    Bary {
        dst: usize,
        loc: usize,
        surface: Option<usize>,
        list: bool,
    },
    /// The samples at the Polygons in `prim` and parametric coordinates in
    /// `uv` of surface `surface` (`None`: the graph's own geometry).
    Locate {
        dst: usize,
        prim: usize,
        uv: usize,
        surface: Option<usize>,
    },
    /// The samples in `loc`, of surface `surface`, as their Polygons (into
    /// `prim`) and parametric coordinates (into `uv`).
    PrimUv {
        prim: usize,
        uv: usize,
        loc: usize,
        surface: Option<usize>,
    },
    /// The points of the corners each sample is made from, in the graph's
    /// space: a list each (`flat`: one sample's, as an array).
    TriP {
        dst: usize,
        loc: usize,
        surface: Option<usize>,
        flat: bool,
    },
    /// Random rotations up along the normals in `args[0]`, turned at random up
    /// to `args[1]` degrees: one per element, or, when `array`, as many as the
    /// normals (an array) or `args[2]` (a count; `NO_COUNT`, as many as the
    /// keys in `args[3]`). `key`: what each is drawn for.
    RandomOrient {
        dst: usize,
        seed: u32,
        args: [usize; 4],
        array: bool,
        key: Key,
    },
    /// The paths of reference input `input` (from 1): all, or those of `paths`
    /// that are there.
    Reference {
        dst: usize,
        input: usize,
        paths: Option<Vec<String>>,
    },
    /// Into write number `write`.
    Store {
        write: usize,
        src: usize,
    },
}

/// Why a graph does not compile, and at which node: shown on the node, and on
/// the wire into it, in the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct CompileError {
    pub node: usize,
    pub message: String,
}

fn error<T>(node: usize, message: impl Into<String>) -> Result<T, CompileError> {
    Err(CompileError {
        node,
        message: message.into(),
    })
}

/// What a list per element holds the items of, for lists to meet in maths only
/// when they are as long as each other, element by element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListOf {
    /// What each element touches in a context (Get Array Data).
    Touch(Context),
    /// The face of each Polygon in a register (Get Array Data at samples).
    Face(usize),
    /// The corners the place at each Polygon in a register is made from
    /// (`triP`, `bary` as a list): as many as its face's kind has.
    Tri(usize),
    /// The points Near Points node `n` found for each element.
    Near(usize),
    /// Lists stored with Set Data: as many items for every element.
    Fixed(usize),
}

/// The contexts an attribute read at samples is looked for in: the one asked
/// for, else point, corner, face, object.
fn sample_contexts(context: Option<Context>) -> Vec<Context> {
    match context {
        Some(c) => vec![c],
        None => vec![Context::Point, Context::Corner, Context::Face, Context::Object],
    }
}

/// The name of an attribute's column: ICE's `P` is the points.
fn column_name(name: &str) -> &str {
    if name == "P" {
        POINTS
    } else {
        name
    }
}

/// The column an attribute name reads in `ctx`: the name itself, else the short
/// names ICE and Houdini use (`P` the points, `N` the normals, `uv` the first
/// texture coordinates).
pub(crate) fn column_in<'a>(geo: &'a Geo, ctx: Context, name: &'a str) -> &'a str {
    if geo.attr(ctx, name).is_some() {
        return name;
    }
    match name {
        "P" => POINTS,
        "N" if geo.attr(ctx, xms_geo::NORMALS).is_some() => xms_geo::NORMALS,
        "uv" | "UV" => xms_geo::UV_NAMES
            .iter()
            .copied()
            .find(|n| geo.attr(ctx, n).is_some())
            .unwrap_or(name),
        _ => name,
    }
}

/// What reading `name` in `ctx` finds: a stored attribute, or one made from the
/// topology (`derived`), with its type (`None`: a type ICE does not read).
struct Found {
    ty: Option<Ty>,
    derived: bool,
}

fn find_in(geo: &Geo, ctx: Context, name: &str) -> Option<Found> {
    if intrinsics::is_intrinsic(name) {
        return intrinsics::on(geo, ctx, name).filter(|i| i.ice).map(|i| Found {
            ty: kind_ty(i.kind),
            derived: true,
        });
    }
    geo.attr(ctx, column_in(geo, ctx, name)).map(|a| Found {
        ty: column_ty(&a.column),
        derived: false,
    })
}

/// The type ICE reads attribute `name` as in `ctx` of `geo`: a stored one (by
/// the short names too: `P`, `N`, `uv`) or an intrinsic. `None` when it is not
/// there, or of a type ICE does not read.
pub fn attribute_type(geo: &Geo, ctx: Context, name: &str) -> Option<Ty> {
    find_in(geo, ctx, name).and_then(|f| f.ty)
}

/// The context `name` is in, stored or an intrinsic, if any.
fn context_of(geo: &Geo, name: &str) -> Option<Context> {
    if intrinsics::is_intrinsic(name) {
        return Context::ALL.into_iter().find(|c| find_in(geo, *c, name).is_some());
    }
    geo.find(column_name(name)).map(|(c, _)| c)
}

/// What a list intrinsic is read as: the intrinsic per element it gathers and
/// where; any other name as it is.
fn gathered(name: &str, from: Option<Context>) -> (&str, Option<Context>) {
    match intrinsics::gathered(name, None) {
        Some((c, n)) if from.is_none() || from == Some(c) => (n, Some(c)),
        _ => (name, from),
    }
}

/// The type ICE reads a column kind as (`None`: tokens, not yet).
pub(crate) fn kind_ty(k: xms_geo::Kind) -> Option<Ty> {
    use xms_geo::Kind;
    Some(match k {
        Kind::Bool => Ty::Bool,
        Kind::Int => Ty::Int,
        Kind::Float => Ty::Float,
        Kind::Vec2 => Ty::Vec2,
        Kind::Vec3 => Ty::Vec3,
        Kind::Vec4 => Ty::Vec4,
        Kind::Quat => Ty::Quat,
        Kind::Mat4 => Ty::Mat4,
        Kind::Token => return None,
    })
}

fn column_ty(c: &Column) -> Option<Ty> {
    Some(match c {
        Column::Bool(_) => Ty::Bool,
        Column::Int(_) => Ty::Int,
        Column::Float(_) => Ty::Float,
        Column::Vec2(_) => Ty::Vec2,
        Column::Vec3(_) => Ty::Vec3,
        Column::Vec4(_) => Ty::Vec4,
        Column::Quat(_) => Ty::Quat,
        Column::Mat4(_) => Ty::Mat4,
        Column::Token(_) => return None,
    })
}

/// The type a maths node gives for the types it gets, or `None` when it does
/// not take them.
fn math_ty(op: Math, args: &[Ty]) -> Option<Ty> {
    use Ty::*;
    let numeric = |t: Ty| t.is_numeric();
    match (op, args) {
        (Math::Add | Math::Subtract | Math::Min | Math::Max, [a, b]) if a == b && numeric(*a) => Some(*a),
        (Math::Multiply | Math::Divide, [a, b]) if a == b && numeric(*a) => Some(*a),
        (Math::Multiply | Math::Divide, [v, Float]) if v.is_vector() => Some(*v),
        (Math::Multiply, [Float, v]) if v.is_vector() => Some(*v),
        (Math::Lerp, [a, b, Float]) if a == b && (*a == Float || a.is_vector()) => Some(*a),
        (Math::Negate | Math::Abs, [a]) if numeric(*a) => Some(*a),
        (Math::Sin | Math::Cos, [Float]) => Some(Float),
        (Math::Dot, [a, b]) if a == b && a.is_vector() => Some(Float),
        (Math::Cross, [Vec3, Vec3]) => Some(Vec3),
        (Math::Length, [v]) if v.is_vector() => Some(Float),
        (Math::Normalize, [v]) if v.is_vector() => Some(*v),
        // Rotations: combined by multiplying, blended along the shortest arc.
        (Math::Multiply, [Quat, Quat]) => Some(Quat),
        (Math::Normalize, [Quat]) => Some(Quat),
        (Math::Lerp, [Quat, Quat, Float]) => Some(Quat),
        (Math::Rotate, [Quat, Vec3]) => Some(Vec3),
        (Math::AxisAngle, [Vec3, Float]) => Some(Quat),
        (Math::Euler, [Vec3]) => Some(Quat),
        (Math::Distance, [a, b]) if a == b && a.is_vector() => Some(Float),
        // Matrices: combined by multiplying (the right one first), inverted,
        // transposed, applied to positions and directions.
        (Math::Multiply, [Mat4, Mat4]) => Some(Mat4),
        (Math::Invert | Math::Transpose, [Mat4]) => Some(Mat4),
        (Math::TransformPoint | Math::TransformVector, [Mat4, Vec3]) => Some(Vec3),
        // Logic: comparisons give booleans, which If picks between values by.
        (Math::Less | Math::LessOrEqual | Math::Greater | Math::GreaterOrEqual, [a, b])
            if a == b && matches!(a, Int | Float) =>
        {
            Some(Bool)
        }
        (Math::Equal | Math::NotEqual, [a, b]) if a == b && (*a == Bool || numeric(*a)) => Some(Bool),
        (Math::And | Math::Or, [Bool, Bool]) | (Math::Not, [Bool]) => Some(Bool),
        (Math::Select, [Bool, a, b]) if a == b && *a != Token => Some(*a),
        (
            Math::Sqrt
            | Math::Exp
            | Math::Log
            | Math::Floor
            | Math::Ceil
            | Math::Round
            | Math::Sign
            | Math::Tan
            | Math::Asin
            | Math::Acos,
            [Float],
        ) => Some(Float),
        (Math::Pow | Math::Atan2, [Float, Float]) => Some(Float),
        (Math::Perlin | Math::Simplex | Math::CellNoise, [Vec3]) => Some(Float),
        (Math::Mod, [a, b]) if a == b && matches!(a, Int | Float) => Some(*a),
        (Math::ToInt, [Int | Float | Bool]) => Some(Int),
        (Math::ToFloat, [Int | Float | Bool]) => Some(Float),
        (Math::ToVector, [Int | Float]) => Some(Vec3),
        _ => None,
    }
}

/// Whether input `i` of `op` stays a float when a value: a scale, a lerp's t,
/// an angle. Every other value takes the type of what it meets.
fn keeps_float(op: Math, i: usize) -> bool {
    matches!(op, Math::Multiply | Math::Divide) || (op == Math::Lerp && i == 2) || (op == Math::AxisAngle && i == 1)
}

/// The type an array operation gives for the element type it gets.
fn array_ty(op: ArrayOp, of: Ty) -> Option<Ty> {
    match op {
        ArrayOp::Size => Some(Ty::Int),
        // A path is never one value: it stays in its array.
        ArrayOp::Element => (of != Ty::Token).then_some(of),
        ArrayOp::Sum | ArrayOp::Average => of.is_numeric().then_some(of),
    }
}

/// What a random value is drawn for: the element (or the array's index), unless
/// a Seed is wired. One seed for all moves every value at once; a seed per
/// element (`ptIndex`, an `id`, a face's index from its points) draws each for
/// its seed, so elements of one seed get one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Element,
    One,
    Each,
}

/// No count register: an array as long as its keys.
pub(crate) const NO_COUNT: usize = usize::MAX;

/// A value in a register: of a type, in one of the two programs, and in the
/// uniform one possibly an array (one register of many values).
#[derive(Clone, Copy, Debug)]
struct Val {
    reg: usize,
    uniform: bool,
    ty: Ty,
    array: bool,
    /// A list per element (`array` and not `uniform`, from Get Array Data):
    /// what its items are. Lists of one kind have the same lengths, element by
    /// element, and meet in maths.
    of: Option<ListOf>,
    /// Surface samples: the surface they are on (`plan.surfaces`), `None` for
    /// the graph's own geometry.
    surface: Option<usize>,
}

impl Val {
    /// A list per element, not the graph's one array.
    fn is_list(&self) -> bool {
        self.array && !self.uniform
    }
}

struct Lower<'a> {
    graph: &'a Graph,
    geo: &'a Geo,
    plan: Plan,
    /// Node outputs already lowered: output 0 by node.
    done: HashMap<usize, Val>,
    /// Other outputs already lowered (Scatter's normals and samples' reads).
    outs: HashMap<(usize, usize), Val>,
    /// The reference inputs: their meshes, for the types of what is read at
    /// their samples.
    refs: &'a [Reference],
    /// Nodes being lowered: meeting one again is a cycle.
    visiting: HashSet<usize>,
    /// Batch registers holding a uniform register, so each is broadcast once.
    broadcast: HashMap<usize, usize>,
    reads: HashMap<String, usize>,
    /// Attributes set so far, in Execute order: a later Get Data of one of them
    /// gets the value set, as when the ports run one after the other.
    written: HashMap<String, Val>,
    set: HashSet<usize>,
    /// Registers of Get Reference's paths, and the reference input of each.
    from_input: HashMap<usize, usize>,
}

impl Lower<'_> {
    /// A surface of the paths in uniform register `reg`, its number.
    fn surface(&mut self, reg: usize) -> usize {
        self.plan.surfaces.push(reg);
        self.plan.surface_inputs.push(self.from_input.get(&reg).copied());
        self.plan.surfaces.len() - 1
    }

    fn emit(&mut self, uniform: bool, ty: Ty, make: impl FnOnce(usize) -> Ins) -> Val {
        let p = if uniform {
            &mut self.plan.uniform
        } else {
            &mut self.plan.batch
        };
        let reg = p.regs.len();
        p.regs.push(ty);
        p.code.push(make(reg));
        Val {
            reg,
            uniform,
            ty,
            array: false,
            of: None,
            surface: None,
        }
    }

    /// A register of `ty`, filled by an instruction that fills others too.
    fn alloc(&mut self, uniform: bool, ty: Ty) -> usize {
        let p = if uniform {
            &mut self.plan.uniform
        } else {
            &mut self.plan.batch
        };
        p.regs.push(ty);
        p.regs.len() - 1
    }

    /// `v` in a batch register. Never an array: the compiler checks before.
    fn varying(&mut self, v: Val) -> usize {
        if !v.uniform {
            return v.reg;
        }
        if let Some(&r) = self.broadcast.get(&v.reg) {
            return r;
        }
        let r = self.emit(false, v.ty, |dst| Ins::Broadcast { dst, from: v.reg }).reg;
        self.broadcast.insert(v.reg, r);
        r
    }

    fn constant(&mut self, value: Value) -> Val {
        self.emit(true, value.ty(), |dst| Ins::Const { dst, value })
    }

    /// The value of output `output` of a node: Scatter on Surface's positions
    /// and normals are read at its samples (once each); every other node has
    /// one output.
    fn wired(&mut self, node: usize, output: usize) -> Result<Val, CompileError> {
        let graph = self.graph;
        if let Some(v) = self.outs.get(&(node, output)) {
            return Ok(*v);
        }
        match graph.nodes.get(node).map(|n| &n.op) {
            // Lowered once, every output kept (in `outs`).
            Some(Op::Decompose(_)) => {
                self.value(node)?;
                return self.outs.get(&(node, output)).copied().ok_or(CompileError {
                    node,
                    message: format!("No output {output}"),
                });
            }
            // Its Polygons are its value; its distances and Param UVs kept in `outs`.
            Some(Op::ClosestPoint) if output == CLOSEST_DISTANCE || output == CLOSEST_PARAM_UVS => {
                self.value(node)?;
                return self.outs.get(&(node, output)).copied().ok_or(CompileError {
                    node,
                    message: format!("No output {output}"),
                });
            }
            // Its low corner is its value; its high one kept in `outs`.
            Some(Op::GetBounds) if output == BOUNDS_MAX => {
                self.value(node)?;
                return self.outs.get(&(node, output)).copied().ok_or(CompileError {
                    node,
                    message: format!("No output {output}"),
                });
            }
            // The points' numbers are its value; their distances kept in `outs`.
            Some(Op::NearPoints) if output == NEAR_DISTANCES => {
                self.value(node)?;
                return self.outs.get(&(node, output)).copied().ok_or(CompileError {
                    node,
                    message: format!("No output {output}"),
                });
            }
            Some(Op::Scatter { .. }) => {}
            _ => return self.value(node),
        }
        // Scatter's: its samples are its value; its outputs read from them.
        let samples = self.value(node)?;
        if output == SCATTER_POLYGONS || output == SCATTER_PARAM_UVS {
            let (prim, uv) = self.prim_uv(samples);
            self.outs.insert((node, SCATTER_POLYGONS), prim);
            self.outs.insert((node, SCATTER_PARAM_UVS), uv);
            return Ok(if output == SCATTER_PARAM_UVS { uv } else { prim });
        }
        if output != SCATTER_POSITIONS && output != SCATTER_NORMALS {
            return error(node, format!("No output {output}"));
        }
        let read = if output == SCATTER_NORMALS {
            // The mesh's normals where it has some, else each face's own;
            // curves with none, their tangent.
            let found = [
                (Context::Point, "N"),
                (Context::Corner, "N"),
                (Context::Face, "N"),
                (Context::Face, "intrinsic:N"),
                (Context::Point, "intrinsic:tangent"),
            ]
            .into_iter()
            .find_map(|(c, name)| {
                find_in(self.geo, c, name)
                    .filter(|f| f.ty == Some(Ty::Vec3))
                    .map(|f| (c, name, f.derived))
            });
            let Some((c, name, derived)) = found else {
                return error(node, "No normals to give: the mesh has none, nor faces");
            };
            self.location_read(c, name, derived)
        } else {
            self.location_read(Context::Point, "P", false)
        };
        let mut v = self.emit(true, Ty::Vec3, |dst| Ins::AtLocation {
            dst,
            read,
            loc: samples.reg,
        });
        v.array = true;
        self.outs.insert((node, output), v);
        Ok(v)
    }

    /// Samples as their Polygons and parametric coordinates.
    fn prim_uv(&mut self, samples: Val) -> (Val, Val) {
        let uniform = samples.uniform;
        let uv = self.alloc(uniform, Ty::Vec2);
        let mut prim = self.emit(uniform, Ty::Int, |dst| Ins::PrimUv {
            prim: dst,
            uv,
            loc: samples.reg,
            surface: samples.surface,
        });
        prim.array = samples.array;
        prim.surface = samples.surface;
        let uv = Val {
            reg: uv,
            ty: Ty::Vec2,
            of: None,
            ..prim
        };
        (prim, uv)
    }

    /// The samples a Get Data or Get Array Data at samples reads at: its
    /// Polygon (input 0) and Param UV (input 1), on its Geometry (input 2) when one
    /// is wired, else on the surface the Polygon was found on (Closest
    /// Point's), else on the graph's own geometry.
    /// Also the register of the Polygons, which lists read at them are lists
    /// of (`ListOf`).
    fn samples_in(&mut self, node: usize, what: &str) -> Result<(Val, usize), CompileError> {
        let prim = self.input(node, 0, Some(Ty::Int))?;
        if prim.ty != Ty::Int || prim.is_list() {
            return error(
                node,
                format!(
                    "{what}'s Index is a Polygon, an int: Closest Point on Surface's or Scatter on Surface's, or one stored"
                ),
            );
        }
        // An Index alone comes as a Get Data at an Index; Get Array Data has
        // no such read yet.
        let alone = || {
            error(
                node,
                format!("{what} reads at a place: an Index (a Polygon) with its Param UV. An Index alone (element numbers) reads with Get Data"),
            )
        };
        let uv = match self.graph.nodes[node].inputs.get(1) {
            Some(_) => self.input(node, 1, Some(Ty::Vec2))?,
            None => return alone(),
        };
        if uv.ty == Ty::Token {
            return alone();
        }
        if uv.ty != Ty::Vec2 || uv.is_list() {
            return error(
                node,
                format!("{what}'s Param UV is a 2D vector: the parametric coordinates on the Polygon"),
            );
        }
        let surface = self.geometry_input(node, 2)?.or(prim.surface);
        let uniform = prim.uniform && uv.uniform;
        let (p, w) = if uniform {
            (prim.reg, uv.reg)
        } else {
            if prim.array || uv.array {
                return error(
                    node,
                    format!("{what} reads at one Polygon per element, or the graph's arrays in an Object graph"),
                );
            }
            (self.varying(prim), self.varying(uv))
        };
        let mut v = self.emit(uniform, Ty::Sample, |dst| Ins::Locate {
            dst,
            prim: p,
            uv: w,
            surface,
        });
        v.array = prim.array || uv.array;
        v.surface = surface;
        Ok((v, prim.reg))
    }

    /// The value of a node's output (Scatter's: its samples).
    fn value(&mut self, node: usize) -> Result<Val, CompileError> {
        if let Some(v) = self.done.get(&node) {
            return Ok(*v);
        }
        if !self.visiting.insert(node) {
            return error(node, "This node feeds itself: a cycle");
        }
        let graph = self.graph;
        let n = graph.nodes.get(node).ok_or(CompileError {
            node,
            message: "No such node".into(),
        })?;
        if let Some(a) = n.op.arity() {
            if n.inputs.len() != a {
                return error(node, format!("Takes {a} inputs, has {}", n.inputs.len()));
            }
        }
        let v = match &n.op {
            Op::Root { .. } => return error(node, "The root has no output"),
            Op::SetData { .. } => return error(node, "Set Data gives an Execute: wire it into the root"),
            Op::Constant(value) => self.constant(*value),
            Op::Parameter { name, default } => {
                let index = match self.plan.params.iter().position(|(p, _)| p == name) {
                    Some(i) => i,
                    None => {
                        self.plan.params.push((name.clone(), *default));
                        self.plan.params.len() - 1
                    }
                };
                self.emit(true, default.ty(), |dst| Ins::Param { dst, index })
            }
            // With a Geometry: read from it.
            Op::GetData {
                name,
                context,
                resample,
            } if !n.inputs.is_empty() => self.get_data_from(node, name, *context, *resample)?,
            Op::GetData {
                name,
                context,
                resample,
            } => self.get_data(node, name, *context, *resample)?,
            Op::Math(op) => self.math(node, *op)?,
            Op::Random { seed } => self.random(node, *seed)?,
            Op::Array(op) => self.array(node, *op)?,
            Op::Compose(c) => self.compose(node, *c)?,
            Op::Decompose(d) => self.decompose(node, *d)?,
            Op::Scatter { seed, weight } => self.scatter(node, *seed, weight)?,
            Op::GetDataAt { name, context } => self.at_location(node, name, *context)?,
            Op::RandomOrientation { seed } => self.random_orientation(node, *seed)?,
            Op::Concat => self.concat(node)?,
            Op::Ramp(r) => self.ramp(node, r)?,
            Op::GetArrayData { name, context } if !n.inputs.is_empty() => {
                self.get_array_data_from(node, name, *context)?
            }
            Op::GetArrayData { name, context } => self.get_array_data(node, name, *context)?,
            Op::ClosestPoint => self.closest(node)?,
            Op::GetBounds => self.bounds(node)?,
            Op::NearPoints => self.near_points(node)?,
            Op::GetDataAtIndex { name, context } => self.get_data_at_index(node, name, *context)?,
            Op::GetArrayDataAtIndex { name, context } => self.array_at_index(node, name, *context)?,
            Op::GetArrayDataAt { name, context } => self.array_at(node, name, *context)?,
            Op::Instancer { .. } => return error(node, "The Instancer gives an Execute: wire it into the root"),
            Op::AddPoints { .. } => return error(node, "Add Points gives an Execute: wire it into the root"),
            Op::GetReference { input, paths } => {
                if *input == 0 {
                    return error(node, "Reference inputs are numbered from 1");
                }
                let (input, paths) = (*input, paths.clone());
                let mut v = self.emit(true, Ty::Token, |dst| Ins::Reference { dst, input, paths });
                v.array = true;
                self.from_input.insert(v.reg, input);
                v
            }
        };
        self.visiting.remove(&node);
        self.done.insert(node, v);
        Ok(v)
    }

    fn get_data(
        &mut self,
        node: usize,
        name: &str,
        from: Option<Context>,
        resample: Resample,
    ) -> Result<Val, CompileError> {
        let (geo, context) = (self.geo, self.plan.context);
        let own = from.is_none() || from == Some(context);
        // Set by an earlier port, in the graph's own context: the new values.
        if own {
            if let Some(v) = self.written.get(column_in(geo, context, name)) {
                return Ok(*v);
            }
        }
        let attr_context = match from {
            // The graph's own context varies per element; Object is one value.
            None => {
                if find_in(geo, context, name).is_some() {
                    context
                } else if find_in(geo, Context::Object, name).is_some() {
                    Context::Object
                } else if let Some(other) = context_of(geo, name) {
                    return error(node, format!("'{name}' is per {other:?}; this graph runs per {context:?}: set the Get Data's context to {other:?} to read it across"));
                } else {
                    return error(node, format!("No attribute '{name}'"));
                }
            }
            Some(c) => {
                if find_in(geo, c, name).is_none() {
                    return match context_of(geo, name) {
                        Some(other) => error(node, format!("'{name}' is per {other:?}, not per {c:?}")),
                        None => error(node, format!("No attribute '{name}'")),
                    };
                }
                c
            }
        };
        let found = find_in(geo, attr_context, name).expect("found above");
        let column = if found.derived {
            name
        } else {
            column_in(geo, attr_context, name)
        };
        let Some(ty) = found.ty else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        if geo.attr(attr_context, column).is_some_and(|a| a.is_list()) {
            return error(
                node,
                format!("'{name}' holds a list per element: read it with Get Array Data"),
            );
        }
        // Object is one value for every element.
        let uniform = attr_context == Context::Object;
        // Read across contexts, each reduction is a read of its own.
        let resample = if attr_context == context || uniform {
            Resample::Average
        } else {
            resample
        };
        let key = format!("{attr_context:?}/{column}/{resample:?}");
        let read = match self.reads.get(&key) {
            Some(&r) => r,
            None => {
                self.plan.reads.push(Read {
                    name: column.to_string(),
                    context: attr_context,
                    resample,
                    derived: found.derived,
                    at_location: false,
                    sampled: None,
                    from: None,
                });
                self.reads.insert(key, self.plan.reads.len() - 1);
                self.plan.reads.len() - 1
            }
        };
        Ok(self.emit(uniform, ty, |dst| Ins::Load { dst, read }))
    }

    fn math(&mut self, node: usize, op: Math) -> Result<Val, CompileError> {
        let graph = self.graph;
        let inputs = &graph.nodes[node].inputs;
        // Wired inputs first: an unconnected value takes the type of what it
        // meets (a 1 next to a vector is that vector's 1, 1, 1), except the
        // float of a scale or of a lerp's t.
        let mut vals: Vec<Option<Val>> = vec![None; inputs.len()];
        for (i, input) in inputs.iter().enumerate() {
            if let Input::Wire { node: from, output } = input {
                vals[i] = Some(self.wired(*from, *output)?);
            }
        }
        let met = || {
            vals.iter()
                .enumerate()
                .filter(|(i, _)| !op.is_condition(*i))
                .flat_map(|(_, v)| v)
        };
        let wired = met()
            .map(|v| v.ty)
            .find(|t| *t != Ty::Float)
            .or(met().map(|v| v.ty).next());
        for (i, input) in inputs.iter().enumerate() {
            if let Input::Value(value) = input {
                let own = op.is_condition(i) || (value.ty() == Ty::Float && keeps_float(op, i));
                let value = match wired {
                    Some(t) if !own => value.convert(t).unwrap_or(*value),
                    _ => *value,
                };
                vals[i] = Some(self.constant(value));
            }
        }
        let mut vals: Vec<Val> = vals.into_iter().flatten().collect();
        // An int meeting a float is taken as a float (a face's corner count
        // plus 0.5).
        if vals.iter().any(|v| v.ty == Ty::Float) {
            for v in vals.iter_mut().filter(|v| v.ty == Ty::Int) {
                let (src, array, of) = (v.reg, v.array, v.of);
                *v = self.emit(v.uniform, Ty::Float, |dst| Ins::ToFloat { dst, src });
                v.array = array;
                v.of = of;
            }
        }
        let tys: Vec<Ty> = vals.iter().map(|v| v.ty).collect();
        let Some(ty) = math_ty(op, &tys) else {
            return error(node, format!("{op:?} does not take {tys:?}"));
        };
        let uniform = vals.iter().all(|v| v.uniform);
        // An array is one value of the graph's one-value part, worked on
        // element by element. A list per element (Get Array Data) is worked
        // on item by item, a per-element value meeting each of its items;
        // lists meet lists of the same context.
        let array = vals.iter().any(|v| v.array);
        let list = vals.iter().find(|v| v.is_list()).and_then(|v| v.of);
        if let Some(of) = list {
            if vals.iter().any(|v| v.array && v.uniform) {
                return error(node, "An Object array and a list per element do not meet");
            }
            if vals.iter().any(|v| v.is_list() && v.of != Some(of)) {
                return error(node, "Lists of two kinds do not meet: their lengths differ element by element (a face's points and the faces around a point; a sample's face and an element's own)");
            }
        } else if array && !uniform {
            return error(node, "An array meets per-element values: arrays work in the graph's one-value part (an Object graph) for now");
        }
        let mut args = [0usize; 3];
        for (i, v) in vals.iter().enumerate() {
            args[i] = if uniform { v.reg } else { self.varying(*v) };
        }
        let mut out = self.emit(uniform, ty, |dst| Ins::Math { op, dst, args });
        out.array = array;
        out.of = list;
        Ok(out)
    }

    /// An input as a value: wired, or its own value taken as `ty` where it
    /// converts.
    fn input(&mut self, node: usize, i: usize, ty: Option<Ty>) -> Result<Val, CompileError> {
        let graph = self.graph;
        match &graph.nodes[node].inputs[i] {
            Input::Wire { node: from, output } => self.wired(*from, *output),
            Input::Value(v) => Ok(self.constant(ty.and_then(|t| v.convert(t)).unwrap_or(*v))),
        }
    }

    /// A Seed input (input `i`): unwired, the element's own number; wired, an
    /// int, one for all or one per element (or per element of an array).
    fn seed_input(&mut self, node: usize, i: usize) -> Result<Option<Val>, CompileError> {
        let graph = self.graph;
        match graph.nodes[node].inputs.get(i) {
            Some(Input::Wire { node: from, output }) => {
                let v = self.wired(*from, *output)?;
                if v.ty != Ty::Int {
                    return error(
                        node,
                        format!("The Seed is an int (ptIndex, faceIndex, an id), not a {}", v.ty.name()),
                    );
                }
                Ok(Some(v))
            }
            _ => Ok(None),
        }
    }

    /// The count of an array of random values (input `i`): `None` for 0 (one
    /// per element), else one int for the whole graph, or an array wired in
    /// (Scatter's positions): as many as it holds.
    fn count_input(&mut self, node: usize, i: usize) -> Result<Option<Val>, CompileError> {
        let graph = self.graph;
        let count = match &graph.nodes[node].inputs[i] {
            Input::Value(Value::Int(c)) if *c <= 0 => None,
            Input::Value(Value::Float(c)) if *c <= 0.0 => None,
            _ => Some(self.input(node, i, Some(Ty::Int))?),
        };
        // An array: its size.
        let count = match count {
            Some(a) if a.array && a.uniform => Some(self.emit(true, Ty::Int, |dst| Ins::Array {
                op: ArrayOp::Size,
                dst,
                args: [a.reg, a.reg],
            })),
            Some(a) if a.is_list() => {
                return error(
                    node,
                    "The count is one int, or the graph's array (Object graphs); a list per element is not",
                )
            }
            other => other,
        };
        if let Some(c) = count {
            if c.ty != Ty::Int || !c.uniform || c.array {
                return error(
                    node,
                    "The count is one int for the whole graph (a value, a parameter, an Object attribute)",
                );
            }
        }
        Ok(count)
    }

    fn random(&mut self, node: usize, seed: u32) -> Result<Val, CompileError> {
        let graph = self.graph;
        let inputs = &graph.nodes[node].inputs;
        // Min and max meet at one type: what is wired, else the min's.
        let wired = (0..2).find_map(|i| match &inputs[i] {
            Input::Wire { node: from, output } => Some((*from, *output)),
            _ => None,
        });
        let ty = match wired {
            Some((from, output)) => Some(self.wired(from, output)?.ty),
            None => match (&inputs[0], &inputs[1]) {
                // An int and a float meet as floats.
                (Input::Value(a), Input::Value(b)) if a.ty() != b.ty() => Some(Ty::Float),
                (Input::Value(a), _) => Some(a.ty()),
                _ => None,
            },
        };
        let (lo, hi) = (self.input(node, 0, ty)?, self.input(node, 1, ty)?);
        if lo.ty != hi.ty || !(lo.ty.is_numeric()) {
            return error(
                node,
                format!(
                    "Random takes two numbers or vectors of one type, not {:?} and {:?}",
                    lo.ty, hi.ty
                ),
            );
        }
        if lo.array || hi.array {
            return error(node, "Random's min and max are single values");
        }
        let count = self.count_input(node, 2)?;
        let key = self.seed_input(node, 3)?;
        let ty = lo.ty;
        self.drawn(
            node,
            ty,
            [Some(lo), Some(hi)],
            count,
            key,
            None,
            |dst, args, array, key| Ins::Random {
                dst,
                seed,
                args,
                array,
                key,
            },
        )
    }

    /// A random value of `ty` from `vals` (registers taken one per element or
    /// one for all): an array when there is a count, a seed per element of an
    /// array, or (`array_of`) an array to take the length of; else one per
    /// element of the graph's context (one, per Object).
    #[allow(clippy::too_many_arguments)]
    fn drawn(
        &mut self,
        node: usize,
        ty: Ty,
        vals: [Option<Val>; 2],
        count: Option<Val>,
        key: Option<Val>,
        array_of: Option<Val>,
        make: impl FnOnce(usize, [usize; 4], bool, Key) -> Ins,
    ) -> Result<Val, CompileError> {
        let key_kind = match key {
            None => Key::Element,
            Some(k) if k.uniform && !k.array => Key::One,
            Some(_) => Key::Each,
        };
        let array = count.is_some() || array_of.is_some() || key.is_some_and(|k| k.array);
        if array {
            // In the graph's one-value part: everything one value, or arrays.
            if vals.iter().flatten().chain(key.iter()).any(|v| !v.uniform) {
                return error(node, "An array of random values takes one value per input, or arrays (Object graphs); per-element inputs give one value per element: set the Count to 0");
            }
            let k = key.map(|k| k.reg).unwrap_or(0);
            let c = match (count, array_of) {
                (Some(c), _) => c.reg,
                (None, Some(a)) => a.reg,
                (None, None) => NO_COUNT,
            };
            let regs = vals.map(|v| v.map(|v| v.reg).unwrap_or(0));
            let mut v = self.emit(true, ty, |dst| make(dst, [regs[0], regs[1], c, k], true, key_kind));
            v.array = true;
            return Ok(v);
        }
        // One value, in an Object graph: its one element.
        if self.plan.context == Context::Object && vals.iter().flatten().chain(key.iter()).all(|v| v.uniform) {
            let regs = vals.map(|v| v.map(|v| v.reg).unwrap_or(0));
            let k = key.map(|k| k.reg).unwrap_or(0);
            return Ok(self.emit(true, ty, |dst| make(dst, [regs[0], regs[1], 0, k], false, key_kind)));
        }
        // One per element.
        let regs = [
            vals[0].map(|v| self.varying(v)).unwrap_or(0),
            vals[1].map(|v| self.varying(v)).unwrap_or(0),
        ];
        let k = match key {
            Some(k) => self.varying(k),
            None => 0,
        };
        Ok(self.emit(false, ty, |dst| make(dst, [regs[0], regs[1], 0, k], false, key_kind)))
    }

    /// Get Array Data: the values of `name` each element touches in `from` (its
    /// own context when not given), kept as a list: a face's points' positions,
    /// its point numbers (`ptIndices`). In an Object graph, the one list, as
    /// the graph's array.
    fn get_array_data(&mut self, node: usize, name: &str, from: Option<Context>) -> Result<Val, CompileError> {
        let (geo, context) = (self.geo, self.plan.context);
        // The intrinsic lists by their own names: a face's points, a
        // point's faces.
        let (name, from) = gathered(name.trim(), from);
        if name.is_empty() {
            return error(node, "Get Array Data needs the name of the attribute it reads");
        }
        let Some(from) = from.or_else(|| context_of(geo, name)) else {
            return error(node, format!("No attribute '{name}'"));
        };
        let Some(found) = find_in(geo, from, name) else {
            return match context_of(geo, name) {
                Some(other) => error(node, format!("'{name}' is per {other:?}, not per {from:?}")),
                None => error(node, format!("No attribute '{name}'")),
            };
        };
        let Some(ty) = found.ty else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        let column = if found.derived {
            name.to_string()
        } else {
            column_in(geo, from, name).to_string()
        };
        // A list stored per element (Set Data of a list): its items, as
        // many for each, in its own context.
        let stored = geo.attr(from, &column).filter(|a| a.is_list()).map(|a| a.element_size);
        if stored.is_some() && from != context {
            return error(
                node,
                format!("'{name}' holds a list per {from:?}: read it in a graph per {from:?}"),
            );
        }
        let key = format!("list:{from:?}/{column}");
        let read = match self.reads.get(&key) {
            Some(&r) => r,
            None => {
                self.plan.reads.push(Read {
                    name: column,
                    context: from,
                    resample: Resample::Average,
                    derived: found.derived,
                    at_location: false,
                    sampled: None,
                    from: None,
                });
                self.reads.insert(key, self.plan.reads.len() - 1);
                self.plan.reads.len() - 1
            }
        };
        let flat = context == Context::Object;
        if let Some(size) = stored {
            let mut v = self.emit(flat, ty, |dst| Ins::LoadStored { dst, read, size });
            v.array = true;
            if !flat {
                v.of = Some(ListOf::Fixed(size));
            }
            return Ok(v);
        }
        let mut v = self.emit(flat, ty, |dst| Ins::LoadList { dst, read, flat });
        v.array = true;
        if !flat {
            v.of = Some(ListOf::Touch(from));
        }
        Ok(v)
    }

    /// A read of `name` in `ctx`, at surface samples: stored or derived.
    fn location_read(&mut self, ctx: Context, name: &str, derived: bool) -> usize {
        let column = if derived {
            name.to_string()
        } else {
            column_in(self.geo, ctx, name).to_string()
        };
        let key = format!("@{ctx:?}/{column}");
        if let Some(&r) = self.reads.get(&key) {
            return r;
        }
        self.plan.reads.push(Read {
            name: column,
            context: ctx,
            resample: Resample::Average,
            derived,
            at_location: true,
            sampled: None,
            from: None,
        });
        self.reads.insert(key, self.plan.reads.len() - 1);
        self.plan.reads.len() - 1
    }

    fn scatter(&mut self, node: usize, seed: u32, weight: &str) -> Result<Val, CompileError> {
        if self.plan.context != Context::Object {
            return error(
                node,
                "Scatter on Surface gives one array for the whole primitive: set the Execution Ports to Object",
            );
        }
        if !matches!(
            self.geo.topology,
            xms_geo::Topology::Mesh { .. } | xms_geo::Topology::Curves { .. }
        ) {
            return error(
                node,
                "Scatter on Surface scatters on polygons or curves; this primitive has neither",
            );
        }
        let count = self.input(node, 0, Some(Ty::Int))?;
        if count.ty != Ty::Int || !count.uniform || count.array {
            return error(node, "The count is one int for the whole primitive");
        }
        let weight = match weight.trim() {
            "" => None,
            name => {
                let found = [Context::Face, Context::Point]
                    .into_iter()
                    .find_map(|c| find_in(self.geo, c, name).map(|f| (c, f)));
                match found {
                    Some((c, f)) if matches!(f.ty, Some(Ty::Float | Ty::Int)) => {
                        Some(self.location_read(c, name, f.derived))
                    }
                    Some(_) => return error(node, format!("'{name}' is not a number per face or per point")),
                    None => {
                        return error(
                            node,
                            format!("No per-face or per-point attribute '{name}' to weight by"),
                        )
                    }
                }
            }
        };
        let mut v = self.emit(true, Ty::Sample, |dst| Ins::Scatter {
            dst,
            seed,
            count: count.reg,
            weight,
        });
        v.array = true;
        Ok(v)
    }

    fn at_location(&mut self, node: usize, name: &str, context: Option<Context>) -> Result<Val, CompileError> {
        if name.trim().is_empty() {
            return error(node, "Get Data needs the name of the attribute it reads");
        }
        let (loc, _) = self.samples_in(node, "Get Data")?;
        let contexts = sample_contexts(context);
        // What every sample has: its weights on the corners it is made from.
        match name.trim() {
            BARY => {
                let mut v = self.emit(loc.uniform, Ty::Vec3, |dst| Ins::Bary {
                    dst,
                    loc: loc.reg,
                    surface: loc.surface,
                    list: false,
                });
                v.array = loc.array;
                return Ok(v);
            }
            TRI_P => {
                return error(
                    node,
                    "intrinsic:triP is the points a place is made from, a list: read it with Get Array Data",
                )
            }
            _ => {}
        }
        // Samples of reference meshes: read mesh by mesh, in the graph's space.
        if let Some(s) = loc.surface {
            let (read, ty) = self.sampled_read(node, name.trim(), Some(s), &contexts)?;
            let mut v = self.emit(loc.uniform, ty, |dst| Ins::AtSurface {
                dst,
                read,
                loc: loc.reg,
                surface: Some(s),
            });
            v.array = loc.array;
            return Ok(v);
        }
        // Per point first, then per corner, per face, the object's.
        let found = contexts
            .iter()
            .find_map(|&c| find_in(self.geo, c, name).map(|f| (c, f)));
        let Some((ctx, found)) = found else {
            return error(node, format!("No attribute '{name}'"));
        };
        let Some(ty) = found.ty.filter(|t| *t != Ty::Sample) else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        let read = self.location_read(ctx, name, found.derived);
        let mut v = self.emit(loc.uniform, ty, |dst| Ins::AtLocation {
            dst,
            read,
            loc: loc.reg,
        });
        v.array = loc.array;
        Ok(v)
    }

    /// A Geometry input (input `i`): Get Reference's paths, a surface of the
    /// plan's; `None` when it is not wired.
    fn geometry_input(&mut self, node: usize, i: usize) -> Result<Option<usize>, CompileError> {
        let graph = self.graph;
        match graph.nodes[node].inputs.get(i) {
            Some(Input::Wire { node: from, output }) => {
                let paths = self.wired(*from, *output)?;
                if paths.ty != Ty::Token || !paths.uniform {
                    return error(
                        node,
                        "The Geometry is the paths of prims on a reference input: wire Get Reference",
                    );
                }
                Ok(Some(self.surface(paths.reg)))
            }
            _ => Ok(None),
        }
    }

    /// Where `name` is on the reference prims, in the first of `contexts` one
    /// has it: the context, what was found and how many elements that prim has
    /// there.
    fn on_refs(&self, name: &str, contexts: &[Context]) -> Option<(Context, Found, usize)> {
        self.refs.iter().flat_map(|r| &r.meshes).find_map(|m| {
            let g = m.geo.get();
            contexts
                .iter()
                .find_map(|&c| find_in(g, c, name).map(|f| (c, f, g.count(c))))
        })
    }

    /// Get Data with a Geometry: the attribute read from that prim, element by
    /// element, as the graph's own would be (across contexts too).
    fn get_data_from(
        &mut self,
        node: usize,
        name: &str,
        from: Option<Context>,
        resample: Resample,
    ) -> Result<Val, CompileError> {
        let Some(s) = self.geometry_input(node, 0)? else {
            return error(node, "Get Data reads from a Geometry wired in");
        };
        let (name, context) = (name.trim(), self.plan.context);
        if name.is_empty() {
            return error(node, "Get Data needs the name of the attribute it reads");
        }
        let contexts = match from {
            Some(c) => vec![c],
            None => vec![context, Context::Object],
        };
        let Some((c, found, count)) = self.on_refs(name, &contexts) else {
            return error(node, format!("No attribute '{name}' on the Geometry's prims"));
        };
        let Some(ty) = found.ty else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        if c != Context::Object && count != self.geo.count(c) {
            return error(node, format!("The Geometry has {count} elements per {c:?}, this geometry {}: reading element by element takes the same topology", self.geo.count(c)));
        }
        let uniform = c == Context::Object;
        let resample = if c == context || uniform {
            Resample::Average
        } else {
            resample
        };
        let key = format!("from{s}:{c:?}/{name}/{resample:?}");
        let read = match self.reads.get(&key) {
            Some(&r) => r,
            None => {
                self.plan.reads.push(Read {
                    name: name.to_string(),
                    context: c,
                    resample,
                    derived: found.derived,
                    at_location: false,
                    sampled: None,
                    from: Some(s),
                });
                self.reads.insert(key, self.plan.reads.len() - 1);
                self.plan.reads.len() - 1
            }
        };
        Ok(self.emit(uniform, ty, |dst| Ins::Load { dst, read }))
    }

    /// Get Array Data with a Geometry: lists read from that prim, element by
    /// element, as Get Array Data reads the graph's own.
    fn get_array_data_from(&mut self, node: usize, name: &str, from: Option<Context>) -> Result<Val, CompileError> {
        let Some(s) = self.geometry_input(node, 0)? else {
            return error(node, "Get Array Data reads from a Geometry wired in");
        };
        let context = self.plan.context;
        let (name, from) = gathered(name.trim(), from);
        if name.is_empty() {
            return error(node, "Get Array Data needs the name of the attribute it reads");
        }
        let contexts = match from {
            Some(c) => vec![c],
            None => vec![Context::Point, Context::Corner, Context::Face, Context::Object],
        };
        let Some((c, found, count)) = self.on_refs(name, &contexts) else {
            return error(node, format!("No attribute '{name}' on the Geometry's prims"));
        };
        let Some(ty) = found.ty else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        if c != Context::Object && count != self.geo.count(c) {
            return error(node, format!("The Geometry has {count} elements per {c:?}, this geometry {}: reading element by element takes the same topology", self.geo.count(c)));
        }
        let key = format!("listfrom{s}:{c:?}/{name}");
        let read = match self.reads.get(&key) {
            Some(&r) => r,
            None => {
                self.plan.reads.push(Read {
                    name: name.to_string(),
                    context: c,
                    resample: Resample::Average,
                    derived: found.derived,
                    at_location: false,
                    sampled: None,
                    from: Some(s),
                });
                self.reads.insert(key, self.plan.reads.len() - 1);
                self.plan.reads.len() - 1
            }
        };
        let flat = context == Context::Object;
        let mut v = self.emit(flat, ty, |dst| Ins::LoadList { dst, read, flat });
        v.array = true;
        if !flat {
            v.of = Some(ListOf::Touch(c));
        }
        Ok(v)
    }

    /// A read of `name` at samples of a surface (`None`: the graph's own), in
    /// the first of `contexts` it is in (on the first mesh that has it, for a
    /// reference surface): the read and its type.
    fn sampled_read(
        &mut self,
        node: usize,
        name: &str,
        surface: Option<usize>,
        contexts: &[Context],
    ) -> Result<(usize, Ty), CompileError> {
        let found = match surface {
            None => contexts
                .iter()
                .find_map(|&c| find_in(self.geo, c, name).map(|f| (c, f))),
            Some(_) => self.refs.iter().flat_map(|r| &r.meshes).find_map(|m| {
                let g = m.geo.get();
                contexts.iter().find_map(|&c| find_in(g, c, name).map(|f| (c, f)))
            }),
        };
        let Some((ctx, found)) = found else {
            let on = if surface.is_some() {
                " on the reference meshes"
            } else {
                ""
            };
            return error(node, format!("No attribute '{name}'{on}"));
        };
        let Some(ty) = found.ty.filter(|t| *t != Ty::Sample) else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        let key = format!("@{surface:?}:{ctx:?}/{name}");
        let read = match self.reads.get(&key) {
            Some(&r) => r,
            None => {
                self.plan.reads.push(Read {
                    name: name.to_string(),
                    context: ctx,
                    resample: Resample::Average,
                    derived: found.derived,
                    at_location: true,
                    sampled: Some(surface),
                    from: None,
                });
                self.reads.insert(key, self.plan.reads.len() - 1);
                self.plan.reads.len() - 1
            }
        };
        Ok((read, ty))
    }

    /// Closest Point on Surface: the places on the reference meshes (input 0,
    /// their paths) nearest each origin (input 1), within the radius (input 2;
    /// 0, anywhere): their Polygons (its value), how far each is and their
    /// parametric coordinates (kept in `outs`).
    /// Get Bounds: the box around a reference's prims, in the graph's space,
    /// one value: its low corner the value, its high one kept in `outs`.
    fn bounds(&mut self, node: usize) -> Result<Val, CompileError> {
        let paths = self.input(node, 0, None)?;
        if paths.ty != Ty::Token || !paths.uniform {
            return error(
                node,
                "The Geometry is the paths of prims on a reference input: wire Get Reference",
            );
        }
        let surface = self.surface(paths.reg);
        let max = self.alloc(true, Ty::Vec3);
        let min = self.emit(true, Ty::Vec3, |min| Ins::Bounds { min, max, surface });
        let high = Val { reg: max, ..min };
        self.outs.insert((node, BOUNDS_MIN), min);
        self.outs.insert((node, BOUNDS_MAX), high);
        Ok(min)
    }

    fn closest(&mut self, node: usize) -> Result<Val, CompileError> {
        let paths = self.input(node, 0, None)?;
        if paths.ty != Ty::Token || !paths.uniform {
            return error(
                node,
                "The Geometry is the paths of meshes on a reference input: wire Get Reference",
            );
        }
        let origin = self.input(node, 1, Some(Ty::Vec3))?;
        if origin.ty != Ty::Vec3 || origin.is_list() {
            return error(
                node,
                "The Origin is a 3D vector: one per element (P), or an array in an Object graph",
            );
        }
        let mut radius = self.input(node, 2, Some(Ty::Float))?;
        if radius.ty == Ty::Int {
            let src = radius.reg;
            radius = self.emit(radius.uniform, Ty::Float, |dst| Ins::ToFloat { dst, src });
        }
        if radius.ty != Ty::Float || radius.array {
            return error(
                node,
                "The Radius is one number, for all or per element; 0 searches without a limit",
            );
        }
        let uniform = origin.uniform && radius.uniform;
        if origin.array && !uniform {
            return error(node, "An array of origins takes one radius for all");
        }
        let surface = self.surface(paths.reg);
        let (o, r) = if uniform {
            (origin.reg, radius.reg)
        } else {
            (self.varying(origin), self.varying(radius))
        };
        let dist = self.alloc(uniform, Ty::Float);
        let mut v = self.emit(uniform, Ty::Sample, |dst| Ins::Closest {
            dst,
            dist,
            surface,
            origin: o,
            radius: r,
        });
        v.array = origin.array;
        v.surface = Some(surface);
        self.outs.insert(
            (node, CLOSEST_DISTANCE),
            Val {
                reg: dist,
                uniform,
                ty: Ty::Float,
                array: origin.array,
                of: None,
                surface: None,
            },
        );
        let (prim, uv) = self.prim_uv(v);
        self.outs.insert((node, CLOSEST_PARAM_UVS), uv);
        Ok(prim)
    }

    /// Near Points: the points nearest each origin (input 1), of the
    /// reference prims (input 0, their paths) or, unwired, of the graph's own
    /// geometry; up to the count (input 3; 0, every one within the radius),
    /// within the radius (input 2; 0, anywhere), nearest first. Their numbers
    /// (its value) and how far each is (kept in `outs`), a list per element;
    /// one origin in all, an array.
    fn near_points(&mut self, node: usize) -> Result<Val, CompileError> {
        let points = match self.graph.nodes[node].inputs.first() {
            Some(Input::Wire { .. }) => {
                let paths = self.input(node, 0, None)?;
                if paths.ty != Ty::Token || !paths.uniform {
                    return error(
                        node,
                        "The Geometry is the paths of prims on a reference input: wire Get Reference, or leave it for the graph's own points",
                    );
                }
                Some(paths.reg)
            }
            _ => None,
        };
        let origin = self.input(node, 1, Some(Ty::Vec3))?;
        if origin.ty != Ty::Vec3 || origin.array {
            return error(
                node,
                "The Origin is a 3D vector, one per element (P) or one for all: an array of them would give a list each, not yet",
            );
        }
        let mut radius = self.input(node, 2, Some(Ty::Float))?;
        if radius.ty == Ty::Int {
            let src = radius.reg;
            radius = self.emit(radius.uniform, Ty::Float, |dst| Ins::ToFloat { dst, src });
        }
        if radius.ty != Ty::Float || radius.array {
            return error(
                node,
                "The Radius is one number, for all or per element; 0 searches without a limit",
            );
        }
        let count = self.input(node, 3, Some(Ty::Int))?;
        if count.ty != Ty::Int || count.array {
            return error(
                node,
                "The Count is an integer, for all or per element; 0 finds every point within the Radius",
            );
        }
        let points = points.map(|reg| self.surface(reg));
        let flat = origin.uniform && radius.uniform && count.uniform;
        let (o, r, c) = if flat {
            (origin.reg, radius.reg, count.reg)
        } else {
            (self.varying(origin), self.varying(radius), self.varying(count))
        };
        let dist = self.alloc(flat, Ty::Float);
        let mut v = self.emit(flat, Ty::Int, |dst| Ins::NearPoints {
            dst,
            dist,
            points,
            origin: o,
            radius: r,
            count: c,
            flat,
        });
        v.array = true;
        if !flat {
            v.of = Some(ListOf::Near(node));
        }
        self.outs.insert(
            (node, NEAR_DISTANCES),
            Val {
                reg: dist,
                ty: Ty::Float,
                ..v
            },
        );
        Ok(v)
    }

    /// Get Data at an Index: attribute `name` at the elements numbered by
    /// input 0 (an int, or a list per element: Near Points' Points), of the
    /// prims input 1 names (Get Reference's paths, numbered across them in
    /// order) or, without it, of the graph's own; in `from`'s context (None:
    /// where the attribute is, points first). A value per number, a list where
    /// they are.
    fn get_data_at_index(&mut self, node: usize, name: &str, from: Option<Context>) -> Result<Val, CompileError> {
        let name = name.trim();
        if name.is_empty() {
            return error(node, "Get Data needs the name of the attribute it reads");
        }
        let contexts = match from {
            Some(c) => vec![c],
            None => vec![Context::Point, Context::Face, Context::Corner, Context::Object],
        };
        let surface = self.geometry_input(node, 1)?;
        let found = match surface {
            Some(_) => self.on_refs(name, &contexts).map(|(c, f, _)| (c, f)),
            None => contexts
                .iter()
                .find_map(|&c| find_in(self.geo, c, name).map(|f| (c, f))),
        };
        let Some((context, found)) = found else {
            return error(node, format!("No attribute '{name}' to read at an Index"));
        };
        let Some(ty) = found.ty else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        if self.stored_size(surface, context, name) > 1 {
            return error(
                node,
                format!("'{name}' holds a list per element: read it with Get Array Data"),
            );
        }
        let at = self.input(node, 0, Some(Ty::Int))?;
        if at.ty != Ty::Int {
            return error(
                node,
                "The Index is element numbers: an int, or a list per element (Near Points' Points); a Polygon with a Param UV reads at a place",
            );
        }
        self.plan.reads.push(Read {
            name: name.to_string(),
            context,
            resample: Resample::Average,
            derived: found.derived,
            at_location: false,
            sampled: None,
            from: surface,
        });
        let read = self.plan.reads.len() - 1;
        let mut v = self.emit(at.uniform, ty, |dst| Ins::LoadAtIndex {
            dst,
            read,
            surface,
            at: at.reg,
        });
        v.array = at.array;
        v.of = at.of;
        Ok(v)
    }

    /// How many items attribute `name` of `context` holds per element: its
    /// `element_size` on the graph's own geometry (`surface` `None`) or the
    /// first reference prim that has it; 1 when it is not a list.
    fn stored_size(&self, surface: Option<usize>, context: Context, name: &str) -> usize {
        let size = |g: &Geo| g.attr(context, column_in(g, context, name)).map(|a| a.element_size);
        match surface {
            None => size(self.geo),
            Some(_) => self.refs.iter().flat_map(|r| &r.meshes).find_map(|m| size(m.geo.get())),
        }
        .unwrap_or(1)
    }

    /// Get Array Data at an Index: at the element input 0 numbers (an int per
    /// element, or one), of the prims input 1 names (numbered across them in
    /// order) or, without it, of the graph's own; `name` in `from`'s context
    /// (None: where it is, points first) as a list: a stored list's items,
    /// or the one value of another attribute.
    fn array_at_index(&mut self, node: usize, name: &str, from: Option<Context>) -> Result<Val, CompileError> {
        let name = name.trim();
        if name.is_empty() {
            return error(node, "Get Array Data needs the name of the attribute it reads");
        }
        let contexts = match from {
            Some(c) => vec![c],
            None => vec![Context::Point, Context::Face, Context::Corner, Context::Object],
        };
        let surface = self.geometry_input(node, 1)?;
        let found = match surface {
            Some(_) => self.on_refs(name, &contexts).map(|(c, f, _)| (c, f)),
            None => contexts
                .iter()
                .find_map(|&c| find_in(self.geo, c, name).map(|f| (c, f))),
        };
        let Some((context, found)) = found else {
            return error(node, format!("No attribute '{name}' to read at an Index"));
        };
        let Some(ty) = found.ty else {
            return error(node, format!("'{name}' is of a type ICE does not read yet (tokens)"));
        };
        let at = self.input(node, 0, Some(Ty::Int))?;
        if at.ty != Ty::Int || at.array {
            return error(
                node,
                "Get Array Data reads at one Index per element (an int): a list of them would give a list each, not yet",
            );
        }
        let size = self.stored_size(surface, context, name);
        self.plan.reads.push(Read {
            name: name.to_string(),
            context,
            resample: Resample::Average,
            derived: found.derived,
            at_location: false,
            sampled: None,
            from: surface,
        });
        let read = self.plan.reads.len() - 1;
        let flat = at.uniform;
        let mut v = self.emit(flat, ty, |dst| Ins::ListAtIndex {
            dst,
            read,
            surface,
            at: at.reg,
            size,
        });
        v.array = true;
        if !flat {
            v.of = Some(ListOf::Fixed(size));
        }
        Ok(v)
    }

    /// Get Array Data at Samples: at each sample, the values of the face it is
    /// on, kept as a list: its points' positions (P), their numbers
    /// (ptIndices), its corners' UVs. One sample per element gives a list per
    /// element; one sample in all, an array.
    fn array_at(&mut self, node: usize, name: &str, context: Option<Context>) -> Result<Val, CompileError> {
        let (loc, prims) = self.samples_in(node, "Get Array Data")?;
        if loc.array {
            return error(node, "Get Array Data reads at one Polygon per element (Closest Point's, per point): an array of them would give a list each, not yet");
        }
        // What every sample has: the points of the corners it is made from, in
        // the graph's space, and its weights on them, item by item.
        if matches!(name.trim(), TRI_P | BARY) {
            let (flat, surface) = (loc.uniform, loc.surface);
            let mut v = if name.trim() == BARY {
                self.emit(flat, Ty::Float, |dst| Ins::Bary {
                    dst,
                    loc: loc.reg,
                    surface,
                    list: true,
                })
            } else {
                self.emit(flat, Ty::Vec3, |dst| Ins::TriP {
                    dst,
                    loc: loc.reg,
                    surface,
                    flat,
                })
            };
            v.array = true;
            if !flat {
                v.of = Some(ListOf::Tri(prims));
            }
            return Ok(v);
        }
        let (name, contexts) = match gathered(name.trim(), context) {
            ("", _) => return error(node, "Get Array Data needs the name of the attribute it reads"),
            (n, c) => (n, sample_contexts(c)),
        };
        let (read, ty) = self.sampled_read(node, name, loc.surface, &contexts)?;
        let flat = loc.uniform;
        let surface = loc.surface;
        let mut v = self.emit(flat, ty, |dst| Ins::ListAt {
            dst,
            read,
            loc: loc.reg,
            surface,
            flat,
        });
        v.array = true;
        if !flat {
            v.of = Some(ListOf::Face(prims));
        }
        Ok(v)
    }

    fn array(&mut self, node: usize, op: ArrayOp) -> Result<Val, CompileError> {
        let a = self.input(node, 0, None)?;
        if !a.array {
            return error(
                node,
                format!("{op:?} takes an array (Get Array Data, Random with a count)"),
            );
        }
        let Some(ty) = array_ty(op, a.ty) else {
            return error(node, format!("{op:?} does not take an array of {:?}", a.ty));
        };
        let b = if op.arity() > 1 {
            self.input(node, 1, Some(Ty::Int))?
        } else {
            a
        };
        // A list per element: one result per element, its index one for all
        // or one per element.
        if a.is_list() {
            if op == ArrayOp::Element && (b.ty != Ty::Int || b.array) {
                return error(node, "The element's index is an int, one for all or one per element");
            }
            let b = if op == ArrayOp::Element { self.varying(b) } else { a.reg };
            let mut v = self.emit(false, ty, |dst| Ins::Array {
                op,
                dst,
                args: [a.reg, b],
            });
            v.surface = a.surface;
            return Ok(v);
        }
        if op == ArrayOp::Element && (b.ty != Ty::Int || !b.uniform || b.array) {
            return error(node, "The element's index is one int");
        }
        // A sample picked out stays on its surface.
        let mut v = self.emit(true, ty, |dst| Ins::Array {
            op,
            dst,
            args: [a.reg, b.reg],
        });
        v.surface = a.surface;
        Ok(v)
    }

    /// Random Orientation: a rotation per element, or arrays of them (as long
    /// as its normals, or its count).
    fn random_orientation(&mut self, node: usize, seed: u32) -> Result<Val, CompileError> {
        let normals = self.input(node, 0, Some(Ty::Vec3))?;
        let turn = self.input(node, 1, Some(Ty::Vec3))?;
        if normals.ty != Ty::Vec3 {
            return error(node, "The normals are 3D vectors (N, Scatter's normals)");
        }
        if turn.ty != Ty::Vec3 || turn.array {
            return error(node, "The random rotation is a 3D vector of degrees");
        }
        let count = self.count_input(node, 2)?;
        let key = self.seed_input(node, 3)?;
        let array_of = normals.array.then_some(normals);
        self.drawn(
            node,
            Ty::Quat,
            [Some(normals), Some(turn)],
            count,
            key,
            array_of,
            |dst, args, array, key| Ins::RandomOrient {
                dst,
                seed,
                args,
                array,
                key,
            },
        )
    }

    /// Ramp: its In (a float; an int as one) through the ramp's keys. One
    /// value, per element, or an array element by element.
    fn ramp(&mut self, node: usize, op: &crate::ramp::RampOp) -> Result<Val, CompileError> {
        let mut v = self.input(node, 0, Some(Ty::Float))?;
        if v.ty == Ty::Int {
            let (src, array) = (v.reg, v.array);
            v = self.emit(v.uniform, Ty::Float, |dst| Ins::ToFloat { dst, src });
            v.array = array;
        }
        if v.ty != Ty::Float {
            return error(node, format!("A ramp takes a float, not a {}", v.ty.name()));
        }
        if v.is_list() {
            return error(
                node,
                "A ramp works on values and the graph's arrays, not on lists per element yet",
            );
        }
        let (uniform, array) = (v.uniform, v.array);
        let src = if uniform { v.reg } else { self.varying(v) };
        let ramp = std::sync::Arc::new(op.clone());
        let mut out = self.emit(uniform, op.output(), |dst| Ins::Ramp { ramp, dst, src });
        out.array = array;
        Ok(out)
    }

    /// Compose: a vector from its parts, each taken as its type (an int as a
    /// number). One value, per element, or arrays element by element.
    fn compose(&mut self, node: usize, op: Compose) -> Result<Val, CompileError> {
        let mut vals: Vec<Val> = vec![];
        for (i, &(name, ty)) in op.inputs().iter().enumerate() {
            let mut v = self.input(node, i, Some(ty))?;
            if v.ty == Ty::Int && ty == Ty::Float {
                let (src, array) = (v.reg, v.array);
                v = self.emit(v.uniform, Ty::Float, |dst| Ins::ToFloat { dst, src });
                v.array = array;
            }
            if v.ty != ty {
                return error(node, format!("{name} is a {}, not a {}", ty.name(), v.ty.name()));
            }
            if v.is_list() {
                return error(
                    node,
                    "Compose works on values and the graph's arrays, not on lists per element yet",
                );
            }
            vals.push(v);
        }
        let uniform = vals.iter().all(|v| v.uniform);
        let array = vals.iter().any(|v| v.array);
        if array && !uniform {
            return error(node, "An array meets per-element values: arrays work in the graph's one-value part (an Object graph) for now");
        }
        let mut args = [0usize; 4];
        for (i, v) in vals.iter().enumerate() {
            args[i] = if uniform { v.reg } else { self.varying(*v) };
        }
        let mut out = self.emit(uniform, op.output(), |dst| Ins::Compose { op, dst, args });
        out.array = array;
        Ok(out)
    }

    /// Decompose: a vector taken apart, one register per part, all made by one
    /// instruction; output 0 given back, every output kept in `outs`.
    fn decompose(&mut self, node: usize, op: Decompose) -> Result<Val, CompileError> {
        let v = self.input(node, 0, Some(op.input()))?;
        if v.ty != op.input() {
            return error(
                node,
                format!("Decompose takes a {} here, not a {}", op.input().name(), v.ty.name()),
            );
        }
        if v.is_list() {
            return error(
                node,
                "Decompose works on values and the graph's arrays, not on lists per element yet",
            );
        }
        let p = if v.uniform {
            &mut self.plan.uniform
        } else {
            &mut self.plan.batch
        };
        let mut dsts = [0usize; 4];
        for (k, (_, ty)) in op.outputs().iter().enumerate() {
            dsts[k] = p.regs.len();
            p.regs.push(*ty);
        }
        p.code.push(Ins::Decompose { op, dsts, src: v.reg });
        for (k, (_, ty)) in op.outputs().iter().enumerate() {
            self.outs.insert(
                (node, k),
                Val {
                    reg: dsts[k],
                    uniform: v.uniform,
                    ty: *ty,
                    array: v.array,
                    of: None,
                    surface: None,
                },
            );
        }
        Ok(self.outs[&(node, 0)])
    }

    /// Concatenate Arrays: its wired inputs one after the other, arrays or
    /// single values, all of one type.
    fn concat(&mut self, node: usize) -> Result<Val, CompileError> {
        let graph = self.graph;
        let mut parts: Vec<Val> = vec![];
        for input in &graph.nodes[node].inputs {
            if let Input::Wire { node: from, output } = input {
                parts.push(self.wired(*from, *output)?);
            }
        }
        let Some(first) = parts.first().copied() else {
            return error(node, "Concatenate Arrays joins what is wired into it: nothing is");
        };
        if let Some(other) = parts.iter().find(|v| v.ty != first.ty) {
            return error(
                node,
                format!(
                    "Concatenate Arrays joins arrays of one type: {} and {}",
                    first.ty.name(),
                    other.ty.name()
                ),
            );
        }
        if parts.iter().any(|v| !v.uniform) {
            return error(node, "Concatenate Arrays joins arrays, in the graph's one-value part (an Object graph): per-element values are not arrays");
        }
        // Samples join samples of the same surface.
        if parts.iter().any(|v| v.surface != first.surface) {
            return error(
                node,
                "Concatenate Arrays joins samples of one surface: these are of two",
            );
        }
        let srcs: Vec<usize> = parts.iter().map(|v| v.reg).collect();
        let mut v = self.emit(true, first.ty, |dst| Ins::Concat { dst, srcs });
        v.array = true;
        v.surface = first.surface;
        Ok(v)
    }

    /// An Instancer, run from the root: its inputs worked out in the uniform
    /// program, the instances made from them once it has run.
    fn instancer(&mut self, node: usize, path: &str, seed: u32) -> Result<(), CompileError> {
        if self.plan.context != Context::Object {
            return error(
                node,
                "The Instancer makes one point instancer for the whole primitive: set the Execution Ports to Object",
            );
        }
        let path = path.trim();
        if path.is_empty() || path.ends_with('/') || path.contains("//") {
            return error(node, "The Instancer needs a Primitive Location: where the instancer is made (a name alone: beside the primitive)");
        }
        let positions = self.input(node, 0, None)?;
        if positions.ty != Ty::Vec3 || !positions.array {
            return error(
                node,
                "The Instancer's positions are an array of 3D vectors (Scatter on Surface's Positions)",
            );
        }
        let protos = self.input(node, 1, None)?;
        if protos.ty != Ty::Token || !protos.array {
            return error(node, "The Instancer's prototypes are paths (Get Reference)");
        }
        let index = self.input(node, 2, Some(Ty::Int))?;
        let orient = self.input(node, 3, Some(Ty::Quat))?;
        let scale = self.input(node, 4, None)?;
        // An int scale is a number.
        let scale = if scale.ty == Ty::Int {
            let (src, array) = (scale.reg, scale.array);
            let mut v = self.emit(true, Ty::Float, |dst| Ins::ToFloat { dst, src });
            v.array = array;
            v
        } else {
            scale
        };
        for (v, ok, what) in [
            (index, index.ty == Ty::Int, "proto indices are ints"),
            (orient, orient.ty == Ty::Quat, "orientations are rotations"),
            (
                scale,
                matches!(scale.ty, Ty::Float | Ty::Vec3),
                "scales are numbers or 3D vectors",
            ),
        ] {
            if !ok || !v.uniform {
                return error(node, format!("The Instancer's {what}, one for all or an array"));
            }
        }
        self.plan.instancers.push(InstancerPlan {
            path: path.to_string(),
            seed,
            positions: positions.reg,
            protos: protos.reg,
            protos_input: self.from_input.get(&protos.reg).copied(),
            index: index.reg,
            orient: orient.reg,
            scale: scale.reg,
        });
        Ok(())
    }

    /// An Add Points node, run from the root: its positions and widths worked
    /// out in the uniform program, the points made from them once it has run.
    fn add_points(&mut self, node: usize, path: &str) -> Result<(), CompileError> {
        if self.plan.context != Context::Object {
            return error(
                node,
                "Add Points adds one points primitive for the whole primitive: set the Execution Ports to Object",
            );
        }
        let path = path.trim();
        if path.is_empty() || path.ends_with('/') || path.contains("//") {
            return error(
                node,
                "Add Points needs a Primitive Location: where the points are added (a name alone: beside the primitive)",
            );
        }
        let positions = self.input(node, 0, None)?;
        if positions.ty != Ty::Vec3 || !positions.array {
            return error(
                node,
                "Add Points' positions are an array of 3D vectors (Scatter on Surface's Positions)",
            );
        }
        let widths = self.input(node, 1, Some(Ty::Float))?;
        let widths = if widths.ty == Ty::Int {
            let (src, array) = (widths.reg, widths.array);
            let mut v = self.emit(true, Ty::Float, |dst| Ins::ToFloat { dst, src });
            v.array = array;
            v
        } else {
            widths
        };
        if widths.ty != Ty::Float || !widths.uniform {
            return error(node, "Add Points' widths are numbers, one for all or an array");
        }
        // Positions straight from a Scatter on Surface: the primitive's own
        // attributes come along, read at its places (blended, or an int's or
        // a bool's nearest), the first of a name met by point, corner, face,
        // then object.
        let mut carried = vec![];
        let scatter = match self.graph.nodes[node].inputs.first() {
            Some(Input::Wire { node: s, .. }) if matches!(self.graph.nodes[*s].op, Op::Scatter { .. }) => Some(*s),
            _ => None,
        };
        if let Some(s) = scatter {
            let samples = self.value(s)?;
            let geo = self.geo;
            let mut names: Vec<(Context, String, xms_geo::Role, Ty)> = vec![];
            for ctx in [Context::Point, Context::Corner, Context::Face, Context::Object] {
                for (name, attr) in geo.attrs(ctx) {
                    let ty = column_ty(&attr.column);
                    let carries = matches!(
                        ty,
                        Some(Ty::Float | Ty::Vec2 | Ty::Vec3 | Ty::Vec4 | Ty::Quat | Ty::Int | Ty::Bool | Ty::Mat4)
                    );
                    if name == xms_geo::POINTS || attr.is_list() || !carries || names.iter().any(|n| n.1 == name) {
                        continue;
                    }
                    names.push((ctx, name.to_string(), attr.role, ty.unwrap()));
                }
            }
            let curves = matches!(geo.topology, xms_geo::Topology::Curves { .. });
            let mut reads: Vec<(String, xms_geo::Role, Ty, usize)> = names
                .into_iter()
                .map(|(ctx, name, role, ty)| {
                    let read = self.location_read(ctx, &name, false);
                    (name, role, ty, read)
                })
                .collect();
            for (name, role, ty, read) in std::mem::take(&mut reads) {
                let v = self.emit(true, ty, |dst| Ins::AtLocation {
                    dst,
                    read,
                    loc: samples.reg,
                });
                carried.push((name, role, v.reg));
            }
            // Scattered on curves: how far along its curve each landed, as
            // curveu (unless the curves store one): a place's U there is its
            // curveu.
            if curves && !carried.iter().any(|c| c.0 == "curveu") {
                let (_, uv) = self.prim_uv(samples);
                let p = &mut self.plan.uniform;
                let (u, v) = (p.regs.len(), p.regs.len() + 1);
                p.regs.extend([Ty::Float, Ty::Float]);
                p.code.push(Ins::Decompose {
                    op: Decompose::Vec2,
                    dsts: [u, v, 0, 0],
                    src: uv.reg,
                });
                carried.push(("curveu".into(), xms_geo::Role::None, u));
            }
        }
        self.plan.points.push(PointsPlan {
            path: path.to_string(),
            positions: positions.reg,
            widths: widths.reg,
            carried,
        });
        Ok(())
    }

    /// A Set Data node, run from the root.
    fn set_data(&mut self, node: usize) -> Result<(), CompileError> {
        if !self.set.insert(node) {
            return Ok(());
        }
        if let Op::AddPoints { path } = &self.graph.nodes[node].op {
            let path = path.clone();
            return self.add_points(node, &path);
        }
        if let Op::Instancer { path, seed } = &self.graph.nodes[node].op {
            let (path, seed) = (path.clone(), *seed);
            return self.instancer(node, &path, seed);
        }
        let (graph, geo) = (self.graph, self.geo);
        let n = &graph.nodes[node];
        let Op::SetData {
            name,
            context: to,
            resample,
        } = &n.op
        else {
            return error(node, "Only Execute outputs go into the root");
        };
        let context = to.unwrap_or(self.plan.context);
        // Into its own context, one value each: nothing to make one.
        let resample = if context == self.plan.context {
            Resample::Average
        } else {
            *resample
        };
        let own = context == self.plan.context;
        if name.trim().is_empty() {
            return error(node, "Set Data needs the name of the attribute it sets");
        }
        if intrinsics::is_intrinsic(name.trim()) {
            return error(
                node,
                format!(
                    "{} is an intrinsic, made from the primitive: it is read, not set",
                    name.trim()
                ),
            );
        }
        if column_name(name) == POINTS && context != Context::Point {
            return error(
                node,
                format!("The points are per Point; this writes them per {context:?}"),
            );
        }
        let column = column_in(geo, context, name).to_string();
        let mut v = match n.inputs.first() {
            Some(Input::Wire { node: from, output }) => self.wired(*from, *output)?,
            Some(Input::Value(value)) => self.constant(*value),
            None => return error(node, "Set Data takes a value"),
        };
        // A list per element is written as a list attribute, in the graph's
        // own context; the graph's one array (an Object graph's) is not.
        if v.array && !v.is_list() {
            return error(
                node,
                "An array is not written as an attribute (yet): it is one value of many",
            );
        }
        if v.is_list() && !own {
            return error(
                node,
                format!(
                    "A list per element is written in the graph's own context, per {:?}",
                    self.plan.context
                ),
            );
        }
        if v.ty == Ty::Sample {
            return error(
                node,
                "A surface sample is not written as an attribute: read what is there with a Get Data wired to it",
            );
        }
        if v.ty == Ty::Token {
            return error(node, "Paths are not written as attributes");
        }
        // One of the other kind (a value where this writes a list, or the
        // reverse) is replaced, whatever its type.
        let existing = geo.attr(context, &column).filter(|a| a.is_list() == v.is_list());
        if let Some(t) = existing.and_then(|a| column_ty(&a.column)) {
            if t != v.ty {
                // A float or int value takes the attribute's type, as a value would.
                match n.inputs.first() {
                    Some(Input::Value(value)) if value.convert(t).is_some() => {
                        v = self.constant(value.convert(t).unwrap())
                    }
                    _ => return error(node, format!("'{name}' is {t:?}; this sets {:?}", v.ty)),
                }
            }
        }
        let role = existing
            .map(|a| a.role)
            .unwrap_or(if column == POINTS { Role::Point } else { Role::None });
        let write = match self
            .plan
            .writes
            .iter()
            .position(|w| w.name == column && w.context == context)
        {
            Some(i) => i,
            None => {
                self.plan.writes.push(Write {
                    name: column.clone(),
                    ty: v.ty,
                    role,
                    context,
                    resample,
                    list: v.is_list(),
                });
                self.plan.writes.len() - 1
            }
        };
        // The same attribute set twice: the later value is the one kept.
        self.plan.writes[write].ty = v.ty;
        self.plan.writes[write].resample = resample;
        self.plan.writes[write].list = v.is_list();
        let src = self.varying(v);
        self.plan.batch.code.push(Ins::Store { write, src });
        // Read back by a later port in the graph's own context; written
        // into another, it is there once the graph has run.
        if own {
            self.written.insert(column, v);
        }
        Ok(())
    }
}

/// Compile `graph` for running on geometry laid out like `geo` (the same
/// attributes, of the same types). Its root is the node with `Op::Root`.
pub fn compile(graph: &Graph, geo: &Geo) -> Result<Plan, CompileError> {
    compile_with(graph, geo, &[])
}

/// `compile`, with the operator's reference inputs: what is read at their
/// meshes' samples is typed by them.
pub fn compile_with(graph: &Graph, geo: &Geo, refs: &[Reference]) -> Result<Plan, CompileError> {
    let Some(root) = graph.nodes.iter().position(|n| matches!(n.op, Op::Root { .. })) else {
        return error(0, "The graph has no root");
    };
    let Op::Root { context } = graph.nodes[root].op else {
        unreachable!()
    };
    let mut l = Lower {
        graph,
        geo,
        refs,
        plan: Plan {
            context,
            reads: vec![],
            params: vec![],
            uniform: Program::default(),
            batch: Program::default(),
            writes: vec![],
            instancers: vec![],
            points: vec![],
            surfaces: vec![],
            surface_inputs: vec![],
        },
        done: HashMap::new(),
        outs: HashMap::new(),
        visiting: HashSet::new(),
        broadcast: HashMap::new(),
        reads: HashMap::new(),
        written: HashMap::new(),
        set: HashSet::new(),
        from_input: HashMap::new(),
    };
    for input in &graph.nodes[root].inputs {
        match input {
            Input::Wire { node, .. } => l.set_data(*node)?,
            Input::Value(_) => {}
        }
    }
    // Writes are stored in the order set; a write set twice keeps its last
    // store only, so earlier stores of it are dropped.
    let mut last: HashMap<usize, usize> = HashMap::new();
    for (i, ins) in l.plan.batch.code.iter().enumerate() {
        if let Ins::Store { write, .. } = ins {
            last.insert(*write, i);
        }
    }
    let code = std::mem::take(&mut l.plan.batch.code);
    l.plan.batch.code = code
        .into_iter()
        .enumerate()
        .filter(|(i, ins)| !matches!(ins, Ins::Store { write, .. } if last.get(write) != Some(i)))
        .map(|(_, ins)| ins)
        .collect();
    Ok(l.plan)
}

/// The type of each node's output, by node, for showing on ports and wires:
/// what `compile` would give it on geometry laid out like `geo`, for every
/// node, wired into the root or not. `None` for the root, for Set Data (its
/// output is an Execute), and for what does not resolve (an attribute `geo`
/// does not have, maths on types it does not take).
pub fn output_types(graph: &Graph, geo: &Geo) -> Vec<Option<Ty>> {
    let context = graph
        .nodes
        .iter()
        .find_map(|n| match n.op {
            Op::Root { context } => Some(context),
            _ => None,
        })
        .unwrap_or(Context::Point);
    // Per node: not yet looked at (None), or its type.
    let mut memo: Vec<Option<Option<Ty>>> = vec![None; graph.nodes.len()];
    (0..graph.nodes.len())
        .map(|i| type_of(graph, geo, context, i, &mut memo, 0))
        .collect()
}

fn type_of(
    graph: &Graph,
    geo: &Geo,
    context: Context,
    node: usize,
    memo: &mut Vec<Option<Option<Ty>>>,
    depth: usize,
) -> Option<Ty> {
    if depth > 256 {
        return None;
    }
    if let Some(t) = memo.get(node).copied().flatten() {
        return t;
    }
    let n = graph.nodes.get(node)?;
    // Met again while looking: a cycle, no type.
    memo[node] = Some(None);
    let t = match &n.op {
        Op::Root { .. } | Op::SetData { .. } | Op::Instancer { .. } | Op::AddPoints { .. } => None,
        Op::Constant(v) => Some(v.ty()),
        Op::Parameter { default, .. } => Some(default.ty()),
        Op::GetData {
            name, context: from, ..
        } => {
            let at = |c: Context| find_in(geo, c, name);
            match from {
                Some(c) => at(*c),
                None => at(context).or_else(|| at(Context::Object)),
            }
            .and_then(|f| f.ty)
        }
        Op::Math(op) => {
            let wired: Vec<Option<Ty>> = n
                .inputs
                .iter()
                .map(|i| match i {
                    Input::Wire { node: from, output } => wire_ty(graph, geo, context, *from, *output, memo, depth + 1),
                    Input::Value(_) => None,
                })
                .collect();
            // As `Lower::math`: values take the type of what they meet.
            let others = || {
                wired
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !op.is_condition(*i))
                    .flat_map(|(_, t)| *t)
            };
            let met = others().find(|t| *t != Ty::Float).or(others().next());
            let tys: Option<Vec<Ty>> = n
                .inputs
                .iter()
                .enumerate()
                .map(|(i, input)| match input {
                    Input::Wire { .. } => wired[i],
                    Input::Value(v) => {
                        let own = op.is_condition(i) || (v.ty() == Ty::Float && keeps_float(*op, i));
                        Some(match met {
                            Some(t) if !own => v.convert(t).unwrap_or(*v).ty(),
                            _ => v.ty(),
                        })
                    }
                })
                .collect();
            // As `Lower::math`: an int meeting a float is a float.
            let tys = tys.map(|t| {
                if t.contains(&Ty::Float) {
                    t.into_iter()
                        .map(|x| if x == Ty::Int { Ty::Float } else { x })
                        .collect()
                } else {
                    t
                }
            });
            tys.and_then(|t: Vec<Ty>| math_ty(*op, &t))
        }
        Op::Random { .. } => {
            let wired = n.inputs.iter().take(2).find_map(|i| match i {
                Input::Wire { node: from, output } => wire_ty(graph, geo, context, *from, *output, memo, depth + 1),
                Input::Value(_) => None,
            });
            wired.or_else(|| match (n.inputs.first(), n.inputs.get(1)) {
                (Some(Input::Value(a)), Some(Input::Value(b))) if a.ty() != b.ty() => Some(Ty::Float),
                (Some(Input::Value(a)), _) => Some(a.ty()),
                _ => None,
            })
        }
        // Its positions; its other outputs by `wire_ty`.
        Op::Scatter { .. } => Some(Ty::Vec3),
        // Its Polygons; its other outputs by `wire_ty`.
        Op::ClosestPoint => Some(Ty::Int),
        // Its corners.
        Op::GetBounds => Some(Ty::Vec3),
        // Its points' numbers; their distances by `wire_ty`.
        Op::NearPoints => Some(Ty::Int),
        // Of the graph's own geometry when it has it; a reference prim's is
        // known when the graph runs.
        Op::GetDataAtIndex { name, context: from } | Op::GetArrayDataAtIndex { name, context: from } => match from {
            Some(c) => find_in(geo, *c, name.trim()),
            None => [Context::Point, Context::Face, Context::Corner, Context::Object]
                .into_iter()
                .find_map(|c| find_in(geo, c, name.trim())),
        }
        .and_then(|f| f.ty),
        // Of the graph's own geometry when it has it; a reference mesh's is
        // known when the graph runs.
        Op::GetArrayDataAt { name, .. } if name.trim() == TRI_P => Some(Ty::Vec3),
        Op::GetArrayDataAt { name, .. } if name.trim() == BARY => Some(Ty::Float),
        Op::GetDataAt { name, .. } if name.trim() == BARY => Some(Ty::Vec3),
        Op::GetArrayDataAt { name, context: from } => {
            let (name, from) = gathered(name.trim(), *from);
            sample_contexts(from)
                .into_iter()
                .find_map(|c| find_in(geo, c, name))
                .and_then(|f| f.ty)
        }
        Op::GetArrayData { name, context: from } => {
            let (name, from) = gathered(name.trim(), *from);
            from.or_else(|| context_of(geo, name))
                .and_then(|c| find_in(geo, c, name))
                .and_then(|f| f.ty)
        }
        Op::RandomOrientation { .. } => Some(Ty::Quat),
        Op::Concat => n.inputs.iter().find_map(|i| match i {
            Input::Wire { node: from, output } => wire_ty(graph, geo, context, *from, *output, memo, depth + 1),
            Input::Value(_) => None,
        }),
        Op::GetReference { .. } => Some(Ty::Token),
        Op::GetDataAt { name, context: from } => sample_contexts(*from)
            .into_iter()
            .find_map(|c| find_in(geo, c, name))
            .and_then(|f| f.ty),
        Op::Compose(c) => Some(c.output()),
        Op::Ramp(r) => Some(r.output()),
        Op::Decompose(d) => Some(d.outputs()[0].1),
        Op::Array(op) => {
            let of = match n.inputs.first() {
                Some(Input::Wire { node: from, output }) => {
                    wire_ty(graph, geo, context, *from, *output, memo, depth + 1)
                }
                _ => None,
            };
            of.and_then(|t| array_ty(*op, t))
        }
    };
    memo[node] = Some(t);
    t
}

/// The type of output `output` of a node: Scatter on Surface's positions and
/// normals are 3D vectors, its samples samples; every other node has one
/// output, `type_of`'s.
fn wire_ty(
    graph: &Graph,
    geo: &Geo,
    context: Context,
    node: usize,
    output: usize,
    memo: &mut Vec<Option<Option<Ty>>>,
    depth: usize,
) -> Option<Ty> {
    match graph.nodes.get(node).map(|n| &n.op) {
        Some(Op::Scatter { .. }) => Some(match output {
            SCATTER_POLYGONS => Ty::Int,
            SCATTER_PARAM_UVS => Ty::Vec2,
            _ => Ty::Vec3,
        }),
        Some(Op::ClosestPoint) if output == CLOSEST_DISTANCE => Some(Ty::Float),
        Some(Op::ClosestPoint) if output == CLOSEST_PARAM_UVS => Some(Ty::Vec2),
        Some(Op::NearPoints) if output == NEAR_DISTANCES => Some(Ty::Float),
        Some(Op::Decompose(d)) => d.outputs().get(output).map(|o| o.1),
        _ => type_of(graph, geo, context, node, memo, depth),
    }
}

/// Whether each node's output is an array, by node, for the editor: an array is
/// drawn and named apart from a single value. What makes one: Scatter on
/// Surface, Get Reference, Random Value with a count; what keeps one: maths on
/// an array, Get Data at Samples; Random Orientation.
pub fn output_arrays(graph: &Graph) -> Vec<bool> {
    let mut memo: Vec<Option<bool>> = vec![None; graph.nodes.len()];
    (0..graph.nodes.len())
        .map(|i| is_array(graph, i, &mut memo, 0))
        .collect()
}

fn is_array(graph: &Graph, node: usize, memo: &mut Vec<Option<bool>>, depth: usize) -> bool {
    if depth > 256 {
        return false;
    }
    if let Some(a) = memo[node] {
        return a;
    }
    // Met again while looking: a cycle, not an array.
    memo[node] = Some(false);
    let n = &graph.nodes[node];
    let a = match &n.op {
        Op::Scatter { .. }
        | Op::GetReference { .. }
        | Op::Concat
        | Op::GetArrayData { .. }
        | Op::GetArrayDataAt { .. }
        | Op::NearPoints
        | Op::GetArrayDataAtIndex { .. } => true,
        // As its numbers: a list of them, a list of values.
        Op::GetDataAtIndex { .. } => match n.inputs.first() {
            Some(Input::Wire { node: from, .. }) => is_array(graph, *from, memo, depth + 1),
            _ => false,
        },
        // As its origins: an array of them, an array of samples.
        Op::ClosestPoint => match n.inputs.get(1) {
            Some(Input::Wire { node: from, .. }) => is_array(graph, *from, memo, depth + 1),
            _ => false,
        },
        // A count, a seed per element of an array; Random Orientation's
        // normals as an array too.
        Op::Random { .. } | Op::RandomOrientation { .. } => {
            let counted = match n.inputs.get(2) {
                Some(Input::Value(Value::Int(c))) => *c > 0,
                Some(Input::Value(Value::Float(c))) => *c > 0.0,
                Some(Input::Wire { .. }) => true,
                _ => false,
            };
            let from_array = |i: usize, memo: &mut Vec<Option<bool>>| match n.inputs.get(i) {
                Some(Input::Wire { node: from, .. }) => is_array(graph, *from, memo, depth + 1),
                _ => false,
            };
            counted || from_array(3, memo) || (matches!(n.op, Op::RandomOrientation { .. }) && from_array(0, memo))
        }
        Op::Math(_) | Op::GetDataAt { .. } | Op::Compose(_) | Op::Decompose(_) | Op::Ramp(_) => {
            let mut any = false;
            for input in &n.inputs {
                if let Input::Wire { node: from, .. } = input {
                    any |= is_array(graph, *from, memo, depth + 1);
                }
            }
            any
        }
        _ => false,
    };
    memo[node] = Some(a);
    a
}
