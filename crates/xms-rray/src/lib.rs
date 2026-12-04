//! rray, the pure-Rust path tracer, behind Imago's renderer interface
//! (`xms_render::Renderer`): the layer Imago writes, loaded with rray-usd and
//! rendered on a `rayon` pool of its own, its image into Imago's `Pixels`.
//!
//! Step 1 of `docs/rray.md`: every edit loads the layer again (nothing is
//! applied live). Interactive renders, as Arnold's: a quick pass first, the
//! full render at 1 sample but smaller while that is slow (a heavy scene, the
//! camera moving), up to the full size when that is quick; then, with
//! Progressive on (`rray:progressive`), passes of more samples each (1, 2, 4,
//! … the settings' samples), each pass in big spiral buckets from the centre
//! over the last image. Progressive off, or a render that is not interactive:
//! buckets at full samples.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use rray_render::camera::View;
use rray_render::film::ProgressImage;
use rray_render::render::{self, RenderJob, RenderOutput, RenderSettings};
use rray_usd::session::{Session, SessionOptions};
use xms_render::{Change, Edit, Event, Pixels, Renderer};

/// The layer the beauty goes in, as Arnold's.
const BEAUTY: &str = "RGBA";
/// The size without RenderSettings saying.
const SIZE: (usize, usize) = (1280, 720);
/// The quick pass's size, of the render's: half to start, smaller while it
/// takes long, down to a sixteenth; up to full size when quick.
const QUICK: f32 = 0.5;
const QUICK_SMALLEST: f32 = 1.0 / 16.0;
/// A quick pass should take about this long, to keep up with the camera.
const QUICK_MS: f32 = 60.0;
/// Progressive passes' buckets: big, so a pass shows in few pieces.
const PROGRESSIVE_BUCKET: usize = 64;

/// What is rendering.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// 1 sample, smaller while moving.
    Quick,
    Final,
}

struct Running {
    stage: Stage,
    image: Arc<ProgressImage>,
    worker: JoinHandle<Option<RenderOutput>>,
}

pub struct Rray {
    pixels: Arc<Pixels>,
    pool: Arc<rayon::ThreadPool>,
    session: Option<Session>,
    /// The next load is for IPR: Rray keeps its scene, to take edits live.
    interactive: bool,
    size: (usize, usize),
    generation: Arc<AtomicU64>,
    progress: Arc<AtomicUsize>,
    running: Option<Running>,
    /// The last image shown, under the next render while it fills in.
    under: Option<(usize, usize, Vec<f32>)>,
    events: Vec<Event>,
    started: Instant,
    /// The Viewer's view, in place of the stage's camera, and its size.
    through: Option<xms_render::View>,
    /// A render asked for while a quick pass renders: a quick pass never
    /// cancels another (as rray-gui), the newest starts when it finishes.
    pending: bool,
    /// The quick pass's scale now (`QUICK_SMALLEST` up to 1: skipped).
    scale: f32,
    /// Interactive.
    ipr: bool,
    /// The view meshes were diced from, kept for the session: the first view
    /// given before a load (an IPR keeps its dicing while the camera moves,
    /// and through reloads, until it starts again).
    diced: Option<rray_usd::DicingView>,
    /// The final render in passes, not buckets (interactive, Progressive on).
    progressive: bool,
    /// This render has a quick pass.
    quick: bool,
    /// Passes of the final render shown so far.
    passes: usize,
}

/// Every core but one, so Imago stays responsive.
fn all_but_one() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().saturating_sub(1))
        .unwrap_or(1)
        .max(1)
}

/// Rray's threads.
fn thread_pool(threads: usize) -> Result<rayon::ThreadPool, String> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(|i| format!("rray-{i}"))
        .build()
        .map_err(|e| format!("rray's threads could not start: {e}"))
}

impl Rray {
    /// rray, its image going into `pixels`, rendering on `threads` threads
    /// (`None`: all but one, so Imago stays responsive).
    pub fn new(pixels: Arc<Pixels>, threads: Option<usize>) -> Result<Rray, String> {
        share_colour_config();
        let pool = thread_pool(threads.unwrap_or_else(all_but_one))?;
        Ok(Rray {
            pixels,
            pool: Arc::new(pool),
            session: None,
            interactive: false,
            size: SIZE,
            generation: Arc::new(AtomicU64::new(0)),
            progress: Arc::new(AtomicUsize::new(0)),
            running: None,
            under: None,
            events: vec![],
            started: Instant::now(),
            through: None,
            pending: false,
            scale: QUICK,
            ipr: false,
            diced: None,
            progressive: false,
            quick: false,
            passes: 0,
        })
    }

