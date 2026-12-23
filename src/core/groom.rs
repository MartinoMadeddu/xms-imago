//! The groom's operators (`docs/dev/groom.md`). Generate Curves: curves grown
//! on a skin from roots that keep their key (`xms_geo::roots`), each carrying
//! its root (`rootPolygon`, `rootIndex`, `rootParamUV`, `id`, `rootNormal`,
//! `rootTangent`).

use std::sync::Arc;

use crate::core::geo::{Attr, Column, Context, Geo, Role, Topology, WIDTHS};
use crate::core::geo_mesh::GeoMesh;
use crate::types::{EvalResult, Prim};
use xms_geo::roots::{self, Root, V3};

/// Generate Curves' settings.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Generate {
    /// Where each skin's curves go: a path, or a name alone (beside the
    /// skin), numbered when taken.
    pub location: String,
    /// About how many curves on each skin.
    pub count: u32,
    /// A float attribute on the skin, 0 to 1, how many grow where (Mesh
    /// Colors read where each root lands; point values blended there). None:
    /// evenly.
    pub density: String,
    /// Each curve's length, in the skin's units, times `length_map` at its
    /// root when one is named.
    pub length: f32,
    pub length_map: String,
    /// Each curve's width (USD `widths`).
    pub width: f32,
    /// Points along each curve, its root first.
    pub points: u32,
    pub seed: u32,
}

impl Default for Generate {
    fn default() -> Self {
        Generate {
            location: "curves".into(),
            count: 5000,
            density: String::new(),
            length: 1.0,
            length_map: String::new(),
            width: 0.01,
            points: 5,
            seed: 1,
        }
    }
}

/// A float attribute of `geo` read at a place: its Mesh Colors there, else
/// its point values blended as the place is. `None` when it has neither.
fn reader<'a>(geo: &'a Geo, name: &str) -> Option<Box<dyn Fn(u32, [f32; 2]) -> f32 + 'a>> {
    if name.is_empty() {
        return None;
    }
    if let Some(m) = geo.mesh_colors(name) {
        return Some(Box::new(move |f, uv| m.value_at(f as usize, uv)));
    }
    let values: Vec<f32> = match &geo.attr(Context::Point, name)?.column {
        Column::Float(v) => v.to_vec(),
        Column::Int(v) => v.iter().map(|&x| x as f32).collect(),
        _ => return None,
    };
    // A point value as a position's first coordinate, blended as positions
    // are.
    let as_points: Vec<V3> = values.iter().map(|&v| [v, 0.0, 0.0]).collect();
    Some(Box::new(move |f, uv| {
        roots::position(geo, &as_points, f, uv).map(|p| p[0]).unwrap_or(0.0)
    }))
}

/// The curves grown on `skin` (a polygon mesh) by `g`: straight from each
/// root along the skin's normal there, in the skin's own space, each with
/// its root kept. `None` when it has no polygons.
pub fn grow(skin: &Geo, g: &Generate) -> Option<Geo> {
    if !matches!(skin.topology, Topology::Mesh { .. }) {
        return None;
    }
    let density = reader(skin, &g.density);
    let length_map = reader(skin, &g.length_map);
    let found: Vec<Root> = roots::roots(skin, g.count as usize, g.seed, |f, uv| {
        density.as_ref().map_or(1.0, |d| d(f, uv))
    });
    let points = skin.points();
    let normals: Vec<V3> = crate::core::paint::point_normals(skin, points)
        .iter()
        .map(|n| n.to_array())
        .collect();
    let n = g.points.max(2) as usize;
    let mut pts = Vec::with_capacity(found.len() * n);
    for r in &found {
        let at = roots::position(skin, points, r.face, r.uv).unwrap_or_default();
        let up = roots::position(skin, &normals, r.face, r.uv).unwrap_or([0.0, 1.0, 0.0]);
        let l = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt().max(1e-12);
        let scale = length_map.as_ref().map_or(1.0, |m| m(r.face, r.uv).max(0.0));
        let step = g.length * scale / (n - 1) as f32 / l;
        pts.extend((0..n).map(|k| {
            let s = step * k as f32;
            [at[0] + up[0] * s, at[1] + up[1] * s, at[2] + up[2] * s]
        }));
    }
    let mut curves = Geo::from_points(pts);
    curves.topology = Topology::curves(
        vec![n as u32; found.len()],
        xms_geo::CurveBasis::Linear,
        xms_geo::CurveWrap::Nonperiodic,
    );
    let count = curves.point_count();
    curves.set(
        Context::Point,
        WIDTHS,
        Attr::new(Column::Float(Arc::new(vec![g.width.max(0.0); count])), Role::None),
    );
    roots::put_roots(&mut curves, &found, skin, points, &normals);
    Some(curves)
}

