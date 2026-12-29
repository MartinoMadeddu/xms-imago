//! Mesh Colors (Yuksel, Keyser and House, 2010): values on a polygon mesh with
//! no UVs, each face a grid of samples of its own resolution. A face at level
//! `r` has `R = 2^r` segments along each edge; level 0 is its corners alone,
//! a value per point. Samples on a corner are the point's, shared by every face
//! around it; samples along an edge are the edge's, stored at the coarsest
//! level of its faces (a finer face blends between them where it has more), so
//! both faces read the same along it: no seams. The rest are the face's own.
//!
//! The grids follow the places on a face (a face and its Param UV, as Closest
//! Point and Scatter on Surface give them):
//! - a triangle, corners `c0 c1 c2`: sample `(i, j)` (`i + j <= R`) is at
//!   `u = i / R`, `v = j / R`, the corners weighed `1 − u − v`, `u`, `v`;
//! - a quad, corners `c0 c1 c2 c3`: sample `(i, j)` is at `u = i / R`,
//!   `v = j / R`, bilinear (`c0` at 0 0, `c1` at 0 1, `c2` at 1 1, `c3` at 1 0);
//! - five corners or more: one grid per edge, from the edge (`v = 0`) to the
//!   face's middle (`v = 1`, one sample, the corners' average), `u` going round
//!   the face an edge at a time.
//!
//! Values are read blended across the cell of samples holding a place
//! (`value_at`) or from its nearest sample (`nearest_at`, for IDs). Layouts are
//! shared by every channel painted at the same levels.

use std::collections::HashMap;
use std::sync::Arc;

use crate::Topology;

/// Where each sample of a mesh at given levels is: corners first (one per
/// point), then the edges', then the faces' own.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    counts: Arc<Vec<u32>>,
    indices: Arc<Vec<u32>>,
    points: u32,
    /// Each face's level.
    levels: Vec<u8>,
    /// Each face's first corner.
    first: Vec<u32>,
    /// The edge from each corner to the next of its face.
    corner_edge: Vec<u32>,
    edge_level: Vec<u8>,
    /// Each edge's level: its faces' coarsest.
    /// Where each edge's samples start (between its two points, from the
    /// lower point's number to the higher's).
    edge_start: Vec<u32>,
    face_start: Vec<u32>,
    len: usize,
}

/// One channel of Mesh Colors: its layout and a value per sample.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshColors {
    pub layout: Arc<Layout>,
    pub values: Arc<Vec<f32>>,
}

/// Samples along an edge of a face at `r`, stored at `edge_r`, and between
/// its two ends.
fn inner(r: u8) -> u32 {
    (1u32 << r) - 1
}

/// The face's own samples at level `r` with `n` corners.
fn own(n: u32, r: u8) -> u32 {
    let big = 1u32 << r;
    match n {
        0..=2 => 0,
        3 => (big - 1) * big.saturating_sub(2) / 2,
        4 => (big - 1) * (big - 1),
        // The middle, a spoke from each corner, each edge's grid.
        _ => 1 + n * (big - 1) + n * (big - 1) * (big - 1),
    }
}

/// A face's level for a density (samples per unit length) given its corners:
/// enough segments that its mean edge is `1 / density` apart or finer, as a
/// power of 2, up to `max`.
pub fn level_for(corners: &[[f32; 3]], density: f32, max: u8) -> u8 {
    let n = corners.len();
    if n < 2 || density <= 0.0 {
        return 0;
    }
    let mut total = 0.0f32;
    for k in 0..n {
        let (a, b) = (corners[k], corners[(k + 1) % n]);
        total += ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    }
    let segments = (total / n as f32 * density).ceil().max(1.0);
    (segments.log2().ceil() as u8).min(max)
}

