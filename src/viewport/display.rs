//! How the viewport draws meshes.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum DisplayMode {
    /// Polygon edges only, with those behind a surface hidden.
    HiddenLine,
    /// Every polygon edge, seen through.
    Wireframe,
    Shaded,
    /// Shaded, with the materials and textures of USD primitives.
    Textured,
    /// Shaded, each primitive a colour of its own, from its path: which is
    /// which at a glance.
    RandomId,
}

impl DisplayMode {
    pub const ALL: [DisplayMode; 5] = [
        DisplayMode::Wireframe,
        DisplayMode::HiddenLine,
        DisplayMode::Shaded,
        DisplayMode::Textured,
        DisplayMode::RandomId,
    ];
    pub fn label(self) -> &'static str {
        match self {
            DisplayMode::HiddenLine => "Hidden Lines",
            DisplayMode::Wireframe => "Wireframe",
            DisplayMode::Shaded => "Shaded",
            DisplayMode::Textured => "Textured",
            DisplayMode::RandomId => "Random ID",
        }
    }
    fn code(self) -> u8 {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(3) as u8
    }
    fn from_code(c: u8) -> Self {
        Self::ALL.get(c as usize).copied().unwrap_or(DisplayMode::Shaded)
    }
}

/// Hidden Line Removal when Imago starts, unless Settings > Viewer says
/// another (`settings::viewer_defaults`; Shaded in tests): the mode is not
/// kept with the graph.
static MODE: AtomicU8 = AtomicU8::new(if cfg!(test) { 2 } else { 1 });

/// The current mode.
pub fn mode() -> DisplayMode {
    DisplayMode::from_code(MODE.load(Ordering::Relaxed))
}

/// Switch mode, and have the viewport redraw.
pub fn set_mode(m: DisplayMode) {
    if mode() == m {
        return;
    }
    MODE.store(m.code(), Ordering::Relaxed);
    // Edges already: no wireframe drawn over them as well.
    if matches!(m, DisplayMode::HiddenLine | DisplayMode::Wireframe) {
        set_wire_over(false);
    }
    super::textures::touch();
}

/// The mode as a Viewer has it, put while that Viewer is drawn (several
/// Viewers each keep their own: `viewer::Own`). Nothing else is touched.
pub fn put_mode(m: DisplayMode) {
    MODE.store(m.code(), Ordering::Relaxed);
}

/// Drawn over any mode: the wireframe (in Shaded and Textured, which draw
/// none), and every point as a dot, as Houdini's Display Points does. Off
/// whenever Imago starts, as the mode is.
static WIRE_OVER: AtomicBool = AtomicBool::new(false);
/// Curve Shading: curves drawn as ribbons at their widths, lit as hair, in
/// the shaded modes (not Hidden Lines or Wireframe, which draw lines). Off
/// unless Settings > Viewer starts it on.
static CURVE_SHADING: AtomicBool = AtomicBool::new(false);

/// How Curve Shading lights hair (Settings > Viewer, kept between sessions).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairLook {
    /// The hair's colour, as picked (sRGB).
    pub colour: [f32; 3],
    /// The highlight along the strands: 0 none, 1 bright.
    pub highlight: f32,
    /// How broad the highlight is: 0 a thin line, 1 broad.
    pub highlight_width: f32,
    /// How much darker towards the root: 0 not at all, 1 black at the root.
    pub root_darkening: f32,
}

impl Default for HairLook {
    fn default() -> Self {
        HairLook {
            colour: [0.62, 0.55, 0.47],
            highlight: 0.25,
            highlight_width: 0.3,
            root_darkening: 0.45,
        }
    }
}

impl HairLook {
    /// The shader's: highlight strength, its power, root darkening.
    pub fn shade(&self) -> [f32; 4] {
        let power = 300.0 * (1.0 - self.highlight_width.clamp(0.0, 1.0)).powi(2) + 6.0;
        [self.highlight.max(0.0), power, self.root_darkening.clamp(0.0, 1.0), 0.0]
    }
}

