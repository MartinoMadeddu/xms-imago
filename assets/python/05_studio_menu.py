# Add a menu of your own after Help, and a callback for new cameras.
#
# Put code like this in ~/.xms/init.py to have it every session. Running
# this again replaces the items and the callback, not adds to them.

import xms


def bypass_selected():
    """Bypass the selected operators, or stop bypassing them."""
    for node in xms.selected_nodes():
        node.set_bypass(not node.is_bypassed())
        print(node.name(), "bypassed" if node.is_bypassed() else "not bypassed")


def list_lights():
    """Print every light and its intensity."""
    lights = [n for n in xms.nodes() if n.type().endswith("Light")]
    if not lights:
        print("No lights in this graph")
    for light in lights:
        print(f"{light.name():12} {light.type():14} intensity {light.parm('intensity').eval():g}")


menu = xms.menu("Examples")
menu.add("Bypass Selected", bypass_selected, shortcut="Alt+F9")
menu.add("List Lights", list_lights)


@xms.on_node_created("Camera")
def lens_of_the_show(node):
    """Every new camera starts at the show's lens."""
    node.parm("focal_length").set(40)
    print(f"{node.name()}: focal length set to 40")


print("Added the Examples menu after Help (Bypass Selected is Alt+F9),")
print("and new cameras start at 40 mm: add a Camera to see.")