/// The scene with Generate Curves' curves added: on each polygon mesh picked
/// (by its Prims Location), or every one, a BasisCurves prim at `g.location`
/// (a name alone: beside the skin), placed as the skin is.
pub fn generate(input: &EvalResult, g: &Generate) -> EvalResult {
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    let any_picked = prims.iter().any(|p| p.picked);
    let mut taken: std::collections::HashSet<String> = prims.iter().map(|p| p.path.clone()).collect();
    let mut out = prims.clone();
    for p in prims.iter().filter(|p| !any_picked || p.picked) {
        let skin = crate::core::paint::geo_of(p);
        let Some(curves) = grow(&skin, g) else { continue };
        let wanted = if g.location.starts_with('/') {
            g.location.trim_end_matches('/').to_string()
        } else {
            let parent = p.path.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
            format!("{parent}/{}", g.location.trim_matches('/'))
        };
        let mut path = wanted.clone();
        let mut k = 1;
        while !taken.insert(path.clone()) {
            path = format!("{wanted}_{k}");
            k += 1;
        }
        out.push(Prim {
            place: p.place.clone(),
            geo: Some(Arc::new(curves.clone())),
            ..Prim::new(path, curves.to_mesh())
        });
    }
    EvalResult::Named(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of `n` by `n` unit quads in XZ, facing up.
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

    /// Curves grow up from the skin, as many as asked about, as long as
    /// asked, with their roots kept; a length map and a density are read on
    /// the skin.
    #[test]
    fn curves_grow_from_the_skin() {
        let skin = grid(4);
        let g = Generate {
            count: 400,
            length: 2.0,
            points: 4,
            ..Default::default()
        };
        let c = grow(&skin, &g).unwrap();
        let n = c.count(Context::Face);
        assert!((340..460).contains(&n), "{n}");
        let pts = c.points();
        for k in 0..n {
            let (root, tip) = (pts[k * 4], pts[k * 4 + 3]);
            assert!(root[1].abs() < 1e-5 && (tip[1] - 2.0).abs() < 1e-4, "{root:?} {tip:?}");
            assert_eq!((root[0], root[2]), (tip[0], tip[2]), "straight up");
        }
        assert!(c.attr(Context::Face, roots::ROOT_POLYGON).is_some());
        assert_eq!(
            c.attr(Context::Point, WIDTHS).unwrap().column.floats().unwrap()[0],
            0.01
        );
        // Painted: only where the density is 1 (the points at x 0), half the
        // length where the length map is 0.5.
        let mut painted = skin.clone();
        let d: Vec<f32> = skin
            .points()
            .iter()
            .map(|p| if p[0] < 0.5 { 1.0 } else { 0.0 })
            .collect();
        painted.set(
            Context::Point,
            "density",
            Attr::new(Column::Float(Arc::new(d)), Role::None),
        );
        painted.set(
            Context::Point,
            "len",
            Attr::new(Column::Float(Arc::new(vec![0.5; skin.point_count()])), Role::None),
        );
        let g = Generate {
            density: "density".into(),
            length_map: "len".into(),
            ..g
        };
        let c = grow(&painted, &g).unwrap();
        assert!(c.count(Context::Face) > 0);
        let pts = c.points();
        for k in 0..c.count(Context::Face) {
            assert!(pts[k * 4][0] < 1.0, "only by the painted edge: {:?}", pts[k * 4]);
            assert!((pts[k * 4 + 3][1] - 1.0).abs() < 1e-4, "half the length");
        }
    }

    /// In a scene: the curves beside the skin, placed as it is; a Prims
    /// Location's picks honoured.
    #[test]
    fn curves_are_added_beside_their_skin() {
        let skin = grid(2);
        let prims = vec![
            Prim {
                geo: Some(Arc::new(skin.clone())),
                ..Prim::new("/head/scalp".into(), skin.to_mesh())
            },
            Prim {
                geo: Some(Arc::new(skin.clone())),
                ..Prim::new("/head/brows".into(), skin.to_mesh())
            },
        ];
        let g = Generate {
            location: "hair".into(),
            count: 50,
            ..Default::default()
        };
        let EvalResult::Named(out) = generate(&EvalResult::Named(prims.clone()), &g) else {
            panic!()
        };
        let paths: Vec<&str> = out.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(paths, ["/head/scalp", "/head/brows", "/head/hair", "/head/hair_1"]);
        let mut picked = prims;
        picked[1].picked = true;
        let EvalResult::Named(out) = generate(&EvalResult::Named(picked), &g) else {
            panic!()
        };
        assert_eq!(out.len(), 3, "only on the picked skin");
    }
}
