//! A plan run over a `Geo`.
//!
//! The uniform program runs once. The elements are then cut into batches, run
//! in parallel: each thread keeps its registers (one batch long) from batch to
//! batch, reads its slice of the columns the plan reads, and writes its slice
//! of the columns the plan sets. Nothing else is read or copied: the result
//! shares every other column with the input.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use rayon::prelude::*;

use xms_geo::{Attr, Column, Context, Geo, Role, Topology};

use super::compile::{Ins, InstancerPlan, Key, Plan, PointsPlan, Program, Read, Write, NO_COUNT};
use super::graph::{ArrayOp, Compose, Decompose, Math, Resample};
use super::surface::{Mesh, Reference, Surface};
use super::types::{Loc, Ty, Value};

/// Elements per batch: long enough that each instruction's loop does real work,
/// short enough that a thread's registers stay in cache.
pub const BATCH: usize = 4096;

/// One register: a value per element of the batch; in the uniform program one
/// value, or an array's values.
#[derive(Clone)]
pub(crate) enum Reg {
    Bool(Vec<bool>),
    Int(Vec<i32>),
    Float(Vec<f32>),
    Vec2(Vec<Vec2>),
    Vec3(Vec<Vec3>),
    Vec4(Vec<Vec4>),
    Quat(Vec<Quat>),
    Mat4(Vec<Mat4>),
    Sample(Vec<Loc>),
    /// Paths: only ever an array, in the uniform program.
    Token(Vec<Arc<str>>),
    /// A list per element (Get Array Data): element `e`'s items are
    /// `items[offsets[e]..offsets[e + 1]]`.
    List(Vec<u32>, Box<Reg>),
}

impl Reg {
    fn len(&self) -> usize {
        match self {
            Reg::Bool(v) => v.len(),
            Reg::Int(v) => v.len(),
            Reg::Float(v) => v.len(),
            Reg::Vec2(v) => v.len(),
            Reg::Vec3(v) => v.len(),
            Reg::Vec4(v) => v.len(),
            Reg::Quat(v) => v.len(),
            Reg::Mat4(v) => v.len(),
            Reg::Sample(v) => v.len(),
            Reg::Token(v) => v.len(),
            Reg::List(offsets, _) => offsets.len().saturating_sub(1),
        }
    }
}

macro_rules! reg_access {
    ($name:ident, $variant:ident, $t:ty) => {
        /// The register as `$t`s, emptied, ready to be filled.
        fn $name(reg: &mut Reg) -> &mut Vec<$t> {
            if !matches!(reg, Reg::$variant(_)) {
                *reg = Reg::$variant(Vec::with_capacity(BATCH));
            }
            let Reg::$variant(v) = reg else { unreachable!() };
            v.clear();
            v
        }
    };
}
reg_access!(bools, Bool, bool);
reg_access!(ints, Int, i32);
reg_access!(floats, Float, f32);
reg_access!(vec2s, Vec2, Vec2);
reg_access!(vec3s, Vec3, Vec3);
reg_access!(vec4s, Vec4, Vec4);
reg_access!(quats, Quat, Quat);
reg_access!(mat4s, Mat4, Mat4);

/// A stored matrix (USD's `matrix4d`, f64, the axes and origin as its rows,
/// which is column-major to glam) as one to work with, and back.
fn mat_of(m: [f64; 16]) -> Mat4 {
    Mat4::from_cols_array(&m.map(|x| x as f32))
}
fn mat_out(m: Mat4) -> [f64; 16] {
    m.to_cols_array().map(|x| x as f64)
}
reg_access!(locs, Sample, Loc);
reg_access!(tokens, Token, Arc<str>);

fn registers(p: &Program) -> Vec<Reg> {
    p.regs
        .iter()
        .map(|t| match t {
            Ty::Bool => Reg::Bool(vec![]),
            Ty::Int => Reg::Int(vec![]),
            Ty::Float => Reg::Float(vec![]),
            Ty::Vec2 => Reg::Vec2(vec![]),
            Ty::Vec3 => Reg::Vec3(vec![]),
            Ty::Vec4 => Reg::Vec4(vec![]),
            Ty::Quat => Reg::Quat(vec![]),
            Ty::Mat4 => Reg::Mat4(vec![]),
            Ty::Sample => Reg::Sample(vec![]),
            Ty::Token => Reg::Token(vec![]),
        })
        .collect()
}

/// The value at element `i` (zero, or no rotation, past the end): element 0 of
/// a uniform register is its value.
fn value_at(reg: &Reg, i: usize) -> Value {
    match reg {
        Reg::Bool(v) => Value::Bool(v.get(i).copied().unwrap_or_default()),
        Reg::Int(v) => Value::Int(v.get(i).copied().unwrap_or_default()),
        Reg::Float(v) => Value::Float(v.get(i).copied().unwrap_or_default()),
        Reg::Vec2(v) => Value::Vec2(v.get(i).copied().unwrap_or_default().to_array()),
        Reg::Vec3(v) => Value::Vec3(v.get(i).copied().unwrap_or_default().to_array()),
        Reg::Vec4(v) => Value::Vec4(v.get(i).copied().unwrap_or_default().to_array()),
        Reg::Quat(v) => Value::Quat(v.get(i).copied().unwrap_or_default().to_array()),
        Reg::Mat4(v) => Value::Mat4(v.get(i).copied().unwrap_or_default().to_cols_array()),
        Reg::Sample(v) => Value::Sample(v.get(i).copied().unwrap_or_default()),
        Reg::Token(_) => unreachable!("a path is never one value: the compiler refuses"),
        Reg::List(..) => unreachable!("a list is never one value: the compiler refuses"),
    }
}

fn fill(reg: &mut Reg, value: Value, len: usize) {
    match value.ty() {
        Ty::Bool => bools(reg).resize(len, value.as_bool()),
        Ty::Int => ints(reg).resize(len, value.as_i32()),
        Ty::Float => floats(reg).resize(len, value.as_f32()),
        Ty::Vec2 => vec2s(reg).resize(len, value.as_vec2()),
        Ty::Vec3 => vec3s(reg).resize(len, value.as_vec3()),
        Ty::Vec4 => vec4s(reg).resize(len, value.as_vec4()),
        Ty::Quat => quats(reg).resize(len, value.as_quat()),
        Ty::Mat4 => mat4s(reg).resize(len, value.as_mat4()),
        Ty::Sample => locs(reg).resize(len, value.as_loc()),
        Ty::Token => unreachable!("a path is never one value: the compiler refuses"),
    }
}

/// A column the plan reads, its indices when it is indexed, and how the plan's
/// elements reach it.
struct Source<'a> {
    column: Option<&'a Column>,
    /// The attribute's Mesh Colors, a point attribute painted finer than the
    /// points: read at places from its samples.
    colors: Option<&'a xms_geo::mesh_colors::MeshColors>,
    indices: Option<&'a [u32]>,
    map: Arc<Map>,
    resample: Resample,
    /// The context the column is in.
    context: Context,
}

/// How an element of the plan's context reaches the elements of the context an
/// attribute is in.
pub(crate) enum Map {
    /// The same element (or element 0 of an Object attribute).
    Direct,
    /// One element each: a corner's point, a corner's face.
    One(Vec<u32>),
    /// Several each, `items[offsets[e]..offsets[e + 1]]`: a face's corners or
    /// points, the faces or corners around a point.
    Many { offsets: Vec<u32>, items: Vec<u32> },
}

/// Offsets of a list of counts: 0, then each running total.
fn offsets(counts: impl Iterator<Item = usize>) -> Vec<u32> {
    let mut out = vec![0u32];
    let mut total = 0u32;
    for c in counts {
        total += c as u32;
        out.push(total);
    }
    out
}

/// The corners of each face (a polygon, or a curve's control points) and the
/// point of each corner.
fn faces(geo: &Geo) -> (Vec<u32>, Vec<u32>) {
    match &geo.topology {
        Topology::Points => (vec![0], vec![]),
        Topology::Mesh { counts, indices, .. } => (offsets(counts.iter().map(|&c| c as usize)), indices.to_vec()),
        // A curve's control points are its points, in order.
        Topology::Curves { counts, .. } => {
            let off = offsets(counts.iter().map(|&c| c as usize));
            let n = *off.last().unwrap_or(&0);
            (off, (0..n).collect())
        }
    }
}

/// Lists by element of `count` elements, from (element, item) pairs.
fn group(count: usize, pairs: impl Iterator<Item = (u32, u32)> + Clone) -> Map {
    let mut counts = vec![0usize; count];
    for (e, _) in pairs.clone() {
        if let Some(c) = counts.get_mut(e as usize) {
            *c += 1;
        }
    }
    let offsets = offsets(counts.iter().copied());
    let mut fill: Vec<u32> = offsets[..count].to_vec();
    let mut items = vec![0u32; *offsets.last().unwrap_or(&0) as usize];
    for (e, i) in pairs {
        if let Some(f) = fill.get_mut(e as usize) {
            items[*f as usize] = i;
            *f += 1;
        }
    }
    Map::Many { offsets, items }
}

/// How the elements of `to` reach those of `from`, on `geo`.
pub(crate) fn mapping(geo: &Geo, to: Context, from: Context) -> Map {
    use Context::*;
    if to == from || from == Object {
        return Map::Direct;
    }
    // Everything, for the one Object element.
    if to == Object {
        return Map::Many {
            offsets: vec![0, geo.count(from) as u32],
            items: (0..geo.count(from) as u32).collect(),
        };
    }
    let (face_off, corner_point) = faces(geo);
    // The face of each corner: made only for the mappings that need it.
    let corner_face = |face_off: &[u32]| -> Vec<u32> {
        let n_faces = face_off.len().saturating_sub(1);
        (0..n_faces)
            .flat_map(|f| (face_off[f]..face_off[f + 1]).map(move |_| f as u32))
            .collect()
    };
    let n = geo.count(to);
    match (to, from) {
        (Corner, Point) => Map::One(corner_point),
        (Corner, Face) => Map::One(corner_face(&face_off)),
        (Face, Corner) => Map::Many {
            items: (0..*face_off.last().unwrap_or(&0)).collect(),
            offsets: face_off,
        },
        (Face, Point) => Map::Many {
            offsets: face_off,
            items: corner_point,
        },
        (Point, Corner) => group(n, corner_point.iter().enumerate().map(|(c, &p)| (p, c as u32))),
        (Point, Face) => {
            let corner_face = corner_face(&face_off);
            group(n, corner_point.iter().zip(&corner_face).map(|(&p, &f)| (p, f)))
        }
        _ => Map::Direct,
    }
}

/// Elements `start..start + len` of `src` (through `indices` when there are
/// some), converted; missing values are `zero`.
fn gather<T: Copy, U: Copy>(
    src: &[T],
    indices: Option<&[u32]>,
    start: usize,
    len: usize,
    out: &mut Vec<U>,
    zero: U,
    conv: impl Fn(T) -> U,
) {
    match indices {
        None if start + len <= src.len() => out.extend(src[start..start + len].iter().map(|&v| conv(v))),
        _ => out.extend((start..start + len).map(|e| {
            let i = indices.map_or(Some(e), |ix| ix.get(e).map(|&i| i as usize));
            i.and_then(|i| src.get(i)).map_or(zero, |&v| conv(v))
        })),
    }
}

fn load(s: &Source, start: usize, len: usize, reg: &mut Reg, ty: Ty) {
    let ix = s.indices;
    match &*s.map {
        Map::Direct => match (s.column, ty) {
            (Some(Column::Bool(v)), _) => gather(v, ix, start, len, bools(reg), false, |x| x),
            (Some(Column::Int(v)), _) => gather(v, ix, start, len, ints(reg), 0, |x| x),
            (Some(Column::Float(v)), _) => gather(v, ix, start, len, floats(reg), 0.0, |x| x),
            (Some(Column::Vec2(v)), _) => gather(v, ix, start, len, vec2s(reg), Vec2::ZERO, Vec2::from_array),
            (Some(Column::Vec3(v)), _) => gather(v, ix, start, len, vec3s(reg), Vec3::ZERO, Vec3::from_array),
            (Some(Column::Vec4(v)), _) => gather(v, ix, start, len, vec4s(reg), Vec4::ZERO, Vec4::from_array),
            (Some(Column::Quat(v)), _) => gather(v, ix, start, len, quats(reg), Quat::IDENTITY, Quat::from_array),
            (Some(Column::Mat4(v)), _) => gather(v, ix, start, len, mat4s(reg), Mat4::IDENTITY, mat_of),
            // Not there in this geometry (it was when compiled): zeros.
            _ => fill(reg, zero(ty), len),
        },
        Map::One(map) => match (s.column, ty) {
            (Some(Column::Bool(v)), _) => through(v, ix, map, start, len, bools(reg), false, |x| x),
            (Some(Column::Int(v)), _) => through(v, ix, map, start, len, ints(reg), 0, |x| x),
            (Some(Column::Float(v)), _) => through(v, ix, map, start, len, floats(reg), 0.0, |x| x),
            (Some(Column::Vec2(v)), _) => through(v, ix, map, start, len, vec2s(reg), Vec2::ZERO, Vec2::from_array),
            (Some(Column::Vec3(v)), _) => through(v, ix, map, start, len, vec3s(reg), Vec3::ZERO, Vec3::from_array),
            (Some(Column::Vec4(v)), _) => through(v, ix, map, start, len, vec4s(reg), Vec4::ZERO, Vec4::from_array),
            (Some(Column::Quat(v)), _) => through(v, ix, map, start, len, quats(reg), Quat::IDENTITY, Quat::from_array),
            (Some(Column::Mat4(v)), _) => through(v, ix, map, start, len, mat4s(reg), Mat4::IDENTITY, mat_of),
            _ => fill(reg, zero(ty), len),
        },
        Map::Many { offsets, items } => {
            let lists = Lists {
                offsets,
                items,
                indices: ix,
                resample: s.resample,
            };
            match (s.column, ty) {
                (Some(Column::Bool(v)), _) => {
                    // Any of them, or (Min) all of them.
                    let all = s.resample == Resample::Min;
                    bools(reg).extend((start..start + len).map(|e| {
                        let mut vals = lists.values(v, e);
                        if all {
                            vals.all(|b| b)
                        } else {
                            vals.any(|b| b)
                        }
                    }));
                }
                (Some(Column::Int(v)), _) => ints(reg)
                    .extend((start..start + len).map(|e| lists.resample(v, e, 0, |x| x as f64, |x| x.round() as i32))),
                (Some(Column::Float(v)), _) => floats(reg)
                    .extend((start..start + len).map(|e| lists.resample(v, e, 0.0, |x| x as f64, |x| x as f32))),
                (Some(Column::Vec2(v)), _) => {
                    vec2s(reg).extend((start..start + len).map(|e| Vec2::from_array(lists.reduce_n(v, e))))
                }
                (Some(Column::Vec3(v)), _) => {
                    vec3s(reg).extend((start..start + len).map(|e| Vec3::from_array(lists.reduce_n(v, e))))
                }
                (Some(Column::Vec4(v)), _) => {
                    vec4s(reg).extend((start..start + len).map(|e| Vec4::from_array(lists.reduce_n(v, e))))
                }
                // Rotations averaged component by component, then made unit again.
                (Some(Column::Quat(v)), _) => {
                    quats(reg).extend((start..start + len).map(|e| Quat::from_array(lists.reduce_n(v, e)).normalize()))
                }
                // Matrices component by component.
                (Some(Column::Mat4(v)), _) => mat4s(reg).extend((start..start + len).map(|e| {
                    let as32: Vec<[f32; 16]> = lists.values(v, e).map(|m| m.map(|x| x as f32)).collect();
                    if as32.is_empty() {
                        return Mat4::IDENTITY;
                    }
                    let mut acc = as32[0];
                    for m in &as32[1..] {
                        for k in 0..16 {
                            acc[k] = match lists.resample {
                                Resample::Average | Resample::Sum => acc[k] + m[k],
                                Resample::Min => acc[k].min(m[k]),
                                Resample::Max => acc[k].max(m[k]),
                            };
                        }
                    }
                    if lists.resample == Resample::Average {
                        for x in acc.iter_mut() {
                            *x /= as32.len() as f32;
                        }
                    }
                    Mat4::from_cols_array(&acc)
                })),
                _ => fill(reg, zero(ty), len),
            }
        }
    }
}

