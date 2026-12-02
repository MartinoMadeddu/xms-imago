//! Wrap Landmarks in the Viewer. While one is selected the Viewer shows its
//! Base where it is and its Scan beside it, at the Base's size
//! (`core::wrap::side_by_side`; only drawn so), and the pairs over them as
//! Houdini draws them: a numbered dot at each end, a dotted line between.
//!
//! - Click a point on the Base, then its place on the Scan (or the Scan
//!   first): a pair. The Base end goes to the nearest point of the Base, the
//!   Scan end where the Scan was clicked.
//! - Drag a numbered dot: it slides over its mesh.
//! - Delete or Backspace: the selected pair goes. Esc: the pair begun goes,
//!   else the selection.
//!
//! The first change keeps the pairs found by shape in the node, to correct
//! (`LandmarkSettings::editable`).

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;

use super::{Viewer, ViewerInput};
use crate::core::wrap::{LandmarkSettings, Pair, Resolved};
use crate::node_graph::NodeGraphState;
use crate::types::{EvalResult, MeshData, NodeId, NodeType, Prim};

/// A Wrap Landmarks node selected, both inputs wired: its Base and Scan in
/// the world, where the Scan is drawn, and its pairs.
pub struct Marking {
    pub node: NodeId,
    pub base: Arc<MeshData>,
    pub scan: Arc<MeshData>,
    /// The Scan's world to where it is drawn, beside the Base.
    pub view: Mat4,
    pub resolved: Arc<Resolved>,
    pub selected: Option<usize>,
}

pub fn marking(
    graph: &NodeGraphState,
    eval_subnet: &impl Fn(
        crate::types::IceGraphId,
        &crate::core::geo::Geo,
        &[crate::ice::Reference],
    ) -> crate::core::geo::Geo,
) -> Option<Marking> {
    let id = graph.selected_node?;
    let n = graph.nodes.iter().find(|n| n.id == id)?;
    let NodeType::WrapLandmarks { settings } = &n.node_type else {
        return None;
    };
    if n.bypassed {
        return None;
    }
    let eval = |k: usize| -> Option<EvalResult> {
        let (src, out) = n.inputs.get(k)?.connected_output?;
        graph.eval_node_out(src, out, &mut Default::default(), eval_subnet)
    };
    let base = Arc::new(eval(0)?.work_mesh());
    let scan = eval(1)?.shared_mesh();
    if base.vertices.is_empty() || scan.indices.is_empty() {
        return None;
    }
    Some(Marking {
        node: id,
        view: crate::core::wrap::side_by_side(&base, &scan),
        resolved: crate::core::wrap::resolve(&base, &scan, settings),
        selected: settings.selected,
        base,
        scan,
    })
}

/// What the Viewer draws while marking, in place of the scene.
pub fn scene(m: &Marking) -> EvalResult {
    EvalResult::Named(vec![
        Prim::new("/Base".into(), (*m.base).clone()),
        Prim::new("/Scan".into(), crate::node_graph::nodes::place_mesh(&m.scan, &m.view)),
    ])
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Base,
    Scan,
}

/// One end of a pair: a Base point, or a place on the Scan (where the scan
/// comes in).
#[derive(Clone, Copy, Debug)]
enum End {
    Base(u32),
    Scan(Vec3),
}

impl End {
    fn side(&self) -> Side {
        match self {
            End::Base(_) => Side::Base,
            End::Scan(_) => Side::Scan,
        }
    }
}

/// What the Viewer keeps of the marking between frames.
#[derive(Default)]
pub struct State {
    node: Option<NodeId>,
    /// A pair begun: one end clicked, the other not yet.
    pending: Option<End>,
    /// A dot being dragged: its pair and which end.
    drag: Option<(usize, Side)>,
    /// The Base's point normals, by the Base's identity (its points' place).
    base_normals: Option<(usize, Arc<Vec<Vec3>>)>,
    /// The Scan's normal under each place, by the place, for the Scan last
    /// seen.
    scan_normals: (usize, HashMap<[u32; 3], Vec3>),
    /// Drawn after the picture, over it.
    shapes: Vec<egui::Shape>,
}

/// Where a ray first hits a mesh placed by `m`: the distance along the ray
/// and the triangle (its first index), in parallel.
fn hit(o: Vec3, d: Vec3, mesh: &MeshData, m: &Mat4) -> Option<(f32, usize)> {
    let inv = m.inverse();
    let (lo, ld) = (inv.transform_point3(o), inv.transform_vector3(d));
    let v = |i: u32| Vec3::from_array(mesh.vertices[i as usize]);
    let best = mesh
        .indices
        .par_chunks_exact(3)
        .enumerate()
        .filter_map(|(k, t)| crate::core::poly::ray_triangle(lo, ld, v(t[0]), v(t[1]), v(t[2])).map(|t| (t, k * 3)))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let world = m.transform_point3(lo + ld * best.0);
    Some(((world - o).dot(d), best.1))
}

