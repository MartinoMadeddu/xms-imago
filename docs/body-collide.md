# Body Collide

A captured performance doesn't know about the set. The actor sat on a box, the
character sits in a car, and the hips are in the cushion, the feet under the
floor and a forearm through a thigh. **Body Collide** (Add menu, **Mocap**)
keeps the character out of a collider mesh and out of itself, changing the
capture as little as it can.

![Body Collide on the take in the car: the hulls it collides, the set see-through](img/body-collide-car.png)

## Quick start

1. Load the take with **Load FBX**, and the set with another Load FBX wired
   from its **Geometry** output (or Load USD, or any mesh). They must already
   line up: Body Collide moves the character, not the set.
2. Wire the take into Body Collide's first input and the set into its second.
3. Check the **Inputs** group: it says which skeleton convention was read and
   how many of its 20 parts were found. If parts are missing, put a
   [Characterize](retargeting.md#characterize) before it.
4. Press **Solve**. A bar shows progress; **Stop** stops it.
5. Scrub the result, and wire it on to Write FBX.

Body Collide solves nothing on its own: until Solve has run for exactly this
clip, collider and settings, the clip passes through unchanged, and the panel
says "not solved". Write FBX solves any unsolved Body Collide upstream before
writing.

**Display** chooses what the Viewer draws: the **Skin**, the skin cut into
rigid **Pieces**, or the convex **Hulls** the solver collides. Only the drawing
changes.

## What it does

Underneath it is a ragdoll: a rigid body per main bone, joined at the joints.

| | |
|---|---|
| **Bodies** | Hips, spine and neck joints, head, upper arm, forearm, hand, thigh, calf, foot. Fingers, toes, twist and helper joints go with the body above |
| **Hulls** | Each body's piece of skin as a convex hull. A body with no skin gets a capsule |
| **Following** | Each body follows the capture. With nothing in the way, the result is the capture exactly |
| **Contact** | Bodies are pushed out of the collider gently, starting a margin before they touch, and changes are eased over a few frames so nothing flickers |
| **Joints** | Each joint may leave the capture by a little (a spine) or a lot (a shoulder). Elbows and knees bend about one axis; wrists and ankles stay in a human range. A pushed hand or foot keeps its turn |
| **Itself** | Parts are kept out of each other, beyond an allowed overlap |
| **No stretching** | The result is rotations on the same skeleton, plus the hips' position. Bones keep their length |

### Human limits

After the solve, a pass keeps elbows and knees bending the way the capture
bends them, within 150° and 155°, and wrists and ankles within their range,
while hands and feet stay where the solve put them. Twist joints take their
share. It runs when the result is shown, in a second or two, so changing its
settings doesn't solve again. The group says how many frames it fixed.

![Body Collide's Human limits group, the take seated in the car](img/body-collide-human-limits.png)

### When it can't be resolved

| Case | What happens |
|---|---|
| **The capture walks through the set** | Seen ahead of time: collisions fade out before, the character follows the capture through, and they fade back in after. The Solve group lists these stretches |
| **Sunk deep** | The trunk is lifted at most **Max lift**: a body sunk a little in a seat is lifted onto it; one sunk deep isn't thrown across the car |
| **A limb held too far** | Past **Limb release**, it lets go, returns to the capture, and takes hold again when clear |

There's no gravity or momentum: each frame starts from the capture, so nothing
builds up.

## Settings

| Group | Setting | Default | Does |
|---|---|---|---|
| Display | **Show** | Skin | Skin, Pieces or Hulls |
| Contact | **Margin** | 1.2 cm | How far from a surface pushing starts |
| | **Friction** | 0.5 | How much a body pressed into a surface resists sliding |
| | **Release speed** | 60 cm/s | How fast a body is pushed out, and comes back |
| | **Self collision** | On | Keeps the character out of itself |
| | **Self overlap** | 3 cm | Overlap allowed between its own hulls |
| | **Hull detail** | Medium | Spacing of points on the hulls: 3.5, 2.5 or 1.8 cm |
| Capture | **Stiffness** | 1 | How firmly bodies hold to the capture |
| | **Limb release** | 45 cm | A limb further than this from its capture lets go |
| | **Smoothing** | 2 frames | Each side. 0 turns it off |
| Trunk | **Max lift** | 12 cm | How far the trunk is moved out at most |
| | **Rest depth** | 0 cm | How far a seat gives under a sitter |
| Pass through | **Fade out**, **Fade in** | 6, 10 frames | Around a stretch the trunk passes through the set |
| Human limits | **On** | On | The human pass on the result |
| | **Swivel** | 90° | How far an elbow or knee may point from the capture's |
| | **Wrist and ankle** | 45° | How far a hand or foot may turn from the capture's |

## Examples

In **File > Examples > Animation**:

- **Body Collide: into the car.** An actor walks through a car and sits in it:
  8,000 frames against a car of 1.7 million triangles. It opens already solved.
- **Body Collide: obstacle course.** 20 seconds of the same take on boxes made
  in the graph, each a case the solver handles. Bypass Body Collide to see the
  capture go through them. Move a box and Solve again.

| Box | What it shows |
|---|---|
| **kerb** | Standing on a kerb the capture didn't have: knees bend, feet stay flat on top |
| **pole** | The arm is carried round a thin pole |
| **wall** | The arm folds in, clear of the wall and the body |
| **door** | No way round: collisions fade out and he passes as captured |
| **seat** | A block higher than the capture's seat: stood on, then sat on |
| **ledge** | The seated leg comes to rest on top |

![Capture and Body Collide, box by box](img/body-collide-course.png)

## Long takes

A take is solved 128 frames at a time, so memory doesn't grow with its length.
The result is kept in the cache folder (`~/.cache/xms/ragdoll` on Linux,
`Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows; `XMS_CACHE_DIR` moves
it), named by the clip, collider and settings, so a solve is found again next
session. **Forget** removes it. A 12,000-frame take solves at about 40 frames
a second on two cores.

## Limits

- The character must be a human. If its hips and limbs can't be found from
  the names, set them with Characterize.
- Ranges count from where the skin was bound: a skin bound with bent wrists
  shifts the wrist range.
- The human pass doesn't look at the collider: an elbow it moves can go back
  into the set.
- Hulls are convex and made in the bind pose: a hull bridges the hollow of a
  hand, and fingers collide as part of an open hand.
- A part of the set thinner than the hull detail can slip between hull points.
- The floor collides only if it's in the collider mesh.
- No foot planting.

How it was built and measured is in [Body Collide: notes](dev/body-collide.md).
