//! The BaB parameter layer: the 51 field rules and the
//! build-time calibration, ported from the builder of record
//! (absorption phase A2, 2026-12-04).
//!
//! A parameter is a field rule `fn(P, M) -> delta` over the
//! vertex array at gain 1, where `M` is the meta channel set
//! ([`BabMeta`]). Calibration is split, per the assessment's
//! derive/apply design (§5.4 — the split the native-22k phase
//! A4 rides):
//!
//! - **derive** ([`derive_gains`]): measure each rule's raw
//!   landmark signature on the cage with the shared landmark
//!   instrument ([`crate::bab_landmarks`]) and set
//!   gain = census target ÷ raw signature, so every
//!   parameter's signature equals the census-measured
//!   reference delta by construction. Degenerate signatures
//!   fall back to max-displacement calibration, exactly as
//!   the builder of record does; gains clamp to ±30.
//! - **apply** ([`build_with_gains`]): consume frozen gains
//!   verbatim. An apply build never reads the census, so two
//!   samplings calibrated once at the cage stay the same
//!   character.
//!
//! Provenance: the rules, the bone table, and the calibration
//! law were transcribed from the Python builder of record —
//! `builder/builder.py` in the BaB seat, sha256
//! 59507c57b3e4b75ae9aa98d131ade572efabc853dd38ce385974c58f1e1eb2a0
//! (oracle B2). No reference geometry, weight, or shape-key
//! delta data is read by this module: the census targets are
//! measurements (landmark deltas and max displacements),
//! supplied by the caller from the pin-verified census.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::bab_geometry::{
    build_bab_body_and_meta, build_bab_body_and_meta_s, top3, BabBody, BabMeta, BabTables,
};
use crate::bab_landmarks::{landmark_deltas, landmarks, max_disp, REF_FRAME};
use crate::bab_spec::{sig_of, Sampling, Sig, ARM_Z};

/// The 51 parameters in the builder of record's SIG
/// insertion order — the delta order of the builder's npz
/// dump and of [`param_dump_bytes`]. (The frozen SIG_TABLE
/// in `bab_spec` is alphabetical; this is the dump order.)
pub const PARAM_ORDER: [&str; 51] = [
    "FBMHeight",
    "PBMLegsLength",
    "SCLArmsLength",
    "SCLTorsoLength",
    "SCLNeckLength",
    "FBMBodySize",
    "FBMHeavy",
    "FBMThin",
    "FBMEmaciated",
    "FBMVoluptuous",
    "FBMPearFigure",
    "FBMBodybuilderSize",
    "FBMFitnessSize",
    "PBMWaistWidth",
    "PBMHipSize",
    "PBMGlutesSize",
    "PBMGlutesWidth",
    "PBMGlutesUpperDepth",
    "PBMGlutesLowerDepth",
    "PBMRibcageSize",
    "SCLChestWidth",
    "SCLChestDepth",
    "PBMBreastsSize",
    "PBMBreastsSmall",
    "PBMBreastsGone",
    "PBMBreastsHeavy",
    "PBMBreastsCleavage",
    "PBMBreastsDiameter",
    "PBMBreastsUnderCurve",
    "PBMShouldersSize",
    "PBMUpperArmsSize",
    "PBMForearmsSize",
    "PBMThighsSize",
    "PBMCalvesSize",
    "PBMShinsSize",
    "PBMNeckSize",
    "PBMStomachDepth",
    "PBMPregnant",
    "PBMLoveHandles",
    "PBMLatsSize",
    "PBMTrapsSize",
    "PBMWristSize",
    "PBMFeetThickness",
    "PBMFootLengthL",
    "PBMFootLengthR",
    "PBMHandsThickness",
    "PBMSternumDepth",
    "PBMHipBoneSize",
    "SCLShldrsWidth",
    "PBMKneeBonesSize",
    "PBMFeetArch",
];

/// The 19-bone estate armature table of the builder of
/// One row of [`BONE_TABLE`]: (name, parent, head, tail).
pub type BoneRow = (&'static str, Option<&'static str>, [f64; 3], [f64; 3]);

/// record: (name, parent, head, tail), in [`BONE_NAMES`]
/// order. Carried for the dump's bone section; the Blender
/// assembly stage that consumes it is not part of this port.
pub const BONE_TABLE: [BoneRow; 19] = [
    ("pelvis", None, [0.0, 0.0, 0.90], [0.0, 0.0, 1.02]),
    ("spine", Some("pelvis"), [0.0, 0.0, 1.02], [0.0, 0.0, 1.21]),
    ("chest", Some("spine"), [0.0, 0.0, 1.21], [0.0, 0.0, 1.44]),
    ("neck", Some("chest"), [0.0, 0.0, 1.47], [0.0, 0.0, 1.575]),
    ("head", Some("neck"), [0.0, 0.0, 1.575], [0.0, 0.0, 1.66]),
    (
        "clavicle.L",
        Some("chest"),
        [0.0, 0.0, 1.44],
        [0.16, 0.0, 1.445],
    ),
    (
        "upperarm.L",
        Some("clavicle.L"),
        [0.195, 0.0, 1.445],
        [0.475, 0.0, 1.445],
    ),
    (
        "forearm.L",
        Some("upperarm.L"),
        [0.475, 0.0, 1.445],
        [0.735, 0.0, 1.445],
    ),
    (
        "hand.L",
        Some("forearm.L"),
        [0.735, 0.0, 1.445],
        [0.845, 0.0, 1.445],
    ),
    (
        "thigh.L",
        Some("pelvis"),
        [0.088, -0.002, 0.90],
        [0.096, 0.0, 0.51],
    ),
    (
        "shin.L",
        Some("thigh.L"),
        [0.096, 0.0, 0.51],
        [0.080, -0.01, 0.095],
    ),
    (
        "foot.L",
        Some("shin.L"),
        [0.080, -0.01, 0.095],
        [0.072, -0.16, 0.03],
    ),
    (
        "clavicle.R",
        Some("chest"),
        [0.0, 0.0, 1.44],
        [-0.16, 0.0, 1.445],
    ),
    (
        "upperarm.R",
        Some("clavicle.R"),
        [-0.195, 0.0, 1.445],
        [-0.475, 0.0, 1.445],
    ),
    (
        "forearm.R",
        Some("upperarm.R"),
        [-0.475, 0.0, 1.445],
        [-0.735, 0.0, 1.445],
    ),
    (
        "hand.R",
        Some("forearm.R"),
        [-0.735, 0.0, 1.445],
        [-0.845, 0.0, 1.445],
    ),
    (
        "thigh.R",
        Some("pelvis"),
        [-0.088, -0.002, 0.90],
        [-0.096, 0.0, 0.51],
    ),
    (
        "shin.R",
        Some("thigh.R"),
        [-0.096, 0.0, 0.51],
        [-0.080, -0.01, 0.095],
    ),
    (
        "foot.R",
        Some("shin.R"),
        [-0.080, -0.01, 0.095],
        [-0.072, -0.16, 0.03],
    ),
];

