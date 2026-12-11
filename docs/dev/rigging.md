# Rigging: notes

How the rig is built, and what was measured and tested. For using it, see
[Rigging](../rigging.md) and [Rigging machines and
creatures](../rigging-machines.md).

The guides follow the idea of autorig systems built from guides and
components, as scene-graph operators.

## Autofit

On by default. The mesh on the first input is measured, standing on the floor,
Y up, facing +Z, its left at +X, in an A or a T pose. It is cut into horizontal
slices, each falling apart into pieces where there are gaps across X:

- the **crotch** is the lowest slice whose middle piece spans X = 0;
- each **leg**'s centre line runs through its piece in each slice below the
  crotch, the foot's toe and heel are its front and back on the floor;
- each **arm** is a piece of its own about mid torso, followed slice by slice up
  to where it joins the torso (the **armpit**) and down to the fingertips; in a
  T pose, where the torso suddenly widens;
- the **neck** is where the torso narrows above the shoulders; a mesh that ends
  there has no head, and the head is placed above it;
- the arm's points binned by their distance from the shoulder give its centre
  line; the hand's points give the hand's frame (along the hand, the back of
  the hand, across).

Joints are placed on those in the proportions of a reference body (the example
character's), and the fingers from that reference hand, relaxed, in the
measured hand's frame. Without a mesh, or with Autofit off, the locators go
where the reference body has them.

What was measured: on the example character, built for Unreal, the 80 joints
land a mean 0.9 cm and at most 3.6 cm (spine_04) from the character's own joints
of the same names, every bone's X axis within 18 degrees of the character's (a
test checks it). The proportions came from that same body, so this says the
fit finds what it was made from; it has not been tried on other bodies, on a T
pose, or on a mesh with a head. Fingers are where the reference hand has them,
not found on the mesh: on a hand posed differently they need moving.

## Joints and their canonical frame

Joints are made where their locators are: spine joints spread along the curve
through hips, mid and chest, neck joints from the neck to the head, twist joints
along their bone. Each joint aims at the next; its pole axis turns toward the
pole (the elbow's back, the knee's front, the back of the hand, forward for the
spine and neck).

Every joint keeps a **canonical frame**, whatever the target: X to its main
child, Y toward the pole, Z = X×Y. A hinge bends about Z, the child moving away
from the pole. Limits and the range of motion are written in it, so they hold
on every target. The right side is the left's mirror image: the same fraction of
its limits bends both sides alike.

## Targets

**Custom** axes put one rule on every joint: the axis along the bone, the axis
toward the pole, and whether the right side is mirrored. The Unreal names and
axes were checked against the example character, joint for joint; the HumanIK
and Maya names follow those packages' conventions and have not been loaded into
them. Unreal's hand is aimed at the middle finger's knuckle here, where the
MetaHuman's lines up with the forearm.

The rotation order is kept with each joint and used by Range of Motion. Write
FBX does not write it yet.

The skeleton says which joint is which part of a human, so Characterize,
Retarget, Reach and Body Collide take it as they take any.

## Weights, in full

Weights are made in steps, each its own operator.

**Hard Bind.** Each deforming joint's bone is a segment, from the joint to the
point it aims at. A point whose nearest bone is close to it (within 1.6 times
that bone's nearest distance to the mesh) seeds that bone's region; the regions
then grow across the surface from their seeds, each point going to the region
that reaches it first. Growing along the surface, not through space, keeps a
hand resting on a thigh off the thigh, and fingers off each other. A bone with
twist joints is shared between them along its length: each twist joint takes the
stretch around where it is, the bone's own joint the stretch at its end, so
that when the bone twists the skin twists more toward its end (see Range of
Motion). That is this rig's convention, and not how Unreal's own MetaHumans are
weighted.

**Envelope.** Per joint, where its region meets the one before it (the bone that
ends where it starts, or its parent) is a plane across its bone at the joint.
**Slide** moves it along the bone, **Tilt** and **Tilt across** turn it about
the joint's pole axis and third axis, **Grow** takes points from the
neighbouring regions along the surface (or gives them back). The weights stay 0
or 1.

**Range of Motion.** First every joint alone, both sides at once, about each
axis it can turn about: to the most it bends one way, back, the other way, back.
Then poses: arms up, out, forward, back, a hug, hands to shoulders, arms turned
in and out, wrists, a fist, the hand open, bending forward and back, leaning,
twisting, looking around, a squat, sitting, lunges, a knee up, legs apart and
crossed, on tiptoe. Every angle is a fraction of the joint's limits, so the
poses follow the limits when they change. With the defaults (8 frames from key
to key) a whole human is 2,097 frames; the example sets the scene's range to
them. When a bone with twist joints twists, each twist joint turns back by the
part of the twist that does not reach it, so the skin turns more toward the
bone's end. Its Parameters list each part and its frames.

**Delta Mush.** The weighted geometry skinned to the clip at the playhead,
smoothed, and its detail put back in the smoothed surface's frames
(Mancewicz et al., 2014): a hard skin's seams smoothed out, the shape kept.
**Smoothing** passes (20) and **Step** (0.5).

**Bake Weights.** The hard skin moved through the clip (at **Frames used**
frames, spread over it) and delta-mushed is the target. For each point, the
joints of the regions within a few edges of it are the candidates (at most six);
the blend of them that follows the target best over all those frames, every
weight at least zero and summing to one, is solved exactly (every subset of the
candidates tried), and the four heaviest kept. Its Parameters say how far the
baked skin is from the mushed one, and how far the hard skin was.

What was measured on the example, on a 2-core cloud machine: hard bind of
32,334 points to 77 joints, 54 ms; the range of motion, 10 ms; the bake over 120
frames, 1.6 s. The baked skin is a mean 0.04 mm from the mushed skin over those
frames, at most 3.7 cm (in the spine_01 region, where the thighs swing); the
hard skin was a mean 0.15 mm and at most 21 cm from it. 15,072 points end up
blended (a second joint over 5%). The squat in the picture above was looked at; the weights have not
been taken into another package.

## Machines, checked

What was checked: a test drives a car of two steering wheels, two meshing gears
and a tread: both wheels' tops go forward while driving, both wheels steer the
same way, the second gear turns exactly the other way, and every tread link
stays on its loop, checked every seventh frame, as the hull carries it. Rigid Bind and Rigid
Skin are tested on two pieces (one by a row, one by its nearest bone) moved
whole by their placement, their meshes shared; Rig Proxy gives one shape per
deforming joint, bound to it. Every example's operators were cooked and the
viewed ones looked at in the Viewer, the pictures above. The machines' motions
are what their joints allow, not driven: a gear's ratio and a tread's run are
the range of motion's, and a control rig would drive them the same way.
