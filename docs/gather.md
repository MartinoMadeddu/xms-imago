# Gather Assets

**Gather Assets** brings in what belongs to a shot. That means its caches,
its camera, and the assets it uses. One operator replaces a Load USD per
file. It asks a source what files there are and groups them into items. Each
item is loaded as Load USD would load it, usually referenced at a location
made from its fields. Each item takes its latest version unless you keep an
older one.

The scene comes from a snapshot saved in the graph, not from the folder.
Files that appear on disk change nothing until you press **Refresh** and
then **Apply**. A graph opened next week gives the same scene, and a farm
renders what you saw.

## Gather a shot

1. Add a **Gather Assets** (Add menu, **File**).
2. Set its **Pattern** to the shot's cache folder, with a `{field}` for
   each part that changes:

   ```
   $JOB/shots/$SHOT/cache/{type}/{asset}/v{version}/{asset}.usd
   ```

3. Press **Refresh**. The items are listed. Each is referenced at
   `/shot/{type}/{asset}` with its fields filled in, such as
   `/shot/chars/hero`.

The **Gather Assets: a shot** example (**USD**) does this on a small shot
folder. It holds a hero and a boat in two versions, a rock and a camera.

## Sources

**Folder pattern**: the files that match a path with fields.

- `{name}` matches any part of a file or folder name, and reads it as that
  field.
- A field used twice must match the same value both times. In
  `{asset}/v{version}/{asset}.usd`, the file must be named after its
  folder.
- `{version}` matches digits only. It gives the item's versions.
- `*` matches anything and reads nothing.
- `$` variables are put in first (`$JOB`, `$SHOT`). So are `{names}` that a
  Set Variable above publishes. A field must not share its name with one of
  those, or it is filled in rather than read.

**Manifest**: a JSON or CSV file that lists the items, as a pipeline's
database can export them.

- JSON is a list of objects, or `{"items": [...]}`.
- CSV has a header row.
- Each item needs a `path`. A relative path starts from the manifest's
  folder.
- Every other field becomes one of the item's fields, `version` included.

```json
{"items": [
  {"asset": "hero", "type": "chars", "version": 3, "path": "hero/v003/hero.usd"},
  {"asset": "shotcam", "type": "cameras", "path": "/jobs/abc/sh010/cam.usd"}
]}
```

## Rules

- **Group By**: the fields that make one item, separated by commas
  (`asset` by default). Files that share these fields are versions of one
  item.
- **Location**: where each item goes, with its fields filled in. You can
  also use `{name}`, `{version}` and `{path}`. Characters a prim name cannot
  hold become `_`. A field the item does not have becomes `unknown`.
- **Mode**: Reference (the default), Payload or Sublayer, as in Load USD.
  - **Reference**: each file's default prim at its location. Write USD then
    writes a `references` arc to the file.
  - **Payload**: the same, written as a payload.
  - **Sublayer**: each whole file at its own paths, and the location is not
    used.

What comes into the operator's input is merged under what it gathers.

## Refresh and Apply

**Refresh** asks the source again. The first time for a query, the result is
kept at once. After that, the panel says what would change, for example
*1 newer version (hero), 1 new item (rock), 1 gone (boat)*. **Apply** keeps
it and **Discard** drops it. Until you apply, the scene stays as it was.

A snapshot is kept for each query, that is, each pattern with its variables
put in. Set `$SHOT` (or a Set Variable's `{shot}`) to another shot and the
panel says *Not gathered for this query*. Press Refresh to gather that shot.
Going back to the first shot finds its snapshot again.

## Items

The Items list shows one row per item:

- **On or off**: an item turned off is left out.
- **Version**: **Latest**, or a version you keep. When the kept version is
  older than the newest found, the item shows **Newer**.
- **Location**: change it to move one item. Clear it to go back to the
  rule's location.
- **Status**: Found, Newer, Missing or Off. A Missing item's file is gone.
  It is left out, and the reason is printed in the terminal.

What you change is kept by the item's key, so it still applies after a
refresh.

**+ Add Item** adds a file the source does not list, at a location of its
own, such as a camera from elsewhere or a fix.

**Use as Scene Range** sets the scene's frames to those of the loaded files,
taken together.

## Coming

- Looks and representations: an item's look file layered over its cache,
  and proxy or render versions.
- Template mode: one branch of operators cooked for each item.
- A Python source, to read a studio's own database, such as ShotGrid or
  ftrack.
