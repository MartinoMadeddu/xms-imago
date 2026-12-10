//! What an operator outputs, for scripts: its scene (`Scene`, `Prim`) or its
//! image (`Image`), cooked at a frame and kept as it was then. Attributes
//! and pixels come as NumPy arrays (`float32`), the shipped Python's NumPy.

use std::path::PathBuf;
use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::PyByteArray;

use super::api::{at_frame, with, InvalidNode, OperationFailed};
use crate::types::{EvalResult, NodeId, Prim as Made, Purpose};

/// What operator `id` outputs at `frame` (the playhead's when none), cooked
/// as Write USD cooks it: the stages it reads read first.
fn cooked(id: NodeId, frame: Option<f64>) -> PyResult<(EvalResult, f64, crate::node_graph::SceneRange, String)> {
    with(|g, subnets, path| {
        let name = g
            .nodes
            .iter()
            .find(|n| n.id == id)
            .map(|n| n.name.clone())
            .ok_or_else(|| InvalidNode::new_err("The operator is gone"))?;
        let frame = frame.unwrap_or_else(|| g.frame());
        let eval = |sid: crate::types::IceGraphId,
                    mesh: &crate::core::geo::Geo,
                    template: &[crate::ice::Reference]|
         -> crate::core::geo::Geo {
            subnets
                .get(sid)
                .map(|sg| sg.evaluate(mesh, template))
                .unwrap_or_else(|| mesh.clone())
        };
        let g = &*g;
        let once = || {
            at_frame(g, path, frame, || {
                g.with_time(g.scene.seconds(frame), || {
                    g.eval_node_out(id, 0, &mut std::collections::HashMap::new(), &eval)
                })
            })
        };
        let mut r = once();
        while crate::usd_scene::any_reading() {
            std::thread::sleep(std::time::Duration::from_millis(50));
            r = once();
        }
        let r = r.ok_or_else(|| OperationFailed::new_err(format!("{name} outputs nothing at frame {frame}")))?;
        Ok((r, frame, g.scene, name))
    })
}

/// Operator `id`'s scene at `frame`.
pub(super) fn scene_of(id: NodeId, frame: Option<f64>) -> PyResult<Scene> {
    match cooked(id, frame)? {
        (EvalResult::Named(prims), frame, range, _) => Ok(Scene {
            prims: Arc::new(prims),
            frame,
            range,
        }),
        (_, _, _, name) => Err(OperationFailed::new_err(format!("{name} outputs no scene"))),
    }
}

/// Image operator `id`'s image at `frame`.
pub(super) fn image_of(id: NodeId, frame: Option<f64>) -> PyResult<Image> {
    match cooked(id, frame)? {
        (EvalResult::Image(image, space), frame, _, _) => Ok(Image { image, space, frame }),
        (_, _, _, name) => Err(OperationFailed::new_err(format!("{name} outputs no image"))),
    }
}

/// `values`, `shape` (rows first), as a NumPy array of float32.
fn array(py: Python<'_>, values: &[f32], shape: &[usize]) -> PyResult<Py<PyAny>> {
    let np = py
        .import("numpy")
        .map_err(|_| OperationFailed::new_err("NumPy is not in this Python (Imago ships with it)"))?;
    let bytes = PyByteArray::new(py, bytemuck::cast_slice(values));
    let a = np.call_method1("frombuffer", (bytes, "float32"))?;
    Ok(a.call_method1("reshape", (shape.to_vec(),))?.unbind())
}

// SCENES

/// The scene an operator output at a frame: its primitives, and the groups
/// above them.
#[pyclass(module = "xms", name = "Scene", unsendable)]
pub struct Scene {
    prims: Arc<Vec<Made>>,
    frame: f64,
    range: crate::node_graph::SceneRange,
}

/// The groups above the primitives, and the primitives: every path once,
/// parents first.
fn all_paths(prims: &[Made]) -> Vec<String> {
    let mut out: std::collections::BTreeSet<String> = Default::default();
    for p in prims {
        let mut at = String::new();
        for part in p.path.split('/').filter(|s| !s.is_empty()) {
            at.push('/');
            at.push_str(part);
            out.insert(at.clone());
        }
    }
    out.into_iter().collect()
}

/// Whether `path` is `root` or below it (`/set` holds `/set/a`, not
/// `/settle`).
fn under(path: &str, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    root.is_empty() || path == root || path.strip_prefix(root).is_some_and(|r| r.starts_with('/'))
}

