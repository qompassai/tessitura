//! The BaB geometry construction, ported to Rust at absorption
//! phase A1 (2026-12-04): the loft, the bust/glute bump shaping,
//! the per-component winding fix, and the position-function
//! weight fields of the Python builder of record (oracle B2 in
//! `oracle/bab-manifest.json`, sha256 `59507c57…`), expressed
//! over the station tables and sampling constants frozen in
//! `bab_spec` at A0.
//!
//! The port is pointwise: every formula below mirrors the
//! builder of record's own expression order, so the equivalence
//! gate (assessment §7, phase A1) is a measurement-A dump diff
//! against the B2 npz of record — per-array max delta for
//! basis / weights / faces within the band pre-registered in
//! the absorption record (§A1.0), plus the topology gate
//! (closed, 0 boundary / 0 non-manifold edges) reproduced.
//!
//! What A1 does NOT contain: the 51 parameter field rules and
//! the calibration machinery (A2 — the `Part` built here is the
//! neutral basis only), the head seat (A3), and any sampling
//! other than the frozen cage constants (A4). The builder of
//! record's armature table is carried here only as the bone
//! *names* the weight fields write into; the head/tail table
//! itself is assembly data, not geometry, and lands with the
//! parameter layer.
//!
//! Conventions carried from the assessment (§2): the `Part`
//! carries the full weight pairs per vertex (not the npz's
//! top-3 export), in bone-table order. The top-3 view is
//! derived for the dump only, by [`top3`].

use std::collections::HashMap;
use std::f64::consts::PI;

use crate::bab_spec;
use crate::part::Part;

/// The builder of record's 19-bone estate table, in its own
/// order: the weight wall's columns and the dump's `widx`
/// indices are positions in this table.
pub const BONE_NAMES: [&str; 19] = [
    "pelvis",
    "spine",
    "chest",
    "neck",
    "head",
    "clavicle.L",
    "upperarm.L",
    "forearm.L",
    "hand.L",
    "thigh.L",
    "shin.L",
    "foot.L",
    "clavicle.R",
    "upperarm.R",
    "forearm.R",
    "hand.R",
    "thigh.R",
    "shin.R",
    "foot.R",
];

/// Bone-table positions, for readable weight-field code.
mod bone {
    pub const PELVIS: usize = 0;
    pub const SPINE: usize = 1;
    pub const CHEST: usize = 2;
    pub const NECK: usize = 3;
    pub const HEAD: usize = 4;
    pub const CLAVICLE_L: usize = 5;
    pub const UPPERARM_L: usize = 6;
    pub const FOREARM_L: usize = 7;
    pub const HAND_L: usize = 8;
    pub const THIGH_L: usize = 9;
    pub const SHIN_L: usize = 10;
    pub const FOOT_L: usize = 11;
    pub const CLAVICLE_R: usize = 12;
    pub const UPPERARM_R: usize = 13;
    pub const FOREARM_R: usize = 14;
    pub const HAND_R: usize = 15;
    pub const THIGH_R: usize = 16;
    pub const SHIN_R: usize = 17;
    pub const FOOT_R: usize = 18;
}

/// The station tables the loft is built from: the frozen
/// `bab_spec` tables, or a planted variant of them (the A1
/// positive control, [`BabTables::planted_perturbation`]).
#[derive(Debug, Clone)]
pub struct BabTables {
    pub lobes: Vec<[f64; 6]>,
    pub singles: Vec<[f64; 4]>,
    pub arms: Vec<[f64; 3]>,
}

impl BabTables {
    /// The tables of record, copied out of the frozen dialect.
    pub fn of_record() -> BabTables {
        BabTables {
            lobes: bab_spec::LOBES
                .iter()
                .map(|r| [r[0], r[1], r[2], r[3], r[4], r[5]])
                .collect(),
            singles: bab_spec::SINGLES
                .iter()
                .map(|r| [r[0], r[1], r[2], r[3]])
                .collect(),
            arms: bab_spec::ARMS.iter().map(|r| [r[0], r[1], r[2]]).collect(),
        }
    }

    /// The A1 gate's planted perturbation (absorption record
    /// §A1.0): LOBES row 0 `cx` × 1.01, in memory only. The dump
    /// diff must FAIL a body built from these tables, naming
    /// basis — a diff harness that passes this body is itself
    /// failed.
    pub fn planted_perturbation() -> BabTables {
        let mut tables = BabTables::of_record();
        tables.lobes[0][1] *= 1.01;
        tables
    }
}

/// The built neutral body: the `Part` contract surface plus
/// the full weight wall the dump and the gates read.
#[derive(Debug, Clone)]
pub struct BabBody {
    pub part: Part,
    /// Per-vertex weights over the full 19-bone table, in
    /// [`BONE_NAMES`] order, normalised to sum 1 per vertex.
    pub wall: Vec<[f64; 19]>,
}

