#!/usr/bin/env python3
"""G-D gate harness for the C12 proportion definition.

Verifies the emitted `proportion-definition/1` artefact
against its three sources of record, mechanically:

  (i)   the BaB census file's sha256 equals CENSUS_PIN (read
        from bab_spec.rs, never re-typed here) BEFORE any
        census value is read; the artefact's own census_pin
        must equal it too.
  (ii)  every parameter's amplitude_mm equals the census
        value its signature names (landmark_delta_at_max for
        lm signatures, max_disp for maxdisp) times 1000,
        bitwise — the generator emits the full float repr of
        the product, so equality is exact, not rounded.
  (iii) every MakeHuman citation resolves in the measure
        target set of measurement_modifiers.json (targets
        counted mechanically by this harness).
  (iv)  every MB-Lab citation resolves against the
        human-female morph key set (a citation resolves if it
        is a base parameter name — key minus _min/_max — or a
        prefix of one: the coupled composites' citation form).
  (v)   the artefact's parameter names are exactly SIG_TABLE's
        names, parsed from bab_spec.rs.

Exit 0 iff every check passes. A failure names the row.
"""
import hashlib
import json
import re
import sys
import zipfile
from pathlib import Path

WT = Path("/home/phaedrus/.local/share/pax/bab-c12-20261204")
SEAT = Path("/home/phaedrus/.local/share/pax/buildabod-cleanroom-20261204")
CENSUS = SEAT / "census" / "census_ref.json"
MH = Path("/home/phaedrus/.local/share/pax/makehuman-eval-20261204/"
          "payload/makehuman/data/modifiers/measurement_modifiers.json")
MBLAB_ZIP = Path("/home/phaedrus/.local/share/pax/mb-lab-study-20261204/"
                 "MB-Lab-1_8_1-source.zip")
MBLAB_MORPHS = "MB-Lab-1_8_1/data/morphs/human_female_morphs.json"

fails = []


def check(label, ok, detail=""):
    print(f"{'PASS' if ok else 'FAIL'}  {label}  {detail}")
    if not ok:
        fails.append(label)


def main(artefact_path):
    artefact = json.loads(Path(artefact_path).read_text())
    spec_rs = (WT / "crates/tessitura-core/src/bab_spec.rs").read_text()

    pin = re.search(r'pub const CENSUS_PIN: &str = "([0-9a-f]{64})"', spec_rs)
    pin = pin.group(1)

    # (i) pin before values.
    digest = hashlib.sha256(CENSUS.read_bytes()).hexdigest()
    check("(i) census sha256 == CENSUS_PIN", digest == pin, digest[:16])
    check("(i) artefact census_pin == CENSUS_PIN",
          artefact.get("census_pin") == pin)
    if digest != pin:
        print("census pin mismatch: refusing to read census values")
        return 1

    census = json.loads(CENSUS.read_text())
    keys = {e["name"]: e for e in census["meshes"]["G3F"]["shape_keys"]}

    # (v) SIG_TABLE names, parsed from the Rust source.
    block = spec_rs.split("pub const SIG_TABLE", 1)[1].split("];", 1)[0]
    sig_names = re.findall(r'\("([A-Za-z0-9]+)",\s*Sig::', block)
    art_names = [p["name"] for p in artefact["parameters"]]
    check("(v) artefact names == SIG_TABLE names",
          sorted(art_names) == sorted(sig_names) and len(art_names) == 51,
          f"{len(art_names)} artefact rows, {len(sig_names)} SIG rows")

    # (ii) amplitudes.
    bad = []
    for p in artefact["parameters"]:
        entry = keys.get(p["name"])
        if entry is None:
            bad.append((p["name"], "absent from census"))
            continue
        sig = p["signature"]
        if sig["kind"] == "lm":
            raw = entry["landmark_delta_at_max"][sig["landmark"]]
        else:
            raw = entry["max_disp"]
        if raw * 1000.0 != p["amplitude_mm"]:
            bad.append((p["name"], raw * 1000.0, p["amplitude_mm"]))
    check("(ii) amplitudes == census x1000, bitwise", not bad,
          f"{51 - len(bad)}/51 exact" + (f"; bad: {bad}" if bad else ""))

    # (iii) MakeHuman citations.
    mh_doc = json.loads(MH.read_text())
    targets = set()

    def walk(node):
        if isinstance(node, dict):
            for k, v in node.items():
                if k == "target" and isinstance(v, str):
                    targets.add(v)
                walk(v)
        elif isinstance(node, list):
            for v in node:
                walk(v)

    walk(mh_doc)
    measure_targets = {t for t in targets if t.startswith("measure-")}
    cited = [(p["name"], p["mh_measure"]) for p in artefact["parameters"]
             if p["mh_measure"] is not None]
    unresolved = [(n, t) for n, t in cited if t not in measure_targets]
    check("(iii) MH measure targets counted", len(measure_targets) == 20,
          f"{len(measure_targets)} targets")
    check("(iii) every MH citation resolves", not unresolved,
          f"{len(cited)} cited" + (f"; unresolved: {unresolved}" if unresolved else ""))

    # (iv) MB-Lab citations.
    with zipfile.ZipFile(MBLAB_ZIP) as z:
        morphs = json.loads(z.read(MBLAB_MORPHS))
    bases = set()
    for k in morphs:
        bases.add(re.sub(r"_(min|max)$", "", k))
    cited_mb = [(p["name"], p["mblab_analogue"]) for p in artefact["parameters"]
                if p["mblab_analogue"] is not None]
    unresolved_mb = [(n, c) for n, c in cited_mb
                     if not any(b == c or b.startswith(c) for b in bases)]
    check("(iv) every MB-Lab citation resolves", not unresolved_mb,
          f"{len(cited_mb)} cited, {len(bases)} base params"
          + (f"; unresolved: {unresolved_mb}" if unresolved_mb else ""))

    print("G-D:", "FAIL" if fails else "PASS")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "/tmp/c12-definition.json"))