    /// The settings to render with: rray's defaults, the stage's lights and
    /// dome, its RenderSettings' `rray:*` values.
    fn settings(session: &Session) -> RenderSettings {
        let mut s = session.settings_for(RenderSettings::default());
        if let Some(rs) = &session.render_settings {
            rray_usd::apply_render_settings(rs, &mut s, &|_| false);
        }
        s.motion_blur = session.shutter.1 > session.shutter.0;
        s.working_space = session.working_space;
        s
    }

    /// The view of the stage's camera (else one framing the scene), and at
    /// shutter close when it moves.
    fn view(session: &Session, width: usize, height: usize, blur: bool) -> (View, Option<View>) {
        match session.camera(None) {
            Some(cam) => (
                rray_usd::view_from_usd(cam, width, height),
                if blur {
                    cam.at_close.as_ref().map(|c| rray_usd::view_from_usd(c, width, height))
                } else {
                    None
                },
            ),
            None => {
                let mut orbit = rray_render::camera::Camera::default();
                if let Some((lo, hi)) = session.scene.bounds {
                    orbit.frame(lo, hi);
                }
                (orbit.view(width, height), None)
            }
        }
    }

    /// The Viewer's view as rray's: rows of its placement (translation last,
    /// looking down -Z), its horizontal field of view.
    fn viewer_view(v: &xms_render::View, width: usize, height: usize) -> View {
        let row = |i: usize| rray_render::geom::V3::new(v.matrix[i][0], v.matrix[i][1], v.matrix[i][2]);
        let unit = |a: rray_render::geom::V3| a.try_normalize(1e-12).unwrap_or(a);
        let tan_x = (v.fov.to_radians() * 0.5).tan();
        View {
            eye: rray_render::geom::P3::new(v.matrix[3][0], v.matrix[3][1], v.matrix[3][2]),
            fwd: -unit(row(2)),
            right: unit(row(0)),
            up: unit(row(1)),
            tan_x,
            tan_y: tan_x * height as f32 / width.max(1) as f32,
            offset: [0.0, 0.0],
            ..View::PINHOLE
        }
    }

    /// Start a render of `stage`, the last one cancelled.
    fn start(&mut self, stage: Stage) -> Result<(), String> {
        let session = self.session.as_ref().ok_or("Nothing is loaded")?;
        let (w, h) = self.size;
        let (width, height) = match stage {
            Stage::Quick => (
                ((w as f32 * self.scale).round() as usize).max(1),
                ((h as f32 * self.scale).round() as usize).max(1),
            ),
            Stage::Final => (w, h),
        };
        let mut settings = Self::settings(session);
        let quick = stage == Stage::Quick;
        if quick {
            settings.spp = 1;
            // The AOVs come with the final render
            settings.aovs.clear();
        }
        let progressive = stage == Stage::Final && self.progressive;
        let bucket = if progressive {
            PROGRESSIVE_BUCKET.max(settings.bucket_size as usize)
        } else {
            settings.bucket_size as usize
        };
        let (view, view_close) = match &self.through {
            Some(v) => (Self::viewer_view(v, width, height), None),
            None => Self::view(session, width, height, settings.motion_blur),
        };
        let underlay = self.under.as_ref().map(|(uw, uh, px)| (*uw, *uh, px.as_slice()));
        let raw = settings.mode != render::RenderMode::Shaded;
        let image = Arc::new(
            ProgressImage::new(
                width,
                height,
                bucket,
                if stage == Stage::Final { underlay } else { None },
                self.pool.current_num_threads(),
                raw,
            )
            .ordered(settings.bucket_order),
        );
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.progress.store(0, Ordering::Relaxed);
        let job = RenderJob {
            generation,
            width,
            height,
            view,
            view_close,
            settings,
            materials: session.materials.clone(),
            networks: session.networks.clone(),
            scene: session.scene.clone(),
            env: session.env.clone(),
            lights: session.lights.clone(),
            // The quick pass: by scanline, the full integrator
            preview: quick,
            fast: false,
            buckets: (stage == Stage::Final).then(|| image.clone()),
            progressive,
        };
        self.passes = 0;
        let (pool, current, progress) = (self.pool.clone(), self.generation.clone(), self.progress.clone());
        let worker = std::thread::Builder::new()
            .name("rray-render".into())
            .spawn(move || pool.install(|| render::render(job, &current, &progress)))
            .map_err(|e| format!("rray's render could not start: {e}"))?;
        self.pixels.open(0, 0, w, h);
        self.running = Some(Running { stage, image, worker });
        Ok(())
    }

