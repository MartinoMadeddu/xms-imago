//! Clump (`docs/groom.md`): hairs pulled together around spines, the curves
//! wired into its Clump Curves input. Each hair joins the spine whose root
//! is nearest its own (within Radius, with Clump Radius Only; else every
//! hair joins one), and each of its points is pulled towards the spine's
//! point as far along it, by Tightness times the Profile ramp there. Roots
//! stay. Each hair is given its clump's number, `clumpId`.

use std::sync::Arc;

use crate::core::geo::{Attr, Column, Context, Geo, Role, Topology};
use crate::core::groom_fx::{along, each_curve_with, hash01, ramp, ramp_at};
use crate::types::{EvalResult, Prim};
use glam::{Mat4, Vec3};
use xms_ice::ramp::Ramp;

type V3 = [f32; 3];

/// Each hair's clump, per curve.
pub const CLUMP_ID: &str = "clumpId";

/// A clump's colour, the same each time for its number (its spine's, its
/// hairs' `clumpId`): bright, apart from its neighbours'; grey for -1 (no
/// clump). Linear.
pub fn clump_colour(id: i32) -> [f32; 4] {
    if id < 0 {
        return [0.3, 0.3, 0.3, 1.0];
    }
    let h = crate::core::groom_fx::hash01(id as u32, 0xC10A);
    let s = 0.55 + 0.35 * crate::core::groom_fx::hash01(id as u32, 0x5A7);
    let v = 0.75 + 0.25 * crate::core::groom_fx::hash01(id as u32, 0x7A1);
    // HSV to RGB, then to linear.
    let k = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    let srgb = [k(5.0), k(3.0), k(1.0)];
    let lin = srgb.map(|c| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    [lin[0], lin[1], lin[2], 1.0]
}

/// Clump's settings.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Clump {
    /// How far each point goes towards its spine: 0 not at all, 1 onto it.
    pub tightness: f32,
    /// Tightness along each hair, root (0) to tip (1).
    pub profile: Ramp<f32>,
    /// How far from a spine's root a hair's root may be to join it.
    pub radius: f32,
    /// On: hairs further than Radius from every spine are left alone. Off:
    /// every hair joins its nearest spine.
    pub radius_only: bool,
    /// Each segment keeps its length: hairs reach towards the spine as far
    /// as they can, not stretched onto it.
    pub preserve_length: bool,
    /// The share of hairs left out of their clump (strays).
    pub stray: f32,
    /// How much a stray still follows its clump, as a share of the others'
    /// pull (varied per stray, from half of it to all of it).
    pub stray_pull: f32,
    /// Each clump's tightness varied at random by up to this share.
    pub variance: f32,
    pub seed: u32,
    /// The Shape tab: the clumps' own shape.
    pub shape: Shape,
    /// With no curves wired into Clump Curves: how many clumps grow on the
    /// hair's skin.
    pub count: u32,
    /// With none wired in: a float attribute on the skin, 0 to 1, where
    /// clumps grow (empty: evenly).
    pub density: String,
    /// The Masking tab.
    pub mask: crate::core::groom_mask::Mask,
    /// The int attribute each hair's clump number is written to.
    pub id_attribute: String,
    /// Sub-clumps: the clump id attribute of the level above. Each hair
    /// joins only spines in its own clump there, and grown spines give each
    /// of those clumps at least one. Empty: none.
    pub within: String,
    /// Settings read per curve from an attribute (Tightness, Stray Pull).
    #[serde(skip_serializing_if = "crate::core::groom_mask::Maps::is_empty")]
    pub maps: crate::core::groom_mask::Maps,
    /// Show Spines: the Viewer draws the clumps' spines (wired in or grown,
    /// curled) while this operator is selected. Not saved, and changes
    /// nothing it makes.
    #[serde(skip)]
    pub show_spines: bool,
}

/// A clump's shape (Clump's Shape tab): its spine curled, its hairs
/// flattened across it and twisted round it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Shape {
    /// Each spine coiled round its own path: how far from it.
    pub curl_radius: f32,
    /// Its turns per unit of the spine's length.
    pub curl_frequency: f32,
    /// Curl along the spine, root (0) to tip (1), times Curl Radius.
    pub curl_profile: Ramp<f32>,
    /// Each clump flattened along the skin's normal at its root, 0 round to
    /// 1 flat (a ribbon lying on the skin).
    pub flatness: f32,
    /// Flatness along the clump, root to tip.
    pub flat_profile: Ramp<f32>,
    /// The hairs turned round their spine, root to tip, in degrees.
    pub twist: f32,
    /// Each clump's curl and twist varied at random by up to this share.
    pub variance: f32,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            curl_radius: 0.0,
            curl_frequency: 5.0,
            curl_profile: ramp(&[(0.0, 0.0), (0.3, 1.0), (1.0, 1.0)]),
            flatness: 0.0,
            flat_profile: ramp(&[(0.0, 0.0), (1.0, 1.0)]),
            twist: 0.0,
            variance: 0.0,
        }
    }
}

