# Rigging machines and creatures

Cars, aircraft, tanks, gears, robot arms, four-legged animals and tentacles
are rigged from components, like a human. A machine's pieces are bound whole
to a joint each and move whole, keeping their materials.

![The DeLorean steering, the tractor raising its shovel, an aeroplane's control surfaces, a helicopter's rotors](img/rigging-vehicles.png)

```
Model (Load USD) ─ Scene ─┬─ Car (Body and 4 Wheel Guides) ─ Skeleton ─┬─ RangeOfMotion
                          └─ RigidBind ◄───────────────────────────────┤        │
                                └─ RigidSkin (geometry, skeleton, range of motion)
```

1. **Body Guide** for the frame, then a guide per moving part, wired one into
   the next.
2. **Build Skeleton** makes the joints.
3. **Rigid Bind** gives each primitive whole to a joint.
4. **Range of Motion** moves every part through its range.
5. **Rigid Skin** moves each primitive by its joint. Nothing is copied: the
   460,000-triangle DeLorean moves by 43 matrices a frame.

![A tank's turret, gun and treads, meshing gears and a piston, a robot arm, a quadruped](img/rigging-machines.png)

## Components

| Component | Locators | Joints | Moves |
|---|---|---|---|
| **Body** | centre, front, side, top | One, at the centre | A little roll and pitch: a machine's frame |
| **Hinge** | pivot, axis, tip | One at the pivot | Turns about the pivot-to-axis line within **Turn**. 0 to 0: a fixed piece |
| **Rotor** | centre, axis, tip | A hub, and **Blades** round it | The hub spins without end; blades pitch within **Pitch**. No blades: a turret |
| **Piston** | base, end | A cylinder and a rod | The rod slides **Stroke** either way |
| **Wheel** | centre, axle, top | Suspension, steering, spin | Suspension slides; it turns within **Steering** if it **Steers**; it spins as it drives |
| **Gear** | centre, axis, tip | One at the centre | Spins. On another gear's centre, it meshes and turns the other way by their ratio |
| **Tread** | front, rear, top | **Links** round a loop | The links run round the loop as it drives |
| **Animal Leg** | hip, knee, hock, fetlock, hoof, toe | Hip, stifle, hock, fetlock, hoof | Each bends the way its joint points |
| **Chain** | start, mid, end, pole | As many as **Joints**, along a curve | Each bends within **Bend**, its Y towards the pole |

Every component except Animal Leg and Chain attaches to `body_C0_centre`.

**Names.** Give a part a **Name** (`aileron` makes `aileron_L0`): parts of one
name on both sides move together in the range of motion. A wheel's steering
turns both sides the same way; every other right-side move mirrors the left.

## Fitting parts to a model

Machine parts aren't fitted from a body. Each lists, in **Fit**, the
primitives it is (words or regular expressions found in their paths,
comma-separated), and its locators are placed from their bounds:

| Part | Placed |
|---|---|
| Wheel | Centre, axle out through its thin side, radius |
| Hinge | Along the box's longest side, nearest what it hangs from |
| Rotor, Gear | Axis through the thin side |
| Piston | Along its length |
| Tread | Round two wheels, as high as its box |
| Body | At the box's centre, facing +Z |

With no match, or Fit off, locators go where a reference part has them, to be
moved from there.

## Rigid Bind and Rig Proxy

**Rigid Bind** gives each primitive to one joint: by its rows (the primitives
whose paths match a row's words go to that row's joint or part; the first match
wins), otherwise to the joint whose bone is nearest the primitive's centre.

**Rig Proxy** makes a simple shape for each joint of a skeleton with no mesh,
coloured by what the joint is: a box for a body, a disc with a bar for a wheel,
blades, a plate for a hinge, a cylinder and rod for a piston, a toothed disc for
a gear, a block per tread link.

## Joint names

Parts take the target's naming: `wheel_l0_spin` (Unreal), `wheel_L0_spin`
(HumanIK), `wheel_L0_spin_jnt` (Maya). The joints in a part: `body`, `hinge`,
`hub` and `blade_01`…, `base` and `rod`, `suspension`, `steer` and `spin`,
`gear`, `link_001`…, `01`… for a chain, and `hip`, `stifle`, `hock`, `fetlock`,
`hoof` for an animal leg.

## Examples

All in **File > Examples > Rigging**:

| Example | Rigs | Seen on |
|---|---|---|
| **Rig: car (DeLorean)** | Body, four wheels with suspension, the fronts steering | The DeLorean's 43 primitives |
| **Rig: tractor (mini car kit)** | Body, four wheels of two sizes, the shovel on a hinge | The kit's tractor |
| **Rig: aeroplane** | Fuselage, control surfaces, a propeller with pitch, folding landing gear | Rig Proxy |
| **Rig: helicopter** | Cabin, boom, skids, main and tail rotors | Rig Proxy |
| **Rig: tank** | Hull, a turret, a gun, road wheels, two treads of 64 links | Rig Proxy |
| **Rig: gears and a piston** | Three meshing gears, a piston | Rig Proxy |
| **Rig: robot arm** | Base to gripper | Rig Proxy |
| **Rig: quadruped** | Spine, neck, head and tail chains, four animal legs | Rig Proxy |
| **Rig: tentacle** | A chain of sixteen joints | Rig Proxy |

The DeLorean and the tractor open with their prims closed, drawn as boxes: tick
**Show all geometry** in the Scene Explorer.

## Limits

- Motions are the range of motion's, not driven: a piston isn't aimed at a
  moving part, a gear doesn't drive a wheel, and a tread doesn't follow its
  wheels on any clip but the range of motion.
- Not yet: a bird's wing, insect legs, a bicycle, a crane or excavator,
  opening doors.
