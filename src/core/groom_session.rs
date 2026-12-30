//! The Interactive Groom Brushes (`docs/dev/groom.md`): curves brushed in the
//! Viewer, kept as layers of offsets, not as curves. Each layer holds, per
//! curve, how each of its points moved, in the frame at the curve's root (its
//! `rootTangent`, `rootNormal` and the third square to both, else one made
//! from its first segment), by the curve's key (`rootPolygon` and
//! `rootIndex`, else its number). So a change upstream (more curves, a
//! repainted density, an animated skin) shows through, and the styling stays
//! on the curves that remain. Deleted curves are a layer's too.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::core::geo::{Attr, Column, Context, Geo, Topology};
use crate::core::geo::{Role, POINTS};
use crate::core::geo_mesh::GeoMesh;
use crate::types::{EvalResult, Prim};
use xms_geo::roots::{ROOT_INDEX, ROOT_NORMAL, ROOT_PARAM_UV, ROOT_POLYGON, ROOT_TANGENT};

type V3 = [f32; 3];

/// What the brush does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tool {
    /// Points pulled along the drag, more towards the tip, each segment kept
    /// its length.
    #[default]
    Comb,
    /// Curves longer (drag right) or shorter (left), about their root.
    Length,
    /// Curves shorter only.
    Cut,
    /// Each point towards its neighbours'.
    Smooth,
    /// Curves turned towards (drag up) or away from (down) their root's
    /// normal.
    Lift,
    /// Curves taken out.
    Delete,
    /// A curve planted where the skin is clicked, shaped as the curves
    /// around it (else along the normal).
    Plant,
    /// A curve drawn on the skin, root to tip, as Draw Curves draws one,
    /// then lifted off it.
    Draw,
    /// Snake on every curve in the brush: each grabbed by its point nearest
    /// the pointer, moved with the drag (less towards the brush's edge).
    SnakeComb,
    /// One curve grabbed and moved by a point, as a snake under water: its
    /// root stays, its segments keep their lengths; pushed towards its root
    /// it coils along its own path, pulled away it straightens.
    Snake,
}

impl Tool {
    pub const ALL: [Tool; 10] = [
        Tool::Comb,
        Tool::SnakeComb,
        Tool::Snake,
        Tool::Length,
        Tool::Cut,
        Tool::Smooth,
        Tool::Lift,
        Tool::Delete,
        Tool::Plant,
        Tool::Draw,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Comb => "Comb",
            Tool::Length => "Length",
            Tool::Cut => "Cut",
            Tool::Smooth => "Smooth",
            Tool::Lift => "Lift",
            Tool::Delete => "Delete",
            Tool::Plant => "Plant",
            Tool::Draw => "Draw",
            Tool::Snake => "Snake",
            Tool::SnakeComb => "Snake Comb",
        }
    }
}

/// Draw's mirror: each drawn curve drawn again across the skin's own plane
/// through its origin, square to this axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mirror {
    Off,
    #[default]
    X,
    Y,
    Z,
}

impl Mirror {
    /// `p` across the plane, or `None` when off.
    pub fn of(self, p: V3) -> Option<V3> {
        match self {
            Mirror::Off => None,
            Mirror::X => Some([-p[0], p[1], p[2]]),
            Mirror::Y => Some([p[0], -p[1], p[2]]),
            Mirror::Z => Some([p[0], p[1], -p[2]]),
        }
    }
}

/// What shape a planted curve takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlantShape {
    /// Straight along the skin's normal, Plant Length long.
    #[default]
    Normal,
    /// The blended shape of the curves around it (along the normal when
    /// there are none).
    Blend,
}

/// The brush: its tool, its radius in pixels on the screen, its strength.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Brush {
    pub tool: Tool,
    pub radius: f32,
    pub strength: f32,
    /// Plant: how long a planted curve is, along the normal.
    pub plant_length: f32,
    /// Plant: its points, along the normal.
    pub plant_points: u32,
    pub plant_shape: PlantShape,
    /// Draw: how far a drawn curve is lifted off the skin, in degrees.
    pub draw_lift: f32,
    /// Draw: each curve drawn again, mirrored across the skin (X by
    /// default).
    pub mirror: Mirror,
}

