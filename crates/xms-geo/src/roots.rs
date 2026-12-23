//! Where curves grow on a skin, and the frames they are carried by: the
//! foundation of the groom (`docs/dev/groom.md`).
//!
//! **Roots that keep their identity.** Each polygon of the skin has its own
//! sequence of candidate places, from the seed, the polygon and the
//! candidate's number alone. How many of them a polygon tries comes from its
//! area and how many roots are wanted; each is kept as often as the density
//! where it lands (0 to 1). So more roots, or a repainted density, only
//! lengthen or shorten each polygon's sequence and change the candidates
//! where the paint changed: every other root keeps its place and its key, the
//! polygon and its number there (`Root::face`, `Root::index`). How many come
//! out is about the number asked for, not exactly: exact would renumber them
//! all whenever anything changed.
//!
//! **Frames.** At a root, the skin's: its normal there, a tangent along the
//! polygon's U and the third square to both, so what is kept relative to it
//! turns with the skin. Along a curve, rotation-minimising frames (Wang,
//! Jüttler, Zheng and Liu 2008, the double reflection), so a twist or an
//! offset is carried along without spinning.

use std::sync::Arc;

use crate::mesh_colors::corner_weights;
use crate::{Attr, Column, Context, Geo, Role, Topology};

/// What a curve grown from a root keeps of it, per curve (face context): the
/// polygon of the skin it grows from and its number there (its key), its
/// place on that polygon, a number from the key, and the skin's frame there.
pub const ROOT_POLYGON: &str = "rootPolygon";
pub const ROOT_INDEX: &str = "rootIndex";
pub const ROOT_PARAM_UV: &str = "rootParamUV";
pub const ID: &str = "id";
pub const ROOT_NORMAL: &str = "rootNormal";
pub const ROOT_TANGENT: &str = "rootTangent";

pub type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(a: V3, or: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-12 {
        mul(a, 1.0 / l)
    } else {
        or
    }
}

/// A root on the skin: polygon `face`, its `index`-th candidate there (the
/// two are its key), at `uv` on the polygon (its Param UV, as places on a
/// surface are).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root {
    pub face: u32,
    pub index: u32,
    pub uv: [f32; 2],
}

impl Root {
    /// A number for the root, from its key: for seeds and ICE. Two roots may
    /// rarely share one; what must tell roots apart uses the key.
    pub fn id(&self) -> i32 {
        (hash(0x6964, self.face, self.index) >> 1) as i32
    }
}

