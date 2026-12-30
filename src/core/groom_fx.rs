//! The groom's effects on curves (`docs/groom.md`): Scraggle, a broad
//! smooth noise that breaks up the flow; Frizz, a fine fast jitter along
//! each curve. Each leaves the root where it is and fades in along the curve by
//! its Profile ramp; each curve's own randomness comes from its `id` (else
//! its number) and the Seed, so it stays the same curve's as the groom
//! changes.

use std::sync::Arc;

use glam::Vec3;

use crate::core::geo::{Attr, Column, Context, Geo, Role, Topology, POINTS};
use crate::core::geo_mesh::GeoMesh;
use crate::types::{EvalResult, Prim};
use xms_ice::ramp::{eval_sorted, Interp, Key, Ramp};

type V3 = [f32; 3];

/// Scraggle's settings.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Scraggle {
    /// How far the points move, at most.
    pub amount: f32,
    /// The noise's frequency, in waves per unit of the scene.
    pub frequency: f32,
    /// 1: neighbouring curves bend together; 0: each its own way.
    pub correlation: f32,
    /// The amount along the curve, root (0) to tip (1), times Amount.
    pub profile: Ramp<f32>,
    /// Each segment keeps its length (the curve bends, not stretches).
    pub preserve_length: bool,
    pub seed: u32,
    /// The Masking tab.
    pub mask: crate::core::groom_mask::Mask,
    /// Settings read per curve from an attribute (Amount, say).
    #[serde(skip_serializing_if = "crate::core::groom_mask::Maps::is_empty")]
    pub maps: crate::core::groom_mask::Maps,
}

impl Default for Scraggle {
    fn default() -> Self {
        Scraggle {
            amount: 0.05,
            frequency: 2.0,
            correlation: 0.8,
            profile: ramp(&[(0.0, 0.0), (1.0, 1.0)]),
            preserve_length: true,
            seed: 1,
            mask: Default::default(),
            maps: Default::default(),
        }
    }
}

/// Frizz's settings.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Frizz {
    /// How far the points move, at most, square to the curve.
    pub amount: f32,
    /// Waves per unit of a curve's length.
    pub frequency: f32,
    /// The amount along the curve, root (0) to tip (1), times Amount.
    pub profile: Ramp<f32>,
    /// The share of curves frizzed, 0 to 1.
    pub fraction: f32,
    pub preserve_length: bool,
    pub seed: u32,
    /// The Masking tab.
    pub mask: crate::core::groom_mask::Mask,
    /// Settings read per curve from an attribute (Amount, say).
    #[serde(skip_serializing_if = "crate::core::groom_mask::Maps::is_empty")]
    pub maps: crate::core::groom_mask::Maps,
}

impl Default for Frizz {
    fn default() -> Self {
        Frizz {
            amount: 0.01,
            frequency: 20.0,
            profile: ramp(&[(0.0, 0.0), (1.0, 1.0)]),
            fraction: 1.0,
            preserve_length: false,
            seed: 1,
            mask: Default::default(),
            maps: Default::default(),
        }
    }
}

/// A ramp through `keys` (position, value), smooth between them.
pub fn ramp(keys: &[(f32, f32)]) -> Ramp<f32> {
    Ramp {
        keys: keys.iter().map(|&(pos, value)| Key { pos, value }).collect(),
        interp: Interp::Smooth,
    }
}

/// A ramp's values at each of `t` (0 to 1), sorted once; 1 when it has no
/// keys.
pub fn ramp_at(r: &Ramp<f32>, t: &[f32]) -> Vec<f32> {
    let k = r.sorted();
    t.iter().map(|&t| eval_sorted(&k, r.interp, t).unwrap_or(1.0)).collect()
}