impl Default for Brush {
    fn default() -> Self {
        Brush {
            tool: Tool::Comb,
            radius: 60.0,
            strength: 0.5,
            plant_length: 0.3,
            plant_points: 8,
            plant_shape: PlantShape::Normal,
            draw_lift: 5.0,
            mirror: Mirror::X,
        }
    }
}

/// A curve planted by hand, in its curves prim's space: its root's polygon
/// and place on the skin, its number (below 0, so its key is its own), its
/// points, and the frame at its root.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Planted {
    pub polygon: i32,
    pub index: i32,
    pub uv: [f32; 2],
    pub points: Vec<V3>,
    pub normal: V3,
    pub tangent: V3,
}

/// A layer of strokes: per curve key ("polygon:index"), each point's offset
/// in the curve's root frame; and the curves it deleted.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Layer {
    pub name: String,
    pub on: bool,
    /// How much of its offsets apply: 0 none, 1 all, more to push them.
    pub weight: f32,
    pub offsets: BTreeMap<String, Vec<V3>>,
    pub deleted: BTreeSet<String>,
    /// Curves planted, by the path of the curves prim they join.
    pub planted: BTreeMap<String, Vec<Planted>>,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            name: "Layer1".into(),
            on: true,
            weight: 1.0,
            offsets: BTreeMap::new(),
            deleted: BTreeSet::new(),
            planted: BTreeMap::new(),
        }
    }
}

/// The session: its layers, the one the brush adds to, the brush.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Session {
    pub layers: Vec<Layer>,
    pub active: usize,
    pub brush: Brush,
    /// How many curves were planted: the next one's number is minus one
    /// more.
    pub planted: i32,
    /// Curves prims it makes for planted curves when no curves come in, by
    /// path: the skin each is beside (placed as it is).
    pub made: BTreeMap<String, String>,
}

impl Default for Session {
    fn default() -> Self {
        Session {
            layers: vec![Layer::default()],
            active: 0,
            brush: Brush::default(),
            planted: 0,
            made: BTreeMap::new(),
        }
    }
}

/// A curve's key: its root's polygon and number there, else its own number.
pub fn key(polygon: Option<i32>, index: Option<i32>, curve: usize) -> String {
    match (polygon, index) {
        (Some(p), Some(i)) => format!("{p}:{i}"),
        _ => format!("-1:{curve}"),
    }
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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
fn unit(a: V3, or: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-12 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        or
    }
}

/// A geometry's curves as the session sees them: each one's points' range,
/// key and root frame (tangent, normal, bitangent), in its own space.
pub struct Curves {
    pub ranges: Vec<std::ops::Range<usize>>,
    pub keys: Vec<String>,
    pub frames: Vec<[V3; 3]>,
}

impl Curves {
    pub fn of(geo: &Geo) -> Option<Curves> {
        let Topology::Curves { counts, .. } = &geo.topology else {
            return None;
        };
        let ints = |name: &str| {
            geo.attr(Context::Face, name)
                .and_then(|a| a.column.ints())
                .map(|v| v.to_vec())
        };
        let vecs = |name: &str| {
            geo.attr(Context::Face, name)
                .and_then(|a| a.column.vec3s())
                .map(|v| v.to_vec())
        };
        let (polygons, indices) = (ints(ROOT_POLYGON), ints(ROOT_INDEX));
        let (normals, tangents) = (vecs(ROOT_NORMAL), vecs(ROOT_TANGENT));
        let pts = geo.points();
        let mut ranges = Vec::with_capacity(counts.len());
        let mut keys = Vec::with_capacity(counts.len());
        let mut frames = Vec::with_capacity(counts.len());
        let mut first = 0usize;
        for (c, &n) in counts.iter().enumerate() {
            let r = first..(first + n as usize).min(pts.len());
            first += n as usize;
            let along = if r.len() >= 2 {
                unit(sub(pts[r.start + 1], pts[r.start]), [0.0, 1.0, 0.0])
            } else {
                [0.0, 1.0, 0.0]
            };
            let nn = unit(normals.as_ref().and_then(|v| v.get(c)).copied().unwrap_or(along), along);
            let t0 = tangents
                .as_ref()
                .and_then(|v| v.get(c))
                .copied()
                .filter(|t| dot(*t, *t) > 1e-12)
                .unwrap_or_else(|| {
                    cross(
                        nn,
                        if nn[0].abs() < 0.9 {
                            [1.0, 0.0, 0.0]
                        } else {
                            [0.0, 0.0, 1.0]
                        },
                    )
                });
            let t = unit(
                sub(t0, [nn[0] * dot(t0, nn), nn[1] * dot(t0, nn), nn[2] * dot(t0, nn)]),
                [1.0, 0.0, 0.0],
            );
            frames.push([t, nn, cross(t, nn)]);
            keys.push(key(
                polygons.as_ref().and_then(|v| v.get(c)).copied(),
                indices.as_ref().and_then(|v| v.get(c)).copied(),
                c,
            ));
            ranges.push(r);
        }
        Some(Curves { ranges, keys, frames })
    }
}

