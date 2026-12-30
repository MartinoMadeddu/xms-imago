//! What the Viewer draws, as plain data for the GPU: meshes with the placements
//! and colours of their copies, and lines. Built from what the graph puts out,
//! the same choices as under Bevy (`update_generated_meshes`).

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};

use crate::types::{EvalResult, MeshData, Prim, Purpose};
use crate::viewport::display::{wire_edges, DisplayMode};

/// Floats per vertex: position, normal, texture coordinates, and a colour
/// packed in the bits of the last (`attributes::packed`; white but for an
/// attribute shown).
pub const VERTEX_FLOATS: usize = 9;

/// A mesh as the GPU draws it: position, normal, UV and colour per vertex,
/// triangles (or, for edges, pairs).
pub struct Geometry {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
}

/// Which geometry a mesh gives.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    /// Surfaces with hard edges where faces meet sharply, as under Bevy.
    Surface,
    /// Surfaces with their UVs: a vertex per triangle corner, smooth normals.
    Textured,
    /// Polygon edges, as lines.
    Edges,
    /// Curves and points, as lines: one GPU mesh drawn at every copy, like the
    /// edges, so a groom is held once however often it is placed.
    Strands,
    /// Curves as ribbons turned to the camera when drawn (Curve Shading).
    Ribbons,
}

impl Geometry {
    fn of(md: &MeshData, kind: Kind) -> Geometry {
        let mut vertices = vec![];
        let white = super::attributes::white();
        let mut push = |p: &[f32; 3], n: &[f32; 3], uv: [f32; 2]| {
            vertices.extend_from_slice(p);
            vertices.extend_from_slice(n);
            vertices.extend_from_slice(&uv);
            vertices.push(white);
        };
        match kind {
            Kind::Ribbons => return Geometry::ribbons(md, None),
            Kind::Strands => {
                let (points, pairs) = crate::strands::lines(md);
                for p in &points {
                    push(p, &[0.0, 1.0, 0.0], [0.0; 2]);
                }
                Geometry {
                    vertices,
                    indices: pairs,
                }
            }
            Kind::Edges => {
                for p in &md.vertices {
                    push(p, &[0.0, 1.0, 0.0], [0.0; 2]);
                }
                Geometry {
                    vertices,
                    indices: wire_edges(md),
                }
            }
            Kind::Textured if md.uvs.len() == md.indices.len() && !md.uvs.is_empty() => {
                let normals = if md.normals.len() == md.vertices.len() {
                    md.normals.clone()
                } else {
                    let mut with = md.clone();
                    with.compute_normals();
                    with.normals
                };
                for (k, i) in md.indices.iter().enumerate() {
                    let i = *i as usize;
                    // USD puts v = 0 at the bottom of the image, the GPU at the top.
                    let uv = md.uvs[k];
                    push(
                        &md.vertices[i],
                        normals.get(i).unwrap_or(&[0.0, 1.0, 0.0]),
                        [uv[0], 1.0 - uv[1]],
                    );
                }
                Geometry {
                    vertices,
                    indices: (0..md.indices.len() as u32).collect(),
                }
            }
            _ => {
                let (pos, nrm, indices) = md.render_buffers();
                for (p, n) in pos.iter().zip(&nrm) {
                    push(p, n, [0.0; 2]);
                }
                Geometry { vertices, indices }
            }
        }
    }
}

impl Geometry {
    /// Curves as ribbons (`strands::ribbons`): per vertex its position, its
    /// tangent where the normal goes, its side and half width in the first
    /// UV (side times one plus the half width), its place along the curve
    /// in the second, its colour. The vertex shader turns them to the eye.
    pub fn ribbons(md: &MeshData, colours: Option<&[[f32; 4]]>) -> Geometry {
        let r = crate::strands::ribbons(md, colours);
        let mut vertices = Vec::with_capacity(r.pos.len() * 9);
        for i in 0..r.pos.len() {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            vertices.extend_from_slice(&r.pos[i]);
            vertices.extend_from_slice(&r.tangent[i]);
            vertices.extend_from_slice(&[side * (1.0 + r.half[i]), r.along[i]]);
            vertices.push(super::attributes::packed(r.colour[i]));
        }
        Geometry {
            vertices,
            indices: r.triangles,
        }
    }

    /// Curves drawn as lines coloured point by point (`colours`, linear,
    /// one per control point; `strands::coloured_lines`).
    pub fn coloured_strands(md: &MeshData, colours: &[[f32; 4]]) -> Geometry {
        let (points, pairs, cols) = crate::strands::coloured_lines(md, colours);
        let mut vertices = Vec::with_capacity(points.len() * 9);
        for (p, c) in points.iter().zip(&cols) {
            vertices.extend_from_slice(p);
            vertices.extend_from_slice(&[0.0, 1.0, 0.0, 0.0, 0.0]);
            vertices.push(super::attributes::packed(*c));
        }
        Geometry {
            vertices,
            indices: pairs,
        }
    }

    /// A mesh's surface coloured corner by corner (`corners`, linear, one per
    /// corner of `geo`'s polygons): each polygon a fan of triangles, a vertex
    /// per triangle corner, smooth normals.
    pub fn coloured(geo: &crate::core::geo::Geo, corners: &[[f32; 4]]) -> Geometry {
        let (start, corner_point) = super::attributes::faces(geo);
        let pts = geo.points();
        let p = |i: u32| Vec3::from_array(pts.get(i as usize).copied().unwrap_or_default());
        let mut normals = vec![Vec3::ZERO; pts.len()];
        for f in 0..start.len() - 1 {
            let cs = &corner_point[start[f]..start[f + 1]];
            let mut n = Vec3::ZERO;
            for k in 0..cs.len() {
                n += p(cs[k]).cross(p(cs[(k + 1) % cs.len()]));
            }
            for &i in cs {
                if let Some(x) = normals.get_mut(i as usize) {
                    *x += n;
                }
            }
        }
        let mut vertices = Vec::with_capacity(corner_point.len() * 3 * VERTEX_FLOATS);
        let mut push = |c: usize| {
            let i = corner_point[c];
            let n = normals
                .get(i as usize)
                .map(|n| n.normalize_or_zero())
                .filter(|n| *n != Vec3::ZERO);
            let n = n.unwrap_or(Vec3::Y);
            vertices.extend_from_slice(&p(i).to_array());
            vertices.extend_from_slice(&n.to_array());
            vertices.extend_from_slice(&[0.0, 0.0]);
            vertices.push(super::attributes::packed(corners.get(c).copied().unwrap_or([1.0; 4])));
        };
        for f in 0..start.len() - 1 {
            for k in start[f] + 1..start[f + 1].saturating_sub(1) {
                push(start[f]);
                push(k);
                push(k + 1);
            }
        }
        let n = (vertices.len() / VERTEX_FLOATS) as u32;
        Geometry {
            vertices,
            indices: (0..n).collect(),
        }
    }
}

/// A material's textures, decoded.
pub struct Material {
    pub colour: Option<(std::path::PathBuf, Arc<crate::viewport::textures::Decoded>)>,
    pub emissive: Option<(std::path::PathBuf, Arc<crate::viewport::textures::Decoded>)>,
    /// Read for its grey: the key light's highlight is as broad as it says.
    pub roughness: Option<(std::path::PathBuf, Arc<crate::viewport::textures::Decoded>)>,
}

impl Material {
    /// Its textures, each once.
    pub fn maps(&self) -> impl Iterator<Item = &(std::path::PathBuf, Arc<crate::viewport::textures::Decoded>)> {
        self.colour
            .iter()
            .chain(self.emissive.iter())
            .chain(self.roughness.iter())
    }
}

/// One mesh and its copies. `instances`: per copy, a column-major matrix (16
/// floats), a linear colour (4), flags (4: x = lit) and its shading (4,
/// `Shade`).
pub struct MeshDraw {
    pub geometry: Arc<Geometry>,
    pub instances: Vec<f32>,
    /// Drawn see-through, after everything else.
    pub blend: bool,
    /// The mesh's polygon edges, as lines.
    pub edges: bool,
    /// Curves as ribbons (Curve Shading), turned to the eye when drawn.
    pub ribbon: bool,
    /// Its textures: an index into `Scene::materials`.
    pub material: Option<usize>,
}

#[derive(Default)]
pub struct Scene {
    pub meshes: Vec<MeshDraw>,
    pub materials: Vec<Material>,
    /// x, y, z and a linear colour (r, g, b, a) per vertex, two vertices a
    /// line.
    pub lines: Vec<f32>,
    /// Lines drawn over everything: the skeletons of clips.
    pub top: Vec<f32>,
    /// The lights' shapes: drawn when the Viewer's lights button is on (over
    /// the scene, or over a render).
    pub light_lines: Vec<f32>,
    /// The cameras of the scene, and its lights (not domes), to look
    /// through: path, placement (a light's unscaled), lens.
    pub cameras: Vec<(String, Mat4, crate::core::camera::Camera)>,
    /// Which of `cameras` are lights.
    pub lights_seen: std::collections::HashSet<String>,
    /// Changes whenever the scene does: the GPU uploads again only then.
    pub generation: u64,
    /// The prims drawn as their box or their origin (by their draw mode, or
    /// past the triangle budget): picked by their box, not their triangles.
    pub standins: std::collections::HashSet<String>,
    /// What the Viewer says over the picture: what the budget left out.
    pub notice: Option<String>,
    /// Attributes shown (`attributes`): points coloured (the Viewer's dots:
    /// position, linear colour, radius), and labels over the picture.
    pub dots: Vec<f32>,
    pub labels: Vec<super::attributes::Label>,
    /// The surfaces of the prims attributes are shown on, in the world: what
    /// hides the labels behind them.
    pub occluders: Option<Arc<super::occlusion::Occluders>>,
}

