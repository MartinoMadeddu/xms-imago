//! Wrap: a base mesh's topology fitted onto a scan, as R3DS Wrap does it, in
//! three operators.
//!
//! 1. **Wrap Landmarks.** Pairs of points: a point of the Base and the place
//!    on the Scan it goes to. Found by shape (the Base aligned onto the Scan
//!    as a whole for the search only, points spread evenly over it, each
//!    paired with the nearest place on the Scan), set by hand in the Viewer,
//!    or found and then corrected there.
//! 2. **Align Scan.** The Scan moved, turned and scaled onto the Base by the
//!    landmarks (a similarity, least squares): the Base stays where it is
//!    and at its size.
//! 3. **Wrap.** The Base bent through the landmarks (a radial basis
//!    function, r, with an affine part), then passes of closest points on
//!    the Scan, the pull smoothed over the Base's own surface: very smooth at
//!    first (Stiffness), less at each pass, the last ones following the
//!    scan's detail (Detail). Points farther than Reach from the scan, or
//!    facing away from it, are carried by their neighbours; landmarks stay
//!    where they are.
//!
//! Everything is in the world: the base where it is drawn, the scan likewise.
//! The result has the base's topology, texture coordinates and every other
//! channel: only its points move.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use glam::{Mat3, Mat4, Quat, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use xms_ice::spatial::{closest_on_triangle, Aabb, Bvh, KdPointTree};

use crate::types::MeshData;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WrapSettings {
    /// Fitting passes.
    pub iterations: u32,
    /// How smooth the first passes keep the base (0 to 1): 1, the base bends
    /// as a whole at first; 0, every point goes its own way from the start.
    pub stiffness: f32,
    /// How closely the last passes follow the scan (0 to 1): 1, onto it.
    pub detail: f32,
    /// Base points farther than this from the scan are carried by their
    /// neighbours rather than pulled; 0: no limit. In the scene's units.
    pub reach: f32,
    /// The Base moved, turned and scaled onto the Scan first, and landmarks
    /// found when none come in: Wrap as it was before Wrap Landmarks and
    /// Align Scan. On in graphs saved then, off for a new Wrap.
    #[serde(default = "saved_before")]
    pub align: bool,
    /// With `align` and no landmarks coming in: how many are found.
    pub landmarks: u32,
}

fn saved_before() -> bool {
    true
}

impl Default for WrapSettings {
    fn default() -> Self {
        WrapSettings {
            iterations: 12,
            stiffness: 0.8,
            detail: 0.9,
            reach: 0.0,
            align: false,
            landmarks: 32,
        }
    }
}

