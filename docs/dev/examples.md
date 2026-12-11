# Examples: for developers

How the examples under **File > Examples** are kept, and the files they use.
Each example says what to look at in a line under the window's header when it
opens.

Examples were called templates, by author, before 0.5.3. Some old ones are kept
out of the menu: still built and tested, to bring back if needed (`shown` in
`src/examples.rs`).

## Kept out of the menu

- Composition: a street (USD)
- Open assets: teapot and car kit (USD)
- Curves and points (USD stages)
- Point instancer: a forest (USD stages)
- Native instances: a hall of tables (USD stages)
- Variant set: cube or sphere (USD stages)
- Purposes: street lamps (USD stages)
- ICE graph: spherify (ICE)
- Cage deform by near points (ICE)
- Shapes (Basics)
- USD import (Basics)
- Edit Poly: tower (Modelling)
- Edit Poly: panels (Modelling)
- Edit Poly: bridge (Modelling)
- Edit Poly: bolt (Modelling)
- USD: heavy model (USD)
- Open assets: carbon frame bike (download) (USD)
- Open assets: elephant with monochord (download) (USD)
- Cameras (USD stages)
- USD: material binding (USD stages)
- FBX import (Animation & Mocap)
- Retarget (Animation & Mocap)
- Mocap split (Animation & Mocap)
- Load FBX: what a file holds (FBX and characters)
- Novasci clip onto the character (FBX and characters)
- Novasci clip: thumbs up (download) (FBX and characters)
- Mocap folder: retarget, skin, collide, write (FBX and characters)


## Example files

In the `examples` folder:

| File | Content |
|---|---|
| `takes/S3_12point5_002.fbx` | A real motion capture take: two characters ("Skeleton 001" and "Skeleton 002"), 136 bones, 728 frames at 120 fps |
| `DeLorean.usdz` | A production-size model: 43 mesh prims, 461,595 triangles, 30 materials, 40 textures. By VTX (https://sketchfab.com/VTX_car), CC BY-NC-SA 4.0: no commercial use. See `examples/CREDITS.md` |
| `shapes.usda` | Three meshes: pyramid, prism, octahedron |
| `table.usda` | A table: a top and four legs, five meshes |
| `stage/street.usda`, `stage/street_base.usda` | A street: the base as a sublayer, references to `table.usda` and `shapes.usda`, a variant set, an override |
| `stage/strands.usda` | BasisCurves of each basis, grass strands, a Points prim with widths |
| `stage/forest.usda` | A PointInstancer of 4,900 copies of two prototypes |
| `stage/tables.usda` | 64 instanceable references to `table.usda` |
| `stage/lamps.usda` | Three lamps with render, proxy and guide purposes |
| `hdri/sky.hdr` | A sky for dome lights, 256 by 128, latlong: blue zenith, warm horizon, a sun 35 degrees up. Made by `hdri/make_sky.py` |
| `mocap/novasci/*.fbx` | Four clips of the Novasci Free Motion Pack on the Mixamo skeleton (66 joints, 30 fps): ComeHere1, HandsOnHead, Celebrate1, GoAwayAngry. CC0. See `examples/mocap/novasci/README.md` |
| `usd/teapot/Teapot.usd` | The USD Working Group's teapot, 2,472 triangles, with its texture. See `examples/usd/teapot/README_source.md` |
| `usd/mini_car_kit/` | The USD Working Group's mini car kit: vehicles assembled from parts with variant sets. See `examples/usd/mini_car_kit/README_source.md` |
| `wrap/base_head.usdz` | A clean base head and neck, 6,422 points, by DEGUIDER, CC BY 4.0. See `examples/CREDITS.md` |
| `wrap/head_scan.usdz` | A bust scan, 120,000 triangles, with hair, shoulders and colour |
| `vdb/sphere.vdb` | A level-set sphere, one float grid: the vdb crate's test data, MIT. See `examples/CREDITS.md` |

The FBX file holds skeletons and animation only, no meshes.

Every example file in the repository is under a licence that allows it to be
passed on; `examples/CREDITS.md` names each one's author and licence.

### Fetched on demand

Some files a template or a saved graph names are not in the repository: too big,
or under a licence that asks for a credit beside the file. When such a graph
opens, a dialog says which files are missing, who made them, under which
licence, how big they are and where they come from, and offers to download them
into the examples folder, to open the page for a download by hand, or Not now
(Esc). The download runs in the background with a progress bar; the loaders see
the new file by its date, so the graph cooks with it at once. A file declined is
not asked about again until another graph is opened.

![The download dialog](../img/examples-download.png)

| File | Source | Licence | Size |
|---|---|---|---|
| `mocap/novasci/*.fbx`, the 17 clips not in the repository | [Novasci Free Motion Pack 1](https://github.com/J-Beardmore/FreeMotionPack1) | CC0 1.0 | 0.3 to 0.6 MB each |
| `usd/carbon_frame_bike/CarbonFrameBike.usdz` | [USD Working Group assets](https://github.com/usd-wg/assets) | CC BY-SA 4.0 | 27 MB |
| `usd/elephant/SoC-ElephantWithMonochord.usdc` and two textures | [USD Working Group assets](https://github.com/usd-wg/assets) | CC BY-SA 4.0 | 2 MB |

The files the download dialog offers are listed in `SOURCES` in
`src/examples.rs`: each one's path under the examples folder, its URL and its
size in bytes, so the dialog can say how much it will fetch.

## The examples as a regression suite

Every template is also a test. `cargo test --release regression` builds each
one, cooks it at its view flag and compares what comes out (primitives, copies,
points, triangles, materials, cameras; for a clip its frames, joints, rate, skin
and where the hips end; which files were missing) with the baseline in
`tests/regression/examples.json`. A number that moves fails the test and names
the template, the field and both values. When the change is intended,
`XMS_REGRESS_UPDATE=1 cargo test --release regression` writes the baseline
again; commit it. The GitHub workflow `.github/workflows/tests.yml` runs the
suite after every build and writes the report (failed tests, the differences,
the slowest cooks, build warnings) in the job summary.

The program looks for the folder in this order: the folder named by the
`XMS_EXAMPLES` environment variable, next to the program, the root of the source
tree when run with `cargo run`, the working folder. If it is not found, the
template still loads and its message says so.

The USD files are generated by the program. To make them again:

    cargo test write_example_files -- --ignored