/// The per-vertex construction channels the parameter rules
/// read (the builder's meta `M`), exposed at A2: part and
/// side classification, the local section axis and radius,
/// and the front/back/bust/glute field weights. Every
/// channel is a function of the pre-bump loft position,
/// exactly as the builder of record computes them.
#[derive(Debug, Clone)]
pub struct BabMeta {
    /// Component per vertex: 0 main loft, 1 left arm, 2 right arm.
    pub part: Vec<i32>,
    /// Side per vertex as a float (-1, 0, +1), the builder's
    /// own representation.
    pub side: Vec<f64>,
    /// Local section centre x per vertex.
    pub ax: Vec<f64>,
    /// Local section centre y per vertex.
    pub ay: Vec<f64>,
    /// Local section y-radius per vertex.
    pub bsec: Vec<f64>,
    /// Front surface field (main loft only, 0 elsewhere).
    pub front_w: Vec<f64>,
    /// Back surface field (main loft only, 0 elsewhere).
    pub back_w: Vec<f64>,
    /// Bust bump field (main loft only, 0 elsewhere).
    pub bust_w: Vec<f64>,
    /// Glute bump field (main loft only, 0 elsewhere).
    pub glute_w: Vec<f64>,
    /// UV u per vertex.
    pub u: Vec<f64>,
    /// UV v per vertex.
    pub v: Vec<f64>,
}

fn s01(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn gz(z: f64, c: f64, w: f64) -> f64 {
    let q = (z - c) / w;
    (-0.5 * (q * q)).exp()
}

/// The superellipse shaping of the loft outlines:
/// `sign(v) * |v|^e` at the frozen outline exponent.
fn sexp(v: f64) -> f64 {
    if v == 0.0 {
        0.0
    } else {
        v.signum() * v.abs().powf(bab_spec::OUTLINE_EXPONENT)
    }
}

/// Midpoint densification of a station table, the builder's
/// `densify` iterated `levels` times (the sampling's
/// densify_levels; the cage profile passes the frozen
/// DENSIFY_LEVELS).
fn densify<const N: usize>(rows: &[[f64; N]], levels: u64) -> Vec<[f64; N]> {
    let mut current: Vec<[f64; N]> = rows.to_vec();
    for _ in 0..levels {
        let mut out = Vec::with_capacity(2 * current.len() - 1);
        out.push(current[0]);
        for pair in current.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let mut mid = [0.0; N];
            for (i, m) in mid.iter_mut().enumerate() {
                *m = (a[i] + b[i]) / 2.0;
            }
            out.push(mid);
            out.push(b);
        }
        current = out;
    }
    current
}

/// Per-vertex construction channels, the builder's `meta`:
/// every channel is a function of position, carried because
/// the weight fields (and, at A2, the parameter rules) read
/// them.
struct Meta {
    part: Vec<i32>,
    side: Vec<i32>,
    ax: Vec<f64>,
    ay: Vec<f64>,
    bsec: Vec<f64>,
    u: Vec<f64>,
    v: Vec<f64>,
}

impl Meta {
    fn new() -> Meta {
        Meta {
            part: Vec::new(),
            side: Vec::new(),
            ax: Vec::new(),
            ay: Vec::new(),
            bsec: Vec::new(),
            u: Vec::new(),
            v: Vec::new(),
        }
    }
}

/// The raw loft: verts, faces, per-component face lists (the
/// winding fix decides per component), and the meta channels —
/// positions still pre-bump.
struct RawLoft {
    verts: Vec<[f64; 3]>,
    faces: Vec<Vec<u32>>,
    comp_faces: [Vec<usize>; 3],
    meta: Meta,
}

const COMP_MAIN: usize = 0;
const COMP_ARM_L: usize = 1;
const COMP_ARM_R: usize = 2;

/// One vertex's construction channels, bundled for `add_vert`.
struct MetaRow {
    part: i32,
    side: i32,
    ax: f64,
    ay: f64,
    bsec: f64,
    u: f64,
    v: f64,
}

impl RawLoft {
    fn add_vert(&mut self, pos: [f64; 3], meta: MetaRow) -> u32 {
        self.verts.push(pos);
        self.meta.part.push(meta.part);
        self.meta.side.push(meta.side);
        self.meta.ax.push(meta.ax);
        self.meta.ay.push(meta.ay);
        self.meta.bsec.push(meta.bsec);
        self.meta.u.push(meta.u);
        self.meta.v.push(meta.v);
        (self.verts.len() - 1) as u32
    }

    fn add_face(&mut self, comp: usize, indices: Vec<u32>) {
        self.faces.push(indices);
        self.comp_faces[comp].push(self.faces.len() - 1);
    }
}