/// Snake: a curve's points (`pts`, its root first, each segment `lens`
/// long) moved so that point `grab` reaches for `target`. The root stays and
/// each segment keeps its length. Out of reach, the curve up to `grab`
/// straightens towards it. In reach, it is solved from where it is (FABRIK):
/// the points follow the grabbed one along the curve's own path, so pushed
/// in it coils, and the root pulls them back. The points past `grab` trail
/// after it.
pub fn snake(pts: &mut [V3], lens: &[f32], grab: usize, target: V3) {
    let n = pts.len();
    if n < 2 || lens.len() + 1 < n {
        return;
    }
    let grab = grab.clamp(1, n - 1);
    let root = pts[0];
    let away = |a: V3, b: V3, l: f32| {
        let d = unit(sub(a, b), [0.0, 1.0, 0.0]);
        [b[0] + d[0] * l, b[1] + d[1] * l, b[2] + d[2] * l]
    };
    let reach: f32 = lens[..grab].iter().sum();
    let to = sub(target, root);
    if dot(to, to).sqrt() >= reach {
        let d = unit(to, [0.0, 1.0, 0.0]);
        for k in 1..=grab {
            let p = pts[k - 1];
            pts[k] = [
                p[0] + d[0] * lens[k - 1],
                p[1] + d[1] * lens[k - 1],
                p[2] + d[2] * lens[k - 1],
            ];
        }
    } else {
        for _ in 0..8 {
            pts[grab] = target;
            for k in (0..grab).rev() {
                pts[k] = away(pts[k], pts[k + 1], lens[k]);
            }
            pts[0] = root;
            for k in 1..=grab {
                pts[k] = away(pts[k], pts[k - 1], lens[k - 1]);
            }
            let miss = sub(pts[grab], target);
            if dot(miss, miss) < 1e-12 {
                break;
            }
        }
    }
    for k in grab + 1..n {
        pts[k] = away(pts[k], pts[k - 1], lens[k - 1]);
    }
}

/// `offsets` (a curve's, for however many points it had) for `n` points:
/// each point's at its place along the curve, between two kept ones.
pub fn resized(offsets: &[V3], n: usize) -> Vec<V3> {
    if offsets.len() == n || offsets.is_empty() {
        let mut v = offsets.to_vec();
        v.resize(n, [0.0; 3]);
        return v;
    }
    (0..n)
        .map(|k| {
            let s = if n > 1 { k as f32 / (n - 1) as f32 } else { 0.0 } * (offsets.len() - 1) as f32;
            let i = (s.floor() as usize).min(offsets.len() - 1);
            let j = (i + 1).min(offsets.len() - 1);
            let t = s - i as f32;
            let (a, b) = (offsets[i], offsets[j]);
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        })
        .collect()
}

/// A world offset `d` in a root frame.
pub fn to_frame(d: V3, f: &[V3; 3]) -> V3 {
    [dot(d, f[0]), dot(d, f[1]), dot(d, f[2])]
}

/// An offset in a root frame, back.
pub fn from_frame(o: V3, f: &[V3; 3]) -> V3 {
    [
        f[0][0] * o[0] + f[1][0] * o[1] + f[2][0] * o[2],
        f[0][1] * o[0] + f[1][1] * o[1] + f[2][1] * o[2],
        f[0][2] * o[0] + f[1][2] * o[1] + f[2][2] * o[2],
    ]
}

