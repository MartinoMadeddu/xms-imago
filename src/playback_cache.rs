//! Playing image sequences: frames of a viewed Load Image read ahead of the
//! playhead and kept ready to show, as RV, DJV or Nuke's viewer do.
//!
//! - **Only for 2D:** it works only while the viewed operator is a Load Image
//!   and the timeline plays (`want`); anything else viewed empties it
//!   (`not_viewed`), its memory back to the rest of Imago.
//! - **Its own threads,** never rayon's pool that cooks and ICE use: every
//!   core but one, at most eight, each decoding a frame of its own
//!   (`xms_image::read_packed`, which decodes on its caller's thread).
//! - **Ready to show:** the beauty only, packed RGBA (half floats, bytes for
//!   8-bit files), at the Proxy asked (Full, ½, ¼). A frame is shown as an
//!   `Image` the size of the file's whose channels hold no values (`frame`):
//!   the view places it as it would the file, and the GPU draws the packed
//!   pixels found for it (`packed_for`), however small.
//! - **Read ahead:** the frames from the playhead on, in the order they play
//!   (round the loop), as many as the budget holds; kept while wanted, the
//!   ones no longer wanted let go first when over it.
//! - **Playback Cache** (File > Settings > Image Viewer): the memory it may
//!   take, a quarter of the computer's to start with.
//! - **The timeline** says whether it plays and what (`set_transport`); in
//!   Every Frame it waits for a frame not read yet (`holding`), else the
//!   frame is skipped and the last one stays up. It draws the frames kept
//!   (`kept_frames`).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use xms_image::{Image, Packed};

/// A frame kept: its file and proxy, what the view is given, what the GPU
/// draws.
struct Kept {
    file: String,
    div: u32,
    frame: i64,
    image: Arc<Image>,
    packed: Arc<Packed>,
}

#[derive(Default)]
struct Cache {
    kept: Vec<Kept>,
    /// Being read: (file, proxy).
    reading: HashSet<(String, u32)>,
    /// Could not be read: not tried again until the cache is emptied.
    failed: HashSet<(String, u32)>,
    /// What to read, in order: (frame, file).
    want: Vec<(i64, String)>,
    div: u32,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();
static STARTED: AtomicBool = AtomicBool::new(false);

/// What the timeline says: playing, in Every Frame, the frames that play,
/// whether they loop.
static PLAYING: AtomicBool = AtomicBool::new(false);
static EVERY_FRAME: AtomicBool = AtomicBool::new(false);
static RANGE: Mutex<(i64, i64, bool)> = Mutex::new((1, 1, true));
/// A frame waited for (Every Frame): the timeline holds.
static HOLD: AtomicBool = AtomicBool::new(false);

/// The proxy asked: 1 (Full), 2 (½), 4 (¼).
static PROXY: AtomicU32 = AtomicU32::new(0);
/// Playback Cache, in MB.
static BUDGET_MB: AtomicU64 = AtomicU64::new(0);

fn guard() -> Option<std::sync::MutexGuard<'static, Option<Cache>>> {
    CACHE.lock().ok()
}

// ---- Transport -------------------------------------------------------------

/// The timeline's state each frame: whether it plays, in Every Frame, the
/// frames that play and whether they loop.
pub fn set_transport(playing: bool, every_frame: bool, range: (i64, i64), looping: bool) {
    PLAYING.store(playing, Ordering::Relaxed);
    EVERY_FRAME.store(every_frame, Ordering::Relaxed);
    if let Ok(mut r) = RANGE.lock() {
        *r = (range.0, range.1, looping);
    }
    if !playing {
        HOLD.store(false, Ordering::Relaxed);
    }
}

pub fn playing() -> bool {
    PLAYING.load(Ordering::Relaxed)
}

/// Whether the timeline should wait: Every Frame, the frame shown not read.
pub fn holding() -> bool {
    HOLD.load(Ordering::Relaxed)
}

// ---- Settings --------------------------------------------------------------

fn settings_file() -> Option<std::path::PathBuf> {
    crate::file_browser::config_path("playback_cache.txt")
}

