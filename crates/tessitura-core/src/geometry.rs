//! Host geometry core (DESIGN §2 stages 2–4): lofts, tubes, weight fields,
//! and the part builders whose behaviour was re-derived from the oracle
//! dumps (tessitura-t1 seat). Every constant below is a measured value of
//! the reference builder's contract, with the dump evidence named in the
//! T1 record. Nothing here is transliterated code: the formulas were
//! fitted against the dumps and verified to the readings in §2.1.

use crate::part::Part;
use serde_json::Value;
use std::f64::consts::TAU;

pub const SPINE_CHAIN: [&str; 6] = [
    "mixamorig:Hips",
    "mixamorig:Spine",
    "mixamorig:Spine1",
    "mixamorig:Spine2",
    "mixamorig:Neck",
    "mixamorig:Head",
];

/// Window centres (template metres) of the five spine transitions; the
/// centre scales with the spec's z-scale, the width is an absolute
/// 0.05 m, and the blend curve is the cubic smoothstep. Measured from the
/// heir/sadie/katya dumps: centre = alpha * ZS exactly at all 15
/// transition/spec pairs.
pub const SPINE_ALPHA: [f64; 5] = [0.98, 1.10, 1.22, 1.42, 1.475];
pub const SPINE_WIDTH: f64 = 0.05;

pub fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    3.0 * u * u - 2.0 * u * u * u
}

fn transition(z: f64, centre: f64) -> f64 {
    smoothstep((z - (centre - SPINE_WIDTH / 2.0)) / SPINE_WIDTH)
}

/// The torso weight field: a top-down cascade along the spine chain.
/// Each bone's final weight is its own transition share times the
/// product of (1 - T) of every transition above it. Verified against
/// the dumps to <= 2e-6 per weight (the reference's own f32 dust).
pub fn torso_weights(z: f64, zs: f64) -> Vec<(String, f64)> {
    let t: Vec<f64> = (0..5).map(|i| transition(z, SPINE_ALPHA[i] * zs)).collect();
    let mut w = [0.0; 6];
    w[5] = t[4];
    w[4] = (1.0 - t[4]) * t[3];
    w[3] = (1.0 - t[4]) * (1.0 - t[3]) * t[2];
    w[2] = (1.0 - t[4]) * (1.0 - t[3]) * (1.0 - t[2]) * t[1];
    w[1] = (1.0 - t[4]) * (1.0 - t[3]) * (1.0 - t[2]) * (1.0 - t[1]) * t[0];
    w[0] = (1.0 - t[4]) * (1.0 - t[3]) * (1.0 - t[2]) * (1.0 - t[1]) * (1.0 - t[0]);
    SPINE_CHAIN
        .iter()
        .zip(w.iter())
        .filter(|(_, v)| **v > 0.0)
        .map(|(n, v)| (n.to_string(), *v))
        .collect()
}

// ---------- spec accessors (scaled spec JSON) ----------

