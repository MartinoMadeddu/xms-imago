# Characters and retargeting

These operators (Add menu, **Mocap**) put a take onto a character: say which
joint is which, retarget the motion, keep the feet where they should be, and
skin a mesh to the result.

| Operator | Does |
|---|---|
| [Characterize](#characterize) | Says which joint is which part of a human |
| [Retarget](#retarget) | Puts the motion of one skeleton on another |
| [Reach](#reach-and-human-limits) | Puts hands and feet back where the source had them |
| [Human Limits](#reach-and-human-limits) | Keeps elbows, knees, wrists and ankles within what a human can do |
| [Capture](#skin-weights) | Weights a mesh to a skeleton by proximity |
| [Skin](#skin-weights) | Puts a weighted mesh on an animation, by joint name |

![A take retargeted onto a 342-joint character, then Reach](img/retargeting-character.png)

## Characterize

Retarget, Reach and Body Collide need to know which joint is the hips, the
chest, the neck and the head, and on each side the clavicle, upper arm,
forearm, hand, thigh, calf, foot and toe. They read it from the joint names and
the hierarchy.

A **Characterize** operator shows what was read, and lets you set any part by
hand from a list of the joints coming in. **Auto** goes back to the names. What
it sets travels with the clip to every operator after it.

![Characterize: 20 of 20 parts found on a MetaHuman skeleton, twist joints beside the limbs](img/retargeting-characterize.png)

How names are read:

- A prefix every joint shares is dropped: `Skeleton 001_Hips` is read as `Hips`.
- A name is cut into words (`mixamorig:LeftForeArm` is left, fore, arm) and the
  side and part are read from them.
- The hierarchy decides the rest: the hips are where the legs and chest hang
  from, the chest where both arms hang from, the spine and neck whatever lies
  between.
- Twist joints are found by their words (twist, roll) and position, in line
  between two main joints or beside a limb.
- Correctives, helpers, controls, and end joints are left out.

A skeleton whose names say nothing (`bone_12`) is set by hand: pick the hips
and each limb's main joints, and the spine, neck and twist joints follow from
the hierarchy.

### Skeleton naming conventions read

| Convention | Examples |
|---|---|
| Unreal 4, Unreal 5, MetaHuman | `pelvis`, `spine_01`, `clavicle_l`, `upperarm_l`, `lowerarm_l`, `hand_l`, `thigh_l`, `calf_l`, `foot_l`, `ball_l` |
| Mixamo | `mixamorig:Hips`, `LeftShoulder`, `LeftArm`, `LeftForeArm`, `LeftUpLeg`, `LeftLeg`, `LeftToeBase` |
| HumanIK | `Character1_Hips`, `LeftArmRoll`, `LeafLeftArmRoll1` |
| Biped | `Bip001 Pelvis`, `Bip001 L UpperArm`, `Bip001 L Forearm`, `Bip001 L Toe0` |
| Rigify | `DEF-spine`, `DEF-upper_arm.L`, `DEF-forearm.L`, `DEF-shin.L` |
| Unity humanoid, VRM | `Hips`, `UpperChest`, `LeftUpperArm`, `LeftLowerArm`, `LeftUpperLeg`, `LeftToes` |
| VRoid | `J_Bip_C_Hips`, `J_Bip_L_UpperArm`, `J_Bip_L_ToeBase` |
| Character Creator | `CC_Base_Hip`, `CC_Base_L_Upperarm`, `CC_Base_L_ForearmTwist01` |
| Daz Genesis 8, 9 | `hip`, `lShldrBend`, `lForearmBend`, `lThighBend`, `lShin`; `l_upperarm`, `l_shin` |
| MakeHuman | `root`, `upperarm01.L`, `upperarm02.L`, `wrist.L`, `upperleg01.L` |
| SMPL | `pelvis`, `left_collar`, `left_shoulder`, `left_elbow`, `left_wrist`, `left_hip`, `left_knee` |
| Xsens MVN | `Pelvis`, `L5`, `T8`, `RightShoulder`, `RightUpperArm`, `RightForeArm` |
| OptiTrack Motive | `Hip`, `Ab`, `LShoulder`, `LUArm`, `LFArm`, `LThigh`, `LShin` |
| Rokoko | `hip`, `leftUpperArm`, `leftUpLeg`, `leftLeg`, `leftToe` |
| Apple ARKit | `hips_joint`, `left_shoulder_1_joint`, `left_arm_joint` |
| Source | `ValveBiped.Bip01_Pelvis`, `ValveBiped.Bip01_L_UpperArm` |
| Bandai Namco | `Hips`, `Shoulder_L`, `UpperArm_L`, `LowerArm_L`, `UpperLeg_L` |
| Roblox R15 | `LowerTorso`, `UpperTorso`, `LeftUpperArm`, `LeftLowerLeg` |
| Azure Kinect, Kinect v2 | `PELVIS`, `SHOULDER_LEFT`, `ELBOW_LEFT`; `ShoulderLeft`, `ElbowLeft` |
| CMU | ASF `lhumerus`, `lradius`, `lfemur`; BVH `lShldr`, `lForeArm`, `lThigh` |
| DeepMotion, LaFAN1 | `l_arm_JNT`, `l_upleg_JNT`; `LeftForeArm`, `LeftToe` |

## Retarget

**Retarget** puts the motion of its first input on the skeleton of its second.

- Joints are matched by the body part they are, so a Mixamo take drives an
  Unreal skeleton. Joints with no part (fingers, helpers) are matched by name,
  ignoring prefixes and namespaces.
- Each skeleton is taken in the pose its skin was bound in, so the two can rest
  differently.
- The hips' travel is scaled by the ratio of hip heights.
- A Transform before Retarget places the result where it placed the source.

Retarget copies rotations, so where proportions differ, feet can slide or sink.
Put a **Reach** after it.

## Reach and Human Limits

| Operator | Inputs | Does |
|---|---|---|
| **Reach** | A clip (the retarget), the goal (the motion before it) | Moves hands and feet to where the goal has them relative to its hips, scaled by hip height, solving each limb with two bones. Feet on, hands off by default. The panel says how far the ends were from their goals, before and after |
| **Human Limits** | A clip that something changed, the same clip before | Bends elbows and knees about their hinge, never past what a human joint does; keeps wrists and ankles in range; shares twist across twist joints. Never makes a frame worse than the reference |

Both cook the whole clip at once and keep the result, so playing costs
nothing, but dragging a parameter above them cooks the whole clip each time.

## Skin weights

Weights live on the geometry and go **by joint name**, so the same weights
deform the same mesh on any animation whose joints have those names. Each
point carries `skel:joint0` to `skel:joint3` (joint names) and
`skel:jointWeights` (four weights summing to one).

| Operator | Inputs | Does |
|---|---|---|
| **Capture** | Geometry, skeleton | Weights every point to its four nearest bones, the nearest weighing most (**Falloff** sets how fast) |
| **Skin** | Geometry with weights, the rest skeleton it was weighted in, an animation | Puts out the animation with that skin. The panel lists names the animation lacks |

For weights made from a rig of your own, see [Rigging](rigging.md#weights).

## A folder of takes, end to end

A folder of raw takes, each with two actors, to animation files for an engine:

1. **Load FBX Folder** reads the raw takes; **Split Characters** gives each
   actor.
2. Per actor, a **Transform** places it, **Retarget** puts it on the
   character's Rest output, and **Reach** fixes the feet.
3. **Body Collide** keeps it out of the set.
4. **Write FBX**, with Mesh on, writes `{dir}/retargeted/{file}_{char}.fbx`.
   **All files** does every take of the folder.

**File > Examples > Animation > Retarget onto a character** puts the example take's first actor (69 joints)
on a 342-joint character. Reach brings the feet from 2.2 cm off their goals to
0.3 cm.

## Limits

- Reach follows the source's hands and feet: it doesn't find contacts or lock
  a foot that slides in the source.
- Retarget and Reach cook the whole clip, not one frame at a time.