/// Triangles and line segments (curves, points) drawn in a frame at most,
/// copies counted: past it, the heaviest prims are drawn as their boxes, and
/// the Viewer says so. Two thousand copies of a statue of half a million
/// triangles would be a billion a frame; a groom of a million curves, tens of
/// millions of segments.
pub const TRIANGLE_BUDGET: u64 = 20_000_000;

/// Points drawn as dots (the Viewer's Points) at most, every prim's.
pub const POINT_LIMIT: usize = 4_000_000;

/// Each of `points`, placed at `m`, as a dot of the Viewer's Points (as
/// Houdini's are, a dark blue), while `left` lasts.
fn point_dots(dots: &mut Vec<f32>, points: &[[f32; 3]], m: &Mat4, left: &mut usize) {
    let c = super::edit::colour(0.1, 0.2, 0.85, 1.0);
    for p in points.iter().take(*left) {
        dots.extend_from_slice(&m.transform_point3(Vec3::from_array(*p)).to_array());
        dots.extend_from_slice(&c);
        dots.push(3.0);
    }
    *left -= points.len().min(*left);
}

/// What a prim costs to draw once: its triangles, and its curves' and points'
/// line segments.
fn draw_cost(p: &Prim) -> u64 {
    let strands = if crate::strands::has_strands(&p.mesh) {
        crate::strands::segments(&p.mesh)
    } else {
        0
    };
    (p.mesh.indices.len() / 3 + strands) as u64
}

/// A cube from -0.5 to 0.5, as its twelve edges: a box drawn at every copy of
/// what it stands in for, scaled to its bounds, in one draw.
fn unit_box() -> Arc<Geometry> {
    static BOX: std::sync::OnceLock<Arc<Geometry>> = std::sync::OnceLock::new();
    BOX.get_or_init(|| {
        let mut vertices = vec![];
        for k in 0..8 {
            let c = [
                if k & 1 == 0 { -0.5 } else { 0.5 },
                if k & 2 == 0 { -0.5 } else { 0.5 },
                if k & 4 == 0 { -0.5 } else { 0.5 },
            ];
            vertices.extend_from_slice(&c);
            vertices.extend_from_slice(&[0.0, 1.0, 0.0, 0.0, 0.0, super::attributes::white()]);
        }
        let indices = vec![0, 1, 2, 3, 4, 5, 6, 7, 0, 2, 1, 3, 4, 6, 5, 7, 0, 4, 1, 5, 2, 6, 3, 7];
        Arc::new(Geometry { vertices, indices })
    })
    .clone()
}

/// Three unit axes from the origin: a prim drawn as its origin.
fn unit_axes() -> Arc<Geometry> {
    static AXES: std::sync::OnceLock<Arc<Geometry>> = std::sync::OnceLock::new();
    AXES.get_or_init(|| {
        let mut vertices = vec![];
        for p in [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        ] {
            vertices.extend_from_slice(&p);
            vertices.extend_from_slice(&[0.0, 1.0, 0.0, 0.0, 0.0, super::attributes::white()]);
        }
        Arc::new(Geometry {
            vertices,
            indices: (0..6).collect(),
        })
    })
    .clone()
}

/// How each prim is drawn: as the Scene Explorer says, else as the scene says
/// (`model:drawMode`), else as geometry; then, past the triangle budget, the
/// heaviest drawn as geometry are drawn as boxes instead: a prototype's meshes
/// together, as the one box each instance is drawn with. The modes, and what
/// the budget did, to say.
pub fn draw_modes(
    prims: &[Prim],
    hierarchy: &crate::types::SceneHierarchy,
    budget: u64,
) -> (Vec<crate::types::DrawMode>, Option<String>) {
    use crate::types::DrawMode;
    // Render geometry standing in for itself, its mesh perhaps not read: its
    // box, whatever else is chosen.
    let chosen: Vec<Option<DrawMode>> = prims
        .iter()
        .map(|p| {
            // A payload not loaded: the box of its extentsHint, all it has.
            let unloaded = p
                .stage
                .as_ref()
                .and_then(|t| t.node(&p.path))
                .is_some_and(|n| n.unloaded);
            if unloaded || hierarchy.boxes_purpose(crate::core::properties::purpose_of(p)) {
                Some(DrawMode::Bounds)
            } else {
                hierarchy.draw_override(&p.path)
            }
        })
        .collect();
    let mut modes: Vec<DrawMode> = prims
        .iter()
        .zip(&chosen)
        .map(|(p, c)| c.or_else(|| crate::core::properties::draw_mode(p)).unwrap_or_default())
        .collect();
    let cost = |p: &Prim| draw_cost(p) * p.place.copies().max(1) as u64;
    let mut total: u64 = prims
        .iter()
        .zip(&modes)
        .filter(|(_, m)| **m == DrawMode::Default)
        .map(|(p, _)| cost(p))
        .sum();
    if total <= budget {
        return (modes, None);
    }
    let all = total;
    // Geometry chosen in the explorer stays geometry. What may be boxed, a
    // prototype's meshes as one.
    let mut units: Vec<(Vec<usize>, u64)> = vec![];
    let mut unit_of: HashMap<(&str, u32), usize> = HashMap::new();
    for i in (0..prims.len()).filter(|&i| modes[i] == DrawMode::Default && chosen[i].is_none()) {
        let proto = prims[i]
            .instanced_by
            .as_ref()
            .map(|by| (by.instancer.as_str(), by.index));
        let at = match proto {
            Some(k) => *unit_of.entry(k).or_insert_with(|| {
                units.push((vec![], 0));
                units.len() - 1
            }),
            None => {
                units.push((vec![], 0));
                units.len() - 1
            }
        };
        units[at].0.push(i);
        units[at].1 += cost(&prims[i]);
    }
    units.sort_by_key(|u| std::cmp::Reverse(u.1));
    let mut boxed = 0usize;
    for (members, weight) in units {
        if total <= budget {
            break;
        }
        total -= weight;
        for i in members {
            modes[i] = DrawMode::Bounds;
        }
        boxed += 1;
    }
    if boxed == 0 {
        return (modes, None);
    }
    let millions = |n: u64| {
        if n >= 1_000_000_000 {
            format!("{:.1} billion", n as f64 / 1e9)
        } else {
            format!("{:.0} million", n as f64 / 1e6)
        }
    };
    (modes, Some(format!("{} triangles and line segments: {boxed} of the heaviest drawn as boxes, to stay under {} (right-click a row of the Scene Explorer to choose)", millions(all), millions(budget))))
}

/// The box `lo`..`hi` moved by `m`: the box around its eight corners.
fn corners_in(m: Mat4, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    (0..8)
        .map(|k| {
            m.transform_point3(Vec3::new(
                if k & 1 == 0 { lo.x } else { hi.x },
                if k & 2 == 0 { lo.y } else { hi.y },
                if k & 4 == 0 { lo.z } else { hi.z },
            ))
        })
        .fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), c| {
            (a.min(c), b.max(c))
        })
}

/// Geometry made from a `MeshData`, kept while the mesh lives, so a scene
/// rebuilt for a moved playhead or a reopened prim does not rebuild it.
/// Also how many it has made, for the timings.
#[derive(Default)]
pub struct GeometryCache(HashMap<(usize, Kind), (Arc<MeshData>, Arc<Geometry>)>, usize);

/// The mesh Edit Poly is working on, made drawable once and kept while it stays
/// the same: picking polygons on a big model does not build it, or send it to
/// the GPU, again.
fn stage_mesh(mesh: &Arc<crate::core::poly::PolyMesh>) -> Arc<MeshData> {
    use std::sync::{Mutex, Weak};
    static LAST: Mutex<Option<(Weak<crate::core::poly::PolyMesh>, Arc<MeshData>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((w, md)) = last.as_ref() {
        if std::ptr::eq(w.as_ptr(), Arc::as_ptr(mesh)) && w.strong_count() > 0 {
            return md.clone();
        }
    }
    let md = Arc::new(mesh.to_mesh());
    *last = Some((Arc::downgrade(mesh), md.clone()));
    md
}

impl GeometryCache {
    fn get(&mut self, md: &Arc<MeshData>, kind: Kind, used: &mut Vec<(usize, Kind)>) -> Arc<Geometry> {
        let key = (Arc::as_ptr(md) as usize, kind);
        used.push(key);
        match self.0.get(&key) {
            Some((m, g)) if Arc::ptr_eq(m, md) => g.clone(),
            _ => {
                self.1 += 1;
                let g = Arc::new(Geometry::of(md, kind));
                self.0.insert(key, (md.clone(), g.clone()));
                g
            }
        }
    }
    /// Make the geometry of those it does not have yet, in parallel: `get`
    /// then finds it.
    fn make<'a>(&mut self, wanted: impl Iterator<Item = (&'a Arc<MeshData>, Kind)>) {
        use rayon::prelude::*;
        let mut new: Vec<(&Arc<MeshData>, Kind)> = wanted
            .filter(|(md, kind)| {
                !self
                    .0
                    .get(&(Arc::as_ptr(md) as usize, *kind))
                    .is_some_and(|(m, _)| Arc::ptr_eq(m, md))
            })
            .collect();
        new.sort_by_key(|(md, kind)| (Arc::as_ptr(md) as usize, *kind as u8));
        new.dedup_by_key(|(md, kind)| (Arc::as_ptr(md) as usize, *kind as u8));
        let made: Vec<Arc<Geometry>> = new
            .par_iter()
            .map(|(md, kind)| Arc::new(Geometry::of(md, *kind)))
            .collect();
        self.1 += made.len();
        for ((md, kind), g) in new.into_iter().zip(made) {
            self.0.insert((Arc::as_ptr(md) as usize, kind), (md.clone(), g));
        }
    }

    fn keep(&mut self, used: &[(usize, Kind)]) {
        let used: std::collections::HashSet<_> = used.iter().copied().collect();
        self.0.retain(|k, _| used.contains(k));
    }
}