pub fn f64_at(spec: &Value, key: &str) -> f64 {
    spec.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn sections(spec: &Value, key: &str) -> Vec<[f64; 4]> {
    spec.get(key)
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|r| {
                    let a = r.as_array().expect("section row");
                    [
                        a[0].as_f64().unwrap_or(0.0),
                        a[1].as_f64().unwrap_or(0.0),
                        a[2].as_f64().unwrap_or(0.0),
                        a[3].as_f64().unwrap_or(0.0),
                    ]
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn z_scale(spec: &Value) -> f64 {
    spec.get("z_scale").and_then(Value::as_f64).unwrap_or(1.0)
}

/// The spec's radial scale. `scale_spec` leaves the scale factors
/// themselves unscaled, so the template frame is recovered by
/// dividing them out of the scaled spec.
pub fn radial_scale(spec: &Value) -> f64 {
    spec.get("radial_scale")
        .and_then(Value::as_f64)
        .unwrap_or(1.0)
}

/// One loft band between ring `r` (base a) and ring `r+1` (base b):
/// triangles (a, b+1, b) and (a, a+1, b+1) with wraparound.
fn band(part: &mut Part, a0: usize, b0: usize, n: usize, mat: &str) {
    for k in 0..n {
        let a = a0 + k;
        let a1 = a0 + (k + 1) % n;
        let b = b0 + k;
        let b1 = b0 + (k + 1) % n;
        part.add_face(vec![a as u32, b1 as u32, b as u32], mat);
        part.add_face(vec![a as u32, a1 as u32, b1 as u32], mat);
    }
}

/// Cap fan over ring 0: faces (cap, k+1, k).
fn cap_fan(part: &mut Part, cap: usize, ring0: usize, n: usize, mat: &str) {
    for k in 0..n {
        part.add_face(
            vec![cap as u32, (ring0 + (k + 1) % n) as u32, (ring0 + k) as u32],
            mat,
        );
    }
}

// ---------- stage: torso ----------

pub const TORSO_RING: usize = 24;

/// build_torso: 12-section ellipse loft (eccentric-angle rings), the
/// bust displacement field, a top cap centre at ring0 z - 0.008, spine
/// cascade weights, u = k/24, v = 0.1 * ring.
pub fn build_torso(spec: &Value) -> Part {
    let secs = sections(spec, "torso_sections");
    let bust = spec.get("bust").cloned().unwrap_or(Value::Null);
    let (amp, sigma, bz) = (
        f64_at(&bust, "amp"),
        f64_at(&bust, "sigma"),
        f64_at(&bust, "z"),
    );
    let zs = z_scale(spec);
    let mut part = Part::new("torso");
    let denom = 2.0 * sigma * sigma;
    for (ri, row) in secs.iter().enumerate() {
        let (z, rx, ry, off) = (row[0], row[1], row[2], row[3]);
        let w = torso_weights(z, zs);
        for k in 0..TORSO_RING {
            let t = TAU * k as f64 / TORSO_RING as f64;
            let ex = rx * t.cos();
            let ey = ry * t.sin() + off;
            let mut dy = 0.0;
            if ey < 0.0 {
                let f = (ey * ey) / (ex * ex + ey * ey);
                dy = amp * (-((z - bz) * (z - bz)) / denom).exp() * f;
            }
            part.add_vert(
                [ex, ey - dy, z],
                "SKIN",
                w.clone(),
                [k as f64 / 24.0, 0.1 * ri as f64],
            );
        }
    }
    for r in 0..secs.len() - 1 {
        band(
            &mut part,
            r * TORSO_RING,
            (r + 1) * TORSO_RING,
            TORSO_RING,
            "Skin",
        );
    }
    let cap_z = secs[0][0] - 0.008;
    let w0 = torso_weights(secs[0][0], zs);
    let cap = part.add_vert([0.0, 0.0, cap_z], "SKIN", w0, [0.5, 0.0]);
    cap_fan(&mut part, cap as usize, 0, TORSO_RING, "Skin");
    part
}

// ---------- stage: pelvis + legs ----------

// Class W pelvis/leg weight fields, DERIVED (R1 exit, 2026-12-05):
// the generating laws recovered from the reference builders of record
// (R1A-LAWS.json) replace the adopted per-ring constants in the build
// path. The adopted constants survive only as gate evidence in the
// test module below. Inputs are position z and the spec's z-scale
// only - no ring ordinal, vertex ordinal, or zone population.
pub const LEG_HIP_WINDOW: (f64, f64) = (0.80, 0.88);
pub const LEG_KNEE_WINDOW: (f64, f64) = (0.42, 0.55);
pub const LEG_ANKLE_WINDOW: (f64, f64) = (0.08, 0.17);
pub const PELVIS_GATE_WINDOW: (f64, f64) = (0.80, 0.86);

fn sstep(a: f64, b: f64, x: f64) -> f64 {
    smoothstep((x - a) / (b - a))
}

/// The leg weight field w_leg(z): a cascade of three cubic-smoothstep
/// windows (hip, knee, ankle). Entries <= 1e-4 are dropped, per the
/// generating law. Bone order: Hips, UpLeg, Leg, Foot.
pub fn leg_weights(z: f64, zs: f64, up: &str, lg: &str, ft: &str) -> Vec<(String, f64)> {
    let f_hip = sstep(LEG_HIP_WINDOW.0 * zs, LEG_HIP_WINDOW.1 * zs, z);
    let f_leg = sstep(LEG_KNEE_WINDOW.0 * zs, LEG_KNEE_WINDOW.1 * zs, z);
    let f_foot = 1.0 - sstep(LEG_ANKLE_WINDOW.0 * zs, LEG_ANKLE_WINDOW.1 * zs, z);
    let raw = [
        ("mixamorig:Hips".to_string(), f_hip),
        (up.to_string(), (1.0 - f_hip) * f_leg),
        (lg.to_string(), (1.0 - f_hip) * (1.0 - f_leg) * (1.0 - f_foot)),
        (ft.to_string(), (1.0 - f_hip) * (1.0 - f_leg) * f_foot),
    ];
    raw.into_iter().filter(|(_, v)| *v > 1e-4).collect()
}

/// The pelvis ring weight field: at and above the gate window's top
/// edge, the torso cascade; below it, Hips takes the gate value f
/// outright and every w_leg bone except Hips is scaled by (1 - f)
/// (the pair is not a partition of unity, by construction of the
/// generating law - reproduced as-is).
pub fn pelvis_weights(z: f64, zs: f64, up: &str) -> Vec<(String, f64)> {
    if z >= PELVIS_GATE_WINDOW.1 * zs {
        return torso_weights(z, zs);
    }
    let f = sstep(PELVIS_GATE_WINDOW.0 * zs, PELVIS_GATE_WINDOW.1 * zs, z);
    let mut out: Vec<(String, f64)> = Vec::new();
    if f > 1e-4 {
        out.push(("mixamorig:Hips".to_string(), f));
    }
    // w_leg's sided bones for this vertex's side: recover them from
    // the caller's UpLeg name by rebuilding the sided triple.
    let side = if up.contains("Left") { "Left" } else { "Right" };
    let lg = format!("mixamorig:{side}Leg");
    let ft = format!("mixamorig:{side}Foot");
    for (bone, w) in leg_weights(z, zs, up, &lg, &ft) {
        if bone == "mixamorig:Hips" {
            continue;
        }
        let v = w * (1.0 - f);
        if v > 1e-4 {
            out.push((bone, v));
        }
    }
    out
}

fn side_bone(side: f64, left: &str, right: &str) -> String {
    if side > 0.0 {
        left.to_string()
    } else {
        right.to_string()
    }
}

/// build_pelvis_legs: pelvis ellipse loft (7 x 24) with a top cap, then
/// two leg tubes (13 x ring_segments) centred at (+/-hip_x, yoff, z),
/// each closed by a toe cap centre. Pelvis and leg ring weights are
/// the derived z-fields (`pelvis_weights` / `leg_weights`), sided by
/// the sign of x.
pub fn build_pelvis_legs(spec: &Value) -> Part {
    let secs = sections(spec, "pelvis_sections");
    let leg = spec.get("leg").cloned().unwrap_or(Value::Null);
    let leg_secs = sections(&leg, "sections");
    let hip_x = f64_at(&leg, "hip_x");
    let ring_n = leg
        .get("ring_segments")
        .and_then(Value::as_u64)
        .unwrap_or(16) as usize;
    let toe = leg.get("toe_cap").and_then(Value::as_array);
    let toe_dz = toe
        .map(|t| t[0].as_f64().unwrap_or(0.0) / 2.0)
        .unwrap_or(0.0);
    let leg_mat = spec
        .get("leg_mat")
        .and_then(Value::as_str)
        .unwrap_or("Skin")
        .to_string();
    let zs = z_scale(spec);
    let mut part = Part::new("pelvis");
    // pelvis rings
    for (ri, row) in secs.iter().enumerate() {
        let (z, rx, ry, off) = (row[0], row[1], row[2], row[3]);
        for k in 0..TORSO_RING {
            let t = TAU * k as f64 / TORSO_RING as f64;
            let ex = rx * t.cos();
            let ey = ry * t.sin() + off;
            let up = side_bone(ex, "mixamorig:LeftUpLeg", "mixamorig:RightUpLeg");
            let w: Vec<(String, f64)> = pelvis_weights(z, zs, &up);
            part.add_vert([ex, ey, z], "SKIN", w, [k as f64 / 24.0, 0.1 * ri as f64]);
        }
    }
    for r in 0..secs.len() - 1 {
        band(
            &mut part,
            r * TORSO_RING,
            (r + 1) * TORSO_RING,
            TORSO_RING,
            &leg_mat,
        );
    }
    let w0 = torso_weights(secs[0][0], zs);
    let cap = part.add_vert([0.0, 0.0, secs[0][0] - 0.008], "SKIN", w0, [0.5, 0.0]);
    cap_fan(&mut part, cap as usize, 0, TORSO_RING, &leg_mat);
    // legs
    for side in [1.0_f64, -1.0_f64] {
        let base = part.verts.len();
        let up = side_bone(side, "mixamorig:LeftUpLeg", "mixamorig:RightUpLeg");
        let lg = side_bone(side, "mixamorig:LeftLeg", "mixamorig:RightLeg");
        let ft = side_bone(side, "mixamorig:LeftFoot", "mixamorig:RightFoot");
        let tb = side_bone(side, "mixamorig:LeftToeBase", "mixamorig:RightToeBase");
        for (ri, row) in leg_secs.iter().enumerate() {
            let (z, rx, ry, off) = (row[0], row[1], row[2], row[3]);
            let w: Vec<(String, f64)> = if ri == leg_secs.len() - 1 {
                // The toe ring: the builder's toe rule (Foot share
                // split Foot 0.4 / ToeBase 0.6), a position rule of
                // the generating builder, kept as construction.
                vec![(ft.clone(), 0.4), (tb.clone(), 0.6)]
            } else {
                leg_weights(z, zs, &up, &lg, &ft)
            };
            for k in 0..ring_n {
                let t = TAU * k as f64 / ring_n as f64;
                let x = side * hip_x + rx * t.cos();
                let y = ry * t.sin() + off;
                // The toe ring (last section) is split by its local y:
                // verts above the ring centre take the Foot bone
                // whole; the rest take the Foot/ToeBase blend.
                let wk = if ri == leg_secs.len() - 1 && (1..ring_n / 2).contains(&k) {
                    vec![(ft.clone(), 1.0)]
                } else {
                    w.clone()
                };
                part.add_vert(
                    [x, y, z],
                    "SKIN",
                    wk,
                    [k as f64 / ring_n as f64, 0.1 * ri as f64],
                );
            }
        }
        for r in 0..leg_secs.len() - 1 {
            let mat = match r {
                0..=9 => leg_mat.as_str(),
                10 => "Skin",
                _ => "Shoe",
            };
            band(
                &mut part,
                base + r * ring_n,
                base + (r + 1) * ring_n,
                ring_n,
                mat,
            );
        }
        let last = leg_secs[leg_secs.len() - 1];
        let cap = part.add_vert(
            [side * hip_x, last[3], last[0] + toe_dz],
            "SKIN",
            vec![(ft.clone(), 0.4), (tb.clone(), 0.6)],
            [0.5, 1.0],
        );
        let ring0 = base + (leg_secs.len() - 1) * ring_n;
        // toe fan: faces (cap, ring_start + k, ring_start + k + 1) per dump
        for k in 0..ring_n {
            let a = ring0 + k;
            let a1 = ring0 + (k + 1) % ring_n;
            part.add_face(vec![cap as u32, a as u32, a1 as u32], "Shoe");
        }
    }
    part
}

// ---------- stage: arm ----------

// Per-ring weight table of the arm tube (measured from the dumps;
// identical across specs of record).
const ARM_W: [&[(&str, f64)]; 8] = [
    &[("Spine2", 0.5), ("Shoulder", 0.5)],
    &[("Shoulder", 0.45), ("Arm", 0.55)],
    &[("Arm", 1.0)],
    &[("Arm", 0.55), ("ForeArm", 0.45)],
    &[("ForeArm", 1.0)],
    &[("ForeArm", 1.0)],
    &[("ForeArm", 0.8), ("Hand", 0.2)],
    &[("ForeArm", 0.45), ("Hand", 0.55)],
];

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn norm(a: [f64; 3]) -> [f64; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// build_arm: a circular tube along shoulder -> elbow -> wrist.
/// Rings sit at t = 0, 1/3, 2/3, 1 on the first segment and
/// t = 0, 1/4, 1/2, 3/4, 1 on the second (elbow shared), with the
/// spec's eight radii. A cap centre closes the shoulder end, pushed
/// 0.004 m back along the first segment. Faces are quads. Returns
/// (part, wrist ring indices, wrist position).
pub fn build_arm(spec: &Value, sign: f64) -> (Part, Vec<usize>, [f64; 3]) {
    let arm = spec.get("arm").cloned().unwrap_or(Value::Null);
    let pt = |key: &str| -> [f64; 3] {
        let a = arm.get(key).and_then(Value::as_array).expect("arm point");
        [
            sign * a[0].as_f64().unwrap_or(0.0),
            a[1].as_f64().unwrap_or(0.0),
            a[2].as_f64().unwrap_or(0.0),
        ]
    };
    let shoulder = pt("shoulder");
    let elbow = pt("elbow");
    let wrist = pt("wrist");
    let radii: Vec<f64> = arm
        .get("radii")
        .and_then(Value::as_array)
        .map(|r| r.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
        .unwrap_or_default();
    let ring_n = arm
        .get("ring_segments")
        .and_then(Value::as_u64)
        .unwrap_or(12) as usize;
    let side = if sign > 0.0 { "Left" } else { "Right" };
    let bone = |short: &str| -> String {
        match short {
            "Spine2" => "mixamorig:Spine2".to_string(),
            other => format!("mixamorig:{side}{other}"),
        }
    };
    // Ring centres on the two segments; ring frame directions are
    // central differences of the centres (end rings take the single
    // available difference) — measured from the dumps: the elbow
    // ring's frame follows the centre difference across the joint,
    // not either segment direction.
    let mut centres: Vec<[f64; 3]> = Vec::new();
    for i in 0..4 {
        let t = i as f64 / 3.0;
        centres.push([
            shoulder[0] + (elbow[0] - shoulder[0]) * t,
            shoulder[1] + (elbow[1] - shoulder[1]) * t,
            shoulder[2] + (elbow[2] - shoulder[2]) * t,
        ]);
    }
    for i in 1..5 {
        let t = i as f64 / 4.0;
        centres.push([
            elbow[0] + (wrist[0] - elbow[0]) * t,
            elbow[1] + (wrist[1] - elbow[1]) * t,
            elbow[2] + (wrist[2] - elbow[2]) * t,
        ]);
    }
    let n_rings = centres.len();
    let mut dirs: Vec<[f64; 3]> = Vec::new();
    for i in 0..n_rings {
        let lo = if i == 0 { 0 } else { i - 1 };
        let hi = if i + 1 >= n_rings { n_rings - 1 } else { i + 1 };
        dirs.push(norm(sub(centres[hi], centres[lo])));
    }
    let mut part = Part::new("arm");
    for (ri, c) in centres.iter().enumerate() {
        let d = dirs[ri];
        // frame: u = the +X axis projected onto the ring plane
        // (Gram-Schmidt), measured from the dumps; v completes it.
        let refer = [1.0, 0.0, 0.0];
        let dot = refer[0] * d[0] + refer[1] * d[1] + refer[2] * d[2];
        let u = norm([
            refer[0] - dot * d[0],
            refer[1] - dot * d[1],
            refer[2] - dot * d[2],
        ]);
        let v = cross(d, u);
        let w: Vec<(String, f64)> = ARM_W[ri].iter().map(|(b, val)| (bone(b), *val)).collect();
        for k in 0..ring_n {
            let t = TAU * k as f64 / ring_n as f64;
            let off = [
                (u[0] * t.cos() + v[0] * t.sin()) * radii[ri],
                (u[1] * t.cos() + v[1] * t.sin()) * radii[ri],
                (u[2] * t.cos() + v[2] * t.sin()) * radii[ri],
            ];
            part.add_vert(
                [c[0] + off[0], c[1] + off[1], c[2] + off[2]],
                "SKIN",
                w.clone(),
                [k as f64 / ring_n as f64, 0.1 * ri as f64],
            );
        }
    }
    for r in 0..7 {
        for k in 0..ring_n {
            let a = r * ring_n + k;
            let a1 = r * ring_n + (k + 1) % ring_n;
            let b = (r + 1) * ring_n + k;
            let b1 = (r + 1) * ring_n + (k + 1) % ring_n;
            part.add_face(vec![a as u32, a1 as u32, b1 as u32, b as u32], "Skin");
        }
    }
    let d0 = dirs[0];
    let cap_c = [
        shoulder[0] - d0[0] * 0.004,
        shoulder[1] - d0[1] * 0.004,
        shoulder[2] - d0[2] * 0.004,
    ];
    let w0: Vec<(String, f64)> = ARM_W[0].iter().map(|(b, val)| (bone(b), *val)).collect();
    let cap = part.add_vert(cap_c, "SKIN", w0, [0.5, 0.0]);
    for k in 0..ring_n {
        part.add_face(vec![cap, ((k + 1) % ring_n) as u32, k as u32], "Skin");
    }
    let wrist_ring: Vec<usize> = (7 * ring_n..8 * ring_n).collect();
    (part, wrist_ring, wrist)
}

// ---------- stage: head loft ----------

// Neck->Head blend, DERIVED (R1 exit, 2026-12-05): the closed-form
// z-law recovered in R1B-LAWS.json replaces the adopted per-ring
// table in the build path. The adopted constants survive only as
// gate evidence in the test module below. Sole input: the ring's
// template-frame z. The law's clamped plateaus reproduce the old
// ring-0 explicit pair (Neck 1.0 / Head 0.0) and the rings-5+
// Head-alone form.
pub const HEAD_W_A: f64 = 1.458;
pub const HEAD_W_B: f64 = 1.500;

pub fn head_ring_head_w(z_t: f64) -> f64 {
    smoothstep((z_t - HEAD_W_A) / (HEAD_W_B - HEAD_W_A))
}

/// Landmark form of head-loft zone assignment (R2b, adopted:
/// it reproduces the dumps' native assignment EXACTLY on all
/// four O4 specs — see fieldcheck::zone_gate). Zone windows
/// are functions of the spec's own landmark positions and
/// section rings (spec data, resolution-independent), applied
/// to the vert's final (displaced) position in the scaled
/// frame. This is the generating rule of the reference
/// builders (fleet "zone cure", 2026-11-27): the two section
/// rings bracketing mouth_z are the lips; the rings from the
/// highest ring below the eye line upward carry the lids,
/// split at the eye line. It replaces the former (ring, k)
/// window table, which was the template form of this rule
/// and mis-assigned at perturbed ring counts (R0 §2).
///
/// Thresholds (metres, scaled frame) are the builders' own:
/// lid x-halfwidth 0.022 about ±eye_x, front y < -0.038;
/// lip |x| <= 0.021, front y < -0.040, z within the bracketing
/// rings (each widened by 0.001); the eye-line split and the
/// lid lower bound carry the same 0.001 tolerance.
pub fn head_zone_landmark(
    pos: [f64; 3],
    eye_x: f64,
    eye_z: f64,
    mouth_z: f64,
    section_zs: &[f64],
) -> &'static str {
    let mlo = section_zs
        .iter()
        .copied()
        .filter(|z| *z < mouth_z)
        .fold(f64::NEG_INFINITY, f64::max);
    let mhi = section_zs
        .iter()
        .copied()
        .filter(|z| *z > mouth_z)
        .fold(f64::INFINITY, f64::min);
    let elo = section_zs
        .iter()
        .copied()
        .filter(|z| *z < eye_z - 0.001)
        .fold(f64::NEG_INFINITY, f64::max);
    let (x, y, z) = (pos[0], pos[1], pos[2]);
    let mut zone = "SKIN";
    if y < -0.038 {
        for (s, nm) in [(1.0, "L"), (-1.0, "R")] {
            if (x - s * eye_x).abs() <= 0.022 && z >= elo - 0.001 {
                zone = if z >= eye_z - 0.001 {
                    if nm == "L" { "LID_U_L" } else { "LID_U_R" }
                } else if nm == "L" {
                    "LID_L_L"
                } else {
                    "LID_L_R"
                };
            }
        }
    }
    if x.abs() <= 0.021 && z >= mlo - 0.001 && z <= mhi + 0.001 && y < -0.040 {
        zone = "LIP";
    }
    zone
}

/// build_head_loft: the 18-section ellipse loft of the head (per-row
/// ring counts), the stage-1 displacement field over its front, a cap
/// centre at last-ring z + 0.010, per-ring Neck/Head weights,
/// u = k/n, v = 0.1 * ring.
///
/// The displacement field (see `head_field`) is evaluated in template
/// space and written in absolute metres. Face construction reads the
/// pure-ellipse geometry, not the displaced positions: equal-ring
/// bands flip their diagonal by the shifted tetrahedron rule
/// (docs/T1-RECORD.md), and the unequal first band is stitched by the
/// polar-angle zipper.
pub fn build_head_loft(spec: &Value) -> Part {
    let rows: Vec<[f64; 5]> = spec
        .get("head_sections")
        .and_then(Value::as_array)
        .map(|rs| {
            rs.iter()
                .map(|r| {
                    let a = r.as_array().expect("head section row");
                    [
                        a[0].as_f64().unwrap_or(0.0),
                        a[1].as_f64().unwrap_or(0.0),
                        a[2].as_f64().unwrap_or(0.0),
                        a[3].as_f64().unwrap_or(0.0),
                        a[4].as_f64().unwrap_or(0.0),
                    ]
                })
                .collect()
        })
        .unwrap_or_default();
    let zs = z_scale(spec);
    let rs = radial_scale(spec);
    let face = spec.get("face").cloned().unwrap_or(Value::Null);
    // Template-frame landmarks (the scaled spec carries them scaled
    // by ZS); the constants are the template values of record for
    // specs that omit the face block.
    let mouth_z = face
        .get("mouth_z")
        .and_then(Value::as_f64)
        .map(|v| v / zs)
        .unwrap_or(1.514);
    let eye_z = face
        .get("eye_z")
        .and_then(Value::as_f64)
        .map(|v| v / zs)
        .unwrap_or(1.578);
    // Scaled-frame landmarks for zone assignment (the scaled
    // spec carries face landmarks and section z's in the same
    // scaled frame as the loft verts; defaults are the
    // template values of record, scaled).
    let mouth_z_s = face
        .get("mouth_z")
        .and_then(Value::as_f64)
        .unwrap_or(1.514 * zs);
    let eye_z_s = face
        .get("eye_z")
        .and_then(Value::as_f64)
        .unwrap_or(1.578 * zs);
    let eye_x_s = face
        .get("eye_x")
        .and_then(Value::as_f64)
        .unwrap_or(0.0325 * rs);
    let section_zs: Vec<f64> = rows.iter().map(|r| r[0]).collect();
    let mut part = Part::new("head_loft");
    let mut bases: Vec<usize> = Vec::new();
    // Pure-ellipse positions (scaled frame). The face rules below
    // read this geometry, never the displaced positions.
    let mut ellipse: Vec<[f64; 3]> = Vec::new();
    for (ri, row) in rows.iter().enumerate() {
        let (z, rx, ry, off) = (row[0], row[1], row[2], row[3]);
        let n = row[4] as usize;
        bases.push(part.verts.len());
        let hw = head_ring_head_w(z / zs);
        let w: Vec<(String, f64)> = if hw <= 0.0 {
            vec![
                ("mixamorig:Neck".to_string(), 1.0),
                ("mixamorig:Head".to_string(), 0.0),
            ]
        } else if hw >= 1.0 {
            vec![("mixamorig:Head".to_string(), 1.0)]
        } else {
            vec![
                ("mixamorig:Neck".to_string(), 1.0 - hw),
                ("mixamorig:Head".to_string(), hw),
            ]
        };
        for k in 0..n {
            let t = TAU * k as f64 / n as f64;
            let ex = rx * t.cos();
            let ey = ry * t.sin() + off;
            ellipse.push([ex, ey, z]);
            let dy = head_field(ex / rs, (ey - off) / rs, z / zs, mouth_z, eye_z);
            let pos = [ex, ey + dy, z];
            part.add_vert(
                pos,
                head_zone_landmark(pos, eye_x_s, eye_z_s, mouth_z_s, &section_zs),
                w.clone(),
                [k as f64 / n as f64, 0.1 * ri as f64],
            );
        }
    }
    // Face material (measured): the band whose rings bracket
    // mouth_z assigns "Lip" to any face carrying at least two
    // LIP-zone verts; every other loft face is "Skin". (Sadie-b2's
    // oracle faces follow this rule under the template zone windows;
    // her own zone windows drift by two verts — the open zone-window
    // item in docs/T1-RECORD.md.)
    let mouth_z_scaled = mouth_z * zs;
    let mouth_band = (0..rows.len() - 1)
        .find(|&r| rows[r][0] < mouth_z_scaled && mouth_z_scaled < rows[r + 1][0]);
    let face_mat = |part: &Part, r: usize, tri: [usize; 3]| -> &'static str {
        if mouth_band == Some(r) && tri.iter().filter(|&&i| part.zones[i] == "LIP").count() >= 2 {
            "Lip"
        } else {
            "Skin"
        }
    };
    for r in 0..rows.len() - 1 {
        let (a0, b0) = (bases[r], bases[r + 1]);
        let (na, nb) = (rows[r][4] as usize, rows[r + 1][4] as usize);
        if na == nb {
            // Diagonal rule (measured, docs/T1-RECORD.md): the quad's
            // diagonal flips iff the signed tetrahedron volume
            // ((a1-a) x (b-a)) . (b1-a) of the pure-ellipse quad is
            // positive for this quad or the next.
            let tet = |k: usize| -> f64 {
                let a = ellipse[a0 + k];
                let a1 = ellipse[a0 + (k + 1) % na];
                let b = ellipse[b0 + k];
                let b1 = ellipse[b0 + (k + 1) % na];
                let u = [a1[0] - a[0], a1[1] - a[1], a1[2] - a[2]];
                let v = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let w = [b1[0] - a[0], b1[1] - a[1], b1[2] - a[2]];
                (u[1] * v[2] - u[2] * v[1]) * w[0]
                    + (u[2] * v[0] - u[0] * v[2]) * w[1]
                    + (u[0] * v[1] - u[1] * v[0]) * w[2]
            };
            for k in 0..na {
                let a = a0 + k;
                let a1 = a0 + (k + 1) % na;
                let b = b0 + k;
                let b1 = b0 + (k + 1) % na;
                if tet(k) > 0.0 || tet((k + 1) % na) > 0.0 {
                    let m1 = face_mat(&part, r, [a, a1, b]);
                    part.add_face(vec![a as u32, a1 as u32, b as u32], m1);
                    let m2 = face_mat(&part, r, [a1, b1, b]);
                    part.add_face(vec![a1 as u32, b1 as u32, b as u32], m2);
                } else {
                    let m1 = face_mat(&part, r, [a, b1, b]);
                    part.add_face(vec![a as u32, b1 as u32, b as u32], m1);
                    let m2 = face_mat(&part, r, [a, a1, b1]);
                    part.add_face(vec![a as u32, a1 as u32, b1 as u32], m2);
                }
            }
        } else {
            // Polar-angle zipper: emit one triangle per step,
            // advancing the ring whose next vert has the smaller
            // polar angle about its section centre; exact ties
            // (quadrant angles, where the polar angles coincide)
            // advance the first ring.
            let phis: [Vec<f64>; 2] = [
                (0..na)
                    .map(|k| {
                        let v = ellipse[a0 + k];
                        (v[1] - rows[r][3]).atan2(v[0]).rem_euclid(TAU)
                    })
                    .collect(),
                (0..nb)
                    .map(|k| {
                        let v = ellipse[b0 + k];
                        (v[1] - rows[r + 1][3]).atan2(v[0]).rem_euclid(TAU)
                    })
                    .collect(),
            ];
            let nxt = |ph: &Vec<f64>, idx: usize| -> f64 {
                ph[(idx + 1) % ph.len()] + if idx + 1 == ph.len() { TAU } else { 0.0 }
            };
            let (mut i, mut j) = (0usize, 0usize);
            while i < na || j < nb {
                let advance_j = if j >= nb {
                    false
                } else if i >= na {
                    true
                } else {
                    nxt(&phis[1], j) < nxt(&phis[0], i)
                };
                if advance_j {
                    part.add_face(
                        vec![
                            (a0 + i % na) as u32,
                            (b0 + (j + 1) % nb) as u32,
                            (b0 + j) as u32,
                        ],
                        "Skin",
                    );
                    j += 1;
                } else {
                    part.add_face(
                        vec![
                            (a0 + i) as u32,
                            (a0 + (i + 1) % na) as u32,
                            (b0 + j % nb) as u32,
                        ],
                        "Skin",
                    );
                    i += 1;
                }
            }
        }
    }
    let last = rows[rows.len() - 1];
    let cap = part.add_vert(
        [0.0, 0.0, last[0] + 0.010],
        "SKIN",
        vec![("mixamorig:Head".to_string(), 1.0)],
        [0.5, 1.0],
    );
    let ring0 = bases[bases.len() - 1];
    let n = last[4] as usize;
    for k in 0..n {
        part.add_face(
            vec![cap, (ring0 + k) as u32, (ring0 + (k + 1) % n) as u32],
            "Skin",
        );
    }
    part
}

// ---------- the head-loft displacement field (stage 1) ----------
//
// Derived by black-box probing of the reference builder (the
// tessitura-t1 seat's probe corpus: cylinder grids, aspect and
// spacing sweeps, landmark-shift probes). The field is a rank-5
// separable system over the front of the loft, evaluated in TEMPLATE
// space (scaled-spec coordinates divided by the spec's radial/z
// scales) and written in absolute metres, unscaled: pure +Y, exactly
// zero on the back half. Four components are exact closed forms — a
// gaussian in the vert's polar angle about its section centre times
// a gaussian in z. The fifth, the eye carve, is a measured
// 11-gaussian surrogate in (x, y) under a gaussian in z: its true
// profile has a compact curved support no gaussian sum reproduces
// exactly (worst residual over the oracle dumps: 286 um at eight
// verts of katya-b1; see docs/T1-RECORD.md).

/// (amplitude, sigma_phi, z centre, sigma_z) of the chin component.
/// Its z centre is an internal constant: the mouth_z shift probe
/// moved only the lip component, so the chin does not follow it.
const CHIN: (f64, f64, f64, f64) = (-0.0042, 0.26, 1.480, 0.006);
/// (amplitude, sigma_phi, sigma_z) of the lip component; its z
/// centre is the spec's mouth_z (it follows the mouth_z probe).
const LIP: (f64, f64, f64) = (-0.0038, 0.30, 0.006);
/// The nose system: two polar gaussians with internal-constant z
/// centres (neither follows eye_z or mouth_z under probing).
const NOSE1: (f64, f64, f64, f64) = (-0.0115, 0.17, 1.554, 0.0095);
const NOSE2: (f64, f64, f64, f64) = (-0.0035, 0.13, 1.568, 0.010);
/// Carve z width; its centre is the spec's eye_z (it follows the
/// eye_z probe, and its (x, y) profile shifts with eye_x).
const CARVE_SIGMA_Z: f64 = 0.014;

/// (amplitude, centre x, centre y, sigma x, sigma y) of the carve's
/// (x, y) profile: an 11-gaussian mixture fitted to the probed field
/// (template metres; x enters as |x|). A measured surrogate, not a
/// closed form.
// The fitted surrogate's components partially cancel at the carve
// peak; the full f64 digits are load-bearing, not decoration.
#[allow(clippy::excessive_precision)]
const CARVE_MIX: [(f64, f64, f64, f64, f64); 11] = [
    (
        0.0022675598910287106,
        0.03162020549475332,
        -0.078477339850822128,
        0.010480511651244927,
        0.030241702294185671,
    ),
    (
        0.0020331898309547524,
        0.01261561763444431,
        -0.064961267377840914,
        0.01058505800604192,
        0.064250720925316224,
    ),
    (
        0.00097287833339548466,
        0.022609383958146656,
        -0.089326106408898029,
        0.0087376873018899705,
        0.037558325940358045,
    ),
    (
        0.0032786841529477942,
        9.7901138435709928e-09,
        -0.069070909110739639,
        0.02136245040703847,
        0.10319331090489575,
    ),
    (
        0.001320641987005545,
        0.026771530756355542,
        -0.01763332050668695,
        0.014154226724965888,
        0.014350528531102972,
    ),
    (
        0.00052326521000987567,
        0.014138094814391291,
        -0.0064457742117898006,
        0.014998708674624444,
        0.010022812956334861,
    ),
    (
        0.0012683192041753244,
        0.033641933872106684,
        -0.038885101313276466,
        0.012995238111962704,
        0.017044260157687757,
    ),
    (
        -0.0042898342190677216,
        0.011772688835673452,
        -1.1837646712836329e-07,
        0.017318544776420839,
        0.10113327787428093,
    ),
    (
        0.00073218244286300642,
        0.025248893117836679,
        -0.036323987668914572,
        0.010064198987658103,
        0.022867412399509165,
    ),
    (
        0.0012571485908860096,
        0.040686875774615994,
        -0.075020296117294785,
        0.011980356548727266,
        0.023711340204367912,
    ),
    (
        -0.0014585094994824745,
        0.0059270137367728806,
        -0.092581446097842079,
        0.016195833304655464,
        0.040390968610868834,
    ),
];

fn gauss(z: f64, centre: f64, sigma: f64) -> f64 {
    let u = (z - centre) / sigma;
    (-0.5 * u * u).exp()
}

pub fn carve_k(x: f64, y: f64) -> f64 {
    if y >= 0.0 {
        return 0.0;
    }
    let ax = x.abs();
    let mut out = 0.0;
    for (a, cx, cy, sx, sy) in CARVE_MIX {
        let dx = (ax - cx) / sx;
        let dy = (y - cy) / sy;
        out += a * (-0.5 * (dx * dx + dy * dy)).exp();
    }
    out
}

/// The loft displacement (pure +Y, metres) at the template-frame
/// point (x, y_rel, z), where y_rel is measured from the section
/// centre. mouth_z / eye_z are the template-frame landmarks.
pub fn head_field(x: f64, y_rel: f64, z: f64, mouth_z: f64, eye_z: f64) -> f64 {
    let dphi = x.atan2(-y_rel);
    let polar = |sigma: f64| {
        let u = dphi / sigma;
        (-0.5 * u * u).exp()
    };
    CHIN.0 * polar(CHIN.1) * gauss(z, CHIN.2, CHIN.3)
        + LIP.0 * polar(LIP.1) * gauss(z, mouth_z, LIP.2)
        + NOSE1.0 * polar(NOSE1.1) * gauss(z, NOSE1.2, NOSE1.3)
        + NOSE2.0 * polar(NOSE2.1) * gauss(z, NOSE2.2, NOSE2.3)
        + carve_k(x, y_rel) * gauss(z, eye_z, CARVE_SIGMA_Z)
}

// ---------------------------------------------------------------------------
// Stage 2: the full head — loft + eye assemblies + ears + teeth +
// mouth + optional freckles. Measured against the batch-2 builder's
// build_head dumps (heir/sadie/katya/prima). Constructions:
//  * sclera: sphere at the eye centre, radius eyeball_r, 8 rings of
//    12 (phi = j*pi/7), quad bands; both eyes use the same world-frame
//    angles at mirrored centres.
//  * iris / pupil / heart / irisB: flat fans (centre + 14) in planes
//    y = eyeball_centre_y + absolute offsets (-0.0118 / -0.0129 /
//    -0.0134); ring radii iris_r / pupil_r; the heart fan is collapsed
//    to a point in the base build (its ring lives in the anchors map).
//    irisB is a small offset disc (radius 0.0016, Sclera material).
//  * ears: polar grid (5 rings x 8, phi = j*pi/4) on an ellipsoid with
//    template centre (+-0.0695, -0.002, 1.566) and semi-axes
//    (0.005, 0.008, 0.014), scaled per-axis.
//  * teeth: an absolute box (x +-0.0105, y {-0.052, -0.0496},
//    z = 1.516*zs +- 0.0028); mouth interior: fan, centre
//    (0, -0.0498, 1.5135*zs), ring (0.0085 cos, -0.0498, +0.0058 sin).
//  * lashes / brows: template station tables rel the eye centre
//    (x, z exact across dumps; the y rule is surface-coupled and not
//    yet closed — the table carries the template girl's y; per-girl
//    deviations are recorded in docs/T1-RECORD.md). The right side
//    emits the left's station pairs in reverse order, x mirrored.
//    Brow z is anchored at brow_z, not eye_z.
//  * freckles (spec flag): 14 hexagon fans (ring radius 0.0016,
//    y dip -0.0002) at measured scaled-space centres — single-instance
//    derivation (sadie-b2 is the only freckled spec of record).
// ---------------------------------------------------------------------------

#[allow(clippy::excessive_precision)]
pub const LASH_U_TABLE: [[f64; 3]; 22] = [
    [
        0.016577220184286846,
        -0.012890690987380514,
        0.0011209936141967081,
    ],
    [
        0.019251141388391714,
        -0.012890690987380514,
        0.001301953315734794,
    ],
    [
        0.015336057150486818,
        -0.013104380551810117,
        0.0042995901107787393,
    ],
    [
        0.017911069976914787,
        -0.013104380551810117,
        0.0050215215682982706,
    ],
    [
        0.012741307966487925,
        -0.013576781926204248,
        0.0070640535354613565,
    ],
    [
        0.01506840848431145,
        -0.013576781926204248,
        0.0083543748855590128,
    ],
    [
        0.0090634863155404297,
        -0.014308425100316706,
        0.0091577262878417276,
    ],
    [
        0.010919763906714841,
        -0.014308425100316706,
        0.01103336524963372,
    ],
    [
        0.0046844498152585345,
        -0.015279865594991705,
        0.010422894477844169,
    ],
    [
        0.0057556128747684454,
        -0.015279865594991705,
        0.012806365013122489,
    ],
    [
        9.5859016557842125e-10,
        -0.016437455389425926,
        0.010835954666137626,
    ],
    [
        9.5859016557842125e-10,
        -0.016437455389425926,
        0.013435909271240165,
    ],
    [
        -0.0046844498183309415,
        -0.017688411712154899,
        0.010422894477844169,
    ],
    [
        -0.0057556128778408489,
        -0.017688411712154899,
        0.012806365013122489,
    ],
    [
        -0.0090634824781073743,
        -0.018908574862086899,
        0.0091577262878417276,
    ],
    [
        -0.010919760069281786,
        -0.018908574862086899,
        0.01103336524963372,
    ],
    [
        -0.012741307969560328,
        -0.019960696695514563,
        0.0070640535354613565,
    ],
    [
        -0.015068408487383854,
        -0.019960696695514563,
        0.0083543748855590128,
    ],
    [
        -0.015336057153559225,
        -0.020717606555063703,
        0.0042995901107787393,
    ],
    [
        -0.017911068059734463,
        -0.020717606555063703,
        0.0050215215682982706,
    ],
    [
        -0.016577216346853788,
        -0.021084102150828572,
        0.0011209936141967081,
    ],
    [
        -0.019251137550958655,
        -0.021084102150828572,
        0.001301953315734794,
    ],
];

#[allow(clippy::excessive_precision)]
pub const LASH_D_TABLE: [[f64; 3]; 22] = [
    [
        -0.015555190634481686,
        -0.0208424421851168,
        -0.0026773719787598349,
    ],
    [
        -0.016976291910581982,
        -0.0208424421851168,
        -0.002921989440918038,
    ],
    [
        -0.01394534099655053,
        -0.020384304448009767,
        -0.0053096323013306357,
    ],
    [
        -0.015288853500921702,
        -0.020384304448009767,
        -0.0058210401535034872,
    ],
    [
        -0.01135906396760154,
        -0.019660718654357284,
        -0.007549217224121163,
    ],
    [
        -0.012549708992550056,
        -0.019660718654357284,
        -0.008340528488159249,
    ],
    [
        -0.0079982107539766853,
        -0.018743452329733942,
        -0.0092372207641602255,
    ],
    [
        -0.0089264647647277588,
        -0.018743452329733942,
        -0.010309150695800851,
    ],
    [
        -0.0041214547605858652,
        -0.0177195697329708,
        -0.010271242141723702,
    ],
    [
        -0.0046449694221781697,
        -0.0177195697329708,
        -0.011575868606567452,
    ],
    [
        9.5859016557842125e-10,
        -0.016679557013265865,
        -0.010615995407104561,
    ],
    [
        9.5859016557842125e-10,
        -0.016679557013265865,
        -0.012015989303588936,
    ],
    [
        0.0041214547575134583,
        -0.015705193893934037,
        -0.010271242141723702,
    ],
    [
        0.0046449694191057628,
        -0.015705193893934037,
        -0.011575868606567452,
    ],
    [
        0.0079982107509042819,
        -0.014860524644065148,
        -0.0092372207641602255,
    ],
    [
        0.0089264686021608142,
        -0.014860524644065148,
        -0.010309150695800851,
    ],
    [
        0.011359063964529133,
        -0.014187103532761647,
        -0.007549217224121163,
    ],
    [
        0.012549712829983115,
        -0.014187103532761647,
        -0.008340528488159249,
    ],
    [
        0.013945344833983589,
        -0.0137055579148617,
        -0.0053096323013306357,
    ],
    [
        0.015288853497849295,
        -0.0137055579148617,
        -0.0058210401535034872,
    ],
    [
        0.01555519255166201,
        -0.013421621665020582,
        -0.0026773719787598349,
    ],
    [
        0.016976294787888674,
        -0.013421621665020582,
        -0.002921989440918038,
    ],
];

#[allow(clippy::excessive_precision)]
pub const BROW_TABLE: [[f64; 3]; 18] = [
    [
        -0.021159793875881079,
        -0.012424303844540394,
        0.024499961853027274,
    ],
    [
        -0.021159793875881079,
        -0.013042859494809024,
        0.027499982833862235,
    ],
    [
        -0.01587628953542906,
        -0.010777295396008447,
        0.025919744491577079,
    ],
    [
        -0.01587628953542906,
        -0.011395851046277078,
        0.02891976547241204,
    ],
    [
        -0.010592783274724311,
        -0.0089674072703135391,
        0.02709479045867913,
    ],
    [
        -0.010592783274724311,
        -0.0095859629205821764,
        0.030094811439514091,
    ],
    [
        -0.0053092789342722956,
        -0.0071810576025972683,
        0.027817794799804618,
    ],
    [
        -0.0053092789342722956,
        -0.0077996132528658987,
        0.030817815780639579,
    ],
    [
        -2.5772673567549254e-05,
        -0.0055755880611459002,
        0.027949997901916435,
    ],
    [
        -2.5772673567549254e-05,
        -0.0061941437114145376,
        0.030950018882751396,
    ],
    [
        0.0052577335871372005,
        -0.0042222246602638472,
        0.02744276237487786,
    ],
    [
        0.0052577335871372005,
        -0.0048407841510379468,
        0.030442783355712821,
    ],
    [
        0.010541236007336488,
        -0.0030697849836546151,
        0.026344844818115165,
    ],
    [
        0.010541236007336488,
        -0.0036883406339232455,
        0.029344865798950126,
    ],
    [
        0.015824742268041238,
        -0.0019506847349638826,
        0.024794766426086357,
    ],
    [
        0.015824742268041238,
        -0.0025692442257379752,
        0.027794787406921317,
    ],
    [
        0.021108248528745988,
        -0.000624005166034107,
        0.022999951362609794,
    ],
    [
        0.021108248528745988,
        -0.0012425646568082066,
        0.025999972343444755,
    ],
];

/// Heart-highlight anchor ring rel the heart centre (scaled space),
/// in heart-vert order; the base fan collapses to the centre and the
/// morphs expand it to this ring.
#[allow(clippy::excessive_precision)]
const HEART_ANCHORS: [[f64; 2]; 14] = [
    [0.0, 0.00105],
    [0.000274, 0.001758],
    [0.001606, 0.002503],
    [0.003114, 0.001684],
    [0.003114, -0.000054],
    [0.001606, -0.001658],
    [0.000274, -0.002974],
    [0.0, -0.00357],
    [-0.000274, -0.002974],
    [-0.001606, -0.001658],
    [-0.003114, -0.000054],
    [-0.003114, 0.001684],
    [-0.001606, 0.002503],
    [-0.000274, 0.001758],
];

/// Freckle centres (scaled space; x, y, and z as eye_z - dz) measured
/// from sadie-b2, the only freckled spec of record.
#[allow(clippy::excessive_precision)]
const FRECKLES: [[f64; 3]; 14] = [
    [-0.034, -0.051767, 0.030],
    [-0.027, -0.054835, 0.033],
    [-0.020, -0.057085, 0.029],
    [-0.013, -0.058613, 0.032],
    [0.013, -0.058613, 0.032],
    [0.020, -0.057085, 0.029],
    [0.027, -0.054835, 0.033],
    [0.034, -0.051767, 0.030],
    [-0.006, -0.059474, 0.021],
    [0.006, -0.059474, 0.021],
    [-0.030, -0.051705, 0.041],
    [-0.023, -0.054487, 0.043],
    [0.023, -0.054487, 0.043],
    [0.030, -0.051705, 0.041],
];

fn head_bone() -> Vec<(String, f64)> {
    vec![("mixamorig:Head".to_string(), 1.0)]
}

fn disc_fan(
    part: &mut Part,
    centre: [f64; 3],
    radius: f64,
    zone: &str,
    bone: &str,
    material: &str,
    flat_uv: bool,
) -> u32 {
    let base = part.verts.len() as u32;
    let w = vec![(bone.to_string(), 1.0)];
    part.add_vert(centre, zone, w.clone(), [0.5, 0.5]);
    for m in 0..14 {
        let t = (m as f64) * std::f64::consts::TAU / 14.0;
        let pos = [
            centre[0] + radius * t.cos(),
            centre[1],
            centre[2] + radius * t.sin(),
        ];
        let uv = if flat_uv {
            [0.5, 0.5]
        } else {
            [0.5 + 0.5 * t.cos(), 0.5 + 0.5 * t.sin()]
        };
        part.add_vert(pos, zone, w.clone(), uv);
    }
    for m in 0..14u32 {
        let cur = base + 1 + m;
        let next = base + 1 + (m + 1) % 14;
        part.add_face(vec![base, next, cur], material);
    }
    base
}

/// Build the full head part. Returns (part, anchors, neck ring) —
/// the reference builder's build_head triple.
pub fn build_head(spec: &Value) -> (Part, std::collections::BTreeMap<String, [f64; 3]>, Vec<u32>) {
    let mut part = build_head_loft(spec);
    part.name = "head".to_string();
    let face = &spec["face"];
    let zs = spec["z_scale"].as_f64().unwrap_or(1.0);
    let rs = spec["radial_scale"].as_f64().unwrap_or(1.0);
    let eye_x = face["eye_x"].as_f64().unwrap_or(0.0325);
    let eye_z = face["eye_z"].as_f64().unwrap_or(1.578);
    let brow_z = face["brow_z"].as_f64().unwrap_or(1.604);
    let eyeball_cy = face["eyeball_centre_y"].as_f64().unwrap_or(-0.0414);
    let eyeball_r = face["eyeball_r"].as_f64().unwrap_or(0.0128);
    let iris_r = face["iris_r"].as_f64().unwrap_or(0.0076);
    let pupil_r = face["pupil_r"].as_f64().unwrap_or(0.0038);
    let mut anchors = std::collections::BTreeMap::new();

    for side in [1.0f64, -1.0] {
        let left = side > 0.0;
        let eye_bone = if left {
            "mixamorig:LeftEye"
        } else {
            "mixamorig:RightEye"
        };
        let ew = vec![(eye_bone.to_string(), 1.0)];
        let cx = side * eye_x;
        let cy = eyeball_cy;
        let cz = eye_z;
        // --- sclera sphere: 8 rings x 12, quad bands.
        let sbase = part.verts.len() as u32;
        for j in 0..8 {
            let phi = (j as f64) * std::f64::consts::PI / 7.0;
            for k in 0..12 {
                let t = (k as f64) * std::f64::consts::TAU / 12.0;
                let pos = [
                    cx + eyeball_r * phi.sin() * t.cos(),
                    cy - eyeball_r * phi.cos(),
                    cz + eyeball_r * phi.sin() * t.sin(),
                ];
                part.add_vert(
                    pos,
                    "EYE_S",
                    ew.clone(),
                    [(k as f64) / 12.0, (j as f64) / 7.0],
                );
            }
        }
        for j in 0..7u32 {
            for k in 0..12u32 {
                let a = sbase + j * 12 + k;
                let a1 = sbase + j * 12 + (k + 1) % 12;
                let b = sbase + (j + 1) * 12 + k;
                let b1 = sbase + (j + 1) * 12 + (k + 1) % 12;
                part.add_face(vec![a, b, b1, a1], "Sclera");
            }
        }
        // --- iris / pupil / irisB / heart fans.
        disc_fan(
            &mut part,
            [cx, cy - 0.0118, cz],
            iris_r,
            "EYE_I",
            eye_bone,
            "Iris",
            false,
        );
        disc_fan(
            &mut part,
            [cx, cy - 0.0129, cz],
            pupil_r,
            "PUPIL",
            eye_bone,
            "Pupil",
            false,
        );
        disc_fan(
            &mut part,
            [cx - side * 0.0021, cy - 0.0124, cz + 0.0031],
            0.0016,
            "EYE_I",
            eye_bone,
            "Sclera",
            false,
        );
        let heart_base = disc_fan(
            &mut part,
            [cx, cy - 0.0134, cz],
            0.0,
            "HEART",
            eye_bone,
            "Heart",
            true,
        );
        for (i, a) in HEART_ANCHORS.iter().enumerate() {
            let idx = heart_base + 1 + i as u32;
            anchors.insert(idx.to_string(), [cx + a[0], cy - 0.0134, cz + a[1]]);
        }
        // --- lash / brow ribbons from the template tables.
        let ribbon = |part: &mut Part,
                      table: &[[f64; 3]],
                      zone: &str,
                      material: &str,
                      z_anchor: f64,
                      pairs: usize,
                      reverse_right: bool| {
            let base = part.verts.len() as u32;
            let order: Vec<usize> = if left || !reverse_right {
                (0..pairs).collect()
            } else {
                (0..pairs).rev().collect()
            };
            for (emit_j, &src_j) in order.iter().enumerate() {
                for e in 0..2 {
                    let s = table[src_j * 2 + e];
                    let pos = [cx + side * s[0] * rs, cy + s[1] * rs, z_anchor + s[2] * zs];
                    let u = (emit_j as f64) / ((pairs - 1) as f64);
                    part.add_vert(pos, zone, head_bone(), [u, if e == 0 { 0.0 } else { 0.05 }]);
                }
            }
            for j in 0..pairs - 1 {
                let a = base + (2 * j) as u32;
                part.add_face(vec![a, a + 2, a + 3, a + 1], material);
            }
        };
        let (uz, dz, bz) = if left {
            ("LASH_U_L", "LASH_D_L", "BROW_L")
        } else {
            ("LASH_U_R", "LASH_D_R", "BROW_R")
        };
        ribbon(&mut part, &LASH_U_TABLE, uz, "Lash", cz, 11, true);
        ribbon(&mut part, &LASH_D_TABLE, dz, "Lash", cz, 11, true);
        // The brow table's z is rel eye_z, but the builder anchors
        // the brow at brow_z: z = brow_z + (s_z - (brow_z - eye_z)).
        ribbon(
            &mut part,
            &BROW_TABLE,
            bz,
            "Brow",
            brow_z - (brow_z - eye_z),
            9,
            false,
        );
        // --- ear: polar grid on an ellipsoid.
        let ebase = part.verts.len() as u32;
        let ec = [side * 0.0695 * rs, -0.002 * rs, 1.566 * zs];
        let (ax, ay, az) = (0.005 * rs, 0.008 * rs, 0.014 * zs);
        for j in 0..5 {
            let phi = (j as f64) * std::f64::consts::PI / 4.0;
            for k in 0..8 {
                let t = (k as f64) * std::f64::consts::TAU / 8.0;
                let pos = [
                    ec[0] + ax * phi.sin() * t.cos(),
                    ec[1] + ay * phi.sin() * t.sin(),
                    ec[2] + az * phi.cos(),
                ];
                part.add_vert(
                    pos,
                    "SKIN",
                    head_bone(),
                    [(k as f64) / 8.0, (j as f64) / 4.0],
                );
            }
        }
        for j in 0..4u32 {
            for k in 0..8u32 {
                let a = ebase + j * 8 + k;
                let a1 = ebase + j * 8 + (k + 1) % 8;
                let b = ebase + (j + 1) * 8 + k;
                let b1 = ebase + (j + 1) * 8 + (k + 1) % 8;
                part.add_face(vec![a, a1, b1, b], "Skin");
            }
        }
    }

    // --- teeth box.
    let tbase = part.verts.len() as u32;
    let (tzc, thz) = (1.516 * zs, 0.0028);
    for x in [-0.0105, 0.0105] {
        for y in [-0.052, -0.0496] {
            for z in [tzc - thz, tzc + thz] {
                part.add_vert([x, y, z], "TEETH", head_bone(), [0.5, 0.5]);
            }
        }
    }
    for (a, b, c, dd) in [
        (0, 1, 3, 2),
        (4, 6, 7, 5),
        (0, 4, 5, 1),
        (2, 3, 7, 6),
        (0, 2, 6, 4),
        (1, 5, 7, 3),
    ] {
        part.add_face(vec![tbase + a, tbase + b, tbase + c, tbase + dd], "Teeth");
    }
    // --- mouth interior fan.
    let mzc = 1.5135 * zs;
    let mbase = part.verts.len() as u32;
    part.add_vert([0.0, -0.0498, mzc], "MOUTH_IN", head_bone(), [0.5, 0.5]);
    for k in 0..12 {
        let t = (k as f64) * std::f64::consts::TAU / 12.0;
        part.add_vert(
            [0.0085 * t.cos(), -0.0498, mzc + 0.0058 * t.sin()],
            "MOUTH_IN",
            head_bone(),
            [0.5, 0.5],
        );
    }
    for k in 0..12u32 {
        let cur = mbase + 1 + k;
        let next = mbase + 1 + (k + 1) % 12;
        part.add_face(vec![mbase, next, cur], "Mouth");
    }
    // --- freckles (spec flag).
    if spec["freckles"].as_bool().unwrap_or(false) {
        for f in FRECKLES {
            let cen = [f[0], f[1], eye_z - f[2]];
            let cbase = part.verts.len() as u32;
            part.add_vert(cen, "SKIN", head_bone(), [0.5, 0.5]);
            for k in 0..6 {
                let t = (k as f64) * std::f64::consts::TAU / 6.0;
                part.add_vert(
                    [
                        cen[0] + 0.0016 * t.cos(),
                        cen[1] - 0.0002,
                        cen[2] + 0.0016 * t.sin(),
                    ],
                    "SKIN",
                    head_bone(),
                    [0.5, 0.5],
                );
            }
            for k in 0..6u32 {
                let cur = cbase + 1 + k;
                let next = cbase + 1 + (k + 1) % 6;
                part.add_face(vec![cbase, cur, next], "Freckle");
            }
        }
    }
    let neck: Vec<u32> = (0..24).collect();
    (part, anchors, neck)
}

/// Rotate a direction's (y, z) pair by `deg` degrees — the finger-curl
/// law. Measured on all five fingers of the heir dump: a segment
/// direction's x is bit-stable across the chain while its (y, z) pair
/// rotates by exactly the spec's joint curl (4 deg, then 5 deg).
fn rot_x_curl(d: [f64; 3], deg: f64) -> [f64; 3] {
    let t = deg.to_radians();
    let (s, c) = t.sin_cos();
    [d[0], d[1] * c + d[2] * s, -d[1] * s + d[2] * c]
}

/// Palm ring (x, y) radii as multiples of the spec's
/// (palm_half_width, palm_half_thick), finger-end ring first.
const PALM_RADII: [(f64, f64); 4] = [
    (0.9722222222222222, 1.0),
    (1.0, 1.0769230769230769),
    (0.9444444444444444, 1.0384615384615385),
    (0.8333333333333334, 1.0384615384615385),
];

/// Palm band diagonals, tabled as measured: the pattern is constant
/// across all dumps of record, and no per-quad rule reproduces it
/// (the loft's tet rule scores 27/36 here; band 0's k5 and k11 quads
/// share one tet sign pair with opposite choices). `true` = the
/// (a, a1, b) / (a1, b1, b) diagonal.
const PALM_FLIP: [[bool; 12]; 3] = [
    [
        true, true, true, false, false, true, true, true, true, false, false, false,
    ],
    [
        true, true, true, false, false, false, false, false, true, true, true, true,
    ],
    [
        true, true, true, false, false, false, false, true, true, false, true, true,
    ],
];

/// Finger ring radius multiples of the finger's spec radius; rings 2
/// and 4 are the joint rings and additionally carry the flare profile.
const FINGER_RADII: [f64; 8] = [1.02, 0.97, 1.0, 0.92, 0.95, 0.84, 0.60, 0.30];

/// Stage 3: build_hand. The palm is a 4-ring elliptical tube in
/// z-planes behind the wrist point (ring 3 sits exactly at the wrist,
/// ring z-offsets step by the palm length's third rounded to 3
/// decimals — 0.027 m at the 0.082 m spec of record), closed by a cap
/// centre 0.008 m behind ring 0. Each finger is an 8-ring tube on a
/// 3-segment chain: ring centres sit at arc fractions
/// [-0.01 m, 0.45, joint, 0.45, joint, 0.50, 0.92, tip] of the chain,
/// ring frames are central differences of the centres (the arm tube's
/// construction), and joint rings bulge on the bend's outer side as
/// r * (1 + (flare - 1) * max(0, sin t)). Webbing stitches consecutive
/// finger pairs except the pair touching the last finger.
/// Returns (part, joint chains by finger name, palm wrist-ring tail).
pub fn build_hand(
    spec: &Value,
    wrist: [f64; 3],
    sign: f64,
) -> (
    Part,
    std::collections::BTreeMap<String, Vec<[f64; 3]>>,
    Vec<u32>,
) {
    let hand = spec.get("hand").cloned().unwrap_or(Value::Null);
    let hw = hand
        .get("palm_half_width")
        .and_then(Value::as_f64)
        .unwrap_or(0.036);
    let ht = hand
        .get("palm_half_thick")
        .and_then(Value::as_f64)
        .unwrap_or(0.013);
    let plen = hand
        .get("palm_length")
        .and_then(Value::as_f64)
        .unwrap_or(0.082);
    let flare = hand.get("flare").and_then(Value::as_f64).unwrap_or(1.18);
    let curls: Vec<f64> = hand
        .get("joint_curl_deg")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
        .unwrap_or_else(|| vec![4.0, 5.0]);
    let side = if sign > 0.0 { "Left" } else { "Right" };
    let bone_hand = format!("mixamorig:{side}Hand");
    let bone_fore = format!("mixamorig:{side}ForeArm");
    let n = 12usize;
    let mut part = Part::new("hand");
    // Palm rings, finger-end first.
    let step = (plen / 3.0 * 1000.0).round() / 1000.0;
    let ring_off = [plen, plen - step, plen - 2.0 * step, 0.0];
    for (r, &(fx, fy)) in PALM_RADII.iter().enumerate() {
        let (xr, yr) = (hw * fx, ht * fy);
        let w: Vec<(String, f64)> = if r == 3 {
            vec![(bone_fore.clone(), 0.45), (bone_hand.clone(), 0.55)]
        } else {
            vec![(bone_hand.clone(), 1.0)]
        };
        for k in 0..n {
            let t = TAU * k as f64 / n as f64;
            part.add_vert(
                [
                    wrist[0] + sign * xr * t.cos(),
                    wrist[1] + yr * t.sin(),
                    wrist[2] - ring_off[r],
                ],
                "PALM",
                w.clone(),
                [k as f64 / n as f64, 0.1 * r as f64],
            );
        }
    }
    for (r, flips) in PALM_FLIP.iter().enumerate() {
        for (k, &flip) in flips.iter().enumerate() {
            let a = (r * n + k) as u32;
            let a1 = (r * n + (k + 1) % n) as u32;
            let b = ((r + 1) * n + k) as u32;
            let b1 = ((r + 1) * n + (k + 1) % n) as u32;
            if flip {
                part.add_face(vec![a, a1, b], "Skin");
                part.add_face(vec![a1, b1, b], "Skin");
            } else {
                part.add_face(vec![a, b1, b], "Skin");
                part.add_face(vec![a, a1, b1], "Skin");
            }
        }
    }
    let cap = part.add_vert(
        [wrist[0], wrist[1], wrist[2] - plen - 0.008],
        "SKIN",
        vec![(bone_hand.clone(), 1.0)],
        [0.5, 0.0],
    );
    cap_fan(&mut part, cap as usize, 0, n, "Skin");
    let tail: Vec<u32> = (36..48).collect();
    // Fingers, in spec order.
    let fingers = hand
        .get("fingers")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut chains: std::collections::BTreeMap<String, Vec<[f64; 3]>> =
        std::collections::BTreeMap::new();
    let mut finger_bases: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for (name, f) in &fingers {
        let cap_name = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let bone = |seg: u32| format!("mixamorig:{side}Hand{cap_name}{seg}");
        let base = f
            .get("base")
            .and_then(Value::as_array)
            .expect("finger base");
        let dirv = f.get("dir").and_then(Value::as_array).expect("finger dir");
        let dir0 = norm([
            sign * dirv[0].as_f64().unwrap_or(0.0),
            dirv[1].as_f64().unwrap_or(0.0),
            dirv[2].as_f64().unwrap_or(0.0),
        ]);
        let lens: Vec<f64> = f
            .get("lengths")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
            .unwrap_or_default();
        let fr = f.get("radius").and_then(Value::as_f64).unwrap_or(0.008);
        let dir1 = rot_x_curl(dir0, curls.first().copied().unwrap_or(0.0));
        let dir2 = rot_x_curl(dir1, curls.get(1).copied().unwrap_or(0.0));
        let dirs = [dir0, dir1, dir2];
        let j0 = [
            wrist[0] + sign * base[0].as_f64().unwrap_or(0.0),
            wrist[1] + base[1].as_f64().unwrap_or(0.0),
            wrist[2] + base[2].as_f64().unwrap_or(0.0),
        ];
        let mut joints = vec![j0];
        for i in 0..3 {
            let p = joints[i];
            let d = dirs[i];
            joints.push([
                p[0] + d[0] * lens[i],
                p[1] + d[1] * lens[i],
                p[2] + d[2] * lens[i],
            ]);
        }
        chains.insert(name.clone(), joints.clone());
        let along =
            |p: [f64; 3], d: [f64; 3], s: f64| [p[0] + d[0] * s, p[1] + d[1] * s, p[2] + d[2] * s];
        // (centre, radius multiple, joint ring?)
        let ringdef: [([f64; 3], f64, bool); 8] = [
            (along(joints[0], dir0, -0.01), FINGER_RADII[0], false),
            (
                along(joints[0], dir0, 0.45 * lens[0]),
                FINGER_RADII[1],
                false,
            ),
            (joints[1], FINGER_RADII[2], true),
            (
                along(joints[1], dir1, 0.45 * lens[1]),
                FINGER_RADII[3],
                false,
            ),
            (joints[2], FINGER_RADII[4], true),
            (
                along(joints[2], dir2, 0.50 * lens[2]),
                FINGER_RADII[5],
                false,
            ),
            (
                along(joints[2], dir2, 0.92 * lens[2]),
                FINGER_RADII[6],
                false,
            ),
            (joints[3], FINGER_RADII[7], false),
        ];
        let ring_weights: [Vec<(String, f64)>; 8] = [
            vec![(bone_hand.clone(), 0.35), (bone(1), 0.65)],
            vec![(bone(1), 1.0)],
            vec![(bone(1), 0.5), (bone(2), 0.5)],
            vec![(bone(2), 1.0)],
            vec![(bone(2), 0.5), (bone(3), 0.5)],
            vec![(bone(3), 1.0)],
            vec![(bone(3), 1.0)],
            vec![(bone(3), 1.0)],
        ];
        let fbase = part.verts.len();
        finger_bases.insert(name.clone(), fbase);
        // Ring frame directions are central differences of the ring
        // centres (the arm tube's construction): mid rings recover
        // their segment direction, joint rings get the weighted
        // bisector of their neighbouring centres.
        let centres: Vec<[f64; 3]> = ringdef.iter().map(|rd| rd.0).collect();
        for (r, &(centre, mult, joint)) in ringdef.iter().enumerate() {
            let lo = if r == 0 { 0 } else { r - 1 };
            let hi = if r + 1 >= centres.len() {
                centres.len() - 1
            } else {
                r + 1
            };
            let d = norm(sub(centres[hi], centres[lo]));
            // Frame reference: +X, or +Z when the direction's |x|
            // exceeds 0.5 (the thumb on every dump of record).
            let refer = if d[0].abs() > 0.5 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let dot = refer[0] * d[0] + refer[1] * d[1] + refer[2] * d[2];
            let u = norm([
                refer[0] - dot * d[0],
                refer[1] - dot * d[1],
                refer[2] - dot * d[2],
            ]);
            let v = cross(d, u);
            for k in 0..n {
                let t = TAU * k as f64 / n as f64;
                let rad = if joint {
                    fr * mult * (1.0 + (flare - 1.0) * t.sin().max(0.0))
                } else {
                    fr * mult
                };
                part.add_vert(
                    [
                        centre[0] + (u[0] * t.cos() + v[0] * t.sin()) * rad,
                        centre[1] + (u[1] * t.cos() + v[1] * t.sin()) * rad,
                        centre[2] + (u[2] * t.cos() + v[2] * t.sin()) * rad,
                    ],
                    "FINGER",
                    ring_weights[r].clone(),
                    [k as f64 / n as f64, 0.1 * r as f64],
                );
            }
        }
        for r in 0..7 {
            for k in 0..n {
                let a = (fbase + r * n + k) as u32;
                let a1 = (fbase + r * n + (k + 1) % n) as u32;
                let b = (fbase + (r + 1) * n + k) as u32;
                let b1 = (fbase + (r + 1) * n + (k + 1) % n) as u32;
                part.add_face(vec![a, a1, b1, b], "Skin");
            }
        }
        // Fingertip cap centre, 0.004 m past the tip along segment 3;
        // its fan winds (cap, cur, next), opposite the palm cap.
        let fcap = part.add_vert(
            along(joints[3], dir2, 0.004),
            "SKIN",
            vec![(bone(3), 1.0)],
            [0.5, 1.0],
        );
        let r7 = fbase + 7 * n;
        for k in 0..n {
            part.add_face(
                vec![fcap, (r7 + k) as u32, (r7 + (k + 1) % n) as u32],
                "Skin",
            );
        }
    }
    // Webbing: two triangles stitching each consecutive finger
    // pair's facing columns (ring 0/1, k = 6 of the earlier finger
    // to k = 0 of the later). The pairs follow the anatomical order
    // (index, middle, ring, pinky) — not the spec's emission order,
    // which places pinky before ring — and the thumb is open.
    const WEB_ORDER: [&str; 4] = ["index", "middle", "ring", "pinky"];
    for pair in WEB_ORDER.windows(2) {
        let (Some(&a), Some(&b)) = (finger_bases.get(pair[0]), finger_bases.get(pair[1])) else {
            continue;
        };
        let (a6, a16) = ((a + 6) as u32, (a + n + 6) as u32);
        let (b0, b10) = (b as u32, (b + n) as u32);
        part.add_face(vec![a6, b0, b10], "Skin");
        part.add_face(vec![a6, b10, a16], "Skin");
    }
    (part, chains, tail)
}

// ---------- stage 4: mirror, bridge, assembly ----------

/// The builder's right-side construction: the right hand is the left
/// hand mirrored — x negated, every face's winding reversed, weight
/// bone names renamed Left -> Right; zones, UVs and materials are
/// unchanged. Verified bit-exact against the assembled-body oracle
/// (the right-hand block of the compute_morphs argument part equals
/// the mirrored left hand to 0.0 on positions).
pub fn mirror_part(part: &Part) -> Part {
    let mut out = part.clone();
    for v in &mut out.verts {
        v[0] = -v[0];
    }
    out.flip_all();
    for ws in &mut out.weights {
        for (bone, _) in ws.iter_mut() {
            *bone = bone.replace("Left", "Right");
        }
    }
    out
}

/// Advance sequences (true = advance ring B) for the two wrist
/// bridges, tabulated as measured: the sequences are identical on all
/// four dumps of record. The general bridge advance rule is NOT
/// closed (see the T1 record, stage 4): the plain polar-angle zipper
/// below reproduces the neck bridge exactly (48/48 on all four dumps)
/// but not the wrist bridges, and an extensive rule hunt (angle
/// frames, arc rules, distance/area/tet greedies, correspondence
/// walks, Delaunay sets, global optima, feature trees) found no
/// general rule that reproduces the probe corpora. The wrist
/// sequences are therefore carried as measured constants, the same
/// disposition as the palm diagonal table in build_hand.
pub const WRIST_L_SEQ: [bool; 24] = [
    true, true, true, true, true, true, true, true, true, true, false, true, true, false, false,
    false, false, false, false, false, false, false, false, false,
];
/// Right wrist bridge advance sequence (measured, all four dumps).
pub const WRIST_R_SEQ: [bool; 24] = [
    false, true, false, true, false, true, false, true, false, true, false, true, false, true,
    false, true, false, true, false, true, false, false, true, true,
];

/// Stitch two rings of `part` with the two-pointer zipper walk:
/// advancing B emits (a_i, b_{j+1}, b_j), advancing A emits
/// (a_i, a_{i+1}, b_j). With `seq` given, the walk follows it
/// step for step; otherwise the advance is the polar-angle zipper
/// (advance B iff the next B angle precedes the next A angle around
/// `centre`, the loft's band-0 rule). Returns the triangles added
/// (always ring_a.len() + ring_b.len()).
pub fn bridge(
    part: &mut Part,
    ring_a: &[u32],
    ring_b: &[u32],
    centre: [f64; 3],
    material: &str,
    seq: Option<&[bool]>,
) -> usize {
    let (na, nb) = (ring_a.len(), ring_b.len());
    let ang = |idx: u32| -> f64 {
        let v = part.verts[idx as usize];
        let a = (v[1] - centre[1]).atan2(v[0] - centre[0]);
        if a < 0.0 {
            a + TAU
        } else {
            a
        }
    };
    let phis_a: Vec<f64> = ring_a.iter().map(|&i| ang(i)).collect();
    let phis_b: Vec<f64> = ring_b.iter().map(|&i| ang(i)).collect();
    let nxt = |phis: &[f64], idx: usize| -> f64 {
        let n = phis.len();
        phis[(idx + 1) % n] + if idx + 1 == n { TAU } else { 0.0 }
    };
    let (mut i, mut j, mut made) = (0usize, 0usize, 0usize);
    while i < na || j < nb {
        let adv_b = if j >= nb {
            false
        } else if i >= na {
            true
        } else if let Some(s) = seq {
            s[i + j]
        } else {
            nxt(&phis_b, j) < nxt(&phis_a, i)
        };
        if adv_b {
            part.add_face(
                vec![ring_a[i % na], ring_b[(j + 1) % nb], ring_b[j % nb]],
                material,
            );
            j += 1;
        } else {
            part.add_face(
                vec![ring_a[i % na], ring_a[(i + 1) % na], ring_b[j % nb]],
                material,
            );
            i += 1;
        }
        made += 1;
    }
    made
}

/// Assemble the full body in the oracle's merge order: torso, head,
/// neck bridge, pelvis+legs, left arm, left hand, left wrist bridge,
/// right arm, mirrored right hand, right wrist bridge. The assembled
/// part keeps the torso's name.
pub fn assemble_body(spec: &Value) -> Part {
    let mut body = build_torso(spec);
    let (head, _anchors, neck_ring) = build_head(spec);
    let head_off = body.verts.len() as u32;
    body.merge(head);
    let ring_a: Vec<u32> = (0..24).collect();
    let ring_b: Vec<u32> = neck_ring.iter().map(|k| k + head_off).collect();
    // The builder passes the TEMPLATE head-base centre, unscaled, on
    // every dump of record: [0, 0.002, 1.452] for the shared template
    // (the girls' own neck rings sit at z = 1.452 * ZS; the y = 0.002
    // is the builder's own constant -- it is neither ring's centroid
    // nor the head section's off, which is 0.0). The angle rule is
    // sensitive to it at the sub-degree margins, so the centroid of
    // either ring does NOT reproduce the oracle.
    let hs0 = spec
        .get("head_sections")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .cloned()
        .unwrap_or(Value::Null);
    let zs = spec.get("z_scale").and_then(Value::as_f64).unwrap_or(1.0);
    let cen = [
        0.0,
        0.002,
        hs0.get(0).and_then(Value::as_f64).unwrap_or(1.452) / zs,
    ];
    bridge(&mut body, &ring_a, &ring_b, cen, "Skin", None);
    body.merge(build_pelvis_legs(spec));
    let (arm_l, wrist_ring_l, wrist_pos_l) = build_arm(spec, 1.0);
    let (hand_l, _chains_l, tail_l) = build_hand(spec, wrist_pos_l, 1.0);
    let arm_l_off = body.verts.len() as u32;
    body.merge(arm_l);
    let hand_l_off = body.verts.len() as u32;
    body.merge(hand_l.clone());
    let ra: Vec<u32> = wrist_ring_l.iter().map(|&k| k as u32 + arm_l_off).collect();
    let rb: Vec<u32> = tail_l.iter().map(|&k| k + hand_l_off).collect();
    bridge(&mut body, &ra, &rb, wrist_pos_l, "Skin", Some(&WRIST_L_SEQ));
    let (arm_r, wrist_ring_r, wrist_pos_r) = build_arm(spec, -1.0);
    let hand_r = mirror_part(&hand_l);
    let arm_r_off = body.verts.len() as u32;
    body.merge(arm_r);
    let hand_r_off = body.verts.len() as u32;
    body.merge(hand_r);
    let ra: Vec<u32> = wrist_ring_r.iter().map(|&k| k as u32 + arm_r_off).collect();
    let rb: Vec<u32> = tail_l.iter().map(|&k| k + hand_r_off).collect();
    bridge(&mut body, &ra, &rb, wrist_pos_r, "Skin", Some(&WRIST_R_SEQ));
    body
}

// ---------- stage 5: morphs (compute_morphs) ----------

/// The 36 Fac_ morphs of the assembled body, as per-vertex deltas.
/// Disposition per morph (T1 record, stage 5; Class M integrated
/// at R2d): the uniform morphs and the brow ramps are exact closed
/// forms (bit-identical on all four dumps); Fac_Pupil_Heart's
/// heart ring is anchor-driven (delta = anchor - rest, exact);
/// every remaining field is a DERIVED law of record (R2a pilots,
/// R2b eye family, R2c mouth family — frozen coefficients in
/// pilot_laws / eye_laws / mouth_laws) evaluated at each vert's
/// own rest position under the evaluating spec, with the exact
/// algebraic relations used throughout: HalfClose = Close / 2,
/// MidDown = -MidUp, Close = Wink_L + Wink_R, and every R morph is
/// the mirror of its L morph. The adopted tables the laws were
/// derived from survive only as gate evidence (morph_tables,
/// consumed by the fieldcheck harness) — never as build input.
/// `spec` is the scaled spec the body was built from; its face
/// landmarks are read in the scaled frame of the body's verts.
pub fn compute_morphs(
    body: &Part,
    head_offset: usize,
    anchors: &std::collections::BTreeMap<String, [f64; 3]>,
    spec: &Value,
) -> std::collections::BTreeMap<String, Vec<[f64; 3]>> {
    let nv = body.verts.len();
    let zero = || vec![[0.0; 3]; nv];
    let mut out: std::collections::BTreeMap<String, Vec<[f64; 3]>> =
        std::collections::BTreeMap::new();
    // (zone, ordinal) per head vert, in head-local order.
    let mut ordinal: Vec<u32> = Vec::new();
    let mut counts: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    for i in head_offset..nv {
        let z = body.zones[i].as_str();
        let o = counts.entry(z).or_insert(0);
        ordinal.push(*o);
        *o += 1;
    }
    let ord = |gi: usize| ordinal[gi - head_offset];
    // The evaluating spec's face landmarks (scaled frame, the
    // frame of the body's vertex positions; the defaults are
    // the template values of record, as in build_head).
    let face = spec.get("face").cloned().unwrap_or(Value::Null);
    let fg = |k: &str, d: f64| face.get(k).and_then(Value::as_f64).unwrap_or(d);
    let eye_x = fg("eye_x", 0.0325);
    let eye_z = fg("eye_z", 1.578);
    let mouth_z = fg("mouth_z", 1.514);
    let eyeball_cy = fg("eyeball_centre_y", -0.0414);
    let eyeball_r = fg("eyeball_r", 0.0128);
    // Position mirror map over the whole body (rounded to 1e-6).
    let key = |v: [f64; 3]| -> (i64, i64, i64) {
        (
            (v[0] * 1e6).round() as i64,
            (v[1] * 1e6).round() as i64,
            (v[2] * 1e6).round() as i64,
        )
    };
    let mut by_pos: std::collections::HashMap<(i64, i64, i64), usize> =
        std::collections::HashMap::new();
    for (i, v) in body.verts.iter().enumerate() {
        by_pos.insert(key(*v), i);
    }
    let mirror_of = |i: usize| -> usize {
        let v = body.verts[i];
        by_pos.get(&key([-v[0], v[1], v[2]])).copied().unwrap_or(i)
    };
    let mirrored = |src: &Vec<[f64; 3]>| -> Vec<[f64; 3]> {
        let mut dst = zero();
        for (i, &d) in src.iter().enumerate() {
            if d != [0.0; 3] {
                let j = mirror_of(i);
                dst[j] = [-d[0], d[1], d[2]];
            }
        }
        dst
    };
    // Derived Class M fields (R2d integration): each law is
    // evaluated at every head vert's own rest position; a law
    // is zero outside its own zones by its form, so no table
    // lookup and no ordinal enters the evaluation.
    let law_field = |f: &dyn Fn(&str, [f64; 3]) -> [f64; 3]| -> Vec<[f64; 3]> {
        let mut v = zero();
        for gi in head_offset..nv {
            v[gi] = f(body.zones[gi].as_str(), body.verts[gi]);
        }
        v
    };
    out.insert(
        "Fac_Ebr_Sad".into(),
        law_field(&|zone, pos| {
            if zone == "BROW_L" || zone == "BROW_R" {
                crate::pilot_laws::brow_sad_at(pos)
            } else {
                [0.0; 3]
            }
        }),
    );
    out.insert(
        "Fac_Eye_Sad".into(),
        law_field(&|zone, pos| crate::pilot_laws::eye_sad_at(zone, pos, eye_z)),
    );
    out.insert(
        "Fac_Eye_Angry".into(),
        law_field(&|zone, pos| crate::eye_laws::eye_angry_at(zone, pos, eye_z)),
    );
    out.insert(
        "Fac_Eye_L_Open".into(),
        law_field(&|zone, pos| crate::eye_laws::eye_l_open_at(zone, pos, eye_x, eye_z)),
    );
    out.insert(
        "Fac_Eye_LowlidUp".into(),
        law_field(&|zone, pos| {
            crate::eye_laws::eye_lowlid_up_at(zone, pos, eye_x, eye_z)
        }),
    );
    out.insert(
        "Fac_Eye_L_Wink".into(),
        law_field(&|zone, pos| {
            crate::eye_laws::eye_l_wink_at(zone, pos, eye_x, eye_z, eyeball_cy, eyeball_r)
        }),
    );
    for name in [
        "Fac_Mth_Aa",
        "Fac_Mth_Ee",
        "Fac_Mth_Ii",
        "Fac_Mth_Oo",
        "Fac_Mth_Uu",
        "Fac_Mth_Talk",
        "Fac_Mth_Laugh",
        "Fac_Mth_Shout",
        "Fac_Mth_Open",
        "Fac_Mth_Triangle",
        "Fac_Mth_Smile",
        "Fac_Mth_L_Up",
        "Fac_Mth_L_Down",
        "Fac_Mth_L_In",
        "Fac_Mth_L_Out",
    ] {
        out.insert(
            name.into(),
            law_field(&|zone, pos| crate::mouth_laws::mouth_at(name, zone, pos, mouth_z)),
        );
    }
    // Uniform morphs (absolute constants, all dumps identical).
    let uniform = |zones: &[&str], d: [f64; 3]| -> Vec<[f64; 3]> {
        let mut v = zero();
        for (gi, slot) in v.iter_mut().enumerate().skip(head_offset) {
            if zones.contains(&body.zones[gi].as_str()) {
                *slot = d;
            }
        }
        v
    };
    let eye_group = ["EYE_I", "EYE_S", "HEART", "PUPIL"];
    out.insert(
        "Fac_Eye_MidUp".into(),
        uniform(&eye_group, [0.0, 0.0, 0.0034]),
    );
    out.insert(
        "Fac_Eye_MidDown".into(),
        uniform(&eye_group, [0.0, 0.0, -0.0034]),
    );
    let brow = ["BROW_L", "BROW_R"];
    out.insert("Fac_Ebr_Up".into(), uniform(&brow, [0.0, 0.0, 0.006]));
    out.insert(
        "Fac_Ebr_Down".into(),
        uniform(&brow, [0.0, -0.0008, -0.0052]),
    );
    out.insert("Fac_Ebr_Relax".into(), uniform(&brow, [0.0, 0.0, 0.0018]));
    // Fac_Ebr_Angry: exact station ramp dz = -0.0075 + (0.0097/8) * j,
    // j = station index within each brow (ordinal / 2).
    let mut angry = zero();
    for (gi, slot) in angry.iter_mut().enumerate().skip(head_offset) {
        if brow.contains(&body.zones[gi].as_str()) {
            let j = (ord(gi) / 2) as f64;
            *slot = [0.0, 0.0, -0.0075 + (0.0097 / 8.0) * j];
        }
    }
    out.insert("Fac_Ebr_Angry".into(), angry);
    // Fac_Pupil_Heart: heart ring = anchor - rest (exact); pupil ring
    // from the derived polar law (R2a pilot; R2d build path).
    let mut heart = zero();
    for (k, pos) in anchors {
        if let Ok(hl) = k.parse::<usize>() {
            let gi = head_offset + hl;
            if gi < nv && body.zones[gi] == "HEART" {
                let r = body.verts[gi];
                heart[gi] = [pos[0] - r[0], pos[1] - r[1], pos[2] - r[2]];
            }
        }
    }
    for (gi, slot) in heart.iter_mut().enumerate().skip(head_offset) {
        if body.zones[gi] == "PUPIL" {
            *slot = crate::pilot_laws::pupil_heart_at(body.verts[gi], eye_x, eye_z);
        }
    }
    out.insert("Fac_Pupil_Heart".into(), heart);
    // Algebraic relations.
    let wink_l = out.get("Fac_Eye_L_Wink").cloned().unwrap_or_else(zero);
    let wink_r = mirrored(&wink_l);
    out.insert("Fac_Eye_R_Wink".into(), wink_r.clone());
    let mut close = zero();
    for i in 0..nv {
        for c in 0..3 {
            close[i][c] = wink_l[i][c] + wink_r[i][c];
        }
    }
    out.insert("Fac_Eye_Close".into(), close.clone());
    let mut half = zero();
    for i in 0..nv {
        for c in 0..3 {
            half[i][c] = close[i][c] * 0.5;
        }
    }
    out.insert("Fac_Eye_HalfClose".into(), half);
    let open_l = out.get("Fac_Eye_L_Open").cloned().unwrap_or_else(zero);
    let open_r = mirrored(&open_l);
    out.insert("Fac_Eye_R_Open".into(), open_r);
    for (l, r) in [
        ("Fac_Mth_L_Up", "Fac_Mth_R_Up"),
        ("Fac_Mth_L_Down", "Fac_Mth_R_Down"),
        ("Fac_Mth_L_In", "Fac_Mth_R_In"),
        ("Fac_Mth_L_Out", "Fac_Mth_R_Out"),
    ] {
        let src = out.get(l).cloned().unwrap_or_else(zero);
        let dst = mirrored(&src);
        out.insert(r.into(), dst);
    }
    out
}

// ---------- stage 6: bone table ----------

type BoneRow = (String, [f64; 3], [f64; 3], Option<String>);

fn prow(
    rows: &mut Vec<BoneRow>,
    name: String,
    head: [f64; 3],
    tail: [f64; 3],
    parent: Option<String>,
) {
    rows.push((name, head, tail, parent));
}

/// The 54-row bone table. Joint sources (measured on the dumps):
/// spine z's are template constants scaled by ZS; the clavicle adds
/// 0.144 * RS to the spec shoulder; arm joints are the scaled spec
/// points; the hand tail is the wrist plus a constant offset; finger
/// bones run along the build_hand chains; leg joints use the spec
/// hip_x and constant knee/ankle/foot/toe positions; eye bones sit
/// at the scaled eye centres with a -0.0336 * RS tail offset.
pub fn bone_table(
    spec: &Value,
    chains_l: &std::collections::BTreeMap<String, Vec<[f64; 3]>>,
    chains_r: &std::collections::BTreeMap<String, Vec<[f64; 3]>>,
) -> Vec<BoneRow> {
    let zs = spec.get("z_scale").and_then(Value::as_f64).unwrap_or(1.0);
    let rs = spec
        .get("radial_scale")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);
    let face = spec.get("face").cloned().unwrap_or(Value::Null);
    let fg = |k: &str, d: f64| face.get(k).and_then(Value::as_f64).unwrap_or(d);
    let arm = spec.get("arm").cloned().unwrap_or(Value::Null);
    let pt = |key: &str, sign: f64| -> [f64; 3] {
        let a = arm.get(key).and_then(Value::as_array).expect("arm point");
        [
            sign * a[0].as_f64().unwrap_or(0.0),
            a[1].as_f64().unwrap_or(0.0),
            a[2].as_f64().unwrap_or(0.0),
        ]
    };
    let hip_x = spec
        .get("leg")
        .and_then(|l| l.get("hip_x"))
        .and_then(Value::as_f64)
        .unwrap_or(0.088);
    let m = |s: &str| format!("mixamorig:{s}");
    let mut rows: Vec<BoneRow> = Vec::new();
    let zc = |z: f64| [0.0, 0.0, z * zs];
    prow(&mut rows, m("Hips"), zc(0.93), zc(1.005), None);
    prow(&mut rows, m("Spine"), zc(1.005), zc(1.105), Some(m("Hips")));
    prow(
        &mut rows,
        m("Spine1"),
        zc(1.105),
        zc(1.225),
        Some(m("Spine")),
    );
    prow(
        &mut rows,
        m("Spine2"),
        zc(1.225),
        zc(1.415),
        Some(m("Spine1")),
    );
    prow(&mut rows, m("Neck"), zc(1.435), zc(1.5), Some(m("Spine2")));
    prow(&mut rows, m("Head"), zc(1.5), zc(1.68), Some(m("Neck")));
    let eye = |sign: f64| -> [f64; 3] {
        [
            sign * fg("eye_x", 0.0325),
            fg("eyeball_centre_y", -0.0414),
            fg("eye_z", 1.578),
        ]
    };
    fn arm_side(
        rows: &mut Vec<BoneRow>,
        sign: f64,
        side_name: &str,
        pt: &dyn Fn(&str, f64) -> [f64; 3],
        rs: f64,
        zs: f64,
        chains: &std::collections::BTreeMap<String, Vec<[f64; 3]>>,
    ) {
        let m = |s: &str| format!("mixamorig:{s}");
        let shoulder = pt("shoulder", sign);
        let arm_head = [shoulder[0] + sign * 0.144 * rs, shoulder[1], shoulder[2]];
        prow(
            rows,
            m(&format!("{side_name}Shoulder")),
            shoulder,
            arm_head,
            Some(m("Spine2")),
        );
        let elbow = pt("elbow", sign);
        let wrist = pt("wrist", sign);
        prow(
            rows,
            m(&format!("{side_name}Arm")),
            arm_head,
            elbow,
            Some(m(&format!("{side_name}Shoulder"))),
        );
        prow(
            rows,
            m(&format!("{side_name}ForeArm")),
            elbow,
            wrist,
            Some(m(&format!("{side_name}Arm"))),
        );
        let hand_tail = [
            wrist[0] + sign * 0.014 * rs,
            wrist[1] + 0.004 * rs,
            wrist[2] - 0.088 * zs,
        ];
        prow(
            rows,
            m(&format!("{side_name}Hand")),
            wrist,
            hand_tail,
            Some(m(&format!("{side_name}ForeArm"))),
        );
        for (key, cap) in [
            ("thumb", "Thumb"),
            ("index", "Index"),
            ("middle", "Middle"),
            ("ring", "Ring"),
            ("pinky", "Pinky"),
        ] {
            let ch = &chains[key];
            for k in 0..3 {
                let parent = if k == 0 {
                    m(&format!("{side_name}Hand"))
                } else {
                    m(&format!("{side_name}Hand{cap}{k}"))
                };
                prow(
                    rows,
                    m(&format!("{side_name}Hand{cap}{}", k + 1)),
                    ch[k],
                    ch[k + 1],
                    Some(parent),
                );
            }
        }
    }
    fn leg_side(rows: &mut Vec<BoneRow>, sign: f64, side_name: &str, hip_x: f64, rs: f64, zs: f64) {
        let m = |s: &str| format!("mixamorig:{s}");
        // hip_x arrives already RS-scaled in the scaled spec.
        let hip = [sign * hip_x, 0.0, 0.885 * zs];
        let knee = [sign * 0.096 * rs, 0.0, 0.475 * zs];
        let ankle = [sign * 0.1 * rs, 0.004 * rs, 0.095 * zs];
        let foot_t = [sign * 0.1 * rs, -0.055 * rs, 0.04 * zs];
        let toe_t = [sign * 0.1 * rs, -0.155 * rs, 0.028 * zs];
        prow(
            rows,
            m(&format!("{side_name}UpLeg")),
            hip,
            knee,
            Some(m("Hips")),
        );
        prow(
            rows,
            m(&format!("{side_name}Leg")),
            knee,
            ankle,
            Some(m(&format!("{side_name}UpLeg"))),
        );
        prow(
            rows,
            m(&format!("{side_name}Foot")),
            ankle,
            foot_t,
            Some(m(&format!("{side_name}Leg"))),
        );
        prow(
            rows,
            m(&format!("{side_name}ToeBase")),
            foot_t,
            toe_t,
            Some(m(&format!("{side_name}Foot"))),
        );
    }
    let e = eye(1.0);
    prow(
        &mut rows,
        m("LeftEye"),
        e,
        [e[0], e[1] - 0.0336 * rs, e[2]],
        Some(m("Head")),
    );
    arm_side(&mut rows, 1.0, "Left", &pt, rs, zs, chains_l);
    leg_side(&mut rows, 1.0, "Left", hip_x, rs, zs);
    let e = eye(-1.0);
    prow(
        &mut rows,
        m("RightEye"),
        e,
        [e[0], e[1] - 0.0336 * rs, e[2]],
        Some(m("Head")),
    );
    arm_side(&mut rows, -1.0, "Right", &pt, rs, zs, chains_r);
    leg_side(&mut rows, -1.0, "Right", hip_x, rs, zs);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mini_spec() -> Value {
        let torso: Vec<Value> = (0..12)
            .map(|i| json!([1.45 - 0.05 * i as f64, 0.12, 0.09, 0.0]))
            .collect();
        let pelvis: Vec<Value> = (0..7)
            .map(|i| json!([0.97 - 0.03 * i as f64, 0.16, 0.09, 0.0]))
            .collect();
        let leg_secs: Vec<Value> = (0..13)
            .map(|i| json!([0.9 - 0.07 * i as f64, 0.08, 0.085, 0.0]))
            .collect();
        let head: Vec<Value> = (0..18)
            .map(|i| {
                json!([
                    1.452 + 0.013 * i as f64,
                    0.05,
                    0.06,
                    0.0,
                    if i == 0 { 24 } else { 32 }
                ])
            })
            .collect();
        json!({
            "z_scale": 1.0,
            "torso_sections": torso,
            "bust": {"amp": 0.03, "sigma": 0.05, "z": 1.225},
            "pelvis_sections": pelvis,
            "leg_mat": "Trouser",
            "leg": {
                "hip_x": 0.085,
                "ring_segments": 16,
                "toe_cap": [0.02, -0.1],
                "sections": leg_secs
            },
            "arm": {
                "shoulder": [0.17, 0.0, 1.398],
                "elbow": [0.24, 0.005, 1.128],
                "wrist": [0.27, 0.008, 0.878],
                "radii": [0.052, 0.049, 0.043, 0.036, 0.039, 0.035, 0.029, 0.026],
                "ring_segments": 12
            },
            "head_sections": head
        })
    }

    #[test]
    fn smoothstep_endpoints_and_midpoint() {
        assert_eq!(smoothstep(-0.5), 0.0);
        assert_eq!(smoothstep(0.5), 0.5);
        assert_eq!(smoothstep(1.5), 1.0);
    }

    #[test]
    fn torso_weights_match_dump_samples() {
        // heir ring 0 (z = 1.452): Neck 0.995328 / Head 0.004672
        let w = torso_weights(1.452, 1.0);
        let neck = w.iter().find(|(b, _)| b.ends_with("Neck")).unwrap().1;
        let head = w.iter().find(|(b, _)| b.ends_with("Head")).unwrap().1;
        assert!((neck - 0.995328).abs() < 1e-5, "neck {neck}");
        assert!((head - 0.004672).abs() < 1e-5, "head {head}");
        // heir ring 10 (z = 0.99): Hips 0.216 / Spine 0.784
        let w = torso_weights(0.99, 1.0);
        let hips = w.iter().find(|(b, _)| b.ends_with("Hips")).unwrap().1;
        let spine = w.iter().find(|(b, _)| b == "mixamorig:Spine").unwrap().1;
        assert!((hips - 0.216).abs() < 1e-5, "hips {hips}");
        assert!((spine - 0.784).abs() < 1e-5, "spine {spine}");
    }

    #[test]
    fn torso_shape_and_uv_hash() {
        let part = build_torso(&mini_spec());
        assert_eq!(part.verts.len(), 289);
        assert_eq!(part.faces.len(), 552);
        // The torso UV layout is spec-independent; its hash is the
        // measured constant of record from the oracle dumps.
        assert_eq!(
            part.uv_hash(),
            "2d182d9de972f4a54d148c6a004a400d4c42bc08cbe9bced41bfea9a6a57e298"
        );
    }

    #[test]
    #[allow(clippy::excessive_precision)]
    fn head_field_matches_probe_anchors() {
        // Anchor values from the stage-1 probe corpus (cylinder grid
        // at the template landmarks): the chin peak, the nose peak
        // profile point, the carve peak, the lip peak.
        let cases = [
            ((0.0, -0.0595, 1.480), -0.0042000004045131484),
            ((0.0, -0.0595, 1.556), -0.012802515770470617),
            ((0.0298, -0.0478, 1.578), 0.0031634570251534368),
            ((0.0, -0.0595, 1.514), -0.0038016127620661201),
            ((-0.02, -0.03, 1.568), 0.0016366794052373283),
        ];
        for ((x, y, z), want) in cases {
            let got = head_field(x, y, z, 1.514, 1.578);
            assert!(
                (got - want).abs() < 1e-9,
                "field({x}, {y}, {z}) = {got}, want {want}"
            );
        }
        // The back half is exactly zero.
        assert!(head_field(0.03, 0.04, 1.578, 1.514, 1.578).abs() < 1e-30);
        assert_eq!(carve_k(0.03, 0.0), 0.0);
        assert_eq!(carve_k(0.03, 0.04), 0.0);
    }


    #[test]
    #[allow(clippy::excessive_precision)]
    fn class_w_laws_reproduce_adopted_constants() {
        // GATE EVIDENCE ONLY (R1): the adopted Class W constants, kept
        // here as the Layer-1 comparison anchor. No build-path code
        // reads them. Band of record: max abs deviation <= 2e-6.
        let band = 2e-6;
        // LEG_R1 (z=0.82), LEG_R5 (z=0.475), LEG_R10 (z=0.095)
        let leg_cases: [(f64, [(&str, f64); 2]); 3] = [
            (0.82, [("mixamorig:Hips", 0.15624989941717343), ("mixamorig:LeftUpLeg", 0.8437501005828265)]),
            (0.475, [("mixamorig:LeftUpLeg", 0.3855256497398753), ("mixamorig:LeftLeg", 0.6144743502601246)]),
            (0.095, [("mixamorig:LeftLeg", 0.07407406303617725), ("mixamorig:LeftFoot", 0.9259259369638227)]),
        ];
        for (z, want) in leg_cases {
            let got = leg_weights(z, 1.0, "mixamorig:LeftUpLeg", "mixamorig:LeftLeg", "mixamorig:LeftFoot");
            assert_eq!(got.len(), 2, "leg z={z}");
            for (bone, w) in want {
                let g = got.iter().find(|(b, _)| b == bone).unwrap().1;
                assert!((g - w).abs() <= band, "leg {bone} z={z}: {g} vs {w}");
            }
        }
        // PELVIS_R4 (z=0.825), PELVIS_R5 (z=0.80)
        let got = pelvis_weights(0.825, 1.0, "mixamorig:LeftUpLeg");
        let hips = got.iter().find(|(b, _)| b == "mixamorig:Hips").unwrap().1;
        let up = got.iter().find(|(b, _)| b == "mixamorig:LeftUpLeg").unwrap().1;
        assert!((hips - 0.3761571176626256).abs() <= band, "pelvis r4 hips {hips}");
        assert!((up - 0.4791528805325288).abs() <= band, "pelvis r4 upleg {up}");
        let got = pelvis_weights(0.80, 1.0, "mixamorig:LeftUpLeg");
        assert_eq!(got.len(), 1);
        assert!((got[0].1 - 0.9999999999998149).abs() <= band, "pelvis r5 {}", got[0].1);
        // HEAD_RING_HEAD_W at the template ring z's 1.452..1.492
        let head_cases: [(f64, f64); 5] = [
            (1.452, 0.0),
            (1.46, 0.006587008836961232),
            (1.47, 0.19825156298104907),
            (1.48, 0.5356879704405809),
            (1.492, 0.9049775070354076),
        ];
        for (z, want) in head_cases {
            let g = head_ring_head_w(z);
            assert!((g - want).abs() <= band, "head z={z}: {g} vs {want}");
        }
    }

    #[test]
    fn head_zone_landmark_matches_dump_positions() {
        // Positions and zones of record from the O4 dumps
        // (heir-b2 and prima-prefill build_head loft verts),
        // with each dump's own spec landmarks and section z's.
        let heir_zs: Vec<f64> = vec![
            1.452, 1.46, 1.47, 1.48, 1.492, 1.505, 1.52, 1.535, 1.552, 1.568, 1.578, 1.59,
            1.604, 1.618, 1.634, 1.65, 1.664, 1.676,
        ];
        let hz = |p: [f64; 3]| head_zone_landmark(p, 0.031525, 1.578, 1.514, &heir_zs);
        assert_eq!(hz([-0.0470, -0.0391, 1.578]), "LID_U_R");
        assert_eq!(hz([0.0130, -0.0552, 1.578]), "LID_U_L");
        assert_eq!(hz([-0.0473, -0.0398, 1.568]), "LID_L_R");
        assert_eq!(hz([0.0, -0.0592, 1.578]), "SKIN");
        assert_eq!(hz([0.0552, -0.0313, 1.578]), "SKIN");
        // LIP: a front vert between the mouth-bracketing rings.
        assert_eq!(hz([0.0, -0.055, 1.505]), "LIP");
        assert_eq!(hz([0.03, -0.055, 1.505]), "SKIN");
        // prima-prefill: fewer rings, landmarks shifted; the
        // singleton LID verts at her top ring and the SKIN
        // vert between them are the drift-prone cases.
        let prima_zs: Vec<f64> = vec![
            1.42606728, 1.43588868, 1.44571008, 1.45946004, 1.4781207, 1.50070992,
            1.52428128, 1.54981692, 1.56945972, 1.59303108, 1.6156203, 1.63231668,
            1.64606664,
        ];
        let pz = |p: [f64; 3]| {
            head_zone_landmark(p, 0.0325, 1.54981692, 1.48695996, &prima_zs)
        };
        assert_eq!(pz([0.0191, -0.0397, 1.63231668]), "LID_U_L");
        assert_eq!(pz([-0.0191, -0.0397, 1.63231668]), "LID_U_R");
        assert_eq!(pz([0.0098, -0.0422, 1.63231668]), "SKIN");
        assert_eq!(pz([-0.0499, -0.0422, 1.52428128]), "LID_L_R");
    }

    #[test]
    fn pelvis_and_arm_and_head_counts() {
        let spec = mini_spec();
        let pelvis = build_pelvis_legs(&spec);
        assert_eq!(pelvis.verts.len(), 587);
        assert_eq!(pelvis.faces.len(), 1112);
        let (arm, ring, _) = build_arm(&spec, 1.0);
        assert_eq!(arm.verts.len(), 97);
        assert_eq!(arm.faces.len(), 96);
        assert_eq!(ring.len(), 12);
        let head = build_head_loft(&spec);
        assert_eq!(head.verts.len(), 569);
        assert_eq!(head.faces.len(), 1112);
    }
}
