#!/usr/bin/env python3
# Harvest fan-out item 6 (game #14, All Body, No Talent EN):
# converter for RPG Maker MZ CharacterGeneratorSettings v2.0.0
# preset files (part/colour presets for crowd characters) into
# estate-side preset data (format rpgmaker-generator-preset/estate-1),
# mapped against the estate character vocabulary of record:
#   * Y-1 panel vocabulary      (10 functional groups, 56 base Fac_ keys)
#   * Y-1 partition vocabulary  (9 partition classes)
#   * Foundry spec format       (Sadie spec of record: 24 palette keys,
#                                garment1/garment2, hair_style, face 8
#                                keys, face2 41 keys, 36 authored morphs)
#   * Build-A-Bod bab-spec/1    (51 SIG parameters: 9 FBM + 36 PBM + 6 SCL)
# The vocabulary manifest (rpgmaker_generator_vocab.json, beside this
# tool) is generated mechanically from those four sources; every estate
# target this converter names is checked against it at run time.
#
# Fences (programme Amendment #3 / Bloch law): this is a data/grammar
# mapping only. Preset DATA values (part ids, colour values) are data
# facts of the holding's configuration and are carried as data; the
# game's art assets are never read, referenced, or emitted.
#
# Refusal discipline: a malformed settings file is refused BY NAME
# (file path + reason on stderr, exit 2, no output written), never
# silently mangled. Strictness is deliberate: unknown categories,
# unknown top-level keys, a wrong identity/version, a pattern value
# that is neither "" nor pNN, a non-hex colour key, or a non-integer
# colour/offset value all refuse.
#
# Usage:
#   python3 tools/rpgmaker_generator_preset.py SETTINGS.json [-o OUT.json]
#   python3 tools/rpgmaker_generator_preset.py A.json B.json ... --out-dir DIR
#   python3 tools/rpgmaker_generator_preset.py --coverage A.json B.json ...
# Output is deterministic (sorted keys, fixed layout): twin runs are
# byte-identical.
import hashlib
import json
import re
import sys
from pathlib import Path

FORMAT = "rpgmaker-generator-preset/estate-1"
EXPECTED_IDENTITY = "CharacterGeneratorSettings"
EXPECTED_VERSION = "2.0.0"
PATTERN_RE = re.compile(r"^p\d{2}$")
HEX_RE = re.compile(r"^#[0-9A-Fa-f]{6}$")

# The 19 generator part categories, in source order. Offsets carry the
# same categories minus "body" (18), as observed in all three files.
PATTERN_CATEGORIES = [
    "body", "face", "fronthair", "rearhair", "beard", "ears", "eyes",
    "eyebrows", "nose", "mouth", "facialmark", "beastears", "tail",
    "wing", "clothing", "cloak", "acca", "accb", "glasses",
]

