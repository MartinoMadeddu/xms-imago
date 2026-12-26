//! Paint (docs/paint.md): values painted on prims' points in the Viewer, kept
//! by the Paint operator and put on its output as point attributes, which ICE
//! and the renderers read as any other (USD `vertex` primvars).
//!
//! The operator keeps the values, not the strokes that made them: per prim it
//! painted, its points' positions at rest (in the prim's own space) and, per
//! channel, a value per point. A float channel (density, weights) paints
//! values from 0 to 1; an ID channel (biomes, variants) paints whole numbers,
//! never blended or smoothed. When the prim comes in with other points (it was
//! remodelled), the values are carried to the new points from the nearest
//! point at rest.
//!
//! The values live in memory, shared (`Arc`) with the undo history; the graph
//! file holds only a name and a hash of them. On save they are written beside
//! the graph, to `paint/<stem>.<hash>.mcol`: named by their content, so the
//! same paint is the same file and a file being read is never written over.
//!
//! The brush (`dab`) works on the points' positions in the world: the points
//! within its radius, weighted by a smooth falloff, optionally only where the
//! surface is no steeper than an angle, optionally mirrored across X in the
//! prim's own space.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glam::{Mat4, Vec3};
use xms_geo::mesh_colors::{Layout, MeshColors};

use crate::core::geo::{Attr, Column, Context, Geo, Role, Topology};
use crate::core::geo_mesh::GeoMesh;
use crate::types::{EvalResult, Prim};

/// How finely the values are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    /// A value per point.
    #[default]
    Points,
    /// Mesh Colors (`xms_geo::mesh_colors`): a grid of samples per polygon,
    /// its level from the polygon's size and the density. On prims with no
    /// polygons, a value per point.
    MeshColors,
}

/// How finely Paint Attribute keeps its values.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Resolution {
    #[serde(default)]
    pub mode: Mode,
    /// Mesh Colors: samples per unit length, in the world.
    pub density: f32,
    /// Mesh Colors: the finest level a polygon is given (`2^level` segments
    /// along each edge).
    pub max_level: u8,
}

impl Default for Resolution {
    fn default() -> Self {
        Resolution {
            mode: Mode::Points,
            density: 10.0,
            max_level: 5,
        }
    }
}

/// The finest Max Level offered: 256 segments along each edge.
pub const MAX_LEVEL: u8 = 8;

/// Each polygon's level for `res`, from its corners in the world.
pub fn levels(geo: &Geo, to_world: Mat4, res: &Resolution) -> Vec<u8> {
    let Topology::Mesh { counts, indices, .. } = &geo.topology else {
        return vec![];
    };
    let world: Vec<[f32; 3]> = geo
        .points()
        .iter()
        .map(|p| to_world.transform_point3(Vec3::from(*p)).to_array())
        .collect();
    let mut first = 0usize;
    let mut corners = vec![];
    counts
        .iter()
        .map(|&n| {
            corners.clear();
            corners.extend(
                indices[first..first + n as usize]
                    .iter()
                    .map(|&i| world.get(i as usize).copied().unwrap_or_default()),
            );
            first += n as usize;
            xms_geo::mesh_colors::level_for(&corners, res.density, res.max_level.min(MAX_LEVEL))
        })
        .collect()
}

/// What a channel holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ChannelKind {
    /// 0 to 1, blended and smoothed: density, weights, length.
    #[default]
    Float,
    /// Whole numbers: regions, biomes, variants. Painted whole, never blended.
    Id,
}

/// A channel: the point attribute it puts on the prims.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Channel {
    pub name: String,
    #[serde(default)]
    pub kind: ChannelKind,
    /// Where nothing was painted.
    #[serde(default)]
    pub default: f32,
    /// An ID channel's names, by ID from 1 (`grass`, `fern`, `rock`): shown
    /// in the Parameters and the Viewer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// An ID channel's companion weight: each stroke on it also paints the
    /// float channel `<name>_weight` (raised where an ID is painted, lowered
    /// where it is erased), for ICE to place by.
    #[serde(default)]
    pub weight: bool,
}

impl Channel {
    pub fn float(name: &str) -> Channel {
        Channel {
            name: name.into(),
            kind: ChannelKind::Float,
            default: 0.0,
            labels: vec![],
            weight: false,
        }
    }

    pub fn id(name: &str, labels: &[&str]) -> Channel {
        Channel {
            name: name.into(),
            kind: ChannelKind::Id,
            default: 0.0,
            labels: labels.iter().map(|s| s.to_string()).collect(),
            weight: true,
        }
    }

    /// The name of an ID channel's companion weight.
    pub fn weight_name(&self) -> String {
        format!("{}_weight", self.name)
    }
}

/// The brush that paints an ID channel's companion weight: an ID painted
/// raises it, erased lowers it, flooded fills it; Smooth leaves it.
pub fn weight_brush(b: &Brush) -> Option<Brush> {
    let op = match b.op {
        Op::Add | Op::Set | Op::Random => Op::Add,
        Op::Erase | Op::Subtract => Op::Subtract,
        Op::Flood => Op::Flood,
        Op::Smooth => return None,
    };
    Some(Brush { op, value: 1.0, ..*b })
}

/// What was painted on one prim.
#[derive(Clone, Debug, PartialEq)]
pub struct PrimPaint {
    /// Its points at rest, in its own space, when it was painted.
    pub rest: Arc<Vec<[f32; 3]>>,
    /// A hash of its topology (the polygons' counts and corners), to tell
    /// when it comes in remodelled.
    pub topology: u64,
    /// Per channel (by name), a value per point.
    pub values: BTreeMap<String, Arc<Vec<f32>>>,
    /// Painted as Mesh Colors: its polygons' levels then, and per channel a
    /// value per sample (its first, the points', are `values` too).
    pub levels: Option<Arc<Vec<u8>>>,
    pub samples: BTreeMap<String, Arc<Vec<f32>>>,
    /// Painted as Mesh Colors: its polygons then (counts, then corners), so
    /// the samples can be read on another mesh where it comes in remodelled.
    pub polygons: Option<(Arc<Vec<u32>>, Arc<Vec<u32>>)>,
}

/// The values a Paint operator keeps. Saved as `stem` and `hash` only; the
/// values go to their own file (`file_name`).
#[derive(Clone, Debug, Default)]
pub struct PaintData {
    /// The start of its file's name, set when the operator was made: renaming
    /// the operator keeps its file.
    pub stem: String,
    /// A hash of every value: what names the file, and what the undo history
    /// sees change.
    pub hash: u64,
    pub prims: BTreeMap<String, PrimPaint>,
    /// Read from its file: false when the file named was missing.
    pub missing: bool,
}

impl PartialEq for PaintData {
    fn eq(&self, other: &Self) -> bool {
        self.stem == other.stem && self.hash == other.hash
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    stem: String,
    #[serde(default)]
    hash: String,
}

impl serde::Serialize for PaintData {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Saved {
            stem: self.stem.clone(),
            hash: format!("{:016x}", self.hash),
        }
        .serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for PaintData {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = Saved::deserialize(d)?;
        Ok(PaintData {
            stem: s.stem,
            hash: u64::from_str_radix(&s.hash, 16).unwrap_or(0),
            prims: BTreeMap::new(),
            missing: false,
        })
    }
}

impl PaintData {
    pub fn new(stem: &str) -> PaintData {
        PaintData {
            stem: stem.to_string(),
            ..Default::default()
        }
    }

