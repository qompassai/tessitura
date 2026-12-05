//! The `bab-spec/1` dialect: the Build-A-Bod clean-room builder's spec
//! surface, frozen at absorption phase A0 (2026-12-04) as a second
//! dialect of tessitura-core beside the foundry dialect in `spec.rs`.
//!
//! Two dialects, one core. The formats are NOT merged: the foundry
//! validator is untouched by this module, each dialect refuses the
//! other's documents by name, and both share the `Part`/contract
//! surface and the `SpecError` refusal shape. The Owner ruling of
//! 2026-12-04 (ABSORB PARTIALLY) and the assessment it adopted
//! (`buildabod-cleanroom-20261204/ABSORPTION-ASSESSMENT.md`) are the
//! authority for this freeze.
//!
//! What a bab-spec/1 document carries:
//! - `dialect`: the exact string `bab-spec/1`.
//! - `census_pin`: sha256 of the Build-A-Bod census of record
//!   (`census/census_ref.json` in the BaB seat), pinned in
//!   `CENSUS_PIN` below. A spec whose pin differs is refused by
//!   name before any work — the dialect's B10-shaped contract.
//! - `sampling`: the loft sampling constants of record (density
//!   profile name, ring counts, densify levels, arm axis height,
//!   outline exponent).
//! - `stations`: the authored station tables — two-lobe leg/foot
//!   rows `[z, cx, a, b, cy, notch]`, single-outline pelvis/torso/
//!   neck rows `[z, a, b, cy]`, arm tube rows `[x, ry, rz]`.
//! - `parameters`: the 51-parameter vocabulary, each name mapped
//!   to its calibration signature — `{"kind": "lm", "landmark":
//!   <name>}` for a landmark signature read by the shared landmark
//!   instrument, or `{"kind": "maxdisp"}` for a max-displacement
//!   signature. The table is FROZEN: an unknown parameter, a
//!   missing parameter, or a signature re-pointed at another
//!   landmark is refused by name. The landmark vocabulary is the
//!   delta vocabulary of the BaB landmark instrument
//!   (`gates/landmarks.py`): the three bbox scalars, per-band
//!   width/depth pairs, and per-side calf/knee/midthigh pairs.
//!
//! Provenance: the station tables and the SIG table below were
//! transcribed mechanically (AST extraction, no hand copying) from
//! the Python builder of record — `builder/builder.py` in the BaB
//! seat, sha256 59507c57b3e4b75ae9aa98d131ade572efabc853dd38ce385974c58f1e1eb2a0,
//! 30,291 bytes — at the A0 freeze. The Python builder is NOT
//! retired by this module: it retires only after the port
//! reproduces its parity verdict set and the Owner rules adoption
//! (assessment §0, phase A5).
//!
//! What A0 does NOT contain: geometry (A1), the 51 field rules and
//! the calibration machinery (A2), the head seat (A3). The density
//! profiles and native ~22k sampling land at A4 (2026-12-04): the
//! `sampling` block names a profile of record (`cage` | `d22k`),
//! and the validator pins the block's numeric fields to that
//! profile's constants.

use serde_json::Value;

use crate::spec::SpecError;

/// The dialect identifier, carried in every bab-spec document.
pub const DIALECT: &str = "bab-spec/1";

/// sha256 of the Build-A-Bod census of record
/// (`census/census_ref.json`, 473,668 bytes, in the BaB seat at
/// `~/.local/share/pax/buildabod-cleanroom-20261204/`). The census
/// is the BaB dialect's oracle: the 51 parameters' calibration
/// targets are its measured landmark deltas.
pub const CENSUS_PIN: &str = "102fdbabaac8ccb682e69a97737103ddfc96ceb7a6a1d03b24e2fbd3983893df";

/// Verts per ring on the main loft (`N_MAIN` in the builder).
pub const MAIN_RING: u64 = 48;
/// Verts per ring on the arm tubes (`N_ARM` in the builder).
pub const ARM_RING: u64 = 20;
/// Midpoint densification levels applied to the station tables.
pub const DENSIFY_LEVELS: u64 = 1;
/// Height of the arm axis (`ARM_Z` in the builder), metres.
pub const ARM_Z: f64 = 1.445;
/// Superellipse outline exponent of the loft cross-sections.
pub const OUTLINE_EXPONENT: f64 = 0.85;

