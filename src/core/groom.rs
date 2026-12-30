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
#[serde(default)]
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
    /// root when one is named. Guided: a multiplier of the guides' lengths
    /// (1: as the guides).
    pub length: f32,
    pub length_map: String,
    /// Each curve's width (USD `widths`), at its root.
    pub width: f32,
    /// Width along each curve, root (0) to tip (1), times Width: by default
    /// thinning to the tip.
    pub width_profile: xms_ice::ramp::Ramp<f32>,
    /// Points along each curve, its root first.
    pub points: u32,
    pub seed: u32,
    /// Guided: how many guides, the nearest, each curve blends.
    pub guides: u32,
    /// Guided: only guides whose roots are this close (0: any distance). A
    /// curve with none so close grows along the normal.
    pub radius: f32,
    /// Generate Spines: an int attribute on the hair (a clump id of the
    /// level above, as `clumpId`): every clump it names gets at least one
    /// spine. Empty: none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub within: String,
    /// Generate Spines: spines grow only where the hair is, within the
    /// spacing of its roots, and this much farther. Count then counts
    /// spines there, not over the whole skin. 0: just where the hair is.
    pub reach: f32,
    /// Show Guides: the Viewer draws the guide curves wired in while this
    /// operator is selected. Not saved, and changes nothing it makes.
    #[serde(skip)]
    pub show_guides: bool,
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
            width_profile: crate::core::groom_fx::ramp(&[(0.0, 1.0), (1.0, 0.1)]),
            points: 5,
            seed: 1,
            guides: 3,
            radius: 0.0,
            within: String::new(),
            reach: 0.0,
            show_guides: true,
        }
    }
}

/// A float attribute of `geo` read at a place: its Mesh Colors there, else
/// its point values blended as the place is. `None` when it has neither.
pub fn reader<'a>(geo: &'a Geo, name: &str) -> Option<Box<dyn Fn(u32, [f32; 2]) -> f32 + Send + Sync + 'a>> {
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

/// Guide curves, in a skin's own space, as Generate Curves blends them: each
/// one's root, and its shape relative to the skin's frame at the root
/// (tangent, normal, bitangent), resampled to as many points as the curves
/// grown, evenly by length.
pub struct Guides {
    /// Each guide's points less its root, in the skin's space.
    shapes: Vec<Vec<glam::Vec3>>,
    /// The skin's normal at each guide's root.
    normals: Vec<glam::Vec3>,
    tree: xms_ice::spatial::KdPointTree,
}