/// The calibration gain clamp of the builder of record.
const GAIN_CLAMP: f64 = 30.0;
/// A raw signature at or below this magnitude is degenerate
/// and falls back to max-displacement calibration.
const SIG_EPSILON: f64 = 1e-6;
/// A raw field at or below this max displacement calibrates
/// to gain 0 rather than dividing.
const MAXDISP_EPSILON: f64 = 1e-9;

fn s01(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn gz(z: f64, c: f64, w: f64) -> f64 {
    (-0.5 * ((z - c) / w) * ((z - c) / w)).exp()
}

fn plateau(t: f64, t0: f64, t1: f64, f: f64) -> f64 {
    s01((t - (t0 - f)) / (2.0 * f)) * (1.0 - s01((t - (t1 - f)) / (2.0 * f)))
}

/// numpy's sign: -1, 0, or +1 (Rust's `f64::signum` maps
/// 0.0 to 1.0, which is NOT the builder's semantics).
fn np_sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn zeros(n: usize) -> Vec<[f64; 3]> {
    vec![[0.0; 3]; n]
}

fn mask(part: i32, want: &[i32]) -> bool {
    want.contains(&part)
}

fn is_main(m: &BabMeta, i: usize) -> bool {
    m.part[i] == 0
}

fn is_arm(m: &BabMeta, i: usize) -> bool {
    m.part[i] > 0
}

fn main_f(m: &BabMeta, i: usize) -> f64 {
    if is_main(m, i) {
        1.0
    } else {
        0.0
    }
}

fn arm_f(m: &BabMeta, i: usize) -> f64 {
    if is_arm(m, i) {
        1.0
    } else {
        0.0
    }
}

/// The builder's `_radial`: proportional radial delta about
/// each vert's local axis, over the given parts. Main-loft
/// verts move in (x, y) about (ax, ay); arm verts move in
/// (y, z) about the arm axis (y = 0, z = ARM_Z) and never in x.
fn radial(p: &[[f64; 3]], m: &BabMeta, w: &[f64], parts: &[i32]) -> Vec<[f64; 3]> {
    let mut d = zeros(p.len());
    for i in 0..p.len() {
        if !mask(m.part[i], parts) {
            continue;
        }
        if m.part[i] > 0 {
            d[i] = [0.0, w[i] * p[i][1], w[i] * (p[i][2] - ARM_Z)];
        } else {
            d[i] = [w[i] * (p[i][0] - m.ax[i]), w[i] * (p[i][1] - m.ay[i]), 0.0];
        }
    }
    d
}

/// A per-vertex weight vector built by a closure over
/// (index, position).
fn weights(p: &[[f64; 3]], f: impl Fn(usize, &[f64; 3]) -> f64) -> Vec<f64> {
    p.iter().enumerate().map(|(i, v)| f(i, v)).collect()
}

fn add_into(d: &mut [[f64; 3]], other: &[[f64; 3]]) {
    for (a, b) in d.iter_mut().zip(other.iter()) {
        a[0] += b[0];
        a[1] += b[1];
        a[2] += b[2];
    }
}

/// The raw (gain-1) delta field of one parameter, or None if
/// the name is not one of the 51. Transcribed rule by rule
/// from `make_rules` in the builder of record.
pub fn raw_rule(name: &str, p: &[[f64; 3]], m: &BabMeta) -> Option<Vec<[f64; 3]>> {
    let n = p.len();
    let d = match name {
        "FBMHeight" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][2] = p[i][2];
            }
            d
        }
        "PBMLegsLength" => {
            let mut d = zeros(n);
            for i in 0..n {
                let z = p[i][2];
                let f = if z < 0.90 {
                    z - 0.095
                } else {
                    0.805 * 0.55 + (z - 0.90) * 0.30
                };
                d[i][2] = if is_main(m, i) {
                    f
                } else {
                    0.805 * 0.55 + (ARM_Z - 0.90) * 0.30
                };
            }
            d
        }
        "SCLArmsLength" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_arm(m, i) {
                    d[i][0] = m.side[i] * (p[i][0].abs() - 0.195).max(0.0);
                }
            }
            d
        }
        "SCLTorsoLength" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] > 0.90 {
                    d[i][2] = p[i][2] - 0.90;
                }
                if is_arm(m, i) {
                    d[i][2] = ARM_Z - 0.90;
                }
            }
            d
        }
        "SCLNeckLength" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] > 1.44 {
                    d[i][2] = (p[i][2] - 1.44) * 1.5;
                }
            }
            d
        }
        "FBMBodySize" => {
            let w = weights(p, |i, v| {
                if (mask(m.part[i], &[1, 2]) && v[0].abs() > 0.70) || (is_main(m, i) && v[2] < 0.10)
                {
                    0.5
                } else {
                    1.0
                }
            });
            radial(p, m, &w, &[0, 1, 2])
        }
        "FBMHeavy" => {
            let w = weights(p, |i, v| {
                if is_arm(m, i) {
                    0.4
                } else {
                    gz(v[2], 1.02, 0.34) + 0.7 * gz(v[2], 0.72, 0.24)
                }
            });
            radial(p, m, &w, &[0, 1, 2])
        }
        "FBMThin" => radial(p, m, &vec![1.0; n], &[0, 1, 2]),
        "FBMEmaciated" => {
            let w = weights(p, |i, _| if is_main(m, i) { 1.0 } else { 1.2 });
            radial(p, m, &w, &[0, 1, 2])
        }
        "FBMVoluptuous" => {
            let mut d = zeros(n);
            for (i, di) in d.iter_mut().enumerate() {
                di[1] -= 0.05 * m.bust_w[i];
            }
            let w1 = weights(p, |i, v| 0.9 * gz(v[2], 0.94, 0.10) * main_f(m, i));
            add_into(&mut d, &radial(p, m, &w1, &[0, 1, 2]));
            let w2 = weights(p, |i, v| -0.25 * gz(v[2], 1.108, 0.06) * main_f(m, i));
            add_into(&mut d, &radial(p, m, &w2, &[0, 1, 2]));
            d
        }
        "FBMPearFigure" => {
            let w = weights(p, |i, v| {
                (gz(v[2], 0.95, 0.13) + 0.8 * gz(v[2], 0.70, 0.16) + 0.3 * gz(v[2], 1.10, 0.07))
                    * main_f(m, i)
            });
            radial(p, m, &w, &[0, 1, 2])
        }
        "FBMBodybuilderSize" => {
            let w = weights(p, |i, v| {
                (gz(v[2], 1.27, 0.13) + gz(v[2], 1.53, 0.06) * 0.5) * main_f(m, i)
            });
            let mut d = radial(p, m, &w, &[0, 1, 2]);
            let wa = weights(p, |i, v| {
                (if v[0].abs() < 0.50 { 1.0 } else { 0.7 }) * arm_f(m, i)
            });
            add_into(&mut d, &radial(p, m, &wa, &[0, 1, 2]));
            d
        }
        "FBMFitnessSize" => {
            let w1 = weights(p, |i, v| -0.5 * gz(v[2], 1.108, 0.07) * main_f(m, i));
            let mut d = radial(p, m, &w1, &[0, 1, 2]);
            // The builder's second term masks on (part >= 0),
            // which every vert satisfies: a flat 0.4 radial.
            add_into(&mut d, &radial(p, m, &vec![0.4; n], &[0, 1, 2]));
            for i in 0..n {
                d[i][1] -= 0.045 * m.front_w[i] * gz(p[i][2], 1.27, 0.10);
            }
            d
        }
        "PBMWaistWidth" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][0] = p[i][0] * gz(p[i][2], 1.108, 0.075) * main_f(m, i);
            }
            d
        }
        "PBMHipSize" => {
            let w = weights(p, |i, v| gz(v[2], 0.937, 0.085) * main_f(m, i));
            radial(p, m, &w, &[0, 1, 2])
        }
        "PBMGlutesSize" => {
            let mut d = zeros(n);
            for (i, di) in d.iter_mut().enumerate() {
                di[1] += 0.045 * m.glute_w[i];
            }
            let w = weights(p, |i, v| 0.25 * gz(v[2], 0.937, 0.08) * main_f(m, i));
            add_into(&mut d, &radial(p, m, &w, &[0, 1, 2]));
            d
        }
        "PBMGlutesWidth" => {
            let mut d = zeros(n);
            for i in 0..n {
                let g = gz(p[i][2], 0.93, 0.05) * m.back_w[i];
                d[i][0] = p[i][0] * 0.45 * g;
                d[i][1] += 0.020 * g;
            }
            d
        }
        "PBMGlutesUpperDepth" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][1] += 0.045 * m.glute_w[i] * (0.25 + 0.75 * s01((p[i][2] - 0.93) / 0.05));
            }
            d
        }
        "PBMGlutesLowerDepth" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][1] += 0.045 * m.glute_w[i] * (1.0 - 0.75 * s01((p[i][2] - 0.93) / 0.05));
            }
            d
        }
        "PBMRibcageSize" => {
            let w = weights(p, |i, v| gz(v[2], 1.198, 0.065) * main_f(m, i));
            radial(p, m, &w, &[0, 1, 2])
        }
        "SCLChestWidth" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][0] = p[i][0] * gz(p[i][2], 1.26, 0.13) * main_f(m, i);
                if is_arm(m, i) {
                    d[i][0] += m.side[i] * 0.3 * s01((p[i][0].abs() - 0.10) / 0.15);
                }
            }
            d
        }
        "SCLChestDepth" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) {
                    d[i][1] = (p[i][1] - m.ay[i]) * gz(p[i][2], 1.26, 0.13);
                }
            }
            d
        }
        "PBMBreastsSize" => {
            let mut d = zeros(n);
            for (i, di) in d.iter_mut().enumerate() {
                di[1] -= 0.055 * m.bust_w[i];
                di[0] += p[i][0] * gz(p[i][2], 1.29, 0.10) * 0.55 * main_f(m, i);
            }
            d
        }
        "PBMBreastsSmall" => {
            let mut d = zeros(n);
            for (i, di) in d.iter_mut().enumerate() {
                di[1] += 0.050 * m.bust_w[i];
            }
            d
        }
        "PBMBreastsGone" => {
            let mut d = zeros(n);
            for (i, di) in d.iter_mut().enumerate() {
                di[1] += 0.030 * m.bust_w[i];
                di[0] -= 0.012 * m.bust_w[i] * np_sign(p[i][0]);
            }
            d
        }
        "PBMBreastsHeavy" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][1] -= 0.055 * m.bust_w[i];
                d[i][2] -= 0.010 * m.bust_w[i];
                d[i][0] += p[i][0] * gz(p[i][2], 1.29, 0.10) * 0.45 * main_f(m, i);
            }
            d
        }
        "PBMBreastsCleavage" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][0] -= 0.030 * m.bust_w[i] * np_sign(p[i][0]);
                d[i][1] -= 0.025 * m.bust_w[i];
            }
            d
        }
        "PBMBreastsDiameter" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][0] += 0.020 * m.bust_w[i] * np_sign(p[i][0]);
                d[i][1] -= 0.012 * m.bust_w[i];
                d[i][0] += p[i][0] * gz(p[i][2], 1.29, 0.10) * 0.85 * main_f(m, i);
            }
            d
        }
        "PBMBreastsUnderCurve" => {
            let mut d = zeros(n);
            for i in 0..n {
                let w = m.bust_w[i] * (1.0 - s01((p[i][2] - 1.27) / 0.05));
                d[i][1] -= 0.040 * w;
                d[i][2] -= 0.008 * w;
                d[i][0] += p[i][0] * gz(p[i][2], 1.29, 0.10) * 0.50 * main_f(m, i);
            }
            d
        }
        "PBMShouldersSize" => {
            let w = weights(p, |i, v| {
                plateau(v[0].abs(), 0.10, 0.32, 0.05) * arm_f(m, i)
            });
            let mut d = radial(p, m, &w, &[0, 1, 2]);
            let w2 = weights(p, |i, v| 0.5 * gz(v[2], 1.445, 0.06) * main_f(m, i));
            add_into(&mut d, &radial(p, m, &w2, &[0, 1, 2]));
            d
        }
        "PBMUpperArmsSize" => {
            let w = weights(p, |i, v| {
                plateau(v[0].abs(), 0.20, 0.475, 0.045) * arm_f(m, i)
            });
            radial(p, m, &w, &[0, 1, 2])
        }
        "PBMForearmsSize" => {
            let w = weights(p, |i, v| {
                plateau(v[0].abs(), 0.475, 0.735, 0.045) * arm_f(m, i)
            });
            radial(p, m, &w, &[0, 1, 2])
        }
        "PBMThighsSize" => {
            let w = weights(p, |i, v| {
                plateau(v[2], 0.50, 0.90, 0.06) * main_f(m, i) * if v[2] < 0.92 { 1.0 } else { 0.0 }
            });
            radial(p, m, &w, &[0, 1, 2])
        }
        "PBMCalvesSize" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] < 0.55 {
                    d[i][0] = gz(p[i][2], 0.30, 0.13) * (p[i][0] - m.ax[i]);
                }
            }
            d
        }
        "PBMShinsSize" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] < 0.55 {
                    let off = p[i][0] - m.ax[i];
                    d[i][0] = gz(p[i][2], 0.31, 0.10) * off * off.abs() / 0.055;
                }
            }
            d
        }
        "PBMNeckSize" => {
            let w = weights(p, |i, v| gz(v[2], 1.53, 0.055) * main_f(m, i));
            radial(p, m, &w, &[0, 1, 2])
        }
        "PBMStomachDepth" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][1] -= 0.12 * m.front_w[i] * gz(p[i][2], 1.06, 0.085);
            }
            d
        }
        "PBMPregnant" => {
            let mut d = zeros(n);
            for i in 0..n {
                let w = m.front_w[i] * gz(p[i][2], 1.03, 0.115);
                d[i][1] -= 0.14 * w;
                d[i][2] -= 0.014 * w;
            }
            d
        }
        "PBMLoveHandles" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][0] = p[i][0] * gz(p[i][2], 1.10, 0.055) * main_f(m, i);
                let sw = (p[i][0].abs() / 0.15).clamp(0.0, 1.0);
                d[i][0] +=
                    np_sign(p[i][0]) * sw * sw * gz(p[i][2], 1.08, 0.045) * 0.35 * main_f(m, i);
            }
            d
        }
        "PBMLatsSize" => {
            let mut d = zeros(n);
            for i in 0..n {
                d[i][0] =
                    p[i][0] * gz(p[i][2], 1.28, 0.085) * (0.4 + 0.6 * m.back_w[i]) * main_f(m, i);
            }
            d
        }
        "PBMTrapsSize" => {
            let mut d = zeros(n);
            for i in 0..n {
                let side_w = (p[i][0].abs() / 0.17).clamp(0.0, 1.0) * main_f(m, i);
                d[i][0] = p[i][0] * gz(p[i][2], 1.545, 0.045) * 0.9 * main_f(m, i);
                d[i][2] += 0.030 * side_w * gz(p[i][2], 1.465, 0.055);
            }
            d
        }
        "PBMWristSize" => {
            let w = weights(p, |i, v| {
                plateau(v[0].abs(), 0.67, 0.76, 0.03) * arm_f(m, i)
            });
            radial(p, m, &w, &[0, 1, 2])
        }
        "PBMFeetThickness" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] < 0.11 {
                    d[i][2] = 0.055 * s01((p[i][2] - 0.005) / 0.05);
                }
            }
            d
        }
        "PBMFootLengthL" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] < 0.11 && m.side[i] > 0.0 {
                    d[i][1] -= 0.05 * m.front_w[i];
                }
            }
            d
        }
        "PBMFootLengthR" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] < 0.11 && m.side[i] < 0.0 {
                    d[i][1] -= 0.05 * m.front_w[i];
                }
            }
            d
        }
        "PBMHandsThickness" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_arm(m, i) && p[i][0].abs() > 0.735 {
                    d[i][2] = p[i][2] - ARM_Z;
                }
            }
            d
        }
        "PBMSternumDepth" => {
            let mut d = zeros(n);
            for i in 0..n {
                let cw = (1.0 - p[i][0].abs() / 0.055).clamp(0.0, 1.0);
                d[i][1] -= 0.05 * m.front_w[i] * (0.35 + 0.65 * cw) * gz(p[i][2], 1.27, 0.075);
            }
            d
        }
        "PBMHipBoneSize" => {
            let mut d = zeros(n);
            for i in 0..n {
                let g = gz(p[i][2], 1.075, 0.038) * main_f(m, i);
                let sw = (p[i][0].abs() / 0.17).clamp(0.0, 1.0);
                d[i][0] = p[i][0] * g * 0.15 + np_sign(p[i][0]) * sw * g * 0.022;
            }
            d
        }
        "SCLShldrsWidth" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_arm(m, i) {
                    d[i][0] = m.side[i] * (p[i][0].abs() - 0.10).max(0.0) * 0.8;
                }
                d[i][0] += p[i][0] * 0.4 * gz(p[i][2], 1.445, 0.06) * main_f(m, i);
            }
            d
        }
        "PBMKneeBonesSize" => {
            let w = weights(p, |i, v| {
                gz(v[2], 0.51, 0.045) * main_f(m, i) * if v[2] < 0.62 { 1.0 } else { 0.0 }
            });
            let mut d = radial(p, m, &w, &[0, 1, 2]);
            for i in 0..n {
                d[i][1] -= 0.24 * m.front_w[i] * gz(p[i][2], 0.51, 0.04);
            }
            d
        }
        "PBMFeetArch" => {
            let mut d = zeros(n);
            for i in 0..n {
                if is_main(m, i) && p[i][2] < 0.035 {
                    d[i][2] = 0.02 * gz(p[i][1], -0.03, 0.05);
                }
            }
            d
        }
        _ => return None,
    };
    Some(d)
}