/// Elements `start..start + len` through a one-to-one `map`, then through the
/// attribute's `indices`; missing values are `zero`.
#[allow(clippy::too_many_arguments)]
fn through<T: Copy, U: Copy>(
    src: &[T],
    indices: Option<&[u32]>,
    map: &[u32],
    start: usize,
    len: usize,
    out: &mut Vec<U>,
    zero: U,
    conv: impl Fn(T) -> U,
) {
    out.extend((start..start + len).map(|e| {
        map.get(e)
            .and_then(|&m| value_index(indices, m as usize))
            .and_then(|i| src.get(i))
            .map_or(zero, |&v| conv(v))
    }));
}

fn value_index(indices: Option<&[u32]>, element: usize) -> Option<usize> {
    match indices {
        Some(ix) => ix.get(element).map(|&i| i as usize),
        None => Some(element),
    }
}

/// The lists of a many-to-one map, and how each becomes one value.
struct Lists<'a> {
    offsets: &'a [u32],
    items: &'a [u32],
    indices: Option<&'a [u32]>,
    resample: Resample,
}

impl Lists<'_> {
    /// The values element `e` reaches.
    fn values<'s, T: Copy>(&'s self, src: &'s [T], e: usize) -> impl Iterator<Item = T> + 's {
        let (a, b) = (
            self.offsets.get(e).copied().unwrap_or(0) as usize,
            self.offsets.get(e + 1).copied().unwrap_or(0) as usize,
        );
        self.items
            .get(a..b)
            .unwrap_or(&[])
            .iter()
            .filter_map(move |&i| value_index(self.indices, i as usize).and_then(|i| src.get(i)).copied())
    }

    /// One number from element `e`'s: their average, sum, least or most.
    fn resample<T: Copy, U>(&self, src: &[T], e: usize, empty: U, to: impl Fn(T) -> f64, back: impl Fn(f64) -> U) -> U {
        let mut n = 0usize;
        let mut acc: Option<f64> = None;
        for v in self.values(src, e) {
            let x = to(v);
            n += 1;
            acc = Some(match (acc, self.resample) {
                (None, _) => x,
                (Some(a), Resample::Average | Resample::Sum) => a + x,
                (Some(a), Resample::Min) => a.min(x),
                (Some(a), Resample::Max) => a.max(x),
            });
        }
        match acc {
            None => empty,
            Some(a) if self.resample == Resample::Average => back(a / n as f64),
            Some(a) => back(a),
        }
    }

    /// The same, component by component.
    fn reduce_n<const N: usize>(&self, src: &[[f32; N]], e: usize) -> [f32; N] {
        let mut n = 0usize;
        let mut acc: Option<[f32; N]> = None;
        for v in self.values(src, e) {
            n += 1;
            acc = Some(match acc {
                None => v,
                Some(mut a) => {
                    for k in 0..N {
                        a[k] = match self.resample {
                            Resample::Average | Resample::Sum => a[k] + v[k],
                            Resample::Min => a[k].min(v[k]),
                            Resample::Max => a[k].max(v[k]),
                        };
                    }
                    a
                }
            });
        }
        match acc {
            None => [0.0; N],
            Some(mut a) => {
                if self.resample == Resample::Average {
                    for x in a.iter_mut() {
                        *x /= n as f32;
                    }
                }
                a
            }
        }
    }
}

fn zero(ty: Ty) -> Value {
    match ty {
        Ty::Bool => Value::Bool(false),
        Ty::Int => Value::Int(0),
        Ty::Float => Value::Float(0.0),
        Ty::Vec2 => Value::Vec2([0.0; 2]),
        Ty::Vec3 => Value::Vec3([0.0; 3]),
        Ty::Vec4 => Value::Vec4([0.0; 4]),
        Ty::Quat => Value::Quat([0.0, 0.0, 0.0, 1.0]),
        Ty::Mat4 => Value::Mat4(Mat4::IDENTITY.to_cols_array()),
        Ty::Sample => Value::Sample(Loc::default()),
        Ty::Token => unreachable!("a path is never one value: the compiler refuses"),
    }
}

fn map1<A: Copy, T>(a: &[A], out: &mut Vec<T>, f: impl Fn(A) -> T) {
    out.extend(a.iter().map(|&x| f(x)));
}
fn map2<A: Copy, B: Copy, T>(a: &[A], b: &[B], out: &mut Vec<T>, f: impl Fn(A, B) -> T) {
    out.extend(a.iter().zip(b).map(|(&x, &y)| f(x, y)));
}
fn map3<A: Copy, B: Copy, C: Copy, T>(a: &[A], b: &[B], c: &[C], out: &mut Vec<T>, f: impl Fn(A, B, C) -> T) {
    out.extend(a.iter().zip(b).zip(c).map(|((&x, &y), &z)| f(x, y, z)));
}

/// Add, subtract, multiply, divide, min and max of two registers of one type.
/// Each operation is its own loop, so each compiles to a tight one.
macro_rules! same_type {
    ($op:expr, $a:expr, $b:expr, $out:expr, $min:expr, $max:expr) => {
        match $op {
            Math::Add => map2($a, $b, $out, |x, y| x + y),
            Math::Subtract => map2($a, $b, $out, |x, y| x - y),
            Math::Multiply => map2($a, $b, $out, |x, y| x * y),
            Math::Divide => map2($a, $b, $out, |x, y| x / y),
            Math::Min => map2($a, $b, $out, $min),
            Math::Max => map2($a, $b, $out, $max),
            _ => return false,
        }
    };
}

/// A vector by a float: scale or divide.
macro_rules! by_float {
    ($op:expr, $v:expr, $f:expr, $out:expr) => {
        match $op {
            Math::Multiply => map2($v, $f, $out, |x, y| x * y),
            Math::Divide => map2($v, $f, $out, |x, y| x / y),
            _ => return false,
        }
    };
}

