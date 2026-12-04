//! The driver contract (DESIGN.md §3): `tessitura-job/1` goes to the
//! shim, `tessitura-result/1` comes back. One fixed shim, data in,
//! measurements out — no generated code crosses the boundary, and the
//! host renders every verdict from the returned measurements.
//!
//! The op vocabulary is frozen by T0: the shim refuses an op it does
//! not know by name, and refuses a plan whose sha256 does not match
//! the job's declared pin.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const JOB_FORMAT: &str = "tessitura-job/1";
pub const RESULT_FORMAT: &str = "tessitura-result/1";

/// The closed shim op vocabulary, frozen at T0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShimOp {
    CreateMesh,
    ApplyWeights,
    ApplyMorphs,
    CreateArmature,
    ParentSkin,
    SaveBlend,
    ExportGlb,
    DumpExpect,
    BendBattery,
    PlantControls,
    PanelAppend,
}

impl ShimOp {
    pub fn name(&self) -> &'static str {
        match self {
            ShimOp::CreateMesh => "create_mesh",
            ShimOp::ApplyWeights => "apply_weights",
            ShimOp::ApplyMorphs => "apply_morphs",
            ShimOp::CreateArmature => "create_armature",
            ShimOp::ParentSkin => "parent_skin",
            ShimOp::SaveBlend => "save_blend",
            ShimOp::ExportGlb => "export_glb",
            ShimOp::DumpExpect => "dump_expect",
            ShimOp::BendBattery => "bend_battery",
            ShimOp::PlantControls => "plant_controls",
            ShimOp::PanelAppend => "panel_append",
        }
    }

    /// The full frozen vocabulary, in contract order.
    pub fn vocabulary() -> Vec<&'static str> {
        [
            ShimOp::CreateMesh,
            ShimOp::ApplyWeights,
            ShimOp::ApplyMorphs,
            ShimOp::CreateArmature,
            ShimOp::ParentSkin,
            ShimOp::SaveBlend,
            ShimOp::ExportGlb,
            ShimOp::DumpExpect,
            ShimOp::BendBattery,
            ShimOp::PlantControls,
            ShimOp::PanelAppend,
        ]
        .iter()
        .map(|op| op.name())
        .collect()
    }
}

/// A geometry array: inline, or a binary sidecar named by path + sha256
/// (the format names both encodings; the shim verifies the pin).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArrayData {
    Inline(Vec<f64>),
    Sidecar { sidecar: String, sha256: String },
}

/// One part's build plan: all numbers are data the host computed; the
/// shim contains no spec logic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartPlan {
    pub name: String,
    /// Vertex positions, xyz interleaved.
    pub positions: ArrayData,
    /// Faces as index lists (triangles or quads), with material names.
    pub faces: Vec<FacePlan>,
    /// Per-vertex UV pairs, uv interleaved; same order as positions.
    pub uvs: ArrayData,
    /// Per-vertex material zone names.
    pub zones: Vec<String>,
    /// Per-vertex bone weights: (bone name, weight) pairs.
    pub weights: Vec<Vec<(String, f64)>>,
    /// Morph delta sets by morph name: xyz-interleaved deltas per vertex.
    pub morphs: Vec<MorphPlan>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FacePlan {
    pub indices: Vec<u32>,
    pub material: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MorphPlan {
    pub name: String,
    pub deltas: ArrayData,
}

/// One bone of the armature table: name, head, tail, parent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BonePlan {
    pub name: String,
    pub head: [f64; 3],
    pub tail: [f64; 3],
    pub parent: Option<String>,
}

/// The build plan carried by a job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildPlan {
    /// sha256 of the plan's canonical serialization; the shim refuses
    /// a plan whose digest does not match.
    pub sha256: String,
    pub parts: Vec<PartPlan>,
    pub bones: Vec<BonePlan>,
    /// Palette: material name -> linear RGBA parameters the shim
    /// creates as Blender materials.
    pub materials: Vec<(String, [f64; 4])>,
}

/// `tessitura-job/1`: one job document for the shim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub format: String,
    /// The canon pin of the spec this job was built from.
    pub spec_pin: String,
    pub plan: BuildPlan,
    pub ops: Vec<ShimOp>,
}