    /// Passes this render makes: the quick one, if any, then the final
    /// render's (1, 2, 4, … samples when progressive, else one).
    fn total_passes(&self) -> usize {
        let spp = self.session.as_ref().map_or(1, |s| Self::settings(s).spp);
        let finals = if self.progressive {
            render::pass_targets(spp).len()
        } else {
            1
        };
        self.quick as usize + finals
    }

    /// The image shown now, to go under the next render.
    /// Only once a pass has covered the frame: a pass cut short is a patchwork
    /// of new buckets over older ones, which would pile up under the next.
    fn keep_shown(&mut self) {
        if let Some(r) = &self.running {
            if r.stage == Stage::Final && self.progress.load(Ordering::Relaxed) >= 1 {
                if let Ok(px) = r.image.linear.lock() {
                    self.under = Some((r.image.width, r.image.height, px.clone()));
                }
            }
        }
    }

    /// The AOVs the RenderVars asked for, a layer each (`diffuse`, …, `Z`),
    /// scaled to the render's size, beside the beauty.
    fn show_aovs(&self, width: usize, height: usize, aovs: &[rray_render::film::AovImage]) {
        let (w, h) = self.size;
        for a in aovs {
            let ch = a.channels;
            if width == 0 || height == 0 || a.data.len() < width * height * ch {
                continue;
            }
            self.pixels.bucket(a.aov.name(), ch, (0, 0, w, h), |i| {
                let (x, y) = (i % w, i / w);
                let k = ((y * height / h).min(height - 1) * width + (x * width / w).min(width - 1)) * ch;
                match ch {
                    1 => [a.data[k], a.data[k], a.data[k], 1.0],
                    _ => [a.data[k], a.data[k + 1], a.data[k + 2], 1.0],
                }
            });
        }
    }

    /// The AOVs' `rects` (in the render's `width` by `height`) into their
    /// layers; scaled whole when the render is smaller than the frame.
    fn show_aov_rects(
        &self,
        width: usize,
        height: usize,
        aovs: &[rray_render::film::AovImage],
        rects: &[(usize, usize, usize, usize)],
    ) {
        if (width, height) != self.size {
            return self.show_aovs(width, height, aovs);
        }
        for a in aovs {
            let ch = a.channels;
            if a.data.len() < width * height * ch {
                continue;
            }
            for &(x0, y0, x1, y1) in rects {
                let bw = x1 - x0;
                self.pixels
                    .bucket(a.aov.name(), ch, (x0 as i32, y0 as i32, bw, y1 - y0), |i| {
                        let k = ((y0 + i / bw) * width + x0 + i % bw) * ch;
                        match ch {
                            1 => [a.data[k], a.data[k], a.data[k], 1.0],
                            _ => [a.data[k], a.data[k + 1], a.data[k + 2], 1.0],
                        }
                    });
            }
        }
    }

    /// Each worker's bucket now, told to the pixels (the Image Viewer
    /// outlines them in orange); in the frame's size.
    fn outline_buckets(&self, image: &rray_render::film::ProgressImage) {
        let (w, h) = self.size;
        let (iw, ih) = (image.width.max(1), image.height.max(1));
        for (t, a) in image.active.iter().enumerate() {
            match a.load(Ordering::Relaxed) {
                0 => self.pixels.bucket_done(t as u16),
                k => {
                    let (x0, y0, x1, y1) = image.rect(k as usize - 1);
                    let (sx, sy) = (|x: usize| x * w / iw, |y: usize| y * h / ih);
                    self.pixels.bucket_started(
                        t as u16,
                        (sx(x0) as i32, sy(y0) as i32, sx(x1) - sx(x0), sy(y1) - sy(y0)),
                    );
                }
            }
        }
    }