/// A column's values at `rows` (an indexed attribute read through its
/// indices). `None` for a list attribute.
fn picked(a: &Attr, rows: &[usize]) -> Option<Column> {
    if a.is_list() {
        return None;
    }
    let at = |r: usize| {
        a.indices
            .as_ref()
            .map_or(r, |ix| ix.get(r).copied().unwrap_or(0) as usize)
    };
    macro_rules! pick {
        ($v:expr, $variant:ident) => {
            Column::$variant(Arc::new(
                rows.iter()
                    .map(|&r| $v.get(at(r)).cloned().unwrap_or_default())
                    .collect(),
            ))
        };
    }
    Some(match &a.column {
        Column::Bool(v) => pick!(v, Bool),
        Column::Int(v) => pick!(v, Int),
        Column::Float(v) => pick!(v, Float),
        Column::Vec2(v) => pick!(v, Vec2),
        Column::Vec3(v) => pick!(v, Vec3),
        Column::Vec4(v) => pick!(v, Vec4),
        Column::Quat(v) => pick!(v, Quat),
        Column::Mat4(v) => pick!(v, Mat4),
        Column::Token(v) => Column::Token(Arc::new(
            rows.iter()
                .map(|&r| v.get(at(r)).cloned().unwrap_or_else(|| "".into()))
                .collect(),
        )),
    })
}

/// `geo`'s curves but those not `keep`, each with what it carries (per curve,
/// per point; lists left out).
pub fn keep_curves(geo: &Geo, ranges: &[std::ops::Range<usize>], keep: &[bool]) -> Geo {
    let Topology::Curves { basis, wrap, .. } = &geo.topology else {
        return geo.clone();
    };
    let curves: Vec<usize> = (0..ranges.len())
        .filter(|&c| keep.get(c).copied().unwrap_or(true))
        .collect();
    let points: Vec<usize> = curves.iter().flat_map(|&c| ranges[c].clone()).collect();
    let mut out = Geo::from_points(points.iter().map(|&p| geo.points()[p]).collect());
    out.topology = Topology::curves(curves.iter().map(|&c| ranges[c].len() as u32).collect(), *basis, *wrap);
    for (ctx, rows) in [
        (Context::Point, &points),
        (Context::Corner, &points),
        (Context::Face, &curves),
    ] {
        for (name, a) in geo.attrs(ctx) {
            if ctx == Context::Point && name == POINTS {
                continue;
            }
            if let Some(column) = picked(a, rows) {
                out.set(ctx, name, Attr::new(column, a.role));
            }
        }
    }
    for (name, a) in geo.attrs(Context::Object) {
        out.set(Context::Object, name, a.clone());
    }
    out
}

