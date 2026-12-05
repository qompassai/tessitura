# A4 gate companion (absorption record SS A4.0, correction
# 3): flipped-AREA share of the joint band under bend.py's
# own pose construction. bend.py's flipped_tris is a count
# over a triangle population the sampling density
# multiplies; the area share is the density-commensurable
# folding quantity. This script poses each joint exactly
# as gates/bend.py does (same rotation construction, same
# band definition: loop triangles whose rest centroid lies
# within 0.10 m of the joint head) and reports, per joint,
# the band's rest area, the flipped subset's rest area,
# and their ratio.
#
# Usage: blender -b --disable-autoexec <blend> --python
#   bab_bend_area.py -- <mesh> <arm> <joints.json> <out.json>
import bpy, sys, json
import numpy as np
from mathutils import Vector, Matrix

argv = sys.argv[sys.argv.index("--") + 1:]
MESH, ARM, JOINTS_JSON, OUT = argv
joints = json.load(open(JOINTS_JSON))
ob = bpy.data.objects[MESH]
arm = bpy.data.objects[ARM]
me = ob.data
n = len(me.vertices)


def coords_eval():
    dg = bpy.context.evaluated_depsgraph_get()
    eo = ob.evaluated_get(dg)
    em = eo.to_mesh()
    P = np.empty(n * 3)
    em.vertices.foreach_get("co", P)
    eo.to_mesh_clear()
    return P.reshape(n, 3)


def reset_pose():
    for pb in arm.pose.bones:
        pb.rotation_mode = "QUATERNION"
        pb.rotation_quaternion = (1, 0, 0, 0)
        pb.location = (0, 0, 0)
        pb.scale = (1, 1, 1)
    bpy.context.evaluated_depsgraph_get().update()


if me.shape_keys:
    for blk in me.shape_keys.key_blocks:
        blk.value = 0.0
reset_pose()
P0 = coords_eval()
me.calc_loop_triangles()
tris = np.array([[v for v in t.vertices] for t in me.loop_triangles])


def tri_normals(P):
    a, b, c = P[tris[:, 0]], P[tris[:, 1]], P[tris[:, 2]]
    return np.cross(b - a, c - a)


N0 = tri_normals(P0)
n0len = np.linalg.norm(N0, axis=1)
areas0 = 0.5 * n0len
tcent = P0[tris].mean(axis=1)
results = {}
for J in joints:
    bone = arm.data.bones[J["bone"]]
    head = np.array(bone.head_local)
    d0 = np.array(bone.tail_local) - head
    d0 = d0 / np.linalg.norm(d0)
    d1 = np.array(J["desired"], dtype=float)
    d1 = d1 / np.linalg.norm(d1)
    axis = np.cross(d0, d1)
    axis = axis / np.linalg.norm(axis)
    ang = float(np.arccos(np.clip(np.dot(d0, d1), -1, 1)))
    Rw = np.array(Matrix.Rotation(ang, 3, Vector(axis.tolist())))
    Rb = np.array(bone.matrix_local.to_3x3())
    Rl = Rb.T @ Rw @ Rb
    pb = arm.pose.bones[J["bone"]]
    pb.rotation_mode = "QUATERNION"
    pb.rotation_quaternion = Matrix(Rl.tolist()).to_quaternion()
    bpy.context.evaluated_depsgraph_get().update()
    P1 = coords_eval()
    N1 = tri_normals(P1)
    dots = np.einsum("ij,ij->i", N1, N0) / np.maximum(
        np.linalg.norm(N1, axis=1) * n0len, 1e-12)
    tband = np.linalg.norm(tcent - head, axis=1) <= 0.10
    flipped = (dots < 0) & tband
    band_area = float(areas0[tband].sum())
    flipped_area = float(areas0[flipped].sum())
    results[J["bone"]] = {
        "band_tris": int(tband.sum()),
        "flipped_tris": int(flipped.sum()),
        "band_area": band_area,
        "flipped_area": flipped_area,
        "flipped_area_share": (flipped_area / band_area) if band_area > 0 else None,
    }
    reset_pose()
json.dump(results, open(OUT, "w"), indent=1)
print("BEND AREA DONE", OUT)