/// A primitive's USD type.
fn type_of(p: &Made) -> String {
    if let Some(l) = &p.light {
        l.kind.usd().to_string()
    } else if p.camera.is_some() {
        "Camera".into()
    } else if let Some(r) = &p.render {
        r.kind.usd().to_string()
    } else if p.shading.is_some() {
        "Material".into()
    } else if p.volume.is_some() {
        "Volume".into()
    } else if p.instancing.is_some() {
        "PointInstancer".into()
    } else if !p.mesh.curve_counts.is_empty() {
        "BasisCurves".into()
    } else if p.mesh.indices.is_empty() && p.mesh.polys.is_empty() && !p.mesh.points.is_empty() {
        "Points".into()
    } else {
        "Mesh".into()
    }
}

impl Scene {
    fn prim_at(&self, path: &str) -> Option<Prim> {
        let index = self.prims.iter().position(|p| p.path == path);
        let ty = match index {
            Some(i) => type_of(&self.prims[i]),
            // A group: as its stage has it, else the Xform Imago makes
            None if self.prims.iter().any(|p| under(&p.path, path)) => self
                .prims
                .iter()
                .filter_map(|p| p.stage.as_ref())
                .find_map(|t| t.nodes.iter().find(|n| n.path == path).map(|n| n.type_name.clone()))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Xform".into()),
            None => return None,
        };
        Some(Prim {
            prims: self.prims.clone(),
            index,
            path: path.to_string(),
            ty,
        })
    }
}

#[pymethods]
impl Scene {
    /// The frame it was cooked at.
    #[getter]
    fn frame(&self) -> f64 {
        self.frame
    }

    /// The primitive at `path`.
    fn prim(&self, path: &str) -> PyResult<Prim> {
        self.prim_at(path)
            .ok_or_else(|| OperationFailed::new_err(format!("No primitive at {path}")))
    }

    /// Whether there is a primitive at `path`.
    fn has_prim(&self, path: &str) -> bool {
        self.prim_at(path).is_some()
    }

    /// The primitives at and below `root` (all of them), parents first; of
    /// USD type `type` alone when given (`Mesh`, `Camera`, `Xform`…).
    #[pyo3(signature = (root = "/", r#type = None))]
    fn traverse(&self, root: &str, r#type: Option<&str>) -> Vec<Prim> {
        all_paths(&self.prims)
            .into_iter()
            .filter(|p| under(p, root))
            .filter_map(|p| self.prim_at(&p))
            .filter(|p| r#type.is_none_or(|t| p.ty == t))
            .collect()
    }

    /// The paths of the primitives with geometry or a role of their own (not
    /// the groups above them).
    fn paths(&self) -> Vec<String> {
        self.prims.iter().map(|p| p.path.clone()).collect()
    }

    /// Written to `file` as a renderer is given it: one layer of what the
    /// operator outputs, at its frame.
    fn write_usd(&self, file: PathBuf) -> PyResult<()> {
        crate::live::write_scene(&self.prims, &[], self.frame, &file, &self.range)
            .map(|_| ())
            .map_err(|e| OperationFailed::new_err(format!("{}: {e}", file.display())))
    }

    fn __len__(&self) -> usize {
        self.prims.len()
    }

    fn __repr__(&self) -> String {
        format!("<xms.Scene {} primitives at frame {}>", self.prims.len(), self.frame)
    }
}

/// One primitive of a scene, or a group above some.
#[pyclass(module = "xms", name = "Prim", unsendable)]
pub struct Prim {
    prims: Arc<Vec<Made>>,
    /// Which of the scene's it is; None for a group.
    index: Option<usize>,
    path: String,
    ty: String,
}

impl Prim {
    fn made(&self) -> PyResult<&Made> {
        self.index.map(|i| &self.prims[i]).ok_or_else(|| {
            OperationFailed::new_err(format!("{} is a group ({}): it has no geometry", self.path, self.ty))
        })
    }

    /// Its geometry where it is drawn, and its transform (column-major), as
    /// the Primitive Inspector reads them.
    fn part(&self) -> PyResult<crate::prim_inspector::Part> {
        let made = self.made()?;
        crate::prim_inspector::scene_parts(EvalResult::Named(vec![made.clone()]), &[])
            .into_iter()
            .find(|p| p.path == self.path)
            .ok_or_else(|| OperationFailed::new_err(format!("{} has no geometry", self.path)))
    }

