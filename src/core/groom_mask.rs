//! Masking for the groom's operators (`docs/groom.md`): each one's Masking
//! tab, a stack of sources combined into a value per point, 0 to 1. The
//! operator runs as it would, then each point goes between where it was (0)
//! and where the operator put it (1) by its value.
//!
//! The sources: an attribute (on the curves, else on their skin at each
//! root: painted in Mesh Colors or per point), a noise, a ramp along each
//! curve, a random share of curves. The first one on sets the value; each
//! after combines with it (Multiply, Add, Subtract, Max, Min), and each can
//! be inverted and weakened (Strength).

use crate::core::geo::{Column, Context, Geo, Topology};
use crate::core::groom_fx::{along, hash01, keep_lengths, ramp, ramp_at};
use crate::types::Prim;
use xms_geo::roots::{ROOT_PARAM_UV, ROOT_POLYGON};
use xms_ice::ramp::Ramp;

type V3 = [f32; 3];

/// What a mask layer reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Source {
    /// A float attribute: on the curves (per point or per curve), else on
    /// their skin, read at each root.
    #[default]
    Attribute,
    /// A noise in space, 0 to 1: at each root (whole curves) or each point.
    Noise,
    /// A ramp along each curve, root (0) to tip (1).
    AlongCurve,
    /// A share of the curves, picked at random by their ids: 1 or 0.
    Random,
}

impl Source {
    pub const ALL: [(Source, &'static str); 4] = [
        (Source::Attribute, "Attribute"),
        (Source::Noise, "Noise"),
        (Source::AlongCurve, "Along Curve"),
        (Source::Random, "Random"),
    ];
}

/// How a mask layer combines with those before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Combine {
    #[default]
    Multiply,
    Add,
    Subtract,
    Max,
    Min,
}

impl Combine {
    pub const ALL: [(Combine, &'static str); 5] = [
        (Combine::Multiply, "Multiply"),
        (Combine::Add, "Add"),
        (Combine::Subtract, "Subtract"),
        (Combine::Max, "Max"),
        (Combine::Min, "Min"),
    ];

    fn with(self, a: f32, b: f32) -> f32 {
        match self {
            Combine::Multiply => a * b,
            Combine::Add => a + b,
            Combine::Subtract => a - b,
            Combine::Max => a.max(b),
            Combine::Min => a.min(b),
        }
    }
}

/// One layer of a mask: its source and that source's settings, how it
/// combines, inverted or not, how strong.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Layer {
    pub on: bool,
    pub source: Source,
    pub combine: Combine,
    pub invert: bool,
    /// 1: all of it; 0: as if it were not there (1 for Multiply and Min, 0
    /// for Add, Subtract and Max).
    pub strength: f32,
    /// Attribute: its name.
    pub attribute: String,
    /// Noise: waves per unit of the scene.
    pub frequency: f32,
    /// Noise: read at each point, not only at each root.
    pub per_point: bool,
    /// Noise: values below `low` are 0, above `high` 1, between eased.
    pub low: f32,
    pub high: f32,
    /// Along Curve: the ramp.
    pub ramp: Ramp<f32>,
    /// Random: the share of curves.
    pub fraction: f32,
    /// Noise and Random.
    pub seed: u32,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            on: true,
            source: Source::Attribute,
            combine: Combine::Multiply,
            invert: false,
            strength: 1.0,
            attribute: String::new(),
            frequency: 2.0,
            per_point: false,
            low: 0.3,
            high: 0.7,
            ramp: ramp(&[(0.0, 0.0), (1.0, 1.0)]),
            fraction: 0.5,
            seed: 1,
        }
    }
}

/// A mask: its layers. None on: everything, all the way.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Mask {
    pub layers: Vec<Layer>,
    /// Visualise Mask: the Viewer shows the mask on the curves, black (0)
    /// to orange (1), while the operator is selected. Not saved, and not
    /// part of what the operator makes.
    #[serde(skip)]
    pub show: bool,
}