/// One maths instruction. `false` when the types do not fit, which the compiler
/// has ruled out.
fn math(op: Math, a: &Reg, b: Option<&Reg>, c: Option<&Reg>, out: &mut Reg) -> bool {
    use Reg::*;
    match op {
        // Matrices.
        Math::Multiply if matches!(a, Mat4(_)) => match (a, b) {
            (Mat4(a), Some(Mat4(b))) => map2(a, b, mat4s(out), |x, y| x * y),
            _ => return false,
        },
        Math::Invert => match a {
            Mat4(a) => map1(a, mat4s(out), |m| m.inverse()),
            _ => return false,
        },
        Math::Transpose => match a {
            Mat4(a) => map1(a, mat4s(out), |m| m.transpose()),
            _ => return false,
        },
        Math::TransformPoint => match (a, b) {
            (Mat4(m), Some(Vec3(v))) => map2(m, v, vec3s(out), |m, v| m.transform_point3(v)),
            _ => return false,
        },
        Math::TransformVector => match (a, b) {
            (Mat4(m), Some(Vec3(v))) => map2(m, v, vec3s(out), |m, v| m.transform_vector3(v)),
            _ => return false,
        },
        Math::Distance => match (a, b) {
            (Vec2(a), Some(Vec2(b))) => map2(a, b, floats(out), |x, y| x.distance(y)),
            (Vec3(a), Some(Vec3(b))) => map2(a, b, floats(out), |x, y| x.distance(y)),
            (Vec4(a), Some(Vec4(b))) => map2(a, b, floats(out), |x, y| x.distance(y)),
            _ => return false,
        },
        // Rotations.
        Math::Multiply if matches!(a, Quat(_)) => match (a, b) {
            (Quat(a), Some(Quat(b))) => map2(a, b, quats(out), |x, y| x * y),
            _ => return false,
        },
        Math::Normalize if matches!(a, Quat(_)) => match a {
            Quat(a) => map1(a, quats(out), |x| x.normalize()),
            _ => return false,
        },
        Math::Lerp if matches!(a, Quat(_)) => match (a, b, c) {
            (Quat(a), Some(Quat(b)), Some(Float(t))) => map3(a, b, t, quats(out), |x, y, t| x.slerp(y, t)),
            _ => return false,
        },
        Math::Rotate => match (a, b) {
            (Quat(q), Some(Vec3(v))) => map2(q, v, vec3s(out), |q, v| q * v),
            _ => return false,
        },
        Math::AxisAngle => match (a, b) {
            (Vec3(axis), Some(Float(deg))) => map2(axis, deg, quats(out), |a, d| {
                glam::Quat::from_axis_angle(a.try_normalize().unwrap_or(glam::Vec3::Y), d.to_radians())
            }),
            _ => return false,
        },
        Math::Euler => match a {
            Vec3(e) => map1(e, quats(out), |e| {
                glam::Quat::from_euler(
                    glam::EulerRot::XYZ,
                    e.x.to_radians(),
                    e.y.to_radians(),
                    e.z.to_radians(),
                )
            }),
            _ => return false,
        },
        Math::Add | Math::Subtract | Math::Multiply | Math::Divide | Math::Min | Math::Max => match (a, b) {
            (Int(a), Some(Int(b))) => match op {
                Math::Add => map2(a, b, ints(out), i32::wrapping_add),
                Math::Subtract => map2(a, b, ints(out), i32::wrapping_sub),
                Math::Multiply => map2(a, b, ints(out), i32::wrapping_mul),
                Math::Divide => map2(a, b, ints(out), |x, y| x.checked_div(y).unwrap_or(0)),
                Math::Min => map2(a, b, ints(out), i32::min),
                _ => map2(a, b, ints(out), i32::max),
            },
            (Float(a), Some(Float(b))) => same_type!(op, a, b, floats(out), f32::min, f32::max),
            (Vec2(a), Some(Vec2(b))) => {
                same_type!(op, a, b, vec2s(out), |x: glam::Vec2, y| x.min(y), |x: glam::Vec2, y| x
                    .max(y))
            }
            (Vec3(a), Some(Vec3(b))) => {
                same_type!(op, a, b, vec3s(out), |x: glam::Vec3, y| x.min(y), |x: glam::Vec3, y| x
                    .max(y))
            }
            (Vec4(a), Some(Vec4(b))) => {
                same_type!(op, a, b, vec4s(out), |x: glam::Vec4, y| x.min(y), |x: glam::Vec4, y| x
                    .max(y))
            }
            (Vec2(v), Some(Float(f))) => by_float!(op, v, f, vec2s(out)),
            (Vec3(v), Some(Float(f))) => by_float!(op, v, f, vec3s(out)),
            (Vec4(v), Some(Float(f))) => by_float!(op, v, f, vec4s(out)),
            (Float(f), Some(Vec2(v))) if op == Math::Multiply => map2(f, v, vec2s(out), |x, y| x * y),
            (Float(f), Some(Vec3(v))) if op == Math::Multiply => map2(f, v, vec3s(out), |x, y| x * y),
            (Float(f), Some(Vec4(v))) if op == Math::Multiply => map2(f, v, vec4s(out), |x, y| x * y),
            _ => return false,
        },
        Math::Lerp => match (a, b, c) {
            (Float(a), Some(Float(b)), Some(Float(t))) => map3(a, b, t, floats(out), |x, y, t| x + (y - x) * t),
            (Vec2(a), Some(Vec2(b)), Some(Float(t))) => map3(a, b, t, vec2s(out), |x, y, t| x.lerp(y, t)),
            (Vec3(a), Some(Vec3(b)), Some(Float(t))) => map3(a, b, t, vec3s(out), |x, y, t| x.lerp(y, t)),
            (Vec4(a), Some(Vec4(b)), Some(Float(t))) => map3(a, b, t, vec4s(out), |x, y, t| x.lerp(y, t)),
            _ => return false,
        },
        Math::Negate | Math::Abs => {
            let abs = op == Math::Abs;
            match a {
                Int(a) => map1(a, ints(out), |x| if abs { x.wrapping_abs() } else { x.wrapping_neg() }),
                Float(a) => map1(a, floats(out), |x| if abs { x.abs() } else { -x }),
                Vec2(a) => map1(a, vec2s(out), |x| if abs { x.abs() } else { -x }),
                Vec3(a) => map1(a, vec3s(out), |x| if abs { x.abs() } else { -x }),
                Vec4(a) => map1(a, vec4s(out), |x| if abs { x.abs() } else { -x }),
                Bool(_) | Quat(_) | Mat4(_) | Sample(_) | Token(_) | List(..) => return false,
            }
        }
        Math::Sin => match a {
            Float(a) => map1(a, floats(out), f32::sin),
            _ => return false,
        },
        Math::Cos => match a {
            Float(a) => map1(a, floats(out), f32::cos),
            _ => return false,
        },
        Math::Dot => match (a, b) {
            (Vec2(a), Some(Vec2(b))) => map2(a, b, floats(out), |x, y| x.dot(y)),
            (Vec3(a), Some(Vec3(b))) => map2(a, b, floats(out), |x, y| x.dot(y)),
            (Vec4(a), Some(Vec4(b))) => map2(a, b, floats(out), |x, y| x.dot(y)),
            _ => return false,
        },
        Math::Cross => match (a, b) {
            (Vec3(a), Some(Vec3(b))) => map2(a, b, vec3s(out), |x, y| x.cross(y)),
            _ => return false,
        },
        Math::Length => match a {
            Vec2(a) => map1(a, floats(out), |x| x.length()),
            Vec3(a) => map1(a, floats(out), |x| x.length()),
            Vec4(a) => map1(a, floats(out), |x| x.length()),
            _ => return false,
        },
        Math::Normalize => match a {
            Vec2(a) => map1(a, vec2s(out), |x| x.normalize_or_zero()),
            Vec3(a) => map1(a, vec3s(out), |x| x.normalize_or_zero()),
            Vec4(a) => map1(a, vec4s(out), |x| x.normalize_or_zero()),
            _ => return false,
        },
        Math::Less | Math::LessOrEqual | Math::Greater | Math::GreaterOrEqual => {
            macro_rules! ordered {
                ($a:expr, $b:expr) => {
                    match op {
                        Math::Less => map2($a, $b, bools(out), |x, y| x < y),
                        Math::LessOrEqual => map2($a, $b, bools(out), |x, y| x <= y),
                        Math::Greater => map2($a, $b, bools(out), |x, y| x > y),
                        _ => map2($a, $b, bools(out), |x, y| x >= y),
                    }
                };
            }
            match (a, b) {
                (Int(a), Some(Int(b))) => ordered!(a, b),
                (Float(a), Some(Float(b))) => ordered!(a, b),
                _ => return false,
            }
        }
        Math::Equal | Math::NotEqual => {
            let same = op == Math::Equal;
            match (a, b) {
                (Bool(a), Some(Bool(b))) => map2(a, b, bools(out), |x, y| (x == y) == same),
                (Int(a), Some(Int(b))) => map2(a, b, bools(out), |x, y| (x == y) == same),
                (Float(a), Some(Float(b))) => map2(a, b, bools(out), |x, y| (x == y) == same),
                (Vec2(a), Some(Vec2(b))) => map2(a, b, bools(out), |x, y| (x == y) == same),
                (Vec3(a), Some(Vec3(b))) => map2(a, b, bools(out), |x, y| (x == y) == same),
                (Vec4(a), Some(Vec4(b))) => map2(a, b, bools(out), |x, y| (x == y) == same),
                _ => return false,
            }
        }
        Math::And => match (a, b) {
            (Bool(a), Some(Bool(b))) => map2(a, b, bools(out), |x, y| x && y),
            _ => return false,
        },
        Math::Or => match (a, b) {
            (Bool(a), Some(Bool(b))) => map2(a, b, bools(out), |x, y| x || y),
            _ => return false,
        },
        Math::Not => match a {
            Bool(a) => map1(a, bools(out), |x| !x),
            _ => return false,
        },
        Math::Sqrt
        | Math::Exp
        | Math::Log
        | Math::Floor
        | Math::Ceil
        | Math::Round
        | Math::Sign
        | Math::Tan
        | Math::Asin
        | Math::Acos => {
            let Float(a) = a else { return false };
            let f: fn(f32) -> f32 = match op {
                Math::Sqrt => f32::sqrt,
                Math::Exp => f32::exp,
                Math::Log => f32::ln,
                Math::Floor => f32::floor,
                Math::Ceil => f32::ceil,
                Math::Round => f32::round,
                // OSL's sign: 0 at 0 (Rust's signum is 1 there).
                Math::Sign => |x| if x == 0.0 { 0.0 } else { x.signum() },
                Math::Tan => f32::tan,
                Math::Asin => f32::asin,
                _ => f32::acos,
            };
            map1(a, floats(out), f);
        }
        Math::ToInt => match a {
            Int(a) => map1(a, ints(out), |x| x),
            Float(a) => map1(a, ints(out), |x| x as i32),
            Bool(a) => map1(a, ints(out), |x| x as i32),
            _ => return false,
        },
        Math::ToFloat => match a {
            Int(a) => map1(a, floats(out), |x| x as f32),
            Float(a) => map1(a, floats(out), |x| x),
            Bool(a) => map1(a, floats(out), |x| if x { 1.0 } else { 0.0 }),
            _ => return false,
        },
        Math::ToVector => match a {
            Int(a) => map1(a, vec3s(out), |x| glam::Vec3::splat(x as f32)),
            Float(a) => map1(a, vec3s(out), glam::Vec3::splat),
            _ => return false,
        },
        Math::Perlin | Math::Simplex | Math::CellNoise => {
            let Vec3(a) = a else { return false };
            let f = match op {
                Math::Perlin => crate::noise::perlin,
                Math::Simplex => crate::noise::simplex,
                _ => crate::noise::cell,
            };
            map1(a, floats(out), |p| f(p.to_array()));
        }
        Math::Pow => match (a, b) {
            (Float(a), Some(Float(b))) => map2(a, b, floats(out), f32::powf),
            _ => return false,
        },
        Math::Atan2 => match (a, b) {
            (Float(y), Some(Float(x))) => map2(y, x, floats(out), f32::atan2),
            _ => return false,
        },
        Math::Mod => match (a, b) {
            (Int(a), Some(Int(b))) => map2(a, b, ints(out), |x, y| {
                let r = x.checked_rem(y).unwrap_or(0);
                if r != 0 && (r < 0) != (y < 0) {
                    r + y
                } else {
                    r
                }
            }),
            (Float(a), Some(Float(b))) => map2(
                a,
                b,
                floats(out),
                |x, y| if y == 0.0 { 0.0 } else { x - y * (x / y).floor() },
            ),
            _ => return false,
        },
        Math::Select => {
            let Bool(when) = a else { return false };
            macro_rules! pick {
                ($x:expr, $y:expr, $into:expr) => {
                    map3(when, $x, $y, $into, |w, x, y| if w { x } else { y })
                };
            }
            match (b, c) {
                (Some(Bool(x)), Some(Bool(y))) => pick!(x, y, bools(out)),
                (Some(Int(x)), Some(Int(y))) => pick!(x, y, ints(out)),
                (Some(Float(x)), Some(Float(y))) => pick!(x, y, floats(out)),
                (Some(Vec2(x)), Some(Vec2(y))) => pick!(x, y, vec2s(out)),
                (Some(Vec3(x)), Some(Vec3(y))) => pick!(x, y, vec3s(out)),
                (Some(Vec4(x)), Some(Vec4(y))) => pick!(x, y, vec4s(out)),
                (Some(Quat(x)), Some(Quat(y))) => pick!(x, y, quats(out)),
                (Some(Mat4(x)), Some(Mat4(y))) => pick!(x, y, mat4s(out)),
                (Some(Sample(x)), Some(Sample(y))) => pick!(x, y, locs(out)),
                _ => return false,
            }
        }
    }
    true
}

/// A written column, filled batch by batch.
enum Out {
    Bool(Vec<bool>),
    Int(Vec<i32>),
    Float(Vec<f32>),
    Vec2(Vec<[f32; 2]>),
    Vec3(Vec<[f32; 3]>),
    Vec4(Vec<[f32; 4]>),
    Quat(Vec<[f32; 4]>),
    Mat4(Vec<[f64; 16]>),
    /// A list per element: each batch's lists (its first element, their
    /// offsets, their items), made one column once all have run.
    List(std::sync::Mutex<Vec<(usize, Vec<u32>, Reg)>>),
}

