//! `bab-head-spec/1`: the head identity-authoring dialect of
//! the Build-A-Bod absorption (phase A3), and the adapter that
//! drives the factory dialect's head construction from it.
//!
//! The division of labour, stated once: a `bab-spec/1`
//! document parameterises the BaB body; a `bab-head-spec/1`
//! document parameterises the head that seats on it. The head
//! is CONSTRUCTED by the factory builder (`geometry::build_head`
//! over a scaled foundry fragment) — the adapter translates,
//! it does not re-implement. What the adapter owns is the seat
//! law (how the template head is transformed onto the BaB
//! neck ring), the identity surface (which parameters an
//! author may move, with fail-closed validation in the BaB
//! idiom), and the honesty about what is NOT a parameter:
//!
//! - The head's z-profile is construction, not identity. The
//!   loft's displacement field recovers template space as
//!   `z / zs` with no translation term, and its chin/nose
//!   centres are internal template constants; only the seat's
//!   pure z-dilation recovers them exactly. Head length
//!   therefore cannot be authored in this dialect — a spec
//!   field for it would be a lie about the construction.
//! - Ring counts and the 18-row profile shape are
//!   construction (the loft's zone windows and the returned
//!   neck ring are template-shaped). The profile itself is
//!   the shared factory template of record, transcribed
//!   below from oracle O1's spec (heir_spec.json, sha256
//!   6ff25c95127f18a6d85cc27868ac75396186739481d21202a25a4a9bda6b6b3b).
//! - The mouth-shift channel of the face panel has no estate
//!   name (Y-1 gap G-PANEL-1; the Owner's naming ruling is
//!   still owed). This dialect carries no field for it and
//!   names nothing.
//!
//! The seat law (absorption record §A3.0, pre-registered):
//! z dilated about 0 by ZS = 1.600/1.452; radii dilated
//! per-axis by RSX = (0.060 − 0.002)/0.050 (x) and RSY =
//! (0.063 − 0.001)/0.046 (y), so template row 0 lands one
//! factory seat-step inside the BaB neck ring (z 1.600,
//! radii 0.058/0.062 against the ring's 0.060/0.063,
//! centre y −0.003; §A3.0 correction 4 records why the
//! step is required); `off` authored to the BaB neck
//! axis on every row. The
//! fragment's `radial_scale` is RSX · head_width: the field's
//! x-recovery is exact and its y-recovery runs stretched by
//! RSY/RSX — a declared adapter property, measured by the
//! seat gates, not hidden.

use crate::spec::SpecError;
use serde_json::{json, Value};

/// The dialect string a head spec document must carry.
pub const HEAD_SPEC_FORMAT: &str = "bab-head-spec/1";

// ---- The seat (fixed by the BaB construction) ----

/// The BaB neck ring's z (SINGLES row 15 of the frozen
/// tables, densified): the seat plane.
pub const SEAT_Z: f64 = 1.600;
/// The BaB neck ring's semi-axis in x.
pub const SEAT_RX: f64 = 0.060;
/// The BaB neck ring's semi-axis in y.
pub const SEAT_RY: f64 = 0.063;
/// The BaB neck ring's centre y (its axis offset).
pub const SEAT_OFF: f64 = -0.003;

// ---- The template head profile (transcribed, see header) ----

/// Template row 0's z: the factory head base.
pub const TEMPLATE_BASE_Z: f64 = 1.452;
/// Template row 0's x radius.
pub const TEMPLATE_BASE_RX: f64 = 0.050;
/// Template row 0's y radius.
pub const TEMPLATE_BASE_RY: f64 = 0.046;