/// Sampling density of a build: the ring counts and the
/// densification level. Density is pinned spec data
/// (assessment §A4.0): a bab-spec document names a profile
/// of record in its `sampling` block, and the validator
/// refuses any numeric field that disagrees with the named
/// profile's constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sampling {
    pub main_ring: u64,
    pub arm_ring: u64,
    pub densify_levels: u64,
}

impl Sampling {
    /// The cage density of record (phases A1–A3): 48 / 20 / 1,
    /// 3,774 verts / 3,856 faces. The default everywhere; its
    /// outputs are bitwise-identical to the A1/A2 record.
    pub const CAGE: Sampling = Sampling {
        main_ring: MAIN_RING,
        arm_ring: ARM_RING,
        densify_levels: DENSIFY_LEVELS,
    };
    /// The native ~22k density (Owner decision D2, assessment
    /// §A4.0): densify 3 (the §5.1 axial call), arms in
    /// proportion (30 = 72 · 20/48), angular 72 by exact
    /// count — 22,002 verts / 22,128 faces, 6 verts under
    /// the G3F reference's 22,008.
    pub const D22K: Sampling = Sampling {
        main_ring: 72,
        arm_ring: 30,
        densify_levels: 3,
    };
}

/// The density profiles of record, by name.
pub const DENSITY_PROFILES: &[(&str, Sampling)] =
    &[("cage", Sampling::CAGE), ("d22k", Sampling::D22K)];

/// The sampling a density-profile name pins, or None for a
/// name that is not a profile of record.
pub fn density_profile(name: &str) -> Option<Sampling> {
    DENSITY_PROFILES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, s)| *s)
}

/// The profile name a sampling carries, or None if it is not
/// a profile of record.
pub fn profile_name(sampling: Sampling) -> Option<&'static str> {
    DENSITY_PROFILES
        .iter()
        .find(|(_, s)| *s == sampling)
        .map(|(n, _)| *n)
}

/// Rows a station table of `n` rows yields after `levels`
/// midpoint-insertion passes: (n−1)·2^levels + 1.
fn densified_rows(n: u64, levels: u64) -> u64 {
    (n - 1) * (1u64 << levels) + 1
}

/// Expected (verts, faces) of a build at a sampling, derived
/// from the station tables of record (assessment §A4.0):
/// main rows = densified lobes + densified singles; each arm
/// is a densified arm table. Verts = main_rows·R + 2 (sole
/// and neck cap centres) + 2·(arm_rows·A + 2); faces =
/// (main_rows−1)·R + 2R (the two fans) + 2·((arm_rows−1)·A
/// + 2A).
pub fn expected_counts(sampling: Sampling) -> (u64, u64) {
    let main_rows = densified_rows(LOBES.len() as u64, sampling.densify_levels)
        + densified_rows(SINGLES.len() as u64, sampling.densify_levels);
    let arm_rows = densified_rows(ARMS.len() as u64, sampling.densify_levels);
    let verts = main_rows * sampling.main_ring + 2 + 2 * (arm_rows * sampling.arm_ring + 2);
    let faces = (main_rows - 1) * sampling.main_ring
        + 2 * sampling.main_ring
        + 2 * ((arm_rows - 1) * sampling.arm_ring + 2 * sampling.arm_ring);
    (verts, faces)
}

/// A parameter's calibration signature: the measurement its gain
/// is calibrated against at build time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sig {
    /// A landmark delta of the shared landmark instrument.
    Lm(&'static str),
    /// The rule's max displacement over the body.
    MaxDisp,
}

/// The landmark delta vocabulary of the BaB landmark instrument:
/// every name a `Sig::Lm` may point at.
pub const LANDMARKS: &[&str] = &[
    "height",
    "bbox_width",
    "bbox_depth",
    "ankle_width",
    "ankle_depth",
    "calf_width",
    "calf_depth",
    "knee_width",
    "knee_depth",
    "midthigh_width",
    "midthigh_depth",
    "hip_width",
    "hip_depth",
    "waist_width",
    "waist_depth",
    "underbust_width",
    "underbust_depth",
    "bust_width",
    "bust_depth",
    "shoulder_width",
    "shoulder_depth",
    "neck_width",
    "neck_depth",
    "calf_L_width",
    "calf_L_depth",
    "calf_R_width",
    "calf_R_depth",
    "knee_L_width",
    "knee_L_depth",
    "knee_R_width",
    "knee_R_depth",
    "midthigh_L_width",
    "midthigh_L_depth",
    "midthigh_R_width",
    "midthigh_R_depth",
];

