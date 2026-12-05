//! The shared proportion definition, `proportion-definition/1`:
//! NEXT-PLAN C12's extraction, landed as the platform adaptation
//! plan's items M-1 + B-2 (2026-12-04). The Build-A-Bod
//! programme's RECORD §8 classified its 51 body parameters as a
//! medium-neutral character definition — statements about a
//! character's proportions, expressed as landmark amplitudes at
//! a stated reference height, that any medium can honour in its
//! own units. This module is that classification promoted to a
//! versioned artefact of record inside tessitura-core, beside
//! the two spec dialects: the foundry dialect and `bab-spec/1`
//! both cite it; neither owns it.
//!
//! What the artefact carries:
//! - the 51 parameters: name, family (RECORD §8's grouping),
//!   class (all 51 are medium-neutral; the 3D-specific and
//!   detail classes of RECORD §8 hold no members — the detail
//!   family's home is an Owner decision, D5, and nothing here
//!   pre-empts it), the calibration signature (read live from
//!   the frozen `bab_spec::SIG_TABLE`, never re-transcribed),
//!   and the reference amplitude in millimetres, transcribed
//!   mechanically from the pin-verified census of record by
//!   `tools/bab_proportion_gen.py` (the census's landmark delta
//!   at slider maximum for a landmark signature; its max
//!   displacement for a maxdisp signature);
//! - two taxonomy crosswalks, as data: each parameter's
//!   MakeHuman measure analogue (M-1 — signature-derived; the
//!   cited names resolve against `measurement_modifiers.json`,
//!   verified by `tools/bab_proportion_check.py`) and its
//!   MB-Lab analogue (B-2 — region/taxonomy-derived against the
//!   human-female morph vocabulary; knowledge only, no MB-Lab
//!   data crosses — its database and output are AGPL);
//! - the measure definitions (B-1: measures as data) — the
//!   named measurements of the measure layer, defined in
//!   `bab_measure`'s data rows and serialised here so a measure
//!   is inspectable, diffable, and portable without a code
//!   change;
//! - the `proportion-constraint/1` spec form: a character
//!   constrained by slider values AND by measurements
//!   (target ± tolerance, in mm) in one document, validated
//!   fail-closed in the estate idiom — an undefined measurement
//!   or an unknown slider is refused by name.
//!
//! Amplitudes are at the census's reference height
//! (1.8023 m — the reference body's own height, the frame
//! the census of record is expressed in). A sibling
//! medium claiming the same character definition is held to
//! RECORD §8's evidence shape: per-parameter signature parity
//! in its own landmark instrument, a deformation battery, and
//! a determinism check.

use serde_json::{json, Value};

use crate::bab_measure::{measure_defs_of_record, MeasureDef};
use crate::bab_spec::{self, Sig};
use crate::spec::SpecError;

/// The shared proportion definition's format identifier.
pub const PROPORTION_FORMAT: &str = "proportion-definition/1";
/// The constraint spec form's format identifier.
pub const CONSTRAINT_FORMAT: &str = "proportion-constraint/1";
/// The reference height the amplitudes are stated at (metres):
/// the census reference body's own height.
pub const REFERENCE_HEIGHT_M: f64 = 1.8023;
/// The census reference frame's z origin (metres).
pub const FRAME_ZMIN_M: f64 = -0.002;

/// A parameter's family, per RECORD §8's classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Lengths & scales.
    LengthScale,
    /// Whole-body mass distribution.
    Mass,
    /// Regional proportion.
    Regional,
}

impl Family {
    pub fn as_str(&self) -> &'static str {
        match self {
            Family::LengthScale => "length-scale",
            Family::Mass => "mass",
            Family::Regional => "regional",
        }
    }
}

/// A parameter's class in the shared definition (RECORD §8).
/// All 51 parameters of record are medium-neutral; the other
/// two classes are part of the format (they classify the
/// corrective concept and the detail family in RECORD §8) but
/// hold no parameter of this artefact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamClass {
    MediumNeutral,
    ThreeDSpecific,
    Detail,
}