/// The computer's memory, in MB, where it can be found.
fn ram_mb() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let t = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = t
            .lines()
            .find(|l| l.starts_with("MemTotal:"))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
        Some(kb / 1024)
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()?;
        let bytes: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
        Some(bytes / (1024 * 1024))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

/// A quarter of the computer's memory (4 GB when it can't be found), at
/// least 1 GB.
pub fn default_mb() -> u64 {
    (ram_mb().unwrap_or(16 * 1024) / 4).max(1024)
}

fn load_settings() {
    if BUDGET_MB.load(Ordering::Relaxed) != 0 {
        return;
    }
    let (mut mb, mut proxy) = (default_mb(), 1u32);
    let text = settings_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    for line in text.lines() {
        match line
            .split_once('=')
            .map(|(k, v)| (k.trim(), v.trim().parse::<u64>().ok()))
        {
            Some(("memory_mb", Some(v))) if v >= 256 => mb = v,
            Some(("proxy", Some(v))) if [1, 2, 4].contains(&v) => proxy = v as u32,
            _ => {}
        }
    }
    BUDGET_MB.store(mb, Ordering::Relaxed);
    PROXY.store(proxy, Ordering::Relaxed);
}

fn save_settings() {
    if let Some(f) = settings_file() {
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, format!("memory_mb={}\nproxy={}\n", budget_mb(), proxy()));
    }
}

/// Playback Cache: the memory frames kept may take, in MB.
pub fn budget_mb() -> u64 {
    load_settings();
    BUDGET_MB.load(Ordering::Relaxed)
}

pub fn set_budget_mb(mb: u64) {
    load_settings();
    BUDGET_MB.store(mb.max(256), Ordering::Relaxed);
    save_settings();
    WAKE.notify_all();
}

/// Proxy: 1 (Full), 2 (½), 4 (¼).
pub fn proxy() -> u32 {
    load_settings();
    PROXY.load(Ordering::Relaxed)
}

pub fn set_proxy(div: u32) {
    load_settings();
    PROXY.store(if [1, 2, 4].contains(&div) { div } else { 1 }, Ordering::Relaxed);
    save_settings();
    WAKE.notify_all();
}

// ---- Asking and showing ----------------------------------------------------

/// Read ahead for the Load Image viewed, sequence `path` (with its frame
/// token), the playhead at `at`: its frames from there on, in the order they
/// play. Starts the threads the first time.
pub fn want(path: &str, at: i64) {
    let (lo, hi, looping) = RANGE.lock().map(|r| *r).unwrap_or((at, at, false));
    let div = proxy();
    let budget = budget_mb() as usize * 1024 * 1024;
    let Some(mut g) = guard() else { return };
    let c = g.get_or_insert_with(Cache::default);
    // As many frames as the budget holds (by a frame read already, else a
    // guess of a 4K half one).
    let per = c
        .kept
        .iter()
        .find(|k| k.div == div)
        .map(|k| k.packed.bytes())
        .unwrap_or(66 << 20 >> (2 * div.trailing_zeros()))
        .max(1);
    let room = (budget / per).max(2);
    let len = (hi - lo + 1).max(1) as usize;
    let at = at.clamp(lo, hi);
    let mut frames = Vec::with_capacity(room.min(len));
    for k in 0..room.min(len) as i64 {
        let f = at + k;
        let f = if f > hi {
            if !looping {
                break;
            }
            lo + (f - lo) % (hi - lo + 1)
        } else {
            f
        };
        frames.push((f, crate::core::image_file::path_at(path, f)));
    }
    if c.want != frames || c.div != div {
        c.want = frames;
        c.div = div;
        WAKE.notify_all();
    }
    drop(g);
    start();
}