impl Layout {
    /// The layout of a mesh's topology with `points` points, its faces at
    /// `levels` (one per face; missing ones at 0). `None` for curves or
    /// points.
    pub fn new(topology: &Topology, points: usize, levels: Vec<u8>) -> Option<Layout> {
        let Topology::Mesh { counts, indices, .. } = topology else {
            return None;
        };
        let faces = counts.len();
        let mut levels = levels;
        levels.resize(faces, 0);
        let mut first = Vec::with_capacity(faces);
        let mut corner_edge = vec![0u32; indices.len()];
        let mut edges: HashMap<(u32, u32), u32> = HashMap::with_capacity(indices.len());
        let mut edge_level: Vec<u8> = vec![];
        let mut start = 0u32;
        for (f, &n) in counts.iter().enumerate() {
            first.push(start);
            for k in 0..n {
                let a = indices[(start + k) as usize];
                let b = indices[(start + (k + 1) % n) as usize];
                let key = (a.min(b), a.max(b));
                let e = *edges.entry(key).or_insert_with(|| {
                    edge_level.push(u8::MAX);
                    edge_level.len() as u32 - 1
                });
                edge_level[e as usize] = edge_level[e as usize].min(levels[f]);
                corner_edge[(start + k) as usize] = e;
            }
            start += n;
        }
        let mut len = points as u32;
        let edge_start = edge_level
            .iter()
            .map(|&r| {
                let s = len;
                len += inner(r);
                s
            })
            .collect();
        let face_start = counts
            .iter()
            .zip(&levels)
            .map(|(&n, &r)| {
                let s = len;
                len += own(n, r);
                s
            })
            .collect();
        Some(Layout {
            counts: counts.clone(),
            indices: indices.clone(),
            points: points as u32,
            levels,
            first,
            corner_edge,
            edge_level,
            edge_start,
            face_start,
            len: len as usize,
        })
    }