impl Default for Clump {
    fn default() -> Self {
        Clump {
            tightness: 1.0,
            profile: ramp(&[(0.0, 0.0), (1.0, 1.0)]),
            radius: 0.1,
            radius_only: false,
            preserve_length: false,
            stray: 0.0,
            variance: 0.0,
            seed: 1,
            shape: Shape::default(),
            count: 200,
            density: String::new(),
            mask: Default::default(),
            id_attribute: CLUMP_ID.into(),
            maps: Default::default(),
            stray_pull: 0.7,
            within: String::new(),
            show_spines: true,
        }
    }
}

/// Spines: each one's points, in the space they are given in.
pub struct Spines {
    curves: Vec<Vec<V3>>,
    /// The skin's normal at each spine's root (its `rootNormal`, else up).
    normals: Vec<V3>,
    tree: xms_ice::spatial::KdPointTree,
    /// Within: each clump of the level above, its spines (their numbers) and
    /// a tree of their roots.
    groups: std::collections::HashMap<i32, (Vec<usize>, xms_ice::spatial::KdPointTree)>,
}

impl Spines {
    /// The curves of `prims` (with their world matrices), into the space of
    /// a prim at `world`.
    pub fn new(prims: &[(Geo, Mat4)], world: Mat4) -> Option<Spines> {
        let to = world.inverse();
        let mut curves = vec![];
        let mut normals = vec![];
        for (g, m) in prims {
            let Topology::Curves { counts, .. } = &g.topology else {
                continue;
            };
            let m = to * *m;
            let pts = g.points();
            let rn = g
                .attr(Context::Face, xms_geo::roots::ROOT_NORMAL)
                .and_then(|a| a.column.vec3s())
                .map(|v| v.to_vec());
            let mut first = 0usize;
            for (c, &n) in counts.iter().enumerate() {
                let r = first..(first + n as usize).min(pts.len());
                first += n as usize;
                if r.len() >= 2 {
                    curves.push(
                        pts[r]
                            .iter()
                            .map(|p| m.transform_point3(Vec3::from(*p)).to_array())
                            .collect(),
                    );
                    let nn = rn.as_ref().and_then(|v| v.get(c)).copied().unwrap_or([0.0, 1.0, 0.0]);
                    normals.push(m.transform_vector3(Vec3::from(nn)).normalize_or(Vec3::Y).to_array());
                }
            }
        }
        if curves.is_empty() {
            return None;
        }
        let roots: Vec<V3> = curves.iter().map(|c: &Vec<V3>| c[0]).collect();
        Some(Spines {
            tree: xms_ice::spatial::KdPointTree::build(&roots),
            curves,
            normals,
            groups: Default::default(),
        })
    }

    /// Each spine curled (Shape's Curl): coiled round its own path, in its
    /// frames, by Curl Radius times the profile, Curl Frequency turns per
    /// unit of its length.
    pub fn curled(mut self, s: &Shape, seed: u32) -> Spines {
        if s.curl_radius <= 0.0 {
            return self;
        }
        for (i, c) in self.curves.iter_mut().enumerate() {
            let frames = xms_geo::roots::curve_frames(c, self.normals[i]);
            let (t, total) = along(c);
            let w = ramp_at(&s.curl_profile, &t);
            let vary = 1.0 - s.variance * hash01(i as u32, seed ^ 0x2D);
            let phase = hash01(i as u32, seed ^ 0x7E) * std::f32::consts::TAU;
            for (k, p) in c.iter_mut().enumerate().skip(1) {
                let a = t[k] * total * s.curl_frequency * vary * std::f32::consts::TAU + phase;
                let r = s.curl_radius * w[k] * vary;
                let [_, n, b] = frames[k];
                for j in 0..3 {
                    p[j] += (n[j] * a.cos() + b[j] * a.sin()) * r;
                }
            }
        }
        self
    }

    /// The spine nearest `root`, and how far its root is.
    fn nearest(&self, root: V3, near: &mut Vec<(u32, f32)>) -> Option<(usize, f32)> {
        self.tree.near(root, 1, 0.0, near);
        near.first().map(|&(i, d)| (i as usize, d))
    }

