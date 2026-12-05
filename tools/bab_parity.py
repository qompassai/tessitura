#!/usr/bin/env python3
# A2 gate harness (absorption record SS A2.0): instrument
# verification, verdict-transliteration faithfulness, and the
# BaB parity gate for the Rust parameter-layer port.
#
# Order of operations is the gate discipline:
#   0. Verify the oracle pins (B1 census, B2 builder) by hash.
#   1. Measure the census dumps with BOTH landmark instruments
#      (Python gates/landmarks.py and `tessitura bab-landmarks`)
#      and compare every scalar mechanically, on identical f64
#      inputs: the reference dump stores its basis as f32, so
#      the Python instrument's native run on it is f32
#      arithmetic (that native run is what produced the record,
#      and step 3 reproduces it as such); the port verification
#      itself is like-for-like in f64. The parity gate may not
#      run on an unverified instrument.
#   2. Positive control: a perturbed measurement dump (on tmpfs)
#      must make the instrument comparison FAIL by name.
#   3. Faithfulness: the verdict logic transliterated from
#      gates.py, run on the Python measurements of the Python
#      dumps, must reproduce gates/gates_report.json exactly.
#   4. Rust build: derive twice (twin-run byte identity), apply
#      once from the frozen gains (byte identity with derive),
#      measure with the Rust instrument, and compare the verdict
#      table against the Python table (which step 3 chained to
#      the record): same verdict per parameter, signatures and
#      ratios within the pre-registered bands, bands exact.
#   5. Label-swap positive control on the Rust dump: parity
#      drops 44 -> 42, gaining exactly the two swapped names.
#
# Usage: python3 tools/bab_parity.py <tessitura-binary> <report.json>
import hashlib
import json
import os
import struct
import subprocess
import sys
import tempfile

import numpy as np

SEAT = os.path.expanduser("~/.local/share/pax/buildabod-cleanroom-20261204")
sys.path.insert(0, os.path.join(SEAT, "gates"))
from landmarks import landmarks, landmark_deltas, region_peak_band, REF_FRAME  # noqa: E402

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Pre-registered bands (assessment SS A2.0).
INSTRUMENT_TOL = 1e-9        # all float scalars, both instruments
SIG_TOL = 1e-4               # rust vs python signature, metres
RATIO_TOL = 1.5e-3           # rust vs python maxdisp ratio
EXPECTED_FAILS = [
    "FBMBodySize", "FBMThin", "FBMEmaciated", "FBMBodybuilderSize",
    "FBMFitnessSize", "PBMShinsSize", "PBMFeetThickness",
]

failures = []


def check(cond, label, detail=""):
    print(("PASS " if cond else "FAIL ") + label + ((" :: " + detail) if detail else ""))
    if not cond:
        failures.append(label)


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        h.update(f.read())
    return h.hexdigest()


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


def read_param_dump(path):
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
    return basis, names, deltas


# ---------------------------------------------------------------- instruments
def amp_band(P, D):
    # gates.py's amp_band, transliterated verbatim.
    mag = np.linalg.norm(D, axis=1)
    zmin, H = REF_FRAME
    band = np.clip(((P[:, 2] - zmin) / H * 10).astype(int), 0, 9)
    return int(np.argmax(np.bincount(band, weights=mag, minlength=10)))


def band_json(b):
    if b is None:
        return None
    return {"width": b["width"], "depth": b["depth"], "cx": b["cx"],
            "cy": b["cy"], "n": b["n"]}