/// A number from 0 to 1 for `a` and `b`, the same each time.
pub fn hash01(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn len(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Each point's place along its curve, 0 at the root to 1 at the tip, by
/// length; and the curve's length.
pub fn along(pts: &[V3]) -> (Vec<f32>, f32) {
    let mut s = Vec::with_capacity(pts.len());
    let mut total = 0.0;
    for k in 0..pts.len() {
        if k > 0 {
            total += len(sub(pts[k], pts[k - 1]));
        }
        s.push(total);
    }
    let t = s.iter().map(|v| if total > 0.0 { v / total } else { 0.0 }).collect();
    (t, total)
}

/// The segments of `pts` set back to `lens` long, each keeping its
/// direction, from the root.
pub fn keep_lengths(pts: &mut [V3], lens: &[f32]) {
    for k in 1..pts.len() {
        let d = sub(pts[k], pts[k - 1]);
        let l = len(d);
        let d = if l > 1e-12 {
            [d[0] / l, d[1] / l, d[2] / l]
        } else {
            [0.0, 1.0, 0.0]
        };
        let w = lens[k - 1];
        pts[k] = [
            pts[k - 1][0] + d[0] * w,
            pts[k - 1][1] + d[1] * w,
            pts[k - 1][2] + d[2] * w,
        ];
    }
}

/// A curve turned rigidly about its root towards `normal` (the skin's there)
/// by `degrees`: its length and shape kept. Positive lifts it, stopping
/// upright (along the normal); negative lowers it, stopping flat (square to
/// the normal). How far it leans is read from root to tip.
pub fn lift(pts: &mut [V3], normal: V3, degrees: f32) {
    if pts.len() < 2 || degrees == 0.0 {
        return;
    }
    let root = glam::Vec3::from(pts[0]);
    let n = glam::Vec3::from(normal).normalize_or_zero();
    let d = (glam::Vec3::from(pts[pts.len() - 1]) - root).normalize_or_zero();
    if n == glam::Vec3::ZERO || d == glam::Vec3::ZERO {
        return;
    }
    // Upright (or straight down) it leans no way: lowered, it goes a way of
    // its own.
    let axis = Some(d.cross(n))
        .filter(|a| a.length_squared() > 1e-12)
        .unwrap_or_else(|| n.any_orthonormal_vector().cross(n));
    // How far from upright it is now, and so how far it can turn.
    let from_up = d.dot(n).clamp(-1.0, 1.0).acos();
    let a = degrees.to_radians();
    let turn = if a > 0.0 {
        a.min(from_up)
    } else {
        a.max(from_up - std::f32::consts::FRAC_PI_2).min(0.0)
    };
    let q = glam::Quat::from_axis_angle(axis.normalize(), turn);
    for p in pts.iter_mut().skip(1) {
        *p = (root + q * (glam::Vec3::from(*p) - root)).to_array();
    }
}

/// Lift's settings: curves turned rigidly about their roots, towards the
/// skin's normal or away from it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Lift {
    /// Degrees: positive towards the normal (stopping upright), negative
    /// towards the skin (stopping flat).
    pub degrees: f32,
    /// The Masking tab: each curve's lift times the mask at its root.
    pub mask: crate::core::groom_mask::Mask,
    /// Settings read per curve from an attribute (Amount, say).
    #[serde(skip_serializing_if = "crate::core::groom_mask::Maps::is_empty")]
    pub maps: crate::core::groom_mask::Maps,
}

impl Default for Lift {
    fn default() -> Self {
        Lift {
            degrees: 20.0,
            mask: Default::default(),
            maps: Default::default(),
        }
    }
}

/// How Length makes curves longer or shorter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LengthMode {
    /// The whole curve scaled about its root: its curls grow with it.
    #[default]
    Scale,
    /// The tip cut back, or carried on along its last direction: the shape
    /// kept as it is.
    TrimExtend,
}

/// Length's settings: each curve's length times Multiplier, or, as Variance
/// rises, times a value picked between Min and Max for it (by its id).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Length {
    pub mode: LengthMode,
    pub multiplier: f32,
    pub min: f32,
    pub max: f32,
    /// 0: every curve times Multiplier; 1: each times its own between Min
    /// and Max.
    pub variance: f32,
    pub seed: u32,
    /// The Masking tab: each curve's change times the mask at its root.
    pub mask: crate::core::groom_mask::Mask,
    /// Settings read per curve from an attribute (Amount, say).
    #[serde(skip_serializing_if = "crate::core::groom_mask::Maps::is_empty")]
    pub maps: crate::core::groom_mask::Maps,
}

impl Default for Length {
    fn default() -> Self {
        Length {
            mode: LengthMode::Scale,
            multiplier: 1.0,
            min: 0.8,
            max: 1.2,
            variance: 0.0,
            seed: 1,
            mask: Default::default(),
            maps: Default::default(),
        }
    }
}