/// One batch's part of a written column.
enum Slice<'a> {
    Bool(&'a mut [bool]),
    Int(&'a mut [i32]),
    Float(&'a mut [f32]),
    Vec2(&'a mut [[f32; 2]]),
    Vec3(&'a mut [[f32; 3]]),
    Vec4(&'a mut [[f32; 4]]),
    Quat(&'a mut [[f32; 4]]),
    Mat4(&'a mut [[f64; 16]]),
    List(&'a std::sync::Mutex<Vec<(usize, Vec<u32>, Reg)>>),
}

/// A batch's values into its part of a written column (`start`: its first
/// element).
fn store(reg: &Reg, out: &mut Slice, start: usize) {
    match (reg, out) {
        (Reg::List(offsets, items), Slice::List(lists)) => {
            if let Ok(mut l) = lists.lock() {
                l.push((start, offsets.clone(), (**items).clone()));
            }
        }
        (Reg::Bool(r), Slice::Bool(o)) => o.copy_from_slice(&r[..o.len()]),
        (Reg::Int(r), Slice::Int(o)) => o.copy_from_slice(&r[..o.len()]),
        (Reg::Float(r), Slice::Float(o)) => o.copy_from_slice(&r[..o.len()]),
        (Reg::Vec2(r), Slice::Vec2(o)) => o.iter_mut().zip(r).for_each(|(o, v)| *o = v.to_array()),
        (Reg::Vec3(r), Slice::Vec3(o)) => o.iter_mut().zip(r).for_each(|(o, v)| *o = v.to_array()),
        (Reg::Vec4(r), Slice::Vec4(o)) => o.iter_mut().zip(r).for_each(|(o, v)| *o = v.to_array()),
        (Reg::Quat(r), Slice::Quat(o)) => o.iter_mut().zip(r).for_each(|(o, v)| *o = v.to_array()),
        (Reg::Mat4(r), Slice::Mat4(o)) => o.iter_mut().zip(r).for_each(|(o, m)| *o = mat_out(*m)),
        _ => {}
    }
}

/// What a program reads from: the plan's sources, its parameters, the uniform
/// registers (for the batch program).
struct Env<'a> {
    sources: Vec<Source<'a>>,
    params: Vec<Value>,
    uniforms: Vec<Reg>,
    /// The geometry, for what reads its topology (scattering, surface samples).
    geo: &'a Geo,
    /// What is on each reference input, from input 1: paths, meshes.
    references: &'a [Reference],
    /// Where the geometry is in the world: reference meshes are taken from the
    /// world into its space.
    space: Mat4,
    /// The plan's reads, for the names of those read at samples.
    reads: &'a [Read],
    /// The register of each surface's paths (`Plan::surfaces`), and the
    /// surface, made when first searched or read.
    surface_regs: &'a [usize],
    /// Each surface's reference input, when known (`Plan::surface_inputs`).
    surface_inputs: &'a [Option<usize>],
    surfaces: Vec<OnceLock<Surface>>,
    /// The graph's own geometry as a surface, for reading lists at its samples.
    own: OnceLock<Surface>,
    /// Per read at samples: its column on each mesh of its surface.
    cols: Vec<OnceLock<Vec<Option<MeshCol>>>>,
}

/// A column of a surface's mesh, as samples on it read it.
struct MeshCol {
    /// The attribute's Mesh Colors, read at places from its samples.
    colors: Option<xms_geo::mesh_colors::MeshColors>,
    column: Column,
    indices: Option<Arc<Vec<u32>>>,
    role: Role,
    /// Values per element (a stored list's length; 1 for any other).
    size: usize,
}

impl<'a> Env<'a> {
    /// Surface `k`, made the first time: its paths from register
    /// `surface_regs[k]`, in `regs` while the uniform program runs, else in the
    /// uniform registers.
    fn surface(&self, k: usize, regs: &[Reg], uniform: bool) -> &Surface {
        self.surfaces[k].get_or_init(|| {
            let r = self.surface_regs[k];
            let reg = if uniform { regs.get(r) } else { self.uniforms.get(r) };
            let paths: &[Arc<str>] = match reg {
                Some(Reg::Token(p)) => p,
                _ => &[],
            };
            // On one reference input: only its prims.
            let references = match self.surface_inputs.get(k).copied().flatten() {
                Some(i) => self.references.get(i - 1..i).unwrap_or_default(),
                None => self.references,
            };
            Surface::of(paths, references, self.space)
        })
    }

    /// The surface a sampled read is on: `None` the graph's own.
    fn surface_of(&self, surface: Option<usize>, regs: &[Reg], uniform: bool) -> &Surface {
        match surface {
            Some(k) => self.surface(k, regs, uniform),
            None => self.own.get_or_init(|| Surface::own(self.geo)),
        }
    }

    /// Read `read`'s column on each mesh of `surface`: stored, else made from
    /// the topology.
    fn cols(&self, read: usize, surface: &Surface) -> &[Option<MeshCol>] {
        self.cols[read].get_or_init(|| {
            let r = &self.reads[read];
            surface
                .meshes
                .iter()
                .map(|m| {
                    let column = crate::compile::column_in(&m.geo, r.context, &r.name);
                    if let Some(a) = m.geo.attr(r.context, column) {
                        return Some(MeshCol {
                            colors: (r.context == Context::Point)
                                .then(|| m.geo.mesh_colors(column).cloned())
                                .flatten(),
                            column: a.column.clone(),
                            indices: a.indices.clone(),
                            role: a.role,
                            size: a.element_size,
                        });
                    }
                    // An intrinsic, in the mesh's own space (its transform
                    // is taken into the graph's with it, as a matrix is).
                    let role = if r.name == "intrinsic:N" {
                        Role::Normal
                    } else {
                        Role::None
                    };
                    xms_geo::intrinsics::column(&m.geo, r.context, &r.name, None).map(|column| MeshCol {
                        colors: None,
                        column,
                        indices: None,
                        role,
                        size: 1,
                    })
                })
                .collect()
        })
    }
}

/// Read `read` from surface `k`'s first prim, element by element through the
/// graph's own mapping (the prims have the same topology): one value each, or
/// (`list`) the lists `load_list` gives. Positions, normals and vectors are
/// taken into the graph's space. The offsets (lists only), and the values.
#[allow(clippy::too_many_arguments)]
fn load_from(
    env: &Env,
    read: usize,
    k: usize,
    regs: &[Reg],
    uniform: bool,
    start: usize,
    len: usize,
    ty: Ty,
    list: bool,
) -> (Vec<u32>, Reg) {
    let s = env.surface(k, regs, uniform);
    let cols = env.cols(read, s);
    let (Some(m), Some(Some(col))) = (s.meshes.first(), cols.first()) else {
        let mut out = Reg::Bool(vec![]);
        fill(&mut out, zero(ty), if list { 0 } else { len });
        return (vec![0; if list { len + 1 } else { 0 }], out);
    };
    let own = &env.sources[read];
    let src = Source {
        colors: None,
        column: Some(&col.column),
        indices: col.indices.as_deref().map(|v| v.as_slice()),
        map: own.map.clone(),
        resample: own.resample,
        context: own.context,
    };
    let (offsets, mut out) = if list {
        load_list(&src, start, len, ty)
    } else {
        let mut out = Reg::Bool(vec![]);
        load(&src, start, len, &mut out, ty);
        (vec![], out)
    };
    if m.moved {
        match &mut out {
            Reg::Vec3(v) if col.role != Role::None => {
                for x in v.iter_mut() {
                    *x = moved(m, col.role, *x);
                }
            }
            Reg::Mat4(v) => {
                for x in v.iter_mut() {
                    *x = m.to_graph * *x;
                }
            }
            _ => {}
        }
    }
    (offsets, out)
}

/// A value of a mesh's taken into the graph's space, by its role: a position
/// moved, a normal turned (and made unit), a vector turned.
fn moved(m: &Mesh, role: Role, v: Vec3) -> Vec3 {
    if !m.moved {
        return v;
    }
    match role {
        Role::Point => m.to_graph.transform_point3(v),
        Role::Normal => (m.normals * v).normalize_or_zero(),
        Role::Vector => m.to_graph.transform_vector3(v),
        _ => v,
    }
}

/// The value of `col` at mesh element `e`, as a value of `ty` (in the graph's
/// space).
fn item(m: &Mesh, col: &MeshCol, e: usize, ty: Ty) -> Value {
    let i = value_index(col.indices.as_deref().map(|v| v.as_slice()), e);
    let v = match &col.column {
        Column::Bool(v) => Value::Bool(i.and_then(|i| v.get(i)).copied().unwrap_or(false)),
        Column::Int(v) => Value::Int(i.and_then(|i| v.get(i)).copied().unwrap_or(0)),
        Column::Float(v) => Value::Float(i.and_then(|i| v.get(i)).copied().unwrap_or(0.0)),
        Column::Vec2(v) => Value::Vec2(i.and_then(|i| v.get(i)).copied().unwrap_or_default()),
        Column::Vec3(v) => Value::Vec3(
            moved(
                m,
                col.role,
                Vec3::from_array(i.and_then(|i| v.get(i)).copied().unwrap_or_default()),
            )
            .to_array(),
        ),
        Column::Vec4(v) => Value::Vec4(i.and_then(|i| v.get(i)).copied().unwrap_or_default()),
        Column::Quat(v) => Value::Quat(i.and_then(|i| v.get(i)).copied().unwrap_or([0.0, 0.0, 0.0, 1.0])),
        // A matrix of the mesh's, taken into the graph's space with it.
        Column::Mat4(v) => {
            let mm = i.and_then(|i| v.get(i)).copied().map(mat_of).unwrap_or(Mat4::IDENTITY);
            Value::Mat4((if m.moved { m.to_graph * mm } else { mm }).to_cols_array())
        }
        _ => zero(ty),
    };
    v.convert(ty).unwrap_or_else(|| zero(ty))
}

/// The elements of `ctx` a sample reads, with their weights: the corners its
/// place is made from (or their points), its face, the object.
fn sample_elements(s: &Surface, ctx: Context, l: &Loc, out: &mut Vec<(usize, f32)>) {
    out.clear();
    let Some(m) = s.meshes.get(l.mesh as usize) else { return };
    match ctx {
        Context::Point | Context::Corner => {
            let mut w = Vec::with_capacity(4);
            m.weights(l.face, l.uv, &mut w);
            let cp = m.corner_points();
            out.extend(w.into_iter().map(|(c, k)| match ctx {
                Context::Point => (cp.get(c as usize).copied().unwrap_or(0) as usize, k),
                _ => (c as usize, k),
            }));
        }
        Context::Face => out.push((l.face as usize, 1.0)),
        Context::Object => out.push((0, 1.0)),
    }
}

/// A sampled read at one sample: numbers and vectors blended across its
/// triangle, a rotation blended and made unit, an int or a bool the nearest
/// corner's; in the graph's space. A sample of nothing reads zero.
fn at_sample(surface: &Surface, cols: &[Option<MeshCol>], ctx: Context, ty: Ty, l: &Loc) -> Value {
    let (Some(m), Some(Some(col))) = (surface.meshes.get(l.mesh as usize), cols.get(l.mesh as usize)) else {
        return zero(ty);
    };
    // Painted finer than the points: the samples where the place is.
    if let (Some(c), Ty::Float | Ty::Int) = (&col.colors, ty) {
        let f = l.face as usize;
        return match ty {
            Ty::Int => Value::Int(c.nearest_at(f, l.uv).round() as i32),
            _ => Value::Float(c.value_at(f, l.uv)),
        };
    }
    let mut el = Vec::with_capacity(4);
    sample_elements(surface, ctx, l, &mut el);
    let Some(&first) = el.first() else {
        return zero(ty);
    };
    let nearest = el.iter().copied().fold(first, |b, x| if x.1 > b.1 { x } else { b }).0;
    match ty {
        // Ints, bools and matrices: the nearest corner's.
        Ty::Bool | Ty::Int | Ty::Mat4 | Ty::Sample | Ty::Token => item(m, col, nearest, ty),
        Ty::Float => Value::Float(el.iter().map(|&(e, w)| item(m, col, e, ty).as_f32() * w).sum()),
        Ty::Vec2 => Value::Vec2(
            el.iter()
                .map(|&(e, w)| item(m, col, e, ty).as_vec2() * w)
                .sum::<Vec2>()
                .to_array(),
        ),
        Ty::Vec3 => {
            let v = el.iter().map(|&(e, w)| item(m, col, e, ty).as_vec3() * w).sum::<Vec3>();
            Value::Vec3(
                if col.role == Role::Normal {
                    v.normalize_or_zero()
                } else {
                    v
                }
                .to_array(),
            )
        }
        Ty::Vec4 => Value::Vec4(
            el.iter()
                .map(|&(e, w)| item(m, col, e, ty).as_vec4() * w)
                .sum::<Vec4>()
                .to_array(),
        ),
        Ty::Quat => {
            let q = el
                .iter()
                .map(|&(e, w)| Vec4::from(item(m, col, e, ty).as_quat()) * w)
                .sum::<Vec4>();
            Value::Quat(Quat::from_vec4(q).normalize().to_array())
        }
    }
}

/// The elements of `ctx` on the face a sample is on: its points, its corners,
/// the face, the object.
fn face_elements(m: &Mesh, ctx: Context, l: &Loc, out: &mut Vec<usize>) {
    let corners = m.corners(l.face);
    match ctx {
        Context::Point => {
            let cp = m.corner_points();
            out.extend(corners.map(|c| cp.get(c as usize).copied().unwrap_or(0) as usize));
        }
        Context::Corner => out.extend(corners.map(|c| c as usize)),
        Context::Face => out.push(l.face as usize),
        Context::Object => out.push(0),
    }
}

/// Values into a register of `ty`.
fn into_reg(ty: Ty, vals: impl Iterator<Item = Value>, out: &mut Reg) {
    match ty {
        Ty::Bool => {
            let o = bools(out);
            o.extend(vals.map(|v| v.as_bool()));
        }
        Ty::Int => {
            let o = ints(out);
            o.extend(vals.map(|v| v.as_i32()));
        }
        Ty::Float => {
            let o = floats(out);
            o.extend(vals.map(|v| v.as_f32()));
        }
        Ty::Vec2 => {
            let o = vec2s(out);
            o.extend(vals.map(|v| v.as_vec2()));
        }
        Ty::Vec3 => {
            let o = vec3s(out);
            o.extend(vals.map(|v| v.as_vec3()));
        }
        Ty::Vec4 => {
            let o = vec4s(out);
            o.extend(vals.map(|v| v.as_vec4()));
        }
        Ty::Quat => {
            let o = quats(out);
            o.extend(vals.map(|v| v.as_quat()));
        }
        Ty::Mat4 => {
            let o = mat4s(out);
            o.extend(vals.map(|v| v.as_mat4()));
        }
        Ty::Sample => {
            let o = locs(out);
            o.extend(vals.map(|v| v.as_loc()));
        }
        Ty::Token => {}
    }
}

/// Run `program` for elements `start..start + len`. `uniform`: it is the
/// uniform program (its registers are the uniform ones being made).
fn exec(program: &Program, regs: &mut [Reg], env: &Env, start: usize, len: usize, outs: &mut [Slice], uniform: bool) {
    for ins in &program.code {
        match *ins {
            Ins::Const { dst, value } => fill(&mut regs[dst], value, len),
            Ins::Param { dst, index } => fill(&mut regs[dst], env.params[index], len),
            Ins::Load { dst, read } => match env.reads[read].from {
                None => load(&env.sources[read], start, len, &mut regs[dst], program.regs[dst]),
                // From another prim of the same topology (a Geometry wired in).
                Some(k) => {
                    let made = load_from(env, read, k, regs, uniform, start, len, program.regs[dst], false).1;
                    regs[dst] = made;
                }
            },
            Ins::Broadcast { dst, from } => fill(&mut regs[dst], value_at(&env.uniforms[from], 0), len),
            // Lists: item by item, a per-element value meeting each item.
            Ins::Math { op, dst, args } if args[..op.arity()].iter().any(|&r| matches!(regs[r], Reg::List(..))) => {
                let arity = op.arity();
                let offsets = args[..arity]
                    .iter()
                    .find_map(|&r| match &regs[r] {
                        Reg::List(o, _) => Some(o.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                let spread: Vec<Option<Reg>> = args[..arity]
                    .iter()
                    .map(|&r| match &regs[r] {
                        Reg::List(..) => None,
                        one => Some(per_item(one, &offsets)),
                    })
                    .collect();
                let arg = |k: usize| {
                    (k < arity).then(|| match (&spread[k], &regs[args[k]]) {
                        (Some(s), _) => s,
                        (None, Reg::List(_, items)) => &**items,
                        (None, other) => other,
                    })
                };
                let mut items = Reg::Bool(vec![]);
                math(
                    op,
                    arg(0).expect("every operation takes an input"),
                    arg(1),
                    arg(2),
                    &mut items,
                );
                regs[dst] = Reg::List(offsets, Box::new(items));
            }
            Ins::Math { op, dst, args } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                // An array meeting one value (in the uniform program): the
                // value spread over the array's length.
                let arity = op.arity();
                let n = args[..arity].iter().map(|&r| regs[r].len()).max().unwrap_or(0);
                let spread: Vec<Option<Reg>> = args[..arity]
                    .iter()
                    .map(|&r| {
                        (regs[r].len() == 1 && n > 1).then(|| {
                            let mut s = Reg::Bool(vec![]);
                            fill(&mut s, value_at(&regs[r], 0), n);
                            s
                        })
                    })
                    .collect();
                let arg = |k: usize| (k < arity).then(|| spread[k].as_ref().unwrap_or(&regs[args[k]]));
                math(
                    op,
                    arg(0).expect("every operation takes an input"),
                    arg(1),
                    arg(2),
                    &mut out,
                );
                regs[dst] = out;
            }
            Ins::Ramp { ref ramp, dst, src } => {
                use crate::ramp::{eval_sorted, RampOp};
                let out = match (&**ramp, &regs[src]) {
                    (RampOp::Float(r), Reg::Float(v)) => {
                        let keys = r.sorted();
                        Reg::Float(
                            v.iter()
                                .map(|&t| eval_sorted(&keys, r.interp, t).unwrap_or(0.0))
                                .collect(),
                        )
                    }
                    (RampOp::Colour(r), Reg::Float(v)) => {
                        let keys = r.sorted();
                        Reg::Vec3(
                            v.iter()
                                .map(|&t| {
                                    let c = eval_sorted(&keys, r.interp, t).unwrap_or([0.0; 4]);
                                    Vec3::new(c[0], c[1], c[2])
                                })
                                .collect(),
                        )
                    }
                    _ => Reg::Bool(vec![]),
                };
                regs[dst] = out;
            }
            Ins::ToFloat { dst, src } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                match &regs[src] {
                    Reg::Int(v) => floats(&mut out).extend(v.iter().map(|&i| i as f32)),
                    Reg::List(o, items) => {
                        if let Reg::Int(v) = &**items {
                            out = Reg::List(o.clone(), Box::new(Reg::Float(v.iter().map(|&i| i as f32).collect())));
                        }
                    }
                    _ => {}
                }
                regs[dst] = out;
            }
            Ins::LoadList { dst, read, flat } => {
                let (offsets, items) = match env.reads[read].from {
                    None => load_list(&env.sources[read], start, len, program.regs[dst]),
                    Some(k) => load_from(env, read, k, regs, uniform, start, len, program.regs[dst], true),
                };
                regs[dst] = if flat {
                    items
                } else {
                    Reg::List(offsets, Box::new(items))
                };
            }
            Ins::Random {
                dst,
                seed,
                args,
                array,
                key,
            } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                let (base, n) = drawn_span(regs, args, array, key, start, len);
                let keys = Keys::of(regs, key, args[3]);
                random(seed, base, n, &keys, &regs[args[0]], &regs[args[1]], &mut out);
                regs[dst] = out;
            }
            Ins::Concat { dst, ref srcs } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                concat(srcs.iter().map(|&r| &regs[r]), &mut out);
                regs[dst] = out;
            }
            Ins::Scatter {
                dst,
                seed,
                count,
                weight,
            } => {
                let n = value_at(&regs[count], 0).as_i32().max(0) as usize;
                let own = env.surface_of(None, regs, uniform);
                let made = scatter(own, seed, n, weight.map(|w| &env.sources[w]));
                *locs(&mut regs[dst]) = made;
            }
            Ins::AtLocation { dst, read, loc } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                if let Reg::Sample(at) = &regs[loc] {
                    at_location(env.surface_of(None, regs, uniform), &env.sources[read], at, &mut out);
                }
                regs[dst] = out;
            }
            Ins::Locate { dst, prim, uv, surface } => {
                let made = {
                    let s = env.surface_of(surface, regs, uniform);
                    let (p, w): (&[i32], &[Vec2]) = match (&regs[prim], &regs[uv]) {
                        (Reg::Int(p), Reg::Vec2(w)) => (p, w),
                        _ => (&[], &[]),
                    };
                    // One of either meets each of the other.
                    let n = p.len().max(w.len());
                    (0..n)
                        .map(|i| {
                            let p = p.get(i).or(p.first()).copied().unwrap_or(-1);
                            let w = w.get(i).or(w.first()).copied().unwrap_or_default();
                            s.sample(p, w.to_array())
                        })
                        .collect()
                };
                *locs(&mut regs[dst]) = made;
            }
            Ins::PrimUv { prim, uv, loc, surface } => {
                let (p, w): (Vec<i32>, Vec<Vec2>) = {
                    let s = env.surface_of(surface, regs, uniform);
                    match &regs[loc] {
                        Reg::Sample(at) => at.iter().map(|l| (s.polygon(l), Vec2::from_array(l.uv))).unzip(),
                        _ => (vec![], vec![]),
                    }
                };
                *ints(&mut regs[prim]) = p;
                *vec2s(&mut regs[uv]) = w;
            }
            Ins::Bounds { min, max, surface } => {
                let (lo, hi) = env
                    .surface(surface, regs, uniform)
                    .bounds()
                    .unwrap_or((Vec3::ZERO, Vec3::ZERO));
                regs[min] = Reg::Vec3(vec![lo]);
                regs[max] = Reg::Vec3(vec![hi]);
            }
            Ins::Closest {
                dst,
                dist,
                surface,
                origin,
                radius,
            } => {
                let (found, far): (Vec<Loc>, Vec<f32>) = {
                    // Made before the batches when they search it.
                    let s = env.surface(surface, regs, uniform).searchable();
                    let o: &[Vec3] = match &regs[origin] {
                        Reg::Vec3(v) => v,
                        _ => &[],
                    };
                    let r: &[f32] = match &regs[radius] {
                        Reg::Float(v) => v,
                        _ => &[],
                    };
                    let within = |i: usize| r.get(i).or(r.first()).copied().unwrap_or(0.0);
                    // A batch is already one thread's: only a large array is split.
                    if uniform && o.len() >= 256 {
                        o.par_iter().enumerate().map(|(i, &p)| s.closest(p, within(i))).unzip()
                    } else {
                        o.iter().enumerate().map(|(i, &p)| s.closest(p, within(i))).unzip()
                    }
                };
                *locs(&mut regs[dst]) = found;
                *floats(&mut regs[dist]) = far;
            }
            Ins::LoadStored { dst, read, size } => {
                let ty = program.regs[dst];
                let made = {
                    let s = env.surface_of(None, regs, uniform);
                    let cols = env.cols(read, s);
                    let mut out = Reg::Bool(vec![]);
                    match (s.meshes.first(), cols.first()) {
                        (Some(m), Some(Some(c))) => into_reg(
                            ty,
                            (start..start + len).flat_map(|e| (0..size).map(move |j| item(m, c, e * size + j, ty))),
                            &mut out,
                        ),
                        _ => fill(&mut out, zero(ty), len * size),
                    }
                    if uniform {
                        out
                    } else {
                        Reg::List((0..=len).map(|i| (i * size) as u32).collect(), Box::new(out))
                    }
                };
                regs[dst] = made;
            }
            Ins::ListAtIndex {
                dst,
                read,
                surface,
                at,
                size,
            } => {
                let ty = program.regs[dst];
                let made = {
                    let s = env.surface_of(surface, regs, uniform);
                    let cols = env.cols(read, s);
                    let ctx = env.reads[read].context;
                    let mut first = Vec::with_capacity(s.meshes.len());
                    let mut n = 0;
                    for m in &s.meshes {
                        first.push(n);
                        n += m.geo.count(ctx);
                    }
                    // Item `j` of element `k`'s list: zero past its own.
                    let value = |k: i32, j: usize| {
                        let Some(k) = usize::try_from(k).ok().filter(|&k| k < n) else {
                            return zero(ty);
                        };
                        let at = first.partition_point(|&f| f <= k) - 1;
                        match &cols[at] {
                            Some(c) if j < c.size => item(&s.meshes[at], c, (k - first[at]) * c.size + j, ty),
                            _ => zero(ty),
                        }
                    };
                    let ks: &[i32] = match &regs[at] {
                        Reg::Int(v) => v,
                        _ => &[],
                    };
                    let mut out = Reg::Bool(vec![]);
                    into_reg(
                        ty,
                        ks.iter()
                            .flat_map(|&k| (0..size).map(move |j| (k, j)))
                            .map(|(k, j)| value(k, j)),
                        &mut out,
                    );
                    if uniform {
                        out
                    } else {
                        Reg::List((0..=ks.len()).map(|i| (i * size) as u32).collect(), Box::new(out))
                    }
                };
                regs[dst] = made;
            }
            Ins::LoadAtIndex { dst, read, surface, at } => {
                let ty = program.regs[dst];
                let made = {
                    let s = env.surface_of(surface, regs, uniform);
                    let cols = env.cols(read, s);
                    // Numbered across the meshes in order.
                    let mut first = Vec::with_capacity(s.meshes.len());
                    let mut n = 0;
                    for m in &s.meshes {
                        first.push(n);
                        n += m.geo.count(env.reads[read].context);
                    }
                    let value = |k: i32| {
                        let Some(k) = usize::try_from(k).ok().filter(|&k| k < n) else {
                            return zero(ty);
                        };
                        let j = first.partition_point(|&f| f <= k) - 1;
                        match &cols[j] {
                            Some(c) => item(&s.meshes[j], c, k - first[j], ty),
                            None => zero(ty),
                        }
                    };
                    let mut out = Reg::Bool(vec![]);
                    match &regs[at] {
                        Reg::List(offsets, items) => {
                            let ks: &[i32] = match &**items {
                                Reg::Int(v) => v,
                                _ => &[],
                            };
                            into_reg(ty, ks.iter().map(|&k| value(k)), &mut out);
                            Reg::List(offsets.clone(), Box::new(out))
                        }
                        Reg::Int(ks) => {
                            into_reg(ty, ks.iter().map(|&k| value(k)), &mut out);
                            out
                        }
                        _ => {
                            fill(&mut out, zero(ty), len);
                            out
                        }
                    }
                };
                regs[dst] = made;
            }
            Ins::NearPoints {
                dst,
                dist,
                points,
                origin,
                radius,
                count,
                flat,
            } => {
                let (mut offsets, mut found, mut far) = (vec![0u32], vec![], vec![]);
                {
                    // Made before the batches when they search it.
                    let s = env.surface_of(points, regs, uniform).points_searchable();
                    let o: &[Vec3] = match &regs[origin] {
                        Reg::Vec3(v) => v,
                        _ => &[],
                    };
                    let r: &[f32] = match &regs[radius] {
                        Reg::Float(v) => v,
                        _ => &[],
                    };
                    let c: &[i32] = match &regs[count] {
                        Reg::Int(v) => v,
                        _ => &[],
                    };
                    let mut near = vec![];
                    for (i, &p) in o.iter().enumerate() {
                        let within = r.get(i).or(r.first()).copied().unwrap_or(0.0);
                        let many = c.get(i).or(c.first()).copied().unwrap_or(0).max(0) as usize;
                        s.near_points(p, many, within, &mut near);
                        found.extend(near.iter().map(|&(k, _)| k as i32));
                        far.extend(near.iter().map(|&(_, d)| d));
                        offsets.push(found.len() as u32);
                    }
                }
                if flat {
                    regs[dst] = Reg::Int(found);
                    regs[dist] = Reg::Float(far);
                } else {
                    regs[dst] = Reg::List(offsets.clone(), Box::new(Reg::Int(found)));
                    regs[dist] = Reg::List(offsets, Box::new(Reg::Float(far)));
                }
            }
            Ins::AtSurface {
                dst,
                read,
                loc,
                surface,
            } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                {
                    let s = env.surface_of(surface, regs, uniform);
                    let cols = env.cols(read, s);
                    let (ctx, ty) = (env.reads[read].context, program.regs[dst]);
                    let at: &[Loc] = match &regs[loc] {
                        Reg::Sample(v) => v,
                        _ => &[],
                    };
                    into_reg(ty, at.iter().map(|l| at_sample(s, cols, ctx, ty, l)), &mut out);
                }
                regs[dst] = out;
            }
            Ins::ListAt {
                dst,
                read,
                loc,
                surface,
                flat,
            } => {
                let made = {
                    let s = env.surface_of(surface, regs, uniform);
                    let cols = env.cols(read, s);
                    let (ctx, ty) = (env.reads[read].context, program.regs[dst]);
                    let at: &[Loc] = match &regs[loc] {
                        Reg::Sample(v) => v,
                        _ => &[],
                    };
                    let mut offsets = Vec::with_capacity(at.len() + 1);
                    offsets.push(0u32);
                    let mut vals: Vec<Value> = vec![];
                    let mut elems: Vec<usize> = vec![];
                    for l in at {
                        if let (Some(m), Some(Some(col))) = (s.meshes.get(l.mesh as usize), cols.get(l.mesh as usize)) {
                            elems.clear();
                            face_elements(m, ctx, l, &mut elems);
                            vals.extend(elems.iter().map(|&e| item(m, col, e, ty)));
                        }
                        offsets.push(vals.len() as u32);
                    }
                    let mut items = Reg::Bool(vec![]);
                    into_reg(ty, vals.into_iter(), &mut items);
                    if flat {
                        items
                    } else {
                        Reg::List(offsets, Box::new(items))
                    }
                };
                regs[dst] = made;
            }
            Ins::Bary {
                dst,
                loc,
                surface,
                list,
            } => {
                let made = {
                    let s = env.surface_of(surface, regs, uniform);
                    let at: &[Loc] = match &regs[loc] {
                        Reg::Sample(v) => v,
                        _ => &[],
                    };
                    let mut w = Vec::with_capacity(4);
                    if !list {
                        // The first three: a triangle's own.
                        Reg::Vec3(
                            at.iter()
                                .map(|l| {
                                    s.weights(l, &mut w);
                                    let k = |i: usize| w.get(i).map_or(0.0, |x| x.1);
                                    Vec3::new(k(0), k(1), k(2))
                                })
                                .collect(),
                        )
                    } else {
                        let mut offsets = Vec::with_capacity(at.len() + 1);
                        offsets.push(0u32);
                        let mut items = vec![];
                        for l in at {
                            s.weights(l, &mut w);
                            items.extend(w.iter().map(|x| x.1));
                            offsets.push(items.len() as u32);
                        }
                        // One sample's, in the uniform program: an array.
                        if uniform {
                            Reg::Float(items)
                        } else {
                            Reg::List(offsets, Box::new(Reg::Float(items)))
                        }
                    }
                };
                regs[dst] = made;
            }
            Ins::TriP {
                dst,
                loc,
                surface,
                flat,
            } => {
                let made = {
                    let s = env.surface_of(surface, regs, uniform);
                    let at: &[Loc] = match &regs[loc] {
                        Reg::Sample(v) => v,
                        _ => &[],
                    };
                    let mut offsets = Vec::with_capacity(at.len() + 1);
                    offsets.push(0u32);
                    let mut points: Vec<Vec3> = Vec::with_capacity(at.len() * 3);
                    let mut w = Vec::with_capacity(4);
                    for l in at {
                        if let Some(m) = s.meshes.get(l.mesh as usize) {
                            let (cp, pts) = (m.corner_points(), m.geo.points());
                            s.weights(l, &mut w);
                            for &(c, _) in &w {
                                let p = cp
                                    .get(c as usize)
                                    .and_then(|&p| pts.get(p as usize))
                                    .copied()
                                    .unwrap_or_default();
                                points.push(moved(m, Role::Point, Vec3::from_array(p)));
                            }
                        }
                        offsets.push(points.len() as u32);
                    }
                    if flat {
                        Reg::Vec3(points)
                    } else {
                        Reg::List(offsets, Box::new(Reg::Vec3(points)))
                    }
                };
                regs[dst] = made;
            }
            Ins::RandomOrient {
                dst,
                seed,
                args,
                array,
                key,
            } => {
                let made = {
                    let (base, n) = drawn_span(regs, args, array, key, start, len);
                    let keys = Keys::of(regs, key, args[3]);
                    let normals: &[Vec3] = match &regs[args[0]] {
                        Reg::Vec3(v) => v,
                        _ => &[],
                    };
                    let turns: &[Vec3] = match &regs[args[1]] {
                        Reg::Vec3(v) => v,
                        _ => &[],
                    };
                    random_orientations(seed, base, n, &keys, normals, turns)
                };
                *quats(&mut regs[dst]) = made;
            }
            Ins::Reference { dst, input, ref paths } => {
                let there = env
                    .references
                    .get(input - 1)
                    .map(|r| r.paths.as_slice())
                    .unwrap_or_default();
                let out = tokens(&mut regs[dst]);
                match paths {
                    None => out.extend(there.iter().map(|p| Arc::from(p.as_str()))),
                    Some(list) => out.extend(list.iter().filter(|p| there.contains(p)).map(|p| Arc::from(p.as_str()))),
                }
            }
            Ins::Compose { op, dst, args } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                compose(
                    op,
                    &args[..op.inputs().len()].iter().map(|&r| &regs[r]).collect::<Vec<_>>(),
                    &mut out,
                );
                regs[dst] = out;
            }
            Ins::Decompose { op, dsts, src } => {
                let made = decompose(op, &regs[src]);
                for (k, r) in made.into_iter().enumerate() {
                    regs[dsts[k]] = r;
                }
            }
            Ins::Array { op, dst, args } => {
                let mut out = std::mem::replace(&mut regs[dst], Reg::Bool(vec![]));
                match &regs[args[0]] {
                    Reg::List(offsets, items) => list_op(op, offsets, items, &regs[args[1]], &mut out),
                    a => array_op(op, a, &regs[args[1]], &mut out),
                }
                regs[dst] = out;
            }
            Ins::Store { write, src } => store(&regs[src], &mut outs[write], start),
        }
    }
}

/// What an Instancer made: USD's PointInstancer, in the space of the geometry
/// the graph ran on. Instance `i` is prototype `prototypes[proto_indices[i]]`
/// at `positions[i]`, turned by `orientations[i]` (i, j, k, real) and scaled by
/// `scales[i]`. `path`: the instancer prim's, as the Instancer was given it
/// (relative: beside the primitive). `prototypes_input`: the reference input
/// (from 1) the prototypes' paths are on, when one Get Reference gave them:
/// only its prims are instanced, not those at the same paths on another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Instances {
    pub path: String,
    pub prototypes: Vec<String>,
    pub prototypes_input: Option<usize>,
    pub proto_indices: Vec<i32>,
    pub positions: Vec<[f32; 3]>,
    pub orientations: Vec<[f32; 4]>,
    pub scales: Vec<[f32; 3]>,
}

/// What an Add Points node added: a `Points` prim at `path` (as the node was
/// given it; relative: beside the primitive), a point at each position, in the
/// space of the geometry the graph ran on. `widths`: one per point, or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AddedPoints {
    pub path: String,
    pub positions: Vec<[f32; 3]>,
    pub widths: Vec<f32>,
    /// The scattered primitive's attributes at each point, by name, with
    /// their roles (one value per point).
    pub attributes: Vec<(String, Column, Role)>,
}

/// What a plan gives: the geometry, the instances its Instancers made and the
/// points its Add Points nodes added.
pub struct Ran {
    pub geo: Geo,
    pub instances: Vec<Instances>,
    pub points: Vec<AddedPoints>,
}

/// An Add Points node's points, from its inputs in the uniform registers: one
/// width for all, or each point its own; widths all 0 or less: none.
fn added_points(p: &PointsPlan, regs: &[Reg]) -> AddedPoints {
    let positions: Vec<[f32; 3]> = match &regs[p.positions] {
        Reg::Vec3(v) => v.iter().map(|v| v.to_array()).collect(),
        _ => vec![],
    };
    let given: &[f32] = match &regs[p.widths] {
        Reg::Float(v) => v,
        _ => &[],
    };
    let widths = if given.iter().any(|&w| w > 0.0) {
        (0..positions.len())
            .map(|i| given.get(i).or(given.first()).copied().unwrap_or(0.0).max(0.0))
            .collect()
    } else {
        vec![]
    };
    let attributes = p
        .carried
        .iter()
        .filter(|(_, _, r)| regs[*r].len() == positions.len())
        .map(|(name, role, r)| (name.clone(), column_of(regs[*r].clone()), *role))
        .collect();
    AddedPoints {
        path: p.path.clone(),
        positions,
        widths,
        attributes,
    }
}

/// An Instancer's instances, from its inputs in the uniform registers: an array
/// of a value gives instance `i` its element `i`, one value gives every
/// instance that value.
fn instances(p: &InstancerPlan, regs: &[Reg]) -> Instances {
    fn at<T: Copy>(v: &[T], i: usize, none: T) -> T {
        v.get(i).or(v.first()).copied().unwrap_or(none)
    }
    let positions: &[Vec3] = match &regs[p.positions] {
        Reg::Vec3(v) => v,
        _ => &[],
    };
    let prototypes: Vec<String> = match &regs[p.protos] {
        Reg::Token(v) => v.iter().map(|t| t.to_string()).collect(),
        _ => vec![],
    };
    let kinds = prototypes.len();
    if kinds == 0 {
        return Instances {
            path: p.path.clone(),
            prototypes_input: p.protos_input,
            ..Default::default()
        };
    }
    let picks: &[i32] = match &regs[p.index] {
        Reg::Int(v) => v,
        _ => &[],
    };
    let orients: &[Quat] = match &regs[p.orient] {
        Reg::Quat(v) => v,
        _ => &[],
    };
    let n = positions.len();
    let mut out = Instances {
        path: p.path.clone(),
        prototypes,
        prototypes_input: p.protos_input,
        ..Default::default()
    };
    out.positions = positions.iter().map(|v| v.to_array()).collect();
    // -1: picked at random, the same for the same seed.
    out.proto_indices = (0..n)
        .map(|i| {
            let pick = at(picks, i, -1);
            let k = if pick < 0 {
                ((unit(p.seed, i, 7) * kinds as f32) as usize).min(kinds - 1)
            } else {
                (pick as usize).min(kinds - 1)
            };
            k as i32
        })
        .collect();
    out.orientations = (0..n)
        .map(|i| at(orients, i, Quat::IDENTITY).normalize().to_array())
        .collect();
    out.scales = match &regs[p.scale] {
        Reg::Float(v) => (0..n).map(|i| [at(v, i, 1.0); 3]).collect(),
        Reg::Vec3(v) => (0..n).map(|i| at(v, i, Vec3::ONE).to_array()).collect(),
        _ => vec![[1.0; 3]; n],
    };
    out
}

/// What random values are drawn for (see `compile::Key`), read from the seed
/// register.
struct Keys<'a> {
    kind: Key,
    values: &'a [i32],
}