impl WrapSettings {
    /// What the fit depends on.
    pub fn key(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// A landmark of a fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Landmark {
    /// The base point.
    pub vertex: u32,
    /// Where that point was once the base was aligned.
    pub from: Vec3,
    /// Where it goes on the scan.
    pub at: Vec3,
    /// Came in (Wrap Landmarks), not found by Wrap itself.
    pub moved: bool,
    /// How far the fitted point ended from `at`.
    pub error: f32,
}

/// What a wrap made.
#[derive(Clone, Debug)]
pub struct Fit {
    /// The base, its points on the scan.
    pub mesh: MeshData,
    pub landmarks: Vec<Landmark>,
    /// Mean distance from the fitted points to the scan.
    pub mean_error: f32,
}

// ---------------------------------------------------------------- the scan

/// The scan's triangles and a BVH over them, for nearest points.
struct Scan {
    tris: Vec<[Vec3; 3]>,
    normals: Vec<Vec3>,
    bvh: Option<Bvh>,
}

impl Scan {
    fn new(m: &MeshData) -> Scan {
        let v = |i: u32| Vec3::from(m.vertices.get(i as usize).copied().unwrap_or([0.0; 3]));
        let tris: Vec<[Vec3; 3]> = m
            .indices
            .chunks_exact(3)
            .map(|t| [v(t[0]), v(t[1]), v(t[2])])
            .filter(|t| (t[1] - t[0]).cross(t[2] - t[0]).length_squared() > 0.0)
            .collect();
        let normals = tris
            .iter()
            .map(|t| (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero())
            .collect();
        let boxes: Vec<Aabb> = tris.iter().map(|t| Aabb::around(t)).collect();
        // No lock is held while it builds (in parallel).
        let bvh = Bvh::build(&boxes);
        Scan { tris, normals, bvh }
    }

    fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// The scan's point nearest `p` and its face's normal, within `limit`
    /// (0 or less: anywhere).
    fn closest(&self, p: Vec3, limit: f32) -> Option<(Vec3, Vec3)> {
        let bvh = self.bvh.as_ref()?;
        let mut best = if limit > 0.0 { limit * limit } else { f32::INFINITY };
        let mut hit = None;
        bvh.nearest(p, &mut best, |i, best| {
            let t = &self.tris[i as usize];
            let w = closest_on_triangle(p, t[0], t[1], t[2]);
            let q = t[0] * w[0] + t[1] * w[1] + t[2] * w[2];
            let d = q.distance_squared(p);
            if d < *best {
                *best = d;
                hit = Some((q, self.normals[i as usize]));
            }
        });
        hit
    }
}

// ---------------------------------------------------------------- linear algebra

/// Eigenvalues and eigenvectors (columns of `v`) of a symmetric matrix, by
/// Jacobi rotations; largest first.
fn eigen_sym<const N: usize>(mut a: [[f64; N]; N]) -> ([f64; N], [[f64; N]; N]) {
    let mut v = [[0.0; N]; N];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..64 {
        let mut off = 0.0;
        for i in 0..N {
            for j in i + 1..N {
                off += a[i][j] * a[i][j];
            }
        }
        if off < 1e-22 {
            break;
        }
        for p in 0..N {
            for q in p + 1..N {
                if a[p][q].abs() < 1e-30 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..N {
                    let (akp, akq) = (a[k][p], a[k][q]);
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..N {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for row in v.iter_mut() {
                    let (vkp, vkq) = (row[p], row[q]);
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..N).collect();
    order.sort_by(|&x, &y| a[y][y].total_cmp(&a[x][x]));
    let mut vals = [0.0; N];
    let mut vecs = [[0.0; N]; N];
    for (k, &o) in order.iter().enumerate() {
        vals[k] = a[o][o];
        for r in 0..N {
            vecs[r][k] = v[r][o];
        }
    }
    (vals, vecs)
}

/// The centre and covariance of points.
fn moments(points: &[Vec3]) -> (Vec3, [[f64; 3]; 3]) {
    let n = points.len().max(1) as f64;
    let c = points.iter().fold(glam::DVec3::ZERO, |a, p| a + p.as_dvec3()) / n;
    let mut cov = [[0.0; 3]; 3];
    for p in points {
        let d = p.as_dvec3() - c;
        let d = [d.x, d.y, d.z];
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j] / n;
            }
        }
    }
    (c.as_vec3(), cov)
}

fn axes_of(cov: [[f64; 3]; 3]) -> (Mat3, f64) {
    let (vals, v) = eigen_sym(cov);
    let col = |k: usize| Vec3::new(v[0][k] as f32, v[1][k] as f32, v[2][k] as f32);
    let (a, b) = (col(0), col(1));
    // Right-handed.
    (Mat3::from_cols(a, b, a.cross(b)), vals.iter().sum())
}

/// The similarity (scale, rotation, translation) best taking `a` onto `b`,
/// pairs in order: Umeyama's, the rotation by Horn's quaternion.
fn similarity(a: &[Vec3], b: &[Vec3]) -> Mat4 {
    best_fit(a, b, true)
}

/// The move, turn and (when `scaled`) uniform scale best taking `a` onto `b`,
/// pairs in order, least squares. One pair: a move. Two: the move, the turn
/// of one's span onto the other's and the ratio of their lengths.
pub fn best_fit(a: &[Vec3], b: &[Vec3], scaled: bool) -> Mat4 {
    let n = a.len().min(b.len());
    if n == 0 {
        return Mat4::IDENTITY;
    }
    if n < 3 {
        let (ca, cb) = (
            a[..n].iter().sum::<Vec3>() / n as f32,
            b[..n].iter().sum::<Vec3>() / n as f32,
        );
        let (mut r, mut k) = (Quat::IDENTITY, 1.0);
        if n == 2 {
            let (da, db) = (a[1] - a[0], b[1] - b[0]);
            if da.length() > 1e-12 && db.length() > 1e-12 {
                r = Quat::from_rotation_arc(da.normalize(), db.normalize());
                if scaled {
                    k = db.length() / da.length();
                }
            }
        }
        return Mat4::from_translation(cb)
            * Mat4::from_quat(r)
            * Mat4::from_scale(Vec3::splat(k))
            * Mat4::from_translation(-ca);
    }
    let (ca, _) = moments(&a[..n]);
    let (cb, _) = moments(&b[..n]);
    let mut m = [[0.0f64; 3]; 3];
    let mut aa = 0.0f64;
    for k in 0..n {
        let x = (a[k] - ca).as_dvec3();
        let y = (b[k] - cb).as_dvec3();
        let (x3, y3) = ([x.x, x.y, x.z], [y.x, y.y, y.z]);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += x3[i] * y3[j];
            }
        }
        aa += x.length_squared();
    }
    let (sxx, sxy, sxz) = (m[0][0], m[0][1], m[0][2]);
    let (syx, syy, syz) = (m[1][0], m[1][1], m[1][2]);
    let (szx, szy, szz) = (m[2][0], m[2][1], m[2][2]);
    let nm = [
        [sxx + syy + szz, syz - szy, szx - sxz, sxy - syx],
        [syz - szy, sxx - syy - szz, sxy + syx, szx + sxz],
        [szx - sxz, sxy + syx, -sxx + syy - szz, syz + szy],
        [sxy - syx, szx + sxz, syz + szy, -sxx - syy + szz],
    ];
    let (_, v) = eigen_sym(nm);
    let q = Quat::from_xyzw(v[1][0] as f32, v[2][0] as f32, v[3][0] as f32, v[0][0] as f32).normalize();
    let mut ry = 0.0f64;
    for k in 0..n {
        ry += (q * (a[k] - ca)).as_dvec3().dot((b[k] - cb).as_dvec3());
    }
    let s = if !scaled {
        1.0
    } else if aa > 0.0 {
        (ry / aa).max(1e-6) as f32
    } else {
        1.0
    };
    Mat4::from_translation(cb) * Mat4::from_quat(q) * Mat4::from_scale(Vec3::splat(s)) * Mat4::from_translation(-ca)
}

/// Every `n`th point, about `count` of them.
fn sample(points: &[Vec3], count: usize) -> Vec<Vec3> {
    let step = (points.len() / count.max(1)).max(1);
    points.iter().step_by(step).copied().collect()
}

/// The scan's points inside the box around `base`, grown by a twentieth of
/// its size: the part of the scan the base is meant to cover.
fn covered(base: &[Vec3], scan_points: &[Vec3]) -> Vec<Vec3> {
    let (lo, hi) = base
        .iter()
        .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
    let pad = (hi - lo) * 0.05;
    let (lo, hi) = (lo - pad, hi + pad);
    scan_points
        .iter()
        .filter(|p| p.cmpge(lo).all() && p.cmple(hi).all())
        .copied()
        .collect()
}

/// How far, on average, the base's points are from the scan, and the
/// scan's points around the base from the base (both ways, so a base shrunk
/// onto a part of the scan scores badly, and a base that is a part of the
/// scan, a head of a bust, is scored on that part only).
fn mismatch(base: &[Vec3], scan: &Scan, scan_points: &[Vec3]) -> f32 {
    let one: f32 = base
        .par_iter()
        .map(|p| scan.closest(*p, 0.0).map(|(q, _)| q.distance(*p)).unwrap_or(0.0))
        .sum::<f32>()
        / base.len().max(1) as f32;
    let near = covered(base, scan_points);
    if near.is_empty() {
        return f32::MAX;
    }
    let tree = KdPointTree::build(&base.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    let mut out = vec![];
    let mut two = 0.0;
    for p in &near {
        tree.near(p.to_array(), 1, 0.0, &mut out);
        two += out.first().map(|x| x.1).unwrap_or(0.0);
    }
    one + two / near.len() as f32
}

/// Closest points both ways, a similarity at a time: each base point to the
/// scan, and each scan point around the base to the base's nearest point.
/// The worst fifth of the pairs are left out, so what one has and the other
/// has not (hair, shoulders, an open neck) does not pull.
fn refine(mut m: Mat4, base: &[Vec3], scan: &Scan, scan_points: &[Vec3], rounds: usize) -> Mat4 {
    for _ in 0..rounds {
        let moved: Vec<Vec3> = base.iter().map(|p| m.transform_point3(*p)).collect();
        let mut pairs: Vec<(f32, usize, Vec3)> = moved
            .par_iter()
            .enumerate()
            .filter_map(|(k, p)| scan.closest(*p, 0.0).map(|(q, _)| (q.distance_squared(*p), k, q)))
            .collect();
        let tree = KdPointTree::build(&moved.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        let mut out = vec![];
        for q in covered(&moved, scan_points) {
            tree.near(q.to_array(), 1, 0.0, &mut out);
            if let Some(&(k, d)) = out.first() {
                pairs.push((d * d, k as usize, q));
            }
        }
        if pairs.len() < 3 {
            break;
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        pairs.truncate(pairs.len() * 4 / 5);
        let a: Vec<Vec3> = pairs.iter().map(|x| moved[x.1]).collect();
        let b: Vec<Vec3> = pairs.iter().map(|x| x.2).collect();
        let step = similarity(&a, &b);
        m = step * m;
        if step.abs_diff_eq(Mat4::IDENTITY, 1e-6) {
            break;
        }
    }
    m
}

/// The base onto the scan as a whole, or onto the part of it the base is
/// (a head onto a bust): its own orientation and the four right-handed ways
/// its principal axes can meet the scan's, each at the scan's size and at
/// smaller sizes set against the scan's top, each refined a little; the best
/// is refined to the end.
fn align(base: &[Vec3], scan: &Scan, scan_vertices: &[Vec3]) -> Mat4 {
    if base.len() < 3 || scan_vertices.len() < 3 {
        return Mat4::IDENTITY;
    }
    let (cb, covb) = moments(base);
    let (cs, covs) = moments(scan_vertices);
    let (ab, tb) = axes_of(covb);
    let (as_, ts) = axes_of(covs);
    let whole = if tb > 0.0 { (ts / tb).sqrt() as f32 } else { 1.0 };
    let probe = sample(base, 400);
    let scan_probe = sample(scan_vertices, 2000);
    let bounds = |pts: &[Vec3]| {
        pts.iter()
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| {
                (lo.min(*p), hi.max(*p))
            })
    };
    let (slo, shi) = bounds(scan_vertices);
    let mut rotations = vec![(Mat3::IDENTITY, true)];
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let flip = Mat3::from_diagonal(Vec3::new(x, y, x * y));
        rotations.push((as_ * flip * ab.transpose(), false));
    }
    let mut tries: Vec<(Mat4, bool)> = vec![];
    for (r, own) in rotations {
        tries.push((
            Mat4::from_translation(cs)
                * Mat4::from_mat3(r)
                * Mat4::from_scale(Vec3::splat(whole))
                * Mat4::from_translation(-cb),
            own,
        ));
        // A part of the scan: the base's height a share of the scan's,
        // its top at the scan's top, centred on the scan's top slab.
        let turned: Vec<Vec3> = base.iter().map(|p| r * *p).collect();
        let (blo, bhi) = bounds(&turned);
        let height = (bhi.y - blo.y).max(1e-9);
        for share in [0.8f32, 0.65, 0.5, 0.4] {
            let k = (shi.y - slo.y) * share / height;
            let top = shi.y - (shi.y - slo.y) * share;
            let slab: Vec<Vec3> = scan_vertices.iter().filter(|p| p.y >= top).copied().collect();
            let (c, _) = moments(&slab);
            let bc = (blo + bhi) * 0.5;
            let at = Vec3::new(c.x, shi.y - (bhi.y - bc.y) * k, c.z);
            tries.push((
                Mat4::from_translation(at)
                    * Mat4::from_scale(Vec3::splat(k))
                    * Mat4::from_mat3(r)
                    * Mat4::from_translation(-r.inverse() * bc),
                own,
            ));
        }
    }
    // Relative to the size the base is placed at: a base shrunk onto a
    // small part of the scan fits it closely, but no better for its size.
    let score = |m: &Mat4| {
        let moved: Vec<Vec3> = probe.iter().map(|p| m.transform_point3(*p)).collect();
        let (lo, hi) = bounds(&moved);
        mismatch(&moved, scan, &scan_probe) / (hi - lo).length().max(1e-9)
    };
    let tried: Vec<(f32, Mat4, bool)> = tries
        .into_iter()
        .map(|(m, own)| {
            let m = refine(m, &probe, scan, &scan_probe, 8);
            (score(&m), m, own)
        })
        .collect();
    let best = tried.iter().map(|t| t.0).fold(f32::MAX, f32::min);
    // The base's own orientation when it fits nearly as well.
    let pick = tried
        .iter()
        .filter(|t| t.2 && t.0 <= best * 1.15)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .or_else(|| tried.iter().min_by(|a, b| a.0.total_cmp(&b.0)))
        .unwrap();
    refine(pick.1, &sample(base, 3000), scan, &sample(scan_vertices, 6000), 30)
}

// ---------------------------------------------------------------- the base

/// Base points welded where they share a position (seams of texture
/// coordinates split points): each point's weld, and each weld's neighbours.
struct Welded {
    of: Vec<u32>,
    first: Vec<u32>,
    neighbours: Vec<Vec<u32>>,
}

fn weld(m: &MeshData) -> Welded {
    let mut index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut of = Vec::with_capacity(m.vertices.len());
    let mut first = vec![];
    for (i, v) in m.vertices.iter().enumerate() {
        let k = [v[0].to_bits(), v[1].to_bits(), v[2].to_bits()];
        let w = *index.entry(k).or_insert_with(|| {
            first.push(i as u32);
            (first.len() - 1) as u32
        });
        of.push(w);
    }
    let mut neighbours: Vec<Vec<u32>> = vec![vec![]; first.len()];
    let mut link = |a: u32, b: u32| {
        let (a, b) = (of[a as usize], of[b as usize]);
        if a != b && !neighbours[a as usize].contains(&b) {
            neighbours[a as usize].push(b);
        }
    };
    if !m.polys.is_empty() {
        for p in &m.polys {
            for k in 0..p.len() {
                let (a, b) = (p[k], p[(k + 1) % p.len()]);
                if (a as usize) < of.len() && (b as usize) < of.len() {
                    link(a, b);
                    link(b, a);
                }
            }
        }
    } else {
        for t in m.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if (a as usize) < of.len() && (b as usize) < of.len() {
                    link(a, b);
                    link(b, a);
                }
            }
        }
    }
    Welded { of, first, neighbours }
}

/// Area-weighted normals of the welded points at `x`.
fn normals(m: &MeshData, w: &Welded, x: &[Vec3]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; x.len()];
    for t in m.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| w.of.get(i as usize).copied().unwrap_or(0) as usize);
        let f = (x[b] - x[a]).cross(x[c] - x[a]);
        n[a] += f;
        n[b] += f;
        n[c] += f;
    }
    n.into_iter().map(|v| v.normalize_or_zero()).collect()
}