impl Mask {
    pub fn is_on(&self) -> bool {
        self.layers.iter().any(|l| l.on)
    }
}

fn smooth(low: f32, high: f32, v: f32) -> f32 {
    if high <= low {
        return if v >= low { 1.0 } else { 0.0 };
    }
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Each curve's point range.
fn ranges(geo: &Geo) -> Vec<std::ops::Range<usize>> {
    let Topology::Curves { counts, .. } = &geo.topology else {
        return vec![];
    };
    let n = geo.points().len();
    let mut out = Vec::with_capacity(counts.len());
    let mut first = 0usize;
    for &c in counts.iter() {
        out.push(first..(first + c as usize).min(n));
        first += c as usize;
    }
    out
}

fn floats(geo: &Geo, ctx: Context, name: &str) -> Option<Vec<f32>> {
    let a = geo.attr(ctx, name)?;
    let v: Vec<f32> = match &a.column {
        Column::Float(v) => v.to_vec(),
        Column::Int(v) => v.iter().map(|&x| x as f32).collect(),
        Column::Bool(v) => v.iter().map(|&x| if x { 1.0 } else { 0.0 }).collect(),
        _ => return None,
    };
    Some(match &a.indices {
        Some(ix) => ix.iter().map(|&i| v.get(i as usize).copied().unwrap_or(0.0)).collect(),
        None => v,
    })
}

/// A layer's values per point of `geo` (a curves prim `prim` in `prims`).
fn layer_values(l: &Layer, geo: &Geo, prim: &Prim, prims: &[Prim], rs: &[std::ops::Range<usize>]) -> Vec<f32> {
    let n = geo.points().len();
    let per_curve = |f: &dyn Fn(usize) -> f32| -> Vec<f32> {
        let mut v = vec![0.0; n];
        for (c, r) in rs.iter().enumerate() {
            let x = f(c);
            v[r.clone()].fill(x);
        }
        v
    };
    let ids: Vec<u32> = floats(geo, Context::Face, "id")
        .map(|v| v.iter().map(|&x| x as u32).collect())
        .unwrap_or_else(|| (0..rs.len() as u32).collect());
    match l.source {
        Source::Attribute => {
            if l.attribute.is_empty() {
                return vec![1.0; n];
            }
            if let Some(v) = floats(geo, Context::Point, &l.attribute).filter(|v| v.len() == n) {
                return v;
            }
            if let Some(v) = floats(geo, Context::Face, &l.attribute).filter(|v| v.len() == rs.len()) {
                return per_curve(&|c| v[c]);
            }
            // On the skin, at each root.
            let skin = crate::core::groom::skin_of(prim, geo, prims).map(crate::core::paint::geo_of);
            let polys = floats(geo, Context::Face, ROOT_POLYGON);
            let uvs = geo
                .attr(Context::Face, ROOT_PARAM_UV)
                .and_then(|a| a.column.vec2s())
                .map(|v| v.to_vec());
            let read = skin.as_ref().and_then(|s| crate::core::groom::reader(s, &l.attribute));
            let found = match (read, polys, uvs) {
                (Some(read), Some(polys), Some(uvs)) => per_curve(&|c| {
                    let (f, uv) = (
                        polys.get(c).copied().unwrap_or(-1.0),
                        uvs.get(c).copied().unwrap_or([0.0; 2]),
                    );
                    if f < 0.0 {
                        1.0
                    } else {
                        read(f as u32, uv)
                    }
                }),
                _ => {
                    eprintln!(
                        "Groom mask: no float attribute \"{}\" on {} or on its skin at its roots",
                        l.attribute, prim.path
                    );
                    vec![1.0; n]
                }
            };
            found
        }
        Source::Noise => {
            let pts = geo.points();
            let o = l.seed as f32 * 13.37;
            let at = |p: V3| {
                let v = 0.5
                    + 0.5 * xms_ice::noise::perlin([p[0] * l.frequency + o, p[1] * l.frequency, p[2] * l.frequency]);
                smooth(l.low, l.high, v)
            };
            if l.per_point {
                pts.iter().map(|p| at(*p)).collect()
            } else {
                per_curve(&|c| pts.get(rs[c].start).map_or(1.0, |p| at(*p)))
            }
        }
        Source::AlongCurve => {
            let pts = geo.points();
            let mut v = vec![0.0; n];
            for r in rs {
                let (t, _) = along(&pts[r.clone()]);
                v[r.clone()].copy_from_slice(&ramp_at(&l.ramp, &t));
            }
            v
        }
        Source::Random => per_curve(&|c| {
            if hash01(ids.get(c).copied().unwrap_or(c as u32), l.seed ^ 0x6D) < l.fraction {
                1.0
            } else {
                0.0
            }
        }),
    }
}

/// The mask's value at each point of `geo`, 0 to 1; `None` when no layer
/// is on (everything, all the way).
pub fn values(mask: &Mask, geo: &Geo, prim: &Prim, prims: &[Prim]) -> Option<Vec<f32>> {
    if !mask.is_on() {
        return None;
    }
    let rs = ranges(geo);
    let mut out: Option<Vec<f32>> = None;
    for l in mask.layers.iter().filter(|l| l.on) {
        let mut v = layer_values(l, geo, prim, prims, &rs);
        if l.invert {
            v.iter_mut().for_each(|x| *x = 1.0 - *x);
        }
        // Weakened towards what changes nothing.
        let none = match l.combine {
            Combine::Multiply | Combine::Min => 1.0,
            Combine::Add | Combine::Subtract | Combine::Max => 0.0,
        };
        let s = l.strength.clamp(0.0, 1.0);
        out = Some(match out {
            None => v.iter().map(|x| none + (x - none) * s).collect(),
            Some(a) => a
                .iter()
                .zip(&v)
                .map(|(a, x)| l.combine.with(*a, none + (x - none) * s))
                .collect(),
        });
    }
    out.map(|v| v.into_iter().map(|x| x.clamp(0.0, 1.0)).collect())
}

/// A groom operator's maps: for each of its float settings by name (its
/// field's), the float attribute each curve reads that setting's
/// multiplier from: on the curves, else on their skin at the curve's root
/// (painted there). An unmapped setting is the same for every curve.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Maps(pub std::collections::BTreeMap<String, String>);

impl Maps {
    pub fn is_empty(&self) -> bool {
        self.0.values().all(|a| a.is_empty())
    }

    /// The attribute `setting` is mapped to, if it is.
    pub fn get(&self, setting: &str) -> Option<&str> {
        self.0.get(setting).map(String::as_str).filter(|a| !a.is_empty())
    }

    /// Each curve's multiplier for `setting` (the curves of `geo`, a prim
    /// `prim` in `prims`): its attribute at the curve's root. None when it
    /// isn't mapped.
    pub fn curves(&self, setting: &str, geo: &Geo, prim: &Prim, prims: &[Prim]) -> Option<Vec<f32>> {
        let attribute = self.get(setting)?.to_string();
        let rs = ranges(geo);
        let l = Layer {
            source: Source::Attribute,
            attribute,
            ..Default::default()
        };
        let v = layer_values(&l, geo, prim, prims, &rs);
        Some(rs.iter().map(|r| v.get(r.start).copied().unwrap_or(1.0)).collect())
    }
}

/// The multiplier of curve `c` in `map` (1 with none).
pub fn at(map: &Option<Vec<f32>>, c: usize) -> f32 {
    map.as_ref().and_then(|m| m.get(c)).copied().unwrap_or(1.0)
}

/// Groom Mask's settings: a mask made once and written on the curves as a
/// float attribute per point, for other operators' masks to read by name.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GroomMask {
    /// The attribute written.
    pub name: String,
    pub mask: Mask,
}

