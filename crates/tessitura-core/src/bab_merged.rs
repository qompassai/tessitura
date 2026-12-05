//! `bab-merged-bones/1`: the merged bone table owed at the
//! head seat (absorption record §A3.0), derived — never
//! hand-typed — from the two source tables:
//!
//! - the BaB table (`bab_params::BONE_TABLE`, 19 rows, bare
//!   names), which carries every position this build's
//!   vertices were authored against;
//! - the factory table's conventions (`geometry::bone_table`,
//!   54 rows, `mixamorig:` frame): the naming frame, the
//!   spine chain's shape, the eye rows' form, and the Head
//!   row's length.
//!
//! Contents rule: every row that binds a vertex of the
//! merged build, plus every row on such a row's parent
//! chain. That yields 22 rows. The factory's finger rows
//! (30) and ToeBase rows (2) bind no vertex of this build
//! — there is no hand build in it — and are excluded, by
//! name, in the emitted artefact; they arrive with the
//! hand seat, derived then, under the same rule.
//!
//! Named reading (platform adaptation plan, item B-3):
//! MB-Lab's `joints_offset` family expresses skeleton
//! refit as DATA beside the morph data — a base joints
//! file anchoring each joint endpoint to a template-mesh
//! vertex, plus a sparse offset table (endpoint name →
//! [dx, dy, dz]) carrying only the endpoints that need
//! correction. The FORM taken here is "the refit ships as
//! a versioned artefact beside the build, derived from
//! the character's own documents" — this module's table
//! is emitted per head spec, deterministically, and its
//! hash rides in the seat census. What was refused: every
//! MB-Lab value, vertex index, and line of code (AGPL /
//! GPL posture; output not shippable), and the static
//! offset-table mechanism itself where a derivation rule
//! is available — the estate's tables are computed from
//! the spec, not corrected after the fact. One MB-Lab
//! property the merged table does NOT have, recorded
//! plainly: its joints are anchored to the surface, so
//! they follow proportion changes; this table (like both
//! source builders' tables) is derived for the neutral
//! body plus the head spec's landmarks — the eye rows DO
//! move with the head spec; body-proportion parameters
//! do not refit it. That is the source builders' own
//! posture (shape keys over a fixed armature), not a new
//! limitation invented here.

use crate::bab_head::HeadSpec;
use crate::bab_params::BONE_TABLE;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// The merged table artefact's format string.
pub const MERGED_BONES_FORMAT: &str = "bab-merged-bones/1";

/// One row of the merged table: (name, parent, head, tail)
/// in the factory naming frame.
#[derive(Debug, Clone, PartialEq)]
pub struct MergedBone {
    pub name: String,
    pub parent: Option<String>,
    pub head: [f64; 3],
    pub tail: [f64; 3],
}

/// The name map: BaB bone name → factory-frame name. Every
/// BaB row has exactly one image; the map is total over
/// the 19-row table.
pub const NAME_MAP: [(&str, &str); 19] = [
    ("pelvis", "mixamorig:Hips"),
    ("spine", "mixamorig:Spine"),
    ("chest", "mixamorig:Spine2"),
    ("neck", "mixamorig:Neck"),
    ("head", "mixamorig:Head"),
    ("clavicle.L", "mixamorig:LeftShoulder"),
    ("upperarm.L", "mixamorig:LeftArm"),
    ("forearm.L", "mixamorig:LeftForeArm"),
    ("hand.L", "mixamorig:LeftHand"),
    ("thigh.L", "mixamorig:LeftUpLeg"),
    ("shin.L", "mixamorig:LeftLeg"),
    ("foot.L", "mixamorig:LeftFoot"),
    ("clavicle.R", "mixamorig:RightShoulder"),
    ("upperarm.R", "mixamorig:RightArm"),
    ("forearm.R", "mixamorig:RightForeArm"),
    ("hand.R", "mixamorig:RightHand"),
    ("thigh.R", "mixamorig:RightUpLeg"),
    ("shin.R", "mixamorig:RightLeg"),
    ("foot.R", "mixamorig:RightFoot"),
];

/// The factory-frame image of a BaB bone name.
pub fn factory_name(bab_name: &str) -> Option<&'static str> {
    NAME_MAP
        .iter()
        .find(|(b, _)| *b == bab_name)
        .map(|(_, f)| *f)
}

