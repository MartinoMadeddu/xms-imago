//! Curves as they are drawn: a curve's control points evaluated by its basis
//! (Bézier, B-spline, Catmull-Rom or linear) and wrap, as USD defines them,
//! into a polyline of a few steps per segment. The Viewer draws that polyline,
//! and a curve's length and `curveu` are measured along it, so they follow the
//! curve that is seen, not its control points.

use crate::{CurveBasis, CurveWrap};

type V3 = [f32; 3];

/// Steps per cubic segment, to draw and to measure a curve. A multiple of 3,
/// so a Bézier curve's handles fall on steps.
pub const STEPS: usize = 6;

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn distance(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Whether a curve of `n` control points is too short for its cubic basis,
/// and is drawn through its control points.
fn too_short(n: usize, basis: CurveBasis, wrap: CurveWrap) -> bool {
    let periodic = wrap == CurveWrap::Periodic;
    match basis {
        CurveBasis::Linear => false,
        CurveBasis::Bezier => n + (periodic as usize) < 4,
        CurveBasis::Bspline | CurveBasis::CatmullRom => {
            let pinned = 2 * (wrap == CurveWrap::Pinned) as usize;
            n + pinned + if periodic { 3.min(n) } else { 0 } < 4
        }
    }
}

/// One curve as a polyline through `steps` points per segment. A linear
/// periodic curve comes back to its first point (two points do not close).
pub fn polyline(cv: &[V3], basis: CurveBasis, wrap: CurveWrap, steps: usize) -> Vec<V3> {
    if cv.len() < 2 {
        return cv.to_vec();
    }
    let periodic = wrap == CurveWrap::Periodic;
    if too_short(cv.len(), basis, wrap) {
        let mut out = cv.to_vec();
        if periodic && basis == CurveBasis::Bezier {
            out.push(cv[0]);
        }
        return out;
    }
    match basis {
        CurveBasis::Linear => {
            let mut out = cv.to_vec();
            if periodic && cv.len() > 2 {
                out.push(cv[0]);
            }
            out
        }
        CurveBasis::Bezier => {
            // Segments of four control points, each starting where the last ended.
            let mut pts = cv.to_vec();
            if periodic {
                pts.push(cv[0]);
            }
            let mut out = vec![pts[0]];
            let mut i = 0;
            while i + 3 < pts.len() {
                let [a, b, c, d] = [pts[i], pts[i + 1], pts[i + 2], pts[i + 3]];
                for k in 1..=steps {
                    let t = k as f32 / steps as f32;
                    let u = 1.0 - t;
                    out.push(add(
                        add(mul(a, u * u * u), mul(b, 3.0 * u * u * t)),
                        add(mul(c, 3.0 * u * t * t), mul(d, t * t * t)),
                    ));
                }
                i += 3;
            }
            out
        }
        CurveBasis::Bspline | CurveBasis::CatmullRom => {
            // Windows of four control points, one step apart. Periodic curves
            // repeat their first three; pinned ones get a phantom point at
            // each end, as USD defines them.
            let mut pts: Vec<V3> = Vec::with_capacity(cv.len() + 3);
            if wrap == CurveWrap::Pinned {
                pts.push(sub(mul(cv[0], 2.0), cv[1]));
            }
            pts.extend_from_slice(cv);
            if wrap == CurveWrap::Pinned {
                pts.push(sub(mul(cv[cv.len() - 1], 2.0), cv[cv.len() - 2]));
            }
            if periodic {
                pts.extend_from_slice(&cv[..3.min(cv.len())]);
            }
            let mut out = vec![];
            for w in pts.windows(4) {
                let first = if out.is_empty() { 0 } else { 1 };
                for k in first..=steps {
                    let t = k as f32 / steps as f32;
                    out.push(if basis == CurveBasis::Bspline {
                        bspline(w, t)
                    } else {
                        catmull_rom(w, t)
                    });
                }
            }
            out
        }
    }
}

fn bspline(p: &[V3], t: f32) -> V3 {
    let (t2, t3) = (t * t, t * t * t);
    let u = 1.0 - t;
    mul(
        add(
            add(mul(p[0], u * u * u), mul(p[1], 3.0 * t3 - 6.0 * t2 + 4.0)),
            add(mul(p[2], -3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0), mul(p[3], t3)),
        ),
        1.0 / 6.0,
    )
}

fn catmull_rom(p: &[V3], t: f32) -> V3 {
    let (t2, t3) = (t * t, t * t * t);
    let c1 = sub(p[2], p[0]);
    let c2 = sub(add(mul(p[0], 2.0), mul(p[2], 4.0)), add(mul(p[1], 5.0), p[3]));
    let c3 = sub(add(mul(p[1], 3.0), p[3]), add(p[0], mul(p[2], 3.0)));
    mul(add(add(mul(p[1], 2.0), mul(c1, t)), add(mul(c2, t2), mul(c3, t3))), 0.5)
}

/// Where each of a curve's `n` control points sits along its polyline (as
/// `polyline` makes it with `steps`): a position in steps, fractional between
/// two. A B-spline or Catmull-Rom point sits where its knot is (a B-spline's
/// curve passes near, not through it); the end points of a non-periodic one,
/// which the curve does not reach, at its ends.
fn control_steps(n: usize, basis: CurveBasis, wrap: CurveWrap, steps: usize, drawn: usize) -> Vec<f32> {
    let last = drawn.saturating_sub(1) as f32;
    let s = steps as f32;
    (0..n)
        .map(|k| {
            let k = k as f32;
            let at = if too_short(n, basis, wrap) {
                k
            } else {
                match (basis, wrap) {
                    (CurveBasis::Linear, _) => k,
                    (CurveBasis::Bezier, _) => k * s / 3.0,
                    (_, CurveWrap::Pinned) => k * s,
                    // The loop starts at the second point: the first is at
                    // the start of the last window.
                    (_, CurveWrap::Periodic) => ((k as usize + n - 1) % n) as f32 * s,
                    (_, CurveWrap::Nonperiodic) => (k - 1.0) * s,
                }
            };
            at.clamp(0.0, last)
        })
        .collect()
}

/// A curve as it is drawn, measured: its polyline (`polyline` with `STEPS`),
/// the length along it at each of its points, and how to go between a place
/// on it, its `u` (by length, as `curveu`: 0 to 1, a closed curve starting at
/// its first control point), and the weights of its control points there.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub line: Vec<V3>,
    along: Vec<f32>,
    /// The length at the first control point (0 unless the curve is closed).
    start: f32,
    pub length: f32,
    n: usize,
    basis: CurveBasis,
    wrap: CurveWrap,
}