    /// The spine nearest `root` in the clump `parent` of the level above,
    /// when grouped (`within`); else the nearest of all.
    fn nearest_in(&self, root: V3, parent: Option<i32>, near: &mut Vec<(u32, f32)>) -> Option<(usize, f32)> {
        match parent.and_then(|p| self.groups.get(&p)) {
            Some((ids, tree)) => {
                tree.near(root, 1, 0.0, near);
                near.first().map(|&(i, d)| (ids[i as usize], d))
            }
            None if parent.is_some() && !self.groups.is_empty() => None,
            None => self.nearest(root, near),
        }
    }

    /// The `k` spines nearest `root` (in the clump `parent` of the level
    /// above, when grouped), nearest first, with how far their roots are.
    fn nearest_k_in(&self, root: V3, parent: Option<i32>, k: usize, near: &mut Vec<(u32, f32)>) -> Vec<(usize, f32)> {
        match parent.and_then(|p| self.groups.get(&p)) {
            Some((ids, tree)) => {
                tree.near(root, k, 0.0, near);
                near.iter().map(|&(i, d)| (ids[i as usize], d)).collect()
            }
            None if parent.is_some() && !self.groups.is_empty() => vec![],
            None => {
                self.tree.near(root, k, 0.0, near);
                near.iter().map(|&(i, d)| (i as usize, d)).collect()
            }
        }
    }

    /// Within: each spine put in the clump of the level above of the hair
    /// rooted nearest its root (`geo`'s curves, their `within` attribute).
    pub fn within(mut self, geo: &Geo, within: &str) -> Spines {
        let (Some(parents), Topology::Curves { counts, .. }) = (
            geo.attr(Context::Face, within).and_then(|a| a.column.ints()),
            &geo.topology,
        ) else {
            return self;
        };
        let pts = geo.points();
        let mut first = 0usize;
        let mut roots = Vec::with_capacity(counts.len());
        for &n in counts.iter() {
            roots.push(pts.get(first).copied().unwrap_or_default());
            first += n as usize;
        }
        if roots.is_empty() {
            return self;
        }
        let tree = xms_ice::spatial::KdPointTree::build(&roots);
        let mut near = Vec::with_capacity(1);
        let mut by: std::collections::HashMap<i32, Vec<usize>> = Default::default();
        for (s, c) in self.curves.iter().enumerate() {
            tree.near(c[0], 1, 0.0, &mut near);
            if let Some(&(i, _)) = near.first() {
                by.entry(parents.get(i as usize).copied().unwrap_or(-1))
                    .or_default()
                    .push(s);
            }
        }
        self.groups = by
            .into_iter()
            .map(|(p, ids)| {
                let r: Vec<V3> = ids.iter().map(|&s| self.curves[s][0]).collect();
                (p, (ids, xms_ice::spatial::KdPointTree::build(&r)))
            })
            .collect();
        self
    }
}

/// A curve's point at `t` (0 to 1) of its length.
fn at_length(pts: &[V3], t: &[f32], at: f32) -> V3 {
    let k = t.partition_point(|&v| v < at).clamp(1, pts.len() - 1);
    let (a, b) = (t[k - 1], t[k]);
    let s = if b > a { (at - a) / (b - a) } else { 0.0 };
    let (p, q) = (pts[k - 1], pts[k]);
    [
        p[0] + (q[0] - p[0]) * s,
        p[1] + (q[1] - p[1]) * s,
        p[2] + (q[2] - p[2]) * s,
    ]
}

/// A spine's frame (tangent, normal, bitangent) at `at` (0 to 1) of its
/// length: the frame of the point at or just past it.
fn frame_at(frames: &[[V3; 3]], t: &[f32], at: f32) -> [Vec3; 3] {
    let k = t.partition_point(|&v| v < at).min(frames.len() - 1);
    let [a, b, c] = frames[k];
    [Vec3::from(a), Vec3::from(b), Vec3::from(c)]
}