pub const LOBES: &[&[f64]] = &[
    &[0.002, 0.088, 0.052, 0.1, -0.048, 0.9],
    &[0.03, 0.09, 0.054, 0.102, -0.045, 0.9],
    &[0.06, 0.094, 0.052, 0.082, -0.03, 0.92],
    &[0.095, 0.098, 0.05, 0.068, -0.018, 0.93],
    &[0.16, 0.104, 0.052, 0.062, -0.002, 0.94],
    &[0.3, 0.116, 0.055, 0.06, 0.004, 0.94],
    &[0.4, 0.108, 0.052, 0.06, 0.002, 0.94],
    &[0.51, 0.096, 0.055, 0.064, 0.0, 0.93],
    &[0.6, 0.09, 0.062, 0.074, -0.002, 0.92],
    &[0.685, 0.088, 0.07, 0.083, -0.004, 0.9],
    &[0.76, 0.086, 0.076, 0.088, -0.004, 0.84],
    &[0.83, 0.084, 0.08, 0.092, -0.002, 0.62],
    &[0.87, 0.082, 0.086, 0.098, 0.0, 0.3],
];

pub const SINGLES: &[&[f64]] = &[
    &[0.9, 0.168, 0.104, 0.002],
    &[0.937, 0.18, 0.102, 0.006],
    &[0.99, 0.172, 0.104, 0.002],
    &[1.05, 0.152, 0.094, -0.012],
    &[1.108, 0.146, 0.09, -0.02],
    &[1.16, 0.133, 0.087, -0.026],
    &[1.198, 0.123, 0.089, -0.028],
    &[1.25, 0.128, 0.098, -0.03],
    &[1.289, 0.138, 0.104, -0.03],
    &[1.34, 0.14, 0.096, -0.026],
    &[1.4, 0.152, 0.094, -0.018],
    &[1.445, 0.168, 0.096, -0.01],
    &[1.49, 0.12, 0.088, -0.006],
    &[1.52, 0.068, 0.072, -0.004],
    &[1.559, 0.063, 0.066, -0.003],
    &[1.6, 0.06, 0.063, -0.003],
];

pub const ARMS: &[&[f64]] = &[
    &[0.1, 0.052, 0.058],
    &[0.17, 0.056, 0.062],
    &[0.2, 0.058, 0.064],
    &[0.28, 0.056, 0.06],
    &[0.36, 0.052, 0.056],
    &[0.44, 0.047, 0.05],
    &[0.475, 0.045, 0.048],
    &[0.53, 0.046, 0.049],
    &[0.6, 0.042, 0.045],
    &[0.68, 0.034, 0.037],
    &[0.735, 0.027, 0.03],
    &[0.77, 0.03, 0.016],
    &[0.81, 0.028, 0.014],
    &[0.838, 0.02, 0.011],
];