/// `pts` resampled evenly into `n` points along the first `upto` of its
/// length (which may be more than it is: then on along its last segment).
fn along_to(pts: &[V3], upto: f32, n: usize) -> Vec<V3> {
    let mut acc = vec![0.0f32];
    for k in 1..pts.len() {
        acc.push(acc[k - 1] + len(sub(pts[k], pts[k - 1])));
    }
    let total = *acc.last().unwrap_or(&0.0);
    let last = pts.len() - 1;
    let dir = {
        let d = sub(pts[last], pts[last.saturating_sub(1)]);
        let l = len(d);
        if l > 1e-12 {
            [d[0] / l, d[1] / l, d[2] / l]
        } else {
            [0.0, 1.0, 0.0]
        }
    };
    (0..n)
        .map(|i| {
            let s = upto * i as f32 / (n - 1).max(1) as f32;
            if s >= total {
                let e = s - total;
                return [
                    pts[last][0] + dir[0] * e,
                    pts[last][1] + dir[1] * e,
                    pts[last][2] + dir[2] * e,
                ];
            }
            let k = acc.partition_point(|&a| a <= s).clamp(1, last);
            let t = if acc[k] > acc[k - 1] {
                (s - acc[k - 1]) / (acc[k] - acc[k - 1])
            } else {
                0.0
            };
            let (a, b) = (pts[k - 1], pts[k]);
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        })
        .collect()
}

/// A curve made `factor` times as long, by `mode`, its root kept.
pub fn lengthen(pts: &mut [V3], factor: f32, mode: LengthMode) {
    if pts.len() < 2 || (factor - 1.0).abs() < 1e-6 {
        return;
    }
    let f = factor.max(0.0);
    match mode {
        LengthMode::Scale => {
            let r = pts[0];
            for p in pts.iter_mut().skip(1) {
                for a in 0..3 {
                    p[a] = r[a] + (p[a] - r[a]) * f;
                }
            }
        }
        LengthMode::TrimExtend => {
            let (_, total) = along(pts);
            let out = along_to(pts, total * f, pts.len());
            pts.copy_from_slice(&out);
        }
    }
}

/// Length on the curves of `geo` (prim `prim` among `prims`), masked.
pub fn length_curves(geo: &Geo, prim: &Prim, prims: &[Prim], l: &Length) -> Geo {
    let mask = crate::core::groom_mask::values(&l.mask, geo, prim, prims);
    let map = l.maps.curves("multiplier", geo, prim, prims);
    let mut first = 0usize;
    let starts: Vec<usize> = match &geo.topology {
        Topology::Curves { counts, .. } => counts
            .iter()
            .map(|&n| {
                let s = first;
                first += n as usize;
                s
            })
            .collect(),
        _ => return geo.clone(),
    };
    each_curve(geo, |pts, _, c, id| {
        let r = l.min + (l.max - l.min) * hash01(id, l.seed ^ 0x1E9);
        let mult = l.multiplier * crate::core::groom_mask::at(&map, c);
        let f = mult + (r - mult) * l.variance.clamp(0.0, 1.0);
        let m = mask.as_ref().map_or(1.0, |m| m.get(starts[c]).copied().unwrap_or(1.0));
        lengthen(pts, 1.0 + (f - 1.0) * m, l.mode);
    })
}

/// Where each curve of `geo` starts among its points.
pub fn curve_starts(geo: &Geo) -> Vec<usize> {
    let Topology::Curves { counts, .. } = &geo.topology else {
        return vec![];
    };
    let mut first = 0usize;
    counts
        .iter()
        .map(|&n| {
            let s = first;
            first += n as usize;
            s
        })
        .collect()
}

/// Each curve's normal at its root: its `rootNormal`, else up.
pub fn root_normals(geo: &Geo) -> Vec<V3> {
    let n = geo.count(Context::Face);
    geo.attr(Context::Face, xms_geo::roots::ROOT_NORMAL)
        .and_then(|a| a.column.vec3s())
        .map(|v| (0..n).map(|c| v.get(c).copied().unwrap_or([0.0, 1.0, 0.0])).collect())
        .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; n])
}

/// Curves lifted by `degrees`, each curve's times `amount` (its mask at its
/// root, say).
pub fn lifted(geo: &Geo, degrees: f32, amount: impl Fn(usize, usize) -> f32 + Sync) -> Geo {
    let normals = root_normals(geo);
    let mut first = 0usize;
    let starts: Vec<usize> = match &geo.topology {
        Topology::Curves { counts, .. } => counts
            .iter()
            .map(|&n| {
                let s = first;
                first += n as usize;
                s
            })
            .collect(),
        _ => return geo.clone(),
    };
    each_curve(geo, |pts, _, c, _| {
        let k = amount(c, starts[c]);
        lift(pts, normals.get(c).copied().unwrap_or([0.0, 1.0, 0.0]), degrees * k);
    })
}