fn build_loft(tables: &BabTables, sampling: bab_spec::Sampling) -> RawLoft {
    let n_main = sampling.main_ring as usize;
    let n_arm = sampling.arm_ring as usize;
    // The two-lobe ring is 1 tip + (R/2−1) arc + 1 tip +
    // (R/2−1) arc verts: R must be even and at least 6.
    // Both profiles of record satisfy this; the assert is
    // the construction's contract, not a tunable.
    assert!(
        n_main >= 6 && n_main.is_multiple_of(2),
        "the two-lobe ring needs an even main ring of at least 6"
    );
    let half = n_main / 2;
    let arc = half - 1;
    let mut loft = RawLoft {
        verts: Vec::new(),
        faces: Vec::new(),
        comp_faces: [Vec::new(), Vec::new(), Vec::new()],
        meta: Meta::new(),
    };

    // Main loft: densified two-lobe rows, then single-outline
    // rows, every ring at MAIN_RING verts.
    let lobe_rows = densify(&tables.lobes, sampling.densify_levels);
    let single_rows = densify(&tables.singles, sampling.densify_levels);
    let nr = lobe_rows.len() + single_rows.len();
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(nr);
    for (ri, row) in lobe_rows.iter().enumerate() {
        let (z, cx, a, b, cy, notch) = (row[0], row[1], row[2], row[3], row[4], row[5]);
        let vfrac = ri as f64 / (nr - 1) as f64;
        let mut idx = Vec::with_capacity(n_main);
        idx.push(loft.add_vert(
            [0.0, cy - b + notch * (b - 0.014), z],
            MetaRow {
                part: 0,
                side: 0,
                ax: 0.0,
                ay: cy,
                bsec: b,
                u: 0.0,
                v: vfrac,
            },
        ));
        for j in 0..arc {
            let psi = -PI / 2.0 + PI * (j as f64) / ((arc - 1) as f64);
            let x = cx + a * sexp(psi.cos());
            let y = cy + b * sexp(psi.sin());
            idx.push(loft.add_vert(
                [x, y, z],
                MetaRow {
                    part: 0,
                    side: 1,
                    ax: cx,
                    ay: cy,
                    bsec: b,
                    u: (1 + j) as f64 / (n_main as f64),
                    v: vfrac,
                },
            ));
        }
        idx.push(loft.add_vert(
            [0.0, cy + b - notch * (b - 0.014), z],
            MetaRow {
                part: 0,
                side: 0,
                ax: 0.0,
                ay: cy,
                bsec: b,
                u: (half as f64) / (n_main as f64),
                v: vfrac,
            },
        ));
        for j in 0..arc {
            let psi = PI / 2.0 - PI * (j as f64) / ((arc - 1) as f64);
            let x = -(cx + a * sexp(psi.cos()));
            let y = cy + b * sexp(psi.sin());
            idx.push(loft.add_vert(
                [x, y, z],
                MetaRow {
                    part: 0,
                    side: -1,
                    ax: -cx,
                    ay: cy,
                    bsec: b,
                    u: (half + 1 + j) as f64 / (n_main as f64),
                    v: vfrac,
                },
            ));
        }
        rings.push(idx);
    }
    for (ri, row) in single_rows.iter().enumerate() {
        let (z, a, b, cy) = (row[0], row[1], row[2], row[3]);
        let vfrac = (lobe_rows.len() + ri) as f64 / (nr - 1) as f64;
        let mut idx = Vec::with_capacity(n_main);
        for k in 0..n_main {
            let th = -PI / 2.0 + 2.0 * PI * (k as f64) / (n_main as f64);
            let x = a * sexp(th.cos());
            let y = cy + b * sexp(th.sin());
            let side = if x > 1e-9 {
                1
            } else if x < -1e-9 {
                -1
            } else {
                0
            };
            idx.push(loft.add_vert(
                [x, y, z],
                MetaRow {
                    part: 0,
                    side,
                    ax: 0.0,
                    ay: cy,
                    bsec: b,
                    u: k as f64 / (n_main as f64),
                    v: vfrac,
                },
            ));
        }
        rings.push(idx);
    }
    for pair in rings.windows(2) {
        let (r0, r1) = (&pair[0], &pair[1]);
        for k in 0..n_main {
            let k2 = (k + 1) % n_main;
            loft.add_face(COMP_MAIN, vec![r0[k], r0[k2], r1[k2], r1[k]]);
        }
    }
    // Sole cap: a centre vert and a fan over the first ring.
    let sole_c = loft.add_vert(
        [0.0, -0.05, -0.002],
        MetaRow {
            part: 0,
            side: 0,
            ax: 0.0,
            ay: -0.05,
            bsec: 0.1,
            u: 0.5,
            v: 0.0,
        },
    );
    let r0 = rings[0].clone();
    for k in 0..n_main {
        loft.add_face(COMP_MAIN, vec![sole_c, r0[(k + 1) % n_main], r0[k]]);
    }
    // Neck cap: a centre vert and a fan over the last ring.
    let neck_c = loft.add_vert(
        [0.0, -0.003, 1.618],
        MetaRow {
            part: 0,
            side: 0,
            ax: 0.0,
            ay: -0.003,
            bsec: 0.06,
            u: 0.5,
            v: 1.0,
        },
    );
    let rn = rings[rings.len() - 1].clone();
    for k in 0..n_main {
        loft.add_face(COMP_MAIN, vec![neck_c, rn[k], rn[(k + 1) % n_main]]);
    }

    // Arm tubes: capped, intersecting the torso (the
    // intersection is a named property of the construction,
    // RECORD §9.6 — preserved as-is, not welded).
    let arm_rows = densify(&tables.arms, sampling.densify_levels);
    let na = arm_rows.len();
    for (side_sign, part_id, comp) in [(1.0, 1, COMP_ARM_L), (-1.0, 2, COMP_ARM_R)] {
        let mut arings: Vec<Vec<u32>> = Vec::with_capacity(na);
        for (ri, row) in arm_rows.iter().enumerate() {
            let (x0, ry, rz) = (row[0], row[1], row[2]);
            let mut idx = Vec::with_capacity(n_arm);
            for j in 0..n_arm {
                let mut ph = 2.0 * PI * (j as f64) / (n_arm as f64);
                if side_sign < 0.0 {
                    ph = -ph;
                }
                let y = ry * ph.sin();
                let z = bab_spec::ARM_Z + rz * ph.cos();
                idx.push(loft.add_vert(
                    [side_sign * x0, y, z],
                    MetaRow {
                        part: part_id,
                        side: side_sign as i32,
                        ax: side_sign * x0,
                        ay: 0.0,
                        bsec: rz,
                        u: j as f64 / (n_arm as f64),
                        v: ri as f64 / (na - 1) as f64,
                    },
                ));
            }
            arings.push(idx);
        }
        for pair in arings.windows(2) {
            let (r0, r1) = (&pair[0], &pair[1]);
            for j in 0..n_arm {
                let j2 = (j + 1) % n_arm;
                loft.add_face(comp, vec![r0[j], r0[j2], r1[j2], r1[j]]);
            }
        }
        let tip = loft.add_vert(
            [side_sign * 0.85, 0.0, bab_spec::ARM_Z],
            MetaRow {
                part: part_id,
                side: side_sign as i32,
                ax: side_sign * 0.85,
                ay: 0.0,
                bsec: 0.01,
                u: 0.5,
                v: 1.0,
            },
        );
        let rl = arings[arings.len() - 1].clone();
        for j in 0..n_arm {
            loft.add_face(comp, vec![tip, rl[j], rl[(j + 1) % n_arm]]);
        }
        let cap = loft.add_vert(
            [side_sign * arm_rows[0][0], 0.0, bab_spec::ARM_Z],
            MetaRow {
                part: part_id,
                side: side_sign as i32,
                ax: side_sign * arm_rows[0][0],
                ay: 0.0,
                bsec: arm_rows[0][2],
                u: 0.5,
                v: 0.0,
            },
        );
        let r0a = arings[0].clone();
        for j in 0..n_arm {
            loft.add_face(comp, vec![cap, r0a[(j + 1) % n_arm], r0a[j]]);
        }
    }
    loft
}

