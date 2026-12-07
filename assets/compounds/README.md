# Shipped compounds

The compound definitions Imago ships, one `.icd` file each (see
[compounds](../../docs/compounds.md)). The release copies this folder beside the
program as `compounds/`; a build run from the repository finds it here. They
are searched last, after the project's (`$JOB/compounds`), the user's and those
in `XMS_COMPOUNDS`: copy one into a project to change it there.

| Compound | Does |
|---|---|
| Frame Camera (Cameras) | Moves each camera of the Scene along the way it looks until the box around the Target fits its view, centred and focused there; Padding gives room around it. An ICE graph inside (a snippet): open it to see how. Made by `write_frame_camera` in `src/node_graph/compound.rs` |
