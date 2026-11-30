# Rray in Imago (plan)

*Agreed 29 November 2026; step 0 under way. For whoever builds it:
read this page, then [Native Arnold rendering](arnold-native.md),
`docs/render.md`, `ARCHITECTURE.md`, and Rray's own `docs/src/architecture.md`
and `limitations.md`.*

Rray lives in its own repository,
[github.com/MartinoMadeddu/rust-rray](https://github.com/MartinoMadeddu/rust-rray),
with its command line (`rray scene.usda -o beauty.exr`) and viewer
(`rray-gui`), and its own versions and releases (0.3.4 on, see its
`docs/src/releases.md`); Imago uses its library crates from `main`.

## The aim

Rray, Martino's pure-Rust path tracer, becomes **Imago's preview renderer**:
in the Viewer and the Image Viewer, always there, no SDK, no licence, no
install. Arnold stays the renderer for final frames and for when its SDK is
there. Both sit behind the renderer interface Arnold already uses
(`xms_render::Renderer`).

## Where Rray is today (October 2026)

What fits:

- **Pure Rust**, like Imago: no C++ build. Crates: `rray-scene`,
  `rray-render`, `rray-usd`, `rray-mtlx`, `rray-shade`, `rray-color`; the
  `rray` command line and `rray-gui` apps on top.
- **USD and MaterialX:** meshes, subdivision, curves, instancing (native and
  PointInstancer), UsdLux, cameras, RenderSettings, time samples; OpenPBR,
  MaterialX closure graphs, UsdPreviewSurface.
- **A scene layer made for a DCC:** `rray-scene` is a USD-shaped, path-keyed,
  time-sampled scene with Hydra-style dirty bits, dependency-free, written
  with "a DCC such as XMS" filling it in mind. The renderer builds only from
  it (the USD stage is read only by the translator).
- **Cancellable renders:** a render stops when a generation counter moves.
- **Shared ground:** Imago's BVH is Rray's; both use `nalgebra` 0.34 and
  `rayon`; both work in ACEScg.

What is missing for Imago (from Rray's `limitations.md`):

- **Progressive rendering:** Rray renders in one pass. Interactive rendering
  needs passes of growing samples. This is the main gap.
- **Incremental edits:** only visibility is instant; other edits rebuild.
- **AOVs:** beauty only.
- **Light linking** (Imago has a Light Linker), a hair BSDF, displacement.
  (Depth of field and bump maps: done, see the core pass below.)
- **openusd versions differ:** Rray uses `openusd` 0.7 from crates.io; Imago
  uses its fork of 0.8 (branch `xms`, Alembic). Two versions in one binary
  build, but double the USD code and two readers that can disagree.

## How it fits

Two ways to give Rray a scene. The plan does the first, then the second:

1. **Through the USD layer**, as Arnold: Imago writes the layer it writes
   today, Rray loads it (`rray_usd::Session::load_usd`). No new translation
   code: every example can be rendered at once. Any edit reloads the layer.
2. **Natively, through `rray-scene`:** Imago fills Rray's scene layer straight
   from its evaluated prims, no file. A cook that changed one prim marks that
   prim dirty; Rray rebuilds only it. This is the "native edits" idea, with
   Rray as its first user, and keeps USD for the files.

## Steps

### 0. Ground work (in Rray)

- **Done: Rray on Imago's openusd.** `rray-usd` builds on the `xms` fork of
  openusd 0.8 (branch `xms` of rust-rray): a few renames (`vt::Value`,
  `Mat4d`, `metadata`, `might_be_time_varying`, `time_samples_in`). Renders
  against 0.7 identical on eight scenes; one differs by a fix (0.7 dropped a
  native instance's prototype as abstract).
- **A branch for Imago** in rust-rray (`xms`), and Imago depending on Rray's
  library crates by git, pinned; a local `[patch]` while both are worked on.
- **Its own thread pool:** nothing to change in rray. Its renders run on the
  caller's `rayon` pool (`pool.install`, as rray-gui does); Imago makes one,
  sized below the machine's threads while interacting, so the UI and ICE
  stay responsive.

### 1. Rray behind the renderer interface, through the layer

**Done (29 November 2026):** the crate `xms-rray` (`Rray`, Rray's library
crates from its `xms` branch by git), the built-in definition
`assets/renderers/rray.json`, Rray picked in Render Settings renders in the
Image Viewer, and in the Viewer from its renderer menu (Viewport, Arnold, Rray), through the Viewer's camera, which moves without loading again. Other edits load the layer again. Interactive renders
already do rray-gui's preview (a quarter size, 1 sample, the fast
integrator), then the full render in buckets over it. Since: previews smaller
while they are slow (down to a sixteenth), Rray's load in Imago's renderer
log, the headless `--render` with Rray (each product's file written from its
image), Viewport Render Settings per renderer.

- **An `Rray` backend** of `xms_render::Renderer`: `load` makes a `Session`
  from the layer, `render` renders, `edit` answers "reload", `poll` reports
  progress and finishing, `stop` moves the generation.
- **Pixels into Imago's buffer** (`xms_render::Pixels`) bucket by bucket, so
  the Image Viewer shows it as it renders, as it does Arnold.
- **A renderer definition** `rray.json` built in beside Arnold's: its
  settings (`rray:*`: samples, depth, sampler, filter, clamp) as the
  RenderSettings Rray already reads.
- **Done when:** every example renders with Rray in the Image Viewer, the
  same image as `rray` on the written layer.

### 2. Interactive, then progressive

**First, rray-gui's way**, which needs nothing new in rray: on a change, a
*preview* at a quarter of the resolution, 1 sample, with the fast viewport
integrator (no bounces), never cancelling a preview in flight; once nothing
changes, the *final* render at full size, in spiral buckets over the last
image (`ProgressImage`), cancelled by moving the generation. Textures are
used only once resident. Imago drives `rray_render::render` with a
`RenderJob` the same way.

**Then progressive, in rray:**

- **Passes from few samples up** (1, 2, 4, … the settings' samples),
  accumulated, each pass the whole frame; cancelled when the scene changes.
  Rray's roadmap has it (Z-Sobol samples carried across passes).
- **Interactive (IPR) in the Image Viewer**, as Arnold's: an edit stops the
  render, reloads, starts again from one sample.
- **Done when:** moving a light in Imago shows a noisy image within a fraction
  of a second, clearing as it renders.

### 3. Rray in the Viewer

- **A Rendered display mode** in the Viewer's shading menu: Rray's pixels
  under the handles and overlays, from the Viewer's own camera (Pixels'
  second reader, which Arnold's live Viewer uses).
- **Resolution follows the Viewer**, halved while the camera moves.
- **Done when:** a scene can be lit in the Viewer with Rray, tumbling and
  editing, without opening the Image Viewer.

### 4. Native: Imago fills Rray's scene layer

- **A scene delegate:** Imago's prims (meshes, curves, points, instancers,
  lights, cameras, materials as MaterialX networks, RenderSettings) turned
  into `rray-scene` prims, by path.
- **Changes from the cook:** a prim whose cook key changed is marked dirty
  (transform, points, topology, primvars, material, visibility), new and gone
  prims added and removed. Rray syncs only those.
- **No layer written** for the preview: edits reach Rray in milliseconds.
  Final renders still go through USD files (husk, kick, Rray's command line).
- **Done when:** a transform, a light or a material edit updates the render
  without rebuilding the rest, and a big scene (the Spring shot) stays
  interactive.

### 5. The preview renderer by default

- **Rray is the Viewer's Rendered mode and the Image Viewer's default**;
  Arnold is picked when its SDK is found and asked for.
- **Settings in Imago's Settings** (File > Settings > Renderers): samples,
  threads, resolution while moving.

## Core pass, before native edits (decided 30 November 2026)

Rray's own work first, on its `main` (the `xms` branch merged into it on 30
November 2026, released as Rray 0.3.4), which must keep working as a
standalone renderer. In order:

1. **Matching Arnold.** Done:
   - DistantLight's USD fallback intensity, 50000. Rray used 1, so a sun with
     no intensity written (as Blender's can be) was nearly black.
   - **Default Light** (`rray:defaultLight`, on): Rray's sun and sky light a
     scene with no lights; any light turns them off, and they are not
     sampled. Off: never.
   - Depth of field (`fStop`, `focusDistance`), near clipping.
   - Bump maps: MaterialX `bump` and `heighttonormal`.

   Also: caustics off only after a diffuse bounce (a metal's
   interreflections were black). Left: far clipping; light linking, a step
   of its own.
2. **Progressive sampling.** Done, as Arnold's IPR: no fast preview; a quick
   pass with the full integrator at 1 sample, smaller while slow (half to a
   sixteenth), skipped once the full size is quick enough; then passes of 1,
   2, 4, … samples, each in 64-pixel spiral buckets from the centre over the
   last image (moving, the centre updates first, nothing goes black). The
   **Progressive** setting (`rray:progressive`, on) turns it off: buckets at
   full samples. Renders that are not interactive keep buckets. **Restart
   IPR** in the Viewer's renderer menu renders again from the start.
   Adaptive sampling: later, apart.
   Also: motion blur found when the Render Settings name no camera (the
   stage's one camera, as Imago does), and Motion Blur and Depth of Field
   switches (`rray:motionBlur`, `rray:depthOfField`).
3. **AOVs** (albedo, normal, depth, light groups), then **denoising**. Intel's
   Open Image Denoise is C++; a pure-Rust denoiser or an optional one is to
   find out.
4. **Native edits** (step 4 above).
5. Then as scenes need them: the **hair BSDF** (Groom), subsurface,
   MaterialX nodes, displacement, mesh lights, UsdSkel, volumes, and
   **Paint's Mesh Colors** read as they are, not baked.

## Decisions to take

## Decided (29 November 2026)

- **The layer first, native second.**
- **Rray stays its own repository**, a git dependency of Imago.
- **rray-gui stays**, useful outside Imago; Imago does not use it.
- **Interactive first with rray-gui's tricks** (small resolution, 1-sample
  previews, the fast integrator), checked before progressive rendering, which
  is Rray's work.