/// An 8-bit sRGB colour as linear light.
pub fn linear(c: [u8; 3]) -> [f32; 3] {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    [f(c[0]), f(c[1]), f(c[2])]
}

/// A 0..1 sRGB colour as linear light.
pub fn linear_f(c: [f32; 3]) -> [f32; 3] {
    let f = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    [f(c[0]), f(c[1]), f(c[2])]
}

fn ink(c: egui::Color32) -> [f32; 3] {
    linear([c.r(), c.g(), c.b()])
}

fn push_instance(out: &mut Vec<f32>, m: &Mat4, colour: [f32; 4], lit: bool) {
    push_instance_with(out, m, colour, [if lit { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]);
}

/// `flags`: lit, colour map, emissive map, cut out (1 or 0 each).
fn push_instance_with(out: &mut Vec<f32>, m: &Mat4, colour: [f32; 4], flags: [f32; 4]) {
    push_instance_shaded(out, m, colour, flags, PLAIN);
}

/// A copy's shading, after its flags: roughness, metallic, transmission, and
/// 1 when a roughness map is read. Room is kept here for channels to come.
type Shade = [f32; 4];

/// No highlight, nothing see-through: what all but a material's surface get.
const PLAIN: Shade = [1.0, 0.0, 0.0, 0.0];
/// A ribbon drawn flat in its colour, unlit, at least this many pixels
/// across (in w): guides and spines among hair.
const AUX: Shade = [0.0, 0.0, 0.0, 3.0];

fn push_instance_shaded(out: &mut Vec<f32>, m: &Mat4, colour: [f32; 4], flags: [f32; 4], shade: Shade) {
    out.extend_from_slice(&m.to_cols_array());
    out.extend_from_slice(&colour);
    out.extend_from_slice(&flags);
    out.extend_from_slice(&shade);
}

/// What a look draws as: its colour (alpha the opacity, less where light goes
/// through), its flags' shading, and whether it is drawn see-through.
/// Transmission tints the colour towards the transmission colour and lets
/// the background through: a quick glass, not a refraction.
pub fn look_draw(l: &crate::types::Look, roughness_map: bool) -> ([f32; 4], Shade, bool) {
    let t = l.transmission.clamp(0.0, 1.0);
    let base = linear_f(l.color);
    let tint = linear_f(l.transmission_color);
    let c = [0, 1, 2].map(|i| base[i] + (tint[i] - base[i]) * t);
    let alpha = l.opacity.clamp(0.0, 1.0) * (1.0 - 0.75 * t);
    let shade = [
        l.roughness.clamp(0.0, 1.0),
        l.metallic.clamp(0.0, 1.0),
        t,
        roughness_map as u8 as f32,
    ];
    ([c[0], c[1], c[2], alpha], shade, alpha < 0.999)
}

fn push_lines(out: &mut Vec<f32>, points: &[[f32; 3]], pairs: &[u32], at: &Mat4, colour: [f32; 4]) {
    for &i in pairs {
        let p = at.transform_point3(Vec3::from_array(points[i as usize]));
        out.extend_from_slice(&[p.x, p.y, p.z]);
        out.extend_from_slice(&colour);
    }
}

/// What the Viewer reads to build its scene.
pub struct Inputs<'a> {
    pub graph: &'a crate::node_graph::NodeGraphState,
    pub subnets: &'a crate::ice::IceGraphStore,
    pub hierarchy: &'a crate::types::SceneHierarchy,
    pub time: f64,
    /// Isolate: only these, and what is below them, drawn. Empty: all.
    pub isolate: &'a [String],
    /// A Paint operator's channel, coloured on the prims it painted.
    pub paint: Option<&'a super::paint::PaintShow>,
    /// Curves coloured point by point (Visualise Mask, say), in place of
    /// their own colour.
    pub strands: Option<&'a StrandColours>,
    /// Curves an operator works from (guides, clump spines): bright flat
    /// ribbons a few pixels wide.
    pub aux: Option<&'a super::groom_mask::AuxCurves>,
    /// What the Viewer's Show menu shows.
    pub show: super::Show,
}

/// Curves coloured point by point, by prim path: linear colours, one per
/// control point. `key` changes whenever they do.
#[derive(Clone, Default)]
pub struct StrandColours {
    pub prims: std::collections::HashMap<String, Arc<Vec<[f32; 4]>>>,
    pub key: u64,
}

