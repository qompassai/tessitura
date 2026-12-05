#!/usr/bin/env python3
"""A1 equivalence gate: a Rust `bab-dump` against the BaB builder
of record (B2), per the absorption record §A1.0 (pre-registered
bands, stated there before any comparison ran).

Usage:
    bab_dump_diff.py <rust_dump.bin>
    bab_dump_diff.py <rust_dump.bin> --tamper basis|faces|wall --expect-fail <array>

The reference side is the gated BaB programme's dump of record
(`builder_dump.npz` in the seat's out/), re-verified here against
its own content hash, plus the builder's full weight wall,
recovered by executing B2's own geometry prefix (its source up
to the parameters section, read-only, `bpy` stubbed). The wall
extraction is trusted only after a faithfulness control: the
prefix's basis and faces must equal the dump of record bitwise,
and its derived top-3 must equal the dump's widx/wval bitwise.

Bands (§A1.0): counts exact; basis <= 1e-9 m; uv <= 1e-9;
faces exact; wval <= 1e-6; wall <= 1e-9; topology 0 boundary /
0 non-manifold edges on both sides. For widx, §A1.0's
canonicalisation criterion proved unsound under measurement
(record §A1.1: numpy's unstable argsort fills zero-valued ranks
from a 17-way tie at exactly 0.0, so the selected index set is
a sort artefact, not geometry); the corrected criterion applied
here is that every named index carries exactly its rank's value
in the bitwise-compared wall, checked on both dumps.

Exit 0: equivalence holds — or, with --expect-fail, the dump was
refused naming the expected array (the positive control).
Exit 1: divergence, or the instrument itself failed.
"""

import hashlib
import json
import struct
import sys
import types
from pathlib import Path

import numpy as np

SEAT = Path("/home/phaedrus/.local/share/pax/buildabod-cleanroom-20261204")
BUILDER = SEAT / "builder" / "builder.py"
NPZ = SEAT / "out" / "builder_dump.npz"
MANIFEST = Path(
    "/home/phaedrus/.GH/Qompass/tessitura/oracle/bab-manifest.json"
)

BASIS_BAND = 1e-9
UV_BAND = 1e-9
WALL_BAND = 1e-9
WVAL_BAND = 1e-6


def fail_instrument(msg):
    print(f"INSTRUMENT FAILURE: {msg}")
    sys.exit(1)


def read_rust_dump(path, tamper=None):
    data = bytearray(Path(path).read_bytes())
    if data[:8] != b"BABDUMP1":
        fail_instrument(f"{path}: bad magic")
    nv, nf, nb = struct.unpack_from("<III", data, 8)
    off = {"basis": 20}
    off["faces"] = off["basis"] + nv * 24
    off["widx"] = off["faces"] + nf * 16
    off["wval"] = off["widx"] + nv * 6
    off["uv"] = off["wval"] + nv * 12
    off["wall"] = off["uv"] + nv * 16
    total = off["wall"] + nv * nb * 8
    if total != len(data):
        fail_instrument(f"{path}: {len(data)} bytes, layout wants {total}")
    if tamper == "basis":
        v = struct.unpack_from("<d", data, off["basis"])[0]
        struct.pack_into("<d", data, off["basis"], v + 1e-6)
    elif tamper == "faces":
        v = struct.unpack_from("<i", data, off["faces"])[0]
        struct.pack_into("<i", data, off["faces"], v + 1)
    elif tamper == "wall":
        v = struct.unpack_from("<d", data, off["wall"])[0]
        struct.pack_into("<d", data, off["wall"], v + 1e-6)
    buf = bytes(data)
    return {
        "nv": nv,
        "nf": nf,
        "nb": nb,
        "basis": np.frombuffer(buf, "<f8", nv * 3, off["basis"]).reshape(nv, 3),
        "faces": np.frombuffer(buf, "<i4", nf * 4, off["faces"]).reshape(nf, 4),
        "widx": np.frombuffer(buf, "<i2", nv * 3, off["widx"]).reshape(nv, 3),
        "wval": np.frombuffer(buf, "<f4", nv * 3, off["wval"]).reshape(nv, 3),
        "uv": np.frombuffer(buf, "<f8", nv * 2, off["uv"]).reshape(nv, 2),
        "wall": np.frombuffer(buf, "<f8", nv * nb, off["wall"]).reshape(nv, nb),
    }