// The factory spine chain at ZS = 1 (geometry::bone_table):
// Spine head 1.005, Spine1 head 1.105, Spine2 head 1.225,
// Spine2 tail 1.415. Spine1's span as fractions of the
// Spine-head → Spine2-tail span, transferred onto the BaB
// chain in `merged_bone_table`.
const FACTORY_SPINE_HEAD: f64 = 1.005;
const FACTORY_SPINE1_HEAD: f64 = 1.105;
const FACTORY_SPINE2_HEAD: f64 = 1.225;
const FACTORY_SPINE2_TAIL: f64 = 1.415;
/// The factory Head row's length (1.68 − 1.50), dilated by
/// the seat's ZS in the merged table.
const FACTORY_HEAD_LEN: f64 = 0.18;
/// The factory eye rows' tail offset: (0, −0.0336 · rs, 0).
const FACTORY_EYE_TAIL_DY: f64 = 0.0336;

fn bab_row(name: &str) -> ([f64; 3], [f64; 3]) {
    let row = BONE_TABLE
        .iter()
        .find(|(n, _, _, _)| *n == name)
        .unwrap_or_else(|| panic!("BaB bone table carries {name}"));
    (row.2, row.3)
}

fn row(name: &str, parent: Option<&str>, head: [f64; 3], tail: [f64; 3]) -> MergedBone {
    MergedBone {
        name: format!("mixamorig:{name}"),
        parent: parent.map(|p| format!("mixamorig:{p}")),
        head,
        tail,
    }
}

/// Derive the merged table for one head identity. Pure:
/// the same head spec yields the same table, byte for byte
/// in the emitted artefact.
pub fn merged_bone_table(spec: &HeadSpec) -> Vec<MergedBone> {
    let mut rows: Vec<MergedBone> = Vec::with_capacity(22);

    // Axial chain. Hips/Spine from the BaB rows by the name
    // map; Spine1 inserted by chain-fraction transfer;
    // Spine2 is the BaB chest row.
    let (hips_h, hips_t) = bab_row("pelvis");
    rows.push(row("Hips", None, hips_h, hips_t));
    let (spine_h, _) = bab_row("spine");
    let (_, chest_t) = bab_row("chest");
    let span = chest_t[2] - spine_h[2];
    let f1 =
        (FACTORY_SPINE1_HEAD - FACTORY_SPINE_HEAD) / (FACTORY_SPINE2_TAIL - FACTORY_SPINE_HEAD);
    let f2 =
        (FACTORY_SPINE2_HEAD - FACTORY_SPINE_HEAD) / (FACTORY_SPINE2_TAIL - FACTORY_SPINE_HEAD);
    let s1_h = spine_h[2] + f1 * span;
    let s1_t = spine_h[2] + f2 * span;
    rows.push(row(
        "Spine",
        Some("Hips"),
        spine_h,
        [spine_h[0], spine_h[1], s1_h],
    ));
    rows.push(row(
        "Spine1",
        Some("Spine"),
        [spine_h[0], spine_h[1], s1_h],
        [spine_h[0], spine_h[1], s1_t],
    ));
    rows.push(row(
        "Spine2",
        Some("Spine1"),
        [spine_h[0], spine_h[1], s1_t],
        chest_t,
    ));

    // Neck: the BaB row verbatim — its work in the merged
    // build is the body's neck, authored against this
    // pivot. Head: chain contiguity (both source tables
    // have Head.head == Neck.tail) and the seat-dilated
    // factory Head length.
    let (neck_h, neck_t) = bab_row("neck");
    rows.push(row("Neck", Some("Spine2"), neck_h, neck_t));
    let head_tail_z = neck_t[2] + FACTORY_HEAD_LEN * crate::bab_head::seat_zs();
    rows.push(row(
        "Head",
        Some("Neck"),
        neck_t,
        [neck_t[0], neck_t[1], head_tail_z],
    ));

    // Per side: the eye row from the head spec, then the
    // arm and leg chains from the BaB rows by the name map.
    for (sign, side, bab_side) in [(1.0, "Left", "L"), (-1.0, "Right", "R")] {
        let eye = [sign * spec.eye_spacing, spec.eyeball_centre_y, spec.eye_z];
        let eye_tail = [
            eye[0],
            eye[1] - FACTORY_EYE_TAIL_DY * spec.radial_scale(),
            eye[2],
        ];
        rows.push(row(&format!("{side}Eye"), Some("Head"), eye, eye_tail));
        let chain: [(&str, &str, Option<&str>); 7] = [
            ("clavicle", "Shoulder", Some("Spine2")),
            ("upperarm", "Arm", None),
            ("forearm", "ForeArm", None),
            ("hand", "Hand", None),
            ("thigh", "UpLeg", Some("Hips")),
            ("shin", "Leg", None),
            ("foot", "Foot", None),
        ];
        let mut prev_factory: Option<String> = None;
        for (bab_stem, factory_stem, fixed_parent) in chain {
            let bab_name = format!("{bab_stem}.{bab_side}");
            let (h, t) = bab_row(&bab_name);
            let parent = match fixed_parent {
                Some(p) => Some(format!("mixamorig:{p}")),
                None => prev_factory.clone(),
            };
            let name = format!("mixamorig:{side}{factory_stem}");
            rows.push(MergedBone {
                name: name.clone(),
                parent,
                head: h,
                tail: t,
            });
            prev_factory = Some(name);
            // The leg chain restarts its parent tracking at
            // the thigh (parent Hips); arm rows chain among
            // themselves.
            if bab_stem == "hand" {
                prev_factory = None;
            }
        }
    }
    rows
}