/// `geo` (curves) with `planted` added after its own curves: each one taking
/// what its nearest curve (by root) carries, its points and root its own.
/// Curves of `geo` without root keys get `rootPolygon` -1 and their number,
/// so their keys stay as they were.
pub fn with_planted(geo: &Geo, planted: &[&Planted]) -> Geo {
    let Topology::Curves { counts, basis, wrap } = &geo.topology else {
        return geo.clone();
    };
    let pts = geo.points();
    let mut ranges = Vec::with_capacity(counts.len());
    let mut first = 0usize;
    for &n in counts.iter() {
        ranges.push(first..(first + n as usize).min(pts.len()));
        first += n as usize;
    }
    let roots: Vec<V3> = ranges
        .iter()
        .map(|r| pts.get(r.start).copied().unwrap_or_default())
        .collect();
    let donor = |p: &Planted| {
        let at = p.points.first().copied().unwrap_or_default();
        (0..roots.len()).min_by(|&a, &b| {
            let (da, db) = (sub(roots[a], at), sub(roots[b], at));
            dot(da, da).total_cmp(&dot(db, db))
        })
    };
    let mut curve_rows: Vec<usize> = (0..ranges.len()).collect();
    let mut point_rows: Vec<usize> = (0..pts.len()).collect();
    let mut points = pts.to_vec();
    let mut counts = counts.to_vec();
    for p in planted {
        let d = donor(p);
        curve_rows.push(d.unwrap_or(usize::MAX));
        // Each point takes the donor's at its place along the curve.
        let n = p.points.len();
        for k in 0..n {
            point_rows.push(d.map_or(usize::MAX, |d| {
                let r = &ranges[d];
                let s = if n > 1 { k * (r.len().max(1) - 1) / (n - 1) } else { 0 };
                r.start + s
            }));
        }
        points.extend_from_slice(&p.points);
        counts.push(n as u32);
    }
    let mut out = Geo::from_points(points);
    out.topology = Topology::curves(counts, *basis, *wrap);
    for (ctx, rows) in [
        (Context::Point, &point_rows),
        (Context::Corner, &point_rows),
        (Context::Face, &curve_rows),
    ] {
        for (name, a) in geo.attrs(ctx) {
            if ctx == Context::Point && name == POINTS {
                continue;
            }
            if let Some(column) = picked(a, rows) {
                out.set(ctx, name, Attr::new(column, a.role));
            }
        }
    }
    for (name, a) in geo.attrs(Context::Object) {
        out.set(Context::Object, name, a.clone());
    }
    // The roots: the planted curves' own; keys for curves without them.
    let old = ranges.len();
    let ints = |name: &str| {
        geo.attr(Context::Face, name)
            .and_then(|a| a.column.ints())
            .map(|v| v.to_vec())
    };
    let vecs = |name: &str| {
        geo.attr(Context::Face, name)
            .and_then(|a| a.column.vec3s())
            .map(|v| v.to_vec())
    };
    let mut polygon = ints(ROOT_POLYGON).unwrap_or_else(|| vec![-1; old]);
    let mut index = ints(ROOT_INDEX).unwrap_or_else(|| (0..old as i32).collect());
    let mut normal = vecs(ROOT_NORMAL).unwrap_or_else(|| vec![[0.0; 3]; old]);
    let mut tangent = vecs(ROOT_TANGENT).unwrap_or_else(|| vec![[0.0; 3]; old]);
    let mut uvs = geo
        .attr(Context::Face, ROOT_PARAM_UV)
        .and_then(|a| a.column.vec2s())
        .map(|v| v.to_vec())
        .unwrap_or_else(|| vec![[0.0; 2]; old]);
    for v in [&mut polygon, &mut index] {
        v.resize(old, -1);
    }
    normal.resize(old, [0.0; 3]);
    tangent.resize(old, [0.0; 3]);
    uvs.resize(old, [0.0; 2]);
    for p in planted {
        polygon.push(p.polygon);
        index.push(p.index);
        normal.push(p.normal);
        tangent.push(p.tangent);
        uvs.push(p.uv);
    }
    let int = |v: Vec<i32>| Attr::new(Column::Int(Arc::new(v)), Role::None);
    out.set(Context::Face, ROOT_POLYGON, int(polygon));
    out.set(Context::Face, ROOT_INDEX, int(index));
    out.set(
        Context::Face,
        ROOT_NORMAL,
        Attr::new(Column::Vec3(Arc::new(normal)), Role::Normal),
    );
    out.set(
        Context::Face,
        ROOT_TANGENT,
        Attr::new(Column::Vec3(Arc::new(tangent)), Role::Vector),
    );
    out.set(
        Context::Face,
        ROOT_PARAM_UV,
        Attr::new(Column::Vec2(Arc::new(uvs)), Role::None),
    );
    out
}

/// A curves geometry with the session's layers applied: each layer that is
/// on adds its offsets (times its weight) in each curve's root frame, and
/// takes out the curves it deleted.
pub fn styled(geo: &Geo, path: &str, layers: &[Layer]) -> Geo {
    let planted: Vec<&Planted> = layers
        .iter()
        .filter(|l| l.on)
        .filter_map(|l| l.planted.get(path))
        .flatten()
        .collect();
    let with;
    let geo = if planted.is_empty() {
        geo
    } else {
        with = with_planted(geo, &planted);
        &with
    };
    let Some(c) = Curves::of(geo) else {
        return geo.clone();
    };
    let mut pts = geo.points().to_vec();
    let mut keep = vec![true; c.ranges.len()];
    let mut moved = false;
    for l in layers.iter().filter(|l| l.on && l.weight != 0.0) {
        for (i, k) in c.keys.iter().enumerate() {
            if l.deleted.contains(k) {
                keep[i] = false;
            }
            let Some(o) = l.offsets.get(k) else { continue };
            let r = c.ranges[i].clone();
            for (p, o) in pts[r.clone()].iter_mut().zip(resized(o, r.len())) {
                let d = from_frame(o, &c.frames[i]);
                for a in 0..3 {
                    p[a] += d[a] * l.weight;
                }
            }
            moved = true;
        }
    }
    let mut out = geo.clone();
    if moved {
        out.set(
            Context::Point,
            POINTS,
            Attr::new(Column::Vec3(Arc::new(pts)), Role::Point),
        );
    }
    if keep.iter().all(|&k| k) {
        out
    } else {
        keep_curves(&out, &c.ranges, &keep)
    }
}

