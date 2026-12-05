#!/usr/bin/env python3
# A4 gate harness (absorption record SS A4.0): the
# two-resolution consistency gate for the native ~22k
# density profile, run mechanically.
#
# Order of operations is the gate discipline:
#   0. Verify the oracle pins (B1 census, B2 builder) by hash.
#   1. Cage derive twice (twin-run byte identity); freeze the
#      gains AS TRANSPORTED by the gains file (SS A4.0
#      correction: the JSON transport shifts 7 gains by 1 ulp
#      and is a fixed point thereafter — the frozen hash is
#      the apply build's, admitted after the fixed-point
#      check); cage apply dumps byte-identical to the derive.
#   2. The 22k candidate: apply the FROZEN cage gains at the
#      d22k profile. Admittance predicate: profile == d22k
#      AND gains source == apply AND gains hash == the frozen
#      cage hash. Twin 22k builds byte-identical.
#   3. Controls: C-A4-2 — a gains set re-derived at 22k is
#      REFUSED by the predicate, naming the gains hash.
#      C-A4-1 — a tampered density block (main_ring 73 under
#      profile d22k) is refused by validate-bab naming
#      $.sampling.main_ring; an unknown profile is refused
#      naming $.sampling.profile.
#   4. Consistency: (a) basis landmarks cage vs 22k within
#      max(2 mm, 1%) per scalar (Rust instrument, REF_FRAME;
#      the cage signatures of this run are first checked
#      against A2's recorded bld_sig table); (b) all 51
#      parameter signatures at 22k within max(10%, 1e-4 m)
#      of their cage values, every parameter outside band
#      named. (a)/(b) are measured on a COMMON z-sampling
#      per SS A4.0 correction 2 (the instrument's windowed
#      extrema are z-sampling statistics; the unrestricted
#      readings are carried in the report as the quantified
#      bias). (c) census at 22k (0 boundary / 0 non-manifold,
#      weight sums 1 within 1e-9, 1..4 influences, entropy
#      mean within 0.02 of the cage mean) and the bend
#      battery: flex_deg gated (a pose quantity); bend.py's
#      percentile/count statistics and the flipped-area
#      share are tessellation estimators (SS A4.0
#      correction 3 + addendum), reported ungated with a
#      four-sampling convergence sweep; the class verdict
#      is taken in the record. Seat instruments unmodified.
#   5. The A3 head seat at the d22k profile: all 13 gates
#      PASS, read back from the seat report itself.
#
# The 44+7 parity verdict set is a CAGE verdict set and is
# NOT re-run here as a 22k table (SS A4.0 gate (d)).
#
# Usage: python3 tools/bab_density_gate.py <tessitura-binary> <blender-binary> <report.json>
import hashlib
import json
import os
import re
import struct
import subprocess
import sys
import tempfile

import numpy as np

SEAT = os.path.expanduser("~/.local/share/pax/buildabod-cleanroom-20261204")
A3 = os.path.join(SEAT, "a3")
TOOLS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TOOLS)
HEIR = ("/home/phaedrus/.local/share/pax/desperado-25d-spike-20261204"
        "/heir/work/heir_spec.json")
CENSUS = os.path.join(SEAT, "census", "census_ref.json")
PINS = {
    "B1 census": (CENSUS, "102fdbabaac8ccb682e69a97737103ddfc96ceb7a6a1d03b24e2fbd3983893df"),
    "B2 builder": (os.path.join(SEAT, "builder", "builder.py"),
                   "59507c57b3e4b75ae9aa98d131ade572efabc853dd38ce385974c58f1e1eb2a0"),
}
JOINTS = ["forearm.L", "shin.L", "thigh.L", "upperarm.L"]
BANDS = ["ankle", "calf", "knee", "midthigh", "hip", "waist",
         "underbust", "bust", "shoulder", "neck"]
SIDES = ["calf_L", "calf_R", "knee_L", "knee_R", "midthigh_L", "midthigh_R"]

failures = []
report = {"format": "bab-density-gate/1", "checks": []}


def check(cond, label, detail=""):
    print(("PASS " if cond else "FAIL ") + label + ((" :: " + detail) if detail else ""))
    report["checks"].append({"check": label, "pass": bool(cond), "detail": detail})
    if not cond:
        failures.append(label)


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        h.update(f.read())
    return h.hexdigest()