pub const SIG_TABLE: &[(&str, Sig)] = &[
    ("FBMBodySize", Sig::Lm("bust_depth")),
    ("FBMBodybuilderSize", Sig::Lm("bust_depth")),
    ("FBMEmaciated", Sig::Lm("midthigh_depth")),
    ("FBMFitnessSize", Sig::Lm("bust_depth")),
    ("FBMHeavy", Sig::Lm("waist_depth")),
    ("FBMHeight", Sig::Lm("height")),
    ("FBMPearFigure", Sig::Lm("hip_depth")),
    ("FBMThin", Sig::Lm("midthigh_depth")),
    ("FBMVoluptuous", Sig::Lm("hip_width")),
    ("PBMBreastsCleavage", Sig::Lm("bust_depth")),
    ("PBMBreastsDiameter", Sig::Lm("bust_width")),
    ("PBMBreastsGone", Sig::Lm("bust_depth")),
    ("PBMBreastsHeavy", Sig::Lm("bust_width")),
    ("PBMBreastsSize", Sig::Lm("bust_width")),
    ("PBMBreastsSmall", Sig::Lm("bust_depth")),
    ("PBMBreastsUnderCurve", Sig::Lm("bust_width")),
    ("PBMCalvesSize", Sig::Lm("calf_L_width")),
    ("PBMFeetArch", Sig::MaxDisp),
    ("PBMFeetThickness", Sig::Lm("ankle_depth")),
    ("PBMFootLengthL", Sig::Lm("bbox_depth")),
    ("PBMFootLengthR", Sig::Lm("bbox_depth")),
    ("PBMForearmsSize", Sig::MaxDisp),
    ("PBMGlutesLowerDepth", Sig::Lm("hip_depth")),
    ("PBMGlutesSize", Sig::Lm("hip_depth")),
    ("PBMGlutesUpperDepth", Sig::Lm("hip_depth")),
    ("PBMGlutesWidth", Sig::Lm("hip_depth")),
    ("PBMHandsThickness", Sig::MaxDisp),
    ("PBMHipBoneSize", Sig::Lm("waist_width")),
    ("PBMHipSize", Sig::Lm("hip_width")),
    ("PBMKneeBonesSize", Sig::Lm("knee_width")),
    ("PBMLatsSize", Sig::Lm("bust_width")),
    ("PBMLegsLength", Sig::Lm("height")),
    ("PBMLoveHandles", Sig::Lm("waist_width")),
    ("PBMNeckSize", Sig::Lm("neck_width")),
    ("PBMPregnant", Sig::Lm("waist_depth")),
    ("PBMRibcageSize", Sig::Lm("underbust_width")),
    ("PBMShinsSize", Sig::Lm("calf_L_width")),
    ("PBMShouldersSize", Sig::MaxDisp),
    ("PBMSternumDepth", Sig::Lm("bust_depth")),
    ("PBMStomachDepth", Sig::Lm("waist_depth")),
    ("PBMThighsSize", Sig::Lm("midthigh_width")),
    ("PBMTrapsSize", Sig::Lm("neck_width")),
    ("PBMUpperArmsSize", Sig::MaxDisp),
    ("PBMWaistWidth", Sig::Lm("waist_width")),
    ("PBMWristSize", Sig::MaxDisp),
    ("SCLArmsLength", Sig::Lm("bbox_width")),
    ("SCLChestDepth", Sig::Lm("bust_depth")),
    ("SCLChestWidth", Sig::Lm("bust_width")),
    ("SCLNeckLength", Sig::Lm("height")),
    ("SCLShldrsWidth", Sig::Lm("bbox_width")),
    ("SCLTorsoLength", Sig::Lm("height")),
];

const REQUIRED_KEYS: &[&str] = &[
    "dialect",
    "record",
    "units",
    "census_pin",
    "sampling",
    "stations",
    "parameters",
];

const OPTIONAL_KEYS: &[&str] = &["extension"];

const SAMPLING_KEYS: &[&str] = &[
    "profile",
    "main_ring",
    "arm_ring",
    "densify_levels",
    "arm_z",
    "outline_exponent",
];

const STATION_KEYS: &[&str] = &["lobes", "singles", "arms"];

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

/// The signature of record for a parameter name, if the name is in
/// the frozen table.
pub fn sig_of(name: &str) -> Option<Sig> {
    SIG_TABLE.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

fn rows_json(rows: &[&[f64]]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| Value::Array(r.iter().map(|x| serde_json::json!(*x)).collect()))
            .collect(),
    )
}

/// The BaB build's own constants, expressed as a bab-spec/1
/// document: the neutral body the Python builder builds today.
/// This is the document the A0 gate runs the validator against.
pub fn neutral_spec() -> Value {
    neutral_spec_s(Sampling::CAGE)
}

