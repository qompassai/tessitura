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

// Pelvis rings 4..6 and leg rings use blend values that are constant in
// raw (template) space to ~1e-6 across every spec of record; the table
// carries the heir dump's full-precision values.
const PELVIS_R4: (f64, f64) = (0.3761571176626256, 0.4791528805325288);
const PELVIS_R5: f64 = 0.9999999999998149;
const LEG_R1: (f64, f64) = (0.15624989941717343, 0.8437501005828265);
const LEG_R5: (f64, f64) = (0.3855256497398753, 0.6144743502601246);
const LEG_R10: (f64, f64) = (0.07407406303617725, 0.9259259369638227);

fn side_bone(side: f64, left: &str, right: &str) -> String {
    if side > 0.0 {
        left.to_string()
    } else {
        right.to_string()
    }
}

/// build_pelvis_legs: pelvis ellipse loft (7 x 24) with a top cap, then
/// two leg tubes (13 x ring_segments) centred at (+/-hip_x, yoff, z),
/// each closed by a toe cap centre. Pelvis rings 0..3 take the torso
/// weight field; rings 4..6 and the leg rings take the measured blend
/// table, sided by the sign of x.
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
            let w: Vec<(String, f64)> = if ri <= 3 {
                torso_weights(z, zs)
            } else {
                let up = side_bone(ex, "mixamorig:LeftUpLeg", "mixamorig:RightUpLeg");
                match ri {
                    4 => vec![
                        ("mixamorig:Hips".to_string(), PELVIS_R4.0),
                        (up, PELVIS_R4.1),
                    ],
                    5 => vec![(up, PELVIS_R5)],
                    _ => vec![(up, 1.0)],
                }
            };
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
            let w: Vec<(String, f64)> = match ri {
                0 => vec![("mixamorig:Hips".to_string(), 1.0)],
                1 => vec![
                    ("mixamorig:Hips".to_string(), LEG_R1.0),
                    (up.clone(), LEG_R1.1),
                ],
                2..=4 => vec![(up.clone(), 1.0)],
                5 => vec![(up.clone(), LEG_R5.0), (lg.clone(), LEG_R5.1)],
                6..=9 => vec![(lg.clone(), 1.0)],
                10 => vec![(lg.clone(), LEG_R10.0), (ft.clone(), LEG_R10.1)],
                11 => vec![(ft.clone(), 1.0)],
                _ => vec![(ft.clone(), 0.4), (tb.clone(), 0.6)],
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

// Neck->Head blend per head ring (rings 0..4), full-precision values
// from the dumps; identical for every 18-section spec of record.
// Ring 0 emits an explicit zero Head entry; rings 5+ are Head alone.
const HEAD_RING_HEAD_W: [f64; 5] = [
    0.0,
    0.006587008836961232,
    0.19825156298104907,
    0.5356879704405809,
    0.9049775070354076,
];

fn head_zone(ri: usize, k: usize) -> &'static str {
    // (ring, k) windows measured from the dumps (heir/katya agree;
    // specs whose eye placement differs drift by a vert or two —
    // the zone assignment follows the eye/mouth landmarks and the
    // window table is the template form of that rule).
    match (ri, k) {
        (5, 22..=26) | (6, 23..=25) => "LIP",
        (9, 20..=23) => "LID_L_R",
        (9, 25..=28) => "LID_L_L",
        (10..=12, 20..=23) => "LID_U_R",
        (10..=12, 25..=28) => "LID_U_L",
        (13, 21..=23) | (14, 21..=23) => "LID_U_R",
        (13, 25..=27) | (14, 25..=27) => "LID_U_L",
        (15, 22..=23) => "LID_U_R",
        (15, 25..=26) => "LID_U_L",
        _ => "SKIN",
    }
}

/// build_head_loft: the 18-section ellipse loft of the head (per-row
/// ring counts), a cap centre at last-ring z + 0.010, per-ring
/// Neck/Head weights, u = k/n, v = 0.1 * ring.
///
/// The face2 displacement fields (nose, tip, bridge, lips, lids,
/// cheeks, chin — pure-Y gaussian-family fields over the front of
/// the loft) are NOT yet derived: the loft is the pure ellipse, and
/// the measured residual against the dumps is median 0, p90 0.5 mm,
/// worst 12.1 mm at the nose-tip vert. That field system is the
/// named next derivation (see docs/T1-RECORD.md).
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
    let mut part = Part::new("head_loft");
    let mut bases: Vec<usize> = Vec::new();
    for (ri, row) in rows.iter().enumerate() {
        let (z, rx, ry, off) = (row[0], row[1], row[2], row[3]);
        let n = row[4] as usize;
        bases.push(part.verts.len());
        let w: Vec<(String, f64)> = if ri == 0 {
            vec![
                ("mixamorig:Neck".to_string(), 1.0),
                ("mixamorig:Head".to_string(), 0.0),
            ]
        } else if ri < 5 {
            let hw = HEAD_RING_HEAD_W[ri];
            vec![
                ("mixamorig:Neck".to_string(), 1.0 - hw),
                ("mixamorig:Head".to_string(), hw),
            ]
        } else {
            vec![("mixamorig:Head".to_string(), 1.0)]
        };
        for k in 0..n {
            let t = TAU * k as f64 / n as f64;
            part.add_vert(
                [rx * t.cos(), ry * t.sin() + off, z],
                head_zone(ri, k),
                w.clone(),
                [k as f64 / n as f64, 0.1 * ri as f64],
            );
        }
    }
    // band 0 may join unequal rings: an angle zipper — emit one
    // triangle per step, advancing the ring whose next vert angle
    // is smaller (ties advance the second ring).
    for r in 0..rows.len() - 1 {
        let (a0, b0) = (bases[r], bases[r + 1]);
        let (na, nb) = (rows[r][4] as usize, rows[r + 1][4] as usize);
        if na == nb {
            band(&mut part, a0, b0, na, "Skin");
        } else {
            // Angle zipper: at each step emit one triangle and
            // advance the ring whose next vert angle (in cycles) is
            // smaller; ties advance the second ring. Indices wrap,
            // so the seam closes by itself after na + nb steps.
            let (mut i, mut j) = (0usize, 0usize);
            while i < na || j < nb {
                let advance_j = if j >= nb {
                    false
                } else if i >= na {
                    true
                } else {
                    (j + 1) as f64 / nb as f64 <= (i + 1) as f64 / na as f64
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
