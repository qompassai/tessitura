//! The head seat (absorption phase A3): the assembly that
//! welds a factory-constructed head onto the open BaB body,
//! the instruments that prove the seat, and the census that
//! records it. The gates and bands are pre-registered in
//! the absorption record §A3.0; this module measures, it
//! does not grade in secret — every gate carries its band
//! and its measured value into the report JSON.
//!
//! Assembly order: open body (the standard BaB build minus
//! its neck cap) → head part from the adapter's fragment →
//! weight name remap (BaB names to the factory frame) →
//! merge → the factory's own `bridge` (polar-angle zipper,
//! no advance table) → the merged (Neck, Head) blend over
//! the union band → Fac_ morphs carried over the merged
//! build. The blend's derivation is §A3.0's: one smoothstep
//! across [BLEND_Z_LO, blend_z_hi], pair-mass preserving,
//! both natives untouched outside the band.

use crate::bab_geometry::{build_bab_body_open_s, BabTables};
use crate::bab_head::{blend_z_hi, HeadSpec, BLEND_Z_LO, SEAT_OFF, SEAT_RX, SEAT_RY, SEAT_Z};
use crate::bab_merged::{factory_name, merged_bone_table, merged_bones_sha256, MergedBone};
use crate::bab_spec::{expected_counts, Sampling};
use crate::geometry::{bridge, build_head, build_head_loft, compute_morphs};
use crate::part::Part;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const NECK: &str = "mixamorig:Neck";
const HEAD: &str = "mixamorig:Head";
const TAU: f64 = std::f64::consts::TAU;

/// A planted seat defect, for the verifier-clause
/// controls. Plants are explicit options on the assembly,
/// never byte flips: a translated head, a mis-scaled head,
/// or the blend skipped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeatPlant {
    None,
    /// Translate the whole head construction by +dz.
    ZOffset(f64),
    /// Multiply the head profile radii by this factor.
    RadiiScale(f64),
    /// Skip the merged blend (the natives' 0.98 seam step
    /// stands).
    NoBlend,
}

/// The seated build and everything the census reads.
#[derive(Debug, Clone)]
pub struct SeatAssembly {
    /// The merged, welded, blended part.
    pub part: Part,
    /// The merged bone table for this head identity.
    pub bones: Vec<MergedBone>,
    /// Vertex index where the head part begins.
    pub head_offset: usize,
    /// The body neck ring (merged-part indices).
    pub ring_body: Vec<u32>,
    /// The head neck ring (merged-part indices).
    pub ring_head: Vec<u32>,
    /// Face index range of the head loft inside the merged
    /// part (the seat patch's upper member).
    pub loft_face_range: (usize, usize),
    /// Number of body faces (the seat patch's lower member
    /// is faces `0..body_face_count`).
    pub body_face_count: usize,
    /// Bridge triangles emitted.
    pub bridge_faces: usize,
    /// The 36 Fac_ channels over the merged build.
    pub morphs: BTreeMap<String, Vec<[f64; 3]>>,
    /// Max |Δw| the blend moved any body / head vertex's
    /// head weight from its native value.
    pub blend_max_delta_body: f64,
    pub blend_max_delta_head: f64,
}