/// Area-weighted point normals.
fn point_normals(m: &MeshData) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; m.vertices.len()];
    let v = |i: u32| Vec3::from_array(m.vertices[i as usize]);
    for t in m.indices.chunks_exact(3) {
        let f = (v(t[1]) - v(t[0])).cross(v(t[2]) - v(t[0]));
        for &i in t {
            n[i as usize] += f;
        }
    }
    n.into_iter().map(|x| x.normalize_or_zero()).collect()
}

/// The normal of the Scan's triangle nearest `p`.
fn nearest_normal(scan: &MeshData, p: Vec3) -> Vec3 {
    let v = |i: u32| Vec3::from_array(scan.vertices[i as usize]);
    scan.indices
        .par_chunks_exact(3)
        .map(|t| {
            let (a, b, c) = (v(t[0]), v(t[1]), v(t[2]));
            let w = xms_ice::spatial::closest_on_triangle(p, a, b, c);
            let q = a * w[0] + b * w[1] + c * w[2];
            (q.distance_squared(p), (b - a).cross(c - a).normalize_or_zero())
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
        .unwrap_or(Vec3::ZERO)
}

fn bits(p: Vec3) -> [u32; 3] {
    p.to_array().map(f32::to_bits)
}

/// The colours: found orange, set by hand green, selected yellow; a line a
/// little lighter.
fn ink(by_hand: bool, selected: bool, facing: bool) -> egui::Color32 {
    let (r, g, b) = if selected {
        (255, 226, 40)
    } else if by_hand {
        (90, 220, 120)
    } else {
        (255, 150, 45)
    };
    let a = if facing { 255 } else { 90 };
    egui::Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A dot and its number beside it, in a dark rounded box.
fn dot(shapes: &mut Vec<egui::Shape>, ctx: &egui::Context, at: egui::Pos2, number: &str, c: egui::Color32, big: bool) {
    let r = if big { 6.0 } else { 4.5 };
    let edge = egui::Color32::from_rgba_unmultiplied(20, 20, 20, c.a());
    shapes.push(egui::Shape::circle_filled(at, r, c));
    shapes.push(egui::Shape::circle_stroke(at, r, egui::Stroke::new(1.0, edge)));
    if number.is_empty() {
        return;
    }
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(number.into(), egui::FontId::monospace(11.0), c));
    let min = at + egui::vec2(r + 3.0, -r - galley.size().y);
    let back = egui::Rect::from_min_size(min - egui::vec2(3.0, 1.0), galley.size() + egui::vec2(6.0, 2.0));
    shapes.push(egui::Shape::rect_filled(
        back,
        3.0,
        egui::Color32::from_rgba_unmultiplied(25, 25, 28, (c.a() as f32 * 0.8) as u8),
    ));
    shapes.push(egui::Shape::galley(min, galley, c));
}

fn dashed(shapes: &mut Vec<egui::Shape>, a: egui::Pos2, b: egui::Pos2, c: egui::Color32) {
    let c = egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * 0.75) as u8);
    shapes.extend(egui::Shape::dashed_line(&[a, b], egui::Stroke::new(1.2, c), 5.0, 4.0));
}

/// Changes the selected Wrap Landmarks node's settings: its pairs as found
/// kept first.
fn edit(graph: &mut NodeGraphState, id: NodeId, found: &[Pair], f: impl FnOnce(&mut LandmarkSettings)) {
    if let Some(NodeType::WrapLandmarks { settings }) =
        graph.nodes.iter_mut().find(|n| n.id == id).map(|n| &mut n.node_type)
    {
        settings.editable(found);
        f(settings);
    }
}

