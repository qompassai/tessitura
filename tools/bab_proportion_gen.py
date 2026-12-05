#!/usr/bin/env python3
"""Mechanical generator of the bab_proportion.rs parameter table.

Transcription provenance for the C12 extraction: the amplitude
column is read from the Build-A-Bod census of record
(`census/census_ref.json` in the BaB seat, sha256 verified against
`bab_spec::CENSUS_PIN` before any value is read) — for a landmark
signature, the census's `landmark_delta_at_max` at that landmark;
for a maxdisp signature, the census's `max_disp`. Values are
emitted in millimetres at full f64 precision.

The family column is RECORD SS8's classification. The MakeHuman
and MB-Lab crosswalk columns are the lane's authored mapping
(bases stated in MEASURE-LAYER-RECORD.md) carried here as data so
the table regenerates reproducibly; the checker
(`tools/bab_proportion_check.py`) verifies every cited name
against the source vocabularies independently.

Usage: bab_proportion_gen.py <census_ref.json> > table_fragment.rs
"""
import hashlib
import json
import sys

CENSUS_PIN = "102fdbabaac8ccb682e69a97737103ddfc96ceb7a6a1d03b24e2fbd3983893df"

# The frozen SIG table (bab_spec::SIG_TABLE), name -> ("lm", landmark)
# or ("maxdisp", None). The emitted artefact re-derives signatures
# from bab_spec at runtime; this copy exists so the generator can
# find each parameter's census amplitude.
SIG = {
    "FBMBodySize": ("lm", "bust_depth"),
    "FBMBodybuilderSize": ("lm", "bust_depth"),
    "FBMEmaciated": ("lm", "midthigh_depth"),
    "FBMFitnessSize": ("lm", "bust_depth"),
    "FBMHeavy": ("lm", "waist_depth"),
    "FBMHeight": ("lm", "height"),
    "FBMPearFigure": ("lm", "hip_depth"),
    "FBMThin": ("lm", "midthigh_depth"),
    "FBMVoluptuous": ("lm", "hip_width"),
    "PBMBreastsCleavage": ("lm", "bust_depth"),
    "PBMBreastsDiameter": ("lm", "bust_width"),
    "PBMBreastsGone": ("lm", "bust_depth"),
    "PBMBreastsHeavy": ("lm", "bust_width"),
    "PBMBreastsSize": ("lm", "bust_width"),
    "PBMBreastsSmall": ("lm", "bust_depth"),
    "PBMBreastsUnderCurve": ("lm", "bust_width"),
    "PBMCalvesSize": ("lm", "calf_L_width"),
    "PBMFeetArch": ("maxdisp", None),
    "PBMFeetThickness": ("lm", "ankle_depth"),
    "PBMFootLengthL": ("lm", "bbox_depth"),
    "PBMFootLengthR": ("lm", "bbox_depth"),
    "PBMForearmsSize": ("maxdisp", None),
    "PBMGlutesLowerDepth": ("lm", "hip_depth"),
    "PBMGlutesSize": ("lm", "hip_depth"),
    "PBMGlutesUpperDepth": ("lm", "hip_depth"),
    "PBMGlutesWidth": ("lm", "hip_depth"),
    "PBMHandsThickness": ("maxdisp", None),
    "PBMHipBoneSize": ("lm", "waist_width"),
    "PBMHipSize": ("lm", "hip_width"),
    "PBMKneeBonesSize": ("lm", "knee_width"),
    "PBMLatsSize": ("lm", "bust_width"),
    "PBMLegsLength": ("lm", "height"),
    "PBMLoveHandles": ("lm", "waist_width"),
    "PBMNeckSize": ("lm", "neck_width"),
    "PBMPregnant": ("lm", "waist_depth"),
    "PBMRibcageSize": ("lm", "underbust_width"),
    "PBMShinsSize": ("lm", "calf_L_width"),
    "PBMShouldersSize": ("maxdisp", None),
    "PBMSternumDepth": ("lm", "bust_depth"),
    "PBMStomachDepth": ("lm", "waist_depth"),
    "PBMThighsSize": ("lm", "midthigh_width"),
    "PBMTrapsSize": ("lm", "neck_width"),
    "PBMUpperArmsSize": ("maxdisp", None),
    "PBMWaistWidth": ("lm", "waist_width"),
    "PBMWristSize": ("maxdisp", None),
    "SCLArmsLength": ("lm", "bbox_width"),
    "SCLChestDepth": ("lm", "bust_depth"),
    "SCLChestWidth": ("lm", "bust_width"),
    "SCLNeckLength": ("lm", "height"),
    "SCLShldrsWidth": ("lm", "bbox_width"),
    "SCLTorsoLength": ("lm", "height"),
}

