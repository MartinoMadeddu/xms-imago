//! Wrap: a base mesh's topology fitted onto a scan, as R3DS Wrap does it, with
//! the landmarks found rather than clicked.
//!
//! 1. **Aligned.** The base is moved, turned and scaled onto the scan as a
//!    whole: centres, sizes and principal axes matched (each way the axes can
//!    point is tried, and the base's own orientation is kept when it fits
//!    nearly as well), then refined by closest points (similarity ICP).
//! 2. **Landmarks.** Points spread evenly over the base (farthest point
//!    sampling, from the point farthest from its centre), each paired with the
//!    nearest point of the scan. Any of them can be moved in the Viewer, or a
//!    base point of one's own added: a moved landmark is where that base point
//!    goes, whatever is nearest.
//! 3. **Warped.** The base bent smoothly through every landmark (a radial
//!    basis function, r, with an affine part), so moved landmarks carry the
//!    surface around them.
//! 4. **Fitted.** Passes of closest points on the scan, the pull smoothed over
//!    the base's own surface: very smooth at first (Stiffness), less at each
//!    pass, the last ones following the scan's detail (Detail). Points farther
//!    than Reach from the scan, or facing away from it, are carried by their
//!    neighbours; landmarks stay where they are.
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

/// A landmark moved in the Viewer: base point `vertex` goes to `at` on the
/// scan (the world).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moved {
    pub vertex: u32,
    pub at: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WrapSettings {
    /// How many landmarks are found, spread over the base.
    pub landmarks: u32,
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
    /// Landmarks moved by hand, by base point.
    pub moved: Vec<Moved>,
    /// The landmark the Viewer's handle is on, by base point.
    pub selected: Option<u32>,
}

impl Default for WrapSettings {
    fn default() -> Self {
        WrapSettings {
            landmarks: 32,
            iterations: 12,
            stiffness: 0.8,
            detail: 0.9,
            reach: 0.0,
            moved: vec![],
            selected: None,
        }
    }
}

