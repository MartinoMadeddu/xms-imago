# Rigging

Imago builds a deform rig from **guides**: locators placed on the mesh
(fitted automatically, then moved by you), joints built from them, named and
oriented for a target, and skin weights made in steps, from a hard bind to
smooth weights. Change a guide and everything after it rebuilds.

![Guides fitted to the example character, the hard bind's regions, a joint's baked weights, and a squat from the range of motion](img/rigging-human.png)

## A human, step by step

**File > Examples > Rigging > Rig: full human** rigs the example character's
mesh:

```
Character (Load FBX) ─ Geometry ─┬─ Full Human (8 guides) ─ Skeleton (Build Skeleton)
                                 │                                 │
                                 └─ HardBind ◄─────────────────────┤
                                       │            RangeOfMotion ◄┤
                                       ├─ DeltaMush ◄──────────────┤
                                       └─ BakeWeights ◄────────────┘
                                             └─ Skin (geometry, skeleton, range of motion)
```

1. **Guides.** Spine, Neck, Arm, Hand and Leg Guides fit their locators to the
   mesh. **Full Human** is the eight of them packed in a
   [compound](compounds.md): go inside to see them.
2. **Build Skeleton** makes the joints from the guides, for a target (Unreal,
   HumanIK or Maya naming and axes).
3. **Hard Bind** gives each point to one joint.
4. **Range of Motion** makes a clip of every joint moving through its limits.
5. **Delta Mush** smooths the hard skin over that motion.
6. **Bake Weights** solves smooth weights that match the mushed skin.
7. **Skin** plays the range of motion with the baked weights: press **Space**.

View HardBind, DeltaMush or BakeWeights to see the weights painted on the mesh.

Machines, animals and chains are rigged the same way: see [Rigging machines
and creatures](rigging-machines.md).

## The operators

All in the Add menu's **Rigging** category.

| Operator | Inputs | Gives |
|---|---|---|
| **Spine, Neck, Arm, Hand, Leg Guide** | Mesh, Guides | The guides coming in, with this component's locators added |
| **Animal Leg, Chain, Body, Hinge, Rotor, Piston, Wheel, Gear, Tread Guide** | Mesh, Guides | The same, for [machines and creatures](rigging-machines.md) |
| **Build Skeleton** | Guides | The deform skeleton |
| **Hard Bind** | Geometry, Skeleton | Every point weighted 1 to one joint |
| **Envelope** | Geometry, Skeleton | The hard weights, with joints' regions adjusted |
| **Range of Motion** | Skeleton | A clip of every joint moving within its limits |
| **Delta Mush** | Geometry, Rest, Clip | The geometry skinned at the playhead and smoothed |
| **Bake Weights** | Geometry, Rest, Clip | The geometry with smooth weights |
| **Rigid Bind** | Geometry, Skeleton | Each primitive bound whole to one joint |
| **Rigid Skin** | Geometry, Rest, Clip | The bound primitives moved by their joints |
| **Rig Proxy** | Skeleton | A simple shape per joint, for a skeleton with no mesh |

Weights are point attributes (`skel:joint0` to `skel:joint3`,
`skel:jointWeights`), as Load FBX and Capture write them, so Skin and Write FBX
take them like any others.

## Guides

A guide is one component's **locators**, named
`{component}_{side}{index}_{locator}` (`arm_L0_elbow`). Each guide adds its
locators to the guides wired into its second input, hanging from the locator
it **attaches to**. The Viewer draws the guides as a skeleton over the mesh.

| Component | Locators | Attaches to |
|---|---|---|
| **Spine** | hips, mid, chest | Nothing |
| **Neck** | neck, head, head_end | `spine_C0_chest` |
| **Arm** | clavicle, shoulder, elbow, wrist, hand_end, pole | `spine_C0_chest` |
| **Hand** | Per finger: meta (not the thumb), 1, 2, 3, end | `arm_{side}{index}_wrist` |
| **Leg** | hip, knee, ankle, ball, toe, heel, pole | `spine_C0_hips` |

`pole` (where the elbow or knee points) and `heel` aren't joints: they're
drawn as a line from their joint.

Each guide's parameters: **side**, **index**, **attach**, the number of spine
or neck joints, twist joints per bone, which fingers and whether they have
metacarpals. **Locators** lists every locator and how far it was moved from
the fit; type new positions there. **Back to the fit** clears your moves.