/// The bust/glute bump shaping: authored forms applied to the
/// main-loft points through the front/back section fields.
/// Returns the four field-weight channels (front, back, bust,
/// glute) as computed on the pre-bump positions — the
/// parameter rules read them as meta channels (A2).
fn apply_bump_shaping(loft: &mut RawLoft) -> [Vec<f64>; 4] {
    let n = loft.verts.len();
    let mut fields = [
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
    ];
    for i in 0..n {
        let [x, y, z] = loft.verts[i];
        let main = loft.meta.part[i] == 0;
        let m = if main { 1.0 } else { 0.0 };
        let ay = loft.meta.ay[i];
        let bsec = loft.meta.bsec[i].max(1e-6);
        let front_w = ((ay - y) / bsec).clamp(0.0, 1.0) * m;
        let back_w = ((y - ay) / bsec).clamp(0.0, 1.0) * m;
        let qx = (x.abs() - 0.075) / 0.058;
        let bust_w = (-(qx * qx)).exp() * gz(z, 1.295, 0.08) * front_w.powf(1.5) * m;
        let qg = (x.abs() - 0.085) / 0.062;
        let glute_w = (-(qg * qg)).exp() * gz(z, 0.925, 0.065) * back_w.powf(1.5) * m;
        fields[0].push(front_w);
        fields[1].push(back_w);
        fields[2].push(bust_w);
        fields[3].push(glute_w);
        let mut y = y;
        y -= 0.04 * bust_w;
        y += 0.018 * glute_w;
        loft.verts[i][1] = y;
    }
    fields
}