pub fn build(input: &Inputs, cache: &mut GeometryCache, generation: u64) -> Scene {
    let _t = crate::timings::span("viewer: build the scene to draw");
    let mode = crate::viewport::display::mode();
    let bg = crate::theme::viewport_bg();
    let mut s = Scene {
        generation,
        ..Default::default()
    };
    let mut used = vec![];

    // The ground grid, faint over the background, and the axes.
    let grid = {
        let (g, b) = (linear([89, 89, 89]), linear(bg));
        [
            b[0] * 0.4 + g[0] * 0.6,
            b[1] * 0.4 + g[1] * 0.6,
            b[2] * 0.4 + g[2] * 0.6,
            1.0,
        ]
    };
    for i in 0..=20 {
        let p = i as f32 - 10.0;
        for (a, b) in [([p, 0.0, -10.0], [p, 0.0, 10.0]), ([-10.0, 0.0, p], [10.0, 0.0, p])] {
            s.lines.extend_from_slice(&a);
            s.lines.extend_from_slice(&grid);
            s.lines.extend_from_slice(&b);
            s.lines.extend_from_slice(&grid);
        }
    }
    for (dir, c) in [
        ([1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0]),
        ([0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]),
    ] {
        s.lines.extend_from_slice(&[0.0, 0.0, 0.0]);
        s.lines.extend_from_slice(&c);
        s.lines.extend_from_slice(&dir);
        s.lines.extend_from_slice(&c);
    }

    let graph = input.graph;
    let subnets = input.subnets;
    // ICE operators kept by what their graphs compute now: one changed this
    // frame cooks again.
    graph.know_ice(subnets);
    let eval_subnet =
        |sid: crate::types::IceGraphId, mesh: &crate::core::geo::Geo, template: &[crate::ice::Reference]| {
            subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, template))
                .unwrap_or_else(|| mesh.clone())
        };

    // Skeletons at the playhead, over everything: bones from joint to
    // joint, a small tripod at each root, a ball at each joint.
    for clip in graph.display_clips().into_iter().filter(|_| input.show.bones) {
        skeleton(&mut s.top, &clip, input.time);
    }

    // Meshes bound to a skeleton, posed at the playhead.
    let skin_colour = {
        let c = linear_f([0.55, 0.62, 0.7]);
        [c[0], c[1], c[2], 1.0]
    };
    for clip in graph.display_clips().into_iter().filter(|_| input.show.bones) {
        let Some(skin) = &clip.skin else { continue };
        let (pos, nrm) = skin.deformed(&clip.world_pose(clip.index_at(input.time)));
        let mut md = MeshData {
            vertices: pos.iter().map(|p| p.to_array()).collect(),
            normals: nrm.iter().map(|n| n.to_array()).collect(),
            ..Default::default()
        };
        for f in &skin.faces {
            md.indices.extend([f[0], f[1], f[2]]);
            if !crate::core::anim::SkinMesh::is_tri(f) {
                md.indices.extend([f[0], f[2], f[3]]);
            }
        }
        let mut inst = vec![];
        push_instance(&mut inst, &Mat4::IDENTITY, skin_colour, true);
        s.meshes.push(MeshDraw {
            geometry: Arc::new(Geometry::of(&md, Kind::Surface)),
            instances: inst,
            blend: false,
            edges: false,
            ribbon: false,
            material: None,
        });
    }

    // A selected Edit Poly node shows the mesh being edited, the selected
    // polygons tinted.
    let stage = crate::modelling::stage(graph, &eval_subnet);
    if let Some(hl) = stage.as_ref().and_then(crate::modelling::highlight_mesh) {
        let mut inst = vec![];
        push_instance(&mut inst, &Mat4::IDENTITY, [1.0, 0.05, 0.02, 0.45], false);
        s.meshes.push(MeshDraw {
            geometry: Arc::new(Geometry::of(&hl, Kind::Surface)),
            instances: inst,
            blend: true,
            edges: false,
            ribbon: false,
            material: None,
        });
    }

    // A selected Wrap Landmarks node shows its Base and its Scan side by
    // side, its pairs over them (`landmarks`).
    let marking = super::landmarks::marking(graph, &eval_subnet);
    let packed = if let Some(m) = &marking {
        Some(super::landmarks::scene(m))
    } else if stage.is_none() {
        let _t = crate::timings::span("viewer: cook the graph");
        // Curves hidden: grooms left out, so combing guides or spines is
        // quick; shown again, the groom is worked out with them.
        let _light = crate::core::groom_ice::Light::new(!input.show.curves);
        graph.evaluate_for_viewport_packed(&eval_subnet)
    } else {
        None
    };
    // Isolated: what is at or below the prims isolated.
    let packed = match packed {
        Some(EvalResult::Named(prims)) if !input.isolate.is_empty() => Some(EvalResult::Named(
            prims
                .into_iter()
                .filter(|p| {
                    input
                        .isolate
                        .iter()
                        .any(|i| p.path == *i || p.path.starts_with(&format!("{}/", i.trim_end_matches('/'))))
                })
                .collect(),
        )),
        other => other,
    };
    // A material viewed on its own: a sphere wearing it.
    let packed = match packed {
        Some(EvalResult::Material(m)) => Some(crate::core::material::preview(&m)),
        other => other,
    };
    let surface_grey = {
        let c = linear_f([0.6, 0.6, 0.6]);
        [c[0], c[1], c[2], 1.0]
    };
    // Hidden Line and Wireframe's wires: near white on Light's mid grey, a
    // mid grey on the dark themes' dark grey (white glares on it).
    let wire_ink = {
        let c = ink(if crate::theme::viewport_bg()[0] < 100 {
            egui::Color32::from_gray(150)
        } else {
            crate::theme::c(225, 225, 225)
        });
        [c[0], c[1], c[2], 1.0]
    };
    // The wireframe over Shaded and Textured: a dark grey, as Houdini's.
    let over_ink = {
        let c = linear_f([0.16, 0.16, 0.17]);
        [c[0], c[1], c[2], 1.0]
    };
    let wire_over = crate::viewport::display::wire_over()
        && matches!(
            mode,
            DisplayMode::Shaded | DisplayMode::Textured | DisplayMode::RandomId
        );
    let mut points_left = if crate::viewport::display::points() {
        POINT_LIMIT
    } else {
        0
    };
    // Under the dots attributes colour, drawn after them.
    let mut dotted: Vec<f32> = vec![];
    // The selected prims' wireframe, in the selection's colour, in every mode.
    let [r, g, b] = super::edit::selection();
    let selected_ink = super::edit::colour(r, g, b, 1.0);
    let selected = input.hierarchy.selected_set();
    let bg_lin = {
        let c = linear(bg);
        [c[0], c[1], c[2], 1.0]
    };

    match packed {
        Some(EvalResult::Named(prims)) => {
            // Cameras: kept to be looked through, drawn as a pyramid to their
            // gate, but for the one looked through.
            let looked = super::camera::looking_through();
            let cam_ink = {
                let c = ink(crate::theme::c(225, 215, 140));
                [c[0], c[1], c[2], 1.0]
            };
            for p in prims.iter().filter(|p| !crate::core::properties::invisible(p)) {
                let (Some(l), Some(world)) = (&p.light, p.place.matrices().first()) else {
                    continue;
                };
                if l.kind != crate::core::light::LightType::Dome {
                    s.lights_seen.insert(p.path.clone());
                    let (_, r, t) = world.to_scale_rotation_translation();
                    s.cameras.push((
                        p.path.clone(),
                        Mat4::from_rotation_translation(r, t),
                        crate::core::camera::Camera::of_light(l),
                    ));
                }
            }
            for p in prims.iter().filter(|p| !crate::core::properties::invisible(p)) {
                let (Some(c), Some(world)) = (&p.camera, p.place.matrices().first()) else {
                    continue;
                };
                s.cameras.push((p.path.clone(), *world, (**c).clone()));
                if looked.as_deref() == Some(p.path.as_str()) {
                    continue;
                }
                for [a, b] in c.glyph(*world) {
                    s.lines.extend_from_slice(&a.to_array());
                    s.lines.extend_from_slice(&cam_ink);
                    s.lines.extend_from_slice(&b.to_array());
                    s.lines.extend_from_slice(&cam_ink);
                }
            }
            // Lights: their shapes, in their colour (see `Light::glyph`).
            for p in prims.iter().filter(|p| !crate::core::properties::invisible(p)) {
                let (Some(l), Some(world)) = (&p.light, p.place.matrices().first()) else {
                    continue;
                };
                let c = linear_f(l.tint());
                let col = [c[0], c[1], c[2], 1.0];
                for [a, b] in l.glyph(*world) {
                    s.light_lines.extend_from_slice(&a.to_array());
                    s.light_lines.extend_from_slice(&col);
                    s.light_lines.extend_from_slice(&b.to_array());
                    s.light_lines.extend_from_slice(&col);
                }
            }
            // Volumes: the box around their grids.
            let cloud = [0.55, 0.75, 0.95, 1.0];
            for p in prims.iter().filter(|p| !crate::core::properties::invisible(p)) {
                let (Some(v), Some(world)) = (&p.volume, p.place.matrices().first()) else {
                    continue;
                };
                for [a, b] in v.glyph(*world) {
                    s.lines.extend_from_slice(&a.to_array());
                    s.lines.extend_from_slice(&cloud);
                    s.lines.extend_from_slice(&b.to_array());
                    s.lines.extend_from_slice(&cloud);
                }
            }
            // Purposes the Scene Explorer's toggles leave out are not drawn;
            // render geometry without a proxy, while render is hidden, is
            // drawn as its box (`draw_modes`).
            let filtered = crate::timings::span("viewer: which prims are drawn");
            let prims: Vec<Prim> = prims
                .into_iter()
                // Its purpose, or the one it inherits from a prim above it.
                .filter(|p| {
                    let purpose = crate::core::properties::purpose_of(p);
                    purpose == Purpose::Default
                        || input.hierarchy.draws_purpose(purpose)
                        || input.hierarchy.boxes_purpose(purpose)
                })
                // Set invisible, on itself or on a prim above it.
                .filter(|p| !crate::core::properties::invisible(p))
                // A point instancer is drawn by its prototypes, at its points.
                .filter(|p| p.instancing.is_none())
                // What the Viewer's Show menu hides.
                .filter(|p| input.show.prim(p))
                // A material is worn, not drawn; a camera is drawn above; a render
                // prim is not drawn.
                .filter(|p| p.is_geometry())
                .collect();
            drop(filtered);
            // Closed prims of a composed stage: the box around what is below.
            let prims = if prims.iter().any(|p| p.stage.is_some()) {
                let (shown, boxes) = {
                    let _t = crate::timings::span("viewer: boxes for closed prims");
                    crate::viewport::bounds::split(prims, input.hierarchy)
                };
                let (points, pairs) = crate::viewport::bounds::box_lines(&boxes);
                let c = ink(crate::theme::c(200, 200, 200));
                push_lines(&mut s.lines, &points, &pairs, &Mat4::IDENTITY, [c[0], c[1], c[2], 1.0]);
                shown
            } else {
                prims
            };
            // A skin operator viewed: its weights painted on the geometry
            // (`core::rig::view`).
            let painting = graph
                .display_source()
                .and_then(|id| graph.nodes.iter().find(|n| n.id == id))
                .is_some_and(|n| {
                    !n.bypassed
                        && matches!(
                            n.node_type,
                            crate::types::NodeType::HardBind
                                | crate::types::NodeType::Envelope { .. }
                                | crate::types::NodeType::DeltaMush { .. }
                                | crate::types::NodeType::BakeWeights { .. }
                                | crate::types::NodeType::RigidBind { .. }
                        )
                });
            let prims = if painting {
                let shown = crate::core::rig::view::shown();
                let mut left = vec![];
                for p in prims {
                    match crate::core::rig::view::painted_kept(&p, shown.as_deref()) {
                        Some(pieces) => {
                            for (md, c) in pieces.iter() {
                                let l = linear_f(*c);
                                let mut inst = vec![];
                                push_instance(&mut inst, &Mat4::IDENTITY, [l[0], l[1], l[2], 1.0], true);
                                s.meshes.push(MeshDraw {
                                    geometry: cache.get(md, Kind::Surface, &mut used),
                                    instances: inst,
                                    blend: false,
                                    edges: false,
                                    ribbon: false,
                                    material: None,
                                });
                            }
                        }
                        None => left.push(p),
                    }
                }
                left
            } else {
                prims
            };
            // How each is drawn: geometry, its box or its origin.
            let (modes, notice) = {
                let _t = crate::timings::span("viewer: how each prim is drawn");
                draw_modes(&prims, input.hierarchy, TRIANGLE_BUDGET)
            };
            let grouping = crate::timings::span(format!("viewer: {} prims into draws", prims.len()));
            s.notice = notice;
            // Attributes shown (the Viewer's Attributes menu): those that
            // colour a mesh draw it in their colours, in place of its own
            // (not in Wireframe, which draws no surface).
            let surfaces = mode != DisplayMode::Wireframe;
            let mut attribute_strands = std::collections::HashMap::new();
            let mut coloured = shown_attributes(
                &mut s,
                &prims,
                &modes,
                input.hierarchy.selected_set(),
                surfaces,
                &mut attribute_strands,
            );
            if let Some(show) = input.paint.filter(|_| surfaces) {
                coloured.extend(painted(&mut s, &prims, &modes, show));
            }
            let standin_ink = {
                let c = ink(crate::theme::c(215, 215, 215));
                [c[0], c[1], c[2], 1.0]
            };
            let (mut boxes, mut axes): (Vec<f32>, Vec<f32>) = (vec![], vec![]);
            // Every primitive drawn at each of its placements; copies of
            // one mesh share it. In Textured mode a primitive takes its
            // material: colour and opacity, colour and emissive textures,
            // cut out by the colour texture's alpha where it says so.
            #[derive(Clone, Copy, PartialEq, Eq, Hash)]
            struct Key {
                mesh: usize,
                kind: Kind,
                look: usize,
                blend: bool,
            }
            let mut groups: Vec<(Key, Arc<MeshData>, Vec<f32>, Option<usize>)> = vec![];
            // Where each key's group is: thousands of prims find theirs at once.
            let mut group_of: HashMap<Key, usize> = HashMap::new();
            let mut looks: Vec<(usize, usize)> = vec![];
            // A box around `lo`..`hi`, or axes at the origin sized to it.
            let standin = |draw: crate::types::DrawMode, lo: Vec3, hi: Vec3| {
                if draw == crate::types::DrawMode::Bounds {
                    (
                        true,
                        Mat4::from_scale_rotation_translation(
                            (hi - lo).max(Vec3::splat(1e-4)),
                            glam::Quat::IDENTITY,
                            (lo + hi) * 0.5,
                        ),
                    )
                } else {
                    (
                        false,
                        Mat4::from_scale(Vec3::splat(((hi - lo).length() * 0.25).max(0.05))),
                    )
                }
            };
            // A prototype's meshes drawn as stand-ins: one box (or origin)
            // around them all, in the prototype's space, at each instance.
            // The prototype, the box, and a member to place it by.
            let mut protos: Vec<((&str, u32, crate::types::DrawMode), Vec3, Vec3, usize)> = vec![];
            for (i, (p, draw)) in prims.iter().zip(&modes).enumerate() {
                let identity = [Mat4::IDENTITY];
                let places: &[Mat4] = if p.place.is_placed() {
                    p.place.matrices()
                } else {
                    &identity
                };
                // Its box, or axes at its origin, at every copy: one draw for all.
                if *draw != crate::types::DrawMode::Default {
                    let Some((lo, hi)) = crate::viewport::bounds::local_bounds(&p.mesh) else {
                        continue;
                    };
                    s.standins.insert(p.path.clone());
                    if let Some(by) = p.instanced_by.as_ref().filter(|_| p.place.is_placed()) {
                        let (a, b) = corners_in(by.inside, lo, hi);
                        let key = (by.instancer.as_str(), by.index, *draw);
                        match protos.iter_mut().find(|x| x.0 == key) {
                            Some(x) => {
                                x.1 = x.1.min(a);
                                x.2 = x.2.max(b);
                            }
                            None => protos.push((key, a, b, i)),
                        }
                        continue;
                    }
                    let (is_box, local) = standin(*draw, lo, hi);
                    let out = if is_box { &mut boxes } else { &mut axes };
                    for m in places {
                        push_instance_with(out, &(*m * local), standin_ink, [0.0; 4]);
                    }
                    continue;
                }
                for m in places {
                    point_dots(&mut dotted, &p.mesh.vertices, m, &mut points_left);
                    point_dots(&mut dotted, &p.mesh.curve_points, m, &mut points_left);
                }
                let look = p.look.as_deref().filter(|_| mode == DisplayMode::Textured);
                let mut add = |kind: Kind,
                               colour: [f32; 4],
                               flags: [f32; 4],
                               shade: Shade,
                               look_key: usize,
                               material: Option<usize>,
                               blend: bool| {
                    let key = Key {
                        mesh: Arc::as_ptr(&p.mesh) as usize,
                        kind,
                        look: look_key,
                        blend,
                    };
                    let at = *group_of.entry(key).or_insert_with(|| {
                        groups.push((key, p.mesh.clone(), vec![], material));
                        groups.len() - 1
                    });
                    for m in places {
                        push_instance_shaded(&mut groups[at].2, m, colour, flags, shade);
                    }
                };
                let is_selected = !selected.is_empty()
                    && super::attributes::in_scope(super::attributes::Scope::Selected, &p.path, selected);
                // Curves coloured point by point: drawn in those colours.
                // (Visualise Mask's first, else the attribute shown.)
                let strand_colours = input
                    .strands
                    .and_then(|s| s.prims.get(&p.path))
                    .or_else(|| attribute_strands.get(&p.path))
                    .filter(|c| c.len() == p.mesh.curve_points.len() && !p.mesh.curve_counts.is_empty());
                let hair = crate::viewport::display::hair_look();
                let as_ribbons = crate::viewport::display::curve_shading()
                    && !matches!(mode, DisplayMode::HiddenLine | DisplayMode::Wireframe)
                    && !p.mesh.curve_counts.is_empty();
                if let Some(colours) = strand_colours {
                    let mut instances = vec![];
                    let identity = [Mat4::IDENTITY];
                    let places: &[Mat4] = if p.place.is_placed() {
                        p.place.matrices()
                    } else {
                        &identity
                    };
                    for m in places {
                        if as_ribbons {
                            push_instance_shaded(&mut instances, m, [1.0; 4], [1.0, 0.0, 0.0, 0.0], hair.shade());
                        } else {
                            push_instance(&mut instances, m, [1.0; 4], false);
                        }
                    }
                    s.meshes.push(MeshDraw {
                        geometry: Arc::new(if as_ribbons {
                            Geometry::ribbons(&p.mesh, Some(colours))
                        } else {
                            Geometry::coloured_strands(&p.mesh, colours)
                        }),
                        instances,
                        blend: false,
                        edges: !as_ribbons,
                        ribbon: as_ribbons,
                        material: None,
                    });
                } else if crate::strands::has_strands(&p.mesh) {
                    // Curves and points, as lines, at every copy.
                    let c = match look {
                        _ if is_selected => selected_ink,
                        Some(l) => {
                            let c = linear_f(l.color);
                            [c[0], c[1], c[2], 1.0]
                        }
                        None => {
                            let c = ink(crate::theme::c(205, 205, 205));
                            [c[0], c[1], c[2], 1.0]
                        }
                    };
                    if as_ribbons {
                        // The hair's colour (Settings > Viewer), its look's,
                        // or the selection's.
                        let c = match look {
                            _ if is_selected => selected_ink,
                            Some(_) => c,
                            None => {
                                let h = linear_f(hair.colour);
                                [h[0], h[1], h[2], 1.0]
                            }
                        };
                        add(Kind::Ribbons, c, [1.0, 0.0, 0.0, 0.0], hair.shade(), 0, None, false);
                    } else {
                        add(Kind::Strands, c, [0.0; 4], PLAIN, 0, None, false);
                    }
                }
                if p.mesh.vertices.is_empty() {
                    continue;
                }
                if is_selected {
                    add(Kind::Edges, selected_ink, [0.0; 4], PLAIN, 0, None, false);
                } else if matches!(mode, DisplayMode::HiddenLine | DisplayMode::Wireframe) {
                    add(Kind::Edges, wire_ink, [0.0; 4], PLAIN, 0, None, false);
                } else if wire_over {
                    add(Kind::Edges, over_ink, [0.0; 4], PLAIN, 0, None, false);
                }
                match (mode, look) {
                    (DisplayMode::Wireframe, _) => {}
                    _ if coloured.contains(&p.path) => {}
                    (DisplayMode::HiddenLine, _) => add(Kind::Surface, bg_lin, [0.0; 4], PLAIN, 0, None, false),
                    (DisplayMode::RandomId, _) => add(
                        Kind::Surface,
                        random_id(&p.path),
                        [1.0, 0.0, 0.0, 0.0],
                        PLAIN,
                        0,
                        None,
                        false,
                    ),
                    (_, Some(l)) => {
                        let look_key = l as *const crate::types::Look as usize;
                        let material = match looks.iter().find(|(k, _)| *k == look_key) {
                            Some((_, m)) => *m,
                            None => {
                                let map = |path: &Option<std::path::PathBuf>| {
                                    path.as_ref().and_then(|p| {
                                        if crate::viewport::bake::is_baked(p) {
                                            crate::viewport::bake::request(p)
                                        } else {
                                            crate::viewport::textures::request(p).map(|d| (p.clone(), d))
                                        }
                                    })
                                };
                                s.materials.push(Material {
                                    colour: map(&l.color_map),
                                    emissive: map(&l.emissive_map),
                                    roughness: map(&l.roughness_map),
                                });
                                looks.push((look_key, s.materials.len() - 1));
                                s.materials.len() - 1
                            }
                        };
                        let m = &s.materials[material];
                        let has_colour = m.colour.is_some();
                        let cut = l.cutout && m.colour.as_ref().is_some_and(|(_, d)| d.has_alpha);
                        let flags = [
                            1.0,
                            has_colour as u8 as f32,
                            m.emissive.is_some() as u8 as f32,
                            cut as u8 as f32,
                        ];
                        let (colour, shade, blend) = look_draw(l, m.roughness.is_some());
                        let kind = if has_colour || m.emissive.is_some() || m.roughness.is_some() {
                            Kind::Textured
                        } else {
                            Kind::Surface
                        };
                        add(kind, colour, flags, shade, look_key, Some(material), blend);
                    }
                    _ => add(Kind::Surface, surface_grey, [1.0, 0.0, 0.0, 0.0], PLAIN, 0, None, false),
                }
            }
            // A member's copies are each instance's matrix then its place in
            // the prototype: undone, they are where the instances are.
            for ((_, _, draw), lo, hi, i) in protos {
                let p = &prims[i];
                let Some(by) = p.instanced_by.as_ref() else { continue };
                let (is_box, local) = standin(draw, lo, hi);
                let back = by.inside.inverse() * local;
                let out = if is_box { &mut boxes } else { &mut axes };
                for m in p.place.matrices() {
                    push_instance_with(out, &(*m * back), standin_ink, [0.0; 4]);
                }
            }
            drop(grouping);
            let made_before = cache.1;
            let mut drawable = crate::timings::span("viewer: drawable geometry");
            // What is new (a deforming mesh, at each frame) made on every core.
            cache.make(groups.iter().map(|g| (&g.1, g.0.kind)));
            for (key, md, instances, material) in groups {
                let geometry = cache.get(&md, key.kind, &mut used);
                s.meshes.push(MeshDraw {
                    geometry,
                    instances,
                    blend: key.blend,
                    edges: matches!(key.kind, Kind::Edges | Kind::Strands),
                    ribbon: key.kind == Kind::Ribbons,
                    material,
                });
            }
            drawable.note(format!("{} made again, the rest kept", cache.1 - made_before));
            drop(drawable);
            // Guides and spines shown by the operator selected: flat, bright,
            // a few pixels wide, among the rest.
            if let Some(a) = input.aux {
                let mut instances = vec![];
                push_instance_shaded(&mut instances, &Mat4::IDENTITY, [1.0; 4], [1.0, 0.0, 0.0, 0.0], AUX);
                s.meshes.push(MeshDraw {
                    geometry: Arc::new(Geometry::ribbons(&a.mesh, Some(&a.colours))),
                    instances,
                    blend: false,
                    edges: false,
                    ribbon: true,
                    material: None,
                });
            }
            for (geometry, instances) in [(unit_box(), boxes), (unit_axes(), axes)] {
                if !instances.is_empty() {
                    s.meshes.push(MeshDraw {
                        geometry,
                        instances,
                        blend: false,
                        edges: true,
                        ribbon: false,
                        material: None,
                    });
                }
            }
        }
        other => {
            // With a clip kept out of a collider, the collider is drawn too,
            // see-through so the character shows inside it.
            let collider = if stage.is_none() && matches!(other, Some(EvalResult::Anim(_))) {
                graph.display_collider()
            } else {
                None
            };
            let ghostly = collider.is_some();
            let shown: Option<Arc<MeshData>> = match (&stage, collider) {
                (Some(st), _) => Some(stage_mesh(&st.mesh)),
                (None, Some(c)) => Some(c),
                (None, None) => other.map(|r| Arc::new(r.into_mesh())),
            };
            if let Some(md) = shown {
                point_dots(&mut dotted, &md.vertices, &Mat4::IDENTITY, &mut points_left);
                point_dots(&mut dotted, &md.curve_points, &Mat4::IDENTITY, &mut points_left);
                if crate::strands::has_strands(&md) {
                    let c = ink(crate::theme::c(205, 205, 205));
                    let mut inst = vec![];
                    push_instance(&mut inst, &Mat4::IDENTITY, [c[0], c[1], c[2], 1.0], false);
                    let geometry = cache.get(&md, Kind::Strands, &mut used);
                    s.meshes.push(MeshDraw {
                        geometry,
                        instances: inst,
                        blend: false,
                        edges: true,
                        ribbon: false,
                        material: None,
                    });
                }
                if !md.vertices.is_empty() {
                    let wire = match mode {
                        DisplayMode::HiddenLine | DisplayMode::Wireframe => Some(wire_ink),
                        _ if wire_over => Some(over_ink),
                        _ => None,
                    };
                    if let Some(ink) = wire {
                        let mut inst = vec![];
                        push_instance(&mut inst, &Mat4::IDENTITY, ink, false);
                        let geometry = cache.get(&md, Kind::Edges, &mut used);
                        s.meshes.push(MeshDraw {
                            geometry,
                            instances: inst,
                            blend: false,
                            edges: true,
                            ribbon: false,
                            material: None,
                        });
                    }
                    let surface = match mode {
                        DisplayMode::Wireframe => None,
                        DisplayMode::HiddenLine => Some((bg_lin, false, false)),
                        _ if ghostly => Some((
                            {
                                let c = linear_f([0.62, 0.66, 0.72]);
                                [c[0], c[1], c[2], 0.32]
                            },
                            true,
                            true,
                        )),
                        _ => Some((surface_grey, true, false)),
                    };
                    if let Some((colour, lit, blend)) = surface {
                        let mut inst = vec![];
                        push_instance(&mut inst, &Mat4::IDENTITY, colour, lit);
                        let geometry = cache.get(&md, Kind::Surface, &mut used);
                        s.meshes.push(MeshDraw {
                            geometry,
                            instances: inst,
                            blend,
                            edges: false,
                            ribbon: false,
                            material: None,
                        });
                    }
                }
            }
        }
    }
    s.dots.splice(0..0, dotted);
    ghosts(&mut s, graph, &eval_subnet, input.time, cache, &mut used);
    cache.keep(&used);
    s
}