impl<'a> Keys<'a> {
    fn of(regs: &'a [Reg], kind: Key, reg: usize) -> Self {
        let values: &[i32] = match (kind, regs.get(reg)) {
            (Key::Element, _) => &[],
            (_, Some(Reg::Int(v))) => v,
            _ => &[],
        };
        Keys { kind, values }
    }

    /// The seed and the number value `i` (of `base + i`) is drawn for: its own
    /// number; its own number with one seed mixed into the node's; or its
    /// seed's.
    fn at(&self, seed: u32, base: usize, i: usize) -> (u32, usize) {
        match self.kind {
            Key::Element => (seed, base + i),
            Key::One => (
                seed ^ (self.values.first().copied().unwrap_or(0) as u32).wrapping_mul(0x9E37_79B1),
                base + i,
            ),
            Key::Each => (seed, self.values.get(i).copied().unwrap_or(0) as u32 as usize),
        }
    }
}

/// Where a draw's values are numbered from, and how many: an array's (its
/// count, its normals', or its seeds'), else the batch's elements.
fn drawn_span(regs: &[Reg], args: [usize; 4], array: bool, key: Key, start: usize, len: usize) -> (usize, usize) {
    if !array {
        return (start, len);
    }
    let n = match regs.get(args[2]) {
        _ if args[2] == NO_COUNT => {
            if key == Key::Element {
                0
            } else {
                regs[args[3]].len()
            }
        }
        Some(Reg::Int(c)) => c.first().copied().unwrap_or(0).max(0) as usize,
        Some(other) => other.len(),
        None => 0,
    };
    (0, n)
}

