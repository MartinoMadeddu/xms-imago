//! rray, the pure-Rust path tracer, behind Imago's renderer interface
//! (`xms_render::Renderer`): the layer Imago writes, loaded with rray-usd and
//! rendered on a `rayon` pool of its own, its image into Imago's `Pixels`.
//!
//! Step 1 of `docs/rray.md`: every edit loads the layer again (nothing is
//! applied live). Interactive renders follow rray-gui: a quick preview first
//! (a quarter of the size, 1 sample, the fast integrator, no bounces), then
//! the full render in buckets over it.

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
/// The preview's size, of the render's: a quarter, smaller while previews
/// take long (a heavy scene, the camera moving), down to a sixteenth.
const PREVIEW: f32 = 0.25;
const PREVIEW_SMALLEST: f32 = 1.0 / 16.0;
/// A preview should take about this long, to keep up with the camera.
const PREVIEW_MS: f32 = 60.0;

/// What is rendering.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Preview,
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
    session: Option<Arc<Session>>,
    size: (usize, usize),
    generation: Arc<AtomicU64>,
    progress: Arc<AtomicUsize>,
    running: Option<Running>,
    /// The preview's image, under the final render while it fills in.
    under: Option<(usize, usize, Vec<f32>)>,
    events: Vec<Event>,
    started: Instant,
    /// The Viewer's view, in place of the stage's camera, and its size.
    through: Option<xms_render::View>,
    /// A render asked for while a preview renders: a preview never cancels
    /// another (as rray-gui), the newest starts when it finishes.
    pending: bool,
    /// The preview's scale now (`PREVIEW` down to `PREVIEW_SMALLEST`).
    scale: f32,
}