/// A well-mixed number from three (SplitMix64's finaliser).
fn hash(seed: u32, a: u32, b: u32) -> u64 {
    let mut z = ((seed as u64) << 40)
        ^ ((a as u64) << 20).wrapping_add(0x9E37_79B9_7F4A_7C15)
        ^ (b as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number in [0, 1) for candidate `k` of polygon `f`, draw `d`.
fn unit(seed: u32, f: u32, k: u32, d: u32) -> f32 {
    (hash(seed.wrapping_add(d.wrapping_mul(0x9E37)), f, k) >> 40) as f32 / (1u64 << 24) as f32
}

/// A polygon mesh's corner counts, its corners, and each polygon's first
/// corner.
fn polygons(geo: &Geo) -> Option<(&[u32], &[u32], Vec<u32>)> {
    let Topology::Mesh { counts, indices, .. } = &geo.topology else {
        return None;
    };
    let mut first = Vec::with_capacity(counts.len());
    let mut at = 0u32;
    for &n in counts.iter() {
        first.push(at);
        at += n;
    }
    Some((counts, indices, first))
}

/// Where a place on polygon `f` is (its corners at `points`).
pub fn position(geo: &Geo, points: &[V3], f: u32, uv: [f32; 2]) -> Option<V3> {
    let (counts, indices, first) = polygons(geo)?;
    let n = *counts.get(f as usize)?;
    let mut w = Vec::with_capacity(8);
    corner_weights(n, uv, &mut w);
    let mut p = [0.0; 3];
    for (k, x) in w {
        let i = indices[(first[f as usize] + k) as usize] as usize;
        p = add(p, mul(points.get(i).copied().unwrap_or_default(), x));
    }
    Some(p)
}

/// A polygon's area, as a fan from its first corner.
fn area(points: &[V3], corners: &[u32]) -> f32 {
    let at = |k: usize| points.get(corners[k] as usize).copied().unwrap_or_default();
    (1..corners.len().saturating_sub(1))
        .map(|k| {
            0.5 * dot(
                cross(sub(at(k), at(0)), sub(at(k + 1), at(0))),
                cross(sub(at(k), at(0)), sub(at(k + 1), at(0))),
            )
            .sqrt()
        })
        .sum()
}

/// Candidate `k`'s place on a polygon of `n` corners, from two numbers in
/// [0, 1): even over a triangle (folded); bilinear over a quad; on a polygon
/// of more corners, an edge's fan to the middle picked, then even over it.
fn candidate(n: u32, a: f32, b: f32, c: f32) -> [f32; 2] {
    match n {
        3 => {
            if a + b > 1.0 {
                [1.0 - a, 1.0 - b]
            } else {
                [a, b]
            }
        }
        4 => [a, b],
        _ => {
            // The fan of edge e (picked evenly, not by its area: near enough
            // for a polygon of more corners): even over its triangle, a
            // point (a, b) folded into it, then along the edge by t at its
            // height v towards the middle.
            let e = ((c * n as f32) as u32).min(n - 1);
            let (t, x) = if a + b > 1.0 { (1.0 - a, 1.0 - b) } else { (a, b) };
            let v = x;
            let t = if v < 1.0 { (t / (1.0 - v)).min(1.0) } else { 0.5 };
            [(e as f32 + t) / n as f32, v]
        }
    }
}

/// About `count` roots on a polygon mesh's skin, each kept as often as
/// `density` where it lands (clamped to 0 to 1: 1 everywhere for an even
/// spread), the same for the same seed (see the module's notes). Areas are
/// the mesh's own (its points as they are). Empty when it has no polygons.
pub fn roots(geo: &Geo, count: usize, seed: u32, density: impl Fn(u32, [f32; 2]) -> f32) -> Vec<Root> {
    let Some((counts, indices, first)) = polygons(geo) else {
        return vec![];
    };
    let points = geo.points();
    let areas: Vec<f32> = (0..counts.len())
        .map(|f| {
            let s = first[f] as usize;
            area(points, &indices[s..s + counts[f] as usize])
        })
        .collect();
    // Candidates per unit of area: as many as `count` at a density of 1 over
    // the whole skin, and as many more as the density keeps fewer of.
    let mut weighted = 0.0f64;
    for (f, &a) in areas.iter().enumerate() {
        let n = counts[f];
        let mean: f32 = [[0.5, 0.5], [0.2, 0.2], [0.8, 0.2], [0.2, 0.8], [0.8, 0.8]]
            .iter()
            .map(|uv| density(f as u32, if n == 3 { [uv[0] * 0.66, uv[1] * 0.33] } else { *uv }).clamp(0.0, 1.0))
            .sum::<f32>()
            / 5.0;
        weighted += (a * mean) as f64;
    }
    if weighted <= 0.0 || count == 0 {
        return vec![];
    }
    let rate = count as f64 / weighted;
    let mut out = Vec::with_capacity(count + count / 8);
    for (f, &a) in areas.iter().enumerate() {
        let f = f as u32;
        let n = counts[f as usize];
        if n < 3 {
            continue;
        }
        // Its number of candidates, the fraction made up by a draw of its own
        // so small polygons still get their share.
        let want = a as f64 * rate;
        let tries = want.floor() as u32 + (unit(seed, f, u32::MAX, 0) < want.fract() as f32) as u32;
        for k in 0..tries {
            let uv = candidate(n, unit(seed, f, k, 1), unit(seed, f, k, 2), unit(seed, f, k, 3));
            if unit(seed, f, k, 4) < density(f, uv).clamp(0.0, 1.0) {
                out.push(Root { face: f, index: k, uv });
            }
        }
    }
    out
}

/// The skin's frame at a root: its normal there (the points' `normals`,
/// blended as the place is), a tangent along the polygon's U made square to
/// it, and the third square to both, as (tangent, normal, bitangent).
pub fn root_frame(geo: &Geo, points: &[V3], normals: &[V3], f: u32, uv: [f32; 2]) -> Option<[V3; 3]> {
    let n = normalize(position(geo, normals, f, uv)?, [0.0, 1.0, 0.0]);
    // Along U: a small step either side, within the polygon.
    let h = 1e-3;
    let (a, b) = ((uv[0] - h).max(0.0), (uv[0] + h).min(1.0));
    let du = sub(
        position(geo, points, f, [b, uv[1]])?,
        position(geo, points, f, [a, uv[1]])?,
    );
    let mut t = sub(du, mul(n, dot(du, n)));
    if dot(t, t) < 1e-20 {
        // U along the normal, or a polygon with no size: any square to it.
        t = cross(
            n,
            if n[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            },
        );
    }
    let t = normalize(t, [1.0, 0.0, 0.0]);
    Some([t, n, cross(t, n)])
}

/// Puts on `curves`, one per curve in order, what each keeps of its root
/// (`ROOT_POLYGON` and the rest), the frames at the roots on `skin` (its
/// points at `points`, their normals `normals`). Fewer roots than curves:
/// the last curves keep none.
pub fn put_roots(curves: &mut Geo, roots: &[Root], skin: &Geo, points: &[V3], normals: &[V3]) {
    let n = curves.count(Context::Face).min(roots.len());
    let roots = &roots[..n];
    let frames: Vec<[V3; 3]> = roots
        .iter()
        .map(|r| {
            root_frame(skin, points, normals, r.face, r.uv).unwrap_or([
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ])
        })
        .collect();
    let mut set = |name: &str, column: Column, role: Role| curves.set(Context::Face, name, Attr::new(column, role));
    set(
        ROOT_POLYGON,
        Column::Int(Arc::new(roots.iter().map(|r| r.face as i32).collect())),
        Role::None,
    );
    set(
        ROOT_INDEX,
        Column::Int(Arc::new(roots.iter().map(|r| r.index as i32).collect())),
        Role::None,
    );
    set(
        ROOT_PARAM_UV,
        Column::Vec2(Arc::new(roots.iter().map(|r| r.uv).collect())),
        Role::None,
    );
    set(
        ID,
        Column::Int(Arc::new(roots.iter().map(|r| r.id()).collect())),
        Role::None,
    );
    set(
        ROOT_NORMAL,
        Column::Vec3(Arc::new(frames.iter().map(|f| f[1]).collect())),
        Role::Normal,
    );
    set(
        ROOT_TANGENT,
        Column::Vec3(Arc::new(frames.iter().map(|f| f[0]).collect())),
        Role::Vector,
    );
}

/// Each point's frame along its curve (`curve_frames`), every curve of
/// `geo` started from its `ROOT_NORMAL` where it has one, else from up (as
/// `frames::curve_normals`). `None` for what is not curves.
pub fn frames_along(geo: &Geo) -> Option<Vec<[V3; 3]>> {
    let Topology::Curves { counts, .. } = &geo.topology else {
        return None;
    };
    let starts = geo.attr(Context::Face, ROOT_NORMAL).and_then(|a| a.column.vec3s());
    let pts = geo.points();
    let mut out = Vec::with_capacity(pts.len());
    let mut first = 0usize;
    for (c, &n) in counts.iter().enumerate() {
        let curve = pts.get(first..first + n as usize).unwrap_or(&[]);
        first += n as usize;
        let start = starts.and_then(|s| s.get(c)).copied().unwrap_or([0.0, 1.0, 0.0]);
        out.extend(curve_frames(curve, start));
    }
    out.resize(pts.len(), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    Some(out)
}

/// Rotation-minimising frames along a curve's points, as (tangent, normal,
/// bitangent) at each: the first normal is `normal` made square to the
/// first tangent, and each next is carried from the last by two reflections,
/// so the frames do not spin about the curve.
pub fn curve_frames(points: &[V3], normal: V3) -> Vec<[V3; 3]> {
    let n = points.len();
    if n == 0 {
        return vec![];
    }
    let tangent = |i: usize| -> V3 {
        let (a, b) = match n {
            1 => return [0.0, 1.0, 0.0],
            _ if i == 0 => (points[0], points[1]),
            _ if i == n - 1 => (points[n - 2], points[n - 1]),
            _ => (points[i - 1], points[i + 1]),
        };
        normalize(sub(b, a), [0.0, 1.0, 0.0])
    };
    let t0 = tangent(0);
    let mut r = sub(normal, mul(t0, dot(normal, t0)));
    if dot(r, r) < 1e-20 {
        r = cross(
            t0,
            if t0[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            },
        );
    }
    let mut r = normalize(r, [1.0, 0.0, 0.0]);
    let mut t = t0;
    let mut out = Vec::with_capacity(n);
    out.push([t, r, cross(t, r)]);
    for i in 1..n {
        let ti = tangent(i);
        let v1 = sub(points[i], points[i - 1]);
        let c1 = dot(v1, v1);
        if c1 > 1e-20 {
            let rl = sub(r, mul(v1, 2.0 / c1 * dot(v1, r)));
            let tl = sub(t, mul(v1, 2.0 / c1 * dot(v1, t)));
            let v2 = sub(ti, tl);
            let c2 = dot(v2, v2);
            r = if c2 > 1e-20 {
                sub(rl, mul(v2, 2.0 / c2 * dot(v2, rl)))
            } else {
                rl
            };
        }
        r = normalize(sub(r, mul(ti, dot(r, ti))), r);
        t = ti;
        out.push([t, r, cross(t, r)]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of `n` by `n` unit quads in XZ, its normals up.
    fn grid(n: u32) -> Geo {
        let mut pts = vec![];
        for j in 0..=n {
            for i in 0..=n {
                pts.push([i as f32, 0.0, j as f32]);
            }
        }
        let (mut counts, mut idx) = (vec![], vec![]);
        for j in 0..n {
            for i in 0..n {
                let a = j * (n + 1) + i;
                counts.push(4);
                idx.extend([a, a + n + 1, a + n + 2, a + 1]);
            }
        }
        Geo::from_polygons(pts, counts, idx)
    }

    /// About as many as asked for, spread by area; the same for the same
    /// seed, others for another.
    #[test]
    fn about_count_roots_spread_by_area() {
        let g = grid(10);
        let r = roots(&g, 5000, 1, |_, _| 1.0);
        assert!((4700..5300).contains(&r.len()), "{}", r.len());
        assert_eq!(r, roots(&g, 5000, 1, |_, _| 1.0));
        assert_ne!(r, roots(&g, 5000, 2, |_, _| 1.0));
        // Each unit quad about a hundredth of them.
        let first = r.iter().filter(|x| x.face == 0).count();
        assert!((25..80).contains(&first), "{first}");
    }

    /// More roots keep those there: same keys, same places.
    #[test]
    fn more_roots_keep_the_roots_there() {
        let g = grid(6);
        let few = roots(&g, 500, 3, |_, _| 1.0);
        let many = roots(&g, 1500, 3, |_, _| 1.0);
        for r in &few {
            assert!(many.contains(r), "{r:?} lost");
        }
    }

    /// Painting more density keeps the roots already kept, and the density
    /// decides where they are: none where it is 0.
    #[test]
    fn density_decides_and_repainting_keeps_roots() {
        let g = grid(6);
        // Half the skin: polygons on the left.
        let left = |f: u32, _| if f % 6 < 3 { 1.0 } else { 0.0 };
        let all = |_, _| 1.0;
        let half = roots(&g, 1000, 5, left);
        assert!(half.iter().all(|r| r.face % 6 < 3));
        assert!((850..1150).contains(&half.len()), "{}", half.len());
        // The whole skin painted at the same rate per area (twice the count):
        // the left's roots kept.
        let whole = roots(&g, 2000, 5, all);
        let kept = half.iter().filter(|r| whole.contains(r)).count();
        assert_eq!(kept, half.len());
    }

    /// Roots land inside their polygon, triangles and five corners too.
    #[test]
    fn roots_land_on_their_polygon() {
        let pts = vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [1.0, 0.0, 2.0],
            [3.0, 0.0, -1.0],
            [4.0, 0.0, 0.0],
            [4.0, 0.0, 2.0],
            [3.0, 0.0, 3.0],
        ];
        let g = Geo::from_polygons(pts.clone(), vec![3, 5], vec![0, 1, 2, 1, 3, 4, 5, 6]);
        for r in roots(&g, 2000, 9, |_, _| 1.0) {
            let p = position(&g, &pts, r.face, r.uv).unwrap();
            let inside = if r.face == 0 {
                p[0] <= 2.0 + 1e-4
            } else {
                p[0] >= 1.0 - 1e-4
            };
            assert!(
                inside && r.uv[0] >= 0.0 && r.uv[1] >= 0.0 && r.uv[0] <= 1.0 && r.uv[1] <= 1.0,
                "{r:?} at {p:?}"
            );
        }
    }

    /// The frame at a root: the normal up, the tangent along U, square.
    #[test]
    fn a_root_frame_follows_the_skin() {
        let g = grid(2);
        let normals = vec![[0.0, 1.0, 0.0]; g.point_count()];
        let [t, n, b] = root_frame(&g, g.points(), &normals, 0, [0.3, 0.6]).unwrap();
        assert!((n[1] - 1.0).abs() < 1e-6);
        // U runs from corner 0 to corner 3: along X.
        assert!((t[0] - 1.0).abs() < 1e-4, "{t:?}");
        assert!(dot(t, n).abs() < 1e-6 && dot(b, t).abs() < 1e-6 && dot(b, n).abs() < 1e-6);
        // Turned with the skin: the same place on the skin rotated a quarter
        // about Y gives the frame rotated too.
        let turned: Vec<V3> = g.points().iter().map(|p| [p[2], p[1], -p[0]]).collect();
        let [t2, _, _] = root_frame(&g, &turned, &normals, 0, [0.3, 0.6]).unwrap();
        assert!((t2[2] + 1.0).abs() < 1e-4, "{t2:?}");
    }

    /// Along a straight curve the frames do not turn; along a bend they stay
    /// square and unit; along a helix they do not spin about it.
    #[test]
    fn curve_frames_do_not_spin() {
        let straight: Vec<V3> = (0..6).map(|i| [0.0, i as f32, 0.0]).collect();
        let f = curve_frames(&straight, [1.0, 0.0, 0.0]);
        assert!(f.iter().all(|[_, r, _]| (r[0] - 1.0).abs() < 1e-6));
        let bend: Vec<V3> = (0..20)
            .map(|i| {
                let a = i as f32 * 0.1;
                [a.sin() * 3.0, a.cos() * 3.0, i as f32 * 0.2]
            })
            .collect();
        let f = curve_frames(&bend, [0.0, 0.0, 1.0]);
        for [t, r, b] in &f {
            for v in [t, r, b] {
                assert!((dot(*v, *v) - 1.0).abs() < 1e-4);
            }
            assert!(dot(*t, *r).abs() < 1e-3 && dot(*t, *b).abs() < 1e-3);
        }
        // Rotation-minimising: each normal turns as little as it can, so
        // consecutive ones stay close.
        for w in f.windows(2) {
            assert!(dot(w[0][1], w[1][1]) > 0.95);
        }
    }

    /// Curves grown from roots keep them, and their frames start from the
    /// skin's normal at the root.
    #[test]
    fn curves_keep_their_roots_and_frames_start_there() {
        let skin = grid(2);
        let normals = vec![[0.0, 0.0, 1.0]; skin.point_count()];
        let rs = roots(&skin, 4, 1, |_, _| 1.0);
        assert!(!rs.is_empty());
        // One upright curve of three points per root.
        let mut pts = vec![];
        for r in &rs {
            let p = position(&skin, skin.points(), r.face, r.uv).unwrap();
            pts.extend([p, add(p, [0.0, 1.0, 0.0]), add(p, [0.0, 2.0, 0.0])]);
        }
        let mut curves = Geo::from_points(pts);
        curves.topology = Topology::curves(
            vec![3; rs.len()],
            crate::CurveBasis::Linear,
            crate::CurveWrap::Nonperiodic,
        );
        put_roots(&mut curves, &rs, &skin, skin.points(), &normals);
        let ids = curves.attr(Context::Face, ID).unwrap().column.ints().unwrap().to_vec();
        assert_eq!(ids, rs.iter().map(|r| r.id()).collect::<Vec<_>>());
        assert_eq!(
            curves.attr(Context::Face, ROOT_POLYGON).unwrap().column.ints().unwrap()[0],
            rs[0].face as i32
        );
        // The skin's normal here is +Z (as given), square to the upright
        // curve: every frame along it starts and stays there.
        let f = frames_along(&curves).unwrap();
        assert!(f.iter().all(|[_, n, _]| (n[2] - 1.0).abs() < 1e-5), "{:?}", f[0]);
    }
}