def measure_py(basis, names, deltas_f32, cast64=False):
    # cast64: measure on f64-cast inputs (the like-for-like
    # instrument verification). Without it, the computation
    # replicates gates.py's own dtype behaviour on the stored
    # dumps (the reference basis is stored f32, so the Python
    # instrument's basis table is f32 arithmetic) — the mode
    # that reproduces gates_report.json.
    if cast64:
        basis = basis.astype(np.float64)
    lm0 = landmarks(basis, REF_FRAME)
    bands = {}
    sides = {}
    for k, v in lm0.items():
        if k in ("height", "bbox_width", "bbox_depth"):
            continue
        if isinstance(v, dict) and "cy" in v:
            bands[k] = band_json(v)
        elif isinstance(v, dict):
            sides[k] = {"width": v["width"], "depth": v["depth"], "cx": v["cx"]}
        else:
            bands[k] = None
    for k in ("ankle", "calf", "knee", "midthigh", "hip", "waist",
              "underbust", "bust", "shoulder", "neck"):
        bands.setdefault(k, None)
    for k in ("calf_L", "calf_R", "knee_L", "knee_R",
              "midthigh_L", "midthigh_R"):
        sides.setdefault(k, None)
    basis_json = {"height": lm0["height"], "bbox_width": lm0["bbox_width"],
                  "bbox_depth": lm0["bbox_depth"], "bands": bands, "sides": sides}
    per = {}
    for i, name in enumerate(names):
        D = deltas_f32[i].astype(np.float64)
        dl = landmark_deltas(lm0, landmarks(basis + D, REF_FRAME))
        mag = np.linalg.norm(D, axis=1)
        moved = mag > 5e-4
        peak, hist = region_peak_band(basis, moved, REF_FRAME)
        per[name] = {
            "landmark_deltas": dl,
            "maxdisp": float(mag.max()),
            "moved": int(moved.sum()),
            "peak_band": int(peak),
            "peak_hist": [int(h) for h in hist],
            "amp_band": amp_band(basis, D),
        }
    return {"basis": basis_json, "deltas": per}


def measure_rs(binary, meas_path, out_json):
    subprocess.run([binary, "bab-landmarks", meas_path, out_json],
                   check=True, capture_output=True, text=True)
    return json.load(open(out_json))


def compare_measurements(a, b, path=""):
    """Mechanical field-by-field comparison. Returns a list of
    (path, a, b) violations; ints exact, floats within
    INSTRUMENT_TOL."""
    out = []
    if isinstance(a, dict):
        if not isinstance(b, dict) or set(a) != set(b):
            out.append((path, "keys", f"{sorted(a)} vs {sorted(b) if isinstance(b, dict) else b}"))
            return out
        for k in a:
            out.extend(compare_measurements(a[k], b[k], f"{path}.{k}"))
    elif isinstance(a, list):
        if not isinstance(b, list) or len(a) != len(b):
            out.append((path, a, b))
            return out
        for i, (x, y) in enumerate(zip(a, b)):
            out.extend(compare_measurements(x, y, f"{path}[{i}]"))
    elif a is None or b is None:
        if a is not b:
            out.append((path, a, b))
    elif isinstance(a, bool) or isinstance(b, bool):
        if a != b:
            out.append((path, a, b))
    elif isinstance(a, int) and isinstance(b, int):
        if a != b:
            out.append((path, a, b))
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)):
        if abs(float(a) - float(b)) > INSTRUMENT_TOL:
            out.append((path, a, b))
    else:
        if a != b:
            out.append((path, a, b))
    return out


def max_float_dev(a, b, acc):
    if isinstance(a, dict) and isinstance(b, dict):
        for k in a:
            if k in b:
                max_float_dev(a[k], b[k], acc)
    elif isinstance(a, list) and isinstance(b, list):
        for x, y in zip(a, b):
            max_float_dev(x, y, acc)
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)) \
            and not isinstance(a, bool) and not isinstance(b, bool):
        acc.append(abs(float(a) - float(b)))