def run(cmd, expect_ok=True):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if expect_ok and r.returncode != 0:
        print("COMMAND FAILED", cmd)
        print(r.stdout[-3000:])
        print(r.stderr[-3000:])
        raise SystemExit(2)
    return r


# ---------------------------------------------------------------- dumps
def write_meas(path, basis, names, deltas_f32):
    with open(path, "wb") as f:
        f.write(b"BABMEAS1")
        f.write(struct.pack("<I", len(basis)))
        f.write(np.asarray(basis, dtype="<f8").tobytes())
        f.write(struct.pack("<I", len(names)))
        for i, name in enumerate(names):
            nb = name.encode()
            f.write(struct.pack("<H", len(nb)))
            f.write(nb)
            f.write(np.asarray(deltas_f32[i], dtype="<f4").tobytes())


def read_param_dump(path, full=False):
    data = open(path, "rb").read()
    pos = 0

    def take(n):
        nonlocal pos
        out = data[pos:pos + n]
        pos += n
        return out

    assert take(9) == b"BABPDUMP1", "not a BABPDUMP1"
    n, n_faces, n_params = struct.unpack("<III", take(12))
    basis = np.frombuffer(take(n * 24), dtype="<f8").reshape(n, 3).copy()
    deltas = np.frombuffer(take(n_params * n * 12), dtype="<f4").reshape(n_params, n, 3).copy()
    names = []
    for _ in range(n_params):
        ln = struct.unpack("<H", take(2))[0]
        names.append(take(ln).decode())
    if not full:
        return {"n": n, "n_faces": n_faces, "basis": basis, "names": names, "deltas": deltas}
    take(n * 6)   # widx
    take(n * 12)  # wval
    faces = np.frombuffer(take(n_faces * 16), dtype="<i4").reshape(n_faces, 4).copy()
    take(n * 16)  # uv
    wall = np.frombuffer(take(n * 19 * 8), dtype="<f8").reshape(n, 19).copy()
    return {"n": n, "n_faces": n_faces, "basis": basis, "names": names,
            "deltas": deltas, "faces": faces, "wall": wall}


def sig_table():
    """The SIG map, extracted mechanically from bab_spec.rs
    (the dialect of record), never hand-copied."""
    src = open(os.path.join(REPO, "crates", "tessitura-core", "src", "bab_spec.rs")).read()
    out = {}
    for name, lm in re.findall(r'\("([A-Za-z0-9]+)", Sig::Lm\("([A-Za-z_0-9]+)"\)\)', src):
        out[name] = ("lm", lm)
    for name in re.findall(r'\("([A-Za-z0-9]+)", Sig::MaxDisp\)', src):
        out[name] = ("maxdisp", None)
    return out


def signature(meas, name, sig):
    kind, lm = sig
    if kind == "lm":
        return meas["deltas"][name]["landmark_deltas"][lm]
    return meas["deltas"][name]["maxdisp"]


def parse_build_output(text):
    out = {}
    for line in text.splitlines():
        if line.startswith("RUST_BUILDER_HASH "):
            out["hash"] = line.split(" ", 1)[1].strip()
        elif line.startswith("RUST_BUILDER_SAMPLING "):
            out["sampling"] = dict(
                kv.split("=", 1) for kv in line.split(" ", 1)[1].split()
            )
        elif line.startswith("RUST_BUILDER_GAINS_SOURCE "):
            out["source"] = line.split(" ", 1)[1].strip()
        elif line.startswith("RUST_BUILDER_GAINS_HASH "):
            out["gains_hash"] = line.split(" ", 1)[1].strip()
        elif line.startswith("RUST_BUILDER_COUNTS "):
            out["counts"] = dict(
                kv.split("=", 1) for kv in line.split(" ", 1)[1].split()
            )
    return out


def admitted(meta, frozen_hash):
    """The A4 admittance predicate (SS A4.0): a 22k build is
    a gate candidate only if it carries the d22k profile,
    the apply source, and the frozen cage gains hash.
    Returns the list of failing conditions (empty = admitted)
    so a refusal names every defect it carries."""
    fails = []
    if meta.get("sampling", {}).get("profile") != "d22k":
        fails.append("sampling profile is not d22k")
    if meta.get("source") != "apply":
        fails.append("gains source is not apply")
    if meta.get("gains_hash") != frozen_hash:
        fails.append(f"gains_hash {meta.get('gains_hash')} != frozen cage gains hash {frozen_hash}")
    return fails