impl Drawn {
    pub fn new(cv: &[V3], basis: CurveBasis, wrap: CurveWrap) -> Drawn {
        let line = polyline(cv, basis, wrap, STEPS);
        let mut along = Vec::with_capacity(line.len());
        let mut length = 0.0f32;
        for (k, &p) in line.iter().enumerate() {
            if k > 0 {
                length += distance(line[k - 1], p);
            }
            along.push(length);
        }
        let mut d = Drawn {
            line,
            along,
            start: 0.0,
            length,
            n: cv.len(),
            basis,
            wrap,
        };
        if wrap == CurveWrap::Periodic && !cv.is_empty() {
            d.start = d.length_at(d.control_steps()[0]);
        }
        d
    }

    /// The length along the line at step `s` (fractional between two).
    fn length_at(&self, s: f32) -> f32 {
        let Some(last) = self.along.len().checked_sub(1) else {
            return 0.0;
        };
        let s = s.clamp(0.0, last as f32);
        let i = (s.floor() as usize).min(last);
        let j = (i + 1).min(last);
        self.along[i] + (self.along[j] - self.along[i]) * (s - i as f32)
    }

    fn control_steps(&self) -> Vec<f32> {
        control_steps(self.n, self.basis, self.wrap, STEPS, self.line.len())
    }

    /// The `u` at step `s` of the line.
    pub fn u_at(&self, s: f32) -> f32 {
        if self.length <= 0.0 {
            return 0.0;
        }
        let l = self.length_at(s);
        if self.wrap == CurveWrap::Periodic {
            (l - self.start).rem_euclid(self.length) / self.length
        } else {
            l / self.length
        }
    }

    /// The step of the line at `u`.
    pub fn step_at(&self, u: f32) -> f32 {
        let Some(last) = self.along.len().checked_sub(1) else {
            return 0.0;
        };
        let u = u.clamp(0.0, 1.0);
        let mut l = u * self.length;
        if self.wrap == CurveWrap::Periodic {
            l = (l + self.start).rem_euclid(self.length.max(f32::MIN_POSITIVE));
            if u >= 1.0 {
                l = self.start;
            }
        }
        let i = self.along.partition_point(|&a| a <= l).clamp(1, last.max(1)) - 1;
        let j = (i + 1).min(last);
        let span = self.along[j] - self.along[i];
        let t = if span > 0.0 { (l - self.along[i]) / span } else { 0.0 };
        (i as f32 + t.clamp(0.0, 1.0)).min(last as f32)
    }