    /// How many samples, every face's.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn levels(&self) -> &[u8] {
        &self.levels
    }

    /// Whether this is a layout of `topology` with `points` points.
    pub fn fits(&self, topology: &Topology, points: usize) -> bool {
        let Topology::Mesh { counts, indices, .. } = topology else {
            return false;
        };
        points as u32 == self.points
            && (Arc::ptr_eq(counts, &self.counts) || counts == &self.counts)
            && (Arc::ptr_eq(indices, &self.indices) || indices == &self.indices)
    }

    fn corner(&self, f: usize, k: u32) -> u32 {
        let n = self.counts[f];
        self.indices[(self.first[f] + k % n) as usize]
    }

    /// The sample `k` segments along face `f`'s edge from its corner `from`
    /// (to the next corner), the face at `big` segments: the edge's own, or
    /// between two of them where the edge is coarser than the face.
    fn along(&self, f: usize, from: u32, k: u32, big: u32) -> Smp {
        let n = self.counts[f];
        let (a, b) = (self.corner(f, from), self.corner(f, from + 1));
        let e = self.corner_edge[(self.first[f] + from % n) as usize] as usize;
        let edge_big = 1u32 << self.edge_level[e];
        let step = (big / edge_big).max(1);
        // The edge's sample `q` of its own, counted from `a`.
        let stored = |q: u32| -> usize {
            if q == 0 {
                return a as usize;
            }
            if q >= edge_big {
                return b as usize;
            }
            let q = if a > b { edge_big - q } else { q };
            (self.edge_start[e] + q - 1) as usize
        };
        let (q, rest) = (k / step, k % step);
        if rest == 0 {
            Smp::one(stored(q))
        } else {
            let t = rest as f32 / step as f32;
            Smp([stored(q), stored(q + 1)], [1.0 - t, t])
        }
    }

    /// The sample `(i, j)` of face `f`'s grid (of `sector`, the edge from that
    /// corner, on a face of five corners or more).
    fn sample(&self, f: usize, sector: u32, i: u32, j: u32) -> Smp {
        let n = self.counts[f];
        let r = self.levels[f];
        let big = 1u32 << r;
        let own = self.face_start[f] as usize;
        match n {
            3 => {
                if j == 0 {
                    self.along(f, 0, i, big)
                } else if i == 0 {
                    // From c2 back to c0: the third edge, the other way.
                    self.along(f, 2, big - j, big)
                } else if i + j == big {
                    self.along(f, 1, j, big)
                } else {
                    let row = (j - 1) * (big - 1) - (j - 1) * j / 2;
                    Smp::one(own + (row + i - 1) as usize)
                }
            }
            4 => {
                if i == 0 {
                    self.along(f, 0, j, big)
                } else if j == big {
                    self.along(f, 1, i, big)
                } else if i == big {
                    self.along(f, 2, big - j, big)
                } else if j == 0 {
                    self.along(f, 3, big - i, big)
                } else {
                    Smp::one(own + ((j - 1) * (big - 1) + i - 1) as usize)
                }
            }
            _ => {
                let e = sector % n;
                if j >= big {
                    Smp::one(own)
                } else if j == 0 {
                    self.along(f, e, i, big)
                } else if i == 0 {
                    Smp::one(own + (1 + e * (big - 1) + j - 1) as usize)
                } else if i == big {
                    Smp::one(own + (1 + ((e + 1) % n) * (big - 1) + j - 1) as usize)
                } else {
                    let grid = (big - 1) * (big - 1);
                    Smp::one(own + (1 + n * (big - 1) + e * grid + (j - 1) * (big - 1) + i - 1) as usize)
                }
            }
        }
    }

    /// Every sample of face `f` (some shared with its neighbours) with its
    /// place on the face, into `out`: those stored, not those its coarser
    /// edges blend.
    pub fn samples(&self, f: usize, out: &mut Vec<(usize, [f32; 2])>) {
        out.clear();
        let push = |out: &mut Vec<(usize, [f32; 2])>, s: Smp, uv: [f32; 2]| {
            if s.1[1] == 0.0 {
                out.push((s.0[0], uv));
            }
        };
        let n = self.counts[f];
        let big = 1u32 << self.levels[f];
        let s = big as f32;
        match n {
            0..=2 => out.extend((0..n).map(|k| (self.corner(f, k) as usize, [0.0, 0.0]))),
            3 => {
                for j in 0..=big {
                    for i in 0..=big - j {
                        push(out, self.sample(f, 0, i, j), [i as f32 / s, j as f32 / s]);
                    }
                }
            }
            4 => {
                for j in 0..=big {
                    for i in 0..=big {
                        push(out, self.sample(f, 0, i, j), [i as f32 / s, j as f32 / s]);
                    }
                }
            }
            _ => {
                push(out, self.sample(f, 0, 0, big), [0.0, 1.0]);
                for e in 0..n {
                    for j in 0..big {
                        for i in 0..big {
                            let u = (e as f32 + i as f32 / s) / n as f32;
                            push(out, self.sample(f, e, i, j), [u, j as f32 / s]);
                        }
                    }
                }
            }
        }
    }

    /// Where a place on face `f` is, from the mesh's points.
    pub fn position(&self, points: &[[f32; 3]], f: usize, uv: [f32; 2]) -> [f32; 3] {
        let mut w = Vec::with_capacity(8);
        corner_weights(self.counts[f], uv, &mut w);
        let mut p = [0.0f32; 3];
        for (k, x) in w {
            let q = points.get(self.corner(f, k) as usize).copied().unwrap_or_default();
            for a in 0..3 {
                p[a] += q[a] * x;
            }
        }
        p
    }

    /// Face `f` as small triangles through its grid, to draw it: the places
    /// of their corners into `places`, the triangles (into `places`, wound as
    /// the face is) into `tris`. Every point of the grid, also where an edge
    /// coarser than the face blends.
    pub fn grid(&self, f: usize, places: &mut Vec<[f32; 2]>, tris: &mut Vec<[u32; 3]>) {
        places.clear();
        tris.clear();
        let n = self.counts[f];
        let big = 1u32 << self.levels[f];
        let s = big as f32;
        match n {
            0..=2 => {}
            3 => {
                // Where each row starts: row j holds big + 1 - j places.
                let mut index = vec![];
                for j in 0..=big {
                    index.push(places.len() as u32);
                    for i in 0..=big - j {
                        places.push([i as f32 / s, j as f32 / s]);
                    }
                }
                let p = |i: u32, j: u32| index[j as usize] + i;
                for j in 0..big {
                    for i in 0..big - j {
                        tris.push([p(i, j), p(i + 1, j), p(i, j + 1)]);
                        if i + j + 1 < big {
                            tris.push([p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]);
                        }
                    }
                }
            }
            4 => {
                for j in 0..=big {
                    for i in 0..=big {
                        places.push([i as f32 / s, j as f32 / s]);
                    }
                }
                let p = |i: u32, j: u32| j * (big + 1) + i;
                for j in 0..big {
                    for i in 0..big {
                        tris.push([p(i, j), p(i, j + 1), p(i + 1, j + 1)]);
                        tris.push([p(i, j), p(i + 1, j + 1), p(i + 1, j)]);
                    }
                }
            }
            _ => {
                // The middle, then each edge's rows up to it.
                places.push([0.0, 1.0]);
                for e in 0..n {
                    let first = places.len() as u32;
                    for j in 0..big {
                        for i in 0..=big {
                            places.push([(e as f32 + i as f32 / s) / n as f32, j as f32 / s]);
                        }
                    }
                    let p = |i: u32, j: u32| first + j * (big + 1) + i;
                    for j in 0..big {
                        for i in 0..big {
                            if j + 1 == big {
                                tris.push([p(i, j), p(i + 1, j), 0]);
                            } else {
                                tris.push([p(i, j), p(i + 1, j), p(i + 1, j + 1)]);
                                tris.push([p(i, j), p(i + 1, j + 1), p(i, j + 1)]);
                            }
                        }
                    }
                }
            }
        }
    }

    /// How many faces.
    pub fn faces(&self) -> usize {
        self.counts.len()
    }

    /// The samples a place on face `f` reads, with their weights, into `out`:
    /// the cell of its grid holding it, blended.
    pub fn cell(&self, f: usize, uv: [f32; 2], out: &mut Vec<(usize, f32)>) {
        out.clear();
        let Some(&n) = self.counts.get(f) else { return };
        let big = 1u32 << self.levels[f];
        let s = big as f32;
        let (u, v) = (uv[0].clamp(0.0, 1.0), uv[1].clamp(0.0, 1.0));
        match n {
            0 => {}
            1 | 2 => out.push((self.corner(f, 0) as usize, 1.0)),
            3 => {
                let (x, y) = (u * s, v * s);
                let i = (x.floor() as u32).min(big - 1);
                let j = (y.floor() as u32).min(big - 1 - i);
                let (mut fx, mut fy) = ((x - i as f32).max(0.0), (y - j as f32).max(0.0));
                let upper = i + j + 1 < big && fx + fy > 1.0;
                if upper {
                    put(
                        out,
                        &[
                            (self.sample(f, 0, i + 1, j + 1), fx + fy - 1.0),
                            (self.sample(f, 0, i, j + 1), 1.0 - fx),
                            (self.sample(f, 0, i + 1, j), 1.0 - fy),
                        ],
                    );
                } else {
                    let over = fx + fy;
                    if over > 1.0 {
                        (fx, fy) = (fx / over, fy / over);
                    }
                    put(
                        out,
                        &[
                            (self.sample(f, 0, i, j), 1.0 - fx - fy),
                            (self.sample(f, 0, i + 1, j), fx),
                            (self.sample(f, 0, i, j + 1), fy),
                        ],
                    );
                }
            }
            _ => {
                // A quad's grid, or the grid of the edge the place is on.
                let (sector, t) = if n == 4 {
                    (0, u)
                } else {
                    let p = u * n as f32;
                    let e = (p.floor() as u32).min(n - 1);
                    (e, p - e as f32)
                };
                let (x, y) = (t * s, v * s);
                let (i, j) = ((x.floor() as u32).min(big - 1), (y.floor() as u32).min(big - 1));
                let (fx, fy) = (x - i as f32, y - j as f32);
                put(
                    out,
                    &[
                        (self.sample(f, sector, i, j), (1.0 - fx) * (1.0 - fy)),
                        (self.sample(f, sector, i + 1, j), fx * (1.0 - fy)),
                        (self.sample(f, sector, i, j + 1), (1.0 - fx) * fy),
                        (self.sample(f, sector, i + 1, j + 1), fx * fy),
                    ],
                );
            }
        }
    }
}