/// Bend: curves curled smoothly towards the skin (or away), each segment
/// turned a little more than the one before, as a hair bends under its
/// weight; where along it the bend happens set by a profile.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Bend {
    /// Degrees the tip turns in all: positive towards the skin, negative
    /// away from it.
    pub degrees: f32,
    /// How much of the bend is done by each place along the curve, root at
    /// 0, tip at 1, from 0 to 1: a straight ramp bends evenly.
    pub profile: Ramp<f32>,
    /// Each curve's bend varied at random by up to this share.
    pub variance: f32,
    pub seed: u32,
    /// The Masking tab: each curve's bend times the mask at its root.
    pub mask: crate::core::groom_mask::Mask,
    /// Settings read per curve from an attribute (Amount, say).
    #[serde(skip_serializing_if = "crate::core::groom_mask::Maps::is_empty")]
    pub maps: crate::core::groom_mask::Maps,
}

impl Default for Bend {
    fn default() -> Self {
        Bend {
            degrees: 45.0,
            profile: ramp(&[(0.0, 0.0), (1.0, 1.0)]),
            variance: 0.0,
            seed: 1,
            mask: Default::default(),
            maps: Default::default(),
        }
    }
}

/// One curve bent by `degrees` towards the skin (`normal` at its root),
/// `done[k]` (0 to 1) of the bend done by segment `k`'s end: each segment
/// turned towards the skin (along -normal; away for negative degrees) in
/// the plane of itself and the normal, by its share, stopping when it points
/// straight there; the lengths kept. As each segment turns in its own
/// plane, hairs side by side (a clump's, a curl's) bend alike, with no
/// twist. A segment along the normal turns along `tangent`.
pub fn bend(pts: &mut [V3], normal: V3, tangent: V3, degrees: f32, done: &[f32]) {
    if pts.len() < 2 || degrees == 0.0 {
        return;
    }
    let n = Vec3::from(normal).normalize_or(Vec3::Y);
    let to = if degrees > 0.0 { -n } else { n };
    let side = {
        let t = Vec3::from(tangent);
        (t - n * t.dot(n)).normalize_or(n.any_orthonormal_vector())
    };
    let segs: Vec<Vec3> = pts.windows(2).map(|w| Vec3::from(w[1]) - Vec3::from(w[0])).collect();
    let mut at = Vec3::from(pts[0]);
    for (k, s) in segs.iter().enumerate() {
        let len = s.length();
        if len <= 1e-12 {
            pts[k + 1] = at.to_array();
            continue;
        }
        let d = *s / len;
        let share = done.get(k + 1).copied().unwrap_or(1.0);
        let want = (degrees.abs() * share).to_radians();
        // How far it is from pointing at the skin, and about what to turn.
        let left = d.dot(to).clamp(-1.0, 1.0).acos();
        let mut axis = d.cross(to);
        if axis.length_squared() < 1e-10 {
            // Along the normal: turn towards the tangent's side first.
            axis = d.cross(side);
        }
        let turn = glam::Quat::from_axis_angle(axis.normalize_or(Vec3::X), want.min(left));
        at += turn * d * len;
        pts[k + 1] = at.to_array();
    }
}

/// Bend on the curves of `geo` (prim `prim` among `prims`), masked.
pub fn bend_curves(geo: &Geo, prim: &Prim, prims: &[Prim], b: &Bend) -> Geo {
    let mask = crate::core::groom_mask::values(&b.mask, geo, prim, prims);
    let map = b.maps.curves("degrees", geo, prim, prims);
    let normals = root_normals(geo);
    let tangents: Vec<V3> = geo
        .attr(Context::Face, xms_geo::roots::ROOT_TANGENT)
        .and_then(|a| a.column.vec3s())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let starts = curve_starts(geo);
    each_curve(geo, |pts, _, c, id| {
        let m = mask
            .as_ref()
            .map_or(1.0, |m| starts.get(c).and_then(|s| m.get(*s)).copied().unwrap_or(1.0));
        let vary = 1.0 - b.variance.clamp(0.0, 1.0) * hash01(id, b.seed ^ 0xBE);
        let (t, _) = along(pts);
        let done = ramp_at(&b.profile, &t);
        bend(
            pts,
            normals.get(c).copied().unwrap_or([0.0, 1.0, 0.0]),
            tangents.get(c).copied().unwrap_or([1.0, 0.0, 0.0]),
            b.degrees * crate::core::groom_mask::at(&map, c) * m * vary,
            &done,
        );
    })
}