/// The neutral spec at a named sampling: the same document
/// with the sampling block carrying the profile's name and
/// constants (assessment §A4.0 — density is spec data).
pub fn neutral_spec_s(sampling: Sampling) -> Value {
    let mut parameters = serde_json::Map::new();
    for (name, sig) in SIG_TABLE {
        let entry = match sig {
            Sig::Lm(lm) => serde_json::json!({"kind": "lm", "landmark": lm}),
            Sig::MaxDisp => serde_json::json!({"kind": "maxdisp"}),
        };
        parameters.insert((*name).to_string(), entry);
    }
    serde_json::json!({
        "dialect": DIALECT,
        "record": "BaB neutral of record: the Python builder's constants, frozen at absorption phase A0 (2026-12-04)",
        "units": "metres",
        "census_pin": CENSUS_PIN,
        "sampling": {
            "profile": profile_name(sampling)
                .expect("neutral_spec_s takes a sampling that is a profile of record"),
            "main_ring": sampling.main_ring,
            "arm_ring": sampling.arm_ring,
            "densify_levels": sampling.densify_levels,
            "arm_z": ARM_Z,
            "outline_exponent": OUTLINE_EXPONENT,
        },
        "stations": {
            "lobes": rows_json(LOBES),
            "singles": rows_json(SINGLES),
            "arms": rows_json(ARMS),
        },
        "parameters": parameters,
    })
}

fn check_rows(errors: &mut Vec<SpecError>, v: Option<&Value>, width: usize, path: &str) {
    match v {
        Some(Value::Array(rows)) if rows.len() >= 2 => {
            for (i, row) in rows.iter().enumerate() {
                match row {
                    Value::Array(cells) if cells.len() == width && cells.iter().all(is_num) => {}
                    Value::Array(cells) if cells.len() != width => err(
                        errors,
                        &format!("{path}[{i}]"),
                        &format!("must have exactly {width} numeric entries"),
                    ),
                    Value::Array(_) => {
                        err(errors, &format!("{path}[{i}]"), "entries must be numbers")
                    }
                    _ => err(errors, &format!("{path}[{i}]"), "must be an array"),
                }
            }
        }
        Some(Value::Array(_)) => err(errors, path, "must have at least 2 rows"),
        Some(_) => err(errors, path, "must be an array of rows"),
        None => err(errors, path, "missing"),
    }
}

fn check_signature(errors: &mut Vec<SpecError>, entry: &Value, sig: &Sig, path: &str) {
    let obj = match entry.as_object() {
        Some(o) => o,
        None => {
            err(errors, path, "signature must be an object");
            return;
        }
    };
    for key in obj.keys() {
        if key != "kind" && key != "landmark" {
            err(errors, &format!("{path}.{key}"), "unknown signature key");
        }
    }
    let kind = obj.get("kind").and_then(Value::as_str);
    match sig {
        Sig::Lm(expected) => {
            if kind != Some("lm") {
                err(
                    errors,
                    &format!("{path}.kind"),
                    "must be \"lm\" for this parameter",
                );
            }
            match obj.get("landmark") {
                Some(Value::String(lm)) if lm.as_str() == *expected => {}
                Some(Value::String(lm)) if LANDMARKS.contains(&lm.as_str()) => err(
                    errors,
                    &format!("{path}.landmark"),
                    &format!("signature of record is \"{expected}\""),
                ),
                Some(Value::String(_)) => {
                    err(errors, &format!("{path}.landmark"), "unknown landmark")
                }
                Some(_) => err(errors, &format!("{path}.landmark"), "must be a string"),
                None => err(errors, &format!("{path}.landmark"), "missing"),
            }
        }
        Sig::MaxDisp => {
            if kind != Some("maxdisp") {
                err(
                    errors,
                    &format!("{path}.kind"),
                    "must be \"maxdisp\" for this parameter",
                );
            }
            if obj.contains_key("landmark") {
                err(
                    errors,
                    &format!("{path}.landmark"),
                    "maxdisp signatures carry no landmark",
                );
            }
        }
    }
}