/// Points spread evenly: `count` of the welded points, each the farthest from
/// those already taken, starting from the one farthest from the centre.
fn spread(x: &[Vec3], count: usize) -> Vec<u32> {
    if x.is_empty() || count == 0 {
        return vec![];
    }
    let c = x.iter().copied().sum::<Vec3>() / x.len() as f32;
    let start = (0..x.len())
        .max_by(|&a, &b| x[a].distance_squared(c).total_cmp(&x[b].distance_squared(c)))
        .unwrap_or(0);
    let mut taken = vec![start as u32];
    let mut d: Vec<f32> = x.iter().map(|p| p.distance_squared(x[start])).collect();
    while taken.len() < count.min(x.len()) {
        let (i, far) = d
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, v)| (i, *v))
            .unwrap_or((0, 0.0));
        if far <= 0.0 {
            break;
        }
        taken.push(i as u32);
        let p = x[i];
        d.par_iter_mut()
            .zip(x.par_iter())
            .for_each(|(d, q)| *d = d.min(q.distance_squared(p)));
    }
    taken
}

/// A smooth warp through pairs: f(p) = p + Σ w_i |p - a_i| + affine, so that
/// f(a_i) = b_i. None when the pairs are too few or degenerate.
fn rbf<'a>(a: &'a [Vec3], b: &[Vec3]) -> Option<impl Fn(Vec3) -> Vec3 + Sync + 'a> {
    let k = a.len();
    if k < 4 {
        return None;
    }
    let n = k + 4;
    // [Φ P; Pᵀ 0] [w; c] = [d; 0], three right-hand sides.
    let mut m = vec![0.0f64; n * n];
    let mut rhs = vec![[0.0f64; 3]; n];
    let scale = a.iter().map(|p| p.distance(a[0])).fold(0.0f32, f32::max).max(1e-6) as f64;
    for i in 0..k {
        for j in 0..k {
            m[i * n + j] = a[i].distance(a[j]) as f64 / scale;
        }
        // A touch of smoothing: landmarks a hair apart stay solvable.
        m[i * n + i] += 1e-6;
        let p = [1.0, a[i].x as f64, a[i].y as f64, a[i].z as f64];
        for (c, v) in p.iter().enumerate() {
            m[i * n + k + c] = *v;
            m[(k + c) * n + i] = *v;
        }
        let d = b[i] - a[i];
        rhs[i] = [d.x as f64, d.y as f64, d.z as f64];
    }
    // Gaussian elimination, partial pivoting.
    for col in 0..n {
        let piv = (col..n).max_by(|&x, &y| m[x * n + col].abs().total_cmp(&m[y * n + col].abs()))?;
        if m[piv * n + col].abs() < 1e-12 {
            return None;
        }
        if piv != col {
            for c in 0..n {
                m.swap(piv * n + c, col * n + c);
            }
            rhs.swap(piv, col);
        }
        for r in col + 1..n {
            let f = m[r * n + col] / m[col * n + col];
            if f == 0.0 {
                continue;
            }
            for c in col..n {
                m[r * n + c] -= f * m[col * n + c];
            }
            for d in 0..3 {
                rhs[r][d] -= f * rhs[col][d];
            }
        }
    }
    let mut sol = vec![[0.0f64; 3]; n];
    for r in (0..n).rev() {
        let mut acc = rhs[r];
        for c in r + 1..n {
            for d in 0..3 {
                acc[d] -= m[r * n + c] * sol[c][d];
            }
        }
        for d in 0..3 {
            sol[r][d] = acc[d] / m[r * n + r];
        }
    }
    if sol.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    Some(move |p: Vec3| {
        let mut d = glam::DVec3::new(sol[k][0], sol[k][1], sol[k][2]);
        for c in 0..3 {
            let coord = p[c] as f64;
            d += glam::DVec3::new(sol[k + 1 + c][0], sol[k + 1 + c][1], sol[k + 1 + c][2]) * coord;
        }
        for i in 0..k {
            let r = p.distance(a[i]) as f64 / scale;
            d += glam::DVec3::new(sol[i][0], sol[i][1], sol[i][2]) * r;
        }
        p + d.as_vec3()
    })
}