    /// Its file, relative to the graph's folder. None while nothing is painted.
    pub fn file_name(&self) -> Option<String> {
        (!self.prims.is_empty()).then(|| format!("paint/{}.{:016x}.mcol", self.stem, self.hash))
    }

    /// The hash made again from the values: after every change.
    pub fn rehash(&mut self) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (path, p) in &self.prims {
            path.hash(&mut h);
            p.topology.hash(&mut h);
            p.rest.len().hash(&mut h);
            p.levels.hash(&mut h);
            p.polygons.hash(&mut h);
            for (name, v) in p.values.iter().chain(&p.samples) {
                name.hash(&mut h);
                // The bits of each value, as bytes: fast for millions.
                let bytes: &[u8] =
                    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(&v[..])) };
                bytes.hash(&mut h);
            }
        }
        self.hash = h.finish();
    }

    /// The values of `channel` on `path`, made (at the channel's default) for
    /// a prim of `geo`'s points if it was never painted, or carried to its
    /// points if it was painted with others.
    pub fn values_mut(&mut self, path: &str, geo: &Geo, channel: &Channel) -> &mut Vec<f32> {
        let points = geo.points();
        let topology = topology_hash(geo);
        let entry = self.prims.entry(path.to_string()).or_insert_with(|| PrimPaint {
            rest: Arc::new(points.to_vec()),
            topology,
            values: BTreeMap::new(),
            levels: None,
            samples: BTreeMap::new(),
            polygons: None,
        });
        if entry.topology != topology || entry.rest.len() != points.len() {
            let carried = carry(entry, points, topology);
            *entry = carried;
        }
        let n = points.len();
        let v = entry
            .values
            .entry(channel.name.clone())
            .or_insert_with(|| Arc::new(vec![channel.default; n]));
        Arc::make_mut(v)
    }
}

impl PrimPaint {
    /// Channel `name`'s values at `geo`'s points: as painted, or carried to
    /// its points when it came in with others (each the nearest point's at
    /// rest), as Paint Attribute puts them out.
    pub fn values_on(&self, geo: &Geo, name: &str) -> Option<Arc<Vec<f32>>> {
        let n = geo.point_count();
        if self.topology == topology_hash(geo) && self.rest.len() == n {
            return self.values.get(name).cloned();
        }
        let carried = carry(self, geo.points(), topology_hash(geo));
        carried.values.get(name).cloned()
    }
}

impl PaintData {
    /// Keeps `values`, a value per sample of `layout`, as channel `channel` on
    /// `path` painted as Mesh Colors; its points' values (the first samples)
    /// as its values per point too.
    pub fn set_samples(&mut self, path: &str, geo: &Geo, channel: &Channel, layout: &Layout, values: Arc<Vec<f32>>) {
        let n = geo.point_count();
        *self.values_mut(path, geo, channel) = values[..n.min(values.len())].to_vec();
        let Some(p) = self.prims.get_mut(path) else { return };
        let levels = layout.levels();
        if p.levels.as_deref().map(|l| &l[..]) != Some(levels) {
            // Other channels painted at other levels are left to be resampled
            // when read.
            p.levels = Some(Arc::new(levels.to_vec()));
            let kept: Vec<String> = p.samples.keys().cloned().collect();
            for name in kept {
                if name != channel.name {
                    p.samples.remove(&name);
                }
            }
        }
        p.polygons = match &geo.topology {
            Topology::Mesh { counts, indices, .. } => Some((counts.clone(), indices.clone())),
            _ => None,
        };
        p.samples.insert(channel.name.clone(), values);
    }
}

/// Channel `channel` of `painted` (what was painted on a prim of `geo`'s
/// topology, if anything) as Mesh Colors in `layout`: its samples as painted,
/// resampled when painted at other levels, else made from its values per
/// point (`points`, else its default).
pub fn samples_for(
    painted: Option<&PrimPaint>,
    geo: &Geo,
    layout: Arc<Layout>,
    channel: &Channel,
    points: Option<&[f32]>,
) -> MeshColors {
    let n = geo.point_count();
    let same = painted.filter(|p| p.topology == topology_hash(geo) && p.rest.len() == n);
    if let (Some(p), Some(levels)) = (same, same.and_then(|p| p.levels.clone())) {
        if let Some(v) = p.samples.get(&channel.name) {
            if &levels[..] == layout.levels() && v.len() == layout.len() {
                return MeshColors {
                    layout,
                    values: v.clone(),
                };
            }
            if let Some(old) = Layout::new(&geo.topology, n, levels.to_vec()).filter(|l| l.len() == v.len()) {
                let old = MeshColors {
                    layout: Arc::new(old),
                    values: v.clone(),
                };
                let key = (
                    Arc::as_ptr(v) as usize,
                    topology_hash(geo),
                    layout.levels().to_vec(),
                    (channel.kind == ChannelKind::Id) as u64,
                );
                return memo(key, v, || old.resampled(layout, channel.kind == ChannelKind::Id));
            }
        }
    }
    // Painted on another mesh: each sample read where it is on the one painted.
    if let Some(moved) = painted
        .filter(|_| same.is_none())
        .and_then(|p| transfer(p, geo, &layout, channel))
    {
        return moved;
    }
    let kept = same.and_then(|p| p.values.get(&channel.name)).filter(|v| v.len() == n);
    let points: Vec<f32> = match (points, kept) {
        (Some(p), _) if p.len() == n => p.to_vec(),
        (_, Some(v)) => v.to_vec(),
        _ => vec![channel.default; n],
    };
    MeshColors::from_points(layout, &points)
}

/// Channel `channel` as painted on another mesh (`painted`'s polygons and
/// points at rest), read on `geo` in `layout`: each sample where it is on
/// `geo`, at the closest place on the mesh painted (blended there, or the
/// nearest sample's for an ID). `None` when it was not painted as Mesh
/// Colors.
// TODO(perf): kept while the meshes and levels are the same.
fn transfer(painted: &PrimPaint, geo: &Geo, layout: &Arc<Layout>, channel: &Channel) -> Option<MeshColors> {
    let values = painted.samples.get(&channel.name)?.clone();
    painted.polygons.as_ref()?;
    // The same paint read on the same mesh, where it is: kept.
    let key = (
        Arc::as_ptr(&values) as usize,
        topology_hash(geo),
        layout.levels().to_vec(),
        points_hash(geo) ^ (channel.kind == ChannelKind::Id) as u64,
    );
    let mut made = None;
    let out = memo(key, &values, || {
        made = transfer_now(painted, geo, layout, channel);
        made.clone().unwrap_or_else(|| MeshColors {
            layout: layout.clone(),
            values: Arc::new(vec![]),
        })
    });
    (out.values.len() == layout.len()).then_some(out)
}

/// A hash of where a geometry's points are.
pub fn points_hash(geo: &Geo) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let pts = geo.points();
    // The bits of each coordinate, as bytes: fast for millions.
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(pts.as_ptr() as *const u8, std::mem::size_of_val(pts)) };
    bytes.hash(&mut h);
    h.finish()
}