LENGTH_SCALE = {"FBMHeight", "PBMLegsLength", "SCLArmsLength",
                "SCLTorsoLength", "SCLNeckLength"}
MASS = {"FBMBodySize", "FBMHeavy", "FBMThin", "FBMEmaciated",
        "FBMVoluptuous", "FBMPearFigure", "FBMBodybuilderSize",
        "FBMFitnessSize"}

# MakeHuman measure cross-reference (None = no MH analogue).
MH = {
    "FBMBodySize": "measure-bust-circ",
    "FBMBodybuilderSize": "measure-bust-circ",
    "FBMEmaciated": "measure-thigh-circ",
    "FBMFitnessSize": "measure-bust-circ",
    "FBMHeavy": "measure-waist-circ",
    "FBMHeight": None,
    "FBMPearFigure": "measure-hips-circ",
    "FBMThin": "measure-thigh-circ",
    "FBMVoluptuous": "measure-hips-circ",
    "PBMBreastsCleavage": "measure-bust-circ",
    "PBMBreastsDiameter": "measure-bust-circ",
    "PBMBreastsGone": "measure-bust-circ",
    "PBMBreastsHeavy": "measure-bust-circ",
    "PBMBreastsSize": "measure-bust-circ",
    "PBMBreastsSmall": "measure-bust-circ",
    "PBMBreastsUnderCurve": "measure-bust-circ",
    "PBMCalvesSize": "measure-calf-circ",
    "PBMFeetArch": None,
    "PBMFeetThickness": "measure-ankle-circ",
    "PBMFootLengthL": None,
    "PBMFootLengthR": None,
    "PBMForearmsSize": None,
    "PBMGlutesLowerDepth": "measure-hips-circ",
    "PBMGlutesSize": "measure-hips-circ",
    "PBMGlutesUpperDepth": "measure-hips-circ",
    "PBMGlutesWidth": "measure-hips-circ",
    "PBMHandsThickness": None,
    "PBMHipBoneSize": "measure-waist-circ",
    "PBMHipSize": "measure-hips-circ",
    "PBMKneeBonesSize": "measure-knee-circ",
    "PBMLatsSize": "measure-bust-circ",
    "PBMLegsLength": "measure-upperleg-height",
    "PBMLoveHandles": "measure-waist-circ",
    "PBMNeckSize": "measure-neck-circ",
    "PBMPregnant": "measure-waist-circ",
    "PBMRibcageSize": "measure-underbust-circ",
    "PBMShinsSize": "measure-calf-circ",
    "PBMShouldersSize": "measure-shoulder-dist",
    "PBMSternumDepth": "measure-bust-circ",
    "PBMStomachDepth": "measure-waist-circ",
    "PBMThighsSize": "measure-thigh-circ",
    "PBMTrapsSize": "measure-neck-circ",
    "PBMUpperArmsSize": "measure-upperarm-circ",
    "PBMWaistWidth": "measure-waist-circ",
    "PBMWristSize": "measure-wrist-circ",
    "SCLArmsLength": "measure-upperarm-length",
    "SCLChestDepth": "measure-bust-circ",
    "SCLChestWidth": "measure-bust-circ",
    "SCLNeckLength": "measure-neck-height",
    "SCLShldrsWidth": "measure-shoulder-dist",
    "SCLTorsoLength": "measure-napetowaist-dist",
}