/// `d` smoothed over the welded surface `steps` times, the pinned points kept.
fn smooth(d: &mut Vec<Vec3>, weight: &[f32], w: &Welded, pinned: &[Option<Vec3>], steps: usize) {
    // Weighted: a point left to its neighbours (weight 0) takes theirs, and
    // does not hold them back.
    let mut acc: Vec<(Vec3, f32)> = d
        .iter()
        .zip(weight)
        .zip(pinned)
        .map(|((v, k), pin)| match pin {
            Some(p) => (*p * 4.0, 4.0),
            None => (*v * *k, *k),
        })
        .collect();
    let mut next = acc.clone();
    for _ in 0..steps {
        next.par_iter_mut().enumerate().for_each(|(i, out)| {
            if let Some(p) = pinned[i] {
                *out = (p * 4.0, 4.0);
                return;
            }
            let nb = &w.neighbours[i];
            let mut s = acc[i];
            for &j in nb {
                s.0 += acc[j as usize].0;
                s.1 += acc[j as usize].1;
            }
            let n = (nb.len() + 1) as f32;
            *out = (s.0 / n, s.1 / n);
        });
        std::mem::swap(&mut acc, &mut next);
    }
    for (v, (s, k)) in d.iter_mut().zip(acc) {
        *v = if k > 1e-6 { s / k } else { Vec3::ZERO };
    }
}

// ---------------------------------------------------------------- the wrap

