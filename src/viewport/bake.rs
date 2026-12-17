//! A MaterialX material's colour baked into a texture for Textured mode: the
//! graph feeding the surface's `base_color` run over the UV square by Rray's
//! MaterialX evaluator (`rray_mtlx`, the one Rray renders with), so noise,
//! ramps, maths, colour correction and mixed images show as they render.
//!
//! Only a graph that reads nothing but the UV and textures is baked: one that
//! reads the position, the normal or a primvar has no single colour per UV,
//! and its surface shows its first texture as before (`status` says why). A
//! graph that is just an image into the colour is not baked either: the
//! image is shown as it is.
//!
//! A bake is a texture like any other (`textures::claim`), named after the
//! graph: a changed graph is a new name, an unchanged one is found again. It
//! is made twice: 256 pixels a side at once, on its own thread, then at
//! Texture Size on one thread that takes only the newest graph, so dragging
//! a value bakes small and the full size follows once it stops changing.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use rray_mtlx::rray_shade::{Address, Context, Footprint, Op, Program, TextureSampler, V4};

use super::textures::{self, Claim, Decoded};

/// What a baked texture's name starts with.
const PREFIX: &str = "imago-bake:";

/// The size baked at once, while a graph is changing.
const QUICK: u32 = 256;

/// A compiled colour, by the graph's hash.
static PROGRAMS: Mutex<Option<HashMap<u64, Arc<Program>>>> = Mutex::new(None);

/// What a MaterialX graph's colour shows as in the Viewer.
#[derive(Clone, Debug, PartialEq)]
pub enum Albedo {
    /// Baked: the texture to show, by name (`request` makes it).
    Baked(PathBuf),
    /// Not baked: the first texture up the graph is shown, as before.
    /// `Some(why)` when the graph does something that is not shown.
    Plain(Option<String>),
}

fn library() -> &'static rray_mtlx::Library {
    static LIB: OnceLock<rray_mtlx::Library> = OnceLock::new();
    LIB.get_or_init(rray_mtlx::Library::bundled)
}

/// How a graph's colour is shown: compiled (and kept) when it can be baked.
pub fn albedo(graph: &xms_matx::Graph) -> Albedo {
    let text = xms_matx::document::write(graph, crate::materialx::lib());
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let hash = h.finish();
    if PROGRAMS
        .lock()
        .ok()
        .is_some_and(|m| m.as_ref().is_some_and(|m| m.contains_key(&hash)))
    {
        return Albedo::Baked(name(hash));
    }
    match compile(&text) {
        Ok(Some(program)) => {
            if let Ok(mut m) = PROGRAMS.lock() {
                m.get_or_insert_with(HashMap::new).insert(hash, Arc::new(program));
            }
            Albedo::Baked(name(hash))
        }
        Ok(None) => Albedo::Plain(None),
        Err(why) => Albedo::Plain(Some(why)),
    }
}

/// Why a graph's colour is not shown as it renders, if it is not.
pub fn status(graph: &xms_matx::Graph) -> Option<String> {
    match albedo(graph) {
        Albedo::Plain(why) => why,
        Albedo::Baked(_) => None,
    }
}

fn name(hash: u64) -> PathBuf {
    PathBuf::from(format!("{PREFIX}{hash:016x}"))
}

fn sized(path: &Path, side: u32) -> PathBuf {
    PathBuf::from(format!("{}@{side}", path.display()))
}

pub fn is_baked(path: &Path) -> bool {
    path.to_string_lossy().starts_with(PREFIX)
}

/// The colour graph as a program, if it is worth baking (`None`: nothing
/// past an image, or nothing connected), or why it can't be.
fn compile(text: &str) -> Result<Option<Program>, String> {
    let doc = rray_mtlx::Document::parse(text).map_err(|e| format!("not read for the Viewer: {e}"))?;
    let Some(shader) = doc.surface_shader(None) else {
        return Ok(None);
    };
    if !matches!(shader.category.as_str(), "standard_surface" | "open_pbr_surface") {
        return Ok(None);
    }
    let Some(input) = shader.inputs.get("base_color").cloned() else {
        return Ok(None);
    };
    if !matches!(input, rray_mtlx::Input::Node { .. }) {
        return Ok(None);
    }
    let resolve = |f: &str| crate::core::material::texture_path(f).to_string_lossy().into_owned();
    let c = rray_mtlx::compile_in(
        &doc.root,
        &[("albedo".to_string(), input)],
        Some(library()),
        &resolve,
        rray_mtlx::rray_color::ColorSpace::AcesCg,
    );
    if !c.unsupported.is_empty() || !c.dropped.is_empty() {
        let nodes: Vec<&str> = c.unsupported.keys().map(String::as_str).collect();
        return Err(if nodes.is_empty() {
            "the colour's graph can't be evaluated in the Viewer: its first texture is shown".into()
        } else {
            format!(
                "{} can't be evaluated in the Viewer: the colour shows its first texture",
                nodes.join(", ")
            )
        });
    }
    uv_only(&c.program)?;
    if c.program
        .textures
        .iter()
        .any(|t| t.file.to_ascii_lowercase().contains("<udim>"))
    {
        return Err("a UDIM texture in the colour's graph: its first texture is shown".into());
    }
    // An image read at the UV straight into the colour: shown as it is.
    let image_alone = c
        .program
        .ops
        .iter()
        .all(|op| matches!(op, Op::TexCoord { .. } | Op::Image { .. }))
        && c.program.ops.iter().filter(|op| matches!(op, Op::Image { .. })).count() == 1;
    if image_alone {
        return Ok(None);
    }
    Ok(Some(c.program))
}