/// What each of elements `start..start + len` touches in the source's context,
/// every value kept: the lists' offsets (from 0) and their items.
fn load_list(s: &Source, start: usize, len: usize, ty: Ty) -> (Vec<u32>, Reg) {
    let mut offsets = Vec::with_capacity(len + 1);
    offsets.push(0u32);
    let mut elems: Vec<usize> = vec![];
    for e in start..start + len {
        match &*s.map {
            // The same element; the one Object value.
            Map::Direct => elems.push(if s.context == Context::Object { 0 } else { e }),
            Map::One(m) => elems.extend(m.get(e).map(|&i| i as usize)),
            Map::Many { offsets: o, items } => {
                let (a, b) = (
                    o.get(e).copied().unwrap_or(0) as usize,
                    o.get(e + 1).copied().unwrap_or(0) as usize,
                );
                elems.extend(items.get(a..b).unwrap_or(&[]).iter().map(|&i| i as usize));
            }
        }
        offsets.push(elems.len() as u32);
    }
    (offsets, pick(s, &elems, ty))
}

/// The values of a source's column at these elements (through its indices).
fn pick(s: &Source, elems: &[usize], ty: Ty) -> Reg {
    fn at<T: Copy, U>(v: &[T], ix: Option<&[u32]>, elems: &[usize], zero: U, conv: impl Fn(T) -> U) -> Vec<U>
    where
        U: Copy,
    {
        elems
            .iter()
            .map(|&e| value_index(ix, e).and_then(|i| v.get(i)).map_or(zero, |&x| conv(x)))
            .collect()
    }
    let ix = s.indices;
    match s.column {
        Some(Column::Bool(v)) => Reg::Bool(at(v, ix, elems, false, |x| x)),
        Some(Column::Int(v)) => Reg::Int(at(v, ix, elems, 0, |x| x)),
        Some(Column::Float(v)) => Reg::Float(at(v, ix, elems, 0.0, |x| x)),
        Some(Column::Vec2(v)) => Reg::Vec2(at(v, ix, elems, Vec2::ZERO, Vec2::from_array)),
        Some(Column::Vec3(v)) => Reg::Vec3(at(v, ix, elems, Vec3::ZERO, Vec3::from_array)),
        Some(Column::Vec4(v)) => Reg::Vec4(at(v, ix, elems, Vec4::ZERO, Vec4::from_array)),
        Some(Column::Quat(v)) => Reg::Quat(at(v, ix, elems, Quat::IDENTITY, Quat::from_array)),
        Some(Column::Mat4(v)) => Reg::Mat4(at(v, ix, elems, Mat4::IDENTITY, mat_of)),
        // Not there in this geometry (it was when compiled): zeros.
        _ => {
            let mut r = Reg::Bool(vec![]);
            fill(&mut r, zero(ty), elems.len());
            r
        }
    }
}

/// A value per element as a value per item of the lists `offsets` gives:
/// element `e`'s value once for each of its items.
fn per_item(reg: &Reg, offsets: &[u32]) -> Reg {
    fn spread<T: Copy>(v: &[T], offsets: &[u32]) -> Vec<T> {
        let mut out = Vec::with_capacity(offsets.last().copied().unwrap_or(0) as usize);
        for e in 0..offsets.len().saturating_sub(1) {
            let Some(&x) = v.get(e).or(v.last()) else { break };
            out.extend(std::iter::repeat_n(x, (offsets[e + 1] - offsets[e]) as usize));
        }
        out
    }
    match reg {
        Reg::Bool(v) => Reg::Bool(spread(v, offsets)),
        Reg::Int(v) => Reg::Int(spread(v, offsets)),
        Reg::Float(v) => Reg::Float(spread(v, offsets)),
        Reg::Vec2(v) => Reg::Vec2(spread(v, offsets)),
        Reg::Vec3(v) => Reg::Vec3(spread(v, offsets)),
        Reg::Vec4(v) => Reg::Vec4(spread(v, offsets)),
        Reg::Quat(v) => Reg::Quat(spread(v, offsets)),
        Reg::Mat4(v) => Reg::Mat4(spread(v, offsets)),
        Reg::Sample(v) => Reg::Sample(spread(v, offsets)),
        Reg::Token(_) | Reg::List(..) => Reg::Bool(vec![]),
    }
}

/// An array node on lists: one result per element, from its items (its count,
/// the item at the index, their sum or average). An empty list gives zero, or
/// no rotation.
fn list_op(op: ArrayOp, offsets: &[u32], items: &Reg, index: &Reg, out: &mut Reg) {
    let n = offsets.len().saturating_sub(1);
    let range = |e: usize| offsets[e] as usize..offsets[e + 1] as usize;
    let index_at = |e: usize| match index {
        Reg::Int(v) => v.get(e).or(v.last()).copied().unwrap_or(0),
        _ => 0,
    };
    macro_rules! item {
        ($v:expr, $zero:expr) => {
            (0..n)
                .map(|e| {
                    let r = range(e);
                    if r.is_empty() {
                        $zero
                    } else {
                        $v[r.start + (index_at(e).max(0) as usize).min(r.len() - 1)]
                    }
                })
                .collect()
        };
    }
    macro_rules! total {
        ($v:expr, $zero:expr, $div:expr) => {
            (0..n)
                .map(|e| {
                    let r = range(e);
                    let s = $v[r.clone()].iter().fold($zero, |a, &b| a + b);
                    if op == ArrayOp::Average && !r.is_empty() {
                        ($div)(s, r.len())
                    } else {
                        s
                    }
                })
                .collect()
        };
    }
    *out = match op {
        ArrayOp::Size => Reg::Int((0..n).map(|e| range(e).len() as i32).collect()),
        ArrayOp::Element => match items {
            Reg::Bool(v) => Reg::Bool(item!(v, false)),
            Reg::Int(v) => Reg::Int(item!(v, 0)),
            Reg::Float(v) => Reg::Float(item!(v, 0.0)),
            Reg::Vec2(v) => Reg::Vec2(item!(v, Vec2::ZERO)),
            Reg::Vec3(v) => Reg::Vec3(item!(v, Vec3::ZERO)),
            Reg::Vec4(v) => Reg::Vec4(item!(v, Vec4::ZERO)),
            Reg::Quat(v) => Reg::Quat(item!(v, Quat::IDENTITY)),
            Reg::Mat4(v) => Reg::Mat4(item!(v, Mat4::IDENTITY)),
            Reg::Sample(v) => Reg::Sample(item!(v, Loc::default())),
            Reg::Token(_) | Reg::List(..) => Reg::Bool(vec![]),
        },
        ArrayOp::Sum | ArrayOp::Average => match items {
            Reg::Int(v) => Reg::Int(total!(v, 0i32, |s: i32, n: usize| s / n as i32)),
            Reg::Float(v) => Reg::Float(total!(v, 0.0f32, |s: f32, n: usize| s / n as f32)),
            Reg::Vec2(v) => Reg::Vec2(total!(v, Vec2::ZERO, |s: Vec2, n: usize| s / n as f32)),
            Reg::Vec3(v) => Reg::Vec3(total!(v, Vec3::ZERO, |s: Vec3, n: usize| s / n as f32)),
            Reg::Vec4(v) => Reg::Vec4(total!(v, Vec4::ZERO, |s: Vec4, n: usize| s / n as f32)),
            _ => Reg::Bool(vec![]),
        },
    };
}