fn sub3(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot3(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A polyline's points again, `n` of them, evenly by length along it.
fn resample(curve: &[V3], n: usize) -> Vec<V3> {
    if curve.len() < 2 || n < 2 {
        return vec![curve.first().copied().unwrap_or_default(); n.max(1)];
    }
    let mut along = vec![0.0f32];
    for w in curve.windows(2) {
        let d = sub3(w[1], w[0]);
        along.push(along.last().unwrap() + dot3(d, d).sqrt());
    }
    let total = *along.last().unwrap();
    let mut seg = 0;
    (0..n)
        .map(|k| {
            let at = total * k as f32 / (n - 1) as f32;
            while seg + 2 < along.len() && along[seg + 1] < at {
                seg += 1;
            }
            let span = (along[seg + 1] - along[seg]).max(1e-12);
            let t = ((at - along[seg]) / span).clamp(0.0, 1.0);
            let (a, b) = (curve[seg], curve[seg + 1]);
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        })
        .collect()
}

impl Guides {
    /// The curves of `curves` (each placed by its matrix in the world) as
    /// guides on `skin`, placed by `skin_world`: brought into the skin's
    /// space, each one's frame the skin's at the place nearest its root.
    /// `points`: as many as the curves grown.
    pub fn new(curves: &[(Geo, glam::Mat4)], skin: &Geo, skin_world: glam::Mat4, points: usize) -> Option<Guides> {
        let to_skin = skin_world.inverse();
        let mut lines: Vec<Vec<V3>> = vec![];
        for (geo, world) in curves {
            let Topology::Curves { counts, .. } = &geo.topology else {
                continue;
            };
            let m = to_skin * *world;
            let pts: Vec<V3> = geo
                .points()
                .iter()
                .map(|p| m.transform_point3(glam::Vec3::from(*p)).to_array())
                .collect();
            let mut first = 0usize;
            for &n in counts.iter() {
                let line = pts.get(first..first + n as usize).unwrap_or(&[]).to_vec();
                first += n as usize;
                if line.len() >= 2 {
                    lines.push(line);
                }
            }
        }
        if lines.is_empty() {
            return None;
        }
        let roots: Vec<V3> = lines.iter().map(|l| l[0]).collect();
        let normals: Vec<V3> = crate::core::paint::skin_normals(skin, skin.points())
            .iter()
            .map(|n| n.to_array())
            .collect();
        let places = xms_ice::closest_places(skin, &roots);
        let up = glam::Vec3::Y;
        use rayon::prelude::*;
        let guide_normals = places
            .par_iter()
            .map(|place| {
                place
                    .and_then(|(f, uv)| roots::root_frame(skin, skin.points(), &normals, f, uv))
                    .map_or(up, |fr| glam::Vec3::from(fr[1]))
            })
            .collect();
        let shapes = lines
            .par_iter()
            .map(|line| {
                let root = glam::Vec3::from(line[0]);
                resample(line, points)
                    .iter()
                    .map(|p| glam::Vec3::from(*p) - root)
                    .collect()
            })
            .collect();
        let tree = xms_ice::spatial::KdPointTree::build(&roots);
        Some(Guides {
            shapes,
            normals: guide_normals,
            tree,
        })
    }

    /// The shape a curve rooted at `at` takes, relative to its root's
    /// `frame` (tangent, normal, bitangent): its `count` nearest guides'
    /// (within `radius`), blended. `None`: no guide near enough.
    ///
    /// Each guide is turned the least that takes its root's normal to this
    /// root's, so its flow is kept across the skin whatever the polygons'
    /// own directions. The weights fall to nothing at the next guide out
    /// (Shepard's, by Franke and Little), so a curve doesn't jump as the
    /// nearest guides change. Each segment then takes the blended length of
    /// the guides', so guides pointing apart don't make short curves.
    pub fn blend(
        &self,
        at: V3,
        frame: [V3; 3],
        count: usize,
        radius: f32,
        near: &mut Vec<(u32, f32)>,
    ) -> Option<Vec<V3>> {
        let count = count.max(1);
        self.tree.near(at, count + 1, radius, near);
        if near.is_empty() {
            return None;
        }
        let far = near.iter().map(|n| n.1).fold(0.0f32, f32::max);
        let open = near.len() <= count;
        let mut weights: Vec<(usize, f32)> = near
            .iter()
            .map(|&(i, d)| {
                let w = if near.len() == 1 {
                    1.0
                } else if d <= 1e-6 {
                    1e12
                } else if open {
                    // Fewer guides than asked for: none to fall off towards.
                    1.0 / (d * d)
                } else {
                    let w = (far - d).max(0.0) / (far * d);
                    w * w
                };
                (i as usize, w)
            })
            .filter(|(_, w)| *w > 0.0)
            .collect();
        let total: f32 = weights.iter().map(|w| w.1).sum();
        if total <= 0.0 {
            // All as far as the next: alike.
            weights = near.iter().map(|&(i, _)| (i as usize, 1.0)).collect();
        }
        let total: f32 = weights.iter().map(|w| w.1).sum();
        let n_here = glam::Vec3::from(frame[1]).normalize_or(glam::Vec3::Y);
        let n = self.shapes[0].len();
        let mut out = vec![glam::Vec3::ZERO; n];
        let mut lens = vec![0.0f32; n];
        for &(i, w) in &weights {
            let w = w / total;
            let turn = glam::Quat::from_rotation_arc(self.normals[i].normalize_or(glam::Vec3::Y), n_here);
            let shape = &self.shapes[i];
            for k in 0..n.min(shape.len()) {
                out[k] += turn * shape[k] * w;
                if k > 0 {
                    lens[k] += (shape[k] - shape[k - 1]).length() * w;
                }
            }
        }
        // Each segment its blended length, its blended direction kept.
        let mut pts = vec![glam::Vec3::ZERO; n];
        for k in 1..n {
            let d = (out[k] - out[k - 1]).normalize_or(n_here);
            pts[k] = pts[k - 1] + d * lens[k];
        }
        let [t, nn, b] = frame.map(glam::Vec3::from);
        Some(pts.iter().map(|p| [p.dot(t), p.dot(nn), p.dot(b)]).collect())
    }
}

/// One curve planted on `skin` at polygon `face`, place `uv` (in the skin's
/// space): the blended shape of the `count` guides nearest it, in its root's
/// frame, when there are guides; else `n` points straight along the normal,
/// `length` long. With the root's frame (tangent, normal, bitangent).
pub fn plant(
    skin: &Geo,
    face: u32,
    uv: [f32; 2],
    guides: Option<&Guides>,
    count: usize,
    length: f32,
    n: usize,
) -> Option<(Vec<V3>, [V3; 3])> {
    let points = skin.points();
    let normals: Vec<V3> = crate::core::paint::skin_normals(skin, points)
        .iter()
        .map(|n| n.to_array())
        .collect();
    let at = roots::position(skin, points, face, uv)?;
    let frame = roots::root_frame(skin, points, &normals, face, uv).unwrap_or([
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ]);
    let [t, nn, b] = frame;
    let mut near = Vec::with_capacity(8);
    if let Some(shape) = guides.and_then(|g| g.blend(at, frame, count, 0.0, &mut near)) {
        let pts = shape
            .iter()
            .map(|o| {
                [
                    at[0] + t[0] * o[0] + nn[0] * o[1] + b[0] * o[2],
                    at[1] + t[1] * o[0] + nn[1] * o[1] + b[1] * o[2],
                    at[2] + t[2] * o[0] + nn[2] * o[1] + b[2] * o[2],
                ]
            })
            .collect();
        return Some((pts, frame));
    }
    let n = n.max(2);
    let step = length / (n - 1) as f32;
    let pts = (0..n)
        .map(|k| {
            let s = step * k as f32;
            [at[0] + nn[0] * s, at[1] + nn[1] * s, at[2] + nn[2] * s]
        })
        .collect();
    Some((pts, frame))
}

/// The curves grown on `skin` (a polygon mesh) by `g`: straight from each
/// root along the skin's normal there, in the skin's own space, each with
/// its root kept. `None` when it has no polygons.
pub fn grow(skin: &Geo, g: &Generate) -> Option<Geo> {
    grow_guided(skin, g, None)
}

/// `grow`, shaped by `guides` when there are some: each curve takes the
/// blended shape of the guides nearest its root, turned into its own root's
/// frame, `g.length` times as long (and its length map's); one with no
/// guide near enough grows along the normal.
pub fn grow_guided(skin: &Geo, g: &Generate, guides: Option<&Guides>) -> Option<Geo> {
    if !matches!(skin.topology, Topology::Mesh { .. }) {
        return None;
    }
    grow_at(skin, g, guides, roots_of(skin, g))
}

/// Where Generate Curves plants its roots on `skin`: about Count, by the
/// Density, by the Seed.
pub fn roots_of(skin: &Geo, g: &Generate) -> Vec<Root> {
    let density = reader(skin, &g.density);
    roots::roots(skin, g.count as usize, g.seed, |f, uv| {
        density.as_ref().map_or(1.0, |d| d(f, uv))
    })
}

/// Curves grown on `skin` at the roots `found`, as `grow_guided` grows them.
pub fn grow_at(skin: &Geo, g: &Generate, guides: Option<&Guides>, found: Vec<Root>) -> Option<Geo> {
    if !matches!(skin.topology, Topology::Mesh { .. }) {
        return None;
    }
    let length_map = reader(skin, &g.length_map);
    let points = skin.points();
    let normals: Vec<V3> = crate::core::paint::skin_normals(skin, points)
        .iter()
        .map(|n| n.to_array())
        .collect();
    let n = g.points.max(2) as usize;
    // Each root's curve, at once on all the machine's cores.
    use rayon::prelude::*;
    let each: Vec<Vec<V3>> = found
        .par_iter()
        .map_init(
            || Vec::with_capacity(8),
            |near, r| {
                let at = roots::position(skin, points, r.face, r.uv).unwrap_or_default();
                let frame = roots::root_frame(skin, points, &normals, r.face, r.uv).unwrap_or([
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, 0.0, 1.0],
                ]);
                let shape = guides.and_then(|gs| gs.blend(at, frame, g.guides as usize, g.radius, near));
                if let Some(shape) = shape {
                    let [t, nn, b] = frame;
                    let scale = g.length * length_map.as_ref().map_or(1.0, |m| m(r.face, r.uv).max(0.0));
                    return shape
                        .iter()
                        .map(|o| {
                            let o = [o[0] * scale, o[1] * scale, o[2] * scale];
                            [
                                at[0] + t[0] * o[0] + nn[0] * o[1] + b[0] * o[2],
                                at[1] + t[1] * o[0] + nn[1] * o[1] + b[1] * o[2],
                                at[2] + t[2] * o[0] + nn[2] * o[1] + b[2] * o[2],
                            ]
                        })
                        .collect();
                }
                let up = roots::position(skin, &normals, r.face, r.uv).unwrap_or([0.0, 1.0, 0.0]);
                let l = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt().max(1e-12);
                let scale = length_map.as_ref().map_or(1.0, |m| m(r.face, r.uv).max(0.0));
                let step = g.length * scale / (n - 1) as f32 / l;
                (0..n)
                    .map(|k| {
                        let s = step * k as f32;
                        [at[0] + up[0] * s, at[1] + up[1] * s, at[2] + up[2] * s]
                    })
                    .collect()
            },
        )
        .collect();
    let pts: Vec<V3> = each.into_iter().flatten().collect();
    let mut curves = Geo::from_points(pts);
    curves.topology = Topology::curves(
        vec![n as u32; found.len()],
        xms_geo::CurveBasis::Linear,
        xms_geo::CurveWrap::Nonperiodic,
    );
    // Widths along each curve, by the profile at each point's place.
    let t: Vec<f32> = (0..n).map(|k| k as f32 / (n - 1).max(1) as f32).collect();
    let along: Vec<f32> = crate::core::groom_fx::ramp_at(&g.width_profile, &t)
        .into_iter()
        .map(|w| (w * g.width).max(0.0))
        .collect();
    let widths: Vec<f32> = (0..found.len()).flat_map(|_| along.iter().copied()).collect();
    curves.set(
        Context::Point,
        WIDTHS,
        Attr::new(Column::Float(Arc::new(widths)), Role::None),
    );
    roots::put_roots(&mut curves, &found, skin, points, &normals);
    Some(curves)
}

/// On curves grown on a skin: the skin's path (per object), so what reads
/// the skin at their roots (`rootPolygon`, `rootParamUV`) finds it.
pub const GROOM_SKIN: &str = "groomSkin";

/// The skin curves grew on, in `prims`: the one their `groomSkin` names;
/// else the mesh beside them (under the same parent); else the first mesh.
pub fn skin_of<'a>(curves: &Prim, geo: &Geo, prims: &'a [Prim]) -> Option<&'a Prim> {
    let is_mesh = |p: &&Prim| !p.mesh.indices.is_empty() && p.mesh.curve_counts.is_empty();
    let named = match geo.attr(Context::Object, GROOM_SKIN).map(|a| &a.column) {
        Some(Column::Token(t)) => t.first().map(|s| s.to_string()),
        _ => None,
    };
    if let Some(path) = named {
        if let Some(p) = prims.iter().filter(is_mesh).find(|p| p.path == path) {
            return Some(p);
        }
    }
    let parent = curves.path.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
    prims
        .iter()
        .filter(is_mesh)
        .find(|p| p.path.rsplit_once('/').map(|(a, _)| a).unwrap_or("") == parent)
        .or_else(|| prims.iter().find(is_mesh))
}

