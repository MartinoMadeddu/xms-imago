# Rray: the plan

For using Rray, see [Rray](../rray.md).

*Agreed 29 November 2026; step 0 under way. For whoever builds it:
read this page, then [Native Arnold rendering](arnold-native.md),
`docs/render.md`, `ARCHITECTURE.md`, and Rray's own `docs/src/architecture.md`
and `limitations.md`.*

Rray lives in its own repository,
[github.com/MartinoMadeddu/rust-rray](https://github.com/MartinoMadeddu/rust-rray),
with its command line (`rray scene.usda -o beauty.exr`) and viewer
(`rray-gui`), and its own versions and releases (0.3.4 on, see its
`docs/dev/releases.md`); Imago uses its library crates from `main`.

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

What was missing for Imago, and where it stands:

- **Progressive rendering:** done (core pass, below).
- **Incremental edits:** done for IPR (native edits 4a, below).
- **AOVs:** done (Rray 0.3.7), the standard set below.
- **Light linking:** done (Rray 0.3.6). Depth of field, bump maps: done.
- **Colour:** textures and HDRIs read through Imago's OCIO config, as Arnold
  (Rray 0.3.9, xms-rray hands it over): Auto, 8-bit files sRGB, float files
  ACEScg.
- **Hair:** done (Rray 0.3.10): MaterialX `chiang_hair_bsdf` on curves, and
  the `hair_combined` AOV (the beauty minus it: the hair's shading gone).
- **Subsurface:** done (Rray 0.3.11): random walk inside closed meshes;
  open ones shade as diffuse with a warning in the log. Subsurface Walk in
  Rray's Render Settings turns it off.
- **Rray Hair:** done (Rray 0.3.22): `rray_hair`, hair and fur in the way
  of 3Delight's shader (spec: the project's `imago-rray-hair-shader-spec`).
  A MaterialX nodegraph of standard nodes on `chiang_hair_bsdf`, in
  `crates/xms-matx/libraries/bxdf/rray_hair.mtlx` and the same file in
  Rray: change both. Colour (melanin, dye), Look (Specular Color,
  roughness along and around, Synthetic Fiber), Diffuse (a matte layer
  for dirt), Variation per strand, and presets in its parameters. Per
  strand it reads `rray:strandV` (root 0, tip 1) and `rray:strandRandom`
  through Geom Prop Value. Hair Bounces (10) in Rray's Render Settings
  counts bounces off hair apart. Curve Attributes: Used (UVs, widths,
  `user:…` and what materials read by name) or All. Medulla: later.
- **Hair noise:** done (Rray 0.3.24): Render Settings' Hair group, Hair
  Soft Bounces (hair widened after the first bounce) and Hair Far Field (each strand
  averaged across its width). Both on; on a test groom at 16 samples the
  error halves and the fireflies go, for 26% more time. Hair Far Field's image
  is about 5% darker; which is closer is not known yet. Per prim too, in
  Geometry Render Settings' Hair group (Rray 0.3.25).
- **Medulla:** done (Rray 0.3.26), a simplified Yan 2015, in Rray Hair's
  Look folder; spec in the project's hair shader doc.
- **Later:** hair sampling faster (Huang 2022);
  Dwivedi-guided walks for skin.
- **Displacement:** done (Rray 0.3.15 to 0.3.17), see below.
- **openusd:** one fork, one version. Rray and Imago both build on Imago's
  `openusd` 0.9 (branch `xms`: upstream's main and one commit, a
  process-wide `sdf::LayerRegistry::register_format`, so Alembic opens in
  every stage, Rray's included); the fallback root-layer reader
  (`usd_scene.rs`, `usda_text.rs`, `usd_loader.rs`) moved over from 0.1.4
  on 3 December 2026, through `xms_usd::openusd`.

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

### 4. Native edits (design, proposed 30 November 2026)

**Where it stands.** Imago already turns each cook into edits for Arnold
(`live::changes`: `Transform`, `Attributes`, `Settings`, `Visible`,
`Points`, `PointKeys`, `Primvars`; `Structure` for the rest), and Arnold
applies them in memory. Rray takes only `View`: any other edit writes the
layer and loads it again, BVHs, materials and textures included. On a big
scene that reload is the wait.

**The idea, in two stages.**

- **4a. Rray takes Imago's edits** (the same stream Arnold takes). The
  layer is still written and loaded for the first render and for a change
  of structure; everything else updates Rray in memory, rebuilding only
  what the edit touches.
- **4b. No layer at all** (later, only if 4a is not enough): Imago fills
  Rray's scene layer (`rray-scene`) straight from its prims, sharing their
  geometry, so the first load and structure changes skip the USD write and
  parse too. Final renders keep going through USD files.

4a gives most of the gain for a fraction of the work, and builds what 4b
needs anyway (a scene kept alive in Rray, synced by path).

**4a in Rray** (its `main`, useful to rray-gui too):

1. **Keep the scene layer and a path index after loading.** Today the
   session frees the scene layer and the import's hierarchy once the render
   data is built. It keeps them, and for each prim path what it became: its
   plain objects (BLAS, material slot), its instances, its light, its
   material slot, its camera. Memory: the scene layer is already built at
   load; keeping it costs what it holds (points, primvars), about the
   geometry once more. A setting can drop it for command-line renders.
2. **`Session::apply(edits)`**, edit by edit, the scene layer updated first
   (so a later reload or 4b agree), then the render data:
   - **Transform:** the prim's objects and instances placed anew (and those
     below it); lights below it moved. The top-level BVH rebuilt (instances
     only, BLASes kept): milliseconds for thousands of objects. A refit
     instead, if huge instance counts need it.
   - **Points, PointKeys, Primvars:** that prim's BLAS built again (in
     parallel, the others shared), then the top-level BVH.
   - **Visible:** the existing instant visibility (masks, phase 3a).
   - **Light attributes:** that light rebuilt, the light set and its BVH
     rebuilt (cheap). A dome's texture changed: the environment reloaded.
   - **Shader attributes:** that material's network compiled again, its
     slot replaced; textures already resident stay.
   - **Settings:** applied to the render settings; nothing to rebuild.
   - **Anything it can't map** (a path it doesn't know, a light changing
     type): it answers "reload", as Arnold does for `Structure`.