/// A vector from its parts: element `i` of each (one value meets every element
/// of the arrays or batch it is with).
fn compose(op: Compose, parts: &[&Reg], out: &mut Reg) {
    fn at<T: Copy + Default>(v: &[T], i: usize) -> T {
        v.get(i).or(v.last()).copied().unwrap_or_default()
    }
    let n = parts.iter().map(|r| r.len()).max().unwrap_or(0);
    let f = |k: usize, i: usize| match parts.get(k) {
        Some(Reg::Float(v)) => at(v, i),
        _ => 0.0,
    };
    match op {
        Compose::Vec2 => *vec2s(out) = (0..n).map(|i| Vec2::new(f(0, i), f(1, i))).collect(),
        Compose::Vec3 => *vec3s(out) = (0..n).map(|i| Vec3::new(f(0, i), f(1, i), f(2, i))).collect(),
        Compose::Vec4 => *vec4s(out) = (0..n).map(|i| Vec4::new(f(0, i), f(1, i), f(2, i), f(3, i))).collect(),
        Compose::Vec2Z => {
            let xy: &[Vec2] = match parts.first() {
                Some(Reg::Vec2(v)) => v,
                _ => &[],
            };
            *vec3s(out) = (0..n).map(|i| at(xy, i).extend(f(1, i))).collect();
        }
        Compose::Vec3W => {
            let xyz: &[Vec3] = match parts.first() {
                Some(Reg::Vec3(v)) => v,
                _ => &[],
            };
            *vec4s(out) = (0..n).map(|i| at(xyz, i).extend(f(1, i))).collect();
        }
        // Made unit; all zeros, no rotation.
        Compose::Quat => {
            *quats(out) = (0..n)
                .map(|i| {
                    let q = Vec4::new(f(0, i), f(1, i), f(2, i), f(3, i));
                    if q.length_squared() > 0.0 {
                        Quat::from_vec4(q).normalize()
                    } else {
                        Quat::IDENTITY
                    }
                })
                .collect()
        }
        // The axes and the origin as its columns.
        Compose::Matrix => {
            let v = |k: usize, i: usize| match parts.get(k) {
                Some(Reg::Vec3(v)) => at(v, i),
                _ => Vec3::ZERO,
            };
            *mat4s(out) = (0..n)
                .map(|i| {
                    Mat4::from_cols(
                        v(0, i).extend(0.0),
                        v(1, i).extend(0.0),
                        v(2, i).extend(0.0),
                        v(3, i).extend(1.0),
                    )
                })
                .collect();
        }
    }
}

/// A vector taken apart: one register per part, as `op.outputs()` lists them. A
/// rotation's angle is in degrees, its axis unit (+X when none).
fn decompose(op: Decompose, v: &Reg) -> Vec<Reg> {
    let f = |it: Vec<f32>| Reg::Float(it);
    match (op, v) {
        (Decompose::Vec2, Reg::Vec2(v)) => vec![f(v.iter().map(|a| a.x).collect()), f(v.iter().map(|a| a.y).collect())],
        (Decompose::Vec3, Reg::Vec3(v)) => vec![
            f(v.iter().map(|a| a.x).collect()),
            f(v.iter().map(|a| a.y).collect()),
            f(v.iter().map(|a| a.z).collect()),
        ],
        (Decompose::Vec4, Reg::Vec4(v)) => vec![
            f(v.iter().map(|a| a.x).collect()),
            f(v.iter().map(|a| a.y).collect()),
            f(v.iter().map(|a| a.z).collect()),
            f(v.iter().map(|a| a.w).collect()),
        ],
        (Decompose::Vec3Z, Reg::Vec3(v)) => vec![
            Reg::Vec2(v.iter().map(|a| a.truncate()).collect()),
            f(v.iter().map(|a| a.z).collect()),
        ],
        (Decompose::Vec4W, Reg::Vec4(v)) => vec![
            Reg::Vec3(v.iter().map(|a| a.truncate()).collect()),
            f(v.iter().map(|a| a.w).collect()),
        ],
        (Decompose::Quat, Reg::Quat(v)) => vec![
            f(v.iter().map(|q| q.x).collect()),
            f(v.iter().map(|q| q.y).collect()),
            f(v.iter().map(|q| q.z).collect()),
            f(v.iter().map(|q| q.w).collect()),
        ],
        (Decompose::Matrix, Reg::Mat4(v)) => vec![
            Reg::Vec3(v.iter().map(|m| m.x_axis.truncate()).collect()),
            Reg::Vec3(v.iter().map(|m| m.y_axis.truncate()).collect()),
            Reg::Vec3(v.iter().map(|m| m.z_axis.truncate()).collect()),
            Reg::Vec3(v.iter().map(|m| m.w_axis.truncate()).collect()),
        ],
        (Decompose::AxisAngle, Reg::Quat(v)) => {
            let (axes, angles): (Vec<Vec3>, Vec<f32>) = v
                .iter()
                .map(|q| {
                    let (axis, angle) = q.normalize().to_axis_angle();
                    (axis.try_normalize().unwrap_or(Vec3::X), angle.to_degrees())
                })
                .unzip();
            vec![Reg::Vec3(axes), f(angles)]
        }
        // Types the compiler has ruled out: empty parts.
        _ => op.outputs().iter().map(|_| Reg::Float(vec![])).collect(),
    }
}

/// Arrays (or single values) one after the other, into `out`.
fn concat<'a>(parts: impl Iterator<Item = &'a Reg>, out: &mut Reg) {
    let mut first = true;
    for part in parts {
        // `out` takes the first part's type, emptied.
        if first {
            match part {
                Reg::Bool(_) => {
                    bools(out);
                }
                Reg::Int(_) => {
                    ints(out);
                }
                Reg::Float(_) => {
                    floats(out);
                }
                Reg::Vec2(_) => {
                    vec2s(out);
                }
                Reg::Vec3(_) => {
                    vec3s(out);
                }
                Reg::Vec4(_) => {
                    vec4s(out);
                }
                Reg::Quat(_) => {
                    quats(out);
                }
                Reg::Mat4(_) => {
                    mat4s(out);
                }
                Reg::Sample(_) => {
                    locs(out);
                }
                Reg::Token(_) => {
                    tokens(out);
                }
                Reg::List(..) => {}
            }
            first = false;
        }
        match (&mut *out, part) {
            (Reg::Bool(o), Reg::Bool(p)) => o.extend_from_slice(p),
            (Reg::Int(o), Reg::Int(p)) => o.extend_from_slice(p),
            (Reg::Float(o), Reg::Float(p)) => o.extend_from_slice(p),
            (Reg::Vec2(o), Reg::Vec2(p)) => o.extend_from_slice(p),
            (Reg::Vec3(o), Reg::Vec3(p)) => o.extend_from_slice(p),
            (Reg::Vec4(o), Reg::Vec4(p)) => o.extend_from_slice(p),
            (Reg::Quat(o), Reg::Quat(p)) => o.extend_from_slice(p),
            (Reg::Mat4(o), Reg::Mat4(p)) => o.extend_from_slice(p),
            (Reg::Sample(o), Reg::Sample(p)) => o.extend_from_slice(p),
            (Reg::Token(o), Reg::Token(p)) => o.extend(p.iter().cloned()),
            _ => {}
        }
    }
}

/// `n` rotations, numbered from `base`: each one's +Y along its normal (element
/// `i` of `normals`, or the one there is; +Y when none), then turned in its own
/// frame at random, up to its turn (element `i` of `turns`, or the one there
/// is) in degrees about each axis, either way. The same for the same seed. In
/// parallel: each is its own hash.
fn random_orientations(seed: u32, base: usize, n: usize, keys: &Keys, normals: &[Vec3], turns: &[Vec3]) -> Vec<Quat> {
    let one = |i: usize| {
        let (s, e) = keys.at(seed, base, i);
        let normal = normals.get(i).or(normals.first()).copied().unwrap_or(Vec3::Y);
        let half = turns.get(i).or(turns.first()).copied().unwrap_or(Vec3::ZERO) * 0.5;
        let up = Quat::from_rotation_arc(Vec3::Y, normal.try_normalize().unwrap_or(Vec3::Y));
        let spin = Quat::from_euler(
            glam::EulerRot::XYZ,
            ((unit(s, e, 1) * 2.0 - 1.0) * half.x).to_radians(),
            ((unit(s, e, 2) * 2.0 - 1.0) * half.y).to_radians(),
            ((unit(s, e, 3) * 2.0 - 1.0) * half.z).to_radians(),
        );
        (up * spin).normalize()
    };
    // A batch is already one thread's: only a large array is split.
    if n >= BATCH {
        (0..n).into_par_iter().map(one).collect()
    } else {
        (0..n).map(one).collect()
    }
}

/// Run `plan` over `geo`. `params` gives values to the graph's parameters by
/// name; those not given take their defaults. `references`: what is on each of
/// the operator's reference inputs, from input 1: the paths Get Reference
/// reads, the meshes Closest Point on Surface searches. The geometry given back
/// shares every column the plan does not set with `geo`.
pub fn run(plan: &Plan, geo: &Geo, params: &HashMap<String, Value>, references: &[Reference]) -> Ran {
    run_in(plan, geo, Mat4::IDENTITY, params, references)
}

/// `run`, for geometry placed at `space` in the world: reference meshes, in the
/// world, are taken into its space.
pub fn run_in(plan: &Plan, geo: &Geo, space: Mat4, params: &HashMap<String, Value>, references: &[Reference]) -> Ran {
    // How the plan's elements reach each context read: made once per run,
    // shared by the reads of that context.
    let mut maps: HashMap<Context, Arc<Map>> = HashMap::new();
    // The columns made from the topology, one per read of one.
    let made: Vec<Option<Column>> = plan
        .reads
        .iter()
        .map(|r| {
            if r.derived && r.sampled.is_none() && r.from.is_none() {
                xms_geo::intrinsics::column(geo, r.context, &r.name, Some(space.to_cols_array().map(|x| x as f64)))
            } else {
                None
            }
        })
        .collect();
    let sources = plan
        .reads
        .iter()
        .zip(&made)
        .map(|(r, made)| {
            let attr = if r.derived { None } else { geo.attr(r.context, &r.name) };
            // Read at surface samples: by their corners and faces, not
            // element by element.
            let map = if r.at_location {
                Arc::new(Map::Direct)
            } else {
                maps.entry(r.context)
                    .or_insert_with(|| Arc::new(mapping(geo, plan.context, r.context)))
                    .clone()
            };
            Source {
                colors: (r.context == Context::Point && !r.derived && made.is_none())
                    .then(|| geo.mesh_colors(&r.name))
                    .flatten(),
                column: made.as_ref().or(attr.map(|a| &a.column)),
                indices: attr.and_then(|a| a.indices.as_deref().map(|v| v.as_slice())),
                map,
                resample: r.resample,
                context: r.context,
            }
        })
        .collect();
    let params = plan
        .params
        .iter()
        .map(|(name, default)| {
            params
                .get(name)
                .and_then(|v| v.convert(default.ty()))
                .unwrap_or(*default)
        })
        .collect();
    let mut env = Env {
        sources,
        params,
        uniforms: vec![],
        geo,
        references,
        space,
        reads: &plan.reads,
        surface_regs: &plan.surfaces,
        surface_inputs: &plan.surface_inputs,
        surfaces: plan.surfaces.iter().map(|_| OnceLock::new()).collect(),
        own: OnceLock::new(),
        cols: plan.reads.iter().map(|_| OnceLock::new()).collect(),
    };

    // Once: what does not vary per element.
    let mut uniforms = registers(&plan.uniform);
    exec(&plan.uniform, &mut uniforms, &env, 0, 1, &mut [], true);
    let made: Vec<Instances> = plan.instancers.iter().map(|p| instances(p, &uniforms)).collect();
    let points: Vec<AddedPoints> = plan.points.iter().map(|p| added_points(p, &uniforms)).collect();
    env.uniforms = uniforms;

    let n = geo.count(plan.context);
    if plan.writes.is_empty() || n == 0 {
        return Ran {
            geo: geo.clone(),
            instances: made,
            points,
        };
    }

    // The written columns, then each batch's slice of each.
    let mut cols: Vec<Out> = plan
        .writes
        .iter()
        .map(|w| match w.ty {
            _ if w.list => Out::List(Default::default()),
            Ty::Bool => Out::Bool(vec![false; n]),
            Ty::Int => Out::Int(vec![0; n]),
            Ty::Float => Out::Float(vec![0.0; n]),
            Ty::Vec2 => Out::Vec2(vec![[0.0; 2]; n]),
            Ty::Vec3 => Out::Vec3(vec![[0.0; 3]; n]),
            Ty::Vec4 => Out::Vec4(vec![[0.0; 4]; n]),
            Ty::Quat => Out::Quat(vec![[0.0, 0.0, 0.0, 1.0]; n]),
            Ty::Mat4 => Out::Mat4(vec![mat_out(Mat4::IDENTITY); n]),
            Ty::Sample | Ty::Token => unreachable!("surface samples and paths are not written: the compiler refuses"),
        })
        .collect();
    let batches = n.div_ceil(BATCH);
    let mut tasks: Vec<Vec<Slice>> = (0..batches).map(|_| Vec::with_capacity(cols.len())).collect();
    for col in &mut cols {
        match col {
            Out::Bool(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Bool(c))),
            Out::Int(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Int(c))),
            Out::Float(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Float(c))),
            Out::Vec2(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Vec2(c))),
            Out::Vec3(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Vec3(c))),
            Out::Vec4(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Vec4(c))),
            Out::Quat(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Quat(c))),
            Out::Mat4(v) => v
                .chunks_mut(BATCH)
                .zip(&mut tasks)
                .for_each(|(c, t)| t.push(Slice::Mat4(c))),
            Out::List(lists) => tasks.iter_mut().for_each(|t| t.push(Slice::List(&*lists))),
        }
    }
    // The surfaces the batches search, made searchable here, in parallel, not
    // by a batch (`Surface::index`).
    for ins in &plan.batch.code {
        match *ins {
            Ins::Closest { surface, .. } => {
                env.surface(surface, &[], false).searchable();
            }
            Ins::NearPoints { points, .. } => {
                env.surface_of(points, &[], false).points_searchable();
            }
            _ => {}
        }
    }
    let env = &env;
    tasks.into_par_iter().enumerate().for_each_init(
        || registers(&plan.batch),
        |regs, (k, mut outs)| {
            let start = k * BATCH;
            exec(&plan.batch, regs, env, start, BATCH.min(n - start), &mut outs, false);
        },
    );

    // Only the written columns are new; everything else stays shared.
    let mut out = geo.clone();
    for (w, col) in plan.writes.iter().zip(cols) {
        if let Out::List(lists) = col {
            let lists = lists.into_inner().unwrap_or_default();
            let (column, size) = stored_lists(lists, n, w.ty);
            for c in Context::ALL {
                if c != w.context {
                    out.remove(c, &w.name);
                }
            }
            out.set(w.context, &w.name, Attr::lists(column, size, w.role));
            continue;
        }
        let column = match col {
            Out::Bool(v) => Column::Bool(Arc::new(v)),
            Out::Int(v) => Column::Int(Arc::new(v)),
            Out::Float(v) => Column::Float(Arc::new(v)),
            Out::Vec2(v) => Column::Vec2(Arc::new(v)),
            Out::Vec3(v) => Column::Vec3(Arc::new(v)),
            Out::Vec4(v) => Column::Vec4(Arc::new(v)),
            Out::Quat(v) => Column::Quat(Arc::new(v)),
            Out::Mat4(v) => Column::Mat4(Arc::new(v)),
            Out::List(_) => unreachable!("written above"),
        };
        let column = if w.context == plan.context {
            column
        } else {
            carry(geo, &column, plan.context, w)
        };
        // One attribute of a name: set in one context, gone from the others
        // (as USD has one primvar of a name).
        for c in Context::ALL {
            if c != w.context {
                out.remove(c, &w.name);
            }
        }
        out.set(w.context, &w.name, Attr::new(column, w.role));
    }
    Ran {
        geo: out,
        instances: made,
        points,
    }
}

