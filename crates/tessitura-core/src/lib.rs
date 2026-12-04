//! tessitura-core: host geometry core, spec contract, and gate verdicts.
//!
//! Everything in this crate is a pure function over data: no Blender,
//! no subprocess. See `docs/DESIGN.md` for the programme charter.

pub fn crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
