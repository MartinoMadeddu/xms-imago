# XMS | Imago: Gather Database (spec)

*A plan, not built yet. The name is still open: Gather Database or Gather Scene (Decisions to take, 2).*

*Written 9 December 2026, against Imago `main` at `49d1048` (0.5.24). For whoever builds it: read this whole page, then `LLM_instructions.md`, `docs/usd.md` ("Sublayer, Reference, Payload"), `src/node_graph/from_above.rs` (how `{variables}` come down the wires) and `src/node_graph/local.rs` (`with_time`, the model for cooking upstream under another value). Put a copy in the repository as `docs/gather-database.md`.*

## The aim

One operator that **asks a pipeline what belongs to a shot, resolves it to files, and brings it all into the scene**:

- the shot's caches (characters, props, cameras, FX), the latest or approved version of each, under tidy locations
- with each item's details (name, type, version, frame range, status) shown in a table and available to the graph
- the same graph working for every shot, by changing `$SHOT`

It's on the lines of Gaffer's **CollectScenes**, which places its input scene under each of a list of root names, setting a context variable per root so upstream nodes can build something different for each. Gather Database adds the part CollectScenes leaves to expressions: **where the list comes from** (the database query) and **which file each entry resolves to** (versions and representations).

## Mockup

A quick mockup of the operator's panel after gathering a shot ([canvas](https://claude.ai/artifact/6xEfdQTXdgKka1QhVq5M9o)): the folder-pattern provider with its looks pattern, the resolving rules, a Refresh waiting to be applied, and the table of items with their versions, looks and status.

## The operator: Gather Database

**Its place:** the **File** category, beside Load USD. Type `GatherDatabase`, shown as **Gather Database**.

**Ports:**

- **`Template`** (optional): a branch cooked once per item, with that item's fields as `{variables}`. This is CollectScenes' input.
- **`Scene`** out: the gathered items only, each at its location. Merge it with the rest of the shot as usual.

It works in two ways, chosen by whether `Template` is wired:

### 1. Load (nothing wired): each item's file, loaded

The common case, caches for a shot:

- **Each item's resolved file is loaded** as Load USD loads one: as a **reference** (default), sublayer or payload, at the item's **location**.
- **Alembic, VDB, FBX** go through the loaders Imago already has (Alembic is read as USD).
- **What's written:** Write USD writes references and payloads to the resolved files, never their contents, as for Load USD. A shot's layer stays a few kilobytes.

### 2. Template (`Template` wired): a branch per item, as CollectScenes

For anything per-item beyond loading a file:

- **The branch wired into `Template` is cooked once per item.** While it cooks, the item's fields are `{variables}` (`{asset}`, `{path}`, `{version}`, `{type}`…), as a Set Variable above it would give.
- **So upstream,** a Load USD with path `{path}`, a Material Binding choosing `{asset}`'s look, or a Set Attribute writing `{version}` builds something different for each.
- **Source root:** the part of that branch's scene taken for each item; default all of it; it can hold variables (`/{asset}`), as Gaffer's `sourceRoot`.
- **Each result is placed at the item's location.**

## Where the list comes from: providers

A **provider** turns a query into **items**: rows of named fields. Every provider gives at least `name` and `path`, and usually `type`, `version` and `frames`. The operator chooses one provider and its query.

| Provider | Query | Fits |
|---|---|---|
| **Folder pattern** | A path pattern with fields: `$JOB/shots/{shot}/cache/{type}/{asset}/v{version}/{asset}.usd`. Imago lists matching files and reads the fields from their names | Any studio with a folder convention; nothing to install. **First.** |
| **Manifest file** | A JSON, CSV or USD file a pipeline writes (a shot breakdown): a list of items with their fields | Pipelines that publish manifests; tests |
| **Production tracking** | Kitsu (open source), Flow Production Tracking (ShotGrid), ftrack: entity, filters, fields mapped to Imago's | Studios tracking shots and versions there; needs credentials |
| **Python** | A function returning a list of dicts, once the Python API exists | A studio's own database or asset system |

