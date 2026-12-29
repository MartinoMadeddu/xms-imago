//! Curves and points as lines: what the viewport draws of them, and how curves
//! of different kinds are merged.
//!
//! Curves keep their control points and their basis (Bézier, B-spline,
//! Catmull-Rom or linear) as USD gives them; they are evaluated into polylines
//! only to be drawn, a few steps per segment. Points are drawn as small
//! crosses, their width when they have one.

use glam::Vec3;

use crate::types::{CurveBasis, CurveWrap, MeshData};

/// Steps per cubic segment when drawing (as curves are measured).
const STEPS: usize = xms_geo::curve::STEPS;

/// Above this many control points, curves are drawn by their control polylines:
/// a groom of millions of curves stays light, and its shape still reads.
const DENSE: usize = 2_000_000;

/// One curve as a polyline through `steps` points per segment
/// (`xms_geo::curve::polyline`).
pub fn polyline(cv: &[Vec3], basis: CurveBasis, wrap: CurveWrap, steps: usize) -> Vec<Vec3> {
    let cv: Vec<[f32; 3]> = cv.iter().map(|v| v.to_array()).collect();
    xms_geo::curve::polyline(&cv, basis, wrap, steps)
        .into_iter()
        .map(Vec3::from)
        .collect()
}

/// Each curve's control points, by curve.
fn curves(md: &MeshData) -> impl Iterator<Item = &[[f32; 3]]> + '_ {
    let mut at = 0usize;
    md.curve_counts.iter().filter_map(move |&n| {
        let (start, end) = (at, at + n as usize);
        at = end;
        md.curve_points.get(start..end)
    })
}

/// The curves as linear polylines: for merging curves of different kinds.
pub fn as_polylines(md: &MeshData) -> (Vec<[f32; 3]>, Vec<u32>) {
    if md.curve_basis == CurveBasis::Linear && md.curve_wrap != CurveWrap::Periodic {
        return (md.curve_points.clone(), md.curve_counts.clone());
    }
    let (mut points, mut counts) = (vec![], vec![]);
    for cv in curves(md) {
        let cv: Vec<Vec3> = cv.iter().map(|p| Vec3::from_array(*p)).collect();
        let line = polyline(&cv, md.curve_basis, md.curve_wrap, STEPS);
        counts.push(line.len() as u32);
        points.extend(line.iter().map(|p| p.to_array()));
    }
    (points, counts)
}

/// The curves as `lines` makes them, each line point with a colour: from
/// `colours` (one per control point), between those of the control points
/// either side of it. The points (not curves) are left out.
pub fn coloured_lines(md: &MeshData, colours: &[[f32; 4]]) -> (Vec<[f32; 3]>, Vec<u32>, Vec<[f32; 4]>) {
    let (mut pos, mut idx, mut col) = (vec![], vec![], vec![]);
    let dense = md.curve_points.len() > DENSE;
    let mut first = 0usize;
    for cv in curves(md) {
        let m = cv.len();
        let start = first;
        first += m;
        let line: Vec<Vec3> = {
            let cv: Vec<Vec3> = cv.iter().map(|p| Vec3::from_array(*p)).collect();
            if dense {
                cv
            } else {
                polyline(&cv, md.curve_basis, md.curve_wrap, STEPS)
            }
        };
        if line.len() < 2 {
            continue;
        }
        let base = pos.len() as u32;
        let l = line.len();
        for (j, p) in line.iter().enumerate() {
            pos.push(p.to_array());
            let s = j as f32 * (m.max(1) - 1) as f32 / (l - 1) as f32;
            let (a, t) = ((s.floor() as usize).min(m - 1), s.fract());
            let b = (a + 1).min(m - 1);
            let (ca, cb) = (
                colours.get(start + a).copied().unwrap_or([1.0; 4]),
                colours.get(start + b).copied().unwrap_or([1.0; 4]),
            );
            col.push([
                ca[0] + (cb[0] - ca[0]) * t,
                ca[1] + (cb[1] - ca[1]) * t,
                ca[2] + (cb[2] - ca[2]) * t,
                ca[3] + (cb[3] - ca[3]) * t,
            ]);
        }
        for k in 0..l as u32 - 1 {
            idx.extend([base + k, base + k + 1]);
        }
    }
    (pos, idx, col)
}