/// The 18 template head sections `[z, rx, ry, off,
/// ring_segments]`, in template frame. Rows 1+ carry 32
/// ring segments; row 0 carries 24 (the neck ring
/// `build_head` returns).
pub const TEMPLATE_HEAD_SECTIONS: [[f64; 5]; 18] = [
    [1.452, 0.0500, 0.0460, 0.0, 24.0],
    [1.460, 0.0515, 0.0465, 0.0, 32.0],
    [1.470, 0.0440, 0.0415, 0.0, 32.0],
    [1.480, 0.0475, 0.0445, 0.0, 32.0],
    [1.492, 0.0510, 0.0485, 0.0, 32.0],
    [1.505, 0.0565, 0.0525, 0.0, 32.0],
    [1.520, 0.0615, 0.0555, 0.0, 32.0],
    [1.535, 0.0655, 0.0580, 0.0, 32.0],
    [1.552, 0.0685, 0.0595, 0.0, 32.0],
    [1.568, 0.0690, 0.0595, 0.0, 32.0],
    [1.578, 0.0685, 0.0590, 0.0, 32.0],
    [1.590, 0.0680, 0.0580, 0.0, 32.0],
    [1.604, 0.0668, 0.0565, 0.0, 32.0],
    [1.618, 0.0655, 0.0545, 0.0, 32.0],
    [1.634, 0.0620, 0.0515, 0.0, 32.0],
    [1.650, 0.0560, 0.0470, 0.0, 32.0],
    [1.664, 0.0470, 0.0395, 0.0, 32.0],
    [1.676, 0.0300, 0.0270, 0.0, 32.0],
];

/// The seat's z dilation: template z → seat-frame z.
pub fn seat_zs() -> f64 {
    SEAT_Z / TEMPLATE_BASE_Z
}

/// The seat step in x: the factory's own seat shape —
/// its head base sits 2 mm inside its torso ring
/// (0.052 → 0.050). The BaB seat takes the same step
/// (absorption record §A3.0 correction 4: seating the
/// head base at exactly the neck ring's semi-axes makes
/// the two rings touch at the axis points and the
/// bridge emits degenerate triangles there).
pub const HEAD_SEAT_STEP_X: f64 = 0.002;
/// The seat step in y (the factory's: 0.047 → 0.046).
pub const HEAD_SEAT_STEP_Y: f64 = 0.001;

/// The seat's x radial dilation at neutral head width:
/// the template base radius lands one step inside the
/// neck ring.
pub fn seat_rsx() -> f64 {
    (SEAT_RX - HEAD_SEAT_STEP_X) / TEMPLATE_BASE_RX
}

/// The seat's y radial dilation at neutral head depth.
pub fn seat_rsy() -> f64 {
    (SEAT_RY - HEAD_SEAT_STEP_Y) / TEMPLATE_BASE_RY
}

/// The seated head base's x radius at neutral width
/// (0.058: the neck ring's 0.060 minus the seat step).
pub fn head_base_rx() -> f64 {
    seat_rsx() * TEMPLATE_BASE_RX
}

/// The seated head base's y radius at neutral depth
/// (0.062).
pub fn head_base_ry() -> f64 {
    seat_rsy() * TEMPLATE_BASE_RY
}

/// The seated head's cap z: the loft's cap centre sits at
/// the last section's z + 0.010 in the scaled frame.
pub fn head_top_z() -> f64 {
    TEMPLATE_HEAD_SECTIONS[17][0] * seat_zs() + 0.010
}

/// The merged weight blend's upper edge: template row 5's
/// z dilated — where the factory per-ring table reaches
/// Head weight 1.0.
pub fn blend_z_hi() -> f64 {
    TEMPLATE_HEAD_SECTIONS[5][0] * seat_zs()
}

/// The merged weight blend's lower edge: the BaB z-chain's
/// head ramp start (t4 = s01((z − 1.545)/0.06)), where the
/// body's native head weight is exactly 0.
pub const BLEND_Z_LO: f64 = 1.545;

// ---- The identity surface ----

/// One head identity: the authorable parameters of
/// `bab-head-spec/1`, in seat-frame metres. Every value the
/// neutral constructor returns is the template's own value
/// carried through the seat law.
#[derive(Debug, Clone, PartialEq)]
pub struct HeadSpec {
    /// Profile x-radius multiplier (1.0 = template).
    pub head_width: f64,
    /// Profile y-radius multiplier (1.0 = template).
    pub head_depth: f64,
    /// Eye centre |x| (the factory face block's `eye_x`).
    pub eye_spacing: f64,
    /// Eye centre z.
    pub eye_z: f64,
    /// Mouth centre z.
    pub mouth_z: f64,
    /// Brow line z.
    pub brow_z: f64,
    /// Eyeball centre y.
    pub eyeball_centre_y: f64,
    /// Eyeball radius.
    pub eyeball_r: f64,
    /// Iris radius.
    pub iris_r: f64,
    /// Pupil radius.
    pub pupil_r: f64,
    /// The construction's freckle toggle, carried through.
    pub freckles: bool,
}