/// The scene with Generate Curves' curves added: on each polygon mesh picked
/// (by its Prims Location), or every one, a BasisCurves prim at `g.location`
/// (a name alone: beside the skin), placed as the skin is.
pub fn generate(input: &EvalResult, guides: Option<&EvalResult>, g: &Generate) -> EvalResult {
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    let any_picked = prims.iter().any(|p| p.picked);
    let mut taken: std::collections::HashSet<String> = prims.iter().map(|p| p.path.clone()).collect();
    let mut out = prims.clone();
    for p in prims.iter().filter(|p| !any_picked || p.picked) {
        let skin = crate::core::paint::geo_of(p);
        let world = p.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
        let guide_curves: Vec<(Geo, glam::Mat4)> = match guides {
            Some(EvalResult::Named(gs)) => gs
                .iter()
                .map(|q| {
                    let m = q.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
                    (crate::core::paint::geo_of(q), m)
                })
                .filter(|(geo, _)| matches!(geo.topology, Topology::Curves { .. }))
                .collect(),
            _ => vec![],
        };
        let shaped = Guides::new(&guide_curves, &skin, world, g.points.max(2) as usize);
        let Some(mut curves) = grow_guided(&skin, g, shaped.as_ref()) else {
            continue;
        };
        // Which skin they grew on, for what reads it at their roots.
        curves.set(
            Context::Object,
            GROOM_SKIN,
            Attr::new(Column::Token(Arc::new(vec![p.path.as_str().into()])), Role::None),
        );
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

/// Generate Spines' defaults: Generate Curves set to make clump spines,
/// each blended from the hairs nearest its root.
pub fn spines_preset() -> Generate {
    Generate {
        location: "spines".into(),
        count: 50,
        guides: SPINE_BLEND,
        points: 0,
        reach: 0.0,
        width: 0.0,
        ..Generate::default()
    }
}

/// How many hairs each grown spine blends, by default.
pub const SPINE_BLEND: u32 = 8;

/// Spines on `skin` (at `skin_world`), shaped by the hair `hair` (at
/// `hair_world`) as Generate Curves shapes curves by its guides: by `g`'s
/// Count, Density, Seed, Guides (the hairs blended per spine) and Radius.
/// Points 0: as many as the hair's longest. In the skin's space, with ids
/// and roots as Generate Curves' curves.
pub fn spines(hair: &Geo, hair_world: glam::Mat4, skin: &Geo, skin_world: glam::Mat4, g: &Generate) -> Option<Geo> {
    let n = if g.points >= 2 {
        g.points as usize
    } else {
        match &hair.topology {
            Topology::Curves { counts, .. } => counts.iter().copied().max().unwrap_or(2).max(2) as usize,
            _ => return None,
        }
    };
    let guides = Guides::new(&[(hair.clone(), hair_world)], skin, skin_world, n)?;
    let mut found = where_hair(hair, skin_world.inverse() * hair_world, skin, g);
    if !g.within.is_empty() {
        found.extend(missing_parents(
            hair,
            skin_world.inverse() * hair_world,
            skin,
            &found,
            &g.within,
        ));
    }
    grow_at(
        skin,
        &Generate {
            points: n as u32,
            ..g.clone()
        },
        Some(&guides),
        found,
    )
}

/// Generate Spines' roots: by Count, Density and Seed, only where the hair
/// is: within the spacing of its roots (the median distance from a root to
/// the next), plus Reach (`to_skin` takes the hair into the skin's space).
/// Count is scaled by the share of roots that fall there, so it counts
/// spines where the hair is.
fn where_hair(hair: &Geo, to_skin: glam::Mat4, skin: &Geo, g: &Generate) -> Vec<Root> {
    let all = roots_of(skin, g);
    let roots: Vec<V3> = crate::core::groom_fx::curve_starts(hair)
        .iter()
        .filter_map(|&s| hair.points().get(s))
        .map(|p| to_skin.transform_point3(glam::Vec3::from(*p)).to_array())
        .collect();
    if roots.is_empty() {
        return all;
    }
    let tree = xms_ice::spatial::KdPointTree::build(&roots);
    let radius = root_spacing(&tree, &roots) + g.reach.max(0.0);
    if radius <= 0.0 {
        return all;
    }
    let points = skin.points();
    let near_hair = |r: &Root| {
        let mut near = Vec::with_capacity(1);
        roots::position(skin, points, r.face, r.uv).is_some_and(|at| {
            tree.near(at, 1, radius, &mut near);
            !near.is_empty()
        })
    };
    let kept = all.iter().filter(|r| near_hair(r)).count();
    if kept == 0 || kept == all.len() {
        return all.into_iter().filter(|r| near_hair(r)).collect();
    }
    // Again with as many more as fell outside, so Count is where the hair is.
    let scaled = Generate {
        count: ((g.count as f32 * all.len() as f32 / kept as f32).round() as u32).min(g.count.saturating_mul(50)),
        ..g.clone()
    };
    roots_of(skin, &scaled).into_iter().filter(|r| near_hair(r)).collect()
}

/// How far apart hair roots are: the median distance from a root to the
/// next nearest, over up to 2000 of them. 0 with fewer than two.
fn root_spacing(tree: &xms_ice::spatial::KdPointTree, roots: &[V3]) -> f32 {
    let step = (roots.len() / 2000).max(1);
    let mut near = Vec::with_capacity(2);
    let mut d: Vec<f32> = roots
        .iter()
        .step_by(step)
        .filter_map(|&p| {
            tree.near(p, 2, 0.0, &mut near);
            near.iter().map(|n| n.1).filter(|&x| x > 0.0).reduce(f32::min)
        })
        .collect();
    if d.is_empty() {
        return 0.0;
    }
    let mid = d.len() / 2;
    *d.select_nth_unstable_by(mid, f32::total_cmp).1
}

/// Within: for each clump of the level above (`within`, an int attribute on
/// the hair's curves) that no root in `found` falls in, a root of its own,
/// at the hair of that clump rooted nearest the clump's middle. A root
/// falls in the clump of the hair rooted nearest it. `to_skin` takes the
/// hair into the skin's space.
fn missing_parents(hair: &Geo, to_skin: glam::Mat4, skin: &Geo, found: &[Root], within: &str) -> Vec<Root> {
    let (Some(parents), Topology::Curves { counts, .. }) = (
        hair.attr(Context::Face, within).and_then(|a| a.column.ints()),
        &hair.topology,
    ) else {
        return vec![];
    };
    let pts = hair.points();
    let mut first = 0usize;
    let mut roots = Vec::with_capacity(counts.len());
    for &n in counts.iter() {
        roots.push(to_skin.transform_point3(glam::Vec3::from(pts.get(first).copied().unwrap_or_default())));
        first += n as usize;
    }
    if roots.is_empty() {
        return vec![];
    }
    let arr: Vec<V3> = roots.iter().map(|r| r.to_array()).collect();
    let tree = xms_ice::spatial::KdPointTree::build(&arr);
    let points = skin.points();
    let mut covered = std::collections::HashSet::new();
    let mut near = Vec::with_capacity(1);
    for r in found {
        if let Some(at) = roots::position(skin, points, r.face, r.uv) {
            tree.near(at, 1, 0.0, &mut near);
            if let Some(&(i, _)) = near.first() {
                covered.insert(parents.get(i as usize).copied().unwrap_or(-1));
            }
        }
    }
    // Each clump not covered: its hairs' roots' middle, the hair nearest it.
    let mut sums: std::collections::BTreeMap<i32, (glam::Vec3, u32)> = Default::default();
    for (i, r) in roots.iter().enumerate() {
        let p = parents.get(i).copied().unwrap_or(-1);
        if p >= 0 && !covered.contains(&p) {
            let e = sums.entry(p).or_insert((glam::Vec3::ZERO, 0));
            e.0 += *r;
            e.1 += 1;
        }
    }
    let mut picks = vec![];
    for (p, (sum, n)) in sums {
        let mid = sum / n as f32;
        let best = roots
            .iter()
            .enumerate()
            .filter(|(i, _)| parents.get(*i).copied() == Some(p))
            .min_by(|a, b| a.1.distance_squared(mid).total_cmp(&b.1.distance_squared(mid)))
            .map(|(_, r)| r.to_array());
        if let Some(at) = best {
            picks.push((p, at));
        }
    }
    let at: Vec<V3> = picks.iter().map(|p| p.1).collect();
    xms_ice::closest_places(skin, &at)
        .into_iter()
        .zip(&picks)
        .filter_map(|(place, (p, _))| {
            place.map(|(face, uv)| Root {
                face,
                // Apart from the planted roots' numbers there.
                index: 0x0100_0000 | (*p as u32 & 0x00FF_FFFF),
                uv,
            })
        })
        .collect()
}

/// Generate Spines: the scene with the curves picked (by Prims Location;
/// else every curves prim) taken out as the hair, and in their place spines
/// grown from each on its skin, at `g.location` beside it. Wire it into
/// Clump's Clump Curves (the hair goes to Clump's first input).
pub fn generate_spines(input: &EvalResult, g: &Generate) -> EvalResult {
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    let is_curves = |p: &Prim| !p.mesh.curve_counts.is_empty();
    let any_picked = prims.iter().any(|p| p.picked && is_curves(p));
    let hair: Vec<&Prim> = prims
        .iter()
        .filter(|p| is_curves(p) && (!any_picked || p.picked))
        .collect();
    let mut taken: std::collections::HashSet<String> = prims.iter().map(|p| p.path.clone()).collect();
    let mut out: Vec<Prim> = prims
        .iter()
        .filter(|p| !hair.iter().any(|h| h.path == p.path))
        .cloned()
        .collect();
    for h in hair {
        let geo = crate::core::paint::geo_of(h);
        let Some(skin) = skin_of(h, &geo, prims) else {
            continue;
        };
        let skin_geo = crate::core::paint::geo_of(skin);
        let at = |p: &Prim| p.place.matrices().first().copied().unwrap_or(glam::Mat4::IDENTITY);
        let Some(mut curves) = spines(&geo, at(h), &skin_geo, at(skin), g) else {
            continue;
        };
        curves.set(
            Context::Object,
            GROOM_SKIN,
            Attr::new(Column::Token(Arc::new(vec![skin.path.as_str().into()])), Role::None),
        );
        let parent = skin.path.rsplit_once('/').map(|(a, _)| a).unwrap_or("");
        let wanted = if g.location.starts_with('/') {
            g.location.trim_end_matches('/').to_string()
        } else {
            format!("{parent}/{}", g.location.trim_matches('/'))
        };
        let mut path = wanted.clone();
        let mut k = 1;
        while !taken.insert(path.clone()) {
            path = format!("{wanted}_{k}");
            k += 1;
        }
        out.push(Prim {
            place: skin.place.clone(),
            geo: Some(Arc::new(curves.clone())),
            ..Prim::new(path, curves.to_mesh())
        });
    }
    EvalResult::Named(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A grid of `n` by `n` unit quads in XZ, facing up.
    pub(crate) fn grid(n: u32) -> Geo {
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
        let EvalResult::Named(out) = generate(&EvalResult::Named(prims.clone()), None, &g) else {
            panic!()
        };
        let paths: Vec<&str> = out.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(paths, ["/head/scalp", "/head/brows", "/head/hair", "/head/hair_1"]);
        let mut picked = prims;
        picked[1].picked = true;
        let EvalResult::Named(out) = generate(&EvalResult::Named(picked), None, &g) else {
            panic!()
        };
        assert_eq!(out.len(), 3, "only on the picked skin");
    }

    /// Guided: each curve takes the shape of the guides near its root, in its
    /// own root's frame (a guide bent along +X on a flat skin bends the
    /// curves along +X too), as long as the guides times Length; with no
    /// guide near enough, along the normal.
    #[test]
    fn curves_follow_their_guides() {
        let skin = grid(4);
        // One guide at the middle: up 1, then along +X 1.
        let mut guide = Geo::from_points(vec![[2.0, 0.0, 2.0], [2.0, 1.0, 2.0], [3.0, 1.0, 2.0]]);
        guide.topology = Topology::curves(vec![3], xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
        let g = Generate {
            count: 200,
            points: 3,
            length: 1.0,
            guides: 1,
            ..Default::default()
        };
        let gs = Guides::new(&[(guide.clone(), glam::Mat4::IDENTITY)], &skin, glam::Mat4::IDENTITY, 3).unwrap();
        let c = grow_guided(&skin, &g, Some(&gs)).unwrap();
        let pts = c.points();
        for k in 0..c.count(Context::Face) {
            let (root, mid, tip) = (pts[k * 3], pts[k * 3 + 1], pts[k * 3 + 2]);
            assert!((mid[1] - root[1] - 1.0).abs() < 1e-3, "up 1: {root:?} {mid:?}");
            assert!((tip[0] - mid[0] - 1.0).abs() < 1e-3, "then along +X: {mid:?} {tip:?}");
        }
        // Twice as long with Length 2.
        let c = grow_guided(
            &skin,
            &Generate {
                length: 2.0,
                ..g.clone()
            },
            Some(&gs),
        )
        .unwrap();
        assert!((c.points()[2][0] - c.points()[0][0] - 2.0).abs() < 1e-3);
        // Within a radius: those far from the guide grow up along the normal.
        let near = Generate {
            radius: 0.5,
            ..g.clone()
        };
        let c = grow_guided(&skin, &near, Some(&gs)).unwrap();
        let pts = c.points();
        let straight = (0..c.count(Context::Face))
            .filter(|&k| (pts[k * 3 + 2][0] - pts[k * 3][0]).abs() < 1e-5)
            .count();
        assert!(
            straight > c.count(Context::Face) / 2,
            "most far from the guide: straight up"
        );
        // Through generate: the guides on the second input.
        let prims = vec![Prim {
            geo: Some(Arc::new(skin.clone())),
            ..Prim::new("/skin".into(), skin.to_mesh())
        }];
        let guides_in = EvalResult::Named(vec![Prim {
            geo: Some(Arc::new(guide.clone())),
            ..Prim::new("/guides".into(), guide.to_mesh())
        }]);
        let EvalResult::Named(out) = generate(&EvalResult::Named(prims), Some(&guides_in), &g) else {
            panic!()
        };
        let curves = out.last().unwrap().geo.as_ref().unwrap();
        assert!((curves.points()[2][0] - curves.points()[1][0] - 1.0).abs() < 1e-3);
    }

    /// On a left-handed skin (its polygons wound the other way, as from
    /// Alembic) curves still grow out of it, along its normals.
    #[test]
    fn curves_grow_out_of_a_left_handed_skin() {
        let mut skin = Geo::from_polygons(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            vec![4],
            vec![0, 1, 2, 3],
        );
        let up = crate::core::paint::skin_normals(&skin, skin.points())[0];
        if let Topology::Mesh { left_handed, .. } = &mut skin.topology {
            *left_handed = true;
        }
        let flipped = crate::core::paint::skin_normals(&skin, skin.points())[0];
        assert!((up + flipped).length() < 1e-5, "{up} {flipped}");
        let made = skin
            .made_normals(
                crate::core::geo::Context::Point,
                xms_geo::frames::Weighting::Area,
                60.0,
                [0.0, 1.0, 0.0],
            )
            .unwrap();
        let m = glam::Vec3::from(made.column.vec3s().unwrap()[0]);
        assert!((m - flipped).length() < 1e-5, "made {m} flipped {flipped} up {up}");
    }
}