/// A sample of a face: stored (`one`), or blended from two an edge stores.
#[derive(Clone, Copy, Debug)]
struct Smp([usize; 2], [f32; 2]);

impl Smp {
    fn one(s: usize) -> Smp {
        Smp([s, s], [1.0, 0.0])
    }
}

/// The stored samples of a cell's samples, each weighed, into `out`.
fn put(out: &mut Vec<(usize, f32)>, cell: &[(Smp, f32)]) {
    for &(Smp(at, w), x) in cell {
        out.push((at[0], w[0] * x));
        if w[1] != 0.0 {
            out.push((at[1], w[1] * x));
        }
    }
}

/// The weights of face `f`'s corners at a place on it, as the places define
/// them (see the module's notes).
pub(crate) fn corner_weights(n: u32, uv: [f32; 2], out: &mut Vec<(u32, f32)>) {
    out.clear();
    let (u, v) = (uv[0].clamp(0.0, 1.0), uv[1].clamp(0.0, 1.0));
    match n {
        0 => {}
        1 | 2 => out.push((0, 1.0)),
        3 => out.extend([(0, 1.0 - u - v), (1, u), (2, v)]),
        4 => out.extend([
            (0, (1.0 - u) * (1.0 - v)),
            (1, (1.0 - u) * v),
            (2, u * v),
            (3, u * (1.0 - v)),
        ]),
        _ => {
            let s = u * n as f32;
            let e = (s.floor() as u32).min(n - 1);
            let t = s - e as f32;
            let mid = v / n as f32;
            out.extend((0..n).map(|k| {
                let w = if k == e {
                    (1.0 - v) * (1.0 - t)
                } else if k == (e + 1) % n {
                    (1.0 - v) * t
                } else {
                    0.0
                };
                (k, w + mid)
            }));
        }
    }
}

