# Wrap

Wrap fits one mesh's topology onto another mesh's shape: a clean base head
onto a scan, a game character's head onto a likeness, a sphere onto anything.
The Base keeps its polygons and UVs; only its points move.

It takes three operators, one per step:

| Step | Operator | Does |
|---|---|---|
| 1 | **Wrap Landmarks** | Pairs a point on the Base with its place on the Scan: found by shape, set by hand, or both |
| 2 | **Align Scan** | Moves, turns and scales the Scan onto the Base by the landmarks |
| 3 | **Wrap** | Bends the Base through the landmarks and pulls it onto the aligned Scan |

![The three Wrap operators wired, and the base head fitted onto the scan](img/wrap-overview.png)

```
Base ─┬────────────────► Wrap Landmarks ──┐
      │   Scan ─┬──────► (Base, Scan)     │
      │         │                         ▼
      │         └──────► Align Scan (Scan, Landmarks)
      │                   │ Scan   │ Landmarks
      ▼                   ▼        ▼
     Wrap (Base, Scan, Landmarks) ──► the Base on the Scan
```

## Wrap Landmarks

| Port | Is |
|---|---|
| **Base** (in) | The mesh whose topology you want |
| **Scan** (in) | The mesh to fit onto: a scan, a sculpt, another model |
| **Landmarks** (out) | A points prim at `/landmarks`: one point per pair, on the Scan |

With no pairs set, **Find by Shape** finds **Count** pairs (12 by default)
spread over the part of the Base that lies near the Scan. They're found by
shape, not by recognising features, so on a head they fall where the two
shapes meet: nose, ears, brow, mouth, chin.

### Setting pairs in the Viewer

Select Wrap Landmarks: the Viewer shows the Base, and the Scan to its right at
the Base's size. Each pair is a numbered dot on each mesh, joined by a dotted
line: orange if found, green if set by hand, yellow if selected.

![Wrap Landmarks in the Viewer: the base and scan side by side with numbered pairs](img/wrap-landmarks.png)

| To | Do this |
|---|---|
| Add a pair | Click a point on the Base, then its place on the Scan (either order) |
| Move a pair's end | Drag its dot over the mesh |
| Select a pair | Click its dot |
| Remove the selected pair | **Delete** or **Backspace** |
| Cancel | **Esc**, or click empty space |

Your first change keeps the found pairs so you can correct them; from then on
the operator holds its pairs and finds no new ones. **Find Again** brings back
the found pairs; **Clear** removes every pair, to set them all by hand. The
**Pairs** list numbers them as the Viewer does.

## Align Scan

Moves, turns and scales the Scan so its landmarks lie on their Base points as
closely as they all can.

| Port | Is |
|---|---|
| **Scan** (in, out) | The scan, then the scan aligned |
| **Landmarks** (in, out) | The landmarks, then moved with the scan, for Wrap |

With **Scale** off, the Scan is only moved and turned. One pair moves it; two
also turn and scale it along their line; three or more place it fully. The
panel shows the average distance between pairs before and after.

## Wrap

| Port | Is |
|---|---|
| **Base** (in) | The mesh whose topology you want |
| **Scan** (in) | The aligned Scan, from Align Scan |
| **Landmarks** (in) | From Align Scan. Optional: without them the Base is pulled onto the nearest of the Scan only |
| **Wrapped** (out) | The Base, with its points on the Scan |
| **Landmarks** (out) | The landmarks, each with a line from its Base point |

The Base is first bent smoothly through the landmarks, then pulled onto the
Scan in passes, each following its detail more closely, and finally relaxed
so its polygons keep their shape.

| Parameter | Default | Does |
|---|---|---|
| **Passes** | 12 | More follow the Scan more closely, and take longer |
| **Stiffness** | 0.8 | 1: the Base bends as a whole at first. 0: every point moves on its own from the start |
| **Detail** | 0.9 | How closely the last passes follow the Scan. 1: right onto it |
| **Reach** | 0 | Base points farther than this from the Scan aren't pulled. 0: no limit |
| **Move Base onto Scan** | Off | Moves the Base onto the Scan first, finding 32 landmarks itself when none are wired. On in graphs saved before Wrap had three operators |

## The example

**File > Examples > Modelling > Wrap: a base head onto a scan** fits a base
head (about 94 units tall) onto a bust scan with hair and shoulders (about 1
unit tall). It opens with Wrap Landmarks selected. Align Scan scales the scan
up about 105 times, and Wrap fits the head onto it.

Both files are USD stages, drawn as boxes until opened in the Scene Explorer
or **Show all geometry** is ticked.

## Limits

- Landmarks are found by shape alone, not by a face-landmark model.
- Landmarks are points only: no contour curves along eyelids, lips or jaw.
- No masks: every Base point is fitted.
- No mirroring of a pair across the Base's middle.