    /// `linear` (`width` by `height`, RGBA) into the beauty, scaled to the
    /// render's size.
    fn show(&self, width: usize, height: usize, linear: &[f32]) {
        let (w, h) = self.size;
        if width == 0 || height == 0 || linear.len() < width * height * 4 {
            return;
        }
        self.pixels.bucket(BEAUTY, 4, (0, 0, w, h), |i| {
            let (x, y) = (i % w, i / w);
            let (sx, sy) = ((x * width / w).min(width - 1), (y * height / h).min(height - 1));
            let k = (sy * width + sx) * 4;
            [linear[k], linear[k + 1], linear[k + 2], linear[k + 3]]
        });
    }
}

/// Rray reads textures' colour spaces through Imago's OCIO config (the one
/// `$OCIO` names, else Imago's own), as Imago and Arnold do: Auto, a float
/// file in the rendering space, an 8-bit one sRGB.
fn share_colour_config() {
    let c = xms_colour::Colour::get();
    let set = match &c.source {
        xms_colour::Source::Env(path) => rray_color::config::set(Some(path), None),
        xms_colour::Source::Imago => rray_color::config::set(None, Some(xms_colour::IMAGO_CONFIG)),
    };
    if let Err(e) = set {
        eprintln!("rray: Imago's colour config: {e}");
    }
}

impl Renderer for Rray {
    fn interactive(&mut self, ipr: bool) {
        self.interactive = ipr;
    }

    fn load(&mut self, layer: &Path, frame: f64) -> Result<Vec<PathBuf>, String> {
        // An edit loads again: the image shown stays under the next render.
        self.keep_shown();
        let under = self.under.take();
        self.stop();
        self.under = under;
        // The scene loaded before goes first: two at once (a groom's, kept
        // for IPR) can be more than the machine has
        self.session = None;
        let t = Instant::now();
        if self.diced.is_none() {
            self.diced = self.through.as_ref().map(|v| rray_usd::DicingView {
                eye: [v.matrix[3][0] as f64, v.matrix[3][1] as f64, v.matrix[3][2] as f64],
                pixels_per_unit: v.size[0].max(1) as f64 / (2.0 * (v.fov.to_radians() as f64 * 0.5).tan().max(1e-6)),
            });
        }
        let options = SessionOptions {
            time: Some(frame),
            // IPR: the scene kept, edits applied in memory
            live: self.interactive,
            dicing_view: self.diced,
            ..SessionOptions::default()
        };
        // Loaded on a thread of its own: Rray parks the USD stage it read on
        // the loading thread, freed when that thread ends (openusd's stage
        // can't move between threads). Loaded here, on this long-lived
        // thread, every reload's stage stayed: a groom's, gigabytes each.
        // That thread hands the session over, then frees the stage as it ends.
        let (tx, rx) = std::sync::mpsc::channel();
        let (path, opts) = (layer.to_path_buf(), options.clone());
        std::thread::Builder::new()
            .name("rray-load".into())
            .spawn(move || {
                let mut log = vec![];
                let session = Session::load_usd(&path, &opts, &mut |l: &str| log.push(l.to_string()));
                let _ = tx.send((session, log));
            })
            .map_err(|e| format!("rray could not start loading: {e}"))?;
        let (session, log) = rx.recv().map_err(|_| "rray stopped while loading".to_string())?;
        let session = session.map_err(|e| format!("rray could not load {}: {e}", layer.display()))?;
        // Render Settings' Threads (0: every core but one, Imago's own)
        let threads = match Self::settings(&session).threads {
            0 => all_but_one(),
            n => n as usize,
        };
        if threads != self.pool.current_num_threads() {
            self.pool = Arc::new(thread_pool(threads)?);
        }
        self.events
            .extend(log.into_iter().map(|l| Event::Log(format!("Rray: {l}"))));
        // Its load timings to the log; real warnings also as notes.
        for w in &session.warnings {
            let timing = w.starts_with("Load timing") || w.starts_with("BVH builder");
            self.events.push(Event::Log(format!("Rray: {w}")));
            if !timing {
                self.events.push(Event::Note(format!("Rray: {w}")));
            }
        }
        self.events.push(Event::Log(format!(
            "Rray: {} loaded in {:.2} s, {} triangles",
            layer.display(),
            t.elapsed().as_secs_f64(),
            session.stats.triangles
        )));
        self.size = session
            .render_settings
            .as_ref()
            .and_then(|r| r.resolution)
            .map(|[w, h]| (w as usize, h as usize))
            .unwrap_or(SIZE);
        self.session = Some(session);
        if let Some(v) = &self.through {
            self.size = (v.size[0].max(1) as usize, v.size[1].max(1) as usize);
        }
        self.events.push(Event::Loaded {
            seconds: t.elapsed().as_secs_f64(),
            images: vec![],
        });
        Ok(vec![])
    }