static HAIR: std::sync::Mutex<Option<HairLook>> = std::sync::Mutex::new(None);
static HAIR_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn hair_look() -> HairLook {
    HAIR.lock().ok().and_then(|g| *g).unwrap_or_default()
}

pub fn set_hair_look(h: HairLook) {
    if let Ok(mut g) = HAIR.lock() {
        if *g == Some(h) {
            return;
        }
        *g = Some(h);
    }
    HAIR_REVISION.fetch_add(1, Ordering::Relaxed);
}

pub fn curve_shading() -> bool {
    CURVE_SHADING.load(Ordering::Relaxed)
}

pub fn set_curve_shading(on: bool) {
    CURVE_SHADING.store(on, Ordering::Relaxed);
}
static POINTS: AtomicBool = AtomicBool::new(false);

pub fn wire_over() -> bool {
    WIRE_OVER.load(Ordering::Relaxed)
}

pub fn points() -> bool {
    POINTS.load(Ordering::Relaxed)
}

pub fn set_wire_over(on: bool) {
    WIRE_OVER.store(on, Ordering::Relaxed);
}

pub fn set_points(on: bool) {
    POINTS.store(on, Ordering::Relaxed);
}

/// What the Viewer draws by, for knowing when to draw the scene again: the
/// mode and what is drawn over it.
pub fn key() -> u64 {
    mode().code() as u64
        | (wire_over() as u64) << 8
        | (points() as u64) << 9
        | (curve_shading() as u64) << 10
        | HAIR_REVISION.load(Ordering::Relaxed) << 11
}

/// The edges to draw for a mesh, as pairs of vertex indices: the sides of its
/// polygons, each once. Triangles inside a polygon add nothing.
pub fn wire_edges(mesh: &crate::types::MeshData) -> Vec<u32> {
    let mut keys: Vec<u64> = Vec::with_capacity(mesh.indices.len());
    let mut add = |a: u32, b: u32| {
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        if lo != hi {
            keys.push(((lo as u64) << 32) | hi as u64);
        }
    };
    if mesh.polys.is_empty() {
        for t in mesh.indices.chunks_exact(3) {
            add(t[0], t[1]);
            add(t[1], t[2]);
            add(t[2], t[0]);
        }
    } else {
        for p in &mesh.polys {
            for k in 0..p.len() {
                add(p[k], p[(k + 1) % p.len()]);
            }
        }
    }
    keys.sort_unstable();
    keys.dedup();
    let mut out = Vec::with_capacity(keys.len() * 2);
    for k in keys {
        out.push((k >> 32) as u32);
        out.push(k as u32);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::MeshData;

    #[test]
    fn polygon_sides_are_drawn_once_and_diagonals_not_at_all() {
        // Two quads sharing a side, each triangulated in two.
        let mut m = MeshData::from_triangles(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [2.0, 0.0, 0.0],
                [2.0, 1.0, 0.0],
            ],
            vec![0, 1, 2, 0, 2, 3, 1, 4, 5, 1, 5, 2],
        );
        m.polys = vec![vec![0, 1, 2, 3], vec![1, 4, 5, 2]];
        let e = wire_edges(&m);
        // Seven sides: four and four, less the shared one.
        assert_eq!(e.len(), 7 * 2);
        let pairs: Vec<(u32, u32)> = e.chunks_exact(2).map(|p| (p[0], p[1])).collect();
        assert!(!pairs.contains(&(0, 2)) && !pairs.contains(&(1, 5)), "no diagonals");
        assert_eq!(pairs.iter().filter(|p| **p == (1, 2)).count(), 1);
        // Without polygons, every triangle side counts.
        m.polys.clear();
        assert_eq!(wire_edges(&m).len(), 9 * 2);
    }

    #[test]
    fn modes_have_distinct_codes_and_names() {
        for m in DisplayMode::ALL {
            assert_eq!(DisplayMode::from_code(m.code()), m);
        }
        assert_eq!(DisplayMode::HiddenLine.label(), "Hidden Lines");
    }
}