/// The attributes the Viewer's Attributes menu shows, on the prims drawn as
/// geometry in its scope, into `s`: a coloured surface (a mesh drawn in place
/// of its own), coloured points, lines, labels; what a limit left out in its
/// notice. The meshes drawn coloured, by path.
fn shown_attributes(
    s: &mut Scene,
    prims: &[Prim],
    modes: &[crate::types::DrawMode],
    selected: &std::collections::HashSet<String>,
    surfaces: bool,
    strands: &mut std::collections::HashMap<String, Arc<Vec<[f32; 4]>>>,
) -> std::collections::HashSet<String> {
    use super::attributes as at;
    use crate::core::geo_mesh::GeoMesh;
    let mut coloured = std::collections::HashSet::new();
    let settings = at::settings();
    let shown: Vec<at::Shown> = settings.shown().cloned().collect();
    if shown.is_empty() {
        return coloured;
    }
    let _t = crate::timings::span("viewer: attributes shown");
    let picked: Vec<(&Prim, crate::core::geo::Geo)> = prims
        .iter()
        .zip(modes)
        .filter(|(p, draw)| {
            **draw == crate::types::DrawMode::Default && at::in_scope(settings.scope, &p.path, selected)
        })
        .map(|(p, _)| {
            (
                p,
                p.geo
                    .as_deref()
                    .cloned()
                    .unwrap_or_else(|| crate::core::geo::Geo::from_mesh(&p.mesh)),
            )
        })
        .collect();
    if picked.is_empty() {
        let why = match settings.scope {
            at::Scope::Selected => "Attributes: select the prims to show them on (or show them on All)",
            at::Scope::All => "Attributes: no prim drawn has them",
        };
        s.notice = Some(why.into());
        return coloured;
    }
    let ranges = at::ranges(&shown, picked.iter().map(|(_, g)| g));
    let mut occluding: Vec<[Vec3; 3]> = vec![];
    let mut budget = (at::LINE_LIMIT, at::LABEL_LIMIT);
    let mut triangles = 0usize;
    let mut left_out: Vec<String> = vec![];
    for (p, geo) in &picked {
        let identity = [Mat4::IDENTITY];
        let places: &[Mat4] = if p.place.is_placed() {
            p.place.matrices()
        } else {
            &identity
        };
        let d = at::drawn(geo, &shown, &ranges, places, &mut budget);
        if let Some(corners) = d.corners.filter(|_| surfaces) {
            let cost = corners.len() * places.len();
            if triangles + cost > at::COLOURED_LIMIT {
                left_out.push(format!("{}: past {} coloured corners", p.path, at::COLOURED_LIMIT));
            } else {
                triangles += cost;
                let mut instances = vec![];
                for m in places {
                    push_instance(&mut instances, m, [1.0; 4], true);
                }
                s.meshes.push(MeshDraw {
                    geometry: Arc::new(Geometry::coloured(geo, &corners)),
                    instances,
                    blend: false,
                    edges: false,
                    ribbon: false,
                    material: None,
                });
                coloured.insert(p.path.clone());
            }
        }
        if let Some(c) = d.strands {
            strands.insert(p.path.clone(), Arc::new(c));
        }
        s.dots.extend(d.dots);
        s.lines.extend(d.lines);
        // Its surface hides the labels behind it.
        for m in places {
            if occluding.len() <= at::OCCLUDER_LIMIT {
                occluding.extend(at::world_triangles(geo, m));
            }
        }
        s.labels.extend(d.labels);
        left_out.extend(d.left_out);
    }
    // A float that is one value everywhere: a flat colour, said.
    for (a, r) in shown.iter().zip(&ranges) {
        if let Some((lo, _)) = r.filter(|(lo, hi)| lo == hi && a.min.is_none() && a.max.is_none()) {
            left_out.push(format!("{}: all {lo}", a.name));
        }
    }
    if !s.labels.is_empty() {
        if occluding.len() > at::OCCLUDER_LIMIT {
            left_out.push(format!(
                "labels behind surfaces shown: past {} triangles",
                at::OCCLUDER_LIMIT
            ));
            occluding.clear();
        }
        s.occluders = Some(Arc::new(super::occlusion::Occluders::new(occluding)));
    }
    left_out.dedup();
    if !left_out.is_empty() {
        let mut text = s.notice.take().map(|n| format!("{n}\n")).unwrap_or_default();
        text.push_str(&format!("Attributes: {}", left_out.join("; ")));
        s.notice = Some(text);
    }
    coloured
}