    fn scene(&self) -> Scene {
        Scene {
            prims: self.prims.clone(),
            frame: 0.0,
            range: Default::default(),
        }
    }
}

/// Its points: a mesh's, a curve's control points, a point cloud's.
fn positions(m: &crate::types::MeshData) -> &[[f32; 3]] {
    if !m.vertices.is_empty() {
        &m.vertices
    } else if !m.curve_points.is_empty() {
        &m.curve_points
    } else {
        &m.points
    }
}

#[pymethods]
impl Prim {
    #[getter]
    fn path(&self) -> String {
        self.path.clone()
    }

    #[getter]
    fn name(&self) -> String {
        self.path.rsplit('/').next().unwrap_or_default().to_string()
    }

    /// Its USD type: `Mesh`, `BasisCurves`, `Points`, `Camera`, `DomeLight`,
    /// `Material`, `Xform` for a group…
    fn r#type(&self) -> String {
        self.ty.clone()
    }

    /// The group it is in; None at the root.
    fn parent(&self) -> Option<Prim> {
        let (up, _) = self.path.rsplit_once('/')?;
        (!up.is_empty()).then(|| self.scene().prim_at(up)).flatten()
    }

    /// The primitives directly below it.
    fn children(&self) -> Vec<Prim> {
        let s = self.scene();
        let depth = self.path.matches('/').count() + 1;
        all_paths(&self.prims)
            .into_iter()
            .filter(|p| p.matches('/').count() == depth && under(p, &self.path))
            .filter_map(|p| s.prim_at(&p))
            .collect()
    }

    /// The names `attribute` takes: `P` (its points), `N`, `uv` when it has
    /// them, its primvars, and what Set Attribute set on it.
    fn attribute_names(&self) -> PyResult<Vec<String>> {
        let made = self.made()?;
        let m = &made.mesh;
        let mut out = vec![];
        if !positions(m).is_empty() {
            out.push("P".to_string());
        }
        if !m.normals.is_empty() {
            out.push("N".into());
        }
        if !m.uvs.is_empty() {
            out.push("uv".into());
        }
        out.extend(m.primvars.iter().map(|v| v.name.clone()));
        out.extend(made.props.keys().cloned());
        Ok(out)
    }

    /// An attribute's values: `P` (where it is drawn, N×3), `N` (N×3), `uv`
    /// (one per triangle corner, N×2) and primvars as NumPy arrays of
    /// float32 (N×width, or N for one number each); what Set Attribute set
    /// as a Python value.
    fn attribute(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        let made = self.made()?;
        if let Some(v) = made.props.get(name) {
            return super::api::to_py(py, &super::parms::value_json(v));
        }
        let rows = |v: &[[f32; 3]]| array(py, bytemuck::cast_slice(v), &[v.len(), 3]);
        match name {
            "P" => {
                let part = self.part()?;
                rows(positions(&part.mesh))
            }
            "N" if !made.mesh.normals.is_empty() => {
                let part = self.part()?;
                rows(&part.mesh.normals)
            }
            "uv" if !made.mesh.uvs.is_empty() => {
                array(py, bytemuck::cast_slice(&made.mesh.uvs), &[made.mesh.uvs.len(), 2])
            }
            _ => {
                let v = made.mesh.primvars.iter().find(|v| v.name == name).ok_or_else(|| {
                    OperationFailed::new_err(format!(
                        "{} has no attribute {name}: it has {}",
                        self.path,
                        self.attribute_names().unwrap_or_default().join(", ")
                    ))
                })?;
                let width = v.values.first().map_or(1, Vec::len).max(1);
                let flat: Vec<f32> = v
                    .values
                    .iter()
                    .flat_map(|e| (0..width).map(|k| e.get(k).copied().unwrap_or(0.0)))
                    .collect();
                let shape = if width == 1 {
                    vec![v.values.len()]
                } else {
                    vec![v.values.len(), width]
                };
                array(py, &flat, &shape)
            }
        }
    }