impl Job {
    pub fn new(spec_pin: String, plan: BuildPlan, ops: Vec<ShimOp>) -> Job {
        Job {
            format: JOB_FORMAT.to_string(),
            spec_pin,
            plan,
            ops,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.format != JOB_FORMAT {
            return Err(format!(
                "job format must be {JOB_FORMAT}, got {}",
                self.format
            ));
        }
        Ok(())
    }
}

/// Per-op outcome in a result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpOutcome {
    pub op: ShimOp,
    pub ok: bool,
    pub detail: Option<String>,
}

/// An artefact the shim produced, with its digest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtefactRef {
    pub role: String,
    pub path: String,
    pub sha256: String,
}

/// `tessitura-result/1`: what the shim returns. The host — never the
/// shim — renders verdicts from these measurements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobResult {
    pub format: String,
    pub ops: Vec<OpOutcome>,
    pub artefacts: Vec<ArtefactRef>,
    /// The expect-dump payload (stage 11), when `dump_expect` ran.
    pub expect: Option<Value>,
    /// Bend-battery measurements (stage 13), when `bend_battery` ran.
    pub battery: Option<Value>,
    /// Verbatim shim error channel; set when any op failed.
    pub error: Option<String>,
}

impl JobResult {
    pub fn validate(&self) -> Result<(), String> {
        if self.format != RESULT_FORMAT {
            return Err(format!(
                "result format must be {RESULT_FORMAT}, got {}",
                self.format
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulary_is_the_frozen_eleven() {
        assert_eq!(
            ShimOp::vocabulary(),
            vec![
                "create_mesh",
                "apply_weights",
                "apply_morphs",
                "create_armature",
                "parent_skin",
                "save_blend",
                "export_glb",
                "dump_expect",
                "bend_battery",
                "plant_controls",
                "panel_append"
            ]
        );
    }

    #[test]
    fn job_roundtrips_and_validates() {
        let job = Job::new(
            "ab12".to_string(),
            BuildPlan {
                sha256: "cd34".to_string(),
                parts: vec![PartPlan {
                    name: "torso".to_string(),
                    positions: ArrayData::Inline(vec![0.0, 0.0, 1.0]),
                    faces: vec![FacePlan {
                        indices: vec![0, 1, 2],
                        material: "Skin".to_string(),
                    }],
                    uvs: ArrayData::Sidecar {
                        sidecar: "uvs.bin".to_string(),
                        sha256: "ef56".to_string(),
                    },
                    zones: vec!["SKIN".to_string()],
                    weights: vec![vec![("mixamorig:Hips".to_string(), 1.0)]],
                    morphs: vec![],
                }],
                bones: vec![BonePlan {
                    name: "mixamorig:Hips".to_string(),
                    head: [0.0, 0.0, 0.95],
                    tail: [0.0, 0.0, 1.0],
                    parent: None,
                }],
                materials: vec![("Skin".to_string(), [0.9, 0.7, 0.6, 1.0])],
            },
            vec![ShimOp::CreateMesh, ShimOp::ExportGlb],
        );
        let text = serde_json::to_string(&job).unwrap();
        assert!(text.contains("\"tessitura-job/1\""));
        assert!(text.contains("\"create_mesh\""));
        let back: Job = serde_json::from_str(&text).unwrap();
        assert_eq!(back, job);
        assert!(back.validate().is_ok());
    }

    #[test]
    fn unknown_op_is_refused_at_parse() {
        let text = r#"{"format":"tessitura-job/1","spec_pin":"x","plan":{"sha256":"y","parts":[],"bones":[],"materials":[]},"ops":["teleport"]}"#;
        assert!(serde_json::from_str::<Job>(text).is_err());
    }

    #[test]
    fn result_validates_format() {
        let r = JobResult {
            format: RESULT_FORMAT.to_string(),
            ops: vec![],
            artefacts: vec![],
            expect: None,
            battery: None,
            error: None,
        };
        assert!(r.validate().is_ok());
        let bad = JobResult {
            format: "other/9".to_string(),
            ..r
        };
        assert!(bad.validate().is_err());
    }
}