/// The scene with the session applied to every curves prim (the picked
/// ones when its Prims Location picks some).
pub fn apply(input: &EvalResult, s: &Session) -> EvalResult {
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    let any_picked = prims.iter().any(|p| p.picked);
    let mut out: Vec<Prim> = prims
        .iter()
        .map(|p| {
            if any_picked && !p.picked {
                return p.clone();
            }
            let geo = crate::core::paint::geo_of(p);
            if !matches!(geo.topology, Topology::Curves { .. }) {
                return p.clone();
            }
            let out = styled(&geo, &p.path, &s.layers);
            Prim {
                mesh: Arc::new(out.to_mesh()),
                geo: Some(Arc::new(out)),
                ..p.clone()
            }
        })
        .collect();
    // Curves planted with no curves coming in: a prim of their own beside
    // their skin, placed as it is.
    for (path, skin) in &s.made {
        if prims.iter().any(|p| &p.path == path) {
            continue;
        }
        let Some(skin) = prims.iter().find(|p| &p.path == skin) else {
            continue;
        };
        let mut geo = styled(&empty_curves(), path, &s.layers);
        if geo.count(Context::Face) == 0 {
            continue;
        }
        if geo.attr(Context::Point, crate::core::geo::WIDTHS).is_none() {
            let n = geo.points().len();
            geo.set(
                Context::Point,
                crate::core::geo::WIDTHS,
                Attr::new(Column::Float(Arc::new(vec![0.01; n])), Role::None),
            );
        }
        out.push(Prim {
            place: skin.place.clone(),
            geo: Some(Arc::new(geo.clone())),
            ..Prim::new(path.clone(), geo.to_mesh())
        });
    }
    EvalResult::Named(out)
}