/// The base's topology fitted onto the scan. Both in the world.
/// The Base fitted onto the Scan, `pins` (a Base point, where it goes) kept:
/// the landmarks.
pub fn wrap(base: &MeshData, scan_mesh: &MeshData, pins: &[(u32, Vec3)], s: &WrapSettings) -> Fit {
    let w = weld(base);
    let original: Vec<Vec3> = w.first.iter().map(|&i| Vec3::from(base.vertices[i as usize])).collect();
    let scan = Scan::new(scan_mesh);
    if original.is_empty() || scan.is_empty() {
        return Fit {
            mesh: base.clone(),
            landmarks: vec![],
            mean_error: 0.0,
        };
    }
    let scan_vertices: Vec<Vec3> = scan_mesh.vertices.iter().map(|v| Vec3::from(*v)).collect();

    // 1. As a whole, only as Wrap was before Align Scan.
    let m = if s.align {
        align(&original, &scan, &scan_vertices)
    } else {
        Mat4::IDENTITY
    };
    let aligned: Vec<Vec3> = original.iter().map(|p| m.transform_point3(*p)).collect();

    // 2. Landmarks: those that came in (by welded point, the last of a
    // point's kept); else, as before, found.
    let mut pinned: Vec<(u32, Vec3)> = vec![];
    for &(v, at) in pins {
        if let Some(&k) = w.of.get(v as usize) {
            pinned.retain(|p| p.0 != k);
            pinned.push((k, at));
        }
    }
    let came_in = !pinned.is_empty();
    if !came_in && s.align {
        for v in spread(&aligned, s.landmarks.min(512) as usize) {
            if let Some((at, _)) = scan.closest(aligned[v as usize], 0.0) {
                pinned.push((v, at));
            }
        }
    }
    let mut landmarks: Vec<Landmark> = pinned
        .iter()
        .map(|&(v, at)| Landmark {
            vertex: w.first[v as usize],
            from: aligned[v as usize],
            at,
            moved: came_in,
            error: 0.0,
        })
        .collect();

    // 3. Warped through them.
    let welded_of = |l: &Landmark| w.of[l.vertex as usize] as usize;
    let a: Vec<Vec3> = landmarks.iter().map(|l| l.from).collect();
    let b: Vec<Vec3> = landmarks.iter().map(|l| l.at).collect();
    let mut x: Vec<Vec3> = match rbf(&a, &b) {
        Some(f) => aligned.par_iter().map(|p| f(*p)).collect(),
        None => aligned.clone(),
    };
    let mut pinned_at: Vec<Option<Vec3>> = vec![None; x.len()];
    for l in &landmarks {
        pinned_at[welded_of(l)] = Some(l.at);
    }

    // 4. Fitted: closest points, the pull smoothed less at each pass.
    let passes = s.iterations.max(1) as usize;
    let stiff = s.stiffness.clamp(0.0, 1.0);
    let detail = s.detail.clamp(0.0, 1.0);
    for pass in 0..passes {
        let t = if passes > 1 {
            pass as f32 / (passes - 1) as f32
        } else {
            1.0
        };
        // Smoothing steps: many at first when stiff, few at the end when
        // following the detail.
        let first = 4.0 + 60.0 * stiff;
        let last = 1.0 + 12.0 * (1.0 - detail);
        let steps = (first + (last - first) * t).round().max(0.0) as usize;
        let n = normals(base, &w, &x);
        let reach = if s.reach > 0.0 { s.reach } else { 0.0 };
        let pulled: Vec<(Vec3, f32)> = x
            .par_iter()
            .zip(n.par_iter())
            .map(|(p, nrm)| match scan.closest(*p, reach) {
                // Facing away from the scan: across a thin part, or the
                // wrong side; left to its neighbours. Facing it at an
                // angle: pulled less.
                Some((q, _)) if *nrm == Vec3::ZERO => (q - *p, 1.0),
                Some((q, nq)) if nrm.dot(nq) > -0.2 => (q - *p, (nrm.dot(nq) + 0.2).min(1.0)),
                _ => (Vec3::ZERO, 0.0),
            })
            .collect();
        let mut d: Vec<Vec3> = pulled.iter().map(|x| x.0).collect();
        let weight: Vec<f32> = pulled.iter().map(|x| x.1).collect();
        let pins: Vec<Option<Vec3>> = pinned_at.iter().zip(&x).map(|(pin, p)| pin.map(|at| at - *p)).collect();
        smooth(&mut d, &weight, &w, &pins, steps);
        // Stiff at first: a part of the way only.
        let follow = 0.5 + 0.5 * t;
        x.par_iter_mut().zip(d.par_iter()).for_each(|(p, d)| *p += *d * follow);
    }
    // The last steps onto the scan, as much as Detail says: each point
    // eased towards the middle of its neighbours along the surface (so its
    // polygons keep their shape rather than fold into the scan's creases),
    // then onto the scan where the scan faces the same way.
    if detail > 0.0 {
        let reach = if s.reach > 0.0 { s.reach } else { 0.0 };
        for _ in 0..2 {
            let n = normals(base, &w, &x);
            let eased: Vec<Vec3> = (0..x.len())
                .into_par_iter()
                .map(|i| {
                    let nb = &w.neighbours[i];
                    if pinned_at[i].is_some() || nb.is_empty() {
                        return x[i];
                    }
                    let mid = nb.iter().map(|&j| x[j as usize]).sum::<Vec3>() / nb.len() as f32;
                    let along = mid - x[i];
                    let p = x[i] + (along - n[i] * along.dot(n[i])) * 0.5;
                    match scan.closest(p, reach) {
                        Some((q, nq)) if n[i] == Vec3::ZERO || n[i].dot(nq) > 0.3 => p + (q - p) * detail,
                        _ => p,
                    }
                })
                .collect();
            x = eased;
        }
    }
    for (i, pin) in pinned_at.iter().enumerate() {
        if let Some(at) = pin {
            x[i] = *at;
        }
    }

    for l in &mut landmarks {
        l.error = x[welded_of(l)].distance(l.at);
    }
    let errors: Vec<f32> = x
        .par_iter()
        .map(|p| scan.closest(*p, 0.0).map(|(q, _)| q.distance(*p)).unwrap_or(0.0))
        .collect();
    let mean_error = errors.iter().sum::<f32>() / errors.len().max(1) as f32;

    // The base with its points moved; normals made again when it had them.
    let mut mesh = base.clone();
    for (i, v) in mesh.vertices.iter_mut().enumerate() {
        *v = x[w.of[i] as usize].to_array();
    }
    if mesh.normals.len() == mesh.vertices.len() {
        let n = normals(base, &w, &x);
        for (i, v) in mesh.normals.iter_mut().enumerate() {
            *v = n[w.of[i] as usize].to_array();
        }
    }
    Fit {
        mesh,
        landmarks,
        mean_error,
    }
}

/// A hash of a mesh's points and triangles.
fn mesh_hash(m: &MeshData) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    m.vertices.len().hash(&mut h);
    for v in &m.vertices {
        v.map(f32::to_bits).hash(&mut h);
    }
    m.indices.hash(&mut h);
    m.polys.len().hash(&mut h);
    h.finish()
}

type Kept = Vec<((u64, u64, String), Arc<Fit>)>;
static KEPT: Mutex<Kept> = Mutex::new(Vec::new());

/// `wrap`, kept for the last few bases, scans, landmarks and settings: the
/// Viewer and the Parameters ask for the same fit. The lock is never held
/// while fitting (the fit runs on rayon).
pub fn wrap_cached(base: &MeshData, scan: &MeshData, pins: &[(u32, Vec3)], s: &WrapSettings) -> Arc<Fit> {
    let key = (mesh_hash(base), mesh_hash(scan), format!("{}{pins:?}", s.key()));
    if let Some(f) = KEPT
        .lock()
        .ok()
        .and_then(|k| k.iter().find(|(kk, _)| *kk == key).map(|(_, f)| f.clone()))
    {
        return f;
    }
    let fit = Arc::new(wrap(base, scan, pins, s));
    if let Ok(mut k) = KEPT.lock() {
        k.retain(|(kk, _)| *kk != key);
        if k.len() >= 4 {
            k.remove(0);
        }
        k.push((key, fit.clone()));
    }
    fit
}

