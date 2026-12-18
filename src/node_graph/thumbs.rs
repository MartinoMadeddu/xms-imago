//! A Load Image node's preview: the frame it reads, small, through the Image
//! Viewer's view, as Illusion's, Shake's and Nuke's loaders show it. Read on
//! a thread of its own the first time a file is shown; the node shows its
//! plain body until then.

use std::collections::HashMap;
use std::sync::Mutex;

/// The preview's largest size, in pixels.
pub const SIDE: (usize, usize) = (192, 108);

/// A file's preview, read: its pixels for the screen, and the file's size.
#[derive(Clone)]
pub struct Thumb {
    pub image: egui::ColorImage,
    pub size: (usize, usize),
}

enum Entry {
    Reading,
    Read(Option<Thumb>),
    Shown(Option<(egui::TextureHandle, (usize, usize))>),
}

static THUMBS: Mutex<Option<HashMap<(String, String), Entry>>> = Mutex::new(None);

/// The preview of `file` in colour space `space` (empty: the rendering
/// space) and the file's size, as a texture; None while it is read or when it
/// cannot be. The first call starts the reading.
pub fn get(ctx: &egui::Context, file: &str, space: &str) -> Option<(egui::TextureHandle, (usize, usize))> {
    let key = (file.to_string(), space.to_string());
    let mut guard = THUMBS.lock().ok()?;
    let map = guard.get_or_insert_with(HashMap::new);
    // A sequence playing: no frame read for its preview (that is the
    // playback cache's work); the last one shown stays
    if crate::playback_cache::playing() && !map.contains_key(&key) {
        return LAST.lock().ok()?.clone();
    }
    let shown = get_in(ctx, map, key);
    if let (Some(t), Ok(mut last)) = (&shown, LAST.lock()) {
        *last = Some(t.clone());
    }
    shown
}

/// The preview shown last (kept up while a sequence plays).
static LAST: Mutex<Option<(egui::TextureHandle, (usize, usize))>> = Mutex::new(None);

fn get_in(
    ctx: &egui::Context,
    map: &mut HashMap<(String, String), Entry>,
    key: (String, String),
) -> Option<(egui::TextureHandle, (usize, usize))> {
    match map.get_mut(&key) {
        Some(Entry::Shown(t)) => t.clone(),
        Some(Entry::Reading) => None,
        Some(e @ Entry::Read(_)) => {
            let Entry::Read(t) = std::mem::replace(e, Entry::Reading) else {
                unreachable!()
            };
            let shown = t.map(|t| {
                (
                    ctx.load_texture(format!("thumb {}", key.0), t.image, egui::TextureOptions::LINEAR),
                    t.size,
                )
            });
            *e = Entry::Shown(shown.clone());
            shown
        }
        None => {
            // A few kept: an old sequence's frames let go
            if map.len() > 64 {
                map.retain(|_, e| matches!(e, Entry::Reading));
            }
            map.insert(key.clone(), Entry::Reading);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let t = read(&key.0, &key.1);
                if let Ok(mut g) = THUMBS.lock() {
                    if let Some(m) = g.as_mut() {
                        m.insert(key, Entry::Read(t));
                    }
                }
                ctx.request_repaint();
            });
            None
        }
    }
}

/// The file's beauty, made small (each preview pixel the nearest of the
/// file's) and taken through the Image Viewer's view.
fn read(file: &str, space: &str) -> Option<Thumb> {
    let img = crate::core::image_file::read(file).ok()?;
    let rgba = img.layers().into_iter().find(|l| l.name == "RGBA").map(|l| l.rgba)?;
    let (w, h) = (img.width.max(1), img.height.max(1));
    let k = (SIDE.0 as f32 / w as f32).min(SIDE.1 as f32 / h as f32).min(1.0);
    let (tw, th) = (((w as f32 * k) as usize).max(1), ((h as f32 * k) as usize).max(1));
    let at = |c: Option<usize>, i: usize, or: f32| c.map_or(or, |c| img.channels[c].values[i]);
    let mut px: Vec<[f32; 4]> = (0..tw * th)
        .map(|j| {
            let (x, y) = (j % tw, j / tw);
            let i = (y * h / th) * w + x * w / tw;
            [
                at(rgba[0], i, 0.0),
                at(rgba[1], i, 0.0),
                at(rgba[2], i, 0.0),
                at(rgba[3], i, 1.0),
            ]
        })
        .collect();
    let view = crate::colour::view(crate::colour::Pane::ImageViewer);
    if let Ok(cpu) = crate::colour::Colour::get().cpu(space, &view) {
        cpu.apply(&mut px);
    }
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let bytes: Vec<u8> = px
        .iter()
        .flat_map(|p| [byte(p[0]), byte(p[1]), byte(p[2]), 255])
        .collect();
    Some(Thumb {
        image: egui::ColorImage::from_rgba_unmultiplied([tw, th], &bytes),
        size: (img.width, img.height),
    })
}