# Category mapping table. Tier meanings:
#   clean   - a dedicated named estate counterpart exists (a named
#             slot, channel family, or parameter family in one of the
#             four vocabularies of record).
#   partial - an estate counterpart exists but is coarser: the
#             category is merged into a broader estate block, split
#             across families, or carried only in a narrower form.
#   none    - no counterpart in any of the four vocabularies; the
#             category is named in the output with tier "none" and no
#             estate targets, so the gap is data, not silence.
# Estate target refs are typed ("panel:<group>", "partition:<class>",
# "foundry:palette.<Key>", "foundry:face2.<key>", "foundry:<name>",
# "bab:SIG-51") and are validated against the vocabulary manifest.
CATEGORY_MAP = {
    "body": ("partial",
             ["bab:SIG-51", "partition:neck-skin", "foundry:palette.Skin"],
             "Estate body is parametric (BaB 51 SIG parameters + foundry "
             "sections), not a discrete body-pattern slot; the skin "
             "region is carried by the neck-skin partition class."),
    "face": ("partial",
             ["foundry:face", "foundry:face2", "partition:face-base"],
             "Estate face is geometry parameters (foundry face 8 keys + "
             "face2 41 keys) over the face-base partition; no discrete "
             "face-pattern slot."),
    "fronthair": ("clean",
                  ["foundry:hair_style", "partition:hair-and-shell",
                   "foundry:palette.Hair", "foundry:palette.HairShine"],
                  "Foundry hair_style slot + hair-and-shell partition "
                  "class carry the front-hair part and its colours."),
    "rearhair": ("partial",
                 ["foundry:hair_style", "partition:hair-and-shell"],
                 "Estate hair is a single hair_style / one hair mesh; "
                 "the generator's front/rear split is merged."),
    "beard": ("none", [],
              "No beard slot, channel, partition class, or parameter in "
              "any of the four vocabularies."),
    "ears": ("none", [],
             "No ear part slot or parameter family in any of the four "
             "vocabularies; ears exist only as undifferentiated head "
             "geometry in the foundry builder."),
    "eyes": ("clean",
             ["panel:eye-lid", "panel:gaze", "panel:pupil",
              "partition:eye-assembly", "foundry:palette.Iris",
              "foundry:palette.Pupil", "foundry:palette.Sclera"],
             "Dedicated eye channel families (eye-lid/gaze/pupil "
             "groups), the eye-assembly partition class, and the "
             "Iris/Pupil/Sclera palette keys."),
    "eyebrows": ("clean",
                 ["panel:brow", "partition:brow-lash",
                  "foundry:palette.Brow"],
                 "Dedicated brow channel family (Fac_Ebr_*), the "
                 "brow-lash partition class, and the Brow palette key."),
    "nose": ("clean",
             ["foundry:face2.nose_depth", "foundry:face2.nose_side_carve",
              "foundry:face2.nose_sig", "foundry:face2.nose_z",
              "foundry:face2.nostril_depth", "foundry:face2.tip_depth",
              "foundry:face2.tip_sig", "foundry:face2.tip_under",
              "foundry:face2.tip_z"],
             "Dedicated nose parameter family in foundry face2 "
             "(bridge/tip/nostril keys)."),
    "mouth": ("clean",
              ["panel:mouth-viseme", "panel:mouth-shape",
               "panel:mouth-corner-kit", "panel:mouth-shift",
               "partition:mouth-interior-teeth", "partition:mouth-line"],
              "Dedicated mouth channel families (viseme/shape/corner-"
              "kit/shift groups) and the mouth partition classes."),
    "facialmark": ("partial",
                   ["foundry:freckles", "foundry:palette.Freckle"],
                   "Only the freckle mark is carried estate-side "
                   "(foundry freckles flag + Freckle palette key); no "
                   "generic facial-mark slot."),
    "beastears": ("none", [],
                  "No beast-ear part in any of the four vocabularies."),
    "tail": ("none", [],
             "No tail part in any of the four vocabularies."),
    "wing": ("none", [],
             "No wing part in any of the four vocabularies."),
    "clothing": ("clean",
                 ["foundry:garment1", "foundry:garment2",
                  "partition:garment-accessory"],
                 "Foundry garment1/garment2 blocks (bodice/top/sleeves/"
                 "skirt/jewellery) + the garment-accessory partition "
                 "class."),
    "cloak": ("partial",
              ["foundry:garment1", "foundry:garment2",
               "partition:garment-accessory"],
              "No cloak-specific slot; a cloak merges into the "
              "garment blocks / garment-accessory partition class."),
    "acca": ("partial",
             ["partition:garment-accessory", "foundry:garment1.jewellery",
              "foundry:garment2.jewellery"],
             "Accessories ride the garment-accessory partition class; "
             "the only named foundry accessory subslot is jewellery. "
             "No acca-specific slot."),
    "accb": ("partial",
             ["partition:garment-accessory", "foundry:garment1.jewellery",
              "foundry:garment2.jewellery"],
             "As acca: no second accessory slot estate-side."),
    "glasses": ("partial",
                ["partition:garment-accessory"],
                "The subject partition vocabulary names a lenses "
                "partition inside garment-accessory, but the estate "
                "carriage is NOT CARRIED (partition-vocabulary gap "
                "G-PART-6); no foundry glasses slot."),
}

COLOR_TIER = "partial"
COLOR_NOTE = ("Generator colours are an unnamed swatch table (hex -> "
              "integer palette value, carried as data). The value and "
              "RGB triple carry into the foundry palette's value space, "
              "but the source names no palette slot, so no foundry "
              "palette key is assigned.")
OFFSET_TIER = "none"
OFFSET_NOTE = ("Per-part 2D sprite offsets have no estate counterpart: "
               "the estate character is 3D geometry and no vocabulary "
               "carries a per-part sprite-offset slot (the panel "
               "mouth-shift group is a mouth morph function, not a "
               "part-offset table). Values are carried as data.")
GENDER_TIER = "partial"
GENDER_NOTE = ("Carried as data. The foundry spec format has no gender "
               "field; the BaB SIG parameter space is female-bodied.")


class Refusal(Exception):
    """A settings file is refused by name, not silently mangled."""


