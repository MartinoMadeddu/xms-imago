# XMS | Imago: submitting to Deadline (plan)

*A plan, not built yet.*

*Written 9 December 2026, against Imago `main` at `49d1048` (0.5.24). For whoever builds it: read this whole page, then `LLM_instructions.md`, `docs/render-farm.md` ("RenderNode" and "The command line"), `docs/command-line.md` and `docs/renderer-definitions.md` ("Detecting what is installed"). Put a copy in the repository as `docs/deadline.md`.*

## The aim

Send Imago's work to a render farm running **Thinkbox Deadline 10**, from the **RenderNode**, as easily as **Local Submit** runs it here:

- **A Deadline tab** on the RenderNode, holding the job's settings (name, pool, group, priority, chunk size…), saved with the graph.
- **Farm Submit,** beside Local Submit, sending the job.
- **Found like the renderers are:** a Deadline folder in File > Settings, else Deadline's own variable, else where Deadline installs. Not found, the tab still shows and keeps its settings, and Farm Submit is greyed, saying why.

## What exists already

Most of the farm side is built:

- **The command line** (`src/headless.rs`, `docs/command-line.md`):

  ```text
  xms --headless scene.xms --render 1-100 --node NAME   render in Imago (Arnold or Rray)
  xms --headless scene.xms --write 1-100 --node NAME    write the scene description
  ```

- **Progress lines a farm can read:** `Imago progress: 40%`.
- **Exit codes:** 0 when everything was written, 1 when anything failed (a frame not written, no render product, a node not found).
- **Frames as farms write them:** `12`, `1-100`, `1-100x2`.
- **`--tx`** makes the `.tx` files once, before a farm job.
- **The RenderNode** has a **Mode** (Imago Render, Scene Description, Custom), **Frames**, and **Local Submit**, which runs exactly that command on the graph's file **as saved**.
- **Simulations kept by key** (Body Collide, and Cloth in its plan) are solved before headless writes and renders, if they have no result yet.
- **Downloads are versioned** (`xms-0.5.24`), so several Imago versions can sit side by side on a worker.

So a Deadline job is the same command Local Submit runs, run by Deadline's workers in chunks of frames.

## How Deadline takes a job

