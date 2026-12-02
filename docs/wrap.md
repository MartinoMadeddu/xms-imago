# Wrap

Wrap fits one mesh's topology onto another mesh's shape, as R3DS Wrap does:
a clean base head onto a scan, a game character's head onto a likeness, a
sphere onto anything. It is three operators, one per step:

1. **Wrap Landmarks**: pairs of points, a point of the Base and its place on
   the Scan. Found by shape, set by hand, or found and then corrected, in the
   Viewer with the two meshes side by side.
2. **Align Scan**: the Scan moved, turned and scaled onto the Base by the
   landmarks. The Base stays where it is, at its size.
3. **Wrap**: the Base bent through the landmarks and pulled onto the aligned
   Scan.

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

| Port | What |
|---|---|
| **Base** (in) | The mesh whose topology you want |
| **Scan** (in) | The mesh to fit onto, where it is drawn: a scan, a sculpt, another model |
| **Landmarks** (out) | A points prim, `/landmarks`: a point at each place on the Scan, with `basePoint` (the Base point's number), `baseP` (its position) and `landmark` (the pair's number) |

While none are set, **Find by Shape** finds **Count** pairs (12 by default):
the Base is aligned onto the Scan as a whole for the search only (as below),
points are spread evenly over the part of the Base that lies near the Scan and
faces as it does (not a neck's end over a bust's shoulders), and each is
paired with the nearest place on the Scan. They are found by shape, not by a
face model: on a head they fall on the nose, the ears, the brow, the mouth
and the chin as the two shapes meet, not on named features.

### In the Viewer

Select the Wrap Landmarks node: the Viewer shows the Base where it is and the
Scan to its right, at the Base's size (only drawn so: nothing moves). Each pair
is a numbered dot on the Base and the same number on the Scan, a dotted line
between them: orange found, green set by hand, yellow selected. A dot on the
far side of its mesh is dimmed.

| Do | What happens |
|---|---|
| Click a point on the Base, then its place on the Scan (or the Scan first) | A new pair, numbered after the last. The Base end goes to the Base's nearest point; the Scan end where you clicked. A white ring shows where a click lands; a dotted line follows the pointer once one end is down |
| Drag a numbered dot | It slides over its mesh, and the pair is green |
| Click a dot | Selects its pair, in the Viewer and the list |
| Delete or Backspace | Takes the selected pair away |
| Esc | Drops a pair begun; else, the selection |
| Click empty space | Drops a pair begun, and the selection |

The first change keeps the pairs found in the node, to correct: from then on
the node holds its pairs and finds none. **Find Again** puts back the pairs
found by shape (Undo brings yours back); **Clear** takes every pair away and
turns finding off, to set them all by hand. The **Pairs** list numbers them as
the Viewer does; **×** beside one takes it away.

## Align Scan

| Port | What |
|---|---|
| **Scan** (in) | The scan |
| **Landmarks** (in) | Wrap Landmarks' |
| **Scan** (out) | The Scan moved, turned and scaled so its landmarks lie on their Base points, as closely as they all can (least squares; a similarity found by Horn's quaternion method) |
| **Landmarks** (out) | The landmarks, their places on the Scan moved with it: for Wrap |

**Scale** (on): scaled to the Base's size too; off, only moved and turned.
One landmark moves the Scan; two move, turn and scale it along their line;
three or more set it fully. The panel shows how far the pairs are apart on
average before and after, and the scale.

## Wrap

| Port | What |
|---|---|
| **Base** (in) | The mesh whose topology you want: its points move, everything else stays (polygons, texture coordinates, every other channel) |
| **Scan** (in) | The Scan, aligned onto the Base (Align Scan's) |
| **Landmarks** (in) | Align Scan's: each Base point held at its place on the Scan. Without them, the Base is pulled onto the nearest of the Scan only |
| **Wrapped** (out) | The Base, its points on the Scan |
| **Landmarks** (out) | The landmarks as points on the Scan, each with a line from its Base point |

Without a Scan, the Base goes through as it is.

1. **Warped.** With four landmarks or more, the Base is bent smoothly
   through them (a radial basis function with an affine part), so each
   carries the surface around it.
2. **Fitted.** In passes, each Base point is pulled to the nearest point of
   the Scan and the pull is smoothed over the Base's own surface. The first
   passes are very smooth (**Stiffness**), each later pass less so, and the
   last ones follow the Scan's detail (**Detail**). Points farther than
   **Reach** from the Scan, or facing away from it, are carried by their
   neighbours. Landmarks stay where they are.
3. **Onto the Scan.** Twice, each point is eased towards the middle of its
   neighbours along the surface, so its polygons keep their shape rather
   than fold into the Scan's creases, then put onto the Scan as much as
   **Detail** says, where the Scan faces the same way.

| Parameter | Default | What it does |
|---|---|---|
| Passes | 12 | More follow the Scan more closely, and take longer |
| Stiffness | 0.8 | 1: the Base bends as a whole at first. 0: every point goes its own way from the start |
| Detail | 0.9 | How closely the last passes follow the Scan. 1: onto it |
| Reach | 0 | Base points farther than this from the Scan are not pulled. 0: no limit |
| Move Base onto Scan | off | Wrap as it was before these three operators: the Base moved, turned and scaled onto the Scan first (its own orientation and the four ways its principal axes can meet the Scan's, each at the Scan's size and smaller against its top, refined by closest points both ways), and with no landmarks wired, **Landmarks** found (32). On in graphs saved before |

## The example

**Wrap: a base head onto a scan** (File > Examples > Modelling) loads two
files from `examples/wrap/`:

- `base_head.usdz`: DEGUIDER's Male Head Base mesh (Sketchfab, CC BY 4.0),
  its head prim only, without the eyes: about 94 units tall.
- `head_scan.usdz`: a bust scan with hair, shoulders and colour, made with
  Hitem3D, cut down to 120,000 triangles and a 2048 square colour map: about
  1 unit tall.

It opens with Wrap Landmarks selected, so the Viewer shows the two side by
side with the 12 pairs found. Align Scan scales the scan up about 105 times
onto the base (the pairs 59 units apart on average before, 0.75 after); Wrap
then fits the base onto it, 0.04 units off the scan on average. Finding the
pairs takes about a second, the fit about 0.2 seconds (measured on the build
machine, two cores). Both files are USD stages: the Viewer draws each as its
box until it is opened in the Scene Explorer, or **Show all geometry** is
ticked. The hair is fitted as a surface (the Base has none), so the back of
the head follows the bun.

## Not done yet

- Landmarks are found by shape alone. A face-landmark model run on a front
  render of each mesh (as MetaHuman's Mesh to MetaHuman tracks markers on a
  promoted front frame) is not built.
- Contours (curves along the eyelids, lips and jaw, which MetaHuman tracks)
  are not built: landmarks are points.
- No masks: every Base point is fitted.
- No mirroring of a pair across the Base's middle.