3. **A new `Scene` per edit, sharing the rest**: the render data is
   immutable while rendering (`Arc`), so an edit builds a new top level
   around the same BLASes and swaps it in when the next render starts.
   Rendering never waits on a lock.
4. **Light links and motion keys follow**: link groups recomputed for the
   prims touched; moving prims get their keys from `PointKeys` and
   transform samples.

**4a in Imago** (`crates/xms-rray`): `live()` says yes to `Transform`,
`Attributes`, `Settings`, `Visible`, `Points`, `PointKeys` and `Primvars`;
`edit()` hands them to `Session::apply` and restarts the render (quick pass,
then progressive, over the last image). `Structure` and `Frame` still load
again. Imago's paths are the layer's, so edits address the same prims.

**Done when:** on the Spring shot, moving an object, changing a light or a
material input, or scrubbing a deformer shows the new quick pass in under
0.1 s plus that pass's time, with no reload in the Log; and an edit gives
the same image as reloading the layer.

**Decided:** the scene is kept only for IPR (as Arnold keeps its scene
loaded during IPR); `rray` writing a file keeps nothing. Top level rebuilt
after a transform; refit only if measured slow.

**Order of work:**

1. Done: Rray keeps the scene layer for IPR (`SessionOptions::live`,
   Imago's renderers told by `Renderer::interactive` before a load), and
   applies light attributes and settings in memory (`Session::apply`).
2. Done: transforms (objects moved, top level rebuilt; lights, cameras),
   visibility. Instances, prims under instancers, prims moving during the
   shutter: loaded again.
3. Done: points, point keys, primvars (that mesh built again from the
   scene layer, its BLASes replaced). Also takes the edits a light load
   sends for deformed file prims, so that load stays light.
4. Done: shader input values (that material compiled again, textures
   reused). A connection or a new input loads again.
5. Measure on the Spring shot; decide whether 4b is worth doing.

**Decisions to take:**

- Keep the scene layer in memory always, or only for interactive sessions
  (the GUI, Imago), not for `rray` writing a file? (Proposed: interactive
  only.)
- Top-level rebuild or refit after a transform? (Proposed: rebuild first,
  refit only if measured slow.)
- 4b: decide after measuring 4a.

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
   interreflections were black). Light linking (Rray 0.3.6): the Light
   Linker's `lightLink` and `shadowLink` collections, the dome's too. Left:
   far clipping.