**Folder pattern, in more detail:**

- `{name}` in the pattern matches one folder or file name part; `{version}` matches digits and becomes a number.
- `$` variables are put in first (`$JOB`, `$SHOT`), so the pattern follows the shot.
- **`*`** matches anything not kept as a field.
- **Fields read from the path** become the item's fields: in the pattern above, `shot`, `type`, `asset`, `version`.

**Production tracking providers:**

- **Credentials** come from Settings > Pipeline (the server's address) and environment variables (a script key), **never saved in the graph**.
- **Queries run on a thread,** never while the graph cooks. They run on Refresh and when the shot changes.

## Resolving: which file each item is

After the provider, a few rules turn many matches into one file per item:

- **Group by:** the fields that make an item one thing (default `asset`). Matches differing only in `version` or `representation` are the same item.
- **Version:** **Latest** (highest `version`), **Approved** (a status field equals a value, for providers that have one), or **Pinned** (a number per item, in the overrides).
- **Representation:** which of several files an item has (`render`, `proxy`, `usd` against `abc`), by a field or the file's extension, in an order of preference.
- **Location:** where each item goes, a pattern with fields: default `/shot/{type}/{asset}`.
- **Frames:** the item's frame range when the provider has it, else the file's. **Use as Scene Range** sets the timeline to the shot's range, as Load USD does.

## Looks: each item's shaders

An item comes in with its **look**: its materials and their bindings, published by look development apart from the cache.

- **Looks pattern:** a second pattern with the same fields, for example `$JOB/assets/{asset}/look/v{version}/{asset}_look.usd`. Each item's fields fill it, so `hero` finds `hero_look.usd`.
- **Look version:** its own rule, **Latest**, **Approved** (default: lighting usually wants approved looks over the latest caches) or **Pinned** per item.
- **Applied over the item:** the look layer is loaded at the item's location, over its cache, so its materials (under the item, as `/shot/chars/hero/mtl`) and its `material:binding`s on the cache's prims compose with it. The cache stays untouched; the look's paths must match the cache's, which a look published against the asset does.
- **What's written:** a reference to the look file beside the cache's, never its contents.
- **None:** items without a look (cameras, lights, anything the pattern doesn't find) say `none` and load as they are. A missing look is not an error, unlike a missing cache.
- **In the table:** a **Look** column (version and rule, as `v008 · approved`), and Refresh reports newer looks ("1 newer look (boat)").
- **Overrides per row:** pin a look's version, choose another look, or turn the look off.
- **Later:** MaterialX (`.mtlx`) looks, bound by a rule; looks from a tracker's look-dev task.
- **Anything else** per item (a look by `{asset}` from a library, a binding by rule) is Template mode's job: a Material Binding upstream choosing `{asset}`.

In the code: `looks: Option<LookRule>` (`pattern`, `version`) on the node, and `look: Option<Resolved>` on each `Item`.

## The table: what was found, kept with the graph

The Parameters pane shows the **items as a table:** location, name, type, version (and newest available), representation, look, resolved file, status.

**Status:**

- **Found**
- **Newer version available** (when Latest isn't chosen, or a pinned version is older)
- **Missing:** the file isn't there; the item is skipped, and the row is red
- **Off:** turned off by hand

**Overrides per row,** kept in the node:

- turn an item off
- pin its version
- choose another representation
- change its location
- **+ Add item** by hand (a file and a location), for something the database doesn't know about yet

**Kept, so a shot doesn't change by itself:**

- **The resolved list is a snapshot saved in the graph** (`.xms`). Cooking uses the snapshot, never the database: the graph cooks fast, offline, and the same on the farm as here.
- **Refresh** asks the provider again and shows what changed before applying it: "2 newer versions, 1 new item, 1 missing". **Apply** takes it, as a single undo step.
- **Resolve at submit** (off by default): farm jobs refresh first. For studios that want "always latest" renders.
- **Changing `$SHOT`** makes the snapshot stale: the panel says so and Refresh runs.

## Fields as variables

- **In Template mode,** each item's fields are `{variables}` for the branch while it cooks for that item.
- **Downstream,** the operator publishes `{gather}`, the number of items, and `{shot}`, if the query has one. That's useful for Write USD paths and Render Commands.
- **On the prims:** each item's root prim gets its fields as custom data (`xms:gather:version`, `xms:gather:source`), so the Scene Explorer, a renderer and later scripts can see where it came from.

## What the cook needs

- **Cooking upstream under other variable values.** Template mode cooks its branch once per item with that item's fields as `{variables}`. This is a new scope, `with_vars`, like `with_time` in `src/node_graph/local.rs`: while it lives, `from_above` and variable expansion see those values first. The cook key of an operator that reads one of them includes its value, so each item's result is kept apart and reused when only other items change.
- **Load mode** needs no new cook machinery: it's several Load USDs in one, each keyed by its file and time stamp.
- **Items are cooked in parallel** where the cook allows, as Load USD's stages are read.

## In the code

- **`NodeType::GatherDatabase`**, with:
  - `provider` (`Provider::Folder { pattern }`, `Manifest { path }`, `Tracker { kind, query }`, later `Python { function }`)
  - the resolving rules (`group_by`, `version`, `representation`, `location`, `mode`)
  - `overrides`, and `snapshot: Vec<Item>` (`Item`: fields, resolved file, status)
- **`src/core/gather.rs`:** the providers, resolving, and comparing a refresh with the snapshot. Pure functions, tested without the window.
- **The `with_vars` scope** beside `with_time`, and its part in the cook key.
- **The panel:** the provider and its query, the rules, the table with overrides, Refresh and Apply, Use as Scene Range.
- **Settings > Pipeline:** tracker servers, and the names of the environment variables holding their keys.

## Steps

Each step leaves Imago working, with tests (`cargo test --workspace`).

1. **Folder pattern and manifest providers, Load mode, the snapshot and the table:**
   - patterns with fields and variables
   - Latest and Pinned versions, representations, locations
   - looks: the looks pattern and its version rule, the Look column
   - Refresh and Apply with what changed, overrides, Use as Scene Range
   - **an example:** a shot folder shipped with Imago, three caches in two versions, and a camera
2. **Template mode:** the `with_vars` cook scope and its cook key, Source Root, items cooked in parallel.
3. **Farm and command line:** Resolve at submit; `xms --headless … --gather` refreshes and saves (for a pipeline step); `--strict` fails when an item is missing.
4. **Production tracking:** Kitsu first (open source, a plain REST API, so it can be tested against a local server), then Flow Production Tracking and ftrack.
5. **Python provider,** once the Python API exists: `xms.node("/Gather1").items()`, `.refresh()`, and a provider function registered from a startup script.

**Tests:**

- patterns read their fields; Latest picks the highest version
- an override pins it; a missing file is reported and skipped
- a look composes over its cache: the cache's prims get the look's bindings; an item without a look loads as it is
- Refresh against a changed folder reports exactly what changed
- the snapshot round-trips through `.xms`
- Template mode cooks a different result per item, and the cook key keeps them apart
- Write USD writes references, not contents

## Decisions to take

1. **The first database after folders:** Kitsu, Flow Production Tracking (ShotGrid), ftrack, or your own? This decides step 4's order.
2. **The name:** Gather Database, or something shorter (**Gather**, **Shot Gather**, **Collect**)? Gaffer says Collect; Imago's "Gather" matches ICE's Get Data vocabulary.
3. **The snapshot by default** (stable, offline, reproducible), with Refresh by hand, rather than live queries. That's what's proposed.

## Rules to follow

- **The repository's `LLM_instructions.md`.** In particular:
  - Rust: clean and idiomatic, less is better, prefer the standard library
  - **no thin delegating wrappers**
- **Never store credentials** in graphs or logs.
- **Every change comes with** tests, docs (`docs/gather-database.md`, `docs/usd.md`) and a line in `LOGS.md`.
- **No "Co-Authored-By: Claude" line** in any commit.