impl Rray {
    /// rray, its image going into `pixels`, rendering on `threads` threads
    /// (`None`: all but one, so Imago stays responsive).
    pub fn new(pixels: Arc<Pixels>, threads: Option<usize>) -> Result<Rray, String> {
        let threads = threads.unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get().saturating_sub(1))
                .unwrap_or(1)
                .max(1)
        });
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("rray-{i}"))
            .build()
            .map_err(|e| format!("rray's threads could not start: {e}"))?;
        Ok(Rray {
            pixels,
            pool: Arc::new(pool),
            session: None,
            size: SIZE,
            generation: Arc::new(AtomicU64::new(0)),
            progress: Arc::new(AtomicUsize::new(0)),
            running: None,
            under: None,
            events: vec![],
            started: Instant::now(),
            through: None,
            pending: false,
            scale: PREVIEW,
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
        let session = self.session.clone().ok_or("Nothing is loaded")?;
        let (w, h) = self.size;
        let (width, height) = match stage {
            Stage::Preview => (
                ((w as f32 * self.scale).round() as usize).max(1),
                ((h as f32 * self.scale).round() as usize).max(1),
            ),
            Stage::Final => (w, h),
        };
        let mut settings = Self::settings(&session);
        let fast = stage == Stage::Preview;
        if fast {
            settings.spp = 1;
        }
        let (view, view_close) = match &self.through {
            Some(v) => (Self::viewer_view(v, width, height), None),
            None => Self::view(&session, width, height, settings.motion_blur),
        };
        let underlay = self.under.as_ref().map(|(uw, uh, px)| (*uw, *uh, px.as_slice()));
        let raw = settings.mode != render::RenderMode::Shaded;
        let image = Arc::new(ProgressImage::new(
            width,
            height,
            settings.bucket_size as usize,
            if stage == Stage::Final { underlay } else { None },
            self.pool.current_num_threads(),
            raw,
        ));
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
            preview: fast,
            fast,
            buckets: (stage == Stage::Final).then(|| image.clone()),
        };
        let (pool, current, progress) = (self.pool.clone(), self.generation.clone(), self.progress.clone());
        let worker = std::thread::Builder::new()
            .name("rray-render".into())
            .spawn(move || pool.install(|| render::render(job, &current, &progress)))
            .map_err(|e| format!("rray's render could not start: {e}"))?;
        self.pixels.open(0, 0, w, h);
        self.running = Some(Running { stage, image, worker });
        Ok(())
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

impl Renderer for Rray {
    fn load(&mut self, layer: &Path, frame: f64) -> Result<Vec<PathBuf>, String> {
        self.stop();
        let t = Instant::now();
        let options = SessionOptions {
            time: Some(frame),
            ..SessionOptions::default()
        };
        let mut log = vec![];
        let session = Session::load_usd(layer, &options, &mut |l: &str| log.push(l.to_string()))
            .map_err(|e| format!("rray could not load {}: {e}", layer.display()))?;
        self.events.extend(log.into_iter().map(|l| Event::Log(format!("Rray: {l}"))));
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
        self.session = Some(Arc::new(session));
        self.under = None;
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
        // Moving the camera: the preview in flight finishes, shown, then the
        // newest view's starts; the image never goes black.
        if progressive && self.running.as_ref().is_some_and(|r| r.stage == Stage::Preview) {
            self.pending = true;
            return Ok(());
        }
        self.stop();
        self.started = Instant::now();
        self.under = None;
        self.start(if progressive { Stage::Preview } else { Stage::Final })
    }

    fn live(&self, change: &Change) -> bool {
        // The Viewer's view moves without loading again; the rest loads the
        // layer again.
        matches!(change, Change::View(_))
    }

    fn edit(&mut self, edits: &[Edit]) -> Result<bool, String> {
        if !edits.iter().all(|e| matches!(e.change, Change::View(_))) {
            return Ok(false);
        }
        for e in edits {
            if let Change::View(v) = e.change {
                self.through = Some(v);
                self.size = (v.size[0].max(1) as usize, v.size[1].max(1) as usize);
            }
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
            }
        }
        if finished {
            if let Some(r) = self.running.take() {
                match r.worker.join() {
                    Ok(Some(out)) => {
                        self.show(out.width, out.height, &out.linear);
                        match r.stage {
                            Stage::Preview => {
                                // Smaller when it was slow, back up when quick.
                                let ms = out.elapsed.as_secs_f32() * 1000.0;
                                if ms > PREVIEW_MS * 1.5 {
                                    self.scale = (self.scale * 0.5).max(PREVIEW_SMALLEST);
                                } else if ms < PREVIEW_MS * 0.4 {
                                    self.scale = (self.scale * 2.0).min(PREVIEW);
                                }
                                self.events.push(Event::Pass { index: 0, total: 2 });
                                self.under = Some((out.width, out.height, out.linear));
                                let next = if std::mem::take(&mut self.pending) {
                                    self.under = None;
                                    Stage::Preview
                                } else {
                                    Stage::Final
                                };
                                if let Err(e) = self.start(next) {
                                    self.events.push(Event::Failed(e));
                                }
                            }
                            Stage::Final => {
                                self.pixels.closed();
                                self.events.push(Event::Pass { index: 1, total: 2 });
                                self.events.push(Event::Log(format!(
                                    "Rray: {}×{} in {:.2} s",
                                    out.width,
                                    out.height,
                                    self.started.elapsed().as_secs_f64()
                                )));
                                self.events.push(Event::Finished);
                            }
                        }
                    }
                    // Cancelled: a newer render follows.
                    Ok(None) => {}
                    Err(_) => self.events.push(Event::Failed("rray's render stopped with an error".into())),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use xms_render::Live;

    /// A layer Imago ships rendered through the live interface: a preview,
    /// then the final render, its beauty not black.
    #[test]
    fn a_layer_renders_through_the_interface() {
        let layer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stage/lamps.usda");
        let live = Live::start(|pixels| Ok(Box::new(Rray::new(pixels, Some(2))?) as Box<dyn Renderer>));
        live.load(layer, 1.0, true, None);
        let events = live.wait(Duration::from_secs(120), |e| matches!(e, Event::Finished | Event::Failed(_)));
        assert!(events.iter().any(|e| matches!(e, Event::Loaded { .. })), "{events:?}");
        assert!(events.iter().any(|e| *e == Event::Pass { index: 0, total: 2 }), "{events:?}");
        assert_eq!(events.last(), Some(&Event::Finished), "{events:?}");
        let beauty = live.pixels().layers().into_iter().find(|l| l.name == BEAUTY).expect("a beauty");
        let lit = beauty.frame.rgba.iter().filter(|p| p[0] + p[1] + p[2] > 0.01).count();
        assert!(lit > beauty.frame.rgba.len() / 10, "{lit} of {} pixels lit", beauty.frame.rgba.len());
    }
}