/// Validate a raw bab-spec/1 document against the frozen dialect.
/// Returns every defect found, each naming the path that carries
/// it; an empty result is a valid document.
pub fn validate_bab_spec(spec: &Value) -> Result<(), Vec<SpecError>> {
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
    match spec.get("dialect") {
        Some(Value::String(d)) if d == DIALECT => {}
        Some(Value::String(_)) => err(&mut errors, "$.dialect", "must be \"bab-spec/1\""),
        Some(_) => err(&mut errors, "$.dialect", "must be a string"),
        None => {}
    }
    match spec.get("record") {
        Some(v) if v.is_string() => {}
        Some(_) => err(&mut errors, "$.record", "must be a string"),
        None => {}
    }
    match spec.get("units") {
        Some(Value::String(u)) if u == "metres" => {}
        Some(Value::String(_)) => err(&mut errors, "$.units", "must be \"metres\""),
        Some(_) => err(&mut errors, "$.units", "must be a string"),
        None => {}
    }
    match spec.get("census_pin") {
        Some(Value::String(p)) if p == CENSUS_PIN => {}
        Some(Value::String(p)) => err(
            &mut errors,
            "$.census_pin",
            &format!(
                "census pin mismatch: spec carries {p}, the dialect of record pins {CENSUS_PIN}"
            ),
        ),
        Some(_) => err(&mut errors, "$.census_pin", "must be a string"),
        None => {}
    }
    // Sampling block.
    if let Some(sampling) = spec.get("sampling") {
        match sampling.as_object() {
            Some(sobj) => {
                for key in sobj.keys() {
                    if !SAMPLING_KEYS.contains(&key.as_str()) {
                        err(
                            &mut errors,
                            &format!("$.sampling.{key}"),
                            "unknown sampling key",
                        );
                    }
                }
                for key in ["main_ring", "arm_ring"] {
                    match sobj.get(key) {
                        Some(v) if is_pos_int(v) => {}
                        Some(_) => err(
                            &mut errors,
                            &format!("$.sampling.{key}"),
                            "must be a positive integer",
                        ),
                        None => err(&mut errors, &format!("$.sampling.{key}"), "missing"),
                    }
                }
                match sobj.get("densify_levels") {
                    Some(v) if v.as_u64().is_some() => {}
                    Some(_) => err(
                        &mut errors,
                        "$.sampling.densify_levels",
                        "must be a non-negative integer",
                    ),
                    None => err(&mut errors, "$.sampling.densify_levels", "missing"),
                }
                for key in ["arm_z", "outline_exponent"] {
                    match sobj.get(key) {
                        Some(v) if is_num(v) => {}
                        Some(_) => err(
                            &mut errors,
                            &format!("$.sampling.{key}"),
                            "must be a number",
                        ),
                        None => err(&mut errors, &format!("$.sampling.{key}"), "missing"),
                    }
                }
                // Density is pinned spec data (assessment
                // §A4.0): the block names a profile of record,
                // and its numeric fields must equal that
                // profile's constants.
                match sobj.get("profile") {
                    Some(Value::String(name)) => match density_profile(name) {
                        Some(pinned) => {
                            for (key, want) in [
                                ("main_ring", pinned.main_ring),
                                ("arm_ring", pinned.arm_ring),
                                ("densify_levels", pinned.densify_levels),
                            ] {
                                if let Some(v) = sobj.get(key) {
                                    if v.as_u64() != Some(want) {
                                        err(
                                            &mut errors,
                                            &format!("$.sampling.{key}"),
                                            &format!(
                                                "density profile \"{name}\" pins {key} {want}"
                                            ),
                                        );
                                    }
                                }
                            }
                        }
                        None => err(
                            &mut errors,
                            "$.sampling.profile",
                            &format!("unknown density profile \"{name}\""),
                        ),
                    },
                    Some(_) => err(&mut errors, "$.sampling.profile", "must be a string"),
                    None => err(&mut errors, "$.sampling.profile", "missing"),
                }
            }
            None => err(&mut errors, "$.sampling", "must be an object"),
        }
    }
    // Station tables.
    if let Some(stations) = spec.get("stations") {
        match stations.as_object() {
            Some(sobj) => {
                for key in sobj.keys() {
                    if !STATION_KEYS.contains(&key.as_str()) {
                        err(
                            &mut errors,
                            &format!("$.stations.{key}"),
                            "unknown station table",
                        );
                    }
                }
                check_rows(&mut errors, sobj.get("lobes"), 6, "$.stations.lobes");
                check_rows(&mut errors, sobj.get("singles"), 4, "$.stations.singles");
                check_rows(&mut errors, sobj.get("arms"), 3, "$.stations.arms");
            }
            None => err(&mut errors, "$.stations", "must be an object"),
        }
    }
    // The frozen parameter table.
    if let Some(parameters) = spec.get("parameters") {
        match parameters.as_object() {
            Some(pobj) => {
                for name in pobj.keys() {
                    if sig_of(name).is_none() {
                        err(
                            &mut errors,
                            &format!("$.parameters.{name}"),
                            "unknown parameter (the bab-spec/1 table is frozen)",
                        );
                    }
                }
                for (name, sig) in SIG_TABLE {
                    let path = format!("$.parameters.{name}");
                    match pobj.get(*name) {
                        Some(entry) => check_signature(&mut errors, entry, sig, &path),
                        None => err(&mut errors, &path, "parameter of record missing"),
                    }
                }
            }
            None => err(&mut errors, "$.parameters", "must be an object"),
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
    use serde_json::json;

    /// The A0 gate of record, acceptance half: the validator
    /// accepts the BaB build's own constants as a spec.
    #[test]
    fn neutral_spec_validates() {
        assert!(validate_bab_spec(&neutral_spec()).is_ok());
    }

    /// The frozen constants are the builder of record's constants:
    /// spot values read from `builder.py` at the freeze.
    #[test]
    fn frozen_constants_match_the_builder_of_record() {
        assert_eq!(LOBES.len(), 13);
        assert_eq!(SINGLES.len(), 16);
        assert_eq!(ARMS.len(), 14);
        for (got, want) in LOBES[0].iter().zip([0.002, 0.088, 0.052, 0.1, -0.048, 0.9]) {
            assert_eq!(*got, want);
        }
        for (got, want) in LOBES[12].iter().zip([0.87, 0.082, 0.086, 0.098, 0.0, 0.3]) {
            assert_eq!(*got, want);
        }
        for (got, want) in SINGLES[0].iter().zip([0.9, 0.168, 0.104, 0.002]) {
            assert_eq!(*got, want);
        }
        for (got, want) in SINGLES[15].iter().zip([1.6, 0.06, 0.063, -0.003]) {
            assert_eq!(*got, want);
        }
        for (got, want) in ARMS[0].iter().zip([0.1, 0.052, 0.058]) {
            assert_eq!(*got, want);
        }
        for (got, want) in ARMS[13].iter().zip([0.838, 0.02, 0.011]) {
            assert_eq!(*got, want);
        }
        assert_eq!(SIG_TABLE.len(), 51);
        assert_eq!(sig_of("PBMWaistWidth"), Some(Sig::Lm("waist_width")));
        assert_eq!(sig_of("PBMFeetThickness"), Some(Sig::Lm("ankle_depth")));
        assert_eq!(sig_of("PBMFeetArch"), Some(Sig::MaxDisp));
        assert_eq!(sig_of("PBMBogus"), None);
        assert_eq!(CENSUS_PIN.len(), 64);
        assert!(CENSUS_PIN.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(MAIN_RING, 48);
        assert_eq!(ARM_RING, 20);
    }

    // Refusal half of the gate: every planted mutation below must
    // be refused, by name, at the path that carries it.

    #[test]
    fn unknown_top_level_key_refused_by_name() {
        let mut s = neutral_spec();
        s.as_object_mut()
            .unwrap()
            .insert("surprise".into(), json!(1));
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(errs.iter().any(|e| e.path == "$.surprise"), "{errs:?}");
    }

    #[test]
    fn wrong_dialect_refused_by_name() {
        let mut s = neutral_spec();
        s["dialect"] = json!("bab-spec/2");
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(errs.iter().any(|e| e.path == "$.dialect"), "{errs:?}");
    }

    #[test]
    fn census_pin_mismatch_refused_by_name() {
        let mut s = neutral_spec();
        s["census_pin"] = json!("0".repeat(64));
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter()
                .any(|e| e.path == "$.census_pin" && e.defect.contains(CENSUS_PIN)),
            "{errs:?}"
        );
    }

    #[test]
    fn missing_parameter_refused_by_name() {
        let mut s = neutral_spec();
        s["parameters"]
            .as_object_mut()
            .unwrap()
            .remove("PBMHipSize");
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.parameters.PBMHipSize"),
            "{errs:?}"
        );
    }

    #[test]
    fn unknown_parameter_refused_by_name() {
        let mut s = neutral_spec();
        s["parameters"]
            .as_object_mut()
            .unwrap()
            .insert("PBMBogus".into(), json!({"kind": "maxdisp"}));
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.parameters.PBMBogus"),
            "{errs:?}"
        );
    }

    #[test]
    fn repointed_signature_refused_by_name() {
        let mut s = neutral_spec();
        s["parameters"]["PBMWaistWidth"]["landmark"] = json!("hip_width");
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter()
                .any(|e| e.path == "$.parameters.PBMWaistWidth.landmark"),
            "{errs:?}"
        );
    }

    #[test]
    fn unknown_landmark_refused_by_name() {
        let mut s = neutral_spec();
        s["parameters"]["PBMWaistWidth"]["landmark"] = json!("elbow_width");
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter()
                .any(|e| e.path == "$.parameters.PBMWaistWidth.landmark"),
            "{errs:?}"
        );
    }

    #[test]
    fn maxdisp_carrying_landmark_refused() {
        let mut s = neutral_spec();
        s["parameters"]["PBMFeetArch"]
            .as_object_mut()
            .unwrap()
            .insert("landmark".into(), json!("height"));
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter()
                .any(|e| e.path == "$.parameters.PBMFeetArch.landmark"),
            "{errs:?}"
        );
    }

    #[test]
    fn wrong_station_row_width_refused_by_name() {
        let mut s = neutral_spec();
        s["stations"]["lobes"][0] = json!([0.002, 0.088, 0.052, 0.1, -0.048]);
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.stations.lobes[0]"),
            "{errs:?}"
        );
    }

    #[test]
    fn sampling_unknown_key_refused_by_name() {
        let mut s = neutral_spec();
        s["sampling"]
            .as_object_mut()
            .unwrap()
            .insert("bogus".into(), json!(1));
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.sampling.bogus"),
            "{errs:?}"
        );
    }

    /// The two dialects refuse each other: a bab document is not a
    /// foundry spec, and a foundry-shaped document is not a
    /// bab-spec.
    #[test]
    fn the_two_dialects_refuse_each_other() {
        let errs = crate::spec::validate_spec(&neutral_spec()).unwrap_err();
        assert!(errs.iter().any(|e| e.path == "$.dialect"), "{errs:?}");
        let foundry_shaped = json!({"character": "Mini", "torso_sections": []});
        assert!(validate_bab_spec(&foundry_shaped).is_err());
    }

    // A4: density profiles of record, their pinned counts, and
    // the profile refusals (assessment §A4.0, control C-A4-1).

    #[test]
    fn density_profiles_carry_the_counts_of_record() {
        assert_eq!(expected_counts(Sampling::CAGE), (3774, 3856));
        assert_eq!(expected_counts(Sampling::D22K), (22002, 22128));
        assert_eq!(density_profile("cage"), Some(Sampling::CAGE));
        assert_eq!(density_profile("d22k"), Some(Sampling::D22K));
        assert_eq!(density_profile("dense"), None);
        assert_eq!(profile_name(Sampling::D22K), Some("d22k"));
    }

    #[test]
    fn d22k_neutral_spec_validates() {
        let s = neutral_spec_s(Sampling::D22K);
        assert!(validate_bab_spec(&s).is_ok(), "{:?}", validate_bab_spec(&s));
        assert_eq!(s["sampling"]["profile"], json!("d22k"));
        assert_eq!(s["sampling"]["main_ring"], json!(72));
    }

    #[test]
    fn tampered_density_block_refused_by_name() {
        let mut s = neutral_spec_s(Sampling::D22K);
        s["sampling"]["main_ring"] = json!(73);
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.sampling.main_ring"),
            "{errs:?}"
        );
    }

    #[test]
    fn unknown_density_profile_refused_by_name() {
        let mut s = neutral_spec();
        s["sampling"]["profile"] = json!("dense");
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.sampling.profile"),
            "{errs:?}"
        );
    }

    #[test]
    fn missing_density_profile_refused_by_name() {
        let mut s = neutral_spec();
        s["sampling"].as_object_mut().unwrap().remove("profile");
        let errs = validate_bab_spec(&s).unwrap_err();
        assert!(
            errs.iter().any(|e| e.path == "$.sampling.profile"),
            "{errs:?}"
        );
    }

    #[test]
    fn neutral_spec_pin_is_deterministic() {
        let a = serde_json::to_string(&neutral_spec()).unwrap();
        let b = serde_json::to_string(&neutral_spec()).unwrap();
        assert_eq!(
            crate::spec::spec_pin(a.as_bytes()),
            crate::spec::spec_pin(b.as_bytes())
        );
    }
}
