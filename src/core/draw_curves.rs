//! Draw Curves (`docs/groom.md`): curves drawn by hand on a skin in the
//! Viewer, root to tip, each a stroke dragged over it. A stroke is kept as
//! places on the skin (a polygon and a place in it), not as positions, so a
//! drawn curve follows the skin if it is remodelled in place or deforms.
//! Each is resampled evenly (Points) and lifted off the skin by Lift (0 lying
//! on it, 1 at 45 degrees). They come out beside their skin, with their
//! roots' places and frames, ready to guide Generate Curves.

use std::sync::Arc;

use crate::core::geo::{Attr, Column, Context, Geo, Role, Topology, WIDTHS};
use crate::core::geo_mesh::GeoMesh;
use crate::types::{EvalResult, Prim};
use xms_geo::roots::{position, put_roots, root_frame, Root};

type V3 = [f32; 3];

/// One stroke: the skin it was drawn on (its path) and its places on it,
/// root first.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stroke {
    pub skin: String,
    pub places: Vec<(u32, [f32; 2])>,
}

/// Draw Curves' settings and its strokes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DrawCurves {
    /// Where the curves go: a name beside the skin, or a path.
    pub location: String,
    /// Degrees each curve is turned up off the skin, rigidly about its root
    /// (its length kept): 0 lying on it, 90 upright.
    pub lift_degrees: f32,
    /// Points along each curve, evenly spaced, the root first.
    pub points: u32,
    pub width: f32,
    pub strokes: Vec<Stroke>,
    /// The Masking tab: each curve's lift times the mask at its root.
    pub mask: crate::core::groom_mask::Mask,
}

impl Default for DrawCurves {
    fn default() -> Self {
        DrawCurves {
            location: "guides".into(),
            lift_degrees: 5.0,
            points: 8,
            width: 0.01,
            strokes: vec![],
            mask: Default::default(),
        }
    }
}

fn len(a: V3, b: V3) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A stroke as a curve lying on `skin`: its places' positions resampled
/// evenly into `n` points. With its root's place.
pub fn curve(skin: &Geo, normals: &[V3], s: &Stroke, n: usize) -> Option<(Vec<V3>, Root)> {
    let pts = skin.points();
    let on: Vec<(V3, V3)> = s
        .places
        .iter()
        .filter_map(|&(f, uv)| {
            let p = position(skin, pts, f, uv)?;
            let nn = root_frame(skin, pts, normals, f, uv).map_or([0.0, 1.0, 0.0], |fr| fr[1]);
            Some((p, nn))
        })
        .collect();
    if on.len() < 2 {
        return None;
    }
    let mut along = vec![0.0f32];
    for k in 1..on.len() {
        along.push(along[k - 1] + len(on[k].0, on[k - 1].0));
    }
    let total = *along.last()?;
    if total <= 0.0 {
        return None;
    }
    let n = n.max(2);
    let out = (0..n)
        .map(|i| {
            let d = total * i as f32 / (n - 1) as f32;
            let k = along.partition_point(|&a| a < d).clamp(1, on.len() - 1);
            let t = if along[k] > along[k - 1] {
                (d - along[k - 1]) / (along[k] - along[k - 1])
            } else {
                0.0
            };
            let ((a, _), (b, _)) = (on[k - 1], on[k]);
            let mut p = [0.0; 3];
            for j in 0..3 {
                p[j] = a[j] + (b[j] - a[j]) * t;
            }
            p
        })
        .collect();
    let (face, uv) = s.places[0];
    Some((out, Root { face, index: 0, uv }))
}

/// A curve drawn on `skin` through `places`, `n` points root to tip, lifted
/// off it rigidly by `lift` degrees (Groom Brushes' Draw). In the skin's
/// space, with its root's place and frame (tangent, normal, bitangent).
pub fn drawn(
    skin: &Geo,
    places: Vec<(u32, [f32; 2])>,
    n: usize,
    lift: f32,
) -> Option<(Vec<V3>, u32, [f32; 2], [V3; 3])> {
    let normals: Vec<V3> = crate::core::paint::skin_normals(skin, skin.points())
        .iter()
        .map(|n| n.to_array())
        .collect();
    let s = Stroke {
        skin: String::new(),
        places,
    };
    let (mut pts, root) = curve(skin, &normals, &s, n)?;
    let frame = root_frame(skin, skin.points(), &normals, root.face, root.uv)?;
    crate::core::groom_fx::lift(&mut pts, frame[1], lift);
    Some((pts, root.face, root.uv, frame))
}