/// Signed volume over one component's faces, fan-triangulated
/// in the builder's own accumulation order — the winding fix
/// reads only its sign, exactly as the builder of record does.
fn signed_volume(verts: &[[f64; 3]], faces: &[Vec<u32>], idxs: &[usize]) -> f64 {
    let mut vol = 0.0;
    for &fi in idxs {
        let f = &faces[fi];
        let a = verts[f[0] as usize];
        for t in 1..f.len() - 1 {
            let b = verts[f[t] as usize];
            let c = verts[f[t + 1] as usize];
            let cr = [
                b[1] * c[2] - b[2] * c[1],
                b[2] * c[0] - b[0] * c[2],
                b[0] * c[1] - b[1] * c[0],
            ];
            vol += (a[0] * cr[0] + a[1] * cr[1] + a[2] * cr[2]) / 6.0;
        }
    }
    vol
}

fn fix_winding(loft: &mut RawLoft) {
    for comp in 0..3 {
        let idxs = loft.comp_faces[comp].clone();
        if signed_volume(&loft.verts, &loft.faces, &idxs) < 0.0 {
            for fi in idxs {
                loft.faces[fi].reverse();
            }
        }
    }
}

/// The weight fields: smoothstep chains over z (legs, torso)
/// and over |x| (arms), normalised per vertex — pure functions
/// of position, as in the builder of record.
fn build_weights(verts: &[[f64; 3]], meta: &Meta) -> Vec<[f64; 19]> {
    use bone::*;
    let n = verts.len();
    let mut wall = vec![[0.0; 19]; n];

    // Leg chains, per side.
    for (sgn, foot, shin, thigh) in [(1, FOOT_L, SHIN_L, THIGH_L), (-1, FOOT_R, SHIN_R, THIGH_R)] {
        for (i, row) in wall.iter_mut().enumerate() {
            if meta.part[i] == 0 && meta.side[i] == sgn && verts[i][2] < 0.945 {
                let z = verts[i][2];
                let t1 = s01((z - 0.055) / 0.08);
                let t2 = s01((z - 0.455) / 0.11);
                let t3 = s01((z - 0.86) / 0.08);
                row[foot] = 1.0 - t1;
                row[shin] = t1 * (1.0 - t2);
                row[thigh] = t2 * (1.0 - t3);
                row[PELVIS] += t3;
            }
        }
    }
    // Centre verts (notch tips, caps): the average of both leg
    // chains by zone.
    for (i, row) in wall.iter_mut().enumerate() {
        if meta.part[i] == 0 && meta.side[i] == 0 && verts[i][2] < 0.945 {
            let z = verts[i][2];
            let t1 = s01((z - 0.055) / 0.08);
            let t2 = s01((z - 0.455) / 0.11);
            let t3 = s01((z - 0.86) / 0.08);
            for (foot, shin, thigh) in [(FOOT_L, SHIN_L, THIGH_L), (FOOT_R, SHIN_R, THIGH_R)] {
                row[foot] = 0.5 * (1.0 - t1);
                row[shin] = 0.5 * t1 * (1.0 - t2);
                row[thigh] = 0.5 * t2 * (1.0 - t3);
            }
            row[PELVIS] += t3;
        }
    }
    // Torso chain.
    for (i, row) in wall.iter_mut().enumerate() {
        if meta.part[i] == 0 && verts[i][2] >= 0.9 {
            let z = verts[i][2];
            let t1 = s01((z - 0.97) / 0.1);
            let t2 = s01((z - 1.16) / 0.1);
            let t3 = s01((z - 1.43) / 0.08);
            let t4 = s01((z - 1.545) / 0.06);
            row[PELVIS] = row[PELVIS].max(1.0 - t1);
            row[SPINE] = t1 * (1.0 - t2);
            row[CHEST] = t2 * (1.0 - t3);
            row[NECK] = t3 * (1.0 - t4);
            row[HEAD] = t4;
        }
    }
    // Arm chains, per side.
    for (part_id, clavicle, upperarm, forearm, hand) in [
        (1, CLAVICLE_L, UPPERARM_L, FOREARM_L, HAND_L),
        (2, CLAVICLE_R, UPPERARM_R, FOREARM_R, HAND_R),
    ] {
        for (i, row) in wall.iter_mut().enumerate() {
            if meta.part[i] == part_id {
                let ax = verts[i][0].abs();
                let t0 = s01((ax - 0.05) / 0.1);
                let t1 = s01((ax - 0.155) / 0.09);
                let t2 = s01((ax - 0.435) / 0.08);
                let t3 = s01((ax - 0.705) / 0.06);
                row[CHEST] = 1.0 - t0;
                row[clavicle] = t0 * (1.0 - t1);
                row[upperarm] = t1 * (1.0 - t2);
                row[forearm] = t2 * (1.0 - t3);
                row[hand] = t3;
            }
        }
    }
    // Normalise; a vertex no chain claimed falls back to the
    // pelvis, as in the builder of record.
    for row in wall.iter_mut() {
        let mut tot: f64 = row.iter().sum();
        if tot <= 0.0 {
            row[PELVIS] = 1.0;
            tot = row.iter().sum();
        }
        for w in row.iter_mut() {
            *w /= tot;
        }
    }
    wall
}

