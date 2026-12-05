//! tessitura-core: host geometry core, spec contract, and gate verdicts.
//!
//! Everything in this crate is a pure function over data: no Blender,
//! no subprocess. See `docs/DESIGN.md` for the programme charter.

pub mod bab_geometry;
pub mod bab_head;
pub mod bab_landmarks;
pub mod bab_merged;
pub mod bab_params;
pub mod bab_seat;
pub mod bab_spec;
pub mod contract;
pub mod oracle;
pub mod part;
pub mod spec;

/// Build-report label of the sampling-bound classes still pinned
/// (DESIGN S9 risk 3, mechanised at R1 exit): Classes W and M are
/// derived in this configuration (M integrated at R2d); Class C
/// remains pinned.
pub const PINNED_CLASS_LABEL: &str = "Class W derived; Class M derived; Class C pinned";

pub fn crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
pub mod fieldcheck;
pub mod geometry;
pub mod pilot_laws;
pub mod eye_laws;
pub mod mouth_laws;
pub mod morph_tables;

pub mod bab_measure;
pub mod bab_proportion;
