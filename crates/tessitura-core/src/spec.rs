//! The foundry spec contract: validation, canon-pin verification, and
//! the `_scale_spec` rule (stage 1), all derived from the consumed
//! format as measured against the fleet specs of record.
//!
//! The consumed shape, from the spec census (DESIGN.md §1):
//! - 20 required top-level keys; the canon-gap prefill shape (22
//!   keys) builds under the reference builder. `z_scale` and
//!   `radial_scale` are optional: the builder defaults both to 1.0
//!   (the vivienne build of record ran exactly so, per her
//!   scale-derivation record).
//! - 14 optional keys (the full fleet shape carries 33; batch-1
//!   specs omit `freckles`; `ponytail_x` is consumed by the batch-1
//!   builder and carried by prefill specs).
//! - Any other top-level key is refused by name: extensions belong in
//!   the `extension` block.
//!
//! The scale rule was measured by diffing the reference builder's raw
//! and scaled specs across three specs with distinct (ZS, RS) pairs
//! (heir 1.0/0.97, sadie 0.9762/0.99, katya 1.0238/0.96): exactly
//! 125 fields scale by RS and 61 by ZS, identically classified in
//! every spec. The rule, per field:
//! - section rows `[z, rx, ry, off]` (torso/pelvis/leg): z by ZS,
//!   the rest by RS. Head rows `[z, rx, ry, off, ring_segments]`:
//!   z by ZS, rx/ry by RS, off and the segment count unscaled.
//! - joint positions (arm shoulder/elbow/wrist): x/y by RS, z by ZS.
//! - radii and radial extents (arm.radii, leg.hip_x, face.eye_x,
//!   face.eyeball_centre_y, face.eyeball_r, face.iris_r, face.pupil_r)
//!   by RS.
//! - z extents (head_cap_z, pelvis_cap_z, leg.shoe_below_z, bust.z,
//!   bust.sigma, face.brow_z, face.eye_z, face.mouth_z) by ZS.
//! - everything else (palette, hand, face2, toe_cap, bust.amp, height,
//!   the scale factors themselves) is unscaled.

use serde_json::Value;
use sha2::{Digest, Sha256};

/// One named defect in a spec. A refusal lists every defect found,
/// each with the path that carries it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecError {
    pub path: String,
    pub defect: String,
}

impl std::fmt::Display for SpecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path, self.defect)
    }
}

const REQUIRED_KEYS: &[&str] = &[
    "arm",
    "bust",
    "character",
    "face",
    "garment1",
    "garment2",
    "hand",
    "head_cap_z",
    "head_sections",
    "height",
    "leg",
    "morphs",
    "palette",
    "pelvis_cap_z",
    "pelvis_sections",
    "record",
    "torso_sections",
    "units",
    "weld_rings",
    "hair_style",
];

const OPTIONAL_KEYS: &[&str] = &[
    "bust_parametric",
    "canon_gap_fills",
    "epistemic_key",
    "extension",
    "face2",
    "freckles",
    "leg_mat",
    "leg_mat_bottom",
    "physics",
    "provenance",
    "ponytail_x",
    "radial_scale",
    "z_scale",
    "state_axes",
];

fn err(errors: &mut Vec<SpecError>, path: &str, defect: &str) {
    errors.push(SpecError {
        path: path.to_string(),
        defect: defect.to_string(),
    });
}

fn is_num(v: &Value) -> bool {
    v.is_number()
}

fn is_pos_int(v: &Value) -> bool {
    v.as_u64().map(|n| n > 0).unwrap_or(false)
}

fn check_num(errors: &mut Vec<SpecError>, obj: &Value, key: &str, path: &str) {
    match obj.get(key) {
        Some(v) if is_num(v) => {}
        Some(_) => err(errors, &format!("{path}.{key}"), "must be a number"),
        None => err(errors, &format!("{path}.{key}"), "missing"),
    }
}

fn check_str(errors: &mut Vec<SpecError>, obj: &Value, key: &str, path: &str) {
    match obj.get(key) {
        Some(v) if v.is_string() => {}
        Some(_) => err(errors, &format!("{path}.{key}"), "must be a string"),
        None => err(errors, &format!("{path}.{key}"), "missing"),
    }
}