/// The frame of `file` to show, read: an image the size of the file's (no
/// values: `packed_for` has its pixels), else `None` (not read yet). In Every
/// Frame, `None` holds the timeline until it is.
pub fn frame(file: &str) -> Option<Arc<Image>> {
    let div = proxy();
    let found = guard().and_then(|g| {
        g.as_ref()?
            .kept
            .iter()
            .find(|k| k.file == file && k.div == div)
            .map(|k| k.image.clone())
    });
    HOLD.store(
        found.is_none() && EVERY_FRAME.load(Ordering::Relaxed) && playing(),
        Ordering::Relaxed,
    );
    found
}

/// The packed pixels of an image `frame` gave.
pub fn packed_for(image: &Arc<Image>) -> Option<Arc<Packed>> {
    guard()?
        .as_ref()?
        .kept
        .iter()
        .find(|k| Arc::ptr_eq(&k.image, image))
        .map(|k| k.packed.clone())
}

/// Nothing to play is viewed: every frame let go, the threads idle.
pub fn not_viewed() {
    HOLD.store(false, Ordering::Relaxed);
    if let Some(mut g) = guard() {
        if g.as_ref().is_some_and(|c| !c.kept.is_empty() || !c.want.is_empty()) {
            *g = None;
        }
    }
}

/// The frames kept, at the proxy asked (the timeline draws them).
pub fn kept_frames() -> Vec<i64> {
    let div = proxy();
    guard()
        .and_then(|g| {
            Some(
                g.as_ref()?
                    .kept
                    .iter()
                    .filter(|k| k.div == div)
                    .map(|k| k.frame)
                    .collect(),
            )
        })
        .unwrap_or_default()
}

/// What the frames kept take, in bytes.
pub fn kept_bytes() -> usize {
    guard()
        .and_then(|g| Some(g.as_ref()?.kept.iter().map(|k| k.packed.bytes()).sum()))
        .unwrap_or(0)
}

// ---- Frames per second shown -----------------------------------------------

static SHOWN: Mutex<Vec<std::time::Instant>> = Mutex::new(Vec::new());
static LAST_SHOWN: Mutex<Option<String>> = Mutex::new(None);

/// `file` shown now: counted when it is another than the last.
pub fn shown_file(file: &str) {
    let mut last = match LAST_SHOWN.lock() {
        Ok(l) => l,
        Err(_) => return,
    };
    if last.as_deref() == Some(file) {
        return;
    }
    *last = Some(file.to_string());
    if let Ok(mut s) = SHOWN.lock() {
        let now = std::time::Instant::now();
        s.push(now);
        s.retain(|t| now.duration_since(*t).as_secs_f32() < 1.0);
    }
}

/// Frames shown in the last second, while playing.
pub fn fps() -> Option<usize> {
    if !playing() {
        return None;
    }
    let now = std::time::Instant::now();
    SHOWN
        .lock()
        .ok()
        .map(|s| s.iter().filter(|t| now.duration_since(**t).as_secs_f32() < 1.0).count())
}

// ---- The threads -------------------------------------------------------------

fn start() {
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let n = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .saturating_sub(1)
        .clamp(1, 8);
    for k in 0..n {
        let _ = std::thread::Builder::new()
            .name(format!("xms-playback-{k}"))
            .spawn(worker);
    }
}

/// The next frame to read: the first wanted, at the proxy asked, neither
/// kept, being read nor failed, while the budget has room for it.
fn next(c: &mut Cache) -> Option<(i64, String, u32)> {
    let div = c.div.max(1);
    let budget = budget_mb() as usize * 1024 * 1024;
    let used: usize = c.kept.iter().map(|k| k.packed.bytes()).sum();
    let per = c
        .kept
        .iter()
        .find(|k| k.div == div)
        .map(|k| k.packed.bytes())
        .unwrap_or(0);
    let unwanted: usize = c
        .kept
        .iter()
        .filter(|k| k.div != div || !c.want.iter().any(|(_, f)| *f == k.file))
        .map(|k| k.packed.bytes())
        .sum();
    // Room: what is free, and what frames no longer wanted would give back
    if used.saturating_sub(unwanted) + per > budget && per > 0 {
        return None;
    }
    let (f, file) = c
        .want
        .iter()
        .find(|(_, file)| {
            let key = (file.clone(), div);
            !c.reading.contains(&key)
                && !c.failed.contains(&key)
                && !c.kept.iter().any(|k| k.file == *file && k.div == div)
        })?
        .clone();
    c.reading.insert((file.clone(), div));
    Some((f, file, div))
}