/// Where a hair's point `at` of its length goes about spine `s`: on the
/// spine there, plus the hair's root's offset from the spine's root carried
/// along the spine in its frames (so a hair south of the spine stays
/// south), shrunk by `close` (0 none, 1 onto the spine).
fn about_spine(
    spines: &Spines,
    frames: &[Vec<[V3; 3]>],
    along_spines: &[Vec<f32>],
    s: usize,
    root: Vec3,
    at: f32,
    close: f32,
) -> Vec3 {
    let (spine, st) = (&spines.curves[s], &along_spines[s]);
    let [t0, n0, b0] = frame_at(&frames[s], st, 0.0);
    let o = root - Vec3::from(spine[0]);
    let (ot, on, ob) = (o.dot(t0), o.dot(n0), o.dot(b0));
    let [t, n, b] = frame_at(&frames[s], st, at);
    Vec3::from(at_length(spine, st, at)) + (t * ot + n * on + b * ob) * (1.0 - close)
}

/// Clump on a curves geometry, around `spines` (in its space).
pub fn clump(geo: &Geo, spines: &Spines, c: &Clump) -> Geo {
    clump_mapped(geo, spines, c, &None, &None)
}

/// `clump`, each curve's Tightness and Stray Pull times its values in
/// `tightness` and `stray_pull` (their maps).
pub fn clump_mapped(
    geo: &Geo,
    spines: &Spines,
    c: &Clump,
    tightness: &Option<Vec<f32>>,
    stray_pull: &Option<Vec<f32>>,
) -> Geo {
    use crate::core::groom_mask::at;
    let along_spines: Vec<Vec<f32>> = spines.curves.iter().map(|s| along(s).0).collect();
    let count = geo.count(Context::Face);
    let parents: Option<Vec<i32>> = (!c.within.is_empty())
        .then(|| {
            geo.attr(Context::Face, &c.within)
                .and_then(|a| a.column.ints())
                .map(|v| v.to_vec())
        })
        .flatten();
    // Each spine's frames, carried along it from the skin's normal at its
    // root: hairs keep their place about it.
    let frames: Vec<Vec<[V3; 3]>> = spines
        .curves
        .iter()
        .zip(&spines.normals)
        .map(|(c, n)| xms_geo::roots::curve_frames(c, *n))
        .collect();
    // Each curve's clump; none for those it leaves alone.
    let (mut out, got) = each_curve_with(geo, |pts, _, curve, id| -> Option<i32> {
        let mut near = Vec::with_capacity(3);
        let parent = parents.as_ref().map(|p| p.get(curve).copied().unwrap_or(-1));
        let Some((s, d)) = spines.nearest_in(pts[0], parent, &mut near) else {
            return None;
        };
        if c.radius_only && d > c.radius {
            return None;
        }
        let root = Vec3::from(pts[0]);
        let lens: Vec<f32> = pts
            .windows(2)
            .map(|w| Vec3::from(w[1]).distance(Vec3::from(w[0])))
            .collect();
        let (t, _) = along(pts);
        // A stray: not clumped or shaped, but turned the way the clumps
        // around it go (the three nearest spines blended by how near their
        // roots are, each carrying it at its own place), and drawn back along
        // the Profile towards its own clump's spine: Stray Pull how far, at 1
        // its tip almost on the spine's.
        if hash01(id, c.seed ^ 0x57) < c.stray {
            let pull = (c.stray_pull * at(stray_pull, curve)).clamp(0.0, 1.0) * (0.7 + 0.3 * hash01(id, c.seed ^ 0x5A));
            let tight = (c.tightness * at(tightness, curve)).clamp(0.0, 1.0);
            let around = spines.nearest_k_in(pts[0], parent, 3, &mut near);
            let weights: Vec<f32> = around.iter().map(|&(_, d)| 1.0 / (d + 1e-4)).collect();
            let total: f32 = weights.iter().sum();
            let w = ramp_at(&c.profile, &t);
            for (k, p) in pts.iter_mut().enumerate().skip(1) {
                let blended = around.iter().zip(&weights).fold(Vec3::ZERO, |g, (&(j, _), wt)| {
                    g + about_spine(spines, &frames, &along_spines, j, root, t[k], 0.0) * (wt / total)
                });
                let close = 0.9 * w[k].clamp(0.0, 1.0);
                let own = about_spine(spines, &frames, &along_spines, s, root, t[k], close);
                let goal = blended.lerp(own, pull * w[k].clamp(0.0, 1.0));
                *p = Vec3::from(*p).lerp(goal, pull * tight).to_array();
            }
        } else {
            // Clumped: on to the spine's shape at once (Tightness how far),
            // the hair's offset from it closing along the Profile, so it
            // meets the spine where the profile reaches 1 and keeps its side
            // of it until then.
            let tight = (c.tightness * at(tightness, curve) * (1.0 - c.variance * hash01(s as u32, c.seed ^ 0xC1)))
                .clamp(0.0, 1.0);
            let w = ramp_at(&c.profile, &t);
            let (spine, st) = (&spines.curves[s], &along_spines[s]);
            let sh = &c.shape;
            let shaped = sh.flatness > 0.0 || sh.twist != 0.0;
            let flat = if shaped { ramp_at(&sh.flat_profile, &t) } else { vec![] };
            let vary = 1.0 - sh.variance * hash01(s as u32, c.seed ^ 0x2D);
            // The skin's normal at the spine's root: the clump flattens along it.
            let up = Vec3::from(spines.normals[s]);
            for (k, p) in pts.iter_mut().enumerate().skip(1) {
                let close = w[k].clamp(0.0, 1.0);
                let goal = about_spine(spines, &frames, &along_spines, s, root, t[k], close);
                *p = Vec3::from(*p).lerp(goal, tight).to_array();
                if shaped {
                    // The hair's offset from its spine, flattened and twisted in
                    // the plane square to the spine.
                    let g = Vec3::from(at_length(spine, st, t[k]));
                    let tan = (Vec3::from(at_length(spine, st, (t[k] + 0.01).min(1.0)))
                        - Vec3::from(at_length(spine, st, (t[k] - 0.01).max(0.0))))
                    .normalize_or(Vec3::Y);
                    let n = (up - tan * up.dot(tan)).normalize_or(tan.any_orthonormal_vector());
                    let b = tan.cross(n);
                    let o = Vec3::from(*p) - g;
                    let (along_t, mut on, mut ob) = (o.dot(tan), o.dot(n), o.dot(b));
                    on *= 1.0 - (sh.flatness * flat[k]).clamp(0.0, 1.0);
                    let (sn, cs) = (sh.twist * vary * t[k]).to_radians().sin_cos();
                    (on, ob) = (on * cs - ob * sn, on * sn + ob * cs);
                    *p = (g + tan * along_t + n * on + b * ob).to_array();
                }
            }
        }
        // Preserve Length: the clumped curve's own shape, trimmed or
        // extended along it to the hair's length. (Re-laying each segment
        // at its old length, from the root, made the tips crumple where
        // the clump bunches points together.)
        if c.preserve_length {
            let was: f32 = lens.iter().sum();
            let now = along(pts).1;
            if now > 1e-9 {
                crate::core::groom_fx::lengthen(pts, was / now, crate::core::groom_fx::LengthMode::TrimExtend);
            }
        }
        Some(s as i32)
    });
    let mut ids: Vec<i32> = got.into_iter().map(|g| g.unwrap_or(-1)).collect();
    ids.resize(count, -1);
    let name = if c.id_attribute.is_empty() {
        CLUMP_ID
    } else {
        c.id_attribute.as_str()
    };
    out.set(Context::Face, name, Attr::new(Column::Int(Arc::new(ids)), Role::None));
    out
}