/// One parameter's census calibration target: the measured
/// reference effects the derive step calibrates against.
/// Measurements only — no reference geometry.
#[derive(Debug, Clone)]
pub struct CensusTarget {
    /// The reference key's max displacement at slider max.
    pub max_disp: f64,
    /// The reference key's landmark deltas at slider max, by
    /// landmark name.
    pub landmark_delta_at_max: BTreeMap<String, f64>,
}

/// One derived gain, with the builder's calibration note
/// ("" when the signature calibrated directly).
#[derive(Debug, Clone)]
pub struct GainEntry {
    /// Parameter name (one of [`PARAM_ORDER`]).
    pub name: &'static str,
    /// The derived gain.
    pub gain: f64,
    /// Calibration note, in the builder of record's wording.
    pub note: String,
}

/// Derive the 51 gains from census targets: for each
/// parameter, measure the raw rule's signature on this body
/// with the shared landmark instrument and divide the census
/// target by it. `maxdisp`-signature parameters, and
/// landmark parameters whose raw signature is degenerate,
/// calibrate on max displacement instead. Gains clamp to
/// ±30. Errors name the parameter whose target is missing.
pub fn derive_gains(
    p: &[[f64; 3]],
    m: &BabMeta,
    targets: &BTreeMap<String, CensusTarget>,
) -> Result<Vec<GainEntry>, String> {
    let lm0 = landmarks(p, Some(REF_FRAME));
    let mut out = Vec::with_capacity(PARAM_ORDER.len());
    for name in PARAM_ORDER {
        let raw = raw_rule(name, p, m).expect("PARAM_ORDER names are rules of record");
        let target = targets
            .get(name)
            .ok_or_else(|| format!("census target missing for parameter {name}"))?;
        let mut gain: Option<f64> = None;
        let mut note = String::new();
        if let Sig::Lm(lm_name) = sig_of(name).expect("PARAM_ORDER names are in the SIG table") {
            let mut displaced = p.to_vec();
            for (v, d) in displaced.iter_mut().zip(raw.iter()) {
                v[0] += d[0];
                v[1] += d[1];
                v[2] += d[2];
            }
            let dl = landmark_deltas(&lm0, &landmarks(&displaced, Some(REF_FRAME)));
            let raw_sig = dl
                .iter()
                .find(|(k, _)| k == lm_name)
                .map(|(_, v)| *v)
                .unwrap_or(0.0);
            if raw_sig.abs() > SIG_EPSILON {
                let t = target.landmark_delta_at_max.get(lm_name).ok_or_else(|| {
                    format!("census landmark target {lm_name} missing for parameter {name}")
                })?;
                gain = Some(t / raw_sig);
            } else {
                note = "sig-degenerate; maxdisp fallback".to_string();
            }
        }
        let mut gain = match gain {
            Some(g) => g,
            None => {
                let raw_max = max_disp(&raw);
                if raw_max > MAXDISP_EPSILON {
                    target.max_disp / raw_max
                } else {
                    0.0
                }
            }
        };
        if gain.abs() > GAIN_CLAMP {
            note.push_str(" gain-clamped");
            gain = gain.clamp(-GAIN_CLAMP, GAIN_CLAMP);
        }
        out.push(GainEntry { name, gain, note });
    }
    Ok(out)
}