impl Default for GroomMask {
    fn default() -> Self {
        GroomMask {
            name: "mask".into(),
            mask: Mask::default(),
        }
    }
}

/// Groom Mask on a curves geometry: its mask's values written as `name`
/// per point (1 everywhere with no layer on).
pub fn write(geo: &Geo, prim: &Prim, prims: &[Prim], g: &GroomMask) -> Geo {
    use crate::core::geo::{Attr, Role};
    let v = values(&g.mask, geo, prim, prims).unwrap_or_else(|| vec![1.0; geo.points().len()]);
    let mut out = geo.clone();
    if !g.name.is_empty() {
        out.set(
            Context::Point,
            &g.name,
            Attr::new(Column::Float(std::sync::Arc::new(v)), Role::None),
        );
    }
    out
}

/// An operator's result `after` masked: each point between where it was in
/// `before` (0) and where it is in `after` (1) by `mask`; with
/// `preserve_length`, each curve's segments set back to their lengths in
/// `after`. All else as `after` has it.
pub fn blend(before: &Geo, after: &Geo, mask: &[f32], preserve_length: bool) -> Geo {
    let (a, b) = (before.points(), after.points());
    if a.len() != b.len() || mask.len() != b.len() {
        return after.clone();
    }
    let mut pts: Vec<V3> = a
        .iter()
        .zip(b)
        .zip(mask)
        .map(|((p, q), m)| {
            [
                p[0] + (q[0] - p[0]) * m,
                p[1] + (q[1] - p[1]) * m,
                p[2] + (q[2] - p[2]) * m,
            ]
        })
        .collect();
    if preserve_length {
        for r in ranges(after) {
            let lens: Vec<f32> = b[r.clone()]
                .windows(2)
                .map(|w| {
                    let d = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
                })
                .collect();
            keep_lengths(&mut pts[r], &lens);
        }
    }
    let mut out = after.clone();
    *out.points_mut() = pts;
    out
}

