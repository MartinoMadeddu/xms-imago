//! Texture files for the viewport.
//!
//! Decoding a set of large images takes seconds, so it happens on background
//! threads. The viewport asks for a file; until it is ready the surface shows
//! its plain colour. `generation` moves each time a file finishes, which is the
//! viewport's cue to rebuild its materials.
//!
//! PNG, JPEG, TIFF and OpenEXR are read, into the working space (ACEScg), by
//! the renderers' Auto rule: a float image (EXR) is taken as already in it,
//! and only encoded with sRGB's curve for the GPU; an 8-bit image is sRGB,
//! its colours converted from Rec.709's primaries to ACEScg's.
//! A `<UDIM>` path is its tiles laid out side by side in one image, tile 1001
//! at the bottom left, as the tiles lie in UV space: `tiles` says how many
//! across and up, and the viewport scales the UVs to match.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Largest side kept unless Settings > Viewer > Textures say otherwise.
/// Larger images are reduced: the viewport is a preview.
pub const MAX_SIDE: u32 = 1024;
/// GPU memory the scene's textures may take, in MB, unless Settings say
/// otherwise.
pub const MEMORY_MB: u32 = 1024;

/// Texture Size: the largest side an image is decoded at (512, 1024, 2048).
static SIZE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Texture Memory, in MB: what the scene's textures may take on the GPU.
static BUDGET_MB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// What the scene's textures take on the GPU now, in bytes (the Memory
/// overlay shows it).
static ON_GPU: AtomicU64 = AtomicU64::new(0);

fn settings_file() -> Option<PathBuf> {
    crate::file_browser::config_path("viewer_textures.txt")
}

/// Texture Size and Texture Memory, read from their file once.
fn load_settings() {
    if SIZE.load(Ordering::Relaxed) != 0 {
        return;
    }
    let (mut size, mut mb) = (MAX_SIDE, MEMORY_MB);
    let text = settings_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    for line in text.lines() {
        match line
            .split_once('=')
            .map(|(k, v)| (k.trim(), v.trim().parse::<u32>().ok()))
        {
            Some(("size", Some(v))) if [512, 1024, 2048].contains(&v) => size = v,
            Some(("memory_mb", Some(v))) if v >= 64 => mb = v,
            _ => {}
        }
    }
    SIZE.store(size, Ordering::Relaxed);
    BUDGET_MB.store(mb, Ordering::Relaxed);
}

/// The largest side an image is decoded at.
pub fn size() -> u32 {
    load_settings();
    SIZE.load(Ordering::Relaxed)
}

/// What the scene's textures may take on the GPU, in bytes.
pub fn budget() -> u64 {
    load_settings();
    BUDGET_MB.load(Ordering::Relaxed) as u64 * 1024 * 1024
}

/// Texture Size and Texture Memory set and saved. A new size decodes every
/// file again at it.
pub fn set(size: u32, memory_mb: u32) {
    load_settings();
    let resized = SIZE.swap(size, Ordering::Relaxed) != size;
    BUDGET_MB.store(memory_mb.max(64), Ordering::Relaxed);
    if let Some(f) = settings_file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, format!("size={size}\nmemory_mb={}\n", memory_mb.max(64)));
    }
    if resized {
        if let Ok(mut c) = CACHE.lock() {
            *c = None;
        }
    }
    touch();
}

/// What the scene's textures take on the GPU now, in bytes.
pub fn on_gpu() -> u64 {
    ON_GPU.load(Ordering::Relaxed)
}

pub fn set_on_gpu(bytes: u64) {
    ON_GPU.store(bytes, Ordering::Relaxed);
}

/// Decoded images not in `used` let go, when what is decoded is over the
/// budget: the Viewer keeps those it shows (they are on the GPU), files no
/// longer shown are read again if they come back.
pub fn release_unused(used: &std::collections::HashSet<PathBuf>) {
    let Ok(mut guard) = CACHE.lock() else { return };
    let Some(cache) = guard.as_mut() else { return };
    let held: u64 = cache
        .values()
        .map(|s| match s {
            State::Ready(d) => d.pixels.len() as u64,
            _ => 0,
        })
        .sum();
    if held > budget() {
        cache.retain(|p, s| !matches!(s, State::Ready(_)) || used.contains(p));
    }
}

/// How many of each texture's largest sizes to leave off the GPU so that
/// they all fit in `budget` bytes: the largest made smaller first, a level
/// (a quarter of its bytes) at a time. `sizes`: each one's bytes, all its
/// levels.
pub fn fit(sizes: &[u64], budget: u64) -> Vec<u32> {
    let mut skip = vec![0u32; sizes.len()];
    let mut now: Vec<u64> = sizes.to_vec();
    let mut total: u64 = now.iter().sum();
    while total > budget {
        let Some((i, _)) = now
            .iter()
            .enumerate()
            .filter(|(_, b)| **b > 4 * 4)
            .max_by_key(|(_, b)| **b)
        else {
            break;
        };
        let less = now[i] / 4;
        total -= now[i] - less;
        now[i] = less;
        skip[i] += 1;
    }
    skip
}