/// Build the neutral BaB body from the given station tables:
/// loft, bump shaping, winding fix, weight fields, and the
/// `Part` surface (zones from the builder's component names,
/// full weight pairs in bone-table order).
pub fn build_bab_body(tables: &BabTables) -> BabBody {
    build_bab_body_and_meta(tables).0
}

/// The same build at an explicit sampling (assessment A4:
/// the cage entry points delegate at Sampling::CAGE).
pub fn build_bab_body_s(tables: &BabTables, sampling: bab_spec::Sampling) -> BabBody {
    build_bab_body_and_meta_s(tables, sampling).0
}

/// The same build, also returning the meta channels the
/// parameter rules read ([`BabMeta`]). The body is built by
/// the identical path as [`build_bab_body`]; the meta is a
/// read-only by-product of the construction, not a second
/// build.
pub fn build_bab_body_and_meta(tables: &BabTables) -> (BabBody, BabMeta) {
    build_bab_body_and_meta_s(tables, bab_spec::Sampling::CAGE)
}

/// [`build_bab_body_and_meta`] at an explicit sampling.
pub fn build_bab_body_and_meta_s(
    tables: &BabTables,
    sampling: bab_spec::Sampling,
) -> (BabBody, BabMeta) {
    let mut loft = build_loft(tables, sampling);
    let [front_w, back_w, bust_w, glute_w] = apply_bump_shaping(&mut loft);
    fix_winding(&mut loft);
    let wall = build_weights(&loft.verts, &loft.meta);

    let mut part = Part::new("body");
    for (i, vert) in loft.verts.iter().enumerate() {
        let zone = match loft.meta.part[i] {
            0 => "main",
            1 => "armL",
            _ => "armR",
        };
        let weights: Vec<(String, f64)> = wall[i]
            .iter()
            .enumerate()
            .filter(|(_, w)| **w > 0.0)
            .map(|(b, w)| (BONE_NAMES[b].to_string(), *w))
            .collect();
        part.add_vert(*vert, zone, weights, [loft.meta.u[i], loft.meta.v[i]]);
    }
    for face in &loft.faces {
        part.add_face(face.clone(), "Skin");
    }
    let meta = BabMeta {
        part: loft.meta.part.clone(),
        side: loft.meta.side.iter().map(|&s| s as f64).collect(),
        ax: loft.meta.ax.clone(),
        ay: loft.meta.ay.clone(),
        bsec: loft.meta.bsec.clone(),
        front_w,
        back_w,
        bust_w,
        glute_w,
        u: loft.meta.u.clone(),
        v: loft.meta.v.clone(),
    };
    (BabBody { part, wall }, meta)
}

/// The neutral body at the frozen tables of record.
pub fn build_neutral_body() -> BabBody {
    build_bab_body(&BabTables::of_record())
}

/// The neutral body at an explicit sampling.
pub fn build_neutral_body_s(sampling: bab_spec::Sampling) -> BabBody {
    build_bab_body_s(&BabTables::of_record(), sampling)
}

/// The neck cap centre's position in the standard build:
/// the fan centre `build_loft` places over the last main
/// ring. Named once, here, because the open variant finds
/// the cap by it.
pub const NECK_CAP_CENTRE: [f64; 3] = [0.0, -0.003, 1.618];

/// The open-neck body (absorption phase A3): the standard
/// build with the neck cap centre and its fan removed, so
/// the main loft's last ring stands open for the head seat.
/// The standard path is untouched — this variant is a pure
/// post-pass over [`build_bab_body`]'s output, and the A1
/// dump diff / A2 parity gates on the standard path are
/// its regression proof.
#[derive(Debug, Clone)]
pub struct BabOpenBody {
    /// The body without the cap centre or its fan faces;
    /// indices are remapped, so this is a fresh `Part` (and
    /// a fresh wall in the same order).
    pub body: BabBody,
    /// The open ring's vertex indices into `body`, in
    /// polar-angle order about the ring centre
    /// ([`crate::bab_head::SEAT_OFF`] on the seat plane):
    /// the construction's own parameter order, recovered
    /// structurally (the ring is star-shaped, so polar
    /// order is construction order).
    pub neck_ring: Vec<u32>,
    /// The cap centre's index in the STANDARD build (the
    /// vertex this variant removed).
    pub cap_index: usize,
}

/// Build the open-neck variant of the body at the given
/// tables. The cap centre is identified by its exact
/// construction position ([`NECK_CAP_CENTRE`]); its fan
/// faces are exactly the faces that reference it, and the
/// ring is the fan's other vertices.
pub fn build_bab_body_open(tables: &BabTables) -> BabOpenBody {
    build_bab_body_open_s(tables, bab_spec::Sampling::CAGE)
}