    fn render(&mut self, progressive: bool) -> Result<(), String> {
        // Moving the camera: the quick pass in flight finishes, shown, then
        // the newest view's starts; the image never goes black.
        if progressive && self.running.as_ref().is_some_and(|r| r.stage == Stage::Quick) {
            self.pending = true;
            return Ok(());
        }
        // A final render cut short: what it showed stays under the next.
        self.keep_shown();
        let under = self.under.take();
        self.stop();
        self.under = under;
        self.started = Instant::now();
        self.ipr = progressive;
        self.progressive = progressive && self.session.as_ref().is_some_and(|s| Self::settings(s).progressive);
        // Always, even at full size: a whole frame shown at once keeps up with
        // the camera (the final's first pass, cut short, would leave the old
        // image under it).
        self.quick = progressive;
        self.start(if self.quick { Stage::Quick } else { Stage::Final })
    }

    fn live(&self, change: &Change) -> bool {
        // The Viewer's view always; in IPR (the scene kept) transforms,
        // visibility, lights' and shaders' attributes, the Render Settings,
        // meshes' points, point keys and primvars too. Structure and another
        // frame load the layer again.
        match change {
            Change::View(_) => true,
            Change::Structure | Change::Frame(_) => false,
            _ => self.session.as_ref().is_some_and(|s| s.is_live()),
        }
    }

    fn through(&mut self, view: Option<&xms_render::View>) {
        match view {
            Some(v) => {
                self.through = Some(*v);
                self.size = (v.size[0].max(1) as usize, v.size[1].max(1) as usize);
            }
            // Not through the Viewer (the Image Viewer, a render to disk): the
            // stage's camera, and dicing from it, not the Viewer's last view
            None => {
                self.through = None;
                self.diced = None;
            }
        }
    }

    fn edit(&mut self, edits: &[Edit]) -> Result<bool, String> {
        let mut views = vec![];
        let mut live = vec![];
        for e in edits {
            match &e.change {
                Change::View(v) => views.push(*v),
                change => match live_edit(&e.path, change) {
                    Some(l) => live.push(l),
                    None => return Ok(false),
                },
            }
        }
        if !live.is_empty() {
            let Some(session) = self.session.as_mut() else {
                return Ok(false);
            };
            if !session.apply(&live)? {
                return Ok(false);
            }
            // The Render Settings' resolution, when not through the Viewer
            if self.through.is_none() {
                if let Some([w, h]) = session.render_settings.as_ref().and_then(|r| r.resolution) {
                    self.size = (w as usize, h as usize);
                }
            }
        }
        for v in views {
            self.through = Some(v);
            self.size = (v.size[0].max(1) as usize, v.size[1].max(1) as usize);
        }
        Ok(true)
    }