def load_vocab(path):
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def check_targets(vocab):
    """Every estate target named in CATEGORY_MAP must exist in the
    vocabulary manifest; a dangling target is a converter defect."""
    panel = set(vocab["panel_groups"])
    parts = set(vocab["partition_classes"])
    palette = set(vocab["foundry_palette_keys"])
    face2 = set(vocab["foundry_face2_keys"])
    garment_sub = set(vocab["foundry_garment_subkeys"])
    foundry_named = (set(vocab["foundry_garment_blocks"])
                     | set(vocab["foundry_scalars"])
                     | {"face", "face2"})
    for cat, (_tier, targets, _note) in CATEGORY_MAP.items():
        for ref in targets:
            kind, _, name = ref.partition(":")
            ok = (
                (kind == "panel" and name in panel)
                or (kind == "partition" and name in parts)
                or (kind == "bab" and name == "SIG-51"
                    and len(vocab["bab_sig_parameters"]) == 51)
                or (kind == "foundry" and (
                    (name.startswith("palette.")
                     and name[len("palette."):] in palette)
                    or (name.startswith("face2.")
                        and name[len("face2."):] in face2)
                    or ("." in name
                        and name.split(".")[0] in vocab["foundry_garment_blocks"]
                        and name.split(".")[1] in garment_sub)
                    or name in foundry_named))
            )
            if not ok:
                raise AssertionError(
                    f"converter defect: category {cat!r} names estate "
                    f"target {ref!r} absent from the vocabulary manifest")


def refuse(path, reason):
    raise Refusal(f"REFUSED {path}: {reason}")


def convert(path, vocab):
    raw = Path(path).read_bytes()
    try:
        data = json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        refuse(path, f"not valid UTF-8 JSON ({exc})")
    if not isinstance(data, dict):
        refuse(path, "top level is not a JSON object")
    unknown = sorted(set(data) - {"identity", "version", "gender",
                                   "patterns", "colors", "offsets"})
    if unknown:
        refuse(path, f"unknown top-level keys: {unknown}")
    if data.get("identity") != EXPECTED_IDENTITY:
        refuse(path, f"identity is {data.get('identity')!r}, "
                     f"expected {EXPECTED_IDENTITY!r}")
    if data.get("version") != EXPECTED_VERSION:
        refuse(path, f"version is {data.get('version')!r}, "
                     f"expected {EXPECTED_VERSION!r}")
    if data.get("gender") not in ("male", "female"):
        refuse(path, f"gender is {data.get('gender')!r}, "
                     "expected 'male' or 'female'")

    patterns = data.get("patterns")
    if not isinstance(patterns, dict):
        refuse(path, "patterns is not an object")
    if sorted(patterns) != sorted(PATTERN_CATEGORIES):
        refuse(path, f"pattern categories differ from the 19 known "
                     f"categories: missing={sorted(set(PATTERN_CATEGORIES) - set(patterns))} "
                     f"unknown={sorted(set(patterns) - set(PATTERN_CATEGORIES))}")
    for cat, value in patterns.items():
        if not isinstance(value, str) or (value != "" and not PATTERN_RE.match(value)):
            refuse(path, f"patterns.{cat} is {value!r}, expected '' or pNN")

    colors = data.get("colors")
    if not isinstance(colors, dict) or not colors:
        refuse(path, "colors is not a non-empty object")
    for hexkey, value in colors.items():
        if not HEX_RE.match(hexkey):
            refuse(path, f"colors key {hexkey!r} is not a #RRGGBB hex colour")
        if not isinstance(value, int) or isinstance(value, bool) or value < 0:
            refuse(path, f"colors[{hexkey!r}] is {value!r}, expected a "
                         "non-negative integer")

    offsets = data.get("offsets")
    offset_cats = [c for c in PATTERN_CATEGORIES if c != "body"]
    if not isinstance(offsets, dict):
        refuse(path, "offsets is not an object")
    if sorted(offsets) != sorted(offset_cats):
        refuse(path, f"offset categories differ from the 18 known "
                     f"categories: missing={sorted(set(offset_cats) - set(offsets))} "
                     f"unknown={sorted(set(offsets) - set(offset_cats))}")
    for cat, value in offsets.items():
        if (not isinstance(value, dict) or sorted(value) != ["x", "y"]
                or not all(isinstance(v, int) and not isinstance(v, bool)
                           for v in value.values())):
            refuse(path, f"offsets.{cat} is {value!r}, expected "
                         "{'x': int, 'y': int}")

    parts = []
    counts = {"clean": 0, "partial": 0, "none": 0}
    nonempty = {"clean": 0, "partial": 0, "none": 0}
    for cat in PATTERN_CATEGORIES:
        tier, targets, note = CATEGORY_MAP[cat]
        counts[tier] += 1
        if patterns[cat]:
            nonempty[tier] += 1
        parts.append({
            "source_category": cat,
            "pattern_id": patterns[cat] if patterns[cat] else None,
            "set": bool(patterns[cat]),
            "mapping_tier": tier,
            "estate_targets": list(targets),
            "note": note,
        })

    color_entries = []
    for hexkey in sorted(colors):
        rgb = [int(hexkey[i:i + 2], 16) for i in (1, 3, 5)]
        color_entries.append({
            "hex": hexkey.upper(),
            "rgb": rgb,
            "source_value": colors[hexkey],
            "mapping_tier": COLOR_TIER,
            "estate_targets": [],
            "note": COLOR_NOTE,
        })

    offset_entries = []
    for cat in offset_cats:
        offset_entries.append({
            "source_category": cat,
            "x": offsets[cat]["x"],
            "y": offsets[cat]["y"],
            "mapping_tier": OFFSET_TIER,
            "estate_targets": [],
            "note": OFFSET_NOTE,
        })

    coverage = {
        "pattern_entries": {"total": len(parts), **counts},
        "pattern_entries_set": {"total": sum(nonempty.values()), **nonempty},
        "pattern_entries_unset": {
            "total": len(parts) - sum(nonempty.values()),
            **{t: counts[t] - nonempty[t] for t in counts}},
        "color_entries": {"total": len(color_entries),
                          "clean": 0, "partial": len(color_entries),
                          "none": 0},
        "offset_entries": {"total": len(offset_entries),
                           "clean": 0, "partial": 0,
                           "none": len(offset_entries)},
        "gender_field": {"total": 1, "mapping_tier": GENDER_TIER},
    }
    coverage["all_entries"] = {
        "total": (coverage["pattern_entries"]["total"]
                  + coverage["color_entries"]["total"]
                  + coverage["offset_entries"]["total"]),
        "clean": coverage["pattern_entries"]["clean"],
        "partial": (coverage["pattern_entries"]["partial"]
                    + coverage["color_entries"]["partial"]),
        "none": (coverage["pattern_entries"]["none"]
                 + coverage["offset_entries"]["none"]),
    }

    return {
        "format": FORMAT,
        "source": {
            "file": Path(path).name,
            "sha256": hashlib.sha256(raw).hexdigest(),
            "identity": data["identity"],
            "version": data["version"],
            "gender": data["gender"],
            "gender_mapping_tier": GENDER_TIER,
            "gender_note": GENDER_NOTE,
        },
        "parts": parts,
        "colors": color_entries,
        "offsets": offset_entries,
        "coverage": coverage,
    }