/// Read calibration targets from census bytes: the census
/// of record is the BaB dialect's oracle (B1), so the bytes
/// are hash-verified against [`crate::bab_spec::CENSUS_PIN`]
/// BEFORE any target is read from them — a wrong or mutated
/// census is refused by name, and no target is ever taken
/// from an unverified file. Extracts, per parameter, the
/// reference key's `max_disp` and `landmark_delta_at_max`
/// from `meshes.G3F.shape_keys`.
pub fn targets_from_census(bytes: &[u8]) -> Result<BTreeMap<String, CensusTarget>, String> {
    let digest = Sha256::digest(bytes);
    let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    if actual != crate::bab_spec::CENSUS_PIN {
        return Err(format!(
            "census pin mismatch: expected {}, file hashes to {actual}",
            crate::bab_spec::CENSUS_PIN
        ));
    }
    let doc: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("census is not valid JSON: {e}"))?;
    let keys = doc
        .pointer("/meshes/G3F/shape_keys")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "census carries no meshes.G3F.shape_keys array".to_string())?;
    let mut by_name: BTreeMap<&str, &serde_json::Value> = BTreeMap::new();
    for entry in keys {
        if let Some(name) = entry.get("name").and_then(|v| v.as_str()) {
            by_name.insert(name, entry);
        }
    }
    let mut out = BTreeMap::new();
    for name in PARAM_ORDER {
        let entry = by_name
            .get(name)
            .ok_or_else(|| format!("census shape key missing for parameter {name}"))?;
        let max_disp = entry
            .get("max_disp")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| format!("census max_disp missing for parameter {name}"))?;
        let ldm = entry
            .get("landmark_delta_at_max")
            .and_then(|v| v.as_object())
            .ok_or_else(|| format!("census landmark deltas missing for parameter {name}"))?;
        let mut landmark_delta_at_max = BTreeMap::new();
        for (k, v) in ldm {
            let val = v
                .as_f64()
                .ok_or_else(|| format!("census landmark delta {k} for {name} is not a number"))?;
            landmark_delta_at_max.insert(k.clone(), val);
        }
        out.insert(
            name.to_string(),
            CensusTarget {
                max_disp,
                landmark_delta_at_max,
            },
        );
    }
    Ok(out)
}

