#!/usr/bin/env python3
# A2 gate harness: extract the Python builder of record's own
# arrays (basis, calibrated deltas, full weight wall) by
# executing its geometry + weights + calibration prefix
# read-only, and write them as a BABPDUMP1 dump — the same
# format `tessitura bab-build` emits — so the bend battery
# can be run against blends assembled from either builder's
# arrays by the identical assembler.
#
# Faithfulness control, built in: the extracted arrays are
# compared against the npz dump of record array by array.
# basis / wval / faces / widx must be byte-identical. The
# deltas may differ only in the f32-denormal class: the
# record was produced under Blender's bundled numpy, whose
# f64->f32 cast flushes denormals to signed zero; a
# denormal-preserving cast (system numpy, Rust) keeps them.
# Proven on the extraction of record: 2,237 entries, record
# side all exactly 0.0, extraction side all denormal
# (max 1.12e-38), and a sign-preserving flush makes the
# delta bytes identical and the builder-formula content
# hash equal the hash of record (b0d9bc18...). Any other
# divergence exits non-zero.
#
# Usage: python3 tools/bab_py_dump.py <out.babpdump> <gains.json>
import hashlib
import json
import os
import sys
import types

import numpy as np

SEAT = os.path.expanduser("~/.local/share/pax/buildabod-cleanroom-20261204")
HASH_OF_RECORD = "b0d9bc18918cd6ce21478624faa1ddfe9304971fffbfb1c78cd912e179b0f166"


def main():
    out_path, gains_path = sys.argv[1], sys.argv[2]
    census = os.path.join(SEAT, "census", "census_ref.json")
    builder_src = open(os.path.join(SEAT, "builder", "builder.py")).read()
    assert builder_src.rstrip().endswith("main()")
    src = builder_src.rstrip()[: -len("main()")]

    # bpy is touched only inside assemble()/main(), which this
    # extraction never calls; a bare module satisfies the import.
    sys.modules.setdefault("bpy", types.ModuleType("bpy"))
    sys.argv = ["builder.py", "--", census, "unused.blend", "unused.npz"]
    sys.path.insert(0, os.path.join(SEAT, "gates"))
    os.chdir(SEAT)
    ns = {"__name__": "bab_builder_oracle"}
    exec(compile(src, "builder.py", "exec"), ns)

    P, faces, comp_faces, M = ns["build_geometry"]()
    faces = ns["fix_winding"](P, faces, comp_faces)
    W = ns["build_weights"](P, M)
    rules = ns["make_rules"]()
    gains, deltas, notes = ns["calibrate"](P, M, rules)

    names = list(ns["SIG"].keys())
    D = np.stack([deltas[n] for n in names]).astype(np.float32)
    wall = np.stack([W[n] for n in ns["BONE_NAMES"]], axis=1)
    order = np.argsort(-wall, axis=1)[:, :3]
    widx = order.astype(np.int16)
    wval = np.take_along_axis(wall, order, axis=1).astype(np.float32)
    fpad = np.full((len(faces), 4), -1, dtype=np.int32)
    for i, f in enumerate(faces):
        fpad[i, : len(f)] = f
    uv = np.stack([M["u"], M["v"]], axis=1)
    bones = np.array([[b[2], b[3]] for b in ns["BONES"]], dtype=np.float64)

    h = hashlib.sha256()
    h.update(P.tobytes())
    h.update(D.tobytes())
    h.update(wval.tobytes())
    h.update(fpad.tobytes())
    print("PY_BUILDER_HASH_RAW", h.hexdigest())

    z = np.load(os.path.join(SEAT, "out", "builder_dump.npz"))
    ok = True
    for label, mine, ref in (("basis", P, z["basis"]),
                             ("wval", wval, z["wval"]),
                             ("faces", fpad, z["faces"]),
                             ("widx", widx, z["widx"])):
        same = mine.tobytes() == ref.tobytes()
        print(f"ARRAY {label} byte-identical: {same}")
        ok = ok and same
    neq = D != z["deltas"]
    n_neq = int(neq.sum())
    if n_neq:
        a, b = D[neq], z["deltas"][neq]
        min_normal = np.float32(2.0) ** -126
        denormal_only = bool((b == 0).all()) and bool((np.abs(a) < min_normal).all())
        print(f"ARRAY deltas mismatches: {n_neq}, all in the "
              f"denormal-flush class: {denormal_only} "
              f"(max |extracted| {float(np.abs(a).max()):.3e})")
        ok = ok and denormal_only
        flushed = np.where(np.abs(D) < min_normal,
                           np.copysign(np.float32(0), D), D)
    else:
        flushed = D
        print("ARRAY deltas byte-identical: True")
    h2 = hashlib.sha256()
    h2.update(P.tobytes())
    h2.update(flushed.tobytes())
    h2.update(wval.tobytes())
    h2.update(fpad.tobytes())
    print("PY_BUILDER_HASH_FLUSHED", h2.hexdigest())
    if h2.hexdigest() != HASH_OF_RECORD:
        print("FAIL flushed hash != hash of record")
        ok = False
    if not ok:
        print("FAIL extraction is not faithful to the dump of record")
        return 1

    with open(out_path, "wb") as f:
        f.write(b"BABPDUMP1")
        f.write(len(P).to_bytes(4, "little"))
        f.write(len(faces).to_bytes(4, "little"))
        f.write(len(names).to_bytes(4, "little"))
        f.write(P.astype("<f8").tobytes())
        f.write(D.astype("<f4").tobytes())
        for name in names:
            nb = name.encode()
            f.write(len(nb).to_bytes(2, "little"))
            f.write(nb)
        f.write(widx.astype("<i2").tobytes())
        f.write(wval.astype("<f4").tobytes())
        f.write(fpad.astype("<i4").tobytes())
        f.write(uv.astype("<f8").tobytes())
        f.write(wall.astype("<f8").tobytes())
        f.write(bones.astype("<f8").tobytes())
    json.dump({n: float(gains[n]) for n in names}, open(gains_path, "w"), indent=1)
    print("PY_BUILDER_NOTES", json.dumps(notes))
    print(f"wrote {out_path}: {len(P)} verts, {len(faces)} faces, {len(names)} params")
    return 0


if __name__ == "__main__":
    sys.exit(main())