/// What Clump grows its spines with when none are wired in: Generate
/// Spines' code, by its own Count, Density and Seed. The same settings make
/// Interactive Groom's Spines (grown) line, so the two always match.
pub fn spine_settings(c: &Clump) -> crate::core::groom::Generate {
    crate::core::groom::Generate {
        count: c.count,
        density: c.density.clone(),
        seed: c.seed ^ 0xC1A5,
        within: c.within.clone(),
        // Only where the hair is (Generate Spines' Reach of 0).
        ..crate::core::groom::spines_preset()
    }
}

/// With no spines wired in: spines grown on the skin the hair `geo` (at
/// `world`) grew on, as Generate Spines grows them (`spine_settings`), so
/// they flow as the hair does. In the hair's space.
pub fn grown(geo: &Geo, world: Mat4, skin: &Prim, c: &Clump) -> Option<Spines> {
    let skin_geo = crate::core::paint::geo_of(skin);
    let skin_world = skin.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
    let s = crate::core::groom::spines(geo, world, &skin_geo, skin_world, &spine_settings(c))?;
    Spines::new(&[(s, skin_world)], world)
}

/// The spines Clump clumps around, in the world: per curves prim it acts on,
/// the wired ones or those grown on its skin, curled as its Shape has them.
pub fn shown_spines(input: &EvalResult, spines: Option<&EvalResult>, c: &Clump) -> Vec<(i32, Vec<V3>)> {
    let spine_prims: Vec<(Geo, Mat4)> = match spines {
        Some(EvalResult::Named(ps)) => ps
            .iter()
            .map(|q| {
                let m = q.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
                (crate::core::paint::geo_of(q), m)
            })
            .filter(|(g, _)| matches!(g.topology, Topology::Curves { .. }))
            .collect(),
        _ => vec![],
    };
    let EvalResult::Named(prims) = input else {
        return vec![];
    };
    let any_picked = prims.iter().any(|p| p.picked);
    let mut out = vec![];
    for p in prims.iter().filter(|p| !any_picked || p.picked) {
        let geo = crate::core::paint::geo_of(p);
        if !matches!(geo.topology, Topology::Curves { .. }) {
            continue;
        }
        let world = p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
        let spines = if spine_prims.is_empty() {
            crate::core::groom::skin_of(p, &geo, prims).and_then(|skin| grown(&geo, world, skin, c))
        } else {
            Spines::new(&spine_prims, world)
        };
        if let Some(s) = spines.map(|s| s.curled(&c.shape, c.seed)) {
            out.extend(s.curves.into_iter().enumerate().map(|(i, cv)| {
                (
                    i as i32,
                    cv.iter()
                        .map(|q| world.transform_point3(Vec3::from(*q)).to_array())
                        .collect(),
                )
            }));
        }
        // Wired spines are the same for every prim: once is enough.
        if !spine_prims.is_empty() {
            break;
        }
    }
    out
}