fn worker() {
    loop {
        let job = {
            let Some(mut g) = guard() else { return };
            loop {
                if let Some(j) = g.as_mut().and_then(next) {
                    break j;
                }
                g = match WAKE.wait_timeout(g, std::time::Duration::from_millis(250)) {
                    Ok((g, _)) => g,
                    Err(_) => return,
                };
            }
        };
        let (frame, file, div) = job;
        let read = xms_image::read_packed(std::path::Path::new(&file), div as usize);
        let Some(mut g) = guard() else { return };
        let Some(c) = g.as_mut() else { continue };
        c.reading.remove(&(file.clone(), div));
        match read {
            Ok(p) => {
                let image = Arc::new(stand_in(&p));
                c.kept.push(Kept {
                    file,
                    div,
                    frame,
                    image,
                    packed: Arc::new(p),
                });
                let_go(c);
            }
            Err(e) => {
                crate::errors::report("Playback", &e);
                c.failed.insert((file, div));
            }
        }
        drop(g);
        WAKE.notify_all();
    }
}

/// Over the budget: frames not wanted (another proxy, or behind the
/// playhead) let go first, oldest first; then the wanted ones furthest
/// along.
fn let_go(c: &mut Cache) {
    let budget = budget_mb() as usize * 1024 * 1024;
    loop {
        let used: usize = c.kept.iter().map(|k| k.packed.bytes()).sum();
        if used <= budget || c.kept.len() <= 1 {
            return;
        }
        let order = |k: &Kept| {
            if k.div != c.div {
                return None;
            }
            c.want.iter().position(|(_, f)| *f == k.file)
        };
        let i = match c.kept.iter().position(|k| order(k).is_none()) {
            Some(i) => i,
            None => (0..c.kept.len()).max_by_key(|&i| order(&c.kept[i])).unwrap_or(0),
        };
        c.kept.remove(i);
    }
}

/// What the view is given for a frame: the file's size and windows, its
/// beauty's channels named with no values (the GPU draws `packed_for`'s).
fn stand_in(p: &Packed) -> Image {
    Image {
        width: p.full.0,
        height: p.full.1,
        origin: p.origin,
        frame: p.frame,
        channels: ["R", "G", "B", "A"]
            .iter()
            .map(|n| xms_image::Channel {
                name: n.to_string(),
                values: Vec::new(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sequence played: read ahead from the playhead round the loop, kept,
    /// each shown as an image the file's size whose pixels are packed; let go
    /// when nothing is viewed.
    #[test]
    fn a_sequence_is_read_ahead_and_let_go() {
        let dir = std::env::temp_dir().join(format!("xms-playback-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in 1..=5 {
            let img = ::image::RgbaImage::from_pixel(8, 4, ::image::Rgba([f as u8 * 10, 0, 0, 255]));
            img.save(dir.join(format!("p.{f:04}.png"))).unwrap();
        }
        let path = dir.join("p.####.png").to_string_lossy().into_owned();
        set_transport(true, false, (1, 5), true);
        want(&path, 4);
        let file = |f: i64| crate::core::image_file::path_at(&path, f);
        // Frames 4, 5, then 1, 2, 3 round the loop: all read in time
        let t = std::time::Instant::now();
        while kept_frames().len() < 5 && t.elapsed().as_secs() < 20 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let mut kept = kept_frames();
        kept.sort();
        assert_eq!(kept, [1, 2, 3, 4, 5]);
        let img = frame(&file(2)).expect("kept");
        assert_eq!((img.width, img.height), (8, 4));
        let p = packed_for(&img).expect("its pixels");
        assert!(matches!(&p.pixels, xms_image::Pixels::Byte(v) if v[0] == 20));
        not_viewed();
        assert!(kept_frames().is_empty());
        set_transport(false, false, (1, 1), true);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