/// A completed parameter-layer build: the neutral body, its
/// meta channels, the gains in force, and the calibrated
/// delta fields in [`PARAM_ORDER`] order.
#[derive(Debug, Clone)]
pub struct BabBuild {
    /// The built neutral body (geometry + weight wall).
    pub body: BabBody,
    /// The gains in force, in [`PARAM_ORDER`] order.
    pub gains: Vec<GainEntry>,
    /// The calibrated delta fields (f64), in
    /// [`PARAM_ORDER`] order.
    pub deltas: Vec<Vec<[f64; 3]>>,
}

fn apply_to(body: BabBody, meta: &BabMeta, gains: Vec<GainEntry>) -> BabBuild {
    let p = &body.part.verts;
    let mut deltas = Vec::with_capacity(PARAM_ORDER.len());
    for entry in &gains {
        let raw = raw_rule(entry.name, p, meta).expect("gains name rules of record");
        deltas.push(
            raw.iter()
                .map(|d| [d[0] * entry.gain, d[1] * entry.gain, d[2] * entry.gain])
                .collect(),
        );
    }
    BabBuild {
        body,
        gains,
        deltas,
    }
}

/// Build with gains derived from census targets (the derive
/// path). The caller supplies targets read from the
/// pin-verified census; this function never sees the census
/// file itself.
pub fn build_with_derived(targets: &BTreeMap<String, CensusTarget>) -> Result<BabBuild, String> {
    build_with_derived_s(targets, Sampling::CAGE)
}