impl WrapSettings {
    /// What the fit depends on: everything but which landmark is selected.
    pub fn key(&self) -> String {
        let mut s = self.clone();
        s.selected = None;
        serde_json::to_string(&s).unwrap_or_default()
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
    /// Moved by hand (or added): not found.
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
    let n = a.len().min(b.len());
    if n < 3 {
        return Mat4::IDENTITY;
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
    let s = if aa > 0.0 { (ry / aa).max(1e-6) as f32 } else { 1.0 };
    Mat4::from_translation(cb) * Mat4::from_quat(q) * Mat4::from_scale(Vec3::splat(s)) * Mat4::from_translation(-ca)
}

/// Every `n`th point, about `count` of them.
fn sample(points: &[Vec3], count: usize) -> Vec<Vec3> {
    let step = (points.len() / count.max(1)).max(1);
    points.iter().step_by(step).copied().collect()
}

/// How far, on average, points are from the scan, and the scan's points
/// from them (both ways, so a base shrunk onto a part of the scan scores
/// badly).
fn mismatch(base: &[Vec3], scan: &Scan, scan_points: &[Vec3]) -> f32 {
    let one: f32 = base
        .par_iter()
        .map(|p| scan.closest(*p, 0.0).map(|(q, _)| q.distance(*p)).unwrap_or(0.0))
        .sum::<f32>()
        / base.len().max(1) as f32;
    let tree = KdPointTree::build(&base.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    let mut out = vec![];
    let mut two = 0.0;
    for p in scan_points {
        tree.near(p.to_array(), 1, 0.0, &mut out);
        two += out.first().map(|x| x.1).unwrap_or(0.0);
    }
    one + two / scan_points.len().max(1) as f32
}

/// The base onto the scan as a whole.
fn align(base: &[Vec3], scan: &Scan, scan_vertices: &[Vec3]) -> Mat4 {
    if base.len() < 3 || scan_vertices.len() < 3 {
        return Mat4::IDENTITY;
    }
    let (cb, covb) = moments(base);
    let (cs, covs) = moments(scan_vertices);
    let (ab, tb) = axes_of(covb);
    let (as_, ts) = axes_of(covs);
    let s = if tb > 0.0 { (ts / tb).sqrt() as f32 } else { 1.0 };
    let place = |r: Mat3| {
        Mat4::from_translation(cs) * Mat4::from_mat3(r) * Mat4::from_scale(Vec3::splat(s)) * Mat4::from_translation(-cb)
    };
    let probe = sample(base, 400);
    let scan_probe = sample(scan_vertices, 400);
    let score = |m: &Mat4| {
        let moved: Vec<Vec3> = probe.iter().map(|p| m.transform_point3(*p)).collect();
        mismatch(&moved, scan, &scan_probe)
    };
    // As it is, and the four right-handed ways the principal axes can be
    // matched.
    let own = place(Mat3::IDENTITY);
    let own_score = score(&own);
    let mut best = (own_score, own);
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let flip = Mat3::from_diagonal(Vec3::new(x, y, x * y));
        let r = as_ * flip * ab.transpose();
        let m = place(r);
        let sc = score(&m);
        if sc < best.0 {
            best = (sc, m);
        }
    }
    // The base's own orientation when it fits nearly as well.
    let mut m = if own_score <= best.0 * 1.15 { own } else { best.1 };
    // Refined: closest points, a similarity at a time.
    let probe = sample(base, 1500);
    for _ in 0..20 {
        let moved: Vec<Vec3> = probe.iter().map(|p| m.transform_point3(*p)).collect();
        let near: Vec<Option<Vec3>> = moved
            .par_iter()
            .map(|p| scan.closest(*p, 0.0).map(|(q, _)| q))
            .collect();
        let (a, b): (Vec<Vec3>, Vec<Vec3>) = moved.iter().zip(&near).filter_map(|(p, q)| q.map(|q| (*p, q))).unzip();
        let step = similarity(&a, &b);
        m = step * m;
        if step.abs_diff_eq(Mat4::IDENTITY, 1e-6) {
            break;
        }
    }
    m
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
fn smooth(d: &mut Vec<Vec3>, w: &Welded, pinned: &[Option<Vec3>], steps: usize) {
    let mut next = d.clone();
    for _ in 0..steps {
        next.par_iter_mut().enumerate().for_each(|(i, out)| {
            if let Some(p) = pinned[i] {
                *out = p;
                return;
            }
            let nb = &w.neighbours[i];
            let mut s = d[i];
            for &j in nb {
                s += d[j as usize];
            }
            *out = s / (nb.len() + 1) as f32;
        });
        std::mem::swap(d, &mut next);
    }
}

// ---------------------------------------------------------------- the wrap

/// The base's topology fitted onto the scan. Both in the world.
pub fn wrap(base: &MeshData, scan_mesh: &MeshData, s: &WrapSettings) -> Fit {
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

    // 1. As a whole.
    let m = align(&original, &scan, &scan_vertices);
    let aligned: Vec<Vec3> = original.iter().map(|p| m.transform_point3(*p)).collect();

    // 2. Landmarks: found, then the moved ones over them (by base point).
    let moved_at: HashMap<u32, Vec3> = s
        .moved
        .iter()
        .filter(|mv| (mv.vertex as usize) < w.of.len())
        .map(|mv| (w.of[mv.vertex as usize], Vec3::from(mv.at)))
        .collect();
    let mut chosen: Vec<u32> = spread(&aligned, s.landmarks.min(512) as usize);
    for &v in moved_at.keys() {
        if !chosen.contains(&v) {
            chosen.push(v);
        }
    }
    let mut landmarks: Vec<Landmark> = chosen
        .iter()
        .filter_map(|&v| {
            let from = aligned[v as usize];
            let (at, moved) = match moved_at.get(&v) {
                Some(at) => (*at, true),
                None => (scan.closest(from, 0.0)?.0, false),
            };
            Some(Landmark {
                vertex: w.first[v as usize],
                from,
                at,
                moved,
                error: 0.0,
            })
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
        let mut d: Vec<Vec3> = x
            .par_iter()
            .zip(n.par_iter())
            .map(|(p, nrm)| match scan.closest(*p, reach) {
                // Facing away from the scan: across a thin part, or the
                // wrong side; left to its neighbours.
                Some((q, nq)) if nrm.dot(nq) > -0.2 || *nrm == Vec3::ZERO => q - *p,
                _ => Vec3::ZERO,
            })
            .collect();
        let pins: Vec<Option<Vec3>> = pinned_at.iter().zip(&x).map(|(pin, p)| pin.map(|at| at - *p)).collect();
        smooth(&mut d, &w, &pins, steps);
        // Stiff at first: a part of the way only.
        let follow = 0.5 + 0.5 * t;
        x.par_iter_mut().zip(d.par_iter()).for_each(|(p, d)| *p += *d * follow);
    }
    // The last step onto the scan, as much as Detail says.
    if detail > 0.0 {
        let reach = if s.reach > 0.0 { s.reach } else { 0.0 };
        x.par_iter_mut().enumerate().for_each(|(i, p)| {
            if pinned_at[i].is_some() {
                return;
            }
            if let Some((q, _)) = scan.closest(*p, reach) {
                *p += (q - *p) * detail;
            }
        });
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

/// `wrap`, kept for the last few bases, scans and settings: the Viewer, the
/// Parameters and the handles all ask for the same fit. The lock is never
/// held while fitting (the fit runs on rayon).
pub fn wrap_cached(base: &MeshData, scan: &MeshData, s: &WrapSettings) -> Arc<Fit> {
    let key = (mesh_hash(base), mesh_hash(scan), s.key());
    if let Some(f) = KEPT
        .lock()
        .ok()
        .and_then(|k| k.iter().find(|(kk, _)| *kk == key).map(|(_, f)| f.clone()))
    {
        return f;
    }
    let fit = Arc::new(wrap(base, scan, s));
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
/// Parameters and the Viewer's handle show for a Wrap node, as its cook left
/// it.
pub fn latest(s: &WrapSettings) -> Option<Arc<Fit>> {
    let key = s.key();
    let k = KEPT.lock().ok()?;
    k.iter()
        .rev()
        .find(|((_, _, kk), _)| *kk == key)
        .map(|(_, f)| f.clone())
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

    /// A sphere wraps onto a squashed, moved, bigger sphere: aligned, then
    /// every point on the scan, its topology kept.
    #[test]
    fn a_sphere_wraps_onto_an_ellipsoid() {
        let base = sphere(0.5, Vec3::ZERO, Vec3::ONE);
        let scan = sphere(1.0, Vec3::new(3.0, 1.0, -2.0), Vec3::new(1.4, 0.8, 1.0));
        let fit = wrap(&base, &scan, &WrapSettings::default());
        assert_eq!(fit.mesh.vertices.len(), base.vertices.len());
        assert_eq!(fit.mesh.indices, base.indices);
        assert_eq!(fit.landmarks.len(), 32);
        assert!(fit.mean_error < 0.01, "mean error {}", fit.mean_error);
        let (lo, hi) = fit
            .mesh
            .vertices
            .iter()
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), v| {
                (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v)))
            });
        let c = (lo + hi) * 0.5;
        assert!(c.distance(Vec3::new(3.0, 1.0, -2.0)) < 0.02, "centre {c}");
        assert!(
            ((hi - lo) - Vec3::new(2.8, 1.6, 2.0)).length() < 0.05,
            "size {}",
            hi - lo
        );
    }

    /// A moved landmark is where its base point goes.
    #[test]
    fn a_moved_landmark_is_kept() {
        let base = sphere(0.5, Vec3::ZERO, Vec3::ONE);
        let scan = sphere(1.0, Vec3::ZERO, Vec3::ONE);
        let s = WrapSettings {
            moved: vec![Moved {
                vertex: 5,
                at: [0.0, 1.2, 0.0],
            }],
            ..Default::default()
        };
        let fit = wrap(&base, &scan, &s);
        let v = Vec3::from(fit.mesh.vertices[5]);
        assert!(v.distance(Vec3::new(0.0, 1.2, 0.0)) < 1e-4, "{v}");
        assert!(fit
            .landmarks
            .iter()
            .any(|l| l.moved && l.at == Vec3::new(0.0, 1.2, 0.0)));
    }
}