/// The factory-frame rows this build does NOT carry, with
/// the reason, for the artefact's exclusion record: the
/// finger rows and ToeBase rows bind no vertex here.
pub fn excluded_rows() -> Vec<String> {
    let mut out = Vec::with_capacity(32);
    for side in ["Left", "Right"] {
        for finger in ["Thumb", "Index", "Middle", "Ring", "Pinky"] {
            for j in 1..=3 {
                out.push(format!("mixamorig:{side}Hand{finger}{j}"));
            }
        }
        out.push(format!("mixamorig:{side}ToeBase"));
    }
    out
}

/// The versioned artefact document for one head identity:
/// the table, its derivation record, and its exclusions.
/// Deterministic — serialising the same spec twice yields
/// the same bytes.
pub fn merged_bones_document(spec: &HeadSpec) -> Value {
    let rows: Vec<Value> = merged_bone_table(spec)
        .iter()
        .map(|r| {
            json!({
                "name": r.name,
                "parent": r.parent,
                "head": r.head,
                "tail": r.tail
            })
        })
        .collect();
    json!({
        "format": MERGED_BONES_FORMAT,
        "derived_from": {
            "bab_table": "tessitura bab_params::BONE_TABLE (19 rows, positions verbatim by the name map)",
            "factory_conventions": "tessitura geometry::bone_table: mixamorig: frame, Spine1 chain fractions [0.243902, 0.536585] of the Spine-head to Spine2-tail span, eye tail offset (0, -0.0336 * radial_scale, 0), Head length 0.18 * seat ZS",
            "neck_row": "the BaB neck row verbatim (the merged build's neck verts were authored against this pivot); the seat-dilated factory Neck was considered and refused (it would re-pivot the body's neck by +111 mm)",
            "head_row": "head = Neck tail (chain contiguity, both source tables); tail = head + 0.18 * seat ZS",
            "head_spec": {
                "eye_spacing": spec.eye_spacing,
                "eye_z": spec.eye_z,
                "eyeball_centre_y": spec.eyeball_centre_y,
                "head_width": spec.head_width
            }
        },
        "contents_rule": "every row that binds a vertex of the merged build, plus every row on such a row's parent chain",
        "excluded": {
            "reason": "bind no vertex of this build (no hand build exists in it); they arrive with the hand seat, derived then under the same rule",
            "rows": excluded_rows()
        },
        "rows": rows
    })
}

/// The artefact's sha256 over its deterministic serialised
/// form (the form the CLI writes to disk).
pub fn merged_bones_sha256(spec: &HeadSpec) -> String {
    let text = serde_json::to_string_pretty(&merged_bones_document(spec))
        .expect("the artefact document serialises");
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_22_rows_and_the_chain_is_contiguous() {
        let rows = merged_bone_table(&HeadSpec::neutral());
        assert_eq!(rows.len(), 22);
        let by_name = |n: &str| rows.iter().find(|r| r.name == n).unwrap();
        // Head.head == Neck.tail, as in both source tables.
        assert_eq!(
            by_name("mixamorig:Head").head,
            by_name("mixamorig:Neck").tail
        );
        // Spine1 splits the BaB span at the factory fractions.
        let spine = by_name("mixamorig:Spine");
        let spine2 = by_name("mixamorig:Spine2");
        assert!((spine.tail[2] - 1.1224390243902439).abs() < 1e-12);
        assert!((spine2.head[2] - 1.2453658536585366).abs() < 1e-12);
        // Every parent resolves inside the table.
        for r in &rows {
            if let Some(p) = &r.parent {
                assert!(rows.iter().any(|q| &q.name == p), "parent {p} present");
            }
        }
    }

    #[test]
    fn name_map_is_total_over_the_bab_table() {
        for (name, _, _, _) in BONE_TABLE {
            assert!(factory_name(name).is_some(), "{name} maps");
        }
        assert_eq!(excluded_rows().len(), 32);
    }

    #[test]
    fn artefact_is_deterministic() {
        let spec = HeadSpec::neutral();
        assert_eq!(
            merged_bones_sha256(&spec),
            merged_bones_sha256(&spec.clone())
        );
    }
}