impl ParamClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            ParamClass::MediumNeutral => "medium-neutral",
            ParamClass::ThreeDSpecific => "3d-specific",
            ParamClass::Detail => "detail",
        }
    }
}

/// One parameter of the shared definition.
#[derive(Debug, Clone, Copy)]
pub struct ParameterDef {
    pub name: &'static str,
    pub family: Family,
    /// The reference amplitude at slider maximum, in
    /// millimetres, from the census of record (see the module
    /// docs for which census field, by signature kind).
    pub amplitude_mm: f64,
    /// The MakeHuman measure this parameter's signature most
    /// directly states (M-1 crosswalk), or None where MakeHuman
    /// carries no analogue.
    pub mh_measure: Option<&'static str>,
    /// The MB-Lab parameter this parameter maps to (B-2
    /// crosswalk; a coupled composite is cited by its stem), or
    /// None where MB-Lab carries no analogue.
    pub mblab_analogue: Option<&'static str>,
}

impl ParameterDef {
    /// Every parameter of this artefact is medium-neutral
    /// (RECORD §8).
    pub fn class(&self) -> ParamClass {
        ParamClass::MediumNeutral
    }

    /// The calibration signature, read from the frozen dialect
    /// table — the definition cites the dialect's freeze, it
    /// does not re-transcribe it.
    pub fn signature(&self) -> Sig {
        bab_spec::sig_of(self.name).expect("every definition parameter is in the frozen SIG table")
    }
}

/// The MakeHuman measure vocabulary of record: the 20 targets
/// of `measurement_modifiers.json`'s `measure` group, counted
/// mechanically from the extracted payload (sha256
/// 99dc2b46dbf1dc95a22c20ec3f88687130eb7b66d07f21e6e20e2c7b707e39db).
/// `tools/bab_proportion_check.py` re-verifies this list
/// against the file itself; a citation outside it is a defect.
pub const MH_MEASURE_VOCABULARY: &[&str] = &[
    "measure-neck-circ",
    "measure-neck-height",
    "measure-upperarm-circ",
    "measure-upperarm-length",
    "measure-lowerarm-length",
    "measure-wrist-circ",
    "measure-frontchest-dist",
    "measure-bust-circ",
    "measure-underbust-circ",
    "measure-waist-circ",
    "measure-napetowaist-dist",
    "measure-waisttohip-dist",
    "measure-shoulder-dist",
    "measure-hips-circ",
    "measure-upperleg-height",
    "measure-thigh-circ",
    "measure-lowerleg-height",
    "measure-calf-circ",
    "measure-knee-circ",
    "measure-ankle-circ",
];