/// The scene with its curves clumped around the curves of `spines` (the
/// picked ones when its Prims Location picks some). No spines wired in:
/// around spines grown on the hair's skin (`grown`).
pub fn apply(input: &EvalResult, spines: Option<&EvalResult>, c: &Clump) -> EvalResult {
    let spine_prims: Vec<(Geo, Mat4)> = match spines {
        Some(EvalResult::Named(ps)) => ps
            .iter()
            .map(|q| {
                let m = q.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
                (crate::core::paint::geo_of(q), m)
            })
            .filter(|(g, _)| matches!(g.topology, Topology::Curves { .. }))
            .collect(),
        _ => vec![],
    };
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    let any_picked = prims.iter().any(|p| p.picked);
    EvalResult::Named(
        prims
            .iter()
            .map(|p| {
                if any_picked && !p.picked {
                    return p.clone();
                }
                let geo = crate::core::paint::geo_of(p);
                if !matches!(geo.topology, Topology::Curves { .. }) {
                    return p.clone();
                }
                let world = p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
                let spines = if spine_prims.is_empty() {
                    crate::core::groom::skin_of(p, &geo, prims).and_then(|skin| grown(&geo, world, skin, c))
                } else {
                    Spines::new(&spine_prims, world)
                };
                let Some(spines) = spines else {
                    return p.clone();
                };
                let spines = spines.curled(&c.shape, c.seed);
                let spines = if c.within.is_empty() {
                    spines
                } else {
                    spines.within(&geo, &c.within)
                };
                let tightness = c.maps.curves("tightness", &geo, p, prims);
                let stray_pull = c.maps.curves("stray_pull", &geo, p, prims);
                let out = crate::core::groom_mask::masked(&geo, p, prims, &c.mask, c.preserve_length, |g| {
                    clump_mapped(g, &spines, c, &tightness, &stray_pull)
                });
                use crate::core::geo_mesh::GeoMesh;
                Prim {
                    mesh: Arc::new(out.to_mesh()),
                    geo: Some(Arc::new(out)),
                    ..p.clone()
                }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Upright curves 2 long of 11 points, rooted at `xs` along X.
    fn curves(xs: &[f32]) -> Geo {
        let mut p = vec![];
        for &x in xs {
            for k in 0..11 {
                p.push([x, k as f32 * 0.2, 0.0]);
            }
        }
        let mut g = Geo::from_points(p);
        g.topology = Topology::curves(
            vec![11; xs.len()],
            xms_geo::CurveBasis::Linear,
            xms_geo::CurveWrap::Nonperiodic,
        );
        g
    }

    /// Hairs either side of a spine meet it at the tip (Tightness 1, no
    /// Preserve Length), keep their roots, and are given its clumpId; with
    /// Clump Radius Only, a hair beyond Radius is left alone.
    #[test]
    fn hairs_meet_their_spine() {
        let hair = curves(&[-0.05, 0.05, 1.0]);
        let spines = Spines::new(&[(curves(&[0.0]), Mat4::IDENTITY)], Mat4::IDENTITY).unwrap();
        let c = Clump {
            tightness: 1.0,
            variance: 0.0,
            preserve_length: false,
            ..Default::default()
        };
        let out = clump(&hair, &spines, &c);
        let p = out.points();
        assert_eq!(p[0], [-0.05, 0.0, 0.0], "the root stays");
        assert!(
            p[10][0].abs() < 1e-5 && p[21][0].abs() < 1e-5,
            "{:?} {:?}",
            p[10],
            p[21]
        );
        assert!(p[32][0].abs() < 1e-5, "far, but every hair joins");
        assert_eq!(
            out.attr(Context::Face, CLUMP_ID).unwrap().column.ints().unwrap(),
            &[0, 0, 0]
        );
        let only = clump(&hair, &spines, &Clump { radius_only: true, ..c });
        assert_eq!(only.points()[32], [1.0, 2.0, 0.0], "beyond Radius: alone");
        assert_eq!(
            only.attr(Context::Face, CLUMP_ID).unwrap().column.ints().unwrap(),
            &[0, 0, -1]
        );
    }

    /// Flatness 1 lays each clump flat along the skin's normal: a hair off
    /// the spine along the normal comes onto it; one beside it stays beside
    /// it. Curl moves the spine's tip round, its root kept.
    #[test]
    fn flatness_and_curl() {
        // Lying along X on a skin facing +Z.
        let lying = |o: V3| -> Vec<V3> { (0..11).map(|k| [k as f32 * 0.2 + o[0], o[1], o[2]]).collect() };
        let mut g = Geo::from_points([lying([0.0, 0.0, 0.1]), lying([0.0, 0.1, 0.0])].concat());
        g.topology = Topology::curves(
            vec![11, 11],
            xms_geo::CurveBasis::Linear,
            xms_geo::CurveWrap::Nonperiodic,
        );
        let mut spine = Geo::from_points(lying([0.0; 3]));
        spine.topology = Topology::curves(vec![11], xms_geo::CurveBasis::Linear, xms_geo::CurveWrap::Nonperiodic);
        spine.set(
            Context::Face,
            xms_geo::roots::ROOT_NORMAL,
            Attr::new(Column::Vec3(Arc::new(vec![[0.0, 0.0, 1.0]])), Role::None),
        );
        let spines = Spines::new(&[(spine.clone(), Mat4::IDENTITY)], Mat4::IDENTITY).unwrap();
        let c = Clump {
            tightness: 0.0,
            variance: 0.0,
            preserve_length: false,
            shape: Shape {
                flatness: 1.0,
                flat_profile: ramp(&[(0.0, 1.0)]),
                ..Default::default()
            },
            ..Default::default()
        };
        let out = clump(&g, &spines, &c);
        let p = out.points();
        assert!(p[10][2].abs() < 1e-4, "along the normal: flat {:?}", p[10]);
        assert!((p[21][1] - 0.1).abs() < 1e-4, "beside: kept {:?}", p[21]);
        let curled = Spines::new(&[(spine, Mat4::IDENTITY)], Mat4::IDENTITY).unwrap().curled(
            &Shape {
                curl_radius: 0.1,
                ..Default::default()
            },
            1,
        );
        assert_eq!(curled.curves[0][0], [0.0; 3]);
        let tip = Vec3::from(curled.curves[0][10]);
        assert!((tip - Vec3::new(2.0, 0.0, 0.0)).length() > 0.05, "{tip}");
    }

    /// With no spines wired in, clumps grow on the hair's skin (named by
    /// Generate Curves' groomSkin): every hair joins one, and the tips come
    /// together into fewer places than there are hairs.
    #[test]
    fn clumps_grow_on_the_skin() {
        let skin = crate::core::groom::tests::grid(4);
        let scene = EvalResult::Named(vec![Prim {
            geo: Some(Arc::new(skin.clone())),
            ..Prim::new("/a/skin".into(), {
                use crate::core::geo_mesh::GeoMesh;
                skin.to_mesh()
            })
        }]);
        let g = crate::core::groom::Generate {
            count: 400,
            length: 1.0,
            points: 4,
            ..Default::default()
        };
        let grown_scene = crate::core::groom::generate(&scene, None, &g);
        let c = Clump {
            count: 10,
            tightness: 1.0,
            preserve_length: false,
            variance: 0.0,
            ..Default::default()
        };
        let EvalResult::Named(out) = apply(&grown_scene, None, &c) else {
            panic!()
        };
        let hair = crate::core::paint::geo_of(&out[1]);
        let ids = hair
            .attr(Context::Face, CLUMP_ID)
            .unwrap()
            .column
            .ints()
            .unwrap()
            .to_vec();
        assert!(ids.iter().all(|&i| i >= 0), "every hair joins");
        let clumps: std::collections::BTreeSet<i32> = ids.iter().copied().collect();
        assert!(clumps.len() > 3 && clumps.len() <= 12, "{}", clumps.len());
        // Hairs of one clump meet at its tip.
        let tip = |k: usize| Vec3::from(hair.points()[k * 4 + 3]);
        let first = ids[0];
        let same: Vec<usize> = (0..ids.len()).filter(|&k| ids[k] == first).collect();
        assert!(same.len() > 1);
        assert!(tip(same[0]).distance(tip(same[1])) < 1e-4);
    }

    /// Show Spines shows the wired spines once, in the world; with none
    /// wired, those grown on the skin, as many as Count about.
    #[test]
    fn spines_shown() {
        use crate::core::geo_mesh::GeoMesh;
        let hair = curves(&[0.0, 0.5]);
        let scene = EvalResult::Named(vec![Prim {
            geo: Some(Arc::new(hair.clone())),
            ..Prim::new("/a/hair".into(), hair.to_mesh())
        }]);
        let spine = curves(&[0.25]);
        let wired = EvalResult::Named(vec![Prim {
            geo: Some(Arc::new(spine.clone())),
            ..Prim::new("/a/spines".into(), spine.to_mesh())
        }]);
        let shown = shown_spines(&scene, Some(&wired), &Clump::default());
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].1[0], [0.25, 0.0, 0.0]);
        assert_eq!(shown[0].0, 0);
        assert_ne!(clump_colour(0), clump_colour(1));
        assert_eq!(clump_colour(3), clump_colour(3));
    }

    /// Clump growing its own spines and Clump fed by Generate Spines with
    /// the same Count, Density and Seed make the same hair.
    #[test]
    fn grown_spines_match_generate_spines() {
        use crate::core::geo_mesh::GeoMesh;
        let skin = crate::core::groom::tests::grid(4);
        let g = crate::core::groom::Generate {
            count: 300,
            points: 6,
            ..Default::default()
        };
        let hair = crate::core::groom::grow_guided(&skin, &g, None).unwrap();
        let scene = EvalResult::Named(vec![
            Prim {
                geo: Some(Arc::new(skin.clone())),
                ..Prim::new("/a/skin".into(), skin.to_mesh())
            },
            Prim {
                geo: Some(Arc::new(hair.clone())),
                ..Prim::new("/a/hair".into(), hair.to_mesh())
            },
        ]);
        let c = Clump {
            count: 12,
            tightness: 0.8,
            ..Clump::default()
        };
        let alone = apply(&scene, None, &c);
        let spines = crate::core::groom::generate_spines(&scene, &spine_settings(&c));
        let fed = apply(&scene, Some(&spines), &c);
        let pts = |r: &EvalResult| match r {
            EvalResult::Named(ps) => ps
                .iter()
                .find(|p| p.path == "/a/hair")
                .unwrap()
                .geo
                .as_ref()
                .unwrap()
                .points()
                .to_vec(),
            _ => panic!(),
        };
        let (a, b) = (pts(&alone), pts(&fed));
        assert_eq!(a.len(), b.len());
        for (p, q) in a.iter().zip(&b) {
            for k in 0..3 {
                assert!((p[k] - q[k]).abs() < 1e-4, "{p:?} {q:?}");
            }
        }
    }

    /// Within: a hair joins only spines in its own clump of the level
    /// above; with none there, it is left alone.
    #[test]
    fn sub_clumps_stay_within() {
        let mut hair = curves(&[0.0, 0.1, 0.2, 1.0, 1.1, 1.2]);
        hair.set(
            Context::Face,
            "clumpId",
            Attr::new(Column::Int(Arc::new(vec![0, 0, 0, 1, 1, 1])), Role::None),
        );
        // Both spines rooted nearest hairs of clump 0.
        let spines = Spines::new(&[(curves(&[0.15, 0.55]), Mat4::IDENTITY)], Mat4::IDENTITY).unwrap();
        let free = Clump {
            id_attribute: "clumpId2".into(),
            ..Clump::default()
        };
        let ids = |g: &Geo| {
            g.attr(Context::Face, "clumpId2")
                .unwrap()
                .column
                .ints()
                .unwrap()
                .to_vec()
        };
        assert_eq!(ids(&clump(&hair, &spines, &free))[3], 1, "free: the nearest spine");
        let held = Clump {
            within: "clumpId".into(),
            ..free
        };
        let spines = spines.within(&hair, "clumpId");
        let got = ids(&clump(&hair, &spines, &held));
        assert_eq!(got[3], -1, "within: no spine of clump 1");
        assert_eq!(got[2], 0);
    }
}
