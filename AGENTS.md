# AGENTS.md — tessitura

## What this repo is

Clean-room Rust rebuild of the estate's parametric character builder:
a foundry spec goes in, a gated character build comes out. It consumes
a single JSON spec (parametric section tables for torso/pelvis/head,
part parameter blocks, a morph list, a palette, outfit blocks, physics
references) and produces, per build, a `.blend`, a `.glb`, and a
`build_record.json` — each build pinned to the sha256 of its spec
bytes, with the pin verified before any build work starts.

Licence: Apache-2.0. Status: development register (SemVer 0.x); the
public surface is unstable while the build tranches land. The
programme charter is `docs/DESIGN.md`.

## Layout

- `crates/tessitura-core` — library: spec parsing + pin verification,
  the host geometry core (lofts, weight fields, part builders, morphs,
  bone table), the `tessitura-job/1` / `tessitura-result/1` contract
  types, the export census, and every gate verdict. No Blender, no
  subprocess.
- `crates/tessitura` — binary: the CLI a human drives, orchestrating
  the core and the versioned Blender shim (`tessitura_shim.py`,
  checked in, hash-pinned in every build record; never generated).
- `docs/` — `DESIGN.md` (charter), plus mapping and record files.
- `oracle/`, `schemas/`, `tools/` — oracle artefacts, schemas, tools
  as listed at the repo root.

## Build / run entry points (evidence: README, Cargo.toml, flake.nix)

Workspace members are `crates/tessitura-core` and `crates/tessitura`
(root `Cargo.toml`, resolver 2, edition 2021). The flake provides a
dev shell with rustc, cargo, clippy, rustfmt, and rust-analyzer.

CLI commands named in the README:

- `tessitura build <spec> --pin <sha256>`
- `tessitura census`
- `tessitura battery`
- `tessitura derive-rig`
- `tessitura springs`

## Conventions the evidence states

- Dual-usability is the doctrine: everything the CLI does is a
  library call first, exact and inspectable through code, and
  drivable by hand through the CLI.
- Clean-room: derived from contracts — the consumed spec format, the
  gate definitions (A10.1/A10.2 export census and bend battery, the
  panel bar, R-6 springs), and hash-listed oracle artefacts — never
  transliterated from the Python builder it replaces. Equivalence is
  proven against outputs and gates, per the oracle set in
  `docs/DESIGN.md`.
- Content discipline: this repo contains mechanism only. Production
  specs, oracle GLBs, and character artefacts live in their own seats
  and repos and are referenced by hash; the test suite uses synthetic
  mini-specs and digest fixtures, never a production character's spec.
- Workspace clippy lints: `all = "deny"` (root `Cargo.toml`).

## Agent memory and skills

- Repo memory, if present, lives under `.agents/memory/`; check it
  before starting and keep standing notes there, not in this file.
- Skills slots, if present, are `.claude/skills/` for Claude Code and
  the repo's own skills locations named in its documentation; the
  evidence pack for this repo lists no skills entries.