/// The curves as ribbons to be turned to the camera when drawn: per point of
/// each drawn line, its position, its tangent, its half width (`widths`:
/// per control point, per curve, one for all, or none: a pixel wide), its
/// place along the curve (0 root, 1 tip) and its colour (from `colours`, one
/// per control point, else white), twice (one each side); and the triangles
/// between. The points (not curves) are left out.
pub struct Ribbon {
    pub pos: Vec<[f32; 3]>,
    pub tangent: Vec<[f32; 3]>,
    pub half: Vec<f32>,
    pub along: Vec<f32>,
    pub colour: Vec<[f32; 4]>,
    pub triangles: Vec<u32>,
}

pub fn ribbons(md: &MeshData, colours: Option<&[[f32; 4]]>) -> Ribbon {
    let mut r = Ribbon {
        pos: vec![],
        tangent: vec![],
        half: vec![],
        along: vec![],
        colour: vec![],
        triangles: vec![],
    };
    let dense = md.curve_points.len() > DENSE;
    let total = md.curve_points.len();
    // Curves' widths come as a primvar like any other (points' are
    // `MeshData::widths`).
    let from_primvar: Vec<f32> = if md.widths.is_empty() {
        md.primvars
            .iter()
            .find(|p| p.name == "widths")
            .map(|p| p.values.iter().map(|v| v.first().copied().unwrap_or(0.0)).collect())
            .unwrap_or_default()
    } else {
        vec![]
    };
    let widths: &[f32] = if md.widths.is_empty() {
        &from_primvar
    } else {
        &md.widths
    };
    let width = |curve: usize, cv: usize| -> f32 {
        let w = widths;
        if w.len() == total {
            w[cv]
        } else if w.len() == md.curve_counts.len() {
            w[curve]
        } else {
            w.first().copied().unwrap_or(0.0)
        }
    };
    let mut first = 0usize;
    for (curve, cv) in curves(md).enumerate() {
        let m = cv.len();
        let start = first;
        first += m;
        let line: Vec<Vec3> = {
            let cv: Vec<Vec3> = cv.iter().map(|p| Vec3::from_array(*p)).collect();
            if dense {
                cv
            } else {
                polyline(&cv, md.curve_basis, md.curve_wrap, STEPS)
            }
        };
        let l = line.len();
        if l < 2 {
            continue;
        }
        let base = r.pos.len() as u32;
        for (j, p) in line.iter().enumerate() {
            let t = (line[(j + 1).min(l - 1)] - line[j.saturating_sub(1)]).normalize_or(Vec3::Y);
            // The control points either side, for the width and the colour.
            let s = j as f32 * (m.max(1) - 1) as f32 / (l - 1) as f32;
            let (a, f) = ((s.floor() as usize).min(m - 1), s.fract());
            let b = (a + 1).min(m - 1);
            let w = width(curve, start + a) * (1.0 - f) + width(curve, start + b) * f;
            let c = colours.map_or([1.0; 4], |cs| {
                let (ca, cb) = (
                    cs.get(start + a).copied().unwrap_or([1.0; 4]),
                    cs.get(start + b).copied().unwrap_or([1.0; 4]),
                );
                [
                    ca[0] + (cb[0] - ca[0]) * f,
                    ca[1] + (cb[1] - ca[1]) * f,
                    ca[2] + (cb[2] - ca[2]) * f,
                    ca[3] + (cb[3] - ca[3]) * f,
                ]
            });
            for _ in 0..2 {
                r.pos.push(p.to_array());
                r.tangent.push(t.to_array());
                r.half.push((w * 0.5).max(0.0));
                r.along.push(j as f32 / (l - 1) as f32);
                r.colour.push(c);
            }
        }
        for k in 0..l as u32 - 1 {
            let (a, b) = (base + 2 * k, base + 2 * k + 2);
            r.triangles.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    r
}

/// Whether there is anything to draw as lines.
pub fn has_strands(md: &MeshData) -> bool {
    !md.curve_counts.is_empty() || !md.points.is_empty()
}

/// Curves and points as line segments: positions and pairs of indices. About
/// how many line segments `lines` makes, without making them: each curve span
/// in `STEPS` (a dense groom as it is), three per point. What the Viewer's
/// budget counts for curves and points.
pub fn segments(md: &MeshData) -> usize {
    let curves = if md.curve_points.len() > DENSE {
        md.curve_points.len()
    } else {
        md.curve_points.len() * STEPS
    };
    curves + md.points.len() * 3
}

pub fn lines(md: &MeshData) -> (Vec<[f32; 3]>, Vec<u32>) {
    let (mut pos, mut idx): (Vec<[f32; 3]>, Vec<u32>) = (vec![], vec![]);
    let dense = md.curve_points.len() > DENSE;
    for cv in curves(md) {
        let line: Vec<Vec3> = {
            let cv: Vec<Vec3> = cv.iter().map(|p| Vec3::from_array(*p)).collect();
            if dense {
                cv
            } else {
                polyline(&cv, md.curve_basis, md.curve_wrap, STEPS)
            }
        };
        if line.len() < 2 {
            continue;
        }
        let base = pos.len() as u32;
        pos.extend(line.iter().map(|p| p.to_array()));
        for k in 0..line.len() as u32 - 1 {
            idx.extend([base + k, base + k + 1]);
        }
    }
    if !md.points.is_empty() {
        // Points without a width: a small fraction of the cloud's size.
        let (lo, hi) = md
            .points
            .iter()
            .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| {
                let p = Vec3::from_array(*p);
                (lo.min(p), hi.max(p))
            });
        let fallback = ((hi - lo).length() * 0.003).max(1e-4);
        for (i, p) in md.points.iter().enumerate() {
            let w = md.widths.get(i).or(md.widths.first()).copied().unwrap_or(0.0);
            let r = if w > 0.0 { w * 0.5 } else { fallback };
            let c = Vec3::from_array(*p);
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                let base = pos.len() as u32;
                pos.extend([(c - axis * r).to_array(), (c + axis * r).to_array()]);
                idx.extend([base, base + 1]);
            }
        }
    }
    (pos, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_and_points_become_segments() {
        let md = MeshData {
            curve_points: vec![[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
            curve_counts: vec![3],
            points: vec![[0.0, 5.0, 0.0]],
            widths: vec![0.2],
            ..Default::default()
        };
        let (pos, idx) = lines(&md);
        // Two segments for the linear curve, three for the cross.
        assert_eq!(idx.len() / 2, 2 + 3);
        assert!((pos[3][0] - (-0.1)).abs() < 1e-6);
    }

    /// Coloured lines take each control point's colour, and between two
    /// control points a colour between theirs.
    #[test]
    fn coloured_lines_blend_along_the_curve() {
        let md = MeshData {
            curve_points: vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 2.0, 0.0]],
            curve_counts: vec![3],
            curve_basis: CurveBasis::Linear,
            ..Default::default()
        };
        let (pos, idx, col) = coloured_lines(&md, &[[0.0; 4], [1.0; 4], [0.0; 4]]);
        assert_eq!(pos.len(), col.len());
        assert!(!idx.is_empty());
        assert_eq!(col[0], [0.0; 4]);
        assert_eq!(*col.last().unwrap(), [0.0; 4]);
        let mid = col.iter().cloned().fold(0.0f32, |a, c| a.max(c[0]));
        assert!((mid - 1.0).abs() < 1e-5, "the middle one's colour reached");
    }

    /// Ribbons take curves' widths from their widths primvar (where curves
    /// keep them), per point: half of each on either side.
    #[test]
    fn ribbons_follow_the_widths_primvar() {
        let md = MeshData {
            curve_points: vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            curve_counts: vec![2],
            curve_basis: CurveBasis::Linear,
            primvars: vec![crate::types::PrimVar {
                name: "widths".into(),
                interp: crate::types::PrimVarInterp::Vertex,
                values: vec![vec![0.2], vec![0.02]],
            }],
            ..Default::default()
        };
        let r = ribbons(&md, None);
        assert_eq!(r.half.first().copied(), Some(0.1));
        assert!((r.half.last().copied().unwrap() - 0.01).abs() < 1e-6);
        assert_eq!(r.triangles.len(), 6);
    }
}
