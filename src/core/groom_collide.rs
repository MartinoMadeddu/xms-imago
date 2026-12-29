//! Collide: hair kept out of its skin, as Houdini's push by VDB. A grid of
//! signed distances to the skin (negative inside, positive outside) is made
//! once per skin and kept; each hair point closer than Offset (or inside)
//! is pushed out along the way away from the skin, the rest of the hair
//! following by Follow, so it bends over the skin rather than kinking; then
//! the hair is brought back to its length. See `docs/groom.md`.

use std::sync::{Arc, Mutex};

use glam::{Mat4, Vec3};

use crate::core::geo::Geo;

type V3 = [f32; 3];
use crate::types::Prim;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Collide {
    /// How far off the skin hair must stay.
    pub offset: f32,
    /// How much of a point's push the rest of the hair takes on, from 0 (only
    /// that point moves) to 1 (all beyond it moves with it).
    pub follow: f32,
    /// The distance grid's cells along the skin's longest side.
    pub resolution: u32,
    /// Each hair brought back to its length after.
    pub preserve_length: bool,
    /// The Masking tab: each curve's push times the mask at its root.
    pub mask: crate::core::groom_mask::Mask,
}

impl Default for Collide {
    fn default() -> Self {
        Collide {
            offset: 0.01,
            follow: 0.8,
            resolution: 64,
            preserve_length: true,
            mask: Default::default(),
        }
    }
}

/// Signed distances to a skin on a grid, in the skin's space.
pub struct Sdf {
    min: Vec3,
    cell: f32,
    dims: [usize; 3],
    d: Vec<f32>,
}

impl Sdf {
    /// The grid for `skin`, `res` cells along its longest side, reaching
    /// `pad` beyond it.
    pub fn build(skin: &Geo, res: u32, pad: f32) -> Option<Sdf> {
        use rayon::prelude::*;
        let points = skin.points();
        if points.is_empty() {
            return None;
        }
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in points {
            lo = lo.min(Vec3::from(*p));
            hi = hi.max(Vec3::from(*p));
        }
        let size = (hi - lo).max_element().max(1e-6);
        let pad = pad.max(size * 0.05);
        let (lo, hi) = (lo - Vec3::splat(pad), hi + Vec3::splat(pad));
        let cell = (hi - lo).max_element() / res.clamp(8, 512) as f32;
        let dims = ((hi - lo) / cell).ceil().as_uvec3() + glam::UVec3::ONE;
        let dims = [dims.x as usize, dims.y as usize, dims.z as usize];
        let centres: Vec<V3> = (0..dims[0] * dims[1] * dims[2])
            .map(|i| {
                let (x, y, z) = (i % dims[0], (i / dims[0]) % dims[1], i / (dims[0] * dims[1]));
                (lo + Vec3::new(x as f32, y as f32, z as f32) * cell).to_array()
            })
            .collect();
        let normals = crate::core::paint::skin_normals(skin, points);
        let normals: Vec<V3> = normals.iter().map(|n| n.to_array()).collect();
        let places = xms_ice::closest_places(skin, &centres);
        let d = centres
            .par_iter()
            .zip(places.par_iter())
            .map(|(c, place)| {
                let Some((f, uv)) = place else {
                    return f32::MAX;
                };
                let q = xms_geo::roots::position(skin, points, *f, *uv).unwrap_or(*c);
                let n = xms_geo::roots::position(skin, &normals, *f, *uv).unwrap_or([0.0, 1.0, 0.0]);
                let o = Vec3::from(*c) - Vec3::from(q);
                let s = if o.dot(Vec3::from(n)) < 0.0 { -1.0 } else { 1.0 };
                s * o.length()
            })
            .collect();
        Some(Sdf { min: lo, cell, dims, d })
    }

    fn at_cell(&self, x: usize, y: usize, z: usize) -> f32 {
        self.d[x + self.dims[0] * (y + self.dims[1] * z)]
    }

    /// The distance at `p`, blended between cells; far outside the grid, a
    /// long way.
    pub fn at(&self, p: Vec3) -> f32 {
        let g = (p - self.min) / self.cell;
        let max = Vec3::new(
            self.dims[0] as f32 - 1.001,
            self.dims[1] as f32 - 1.001,
            self.dims[2] as f32 - 1.001,
        );
        if g.min_element() < 0.0 || g.x > max.x || g.y > max.y || g.z > max.z {
            return f32::MAX;
        }
        let i = g.floor();
        let t = g - i;
        let (x, y, z) = (i.x as usize, i.y as usize, i.z as usize);
        let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let c = |dx, dy, dz| self.at_cell(x + dx, y + dy, z + dz);
        l(
            l(l(c(0, 0, 0), c(1, 0, 0), t.x), l(c(0, 1, 0), c(1, 1, 0), t.x), t.y),
            l(l(c(0, 0, 1), c(1, 0, 1), t.x), l(c(0, 1, 1), c(1, 1, 1), t.x), t.y),
            t.z,
        )
    }