/// Lift on the curves of `geo` (prim `prim` among `prims`), masked.
pub fn lift_curves(geo: &Geo, prim: &Prim, prims: &[Prim], l: &Lift) -> Geo {
    let mask = crate::core::groom_mask::values(&l.mask, geo, prim, prims);
    let map = l.maps.curves("degrees", geo, prim, prims);
    lifted(geo, l.degrees, |c, root| {
        mask.as_ref().map_or(1.0, |m| m.get(root).copied().unwrap_or(1.0)) * crate::core::groom_mask::at(&map, c)
    })
}

/// `geo`'s curves, each changed by `f` (its points, its frames along it,
/// its number and its random id); the root put back where it was.
pub fn each_curve(geo: &Geo, f: impl Fn(&mut [V3], &[[V3; 3]], usize, u32) + Sync) -> Geo {
    each_curve_with(geo, |pts, fr, c, id| f(pts, fr, c, id)).0
}

/// `each_curve`, `f` also giving something back for each curve (its clump,
/// say): the curves' in order, `T::default()` for those too short to run.
/// The curves run at once, on all the machine's cores.
pub fn each_curve_with<T: Send + Default + Clone>(
    geo: &Geo,
    f: impl Fn(&mut [V3], &[[V3; 3]], usize, u32) -> T + Sync,
) -> (Geo, Vec<T>) {
    use rayon::prelude::*;
    let Topology::Curves { counts, .. } = &geo.topology else {
        return (geo.clone(), vec![]);
    };
    let frames = xms_geo::roots::frames_along(geo).unwrap_or_default();
    let ids = geo
        .attr(Context::Face, "id")
        .and_then(|a| a.column.ints())
        .map(|v| v.to_vec());
    let mut pts = geo.points().to_vec();
    // Each curve's own points, to work on apart.
    let mut curves: Vec<(usize, usize, &mut [V3])> = Vec::with_capacity(counts.len());
    let mut rest: &mut [V3] = &mut pts;
    let mut first = 0usize;
    for (c, &n) in counts.iter().enumerate() {
        let n = (n as usize).min(rest.len());
        let (here, after) = std::mem::take(&mut rest).split_at_mut(n);
        rest = after;
        curves.push((c, first, here));
        first += n;
    }
    let mut out_t = vec![T::default(); counts.len()];
    let got: Vec<(usize, T)> = curves
        .into_par_iter()
        .filter(|(_, _, p)| p.len() >= 2)
        .map(|(c, start, p)| {
            let id = ids.as_ref().and_then(|v| v.get(c)).map_or(c as u32, |&i| i as u32);
            let root = p[0];
            let fr = frames.get(start..start + p.len()).unwrap_or(&[]);
            let t = f(p, fr, c, id);
            p[0] = root;
            (c, t)
        })
        .collect();
    for (c, t) in got {
        out_t[c] = t;
    }
    let mut out = geo.clone();
    out.set(
        Context::Point,
        POINTS,
        Attr::new(Column::Vec3(Arc::new(pts)), Role::Point),
    );
    (out, out_t)
}

/// The scene with `f` run on each curves prim (given the prim and the
/// scene's prims; the picked ones when its Prims Location picks some).
pub fn on_curves(input: &EvalResult, f: impl Fn(&Geo, &Prim, &[Prim]) -> Geo) -> EvalResult {
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    let any_picked = prims.iter().any(|p| p.picked);
    EvalResult::Named(
        prims
            .iter()
            .map(|p| {
                if any_picked && !p.picked {
                    return p.clone();
                }
                let geo = crate::core::paint::geo_of(p);
                if !matches!(geo.topology, Topology::Curves { .. }) {
                    return p.clone();
                }
                let out = f(&geo, p, prims);
                Prim {
                    mesh: Arc::new(out.to_mesh()),
                    geo: Some(Arc::new(out)),
                    ..p.clone()
                }
            })
            .collect(),
    )
}

fn noise3(p: V3) -> V3 {
    use xms_ice::noise::perlin;
    [
        perlin(p),
        perlin([p[0] + 31.4, p[1] - 17.2, p[2] + 5.9]),
        perlin([p[0] - 12.7, p[1] + 43.1, p[2] - 28.3]),
    ]
}