/// The fit last made with these settings, whatever its meshes: what the
/// Parameters show for a Wrap node, as its cook left it.
pub fn latest(s: &WrapSettings) -> Option<Arc<Fit>> {
    let key = s.key();
    let k = KEPT.lock().ok()?;
    k.iter()
        .rev()
        .find(|((_, _, kk), _)| kk.starts_with(&key))
        .map(|(_, f)| f.clone())
}

// ---------------------------------------------------------------- landmarks

/// A landmark: a point of the Base (`base`, its number in the mesh as it
/// comes in) and the place on the Scan it goes to (`scan`, where the scan
/// comes in).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    pub base: u32,
    pub scan: [f32; 3],
    /// Placed or moved by hand, not found.
    #[serde(default)]
    pub by_hand: bool,
}

/// Wrap Landmarks' settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LandmarkSettings {
    /// While no pair is set: `count` pairs found by shape.
    pub detect: bool,
    pub count: u32,
    /// The pairs, in order: a pair's number is its place, from 1. Empty with
    /// `detect`: the pairs found. The first edit keeps those found here.
    pub pairs: Vec<Pair>,
    /// The pair selected, in the Viewer and the list, by its place.
    pub selected: Option<usize>,
}

impl Default for LandmarkSettings {
    fn default() -> Self {
        LandmarkSettings {
            detect: true,
            count: 12,
            pairs: vec![],
            selected: None,
        }
    }
}

impl LandmarkSettings {
    /// What the landmarks depend on: everything but the selection.
    pub fn key(&self) -> String {
        let mut s = self.clone();
        s.selected = None;
        serde_json::to_string(&s).unwrap_or_default()
    }

    /// The pairs to edit: those found kept first, when none were set.
    pub fn editable(&mut self, found: &[Pair]) -> &mut Vec<Pair> {
        if self.pairs.is_empty() && self.detect {
            self.pairs = found.to_vec();
        }
        &mut self.pairs
    }
}

/// `count` pairs found by shape: the Base aligned onto the Scan as a whole
/// (for the search only), points spread evenly over it, each paired with the
/// nearest place on the Scan.
pub fn detect(base: &MeshData, scan_mesh: &MeshData, count: u32) -> Vec<Pair> {
    let w = weld(base);
    let original: Vec<Vec3> = w.first.iter().map(|&i| Vec3::from(base.vertices[i as usize])).collect();
    let scan = Scan::new(scan_mesh);
    if original.is_empty() || scan.is_empty() || count == 0 {
        return vec![];
    }
    let scan_vertices: Vec<Vec3> = scan_mesh.vertices.iter().map(|v| Vec3::from(*v)).collect();
    let m = align(&original, &scan, &scan_vertices);
    let aligned: Vec<Vec3> = original.iter().map(|p| m.transform_point3(*p)).collect();
    // Only where the two agree: the Base's points near the Scan, facing as
    // it does there (not a neck's end over a bust's shoulders, nor a scalp
    // under hair).
    let n = normals(base, &w, &aligned);
    let near: Vec<Option<(Vec3, f32, f32)>> = aligned
        .par_iter()
        .zip(n.par_iter())
        .map(|(p, nb)| scan.closest(*p, 0.0).map(|(q, nq)| (q, q.distance(*p), nb.dot(nq))))
        .collect();
    let mut gaps: Vec<f32> = near.iter().flatten().map(|x| x.1).collect();
    gaps.sort_by(f32::total_cmp);
    let typical = gaps.get(gaps.len() / 2).copied().unwrap_or(0.0);
    let agree: Vec<u32> = (0..aligned.len() as u32)
        .filter(|&v| near[v as usize].is_some_and(|(_, d, facing)| d <= typical * 2.0 + 1e-9 && facing > 0.7))
        .collect();
    let candidates: Vec<Vec3> = agree.iter().map(|&v| aligned[v as usize]).collect();
    spread(&candidates, count.min(512) as usize)
        .into_iter()
        .filter_map(|k| {
            let v = agree[k as usize];
            let (at, _, _) = near[v as usize]?;
            Some(Pair {
                base: w.first[v as usize],
                scan: at.to_array(),
                by_hand: false,
            })
        })
        .collect()
}

/// The landmarks of a Wrap Landmarks node: its pairs (those naming a point
/// the Base has), and whether they were found.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub pairs: Vec<Pair>,
    pub found: bool,
}

type KeptPairs = Vec<((u64, u64, String), Arc<Resolved>)>;
static KEPT_PAIRS: Mutex<KeptPairs> = Mutex::new(Vec::new());

/// The pairs of `s` on these meshes, those found kept for the last few.
pub fn resolve(base: &MeshData, scan: &MeshData, s: &LandmarkSettings) -> Arc<Resolved> {
    let key = (mesh_hash(base), mesh_hash(scan), s.key());
    if let Some(r) = KEPT_PAIRS
        .lock()
        .ok()
        .and_then(|k| k.iter().find(|(kk, _)| *kk == key).map(|(_, r)| r.clone()))
    {
        return r;
    }
    let found = s.pairs.is_empty() && s.detect;
    let pairs = if found {
        detect(base, scan, s.count)
    } else {
        s.pairs
            .iter()
            .filter(|p| (p.base as usize) < base.vertices.len())
            .cloned()
            .collect()
    };
    let r = Arc::new(Resolved { pairs, found });
    if let Ok(mut k) = KEPT_PAIRS.lock() {
        k.retain(|(kk, _)| *kk != key);
        if k.len() >= 8 {
            k.remove(0);
        }
        k.push((key, r.clone()));
    }
    r
}

/// Where the Viewer draws the Scan beside the Base while landmarks are
/// edited: the size of the Base, to its right, a quarter of the Base's width
/// between them. Only drawn so; nothing moves.
pub fn side_by_side(base: &MeshData, scan: &MeshData) -> Mat4 {
    let bounds = |m: &MeshData| {
        m.vertices
            .iter()
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| {
                (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v)))
            })
    };
    if base.vertices.is_empty() || scan.vertices.is_empty() {
        return Mat4::IDENTITY;
    }
    let (blo, bhi) = bounds(base);
    let (slo, shi) = bounds(scan);
    let (bs, ss) = (bhi - blo, shi - slo);
    let k = if ss.length() > 1e-12 {
        bs.length() / ss.length()
    } else {
        1.0
    };
    let bc = (blo + bhi) * 0.5;
    let sc = (slo + shi) * 0.5;
    let at = bc + Vec3::X * (bs.x * 0.5 + bs.x.max(bs.y) * 0.25 + ss.x * k * 0.5);
    Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-sc)
}