impl MeshColors {
    /// Every sample from a value per point: blended from the face's corners
    /// where it is, so the map reads as the points did.
    pub fn from_points(layout: Arc<Layout>, points: &[f32]) -> MeshColors {
        let mut values = vec![0.0f32; layout.len()];
        let (mut samples, mut w) = (vec![], vec![]);
        for f in 0..layout.counts.len() {
            layout.samples(f, &mut samples);
            for &(s, uv) in &samples {
                corner_weights(layout.counts[f], uv, &mut w);
                values[s] = w
                    .iter()
                    .map(|&(k, x)| points.get(layout.corner(f, k) as usize).copied().unwrap_or(0.0) * x)
                    .sum();
            }
        }
        for (p, v) in points.iter().enumerate().take(layout.points as usize) {
            values[p] = *v;
        }
        MeshColors {
            layout,
            values: Arc::new(values),
        }
    }

    /// The value at a place on face `f`, blended across its cell.
    pub fn value_at(&self, f: usize, uv: [f32; 2]) -> f32 {
        self.value_with(f, uv, &mut Vec::with_capacity(8))
    }

    /// `value_at`, with `w` to work in: for many places, one buffer.
    pub fn value_with(&self, f: usize, uv: [f32; 2], w: &mut Vec<(usize, f32)>) -> f32 {
        self.layout.cell(f, uv, w);
        w.iter()
            .map(|&(s, x)| self.values.get(s).copied().unwrap_or(0.0) * x)
            .sum()
    }

    /// `nearest_at`, with `w` to work in.
    pub fn nearest_with(&self, f: usize, uv: [f32; 2], w: &mut Vec<(usize, f32)>) -> f32 {
        self.layout.cell(f, uv, w);
        let best = w.iter().copied().fold(None, |b: Option<(usize, f32)>, x| match b {
            Some(b) if b.1 >= x.1 => Some(b),
            _ => Some(x),
        });
        best.and_then(|(s, _)| self.values.get(s).copied()).unwrap_or(0.0)
    }

    /// The value of the sample nearest a place on face `f`: an ID's, never
    /// blended.
    pub fn nearest_at(&self, f: usize, uv: [f32; 2]) -> f32 {
        let mut w = Vec::with_capacity(4);
        self.layout.cell(f, uv, &mut w);
        let best = w.iter().copied().fold(None, |b: Option<(usize, f32)>, x| match b {
            Some(b) if b.1 >= x.1 => Some(b),
            _ => Some(x),
        });
        best.and_then(|(s, _)| self.values.get(s).copied()).unwrap_or(0.0)
    }

    /// The value at each point: its corner sample.
    pub fn point_values(&self) -> &[f32] {
        &self.values[..(self.layout.points as usize).min(self.values.len())]
    }