/// Scraggle on a curves geometry: each point moved by a smooth 3D noise of
/// where it is (each curve's own part of it as Correlation falls), more
/// towards the tip.
pub fn scraggle(geo: &Geo, s: &Scraggle) -> Geo {
    scraggle_mapped(geo, s, &None)
}

/// `scraggle`, each curve's Amount times its value in `amount` (its map).
pub fn scraggle_mapped(geo: &Geo, s: &Scraggle, amount: &Option<Vec<f32>>) -> Geo {
    each_curve(geo, |pts, _, c, id| {
        let a = s.amount * crate::core::groom_mask::at(amount, c);
        let lens: Vec<f32> = pts.windows(2).map(|w| len(sub(w[1], w[0]))).collect();
        let (t, _) = along(pts);
        let w = ramp_at(&s.profile, &t);
        let own = (1.0 - s.correlation.clamp(0.0, 1.0)) * 100.0;
        let o = [
            hash01(id, s.seed) * own,
            hash01(id, s.seed ^ 0x51) * own,
            hash01(id, s.seed ^ 0xA7) * own,
        ];
        let seed = s.seed as f32 * 7.31;
        for (k, p) in pts.iter_mut().enumerate() {
            let w = a * w[k];
            let q = [
                p[0] * s.frequency + o[0] + seed,
                p[1] * s.frequency + o[1],
                p[2] * s.frequency + o[2],
            ];
            let d = noise3(q);
            for a in 0..3 {
                p[a] += d[a] * w;
            }
        }
        if s.preserve_length {
            keep_lengths(pts, &lens);
        }
    })
}

/// Frizz on a curves geometry: the curves it picks (Fraction of them) each
/// jittered square to itself, by a noise along its length, more towards the
/// tip.
pub fn frizz(geo: &Geo, f: &Frizz) -> Geo {
    frizz_mapped(geo, f, &None)
}