    fn poll(&mut self) -> Vec<Event> {
        let finished = self.running.as_ref().is_some_and(|r| r.worker.is_finished());
        // The final render's buckets as they finish (a preview's image is
        // shown whole when done: its buffer starts black).
        if let Some(r) = self.running.as_ref().filter(|r| r.stage == Stage::Final) {
            if r.image.dirty.swap(false, Ordering::AcqRel) {
                if let Ok(px) = r.image.linear.lock() {
                    self.show(r.image.width, r.image.height, &px);
                }
                // The AOVs' buckets done since (as Arnold's come in)
                let rects = r.image.take_aov_rects();
                if !rects.is_empty() {
                    if let Ok(aovs) = r.image.aovs.lock() {
                        self.show_aov_rects(r.image.width, r.image.height, &aovs, &rects);
                    }
                }
            }
            // The buckets being rendered, outlined in orange (when not IPR)
            self.outline_buckets(&r.image);
            // Each pass done (the last one is told when it finishes)
            let done = self.progress.load(Ordering::Relaxed);
            let total = self.total_passes();
            let index = (self.quick as usize + done).saturating_sub(1);
            if self.progressive && done > self.passes && index < total - 1 {
                // No quick pass: the first pass shows how quick 1 sample is
                if self.passes == 0 && !self.quick {
                    let ms = self.started.elapsed().as_secs_f32() * 1000.0;
                    if ms > QUICK_MS * 1.5 {
                        self.scale = QUICK;
                    }
                }
                self.passes = done;
                self.events.push(Event::Pass {
                    index: index as u32,
                    total: total as u32,
                });
            }
        }
        if finished {
            if let Some(r) = self.running.take() {
                match r.worker.join() {
                    Ok(Some(out)) => {
                        self.show(out.width, out.height, &out.linear);
                        match r.stage {
                            Stage::Quick => {
                                // Smaller when it was slow, back up when quick, up
                                // to the full size (no quick pass then).
                                let ms = out.elapsed.as_secs_f32() * 1000.0;
                                if ms > QUICK_MS * 1.5 {
                                    self.scale = (self.scale * 0.5).max(QUICK_SMALLEST);
                                } else if ms < QUICK_MS * 0.4 {
                                    self.scale = (self.scale * 2.0).min(1.0);
                                }
                                self.events.push(Event::Pass {
                                    index: 0,
                                    total: self.total_passes() as u32,
                                });
                                self.under = Some((out.width, out.height, out.linear));
                                let next = if std::mem::take(&mut self.pending) {
                                    self.under = None;
                                    Stage::Quick
                                } else {
                                    Stage::Final
                                };
                                if let Err(e) = self.start(next) {
                                    self.events.push(Event::Failed(e));
                                }
                            }
                            Stage::Final => {
                                self.show_aovs(out.width, out.height, &out.aovs);
                                self.pixels.closed();
                                let total = self.total_passes() as u32;
                                self.events.push(Event::Pass {
                                    index: total - 1,
                                    total,
                                });
                                self.events.push(Event::Log(format!(
                                    "Rray: {}×{} in {:.2} s",
                                    out.width,
                                    out.height,
                                    self.started.elapsed().as_secs_f64()
                                )));
                                if out.counters.sss_lost > 0 {
                                    self.events.push(Event::Log(format!(
                                        "Rray: warning: {} subsurface walks found no way out of their mesh (open, or a single sheet): those points are shaded as diffuse",
                                        out.counters.sss_lost
                                    )));
                                }
                                self.events.push(Event::Finished);
                            }
                        }
                    }
                    // Cancelled: a newer render follows.
                    Ok(None) => {}
                    Err(_) => self
                        .events
                        .push(Event::Failed("rray's render stopped with an error".into())),
                }
            }
        }
        std::mem::take(&mut self.events)
    }

    fn stop(&mut self) {
        self.pending = false;
        // Moving the generation cancels the render in flight; its thread
        // ends by itself.
        self.generation.fetch_add(1, Ordering::SeqCst);
        if self.running.take().is_some() {
            self.pixels.closed();
        }
    }
}