- **`deadlinecommand`,** Deadline's client program, submits a job from two small text files of `Key=Value` lines:
  - the **job info:** which plugin, name, frames, pool, group, priority, chunk size…
  - the **plugin info:** what that plugin needs (here: the scene, the node, the mode, Imago's version)

  `deadlinecommand job_info.job plugin_info.job` sends them, and prints the new job's ID.
- **A Deadline plugin** on the repository runs on each worker for each task (a chunk of frames). It's a few Python files Deadline loads:
  - `XMS.py`: builds the command, reads progress, decides failure
  - `XMS.param`: the plugin's settings in the Monitor, such as the executable paths
  - `XMS.dlinit`: their defaults

  Imago ships these, and a button installs them into the repository.
- **Why not Deadline's generic Command Line plugin:** it would work with no install, but it shows no progress, can't choose an Imago version per job, and doesn't map paths between operating systems. An XMS plugin does all three in about a hundred lines.

## Decisions

1. **Deadline 10 first,** through `deadlinecommand`. Its Web Service (REST) is the later option for submitting from machines without a Deadline client.
2. **An XMS plugin, shipped with Imago,** installed into the repository from Settings.
3. **Settings on the RenderNode, in a Deadline tab,** saved with the graph. Studio defaults come from Settings, so new RenderNodes start with the show's pool and group.
4. **Found as renderers are found, never hidden.** A graph saved with Deadline settings always opens with them, on any machine.
5. **The file is submitted as saved,** as with Local Submit: unsaved changes aren't submitted, and a graph never saved can't be.
6. **Behind a small farm interface of Imago's own** (find it, list pools and groups, submit), like the renderer interface, so Tractor, OpenCue or AWS Deadline Cloud can be added later without touching the RenderNode.

## Finding Deadline

In this order; the first that works wins:

1. **File > Settings > Farm > Deadline folder:** the folder holding `deadlinecommand`, kept with the renderer folders (`core::renderers::folder_var`, key `DEADLINE_PATH`). It comes first because programs opened from the Finder or the Dock on macOS don't see variables set in a shell's profile.
2. **`$DEADLINE_PATH`,** which Deadline's client installer sets on Windows.
3. **On macOS,** the folder named in `/Users/Shared/Thinkbox/DEADLINE_PATH`, the file Deadline's installer writes there.
4. **`deadlinecommand` on `PATH`.**
5. **Where Deadline 10 installs by default:** `/opt/Thinkbox/Deadline10/bin` on Linux, `/Applications/Thinkbox/Deadline10/Resources` on macOS, `C:\Program Files\Thinkbox\Deadline10\bin` on Windows.

**Found,** `deadlinecommand` is asked for Deadline's version and the repository's root, shown in Settings and the tab:

> Deadline 10.3.2.1 · repository `//farm/DeadlineRepository10` · XMS plugin installed (Imago 0.5.24)

**Not found,** the tab says what was looked for and where.

**Exact `deadlinecommand` flags** (`-Version`, `-GetRepositoryRoot`, `-Pools`, `-Groups`, `-LimitGroups`) are checked against the installed version in step 1. They're asked once per session and on **Refresh**, never on every frame.

## The Deadline tab

**On the RenderNode,** beside Parameters and Graph Variables. Every field is saved with the node, and variables are put in at submit time.

**Job:**

- **Name:** default `$GNAME · $OPNAME`
- **Batch name:** default `$GNAME`, so a shot's jobs group together in the Monitor
- **Comment, Department**

**Where it runs** (lists filled from the repository; Refresh asks again):

- **Pool, Secondary pool, Group**
- **Priority:** 0 to 100, default 50
- **Machine limit:** 0 for none
- **Machine list:** allow or deny
- **Limits:** for example a licence limit, `arnold`
- **Concurrent tasks:** default 1

**Frames** (they come from the RenderNode's own Frames):

- **Chunk size:** frames per task, default 1 for renders
- **Task timeout:** minutes, 0 for none

**After:**

- **Dependencies:** job IDs this job waits for
- **On complete:** nothing, archive or delete
- **Submit suspended**

**Environment:** extra variables for the workers (`JOB`, `SHOT`, a renderer's licence server), as `Name = value` rows.

**Imago on the workers:**

- **Version:** this Imago's by default (`0.5.24`), or any typed version the farm has
- **Extra arguments,** added to the command

**Submit:**

- **Farm Submit,** beside Local Submit. The panel then shows the job's ID ("Submitted: 6579f1… · 100 frames in 100 tasks"), with Copy.
- **Studio defaults:** File > Settings > Farm holds defaults for new RenderNodes' pool, group, priority and chunk size. A show can pin them in `$JOB/xms/deadline.json`, read after Settings, as renderer definitions are.

## What a job runs

**Imago Render** mode: one task per chunk, each running on a worker:

```text
<xms for the version> --headless <scene> --render <first>-<last> --node <RenderNode's name>
```

- **Frames:** the RenderNode's own (`1-100x2` with a step), split into chunks by Deadline.
- **Progress** read from `Imago progress: N%` lines; a non-zero exit fails the task, with its log in the Monitor.
- **Output:** the Render Settings' products, sent as the job's output folders and files (`OutputDirectory0`, `OutputFilename0`…), so the Monitor's **View Output** opens the images.

**Scene Description** mode: one task, all frames, `--write` (a layer with time samples is one file, written by one machine).

**Custom** mode: still nothing, as for Local Submit.

## The XMS Deadline plugin

**Shipped in every download, as `deadline/XMS/`:**

- **`XMS.py`:**
  - finds the executable for the job's version, from the plugin's settings
  - maps the scene's path (`RepositoryUtils.CheckPathMapping`), so a scene submitted from a Mac renders on Linux workers
  - builds the arguments from the task's first and last frames
  - reads progress, and treats exit codes as success or failure
- **`XMS.param`,** the plugin's settings in the Monitor:
  - the executable per OS as a pattern with the version in it, for example `/opt/xms/xms-{version}/xms-{version}`
  - a fallback list when the job's version isn't there
- **`XMS.dlinit`:** their defaults.

**Installing it:** File > Settings > Farm > **Install XMS plugin** copies those files to `<repository>/custom/plugins/XMS/`. It needs write access to the repository, as a farm administrator has; otherwise the panel says where to copy them by hand. Settings shows which Imago version's plugin is installed, and offers **Update** when this Imago's is newer.

## Checks before submitting

The submission is refused, with the reason in the panel, when:

- **the graph isn't saved,** or has changes not saved (as for Local Submit)
- **the RenderNode isn't in the saved file** under that name
- **Deadline isn't found,** or the **XMS plugin isn't installed** in the repository
- **a simulation upstream has no result** (Body Collide, Cloth). Simulate it first: every chunk would otherwise simulate from the start. "Simulate on the farm first", a one-task job the render waits for, comes later.

It submits with a warning when:

- **the scene or its outputs are on a local disk** (`/Users/…`, `C:\…`, not under `$JOB` nor a path the repository maps), which workers usually can't reach
- **the scene's renderer isn't found here** (the farm may have it)

## In the code

- **`src/farm/deadline.rs`:**
  - finding `deadlinecommand`, and asking it the version, repository, pools, groups and limits (once, and on Refresh)
  - writing the job and plugin info, and submitting, which returns the job's ID
  - all of it run off the interface thread, as Local Submit's command is
- **`src/farm/mod.rs`:** the small farm interface, with Deadline its one backend.
- **`NodeType::RenderNode`** gains `deadline: DeadlineSettings` (`#[serde(default)]`), so older graphs open unchanged.
- **`Tab::Deadline`** in the Parameters pane, shown on RenderNodes.
- **`PanelAction::FarmSubmit(id)`** beside `SubmitRender`.
- **Settings > Farm:** the Deadline folder, what was found, Install or Update XMS plugin, studio defaults.
- **`deadline/XMS/`** in the repository, copied into downloads by the release workflow.

## Steps

Each step leaves Imago working, with tests (`cargo test --workspace`).

1. **By hand, with a real Deadline** (a repository and a worker on one machine is enough):
   - write the XMS plugin; submit a saved scene with `deadlinecommand` and two files written by hand
   - **check:** the version and repository flags; `-Pools` and `-Groups`; the job info keys for allow and deny lists in this Deadline version; progress in the Monitor; a failed frame failing its task
   - render one shot in chunks on Linux workers from a scene saved on a Mac, through path mapping
2. **Finding Deadline, and Settings > Farm:** the search order, the version and repository shown, Install or Update XMS plugin.
3. **The Deadline tab and Farm Submit:**
   - the settings on the RenderNode, lists from the repository, the checks, submitting, the job's ID shown
   - studio defaults, and `$JOB/xms/deadline.json`
4. **Docs:** `docs/deadline.md`, a section in `docs/render-farm.md`, and the farm administrator's part (installing the plugin, executables per OS, path mapping).

**Tests:**

- the search order, with a variable set or not, a program on a temporary `PATH`, the macOS file
- job and plugin info written from a RenderNode: frames with a step, chunk size, variables put in, outputs from the render products, the version
- every check that refuses or warns
- **submitting against a stand-in `deadlinecommand`:** a script that saves what it's given and prints a job ID, as the stand-in `libai` does for Arnold
- the plugin's argument building, in plain Python, run in CI if Python is there

## Later

- **Simulate on the farm first:** a one-task job for each simulation upstream, which the render job waits for.
- **Scene Description then render:** a write job, then a renderer's job (husk, kick) that waits for it, from a RenderNode in Custom mode or a Render Command below it.
- **The job's progress in Imago:** asked of Deadline now and then (`-GetJob`), shown in the panel and in a Farm pane listing this graph's jobs.
- **Deadline's Web Service,** to submit from machines without the client.
- **Other farm managers** behind the same interface: Tractor, OpenCue, AWS Deadline Cloud (Open Job Description templates).
- **From Python:** `xms.node("/Render1").farm_submit(pool="gpu", priority=70)`, once the Python API is built.

## Rules to follow

- **The repository's `LLM_instructions.md`.** In particular:
  - Rust: clean and idiomatic, less is better, prefer the standard library
  - **no thin delegating wrappers**
- **Every change comes with** tests, docs and a line in `LOGS.md`.
- **No "Co-Authored-By: Claude" line** in any commit.