/// Mesh Colors made from painted values (`from`, kept alive with them so
/// its address names it only while they are) for a mesh and levels: made
/// once, kept while the last few are asked for again.
fn memo(key: (usize, u64, Vec<u8>, u64), from: &Arc<Vec<f32>>, make: impl FnOnce() -> MeshColors) -> MeshColors {
    type Kept = Vec<(u64, Arc<Vec<f32>>, MeshColors)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    let k = h.finish();
    if let Some((_, _, m)) = KEPT
        .lock()
        .ok()
        .and_then(|kept| kept.iter().find(|e| e.0 == k).cloned())
    {
        return m;
    }
    let m = make();
    if let Ok(mut kept) = KEPT.lock() {
        kept.retain(|e| e.0 != k);
        kept.push((k, from.clone(), m.clone()));
        let over = kept.len().saturating_sub(16);
        kept.drain(..over);
    }
    m
}

/// The closest place on the mesh painted (`old`, `painted`'s) to each of
/// `at` (the samples of `geo` in `layout`): searched once for every channel,
/// kept while the meshes and levels are the same.
fn places_on(
    painted: &PrimPaint,
    old: &Geo,
    geo: &Geo,
    layout: &Layout,
    at: &[[f32; 3]],
) -> Arc<Vec<Option<(u32, [f32; 2])>>> {
    type Kept = Vec<(u64, Arc<Vec<[f32; 3]>>, Arc<Vec<Option<(u32, [f32; 2])>>>)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (
        Arc::as_ptr(&painted.rest) as usize,
        topology_hash(old),
        topology_hash(geo),
        points_hash(geo),
        layout.levels(),
    )
        .hash(&mut h);
    let k = h.finish();
    if let Some(found) = KEPT
        .lock()
        .ok()
        .and_then(|kept| kept.iter().find(|e| e.0 == k).map(|e| e.2.clone()))
    {
        return found;
    }
    let found = Arc::new(xms_ice::closest_places(old, at));
    if let Ok(mut kept) = KEPT.lock() {
        // The points at rest kept alive, so their address names them.
        kept.push((k, painted.rest.clone(), found.clone()));
        let over = kept.len().saturating_sub(4);
        kept.drain(..over);
    }
    found
}

fn transfer_now(painted: &PrimPaint, geo: &Geo, layout: &Arc<Layout>, channel: &Channel) -> Option<MeshColors> {
    let (counts, indices) = painted.polygons.clone()?;
    let levels = painted.levels.clone()?;
    let values = painted.samples.get(&channel.name)?.clone();
    let mut old = Geo::from_points(painted.rest.to_vec());
    old.topology = Topology::Mesh {
        counts,
        indices,
        left_handed: false,
        subdiv: Default::default(),
    };
    let old_layout = Layout::new(&old.topology, old.point_count(), levels.to_vec())?;
    if old_layout.len() != values.len() {
        return None;
    }
    let old_colors = MeshColors {
        layout: Arc::new(old_layout),
        values,
    };
    // Each sample where it is (some met by several faces: once is enough).
    let mut at = vec![[0.0f32; 3]; layout.len()];
    let mut samples = vec![];
    for f in 0..layout.faces() {
        layout.samples(f, &mut samples);
        for &(i, uv) in &samples {
            at[i] = layout.position(geo.points(), f, uv);
        }
    }
    let id = channel.kind == ChannelKind::Id;
    let found = places_on(painted, &old, geo, layout, &at);
    let mut w = Vec::with_capacity(8);
    let out = found
        .iter()
        .map(|found| match *found {
            Some((f, uv)) if id => old_colors.nearest_with(f as usize, uv, &mut w),
            Some((f, uv)) => old_colors.value_with(f as usize, uv, &mut w),
            None => channel.default,
        })
        .collect();
    Some(MeshColors {
        layout: layout.clone(),
        values: Arc::new(out),
    })
}

/// The layout of a prim's polygons at the levels `res` gives them in the world
/// (`None`: not a polygon mesh).
pub fn layout_of(geo: &Geo, world: Mat4, res: &Resolution) -> Option<Arc<Layout>> {
    let levels = levels(geo, world, res);
    // Kept while the topology and levels are the same.
    type Kept = Vec<(u64, Arc<Layout>)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (topology_hash(geo), &levels).hash(&mut h);
    let k = h.finish();
    if let Some(l) = KEPT
        .lock()
        .ok()
        .and_then(|kept| kept.iter().find(|e| e.0 == k).map(|e| e.1.clone()))
        .filter(|l| l.fits(&geo.topology, geo.point_count()))
    {
        return Some(l);
    }
    let l = Arc::new(Layout::new(&geo.topology, geo.point_count(), levels)?);
    if let Ok(mut kept) = KEPT.lock() {
        kept.retain(|e| e.0 != k);
        kept.push((k, l.clone()));
        let over = kept.len().saturating_sub(8);
        kept.drain(..over);
    }
    Some(l)
}

/// A hash of a geometry's topology: its polygons' (or curves') counts and
/// corners, and its number of points; not where they are.
pub fn topology_hash(geo: &Geo) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    geo.point_count().hash(&mut h);
    match &geo.topology {
        Topology::Points => 0u8.hash(&mut h),
        Topology::Mesh { counts, indices, .. } => {
            1u8.hash(&mut h);
            counts.hash(&mut h);
            indices.hash(&mut h);
        }
        Topology::Curves { counts, .. } => {
            2u8.hash(&mut h);
            counts.hash(&mut h);
        }
    }
    h.finish()
}

/// What was painted on a prim carried to new points: each takes the values of
/// the nearest point at rest.
fn carry(old: &PrimPaint, points: &[[f32; 3]], topology: u64) -> PrimPaint {
    let tree = xms_ice::spatial::KdPointTree::build(&old.rest);
    let mut nearest = Vec::with_capacity(points.len());
    let mut found = vec![];
    for p in points {
        found.clear();
        tree.near(*p, 1, 0.0, &mut found);
        nearest.push(found.first().map(|(i, _)| *i as usize));
    }
    let values = old
        .values
        .iter()
        .map(|(name, v)| {
            let moved: Vec<f32> = nearest
                .iter()
                .map(|i| i.and_then(|i| v.get(i).copied()).unwrap_or(0.0))
                .collect();
            (name.clone(), Arc::new(moved))
        })
        .collect();
    // TODO: Mesh Colors carried through the points at rest too (their
    // samples are dropped; the points' values are carried).
    PrimPaint {
        rest: Arc::new(points.to_vec()),
        topology,
        values,
        levels: None,
        samples: BTreeMap::new(),
        polygons: None,
    }
}

/// The geometry of a prim, its own or made from its mesh.
pub fn geo_of(p: &Prim) -> Geo {
    p.geo.as_deref().cloned().unwrap_or_else(|| Geo::from_mesh(&p.mesh))
}

