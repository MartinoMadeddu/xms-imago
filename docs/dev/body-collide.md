# Body Collide: notes

How Body Collide was built, checked and measured. For using it, see [Body
Collide](../body-collide.md).

## Where it came from

Underneath Body Collide is a ragdoll: a rigid body per bone, joined at the
joints. Graphs saved with the old Calamari node open with that node gone and
its choice of what to draw moved to Body Collide's **Display**.

The example take ships as FBX: `examples/ragdoll/split/into_the_car_.fbx`,
frames 1200 to 9199 of the capture (8,000 frames, 4 minutes 27 at 30 fps); the
car is `examples/ragdoll/car.fbx`, 1,743,007 triangles, 25 MB, written without
normals to stay small. The car has the same triangles in the same order as the
`.xmsmesh` it replaced, so polygons picked on it in Edit Poly are the same
polygons. Graphs saved with the old `.xmsclip` and `.xmsmesh` paths open on
the FBX files.

## The obstacle course, measured

How deep the skin goes into each box, worst frame, in the capture and after the
solve (`cargo test --release solve_the_course -- --ignored --nocapture`): kerb
4.5 cm to 1.6 cm; pole 2.4 to 1.0; wall 10.0 to 3.2, on the first frame of
contact; door 2.0 to 2.0, passed through on purpose; seat 7.7 to 4.7, on the
step up; ledge 3.4 to 0. The solve takes 5 to 9 seconds on 2 cores. The body
mesh has no head, so the head is a capsule to the solver and is not counted
here.

## What it does, in full

**Bodies.** One rigid body per main bone: hips, each joint of the spine and the
neck, head, upper arm, forearm, hand, thigh, calf, foot. Which joint is which
comes from the skeleton's characterization: read from the joint names and the
hierarchy for some twenty conventions (Unreal, MetaHuman, Mixamo, HumanIK,
Biped, Rigify, Unity, VRM, VRoid, Character Creator, Daz, SMPL, Xsens, OptiTrack
and more, listed in [Characterize](../retargeting.md#characterize)), or set by
hand on a Characterize node. Skin on fingers, toes, collar bones, twist and
helper joints goes to the body above. A part that comes out far lighter than the
rest is not a body either.

**Hulls.** Each body gets the convex hull of its piece of skin: 42, 162 or 642
planes, by its size and the Hull detail setting. A body with no skin, such as
the head of a body-only mesh, gets a capsule.

**Following.** Each body is carried along with the capture. With nothing in the
way the result is the capture, exactly. A body that was pushed aside comes back
at the release speed.

**Contact.** A body is pushed out of the collider no faster than the release
speed, and starts being pushed, softly, a margin before it touches. The solver's
changes are then evened out over a few frames each side, so a contact is taken
up over about five frames and nothing flickers.

**Joints.** Each joint may leave the capture by so much swing and twist, by the
part of the body: a spine little, a shoulder a lot. Elbows and knees bend about
one axis, square to the plane the two bones make in the clip, and not past the
straightest pose the clip holds. Wrists and ankles stay within a human range
whatever the capture does: flexion either way, much less from side to side
(wrist 75 and 25 degrees, ankle 50 and 25, from where the skin was bound; where
the capture goes further, the capture is the limit). A hand, a foot or the head
that is pushed keeps its turn: the limb moves, the hand does not spin, a lifted
foot stays level. A wrist or ankle at the end of its range turns the hand or
foot back, not the forearm or calf: when the forearm took that turn, the elbow
went the wrong way round.

**Itself.** Parts of the character are kept out of each other, beyond an allowed
overlap. Neighbours along the skeleton and the parts of the trunk are left
alone.

**No stretching.** The result is rotations on the same skeleton, and a position
for the hips. Every other joint keeps its capture. Bone lengths cannot change.

## The human pass, in full

The solved clip then goes through a human IK pass, arm by arm and leg by leg.
The wrist or ankle stays where the solve put it. Each correction is nothing
while its limit holds, so a frame the solve left alone is left alone here too.

- **Elbows and knees bend about their hinge, the way round the capture bends
  them.** Where the solve bent one sideways or backwards, the shoulder or hip
  first turns the upper bone about its length, up to 50 degrees from the capture
  for an arm, 35 for a leg. Past that, the elbow or knee goes round the line
  from shoulder to wrist (hip to ankle) to where it can bend properly. Of the
  ways that work, the one nearest the solve wins, and the one nearest the last
  frame.
- **Swivel.** An elbow or knee points no further than Swivel from where it
  points in the capture.
- **No further than a joint bends.** 150 degrees for an elbow, 155 for a knee.
- **Forearm and calf twist** stay within 30 and 15 degrees of the capture.
- **Wrists and ankles** stay within their range, and no further than Wrist and
  ankle from the capture.
- **Twist joints** take their share of any change of twist: in line (HumanIK
  roll joints, Daz twist joints) or beside the limb (Unreal and MetaHuman twist
  joints, Character Creator, HumanIK leaf joints), by where they sit along the
  bone.

![Body Collide with its Human limits group, the take seated in the car at frame
3000](../img/body-collide-human-limits.png)

The pass runs on the result when it is shown, in a second or two for 12,000
frames, and is not part of the solve: changing its settings does not solve
again. The group says in how many frames an elbow or knee bent the wrong way and
a wrist or ankle went past its range, before and after.

## Measured

On a take of 12,227 frames at 30 fps (a MetaHuman body, 342 joints, 32,334
vertices) against a car of 1,743,007 triangles, on two cores:

| | |
|---|---|
| Loading the take | 5 s |
| Building the triangle tree | 1 s |
| Solving | 311 s, 39 frames a second |
| In or near contact | 10,503 frames |
| Collisions off | 223 frames in two stretches: getting in and getting out |
| Bodies put back on the capture | 0 |
| Human pass | under 4 s |

In the frames before the character reaches the car, the result is the capture to
the last digit.

What the human limits changed, on the same take. "Earlier" is the solve that
shipped before wrists and ankles had a range in the solver, without the human
pass:

| | Capture | Earlier | This solve | After the human pass |
|---|---|---|---|---|
| Frames with an elbow or knee bent the wrong way | | 28 | 8 | 0 |
| Most a hand turns from where the skin was bound, left and right | 114°, 123° | 177°, 127° | 119°, 119° | 108°, 119° |
| Most a foot turns from where the skin was bound | 55°, 56° | 104°, 84° | 60°, 59° | 60°, 56° |
| Most a forearm turns away from its capture | | 174°, 95° | 142°, 86° | 99°, 85° |

Frames in which a part is more than 1 cm inside the car, every fourth frame
looked at (3,057):

| | Earlier | This solve | After the human pass |
|---|---|---|---|
| Upper arms | 69 | 69 | 97 |
| Forearms | 114 | 109 | 115 |
| Hands | 63 | 42 | 46 |
| Thighs | 79 | 80 | 80 |
| Calves | 163 | 211 | 223 |
| Feet | 130 | 614 | 616 |

Feet sit in the floor more often than before, mostly by 1 to 3 cm (152 of the
614 deeper than 3 cm, against 96 of 130). The earlier solve laid them flat by
turning the ankle up to 104 degrees, which no ankle does. The human pass moves
wrists and ankles by at most 2.4 cm (where an elbow or knee bent past 150
degrees), and puts elbows a little back into the set in about 1 frame in 100.

## A take of your own, from the command line

    XMS_RAGDOLL_CLIP=take.fbx XMS_RAGDOLL_SET=set.fbx cargo test real_take -- --ignored --nocapture