    /// Where it is placed in the world: a 4×4 NumPy array (float64) for
    /// column vectors (`m @ p`), as the Primitive Inspector's
    /// `intrinsic:transform`.
    fn world_transform(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let t = self.part()?.transform;
        let rows: Vec<f32> = (0..4).flat_map(|r| (0..4).map(move |c| t[c * 4 + r] as f32)).collect();
        let a = array(py, &rows, &[4, 4])?;
        Ok(a.bind(py).call_method1("astype", ("float64",))?.unbind())
    }

    /// Its bounds where it is drawn: `((x, y, z), (x, y, z))`, lowest then
    /// highest; None with no points.
    fn bound(&self) -> PyResult<Option<([f32; 3], [f32; 3])>> {
        let all: Vec<[f32; 3]> = match self.index {
            Some(_) => positions(&self.part()?.mesh).to_vec(),
            // A group: everything below it
            None => crate::prim_inspector::scene_parts(EvalResult::Named(self.prims.to_vec()), &[self.path.clone()])
                .iter()
                .flat_map(|p| positions(&p.mesh).to_vec())
                .collect(),
        };
        Ok(all.first().map(|f| {
            all.iter().fold((*f, *f), |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
                    [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
                )
            })
        }))
    }

    /// How many points it has.
    fn point_count(&self) -> PyResult<usize> {
        Ok(positions(&self.made()?.mesh).len())
    }

    /// Its USD purpose: `default`, `render`, `proxy` or `guide`.
    #[getter]
    fn purpose(&self) -> PyResult<&'static str> {
        Ok(match self.made()?.purpose {
            Purpose::Default => "default",
            Purpose::Render { .. } => "render",
            Purpose::Proxy => "proxy",
            _ => "guide",
        })
    }

    /// Whether it is drawn: its `visibility` is not `invisible`.
    #[getter]
    fn visible(&self) -> bool {
        self.index.is_none_or(|i| {
            !matches!(self.prims[i].props.get("visibility"),
                Some(crate::core::properties::Value::Token(t) | crate::core::properties::Value::String(t)) if t == "invisible")
        })
    }

    fn __repr__(&self) -> String {
        format!("<xms.Prim {} ({})>", self.path, self.ty)
    }
}

// IMAGES

/// The image an image operator output at a frame.
#[pyclass(module = "xms", name = "Image", unsendable)]
pub struct Image {
    image: Arc<xms_image::Image>,
    space: String,
    frame: f64,
}

#[pymethods]
impl Image {
    #[getter]
    fn frame(&self) -> f64 {
        self.frame
    }

    /// Width and height, in pixels.
    fn size(&self) -> (usize, usize) {
        (self.image.width, self.image.height)
    }

    /// Its channels' names: `R`, `G`, `B`, `A`, `diffuse.R`…
    fn channel_names(&self) -> Vec<String> {
        self.image.channels.iter().map(|c| c.name.clone()).collect()
    }

    /// The colour space its pixels are in (`ACEScg`, Imago's working space,
    /// unless it was loaded in another).
    #[getter]
    fn colour_space(&self) -> String {
        if self.space.is_empty() {
            "ACEScg".into()
        } else {
            self.space.clone()
        }
    }

    /// Its pixels: height × width × channels, float32, rows as stored (the
    /// first row first); the channels named (`"R", "G", "B", "A"`), or all
    /// of them.
    #[pyo3(signature = (*channels))]
    fn pixels(&self, py: Python<'_>, channels: Vec<String>) -> PyResult<Py<PyAny>> {
        let img = &self.image;
        let names = if channels.is_empty() {
            self.channel_names()
        } else {
            channels
        };
        let chosen = names
            .iter()
            .map(|n| {
                img.channels.iter().find(|c| c.name == *n).ok_or_else(|| {
                    OperationFailed::new_err(format!("No channel {n}: it has {}", self.channel_names().join(", ")))
                })
            })
            .collect::<PyResult<Vec<_>>>()?;
        let count = img.width * img.height;
        let flat: Vec<f32> = (0..count)
            .flat_map(|i| chosen.iter().map(move |c| c.values.get(i).copied().unwrap_or(0.0)))
            .collect();
        array(py, &flat, &[img.height, img.width, chosen.len()])
    }

    fn __repr__(&self) -> String {
        format!(
            "<xms.Image {}x{} {} at frame {}>",
            self.image.width,
            self.image.height,
            self.channel_names().join(","),
            self.frame
        )
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Scene>()?;
    m.add_class::<Prim>()?;
    m.add_class::<Image>()?;
    Ok(())
}