2. **Progressive sampling.** Done, as Arnold's IPR: no fast preview; a quick
   pass with the full integrator at 1 sample, smaller while slow (half to a
   sixteenth), up to the full size when quick, always run; then passes of 1,
   2, 4, … samples, each in 64-pixel buckets over the last image whose first
   pass finished (nothing goes black), in a spiral from the centre
   (**Bucket Order**, `rray:bucketOrder`; or random, a pass cut short by a
   change spread over the frame). The
   **Progressive** setting (`rray:progressive`, on) turns it off: buckets at
   full samples. Renders that are not interactive keep buckets. **Restart
   IPR** in the Viewer's renderer menu renders again from the start.
   Adaptive sampling: later, apart.
   Also: motion blur found when the Render Settings name no camera (the
   stage's one camera, as Imago does), and Motion Blur and Depth of Field
   switches (`rray:motionBlur`, `rray:depthOfField`).
3. **AOVs: done** (Rray 0.3.7, decided 30 November 2026). `diffuse`,
   `specular`, `transmission`, `sss`, `coat`, `sheen` (combined, not yet
   split direct/indirect), `direct`, `indirect`, `emission`, `background`,
   `diffuse_albedo`, `P`, `N`, `restP`, `Z`. Split at the first surface, as
   Arnold; they add up to the beauty. Ticked in the Render Settings' AOVs,
   they become RenderVars; Rray reads them and the Image Viewer lists them,
   filling in bucket by bucket as the beauty does (Rray 0.3.8). `sss` is a diffuse lobe until random walk.
   Later: per-lobe direct/indirect, an AOV menu in the Viewer, light
   groups, Cryptomatte. **Denoising**: not now (Intel's Open Image Denoise
   is C++; a pure-Rust one or an optional one is to find out).
4. **Native edits** (step 4 above).
5. Then as scenes need them: the **hair BSDF** (Groom), subsurface,
   MaterialX nodes, mesh lights, UsdSkel, volumes, and **Paint's Mesh
   Colors** read as they are, not baked.
6. **Displacement: done** (Rray 0.3.15, decided 2 December 2026). The
   material's displacement (MaterialX float or vector, UsdPreviewSurface)
   moves the vertices after subdivision. **Subdivision Pixels** sets a
   subdivision mesh's level from its size on screen: per prim with Geometry
   Render Settings' Rray tab (`primvars:rray:subdivPixels`, inherited
   below), or for every prim with Render Settings' **Global Override**
   (`rray:subdivPixels`, ticked to turn it on, off by default; over the
   prims' own). Both
   measure from the **Dicing Camera** (`rray:dicingCamera`), else the
   Viewer's view when the IPR starts (given to Rray before it loads), else
   the render camera. Levels are chosen once when a render or IPR starts and
   kept while the camera moves; restarting the IPR chooses again. Per-face
   dicing (micropolygons) only if per-mesh levels prove too coarse.

## Decisions to take

## Decided (29 November 2026)

- **The layer first, native second.**
- **Rray stays its own repository**, a git dependency of Imago.
- **rray-gui stays**, useful outside Imago; Imago does not use it.
- **Interactive first with rray-gui's tricks** (small resolution, 1-sample
  previews, the fast integrator), checked before progressive rendering, which
  is Rray's work.