/// [`build_with_derived`] at an explicit sampling. Deriving
/// at a non-cage sampling exists so the A4 gate's control
/// (a re-derived 22k gains set) is producible and therefore
/// refusable by its gains hash — it is not a supported
/// calibration path (assessment §A4.0).
pub fn build_with_derived_s(
    targets: &BTreeMap<String, CensusTarget>,
    sampling: Sampling,
) -> Result<BabBuild, String> {
    let (body, meta) = build_bab_body_and_meta_s(&BabTables::of_record(), sampling);
    let gains = derive_gains(&body.part.verts, &meta, targets)?;
    Ok(apply_to(body, &meta, gains))
}

/// Build with frozen gains (the apply path): the gain map
/// must name exactly the 51 parameters — a missing or
/// unknown name is refused by name. No census is read.
pub fn build_with_gains(gains: &BTreeMap<String, f64>) -> Result<BabBuild, String> {
    for name in PARAM_ORDER {
        if !gains.contains_key(name) {
            return Err(format!("frozen gain missing for parameter {name}"));
        }
    }
    for name in gains.keys() {
        if !PARAM_ORDER.contains(&name.as_str()) {
            return Err(format!("frozen gain names unknown parameter {name}"));
        }
    }
    let entries: Vec<GainEntry> = PARAM_ORDER
        .iter()
        .map(|name| GainEntry {
            name,
            gain: gains[*name],
            note: String::new(),
        })
        .collect();
    let (body, meta) = build_bab_body_and_meta(&BabTables::of_record());
    Ok(apply_to(body, &meta, entries))
}

/// [`build_with_gains`] at an explicit sampling: the A4
/// route — frozen cage gains applied at the d22k profile.
pub fn build_with_gains_s(
    gains: &BTreeMap<String, f64>,
    sampling: Sampling,
) -> Result<BabBuild, String> {
    for name in PARAM_ORDER {
        if !gains.contains_key(name) {
            return Err(format!("frozen gain missing for parameter {name}"));
        }
    }
    for name in gains.keys() {
        if !PARAM_ORDER.contains(&name.as_str()) {
            return Err(format!("frozen gain names unknown parameter {name}"));
        }
    }
    let entries: Vec<GainEntry> = PARAM_ORDER
        .iter()
        .map(|name| GainEntry {
            name,
            gain: gains[*name],
            note: String::new(),
        })
        .collect();
    let (body, meta) = build_bab_body_and_meta_s(&BabTables::of_record(), sampling);
    Ok(apply_to(body, &meta, entries))
}