/// The selected Paint operator's channel on the prims it painted, drawn in
/// place of their own surfaces: a float through its ramp, an ID in its
/// palette. Those whose points are not the ones painted are left as they are.
fn painted(
    s: &mut Scene,
    prims: &[Prim],
    modes: &[crate::types::DrawMode],
    show: &super::paint::PaintShow,
) -> std::collections::HashSet<String> {
    let mut done = std::collections::HashSet::new();
    for (p, mode) in prims.iter().zip(modes) {
        if *mode != crate::types::DrawMode::Default {
            continue;
        }
        let Some((values, levels)) = show.prims.get(&p.path) else {
            continue;
        };
        let geo = crate::core::paint::geo_of(p);
        let crate::core::geo::Topology::Mesh { indices, .. } = &geo.topology else {
            continue;
        };
        let per_point = |values: &[f32]| -> Vec<[f32; 4]> {
            indices
                .iter()
                .map(|&i| super::paint::colour(values[i as usize], show.kind))
                .collect()
        };
        // Mesh Colors: each polygon drawn as its grid of samples. Values kept
        // for other points (the prim came in remodelled): what the operator
        // put out, its Mesh Colors or its point attribute.
        let kept = match levels {
            Some(levels) => mesh_colors_of(&geo, values, levels).map(|m| sample_geometry(&geo, &m, show.kind)),
            None if values.len() == geo.point_count() => Some(Geometry::coloured(&geo, &per_point(values))),
            None => None,
        };
        let geometry = match kept {
            Some(drawn) => drawn,
            None => match geo.mesh_colors(&show.channel) {
                Some(m) => sample_geometry(&geo, m, show.kind),
                None => match geo
                    .attr(crate::core::geo::Context::Point, &show.channel)
                    .map(|a| &a.column)
                {
                    Some(crate::core::geo::Column::Float(v)) if v.len() == geo.point_count() => {
                        Geometry::coloured(&geo, &per_point(v))
                    }
                    Some(crate::core::geo::Column::Int(v)) if v.len() == geo.point_count() => {
                        let v: Vec<f32> = v.iter().map(|&x| x as f32).collect();
                        Geometry::coloured(&geo, &per_point(&v))
                    }
                    _ => continue,
                },
            },
        };
        let identity = [Mat4::IDENTITY];
        let places: &[Mat4] = if p.place.is_placed() {
            p.place.matrices()
        } else {
            &identity
        };
        let mut instances = vec![];
        for m in places {
            push_instance(&mut instances, m, [1.0; 4], true);
        }
        s.meshes.push(MeshDraw {
            geometry: Arc::new(geometry),
            instances,
            blend: false,
            edges: false,
            ribbon: false,
            material: None,
        });
        done.insert(p.path.clone());
    }
    done
}

