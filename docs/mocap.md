# Clips and mocap

A **clip** is a skeleton with a transform per joint per frame, a frame rate
(fractional rates included) and a timecode, drop-frame included. Clips come
from FBX files, go through clip operators, and are written back to FBX for an
engine.

![A mocap take through the clip tools, its joints in the Primitive Inspector](img/mocap-overview.png)

## Loading FBX

**Load FBX** (Add menu, **File**) reads everything an FBX file holds,
converted to Y-up metres, on three outputs:

| Output | Gives |
|---|---|
| **Clip** | The skeleton and one take, baked per frame, with the mesh skinned to it |
| **Geometry** | Every mesh as a primitive: normals, UVs, colours, its material and its skin weights |
| **Rest** | The skeleton in the pose its skin was bound in, one frame. Quick to read, even for a long take |

Its parameters list the meshes, materials, cameras, lights and takes, and
anything not read in full.

**Load FBX Folder** reads one file of a folder, picked by index or from a list
of the file names. **Test Clip** (Add menu, **Create**) makes a clip to try
things on.

## Clip operators

In the Add menu's **Animation** category:

| Operator | Does |
|---|---|
| **Rename Joints** | Renames joints: **Find** is a regular expression, **Replace** can use `$1`, `$2` |
| **Trim** | Cuts the clip to a range |
| **Retime** | Changes the frame rate |
| **Set Timecode** | Sets the start timecode |
| **Time Warp** | Changes speed, or reverses |
| **Blend** | Plays the first clip, then the second, blended over some frames; can line the second up with where the first ends |
| **Loop** | Blends a clip's end into its start |
| **Mirror** | Swaps left and right and mirrors the motion across X |
| **Smooth** | Averages rotations (and optionally translations) over a few frames |
| **In Place** | Removes the root's horizontal travel, optionally keeping height |
| **Floor** | Moves the clip so its lowest point sits at a height |
| **Prune Joints** | Removes joints matching a pattern, with everything below them |

And in **Mocap**:

| Operator | Does |
|---|---|
| **Split Characters** | One output per actor in a take, by position or root joint |
| **Auto T-Pose** | Zeroes rotations, puts the root at the origin |
| **Fix Pose** | Corrects rotations and positions of the joints matching a pattern |
| **Proxy Skin** | A sphere per joint and a cylinder per bone, bound to the skeleton |

**Transform** moves a clip, as it moves meshes: the joints at the top of the
hierarchy move and everything follows. A skinned mesh follows its joints.

Joint fields take [name patterns](parameters.md#joint-name-patterns):
comma-separated regular expressions, with a picker of the joints coming in
(`thumb, index, middle` or `^Left.*(Arm|Hand)$`).

With a clip selected, the Primitive Inspector has a **Joint** tab (name,
parent, position and rotation at the playhead) and a **Bone** tab (each bone's
start joint, end joint and length).

The timeline follows the selected clip's range, rate and timecode: see [The
timeline](keys.md#the-timeline).

## Writing FBX

**Write FBX** writes a binary FBX with the skeleton and animation. With
**Mesh** on, it adds the skinned mesh, its skin and bind pose; leave it off to
import motion onto a skeleton the engine already has.

A clip read from a file is written back **with the skeleton it came in with**,
whatever was done to it: the same joint names, hierarchy and joint kinds, the
same axes and unit as the source (Z-up centimetres for a file from Unreal), and
the same values on every joint not changed. An engine that imported the source
skeleton sees the file as an animation of that skeleton. Write FBX's
parameters say which space it writes in. A clip made in Imago goes out Y-up in
centimetres.

**All files** writes every file of a Load FBX Folder, in the background,
solving any Body Collide upstream first. Paths can use `{dir}`, `{file}` and
`{char}`.

## Example

**File > Examples > Animation > Mocap tools** splits the example take, then
prunes, smooths, holds in place, mirrors and loops it.

For retargeting a take onto a character, skinning it and keeping it out of
a set, see [Characters and retargeting](retargeting.md) and [Body
Collide](body-collide.md).

## Limits

- No curve cleanup.
- Load FBX lists blend shapes, cameras and lights but doesn't apply, draw or
  look through them. Only the first UV set is read, and a mesh with several
  materials shows the first.
- Written files are checked against their source, not yet by importing them
  into an engine.