# ---------------------------------------------------------------- verdicts
SIG = {
    "FBMHeight": ("lm", "height"), "PBMLegsLength": ("lm", "height"),
    "SCLArmsLength": ("lm", "bbox_width"), "SCLTorsoLength": ("lm", "height"),
    "SCLNeckLength": ("lm", "height"), "FBMBodySize": ("lm", "bust_depth"),
    "FBMHeavy": ("lm", "waist_depth"), "FBMThin": ("lm", "midthigh_depth"),
    "FBMEmaciated": ("lm", "midthigh_depth"), "FBMVoluptuous": ("lm", "hip_width"),
    "FBMPearFigure": ("lm", "hip_depth"), "FBMBodybuilderSize": ("lm", "bust_depth"),
    "FBMFitnessSize": ("lm", "bust_depth"), "PBMWaistWidth": ("lm", "waist_width"),
    "PBMHipSize": ("lm", "hip_width"), "PBMGlutesSize": ("lm", "hip_depth"),
    "PBMGlutesWidth": ("lm", "hip_depth"), "PBMGlutesUpperDepth": ("lm", "hip_depth"),
    "PBMGlutesLowerDepth": ("lm", "hip_depth"), "PBMRibcageSize": ("lm", "underbust_width"),
    "SCLChestWidth": ("lm", "bust_width"), "SCLChestDepth": ("lm", "bust_depth"),
    "PBMBreastsSize": ("lm", "bust_width"), "PBMBreastsSmall": ("lm", "bust_depth"),
    "PBMBreastsGone": ("lm", "bust_depth"), "PBMBreastsHeavy": ("lm", "bust_width"),
    "PBMBreastsCleavage": ("lm", "bust_depth"), "PBMBreastsDiameter": ("lm", "bust_width"),
    "PBMBreastsUnderCurve": ("lm", "bust_width"),
    "PBMShouldersSize": ("maxdisp", None), "PBMUpperArmsSize": ("maxdisp", None),
    "PBMForearmsSize": ("maxdisp", None), "PBMThighsSize": ("lm", "midthigh_width"),
    "PBMCalvesSize": ("lm", "calf_L_width"), "PBMShinsSize": ("lm", "calf_L_width"),
    "PBMNeckSize": ("lm", "neck_width"), "PBMStomachDepth": ("lm", "waist_depth"),
    "PBMPregnant": ("lm", "waist_depth"), "PBMLoveHandles": ("lm", "waist_width"),
    "PBMLatsSize": ("lm", "bust_width"), "PBMTrapsSize": ("lm", "neck_width"),
    "PBMWristSize": ("maxdisp", None), "PBMFeetThickness": ("lm", "ankle_depth"),
    "PBMFootLengthL": ("lm", "bbox_depth"), "PBMFootLengthR": ("lm", "bbox_depth"),
    "PBMHandsThickness": ("maxdisp", None), "PBMSternumDepth": ("lm", "bust_depth"),
    "PBMHipBoneSize": ("lm", "waist_width"), "SCLShldrsWidth": ("lm", "bbox_width"),
    "PBMKneeBonesSize": ("lm", "knee_width"), "PBMFeetArch": ("maxdisp", None),
}


def verdict_table(ref_meas, bld_meas, ref_names):
    """gates.py's verdict logic over two measurement reports."""
    rows = {}
    npass = 0
    for name, (kind, sig) in SIG.items():
        r = ref_meas["deltas"][name]
        b = bld_meas["deltas"][name]
        row = {"param": name, "kind": kind, "sig": sig}
        row["name_ok"] = name in ref_names
        rmax, bmax = r["maxdisp"], b["maxdisp"]
        row["ref_maxdisp"] = round(rmax, 4)
        row["bld_maxdisp"] = round(bmax, 4)
        row["maxdisp_ratio"] = round(bmax / rmax, 3) if rmax > 0 else None
        row["maxdisp_ok"] = bool(rmax > 0 and 0.45 <= bmax / rmax <= 2.2)
        row["ref_peak_band"] = r["peak_band"]
        row["bld_peak_band"] = b["peak_band"]
        row["ref_amp_band"] = r["amp_band"]
        row["bld_amp_band"] = b["amp_band"]
        row["region_ok"] = bool(abs(r["peak_band"] - b["peak_band"]) <= 1)
        if kind == "lm":
            rv = r["landmark_deltas"].get(sig, 0.0)
            bv = b["landmark_deltas"].get(sig, 0.0)
            tol = max(0.25 * abs(rv), 0.005)
            row["ref_sig"] = round(rv, 4)
            row["bld_sig"] = round(bv, 4)
            row["sig_tol"] = round(tol, 4)
            row["sig_ok"] = bool(abs(bv - rv) <= tol)
            row["_rv"], row["_bv"] = rv, bv
            row["_ratio"] = bmax / rmax if rmax > 0 else None
        else:
            row["sig_ok"] = row["maxdisp_ok"]
            row["_ratio"] = bmax / rmax if rmax > 0 else None
        row["pass"] = bool(row["name_ok"] and row["sig_ok"]
                           and row["maxdisp_ok"] and row["region_ok"])
        npass += row["pass"]
        rows[name] = row
    return rows, npass