def expected_counts(main_rows_tables=(13, 16), arm_rows=14, levels=3, ring=72, arm_ring=30):
    rows = lambda n: (n - 1) * (2 ** levels) + 1
    main = rows(main_rows_tables[0]) + rows(main_rows_tables[1])
    arm = rows(arm_rows)
    verts = main * ring + 2 + 2 * (arm * arm_ring + 2)
    faces = (main - 1) * ring + 2 * ring + 2 * ((arm - 1) * arm_ring + 2 * arm_ring)
    return verts, faces


def edge_census(faces_padded):
    counts = {}
    for row in faces_padded:
        idx = [int(v) for v in row if v >= 0]
        for k in range(len(idx)):
            a, b = idx[k], idx[(k + 1) % len(idx)]
            key = (a, b) if a < b else (b, a)
            counts[key] = counts.get(key, 0) + 1
    boundary = sum(1 for c in counts.values() if c == 1)
    nonmanifold = sum(1 for c in counts.values() if c > 2)
    return boundary, nonmanifold


def entropy_stats(wall):
    nz = wall[wall > 0.0]
    ent = np.zeros(wall.shape[0])
    for i in range(wall.shape[0]):
        w = wall[i][wall[i] > 0.0]
        ent[i] = float(-(w * np.log2(w)).sum())
    return {"mean": float(ent.mean()), "p95": float(np.percentile(ent, 95)),
            "max": float(ent.max()), "nonzero_weights": int(len(nz))}


