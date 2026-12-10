# Animate a camera with keys, and make a second camera follow its lens.
#
# Works on its own, or after 01 Build a scene (it moves its ShotCam).

import xms

root = xms.node("/")


def find(name):
    """The operator called `name`, or None."""
    try:
        return xms.node(name)
    except xms.InvalidNode:
        return None


cam = find("ShotCam") or root.create_node("Camera", "ShotCam")

# Two seconds at 24 frames a second
xms.set_frame_range(1, 48, fps=24)

# A push in: translate and focal length keyed at both ends
move = cam.parm("translate")
move.set_keyframe(1, (0, 3, 10))
move.set_keyframe(48, (0, 1.5, 5))
lens = cam.parm("focal_length")
lens.set_keyframe(1, 35)
lens.set_keyframe(48, 50)

for frame in (1, 12, 24, 36, 48):
    print(f"frame {frame:2}: translate {[round(v, 2) for v in move.eval(frame=frame)]}, "
          f"focal length {lens.eval(frame=frame):.1f}")

# A witness camera whose focal length follows the shot camera's
witness = find("WitnessCam") or root.create_node("Camera", "WitnessCam")
witness.parm("translate").set((6, 2, 6))
witness.parm("focal_length").reference(lens)
print("Witness follows the lens:", witness.parm("focal_length").is_referenced(),
      "- at frame 48 it is", witness.parm("focal_length").eval(frame=48))

# Scrub the Timeline: the camera moves in. Keys show in Parameters and the
# Curve Editor; ShotCam's translate.keyframes() lists them:
print(move.keyframes())