/// Curves with none in them.
pub fn empty_curves() -> Geo {
    let mut g = Geo::from_points(vec![]);
    g.topology = Topology::curves(vec![], xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
    g
}

impl Session {
    /// Its layers as one, the active one: each curve's offsets the sum of
    /// the layers that are on (times their weights), its deleted curves all
    /// theirs.
    pub fn freeze(&mut self) {
        let mut one = Layer {
            name: "Frozen".into(),
            ..Layer::default()
        };
        for l in self.layers.iter().filter(|l| l.on) {
            for (k, o) in &l.offsets {
                let sum = one.offsets.entry(k.clone()).or_default();
                let n = sum.len().max(o.len());
                let mut a = resized(sum, n);
                for (x, y) in a.iter_mut().zip(resized(o, n)) {
                    for i in 0..3 {
                        x[i] += y[i] * l.weight;
                    }
                }
                *sum = a;
            }
            one.deleted.extend(l.deleted.iter().cloned());
            for (path, v) in &l.planted {
                one.planted.entry(path.clone()).or_default().extend(v.iter().cloned());
            }
        }
        self.layers = vec![one];
        self.active = 0;
    }

    /// The layer strokes go to, made when there is none.
    pub fn active_mut(&mut self) -> &mut Layer {
        if self.layers.is_empty() {
            self.layers.push(Layer::default());
        }
        self.active = self.active.min(self.layers.len() - 1);
        &mut self.layers[self.active]
    }
}

/// Points moved by a stroke kept on the active layer: for each curve, by
/// key, its points before (`from`) and after (`to`), in its own space,
/// turned into offsets in its root frame (divided by the layer's weight, so
/// what was seen is what stays), added to what the layer had.
pub fn keep_stroke(s: &mut Session, moved: &HashMap<String, (Vec<V3>, Vec<V3>, [V3; 3])>, deleted: &BTreeSet<String>) {
    let layer = s.active_mut();
    let w = if layer.weight.abs() > 1e-6 { layer.weight } else { 1.0 };
    for (k, (from, to, frame)) in moved {
        let had = resized(layer.offsets.get(k).map(|v| v.as_slice()).unwrap_or(&[]), from.len());
        let next: Vec<V3> = from
            .iter()
            .zip(to)
            .zip(had)
            .map(|((a, b), h)| {
                let o = to_frame(sub(*b, *a), frame);
                [h[0] + o[0] / w, h[1] + o[1] / w, h[2] + o[2] / w]
            })
            .collect();
        layer.offsets.insert(k.clone(), next);
    }
    layer.deleted.extend(deleted.iter().cloned());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two upright curves of three points, keyed by their roots.
    fn two() -> Geo {
        let mut g = Geo::from_points(vec![
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 2.0, 0.0],
            [5.0, 0.0, 0.0],
            [5.0, 1.0, 0.0],
            [5.0, 2.0, 0.0],
        ]);
        g.topology = Topology::curves(vec![3, 3], xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
        g.set(
            Context::Face,
            ROOT_POLYGON,
            Attr::new(Column::Int(Arc::new(vec![7, 9])), Role::None),
        );
        g.set(
            Context::Face,
            ROOT_INDEX,
            Attr::new(Column::Int(Arc::new(vec![0, 2])), Role::None),
        );
        g.set(
            Context::Face,
            "id",
            Attr::new(Column::Int(Arc::new(vec![11, 22])), Role::None),
        );
        g
    }

    /// A stroke kept is the same curve when the layer is applied again, and
    /// stays on that curve by its key when the curves come in another order.
    #[test]
    fn strokes_are_kept_by_key_in_the_root_frame() {
        let g = two();
        let c = Curves::of(&g).unwrap();
        assert_eq!(c.keys, ["7:0", "9:2"]);
        let mut s = Session::default();
        // The second curve's tip pulled along +X by 1.
        let from = g.points()[3..6].to_vec();
        let mut to = from.clone();
        to[2][0] += 1.0;
        let moved = HashMap::from([("9:2".to_string(), (from, to.clone(), c.frames[1]))]);
        keep_stroke(&mut s, &moved, &BTreeSet::new());
        let out = styled(&g, "/c", &s.layers);
        assert_eq!(&out.points()[3..6], &to[..]);
        assert_eq!(&out.points()[0..3], &g.points()[0..3], "the other untouched");
        // Half weight: half the move. Off: none.
        s.layers[0].weight = 0.5;
        assert!((styled(&g, "/c", &s.layers).points()[5][0] - 5.5).abs() < 1e-6);
        s.layers[0].on = false;
        assert_eq!(styled(&g, "/c", &s.layers).points(), g.points());
        s.layers[0].on = true;
        s.layers[0].weight = 1.0;
        // The curves in the other order: the stroke follows its key.
        let mut swapped = Geo::from_points([&g.points()[3..6], &g.points()[0..3]].concat());
        swapped.topology = g.topology.clone();
        swapped.set(
            Context::Face,
            ROOT_POLYGON,
            Attr::new(Column::Int(Arc::new(vec![9, 7])), Role::None),
        );
        swapped.set(
            Context::Face,
            ROOT_INDEX,
            Attr::new(Column::Int(Arc::new(vec![2, 0])), Role::None),
        );
        assert_eq!(&styled(&swapped, "/c", &s.layers).points()[0..3], &to[..]);
    }

    /// A deleted curve is taken out with what it carries; Freeze makes one
    /// layer that does what they all did.
    #[test]
    fn deleting_and_freezing() {
        let g = two();
        let mut s = Session::default();
        keep_stroke(&mut s, &HashMap::new(), &BTreeSet::from(["7:0".to_string()]));
        let out = styled(&g, "/c", &s.layers);
        assert_eq!(out.count(Context::Face), 1);
        assert_eq!(out.points()[0], [5.0, 0.0, 0.0]);
        assert_eq!(out.attr(Context::Face, "id").unwrap().column.ints().unwrap(), &[22]);
        // A second layer moving the kept curve; frozen, the same result.
        s.layers.push(Layer {
            name: "Layer2".into(),
            offsets: BTreeMap::from([("9:2".to_string(), vec![[0.0; 3], [0.0; 3], [0.0, 0.0, 2.0]])]),
            ..Layer::default()
        });
        let before = styled(&g, "/c", &s.layers);
        s.freeze();
        assert_eq!(s.layers.len(), 1);
        assert_eq!(styled(&g, "/c", &s.layers).points(), before.points());
    }

    /// A planted curve joins its prim with its nearest curve's attributes
    /// and a key of its own, takes strokes by that key, and goes when its
    /// layer is off.
    #[test]
    fn planted_curves_join_and_take_strokes() {
        let g = two();
        let mut s = Session::default();
        s.layers[0].planted.insert(
            "/c".into(),
            vec![Planted {
                polygon: 9,
                index: -1,
                uv: [0.5, 0.5],
                points: vec![[4.0, 0.0, 0.0], [4.0, 1.0, 0.0]],
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0],
            }],
        );
        let out = styled(&g, "/c", &s.layers);
        assert_eq!(out.count(Context::Face), 3);
        assert_eq!(out.points().len(), 8);
        assert_eq!(
            out.attr(Context::Face, "id").unwrap().column.ints().unwrap(),
            &[11, 22, 22],
            "the nearest's"
        );
        let c = Curves::of(&out).unwrap();
        assert_eq!(c.keys[2], "9:-1");
        // Combed by its key.
        s.layers[0]
            .offsets
            .insert("9:-1".into(), vec![[0.0; 3], [0.0, 0.0, 1.0]]);
        let combed = styled(&g, "/c", &s.layers);
        assert_eq!(combed.points()[7], [4.0, 1.0, 1.0], "1 along its bitangent");
        // Another prim's path, or the layer off: not there.
        assert_eq!(styled(&g, "/other", &s.layers).count(Context::Face), 2);
        s.layers[0].on = false;
        assert_eq!(styled(&g, "/c", &s.layers).count(Context::Face), 2);
    }

    /// Planted with no curves coming in: a curves prim of their own beside
    /// the skin, placed as it is, with widths.
    #[test]
    fn planting_on_a_bare_skin_makes_its_curves() {
        let mut skin = Geo::from_points(vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        skin.topology = Topology::mesh(vec![3], vec![0, 1, 2]);
        let mut s = Session::default();
        s.made.insert("/a/curves".into(), "/a/skin".into());
        s.layers[0].planted.insert(
            "/a/curves".into(),
            vec![Planted {
                polygon: 0,
                index: -1,
                uv: [0.2, 0.2],
                points: vec![[0.2, 0.0, 0.2], [0.2, 1.0, 0.2]],
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0],
            }],
        );
        let scene = EvalResult::Named(vec![Prim {
            geo: Some(Arc::new(skin.clone())),
            ..Prim::new("/a/skin".into(), skin.to_mesh())
        }]);
        let EvalResult::Named(out) = apply(&scene, &s) else {
            panic!()
        };
        assert_eq!(out.len(), 2);
        let c = crate::core::paint::geo_of(&out[1]);
        assert_eq!(out[1].path, "/a/curves");
        assert_eq!(c.count(Context::Face), 1);
        assert_eq!(c.points()[1], [0.2, 1.0, 0.2]);
        assert!(c.attr(Context::Point, crate::core::geo::WIDTHS).is_some());
        assert_eq!(Curves::of(&c).unwrap().keys, ["0:-1"]);
    }

    /// Snake keeps the root and every segment's length; past its reach the
    /// curve is straight towards the target, pushed in it bends.
    #[test]
    fn snake_keeps_its_lengths() {
        let line = |n: usize| (0..n).map(|k| [0.0, k as f32, 0.0]).collect::<Vec<V3>>();
        let lens = vec![1.0; 5];
        let len = |p: &[V3]| {
            p.windows(2)
                .map(|w| dot(sub(w[1], w[0]), sub(w[1], w[0])).sqrt())
                .collect::<Vec<_>>()
        };
        // Pulled far to the side: straight towards it.
        let mut p = line(6);
        snake(&mut p, &lens, 5, [20.0, 0.0, 0.0]);
        assert_eq!(p[0], [0.0; 3]);
        assert!((p[5][0] - 5.0).abs() < 1e-4 && p[5][1].abs() < 1e-4, "{:?}", p[5]);
        // Pushed in to half its length: the tip there, bent, lengths kept.
        let mut p = line(6);
        p[3][0] = 0.1; // a little bend to buckle along
        let lens2 = len(&p);
        snake(&mut p, &lens2, 5, [0.5, 2.5, 0.0]);
        assert_eq!(p[0], [0.0; 3]);
        assert!(
            dot(sub(p[5], [0.5, 2.5, 0.0]), sub(p[5], [0.5, 2.5, 0.0])) < 1e-3,
            "{:?}",
            p[5]
        );
        for (a, b) in len(&p).iter().zip(&lens2) {
            assert!((a - b).abs() < 1e-4);
        }
        // Grabbed in the middle: the tail trails, lengths kept.
        let mut p = line(6);
        snake(&mut p, &lens, 2, [3.0, 0.0, 0.0]);
        for l in len(&p) {
            assert!((l - 1.0).abs() < 1e-4);
        }
    }
}