![Build Skeleton's parameters: the target, its axes, the skeleton found as a human](img/rigging-build-skeleton.png)

### Autofit

On by default. The mesh is measured standing on the floor, Y up, facing +Z, its
left at +X, in an A or T pose. It's cut into horizontal slices to find the
crotch, legs, arms, armpits, neck and hands, and joints are placed in the
proportions of a reference body. Fingers come from a reference hand, relaxed,
in the measured hand's frame. Without a mesh, or with **Autofit** off, locators
go where the reference body has them.

## Build Skeleton

Joints are made at their locators: spine joints along the curve through hips,
mid and chest, twist joints along their bone. Each joint aims at the next, its
pole axis towards the pole.

**Target** sets the names, axes, rotation order and root joint. **Axes**,
**Rotation order**, **Root joint** and **Limits** can then be changed on their
own.

| Target | Names | Axes | Root joint |
|---|---|---|---|
| **Unreal (MetaHuman)** | `pelvis`, `spine_01`, `clavicle_l`, `upperarm_l`, `lowerarm_l`, `hand_l`, `thigh_l`, `calf_l`, `foot_l`, `ball_l`, `upperarm_twist_01_l` | As on a MetaHuman: X along the bone | Yes |
| **HumanIK** | `Hips`, `Spine`, `LeftShoulder`, `LeftArm`, `LeftForeArm`, `LeftHand`, `LeftUpLeg`, `LeftLeg`, `LeftFoot`, `LeftArmRoll` | Lined up with the world | No |
| **Maya** | `{component}_{side}{index}_{name}_jnt`: `arm_L0_forearm_jnt` | X along the bone, Y to the pole, the right side mirrored | No |
| **Custom** | As the target chosen | The axis along the bone, the axis to the pole, and mirroring, your choice | |

**Limits** are each joint's range, in degrees, from clinical ranges of motion:
an elbow bends to 150 and not backwards, a hip 120 forward and 20 back, a
knuckle 90. The shoulder's range follows how far the arms hang in the rest
pose. They drive Range of Motion.

The skeleton knows which joint is which body part, so Retarget, Reach and Body
Collide take it directly.

## Weights

Each step is its own operator.

| Step | Does |
|---|---|
| **Hard Bind** | Gives each point to one joint. Regions grow across the surface from the bones, so a hand resting on a thigh stays off the thigh. A bone with twist joints is shared along its length |
| **Envelope** | Adjusts where two regions meet, per joint: **Slide** along the bone, **Tilt** and **Tilt across**, **Grow** to take points from the neighbours. Weights stay 0 or 1 |
| **Range of Motion** | Every joint alone through its limits, then poses: arms up and out, a hug, a fist, bending, twisting, a squat, sitting, lunges. Poses follow the limits. A whole human is about 2,100 frames |
| **Delta Mush** | Skins the hard weights at the playhead and smooths them, keeping the surface's detail. **Smoothing** passes (20) and **Step** (0.5) |
| **Bake Weights** | Solves, per point, the blend of up to four nearby joints that best follows the mushed skin over **Frames used** frames of the motion. The panel says how close it got |

**Seeing the weights.** While Hard Bind, Envelope, Delta Mush, Bake Weights or
Rigid Bind is viewed, the Viewer paints each joint's region in its own colour.
Pick a joint in **Show** to see its weights from dark blue (none) through red
to yellow (all). Only the drawing changes.

## Examples

All in **File > Examples > Rigging**. Each sets the scene's range to its range
of motion: press **Space**.

| Example | Rigs |
|---|---|
| **Rig: full human** | Spine, neck, arms, hands, legs, with baked weights |
| **Rig: human leg** | Spine and left leg |
| **Rig: human arm and hand** | Spine, left arm and hand |
| **Rig: spine and neck** | Spine, neck and head |

The machine and creature examples are listed in [Rigging machines and
creatures](rigging-machines.md#examples).

## Limits

- Locators can't be dragged in the Viewer yet, or mirrored from one side to
  the other.
- No control rigs yet: the guides keep poles, heels, ends and limits for them.
- Nothing holds a clip within the limits yet.
- Write FBX doesn't write the rotation order.
- Autofit was made from, and measured on, the example character: it hasn't been
  tried on other bodies, a T pose, or a mesh with a head. Fingers aren't
  found on the mesh.

How autofit and the weights work, and what was measured, is in [Rigging:
notes](dev/rigging.md).