/// Align Scan's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlignSettings {
    /// Scaled to the Base's size, not only moved and turned.
    pub scale: bool,
}

impl Default for AlignSettings {
    fn default() -> Self {
        AlignSettings { scale: true }
    }
}

/// Names of the landmarks' attributes, on the points of the prim Wrap
/// Landmarks puts out (its points are the places on the Scan).
pub const BASE_POINT: &str = "basePoint";
pub const BASE_P: &str = "baseP";
pub const NUMBER: &str = "landmark";

/// The landmarks (Base point, its position, the place on the Scan) as a
/// points prim at `path`: a point at each place on the Scan, with its Base
/// point's number and position, and its own number.
pub fn landmarks_prim(path: &str, pairs: &[(u32, Vec3, Vec3)]) -> crate::types::Prim {
    use crate::core::geo::{Attr, Column, Context, Geo, Role};
    let mut geo = Geo::from_points(pairs.iter().map(|p| p.2.to_array()).collect());
    let ints = |v: Vec<i32>| Attr::new(Column::Int(Arc::new(v)), Role::None);
    geo.set(
        Context::Point,
        BASE_POINT,
        ints(pairs.iter().map(|p| p.0 as i32).collect()),
    );
    geo.set(Context::Point, NUMBER, ints((1..=pairs.len() as i32).collect()));
    geo.set(
        Context::Point,
        BASE_P,
        Attr::new(
            Column::Vec3(Arc::new(pairs.iter().map(|p| p.1.to_array()).collect())),
            Role::Point,
        ),
    );
    let mesh = crate::core::geo_mesh::GeoMesh::to_mesh(&geo);
    crate::types::Prim {
        geo: Some(Arc::new(geo)),
        ..crate::types::Prim::new(path.into(), mesh)
    }
}

/// The landmarks coming in on a wire: (Base point, its position, the place on
/// the Scan), from the prim Wrap Landmarks or Align Scan put out.
pub fn landmarks_of(r: &crate::types::EvalResult) -> Vec<(u32, Vec3, Vec3)> {
    use crate::core::geo::Context;
    let crate::types::EvalResult::Named(prims) = r else {
        return vec![];
    };
    for p in prims {
        let Some(geo) = &p.geo else { continue };
        let (Some(v), Some(at)) = (
            geo.attr(Context::Point, BASE_POINT).and_then(|a| a.column.ints()),
            geo.attr(Context::Point, BASE_P).and_then(|a| a.column.vec3s()),
        ) else {
            continue;
        };
        let m = p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
        return geo
            .points()
            .iter()
            .zip(v)
            .zip(at)
            .map(|((q, v), b)| (*v as u32, Vec3::from(*b), m.transform_point3(Vec3::from(*q))))
            .collect();
    }
    vec![]
}

/// Align Scan: the move, turn and (with `scaled`) scale taking the places on
/// the Scan onto their Base points, least squares, and how far they are
/// apart on average before and after.
pub fn scan_onto_base(landmarks: &[(u32, Vec3, Vec3)], scaled: bool) -> (Mat4, f32, f32) {
    let a: Vec<Vec3> = landmarks.iter().map(|l| l.2).collect();
    let b: Vec<Vec3> = landmarks.iter().map(|l| l.1).collect();
    let m = best_fit(&a, &b, scaled);
    let n = landmarks.len().max(1) as f32;
    let before = a.iter().zip(&b).map(|(p, q)| p.distance(*q)).sum::<f32>() / n;
    let after = a
        .iter()
        .zip(&b)
        .map(|(p, q)| m.transform_point3(*p).distance(*q))
        .sum::<f32>()
        / n;
    (m, before, after)
}