/// `frizz`, each curve's Amount times its value in `amount` (its map).
pub fn frizz_mapped(geo: &Geo, f: &Frizz, amount: &Option<Vec<f32>>) -> Geo {
    each_curve(geo, |pts, frames, c, id| {
        let a = f.amount * crate::core::groom_mask::at(amount, c);
        if hash01(id, f.seed ^ 0xF5) >= f.fraction {
            return;
        }
        let lens: Vec<f32> = pts.windows(2).map(|w| len(sub(w[1], w[0]))).collect();
        let (t, total) = along(pts);
        let w = ramp_at(&f.profile, &t);
        let (h1, h2) = (hash01(id, f.seed) * 1000.0, hash01(id, f.seed ^ 0x3C) * 1000.0);
        for (k, p) in pts.iter_mut().enumerate() {
            let Some(fr) = frames.get(k) else { continue };
            let w = a * w[k];
            let s = t[k] * total * f.frequency;
            let a = xms_ice::noise::perlin([s, h1, 0.5]);
            let b = xms_ice::noise::perlin([s, h2, 7.5]);
            for i in 0..3 {
                p[i] += (fr[1][i] * a + fr[2][i] * b) * w;
            }
        }
        if f.preserve_length {
            keep_lengths(pts, &lens);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of upright curves, 2 long, of 21 points.
    fn row() -> Geo {
        let mut p = vec![];
        for c in 0..10 {
            for k in 0..21 {
                p.push([c as f32 * 0.1, k as f32 * 0.1, 0.0]);
            }
        }
        let mut g = Geo::from_points(p);
        g.topology = Topology::curves(
            vec![21; 10],
            xms_geo::CurveBasis::Linear,
            xms_geo::CurveWrap::Nonperiodic,
        );
        g
    }

    fn curve(g: &Geo, c: usize) -> &[V3] {
        &g.points()[c * 21..(c + 1) * 21]
    }

    /// Roots stay; the tips move; with Preserve Length, each segment keeps
    /// its length; the same settings give the same curves.
    #[test]
    fn scraggle_keeps_roots_and_lengths() {
        let g = row();
        let s = Scraggle {
            amount: 0.3,
            ..Default::default()
        };
        let out = scraggle(&g, &s);
        for c in 0..10 {
            assert_eq!(curve(&out, c)[0], curve(&g, c)[0]);
            for w in curve(&out, c).windows(2) {
                assert!((len(sub(w[1], w[0])) - 0.1).abs() < 1e-4);
            }
        }
        assert!(len(sub(curve(&out, 3)[20], curve(&g, 3)[20])) > 1e-3, "the tip moved");
        assert_eq!(scraggle(&g, &s).points(), out.points());
    }

    /// Frizz with Fraction 0.5 frizzes some curves and not others; at the
    /// root (a Profile at 0 there) nothing moves.
    #[test]
    fn frizz_picks_its_curves() {
        let g = row();
        let f = Frizz {
            amount: 0.05,
            fraction: 0.5,
            ..Default::default()
        };
        let out = frizz(&g, &f);
        let moved = (0..10).filter(|&c| curve(&out, c) != curve(&g, c)).count();
        assert!(moved > 0 && moved < 10, "{moved}");
        for c in 0..10 {
            assert_eq!(curve(&out, c)[0], curve(&g, c)[0]);
        }
    }

    /// Lift turns a curve rigidly: its length kept, its root kept; it stops
    /// upright, and lowered it stops flat.
    #[test]
    fn lift_is_rigid() {
        let lying: Vec<V3> = (0..5).map(|k| [k as f32 * 0.25, 0.0, 0.0]).collect();
        let lens = |p: &[V3]| p.windows(2).map(|w| len(sub(w[1], w[0]))).collect::<Vec<_>>();
        let mut p = lying.clone();
        lift(&mut p, [0.0, 1.0, 0.0], 45.0);
        assert_eq!(p[0], [0.0; 3]);
        assert!((p[4][0] - p[4][1]).abs() < 1e-5, "45 degrees: {:?}", p[4]);
        for (a, b) in lens(&p).iter().zip(lens(&lying)) {
            assert!((a - b).abs() < 1e-5);
        }
        let mut up = lying.clone();
        lift(&mut up, [0.0, 1.0, 0.0], 200.0);
        assert!(
            up[4][0].abs() < 1e-5 && (up[4][1] - 1.0).abs() < 1e-5,
            "upright: {:?}",
            up[4]
        );
        let mut down = up.clone();
        lift(&mut down, [0.0, 1.0, 0.0], -200.0);
        assert!(down[4][1].abs() < 1e-5, "flat: {:?}", down[4]);
    }

    /// Length: Scale grows the whole curve about its root; Trim/Extend
    /// keeps its shape, cutting the tip back or carrying it on; the root
    /// stays; the point count stays.
    #[test]
    fn length_both_ways() {
        let bent: Vec<V3> = vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
        let total = |p: &[V3]| along(p).1;
        let mut s = bent.clone();
        lengthen(&mut s, 2.0, LengthMode::Scale);
        assert_eq!(s[2], [2.0, 2.0, 0.0]);
        let mut t = bent.clone();
        lengthen(&mut t, 0.5, LengthMode::TrimExtend);
        assert_eq!(t.len(), 3);
        assert!(
            (total(&t) - 1.0).abs() < 1e-5 && (t[2][1] - 1.0).abs() < 1e-5 && t[2][0].abs() < 1e-5,
            "{t:?}"
        );
        let mut e = bent.clone();
        lengthen(&mut e, 1.5, LengthMode::TrimExtend);
        // The tip carried on along its last direction, to 3 along the
        // curve as drawn.
        assert!((e[2][0] - 2.0).abs() < 1e-4 && (e[2][1] - 1.0).abs() < 1e-4, "{e:?}");
        assert_eq!(e[0], [0.0; 3]);
    }

    /// Bend turns the tip by the degrees asked, towards the skin, and keeps
    /// the curve's length.
    #[test]
    fn bend_curls_towards_the_skin() {
        let mut pts: Vec<V3> = (0..5).map(|k| [0.0, k as f32 * 0.25, 0.0]).collect();
        let done = [0.0, 0.25, 0.5, 0.75, 1.0];
        bend(&mut pts, [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 90.0, &done);
        let last = Vec3::from(pts[4]) - Vec3::from(pts[3]);
        assert!(
            last.normalize().dot(Vec3::Y).abs() < 1e-3,
            "tip square to the normal: {last:?}"
        );
        let length: f32 = pts
            .windows(2)
            .map(|w| Vec3::from(w[1]).distance(Vec3::from(w[0])))
            .sum();
        assert!((length - 1.0).abs() < 1e-4);
        assert!(pts[4][1] < 1.0);
    }
}