fn s01(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The merged blend's head weight at height z.
fn blend_w(z: f64) -> f64 {
    s01((z - BLEND_Z_LO) / (blend_z_hi() - BLEND_Z_LO))
}

/// Rotate a ring slice so it starts at its minimum polar
/// angle about `centre` (the bridge's [0, 2π) convention).
fn rotate_to_min_angle(part: &Part, ring: &[u32], centre: [f64; 3]) -> Vec<u32> {
    let angles = ring_angles(part, ring, centre);
    let mut best = 0usize;
    for i in 1..ring.len() {
        if angles[i] < angles[best] {
            best = i;
        }
    }
    ring[best..]
        .iter()
        .chain(ring[..best].iter())
        .copied()
        .collect()
}

/// Assemble the seated build for one head identity.
pub fn assemble_seated(spec: &HeadSpec, plant: SeatPlant) -> SeatAssembly {
    assemble_seated_s(spec, plant, Sampling::CAGE)
}

/// [`assemble_seated`] at an explicit sampling (assessment
/// A4): the open body is built at the sampling, so the seat
/// closes over the profile's main ring.
pub fn assemble_seated_s(spec: &HeadSpec, plant: SeatPlant, sampling: Sampling) -> SeatAssembly {
    let open = build_bab_body_open_s(&BabTables::of_record(), sampling);
    let mut body = open.body.part;
    // Weight name remap: BaB names to the factory frame.
    // Every BaB name has an image (the map is total).
    for weights in body.weights.iter_mut() {
        for pair in weights.iter_mut() {
            pair.0 = factory_name(&pair.0)
                .expect("the name map is total over the BaB table")
                .to_string();
        }
    }
    let body_face_count = body.faces.len();

    // The head construction, driven from the fragment.
    let mut frag = spec.fragment();
    match plant {
        SeatPlant::ZOffset(dz) => {
            for row in frag["head_sections"].as_array_mut().expect("rows") {
                row[0] = json!(row[0].as_f64().unwrap() + dz);
            }
            for key in ["eye_z", "mouth_z", "brow_z"] {
                frag["face"][key] = json!(frag["face"][key].as_f64().unwrap() + dz);
            }
        }
        SeatPlant::RadiiScale(f) => {
            for row in frag["head_sections"].as_array_mut().expect("rows") {
                row[1] = json!(row[1].as_f64().unwrap() * f);
                row[2] = json!(row[2].as_f64().unwrap() * f);
            }
        }
        _ => {}
    }
    let (head, anchors, neck_ring_local) = build_head(&frag);
    let loft = build_head_loft(&frag);
    let loft_face_count = loft.faces.len();
    let head_offset = body.verts.len();
    body.merge(head);
    let loft_face_range = (body_face_count, body_face_count + loft_face_count);
    let ring_head: Vec<u32> = neck_ring_local
        .iter()
        .map(|&i| i + head_offset as u32)
        .collect();
    let ring_body = open.neck_ring.clone();
    let centre = [0.0, SEAT_OFF, SEAT_Z];
    // Presentation rule (the seat's phase law): both rings
    // are rotated to start at their minimum polar angle
    // about the bridge centre before the zipper walks.
    // The zipper compares the two sequences from index 0;
    // the factory's own pair survives construction order
    // only because both its rings happen to start at the
    // same phase (~2π − 0.04). Here the head ring's first
    // vertex sits at angle −1e-15 (a field residue in its
    // displaced y), i.e. 2π in the bridge's convention,
    // while the body ring starts at 0 — a full-turn phase
    // mismatch that makes the zipper emit degenerate
    // wrap triangles (measured: min signed area 2e-19,
    // mixed signs). Rotating a ring slice changes nothing
    // geometrically — the zipper's triangle set is a
    // function of the two cyclic sequences — and it makes
    // the presented sequences strictly increasing, which
    // is S1's precondition.
    let ring_body = rotate_to_min_angle(&body, &ring_body, centre);
    let ring_head = rotate_to_min_angle(&body, &ring_head, centre);
    let bridge_faces = bridge(&mut body, &ring_body, &ring_head, centre, "Skin", None);

    // The merged (Neck, Head) blend over the union band.
    let mut max_delta_body = 0.0f64;
    let mut max_delta_head = 0.0f64;
    if plant != SeatPlant::NoBlend {
        for i in 0..body.verts.len() {
            let z = body.verts[i][2];
            if !(BLEND_Z_LO..=blend_z_hi()).contains(&z) {
                continue;
            }
            let weights = &mut body.weights[i];
            let mut mass = 0.0;
            let mut native_head = 0.0;
            for (name, w) in weights.iter() {
                if name == NECK || name == HEAD {
                    mass += *w;
                    if name == HEAD {
                        native_head = *w;
                    }
                }
            }
            if mass <= 0.0 {
                continue;
            }
            let w = blend_w(z);
            let new_head = w * mass;
            let delta = (new_head - native_head).abs();
            if i < head_offset {
                max_delta_body = max_delta_body.max(delta);
            } else {
                max_delta_head = max_delta_head.max(delta);
            }
            let new_neck = (1.0 - w) * mass;
            let mut seen_neck = false;
            let mut seen_head = false;
            weights.retain_mut(|(name, weight)| {
                if name == NECK {
                    seen_neck = true;
                    *weight = new_neck;
                    new_neck > 0.0
                } else if name == HEAD {
                    seen_head = true;
                    *weight = new_head;
                    new_head > 0.0
                } else {
                    true
                }
            });
            if !seen_neck && new_neck > 0.0 {
                weights.push((NECK.to_string(), new_neck));
            }
            if !seen_head && new_head > 0.0 {
                weights.push((HEAD.to_string(), new_head));
            }
        }
    }

    let morphs = compute_morphs(&body, head_offset, &anchors, &frag);
    SeatAssembly {
        part: body,
        bones: merged_bone_table(spec),
        head_offset,
        ring_body,
        ring_head,
        loft_face_range,
        body_face_count,
        bridge_faces,
        morphs,
        blend_max_delta_body: max_delta_body,
        blend_max_delta_head: max_delta_head,
    }
}

// ---- The seat instruments ----

/// A ring outline law, for the analytic side of the
/// radial-step profile.
#[derive(Debug, Clone, Copy)]
pub enum RingLaw {
    Ellipse {
        a: f64,
        b: f64,
    },
    /// The BaB outline: superellipse, exponent
    /// `bab_spec::OUTLINE_EXPONENT`.
    Superellipse {
        a: f64,
        b: f64,
    },
}

impl RingLaw {
    /// The outline's radius at polar angle `phi` (about
    /// the ring's own centre).
    pub fn radius(&self, phi: f64) -> f64 {
        match *self {
            RingLaw::Ellipse { a, b } => {
                a * b / ((b * phi.cos()).powi(2) + (a * phi.sin()).powi(2)).sqrt()
            }
            RingLaw::Superellipse { a, b } => {
                // Sample the parameter curve densely once
                // per call is wasteful; the profile gate
                // calls this per sample angle, so invert by
                // bisection on the parameter: the outline
                // point's polar angle is monotonic in the
                // parameter.
                let sexp = |v: f64| -> f64 {
                    if v == 0.0 {
                        0.0
                    } else {
                        v.signum() * v.abs().powf(crate::bab_spec::OUTLINE_EXPONENT)
                    }
                };
                let point = |th: f64| -> (f64, f64) { (a * sexp(th.cos()), b * sexp(th.sin())) };
                let ang = |th: f64| -> f64 {
                    let (x, y) = point(th);
                    let mut a2 = y.atan2(x);
                    if a2 < 0.0 {
                        a2 += TAU;
                    }
                    a2
                };
                // Target in [0, 2π); bisect the parameter
                // over the turn, unwrapping the angle by
                // searching th in [target − π/2, target + π/2]
                // first (the parameter stays within a
                // quarter turn of the polar angle for this
                // exponent), then widening if needed.
                let mut lo = phi - std::f64::consts::FRAC_PI_2;
                let mut hi = phi + std::f64::consts::FRAC_PI_2;
                let rel = |th: f64| -> f64 {
                    let mut d = ang(th) - phi;
                    while d > std::f64::consts::PI {
                        d -= TAU;
                    }
                    while d < -std::f64::consts::PI {
                        d += TAU;
                    }
                    d
                };
                if rel(lo) > 0.0 || rel(hi) < 0.0 {
                    lo = phi - std::f64::consts::PI;
                    hi = phi + std::f64::consts::PI;
                }
                for _ in 0..80 {
                    let mid = 0.5 * (lo + hi);
                    if rel(mid) < 0.0 {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let (x, y) = point(0.5 * (lo + hi));
                (x * x + y * y).sqrt()
            }
        }
    }
}

/// One seat case for the instruments: a merged part, its
/// two rings, the bridge centre, the seat patch's face
/// indices, and the two rings' outline laws.
pub struct SeatCase {
    pub part: Part,
    pub ring_a: Vec<u32>,
    pub ring_b: Vec<u32>,
    pub centre: [f64; 3],
    pub patch_faces: Vec<usize>,
    pub bridge_face_range: (usize, usize),
    pub law_a: RingLaw,
    pub law_b: RingLaw,
}

/// The measured seat: every number the S1/S2 gates read.
#[derive(Debug, Clone)]
pub struct SeatMetrics {
    pub ring_a_count: usize,
    pub ring_b_count: usize,
    pub angles_a_monotonic: bool,
    pub angles_b_monotonic: bool,
    pub plane_dev_a: f64,
    pub plane_dev_b: f64,
    pub bridge_faces: usize,
    pub min_abs_signed_area: f64,
    pub areas_one_sign: bool,
    pub max_bridge_edge: f64,
    pub profile_max_dev: f64,
    pub dihedral_mean: f64,
    pub dihedral_max: f64,
    pub ring_edges_without_two_faces: usize,
}

fn ring_angles(part: &Part, ring: &[u32], centre: [f64; 3]) -> Vec<f64> {
    ring.iter()
        .map(|&i| {
            let v = part.verts[i as usize];
            let mut a = (v[1] - centre[1]).atan2(v[0] - centre[0]);
            if a < 0.0 {
                a += TAU;
            }
            a
        })
        .collect()
}

fn face_normal(part: &Part, face: usize) -> [f64; 3] {
    let idx = &part.faces[face].indices;
    let mut n = [0.0; 3];
    // Newell accumulation over the polygon.
    for w in 0..idx.len() {
        let p = part.verts[idx[w] as usize];
        let q = part.verts[idx[(w + 1) % idx.len()] as usize];
        n[0] += (p[1] - q[1]) * (p[2] + q[2]);
        n[1] += (p[2] - q[2]) * (p[0] + q[0]);
        n[2] += (p[0] - q[0]) * (p[1] + q[1]);
    }
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        n
    }
}

/// Measure one seat case (S1 + S2's numbers).
pub fn measure_seat(case: &SeatCase) -> SeatMetrics {
    let part = &case.part;
    let angles_a = ring_angles(part, &case.ring_a, case.centre);
    let angles_b = ring_angles(part, &case.ring_b, case.centre);
    let monotonic = |a: &[f64]| a.windows(2).all(|w| w[1] > w[0]);
    let plane_dev = |ring: &[u32]| -> f64 {
        ring.iter()
            .map(|&i| (part.verts[i as usize][2] - case.centre[2]).abs())
            .fold(0.0, f64::max)
    };
    // Bridge tiling.
    let (bf0, bf1) = case.bridge_face_range;
    let mut min_area = f64::INFINITY;
    let mut sign = 0.0f64;
    let mut one_sign = true;
    let mut max_edge = 0.0f64;
    for fi in bf0..bf1 {
        let idx = &part.faces[fi].indices;
        let (p, q, r) = (
            part.verts[idx[0] as usize],
            part.verts[idx[1] as usize],
            part.verts[idx[2] as usize],
        );
        let area2 = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        if sign == 0.0 {
            sign = area2.signum();
        } else if area2.signum() != sign {
            one_sign = false;
        }
        min_area = min_area.min(area2.abs() / 2.0);
        for (u, v) in [(p, q), (q, r), (r, p)] {
            let d = ((u[0] - v[0]).powi(2) + (u[1] - v[1]).powi(2) + (u[2] - v[2]).powi(2)).sqrt();
            max_edge = max_edge.max(d);
        }
    }
    // Radial-step profile: measured step vs analytic step
    // at each ring's own sample angles.
    let radius_of = |i: u32| -> f64 {
        let v = part.verts[i as usize];
        ((v[0] - case.centre[0]).powi(2) + (v[1] - case.centre[1]).powi(2)).sqrt()
    };
    let mut profile_dev = 0.0f64;
    for (k, &i) in case.ring_a.iter().enumerate() {
        let phi = angles_a[k];
        let step_meas = radius_of(i) - case.law_b.radius(phi);
        let step_analytic = case.law_a.radius(phi) - case.law_b.radius(phi);
        profile_dev = profile_dev.max((step_meas - step_analytic).abs());
    }
    for (k, &i) in case.ring_b.iter().enumerate() {
        let phi = angles_b[k];
        let step_meas = case.law_a.radius(phi) - radius_of(i);
        let step_analytic = case.law_a.radius(phi) - case.law_b.radius(phi);
        profile_dev = profile_dev.max((step_meas - step_analytic).abs());
    }
    // Normal discontinuity across both rings' edges,
    // within the seat patch.
    let mut dihedrals: Vec<f64> = Vec::new();
    let mut bad_edges = 0usize;
    for ring in [&case.ring_a, &case.ring_b] {
        for w in 0..ring.len() {
            let (u, v) = (ring[w], ring[(w + 1) % ring.len()]);
            let mut sharing: Vec<usize> = Vec::new();
            for &fi in &case.patch_faces {
                let idx = &part.faces[fi].indices;
                if idx.contains(&u) && idx.contains(&v) {
                    sharing.push(fi);
                }
            }
            if sharing.len() != 2 {
                bad_edges += 1;
                continue;
            }
            let n1 = face_normal(part, sharing[0]);
            let n2 = face_normal(part, sharing[1]);
            let dot = (n1[0] * n2[0] + n1[1] * n2[1] + n1[2] * n2[2]).clamp(-1.0, 1.0);
            dihedrals.push(dot.acos());
        }
    }
    let dihedral_mean = if dihedrals.is_empty() {
        f64::NAN
    } else {
        dihedrals.iter().sum::<f64>() / dihedrals.len() as f64
    };
    let dihedral_max = dihedrals.iter().fold(0.0f64, |m, &d| m.max(d));
    SeatMetrics {
        ring_a_count: case.ring_a.len(),
        ring_b_count: case.ring_b.len(),
        angles_a_monotonic: monotonic(&angles_a),
        angles_b_monotonic: monotonic(&angles_b),
        plane_dev_a: plane_dev(&case.ring_a),
        plane_dev_b: plane_dev(&case.ring_b),
        bridge_faces: bf1 - bf0,
        min_abs_signed_area: min_area,
        areas_one_sign: one_sign,
        max_bridge_edge: max_edge,
        profile_max_dev: profile_dev,
        dihedral_mean,
        dihedral_max,
        ring_edges_without_two_faces: bad_edges,
    }
}

/// The seat case of an assembled build.
pub fn seat_case(assembly: &SeatAssembly, spec: &HeadSpec) -> SeatCase {
    let total_faces = assembly.part.faces.len();
    // The seat patch's lower member is the body's MAIN
    // shell only: the arm shells are separate face
    // components (they intersect the torso geometrically,
    // not topologically), so the patch filters body faces
    // to those whose vertices are all main-zone.
    let mut patch: Vec<usize> = (0..assembly.body_face_count)
        .filter(|&fi| {
            assembly.part.faces[fi]
                .indices
                .iter()
                .all(|&vi| assembly.part.zones[vi as usize] == "main")
        })
        .collect();
    patch.extend(assembly.loft_face_range.0..assembly.loft_face_range.1);
    patch.extend(total_faces - assembly.bridge_faces..total_faces);
    SeatCase {
        part: assembly.part.clone(),
        ring_a: assembly.ring_body.clone(),
        ring_b: assembly.ring_head.clone(),
        centre: [0.0, SEAT_OFF, SEAT_Z],
        patch_faces: patch,
        bridge_face_range: (total_faces - assembly.bridge_faces, total_faces),
        law_a: RingLaw::Superellipse {
            a: SEAT_RX,
            b: SEAT_RY,
        },
        law_b: RingLaw::Ellipse {
            a: crate::bab_head::head_base_rx() * spec.head_width,
            b: crate::bab_head::head_base_ry() * spec.head_depth,
        },
    }
}

/// The factory's own seat, as the reference class: the
/// heir spec (oracle O1) through the factory's own
/// assembly path — torso ring 0 against the head's neck
/// ring, the builder's own bridge centre. Same
/// instruments, same code.
pub fn factory_seat_case(scaled_spec: &Value) -> SeatCase {
    let torso = crate::geometry::build_torso(scaled_spec);
    let (head, _anchors, neck_ring) = build_head(scaled_spec);
    let loft = build_head_loft(scaled_spec);
    let torso_faces = torso.faces.len();
    let mut part = torso;
    let head_off = part.verts.len() as u32;
    part.merge(head);
    let ring_a: Vec<u32> = (0..crate::geometry::TORSO_RING as u32).collect();
    let ring_b: Vec<u32> = neck_ring.iter().map(|&i| i + head_off).collect();
    let centre = [0.0, 0.002, crate::bab_head::TEMPLATE_BASE_Z];
    let made = bridge(&mut part, &ring_a, &ring_b, centre, "Skin", None);
    let total = part.faces.len();
    // The torso's own cap fan over ring 0 (24 faces, the
    // torso part's last faces) is not a seat face: each
    // ring-0 edge would otherwise carry three patch faces.
    // The seat patch's lower member is the band faces only.
    let mut patch: Vec<usize> = (0..torso_faces - crate::geometry::TORSO_RING).collect();
    patch.extend(torso_faces..torso_faces + loft.faces.len());
    patch.extend(total - made..total);
    let row = |spec: &Value, key: &str, i: usize| -> (f64, f64) {
        let r = &spec[key][i];
        (r[1].as_f64().unwrap_or(0.0), r[2].as_f64().unwrap_or(0.0))
    };
    let (ta, tb) = row(scaled_spec, "torso_sections", 0);
    let (ha, hb) = row(scaled_spec, "head_sections", 0);
    SeatCase {
        part,
        ring_a,
        ring_b,
        centre,
        patch_faces: patch,
        bridge_face_range: (total - made, total),
        law_a: RingLaw::Ellipse { a: ta, b: tb },
        law_b: RingLaw::Ellipse { a: ha, b: hb },
    }
}

/// Re-run the bridge on a scratch two-ring part under a
/// perturbed centre: the tiling verdict (count, sign
/// consistency) must be unchanged. Returns (faces, ok).
pub fn centre_sensitivity(case: &SeatCase, dy: f64) -> (usize, bool) {
    let mut scratch = Part::new("seat-scratch");
    let mut remap = std::collections::HashMap::new();
    for &i in case.ring_a.iter().chain(case.ring_b.iter()) {
        let idx = scratch.add_vert(case.part.verts[i as usize], "ring", Vec::new(), [0.0, 0.0]);
        remap.insert(i, idx);
    }
    let ra: Vec<u32> = case.ring_a.iter().map(|i| remap[i]).collect();
    let rb: Vec<u32> = case.ring_b.iter().map(|i| remap[i]).collect();
    let centre = [case.centre[0], case.centre[1] + dy, case.centre[2]];
    let made = bridge(&mut scratch, &ra, &rb, centre, "Skin", None);
    let mut sign = 0.0f64;
    let mut ok = made == case.ring_a.len() + case.ring_b.len();
    for face in &scratch.faces {
        let (p, q, r) = (
            scratch.verts[face.indices[0] as usize],
            scratch.verts[face.indices[1] as usize],
            scratch.verts[face.indices[2] as usize],
        );
        let area2 = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        if area2 == 0.0 {
            ok = false;
        } else if sign == 0.0 {
            sign = area2.signum();
        } else if area2.signum() != sign {
            ok = false;
        }
    }
    (made, ok)
}

// ---- The head-field instrument (S3) ----

/// Field metrics over one loft build: the displacement
/// is `dy` only (the construction displaces in +Y from
/// the pure ellipse), so it is recovered exactly by
/// rebuilding the pure rings from the fragment.
#[derive(Debug, Clone)]
pub struct FieldMetrics {
    /// Max |dy| over the back half (template y_rel ≥ 0).
    pub back_max_abs_dy: f64,
    /// Max |dy| over the front half.
    pub front_max_abs_dy: f64,
    /// Max |dy| overall.
    pub max_abs_dy: f64,
}

pub fn measure_field(fragment: &Value) -> FieldMetrics {
    let loft = build_head_loft(fragment);
    let rows = fragment["head_sections"].as_array().expect("rows");
    let mut idx = 0usize;
    let (mut back, mut front, mut all) = (0.0f64, 0.0f64, 0.0f64);
    for row in rows {
        let (ry, off, n) = (
            row[2].as_f64().unwrap_or(0.0),
            row[3].as_f64().unwrap_or(0.0),
            row[4].as_f64().unwrap_or(0.0) as usize,
        );
        for k in 0..n {
            let t = TAU * k as f64 / n as f64;
            let ey = ry * t.sin() + off;
            let dy = (loft.verts[idx][1] - ey).abs();
            if t.sin() >= 0.0 {
                back = back.max(dy);
            } else {
                front = front.max(dy);
            }
            all = all.max(dy);
            idx += 1;
        }
    }
    FieldMetrics {
        back_max_abs_dy: back,
        front_max_abs_dy: front,
        max_abs_dy: all,
    }
}

// ---- The weight column (S4) ----

/// The merged (Neck, Head) column's measured properties.
#[derive(Debug, Clone)]
pub struct ColumnMetrics {
    /// Max consecutive step along the seat column (body
    /// band rings in z order, then head rings 0–5).
    pub max_step: f64,
    /// The step across the seat pair itself.
    pub seam_step: f64,
    /// Worst per-vertex weight-sum deviation from 1.
    pub max_sum_dev: f64,
    /// Max influences on any vertex.
    pub max_influences: usize,
    /// Weight names not present in the merged table.
    pub unresolved_names: Vec<String>,
    /// Merged rows binding no vertex.
    pub unbound_rows: Vec<String>,
}

pub fn measure_column(assembly: &SeatAssembly) -> ColumnMetrics {
    let part = &assembly.part;
    let head_w = |i: usize| -> f64 {
        part.weights[i]
            .iter()
            .filter(|(n, _)| n == HEAD)
            .map(|(_, w)| *w)
            .sum()
    };
    // Body side: main-zone verts in and below the band, in
    // z order (ties keep index order; the ring shares one
    // z and one weight).
    let mut body_seq: Vec<(f64, f64)> = (0..assembly.head_offset)
        .filter(|&i| part.zones[i] == "main" && part.verts[i][2] >= 1.40)
        .map(|i| (part.verts[i][2], head_w(i)))
        .collect();
    body_seq.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Head side: the loft verts are the head part's first
    // 568 (24 + 17×32), rings in order; take rings 0..=5.
    let loft_verts = 24 + 17 * 32;
    let ring5_end = 24 + 5 * 32;
    let head_seq: Vec<f64> = (assembly.head_offset
        ..assembly.head_offset + ring5_end.min(loft_verts))
        .map(head_w)
        .collect();
    let mut seq: Vec<f64> = body_seq.iter().map(|(_, w)| *w).collect();
    let seam_step = match (seq.last(), head_seq.first()) {
        (Some(&b), Some(&h)) => (h - b).abs(),
        _ => f64::NAN,
    };
    seq.extend(head_seq);
    let max_step = seq
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f64::max);
    let mut max_sum_dev = 0.0f64;
    let mut max_influences = 0usize;
    let table: std::collections::HashSet<&str> =
        assembly.bones.iter().map(|b| b.name.as_str()).collect();
    let mut unresolved: Vec<String> = Vec::new();
    let mut bound: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for weights in &part.weights {
        let sum: f64 = weights.iter().map(|(_, w)| *w).sum();
        max_sum_dev = max_sum_dev.max((sum - 1.0).abs());
        max_influences = max_influences.max(weights.len());
        for (name, w) in weights {
            if !table.contains(name.as_str()) && !unresolved.contains(name) {
                unresolved.push(name.clone());
            }
            if *w > 0.0 {
                bound.insert(name.as_str());
            }
        }
    }
    let unbound_rows: Vec<String> = assembly
        .bones
        .iter()
        .filter(|b| !bound.contains(b.name.as_str()))
        .map(|b| b.name.clone())
        .collect();
    ColumnMetrics {
        max_step,
        seam_step,
        max_sum_dev,
        max_influences,
        unresolved_names: unresolved,
        unbound_rows,
    }
}

// ---- Topology helpers (S5) ----

/// Edge census over a face subset: (boundary edges,
/// non-manifold edges).
pub fn edge_census_subset(part: &Part, faces: &[usize]) -> (usize, usize) {
    let mut counts: std::collections::HashMap<(u32, u32), usize> = std::collections::HashMap::new();
    for &fi in faces {
        let idx = &part.faces[fi].indices;
        for w in 0..idx.len() {
            let (a, b) = (idx[w], idx[(w + 1) % idx.len()]);
            let key = if a < b { (a, b) } else { (b, a) };
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let boundary = counts.values().filter(|&&c| c == 1).count();
    let nonmanifold = counts.values().filter(|&&c| c > 2).count();
    (boundary, nonmanifold)
}

/// Face-connected components over a face subset (faces
/// joined by shared edges).
pub fn components_subset(part: &Part, faces: &[usize]) -> usize {
    let mut edge_faces: std::collections::HashMap<(u32, u32), Vec<usize>> =
        std::collections::HashMap::new();
    for (pos, &fi) in faces.iter().enumerate() {
        let idx = &part.faces[fi].indices;
        for w in 0..idx.len() {
            let (a, b) = (idx[w], idx[(w + 1) % idx.len()]);
            let key = if a < b { (a, b) } else { (b, a) };
            edge_faces.entry(key).or_default().push(pos);
        }
    }
    let mut parent: Vec<usize> = (0..faces.len()).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    for group in edge_faces.values() {
        for w in 1..group.len() {
            let (a, b) = (find(&mut parent, group[0]), find(&mut parent, group[w]));
            if a != b {
                parent[a] = b;
            }
        }
    }
    (0..faces.len())
        .filter(|&i| find(&mut parent, i) == i)
        .count()
}

// ---- The gate report and census (S1–S5) ----

fn gate(name: &str, pass: bool, measured: Value, band: &str) -> Value {
    json!({ "gate": name, "pass": pass, "measured": measured, "band": band })
}

/// Thousands-separated rendering for band text (the A3
/// bands carry "3,773"-style counts).
fn commas(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The full seat report for one head identity: assembly,
/// S1–S4 gates against the factory reference class, and
/// the S5 census. `factory` is the heir spec's scaled
/// form (the reference class for the normal-discontinuity
/// band and the field band).
pub fn seat_report(spec: &HeadSpec, plant: SeatPlant, factory_scaled: &Value) -> Value {
    seat_report_s(spec, plant, factory_scaled, Sampling::CAGE)
}

/// [`seat_report`] at an explicit sampling: the same 13
/// gates, with the three count expectations (ring A, bridge
/// triangles, open-body verts) following the profile
/// (assessment §A4.0). Every other band is the A3 band,
/// unchanged.
pub fn seat_report_s(
    spec: &HeadSpec,
    plant: SeatPlant,
    factory_scaled: &Value,
    sampling: Sampling,
) -> Value {
    let assembly = assemble_seated_s(spec, plant, sampling);
    let case = seat_case(&assembly, spec);
    let m = measure_seat(&case);
    let fcase = factory_seat_case(factory_scaled);
    let fm = measure_seat(&fcase);
    let (sens_made, sens_ok) = centre_sensitivity(&case, 0.001);
    let (sens_made2, sens_ok2) = centre_sensitivity(&case, -0.001);

    let field = measure_field(&spec.fragment());
    // The y-stretch property: the same profile built with
    // radial_scale = RSY instead of RSX (head_width folded
    // in identically), field measured the same way.
    let mut frag_y = spec.fragment();
    frag_y["radial_scale"] = json!(crate::bab_head::seat_rsy() * spec.head_width);
    let field_y = measure_field(&frag_y);
    let heir_field = measure_field(factory_scaled);

    let col = measure_column(&assembly);

    // The profile's count expectations (cage: 48 / 72 /
    // 3,773 — the A3 values).
    let ring_a_expected = sampling.main_ring as usize;
    let bridge_expected = ring_a_expected + 24;
    let open_expected = (expected_counts(sampling).0 - 1) as usize;

    let mut gates: Vec<Value> = Vec::new();
    // S1 — ring sanity.
    gates.push(gate(
        "S1 ring counts and monotonicity",
        m.ring_a_count == ring_a_expected
            && m.ring_b_count == 24
            && m.angles_a_monotonic
            && m.angles_b_monotonic,
        json!({
            "ring_a": m.ring_a_count, "ring_b": m.ring_b_count,
            "angles_a_monotonic": m.angles_a_monotonic,
            "angles_b_monotonic": m.angles_b_monotonic
        }),
        &format!(
            "ring A = {ring_a_expected}, ring B = 24, both polar-angle sequences strictly increasing"
        ),
    ));
    gates.push(gate(
        "S1 seat plane separation",
        m.plane_dev_a <= 1e-9 && m.plane_dev_b <= 1e-9,
        json!({ "plane_dev_a": m.plane_dev_a, "plane_dev_b": m.plane_dev_b }),
        "both rings coplanar with the seat plane within 1e-9 (refusal names the seat plane separation)",
    ));
    // S2 — tiling.
    gates.push(gate(
        "S2 bridge tiling",
        m.bridge_faces == bridge_expected && m.areas_one_sign && m.min_abs_signed_area > 0.0,
        json!({
            "bridge_faces": m.bridge_faces,
            "areas_one_sign": m.areas_one_sign,
            "min_abs_signed_area": m.min_abs_signed_area
        }),
        &format!(
            "exactly {ring_a_expected} + 24 = {bridge_expected} triangles, every signed area nonzero and of one sign"
        ),
    ));
    gates.push(gate(
        "S2 bridge edge length",
        m.max_bridge_edge <= 0.025,
        json!({ "max_bridge_edge": m.max_bridge_edge }),
        "max bridge edge <= 25 mm",
    ));
    gates.push(gate(
        "S2 radial-step profile",
        m.profile_max_dev <= 0.0005,
        json!({ "profile_max_dev": m.profile_max_dev }),
        "measured radial-step profile within 0.5 mm of the analytic superellipse-vs-ellipse profile (refusal names the radial-step profile)",
    ));
    gates.push(gate(
        "S2 normal discontinuity vs the factory seat",
        m.dihedral_mean <= 1.5 * fm.dihedral_mean && m.dihedral_max <= 1.5 * fm.dihedral_max,
        json!({
            "mean": m.dihedral_mean, "max": m.dihedral_max,
            "factory_mean": fm.dihedral_mean, "factory_max": fm.dihedral_max,
            "factory_ring_edges_without_two_faces": fm.ring_edges_without_two_faces,
            "ring_edges_without_two_faces": m.ring_edges_without_two_faces
        }),
        "mean and max dihedral <= 1.5x the same instrument on the factory's own seat",
    ));
    gates.push(gate(
        "S2 centre sensitivity",
        sens_ok && sens_ok2 && sens_made == bridge_expected && sens_made2 == bridge_expected,
        json!({ "plus_1mm": sens_ok, "minus_1mm": sens_ok2 }),
        "tiling verdict unchanged under centre y +/- 1 mm",
    ));
    // S3 — field.
    gates.push(gate(
        "S3 field back half",
        field.back_max_abs_dy <= 1e-8,
        json!({ "back_max_abs_dy": field.back_max_abs_dy }),
        "max |dy| on the back half <= 1e-8 m (A3.0 corrections 2+3: the carve term is exactly 0 there; the polar gaussians' sup over the half is ~4.3e-9 m at the side meridian)",
    ));
    gates.push(gate(
        "S3 field front magnitude",
        field.front_max_abs_dy >= 0.5 * heir_field.front_max_abs_dy
            && field.front_max_abs_dy <= 2.0 * heir_field.front_max_abs_dy,
        json!({
            "front_max_abs_dy": field.front_max_abs_dy,
            "heir_front_max_abs_dy": heir_field.front_max_abs_dy,
            "y_stretch_variant_front_max_abs_dy": field_y.front_max_abs_dy,
            "y_stretch_note": "the adapter's declared y-stretch (radial_scale = RSX while the y radii carry RSY): the same profile built with radial_scale = RSY, field measured identically; the difference is the stretch's size, reported per A3.0, not banded"
        }),
        "front max |dy| within [0.5x, 2x] of the heir loft's, same instrument",
    ));
    // S4 — weight seam.
    gates.push(gate(
        "S4 weight seam",
        col.max_step <= 0.3693 && col.seam_step <= 1e-12,
        json!({
            "max_step": col.max_step, "seam_step": col.seam_step,
            "blend_max_delta_body": assembly.blend_max_delta_body,
            "blend_max_delta_head": assembly.blend_max_delta_head
        }),
        "column max step <= 0.3693 (the factory head column's own max native step); seam-pair step = 0 within 1e-12 (refusal names the seam step)",
    ));
    gates.push(gate(
        "S4 weight hygiene",
        col.max_sum_dev <= 1e-9
            && col.unresolved_names.is_empty()
            && col.unbound_rows == vec!["mixamorig:Spine1".to_string()],
        json!({
            "max_sum_dev": col.max_sum_dev,
            "max_influences": col.max_influences,
            "unresolved_names": col.unresolved_names,
            "unbound_rows": col.unbound_rows
        }),
        "sums = 1 within 1e-9; every weight name resolves to a merged row; every merged row binds a vertex except Spine1 (the named chain-row exception)",
    ));

    // S5 — the census.
    let total_faces: Vec<usize> = (0..assembly.part.faces.len()).collect();
    let (whole_boundary, whole_nonmanifold) = edge_census_subset(&assembly.part, &total_faces);
    let whole_components = components_subset(&assembly.part, &total_faces);
    let patch = &case.patch_faces;
    let (patch_boundary, patch_nonmanifold) = edge_census_subset(&assembly.part, patch);
    let patch_components = components_subset(&assembly.part, patch);
    let morph_report: Vec<Value> = assembly
        .morphs
        .iter()
        .map(|(name, deltas)| {
            let max_abs = deltas
                .iter()
                .flat_map(|d| d.iter())
                .fold(0.0f64, |m, v| m.max(v.abs()));
            json!({ "name": name, "max_abs_delta": max_abs })
        })
        .collect();
    let census = json!({
        "format": "bab-seat-census/1",
        "head_spec": {
            "head_width": spec.head_width, "head_depth": spec.head_depth,
            "eye_spacing": spec.eye_spacing, "eye_z": spec.eye_z,
            "mouth_z": spec.mouth_z, "brow_z": spec.brow_z,
            "eyeball_centre_y": spec.eyeball_centre_y,
            "eyeball_r": spec.eyeball_r, "iris_r": spec.iris_r,
            "pupil_r": spec.pupil_r, "freckles": spec.freckles
        },
        "plant": format!("{plant:?}"),
        "verts": assembly.part.verts.len(),
        "faces": assembly.part.faces.len(),
        "head_offset": assembly.head_offset,
        "body_verts_open": assembly.head_offset,
        "bridge_faces": assembly.bridge_faces,
        "part_digests": {
            "verts": assembly.part.verts_digest(),
            "faces": assembly.part.faces_digest(),
            "weights": assembly.part.weights_digest(),
            "zones": assembly.part.zones_digest(),
            "uv": assembly.part.uv_hash()
        },
        "merged_bones_sha256": merged_bones_sha256(spec),
        "merged_bones_rows": assembly.bones.len(),
        "whole_part_topology": {
            "boundary_edges": whole_boundary,
            "nonmanifold_edges": whole_nonmanifold,
            "components": whole_components,
            "note": "descriptive: the head part carries open ribbon strips and separate closed assemblies by construction; the BaB arm shells intersect the torso uncapped-by-design (RECORD 9.6)"
        },
        "seat_patch_topology": {
            "boundary_edges": patch_boundary,
            "nonmanifold_edges": patch_nonmanifold,
            "components": patch_components
        },
        "morphs": {
            "channels": morph_report.len(),
            "transfer": "carried, not gated: the deltas are the factory path's derived Class M laws (R2d — position-evaluated under this head's own spec fragment; the adopted tables survive as gate evidence only and are not read), and face-state gating of the transfer is a named follow-on, not claimed here",
            "per_channel": morph_report
        }
    });
    gates.push(gate(
        "S5 seat patch weld",
        patch_boundary == 0 && patch_nonmanifold == 0 && patch_components == 1,
        json!({
            "boundary_edges": patch_boundary,
            "nonmanifold_edges": patch_nonmanifold,
            "components": patch_components
        }),
        "the seat patch (open body + bridge + head loft) is one closed manifold: 0 boundary, 0 non-manifold, 1 component",
    ));
    gates.push(gate(
        "S5 census shape",
        assembly.head_offset == open_expected && morph_report.len() == 36,
        json!({
            "body_verts_open": assembly.head_offset,
            "morph_channels": morph_report.len(),
            "verts": assembly.part.verts.len(),
            "faces": assembly.part.faces.len()
        }),
        &format!(
            "open body = {} verts ({} - the cap centre); 36 Fac_ channels carried",
            commas(open_expected),
            commas(open_expected + 1)
        ),
    ));

    json!({
        "format": "bab-seat-report/1",
        "gates": gates,
        "census": census,
        "factory_reference": {
            "bridge_faces": fm.bridge_faces,
            "dihedral_mean": fm.dihedral_mean,
            "dihedral_max": fm.dihedral_max,
            "profile_max_dev": fm.profile_max_dev,
            "plane_dev_a": fm.plane_dev_a,
            "plane_dev_b": fm.plane_dev_b
        }
    })
}