def dump(doc):
    return json.dumps(doc, indent=1, sort_keys=True) + "\n"


def main(argv):
    args = []
    out_dir = None
    out_file = None
    coverage_only = "--coverage" in argv
    rest = argv[1:]
    i = 0
    while i < len(rest):
        if rest[i] == "--out-dir":
            out_dir = rest[i + 1]
            i += 2
        elif rest[i] == "-o":
            out_file = rest[i + 1]
            i += 2
        elif rest[i].startswith("--"):
            i += 1
        else:
            args.append(rest[i])
            i += 1
    if not args:
        print(__doc__.splitlines()[0] if __doc__ else
              "usage: rpgmaker_generator_preset.py SETTINGS.json ...",
              file=sys.stderr)
        return 2
    vocab_path = Path(__file__).with_name("rpgmaker_generator_vocab.json")
    vocab = load_vocab(vocab_path)
    check_targets(vocab)

    docs = []
    for path in args:
        try:
            docs.append((path, convert(path, vocab)))
        except Refusal as exc:
            print(str(exc), file=sys.stderr)
            return 2
        except FileNotFoundError:
            print(f"REFUSED {path}: file not found", file=sys.stderr)
            return 2

    if coverage_only:
        total = {"pattern_entries": {"total": 0, "clean": 0, "partial": 0, "none": 0},
                 "pattern_entries_set": {"total": 0, "clean": 0, "partial": 0, "none": 0},
                 "pattern_entries_unset": {"total": 0, "clean": 0, "partial": 0, "none": 0},
                 "color_entries": {"total": 0, "clean": 0, "partial": 0, "none": 0},
                 "offset_entries": {"total": 0, "clean": 0, "partial": 0, "none": 0},
                 "all_entries": {"total": 0, "clean": 0, "partial": 0, "none": 0}}
        for _path, doc in docs:
            for section, fields in total.items():
                for key in fields:
                    fields[key] += doc["coverage"][section][key]
        print(dump({"format": "rpgmaker-generator-preset/coverage-1",
                    "files": [doc["source"]["file"] for _p, doc in docs],
                    "coverage": total}), end="")
        return 0

    for path, doc in docs:
        text = dump(doc)
        if out_dir:
            dest = Path(out_dir) / (Path(path).stem + ".estate.json")
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text, encoding="utf-8")
            print(f"{path} -> {dest}")
        elif out_file and len(docs) == 1:
            Path(out_file).write_text(text, encoding="utf-8")
            print(f"{path} -> {out_file}")
        else:
            print(text, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
