# Read what the viewed operator outputs: its primitives, their points and
# bounds, through NumPy.
#
# Run 01 Build a scene first, or view any operator with geometry.

import numpy as np
import xms

viewed = next((n for n in xms.nodes() if n.is_viewed()), None)
if viewed is None:
    print("Nothing is viewed: run 01 Build a scene first, or set a view flag")
else:
    scene = viewed.scene()  # cooked at the playhead, kept as it was
    print(f"{viewed.name()} at frame {scene.frame():g}: {len(scene)} primitives")
    for prim in scene.traverse():
        line = f"  {prim.path()}  ({prim.type()})"
        if prim.type() in ("Mesh", "BasisCurves", "Points"):
            P = prim.attribute("P")  # N×3 float32, where it is drawn
            lo, hi = prim.bound()
            size = np.array(hi) - np.array(lo)
            line += f"  {len(P)} points, centre {np.round(P.mean(axis=0), 2)}, size {np.round(size, 2)}"
        print(line)

    meshes = scene.traverse(type="Mesh")
    if meshes:
        all_points = np.concatenate([m.attribute("P") for m in meshes])
        print(f"All meshes: {len(all_points)} points, highest at y = {all_points[:, 1].max():.2f}")
