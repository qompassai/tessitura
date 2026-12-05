#!/usr/bin/env python3
# Tests for tools/rpgmaker_generator_preset.py (harvest fan-out item 6).
# Validation half: a well-formed CharacterGeneratorSettings file
# converts, coverage is counted mechanically, output is deterministic.
# Adversarial half: malformed settings files are refused BY NAME --
# truncated JSON, wrong identity, wrong version, a bad pattern value,
# an unknown category, a non-hex colour key. A refusal writes no
# output and names the offending file.
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOL = HERE / "rpgmaker_generator_preset.py"

CATEGORIES = [
    "body", "face", "fronthair", "rearhair", "beard", "ears", "eyes",
    "eyebrows", "nose", "mouth", "facialmark", "beastears", "tail",
    "wing", "clothing", "cloak", "acca", "accb", "glasses",
]


def valid_settings():
    return {
        "identity": "CharacterGeneratorSettings",
        "version": "2.0.0",
        "gender": "female",
        "patterns": {c: "p01" if c in ("body", "eyes", "clothing") else ""
                     for c in CATEGORIES},
        "colors": {"#F9C19D": 0, "#2C80CB": 9},
        "offsets": {c: {"x": 0, "y": 0} for c in CATEGORIES if c != "body"},
    }


def run(*args):
    return subprocess.run([sys.executable, str(TOOL), *args],
                          capture_output=True, text=True)


class ConvertTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, name, obj_or_text):
        path = self.dir / name
        if isinstance(obj_or_text, str):
            path.write_text(obj_or_text, encoding="utf-8")
        else:
            path.write_text(json.dumps(obj_or_text), encoding="utf-8")
        return path

    def test_valid_file_converts_with_mechanical_coverage(self):
        src = self.write("crowd.json", valid_settings())
        out = self.dir / "crowd.estate.json"
        res = run(str(src), "-o", str(out))
        self.assertEqual(res.returncode, 0, res.stderr)
        doc = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual(doc["format"], "rpgmaker-generator-preset/estate-1")
        self.assertEqual(len(doc["parts"]), 19)
        self.assertEqual(len(doc["colors"]), 2)
        self.assertEqual(len(doc["offsets"]), 18)
        cov = doc["coverage"]
        self.assertEqual(cov["pattern_entries"]["total"], 19)
        self.assertEqual(cov["pattern_entries"]["clean"]
                         + cov["pattern_entries"]["partial"]
                         + cov["pattern_entries"]["none"], 19)
        self.assertEqual(cov["pattern_entries_set"]["total"], 3)
        eyes = next(p for p in doc["parts"] if p["source_category"] == "eyes")
        self.assertEqual(eyes["mapping_tier"], "clean")
        beard = next(p for p in doc["parts"] if p["source_category"] == "beard")
        self.assertEqual(beard["mapping_tier"], "none")
        self.assertEqual(beard["estate_targets"], [])

    def test_twin_run_byte_identical(self):
        src = self.write("crowd.json", valid_settings())
        a, b = self.dir / "a.json", self.dir / "b.json"
        self.assertEqual(run(str(src), "-o", str(a)).returncode, 0)
        self.assertEqual(run(str(src), "-o", str(b)).returncode, 0)
        self.assertEqual(a.read_bytes(), b.read_bytes())

    def assert_refused_by_name(self, name, obj_or_text):
        src = self.write(name, obj_or_text)
        out = self.dir / "should_not_exist.json"
        res = run(str(src), "-o", str(out))
        self.assertEqual(res.returncode, 2, res.stdout)
        self.assertIn(name, res.stderr)
        self.assertIn("REFUSED", res.stderr)
        self.assertFalse(out.exists())

    def test_truncated_json_refused(self):
        self.assert_refused_by_name("broken.json", '{"identity": "Charact')

    def test_wrong_identity_refused(self):
        bad = valid_settings()
        bad["identity"] = "SomethingElse"
        self.assert_refused_by_name("wrongid.json", bad)

    def test_wrong_version_refused(self):
        bad = valid_settings()
        bad["version"] = "1.0.0"
        self.assert_refused_by_name("wrongver.json", bad)

    def test_bad_pattern_value_refused(self):
        bad = valid_settings()
        bad["patterns"]["eyes"] = "blue"
        self.assert_refused_by_name("badpat.json", bad)

    def test_unknown_category_refused(self):
        bad = valid_settings()
        bad["patterns"]["hat"] = "p01"
        self.assert_refused_by_name("unknowncat.json", bad)

    def test_non_hex_colour_key_refused(self):
        bad = valid_settings()
        bad["colors"] = {"red": 0}
        self.assert_refused_by_name("badcolor.json", bad)

    def test_missing_file_refused(self):
        res = run(str(self.dir / "nope.json"))
        self.assertEqual(res.returncode, 2)
        self.assertIn("nope.json", res.stderr)


if __name__ == "__main__":
    unittest.main()