/// The landmarks drawn: a point at each on the scan, and a line from where its
/// base point was once aligned. As a mesh of points and curves, for the
/// Viewer.
pub fn landmark_mesh(fit: &Fit) -> MeshData {
    let mut m = MeshData::default();
    for l in &fit.landmarks {
        m.points.push(l.at.to_array());
        m.curve_points.push(l.from.to_array());
        m.curve_points.push(l.at.to_array());
        m.curve_counts.push(2);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sphere(radius: f32, centre: Vec3, squash: Vec3) -> MeshData {
        let mut m = crate::node_graph::nodes::create_sphere(radius, 24);
        for v in &mut m.vertices {
            *v = (Vec3::from(*v) * squash + centre).to_array();
        }
        m
    }

    /// The eigen solver gives a symmetric matrix's axes, largest first; the
    /// similarity found takes points onto their moved, turned, scaled copies.
    #[test]
    fn eigen_and_similarity() {
        let (vals, _) = eigen_sym([[4.0, 0.0, 0.0], [0.0, 9.0, 0.0], [0.0, 0.0, 1.0]]);
        assert!((vals[0] - 9.0).abs() < 1e-9 && (vals[2] - 1.0).abs() < 1e-9);
        let pts: Vec<Vec3> = (0..20)
            .map(|i| Vec3::new((i as f32 * 0.7).sin(), (i as f32 * 1.3).cos(), i as f32 * 0.1))
            .collect();
        let t = Mat4::from_scale_rotation_translation(
            Vec3::splat(2.5),
            Quat::from_euler(glam::EulerRot::XYZ, 0.3, -0.8, 1.1),
            Vec3::new(4.0, -2.0, 7.0),
        );
        let moved: Vec<Vec3> = pts.iter().map(|p| t.transform_point3(*p)).collect();
        let found = similarity(&pts, &moved);
        for (p, q) in pts.iter().zip(&moved) {
            assert!(found.transform_point3(*p).distance(*q) < 1e-3);
        }
    }

    fn bounds(m: &MeshData) -> (Vec3, Vec3) {
        m.vertices
            .iter()
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| {
                (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v)))
            })
    }

    fn moved(m: &MeshData, x: Mat4) -> MeshData {
        let mut m = m.clone();
        for v in &mut m.vertices {
            *v = x.transform_point3(Vec3::from(*v)).to_array();
        }
        m
    }

    /// Wrap as it was (Move Base onto Scan, saved graphs): a sphere wraps
    /// onto a squashed, moved, bigger sphere, aligned, then every point on
    /// the scan, its topology kept.
    #[test]
    fn a_sphere_wraps_onto_an_ellipsoid() {
        let base = sphere(0.5, Vec3::ZERO, Vec3::ONE);
        let scan = sphere(1.0, Vec3::new(3.0, 1.0, -2.0), Vec3::new(1.4, 0.8, 1.0));
        let s = WrapSettings {
            align: true,
            ..Default::default()
        };
        let fit = wrap(&base, &scan, &[], &s);
        assert_eq!(fit.mesh.vertices.len(), base.vertices.len());
        assert_eq!(fit.mesh.indices, base.indices);
        assert_eq!(fit.landmarks.len(), 32);
        assert!(fit.mean_error < 0.01, "mean error {}", fit.mean_error);
        let (lo, hi) = bounds(&fit.mesh);
        let c = (lo + hi) * 0.5;
        assert!(c.distance(Vec3::new(3.0, 1.0, -2.0)) < 0.02, "centre {c}");
        assert!(
            ((hi - lo) - Vec3::new(2.8, 1.6, 2.0)).length() < 0.08,
            "size {}",
            hi - lo
        );
    }

    /// The three steps: landmarks found between a base and a scan moved,
    /// turned and three times bigger; the scan aligned onto the base by
    /// them (the base stays where it is, at its size); the base wrapped onto
    /// the aligned scan.
    #[test]
    fn landmarks_align_the_scan_onto_the_base_then_wrap() {
        let base = sphere(0.5, Vec3::ZERO, Vec3::new(1.0, 1.3, 0.9));
        let x = Mat4::from_scale_rotation_translation(
            Vec3::splat(3.0),
            Quat::from_rotation_y(0.4),
            Vec3::new(5.0, 2.0, -1.0),
        );
        let scan = moved(&sphere(0.5, Vec3::ZERO, Vec3::new(1.05, 1.25, 0.9)), x);
        let found = resolve(&base, &scan, &LandmarkSettings::default());
        assert!(found.found);
        assert_eq!(found.pairs.len(), 12);
        let marks: Vec<(u32, Vec3, Vec3)> = found
            .pairs
            .iter()
            .map(|p| (p.base, Vec3::from(base.vertices[p.base as usize]), Vec3::from(p.scan)))
            .collect();
        let (m, before, after) = scan_onto_base(&marks, true);
        assert!(after < before * 0.1, "{before} -> {after}");
        let aligned = moved(&scan, m);
        let (lo, hi) = bounds(&aligned);
        assert!(((lo + hi) * 0.5).length() < 0.05, "{lo} {hi}");
        assert!(((hi - lo).y - 1.25).abs() < 0.08, "{lo} {hi}");
        let pins: Vec<(u32, Vec3)> = marks.iter().map(|l| (l.0, m.transform_point3(l.2))).collect();
        let fit = wrap(&base, &aligned, &pins, &WrapSettings::default());
        assert!(fit.mean_error < 0.01, "mean error {}", fit.mean_error);
        let (lo, hi) = bounds(&fit.mesh);
        assert!(((lo + hi) * 0.5).length() < 0.05, "{lo} {hi}");
    }

    /// Rigid: no scale. Two pairs: the span turned and scaled onto the other.
    #[test]
    fn best_fit_rigid_and_with_two_pairs() {
        let a = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
        let b: Vec<Vec3> = a.iter().map(|p| *p * 2.0 + Vec3::ONE).collect();
        let rigid = best_fit(&a, &b, false);
        let (s, _, _) = rigid.to_scale_rotation_translation();
        assert!((s - Vec3::ONE).length() < 1e-4, "{s}");
        let two = best_fit(&a[..2], &[Vec3::ZERO, Vec3::Y * 3.0], true);
        assert!(two.transform_point3(Vec3::X).distance(Vec3::Y * 3.0) < 1e-4);
        assert!(two.transform_point3(Vec3::ZERO).length() < 1e-4);
    }

    /// The landmarks prim carries its pairs through a wire.
    #[test]
    fn landmarks_go_through_a_prim() {
        let base = sphere(0.5, Vec3::ZERO, Vec3::ONE);
        let b = |i: usize| Vec3::from(base.vertices[i]);
        let pairs = vec![
            (3u32, b(3), Vec3::new(1.0, 2.0, 3.0)),
            (7, b(7), Vec3::new(-1.0, 0.0, 0.5)),
        ];
        let r = crate::types::EvalResult::Named(vec![landmarks_prim("/landmarks", &pairs)]);
        let back = landmarks_of(&r);
        assert_eq!(back.len(), 2);
        assert_eq!(back[1].0, 7);
        assert_eq!(back[1].1, Vec3::from(base.vertices[7]));
        assert_eq!(back[1].2, Vec3::new(-1.0, 0.0, 0.5));
    }

    /// A head onto a bust: the base is fitted onto the part of the scan it
    /// is (the small sphere on top), not stretched over the shoulders.
    #[test]
    fn a_head_wraps_onto_the_head_of_a_bust() {
        let base = sphere(1.0, Vec3::ZERO, Vec3::new(0.8, 1.0, 0.9));
        let head = sphere(0.5, Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.8, 1.0, 0.9));
        let shoulders = sphere(1.0, Vec3::new(0.0, 0.9, 0.0), Vec3::new(2.0, 0.6, 0.8));
        let mut scan = head.clone();
        let n = scan.vertices.len() as u32;
        scan.vertices.extend(&shoulders.vertices);
        scan.indices.extend(shoulders.indices.iter().map(|i| i + n));
        let s = WrapSettings {
            align: true,
            ..Default::default()
        };
        let fit = wrap(&base, &scan, &[], &s);
        let (lo, hi) = fit
            .mesh
            .vertices
            .iter()
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| {
                (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v)))
            });
        assert!(hi.y > 2.4 && lo.y > 1.2, "{lo} {hi}");
        assert!((hi.x - lo.x) < 1.2, "{lo} {hi}");
    }

    /// A landmark is where its base point goes.
    #[test]
    fn a_landmark_is_kept() {
        let base = sphere(0.5, Vec3::ZERO, Vec3::ONE);
        let scan = sphere(1.0, Vec3::ZERO, Vec3::ONE);
        let fit = wrap(&base, &scan, &[(5, Vec3::new(0.0, 1.2, 0.0))], &WrapSettings::default());
        let v = Vec3::from(fit.mesh.vertices[5]);
        assert!(v.distance(Vec3::new(0.0, 1.2, 0.0)) < 1e-4, "{v}");
        assert!(fit
            .landmarks
            .iter()
            .any(|l| l.moved && l.at == Vec3::new(0.0, 1.2, 0.0)));
    }
}
