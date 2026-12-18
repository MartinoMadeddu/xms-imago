# Build an ICE graph from Python: a grid coloured by noise.
#
# Get Data P -> Perlin Noise -> Colour Ramp -> Set Data displayColor, into
# the root. Double-click ColourGrid to see the graph it made.

import xms

root = xms.node("/")

grid = root.create_node("Grid", "NoiseGround")
grid.set_parms({"rows": 60, "columns": 60, "size": 10})

ice_op = root.create_node("ICreationEngine", "ColourGrid")
ice_op.set_input(0, grid)
ice = ice_op.ice_graph()

points = ice.create_node("GetData")  # reads P, the points
points.parm("name").set("P")

noise = ice.create_node("PerlinNoise")
noise.set_input("Value", points)

ramp = ice.create_node("ColourRamp")
ramp.set_input("In", noise)

paint = ice.create_node("SetData")
paint.parm("name").set("displayColor")
paint.set_input("Value", ramp)

ice.root().set_input(0, paint)  # what is wired into the root is done
ice_op.set_view_flag()

print("ICE nodes:", [f"{n.name()} ({n.type()})" for n in ice.nodes()])
print("Every ICE node type:", ", ".join(xms.ice_types()))
