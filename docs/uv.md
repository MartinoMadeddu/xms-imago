# UV

Three operators (Add menu, **UV**) make and lay out UVs, and the **UV Editor**
pane shows them. UVs are stored per polygon corner.

| Operator | Does |
|---|---|
| **UV Unwrap** | Makes UVs for the mesh coming in |
| **UV Transform** | Moves, turns and scales the whole layout |
| **UV Edit** | Moves, turns, scales or flips single islands |

![The sea mine unwrapped: UV Unwrap's Parameters and the UV Editor](img/uv-overview.png)

## UV Unwrap

| Method | Does |
|---|---|
| **Conformal** | Cuts the mesh into charts where neighbouring faces meet at more than **Chart angle**, flattens each with as little distortion as it can, and packs them into the unit square, **Margin** apart |
| **Box** | Projects each face along the axis its normal is closest to |
| **Planar** | Projects everything along one axis (**Along**: X, Y or Z) |

A smaller **Chart angle** gives more charts with less distortion.

### UDIM tiles

**UDIM tiles** spreads the mesh over that many tiles, numbered from 1001, ten
to a row. One tile keeps everything in the unit square.

What is spread is the mesh's separate pieces (elements), never split between
tiles:

1. Pieces that sit close together are grouped, until there is one group per
   tile.
2. The groups take the tiles by surface area: the largest on 1001, the
   smallest on the last tile.
3. Each tile is packed on its own, so each is filled.

So a palm and its fingers modelled as separate pieces land on one tile, and
small loose parts end up on the last tiles. A mesh in one piece stays on 1001.

![Nine pieces over three tiles: the body on 1001, a hand on each of the others](img/uv-udim.png)

## UV Edit

With a UV Edit selected, click an island in the UV Editor to select it and drag
to move it. Each edit is kept in the operator's list, where you can type its
translate, rotate and scale, or flip it in U or V.

![Two islands moved in the UV Editor so none overlap, the last one still selected](img/uv-edit.png)

## UV Editor

The UV Editor pane (**Window > UV Editor**) draws the selected operator's UVs,
with seams marked. Its header gives the number of islands, triangles and
tiles, and how much of them is used. Each tile in use is labelled with its
UDIM number.

| To | Do this |
|---|---|
| Zoom | Scroll |
| Pan | Middle-drag |
| See every tile in use | **Fit**, or **F** |
| See UVs far outside the tiles | **Fit all** |
| Select an island | Click it, with a UV Edit selected |
| Move an island | Drag it, with a UV Edit selected |

**Heavy layouts.** The editor redraws only when the view, the layout or an
option changes, so it handles layouts of any size. **Borders only** draws each
island's outline without its inner edges; it turns on by itself past 300,000
edges. Past 100,000 edges, the header shows the edge count and redraw time.

UDIM textures are shown in the Viewer: see
[Materials](materials.md#materials-in-the-viewer).

## Limits

- UVs don't pass through Edit Poly: unwrap after it. Transform and Merge keep
  them.
- Not yet: editing single UV points and edges, sewing and cutting seams by
  hand, a checker texture in the Viewer.
- Packing is in rows, not tight. Charts with strong curvature stretch.
- Texel density is even within a tile, not between tiles.
- UVs aren't read from or written to FBX. USD UVs are read.