/// Imago's edit as Rray's, or None for one Rray does not take live.
fn live_edit(path: &str, change: &Change) -> Option<rray_usd::LiveEdit> {
    use rray_usd::{LiveEdit, LiveValue};
    let value = |v: &xms_render::Value| match v {
        xms_render::Value::Bool(b) => LiveValue::Bool(*b),
        xms_render::Value::Int(i) => LiveValue::Int(*i as i64),
        xms_render::Value::Int2(v) => LiveValue::Ints(v.iter().map(|&i| i as i64).collect()),
        xms_render::Value::Float(f) => LiveValue::Float(*f as f64),
        xms_render::Value::Color(c) => LiveValue::Floats(c.iter().map(|&x| x as f64).collect()),
        xms_render::Value::Token(t) => LiveValue::Token(t.clone()),
    };
    let values = |a: &[(String, xms_render::Value)]| a.iter().map(|(n, v)| (n.clone(), value(v))).collect();
    Some(match change {
        Change::Transform(m) => LiveEdit::Transform {
            path: path.to_string(),
            rows: std::array::from_fn(|r| std::array::from_fn(|c| m[r][c] as f64)),
        },
        Change::Visible(v) => LiveEdit::Visible {
            path: path.to_string(),
            visible: *v,
        },
        Change::Attributes(a) => LiveEdit::Attributes {
            path: path.to_string(),
            values: values(a),
        },
        Change::Settings(a) => LiveEdit::Settings(values(a)),
        Change::Points(p) => LiveEdit::Points {
            path: path.to_string(),
            points: p.clone(),
        },
        Change::PointKeys { keys, .. } => LiveEdit::PointKeys {
            path: path.to_string(),
            keys: keys.clone(),
        },
        Change::Primvars(list) => LiveEdit::Primvars {
            path: path.to_string(),
            primvars: list
                .iter()
                .map(|p| rray_usd::LivePrimvar {
                    name: p.name.clone(),
                    interpolation: match p.per {
                        xms_render::Per::Point => rray_usd::LiveInterp::Vertex,
                        xms_render::Per::Face => rray_usd::LiveInterp::Uniform,
                        xms_render::Per::Corner => rray_usd::LiveInterp::FaceVarying,
                    },
                    values: match &p.values {
                        xms_render::Values::Int(v) => rray_usd::LiveValues::Int(v.clone()),
                        xms_render::Values::Float(v) => rray_usd::LiveValues::Float(v.clone()),
                        xms_render::Values::Vec2(v) => rray_usd::LiveValues::Float2(v.clone()),
                        xms_render::Values::Vec3(v) => rray_usd::LiveValues::Float3(v.clone()),
                    },
                })
                .collect(),
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use xms_render::Live;

    /// The AOVs a layer's RenderVars ask for come in as layers beside the
    /// beauty, as Arnold's do (the Image Viewer's AOV list).
    #[test]
    fn render_vars_come_in_as_layers() {
        let dir = std::env::temp_dir().join(format!("xms-rray-aovs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let layer = dir.join("aovs.usda");
        std::fs::write(
            &layer,
            r#"#usda 1.0
(upAxis = "Y")
def Camera "cam" { double3 xformOp:translate = (0, 1, 6) uniform token[] xformOpOrder = ["xformOp:translate"] }
def Sphere "ball" { double3 xformOp:translate = (0, 1, 0) uniform token[] xformOpOrder = ["xformOp:translate"] }
def SphereLight "key" { float inputs:intensity = 50 double3 xformOp:translate = (0, 4, 2) uniform token[] xformOpOrder = ["xformOp:translate"] }
def RenderSettings "rs" { rel camera = </cam> rel products = </rp> int2 resolution = (32, 24) int rray:samplesPerPixel = 2 }
def RenderProduct "rp" { rel orderedVars = [</vars/beauty>, </vars/diffuse>, </vars/depth>] }
def Scope "vars" {
 def RenderVar "beauty" { uniform string sourceName = "RGBA" }
 def RenderVar "diffuse" { uniform string sourceName = "diffuse" }
 def RenderVar "depth" { uniform string sourceName = "Z" }
}
"#,
        )
        .unwrap();
        let live = Live::start(|pixels| Ok(Box::new(Rray::new(pixels, Some(2))?) as Box<dyn Renderer>));
        live.load(&layer, 1.0, false, None);
        let events = live.wait(Duration::from_secs(120), |e| {
            matches!(e, Event::Finished | Event::Failed(_))
        });
        assert_eq!(events.last(), Some(&Event::Finished), "{events:?}");
        let layers = live.pixels().layers();
        let names: Vec<&str> = layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["RGBA", "diffuse", "Z"]);
        let diffuse = &layers[1];
        assert_eq!(
            (diffuse.channels, diffuse.frame.width, diffuse.frame.height),
            (3, 32, 24)
        );
        assert!(diffuse.frame.rgba.iter().any(|p| p[0] > 0.0), "diffuse is black");
        // Z: one channel, the ball about 5 away at the middle
        let z = &layers[2];
        let mid = z.frame.rgba[12 * 32 + 16][0];
        assert!(z.channels == 1 && mid > 4.0 && mid < 6.0, "Z {mid}");
    }

    /// A layer Imago ships rendered through the live interface: a quick pass,
    /// then the final render in passes, its beauty not black.
    #[test]
    fn a_layer_renders_through_the_interface() {
        let layer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stage/lamps.usda");
        let live = Live::start(|pixels| Ok(Box::new(Rray::new(pixels, Some(2))?) as Box<dyn Renderer>));
        live.load(layer, 1.0, true, None);
        let events = live.wait(Duration::from_secs(120), |e| {
            matches!(e, Event::Finished | Event::Failed(_))
        });
        assert!(events.iter().any(|e| matches!(e, Event::Loaded { .. })), "{events:?}");
        // The quick pass, then the final render's passes (16 samples: 1, 2, 4, 8,
        // 16), told in order, the last when it finishes
        let passes: Vec<(u32, u32)> = events
            .iter()
            .filter_map(|e| match e {
                Event::Pass { index, total } => Some((*index, *total)),
                _ => None,
            })
            .collect();
        assert_eq!(passes.first(), Some(&(0, 6)), "{events:?}");
        assert_eq!(passes.last(), Some(&(5, 6)), "{events:?}");
        assert!(passes.windows(2).all(|w| w[0].0 < w[1].0), "{passes:?}");
        assert_eq!(events.last(), Some(&Event::Finished), "{events:?}");
        let beauty = live
            .pixels()
            .layers()
            .into_iter()
            .find(|l| l.name == BEAUTY)
            .expect("a beauty");
        let lit = beauty.frame.rgba.iter().filter(|p| p[0] + p[1] + p[2] > 0.01).count();
        assert!(
            lit > beauty.frame.rgba.len() / 10,
            "{lit} of {} pixels lit",
            beauty.frame.rgba.len()
        );
    }

    /// Rendered in passes, the image is the one rendered in buckets: the same
    /// samples, summed in another order.
    #[test]
    fn passes_render_the_buckets_image() {
        let layer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stage/lamps.usda");
        let session = Session::load_usd(&layer, &SessionOptions::default(), &mut |_| {}).expect("loads");
        let (w, h) = (64, 36);
        let mut settings = Rray::settings(&session);
        settings.spp = 8;
        let (view, _) = Rray::view(&session, w, h, false);
        let run = |progressive: bool| {
            let image = Arc::new(ProgressImage::new(w, h, 16, None, 1, false));
            let job = RenderJob {
                generation: 1,
                width: w,
                height: h,
                view,
                view_close: None,
                settings: settings.clone(),
                materials: session.materials.clone(),
                networks: session.networks.clone(),
                scene: session.scene.clone(),
                env: session.env.clone(),
                lights: session.lights.clone(),
                preview: false,
                fast: false,
                buckets: Some(image),
                progressive,
            };
            let (current, progress) = (AtomicU64::new(1), AtomicUsize::new(0));
            let out = render::render(job, &current, &progress).expect("renders");
            (out.linear, progress.load(Ordering::Relaxed))
        };
        let ((buckets, _), (passes, n)) = (run(false), run(true));
        assert_eq!(n, render::pass_targets(8).len(), "a pass counted each");
        let worst = buckets
            .iter()
            .zip(&passes)
            .map(|(a, b)| (a - b).abs() / a.abs().max(1.0))
            .fold(0.0f32, f32::max);
        assert!(worst < 1e-4, "differs by {worst}");
    }

    /// In IPR, a transform is applied in memory: edited, not loaded again
    /// (the layer's closure, which a reload would call, fails the test).
    #[test]
    fn an_ipr_edit_is_applied_live() {
        let layer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stage/lamps.usda");
        let live = Live::start(|pixels| Ok(Box::new(Rray::new(pixels, Some(2))?) as Box<dyn Renderer>));
        live.load(layer, 1.0, true, None);
        let first = live.wait(Duration::from_secs(120), |e| {
            matches!(e, Event::Finished | Event::Failed(_))
        });
        assert_eq!(first.last(), Some(&Event::Finished), "{first:?}");
        let moved = Edit {
            path: "/Lamps/Lamp1/Render/Base".into(),
            change: Change::Transform([
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.5, 0.0, 0.0, 1.0],
            ]),
        };
        live.edit(vec![moved], || Err("loaded again".to_string()));
        let events = live.wait(Duration::from_secs(120), |e| {
            matches!(e, Event::Finished | Event::Failed(_))
        });
        assert!(events.iter().any(|e| matches!(e, Event::Edited(_))), "{events:?}");
        assert_eq!(events.last(), Some(&Event::Finished), "{events:?}");
    }
}