    /// The way away from the skin at `p`: the distance's gradient.
    pub fn away(&self, p: Vec3) -> Vec3 {
        let h = self.cell * 0.5;
        let d = |o: Vec3| self.at(p + o);
        Vec3::new(
            d(Vec3::X * h) - d(-Vec3::X * h),
            d(Vec3::Y * h) - d(-Vec3::Y * h),
            d(Vec3::Z * h) - d(-Vec3::Z * h),
        )
        .normalize_or_zero()
    }
}

/// The last grid made, and what it was made from: kept, as the skin seldom
/// changes while the hair does.
static KEPT: Mutex<Option<(u64, Arc<Sdf>)>> = Mutex::new(None);

fn sdf_for(skin: &Prim, geo: &Geo, res: u32, pad: f32) -> Option<Arc<Sdf>> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    skin.path.hash(&mut h);
    skin.geo.as_ref().map(|g| Arc::as_ptr(g) as usize).hash(&mut h);
    let pts = geo.points();
    pts.len().hash(&mut h);
    for q in pts.first().iter().chain(pts.last().iter()) {
        for v in q.iter() {
            v.to_bits().hash(&mut h);
        }
    }
    (res, pad.to_bits()).hash(&mut h);
    let key = h.finish();
    if let Some((k, s)) = KEPT.lock().ok()?.as_ref() {
        if *k == key {
            return Some(s.clone());
        }
    }
    let s = Arc::new(Sdf::build(geo, res, pad)?);
    if let Ok(mut kept) = KEPT.lock() {
        *kept = Some((key, s.clone()));
    }
    Some(s)
}

/// One curve (in the skin's space) kept `offset` off the skin, each push
/// times `amount`, the rest following by `follow`.
pub fn collide(pts: &mut [Vec3], sdf: &Sdf, offset: f32, follow: f32, amount: f32) {
    let mut carry = Vec3::ZERO;
    for p in pts.iter_mut().skip(1) {
        *p += carry;
        let d = sdf.at(*p);
        if d < offset {
            let push = sdf.away(*p) * (offset - d) * amount;
            *p += push;
            carry += push;
        }
        carry *= follow.clamp(0.0, 1.0);
    }
}

/// Collide on the curves of `geo` (prim `prim` among `prims`): their skin
/// found as Clump finds it.
pub fn collide_curves(geo: &Geo, prim: &Prim, prims: &[Prim], c: &Collide) -> Geo {
    let Some(skin) = crate::core::groom::skin_of(prim, geo, prims) else {
        return geo.clone();
    };
    let skin_geo = crate::core::paint::geo_of(skin);
    let Some(sdf) = sdf_for(skin, &skin_geo, c.resolution, c.offset * 4.0) else {
        return geo.clone();
    };
    let at = |p: &Prim| p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
    let to_skin = at(skin).inverse() * at(prim);
    let back = to_skin.inverse();
    let mask = crate::core::groom_mask::values(&c.mask, geo, prim, prims);
    let starts = crate::core::groom_fx::curve_starts(geo);
    crate::core::groom_fx::each_curve(geo, |pts, _, k, _| {
        let amount = mask
            .as_ref()
            .map_or(1.0, |m| starts.get(k).and_then(|s| m.get(*s)).copied().unwrap_or(1.0));
        if amount <= 0.0 {
            return;
        }
        let was = crate::core::groom_fx::along(pts).1;
        let mut local: Vec<Vec3> = pts.iter().map(|p| to_skin.transform_point3(Vec3::from(*p))).collect();
        collide(&mut local, &sdf, c.offset, c.follow, amount);
        for (p, q) in pts.iter_mut().zip(&local) {
            *p = back.transform_point3(*q).to_array();
        }
        if c.preserve_length {
            let now = crate::core::groom_fx::along(pts).1;
            if now > 1e-9 {
                crate::core::groom_fx::lengthen(pts, was / now, crate::core::groom_fx::LengthMode::TrimExtend);
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A curve lying flat in a grid skin, and one dipping under it, come
    /// out to the offset; the root stays.
    #[test]
    fn hair_comes_out_of_the_skin() {
        let skin = crate::core::groom::tests::grid(8);
        let sdf = Sdf::build(&skin, 64, 0.2).unwrap();
        let root = Vec3::new(2.0, 0.0, 2.0);
        let mut pts: Vec<Vec3> = (0..6).map(|k| root + Vec3::new(k as f32 * 0.1, -0.05, 0.0)).collect();
        pts[0] = root;
        collide(&mut pts, &sdf, 0.02, 0.0, 1.0);
        assert_eq!(pts[0], root);
        for p in &pts[1..] {
            assert!(sdf.at(*p) > 0.015, "{p:?} {}", sdf.at(*p));
        }
    }
}