// GENERATED by tools/bab_proportion_gen.py from the
// pin-verified census of record — do not hand-edit the
// amplitude column; regenerate instead.
pub const PARAMETERS: &[ParameterDef] = &[
    ParameterDef {
        name: "FBMBodySize",
        family: Family::Mass,
        amplitude_mm: 50.15,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "FBMBodybuilderSize",
        family: Family::Mass,
        amplitude_mm: 33.910000000000004,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "FBMEmaciated",
        family: Family::Mass,
        amplitude_mm: -29.31,
        mh_measure: Some("measure-thigh-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "FBMFitnessSize",
        family: Family::Mass,
        amplitude_mm: 21.26,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "FBMHeavy",
        family: Family::Mass,
        amplitude_mm: 216.48999999999998,
        mh_measure: Some("measure-waist-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "FBMHeight",
        family: Family::LengthScale,
        amplitude_mm: -136.04,
        mh_measure: None,
        mblab_analogue: Some("Body_Size"),
    },
    ParameterDef {
        name: "FBMPearFigure",
        family: Family::Mass,
        amplitude_mm: 107.58,
        mh_measure: Some("measure-hips-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "FBMThin",
        family: Family::Mass,
        amplitude_mm: -24.6,
        mh_measure: Some("measure-thigh-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "FBMVoluptuous",
        family: Family::Mass,
        amplitude_mm: 62.56,
        mh_measure: Some("measure-hips-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "PBMBreastsCleavage",
        family: Family::Regional,
        amplitude_mm: 21.86,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "PBMBreastsDiameter",
        family: Family::Regional,
        amplitude_mm: 23.029999999999998,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Torso_BreastMass-BreastScaleY"),
    },
    ParameterDef {
        name: "PBMBreastsGone",
        family: Family::Regional,
        amplitude_mm: -15.08,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Torso_BreastMass-BreastScaleY"),
    },
    ParameterDef {
        name: "PBMBreastsHeavy",
        family: Family::Regional,
        amplitude_mm: 61.43,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Torso_BreastMass-BreastTone-Mass-Tone"),
    },
    ParameterDef {
        name: "PBMBreastsSize",
        family: Family::Regional,
        amplitude_mm: 64.53,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Torso_BreastMass-BreastScaleY"),
    },
    ParameterDef {
        name: "PBMBreastsSmall",
        family: Family::Regional,
        amplitude_mm: -13.610000000000001,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Torso_BreastMass-BreastScaleY"),
    },
    ParameterDef {
        name: "PBMBreastsUnderCurve",
        family: Family::Regional,
        amplitude_mm: 20.1,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: None,
    },
    ParameterDef {
        name: "PBMCalvesSize",
        family: Family::Regional,
        amplitude_mm: 11.42,
        mh_measure: Some("measure-calf-circ"),
        mblab_analogue: Some("Legs_CalfGirth"),
    },
    ParameterDef {
        name: "PBMFeetArch",
        family: Family::Regional,
        amplitude_mm: 8.773959189582184,
        mh_measure: None,
        mblab_analogue: None,
    },
    ParameterDef {
        name: "PBMFeetThickness",
        family: Family::Regional,
        amplitude_mm: 19.040000000000003,
        mh_measure: Some("measure-ankle-circ"),
        mblab_analogue: Some("Feet_SizeZ"),
    },
    ParameterDef {
        name: "PBMFootLengthL",
        family: Family::Regional,
        amplitude_mm: 28.77,
        mh_measure: None,
        mblab_analogue: Some("Feet_SizeY"),
    },
    ParameterDef {
        name: "PBMFootLengthR",
        family: Family::Regional,
        amplitude_mm: 28.77,
        mh_measure: None,
        mblab_analogue: Some("Feet_SizeY"),
    },
    ParameterDef {
        name: "PBMForearmsSize",
        family: Family::Regional,
        amplitude_mm: 11.76558871503993,
        mh_measure: None,
        mblab_analogue: Some("Arms_ForearmSize"),
    },
    ParameterDef {
        name: "PBMGlutesLowerDepth",
        family: Family::Regional,
        amplitude_mm: 10.02,
        mh_measure: Some("measure-hips-circ"),
        mblab_analogue: Some("Pelvis_SizeY"),
    },
    ParameterDef {
        name: "PBMGlutesSize",
        family: Family::Regional,
        amplitude_mm: 21.56,
        mh_measure: Some("measure-hips-circ"),
        mblab_analogue: Some("Pelvis_GluteusSize"),
    },
    ParameterDef {
        name: "PBMGlutesUpperDepth",
        family: Family::Regional,
        amplitude_mm: 7.7,
        mh_measure: Some("measure-hips-circ"),
        mblab_analogue: Some("Pelvis_SizeY"),
    },
    ParameterDef {
        name: "PBMGlutesWidth",
        family: Family::Regional,
        amplitude_mm: 5.92,
        mh_measure: Some("measure-hips-circ"),
        mblab_analogue: Some("Pelvis_SizeX"),
    },
    ParameterDef {
        name: "PBMHandsThickness",
        family: Family::Regional,
        amplitude_mm: 2.568580712927287,
        mh_measure: None,
        mblab_analogue: Some("Hands_Mass-Tone"),
    },
    ParameterDef {
        name: "PBMHipBoneSize",
        family: Family::Regional,
        amplitude_mm: 32.44,
        mh_measure: Some("measure-waist-circ"),
        mblab_analogue: Some("Pelvis_SizeX"),
    },
    ParameterDef {
        name: "PBMHipSize",
        family: Family::Regional,
        amplitude_mm: 44.83,
        mh_measure: Some("measure-hips-circ"),
        mblab_analogue: Some("Pelvis_Girth"),
    },
    ParameterDef {
        name: "PBMKneeBonesSize",
        family: Family::Regional,
        amplitude_mm: 3.57,
        mh_measure: Some("measure-knee-circ"),
        mblab_analogue: Some("Legs_KneeSize"),
    },
    ParameterDef {
        name: "PBMLatsSize",
        family: Family::Regional,
        amplitude_mm: 39.39,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Torso_Dorsi"),
    },
    ParameterDef {
        name: "PBMLegsLength",
        family: Family::LengthScale,
        amplitude_mm: 190.0,
        mh_measure: Some("measure-upperleg-height"),
        mblab_analogue: Some("Legs_UpperlegLength"),
    },
    ParameterDef {
        name: "PBMLoveHandles",
        family: Family::Regional,
        amplitude_mm: 12.74,
        mh_measure: Some("measure-waist-circ"),
        mblab_analogue: Some("Stomach_LocalFat"),
    },
    ParameterDef {
        name: "PBMNeckSize",
        family: Family::Regional,
        amplitude_mm: 18.35,
        mh_measure: Some("measure-neck-circ"),
        mblab_analogue: Some("Neck_Size"),
    },
    ParameterDef {
        name: "PBMPregnant",
        family: Family::Regional,
        amplitude_mm: 112.79,
        mh_measure: Some("measure-waist-circ"),
        mblab_analogue: Some("Stomach_Volume"),
    },
    ParameterDef {
        name: "PBMRibcageSize",
        family: Family::Regional,
        amplitude_mm: 34.05,
        mh_measure: Some("measure-underbust-circ"),
        mblab_analogue: Some("Chest_SizeX"),
    },
    ParameterDef {
        name: "PBMShinsSize",
        family: Family::Regional,
        amplitude_mm: 27.93,
        mh_measure: Some("measure-calf-circ"),
        mblab_analogue: Some("Legs_LowerlegSize"),
    },
    ParameterDef {
        name: "PBMShouldersSize",
        family: Family::Regional,
        amplitude_mm: 32.00822358980564,
        mh_measure: Some("measure-shoulder-dist"),
        mblab_analogue: Some("Shoulders_Size"),
    },
    ParameterDef {
        name: "PBMSternumDepth",
        family: Family::Regional,
        amplitude_mm: 22.78,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Chest_SizeY"),
    },
    ParameterDef {
        name: "PBMStomachDepth",
        family: Family::Regional,
        amplitude_mm: 18.83,
        mh_measure: Some("measure-waist-circ"),
        mblab_analogue: Some("Stomach_Volume"),
    },
    ParameterDef {
        name: "PBMThighsSize",
        family: Family::Regional,
        amplitude_mm: 25.28,
        mh_measure: Some("measure-thigh-circ"),
        mblab_analogue: Some("Legs_UpperlegSize"),
    },
    ParameterDef {
        name: "PBMTrapsSize",
        family: Family::Regional,
        amplitude_mm: 63.14,
        mh_measure: Some("measure-neck-circ"),
        mblab_analogue: Some("Neck_TrapeziousSize"),
    },
    ParameterDef {
        name: "PBMUpperArmsSize",
        family: Family::Regional,
        amplitude_mm: 17.83297366744249,
        mh_measure: Some("measure-upperarm-circ"),
        mblab_analogue: Some("Arms_UpperarmSize"),
    },
    ParameterDef {
        name: "PBMWaistWidth",
        family: Family::Regional,
        amplitude_mm: 40.56,
        mh_measure: Some("measure-waist-circ"),
        mblab_analogue: Some("Waist_Size"),
    },
    ParameterDef {
        name: "PBMWristSize",
        family: Family::Regional,
        amplitude_mm: 5.621284951497406,
        mh_measure: Some("measure-wrist-circ"),
        mblab_analogue: Some("Wrists_Size"),
    },
    ParameterDef {
        name: "SCLArmsLength",
        family: Family::LengthScale,
        amplitude_mm: 208.81,
        mh_measure: Some("measure-upperarm-length"),
        mblab_analogue: Some("Arms_UpperarmLength"),
    },
    ParameterDef {
        name: "SCLChestDepth",
        family: Family::Regional,
        amplitude_mm: 49.26,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Chest_SizeY"),
    },
    ParameterDef {
        name: "SCLChestWidth",
        family: Family::Regional,
        amplitude_mm: 51.65,
        mh_measure: Some("measure-bust-circ"),
        mblab_analogue: Some("Chest_SizeX"),
    },
    ParameterDef {
        name: "SCLNeckLength",
        family: Family::LengthScale,
        amplitude_mm: 20.88,
        mh_measure: Some("measure-neck-height"),
        mblab_analogue: Some("Neck_Length"),
    },
    ParameterDef {
        name: "SCLShldrsWidth",
        family: Family::Regional,
        amplitude_mm: 52.85,
        mh_measure: Some("measure-shoulder-dist"),
        mblab_analogue: Some("Shoulders_SizeX"),
    },
    ParameterDef {
        name: "SCLTorsoLength",
        family: Family::LengthScale,
        amplitude_mm: 71.08,
        mh_measure: Some("measure-napetowaist-dist"),
        mblab_analogue: Some("Torso_Length"),
    },
];

/// The parameter of the given name, if it is in the definition.
pub fn parameter(name: &str) -> Option<&'static ParameterDef> {
    PARAMETERS.iter().find(|p| p.name == name)
}

/// The definition artefact as JSON: the portable, diffable
/// form of `proportion-definition/1`. Signatures are read live
/// from the frozen `bab_spec` table; measure definitions are
/// serialised from `bab_measure`'s data rows.
pub fn definition_json() -> Value {
    let parameters: Vec<Value> = PARAMETERS
        .iter()
        .map(|p| {
            let signature = match p.signature() {
                Sig::Lm(landmark) => json!({"kind": "lm", "landmark": landmark}),
                Sig::MaxDisp => json!({"kind": "maxdisp"}),
            };
            json!({
                "name": p.name,
                "family": p.family.as_str(),
                "class": p.class().as_str(),
                "signature": signature,
                "amplitude_mm": p.amplitude_mm,
                "mh_measure": p.mh_measure,
                "mblab_analogue": p.mblab_analogue,
            })
        })
        .collect();
    let measures: Vec<Value> = measure_defs_of_record()
        .iter()
        .map(MeasureDef::to_json)
        .collect();
    json!({
        "format": PROPORTION_FORMAT,
        "units": "mm",
        "reference_height_m": REFERENCE_HEIGHT_M,
        "frame": {"zmin_m": FRAME_ZMIN_M, "height_m": REFERENCE_HEIGHT_M,
                  "rule": "census reference frame (the reference body's own frame); the measure instrument frames each measured body by its own zmin/height, the landmark instrument's default mode"},
        "census_pin": bab_spec::CENSUS_PIN,
        "parameters": parameters,
        "measures": measures,
    })
}

fn err(errors: &mut Vec<SpecError>, path: &str, defect: String) {
    errors.push(SpecError {
        path: path.to_string(),
        defect,
    });
}

const CONSTRAINT_KEYS: &[&str] = &["format", "sliders", "measurements"];
const MEASUREMENT_KEYS: &[&str] = &["measure", "target_mm", "tolerance_mm"];

/// Validate a `proportion-constraint/1` document, fail-closed in
/// the estate idiom: every defect is named at its path. A
/// constraint names slider values (against the 51-parameter
/// vocabulary, each within the census slider range −1..=1)
/// and/or measurement constraints (against the measure
/// definitions of record, target and tolerance in mm, both
/// positive). An undefined measurement is refused by name —
/// that refusal is this form's reason to exist: a character
/// spec that constrains by a measurement nobody defined must
/// never be silently read as constraining by nothing.
pub fn validate_constraint(doc: &Value) -> Result<(), Vec<SpecError>> {
    let mut errors: Vec<SpecError> = Vec::new();
    let Some(obj) = doc.as_object() else {
        err(
            &mut errors,
            "$",
            "constraint document must be an object".into(),
        );
        return Err(errors);
    };
    for key in obj.keys() {
        if !CONSTRAINT_KEYS.contains(&key.as_str()) {
            err(&mut errors, "$", format!("unknown key {key:?}"));
        }
    }
    match obj.get("format").and_then(Value::as_str) {
        Some(CONSTRAINT_FORMAT) => {}
        _ => err(
            &mut errors,
            "$.format",
            format!("must be exactly {CONSTRAINT_FORMAT:?}"),
        ),
    }
    if let Some(sliders) = obj.get("sliders") {
        match sliders.as_object() {
            Some(map) => {
                for (name, value) in map {
                    let path = format!("$.sliders.{name}");
                    if parameter(name).is_none() {
                        err(
                            &mut errors,
                            &path,
                            format!("unknown parameter {name:?} (not in {PROPORTION_FORMAT})"),
                        );
                    }
                    match value.as_f64() {
                        Some(v) if (-1.0..=1.0).contains(&v) => {}
                        _ => err(
                            &mut errors,
                            &path,
                            "slider value must be a number in -1..=1".into(),
                        ),
                    }
                }
            }
            None => err(&mut errors, "$.sliders", "must be an object".into()),
        }
    }
    if let Some(measurements) = obj.get("measurements") {
        match measurements.as_array() {
            Some(rows) => {
                let defs = measure_defs_of_record();
                let mut seen: Vec<&str> = Vec::new();
                for (i, row) in rows.iter().enumerate() {
                    let base = format!("$.measurements[{i}]");
                    let Some(row_obj) = row.as_object() else {
                        err(
                            &mut errors,
                            &base,
                            "measurement constraint must be an object".into(),
                        );
                        continue;
                    };
                    for key in row_obj.keys() {
                        if !MEASUREMENT_KEYS.contains(&key.as_str()) {
                            err(&mut errors, &base, format!("unknown key {key:?}"));
                        }
                    }
                    match row_obj.get("measure").and_then(Value::as_str) {
                        Some(id) => {
                            if !defs.iter().any(|d| d.id == id) {
                                err(
                                    &mut errors,
                                    &format!("{base}.measure"),
                                    format!(
                                        "undefined measurement {id:?} (not in {PROPORTION_FORMAT})"
                                    ),
                                );
                            } else if seen.contains(&id) {
                                err(
                                    &mut errors,
                                    &format!("{base}.measure"),
                                    format!("duplicate constraint on measurement {id:?}"),
                                );
                            } else {
                                seen.push(id);
                            }
                        }
                        None => err(
                            &mut errors,
                            &format!("{base}.measure"),
                            "must be a measurement id string".into(),
                        ),
                    }
                    for field in ["target_mm", "tolerance_mm"] {
                        match row_obj.get(field).and_then(Value::as_f64) {
                            Some(v) if v > 0.0 => {}
                            _ => err(
                                &mut errors,
                                &format!("{base}.{field}"),
                                "must be a positive number (mm)".into(),
                            ),
                        }
                    }
                }
            }
            None => err(&mut errors, "$.measurements", "must be an array".into()),
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_carries_exactly_the_frozen_vocabulary() {
        assert_eq!(PARAMETERS.len(), 51);
        let mut names: Vec<&str> = PARAMETERS.iter().map(|p| p.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 51, "parameter names must be unique");
        for (name, _) in bab_spec::SIG_TABLE {
            assert!(parameter(name).is_some(), "missing parameter {name}");
        }
    }

    #[test]
    fn families_match_record_section8() {
        let count = |f: Family| PARAMETERS.iter().filter(|p| p.family == f).count();
        assert_eq!(count(Family::LengthScale), 5);
        assert_eq!(count(Family::Mass), 8);
        assert_eq!(count(Family::Regional), 38);
        for p in PARAMETERS {
            assert_eq!(p.class(), ParamClass::MediumNeutral);
            assert!(p.amplitude_mm != 0.0, "{} has a zero amplitude", p.name);
        }
    }

    #[test]
    fn mh_citations_resolve_in_the_vocabulary_of_record() {
        for p in PARAMETERS {
            if let Some(mh) = p.mh_measure {
                assert!(
                    MH_MEASURE_VOCABULARY.contains(&mh),
                    "{} cites {mh}, not a MakeHuman measure of record",
                    p.name
                );
            }
        }
        // The honest gaps stay gaps: these quantities are not
        // carried by any MakeHuman measure.
        assert_eq!(parameter("FBMHeight").unwrap().mh_measure, None);
        assert_eq!(parameter("PBMFeetArch").unwrap().mh_measure, None);
        assert_eq!(parameter("PBMForearmsSize").unwrap().mh_measure, None);
    }

    #[test]
    fn definition_json_is_the_artefact() {
        let doc = definition_json();
        assert_eq!(doc["format"], PROPORTION_FORMAT);
        assert_eq!(doc["census_pin"], bab_spec::CENSUS_PIN);
        assert_eq!(doc["parameters"].as_array().unwrap().len(), 51);
        assert_eq!(doc["measures"].as_array().unwrap().len(), 54);
        let waist = doc["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "PBMWaistWidth")
            .unwrap()
            .clone();
        assert_eq!(waist["signature"]["landmark"], "waist_width");
        assert_eq!(waist["mh_measure"], "measure-waist-circ");
        assert_eq!(waist["mblab_analogue"], "Waist_Size");
    }

    #[test]
    fn constraint_refuses_an_undefined_measurement_by_name() {
        let doc = json!({
            "format": CONSTRAINT_FORMAT,
            "measurements": [
                {"measure": "girth_elbow", "target_mm": 250.0, "tolerance_mm": 5.0}
            ]
        });
        let errors = validate_constraint(&doc).unwrap_err();
        assert!(
            errors.iter().any(|e| e.defect.contains("girth_elbow")),
            "the refusal must name the measurement: {errors:?}"
        );
    }

    #[test]
    fn constraint_refuses_an_unknown_slider_by_name() {
        let doc = json!({
            "format": CONSTRAINT_FORMAT,
            "sliders": {"PBMElbowSize": 0.5}
        });
        let errors = validate_constraint(&doc).unwrap_err();
        assert!(errors.iter().any(|e| e.defect.contains("PBMElbowSize")));
    }

    #[test]
    fn constraint_accepts_a_valid_document() {
        let doc = json!({
            "format": CONSTRAINT_FORMAT,
            "sliders": {"PBMWaistWidth": 0.5, "FBMHeight": -1.0},
            "measurements": [
                {"measure": "girth_waist", "target_mm": 640.0, "tolerance_mm": 10.0},
                {"measure": "height", "target_mm": 1620.0, "tolerance_mm": 2.0}
            ]
        });
        assert!(validate_constraint(&doc).is_ok());
    }

    #[test]
    fn constraint_refuses_duplicates_and_bad_numbers() {
        let doc = json!({
            "format": CONSTRAINT_FORMAT,
            "measurements": [
                {"measure": "girth_waist", "target_mm": 640.0, "tolerance_mm": 10.0},
                {"measure": "girth_waist", "target_mm": 650.0, "tolerance_mm": 10.0},
                {"measure": "girth_hip", "target_mm": -3.0, "tolerance_mm": 10.0},
                {"measure": "girth_neck", "target_mm": 320.0, "tolerance_mm": 0.0}
            ]
        });
        let errors = validate_constraint(&doc).unwrap_err();
        assert_eq!(errors.len(), 3, "{errors:?}");
    }
}