/// A decoded image with its chain of half-size copies, ready for the GPU.
#[derive(Debug)]
pub struct Decoded {
    pub width: u32,
    pub height: u32,
    /// How many sizes `pixels` holds, the full size first.
    pub levels: u32,
    /// RGBA, eight bits a channel, every level one after the other.
    pub pixels: Vec<u8>,
    /// True when some pixel is not fully opaque.
    pub has_alpha: bool,
    /// UDIM tiles across and up the image: [1, 1] for an ordinary texture.
    pub tiles: [u32; 2],
}

enum State {
    Loading,
    Ready(Arc<Decoded>),
    /// Why it could not be shown
    Failed(String),
}

static CACHE: Mutex<Option<HashMap<PathBuf, State>>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Counts finished files and changes of display mode.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Have the viewport rebuild what it shows.
pub fn touch() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// Files still being decoded.
/// The textures that could not be shown, and why: the Viewer says so (the
/// surface shows its plain colour).
pub fn failures() -> Vec<(PathBuf, String)> {
    let Ok(guard) = CACHE.lock() else { return vec![] };
    let mut out: Vec<(PathBuf, String)> = guard
        .as_ref()
        .map(|m| {
            m.iter()
                .filter_map(|(p, s)| match s {
                    State::Failed(why) => Some((p.clone(), why.clone())),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

pub fn pending() -> usize {
    CACHE
        .lock()
        .ok()
        .and_then(|c| {
            c.as_ref()
                .map(|m| m.values().filter(|s| matches!(s, State::Loading)).count())
        })
        .unwrap_or(0)
}

/// Half-size copy of an RGBA image, each pixel the mean of the four it covers.
fn halve(src: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            let (x0, y0) = ((x * 2).min(w - 1), (y * 2).min(h - 1));
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            for c in 0..4 {
                let at = |px: u32, py: u32| src[((py * w + px) * 4 + c) as usize] as u32;
                out[((y * nw + x) * 4 + c) as usize] =
                    ((at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1) + 2) / 4) as u8;
            }
        }
    }
    (out, nw, nh)
}

/// An RGBA image with its smaller copies down to one pixel.
pub fn with_levels(pixels: Vec<u8>, width: u32, height: u32) -> Decoded {
    let has_alpha = pixels.chunks_exact(4).any(|p| p[3] < 250);
    let mut all = pixels;
    let (mut start, mut w, mut h, mut levels) = (0usize, width, height, 1u32);
    while w > 1 || h > 1 {
        let (next, nw, nh) = halve(&all[start..], w, h);
        start = all.len();
        all.extend_from_slice(&next);
        (w, h) = (nw, nh);
        levels += 1;
    }
    Decoded {
        width,
        height,
        levels,
        pixels: all,
        has_alpha,
        tiles: [1, 1],
    }
}

/// Linear light to an sRGB byte.
fn srgb(x: f32) -> u8 {
    let x = if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
    let s = if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

/// Linear Rec.709 to ACEScg (Bradford D65 to D60), as OpenColorIO's.
const REC709_TO_ACESCG: [[f32; 3]; 3] = [
    [0.613_097, 0.339_523, 0.047_379],
    [0.070_194, 0.916_354, 0.013_452],
    [0.020_616, 0.109_570, 0.869_815],
];

/// An sRGB byte's linear value.
fn linear(b: u8) -> f32 {
    let s = b as f32 / 255.0;
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// An sRGB pixel (Rec.709's primaries) in ACEScg, kept on sRGB's curve.
fn srgb_to_acescg(p: [u8; 4], lut: &[f32; 256]) -> [u8; 4] {
    let c = [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]];
    let m = REC709_TO_ACESCG;
    let at = |r: usize| srgb(m[r][0] * c[0] + m[r][1] * c[1] + m[r][2] * c[2]);
    [at(0), at(1), at(2), p[3]]
}

/// An image as eight-bit RGBA on sRGB's curve, in the working space (ACEScg):
/// a float one (EXR) as it is, an eight-bit one converted from sRGB.
fn to_srgb8(img: image::DynamicImage) -> image::RgbaImage {
    use image::DynamicImage as D;
    match img {
        D::ImageRgb32F(_) | D::ImageRgba32F(_) => {
            let f = img.into_rgba32f();
            let (w, h) = f.dimensions();
            let px: Vec<u8> = f
                .into_raw()
                .chunks_exact(4)
                .flat_map(|p| {
                    [
                        srgb(p[0]),
                        srgb(p[1]),
                        srgb(p[2]),
                        (p[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
                    ]
                })
                .collect();
            image::RgbaImage::from_raw(w, h, px).unwrap_or_default()
        }
        other => {
            let mut rgba = other.into_rgba8();
            let lut: [f32; 256] = std::array::from_fn(|i| linear(i as u8));
            for p in rgba.pixels_mut() {
                p.0 = srgb_to_acescg(p.0, &lut);
            }
            rgba
        }
    }
}

/// An image file read, or why not: not there, or a format (or a kind of a
/// format, as a tiled TIFF) the reader does not know. Its format from its
/// extension first (TGA has no signature to find it by), else from what it
/// holds.
fn read_why(path: &Path) -> Result<image::DynamicImage, String> {
    let not_read = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => "not found".to_string(),
        _ => e.to_string(),
    };
    // A TIFF (a .tx among them) is read at the level it is shown at.
    let tiff_error = if is_tiff(path).map_err(not_read)? {
        match read_tiff(path, size()) {
            Ok(img) => return Ok(img),
            Err(e) => Some(e),
        }
    } else {
        None
    };
    // An OpenEXR too, read at the size shown as it is decoded.
    let tiff_error = match tiff_error {
        None if is_exr(path).map_err(not_read)? => match read_exr(path, size()) {
            Ok(img) => return Ok(img),
            Err(e) => Some(e),
        },
        other => other,
    };
    let bytes = std::fs::read(path).map_err(not_read)?;
    // Without the image crate's 512 MB limit: an 8K float image needs 1 GB
    // while it is decoded, and was refused.
    let with_format = |format: image::ImageFormat| {
        let mut r = image::ImageReader::with_format(std::io::Cursor::new(&bytes), format);
        r.no_limits();
        r.decode()
    };
    let guessed = || {
        let mut r = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(image::ImageError::IoError)?;
        r.no_limits();
        r.decode()
    };
    match image::ImageFormat::from_path(path) {
        Ok(format) => with_format(format).or_else(|first| guessed().map_err(|_| first)),
        Err(_) => guessed(),
    }
    .map_err(|e| tiff_error.unwrap_or_else(|| e.to_string()))
}

/// True when the file starts as an OpenEXR does.
fn is_exr(path: &Path) -> std::io::Result<bool> {
    use std::io::Read;
    let mut head = [0u8; 4];
    let n = std::fs::File::open(path)?.read(&mut head)?;
    Ok(n == 4 && head == [0x76, 0x2f, 0x31, 0x01])
}

/// An OpenEXR at about `side` pixels across, as linear RGBA, without the
/// whole image in memory: a mipmapped one (maketx, OIIO) reads only its
/// smallest level at least `side` across; any other is made smaller as its
/// blocks are decoded (each output pixel the mean of the ones it covers),
/// so a 16K scan-line EXR takes the memory of the image shown, not 4 GB.
/// Only the chunks of the part shown are decoded: the first part with
/// R, G and B (else Y, a grey; else its first channel), its alpha if it has
/// one. Other layers in the same part (`depth.R`...) are skipped when
/// put together, though decoded with it, as EXR stores them.
fn read_exr(path: &Path, side: u32) -> Result<image::DynamicImage, String> {
    use exr::block::{self, reader::ChunksReader};
    use exr::meta::attribute::{LevelMode, SampleType};
    use exr::meta::BlockDescription;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let reader = block::read(std::io::BufReader::new(file), false).map_err(|e| e.to_string())?;
    let headers = reader.headers().to_vec();
    // The part shown and the channels read for red, green, blue and alpha.
    let named = |h: &exr::meta::header::Header, name: &str| h.channels.list.iter().position(|c| c.name.eq(name));
    let (layer, rgba) = headers
        .iter()
        .enumerate()
        .find_map(|(i, h)| {
            let (r, g, b) = (named(h, "R")?, named(h, "G")?, named(h, "B")?);
            Some((i, [Some(r), Some(g), Some(b), named(h, "A")]))
        })
        .or_else(|| {
            let h = headers.first()?;
            let y = named(h, "Y").unwrap_or(0);
            Some((0, [Some(y), Some(y), Some(y), named(h, "A")]))
        })
        .ok_or("no image in the file")?;
    let header = &headers[layer];
    if header.deep {
        return Err("deep EXR is not shown".into());
    }
    // The level read: the smallest at least `side` across, of a mipmap.
    let full = header.layer_size;
    let (level, size) = match header.blocks {
        BlockDescription::Tiles(t) if t.level_mode != LevelMode::Singular => {
            let levels: Vec<(usize, exr::math::Vec2<usize>)> =
                exr::meta::mip_map_levels(t.rounding_mode, full).collect();
            let pick = levels
                .iter()
                .rposition(|(_, s)| s.width().max(s.height()) >= side as usize)
                .unwrap_or(0);
            let (index, size) = levels[pick];
            (exr::math::Vec2(index, index), size)
        }
        _ => (exr::math::Vec2(0, 0), full),
    };
    // Each output pixel the mean of a `k` x `k` square of the level's, `k`
    // as large as keeps the output at least `side` across (the rest of the
    // way is made smaller after, as for every texture).
    let k = (size.width().max(size.height()) / (side as usize).max(1)).max(1);
    let (ow, oh) = (size.width().div_ceil(k), size.height().div_ceil(k));
    let mut sum = vec![0f32; ow * oh * 4];
    let mut count = vec![0u32; ow * oh];
    let types: Vec<SampleType> = header.channels.list.iter().map(|c| c.sample_type).collect();
    let chunks = reader
        .filter_chunks(false, |_, _, b| b.layer == layer && b.level == level)
        .map_err(|e| e.to_string())?;
    chunks
        .decompress_parallel(false, |meta, b| {
            let channels = &meta.headers[layer].channels;
            for line in b.lines(channels) {
                let at = line.location;
                let slots: Vec<usize> = (0..4).filter(|&s| rgba[s] == Some(at.channel)).collect();
                if slots.is_empty() {
                    continue;
                }
                let y = at.position.y() / k;
                if y >= oh {
                    continue;
                }
                let first = at.channel == rgba[0].unwrap_or(usize::MAX);
                let mut put = |i: usize, v: f32| {
                    let x = (at.position.x() + i) / k;
                    if x < ow {
                        let px = y * ow + x;
                        for &s in &slots {
                            sum[px * 4 + s] += v;
                        }
                        if first {
                            count[px] += 1;
                        }
                    }
                };
                match types[at.channel] {
                    SampleType::F16 => {
                        for (i, v) in line.read_samples::<exr::prelude::f16>().enumerate() {
                            put(i, v?.to_f32());
                        }
                    }
                    SampleType::F32 => {
                        for (i, v) in line.read_samples::<f32>().enumerate() {
                            put(i, v?);
                        }
                    }
                    SampleType::U32 => {
                        for (i, v) in line.read_samples::<u32>().enumerate() {
                            put(i, v? as f32);
                        }
                    }
                }
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    let has_alpha = rgba[3].is_some();
    for (px, n) in count.iter().enumerate() {
        let n = (*n).max(1) as f32;
        for c in 0..4 {
            sum[px * 4 + c] /= n;
        }
        if !has_alpha {
            sum[px * 4 + 3] = 1.0;
        }
    }
    let buffer = image::ImageBuffer::from_raw(ow as u32, oh as u32, sum).ok_or("an EXR of no pixels")?;
    Ok(image::DynamicImage::ImageRgba32F(buffer))
}

/// True when the file starts as a TIFF does (`.tx`, `.tif`, ...).
fn is_tiff(path: &Path) -> std::io::Result<bool> {
    use std::io::Read;
    let mut head = [0u8; 4];
    let mut f = std::fs::File::open(path)?;
    let n = f.read(&mut head)?;
    Ok(n == 4 && (head == *b"II*\0" || head == *b"MM\0*" || head == *b"II+\0" || head == *b"MM\0+"))
}

/// A TIFF at the smallest of its levels at least `side` pixels across (the
/// largest when none is): a `.tx` made by maketx or txmake keeps its
/// smaller copies (mip levels) after the image, so a 16K texture shown at
/// 1024 reads its 1024 level only, not the whole image. 8 and 16-bit,
/// half and float, grey, RGB and RGBA, tiled or in strips, and planar
/// (one plane a colour, txmake's and `maketx --separate`) are read.
fn read_tiff(path: &Path, side: u32) -> Result<image::DynamicImage, String> {
    use tiff::decoder::{Decoder, Limits};
    let open = || -> Result<Decoder<std::io::BufReader<std::fs::File>>, String> {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        Ok(Decoder::new(std::io::BufReader::new(f))
            .map_err(|e| e.to_string())?
            .with_limits(Limits::unlimited()))
    };
    let mut d = open()?;
    // The levels: each image after the first no larger than the one
    // before. Other pages (a multi-page TIFF) are not levels.
    let mut levels = vec![d.dimensions().map_err(|e| e.to_string())?];
    while d.more_images() {
        if d.next_image().is_err() {
            break;
        }
        let Ok((w, h)) = d.dimensions() else { break };
        let (pw, ph) = levels[levels.len() - 1];
        if w > pw || h > ph || (w, h) == (pw, ph) {
            break;
        }
        levels.push((w, h));
    }
    let level = levels.iter().rposition(|&(w, h)| w.max(h) >= side).unwrap_or(0);
    d.seek_to_image(level).map_err(|e| e.to_string())?;
    let (w, h) = levels[level];
    let colour = d.colortype().map_err(|e| e.to_string())?;
    let planar = d
        .find_tag_unsigned::<u16>(tiff::tags::Tag::PlanarConfiguration)
        .ok()
        .flatten()
        == Some(2);
    // Alpha stored multiplied in (ExtraSamples 1, as maketx writes it).
    let premultiplied = d
        .find_tag_unsigned_vec::<u16>(tiff::tags::Tag::ExtraSamples)
        .ok()
        .flatten()
        .is_some_and(|e| e.first() == Some(&1));
    let data = if planar {
        read_planes(&mut d, w, h, channels(colour)?)?
    } else {
        d.read_image().map_err(|e| e.to_string())?
    };
    let img = tiff_image(data, colour, w, h)?;
    Ok(if premultiplied { unpremultiply(img) } else { img })
}

/// Colours divided by their alpha, where there is one.
fn unpremultiply(img: image::DynamicImage) -> image::DynamicImage {
    use image::DynamicImage as D;
    fn each<T: Copy>(px: &mut [T], n: usize, f: impl Fn(T, T) -> T) {
        for p in px.chunks_exact_mut(n) {
            let a = p[n - 1];
            for c in p[..n - 1].iter_mut() {
                *c = f(*c, a);
            }
        }
    }
    let div = |c: f32, a: f32, max: f32| if a > 0.0 { (c * max / a).min(max) } else { c };
    match img {
        D::ImageRgba8(mut b) => {
            each(&mut b, 4, |c, a| div(c as f32, a as f32, 255.0).round() as u8);
            D::ImageRgba8(b)
        }
        D::ImageLumaA8(mut b) => {
            each(&mut b, 2, |c, a| div(c as f32, a as f32, 255.0).round() as u8);
            D::ImageLumaA8(b)
        }
        D::ImageRgba16(mut b) => {
            each(&mut b, 4, |c, a| div(c as f32, a as f32, 65535.0).round() as u16);
            D::ImageRgba16(b)
        }
        D::ImageLumaA16(mut b) => {
            each(&mut b, 2, |c, a| div(c as f32, a as f32, 65535.0).round() as u16);
            D::ImageLumaA16(b)
        }
        D::ImageRgba32F(mut b) => {
            each(&mut b, 4, |c, a| if a > 0.0 { c / a } else { c });
            D::ImageRgba32F(b)
        }
        other => other,
    }
}

fn channels(colour: tiff::ColorType) -> Result<u32, String> {
    use tiff::ColorType as C;
    Ok(match colour {
        C::Gray(_) => 1,
        C::GrayA(_) => 2,
        C::RGB(_) => 3,
        C::RGBA(_) => 4,
        other => return Err(format!("a TIFF of {other:?} is not read")),
    })
}

/// A planar image (each colour on its own) put together pixel by pixel. The
/// tiff crate reads one plane only, and sizes the chunks of the others
/// wrongly, so each chunk's place is worked out here.
fn read_planes(
    d: &mut tiff::decoder::Decoder<std::io::BufReader<std::fs::File>>,
    w: u32,
    h: u32,
    planes: u32,
) -> Result<tiff::decoder::DecodingResult, String> {
    use tiff::decoder::{ChunkType, DecodingResult as R};
    let (cw, ch) = d.chunk_dimensions();
    let (cw, ch) = match d.get_chunk_type() {
        ChunkType::Tile => (cw, ch),
        ChunkType::Strip => (w, ch),
    };
    let across = w.div_ceil(cw.max(1));
    let per_plane = across * h.div_ceil(ch.max(1));
    let n = (w * h * planes) as usize;
    let mut out: Option<R> = None;
    for p in 0..planes {
        for i in 0..per_plane {
            let index = p * per_plane + i;
            let stride = d.chunk_data_dimensions(index).0 as usize;
            let chunk = d.read_chunk(index).map_err(|e| e.to_string())?;
            let (tx, ty) = (i % across, i / across);
            let (dw, dh) = (cw.min(w - tx * cw), ch.min(h - ty * ch));
            let at = |x: u32, y: u32| {
                (
                    (((ty * ch + y) * w + tx * cw + x) * planes + p) as usize,
                    (y as usize) * stride + x as usize,
                )
            };
            macro_rules! put {
                ($v:ident, $variant:ident, $zero:expr) => {{
                    let o = out.get_or_insert_with(|| R::$variant(vec![$zero; n]));
                    let R::$variant(o) = o else {
                        return Err("planes of different kinds".into());
                    };
                    for y in 0..dh {
                        for x in 0..dw {
                            let (to, from) = at(x, y);
                            o[to] = *$v.get(from).ok_or("a chunk shorter than its size")?;
                        }
                    }
                }};
            }
            match chunk {
                R::U8(v) => put!(v, U8, 0u8),
                R::U16(v) => put!(v, U16, 0u16),
                R::F32(v) => put!(v, F32, 0f32),
                R::F16(v) => {
                    let v: Vec<f32> = v.into_iter().map(|x| x.to_f32()).collect();
                    put!(v, F32, 0f32)
                }
                _ => return Err("a planar TIFF of this sample type is not read".into()),
            }
        }
    }
    out.ok_or_else(|| "an empty TIFF".into())
}

/// Decoded TIFF samples as an image.
fn tiff_image(
    data: tiff::decoder::DecodingResult,
    colour: tiff::ColorType,
    w: u32,
    h: u32,
) -> Result<image::DynamicImage, String> {
    use image::{DynamicImage as D, ImageBuffer as B};
    use tiff::decoder::DecodingResult as R;
    let n = channels(colour)?;
    let short = || "fewer samples than the image's size".to_string();
    // Floats in RGB or RGBA: grey is spread to the three colours.
    let floats = |v: Vec<f32>| -> Result<D, String> {
        let px = (w * h) as usize;
        if v.len() < px * n as usize {
            return Err(short());
        }
        let rgba: Vec<f32> = (0..px)
            .flat_map(|i| {
                let s = &v[i * n as usize..(i + 1) * n as usize];
                match n {
                    1 => [s[0], s[0], s[0], 1.0],
                    2 => [s[0], s[0], s[0], s[1]],
                    3 => [s[0], s[1], s[2], 1.0],
                    _ => [s[0], s[1], s[2], s[3]],
                }
            })
            .collect();
        Ok(D::ImageRgba32F(B::from_raw(w, h, rgba).ok_or_else(short)?))
    };
    Ok(match data {
        R::U8(v) => match n {
            1 => D::ImageLuma8(B::from_raw(w, h, v).ok_or_else(short)?),
            2 => D::ImageLumaA8(B::from_raw(w, h, v).ok_or_else(short)?),
            3 => D::ImageRgb8(B::from_raw(w, h, v).ok_or_else(short)?),
            _ => D::ImageRgba8(B::from_raw(w, h, v).ok_or_else(short)?),
        },
        R::U16(v) => match n {
            1 => D::ImageLuma16(B::from_raw(w, h, v).ok_or_else(short)?),
            2 => D::ImageLumaA16(B::from_raw(w, h, v).ok_or_else(short)?),
            3 => D::ImageRgb16(B::from_raw(w, h, v).ok_or_else(short)?),
            _ => D::ImageRgba16(B::from_raw(w, h, v).ok_or_else(short)?),
        },
        R::F32(v) => floats(v)?,
        R::F16(v) => floats(v.into_iter().map(|x| x.to_f32()).collect())?,
        R::F64(v) => floats(v.into_iter().map(|x| x as f32).collect())?,
        _ => return Err("a TIFF of this sample type is not read".into()),
    })
}

fn read(path: &Path) -> Option<image::DynamicImage> {
    read_why(path).ok()
}

/// A texture decoded, or why not.
fn decode_why(path: &Path) -> Result<Decoded, String> {
    if crate::core::sequences::is_udim(path) {
        return decode_udim(path).ok_or_else(|| "no UDIM tile found or read".to_string());
    }
    let mut img = read_why(path)?;
    let side = size();
    if img.width().max(img.height()) > side {
        img = img.resize(side, side, image::imageops::FilterType::Triangle);
    }
    let rgba = to_srgb8(img);
    let (w, h) = rgba.dimensions();
    Ok(with_levels(rgba.into_raw(), w, h))
}

/// Largest side of the image a set of UDIM tiles is laid out in.
pub const UDIM_SIDE: u32 = 4096;

/// A `<UDIM>` texture: every tile found, each made square at one size, laid out
/// as the tiles lie in UV space, 1001 at the bottom left. A tile not there is
/// mid grey. `None` when no tile is found.
fn decode_udim(path: &Path) -> Option<Decoded> {
    use crate::core::sequences::{tile_place, udim_tiles};
    let tiles = udim_tiles(path);
    if tiles.is_empty() {
        return None;
    }
    let cols = tiles.iter().map(|(n, _)| tile_place(*n).0).max().unwrap_or(0) + 1;
    let rows = tiles.iter().map(|(n, _)| tile_place(*n).1).max().unwrap_or(0) + 1;
    // The tiles together at most twice Texture Size, each at most it
    let side = ((size() * 2).min(UDIM_SIDE) / cols.max(rows)).clamp(32, size());
    let mut atlas = image::RgbaImage::from_pixel(cols * side, rows * side, image::Rgba([128, 128, 128, 255]));
    let mut any = false;
    for (n, file) in &tiles {
        let Some(img) = read(file) else { continue };
        let tile = to_srgb8(img.resize_exact(side, side, image::imageops::FilterType::Triangle));
        let (c, r) = tile_place(*n);
        // Row 0 of the image is the top: the highest row of tiles.
        image::imageops::replace(&mut atlas, &tile, (c * side) as i64, ((rows - 1 - r) * side) as i64);
        any = true;
    }
    if !any {
        return None;
    }
    let (w, h) = atlas.dimensions();
    let mut d = with_levels(atlas.into_raw(), w, h);
    d.tiles = [cols, rows];
    Some(d)
}

/// The decoded file, if it is ready. The first call for a file starts its
/// decoding and returns nothing.
pub fn request(path: &Path) -> Option<Arc<Decoded>> {
    match claim(path) {
        Claim::Ready(d) => Some(d),
        Claim::Busy => None,
        Claim::Yours => {
            let path = path.to_path_buf();
            std::thread::spawn(move || {
                let decoded = decode_why(&path);
                finish(&path, decoded);
            });
            None
        }
    }
}

/// What `claim` found of a texture.
pub enum Claim {
    Ready(Arc<Decoded>),
    /// Being made, or it could not be.
    Busy,
    /// Not there: it is now marked as being made, and the caller makes it,
    /// then hands it to `finish`.
    Yours,
}

/// A texture from the cache, or the right to make it: how textures that are
/// not files (baked materials, `bake`) share the cache.
pub fn claim(path: &Path) -> Claim {
    let Ok(mut guard) = CACHE.lock() else {
        return Claim::Busy;
    };
    let cache = guard.get_or_insert_with(HashMap::new);
    match cache.get(path) {
        Some(State::Ready(d)) => Claim::Ready(d.clone()),
        Some(_) => Claim::Busy,
        None => {
            cache.insert(path.to_path_buf(), State::Loading);
            Claim::Yours
        }
    }
}

/// A texture claimed made: shown from now on, or why not (reported).
pub fn finish(path: &Path, made: Result<Decoded, String>) {
    let state = match made {
        Ok(d) => State::Ready(Arc::new(d)),
        Err(why) => {
            crate::errors::report("Viewer texture", &format!("{}: {why}", path.display()));
            State::Failed(why)
        }
    };
    if let Ok(mut guard) = CACHE.lock() {
        guard.get_or_insert_with(HashMap::new).insert(path.to_path_buf(), state);
    }
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// A texture claimed and not made after all: claimable again.
pub fn forget(path: &Path) {
    if let Ok(mut guard) = CACHE.lock() {
        if let Some(cache) = guard.as_mut() {
            if matches!(cache.get(path), Some(State::Loading)) {
                cache.remove(path);
            }
        }
    }
}

/// True when the file could not be read.
pub fn failed(path: &Path) -> bool {
    CACHE
        .lock()
        .ok()
        .is_some_and(|g| matches!(g.as_ref().and_then(|c| c.get(path)), Some(State::Failed(_))))
}

/// An eight-bit value on sRGB's curve, as linear light: how a baked material
/// reads the textures the Viewer decoded.
pub fn byte_to_linear(b: u8) -> f32 {
    linear(b)
}

/// Linear light as an eight-bit value on sRGB's curve.
pub fn linear_to_byte(x: f32) -> u8 {
    srgb(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tx(name: &str) -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/textures")).join(name)
    }

    /// maketx's .tx files (200 x 120: red across, green 128, blue down):
    /// 16-bit, half, and planar (each colour on its own) all read alike.
    #[test]
    fn tx_files_are_read() {
        for name in ["rgb16.tx", "half.tx", "planar.tx"] {
            let img = read_why(&tx(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((img.width(), img.height()), (200, 120), "{name}");
            let px = img.to_rgba8();
            let right_top = px.get_pixel(199, 0).0;
            let left_bottom = px.get_pixel(0, 119).0;
            assert!(right_top[0] > 250 && right_top[2] < 5, "{name}: {right_top:?}");
            assert!(left_bottom[0] < 5 && left_bottom[2] > 250, "{name}: {left_bottom:?}");
            assert!((126..=130).contains(&right_top[1]), "{name}: {right_top:?}");
        }
    }

    /// EXRs (200 x 120: red across, green 0.5, blue down, half floats):
    /// mipmapped and scan-line read alike, the picked level of the mipmap,
    /// a scan-line one made smaller as it is decoded; in a layered one the
    /// R, G, B layer, not `depth`.
    #[test]
    fn exr_files_are_read_at_the_size_shown() {
        for name in ["mip.exr", "scan.exr", "layered.exr"] {
            let img = read_exr(&tx(name), 4096).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((img.width(), img.height()), (200, 120), "{name}");
            let f = img.to_rgba32f();
            let (rt, lb) = (f.get_pixel(199, 0).0, f.get_pixel(0, 119).0);
            // The PNG's sRGB values, read as linear (oiiotool kept them).
            assert!(
                rt[0] > 0.99 && rt[2] < 0.01 && lb[0] < 0.01 && lb[2] > 0.99,
                "{name}: {rt:?} {lb:?}"
            );
            assert!((rt[1] - 128.0 / 255.0).abs() < 0.01 && rt[3] == 1.0, "{name}: {rt:?}");
        }
        // Shown at 64: the mipmap's 100 x 60 level; the scan-line one
        // averaged 3 x 3 (at least 64 across).
        let img = read_exr(&tx("mip.exr"), 64).unwrap();
        assert_eq!((img.width(), img.height()), (100, 60));
        let img = read_exr(&tx("scan.exr"), 64).unwrap();
        assert_eq!((img.width(), img.height()), (67, 40));
        let f = img.to_rgba32f();
        let mean = (0..3).map(|i| (i as f32 * 255.0 / 199.0).round() / 255.0).sum::<f32>() / 3.0;
        assert!((f.get_pixel(0, 0).0[0] - mean).abs() < 0.002, "{:?}", f.get_pixel(0, 0));
    }

    /// maketx stores alpha multiplied in: the colour under half alpha is
    /// read back as painted (200, 100, 50).
    #[test]
    fn a_tx_alpha_is_divided_out() {
        let img = read_why(&tx("rgba_alpha.tx")).unwrap().to_rgba8();
        let half = img.get_pixel(150, 60).0;
        assert!((127..=129).contains(&half[3]), "{half:?}");
        for (got, want) in half[..3].iter().zip([200u8, 100, 50]) {
            assert!(got.abs_diff(want) <= 2, "{half:?}");
        }
        assert_eq!(img.get_pixel(20, 60).0, [200, 100, 50, 255]);
    }

    /// A .tx is read at its smallest level at least the size shown: 64
    /// takes its 100 x 60 level, not the full image; over its size, the full
    /// image.
    #[test]
    fn a_tx_is_read_at_the_level_shown() {
        for name in ["rgb16.tx", "planar.tx"] {
            let img = read_tiff(&tx(name), 64).unwrap();
            assert_eq!((img.width(), img.height()), (100, 60), "{name}");
            let img = read_tiff(&tx(name), 4096).unwrap();
            assert_eq!((img.width(), img.height()), (200, 120), "{name}");
        }
    }

    #[test]
    fn levels_run_down_to_one_pixel() {
        // A 4 x 2 image: left half white, right half black, opaque.
        let mut px = vec![];
        for _ in 0..2 {
            for x in 0..4 {
                let v = if x < 2 { 255 } else { 0 };
                px.extend([v, v, v, 255]);
            }
        }
        let d = with_levels(px, 4, 2);
        assert_eq!(d.levels, 3);
        assert_eq!(d.pixels.len(), (4 * 2 + 2 * 1 + 1) * 4);
        assert!(!d.has_alpha);
        // The second level is a white pixel and a black one; the last their mean.
        assert_eq!(&d.pixels[32..40], &[255, 255, 255, 255, 0, 0, 0, 255]);
        assert_eq!(d.pixels[40], 128);
    }

    /// A TGA (no signature to know it by) is read by its extension.
    #[test]
    fn a_tga_is_read_by_its_extension() {
        let dir = std::env::temp_dir().join(format!("xms_tga_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("red.tga");
        image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]))
            .save(&file)
            .unwrap();
        let d = decode_why(&file).expect("a TGA is read");
        // Red (into the Viewer's ACEScg, so not 255, 0, 0)
        let p = &d.pixels[0..4];
        assert!(
            d.width == 4 && p[0] > 2 * p[1] && p[0] > 2 * p[2] && p[3] == 255,
            "{p:?}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Over the budget, the largest texture loses a level first (a quarter
    /// of its bytes), until all fit; under it, none.
    #[test]
    fn textures_fit_the_budget_largest_first() {
        let mb = 1024 * 1024;
        assert_eq!(fit(&[16 * mb, 4 * mb], 64 * mb), vec![0, 0]);
        assert_eq!(fit(&[16 * mb, 4 * mb], 12 * mb), vec![1, 0]);
        // 16 → 4 still over 6: then one of the two of 4
        assert_eq!(fit(&[16 * mb, 4 * mb], 6 * mb), vec![1, 1]);
    }

    /// A `<UDIM>` path is its tiles in one image, laid out as in UV space: 1001
    /// at the bottom left, 1002 to its right, 1011 above it.
    #[test]
    fn udim_tiles_are_laid_out_as_in_uv_space() {
        let dir = std::env::temp_dir().join("xms_udim_texture_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (n, c) in [(1001, [255, 0, 0]), (1002, [0, 255, 0]), (1011, [0, 0, 255])] {
            image::RgbaImage::from_pixel(8, 8, image::Rgba([c[0], c[1], c[2], 255]))
                .save(dir.join(format!("t.{n}.png")))
                .unwrap();
        }
        let d = decode_why(&dir.join("t.<UDIM>.png")).expect("tiles found");
        assert_eq!(d.tiles, [2, 2]);
        let (w, h) = (d.width, d.height);
        assert_eq!(w, h);
        let at = |x: u32, y: u32| {
            let k = ((y * w + x) * 4) as usize;
            [d.pixels[k], d.pixels[k + 1], d.pixels[k + 2]]
        };
        // Its strongest channel (an 8-bit red is a little less pure in ACEScg)
        let most = |c: [u8; 3]| (0..3).max_by_key(|i| c[*i]).unwrap();
        let (q, b) = (w / 4, h - h / 4);
        assert_eq!(most(at(q, b)), 0, "1001: bottom left");
        assert_eq!(most(at(w - q, b)), 1, "1002: bottom right");
        assert_eq!(most(at(q, h / 4)), 2, "1011: top left");
        assert_eq!(at(w - q, h / 4), [128, 128, 128], "1012 is not there: grey");
        assert!(decode_why(&dir.join("none.<UDIM>.png")).is_err());
        // Linear light, encoded as sRGB: half is about 188.
        assert_eq!((srgb(0.0), srgb(0.5), srgb(1.0), srgb(4.0)), (0, 188, 255, 255));
    }

    #[test]
    fn a_file_is_decoded_in_the_background_and_then_kept() {
        let dir = std::env::temp_dir().join("xms_texture_test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("dot.png");
        let img = image::RgbaImage::from_fn(8, 8, |x, _| {
            image::Rgba([x as u8 * 30, 0, 0, if x == 0 { 0 } else { 255 }])
        });
        img.save(&file).unwrap();
        let before = generation();
        assert!(request(&file).is_none(), "the first call only starts the work");
        let mut got = None;
        for _ in 0..200 {
            got = request(&file);
            if got.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let d = got.expect("decoded");
        assert_eq!((d.width, d.height, d.levels), (8, 8, 4));
        assert!(d.has_alpha && generation() > before);
        // A file that is not an image fails quietly and is not retried forever.
        let bad = dir.join("bad.png");
        std::fs::write(&bad, b"not an image").unwrap();
        for _ in 0..100 {
            if request(&bad).is_none() && pending() == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(request(&bad).is_none());
    }

    /// An 8-bit sRGB texture comes in ACEScg: grey and white stay, a pure red
    /// loses saturation (ACEScg's primaries are wider); a float one as it is.
    #[test]
    fn eight_bit_textures_come_into_acescg() {
        let lut: [f32; 256] = std::array::from_fn(|i| linear(i as u8));
        assert_eq!(srgb_to_acescg([255, 255, 255, 255], &lut), [255, 255, 255, 255]);
        let g = srgb_to_acescg([128, 128, 128, 255], &lut);
        assert!(g.iter().take(3).all(|c| (*c as i32 - 128).abs() <= 1), "{g:?}");
        let r = srgb_to_acescg([255, 0, 0, 255], &lut);
        assert!(r[0] < 255 && r[1] > 0 && r[2] > 0, "{r:?}");
        let f =
            image::DynamicImage::ImageRgba32F(image::Rgba32FImage::from_pixel(1, 1, image::Rgba([1.0, 0.0, 0.0, 1.0])));
        assert_eq!(to_srgb8(f).get_pixel(0, 0).0, [255, 0, 0, 255]);
    }
}