/// [`build_bab_body_open`] at an explicit sampling: the
/// neck fan spans the sampling's main ring.
pub fn build_bab_body_open_s(tables: &BabTables, sampling: bab_spec::Sampling) -> BabOpenBody {
    let full = build_bab_body_s(tables, sampling);
    let cap = full
        .part
        .verts
        .iter()
        .position(|v| *v == NECK_CAP_CENTRE)
        .expect("the standard build carries the neck cap centre");
    let cap32 = cap as u32;
    // The ring: the fan faces' other vertices, as a set,
    // then placed in polar order about the ring centre.
    let mut ring_set: Vec<u32> = Vec::new();
    for face in &full.part.faces {
        if face.indices.contains(&cap32) {
            for &i in &face.indices {
                if i != cap32 && !ring_set.contains(&i) {
                    ring_set.push(i);
                }
            }
        }
    }
    assert_eq!(
        ring_set.len(),
        sampling.main_ring as usize,
        "the neck fan spans the full main ring"
    );
    let mut ring = ring_set;
    // Polar order in the bridge's own convention (angle in
    // [0, 2π) about the ring centre, ascending): the order
    // `geometry::bridge`'s zipper walks.
    let bridge_angle = |p: [f64; 3]| -> f64 {
        let a = (p[1] - crate::bab_head::SEAT_OFF).atan2(p[0]);
        if a < 0.0 {
            a + std::f64::consts::TAU
        } else {
            a
        }
    };
    ring.sort_by(|&a, &b| {
        let aa = bridge_angle(full.part.verts[a as usize]);
        let ab = bridge_angle(full.part.verts[b as usize]);
        aa.total_cmp(&ab)
    });
    // Remap: drop the cap vertex, shift later indices down.
    let remap = |i: u32| -> u32 {
        if (i as usize) < cap {
            i
        } else {
            i - 1
        }
    };
    let mut part = Part::new("body");
    for (i, vert) in full.part.verts.iter().enumerate() {
        if i == cap {
            continue;
        }
        part.add_vert(
            *vert,
            &full.part.zones[i],
            full.part.weights[i].clone(),
            full.part.uvs[i],
        );
    }
    for face in &full.part.faces {
        if face.indices.contains(&cap32) {
            continue;
        }
        part.add_face(
            face.indices.iter().map(|&i| remap(i)).collect(),
            &face.material,
        );
    }
    let wall: Vec<[f64; 19]> = full
        .wall
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != cap)
        .map(|(_, w)| *w)
        .collect();
    let neck_ring: Vec<u32> = ring.iter().map(|&i| remap(i)).collect();
    BabOpenBody {
        body: BabBody { part, wall },
        neck_ring,
        cap_index: cap,
    }
}

/// The dump's top-3 weight view of one vertex: the three
/// largest influences by value (ties keep bone-table order —
/// a stable sort), as (bone index, f32 value) pairs. This is
/// the npz export shape of the builder of record; the `Part`
/// itself carries the full pairs.
pub fn top3(row: &[f64; 19]) -> ([i16; 3], [f32; 3]) {
    let mut order: Vec<usize> = (0..19).collect();
    order.sort_by(|&a, &b| row[b].total_cmp(&row[a]));
    (
        [order[0] as i16, order[1] as i16, order[2] as i16],
        [
            row[order[0]] as f32,
            row[order[1]] as f32,
            row[order[2]] as f32,
        ],
    )
}