/// The scene with the drawn curves added: per skin drawn on, one curves
/// prim beside it (placed as it is) holding its strokes' curves.
pub fn apply(input: &EvalResult, d: &DrawCurves) -> EvalResult {
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    let mut out = prims.clone();
    let mut taken: std::collections::HashSet<String> = prims.iter().map(|p| p.path.clone()).collect();
    for p in prims {
        let strokes: Vec<&Stroke> = d.strokes.iter().filter(|s| s.skin == p.path).collect();
        if strokes.is_empty() {
            continue;
        }
        let skin = crate::core::paint::geo_of(p);
        if !matches!(skin.topology, Topology::Mesh { .. }) {
            continue;
        }
        let normals: Vec<V3> = crate::core::paint::skin_normals(&skin, skin.points())
            .iter()
            .map(|n| n.to_array())
            .collect();
        let mut points = vec![];
        let mut counts = vec![];
        let mut roots = vec![];
        for (i, s) in strokes.iter().enumerate() {
            if let Some((c, mut r)) = curve(&skin, &normals, s, d.points as usize) {
                r.index = i as u32;
                counts.push(c.len() as u32);
                points.extend(c);
                roots.push(r);
            }
        }
        if counts.is_empty() {
            continue;
        }
        let n = points.len();
        let mut curves = Geo::from_points(points);
        curves.topology = Topology::curves(counts, xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
        put_roots(&mut curves, &roots, &skin, skin.points(), &normals);
        curves.set(
            Context::Point,
            WIDTHS,
            Attr::new(Column::Float(Arc::new(vec![d.width.max(0.0); n])), Role::None),
        );
        curves.set(
            Context::Object,
            crate::core::groom::GROOM_SKIN,
            Attr::new(Column::Token(Arc::new(vec![p.path.as_str().into()])), Role::None),
        );
        let wanted = if d.location.starts_with('/') {
            d.location.trim_end_matches('/').to_string()
        } else {
            let parent = p.path.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
            format!("{parent}/{}", d.location.trim_matches('/'))
        };
        let mut path = wanted.clone();
        let mut k = 1;
        while !taken.insert(path.clone()) {
            path = format!("{wanted}_{k}");
            k += 1;
        }
        // Lifted off the skin, each by its mask at its root.
        let lying = Prim {
            place: p.place.clone(),
            geo: Some(Arc::new(curves.clone())),
            ..Prim::new(path.clone(), curves.to_mesh())
        };
        let mask = crate::core::groom_mask::values(&d.mask, &curves, &lying, prims);
        let curves = crate::core::groom_fx::lifted(&curves, d.lift_degrees, |_, root| {
            mask.as_ref().map_or(1.0, |m| m.get(root).copied().unwrap_or(1.0))
        });
        out.push(Prim {
            geo: Some(Arc::new(curves.clone())),
            mesh: Arc::new(curves.to_mesh()),
            ..lying
        });
    }
    EvalResult::Named(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stroke across a flat skin: an even curve, its root where the stroke
    /// began, lying on the skin at Lift 0 and rising at Lift 1 (at 45
    /// degrees: as high as far along); out beside the skin with root data.
    #[test]
    fn a_stroke_is_a_curve_on_the_skin() {
        let skin = crate::core::groom::tests::grid(4);
        let s = Stroke {
            skin: "/a/skin".into(),
            places: vec![(0, [0.5, 0.5]), (1, [0.5, 0.5]), (2, [0.5, 0.5])],
        };
        let flat = curve(&skin, &[[0.0, 1.0, 0.0]; 25], &s, 5).unwrap().0;
        assert_eq!(flat.len(), 5);
        assert!(flat.iter().all(|p| p[1].abs() < 1e-5), "{flat:?}");
        let scene = EvalResult::Named(vec![Prim {
            geo: Some(Arc::new(skin.clone())),
            ..Prim::new("/a/skin".into(), skin.to_mesh())
        }]);
        let d = DrawCurves {
            strokes: vec![s],
            lift_degrees: 45.0,
            ..Default::default()
        };
        let EvalResult::Named(out) = apply(&scene, &d) else {
            panic!()
        };
        assert_eq!(out[1].path, "/a/guides");
        let g = crate::core::paint::geo_of(&out[1]);
        assert_eq!(g.count(Context::Face), 1);
        assert!(g.attr(Context::Face, xms_geo::roots::ROOT_NORMAL).is_some());
        // Lifted 45 degrees, rigidly: as high as far along, as long as drawn.
        let p = g.points();
        let tip = p[p.len() - 1];
        let run = len([tip[0], 0.0, tip[2]], [p[0][0], 0.0, p[0][2]]);
        assert!((tip[1].abs() - run).abs() < 1e-3, "{tip:?}");
        assert!((len(tip, p[0]) - len(flat[4], flat[0])).abs() < 1e-4);
    }
}
