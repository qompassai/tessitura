# A2 gate harness (Blender side): assemble a .blend from a
# BABPDUMP1 dump, mirroring builder.assemble() in the builder
# of record step for step — mesh from basis + faces, the UV
# layer, vertex groups at weight > 5e-4 from the full wall,
# shape keys at value 0.0 (shape_key_add creates them at 1.0
# in Blender 5.3; the builder's fix is applied), and the
# scripted edit-bone armature — so gates/bend.py measures a
# blend whose every input came from the dump under test.
# This is gate instrumentation, not the absorbed builder's
# assembly stage (assessment SS 6: the Blender assembly stage
# is not absorbed).
#
# Usage: blender -b --disable-autoexec --python bab_assemble.py -- <dump> <out.blend>
import json
import sys

import bpy
import numpy as np

argv = sys.argv[sys.argv.index("--") + 1:]
DUMP, OUT = argv[0], argv[1]

# (name, parent) in BONE_NAMES order; head/tail come from the
# dump's bone section. Transcribed from BONES in the builder
# of record (builder.py), the assembler's one hardcode.
BONE_PARENTS = [
    ("pelvis", None), ("spine", "pelvis"), ("chest", "spine"),
    ("neck", "chest"), ("head", "neck"),
    ("clavicle.L", "chest"), ("upperarm.L", "clavicle.L"),
    ("forearm.L", "upperarm.L"), ("hand.L", "forearm.L"),
    ("thigh.L", "pelvis"), ("shin.L", "thigh.L"), ("foot.L", "shin.L"),
    ("clavicle.R", "chest"), ("upperarm.R", "clavicle.R"),
    ("forearm.R", "upperarm.R"), ("hand.R", "forearm.R"),
    ("thigh.R", "pelvis"), ("shin.R", "thigh.R"), ("foot.R", "shin.R"),
]


def parse_dump(path):
    data = open(path, "rb").read()
    pos = 0

    def take(n):
        nonlocal pos
        out = data[pos:pos + n]
        pos += n
        return out

    assert take(9) == b"BABPDUMP1"
    n, n_faces, n_params = np.frombuffer(take(12), dtype="<u4")
    n, n_faces, n_params = int(n), int(n_faces), int(n_params)
    basis = np.frombuffer(take(n * 24), dtype="<f8").reshape(n, 3).copy()
    deltas = np.frombuffer(take(n_params * n * 12), dtype="<f4").reshape(n_params, n, 3).copy()
    names = []
    for _ in range(n_params):
        ln = int(np.frombuffer(take(2), dtype="<u2")[0])
        names.append(take(ln).decode())
    take(n * 6)   # widx (the assembler reads the full wall)
    take(n * 12)  # wval
    faces = np.frombuffer(take(n_faces * 16), dtype="<i4").reshape(n_faces, 4).copy()
    uv = np.frombuffer(take(n * 16), dtype="<f8").reshape(n, 2).copy()
    wall = np.frombuffer(take(n * 19 * 8), dtype="<f8").reshape(n, 19).copy()
    bones = np.frombuffer(take(19 * 48), dtype="<f8").reshape(19, 2, 3).copy()
    return basis, deltas, names, faces, uv, wall, bones


P, D, NAMES, FPAD, UV, WALL, BONES = parse_dump(DUMP)
FACES = [[int(v) for v in row if v >= 0] for row in FPAD]

bpy.ops.wm.read_factory_settings(use_empty=True)
mesh = bpy.data.meshes.new("Body")
mesh.from_pydata(P.tolist(), [], FACES)
mesh.update()
uv_layer = mesh.uv_layers.new(name="UVMap")
for loop in mesh.loops:
    vi = loop.vertex_index
    uv_layer.data[loop.index].uv = (float(UV[vi][0]), float(UV[vi][1]))
obj = bpy.data.objects.new("Body", mesh)
bpy.context.collection.objects.link(obj)
for bi, (name, _parent) in enumerate(BONE_PARENTS):
    w = WALL[:, bi]
    idx = np.nonzero(w > 5e-4)[0]
    if len(idx):
        vg = obj.vertex_groups.new(name=name)
        for i in idx:
            vg.add([int(i)], float(w[i]), "REPLACE")
obj.shape_key_add(name="Basis")
for i, name in enumerate(NAMES):
    kb = obj.shape_key_add(name=name)
    kb.slider_min = -1.0
    kb.slider_max = 1.0
    kb.value = 0.0  # shape_key_add creates keys at value 1.0 in Blender 5.3
    kb.data.foreach_set("co", (P + D[i].astype(np.float64)).ravel().tolist())
arm_data = bpy.data.armatures.new("Armature")
arm_obj = bpy.data.objects.new("Armature", arm_data)
bpy.context.collection.objects.link(arm_obj)
bpy.context.view_layer.objects.active = arm_obj
bpy.ops.object.mode_set(mode="EDIT")
for bi, (name, _parent) in enumerate(BONE_PARENTS):
    eb = arm_data.edit_bones.new(name)
    eb.head = tuple(float(c) for c in BONES[bi][0])
    eb.tail = tuple(float(c) for c in BONES[bi][1])
    eb.use_deform = True
for bi, (name, parent) in enumerate(BONE_PARENTS):
    if parent:
        arm_data.edit_bones[name].parent = arm_data.edit_bones[parent]
bpy.ops.object.mode_set(mode="OBJECT")
obj.parent = arm_obj
mod = obj.modifiers.new("Armature", "ARMATURE")
mod.object = arm_obj
bpy.ops.wm.save_as_mainfile(filepath=OUT)
print("ASSEMBLED", json.dumps({"verts": len(P), "faces": len(FACES),
                               "params": len(NAMES), "out": OUT}))