/// The scene with what was painted put on it: on each prim painted, a point
/// attribute per channel (an ID channel as integers), and in Mesh Colors mode
/// on a polygon mesh a channel of Mesh Colors each too, at the levels `res`
/// gives its polygons. Prims never painted pass through untouched; a channel
/// never painted on a painted prim is its default everywhere.
pub fn apply(input: &EvalResult, channels: &[Channel], data: &PaintData, res: &Resolution) -> EvalResult {
    let EvalResult::Named(prims) = input else {
        return input.clone();
    };
    if data.prims.is_empty() || channels.is_empty() {
        return input.clone();
    }
    let out = prims
        .iter()
        .map(|p| {
            let Some(painted) = data.prims.get(&p.path) else {
                return p.clone();
            };
            let mut geo = geo_of(p);
            let n = geo.point_count();
            // Remodelled since: the values carried to its points.
            let carried;
            let painted = if painted.topology != topology_hash(&geo) || painted.rest.len() != n {
                carried = carry(painted, geo.points(), topology_hash(&geo));
                &carried
            } else {
                painted
            };
            for c in channels {
                let values = painted.values.get(&c.name);
                let column = match c.kind {
                    ChannelKind::Float => Column::Float(
                        values
                            .cloned()
                            .filter(|v| v.len() == n)
                            .unwrap_or_else(|| Arc::new(vec![c.default; n])),
                    ),
                    ChannelKind::Id => Column::Int(Arc::new(match values.filter(|v| v.len() == n) {
                        Some(v) => v.iter().map(|x| x.round() as i32).collect(),
                        None => vec![c.default.round() as i32; n],
                    })),
                };
                geo.set(Context::Point, &c.name, Attr::new(column, Role::None));
            }
            if res.mode == Mode::MeshColors {
                // What was painted as it was, not carried: its samples.
                let original = data.prims.get(&p.path).unwrap_or(painted);
                mesh_colors(&mut geo, p, original, channels, res);
            }
            let mut q = p.clone();
            q.mesh = Arc::new(geo.to_mesh());
            q.geo = Some(Arc::new(geo));
            q
        })
        .collect();
    EvalResult::Named(out)
}

/// Each channel as Mesh Colors on a polygon mesh, from its values at the
/// points: one layout, at the levels `res` gives its polygons in the world,
/// shared by all. The point attributes stay as they are (an ID's integers).
// TODO(perf): keep the layout while the topology and the levels stay the same.
fn mesh_colors(geo: &mut Geo, p: &Prim, painted: &PrimPaint, channels: &[Channel], res: &Resolution) {
    let world = p.place.matrices().first().copied().unwrap_or(Mat4::IDENTITY);
    let Some(layout) = layout_of(geo, world, res) else {
        return;
    };
    for c in channels {
        let Some(attr) = geo.attr(Context::Point, &c.name).cloned() else {
            continue;
        };
        let points: Vec<f32> = match &attr.column {
            Column::Float(v) => v.to_vec(),
            Column::Int(v) => v.iter().map(|&x| x as f32).collect(),
            _ => continue,
        };
        let colors = samples_for(Some(painted), geo, layout.clone(), c, Some(&points));
        // Its point attribute from its corner samples: an ID as integers.
        let corners: Vec<f32> = colors.point_values().to_vec();
        geo.set_mesh_colors(&c.name, colors);
        if c.kind == ChannelKind::Id {
            let ids = corners.iter().map(|x| x.round() as i32).collect();
            geo.set(
                Context::Point,
                &c.name,
                Attr::new(Column::Int(Arc::new(ids)), attr.role),
            );
        }
    }
}

// The brush

/// What a dab does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Op {
    #[default]
    Add,
    Subtract,
    /// Towards the brush's value (an ID: to its ID).
    Set,
    /// Towards the average of the points around (floats only).
    Smooth,
    /// Back to the channel's default.
    Erase,
    /// A float: towards a random value between the brush's low and high; an
    /// ID: one of the channel's IDs, at random. Each point its own.
    Random,
    /// The whole prim clicked set to the brush's value (an ID: its ID), as
    /// far as the slope limit allows: a click, not a stroke.
    Flood,
}

/// The brush: interface state, not the document's (not undone, not saved
/// with the graph).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Brush {
    pub op: Op,
    /// In the world's units.
    pub radius: f32,
    /// 0 to 1: how much of the change one dab makes.
    pub strength: f32,
    /// What Set paints: a float's value, an ID's number.
    pub value: f32,
    /// Also on the other side of the prim's own X = 0.
    pub mirror: bool,
    /// Only where the surface is no steeper than this, in degrees (90: off).
    pub max_slope: f32,
    /// Random's range, on a float channel.
    pub low: f32,
    pub high: f32,
    /// Random's seed: a new one each stroke, the same for every dab of it,
    /// so a point keeps its pick while the brush passes over it again.
    pub seed: u32,
}

impl Default for Brush {
    fn default() -> Self {
        Brush {
            op: Op::Add,
            radius: 1.0,
            strength: 0.5,
            value: 1.0,
            mirror: false,
            max_slope: 90.0,
            low: 0.0,
            high: 1.0,
            seed: 0,
        }
    }
}

/// The brush, shared by the Viewer and the Paint operator's Parameters.
pub static BRUSH: std::sync::Mutex<Brush> = std::sync::Mutex::new(Brush {
    op: Op::Add,
    radius: 1.0,
    strength: 0.5,
    value: 1.0,
    mirror: false,
    max_slope: 90.0,
    low: 0.0,
    high: 1.0,
    seed: 0,
});