impl Viewer {
    /// While a Wrap Landmarks node is selected: picking and dragging its
    /// pairs. True then (the left button is the landmarks', not
    /// selection's).
    pub(super) fn landmarks(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        view: &crate::core::poly::PickView,
        input: &mut ViewerInput,
        free: bool,
    ) -> bool {
        self.marks.shapes.clear();
        let subnets = input.subnets;
        let eval = |sid: crate::types::IceGraphId, g: &crate::core::geo::Geo, t: &[crate::ice::Reference]| {
            subnets
                .get(sid)
                .map(|sg| sg.evaluate(g, t))
                .unwrap_or_else(|| g.clone())
        };
        let Some(m) = marking(input.graph, &eval) else {
            self.marks.node = None;
            self.marks.pending = None;
            self.marks.drag = None;
            return false;
        };
        if self.marks.node != Some(m.node) {
            self.marks.node = Some(m.node);
            self.marks.pending = None;
            self.marks.drag = None;
        }
        let st = &mut self.marks;
        let found = m.resolved.pairs.clone();

        // Normals, to dim the ends on the far side.
        let base_id = m.base.vertices.as_ptr() as usize;
        if st.base_normals.as_ref().is_none_or(|(k, _)| *k != base_id) {
            st.base_normals = Some((base_id, Arc::new(point_normals(&m.base))));
        }
        let base_normals = st.base_normals.as_ref().map(|x| x.1.clone()).unwrap_or_default();
        let scan_id = Arc::as_ptr(&m.scan) as usize;
        if st.scan_normals.0 != scan_id {
            st.scan_normals = (scan_id, HashMap::new());
        }

        let to_screen = |p: Vec3| view.project(p).map(|s| rect.min + egui::vec2(s.x, s.y));
        let base_at = |v: u32| Vec3::from(m.base.vertices.get(v as usize).copied().unwrap_or_default());
        let scan_at = |p: Vec3| m.view.transform_point3(p);
        let ends: Vec<(Vec3, Vec3)> = found
            .iter()
            .map(|p| (base_at(p.base), scan_at(Vec3::from(p.scan))))
            .collect();

        let (pos, pressed, down, delete, escape) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.button_pressed(egui::PointerButton::Primary),
                i.pointer.button_down(egui::PointerButton::Primary),
                i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let over = pos.is_some_and(|p| rect.contains(p));
        let keys = over && !ctx.egui_wants_keyboard_input();

        // The dot under the pointer.
        let hot = pos.filter(|_| free).and_then(|p| {
            let mut best: Option<(f32, usize, Side)> = None;
            for (k, (b, s)) in ends.iter().enumerate() {
                for (w, side) in [(*b, Side::Base), (*s, Side::Scan)] {
                    if let Some(q) = to_screen(w) {
                        let d = q.distance(p);
                        if d < 9.0 && best.is_none_or(|x| d < x.0) {
                            best = Some((d, k, side));
                        }
                    }
                }
            }
            best.map(|b| (b.1, b.2))
        });

        // What is under the pointer: the end a click there makes.
        let under = |only: Option<Side>| -> Option<(End, Vec3)> {
            let p = pos.filter(|p| rect.contains(*p))?;
            let (o, d) = view.ray(Vec2::new(p.x - rect.min.x, p.y - rect.min.y));
            let on_base = (only != Some(Side::Scan))
                .then(|| hit(o, d, &m.base, &Mat4::IDENTITY))
                .flatten();
            let on_scan = (only != Some(Side::Base))
                .then(|| hit(o, d, &m.scan, &m.view))
                .flatten();
            match (on_base, on_scan) {
                (Some(b), s) if s.is_none_or(|s| b.0 <= s.0) => {
                    let at = o + d * b.0;
                    let t = &m.base.indices[b.1..b.1 + 3];
                    let v = *t.iter().min_by(|x, y| {
                        base_at(**x)
                            .distance_squared(at)
                            .total_cmp(&base_at(**y).distance_squared(at))
                    })?;
                    Some((End::Base(v), base_at(v)))
                }
                (_, Some(s)) => {
                    let at = o + d * s.0;
                    Some((End::Scan(m.view.inverse().transform_point3(at)), at))
                }
                _ => None,
            }
        };

        let id = m.node;
        // Dragging a dot: it slides over its mesh.
        if let Some((k, side)) = st.drag {
            if down {
                if let Some((end, _)) = under(Some(side)) {
                    edit(input.graph, id, &found, |s| {
                        if let Some(p) = s.pairs.get_mut(k) {
                            match end {
                                End::Base(v) if p.base != v => p.base = v,
                                End::Scan(at) if p.scan != at.to_array() => p.scan = at.to_array(),
                                _ => return,
                            }
                            p.by_hand = true;
                        }
                    });
                }
            } else {
                st.drag = None;
            }
        } else if pressed && free {
            if let Some((k, side)) = hot {
                st.drag = Some((k, side));
                st.pending = None;
                edit(input.graph, id, &found, |s| s.selected = Some(k));
            } else if let Some((end, _)) = under(None) {
                match st.pending {
                    Some(first) if first.side() != end.side() => {
                        let (base, scan) = match (first, end) {
                            (End::Base(v), End::Scan(at)) | (End::Scan(at), End::Base(v)) => (v, at),
                            _ => unreachable!(),
                        };
                        edit(input.graph, id, &found, |s| {
                            s.pairs.push(Pair {
                                base,
                                scan: scan.to_array(),
                                by_hand: true,
                            });
                            s.selected = Some(s.pairs.len() - 1);
                        });
                        st.pending = None;
                    }
                    _ => st.pending = Some(end),
                }
            } else {
                st.pending = None;
                if m.selected.is_some() {
                    edit(input.graph, id, &found, |s| s.selected = None);
                }
            }
        }
        if keys && escape {
            if st.pending.take().is_none() && m.selected.is_some() {
                edit(input.graph, id, &found, |s| s.selected = None);
            }
        }
        if keys && delete {
            if let Some(k) = m.selected.filter(|k| *k < found.len()) {
                edit(input.graph, id, &found, |s| {
                    s.pairs.remove(k);
                    s.selected = None;
                });
            }
        }

        // Drawn: the dotted lines, then the dots and their numbers, dimmed on
        // the far side of their mesh.
        let eye = view.eye;
        let mut shapes = vec![];
        let mut dots = vec![];
        for (k, (p, (b, s))) in found.iter().zip(&ends).enumerate() {
            let nb = base_normals.get(p.base as usize).copied().unwrap_or(Vec3::ZERO);
            let key = bits(Vec3::from(p.scan));
            let ns = *st
                .scan_normals
                .1
                .entry(key)
                .or_insert_with(|| nearest_normal(&m.scan, Vec3::from(p.scan)));
            let facing = |n: Vec3, at: Vec3| n == Vec3::ZERO || n.dot(eye - at) > 0.0;
            let on = m.selected == Some(k) || st.drag.is_some_and(|d| d.0 == k);
            let hot_here = |side: Side| hot == Some((k, side));
            let (sb, ss) = (to_screen(*b), to_screen(*s));
            let (fb, fs) = (facing(nb, *b), facing(ns, *s));
            if let (Some(sb), Some(ss)) = (sb, ss) {
                dashed(&mut shapes, sb, ss, ink(p.by_hand, on, fb && fs));
            }
            let n = (k + 1).to_string();
            for (at, f, side) in [(sb, fb, Side::Base), (ss, fs, Side::Scan)] {
                if let Some(at) = at {
                    dots.push((at, n.clone(), ink(p.by_hand, on, f), on || hot_here(side)));
                }
            }
        }
        // A pair begun: its end, and a dotted line to where the pointer is.
        if let Some(first) = st.pending {
            let w = match first {
                End::Base(v) => base_at(v),
                End::Scan(at) => scan_at(at),
            };
            let c = egui::Color32::WHITE;
            if let Some(a) = to_screen(w) {
                let other = match first.side() {
                    Side::Base => Side::Scan,
                    Side::Scan => Side::Base,
                };
                let to = under(Some(other)).and_then(|(_, w)| to_screen(w)).or(pos);
                if let Some(to) = to {
                    dashed(&mut shapes, a, to, c);
                }
                dots.push((a, (found.len() + 1).to_string(), c, true));
            }
        }
        // Where a click would put an end.
        if free && hot.is_none() && st.drag.is_none() {
            if let Some((_, w)) = under(None) {
                if let Some(at) = to_screen(w) {
                    shapes.push(egui::Shape::circle_stroke(
                        at,
                        5.0,
                        egui::Stroke::new(1.2, egui::Color32::from_white_alpha(200)),
                    ));
                }
            }
        }
        for (at, n, c, big) in dots {
            dot(&mut shapes, ctx, at, &n, c, big);
        }
        // What the buttons do, along the bottom.
        let help = if st.pending.is_some() {
            "Wrap Landmarks: now click its place on the other mesh  ·  Esc drops it"
        } else {
            "Wrap Landmarks: click a point on the Base, then its place on the Scan  ·  drag a number to slide it  ·  Delete  ·  Esc"
        };
        let galley = ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                help.into(),
                egui::FontId::proportional(12.0),
                egui::Color32::from_gray(235),
            )
        });
        let at = egui::pos2(rect.min.x + 12.0, rect.max.y - 40.0 - galley.size().y);
        shapes.push(egui::Shape::rect_filled(
            egui::Rect::from_min_size(at - egui::vec2(6.0, 3.0), galley.size() + egui::vec2(12.0, 6.0)),
            4.0,
            egui::Color32::from_black_alpha(150),
        ));
        shapes.push(egui::Shape::galley(at, galley, egui::Color32::from_gray(235)));
        st.shapes = shapes;
        true
    }

    /// The marking's dots, lines and numbers, over the picture.
    pub(super) fn draw_landmarks(&mut self, ui: &egui::Ui, rect: egui::Rect) {
        if self.marks.shapes.is_empty() {
            return;
        }
        ui.painter_at(rect).extend(std::mem::take(&mut self.marks.shapes));
    }
}