/// The measurement dump (absorption record §A1.0): magic
/// `BABDUMP1`, counts, then basis / faces (−1-padded to 4) /
/// widx / wval / uv / the full weight wall, all little-endian.
pub fn dump_bytes(body: &BabBody) -> Vec<u8> {
    let part = &body.part;
    let mut out = Vec::new();
    out.extend_from_slice(b"BABDUMP1");
    out.extend_from_slice(&(part.verts.len() as u32).to_le_bytes());
    out.extend_from_slice(&(part.faces.len() as u32).to_le_bytes());
    out.extend_from_slice(&(BONE_NAMES.len() as u32).to_le_bytes());
    for v in &part.verts {
        for c in v {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    for face in &part.faces {
        for k in 0..4 {
            let idx = if k < face.indices.len() {
                face.indices[k] as i32
            } else {
                -1
            };
            out.extend_from_slice(&idx.to_le_bytes());
        }
    }
    for row in &body.wall {
        let (widx, _) = top3(row);
        for idx in widx {
            out.extend_from_slice(&idx.to_le_bytes());
        }
    }
    for row in &body.wall {
        let (_, wval) = top3(row);
        for val in wval {
            out.extend_from_slice(&val.to_le_bytes());
        }
    }
    for uv in &part.uvs {
        for c in uv {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    for row in &body.wall {
        for w in row {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    out
}

/// The topology gate's census: (boundary edges, non-manifold
/// edges) over the undirected edge set — an edge borne by
/// exactly one face is boundary, by more than two faces is
/// non-manifold.
pub fn edge_census(faces: &[Vec<u32>]) -> (usize, usize) {
    let mut counts: HashMap<(u32, u32), u32> = HashMap::new();
    for face in faces {
        for k in 0..face.len() {
            let a = face[k];
            let b = face[(k + 1) % face.len()];
            let key = if a < b { (a, b) } else { (b, a) };
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let boundary = counts.values().filter(|c| **c == 1).count();
    let non_manifold = counts.values().filter(|c| **c > 2).count();
    (boundary, non_manifold)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_counts_match_the_builder_of_record() {
        let body = build_neutral_body();
        assert_eq!(body.part.verts.len(), 3774);
        assert_eq!(body.part.faces.len(), 3856);
        assert_eq!(body.wall.len(), 3774);
    }

    #[test]
    fn neutral_topology_is_a_closed_manifold() {
        let body = build_neutral_body();
        let faces: Vec<Vec<u32>> = body.part.faces.iter().map(|f| f.indices.clone()).collect();
        assert_eq!(edge_census(&faces), (0, 0));
    }

    #[test]
    fn weights_are_normalised_and_within_the_influence_cap() {
        let body = build_neutral_body();
        for row in &body.wall {
            let tot: f64 = row.iter().sum();
            assert!((tot - 1.0).abs() < 1e-12, "row sum {tot}");
            let nonzero = row.iter().filter(|w| **w > 0.0).count();
            assert!((1..=4).contains(&nonzero), "influences {nonzero}");
        }
    }

    #[test]
    fn twin_builds_are_byte_identical() {
        let a = dump_bytes(&build_neutral_body());
        let b = dump_bytes(&build_neutral_body());
        assert_eq!(a, b);
    }

    /// The planted perturbation moves the basis well past the
    /// A1 band — the in-crate half of the gate's positive
    /// control (the harness half runs the same dump through
    /// the diff and requires a named FAIL).
    #[test]
    fn planted_perturbation_moves_the_basis() {
        let base = build_neutral_body();
        let perturbed = build_bab_body(&BabTables::planted_perturbation());
        let mut max_delta = 0.0_f64;
        for (a, b) in base.part.verts.iter().zip(&perturbed.part.verts) {
            for k in 0..3 {
                max_delta = max_delta.max((a[k] - b[k]).abs());
            }
        }
        assert!(max_delta > 1e-4, "max basis delta {max_delta}");
    }

    // A4: the d22k profile builds the same construction at
    // the pinned counts, closed and normalised (assessment
    // §A4.0 gate (c), in-crate half).

    #[test]
    fn d22k_counts_match_the_profile_of_record() {
        let body = build_neutral_body_s(bab_spec::Sampling::D22K);
        let (verts, faces) = bab_spec::expected_counts(bab_spec::Sampling::D22K);
        assert_eq!((verts, faces), (22002, 22128));
        assert_eq!(body.part.verts.len(), verts as usize);
        assert_eq!(body.part.faces.len(), faces as usize);
        assert_eq!(body.wall.len(), verts as usize);
    }

    #[test]
    fn d22k_topology_is_a_closed_manifold() {
        let body = build_neutral_body_s(bab_spec::Sampling::D22K);
        let faces: Vec<Vec<u32>> = body.part.faces.iter().map(|f| f.indices.clone()).collect();
        assert_eq!(edge_census(&faces), (0, 0));
    }

    #[test]
    fn d22k_weights_are_normalised_and_within_the_influence_cap() {
        let body = build_neutral_body_s(bab_spec::Sampling::D22K);
        for row in &body.wall {
            let tot: f64 = row.iter().sum();
            assert!((tot - 1.0).abs() < 1e-9, "row sum {tot}");
            let nonzero = row.iter().filter(|w| **w > 0.0).count();
            assert!((1..=4).contains(&nonzero), "influences {nonzero}");
        }
    }

    #[test]
    fn d22k_twin_builds_are_byte_identical() {
        let a = dump_bytes(&build_neutral_body_s(bab_spec::Sampling::D22K));
        let b = dump_bytes(&build_neutral_body_s(bab_spec::Sampling::D22K));
        assert_eq!(a, b);
    }

    #[test]
    fn top3_of_the_first_vertex_is_the_centre_foot_pair() {
        let body = build_neutral_body();
        let (widx, wval) = top3(&body.wall[0]);
        // Vertex 0 is the first lobe ring's front notch tip: a
        // centre vert at z = 0.002, held equally by both feet.
        assert!((wval[0] - 0.5).abs() < 1e-12);
        assert!((wval[1] - 0.5).abs() < 1e-12);
        assert_eq!(
            [widx[0], widx[1]],
            [bone::FOOT_L as i16, bone::FOOT_R as i16]
        );
        assert_eq!(wval[2], 0.0);
    }
}
