# Wrap

Wrap fits one mesh's topology onto another mesh's shape, as R3DS Wrap does:
a clean base head onto a scan, a game character's head onto a likeness, a
sphere onto anything. In Wrap you click pairs of landmarks on both meshes
before it fits. Imago finds them: it aligns the two meshes, spreads landmarks
over the base and pairs each one with the scan. You only move the ones it got
wrong, with the Viewer's handle.

![Wrap: a base head fitted onto a bust scan, its 32 landmarks
(orange)](xms_wrap.png)

## Inputs and outputs

| Port | What |
|---|---|
| **Base** (in) | The mesh whose topology you want: its points move, everything else stays (polygons, texture coordinates, every other channel) |
| **Scan** (in) | The mesh to fit onto, in the world where it is drawn. Any mesh: a scan, a sculpt, another model |
| **Wrapped** (out) | The Base, its points on the Scan |
| **Landmarks** (out) | The landmarks as points on the Scan, each with a line from where its Base point was once aligned |

Without a Scan, the Base goes through as it is.

## How it fits

1. **Aligned.** The Base is moved, turned and scaled onto the Scan, or onto
   the part of it the Base is: a head onto a bust with its shoulders and hair.
   Tried: the Base's own orientation, and each of the four ways its principal
   axes can meet the Scan's; each at the Scan's size, and at smaller sizes set
   against the top of the Scan. Each is refined by closest points both ways
   (Base to Scan, and the Scan around the Base to the Base), the worst fifth
   of the pairs left out, and scored for its size. The Base's own orientation
   is kept when it fits nearly as well as the best.
2. **Landmarks.** The number set in **Landmarks** are spread evenly over the
   Base, each paired with the nearest point of the Scan.
3. **Warped.** The Base is bent smoothly through every landmark, so a moved
   landmark carries the surface around it.
4. **Fitted.** In passes, each Base point is pulled to the nearest point of
   the Scan and the pull is smoothed over the Base's own surface. The first
   passes are very smooth (**Stiffness**), each later pass less so, and the
   last ones follow the Scan's detail (**Detail**). Points farther than
   **Reach** from the Scan, or facing away from it, are carried by their
   neighbours (they take their neighbours' pull rather than holding them
   back). Landmarks stay where they are.
5. **Onto the Scan.** Twice, each point is eased towards the middle of its
   neighbours along the surface, so its polygons keep their shape rather
   than fold into the Scan's creases, then put onto the Scan as much as
   **Detail** says, where the Scan faces the same way.

| Parameter | Default | What it does |
|---|---|---|
| Landmarks | 32 | How many are found |
| Passes | 12 | More follow the Scan more closely, and take longer |
| Stiffness | 0.8 | 1: the Base bends as a whole at first. 0: every point goes its own way from the start |
| Detail | 0.9 | How closely the last passes follow the Scan. 1: onto it |
| Reach | 0 | Base points farther than this from the Scan are not pulled. 0: no limit |

## Moving a landmark

Select the Wrap node. Its landmarks are drawn over the picture: orange where
they were found, green where they were moved, yellow and bigger for the one on
the handle. Pick one in the **Landmarks** list of its Parameters: the handle
goes onto it. With the Move tool (W), drag it, and the fit follows.

A moved landmark is where its Base point goes, whatever is nearest. **Reset**
beside it puts it back where it was found, and **Reset n moved** puts back
every moved landmark. Moved landmarks are kept by Base point, so changing how
many are found keeps them.

## Speed

The fit runs when the node cooks, and is kept for the last few inputs and
settings: selecting a landmark does not fit again. The example (a head of
6,422 points onto a scan of 120,000 triangles, 12 passes) fits in about 0.9
seconds on two cores.

## The example

**Wrap: a base head onto a scan** (File > Examples > Modelling) loads two
files from `examples/wrap/`:

- `base_head.usdz`: DEGUIDER's Male Head Base mesh (Sketchfab, CC BY 4.0),
  its head prim only, without the eyes.
- `head_scan.usdz`: a bust scan with hair, shoulders and colour, made with
  Hitem3D, cut down to 120,000 triangles and a 2048 square colour map.

Both are USD stages: the Viewer draws each as its box until it is opened in
the Scene Explorer, or **Show all geometry** is ticked. The hair is fitted as
a surface (the Base has none), so the back of the head follows the bun.

## Not done

- Landmarks are found by shape alone. A face-landmark model run on renders of
  both meshes (eyes, nose, mouth corners), for faces, is not built.
- A landmark is added by its Base point number only (an entry in `moved`);
  picking a Base point in the Viewer to add one is not built.
- No masks: every Base point is fitted.