/// The gains hash of record (assessment §A4.0): sha256 over
/// the 51 (name, gain) pairs in [`PARAM_ORDER`], name bytes
/// then the gain's f64 little-endian bytes. The A4 gate
/// admits a 22k build only when its hash equals the frozen
/// cage derive's hash — a gains set re-derived at 22k
/// necessarily differs and is refused by this hash.
pub fn gains_hash(build: &BabBuild) -> String {
    let mut h = Sha256::new();
    for entry in &build.gains {
        h.update(entry.name.as_bytes());
        h.update(entry.gain.to_le_bytes());
    }
    let digest = h.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The full-build measurement dump (`BABPDUMP1`, absorption
/// record §A2.0): counts, basis f64, the 51 deltas as f32 in
/// [`PARAM_ORDER`] order, names, top-3 weight view, faces
/// (−1-padded to 4), uv, the full weight wall, and the bone
/// head/tail table — all little-endian.
pub fn param_dump_bytes(build: &BabBuild) -> Vec<u8> {
    let part = &build.body.part;
    let n = part.verts.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"BABPDUMP1");
    out.extend_from_slice(&(n as u32).to_le_bytes());
    out.extend_from_slice(&(part.faces.len() as u32).to_le_bytes());
    out.extend_from_slice(&(PARAM_ORDER.len() as u32).to_le_bytes());
    for v in &part.verts {
        for c in v {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    for delta in &build.deltas {
        for d in delta {
            for c in d {
                out.extend_from_slice(&(*c as f32).to_le_bytes());
            }
        }
    }
    for name in PARAM_ORDER {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
    }
    for row in &build.body.wall {
        let (widx, _) = top3(row);
        for idx in widx {
            out.extend_from_slice(&idx.to_le_bytes());
        }
    }
    for row in &build.body.wall {
        let (_, wval) = top3(row);
        for val in wval {
            out.extend_from_slice(&val.to_le_bytes());
        }
    }
    for face in &part.faces {
        let mut padded = [-1i32; 4];
        for (i, idx) in face.indices.iter().enumerate() {
            padded[i] = *idx as i32;
        }
        for cell in padded {
            out.extend_from_slice(&cell.to_le_bytes());
        }
    }
    for uv in &part.uvs {
        for c in uv {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    for row in &build.body.wall {
        for w in row {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    for (_, _, head, tail) in &BONE_TABLE {
        for c in head.iter().chain(tail.iter()) {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    out
}

/// The builder's content hash, formula of record: sha256
/// over basis f64 ‖ deltas f32 (dump order) ‖ wval f32 ‖
/// faces i32 (−1-padded), each array in C order. Computed
/// over this build's own arrays; the hash is per
/// implementation and per sampling, and the Rust build's
/// hash does not claim the Python builder's.
pub fn content_hash(build: &BabBuild) -> String {
    let part = &build.body.part;
    let mut h = Sha256::new();
    for v in &part.verts {
        for c in v {
            h.update(c.to_le_bytes());
        }
    }
    for delta in &build.deltas {
        for d in delta {
            for c in d {
                h.update((*c as f32).to_le_bytes());
            }
        }
    }
    for row in &build.body.wall {
        let (_, wval) = top3(row);
        for val in wval {
            h.update(val.to_le_bytes());
        }
    }
    for face in &part.faces {
        let mut padded = [-1i32; 4];
        for (i, idx) in face.indices.iter().enumerate() {
            padded[i] = *idx as i32;
        }
        for cell in padded {
            h.update(cell.to_le_bytes());
        }
    }
    let digest = h.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bab_spec::SIG_TABLE;

    fn synthetic_meta() -> (Vec<[f64; 3]>, BabMeta) {
        // Three verts: a main-loft vert, a left-arm vert, a
        // centre vert.
        let p = vec![[0.10, -0.05, 0.30], [0.30, 0.02, 1.445], [0.0, 0.0, 0.50]];
        let m = BabMeta {
            part: vec![0, 1, 0],
            side: vec![1.0, 1.0, 0.0],
            ax: vec![0.09, 0.30, 0.0],
            ay: vec![0.0, 0.0, 0.0],
            bsec: vec![0.06, 0.05, 0.06],
            front_w: vec![0.5, 0.0, 0.0],
            back_w: vec![0.25, 0.0, 0.0],
            bust_w: vec![0.75, 0.0, 0.0],
            glute_w: vec![0.5, 0.0, 0.0],
            u: vec![0.0; 3],
            v: vec![0.0; 3],
        };
        (p, m)
    }

    #[test]
    fn param_order_is_the_sig_table_set() {
        assert_eq!(PARAM_ORDER.len(), 51);
        let mut names: Vec<&str> = PARAM_ORDER.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 51, "PARAM_ORDER has duplicates");
        for (name, _) in SIG_TABLE {
            assert!(PARAM_ORDER.contains(name), "missing {name}");
            assert!(sig_of(name).is_some());
        }
    }

    #[test]
    fn bone_table_names_match_the_wall_order() {
        for (i, (name, _, _, _)) in BONE_TABLE.iter().enumerate() {
            assert_eq!(*name, crate::bab_geometry::BONE_NAMES[i]);
        }
    }

    #[test]
    fn every_param_order_name_is_a_rule() {
        let (body, meta) = build_bab_body_and_meta(&BabTables::of_record());
        for name in PARAM_ORDER {
            let raw = raw_rule(name, &body.part.verts, &meta).expect(name);
            assert_eq!(raw.len(), body.part.verts.len());
        }
        assert!(raw_rule("PBMNoSuchParameter", &body.part.verts, &meta).is_none());
    }

    #[test]
    fn fbm_height_raw_is_the_z_column() {
        let (p, m) = synthetic_meta();
        let d = raw_rule("FBMHeight", &p, &m).expect("rule");
        for i in 0..3 {
            assert_eq!(d[i], [0.0, 0.0, p[i][2]]);
        }
    }

    #[test]
    fn legs_length_arm_constant() {
        let (p, m) = synthetic_meta();
        let d = raw_rule("PBMLegsLength", &p, &m).expect("rule");
        let arm_const = 0.805 * 0.55 + (ARM_Z - 0.90) * 0.30;
        assert!((d[1][2] - arm_const).abs() < 1e-15);
        // Main vert below the hip hinge: f = z - 0.095.
        assert!((d[0][2] - (0.30 - 0.095)).abs() < 1e-15);
    }

    #[test]
    fn radial_arm_form_moves_in_yz_only() {
        let (p, m) = synthetic_meta();
        let d = raw_rule("FBMThin", &p, &m).expect("rule");
        // Arm vert at gain-1 radial weight 1: (0, y, z - ARM_Z).
        assert_eq!(d[1], [0.0, 0.02, 0.0]);
        // Main vert: ((x - ax), (y - ay), 0).
        assert!((d[0][0] - 0.01).abs() < 1e-15);
        assert!((d[0][1] - (-0.05)).abs() < 1e-15);
        assert_eq!(d[0][2], 0.0);
    }

    fn all_targets(fill_sig: f64, fill_max: f64) -> BTreeMap<String, CensusTarget> {
        let mut out = BTreeMap::new();
        for name in PARAM_ORDER {
            let mut ldm = BTreeMap::new();
            for (_, sig) in SIG_TABLE {
                if let Sig::Lm(lm) = sig {
                    ldm.insert(lm.to_string(), fill_sig);
                }
            }
            out.insert(
                name.to_string(),
                CensusTarget {
                    max_disp: fill_max,
                    landmark_delta_at_max: ldm,
                },
            );
        }
        out
    }

    #[test]
    fn derive_scales_to_the_target() {
        let (body, meta) = build_bab_body_and_meta(&BabTables::of_record());
        let p = &body.part.verts;
        // FBMHeight's raw signature, measured by the instrument.
        let raw = raw_rule("FBMHeight", p, &meta).expect("rule");
        let mut displaced = p.clone();
        for (v, d) in displaced.iter_mut().zip(raw.iter()) {
            v[2] += d[2];
        }
        let lm0 = landmarks(p, Some(REF_FRAME));
        let dl = landmark_deltas(&lm0, &landmarks(&displaced, Some(REF_FRAME)));
        let raw_sig = dl
            .iter()
            .find(|(k, _)| k == "height")
            .map(|(_, v)| *v)
            .unwrap();
        let mut targets = all_targets(0.01, 0.05);
        targets
            .get_mut("FBMHeight")
            .unwrap()
            .landmark_delta_at_max
            .insert("height".to_string(), 2.0 * raw_sig);
        let gains = derive_gains(p, &meta, &targets).expect("derive");
        let entry = gains.iter().find(|g| g.name == "FBMHeight").unwrap();
        assert!((entry.gain - 2.0).abs() < 1e-9, "gain {}", entry.gain);
        assert!(entry.note.is_empty());
    }

    #[test]
    fn derive_maxdisp_fallback_and_clamp() {
        let (body, meta) = build_bab_body_and_meta(&BabTables::of_record());
        let p = &body.part.verts;
        let raw = raw_rule("PBMFeetArch", p, &meta).expect("rule");
        let raw_max = max_disp(&raw);
        let mut targets = all_targets(0.01, 0.05);
        targets.get_mut("PBMFeetArch").unwrap().max_disp = 3.0 * raw_max;
        let gains = derive_gains(p, &meta, &targets).expect("derive");
        let entry = gains.iter().find(|g| g.name == "PBMFeetArch").unwrap();
        assert!((entry.gain - 3.0).abs() < 1e-9, "gain {}", entry.gain);
        // An absurd target clamps at 30 with the builder's note.
        targets.get_mut("PBMFeetArch").unwrap().max_disp = 1.0e6 * raw_max;
        let gains = derive_gains(p, &meta, &targets).expect("derive");
        let entry = gains.iter().find(|g| g.name == "PBMFeetArch").unwrap();
        assert_eq!(entry.gain, 30.0);
        assert!(entry.note.contains("gain-clamped"), "note {:?}", entry.note);
    }

    #[test]
    fn derive_refuses_a_missing_target_by_name() {
        let (body, meta) = build_bab_body_and_meta(&BabTables::of_record());
        let mut targets = all_targets(0.01, 0.05);
        targets.remove("PBMNeckSize");
        let err = derive_gains(&body.part.verts, &meta, &targets).unwrap_err();
        assert!(err.contains("PBMNeckSize"), "error {err}");
    }

    #[test]
    fn apply_with_derived_gains_reproduces_the_dump() {
        let targets = all_targets(0.01, 0.05);
        let derived = build_with_derived(&targets).expect("derive build");
        let frozen: BTreeMap<String, f64> = derived
            .gains
            .iter()
            .map(|g| (g.name.to_string(), g.gain))
            .collect();
        let applied = build_with_gains(&frozen).expect("apply build");
        assert_eq!(param_dump_bytes(&derived), param_dump_bytes(&applied));
        assert_eq!(content_hash(&derived), content_hash(&applied));
    }

    #[test]
    fn apply_refuses_missing_and_unknown_gains() {
        let targets = all_targets(0.01, 0.05);
        let derived = build_with_derived(&targets).expect("derive build");
        let mut frozen: BTreeMap<String, f64> = derived
            .gains
            .iter()
            .map(|g| (g.name.to_string(), g.gain))
            .collect();
        frozen.remove("FBMThin");
        let err = build_with_gains(&frozen).unwrap_err();
        assert!(err.contains("FBMThin"), "error {err}");
        let mut frozen: BTreeMap<String, f64> = derived
            .gains
            .iter()
            .map(|g| (g.name.to_string(), g.gain))
            .collect();
        frozen.insert("PBMBogus".to_string(), 1.0);
        let err = build_with_gains(&frozen).unwrap_err();
        assert!(err.contains("PBMBogus"), "error {err}");
    }
}