def builder_wall():
    """Execute B2's own geometry prefix (read-only) and return
    (basis, faces_padded, wall, bone_names)."""
    manifest = json.loads(MANIFEST.read_text())
    entry = next(e for e in manifest["entries"] if e["oracle"] == "B2")
    digest = hashlib.sha256(BUILDER.read_bytes()).hexdigest()
    if digest != entry["sha256"]:
        fail_instrument(
            f"builder of record sha256 {digest} != manifest {entry['sha256']}"
        )
    lines = BUILDER.read_text().splitlines(keepends=True)
    cut = next(
        i
        for i, line in enumerate(lines)
        if line.startswith("# ---") and "parameters" in line
    )
    prefix = "".join(lines[:cut])
    sys.modules.setdefault("bpy", types.ModuleType("bpy"))
    sys.path.insert(0, str(SEAT / "gates"))
    sys.path.insert(0, str(SEAT))
    argv = sys.argv
    sys.argv = ["builder.py", "--", "census.json", "out.blend", "out.npz"]
    try:
        ns = {}
        exec(compile(prefix, str(BUILDER), "exec"), ns)
        P, faces, comp_faces, M = ns["build_geometry"]()
        faces = ns["fix_winding"](P, faces, comp_faces)
        W = ns["build_weights"](P, M)
    finally:
        sys.argv = argv
    wall = np.stack([W[n] for n in ns["BONE_NAMES"]], axis=1)
    fpad = np.full((len(faces), 4), -1, dtype=np.int32)
    for i, f in enumerate(faces):
        fpad[i, : len(f)] = f
    return P, fpad, wall, list(ns["BONE_NAMES"])


def edge_census(faces_padded):
    counts = {}
    for row in faces_padded:
        idx = [int(v) for v in row if v >= 0]
        for k in range(len(idx)):
            a, b = idx[k], idx[(k + 1) % len(idx)]
            key = (a, b) if a < b else (b, a)
            counts[key] = counts.get(key, 0) + 1
    boundary = sum(1 for c in counts.values() if c == 1)
    non_manifold = sum(1 for c in counts.values() if c > 2)
    return boundary, non_manifold


def illegitimate_ranks(widx, wval, wall):
    """Ranks whose named index does not carry exactly that
    rank's value in the wall — the sound widx criterion of
    record §A1.1 (see the module docstring)."""
    bad = 0
    for i in range(len(widx)):
        for r in range(3):
            if np.float32(wall[i][widx[i][r]]) != wval[i][r]:
                bad += 1
    return bad