# MB-Lab taxonomy cross-reference (None = no MB-Lab analogue).
MBLAB = {
    "FBMBodySize": None,
    "FBMBodybuilderSize": None,
    "FBMEmaciated": None,
    "FBMFitnessSize": None,
    "FBMHeavy": None,
    "FBMHeight": "Body_Size",
    "FBMPearFigure": None,
    "FBMThin": None,
    "FBMVoluptuous": None,
    "PBMBreastsCleavage": None,
    "PBMBreastsDiameter": "Torso_BreastMass-BreastScaleY",
    "PBMBreastsGone": "Torso_BreastMass-BreastScaleY",
    "PBMBreastsHeavy": "Torso_BreastMass-BreastTone-Mass-Tone",
    "PBMBreastsSize": "Torso_BreastMass-BreastScaleY",
    "PBMBreastsSmall": "Torso_BreastMass-BreastScaleY",
    "PBMBreastsUnderCurve": None,
    "PBMCalvesSize": "Legs_CalfGirth",
    "PBMFeetArch": None,
    "PBMFeetThickness": "Feet_SizeZ",
    "PBMFootLengthL": "Feet_SizeY",
    "PBMFootLengthR": "Feet_SizeY",
    "PBMForearmsSize": "Arms_ForearmSize",
    "PBMGlutesLowerDepth": "Pelvis_SizeY",
    "PBMGlutesSize": "Pelvis_GluteusSize",
    "PBMGlutesUpperDepth": "Pelvis_SizeY",
    "PBMGlutesWidth": "Pelvis_SizeX",
    "PBMHandsThickness": "Hands_Mass-Tone",
    "PBMHipBoneSize": "Pelvis_SizeX",
    "PBMHipSize": "Pelvis_Girth",
    "PBMKneeBonesSize": "Legs_KneeSize",
    "PBMLatsSize": "Torso_Dorsi",
    "PBMLegsLength": "Legs_UpperlegLength",
    "PBMLoveHandles": "Stomach_LocalFat",
    "PBMNeckSize": "Neck_Size",
    "PBMPregnant": "Stomach_Volume",
    "PBMRibcageSize": "Chest_SizeX",
    "PBMShinsSize": "Legs_LowerlegSize",
    "PBMShouldersSize": "Shoulders_Size",
    "PBMSternumDepth": "Chest_SizeY",
    "PBMStomachDepth": "Stomach_Volume",
    "PBMThighsSize": "Legs_UpperlegSize",
    "PBMTrapsSize": "Neck_TrapeziousSize",
    "PBMUpperArmsSize": "Arms_UpperarmSize",
    "PBMWaistWidth": "Waist_Size",
    "PBMWristSize": "Wrists_Size",
    "SCLArmsLength": "Arms_UpperarmLength",
    "SCLChestDepth": "Chest_SizeY",
    "SCLChestWidth": "Chest_SizeX",
    "SCLNeckLength": "Neck_Length",
    "SCLShldrsWidth": "Shoulders_SizeX",
    "SCLTorsoLength": "Torso_Length",
}


def opt(v):
    return "None" if v is None else 'Some("%s")' % v


def main():
    raw = open(sys.argv[1], "rb").read()
    digest = hashlib.sha256(raw).hexdigest()
    if digest != CENSUS_PIN:
        sys.exit("census pin mismatch: %s" % digest)
    census = json.loads(raw)
    keys = {s["name"]: s for s in census["meshes"]["G3F"]["shape_keys"]}
    assert len(SIG) == 51 and set(SIG) == set(keys) & set(SIG)
    rows = []
    for name in sorted(SIG):
        kind, lm = SIG[name]
        entry = keys[name]
        if kind == "lm":
            amp_m = entry["landmark_delta_at_max"][lm]
        else:
            amp_m = entry["max_disp"]
        family = ("LengthScale" if name in LENGTH_SCALE
                  else "Mass" if name in MASS else "Regional")
        rows.append((name, family, amp_m * 1000.0))
    print("// GENERATED by tools/bab_proportion_gen.py from the")
    print("// pin-verified census of record — do not hand-edit the")
    print("// amplitude column; regenerate instead.")
    print("pub const PARAMETERS: &[ParameterDef] = &[")
    for name, family, amp_mm in rows:
        print("    ParameterDef {")
        print('        name: "%s",' % name)
        print("        family: Family::%s," % family)
        print("        amplitude_mm: %r," % amp_mm)
        print("        mh_measure: %s," % opt(MH[name]))
        print("        mblab_analogue: %s," % opt(MBLAB[name]))
        print("    },")
    print("];")


if __name__ == "__main__":
    main()