/// `values`, a value per sample at `levels`, as Mesh Colors of `geo`: `None`
/// when they are not of its polygons.
fn mesh_colors_of(
    geo: &crate::core::geo::Geo,
    values: &Arc<Vec<f32>>,
    levels: &Arc<Vec<u8>>,
) -> Option<xms_geo::mesh_colors::MeshColors> {
    let layout = xms_geo::mesh_colors::Layout::new(&geo.topology, geo.point_count(), levels.to_vec())?;
    (layout.len() == values.len()).then(|| xms_geo::mesh_colors::MeshColors {
        layout: Arc::new(layout),
        values: values.clone(),
    })
}

/// A polygon mesh's Mesh Colors drawn: small triangles through each
/// polygon's grid, a vertex per grid point with the mesh's smooth normal
/// there, coloured from the samples (a float blended where the grid point is,
/// an ID its nearest sample's).
fn sample_geometry(
    geo: &crate::core::geo::Geo,
    colors: &xms_geo::mesh_colors::MeshColors,
    kind: crate::core::paint::ChannelKind,
) -> Geometry {
    let id = kind == crate::core::paint::ChannelKind::Id;
    let grid = grids(geo, &colors.layout);
    let mut vertices = grid.vertices.clone();
    let mut w = Vec::with_capacity(8);
    for (k, &(f, uv)) in grid.places.iter().enumerate() {
        let v = if id {
            colors.nearest_with(f as usize, uv, &mut w)
        } else {
            colors.value_with(f as usize, uv, &mut w)
        };
        vertices[k * VERTEX_FLOATS + VERTEX_FLOATS - 1] = super::attributes::packed(super::paint::colour(v, kind));
    }
    Geometry {
        vertices,
        indices: grid.indices.clone(),
    }
}

/// A mesh's polygons as small triangles through their grids, ready to draw
/// but for the colours (`sample_geometry`), and the place on the mesh of each
/// vertex.
struct Grids {
    vertices: Vec<f32>,
    indices: Vec<u32>,
    places: Vec<(u32, [f32; 2])>,
}

/// The grids of `geo`'s polygons in `layout`: made once, kept while the mesh,
/// where its points are and the levels are the same, so a stroke only works
/// out the colours again.
// TODO(perf): only the stroked polygons' colours, sent to the GPU alone.
fn grids(geo: &crate::core::geo::Geo, layout: &xms_geo::mesh_colors::Layout) -> Arc<Grids> {
    use std::hash::{Hash, Hasher};
    type Kept = Vec<(u64, Arc<Grids>)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (
        crate::core::paint::topology_hash(geo),
        crate::core::paint::points_hash(geo),
        layout.levels(),
    )
        .hash(&mut h);
    let k = h.finish();
    if let Some(g) = KEPT
        .lock()
        .ok()
        .and_then(|kept| kept.iter().find(|e| e.0 == k).map(|e| e.1.clone()))
    {
        return g;
    }
    // The mesh's normal at each point, blended across a polygon as its
    // points are.
    let normals: Vec<[f32; 3]> = crate::core::paint::point_normals(geo, geo.points())
        .iter()
        .map(|n| n.to_array())
        .collect();
    let (mut vertices, mut indices, mut places) = (vec![], vec![], vec![]);
    let (mut uvs, mut tris) = (vec![], vec![]);
    for f in 0..layout.faces() {
        layout.grid(f, &mut uvs, &mut tris);
        let first = places.len() as u32;
        for &uv in &uvs {
            let n = Vec3::from(layout.position(&normals, f, uv)).normalize_or(Vec3::Y);
            vertices.extend_from_slice(&layout.position(geo.points(), f, uv));
            vertices.extend_from_slice(&n.to_array());
            vertices.extend_from_slice(&[0.0, 0.0, 0.0]);
            places.push((f as u32, uv));
        }
        for t in &tris {
            indices.extend(t.iter().map(|k| first + k));
        }
    }
    let g = Arc::new(Grids {
        vertices,
        indices,
        places,
    });
    if let Ok(mut kept) = KEPT.lock() {
        kept.push((k, g.clone()));
        let over = kept.len().saturating_sub(4);
        kept.drain(..over);
    }
    g
}

/// Ghosted operators: what each puts out drawn as a grey wireframe beside the
/// scene, the edges of its meshes at every copy, the bones of its clip at the
/// playhead. Hidden by what is in front, like the ground grid. The operator
/// with the view flag is drawn as the scene already.
fn ghosts(
    s: &mut Scene,
    graph: &crate::node_graph::NodeGraphState,
    eval_subnet: &impl Fn(
        crate::types::IceGraphId,
        &crate::core::geo::Geo,
        &[crate::ice::Reference],
    ) -> crate::core::geo::Geo,
    time: f64,
    cache: &mut GeometryCache,
    used: &mut Vec<(usize, Kind)>,
) {
    let grey = {
        let c = ink(crate::theme::c(170, 150, 165));
        [c[0], c[1], c[2], 1.0]
    };
    for node in graph.nodes.iter().filter(|n| n.ghost && Some(n.id) != graph.view_flag) {
        let r = graph.eval_node_out(node.id, 0, &mut std::collections::HashMap::new(), eval_subnet);
        let mut draw = |md: &Arc<MeshData>, places: &[Mat4]| {
            if md.vertices.is_empty() {
                return;
            }
            let mut inst = vec![];
            for m in places {
                push_instance(&mut inst, m, grey, false);
            }
            let geometry = cache.get(md, Kind::Edges, used);
            s.meshes.push(MeshDraw {
                geometry,
                instances: inst,
                blend: false,
                edges: true,
                ribbon: false,
                material: None,
            });
        };
        match r {
            Some(EvalResult::Named(prims)) => {
                for p in prims.iter().filter(|p| p.is_geometry()) {
                    let identity = [Mat4::IDENTITY];
                    draw(
                        &p.mesh,
                        if p.place.is_placed() {
                            p.place.matrices()
                        } else {
                            &identity
                        },
                    );
                }
            }
            Some(EvalResult::Anim(clip)) => {
                if clip.joints.is_empty() {
                    continue;
                }
                let pose = clip.world_pose(clip.index_at(time));
                for (j, jt) in clip.joints.iter().enumerate() {
                    if let Some(p) = jt.parent.filter(|p| clip.joints[*p].is_bone) {
                        s.lines.extend_from_slice(&pose[p].w_axis.truncate().to_array());
                        s.lines.extend_from_slice(&grey);
                        s.lines.extend_from_slice(&pose[j].w_axis.truncate().to_array());
                        s.lines.extend_from_slice(&grey);
                    }
                }
            }
            Some(EvalResult::Material(_)) | Some(EvalResult::Image(..)) | None => {}
            Some(other) => draw(&Arc::new(other.into_mesh()), &[Mat4::IDENTITY]),
        }
    }
}

/// A clip's skeleton at `time`, as lines, as under Bevy (`draw_clip_skeleton`).
fn skeleton(out: &mut Vec<f32>, clip: &crate::core::anim::AnimData, time: f64) {
    if clip.joints.is_empty() {
        return;
    }
    let pose = clip.world_pose(clip.index_at(time));
    let pos: Vec<Vec3> = pose.iter().map(|m| m.w_axis.truncate()).collect();
    // Marker size follows the skeleton, so centimetre and metre rigs both read.
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &pos {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let r = ((hi - lo).max_element() * 0.012).max(1e-4);
    let col = |c: [f32; 3]| {
        let l = linear_f(c);
        [l[0], l[1], l[2], 1.0]
    };
    let (bone, joint) = (col([0.95, 0.82, 0.35]), col([0.95, 0.95, 0.95]));
    let mut seg = |a: Vec3, b: Vec3, c: [f32; 4]| {
        out.extend_from_slice(&a.to_array());
        out.extend_from_slice(&c);
        out.extend_from_slice(&b.to_array());
        out.extend_from_slice(&c);
    };
    for (j, jt) in clip.joints.iter().enumerate() {
        match jt.parent {
            // A helper above the bones (a character root at the origin) is
            // not a bone: no link is drawn from it.
            Some(p) => {
                if clip.joints[p].is_bone {
                    seg(pos[p], pos[j], bone);
                }
            }
            None => {
                let m = pose[j];
                let l = r * 5.0;
                seg(
                    pos[j],
                    pos[j] + m.x_axis.truncate().normalize_or_zero() * l,
                    col([1.0, 0.2, 0.2]),
                );
                seg(
                    pos[j],
                    pos[j] + m.y_axis.truncate().normalize_or_zero() * l,
                    col([0.2, 1.0, 0.2]),
                );
                seg(
                    pos[j],
                    pos[j] + m.z_axis.truncate().normalize_or_zero() * l,
                    col([0.3, 0.5, 1.0]),
                );
            }
        }
        // A ball: three rings of eight.
        for (u, v) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] {
            let at = |k: usize| {
                let a = k as f32 / 8.0 * std::f32::consts::TAU;
                pos[j] + (u * a.cos() + v * a.sin()) * r
            };
            for k in 0..8 {
                seg(at(k), at(k + 1), joint);
            }
        }
    }
}

#[cfg(test)]
mod look_draw_tests {
    use super::*;

