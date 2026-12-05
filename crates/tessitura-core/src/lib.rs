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

pub fn crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
pub mod geometry;
pub mod morph_tables;

pub mod bab_measure;
pub mod bab_proportion;