/// Whether the Viewer's left button is the brush's (B, or picking a brush
/// tool) or the selection tools' (Q, W, E, R).
static BRUSH_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn brush_on() -> bool {
    BRUSH_ON.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_brush_on(on: bool) {
    BRUSH_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn brush() -> Brush {
    BRUSH.lock().map(|b| *b).unwrap_or_default()
}

pub fn set_brush(b: Brush) {
    if let Ok(mut x) = BRUSH.lock() {
        *x = b;
    }
}

/// A prim's points as a brush sees them, made once per stroke: in the
/// world, with their normals, searchable.
pub struct Surface {
    pub world: Vec<[f32; 3]>,
    pub normals: Vec<Vec3>,
    pub tree: xms_ice::spatial::KdPointTree,
    /// Its own space to the world, and back.
    pub to_world: Mat4,
    pub to_own: Mat4,
}

impl Surface {
    pub fn new(geo: &Geo, to_world: Mat4) -> Surface {
        let world: Vec<[f32; 3]> = geo
            .points()
            .iter()
            .map(|p| to_world.transform_point3(Vec3::from(*p)).to_array())
            .collect();
        let normals = point_normals(geo, &world);
        let tree = xms_ice::spatial::KdPointTree::build(&world);
        Surface {
            world,
            normals,
            tree,
            to_world,
            to_own: to_world.inverse(),
        }
    }
}

impl Surface {
    /// The samples of `layout` as a brush sees them: each where it is on its
    /// polygon in the world, with the normal blended from its corners'.
    pub fn samples(geo: &Geo, to_world: Mat4, layout: &Layout) -> Surface {
        let points = Surface::new(geo, to_world);
        let normals_at: Vec<[f32; 3]> = points.normals.iter().map(|n| n.to_array()).collect();
        let mut world = vec![[0.0f32; 3]; layout.len()];
        let mut normals = vec![Vec3::Y; layout.len()];
        let mut samples = vec![];
        for f in 0..layout.faces() {
            layout.samples(f, &mut samples);
            for &(i, uv) in &samples {
                world[i] = layout.position(&points.world, f, uv);
                normals[i] = Vec3::from(layout.position(&normals_at, f, uv)).normalize_or(Vec3::Y);
            }
        }
        let tree = xms_ice::spatial::KdPointTree::build(&world);
        Surface {
            world,
            normals,
            tree,
            to_world,
            to_own: to_world.inverse(),
        }
    }
}

/// Each point's normal in the world: its polygons' normals, weighted by their
/// area. Up (+Y) where it has none (points, curves).
pub fn point_normals(geo: &Geo, world: &[[f32; 3]]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; world.len()];
    if let Topology::Mesh { counts, indices, .. } = &geo.topology {
        let mut at = 0usize;
        for &c in counts.iter() {
            let c = c as usize;
            let corners = &indices[at..at + c];
            at += c;
            if c < 3 {
                continue;
            }
            // Newell's normal: the polygon's area times its normal.
            let mut f = Vec3::ZERO;
            for k in 0..c {
                let a = Vec3::from(world[corners[k] as usize]);
                let b = Vec3::from(world[corners[(k + 1) % c] as usize]);
                f += Vec3::new(
                    (a.y - b.y) * (a.z + b.z),
                    (a.z - b.z) * (a.x + b.x),
                    (a.x - b.x) * (a.y + b.y),
                );
            }
            for &i in corners {
                n[i as usize] += f;
            }
        }
    }
    // A left-handed mesh winds its polygons the other way round.
    let out = if matches!(geo.topology, Topology::Mesh { left_handed: true, .. }) {
        -1.0
    } else {
        1.0
    };
    n.into_iter()
        .map(|v| (v * out).try_normalize().unwrap_or(Vec3::Y))
        .collect()
}

/// A skin's normals per point, for growing curves from it: its own
/// (`normals` per point, as a Normals node makes them, or per corner,
/// averaged), else made from its polygons (`point_normals`).
pub fn skin_normals(geo: &Geo, points: &[[f32; 3]]) -> Vec<Vec3> {
    use crate::core::geo::{Context, NORMALS};
    if let Some(a) = geo.attr(Context::Point, NORMALS).filter(|a| a.indices.is_none()) {
        if let Some(v) = a.column.vec3s().filter(|v| v.len() == points.len()) {
            return v
                .iter()
                .map(|n| Vec3::from(*n).try_normalize().unwrap_or(Vec3::Y))
                .collect();
        }
    }
    if let (Some(a), Topology::Mesh { indices, .. }) = (geo.attr(Context::Corner, NORMALS), &geo.topology) {
        if let Some(v) = a.column.vec3s() {
            let mut n = vec![Vec3::ZERO; points.len()];
            for (corner, &p) in indices.iter().enumerate() {
                let at = a
                    .indices
                    .as_ref()
                    .map_or(corner, |ix| ix.get(corner).copied().unwrap_or(0) as usize);
                if let (Some(slot), Some(c)) = (n.get_mut(p as usize), v.get(at)) {
                    *slot += Vec3::from(*c);
                }
            }
            return n.into_iter().map(|v| v.try_normalize().unwrap_or(Vec3::Y)).collect();
        }
    }
    point_normals(geo, points)
}

/// How much a point at `d` from the centre of a brush of radius `r` is
/// painted: 1 at the centre, 0 at the edge, smoothly.
pub fn falloff(d: f32, r: f32) -> f32 {
    if r <= 0.0 || d >= r {
        return 0.0;
    }
    let x = d / r;
    let t = 1.0 - x * x;
    t * t
}

/// One dab of the brush at `hit` (in the world) on `values` (one per point
/// of `s`), and at its mirror across the prim's own X when the brush says.
/// The points it changed, for the caller to show.
/// A number from 0 to 1 for point `i` and `seed`, the same each time.
fn random(i: usize, seed: u32) -> f32 {
    let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((seed as u64) << 32 | 0x5bd1_e995);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

pub fn dab(values: &mut [f32], s: &Surface, hit: Vec3, b: &Brush, channel: &Channel) -> usize {
    let mut centres = vec![hit];
    if b.mirror {
        let own = s.to_own.transform_point3(hit);
        let other = s.to_world.transform_point3(Vec3::new(-own.x, own.y, own.z));
        if other.distance(hit) > b.radius * 0.25 {
            centres.push(other);
        }
    }
    let cos_max = b.max_slope.clamp(0.0, 90.0).to_radians().cos();
    let mut changed = 0;
    let mut near = vec![];
    for c in centres {
        near.clear();
        s.tree.near(c.to_array(), 0, b.radius, &mut near);
        // Smoothing reads the values before this dab.
        let before: Vec<(u32, f32)> = if b.op == Op::Smooth {
            near.iter().map(|(i, _)| (*i, values[*i as usize])).collect()
        } else {
            vec![]
        };
        for &(i, d) in &near {
            let i = i as usize;
            if b.max_slope < 90.0 && s.normals[i].y < cos_max {
                continue;
            }
            let w = falloff(d, b.radius) * b.strength.clamp(0.0, 1.0);
            if w <= 0.0 {
                continue;
            }
            let v = &mut values[i];
            let old = *v;
            *v = match (channel.kind, b.op) {
                (ChannelKind::Float, Op::Add) => (*v + w).min(1.0),
                (ChannelKind::Float, Op::Subtract) => (*v - w).max(0.0),
                (ChannelKind::Float, Op::Set) => *v + (b.value - *v) * w,
                (ChannelKind::Float, Op::Erase) => *v + (channel.default - *v) * w,
                (ChannelKind::Float, Op::Random) => {
                    let r = b.low + (b.high - b.low) * random(i, b.seed);
                    *v + (r - *v) * w
                }
                (ChannelKind::Id, Op::Random) if w >= 0.5 * b.strength.max(1e-6) => {
                    let n = channel.labels.len().max(1);
                    1.0 + ((random(i, b.seed) * n as f32) as usize).min(n - 1) as f32
                }
                (ChannelKind::Float, Op::Smooth) => {
                    // The average of the points within a third of the radius.
                    let r = b.radius / 3.0;
                    let p = Vec3::from(s.world[i]);
                    let (mut sum, mut n) = (0.0, 0usize);
                    for &(j, x) in &before {
                        if Vec3::from(s.world[j as usize]).distance(p) <= r {
                            sum += x;
                            n += 1;
                        }
                    }
                    if n == 0 {
                        *v
                    } else {
                        *v + (sum / n as f32 - *v) * w
                    }
                }
                // An ID is painted whole where the brush is more than half on.
                (ChannelKind::Id, Op::Set | Op::Add) if w >= 0.5 * b.strength.max(1e-6) => b.value.round(),
                (ChannelKind::Id, Op::Erase | Op::Subtract) if w >= 0.5 * b.strength.max(1e-6) => channel.default,
                (ChannelKind::Id, _) | (ChannelKind::Float, Op::Flood) => *v,
            };
            if *v != old {
                changed += 1;
            }
        }
    }
    changed
}

/// Every point set to the brush's value (Flood), where the slope allows.
pub fn flood(values: &mut [f32], s: &Surface, b: &Brush, channel: &Channel) {
    let cos_max = b.max_slope.clamp(0.0, 90.0).to_radians().cos();
    let to = match channel.kind {
        ChannelKind::Float => b.value.clamp(0.0, 1.0),
        ChannelKind::Id => b.value.round(),
    };
    for (i, v) in values.iter_mut().enumerate() {
        if b.max_slope < 90.0 && s.normals[i].y < cos_max {
            continue;
        }
        *v = to;
    }
}

// Its file

const MAGIC: &[u8; 8] = b"XMSMCOL1";
/// With Mesh Colors: each prim's levels and samples after its channels.
const MAGIC2: &[u8; 8] = b"XMSMCOL2";
/// And after its samples, its polygons then.
const MAGIC3: &[u8; 8] = b"XMSMCOL3";

/// Its values as the bytes of a `.mcol` file: a header, then per prim its
/// path, topology hash, points at rest and channels; compressed.
pub fn to_bytes(data: &PaintData) -> Vec<u8> {
    use std::io::Write;
    let mut raw: Vec<u8> = vec![];
    let put_u64 = |b: &mut Vec<u8>, x: u64| b.extend_from_slice(&x.to_le_bytes());
    let put_str = |b: &mut Vec<u8>, s: &str| {
        b.extend_from_slice(&(s.len() as u64).to_le_bytes());
        b.extend_from_slice(s.as_bytes());
    };
    put_u64(&mut raw, data.prims.len() as u64);
    for (path, p) in &data.prims {
        put_str(&mut raw, path);
        put_u64(&mut raw, p.topology);
        put_u64(&mut raw, p.rest.len() as u64);
        for q in p.rest.iter() {
            for x in q {
                raw.extend_from_slice(&x.to_le_bytes());
            }
        }
        for set in [&p.values, &p.samples] {
            put_u64(&mut raw, set.len() as u64);
            for (name, v) in set {
                put_str(&mut raw, name);
                put_u64(&mut raw, v.len() as u64);
                for x in v.iter() {
                    raw.extend_from_slice(&x.to_le_bytes());
                }
            }
            if std::ptr::eq(set, &p.values) {
                let levels = p.levels.as_deref().map(|l| &l[..]).unwrap_or(&[]);
                put_u64(&mut raw, levels.len() as u64);
                raw.extend_from_slice(levels);
            }
        }
        let (counts, indices) = p.polygons.clone().unwrap_or_default();
        for list in [counts, indices] {
            put_u64(&mut raw, list.len() as u64);
            for x in list.iter() {
                raw.extend_from_slice(&x.to_le_bytes());
            }
        }
    }
    let mut out = MAGIC3.to_vec();
    let mut z = flate2::write::DeflateEncoder::new(&mut out, flate2::Compression::fast());
    let _ = z.write_all(&raw);
    let _ = z.finish();
    out
}

/// The prims of a `.mcol` file's bytes.
pub fn from_bytes(bytes: &[u8]) -> Result<BTreeMap<String, PrimPaint>, String> {
    use std::io::Read;
    if bytes.len() < 8 || ![MAGIC, MAGIC2, MAGIC3].contains(&<&[u8; 8]>::try_from(&bytes[..8]).unwrap()) {
        return Err("not a paint file of Imago's".into());
    }
    let three = &bytes[..8] == MAGIC3;
    let two = three || &bytes[..8] == MAGIC2;
    let mut raw = vec![];
    flate2::read::DeflateDecoder::new(&bytes[8..])
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    let mut at = 0usize;
    let bad = || "a paint file cut short".to_string();
    let u64_ = |at: &mut usize| -> Result<u64, String> {
        let b = raw.get(*at..*at + 8).ok_or_else(bad)?;
        *at += 8;
        Ok(u64::from_le_bytes(b.try_into().unwrap()))
    };
    let mut prims = BTreeMap::new();
    let count = u64_(&mut at)?;
    for _ in 0..count {
        let n = u64_(&mut at)? as usize;
        let path = String::from_utf8(raw.get(at..at + n).ok_or_else(bad)?.to_vec()).map_err(|e| e.to_string())?;
        at += n;
        let topology = u64_(&mut at)?;
        let points = u64_(&mut at)? as usize;
        let f = |at: &mut usize| -> Result<f32, String> {
            let b = raw.get(*at..*at + 4).ok_or_else(bad)?;
            *at += 4;
            Ok(f32::from_le_bytes(b.try_into().unwrap()))
        };
        let mut rest = Vec::with_capacity(points);
        for _ in 0..points {
            rest.push([f(&mut at)?, f(&mut at)?, f(&mut at)?]);
        }
        let set = |at: &mut usize| -> Result<BTreeMap<String, Arc<Vec<f32>>>, String> {
            let channels = u64_(at)?;
            let mut values = BTreeMap::new();
            for _ in 0..channels {
                let n = u64_(at)? as usize;
                let name =
                    String::from_utf8(raw.get(*at..*at + n).ok_or_else(bad)?.to_vec()).map_err(|e| e.to_string())?;
                *at += n;
                let len = u64_(at)? as usize;
                let mut v = Vec::with_capacity(len);
                for _ in 0..len {
                    v.push(f(at)?);
                }
                values.insert(name, Arc::new(v));
            }
            Ok(values)
        };
        let values = set(&mut at)?;
        let (mut levels, mut samples) = (None, BTreeMap::new());
        if two {
            let n = u64_(&mut at)? as usize;
            let l = raw.get(at..at + n).ok_or_else(bad)?.to_vec();
            at += n;
            levels = (!l.is_empty()).then(|| Arc::new(l));
            samples = set(&mut at)?;
        }
        let mut polygons = None;
        if three {
            let list = |at: &mut usize| -> Result<Vec<u32>, String> {
                let n = u64_(at)? as usize;
                let b = raw.get(*at..*at + 4 * n).ok_or_else(bad)?;
                *at += 4 * n;
                Ok(b.chunks_exact(4)
                    .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                    .collect())
            };
            let (counts, indices) = (list(&mut at)?, list(&mut at)?);
            polygons = (!counts.is_empty()).then(|| (Arc::new(counts), Arc::new(indices)));
        }
        prims.insert(
            path,
            PrimPaint {
                rest: Arc::new(rest),
                topology,
                values,
                levels,
                samples,
                polygons,
            },
        );
    }
    Ok(prims)
}

/// Its file written beside the graph (`dir`), if it is not there already:
/// to a temporary file, then renamed, so it is never seen half written.
pub fn write_file(data: &PaintData, dir: &std::path::Path) -> Result<(), String> {
    let Some(name) = data.file_name() else {
        return Ok(());
    };
    let path = dir.join(&name);
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("mcol.tmp");
    std::fs::write(&tmp, to_bytes(data)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// The files in `dir/paint` of these operators' stems that none of them
/// names now: earlier paint, left by earlier saves. Only these stems': a
/// file another graph's operator names is left alone.
pub fn clean_files(kept: &[&PaintData], dir: &std::path::Path) {
    let names: Vec<String> = kept.iter().filter_map(|d| d.file_name()).collect();
    let Ok(files) = std::fs::read_dir(dir.join("paint")) else {
        return;
    };
    for f in files.flatten() {
        let name = format!("paint/{}", f.file_name().to_string_lossy());
        let ours = kept.iter().any(|d| name.starts_with(&format!("paint/{}.", d.stem)));
        if ours && name.ends_with(".mcol") && !names.contains(&name) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// Its values read from beside the graph (`dir`), by its stem and hash.
pub fn read_file(data: &mut PaintData, dir: &std::path::Path) {
    if data.hash == 0 {
        return;
    }
    let name = format!("paint/{}.{:016x}.mcol", data.stem, data.hash);
    match std::fs::read(dir.join(&name))
        .map_err(|e| e.to_string())
        .and_then(|b| from_bytes(&b))
    {
        Ok(prims) => {
            data.prims = prims;
            data.missing = false;
        }
        Err(_) => data.missing = true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(n: usize) -> Geo {
        let mut pts = vec![];
        for j in 0..n {
            for i in 0..n {
                pts.push([i as f32, 0.0, j as f32]);
            }
        }
        let (mut counts, mut idx) = (vec![], vec![]);
        for j in 0..n - 1 {
            for i in 0..n - 1 {
                let a = (j * n + i) as u32;
                counts.push(4);
                idx.extend([a, a + n as u32, a + n as u32 + 1, a + 1]);
            }
        }
        Geo::from_polygons(pts, counts, idx)
    }

    /// A dab adds most at its centre, nothing past its radius; Set and Erase
    /// go towards their values; an ID is painted whole; the slope limit keeps
    /// paint off a steep surface.
    #[test]
    fn a_dab_paints_where_it_should() {
        let g = grid(11);
        let s = Surface::new(&g, Mat4::IDENTITY);
        let f = Channel::float("density");
        let mut v = vec![0.0; g.point_count()];
        let b = Brush {
            radius: 2.0,
            strength: 1.0,
            ..Default::default()
        };
        dab(&mut v, &s, Vec3::new(5.0, 0.0, 5.0), &b, &f);
        let at = |v: &[f32], x: usize, z: usize| v[z * 11 + x];
        assert!((at(&v, 5, 5) - 1.0).abs() < 1e-6);
        assert!(at(&v, 6, 5) > 0.0 && at(&v, 6, 5) < 1.0);
        assert_eq!(at(&v, 8, 5), 0.0, "past the radius");
        dab(&mut v, &s, Vec3::new(5.0, 0.0, 5.0), &Brush { op: Op::Erase, ..b }, &f);
        assert_eq!(at(&v, 5, 5), 0.0);

        let id = Channel::id("biome", &["grass", "fern"]);
        let mut ids = vec![0.0; g.point_count()];
        dab(
            &mut ids,
            &s,
            Vec3::new(5.0, 0.0, 5.0),
            &Brush {
                op: Op::Set,
                value: 2.0,
                ..b
            },
            &id,
        );
        assert_eq!(at(&ids, 5, 5), 2.0);
        assert!(ids.iter().all(|x| *x == 0.0 || *x == 2.0), "never between");

        // A flat grid is no steeper than 10°; turned on its side it is.
        let side = Surface::new(&g, Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2));
        let mut w = vec![0.0; g.point_count()];
        let hit = side.to_world.transform_point3(Vec3::new(5.0, 0.0, 5.0));
        dab(&mut w, &side, hit, &Brush { max_slope: 10.0, ..b }, &f);
        assert!(w.iter().all(|x| *x == 0.0));
        let mut w = vec![0.0; g.point_count()];
        dab(
            &mut w,
            &s,
            Vec3::new(5.0, 0.0, 5.0),
            &Brush { max_slope: 10.0, ..b },
            &f,
        );
        assert!(at(&w, 5, 5) > 0.9);
    }

    /// Mirrored across the prim's own X, the other side is painted the same.
    #[test]
    fn a_mirrored_dab_paints_both_sides() {
        let mut g = grid(11);
        // Centred on X = 0.
        for p in g.points_mut() {
            p[0] -= 5.0;
        }
        let s = Surface::new(&g, Mat4::IDENTITY);
        let f = Channel::float("w");
        let mut v = vec![0.0; g.point_count()];
        let b = Brush {
            radius: 1.5,
            strength: 1.0,
            mirror: true,
            ..Default::default()
        };
        dab(&mut v, &s, Vec3::new(3.0, 0.0, 5.0), &b, &f);
        assert!(v[5 * 11 + 8] > 0.9 && (v[5 * 11 + 2] - v[5 * 11 + 8]).abs() < 1e-5);
    }

    /// Saved and read back the same; the hash changes with the values; a
    /// remodelled prim gets the values of its nearest points at rest.
    #[test]
    fn its_file_and_its_points() {
        let g = grid(5);
        let f = Channel::float("density");
        let mut d = PaintData::new("ground");
        d.values_mut("/ground", &g, &f)[12] = 0.75;
        d.rehash();
        let h = d.hash;
        let back = from_bytes(&to_bytes(&d)).unwrap();
        assert_eq!(back, d.prims);
        d.values_mut("/ground", &g, &f)[0] = 1.0;
        d.rehash();
        assert_ne!(d.hash, h);

        // The same grid with its points in another order: carried by place.
        let mut pts = g.points().to_vec();
        pts.reverse();
        let moved = Geo::from_points(pts);
        let painted = d.values_mut("/ground", &moved, &f).clone();
        assert_eq!(painted[24 - 12], 0.75);
        assert_eq!(painted[24], 1.0);
    }

    /// The scene: painted prims get the channels as point attributes (an ID as
    /// integers); others pass through.
    #[test]
    fn the_channels_go_on_the_points() {
        let g = grid(3);
        let mesh = g.to_mesh();
        let prims = vec![
            Prim {
                geo: Some(Arc::new(g.clone())),
                ..Prim::new("/ground".into(), mesh.clone())
            },
            Prim::new("/other".into(), mesh),
        ];
        let chans = vec![Channel::float("density"), Channel::id("biome", &["a"])];
        let mut d = PaintData::new("p");
        d.values_mut("/ground", &g, &chans[0])[4] = 0.5;
        d.values_mut("/ground", &g, &chans[1])[4] = 1.0;
        d.rehash();
        let EvalResult::Named(out) = apply(&EvalResult::Named(prims), &chans, &d, &Resolution::default()) else {
            panic!()
        };
        let geo = out[0].geo.as_ref().unwrap();
        assert_eq!(
            geo.attr(Context::Point, "density").unwrap().column.floats().unwrap()[4],
            0.5
        );
        assert_eq!(geo.attr(Context::Point, "biome").unwrap().column.ints().unwrap()[4], 1);
        assert!(out[1].geo.is_none(), "not painted: untouched");
    }

    /// In Mesh Colors mode a painted polygon mesh gets each channel as Mesh
    /// Colors too, at levels from the density (a unit polygon at 8 samples a
    /// unit: level 3), reading as the points did; the point attributes stay.
    #[test]
    fn mesh_colors_mode_puts_mesh_colors_on_the_mesh() {
        let g = grid(3);
        let prims = vec![Prim {
            geo: Some(Arc::new(g.clone())),
            ..Prim::new("/ground".into(), g.to_mesh())
        }];
        let chans = vec![Channel::float("density"), Channel::id("biome", &["a"])];
        let mut d = PaintData::new("p");
        d.values_mut("/ground", &g, &chans[0])[4] = 1.0;
        d.values_mut("/ground", &g, &chans[1])[4] = 1.0;
        d.rehash();
        let res = Resolution {
            mode: Mode::MeshColors,
            density: 8.0,
            max_level: 5,
        };
        let EvalResult::Named(out) = apply(&EvalResult::Named(prims.clone()), &chans, &d, &res) else {
            panic!()
        };
        let geo = out[0].geo.as_ref().unwrap();
        let m = geo.mesh_colors("density").expect("Mesh Colors");
        assert_eq!(m.layout.levels(), &[3, 3, 3, 3]);
        // Face 0's corners 0 3 4 1: at its middle, a quarter of point 4's.
        assert!((m.value_at(0, [0.5, 0.5]) - 0.25).abs() < 1e-5);
        assert!(geo.mesh_colors("biome").is_some());
        assert_eq!(geo.attr(Context::Point, "biome").unwrap().column.ints().unwrap()[4], 1);
        // Points mode: none.
        let EvalResult::Named(out) = apply(&EvalResult::Named(prims), &chans, &d, &Resolution::default()) else {
            panic!()
        };
        assert!(out[0].geo.as_ref().unwrap().mesh_colors("density").is_none());
    }

    /// Samples painted as Mesh Colors are what comes out (their corners the
    /// point attribute), are resampled when the density changes, are kept
    /// by the file, and a dab paints between the points.
    #[test]
    fn painted_samples_come_out_and_are_kept() {
        let g = grid(3);
        let prims = vec![Prim {
            geo: Some(Arc::new(g.clone())),
            ..Prim::new("/ground".into(), g.to_mesh())
        }];
        let chans = vec![Channel::float("density")];
        let res = Resolution {
            mode: Mode::MeshColors,
            density: 4.0,
            max_level: 5,
        };
        let layout = layout_of(&g, Mat4::IDENTITY, &res).unwrap();
        assert_eq!(layout.levels(), &[2, 2, 2, 2]);
        // A dab at the middle of the first polygon, smaller than its points
        // are apart: only samples inside it are painted.
        let s = Surface::samples(&g, Mat4::IDENTITY, &layout);
        let mut values = vec![0.0; layout.len()];
        let b = Brush {
            op: Op::Set,
            value: 1.0,
            radius: 0.3,
            strength: 1.0,
            ..Brush::default()
        };
        assert!(dab(&mut values, &s, Vec3::new(0.5, 0.0, 0.5), &b, &chans[0]) > 0);
        assert!(values[..9].iter().all(|&v| v == 0.0), "no point painted");
        let mut d = PaintData::new("p");
        d.set_samples("/ground", &g, &chans[0], &layout, Arc::new(values));
        d.rehash();
        let EvalResult::Named(out) = apply(&EvalResult::Named(prims.clone()), &chans, &d, &res) else {
            panic!()
        };
        let m = out[0].geo.as_ref().unwrap().mesh_colors("density").unwrap().clone();
        assert!(m.value_at(0, [0.5, 0.5]) > 0.9, "painted between the points");
        // Finer: resampled, still painted there.
        let finer = Resolution { density: 8.0, ..res };
        let EvalResult::Named(out) = apply(&EvalResult::Named(prims), &chans, &d, &finer) else {
            panic!()
        };
        let m = out[0].geo.as_ref().unwrap().mesh_colors("density").unwrap().clone();
        assert_eq!(m.layout.levels(), &[3, 3, 3, 3]);
        assert!(m.value_at(0, [0.5, 0.5]) > 0.9);
        // Through the file.
        let back = from_bytes(&to_bytes(&d)).unwrap();
        assert_eq!(back["/ground"], d.prims["/ground"]);
    }

    /// Painted as Mesh Colors, then remodelled (the grid made of other
    /// polygons over the same ground): the paint is read where it is on the
    /// mesh painted, between the old points too, and kept as painted until a
    /// stroke on the new mesh.
    #[test]
    fn mesh_colors_follow_a_remodelled_mesh() {
        let g = grid(3);
        let chans = vec![Channel::float("density")];
        let res = Resolution {
            mode: Mode::MeshColors,
            density: 8.0,
            max_level: 5,
        };
        let layout = layout_of(&g, Mat4::IDENTITY, &res).unwrap();
        let s = Surface::samples(&g, Mat4::IDENTITY, &layout);
        let mut values = vec![0.0; layout.len()];
        let b = Brush {
            op: Op::Set,
            value: 1.0,
            radius: 0.3,
            strength: 1.0,
            ..Brush::default()
        };
        dab(&mut values, &s, Vec3::new(0.5, 0.0, 0.5), &b, &chans[0]);
        let mut d = PaintData::new("p");
        d.set_samples("/ground", &g, &chans[0], &layout, Arc::new(values));
        d.rehash();
        // The same 2 by 2 ground as 4 by 4 polygons.
        let mut finer = grid(5);
        let half: Vec<[f32; 3]> = finer.points().iter().map(|p| [p[0] * 0.5, p[1], p[2] * 0.5]).collect();
        finer.set(
            Context::Point,
            xms_geo::POINTS,
            Attr::new(Column::Vec3(Arc::new(half)), Role::Point),
        );
        let prims = vec![Prim {
            geo: Some(Arc::new(finer.clone())),
            ..Prim::new("/ground".into(), finer.to_mesh())
        }];
        let EvalResult::Named(out) = apply(&EvalResult::Named(prims), &chans, &d, &res) else {
            panic!()
        };
        let geo = out[0].geo.as_ref().unwrap();
        let m = geo.mesh_colors("density").expect("Mesh Colors on the new mesh");
        // (0.5, 0.5) is now the corner shared by four polygons: point 6.
        assert!(geo.points()[6] == [0.5, 0.0, 0.5]);
        assert!(m.point_values()[6] > 0.9, "painted there: {}", m.point_values()[6]);
        assert!(geo.attr(Context::Point, "density").unwrap().column.floats().unwrap()[6] > 0.9);
        // Far from the dab: nothing.
        assert!(m.point_values()[24] < 1e-3);
        // Kept as painted, and through the file.
        assert_eq!(d.prims["/ground"].polygons.as_ref().unwrap().0.len(), 4);
        assert_eq!(from_bytes(&to_bytes(&d)).unwrap()["/ground"], d.prims["/ground"]);
    }

    /// A stroke on a remodelled prim starts from what was painted, carried to
    /// its points, not from nothing.
    #[test]
    fn painting_a_remodelled_prim_keeps_what_was_painted() {
        let g = grid(3);
        let f = Channel::float("density");
        let mut d = PaintData::new("p");
        d.values_mut("/ground", &g, &f)[0] = 1.0;
        // Five by five points over other ground, its first at the same place.
        let finer = grid(5);
        let carried = d.prims["/ground"].values_on(&finer, "density").unwrap();
        assert_eq!(carried.len(), 25);
        assert_eq!(carried[0], 1.0, "the old stroke is there to paint over");
    }
}