    /// The control points (by their number on the curve) and their weights
    /// at `u`, into `out`: where they put the drawn curve, by its basis.
    /// Weights sum to 1; a cubic basis may give some below 0.
    pub fn weights(&self, u: f32, out: &mut Vec<(u32, f32)>) {
        out.clear();
        let n = self.n;
        if n == 0 {
            return;
        }
        if n == 1 {
            out.push((0, 1.0));
            return;
        }
        let s = self.step_at(u);
        let periodic = self.wrap == CurveWrap::Periodic;
        let wrap = |k: usize| (k % n) as u32;
        let linear = |out: &mut Vec<(u32, f32)>, s: f32| {
            let last = self.line.len().saturating_sub(1).max(1);
            let i = (s.floor() as usize).min(last - 1);
            let t = s - i as f32;
            out.extend([(wrap(i), 1.0 - t), (wrap(i + 1), t)]);
        };
        if self.basis == CurveBasis::Linear || too_short(n, self.basis, self.wrap) {
            return linear(out, s);
        }
        let steps = STEPS as f32;
        let windows = match self.basis {
            CurveBasis::Bezier => (n + periodic as usize - 1) / 3,
            _ => self.line.len().saturating_sub(1) / STEPS,
        }
        .max(1);
        let w = ((s / steps).floor() as usize).min(windows - 1);
        let t = (s / steps - w as f32).clamp(0.0, 1.0);
        let (t2, t3, v) = (t * t, t * t * t, 1.0 - t);
        match self.basis {
            CurveBasis::Bezier => {
                let k = [v * v * v, 3.0 * v * v * t, 3.0 * v * t2, t3];
                out.extend((0..4).map(|i| (wrap(3 * w + i), k[i])));
            }
            _ => {
                let k = if self.basis == CurveBasis::Bspline {
                    [
                        v * v * v / 6.0,
                        (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0,
                        (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0,
                        t3 / 6.0,
                    ]
                } else {
                    [
                        (-t + 2.0 * t2 - t3) / 2.0,
                        (2.0 - 5.0 * t2 + 3.0 * t3) / 2.0,
                        (t + 4.0 * t2 - 3.0 * t3) / 2.0,
                        (-t2 + t3) / 2.0,
                    ]
                };
                for (i, &k) in k.iter().enumerate() {
                    let p = w + i;
                    if self.wrap == CurveWrap::Pinned {
                        // A phantom end point is twice the end, less its
                        // neighbour.
                        match p {
                            0 => out.extend([(0, 2.0 * k), (1, -k)]),
                            p if p == n + 1 => out.extend([(wrap(n - 1), 2.0 * k), (wrap(n - 2), -k)]),
                            p => out.push((wrap(p - 1), k)),
                        }
                    } else {
                        out.push((wrap(p), k));
                    }
                }
            }
        }
    }
}

/// A curve's length along its polyline, and each control point's `curveu`:
/// how far along that length it sits, 0 to 1. On a closed curve, the first
/// point is at 0 and the way back to it counts in the length.
pub fn length_and_u(cv: &[V3], basis: CurveBasis, wrap: CurveWrap) -> (f32, Vec<f32>) {
    let d = Drawn::new(cv, basis, wrap);
    if d.line.is_empty() {
        return (0.0, vec![0.0; cv.len()]);
    }
    let u = d.control_steps().into_iter().map(|s| d.u_at(s)).collect();
    (d.length, u)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> Vec<V3> {
        (0..n).map(|k| [k as f32, 0.0, 0.0]).collect()
    }

    #[test]
    fn a_bezier_segment_ends_on_its_end_points() {
        let cv = [[0.0, 0.0, 0.0], [1.0, 2.0, 0.0], [2.0, 2.0, 0.0], [3.0, 0.0, 0.0]];
        let l = polyline(&cv, CurveBasis::Bezier, CurveWrap::Nonperiodic, 4);
        assert_eq!(l.len(), 5);
        assert_eq!(l[0], cv[0]);
        assert_eq!(l[4], cv[3]);
    }

    #[test]
    fn a_catmull_rom_curve_passes_through_its_inner_points() {
        let cv = [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0], [3.0, 1.0, 0.0]];
        let l = polyline(&cv, CurveBasis::CatmullRom, CurveWrap::Nonperiodic, 4);
        assert!(distance(l[0], cv[1]) < 1e-6 && distance(l[4], cv[2]) < 1e-6);
    }

    #[test]
    fn a_pinned_bspline_reaches_its_ends() {
        let cv = [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [2.0, 0.0, 0.0], [3.0, 1.0, 0.0]];
        let l = polyline(&cv, CurveBasis::Bspline, CurveWrap::Pinned, 4);
        assert!(distance(l[0], cv[0]) < 1e-6 && distance(l[l.len() - 1], cv[3]) < 1e-6);
    }

    /// Along a straight line of evenly spaced points, every basis measures the
    /// curve it draws: a B-spline's is shorter than its control points (its
    /// ends are not reached), the others' the same.
    #[test]
    fn a_curve_is_measured_along_what_is_drawn() {
        let (l, u) = length_and_u(&line(4), CurveBasis::Bezier, CurveWrap::Nonperiodic);
        assert!((l - 3.0).abs() < 1e-5);
        assert_eq!((u[0], u[3]), (0.0, 1.0));
        let (l, u) = length_and_u(&line(5), CurveBasis::CatmullRom, CurveWrap::Nonperiodic);
        assert!((l - 2.0).abs() < 1e-5, "from the second point to the fourth: {l}");
        assert!((u[2] - 0.5).abs() < 1e-5);
        let (l, u) = length_and_u(&line(5), CurveBasis::Bspline, CurveWrap::Nonperiodic);
        assert!((l - 2.0).abs() < 1e-5, "{l}");
        let want = [0.0, 0.0, 0.5, 1.0, 1.0];
        assert!(u.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5), "{u:?}");
        let (l, u) = length_and_u(&line(4), CurveBasis::Bspline, CurveWrap::Pinned);
        assert!((l - 3.0).abs() < 1e-5, "{l}");
        assert!(u.windows(2).all(|w| w[0] < w[1]), "{u:?}");
    }