/// The lists the batches stored (their first element, offsets and items) as
/// one column of `n` elements, each as many items as the longest list, the
/// shorter ones padded (an int with -1, no element; anything else with zero),
/// and that length.
fn stored_lists(mut lists: Vec<(usize, Vec<u32>, Reg)>, n: usize, ty: Ty) -> (Column, usize) {
    lists.sort_by_key(|l| l.0);
    let size = lists
        .iter()
        .flat_map(|(_, o, _)| o.windows(2).map(|w| (w[1] - w[0]) as usize))
        .max()
        .unwrap_or(1)
        .max(1);
    let pad = match ty {
        Ty::Int => Value::Int(-1),
        t => zero(t),
    };
    let mut values: Vec<Value> = Vec::with_capacity(n * size);
    for (_, offsets, items) in &lists {
        for w in offsets.windows(2) {
            let (a, b) = (w[0] as usize, w[1] as usize);
            values.extend((a..b).map(|i| value_at(items, i)));
            values.extend(std::iter::repeat_n(pad, size - (b - a)));
        }
    }
    // Elements no batch stored (none: every batch runs): padding.
    values.resize(n * size, pad);
    let mut reg = Reg::Bool(vec![]);
    into_reg(ty, values.into_iter(), &mut reg);
    (column_of(reg), size)
}

/// A register's values as a column.
fn column_of(reg: Reg) -> Column {
    match reg {
        Reg::Bool(v) => Column::Bool(Arc::new(v)),
        Reg::Int(v) => Column::Int(Arc::new(v)),
        Reg::Float(v) => Column::Float(Arc::new(v)),
        Reg::Vec2(v) => Column::Vec2(Arc::new(v.into_iter().map(|x| x.to_array()).collect())),
        Reg::Vec3(v) => Column::Vec3(Arc::new(v.into_iter().map(|x| x.to_array()).collect())),
        Reg::Vec4(v) => Column::Vec4(Arc::new(v.into_iter().map(|x| x.to_array()).collect())),
        Reg::Quat(v) => Column::Quat(Arc::new(v.into_iter().map(|x| x.to_array()).collect())),
        Reg::Mat4(v) => Column::Mat4(Arc::new(v.into_iter().map(mat_out).collect())),
        Reg::Sample(_) | Reg::Token(_) | Reg::List(..) => {
            unreachable!("surface samples, paths and lists are not written: the compiler refuses")
        }
    }
}

/// A column of the plan's elements carried into the context `w` writes: each
/// element there reads the plan's elements it touches, as Get Data reads
/// across, made one by `w.resample`.
fn carry(geo: &Geo, column: &Column, from: Context, w: &Write) -> Column {
    let n = geo.count(w.context);
    // The one Object value, for every element.
    let map = if from == Context::Object {
        Map::One(vec![0; n])
    } else {
        mapping(geo, w.context, from)
    };
    let source = Source {
        colors: None,
        column: Some(column),
        indices: None,
        map: Arc::new(map),
        resample: w.resample,
        context: from,
    };
    let mut reg = Reg::Bool(vec![]);
    load(&source, 0, n, &mut reg, w.ty);
    column_of(reg)
}

/// A number in [0, 1) from a seed, an element (or array index) and a lane (a
/// vector's component): the same for the same three, every time, on any machine
/// (SplitMix64's finaliser).
fn unit(seed: u32, element: usize, lane: u32) -> f32 {
    let mut x = ((seed as u64) << 32 | lane as u64) ^ (element as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// `n` random values between `lo` and `hi` (each one value, or one per
/// element), for elements numbered from `base`. Ints include `hi`.
fn random(seed: u32, base: usize, n: usize, keys: &Keys, lo: &Reg, hi: &Reg, out: &mut Reg) {
    // Element `i` of a register one value long, or one per element.
    fn at<T: Copy>(v: &[T], i: usize) -> T {
        v[i.min(v.len() - 1)]
    }
    if lo.len() == 0 || hi.len() == 0 {
        return;
    }
    let u = |i: usize, lane: u32| {
        let (s, e) = keys.at(seed, base, i);
        unit(s, e, lane)
    };
    match (lo, hi) {
        (Reg::Int(a), Reg::Int(b)) => ints(out).extend((0..n).map(|i| {
            let (x, y) = (at(a, i), at(b, i));
            let span = (y as i64 - x as i64 + 1).max(1);
            (x as i64 + ((u(i, 0) as f64 * span as f64) as i64).min(span - 1)) as i32
        })),
        (Reg::Float(a), Reg::Float(b)) => floats(out).extend((0..n).map(|i| {
            let (x, y) = (at(a, i), at(b, i));
            x + (y - x) * u(i, 0)
        })),
        (Reg::Vec2(a), Reg::Vec2(b)) => vec2s(out).extend((0..n).map(|i| {
            let (x, y) = (at(a, i), at(b, i));
            x + (y - x) * Vec2::new(u(i, 0), u(i, 1))
        })),
        (Reg::Vec3(a), Reg::Vec3(b)) => vec3s(out).extend((0..n).map(|i| {
            let (x, y) = (at(a, i), at(b, i));
            x + (y - x) * Vec3::new(u(i, 0), u(i, 1), u(i, 2))
        })),
        (Reg::Vec4(a), Reg::Vec4(b)) => vec4s(out).extend((0..n).map(|i| {
            let (x, y) = (at(a, i), at(b, i));
            x + (y - x) * Vec4::new(u(i, 0), u(i, 1), u(i, 2), u(i, 3))
        })),
        _ => {}
    }
}

/// An array's size, element (index in `b`, clamped), sum or average.
fn array_op(op: ArrayOp, a: &Reg, b: &Reg, out: &mut Reg) {
    let n = a.len();
    match op {
        ArrayOp::Size => ints(out).push(n as i32),
        ArrayOp::Element => {
            let i = value_at(b, 0).as_i32().clamp(0, n.saturating_sub(1) as i32) as usize;
            let v = if n == 0 {
                zero(value_at(a, 0).ty())
            } else {
                value_at(a, i)
            };
            fill(out, v, 1);
        }
        ArrayOp::Sum | ArrayOp::Average => {
            let avg = op == ArrayOp::Average && n > 0;
            match a {
                Reg::Int(v) => {
                    let s: i64 = v.iter().map(|&x| x as i64).sum();
                    ints(out).push(if avg { (s / n as i64) as i32 } else { s as i32 });
                }
                Reg::Float(v) => {
                    let s: f32 = v.iter().sum();
                    floats(out).push(if avg { s / n as f32 } else { s });
                }
                Reg::Vec2(v) => {
                    let s: Vec2 = v.iter().sum();
                    vec2s(out).push(if avg { s / n as f32 } else { s });
                }
                Reg::Vec3(v) => {
                    let s: Vec3 = v.iter().sum();
                    vec3s(out).push(if avg { s / n as f32 } else { s });
                }
                Reg::Vec4(v) => {
                    let s: Vec4 = v.iter().sum();
                    vec4s(out).push(if avg { s / n as f32 } else { s });
                }
                _ => {}
            }
        }
    }
}

/// A number of a float or int column at element `e` (through its indices).
fn number_at(s: &Source, e: usize) -> f32 {
    let i = value_index(s.indices, e);
    match s.column {
        Some(Column::Float(v)) => i.and_then(|i| v.get(i)).copied().unwrap_or(0.0),
        Some(Column::Int(v)) => i.and_then(|i| v.get(i)).map(|&x| x as f32).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// `count` places on the mesh's polygons, spread evenly by area, or along its
/// curves by length (scaled by
/// `weight`, per face or per point), the same for the same seed (see
/// `Surface::scatter`).
fn scatter(own: &Surface, seed: u32, count: usize, weight: Option<&Source>) -> Vec<Loc> {
    if let Some(c) = weight.and_then(|w| w.colors) {
        return scatter_painted(own, seed, count, c);
    }
    let weight = |face: u32, points: &[u32]| match weight {
        None => 1.0,
        Some(w) if w.context == Context::Face => number_at(w, face as usize),
        Some(w) => points.iter().map(|&p| number_at(w, p as usize)).sum::<f32>() / points.len().max(1) as f32,
    };
    own.scatter(count, weight, |i, k| unit(seed, i, k))
}

/// `count` places weighted by Mesh Colors, by the value where each lands:
/// candidates spread by each polygon's area times its highest sample, each
/// kept as often as its value is to that highest, until there are enough
/// (the same for the same seed).
fn scatter_painted(own: &Surface, seed: u32, count: usize, c: &xms_geo::mesh_colors::MeshColors) -> Vec<Loc> {
    let faces = c.layout.faces();
    let mut highest = vec![0.0f32; faces];
    let mut samples = vec![];
    for (f, h) in highest.iter_mut().enumerate() {
        c.layout.samples(f, &mut samples);
        *h = samples
            .iter()
            .map(|&(s, _)| c.values.get(s).copied().unwrap_or(0.0))
            .fold(0.0, f32::max);
    }
    let by_highest = |face: u32, _: &[u32]| highest.get(face as usize).copied().unwrap_or(0.0);
    // Candidates numbered from 0: more of them make the first ones again, so
    // the places kept stay the same as more are asked for.
    let mut n = count.max(1) * 2;
    loop {
        let candidates = own.scatter(n, by_highest, |i, k| unit(seed, i, k));
        let mut w = Vec::with_capacity(8);
        let kept: Vec<Loc> = candidates
            .into_iter()
            .enumerate()
            .filter(|(i, l)| {
                let top = highest.get(l.face as usize).copied().unwrap_or(0.0);
                top > 0.0 && unit(seed, *i, 9) * top < c.value_with(l.face as usize, l.uv, &mut w)
            })
            .map(|(_, l)| l)
            .take(count)
            .collect();
        if kept.len() >= count || n >= count.max(1) * 256 {
            return kept;
        }
        n *= 4;
    }
}

/// An attribute at surface samples: a point's or a corner's weighted across the
/// sample's triangle, a face's that face's, the object's its one value. Numbers
/// and vectors are blended; a rotation blended and made unit again; ints and
/// bools take the nearest corner's.
fn at_location(own: &Surface, s: &Source, at: &[Loc], out: &mut Reg) {
    // Painted finer than the points: the samples where each place is (an
    // int's nearest).
    if let Some(c) = s.colors {
        let mut w = Vec::with_capacity(8);
        match s.column {
            Some(Column::Float(_)) => {
                floats(out).extend(at.iter().map(|l| c.value_with(l.face as usize, l.uv, &mut w)));
                return;
            }
            Some(Column::Int(_)) => {
                ints(out).extend(
                    at.iter()
                        .map(|l| c.nearest_with(l.face as usize, l.uv, &mut w).round() as i32),
                );
                return;
            }
            _ => {}
        }
    }
    // The elements a sample reads, with their weights.
    let elements = |l: &Loc| -> Vec<(usize, f32)> {
        let mut e = Vec::with_capacity(4);
        sample_elements(own, s.context, l, &mut e);
        e
    };
    fn get<T: Copy + Default>(v: &[T], ix: Option<&[u32]>, e: usize) -> T {
        value_index(ix, e).and_then(|i| v.get(i)).copied().unwrap_or_default()
    }
    let nearest = |l: &Loc| {
        let e = elements(l);
        let first = e.first().copied().unwrap_or((0, 0.0));
        e.iter().copied().fold(first, |b, x| if x.1 > b.1 { x } else { b }).0
    };
    let ix = s.indices;
    match s.column {
        Some(Column::Float(v)) => floats(out).extend(
            at.iter()
                .map(|l| elements(l).iter().map(|&(e, w)| get(v, ix, e) * w).sum::<f32>()),
        ),
        Some(Column::Vec2(v)) => vec2s(out).extend(at.iter().map(|l| {
            elements(l)
                .iter()
                .map(|&(e, w)| Vec2::from_array(get(v, ix, e)) * w)
                .sum::<Vec2>()
        })),
        Some(Column::Vec3(v)) => vec3s(out).extend(at.iter().map(|l| {
            elements(l)
                .iter()
                .map(|&(e, w)| Vec3::from_array(get(v, ix, e)) * w)
                .sum::<Vec3>()
        })),
        Some(Column::Vec4(v)) => vec4s(out).extend(at.iter().map(|l| {
            elements(l)
                .iter()
                .map(|&(e, w)| Vec4::from_array(get(v, ix, e)) * w)
                .sum::<Vec4>()
        })),
        Some(Column::Quat(v)) => quats(out).extend(at.iter().map(|l| {
            let q = elements(l)
                .iter()
                .map(|&(e, w)| Vec4::from_array(get(v, ix, e)) * w)
                .sum::<Vec4>();
            Quat::from_vec4(q).normalize()
        })),
        Some(Column::Int(v)) => ints(out).extend(at.iter().map(|l| get(v, ix, nearest(l)))),
        Some(Column::Bool(v)) => bools(out).extend(at.iter().map(|l| get(v, ix, nearest(l)))),
        Some(Column::Mat4(v)) => mat4s(out).extend(at.iter().map(|l| mat_of(get(v, ix, nearest(l))))),
        _ => {}
    }
}
