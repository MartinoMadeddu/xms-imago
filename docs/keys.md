# Keys, timeline and Curve Editor

Any number in an operator's parameters can be keyed: a Transform's translate,
a sphere's radius, a camera's focal length. The operator then cooks at each
frame with the value its curve gives there, so moving the playhead moves the
scene.

![The bouncing ball example: the ball in the Viewer, its curves in the Curve Editor and its keys on the timeline](img/keys-overview.png)

## Setting keys

| To | Do this |
|---|---|
| Key every number of the selected operator | Tap **S** (not in a text field), or **Key all** in the Keys group, or right-click the timeline |
| Key one number | Click its diamond in the **Keys** group, at the bottom of Parameters |
| Change a keyed number | Change it in Parameters, or drag a handle in the Viewer: it's keyed at the playhead |
| Remove a key | Click its filled diamond, or **Delete keys here** in the Keys group or the timeline's right-click menu |

In the Keys group, a diamond is filled red on a key, hollow red when the number
is keyed on other frames, and grey when it isn't keyed. A keyed number's name is
red.

Changing a number that isn't keyed changes it on every frame. Changing a keyed
number keys it at the playhead, so a change is never lost when the playhead
moves.

Lists of rows (Edit Poly's operations, Material Binding's rows), switches and
text can't be keyed. Set Attribute keys each row on the row itself (see [Set
Attribute](primitives.md#set-attribute)).

A number can also follow another number: see
[References](compounds.md#references).

## The timeline

![The timeline: transport, frame, speed, the track with keys, the range slider](img/keys-timeline.png)

| Part | Does |
|---|---|
| **Transport** | First frame, previous key, previous frame, play, next frame, next key, last frame; **Loop** |
| **Frame** | The playhead's frame, typed or dragged, and its timecode |
| **Frames**, **Timecode** | Shows the ruler in frames or timecode |
| **Speed** | **Real time** (default), a fixed 6 to 60 fps, or **Every frame** |
| **Track** | Click or drag to move the playhead. The selected operator's keys are red ticks: drag one to move its keys |
| **Range slider** | Drag a handle to set view in or out, the middle to move both. Double-click it, or press ↔, for the whole range |

| Key | Does |
|---|---|
| **Space** | Play and stop |
| **←**, **→** | Previous and next frame |
| **Home**, **End** | View in, view out |

View in and out are what plays, loops and is written by Export Movie.

**The scene's range** (its first and last frame and frame rate) is set in the
fields at the ends of the range slider and saved with the graph. A new graph
is 1 to 120 at 24 fps. When the selected operator gives a clip, the timeline
shows the clip's range, rate and timecode instead.

**Time ranges.** Every operator has a time range: its clip's frames, the frames
its keys span, and the ranges coming into it. Select an operator to see its
range on the timeline, over the scene's.

## The Curve Editor

Open it from **Window > Curve Editor**. In the default layout it's a tab behind
the Node Graph.

![The Curve Editor with the curves of the bouncing ball](img/keys-curve-editor.png)

Frames run across, values up. The list on the left has the selected operator's
keyed numbers in their colours (X red, Y green, Z blue): click one to see only
its curve, **Ctrl**+click to add another, click again to see them all.

| To | Do this |
|---|---|
| Select keys | Click, or drag a box. **Shift** toggles, **Ctrl** removes |
| Move keys | Drag a selected key. **Shift** keeps to one direction. With **Snap** on, frames are whole |
| Type a frame or value | The **Frame** and **Value** fields in the toolbar |
| Shape a tangent | Drag a selected key's handle: its tangent becomes Fixed |
| Insert a key | Double-click a curve, or press **I** over it |
| Delete keys | **Delete** or **Backspace** |
| Copy and paste | **Ctrl+C**, **Ctrl+V**: pasted at the playhead, keeping their spacing |
| Frame | **A** for every curve, **F** for the selected keys |
| Pan, zoom | Middle-drag; the wheel (**Shift** for frames only, **Ctrl** for values only) |
| Move the playhead | Click or drag in the ruler along the top |

### Tangents

Set for the selected keys with the toolbar's buttons:

| Type | The curve at the key |
|---|---|
| **Auto** | Smooth, never overshooting: flat at a peak, a trough or an end. New keys are Auto |
| **Spline** | Smooth through its neighbours; may overshoot |
| **Clamped** | Spline, but flat where a neighbour has the same value |
| **Plateau** | Spline, flat at peaks, troughs and ends, never overshooting |
| **Linear** | Straight to the next key |
| **Flat** | Level |
| **Stepped** | Holds the value until the next key |
| **Fixed** | As dragged |

**Break** lets a key's two handles move apart; **Unify** puts them back on one
slope. **Weighted** makes a handle's length count.

### Infinity

**Before** and **After** set what a curve does past its first and last key:

| Infinity | Does |
|---|---|
| **Constant** | Holds the end key's value |
| **Linear** | Carries on along the end tangent |
| **Cycle** | Repeats the keys |
| **Cycle with Offset** | Repeats, shifted each time by the difference between last and first key: a walk keeps walking |
| **Oscillate** | Forwards, then backwards |

## Local Animation

A **Local Animation** sits after an operator and keys that operator's
parameters on frames of its own: local frame 0 falls on its **Start**, and it
lasts until its **End**. The operator itself isn't changed, so one operator can
feed several Local Animations, each with its own timing.

When a Local Animation is selected, the timeline shows its range and keys, and
the Curve Editor shows its curves on local frames.

![The Local Animation example: Rise selected, its keys on local frames](img/keys-local-animation.png)

## Merge Animation

**Merge Animation** merges its inputs as Merge does, each first moved or
stretched in time:

| Align | Each input |
|---|---|
| **Frame to frame** | Stays where it is |
| **First frame** | Starts where input A starts |
| **Last frame** | Ends where input A ends |
| **Middle** | Is centred where input A is |
| **Stretch to the longest** | Is stretched over the longest input's range |
| **Shrink to the shortest** | Is squeezed into the shortest input's range |

When input A is a clip, Merge Animation puts out that clip alone, moved as its
input is. **Match rate** resamples it to the scene's rate first.

## Examples

In **File > Examples > Animation**:

- **Keys: a bouncing ball.** Translate Y cycles with linear keys on the floor
  and a flat key at the top, translate X cycles with offset so the ball keeps
  moving, and scale Y squashes on contact.
- **Local Animation and Merge Animation.** Rise keys a cube on frames 1 to 24,
  Roll a ball on 49 to 60. LinedUp, a Merge Animation set to **First frame**,
  plays both from frame 1.

Keys and the scene's range are saved with the graph, copied with their
operators, and every change is an undo step.

## Limits

- Not yet: scaling keys about a point, an Euler filter, buffer curves, a
  normalised view.
- Keys on an operator after a clip (a Transform after Load FBX) move the whole
  clip by the value at the playhead, not frame by frame.
- Numbers not keyed yet don't appear in the Curve Editor's list: key them
  from Parameters first.
- No keys inside ICE or MaterialX graphs.
- Merge Animation puts out one clip, input A's.
- A Local Animation over another Local Animation or a Merge Animation passes
  through what comes in.
- Local Animation ranges aren't written to USD.