def main():
    binary, report_path = sys.argv[1], sys.argv[2]
    tmp = tempfile.mkdtemp(prefix="bab-parity-")
    print(f"workdir {tmp}")

    # ---- step 0: oracle pins
    manifest = json.load(open(os.path.join(REPO, "oracle", "bab-manifest.json")))
    pins = {e["oracle"]: e for e in manifest["entries"]}
    census_path = pins["B1"]["path"]
    builder_path = pins["B2"]["path"]
    check(sha256_of(census_path) == pins["B1"]["sha256"], "pin B1 census")
    check(sha256_of(builder_path) == pins["B2"]["sha256"], "pin B2 builder")

    ref = np.load(os.path.join(SEAT, "out", "ref_dump.npz"), allow_pickle=False)
    bld = np.load(os.path.join(SEAT, "out", "builder_dump.npz"), allow_pickle=False)
    ref_names = [str(x) for x in ref["names"]]
    bld_names = [str(x) for x in bld["names"]]

    # ---- step 1: instrument verification on both census dumps,
    # like-for-like: both instruments read identical f64 inputs.
    meas = {}
    for tag, dump in (("ref", ref), ("bld", bld)):
        names = [str(x) for x in dump["names"]]
        meas_path = os.path.join(tmp, f"{tag}.meas")
        write_meas(meas_path, dump["basis"], names, dump["deltas"])
        py = measure_py(dump["basis"], names, dump["deltas"], cast64=True)
        rs = measure_rs(binary, meas_path, os.path.join(tmp, f"{tag}.rs.json"))
        viol = compare_measurements(py, rs)
        devs = []
        max_float_dev(py, rs, devs)
        check(not viol, f"instrument agreement on {tag} dump (f64 inputs)",
              f"{len(viol)} violations, max float dev {max(devs):.3e}, first: {viol[:3]}")
        meas[tag] = (py, rs)

    # ---- step 2: positive control (perturbed dump on tmpfs).
    # Vertex 0 sits below every band and is invisible to the
    # instrument; perturb the max-x vertex instead, which moves
    # bbox_width by exactly the perturbation.
    bad_basis = bld["basis"].copy()
    imax = int(np.argmax(bad_basis[:, 0]))
    bad_basis[imax, 0] += 1e-3
    bad_path = os.path.join(tmp, "bld-perturbed.meas")
    write_meas(bad_path, bad_basis, bld_names, bld["deltas"])
    rs_bad = measure_rs(binary, bad_path, os.path.join(tmp, "bad.rs.json"))
    viol = compare_measurements(meas["bld"][0], rs_bad)
    named = [v[0] for v in viol]
    check(len(viol) > 0 and any("bbox_width" in p for p in named),
          "instrument comparison catches the planted perturbation",
          f"violations at {named[:4]}")

    # ---- step 3: transliteration faithfulness vs the record,
    # in gates.py's own dtype mode (no cast).
    record = json.load(open(os.path.join(SEAT, "gates", "gates_report.json")))
    py_ref_native = measure_py(ref["basis"], ref_names, ref["deltas"])
    py_bld_native = measure_py(bld["basis"], bld_names, bld["deltas"])
    rows_py, npass_py = verdict_table(py_ref_native, py_bld_native, ref_names)
    rec_rows = {r["param"]: r for r in record["parity"]}
    mism = []
    for name, row in rows_py.items():
        rec = rec_rows[name]
        for key in ("ref_sig", "bld_sig", "maxdisp_ratio", "ref_peak_band",
                    "bld_peak_band", "ref_amp_band", "bld_amp_band", "pass"):
            if key in rec and rec[key] != row[key]:
                mism.append((name, key, row[key], rec[key]))
    check(npass_py == record["parity_pass"] == 44 and not mism,
          "transliteration reproduces gates_report.json",
          f"pass {npass_py}, mismatches {mism[:4]}")

    # ---- step 4: rust build, twin + apply identity, parity
    census = census_path
    derive1 = os.path.join(tmp, "rust1.bin")
    derive2 = os.path.join(tmp, "rust2.bin")
    applied = os.path.join(tmp, "rust_apply.bin")
    gains_json = os.path.join(tmp, "gains.json")
    out1 = subprocess.run([binary, "bab-build", "--census", census,
                           "--gains-out", gains_json, derive1],
                          check=True, capture_output=True, text=True).stdout
    subprocess.run([binary, "bab-build", "--census", census, derive2],
                   check=True, capture_output=True, text=True)
    subprocess.run([binary, "bab-build", "--gains", gains_json, applied],
                   check=True, capture_output=True, text=True)
    b1 = open(derive1, "rb").read()
    check(b1 == open(derive2, "rb").read(), "twin derive builds byte-identical")
    check(b1 == open(applied, "rb").read(),
          "apply-from-frozen-gains dump byte-identical to derive dump")
    rust_hash = [l for l in out1.splitlines() if l.startswith("RUST_BUILDER_HASH")]
    print("  " + (rust_hash[0] if rust_hash else "NO HASH LINE"))
    gains_line = [l for l in out1.splitlines() if l.startswith("RUST_BUILDER_GAINS")]
    notes_line = [l for l in out1.splitlines() if l.startswith("RUST_BUILDER_NOTES")]

    rbasis, rnames, rdeltas = read_param_dump(derive1)
    check(rnames == bld_names, "rust dump delta order == builder npz names order",
          f"{rnames[:3]} vs {bld_names[:3]}")
    rmeas_path = os.path.join(tmp, "rust.meas")
    write_meas(rmeas_path, rbasis, rnames, rdeltas)
    rs_rust = measure_rs(binary, rmeas_path, os.path.join(tmp, "rust.rs.json"))
    rows_rs, npass_rs = verdict_table(meas["ref"][1], rs_rust, ref_names)
    diffs = []
    for name, row in rows_rs.items():
        py = rows_py[name]
        if row["pass"] != py["pass"]:
            diffs.append((name, "pass", py["pass"], row["pass"]))
        if row["bld_peak_band"] != py["bld_peak_band"] or row["ref_peak_band"] != py["ref_peak_band"]:
            diffs.append((name, "peak_band", py["bld_peak_band"], row["bld_peak_band"]))
        if row["bld_amp_band"] != py["bld_amp_band"] or row["ref_amp_band"] != py["ref_amp_band"]:
            diffs.append((name, "amp_band", py["bld_amp_band"], row["bld_amp_band"]))
        if abs(row["_ratio"] - py["_ratio"]) > RATIO_TOL:
            diffs.append((name, "ratio", py["_ratio"], row["_ratio"]))
        if row["kind"] == "lm" and abs(row["_bv"] - py["_bv"]) > SIG_TOL:
            diffs.append((name, "bld_sig", py["_bv"], row["_bv"]))
        if row["kind"] == "lm" and abs(row["_rv"] - py["_rv"]) > SIG_TOL:
            diffs.append((name, "ref_sig", py["_rv"], row["_rv"]))
    fails_rs = sorted(n for n, r in rows_rs.items() if not r["pass"])
    check(npass_rs == 44 and fails_rs == sorted(EXPECTED_FAILS) and not diffs,
          "rust parity reproduces the verdict set of record (44 + same 7)",
          f"pass {npass_rs}, fails {fails_rs}, diffs {diffs[:5]}")
    shins = rows_rs["PBMShinsSize"]
    check(shins["_ratio"] > 2.2 and not shins["pass"],
          "PBMShinsSize still fails on maxdisp (oracle discipline)",
          f"ratio {shins['_ratio']:.4f}")

    # ---- step 4b: instrument symmetry — the Rust dump measured
    # by the PYTHON instrument must return the same verdicts.
    py_of_rust = measure_py(rbasis, rnames, rdeltas)
    rows_sym, npass_sym = verdict_table(py_ref_native, py_of_rust, ref_names)
    sym_diffs = []
    for name in SIG:
        a, b = rows_sym[name], rows_py[name]
        if a["pass"] != b["pass"]:
            sym_diffs.append((name, "pass", b["pass"], a["pass"]))
        elif a["kind"] == "lm" and abs(a["_bv"] - b["_bv"]) > 1e-4:
            sym_diffs.append((name, "bld_sig", b["_bv"], a["_bv"]))
        elif abs(a["_ratio"] - b["_ratio"]) > 1.5e-3:
            sym_diffs.append((name, "ratio", b["_ratio"], a["_ratio"]))
        elif a["bld_peak_band"] != b["bld_peak_band"] or a["bld_amp_band"] != b["bld_amp_band"]:
            sym_diffs.append((name, "bands", (b["bld_peak_band"], b["bld_amp_band"]),
                              (a["bld_peak_band"], a["bld_amp_band"])))
    check(npass_sym == 44 and not sym_diffs,
          "instrument symmetry (python instrument on the rust dump)",
          f"pass {npass_sym}, diffs {sym_diffs[:4]}")

    # ---- step 5: label-swap control on the rust dump
    swap_names = list(rnames)
    ia, ib = swap_names.index("PBMWaistWidth"), swap_names.index("PBMHipSize")
    swap_names[ia], swap_names[ib] = swap_names[ib], swap_names[ia]
    swap_path = os.path.join(tmp, "rust-swap.meas")
    write_meas(swap_path, rbasis, swap_names, rdeltas)
    rs_swap = measure_rs(binary, swap_path, os.path.join(tmp, "swap.rs.json"))
    # write_meas paired each delta with the swapped name, so the
    # measurement report is already the mislabelled table
    # gates.py's --swap produces.
    rows_sw, npass_sw = verdict_table(meas["ref"][1], rs_swap, ref_names)
    fails_sw = sorted(n for n, r in rows_sw.items() if not r["pass"])
    gained = sorted(set(fails_sw) - set(EXPECTED_FAILS))
    check(npass_sw == 42 and gained == ["PBMHipSize", "PBMWaistWidth"],
          "label-swap control trips on the rust dump (44 -> 42)",
          f"pass {npass_sw}, gained fails {gained}")

    report = {
        "verdict": "PASS" if not failures else "FAIL",
        "failures": failures,
        "rust_hash": rust_hash[0].split()[-1] if rust_hash else None,
        "gains": json.loads(gains_line[0].split(" ", 1)[1]) if gains_line else None,
        "notes": json.loads(notes_line[0].split(" ", 1)[1]) if notes_line else None,
        "parity_rust": {n: {"pass": r["pass"],
                            "bld_sig": r.get("bld_sig"), "ref_sig": r.get("ref_sig"),
                            "maxdisp_ratio": r["maxdisp_ratio"],
                            "bld_peak_band": r["bld_peak_band"],
                            "bld_amp_band": r["bld_amp_band"]}
                        for n, r in rows_rs.items()},
        "parity_pass_rust": npass_rs,
        "fails_rust": fails_rs,
    }
    json.dump(report, open(report_path, "w"), indent=1)
    print("VERDICT", report["verdict"])
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