impl HeadSpec {
    /// The neutral identity: the template of record under
    /// the seat law, no authorial deviation. Synthetic by
    /// construction — no character's values are read.
    pub fn neutral() -> HeadSpec {
        let zs = seat_zs();
        let rsx = seat_rsx();
        HeadSpec {
            head_width: 1.0,
            head_depth: 1.0,
            eye_spacing: 0.0325 * rsx,
            eye_z: 1.578 * zs,
            mouth_z: 1.514 * zs,
            brow_z: 1.604 * zs,
            eyeball_centre_y: -0.0414 * rsx,
            eyeball_r: 0.0128 * rsx,
            iris_r: 0.0076 * rsx,
            pupil_r: 0.0038 * rsx,
            freckles: false,
        }
    }

    /// The fragment's radial scale: RSX · head_width (the
    /// value the builders divide by when recovering template
    /// space, and the eye rows' tail-offset scale).
    pub fn radial_scale(&self) -> f64 {
        seat_rsx() * self.head_width
    }

    /// Translate to the scaled foundry fragment the factory
    /// builders consume: the same document `scale_spec`
    /// would produce from a raw spec carrying the template
    /// profile, under the seat law in place of the spec's
    /// own scales. Only the blocks `build_head` /
    /// `build_head_loft` read are carried (head_sections,
    /// face, z_scale, radial_scale, freckles); the fragment
    /// is an internal construction value, never a user
    /// document — the user document is the head spec, and
    /// its validator is the fail-closed surface.
    pub fn fragment(&self) -> Value {
        let zs = seat_zs();
        let rows: Vec<Value> = TEMPLATE_HEAD_SECTIONS
            .iter()
            .map(|r| {
                json!([
                    r[0] * zs,
                    r[1] * seat_rsx() * self.head_width,
                    r[2] * seat_rsy() * self.head_depth,
                    SEAT_OFF,
                    r[4]
                ])
            })
            .collect();
        json!({
            "head_sections": rows,
            "face": {
                "eye_x": self.eye_spacing,
                "eye_z": self.eye_z,
                "mouth_z": self.mouth_z,
                "brow_z": self.brow_z,
                "eyeball_centre_y": self.eyeball_centre_y,
                "eyeball_r": self.eyeball_r,
                "iris_r": self.iris_r,
                "pupil_r": self.pupil_r
            },
            "z_scale": zs,
            "radial_scale": self.radial_scale(),
            "freckles": self.freckles
        })
    }
}