    /// A plain surface is opaque with its roughness; glass is drawn
    /// see-through, tinted by its transmission colour.
    #[test]
    fn glass_is_tinted_and_see_through() {
        let plain = crate::types::Look::default();
        let (c, shade, blend) = look_draw(&plain, false);
        assert_eq!(c[3], 1.0);
        assert!(!blend);
        assert_eq!(shade, [0.5, 0.0, 0.0, 0.0]);

        let glass = crate::types::Look {
            roughness: 0.05,
            transmission: 1.0,
            transmission_color: [0.2, 0.6, 1.0],
            ..Default::default()
        };
        let (c, shade, blend) = look_draw(&glass, true);
        assert!(blend);
        assert!((c[3] - 0.25).abs() < 1e-6);
        assert_eq!([c[0], c[1], c[2]], linear_f([0.2, 0.6, 1.0]));
        assert_eq!(shade, [0.05, 0.0, 1.0, 1.0]);
    }
}

#[cfg(test)]
mod draw_mode_tests {
    use super::*;
    use crate::types::{DrawMode, Placement, SceneHierarchy};

    /// A mesh coloured corner by corner: each polygon a fan of triangles, a
    /// vertex per triangle corner, each with its corner's colour packed in
    /// its last float.
    #[test]
    fn a_coloured_mesh_has_its_corners_colours() {
        use crate::core::geo_mesh::GeoMesh;
        let quad = crate::core::geo::Geo::from_polygons(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            vec![4],
            vec![0, 1, 2, 3],
        );
        let red = [1.0, 0.0, 0.0, 1.0];
        let g = Geometry::coloured(&quad, &[red, [0.0; 4], [0.0; 4], [0.0, 0.0, 1.0, 1.0]]);
        assert_eq!(g.vertices.len(), 6 * VERTEX_FLOATS);
        assert_eq!(g.indices, (0..6).collect::<Vec<u32>>());
        let colour = |v: usize| g.vertices[v * VERTEX_FLOATS + 8].to_bits().to_le_bytes();
        // Triangles (0, 1, 2) and (0, 2, 3).
        assert_eq!(colour(0), [255, 0, 0, 255]);
        assert_eq!(colour(5), [0, 0, 255, 255]);
        // Every other geometry's vertices are white.
        let plain = Geometry::of(&quad.to_mesh(), Kind::Surface);
        assert_eq!(plain.vertices[8].to_bits(), u32::MAX);
    }

    /// The explorer's choice first, then the scene's `model:drawMode`, then
    /// geometry; past the budget the heaviest is boxed, but not one the
    /// explorer chose to draw as geometry.
    #[test]
    fn the_budget_boxes_the_heaviest_and_the_explorer_decides_first() {
        let cube = Arc::new(crate::node_graph::nodes::create_cube(1.0));
        let many: Vec<Mat4> = (0..1000)
            .map(|i| Mat4::from_translation(Vec3::new(i as f32, 0.0, 0.0)))
            .collect();
        let heavy = Prim {
            mesh: cube.clone(),
            place: Placement::Many(many.into()),
            ..Prim::new("/forest/tree".into(), MeshData::default())
        };
        let light = Prim {
            mesh: cube.clone(),
            ..Prim::new("/rock".into(), MeshData::default())
        };
        let mut props = std::collections::BTreeMap::new();
        props.insert(
            "model:drawMode".to_string(),
            crate::core::properties::Value::Token("origin".into()),
        );
        let marked = Prim {
            mesh: cube.clone(),
            props: Arc::new(props),
            ..Prim::new("/sign".into(), MeshData::default())
        };
        let prims = vec![heavy, light, marked];
        let mut h = SceneHierarchy::default();
        let (modes, notice) = draw_modes(&prims, &h, 100);
        assert_eq!(modes, vec![DrawMode::Bounds, DrawMode::Default, DrawMode::Origin]);
        assert!(notice.is_some_and(|n| n.contains("1 of the heaviest")));
        let (modes, notice) = draw_modes(&prims, &h, u64::MAX);
        assert_eq!(
            (modes[0], notice),
            (DrawMode::Default, None),
            "under the budget: as it is"
        );
        // Chosen in the explorer, on a group above: it wins, and geometry
        // chosen is kept whatever the budget.
        h.set_draw_mode("/forest", Some(DrawMode::Default));
        h.set_draw_mode("/sign", Some(DrawMode::Bounds));
        let (modes, _) = draw_modes(&prims, &h, 100);
        assert_eq!(
            modes,
            vec![DrawMode::Default, DrawMode::Bounds, DrawMode::Bounds],
            "the forest kept, the rock boxed in its place"
        );
    }

    /// Render geometry without a proxy, while render is hidden (as Imago
    /// starts), is drawn as its box, whatever is chosen for it and however
    /// light it is; shown, as geometry.
    #[test]
    fn render_geometry_without_a_proxy_is_its_box() {
        let cube = Arc::new(crate::node_graph::nodes::create_cube(1.0));
        let prim = |path: &str, purpose: crate::types::Purpose| Prim {
            mesh: cube.clone(),
            purpose,
            ..Prim::new(path.into(), MeshData::default())
        };
        let render = crate::types::Purpose::Render { has_proxy: false };
        let prims = vec![
            prim("/rock/hi", render),
            prim("/ground", crate::types::Purpose::Default),
        ];
        let mut h = SceneHierarchy::default();
        h.set_draw_mode("/rock", Some(DrawMode::Default));
        let (modes, notice) = draw_modes(&prims, &h, u64::MAX);
        assert_eq!((modes, notice), (vec![DrawMode::Bounds, DrawMode::Default], None));
        h.set_purpose_shown(crate::types::PurposeKind::Render, true);
        let (modes, _) = draw_modes(&prims, &h, u64::MAX);
        assert_eq!(modes, vec![DrawMode::Default, DrawMode::Default]);
    }

    /// A prototype of several meshes is boxed as one: past the budget all its
    /// meshes go to boxes together, and the box around them all is what each
    /// instance is drawn as.
    #[test]
    fn a_prototype_is_boxed_as_one() {
        let cube = Arc::new(crate::node_graph::nodes::create_cube(1.0));
        let at: Vec<Mat4> = (0..100)
            .map(|i| Mat4::from_translation(Vec3::new(i as f32 * 10.0, 0.0, 0.0)))
            .collect();
        let member = |name: &str, inside: Mat4| {
            let by = crate::types::InstancedBy {
                instancer: "/scatter".into(),
                index: 0,
                inside,
                hidden: Default::default(),
                geo: Default::default(),
                place: Placement::InPlace,
                file: None,
            };
            Prim {
                mesh: cube.clone(),
                place: Placement::Many(at.iter().map(|m| *m * inside).collect::<Vec<_>>().into()),
                instanced_by: Some(Arc::new(by)),
                ..Prim::new(format!("/scatter/Prototypes/car/{name}"), MeshData::default())
            }
        };
        let up = Mat4::from_translation(Vec3::new(0.0, 3.0, 0.0));
        let prims = vec![member("body", Mat4::IDENTITY), member("roof", up)];
        let (modes, notice) = draw_modes(&prims, &SceneHierarchy::default(), 1);
        assert_eq!(modes, vec![DrawMode::Bounds, DrawMode::Bounds]);
        assert!(
            notice.is_some_and(|n| n.contains("1 of the heaviest")),
            "one prototype boxed"
        );
        // The roof's box, put in the prototype's space, reaches above the body.
        let (lo, hi) = corners_in(up, Vec3::splat(-0.5), Vec3::splat(0.5));
        assert_eq!((lo.y, hi.y), (2.5, 3.5));
    }

    /// Curves count by their line segments: a groom past the budget is boxed as
    /// a heavy mesh is.
    #[test]
    fn curves_count_against_the_budget() {
        let mut groom = MeshData::default();
        groom.curve_points = vec![[0.0; 3]; 4000];
        groom.curve_counts = vec![4; 1000];
        let groom = Prim {
            mesh: Arc::new(groom),
            ..Prim::new("/groom".into(), MeshData::default())
        };
        assert!(draw_cost(&groom) >= 4000, "{}", draw_cost(&groom));
        let (modes, notice) = draw_modes(&[groom], &SceneHierarchy::default(), 1000);
        assert_eq!(modes, vec![DrawMode::Bounds]);
        assert!(notice.is_some());
    }

    /// The Viewer's Points: a dot at each point, placed, until the limit.
    #[test]
    fn points_are_dots_where_they_are_until_the_limit() {
        let (mut dots, mut left) = (vec![], 3);
        let moved = Mat4::from_translation(Vec3::X);
        point_dots(&mut dots, &[[0.0; 3], [0.0, 1.0, 0.0]], &moved, &mut left);
        point_dots(&mut dots, &[[0.0; 3]; 5], &Mat4::IDENTITY, &mut left);
        assert_eq!(dots.len(), 3 * 8);
        assert_eq!(&dots[8..11], &[1.0, 1.0, 0.0]);
        assert_eq!(left, 0);
    }
}

/// Random ID shading: a colour of `path`'s own, the same every time (its
/// hash's hue, fairly saturated and bright), linear.
fn random_id(path: &str) -> [f32; 4] {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    let x = h.finish();
    let hue = (x & 0xffff) as f32 / 65535.0;
    let sat = 0.45 + ((x >> 16) & 0xff) as f32 / 255.0 * 0.35;
    let val = 0.55 + ((x >> 24) & 0xff) as f32 / 255.0 * 0.35;
    let h6 = hue * 6.0;
    let f = h6.fract();
    let (p, q, t) = (val * (1.0 - sat), val * (1.0 - f * sat), val * (1.0 - (1.0 - f) * sat));
    let [r, g, b] = match h6 as u32 % 6 {
        0 => [val, t, p],
        1 => [q, val, p],
        2 => [p, val, t],
        3 => [p, q, val],
        4 => [t, p, val],
        _ => [val, p, q],
    };
    // As picked on screen, made linear
    let lin = |c: f32| c.powf(2.2);
    [lin(r), lin(g), lin(b), 1.0]
}