def main():
    binary, blender, report_path = sys.argv[1], sys.argv[2], sys.argv[3]
    tmp = tempfile.mkdtemp(prefix="bab-a4-")

    # 0. Canon pins.
    for name, (path, want) in PINS.items():
        got = sha256_of(path)
        check(got == want, f"pin {name}", f"{path} sha256 {got[:12]}...")

    sigs = sig_table()
    check(len(sigs) == 51, "SIG map extracted from bab_spec.rs", f"{len(sigs)} parameters")

    # 1. Cage derive (twin) + freeze + cage apply.
    frozen_gains = os.path.join(tmp, "gains_cage.json")
    cage1 = os.path.join(tmp, "cage1.bin")
    cage2 = os.path.join(tmp, "cage2.bin")
    r1 = run([binary, "bab-build", "--census", CENSUS, "--gains-out", frozen_gains, cage1])
    r2 = run([binary, "bab-build", "--census", CENSUS, cage2])
    m1, m2 = parse_build_output(r1.stdout), parse_build_output(r2.stdout)
    check(open(cage1, "rb").read() == open(cage2, "rb").read(),
          "cage derive twin-run byte identity")
    derive_hash = m1["gains_hash"]
    check(m1["source"] == "derive" and m2["gains_hash"] == derive_hash,
          "cage derive reports source=derive and a stable gains hash", derive_hash)
    # The frozen gains of record are the gains AS TRANSPORTED
    # by the gains file (SS A4.0 correction, 2026-12-04: the
    # JSON transport shifts 7 gains by 1 ulp and is a fixed
    # point thereafter). The frozen hash is the apply build's
    # hash, admitted after the fixed-point check.
    cage_apply = os.path.join(tmp, "cage_apply.bin")
    gains_reemitted = os.path.join(tmp, "gains_cage_reemitted.json")
    ra = run([binary, "bab-build", "--gains", frozen_gains,
              "--gains-out", gains_reemitted, cage_apply])
    ma = parse_build_output(ra.stdout)
    check(open(cage_apply, "rb").read() == open(cage1, "rb").read(),
          "cage apply from the frozen gains file is byte-identical to the derive dump")
    frozen_hash = ma["gains_hash"]
    cage_apply2 = os.path.join(tmp, "cage_apply2.bin")
    ra2 = run([binary, "bab-build", "--gains", gains_reemitted, cage_apply2])
    ma2 = parse_build_output(ra2.stdout)
    check(ma2["gains_hash"] == frozen_hash
          and open(cage_apply2, "rb").read() == open(cage1, "rb").read(),
          "gains transport is a fixed point (re-emitted file re-applies to the same hash)",
          f"derive-internal hash {derive_hash}, frozen transported hash {frozen_hash}")
    report["derive_gains_hash"] = derive_hash
    report["frozen_cage_gains_hash"] = frozen_hash
    report["cage_content_hash"] = m1["hash"]

    # 2. The 22k candidate: frozen gains applied at d22k.
    d1 = os.path.join(tmp, "d22k_1.bin")
    d2 = os.path.join(tmp, "d22k_2.bin")
    rd1 = run([binary, "bab-build", "--gains", frozen_gains, "--density", "d22k", d1])
    rd2 = run([binary, "bab-build", "--gains", frozen_gains, "--density", "d22k", d2])
    md1, md2 = parse_build_output(rd1.stdout), parse_build_output(rd2.stdout)
    adm_fails = admitted(md1, frozen_hash)
    check(not adm_fails, "22k candidate admitted (profile d22k, source apply, frozen gains hash)",
          "; ".join(adm_fails) if adm_fails else "admitted")
    check(open(d1, "rb").read() == open(d2, "rb").read() and md1["hash"] == md2["hash"],
          "22k twin builds byte-identical")
    report["d22k_content_hash"] = md1["hash"]
    dump22 = read_param_dump(d1, full=True)
    dump_cage = read_param_dump(cage1, full=True)
    ev, ef = expected_counts()
    check((dump22["n"], dump22["n_faces"]) == (ev, ef) == (22002, 22128),
          "22k counts exact (formula and dump agree)",
          f"verts={dump22['n']} faces={dump22['n_faces']}")
    check(dump22["names"] == dump_cage["names"] and len(dump22["names"]) == 51,
          "22k dump carries the 51 parameters in order")

    # 3. Controls.
    rederived = os.path.join(tmp, "gains_22k_rederived.json")
    dctl = os.path.join(tmp, "d22k_derived.bin")
    rc = run([binary, "bab-build", "--census", CENSUS, "--density", "d22k",
              "--gains-out", rederived, dctl])
    mc = parse_build_output(rc.stdout)
    ctl_fails = admitted(mc, frozen_hash)
    check(any("gains_hash" in f for f in ctl_fails),
          "C-A4-2 re-derived-at-22k gains refused by the predicate, naming the gains hash",
          "; ".join(ctl_fails))
    spec22 = os.path.join(tmp, "spec22k.json")
    run([binary, "bab-spec", "--density", "d22k", spec22])
    rv = run([binary, "validate-bab", spec22], expect_ok=False)
    check(rv.returncode == 0, "C-A4-1 base: the d22k neutral spec validates")
    doc = json.load(open(spec22))
    doc["sampling"]["main_ring"] = 73
    tampered = os.path.join(tmp, "spec_tampered.json")
    json.dump(doc, open(tampered, "w"))
    rt = run([binary, "validate-bab", tampered], expect_ok=False)
    check(rt.returncode != 0 and "$.sampling.main_ring" in (rt.stdout + rt.stderr),
          "C-A4-1 tampered density block refused naming $.sampling.main_ring")
    doc = json.load(open(spec22))
    doc["sampling"]["profile"] = "dense"
    unknown = os.path.join(tmp, "spec_unknown_profile.json")
    json.dump(doc, open(unknown, "w"))
    ru = run([binary, "validate-bab", unknown], expect_ok=False)
    check(ru.returncode != 0 and "$.sampling.profile" in (ru.stdout + ru.stderr),
          "C-A4-1 unknown density profile refused naming $.sampling.profile")

    # 4a/4b. Landmarks + signatures (Rust instrument).
    meas_cage = os.path.join(tmp, "meas_cage.bin")
    meas_22 = os.path.join(tmp, "meas_22k.bin")
    write_meas(meas_cage, dump_cage["basis"], dump_cage["names"], dump_cage["deltas"])
    write_meas(meas_22, dump22["basis"], dump22["names"], dump22["deltas"])
    out_cage = os.path.join(tmp, "lm_cage.json")
    out_22 = os.path.join(tmp, "lm_22k.json")
    run([binary, "bab-landmarks", meas_cage, out_cage])
    run([binary, "bab-landmarks", meas_22, out_22])
    lm_cage = json.load(open(out_cage))
    lm_22 = json.load(open(out_22))
    # Common z-sampling (SS A4.0 correction 2): the 22k body
    # restricted to verts whose basis z lies on a cage
    # z-level. Gates (a)/(b) read THIS report against the
    # cage's; the unrestricted report above stands in the
    # record as the quantified instrument bias.
    cz = np.unique(dump_cage["basis"][:, 2])
    z22 = dump22["basis"][:, 2]
    sidx = np.clip(np.searchsorted(cz, z22), 0, len(cz) - 1)
    zmask = np.abs(cz[sidx] - z22) < 1e-9
    meas_22r = os.path.join(tmp, "meas_22k_restricted.bin")
    write_meas(meas_22r, dump22["basis"][zmask], dump22["names"],
               dump22["deltas"][:, zmask])
    out_22r = os.path.join(tmp, "lm_22k_restricted.json")
    run([binary, "bab-landmarks", meas_22r, out_22r])
    lm_22r = json.load(open(out_22r))
    report["z_restriction"] = {
        "cage_z_levels": int(len(cz)),
        "d22k_verts_kept": int(zmask.sum()),
        "d22k_verts_total": int(len(z22)),
    }
    lm_22u = lm_22  # unrestricted readings: the bias record
    lm_22 = lm_22r  # gates (a)/(b) read the common-sampling report

    # Instrument check: this run's cage signatures vs A2's
    # recorded bld_sig table (gates_report.json).
    grec = json.load(open(os.path.join(SEAT, "gates", "gates_report.json")))
    worst = 0.0
    for row in grec["parity"]:
        s = signature(lm_cage, row["param"], sigs[row["param"]])
        # The record's signature field: bld_sig for landmark
        # signatures, bld_maxdisp for maxdisp signatures.
        recorded = row["bld_sig"] if sigs[row["param"]][0] == "lm" else row["bld_maxdisp"]
        worst = max(worst, abs(s - recorded))
    check(worst <= 0.002, "cage signatures of this run match A2's recorded bld_sig/bld_maxdisp",
          f"worst |delta| {worst:.6f} m over 51 parameters")

    # (a) basis landmarks.
    rows_a = []
    bad_a = []
    bc, b2 = lm_cage["basis"], lm_22["basis"]
    for key in ("height", "bbox_width", "bbox_depth"):
        rows_a.append((key, bc[key], b2[key]))
    for band in BANDS:
        for field in ("width", "depth", "cx", "cy"):
            x, y = bc["bands"].get(band), b2["bands"].get(band)
            rows_a.append((f"{band}.{field}",
                           None if x is None else x[field],
                           None if y is None else y[field]))
    for side in SIDES:
        for field in ("width", "depth", "cx"):
            x, y = bc["sides"].get(side), b2["sides"].get(side)
            rows_a.append((f"{side}.{field}",
                           None if x is None else x[field],
                           None if y is None else y[field]))
    for name, vc, v2 in rows_a:
        if vc is None or v2 is None:
            bad_a.append(f"{name}: absent on one side (cage={vc}, 22k={v2})")
        elif abs(v2 - vc) > max(0.002, 0.01 * abs(vc)):
            bad_a.append(f"{name}: cage {vc:.6f} vs 22k {v2:.6f} (band {max(0.002, 0.01 * abs(vc)):.6f})")
    check(not bad_a, "gate (a) basis landmarks within max(2 mm, 1%) per scalar (common z-sampling)",
          f"{len(rows_a)} scalars; " + ("; ".join(bad_a) if bad_a else "all within band"))
    # The unrestricted readings, carried as the quantified
    # instrument bias (SS A4.0 correction 2).
    bu = lm_22u["basis"]
    unrestr = {}
    for key in ("height", "bbox_width", "bbox_depth"):
        unrestr[key] = bu[key]
    for band in BANDS:
        unrestr[band] = bu["bands"].get(band)
    for side in SIDES:
        unrestr[side] = bu["sides"].get(side)
    report["landmarks_unrestricted_d22k_basis"] = unrestr
    report["landmarks"] = [
        {"scalar": n, "cage": vc, "d22k_common_z": v2,
         "delta": None if (vc is None or v2 is None) else v2 - vc}
        for n, vc, v2 in rows_a
    ]

    # (b) signatures.
    rows_b = []
    bad_b = []
    for name in dump_cage["names"]:
        sc = signature(lm_cage, name, sigs[name])
        s2 = signature(lm_22, name, sigs[name])
        s2u = signature(lm_22u, name, sigs[name])
        band = max(0.10 * abs(sc), 1e-4)
        ok = abs(s2 - sc) <= band
        rows_b.append({"param": name, "cage_sig": sc, "d22k_sig_common_z": s2,
                       "d22k_sig_unrestricted": s2u,
                       "delta": s2 - sc, "band": band, "within": ok})
        if not ok:
            bad_b.append(f"{name}: cage {sc:.6f} vs 22k {s2:.6f} (band {band:.6f})")
    check(not bad_b, "gate (b) all 51 signatures within max(10%, 1e-4 m) of cage (common z-sampling)",
          "; ".join(bad_b) if bad_b else "all within band")
    report["signatures"] = rows_b
    report["signatures_outside_band"] = [r["param"] for r in rows_b if not r["within"]]

    # 4c. Census at 22k (+ cage census in the same run).
    cens = {}
    for tag, dump in (("cage", dump_cage), ("d22k", dump22)):
        b, nm = edge_census(dump["faces"])
        wall = dump["wall"]
        sums = wall.sum(axis=1)
        infl = (wall > 0.0).sum(axis=1)
        cens[tag] = {
            "boundary_edges": b, "nonmanifold_edges": nm,
            "max_weight_sum_dev": float(np.abs(sums - 1.0).max()),
            "min_influences": int(infl.min()), "max_influences": int(infl.max()),
            "entropy": entropy_stats(wall),
        }
    report["census"] = cens
    c22 = cens["d22k"]
    check(c22["boundary_edges"] == 0 and c22["nonmanifold_edges"] == 0,
          "gate (c) 22k topology closed manifold",
          f"boundary={c22['boundary_edges']} nonmanifold={c22['nonmanifold_edges']}")
    check(c22["max_weight_sum_dev"] <= 1e-9 and 1 <= c22["min_influences"]
          and c22["max_influences"] <= 4,
          "gate (c) 22k weight hygiene",
          f"max sum dev {c22['max_weight_sum_dev']:.3e}, influences "
          f"{c22['min_influences']}..{c22['max_influences']}")
    check(abs(c22["entropy"]["mean"] - cens["cage"]["entropy"]["mean"]) <= 0.02,
          "gate (c) 22k entropy mean within 0.02 of the cage mean",
          f"cage {cens['cage']['entropy']['mean']:.4f} vs 22k {c22['entropy']['mean']:.4f} "
          f"(record cage 0.2592)")

    # 4c'. Bend battery, cage vs 22k, same session.
    def assemble(dump, tag):
        out = os.path.join(tmp, f"{tag}.blend")
        run([blender, "-b", "--disable-autoexec", "--python",
             os.path.join(TOOLS, "bab_assemble.py"), "--", dump, out])
        return out

    def bend(blend, tag):
        out = os.path.join(tmp, f"bend_{tag}.json")
        run([blender, "-b", "--disable-autoexec", blend, "--python",
             os.path.join(SEAT, "gates", "bend.py"), "--", "Body", "Armature",
             os.path.join(SEAT, "gates", "joints_builder.json"), out])
        return json.load(open(out))

    blend_cage = assemble(cage1, "cage")
    blend_22 = assemble(d1, "d22k")
    bend_cage = bend(blend_cage, "cage")
    bend_22 = bend(blend_22, "d22k")
    rows_bend = []
    bad_bend = []
    for j in JOINTS:
        a, b = bend_cage[j], bend_22[j]
        row = {"joint": j}
        for s in ("strain_mean", "strain_p95"):
            row[s] = {"cage": a[s], "d22k": b[s], "delta": b[s] - a[s]}
            if abs(b[s] - a[s]) > 0.10 * abs(a[s]):
                bad_bend.append(f"{j} {s}: cage {a[s]:.6f} vs 22k {b[s]:.6f}")
        row["strain_max"] = {"cage": a["strain_max"], "d22k": b["strain_max"]}
        row["flex_deg"] = {"cage": a["flex_deg"], "d22k": b["flex_deg"]}
        if abs(b["flex_deg"] - a["flex_deg"]) > 0.5:
            bad_bend.append(f"{j} flex_deg: cage {a['flex_deg']} vs 22k {b['flex_deg']}")
        row["flipped_tris"] = {"cage": a["flipped_tris"], "d22k": b["flipped_tris"]}
        if b["flipped_tris"] > a["flipped_tris"]:
            bad_bend.append(f"{j} flipped_tris: cage {a['flipped_tris']} vs 22k {b['flipped_tris']}")
        row["band_edges"] = {"cage": a["band_edges"], "d22k": b["band_edges"]}
        row["band_tris"] = {"cage": a["band_tris"], "d22k": b["band_tris"]}
        rows_bend.append(row)
    # The registered percentile/count bands are STRICKEN as
    # cross-density gates (SS A4.0 correction 3: population
    # statistics); their readings stand here ungated.
    report["bend_stricken_band_deviations"] = bad_bend
    report["bend"] = rows_bend

    # Bend, per SS A4.0 correction 3 + addendum: bend.py's
    # percentile/count statistics and the flipped-area
    # point estimate are tessellation estimators, reported
    # ungated; the mechanical bend gate is flex_deg (a pose
    # quantity). The class verdict is taken in the record
    # (SS A4.1) on this table plus the convergence sweep.
    def bend_area(blend, tag):
        out = os.path.join(tmp, f"bend_area_{tag}.json")
        run([blender, "-b", "--disable-autoexec", blend, "--python",
             os.path.join(TOOLS, "bab_bend_area.py"), "--", "Body", "Armature",
             os.path.join(SEAT, "gates", "joints_builder.json"), out])
        return json.load(open(out))

    area_cage = bend_area(blend_cage, "cage")
    area_22 = bend_area(blend_22, "d22k")
    rows_area = []
    bad_flex = []
    for j in JOINTS:
        a, b = area_cage[j], area_22[j]
        rows_area.append({"joint": j,
                          "cage_share": a["flipped_area_share"],
                          "d22k_share": b["flipped_area_share"],
                          "cage_band_area": a["band_area"],
                          "d22k_band_area": b["band_area"]})
        flex_dev = abs(bend_22[j]["flex_deg"] - bend_cage[j]["flex_deg"])
        if flex_dev > 0.5:
            bad_flex.append(f"{j}: flex_deg deviation {flex_dev}")
    check(not bad_flex, "gate (c) bend flex agreement (pose quantity)",
          "; ".join(bad_flex) if bad_flex else "flex exact at all four joints")
    report["bend_area"] = rows_area
    # Convergence sweep (SS A4.0 correction 3 addendum):
    # diagnostic samplings of the same frozen-gains field,
    # supplied as dumps via the environment (produced by a
    # temporary in-crate diagnostic; samplings and hashes
    # recorded here so the sweep is reproducible).
    conv = {}
    for env_key, label, tag in (("BAB_A4_DIAG_MID2", "(60,25,2)", "diag_mid2"),
                                ("BAB_A4_DIAG_MID3", "(96,40,3)", "diag_mid3")):
        path = os.environ.get(env_key)
        if path and os.path.exists(path):
            blend = assemble(path, tag)
            area = bend_area(blend, tag)
            conv[label] = {
                "dump_sha256": sha256_of(path),
                "shares": {j: area[j]["flipped_area_share"] for j in JOINTS},
            }
    if conv:
        report["bend_convergence"] = conv

    # 5. Head seat at d22k.
    seat_out = os.path.join(tmp, "seat22k.json")
    rs = run([binary, "bab-seat", "--factory", HEIR, "--density", "d22k",
              os.path.join(A3, "neutral-head.json"), seat_out], expect_ok=False)
    seat = json.load(open(seat_out))
    gate_rows = [{"gate": g["gate"], "pass": g["pass"]} for g in seat["gates"]]
    report["seat_d22k"] = {
        "gates": gate_rows,
        "census_verts": seat["census"]["verts"],
        "body_verts_open": seat["census"]["body_verts_open"],
        "bridge_faces": seat["census"]["bridge_faces"],
    }
    check(rs.returncode == 0 and all(g["pass"] for g in seat["gates"]),
          "seat at d22k: all 13 A3 gates PASS",
          f"{sum(1 for g in seat['gates'] if g['pass'])}/{len(seat['gates'])} gates pass")

    report["verdict"] = "PASS" if not failures else "FAIL"
    report["failures"] = failures
    with open(report_path, "w") as f:
        json.dump(report, f, indent=1)
    print("VERDICT", report["verdict"])
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