/// The head spec's authorable numeric fields, in document
/// order: (json key, neutral value). The validator and the
/// neutral document are both driven from this table so the
/// two cannot drift.
fn numeric_fields(neutral: &HeadSpec) -> [(&'static str, f64); 10] {
    [
        ("head_width", neutral.head_width),
        ("head_depth", neutral.head_depth),
        ("eye_spacing", neutral.eye_spacing),
        ("eye_z", neutral.eye_z),
        ("mouth_z", neutral.mouth_z),
        ("brow_z", neutral.brow_z),
        ("eyeball_centre_y", neutral.eyeball_centre_y),
        ("eyeball_r", neutral.eyeball_r),
        ("iris_r", neutral.iris_r),
        ("pupil_r", neutral.pupil_r),
    ]
}

fn set_field(spec: &mut HeadSpec, key: &str, value: f64) {
    match key {
        "head_width" => spec.head_width = value,
        "head_depth" => spec.head_depth = value,
        "eye_spacing" => spec.eye_spacing = value,
        "eye_z" => spec.eye_z = value,
        "mouth_z" => spec.mouth_z = value,
        "brow_z" => spec.brow_z = value,
        "eyeball_centre_y" => spec.eyeball_centre_y = value,
        "eyeball_r" => spec.eyeball_r = value,
        "iris_r" => spec.iris_r = value,
        "pupil_r" => spec.pupil_r = value,
        _ => unreachable!("numeric_fields is the only caller"),
    }
}

/// Parse and validate a `bab-head-spec/1` document,
/// fail-closed in the BaB idiom (the A0 dialect freeze's
/// rules, carried): the format string must match, unknown
/// keys are refused by name (extensions belong in the
/// `extension` block), every parameter is optional with
/// the neutral value as its default, and the cross-field
/// rules below are checked on the resolved values. A
/// refusal lists every defect found.
///
/// Declared bands (seat frame): profile multipliers in
/// [0.85, 1.18]; eye_spacing in [0.028, 0.048];
/// eyeball_centre_y in [−0.075, −0.035]; eyeball_r in
/// [0.010, 0.020]. Ordering rules: the seat plane < mouth
/// < eye < brow < the cap, each pair separated (mouth at
/// least 20 mm above the seat plane, brow at least 5 mm
/// above the eyes, the cap at least 10 mm above the
/// brow); radii strictly pupil < iris < eyeball <
/// eye_spacing.
pub fn parse_head_spec(doc: &Value) -> Result<HeadSpec, Vec<SpecError>> {
    let mut errors: Vec<SpecError> = Vec::new();
    let err = |errors: &mut Vec<SpecError>, path: &str, defect: &str| {
        errors.push(SpecError {
            path: path.to_string(),
            defect: defect.to_string(),
        });
    };
    let obj = match doc.as_object() {
        Some(o) => o,
        None => {
            return Err(vec![SpecError {
                path: "$".to_string(),
                defect: "head spec must be a JSON object".to_string(),
            }])
        }
    };
    match obj.get("format") {
        Some(Value::String(s)) if s == HEAD_SPEC_FORMAT => {}
        Some(Value::String(s)) => err(
            &mut errors,
            "$.format",
            &format!("format must be {HEAD_SPEC_FORMAT}, got {s}"),
        ),
        Some(_) => err(&mut errors, "$.format", "must be a string"),
        None => err(&mut errors, "$.format", "required key missing"),
    }
    let neutral = HeadSpec::neutral();
    let known: Vec<&str> = numeric_fields(&neutral)
        .iter()
        .map(|(k, _)| *k)
        .chain(["format", "freckles", "extension"])
        .collect();
    for key in obj.keys() {
        if !known.contains(&key.as_str()) {
            err(
                &mut errors,
                &format!("$.{key}"),
                "unknown key (extensions belong in the `extension` block)",
            );
        }
    }
    let mut spec = neutral.clone();
    for (key, _) in numeric_fields(&neutral) {
        match obj.get(key) {
            Some(Value::Number(n)) => match n.as_f64() {
                Some(v) if v.is_finite() => set_field(&mut spec, key, v),
                _ => err(&mut errors, &format!("$.{key}"), "must be a finite number"),
            },
            Some(_) => err(&mut errors, &format!("$.{key}"), "must be a number"),
            None => {}
        }
    }
    match obj.get("freckles") {
        Some(Value::Bool(b)) => spec.freckles = *b,
        Some(_) => err(&mut errors, "$.freckles", "must be a boolean"),
        None => {}
    }
    // Declared bands.
    let band = |errors: &mut Vec<SpecError>, key: &str, v: f64, lo: f64, hi: f64| {
        if !(lo..=hi).contains(&v) {
            err(
                errors,
                &format!("$.{key}"),
                &format!("must be within [{lo}, {hi}] (seat frame), got {v}"),
            );
        }
    };
    band(&mut errors, "head_width", spec.head_width, 0.85, 1.18);
    band(&mut errors, "head_depth", spec.head_depth, 0.85, 1.18);
    band(&mut errors, "eye_spacing", spec.eye_spacing, 0.028, 0.048);
    band(
        &mut errors,
        "eyeball_centre_y",
        spec.eyeball_centre_y,
        -0.075,
        -0.035,
    );
    band(&mut errors, "eyeball_r", spec.eyeball_r, 0.010, 0.020);
    // Ordering rules on the resolved values.
    let top = head_top_z();
    if !(spec.mouth_z > SEAT_Z + 0.020 && spec.mouth_z < spec.eye_z - 0.020) {
        err(
            &mut errors,
            "$.mouth_z",
            "must sit above the seat plane (+20 mm) and below eye_z (−20 mm)",
        );
    }
    if !(spec.eye_z > SEAT_Z + 0.050 && spec.eye_z < top - 0.020) {
        err(
            &mut errors,
            "$.eye_z",
            "must sit above the seat plane (+50 mm) and below the head cap (−20 mm)",
        );
    }
    if !(spec.brow_z > spec.eye_z + 0.005 && spec.brow_z < top - 0.010) {
        err(
            &mut errors,
            "$.brow_z",
            "must sit above eye_z (+5 mm) and below the head cap (−10 mm)",
        );
    }
    if !(spec.pupil_r > 0.0 && spec.pupil_r < spec.iris_r) {
        err(
            &mut errors,
            "$.pupil_r",
            "must be positive and below iris_r",
        );
    }
    if spec.iris_r >= spec.eyeball_r {
        err(&mut errors, "$.iris_r", "must be below eyeball_r");
    }
    if spec.eyeball_r >= spec.eye_spacing {
        err(
            &mut errors,
            "$.eyeball_r",
            "must be below eye_spacing (the eyeball must fit its socket spacing)",
        );
    }
    if errors.is_empty() {
        Ok(spec)
    } else {
        Err(errors)
    }
}

/// The neutral document: every parameter at its neutral
/// value, in document order. `parse_head_spec` of this
/// document is `HeadSpec::neutral()` by construction.
pub fn neutral_document() -> Value {
    let n = HeadSpec::neutral();
    let mut doc = json!({ "format": HEAD_SPEC_FORMAT });
    for (key, value) in numeric_fields(&n) {
        doc[key] = json!(value);
    }
    doc["freckles"] = json!(n.freckles);
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_document_roundtrips() {
        let spec = parse_head_spec(&neutral_document()).expect("neutral validates");
        assert_eq!(spec, HeadSpec::neutral());
    }

    #[test]
    fn seat_law_lands_row_zero_one_step_inside_the_neck_ring() {
        let frag = HeadSpec::neutral().fragment();
        let row0 = &frag["head_sections"][0];
        assert!((row0[0].as_f64().unwrap() - SEAT_Z).abs() < 1e-12);
        assert!((row0[1].as_f64().unwrap() - head_base_rx()).abs() < 1e-12);
        assert!((row0[2].as_f64().unwrap() - head_base_ry()).abs() < 1e-12);
        // The step, in the factory seat's own sizes.
        assert!((SEAT_RX - head_base_rx() - 0.002).abs() < 1e-12);
        assert!((SEAT_RY - head_base_ry() - 0.001).abs() < 1e-12);
        assert_eq!(row0[3].as_f64().unwrap(), SEAT_OFF);
        assert_eq!(row0[4].as_f64().unwrap(), 24.0);
    }

    #[test]
    fn unknown_key_is_refused_by_name() {
        let mut doc = neutral_document();
        doc["head_length"] = json!(1.9);
        let errs = parse_head_spec(&doc).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.head_length"),
            "the planted unknown key must be named: {errs:?}"
        );
    }

    #[test]
    fn out_of_span_eye_is_refused_by_name() {
        let mut doc = neutral_document();
        doc["eye_z"] = json!(1.55); // below the seat plane + 50 mm
        let errs = parse_head_spec(&doc).unwrap_err();
        assert!(errs.iter().any(|e| e.path == "$.eye_z"), "{errs:?}");
    }

    #[test]
    fn inverted_radii_are_refused_by_name() {
        let mut doc = neutral_document();
        doc["iris_r"] = json!(0.016); // above the neutral eyeball_r
        let errs = parse_head_spec(&doc).unwrap_err();
        assert!(errs.iter().any(|e| e.path == "$.iris_r"), "{errs:?}");
    }
}
