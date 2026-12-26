//! Clump (`docs/groom.md`): hairs pulled together around spines, the curves
//! wired into its Clump Curves input. Each hair joins the spine whose root
//! is nearest its own (within Radius, with Clump Radius Only; else every
//! hair joins one), and each of its points is pulled towards the spine's
//! point as far along it, by Tightness times the Profile ramp there. Roots
//! stay. Each hair is given its clump's number, `clumpId`.

use std::sync::Arc;

use crate::core::geo::{Attr, Column, Context, Geo, Role, Topology};
use crate::core::groom_fx::{along, each_curve, hash01, keep_lengths, ramp, ramp_at};
use crate::types::{EvalResult, Prim};
use glam::{Mat4, Vec3};
use xms_ice::ramp::Ramp;

type V3 = [f32; 3];

/// Each hair's clump, per curve.
pub const CLUMP_ID: &str = "clumpId";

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
    /// Each clump's tightness varied at random by up to this share.
    pub variance: f32,
    pub seed: u32,
}

impl Default for Clump {
    fn default() -> Self {
        Clump {
            tightness: 0.8,
            profile: ramp(&[(0.0, 0.0), (1.0, 1.0)]),
            radius: 0.1,
            radius_only: false,
            preserve_length: true,
            stray: 0.0,
            variance: 0.2,
            seed: 1,
        }
    }
}

/// Spines: each one's points, in the space they are given in.
pub struct Spines {
    curves: Vec<Vec<V3>>,
    tree: xms_ice::spatial::KdPointTree,
}

impl Spines {
    /// The curves of `prims` (with their world matrices), into the space of
    /// a prim at `world`.
    pub fn new(prims: &[(Geo, Mat4)], world: Mat4) -> Option<Spines> {
        let to = world.inverse();
        let mut curves = vec![];
        for (g, m) in prims {
            let Topology::Curves { counts, .. } = &g.topology else {
                continue;
            };
            let m = to * *m;
            let pts = g.points();
            let mut first = 0usize;
            for &n in counts.iter() {
                let r = first..(first + n as usize).min(pts.len());
                first += n as usize;
                if r.len() >= 2 {
                    curves.push(
                        pts[r]
                            .iter()
                            .map(|p| m.transform_point3(Vec3::from(*p)).to_array())
                            .collect(),
                    );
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
        })
    }

    /// The spine nearest `root`, and how far its root is.
    fn nearest(&self, root: V3, near: &mut Vec<(u32, f32)>) -> Option<(usize, f32)> {
        self.tree.near(root, 1, 0.0, near);
        near.first().map(|&(i, d)| (i as usize, d))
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

/// Clump on a curves geometry, around `spines` (in its space).
pub fn clump(geo: &Geo, spines: &Spines, c: &Clump) -> Geo {
    let along_spines: Vec<Vec<f32>> = spines.curves.iter().map(|s| along(s).0).collect();
    let mut ids = vec![-1; geo.count(Context::Face)];
    let mut near = Vec::with_capacity(1);
    let mut out = each_curve(geo, |pts, _, curve, id| {
        let Some((s, d)) = spines.nearest(pts[0], &mut near) else {
            return;
        };
        if c.radius_only && d > c.radius {
            return;
        }
        ids[curve] = s as i32;
        if hash01(id, c.seed ^ 0x57) < c.stray {
            return;
        }
        let tight = c.tightness * (1.0 - c.variance * hash01(s as u32, c.seed ^ 0xC1));
        let lens: Vec<f32> = pts
            .windows(2)
            .map(|w| Vec3::from(w[1]).distance(Vec3::from(w[0])))
            .collect();
        let (t, _) = along(pts);
        let w = ramp_at(&c.profile, &t);
        let (spine, st) = (&spines.curves[s], &along_spines[s]);
        for (k, p) in pts.iter_mut().enumerate().skip(1) {
            let goal = at_length(spine, st, t[k]);
            let a = (tight * w[k]).clamp(0.0, 1.0);
            for i in 0..3 {
                p[i] += (goal[i] - p[i]) * a;
            }
        }
        if c.preserve_length {
            keep_lengths(pts, &lens);
        }
    });
    out.set(
        Context::Face,
        CLUMP_ID,
        Attr::new(Column::Int(Arc::new(ids)), Role::None),
    );
    out
}

/// The scene with its curves clumped around the curves of `spines` (the
/// picked ones when its Prims Location picks some). No spines: as it came.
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
    if spine_prims.is_empty() {
        return input.clone();
    }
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
                let Some(spines) = Spines::new(&spine_prims, world) else {
                    return p.clone();
                };
                let out = clump(&geo, &spines, c);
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
}