/// Refused when the program reads more than the UV and textures.
fn uv_only(p: &Program) -> Result<(), String> {
    for op in &p.ops {
        match op {
            Op::Geom { what, .. } => {
                return Err(format!(
                    "the colour reads the surface's {what:?}, not only its UV: its first texture is shown"
                ))
            }
            Op::Primvar { .. } => {
                return Err(format!(
                    "the colour reads a primvar ({}), not only the UV: its first texture is shown",
                    p.primvars.join(", ")
                ))
            }
            _ => {}
        }
    }
    Ok(())
}

/// A baked colour, if one is ready: at Texture Size, else at 256 pixels.
/// Asking starts what is missing.
pub fn request(path: &Path) -> Option<(PathBuf, Arc<Decoded>)> {
    let hash = u64::from_str_radix(path.to_string_lossy().strip_prefix(PREFIX)?, 16).ok()?;
    let program = PROGRAMS.lock().ok()?.as_ref()?.get(&hash).cloned()?;
    let full = sized(path, textures::size());
    match textures::claim(&full) {
        Claim::Ready(d) => return Some((full, d)),
        Claim::Busy => {}
        Claim::Yours => queue_full(full, program.clone()),
    }
    let quick = sized(path, QUICK);
    match textures::claim(&quick) {
        Claim::Ready(d) => Some((quick, d)),
        Claim::Busy => None,
        Claim::Yours => {
            std::thread::spawn(move || {
                let made = bake(&program, QUICK);
                textures::finish(&quick, made);
            });
            None
        }
    }
}

/// The newest full-size bake asked for: older ones not yet started are
/// dropped (left loading: asked again, they are queued again).
static FULL: Mutex<Option<(PathBuf, Arc<Program>)>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();

fn queue_full(path: PathBuf, program: Arc<Program>) {
    static WORKER: OnceLock<()> = OnceLock::new();
    WORKER.get_or_init(|| {
        std::thread::spawn(|| loop {
            let Some(mut job) = next_job() else { return };
            // A value being dragged asks again within this: wait for it to
            // settle, and bake only the newest.
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                match FULL.lock().ok().and_then(|mut n| n.take()) {
                    Some(newer) => {
                        textures::forget(&job.0);
                        job = newer;
                    }
                    None => break,
                }
            }
            let made = bake(&job.1, textures::size());
            textures::finish(&job.0, made);
        });
    });
    if let Ok(mut next) = FULL.lock() {
        if let Some((old, _)) = next.replace((path, program)) {
            textures::forget(&old);
        }
    }
    WAKE.notify_one();
}

/// Waits for a full-size bake to be asked for.
fn next_job() -> Option<(PathBuf, Arc<Program>)> {
    let mut next = FULL.lock().ok()?;
    loop {
        if let Some(job) = next.take() {
            return Some(job);
        }
        next = WAKE.wait(next).ok()?;
    }
}

/// The program's textures, as the Viewer decoded them: waited for (a bake
/// runs on its own thread), at most a minute each.
struct Sampler {
    maps: Vec<Option<(Arc<Decoded>, Address, Address)>>,
}