fn check_vec_num(errors: &mut Vec<SpecError>, v: Option<&Value>, len: usize, path: &str) {
    match v {
        Some(Value::Array(items)) if items.len() == len && items.iter().all(is_num) => {}
        Some(Value::Array(items)) if items.len() != len => err(
            errors,
            path,
            &format!("must have exactly {len} numeric entries"),
        ),
        Some(Value::Array(_)) => err(errors, path, "entries must be numbers"),
        Some(_) => err(errors, path, "must be an array"),
        None => err(errors, path, "missing"),
    }
}

fn check_sections(errors: &mut Vec<SpecError>, v: Option<&Value>, width: usize, path: &str) {
    match v {
        Some(Value::Array(rows)) if rows.len() >= 2 => {
            for (i, row) in rows.iter().enumerate() {
                check_vec_num(errors, Some(row), width, &format!("{path}[{i}]"));
            }
        }
        Some(Value::Array(_)) => err(errors, path, "must have at least 2 rows"),
        Some(_) => err(errors, path, "must be an array of rows"),
        None => err(errors, path, "missing"),
    }
}

/// Validate a raw spec against the consumed format. Returns every
/// defect found; an empty result is a valid spec.
pub fn validate_spec(spec: &Value) -> Result<(), Vec<SpecError>> {
    let mut errors = Vec::new();
    let obj = match spec.as_object() {
        Some(o) => o,
        None => {
            return Err(vec![SpecError {
                path: "$".to_string(),
                defect: "spec must be a JSON object".to_string(),
            }])
        }
    };
    for key in obj.keys() {
        if !REQUIRED_KEYS.contains(&key.as_str()) && !OPTIONAL_KEYS.contains(&key.as_str()) {
            err(
                &mut errors,
                &format!("$.{key}"),
                "unknown top-level key (extensions belong in the `extension` block)",
            );
        }
    }
    for key in REQUIRED_KEYS {
        if !obj.contains_key(*key) {
            err(&mut errors, &format!("$.{key}"), "required key missing");
        }
    }
    // Scalars.
    check_str(&mut errors, spec, "character", "$");
    check_str(&mut errors, spec, "units", "$");
    check_str(&mut errors, spec, "record", "$");
    check_str(&mut errors, spec, "hair_style", "$");
    check_num(&mut errors, spec, "height", "$");
    check_num(&mut errors, spec, "head_cap_z", "$");
    check_num(&mut errors, spec, "pelvis_cap_z", "$");
    for key in ["z_scale", "radial_scale"] {
        match spec.get(key) {
            Some(v) if is_num(v) && v.as_f64().map(|x| x > 0.0).unwrap_or(false) => {}
            Some(v) if is_num(v) => err(&mut errors, &format!("$.{key}"), "must be positive"),
            Some(_) => err(&mut errors, &format!("$.{key}"), "must be a number"),
            None => {}
        }
    }
    // Section tables.
    check_sections(
        &mut errors,
        spec.get("torso_sections"),
        4,
        "$.torso_sections",
    );
    check_sections(
        &mut errors,
        spec.get("pelvis_sections"),
        4,
        "$.pelvis_sections",
    );
    check_sections(&mut errors, spec.get("head_sections"), 5, "$.head_sections");
    // Arm.
    if let Some(arm) = spec.get("arm") {
        for joint in ["shoulder", "elbow", "wrist"] {
            check_vec_num(&mut errors, arm.get(joint), 3, &format!("$.arm.{joint}"));
        }
        match arm.get("radii") {
            Some(Value::Array(r)) if r.len() >= 2 && r.iter().all(is_num) => {}
            Some(_) => err(
                &mut errors,
                "$.arm.radii",
                "must be an array of at least 2 numbers",
            ),
            None => err(&mut errors, "$.arm.radii", "missing"),
        }
        match arm.get("ring_segments") {
            Some(v) if is_pos_int(v) => {}
            Some(_) => err(
                &mut errors,
                "$.arm.ring_segments",
                "must be a positive integer",
            ),
            None => err(&mut errors, "$.arm.ring_segments", "missing"),
        }
    }
    // Leg.
    if let Some(leg) = spec.get("leg") {
        check_num(&mut errors, leg, "hip_x", "$.leg");
        check_num(&mut errors, leg, "shoe_below_z", "$.leg");
        check_sections(&mut errors, leg.get("sections"), 4, "$.leg.sections");
        check_vec_num(&mut errors, leg.get("toe_cap"), 2, "$.leg.toe_cap");
        match leg.get("ring_segments") {
            Some(v) if is_pos_int(v) => {}
            Some(_) => err(
                &mut errors,
                "$.leg.ring_segments",
                "must be a positive integer",
            ),
            None => err(&mut errors, "$.leg.ring_segments", "missing"),
        }
    }
    // Hand.
    if let Some(hand) = spec.get("hand") {
        for key in ["palm_half_width", "palm_half_thick", "palm_length", "flare"] {
            check_num(&mut errors, hand, key, "$.hand");
        }
        check_vec_num(
            &mut errors,
            hand.get("joint_curl_deg"),
            2,
            "$.hand.joint_curl_deg",
        );
        for key in ["finger_ring_segments", "wrist_ring_segments"] {
            match hand.get(key) {
                Some(v) if is_pos_int(v) => {}
                Some(_) => err(
                    &mut errors,
                    &format!("$.hand.{key}"),
                    "must be a positive integer",
                ),
                None => err(&mut errors, &format!("$.hand.{key}"), "missing"),
            }
        }
        match hand.get("fingers") {
            Some(fingers) => {
                for finger in ["thumb", "index", "middle", "ring", "pinky"] {
                    match fingers.get(finger) {
                        Some(f) => {
                            check_vec_num(
                                &mut errors,
                                f.get("base"),
                                3,
                                &format!("$.hand.fingers.{finger}.base"),
                            );
                            check_vec_num(
                                &mut errors,
                                f.get("dir"),
                                3,
                                &format!("$.hand.fingers.{finger}.dir"),
                            );
                            check_vec_num(
                                &mut errors,
                                f.get("lengths"),
                                3,
                                &format!("$.hand.fingers.{finger}.lengths"),
                            );
                            check_num(
                                &mut errors,
                                f,
                                "radius",
                                &format!("$.hand.fingers.{finger}"),
                            );
                        }
                        None => err(&mut errors, &format!("$.hand.fingers.{finger}"), "missing"),
                    }
                }
            }
            None => err(&mut errors, "$.hand.fingers", "missing"),
        }
    }
    // Face + bust.
    if let Some(face) = spec.get("face") {
        for key in [
            "brow_z",
            "eye_x",
            "eye_z",
            "eyeball_centre_y",
            "eyeball_r",
            "iris_r",
            "mouth_z",
            "pupil_r",
        ] {
            check_num(&mut errors, face, key, "$.face");
        }
    }
    if let Some(bust) = spec.get("bust") {
        for key in ["amp", "sigma", "z"] {
            check_num(&mut errors, bust, key, "$.bust");
        }
    }
    // Morphs: a non-empty list of names.
    match spec.get("morphs") {
        Some(Value::Array(names)) if !names.is_empty() && names.iter().all(|n| n.is_string()) => {}
        Some(Value::Array(_)) => err(
            &mut errors,
            "$.morphs",
            "must be a non-empty array of names",
        ),
        Some(_) => err(&mut errors, "$.morphs", "must be an array of names"),
        None => {}
    }
    // Palette: name -> [r, g, b, a].
    match spec.get("palette") {
        Some(Value::Object(pal)) if !pal.is_empty() => {
            for (name, rgba) in pal {
                check_vec_num(&mut errors, Some(rgba), 4, &format!("$.palette.{name}"));
            }
        }
        Some(_) => err(
            &mut errors,
            "$.palette",
            "must be a non-empty object of RGBA entries",
        ),
        None => {}
    }
    // Garments.
    for key in ["garment1", "garment2"] {
        if let Some(g) = spec.get(key) {
            check_str(&mut errors, g, "bodice", &format!("$.{key}"));
            check_str(&mut errors, g, "sleeves", &format!("$.{key}"));
            check_num(&mut errors, g, "top", &format!("$.{key}"));
            match g.get("skirt") {
                Some(v) if v.is_string() || v.is_null() => {}
                Some(_) => err(
                    &mut errors,
                    &format!("$.{key}.skirt"),
                    "must be a string or null",
                ),
                None => err(&mut errors, &format!("$.{key}.skirt"), "missing"),
            }
            match g.get("jewellery") {
                Some(v) if v.is_boolean() => {}
                Some(_) => err(
                    &mut errors,
                    &format!("$.{key}.jewellery"),
                    "must be a boolean",
                ),
                None => err(&mut errors, &format!("$.{key}.jewellery"), "missing"),
            }
        }
    }
    // Weld rings.
    if let Some(w) = spec.get("weld_rings") {
        for key in ["neck", "wrist"] {
            match w.get(key) {
                Some(v) if is_pos_int(v) => {}
                Some(_) => err(
                    &mut errors,
                    &format!("$.weld_rings.{key}"),
                    "must be a positive integer",
                ),
                None => err(&mut errors, &format!("$.weld_rings.{key}"), "missing"),
            }
        }
    }
    // Optional blocks, checked when present.
    if let Some(f2) = spec.get("face2") {
        for key in [
            "blink_retract",
            "bridge_depth",
            "bridge_sig",
            "cheek_carve",
            "chin_point",
            "lash_d_wid",
            "lash_droop",
            "lash_u_wid",
            "lash_vscale",
            "lid_zone_z_up",
            "jaw_taper",
        ] {
            check_num(&mut errors, f2, key, "$.face2");
        }
        for key in ["eyeball_lat", "eyeball_lon"] {
            match f2.get(key) {
                Some(v) if is_pos_int(v) => {}
                Some(_) => err(
                    &mut errors,
                    &format!("$.face2.{key}"),
                    "must be a positive integer",
                ),
                None => err(&mut errors, &format!("$.face2.{key}"), "missing"),
            }
        }
        match f2.get("iris_dome") {
            Some(v) if v.is_boolean() => {}
            Some(_) => err(&mut errors, "$.face2.iris_dome", "must be a boolean"),
            None => err(&mut errors, "$.face2.iris_dome", "missing"),
        }
    }
    if let Some(v) = spec.get("freckles") {
        if !v.is_boolean() {
            err(&mut errors, "$.freckles", "must be a boolean");
        }
    }
    if let Some(v) = spec.get("leg_mat") {
        if !v.is_string() {
            err(&mut errors, "$.leg_mat", "must be a string");
        }
    }
    if let Some(v) = spec.get("leg_mat_bottom") {
        if !is_num(v) {
            err(&mut errors, "$.leg_mat_bottom", "must be a number");
        }
    }
    if let Some(v) = spec.get("ponytail_x") {
        if !is_num(v) {
            err(&mut errors, "$.ponytail_x", "must be a number");
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// The canon pin of a spec: sha256 of its exact bytes.
pub fn spec_pin(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Verify a caller-supplied pin against spec bytes, before any build
/// work (the B10 contract). The refusal names both pins.
pub fn verify_pin(bytes: &[u8], pin: &str) -> Result<(), String> {
    let actual = spec_pin(bytes);
    if actual == pin {
        Ok(())
    } else {
        Err(format!(
            "canon pin mismatch: supplied {pin}, actual {actual}; build refused before any work"
        ))
    }
}

fn scale_row(row: &mut [Value], factors: &[f64]) {
    for (cell, f) in row.iter_mut().zip(factors.iter()) {
        if let Some(n) = cell.as_f64() {
            *cell = Value::from(n * f);
        }
    }
}

fn scale_at(obj: &mut Value, key: &str, factor: f64) {
    if let Some(v) = obj.get_mut(key) {
        if let Some(n) = v.as_f64() {
            *v = Value::from(n * factor);
        }
    }
}

fn scale_vec3(obj: &mut Value, key: &str, fx: f64, fy: f64, fz: f64) {
    if let Some(Value::Array(items)) = obj.get_mut(key) {
        let factors = [fx, fy, fz];
        for (cell, f) in items.iter_mut().zip(factors.iter()) {
            if let Some(n) = cell.as_f64() {
                *cell = Value::from(n * f);
            }
        }
    }
}

/// Stage 1, first half: apply the spec's own `z_scale` / `radial_scale`
/// to a working copy, per the measured rule in this module's docs.
/// The input is not modified.
pub fn scale_spec(raw: &Value) -> Result<Value, Vec<SpecError>> {
    validate_spec(raw)?;
    let zs = raw["z_scale"].as_f64().unwrap_or(1.0);
    let rs = raw["radial_scale"].as_f64().unwrap_or(1.0);
    let mut spec = raw.clone();
    // Section tables.
    for key in ["torso_sections", "pelvis_sections"] {
        if let Some(Value::Array(rows)) = spec.get_mut(key) {
            for row in rows.iter_mut() {
                if let Value::Array(cells) = row {
                    scale_row(cells, &[zs, rs, rs, rs]);
                }
            }
        }
    }
    if let Some(Value::Array(rows)) = spec.get_mut("head_sections") {
        for row in rows.iter_mut() {
            if let Value::Array(cells) = row {
                scale_row(cells, &[zs, rs, rs, 1.0, 1.0]);
            }
        }
    }
    if let Some(leg) = spec.get_mut("leg") {
        if let Some(Value::Array(rows)) = leg.get_mut("sections") {
            for row in rows.iter_mut() {
                if let Value::Array(cells) = row {
                    scale_row(cells, &[zs, rs, rs, rs]);
                }
            }
        }
        scale_at(leg, "hip_x", rs);
        scale_at(leg, "shoe_below_z", zs);
    }
    if let Some(arm) = spec.get_mut("arm") {
        for joint in ["shoulder", "elbow", "wrist"] {
            scale_vec3(arm, joint, rs, rs, zs);
        }
        if let Some(Value::Array(radii)) = arm.get_mut("radii") {
            for r in radii.iter_mut() {
                if let Some(n) = r.as_f64() {
                    *r = Value::from(n * rs);
                }
            }
        }
    }
    if let Some(bust) = spec.get_mut("bust") {
        scale_at(bust, "z", zs);
        scale_at(bust, "sigma", zs);
    }
    if let Some(face) = spec.get_mut("face") {
        for key in ["brow_z", "eye_z", "mouth_z"] {
            scale_at(face, key, zs);
        }
        for key in [
            "eye_x",
            "eyeball_centre_y",
            "eyeball_r",
            "iris_r",
            "pupil_r",
        ] {
            scale_at(face, key, rs);
        }
    }
    scale_at(&mut spec, "head_cap_z", zs);
    scale_at(&mut spec, "pelvis_cap_z", zs);
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) fn mini_spec() -> Value {
        json!({
            "character": "Mini",
            "units": "metres",
            "record": "synthetic fixture",
            "height": 1.6,
            "z_scale": 1.02,
            "radial_scale": 0.98,
            "head_cap_z": 1.55,
            "pelvis_cap_z": 0.92,
            "hair_style": "bob",
            "torso_sections": [[1.40, 0.10, 0.08, 0.0], [1.0, 0.14, 0.09, 0.01]],
            "pelvis_sections": [[0.95, 0.15, 0.10, 0.0], [0.90, 0.16, 0.11, 0.0]],
            "head_sections": [[1.45, 0.05, 0.046, 0.0, 24], [1.52, 0.07, 0.065, 0.0, 32]],
            "arm": {"shoulder": [0.18, 0.0, 1.42], "elbow": [0.42, 0.0, 1.40], "wrist": [0.62, 0.0, 1.38], "radii": [0.05, 0.04], "ring_segments": 12},
            "leg": {"hip_x": 0.09, "ring_segments": 16, "sections": [[0.9, 0.08, 0.09, 0.0], [0.5, 0.06, 0.06, 0.0]], "shoe_below_z": 0.02, "toe_cap": [0.02, -0.1]},
            "hand": {"palm_half_width": 0.04, "palm_half_thick": 0.012, "palm_length": 0.09, "flare": 0.1,
                     "joint_curl_deg": [10.0, 20.0], "finger_ring_segments": 8, "wrist_ring_segments": 12,
                     "fingers": {
                        "thumb": {"base": [0.03, -0.01, -0.05], "dir": [0.5, -0.4, -0.6], "lengths": [0.03, 0.025, 0.02], "radius": 0.009},
                        "index": {"base": [0.03, -0.01, -0.09], "dir": [0.1, -0.1, -1.0], "lengths": [0.04, 0.025, 0.02], "radius": 0.008},
                        "middle": {"base": [0.01, -0.01, -0.095], "dir": [0.0, -0.1, -1.0], "lengths": [0.045, 0.028, 0.02], "radius": 0.008},
                        "ring": {"base": [-0.01, -0.01, -0.09], "dir": [-0.1, -0.1, -1.0], "lengths": [0.04, 0.025, 0.02], "radius": 0.008},
                        "pinky": {"base": [-0.03, -0.01, -0.08], "dir": [-0.2, -0.1, -1.0], "lengths": [0.03, 0.02, 0.015], "radius": 0.007}}},
            "face": {"brow_z": 1.52, "eye_x": 0.032, "eye_z": 1.50, "eyeball_centre_y": -0.085, "eyeball_r": 0.012, "iris_r": 0.006, "mouth_z": 1.44, "pupil_r": 0.003},
            "bust": {"amp": 0.03, "sigma": 0.05, "z": 1.25},
            "morphs": ["Fac_Eye_Close"],
            "palette": {"Skin": [0.9, 0.7, 0.6, 1.0]},
            "garment1": {"bodice": "dress", "top": 1.3, "sleeves": "none", "skirt": "long", "jewellery": false},
            "garment2": {"bodice": "dress", "top": 1.3, "sleeves": "none", "skirt": null, "jewellery": true},
            "weld_rings": {"neck": 24, "wrist": 12}
        })
    }

    #[test]
    fn mini_spec_validates() {
        assert!(validate_spec(&mini_spec()).is_ok());
    }

    #[test]
    fn missing_required_key_refused_by_name() {
        let mut s = mini_spec();
        s.as_object_mut().unwrap().remove("torso_sections");
        let errs = validate_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.torso_sections"),
            "{errs:?}"
        );
    }

    #[test]
    fn unknown_key_refused_by_name() {
        let mut s = mini_spec();
        s.as_object_mut()
            .unwrap()
            .insert("surprise".into(), json!(1));
        let errs = validate_spec(&s).unwrap_err();
        assert!(errs.iter().any(|e| e.path == "$.surprise"), "{errs:?}");
    }

    #[test]
    fn wrong_row_width_refused_by_name() {
        let mut s = mini_spec();
        s["head_sections"][0] = json!([1.45, 0.05, 0.046, 0.0]);
        let errs = validate_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.head_sections[0]"),
            "{errs:?}"
        );
    }

    #[test]
    fn pin_roundtrip_and_mismatch_names_both() {
        let bytes = b"{\"character\":\"Mini\"}";
        let pin = spec_pin(bytes);
        assert!(verify_pin(bytes, &pin).is_ok());
        let bad = verify_pin(bytes, &"0".repeat(64)).unwrap_err();
        assert!(bad.contains(&pin) && bad.contains("supplied"), "{bad}");
    }

    #[test]
    fn scale_rule_matches_measured_classification() {
        let raw = mini_spec();
        let scaled = scale_spec(&raw).unwrap();
        // z by ZS, radii by RS in section rows.
        assert_eq!(scaled["torso_sections"][0][0].as_f64(), Some(1.40 * 1.02));
        assert_eq!(scaled["torso_sections"][0][1].as_f64(), Some(0.10 * 0.98));
        assert_eq!(scaled["torso_sections"][0][3].as_f64(), Some(0.0));
        assert_eq!(scaled["torso_sections"][1][3].as_f64(), Some(0.01 * 0.98));
        // Head row: segment count and off unscaled.
        assert_eq!(scaled["head_sections"][0][4].as_f64(), Some(24.0));
        // Joint position: x/y by RS, z by ZS.
        assert_eq!(scaled["arm"]["shoulder"][0].as_f64(), Some(0.18 * 0.98));
        assert_eq!(scaled["arm"]["shoulder"][2].as_f64(), Some(1.42 * 1.02));
        // bust.amp and toe_cap unscaled; bust.z scaled.
        assert_eq!(scaled["bust"]["amp"].as_f64(), Some(0.03));
        assert_eq!(scaled["bust"]["z"].as_f64(), Some(1.25 * 1.02));
        assert_eq!(scaled["leg"]["toe_cap"][1].as_f64(), Some(-0.1));
        // Raw is untouched.
        assert_eq!(raw["torso_sections"][0][0].as_f64(), Some(1.40));
    }
    #[test]
    fn absent_scales_validate_and_default_to_one() {
        // The vivienne build of record: no scale keys, builder
        // defaults 1.0/1.0.
        let mut s = mini_spec();
        let obj = s.as_object_mut().unwrap();
        obj.remove("z_scale");
        obj.remove("radial_scale");
        assert!(validate_spec(&s).is_ok());
        let scaled = scale_spec(&s).unwrap();
        assert_eq!(scaled["torso_sections"][0][0].as_f64(), Some(1.40));
        assert_eq!(scaled["torso_sections"][0][1].as_f64(), Some(0.10));
    }

    #[test]
    fn ponytail_x_accepted_as_number_refused_as_string() {
        let mut s = mini_spec();
        s.as_object_mut()
            .unwrap()
            .insert("ponytail_x".into(), json!(0.048));
        assert!(validate_spec(&s).is_ok());
        s.as_object_mut()
            .unwrap()
            .insert("ponytail_x".into(), json!("high"));
        let errs = validate_spec(&s).unwrap_err();
        assert!(errs.iter().any(|e| e.path == "$.ponytail_x"), "{errs:?}");
    }
}
