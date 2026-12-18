# Build a scene: three shapes on a ground, a camera and a light, merged.
#
# Run it with Ctrl+Enter (or Run all) on an empty graph: File > New first.
# Ctrl+Z takes it all away again.

import xms

root = xms.node("/")  # the scene graph: it makes the operators

ground = root.create_node("Grid", "Ground")
ground.set_parms({"rows": 10, "columns": 10, "size": 10})

cube = root.create_node("Cube")  # named Cube1, as from the add menu
cube.parm("translate").set((-2, 0.5, 0))

sphere = root.create_node("Sphere")
sphere.set_parms({"radius": 0.75, "translate": (2, 0.75, 0)})

cam = root.create_node("Camera", "ShotCam")
cam.set_parms({"translate": (0, 3, 10), "rotate": (-15, 0, 0), "focal_length": 35})

sun = root.create_node("DistantLight", "Sun")  # a Light operator of type Distant
sun.set_parms({"intensity": 3, "rotate": (-45, 30, 0)})

# Everything into one Merge, which the Viewer shows
scene = root.create_node("Merge", "Scene")
for k, node in enumerate([ground, cube, sphere, cam, sun]):
    scene.set_input(k, node)  # a Merge grows an input as each is wired
scene.set_view_flag()

print("Made:", ", ".join(n.name() for n in xms.nodes()))
print("Shotcam's parameters:", cam.parms())
