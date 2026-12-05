#!/usr/bin/env python3
# A2 gate harness: the bend battery re-run (assessment
# SS A2.0, gate 4). The instrument is the seat's original
# gates/bend.py + gates/joints_builder.json, unmodified,
# under the official Blender 5.3.0, against blends assembled
# from dumps by tools/bab_assemble.py.
#
# Faithfulness control first: the blend assembled from the
# Python builder's own extracted arrays (tools/bab_py_dump.py,
# whose extraction is itself hash-gated) must reproduce
# gates/bend_builder.json — flex_deg exact at its 0.1
# rounding, band_edges / band_tris / flipped_tris exact,
# strain mean/p95/max within 1e-6. The Rust run must then
# match the record within the applicable band per statistic:
# the base band where the control held it, else
# max(1e-4, 10x the control's deviation) for float statistics
# and the control's own deviation for counts — the rule as
# pre-registered, applied mechanically.
#
# Usage: python3 tools/bab_bend.py <tessitura-binary> <blender-binary> <report.json>
import json
import os
import subprocess
import sys
import tempfile

SEAT = os.path.expanduser("~/.local/share/pax/buildabod-cleanroom-20261204")
TOOLS = os.path.dirname(os.path.abspath(__file__))
JOINTS = ["forearm.L", "shin.L", "thigh.L", "upperarm.L"]
FLOAT_STATS = ["strain_mean", "strain_p95", "strain_max"]
INT_STATS = ["band_edges", "band_tris", "flipped_tris"]

failures = []


def check(cond, label, detail=""):
    print(("PASS " if cond else "FAIL ") + label + ((" :: " + detail) if detail else ""))
    if not cond:
        failures.append(label)


def run(cmd, **kw):
    r = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if r.returncode != 0:
        print("COMMAND FAILED", cmd)
        print(r.stdout[-3000:])
        print(r.stderr[-3000:])
        raise SystemExit(2)
    return r


def bend(blender, blend, tmp, tag):
    out = os.path.join(tmp, f"bend_{tag}.json")
    run([blender, "-b", "--disable-autoexec", blend,
         "--python", os.path.join(SEAT, "gates", "bend.py"),
         "--", "Body", "Armature",
         os.path.join(SEAT, "gates", "joints_builder.json"), out])
    return json.load(open(out))


def assemble(blender, dump, tmp, tag):
    out = os.path.join(tmp, f"{tag}.blend")
    run([blender, "-b", "--disable-autoexec",
         "--python", os.path.join(TOOLS, "bab_assemble.py"),
         "--", dump, out])
    return out


def deviations(got, record):
    dev = {}
    for j in JOINTS:
        dev[j] = {}
        for s in FLOAT_STATS:
            dev[j][s] = abs(got[j][s] - record[j][s])
        dev[j]["flex_deg"] = abs(got[j]["flex_deg"] - record[j]["flex_deg"])
        for s in INT_STATS:
            dev[j][s] = abs(got[j][s] - record[j][s])
    return dev


def main():
    binary, blender, report_path = sys.argv[1], sys.argv[2], sys.argv[3]
    tmp = tempfile.mkdtemp(prefix="bab-bend-")
    print(f"workdir {tmp}")
    record = json.load(open(os.path.join(SEAT, "gates", "bend_builder.json")))

    # Python builder's arrays, hash-gated extraction.
    py_dump = os.path.join(tmp, "py.babpdump")
    run([sys.executable, os.path.join(TOOLS, "bab_py_dump.py"),
         py_dump, os.path.join(tmp, "py_gains.json")])
    py_blend = assemble(blender, py_dump, tmp, "py")
    got_py = bend(blender, py_blend, tmp, "py")
    dev_py = deviations(got_py, record)
    worst = max(max(d.values()) for d in dev_py.values())
    ctl_ok = all(
        dev_py[j]["flex_deg"] == 0.0
        and all(dev_py[j][s] == 0 for s in INT_STATS)
        and all(dev_py[j][s] <= 1e-6 for s in FLOAT_STATS)
        for j in JOINTS)
    check(ctl_ok, "bend faithfulness control (python arrays -> record)",
          f"max dev {worst:.3e}; per-joint {dev_py}")

    # Rust builder's dump, fresh derive.
    rust_dump = os.path.join(tmp, "rust.babpdump")
    run([binary, "bab-build", "--census",
         os.path.join(SEAT, "census", "census_ref.json"), rust_dump])
    rust_blend = assemble(blender, rust_dump, tmp, "rust")
    got_rs = bend(blender, rust_blend, tmp, "rust")
    dev_rs = deviations(got_rs, record)

    # The pre-registered band rule, applied per statistic.
    bad = []
    for j in JOINTS:
        for s in FLOAT_STATS:
            ctl = dev_rs[j][s]
            base = 1e-6
            allowed = base if dev_py[j][s] <= base else max(1e-4, 10.0 * dev_py[j][s])
            if ctl > allowed:
                bad.append((j, s, ctl, allowed))
        if dev_py[j]["flex_deg"] == 0.0:
            if dev_rs[j]["flex_deg"] != 0.0:
                bad.append((j, "flex_deg", dev_rs[j]["flex_deg"], 0.0))
        elif dev_rs[j]["flex_deg"] > max(0.1, 10.0 * dev_py[j]["flex_deg"]):
            bad.append((j, "flex_deg", dev_rs[j]["flex_deg"], dev_py[j]["flex_deg"]))
        for s in INT_STATS:
            allowed = 0 if dev_py[j][s] == 0 else dev_py[j][s]
            if dev_rs[j][s] > allowed:
                bad.append((j, s, dev_rs[j][s], allowed))
    check(not bad, "bend battery re-run on the rust build",
          f"violations {bad}; rust devs {dev_rs}")

    report = {"verdict": "PASS" if not failures else "FAIL",
              "failures": failures,
              "control_deviations": dev_py,
              "rust_deviations": dev_rs,
              "rust_bend": got_rs}
    json.dump(report, open(report_path, "w"), indent=1)
    print("VERDICT", report["verdict"])
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
