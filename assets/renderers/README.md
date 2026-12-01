# Your renderer definitions

Imago is built with Arnold's definition (its settings and AOVs). Karma's,
`karma.json`, is kept here but not built in for now: copy it into your
renderers folder to use Karma's settings (husk renders through the Render
Command either way). To change one, or add a renderer, put a JSON file in **your renderers
folder**, not here: files in this folder are not read.

- Your folder: `$XMS_RENDERERS`, else `renderers` in Imago's config folder:
  `~/.config/xms/renderers` (Linux and macOS; `$XDG_CONFIG_HOME/xms/renderers`
  when that is set), `%APPDATA%\xms\renderers` (Windows).
- **Make editable copy**, in the Render Settings panel or File > Settings >
  Renderers, writes a built-in definition there to start from; **Reload**
  reads your folder again; **Revert to built-in** renames yours aside.
- A file of yours replaces the built-in one of its name, or adds a renderer.

The format: `docs/render.md`, "Renderer definitions".