    /// A closed curve starts at its first point, and the way back counts.
    #[test]
    fn a_closed_curve_starts_at_its_first_point() {
        let square = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]];
        let (l, u) = length_and_u(&square, CurveBasis::Linear, CurveWrap::Periodic);
        assert!((l - 4.0).abs() < 1e-6);
        assert_eq!(u, vec![0.0, 0.25, 0.5, 0.75]);
        let (_, u) = length_and_u(&square, CurveBasis::Bspline, CurveWrap::Periodic);
        assert_eq!(u[0], 0.0);
        assert!(u.windows(2).all(|w| w[0] < w[1]), "{u:?}");
    }

    /// Weights at a place's u put it back where it was on the drawn curve,
    /// for every basis and wrap; and a step's u comes back to the step.
    #[test]
    fn weights_put_a_place_back_on_the_drawn_curve() {
        let cv = [
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [2.0, -1.0, 0.0],
            [3.0, 1.0, 1.0],
            [4.0, 0.0, 0.0],
            [5.0, 2.0, 0.0],
            [6.0, 0.0, 0.0],
        ];
        let mut w = vec![];
        for basis in [
            CurveBasis::Linear,
            CurveBasis::Bezier,
            CurveBasis::Bspline,
            CurveBasis::CatmullRom,
        ] {
            for wrap in [CurveWrap::Nonperiodic, CurveWrap::Pinned, CurveWrap::Periodic] {
                let d = Drawn::new(&cv, basis, wrap);
                let last = (d.line.len() - 1) as f32;
                for s in [0.0, 1.5, 4.0, 5.0, 7.25, 9.0, last - 0.5, last - 1.0]
                    .into_iter()
                    .filter(|&s| s < last)
                {
                    let u = d.u_at(s);
                    let back = d.step_at(u);
                    assert!((back - s).abs() < 1e-3, "{basis:?} {wrap:?}: step {s} came back {back}");
                    d.weights(u, &mut w);
                    let at = w.iter().fold([0.0; 3], |a, &(k, x)| add(a, mul(cv[k as usize], x)));
                    assert!((w.iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-5);
                    if s.fract() != 0.0 {
                        continue; // between steps, the curve bulges off the line
                    }
                    let want = d.line[s as usize];
                    assert!(
                        distance(at, want) < 0.05,
                        "{basis:?} {wrap:?} at step {s}: {at:?}, not {want:?}"
                    );
                    assert!((w.iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-5);
                }
            }
        }
    }
}