def main():
    args = sys.argv[1:]
    expect_fail = None
    tamper = None
    positional = []
    i = 0
    while i < len(args):
        if args[i] == "--expect-fail":
            expect_fail = args[i + 1]
            i += 2
        elif args[i] == "--tamper":
            tamper = args[i + 1]
            i += 2
        else:
            positional.append(args[i])
            i += 1
    if len(positional) != 1:
        print(__doc__)
        return 2
    rust = read_rust_dump(positional[0], tamper)

    # Reference of record, re-verified against its own hash.
    npz = np.load(NPZ)
    h = hashlib.sha256()
    for key in ("basis", "deltas", "wval", "faces"):
        h.update(npz[key].tobytes())
    print(f"npz of record: {NPZ}")
    print(f"npz content hash (basis|deltas|wval|faces): {h.hexdigest()}")
    ref = {
        "basis": npz["basis"],
        "faces": npz["faces"],
        "widx": npz["widx"],
        "wval": npz["wval"],
        "uv": npz["uv"],
    }
    bone_names = [str(n) for n in npz["bone_names"]]

    # Wall extraction + its faithfulness control.
    P, fpad, wall_ref, wall_bones = builder_wall()
    if wall_bones != bone_names:
        fail_instrument("bone order differs between builder and npz")
    if not np.array_equal(P, ref["basis"]):
        fail_instrument("wall harness basis != npz basis (bitwise)")
    if not np.array_equal(fpad, ref["faces"]):
        fail_instrument("wall harness faces != npz faces (bitwise)")
    order = np.argsort(-wall_ref, axis=1)[:, :3]
    widx_h = order.astype(np.int16)
    wval_h = np.take_along_axis(wall_ref, order, axis=1).astype(np.float32)
    if not np.array_equal(widx_h, ref["widx"]) or not np.array_equal(
        wval_h, ref["wval"]
    ):
        fail_instrument("wall harness top-3 != npz widx/wval (bitwise)")
    print("wall harness faithfulness control: PASS (bitwise vs npz)")

    results = []

    def check(name, ok, detail):
        results.append((name, ok))
        print(f"{name:<8} {'PASS' if ok else 'FAIL'}  {detail}")

    check(
        "counts",
        (rust["nv"], rust["nf"], rust["nb"])
        == (len(ref["basis"]), len(ref["faces"]), len(bone_names)),
        f"rust {rust['nv']}v/{rust['nf']}f/{rust['nb']}b vs "
        f"record {len(ref['basis'])}v/{len(ref['faces'])}f/{len(bone_names)}b",
    )
    d = float(np.abs(rust["basis"] - ref["basis"]).max())
    check("basis", d <= BASIS_BAND, f"max|delta| = {d:.3e} (band {BASIS_BAND:.0e})")
    mism = int((rust["faces"] != ref["faces"]).sum())
    check("faces", mism == 0, f"{mism} mismatched entries (exact)")
    d = float(np.abs(rust["uv"] - ref["uv"]).max())
    check("uv", d <= UV_BAND, f"max|delta| = {d:.3e} (band {UV_BAND:.0e})")
    d = float(
        np.abs(rust["wval"].astype(np.float64) - ref["wval"].astype(np.float64)).max()
    )
    check("wval", d <= WVAL_BAND, f"max|delta| = {d:.3e} (band {WVAL_BAND:.0e})")
    d = float(np.abs(rust["wall"] - wall_ref).max())
    check("wall", d <= WALL_BAND, f"max|delta| = {d:.3e} (band {WALL_BAND:.0e})")

    raw_diff_rows = sum(
        1
        for i in range(len(ref["widx"]))
        if not np.array_equal(rust["widx"][i], ref["widx"][i])
    )
    rust_bad = illegitimate_ranks(rust["widx"], rust["wval"], wall_ref)
    ref_bad = illegitimate_ranks(ref["widx"], ref["wval"], wall_ref)
    check(
        "widx",
        rust_bad == 0 and ref_bad == 0,
        f"every named index carries its rank's value exactly "
        f"(violations: rust {rust_bad}, record {ref_bad}); "
        f"{raw_diff_rows} raw tie-selection rows at exactly-equal values",
    )

    rb, rm = edge_census(rust["faces"])
    pb, pm = edge_census(ref["faces"])
    check(
        "topology",
        (rb, rm) == (0, 0) and (pb, pm) == (0, 0),
        f"rust {rb} boundary / {rm} non-manifold; "
        f"record {pb} boundary / {pm} non-manifold",
    )

    failed = [name for name, ok in results if not ok]
    if expect_fail is not None:
        if failed and expect_fail in failed:
            print(
                f"CONTROL OK: dump refused, naming {expect_fail} "
                f"(failed arrays: {', '.join(failed)})"
            )
            return 0
        print(
            f"CONTROL FAILED: expected a refusal naming {expect_fail}, "
            f"failed arrays: {failed or 'none'}"
        )
        return 1
    if failed:
        print(f"VERDICT: FAIL (arrays: {', '.join(failed)})")
        return 1
    print("VERDICT: PASS — Rust port equivalent to the builder of record")
    return 0


if __name__ == "__main__":
    sys.exit(main())