impl Sampler {
    fn new(p: &Program) -> Sampler {
        let maps = p
            .textures
            .iter()
            .map(|t| {
                let path = PathBuf::from(&t.file);
                let start = std::time::Instant::now();
                loop {
                    if let Some(d) = textures::request(&path) {
                        return Some((d, t.uaddress, t.vaddress));
                    }
                    if textures::failed(&path) || start.elapsed().as_secs() > 60 {
                        return None;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            })
            .collect();
        Sampler { maps }
    }
}

/// A coordinate into [0, 1] by an address mode; `None` outside a constant
/// one.
fn address(x: f32, mode: Address) -> Option<f32> {
    Some(match mode {
        Address::Periodic => x - x.floor(),
        Address::Clamp => x.clamp(0.0, 1.0),
        Address::Mirror => {
            let t = (x * 0.5 - (x * 0.5).floor()) * 2.0;
            if t > 1.0 {
                2.0 - t
            } else {
                t
            }
        }
        Address::Constant => {
            if !(0.0..=1.0).contains(&x) {
                return None;
            }
            x
        }
    })
}

impl TextureSampler for Sampler {
    fn sample(&self, slot: u32, uv: [f32; 2], _: Footprint) -> Option<V4> {
        let (d, ua, va) = self.maps.get(slot as usize)?.as_ref()?;
        let u = address(uv[0], *ua)?;
        let v = address(uv[1], *va)?;
        // Bilinear, at full size; row 0 is the top.
        let (w, h) = (d.width as usize, d.height as usize);
        let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = ((1.0 - v) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let px = |x: usize, y: usize, c: usize| {
            let b = d.pixels[(y * w + x) * 4 + c];
            if c == 3 {
                b as f32 / 255.0
            } else {
                textures::byte_to_linear(b)
            }
        };
        let mut out = [0.0; 4];
        for (c, o) in out.iter_mut().enumerate() {
            let top = px(x0, y0, c) * (1.0 - fx) + px(x1, y0, c) * fx;
            let bottom = px(x0, y1, c) * (1.0 - fx) + px(x1, y1, c) * fx;
            *o = top * (1.0 - fy) + bottom * fy;
        }
        Some(out)
    }
}

/// The program run at the middle of every pixel of a `side`-pixel square of
/// UV space, as an sRGB-curve ACEScg image (as decoded textures are).
fn bake(program: &Program, side: u32) -> Result<Decoded, String> {
    use rayon::prelude::*;
    let sampler = Sampler::new(program);
    let n = side.max(1) as usize;
    let mut pixels = vec![0u8; n * n * 4];
    pixels.par_chunks_mut(n * 4).enumerate().for_each(|(y, row)| {
        for x in 0..n {
            let ctx = Context {
                uv: [(x as f32 + 0.5) / n as f32, 1.0 - (y as f32 + 0.5) / n as f32],
                footprint: 1.0 / n as f32,
                ..Default::default()
            };
            let mut c = [0.0f32; 4];
            program.run(&ctx, &sampler, |_, v| c = v);
            for k in 0..3 {
                row[x * 4 + k] = textures::linear_to_byte(c[k]);
            }
            row[x * 4 + 3] = 255;
        }
    });
    Ok(textures::with_levels(pixels, n as u32, n as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use xms_matx::Value;

    fn open_pbr() -> (xms_matx::Graph, u32) {
        let lib = crate::materialx::lib();
        let g = xms_matx::Graph::open_pbr_surface(lib);
        let s = g.surface_shader().unwrap();
        (g, s)
    }

    /// A plain colour, or an image straight in, is not baked; a mix of two
    /// colours by the UV is, and comes out a gradient.
    #[test]
    fn a_uv_graph_is_baked() {
        let lib = crate::materialx::lib();
        let (g, _) = open_pbr();
        assert_eq!(albedo(&g), Albedo::Plain(None));

        let (mut g, s) = open_pbr();
        let uv = g.add(lib, "texcoord", [-600.0, 0.0]).unwrap();
        let u = g.add(lib, "extract", [-450.0, 0.0]).unwrap();
        let mix = g.add(lib, "mix", [-300.0, 0.0]).unwrap();
        g.connect(lib, uv, "out", u, "in").unwrap();
        g.set_value(mix, "fg", Value::Floats(vec![1.0, 1.0, 1.0]));
        g.set_value(mix, "bg", Value::Floats(vec![0.0, 0.0, 0.0]));
        g.connect(lib, u, "out", mix, "mix").unwrap();
        g.connect(lib, mix, "out", s, "base_color").unwrap();
        let Albedo::Baked(path) = albedo(&g) else {
            panic!("{:?}", albedo(&g))
        };
        let hash = u64::from_str_radix(path.to_string_lossy().strip_prefix(PREFIX).unwrap(), 16).unwrap();
        let program = PROGRAMS.lock().unwrap().as_ref().unwrap()[&hash].clone();
        let d = bake(&program, 8).unwrap();
        // Dark on the left, light on the right (u at the pixel's middle, on
        // sRGB's curve), the same down a column.
        let at = |x: usize, y: usize| d.pixels[(y * 8 + x) * 4];
        assert_eq!(at(0, 0), textures::linear_to_byte(1.0 / 16.0));
        assert_eq!(at(7, 0), textures::linear_to_byte(15.0 / 16.0));
        assert_eq!(at(3, 0), at(3, 7));
        // The same graph is found again, not compiled again.
        assert_eq!(albedo(&g), Albedo::Baked(path));
    }

    /// A colour read from the position is not baked, and says why.
    #[test]
    fn a_position_graph_is_not_baked() {
        let lib = crate::materialx::lib();
        let (mut g, s) = open_pbr();
        let p = g.add(lib, "position", [-450.0, 0.0]).unwrap();
        let x = g.add(lib, "extract", [-300.0, 0.0]).unwrap();
        let mix = g.add(lib, "mix", [-150.0, 0.0]).unwrap();
        g.connect(lib, p, "out", x, "in").unwrap();
        g.connect(lib, x, "out", mix, "mix").unwrap();
        g.connect(lib, mix, "out", s, "base_color").unwrap();
        let why = status(&g).expect("a reason");
        assert!(why.contains("not only its UV"), "{why}");
    }
}