/// `f` on `geo` (prim `prim` among `prims`), masked by `mask`.
pub fn masked(
    geo: &Geo,
    prim: &Prim,
    prims: &[Prim],
    mask: &Mask,
    preserve_length: bool,
    f: impl FnOnce(&Geo) -> Geo,
) -> Geo {
    let after = f(geo);
    match values(mask, geo, prim, prims) {
        Some(m) => blend(geo, &after, &m, preserve_length),
        None => after,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::geo::{Attr, Role};
    use std::sync::Arc;

    /// Four upright curves of 3 points.
    fn four() -> Geo {
        let mut p = vec![];
        for c in 0..4 {
            for k in 0..3 {
                p.push([c as f32, k as f32, 0.0]);
            }
        }
        let mut g = Geo::from_points(p);
        g.topology = Topology::curves(vec![3; 4], xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
        g
    }

    fn prim(g: &Geo) -> Prim {
        use crate::core::geo_mesh::GeoMesh;
        Prim {
            geo: Some(Arc::new(g.clone())),
            ..Prim::new("/a/hair".into(), g.to_mesh())
        }
    }

    /// No layer: no mask. An attribute per curve, inverted, combined with a
    /// ramp along the curves by Multiply; Strength 0 changes nothing.
    #[test]
    fn layers_combine() {
        let mut g = four();
        let p = prim(&g);
        assert!(values(&Mask::default(), &g, &p, &[]).is_none());
        g.set(
            Context::Face,
            "crown",
            Attr::new(Column::Float(Arc::new(vec![1.0, 0.0, 1.0, 0.0])), Role::None),
        );
        let mask = Mask {
            show: false,
            layers: vec![
                Layer {
                    attribute: "crown".into(),
                    invert: true,
                    ..Default::default()
                },
                Layer {
                    source: Source::AlongCurve,
                    ..Default::default()
                },
            ],
        };
        let v = values(&mask, &g, &p, &[]).unwrap();
        assert_eq!(&v[0..3], &[0.0, 0.0, 0.0], "crown 1, inverted");
        assert!(v[3] == 0.0 && (v[5] - 1.0).abs() < 1e-5, "{:?}", &v[3..6]);
        let weak = Mask {
            show: false,
            layers: vec![Layer {
                attribute: "crown".into(),
                strength: 0.0,
                ..Default::default()
            }],
        };
        assert!(values(&weak, &g, &p, &[]).unwrap().iter().all(|&x| x == 1.0));
    }

    /// Random picks about its share of curves; blend takes a point between
    /// before and after.
    #[test]
    fn random_and_blend() {
        let g = four();
        let p = prim(&g);
        let mask = Mask {
            show: false,
            layers: vec![Layer {
                source: Source::Random,
                fraction: 0.5,
                ..Default::default()
            }],
        };
        let v = values(&mask, &g, &p, &[]).unwrap();
        assert!(v.iter().all(|&x| x == 0.0 || x == 1.0));
        let mut moved = g.clone();
        for q in moved.points_mut().iter_mut() {
            q[2] = 1.0;
        }
        let out = blend(&g, &moved, &vec![0.5; 12], false);
        assert_eq!(out.points()[4][2], 0.5);
    }

    /// A mask painted on the skin (per point), read at each curve's root:
    /// Scraggle moves the curves where it is 1 and leaves those where it is
    /// 0.
    #[test]
    fn a_mask_painted_on_the_skin() {
        use crate::core::geo_mesh::GeoMesh;
        let mut skin = crate::core::groom::tests::grid(4);
        let crown: Vec<f32> = skin
            .points()
            .iter()
            .map(|p| if p[0] < 1.5 { 1.0 } else { 0.0 })
            .collect();
        skin.set(
            Context::Point,
            "crown",
            Attr::new(Column::Float(Arc::new(crown)), Role::None),
        );
        let scene = crate::types::EvalResult::Named(vec![Prim {
            geo: Some(Arc::new(skin.clone())),
            ..Prim::new("/a/skin".into(), skin.to_mesh())
        }]);
        let g = crate::core::groom::Generate {
            count: 300,
            points: 5,
            ..Default::default()
        };
        let crate::types::EvalResult::Named(prims) = crate::core::groom::generate(&scene, None, &g) else {
            panic!()
        };
        let hair = crate::core::paint::geo_of(&prims[1]);
        let s = crate::core::groom_fx::Scraggle {
            amount: 0.5,
            ..Default::default()
        };
        let mask = Mask {
            show: false,
            layers: vec![Layer {
                attribute: "crown".into(),
                ..Default::default()
            }],
        };
        let out = masked(&hair, &prims[1], &prims, &mask, true, |g| {
            crate::core::groom_fx::scraggle(g, &s)
        });
        let (a, b) = (hair.points(), out.points());
        let rs = ranges(&hair);
        let (mut moved_in, mut moved_out) = (0, 0);
        for r in &rs {
            let root_x = a[r.start][0];
            let moved = (0..3).any(|i| (a[r.end - 1][i] - b[r.end - 1][i]).abs() > 1e-4);
            if root_x < 1.0 && moved {
                moved_in += 1;
            }
            if root_x > 2.0 && moved {
                moved_out += 1;
            }
        }
        assert!(moved_in > 10, "{moved_in}");
        assert_eq!(moved_out, 0);
    }

    /// Groom Mask writes its mask by name; another operator's Attribute
    /// layer reads it from the curves.
    #[test]
    fn groom_mask_is_read_by_name() {
        let g = four();
        let p = prim(&g);
        let gm = GroomMask {
            name: "tips".into(),
            mask: Mask {
                show: false,
                layers: vec![Layer {
                    source: Source::AlongCurve,
                    ..Default::default()
                }],
            },
        };
        let out = write(&g, &p, &[], &gm);
        let read = Mask {
            show: false,
            layers: vec![Layer {
                attribute: "tips".into(),
                ..Default::default()
            }],
        };
        let v = values(&read, &out, &p, &[]).unwrap();
        assert_eq!(v[0], 0.0);
        assert!((v[2] - 1.0).abs() < 1e-5);
    }
}