    /// This channel at other levels of the same mesh: each new sample read
    /// where it is (blended, or `nearest` for IDs).
    pub fn resampled(&self, layout: Arc<Layout>, nearest: bool) -> MeshColors {
        let mut values = vec![0.0f32; layout.len()];
        let mut samples = vec![];
        for f in 0..layout.counts.len() {
            layout.samples(f, &mut samples);
            for &(s, uv) in &samples {
                values[s] = if nearest {
                    self.nearest_at(f, uv)
                } else {
                    self.value_at(f, uv)
                };
            }
        }
        for (p, v) in self.point_values().iter().enumerate().take(layout.points as usize) {
            values[p] = *v;
        }
        MeshColors {
            layout,
            values: Arc::new(values),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A triangle, a quad and a pentagon side by side, sharing edges: points
    /// 0 1 2 the triangle, 1 3 4 2 the quad, 3 5 6 7 4 the pentagon.
    fn three() -> (Topology, usize) {
        let counts = vec![3, 4, 5];
        let indices = vec![0, 1, 2, 1, 3, 4, 2, 3, 5, 6, 7, 4];
        (Topology::mesh(counts, indices), 8)
    }

    /// A value per point that is not linear, so blending shows.
    fn values() -> Vec<f32> {
        vec![0.0, 1.0, 5.0, 2.0, -3.0, 7.0, 4.0, 0.5]
    }

    fn places() -> Vec<[f32; 2]> {
        let mut out = vec![];
        for a in 0..=10 {
            for b in 0..=10 {
                out.push([a as f32 / 10.0, b as f32 / 10.0]);
            }
        }
        out
    }

    /// Filled from the points, the map reads as the points do, at any place
    /// of any face, whatever the levels.
    #[test]
    fn filled_from_points_it_reads_as_the_points() {
        let (t, n) = three();
        let p = values();
        let mut w = vec![];
        for levels in [vec![0, 0, 0], vec![2, 0, 3], vec![4, 4, 1]] {
            let layout = Arc::new(Layout::new(&t, n, levels.clone()).unwrap());
            let m = MeshColors::from_points(layout.clone(), &p);
            for (f, corners) in [(0usize, 3u32), (1, 4), (2, 5)] {
                for uv in places() {
                    if corners == 3 && uv[0] + uv[1] > 1.0 {
                        continue;
                    }
                    corner_weights(corners, uv, &mut w);
                    let want: f32 = w.iter().map(|&(k, x)| p[layout.corner(f, k) as usize] * x).sum();
                    let got = m.value_at(f, uv);
                    assert!(
                        (got - want).abs() < 1e-4,
                        "levels {levels:?} face {f} at {uv:?}: {got}, not {want}"
                    );
                }
            }
        }
    }

    /// Two faces sharing an edge at different levels read the same along it:
    /// one sample each, no seam.
    #[test]
    fn faces_of_different_levels_share_their_edge() {
        let (t, n) = three();
        let layout = Arc::new(Layout::new(&t, n, vec![1, 3, 2]).unwrap());
        // Every sample a value of its own.
        let m = MeshColors {
            values: Arc::new((0..layout.len()).map(|s| (s as f32 * 0.37).sin()).collect()),
            layout,
        };
        // The triangle's edge from point 1 to 2 (u + v = 1) is the quad's
        // (corners 1 3 4 2) at v = 0, from its corner 0 to its corner 3.
        for k in 0..=8 {
            let s = k as f32 / 8.0;
            let tri = m.value_at(0, [1.0 - s, s]);
            let quad = m.value_at(1, [s, 0.0]);
            assert!(
                (tri - quad).abs() < 1e-5,
                "at {s}: {tri} on the triangle, {quad} on the quad"
            );
        }
        // The quad's edge from point 3 to 4 (v = 1) is the pentagon's last
        // (corners 3 5 6 7 4), from 4 back to 3.
        for k in 0..=8 {
            let s = k as f32 / 8.0;
            let quad = m.value_at(1, [s, 1.0]);
            let penta = m.value_at(2, [(5.0 - s) / 5.0, 0.0]);
            assert!(
                (quad - penta).abs() < 1e-5,
                "at {s}: {quad} on the quad, {penta} on the pentagon"
            );
        }
    }

    /// Every sample is reached, and samples of a face are its own or shared.
    #[test]
    fn every_sample_belongs_to_a_face() {
        let (t, n) = three();
        let layout = Layout::new(&t, n, vec![2, 3, 2]).unwrap();
        let mut seen = vec![false; layout.len()];
        let mut s = vec![];
        for f in 0..3 {
            layout.samples(f, &mut s);
            for &(i, _) in &s {
                seen[i] = true;
            }
        }
        assert!(
            seen.iter().all(|&x| x),
            "unreached: {:?}",
            seen.iter().positions_false()
        );
    }

    trait Unseen {
        fn positions_false(self) -> Vec<usize>;
    }
    impl<'a, I: Iterator<Item = &'a bool>> Unseen for I {
        fn positions_false(self) -> Vec<usize> {
            self.enumerate().filter(|(_, b)| !**b).map(|(i, _)| i).collect()
        }
    }

    /// Resampled finer then back, a map keeps its values at the points and
    /// reads as it did.
    #[test]
    fn resampling_keeps_the_values() {
        let (t, n) = three();
        let p = values();
        let coarse = Arc::new(Layout::new(&t, n, vec![1, 1, 1]).unwrap());
        let m = MeshColors::from_points(coarse.clone(), &p);
        let fine = m.resampled(Arc::new(Layout::new(&t, n, vec![3, 4, 2]).unwrap()), false);
        let back = fine.resampled(coarse, false);
        assert_eq!(back.point_values(), &p[..]);
        for (a, b) in m.values.iter().zip(back.values.iter()) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    /// An ID is read at its nearest sample, never blended.
    #[test]
    fn an_id_is_read_whole() {
        let (t, n) = three();
        let layout = Arc::new(Layout::new(&t, n, vec![2, 2, 2]).unwrap());
        let m = MeshColors {
            values: Arc::new((0..layout.len()).map(|s| (s % 3) as f32).collect()),
            layout,
        };
        for uv in places() {
            let v = m.nearest_at(1, uv);
            assert_eq!(v.fract(), 0.0);
        }
    }

    #[test]
    fn levels_follow_the_density() {
        let unit = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]];
        assert_eq!(level_for(&unit, 1.0, 8), 0);
        assert_eq!(level_for(&unit, 8.0, 8), 3);
        assert_eq!(level_for(&unit, 10.0, 8), 4, "rounded up to a power of 2");
        assert_eq!(level_for(&unit, 1000.0, 5), 5, "up to the max");
    }

    /// On a geometry: the channel's values at the points are its point
    /// attribute too; once the faces change, the channel is no longer read.
    #[test]
    fn a_channel_travels_with_its_geometry() {
        use crate::{Context, Geo};
        let pts: Vec<[f32; 3]> = (0..8).map(|k| [k as f32, 0.0, 0.0]).collect();
        let mut g = Geo::from_polygons(pts, vec![3, 4, 5], vec![0, 1, 2, 1, 3, 4, 2, 3, 5, 6, 7, 4]);
        let layout = Arc::new(Layout::new(&g.topology, 8, vec![2, 2, 2]).unwrap());
        g.set_mesh_colors("density", MeshColors::from_points(layout, &values()));
        assert!(g.mesh_colors("density").is_some());
        assert_eq!(
            g.attr(Context::Point, "density").unwrap().column.floats().unwrap(),
            &values()[..]
        );
        let copy = g.clone();
        assert!(
            copy.mesh_colors("density").is_some(),
            "it goes down the operators with the geometry"
        );
        g.topology = Topology::mesh(vec![4, 4], vec![0, 1, 2, 3, 4, 5, 6, 7]);
        assert!(g.mesh_colors("density").is_none() && g.mesh_color_names().count() == 0);
    }

    /// A face's grid covers it, wound as it is: on a flat convex mesh, its
    /// small triangles add up to its area, each facing the same way.
    #[test]
    fn a_grid_covers_its_face() {
        let (t, n) = three();
        // Flat in XZ, convex: the triangle, the quad and the pentagon.
        let pts = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.5, 0.0, 1.0],
            [2.0, 0.0, 0.0],
            [2.0, 0.0, 1.0],
            [3.0, 0.0, -0.5],
            [3.5, 0.0, 0.5],
            [3.0, 0.0, 1.5],
        ];
        let area = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
            // Signed, about Y.
            0.5 * ((b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]))
        };
        for levels in [vec![0, 0, 0], vec![1, 2, 3], vec![3, 1, 2]] {
            let layout = Layout::new(&t, n, levels.clone()).unwrap();
            let (mut places, mut tris) = (vec![], vec![]);
            for f in 0..3 {
                let corners: Vec<[f32; 3]> = (0..layout.counts[f])
                    .map(|k| pts[layout.corner(f, k) as usize])
                    .collect();
                // The face's own area, as a fan from its first corner.
                let whole: f32 = (1..corners.len() - 1)
                    .map(|k| area(corners[0], corners[k], corners[k + 1]))
                    .sum();
                layout.grid(f, &mut places, &mut tris);
                let at: Vec<[f32; 3]> = places.iter().map(|uv| layout.position(&pts, f, *uv)).collect();
                let mut sum = 0.0;
                for tri in &tris {
                    let a = area(at[tri[0] as usize], at[tri[1] as usize], at[tri[2] as usize]);
                    assert!(a * whole >= -1e-6, "levels {levels:?} face {f}: a triangle turned over");
                    sum += a;
                }
                assert!(
                    (sum - whole).abs() < 1e-4,
                    "levels {levels:?} face {f}: {sum} of {whole}"
                );
            }
        }
    }
}
