#!/usr/bin/env python3
"""A3 head-seat gate harness: the full phase battery, run
mechanically, per the absorption record §A3.0.

Usage:
    bab_seat_gate.py <tessitura-binary> <report.json>

Runs, in order:
  0. canon pins (B1 census, B2 builder) verified by sha256;
  1. the neutral seat (expect exit 0, every gate PASS);
  2. the twin run (census digests identical);
  3. the planted controls — z-offset, radii, no-blend
     (each must exit nonzero with its named gate FAIL);
  4. the corrupted head specs (each must be refused,
     naming its key);
  5. regression — the A1 dump diff, the A2 parity re-run
     (44+7 exactly), oracle-verify on both manifests.

Every verdict in the report is read back from the tools'
own outputs, never from this harness's expectations.
Exit 0 iff every expectation holds.
"""

import hashlib
import json
import subprocess
import sys
from pathlib import Path

SEAT = Path("/home/phaedrus/.local/share/pax/buildabod-cleanroom-20261204")
A3 = SEAT / "a3"
REPO = Path("/home/phaedrus/.GH/Qompass/tessitura")
HEIR = Path(
    "/home/phaedrus/.local/share/pax/desperado-25d-spike-20261204"
    "/heir/work/heir_spec.json"
)
PINS = {
    "B1 census": (
        SEAT / "census" / "census_ref.json",
        "102fdbabaac8ccb682e69a97737103ddfc96ceb7a6a1d03b24e2fbd3983893df",
    ),
    "B2 builder": (
        SEAT / "builder" / "builder.py",
        "59507c57b3e4b75ae9aa98d131ade572efabc853dd38ce385974c58f1e1eb2a0",
    ),
}
PLANTS = {
    "z-offset": "S1 seat plane separation",
    "radii": "S2 radial-step profile",
    "no-blend": "S4 weight seam",
}
CORRUPT = {
    "corrupt-unknown-key.json": "$.head_length",
    "corrupt-eye-z.json": "$.eye_z",
    "corrupt-iris.json": "$.iris_r",
}


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    binary, report_path = sys.argv[1], sys.argv[2]
    report = {"format": "bab-seat-gate/1", "checks": []}
    ok = True

    def check(name, passed, detail):
        nonlocal ok
        ok = ok and bool(passed)
        report["checks"].append(
            {"check": name, "pass": bool(passed), "detail": detail}
        )

    # 0. Canon pins.
    for name, (path, want) in PINS.items():
        got = sha256(path)
        check(f"canon pin {name}", got == want, {"sha256": got})

    # 1. The neutral seat.
    neutral_out = A3 / "seat-neutral.json"
    r = run(
        [
            binary,
            "bab-seat",
            "--factory",
            str(HEIR),
            str(A3 / "neutral-head.json"),
            str(neutral_out),
        ]
    )
    neutral = json.loads(neutral_out.read_text())
    gates = {g["gate"]: g["pass"] for g in neutral["gates"]}
    check(
        "neutral seat: exit 0, all gates pass",
        r.returncode == 0 and all(gates.values()),
        {"exit": r.returncode, "gates": gates},
    )
    report["neutral"] = neutral

    # 2. Twin run.
    twin_out = A3 / "seat-neutral-twin.json"
    r = run(
        [
            binary,
            "bab-seat",
            "--factory",
            str(HEIR),
            str(A3 / "neutral-head.json"),
            str(twin_out),
        ]
    )
    twin = json.loads(twin_out.read_text())
    check(
        "twin run: census digests identical",
        r.returncode == 0
        and twin["census"]["part_digests"] == neutral["census"]["part_digests"]
        and twin["census"]["merged_bones_sha256"]
        == neutral["census"]["merged_bones_sha256"],
        {"digests": neutral["census"]["part_digests"]},
    )

    # 3. Planted controls.
    for plant, named_gate in PLANTS.items():
        out = A3 / f"seat-plant-{plant}.json"
        r = run(
            [
                binary,
                "bab-seat",
                "--factory",
                str(HEIR),
                "--plant",
                plant,
                str(A3 / "neutral-head.json"),
                str(out),
            ]
        )
        rep = json.loads(out.read_text())
        pg = {g["gate"]: g["pass"] for g in rep["gates"]}
        check(
            f"plant {plant}: refused, naming {named_gate}",
            r.returncode != 0 and pg.get(named_gate) is False,
            {"exit": r.returncode, "named_gate_pass": pg.get(named_gate)},
        )

    # 4. Corrupted specs.
    for fname, key in CORRUPT.items():
        r = run([binary, "validate-bab-head", str(A3 / fname)])
        check(
            f"corrupt spec {fname}: refused naming {key}",
            r.returncode != 0 and key in r.stderr,
            {"exit": r.returncode, "stderr": r.stderr.strip()},
        )

    # 5. Regression.
    dump = A3 / "bab-dump.bin"
    r = run([binary, "bab-dump", str(dump)])
    r2 = run(
        [sys.executable, str(REPO / "tools" / "bab_dump_diff.py"), str(dump)]
    )
    check(
        "regression A1 dump diff (bitwise)",
        r.returncode == 0 and r2.returncode == 0,
        {"diff_tail": (r2.stdout + r2.stderr).strip().splitlines()[-3:]},
    )
    parity_out = A3 / "a2-parity-rerun.json"
    r = run(
        [
            sys.executable,
            str(REPO / "tools" / "bab_parity.py"),
            binary,
            str(parity_out),
        ]
    )
    parity = json.loads(parity_out.read_text()) if parity_out.exists() else {}
    want_fails = {
        "FBMBodySize",
        "FBMBodybuilderSize",
        "FBMEmaciated",
        "FBMFitnessSize",
        "FBMThin",
        "PBMFeetThickness",
        "PBMShinsSize",
    }
    check(
        "regression A2 parity (44 PASS + the same 7 named failures)",
        r.returncode == 0
        and parity.get("verdict") == "PASS"
        and parity.get("parity_pass_rust") == 44
        and set(parity.get("fails_rust") or []) == want_fails,
        {
            "exit": r.returncode,
            "verdict": parity.get("verdict"),
            "parity_pass_rust": parity.get("parity_pass_rust"),
            "fails_rust": parity.get("fails_rust"),
        },
    )
    for manifest, want_count in [
        (REPO / "oracle" / "manifest.json", 17),
        (REPO / "oracle" / "bab-manifest.json", 2),
    ]:
        r = run([binary, "oracle-verify", str(manifest)])
        verified = (r.stdout + r.stderr).count(" VERIFIED")
        check(
            f"regression oracle-verify {manifest.name} ({want_count}/{want_count})",
            r.returncode == 0 and verified == want_count,
            {"exit": r.returncode, "verified_lines": verified},
        )

    report["all_pass"] = ok
    Path(report_path).write_text(json.dumps(report, indent=2))
    print(f"seat gate: {'ALL PASS' if ok else 'FAILURES PRESENT'} -> {report_path}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
