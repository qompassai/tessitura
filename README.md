# tessitura

Clean-room Rust rebuild of the estate's parametric character builder:
a foundry spec goes in, a gated character build comes out.

`tessitura` consumes a single JSON spec (parametric section tables for
torso/pelvis/head, part parameter blocks, a morph list, a palette, outfit
blocks, physics references) and produces, per build: a `.blend`, a `.glb`,
and a `build_record.json` — each build pinned to the sha256 of its spec
bytes, with the pin verified before any build work starts.

## Shape

- `tessitura-core` (library): spec parsing + pin verification, the host
  geometry core (lofts, weight fields, part builders, morphs, bone
  table), the `tessitura-job/1` / `tessitura-result/1` contract types,
  the export census, and every gate verdict. No Blender, no subprocess.
- `tessitura` (binary): the CLI a human drives — `tessitura build
  <spec> --pin <sha256>`, `tessitura census`, `tessitura battery`,
  `tessitura derive-rig`, `tessitura springs` — orchestrating the core
  and the versioned Blender shim (`tessitura_shim.py`, checked in,
  hash-pinned in every build record; never generated).

Dual-usability is the doctrine: everything the CLI does is a library
call first, exact and inspectable through code, and drivable by hand
through the CLI.

## Clean-room statement

This implementation is derived from contracts — the consumed spec
format, the gate definitions (A10.1/A10.2 export census and bend
battery, the panel bar, R-6 springs), and hash-listed oracle artefacts
of record — never transliterated from the Python builder it replaces.
Equivalence is proven against outputs and gates (per-part digests,
per-bone mass, census and battery verdicts, planted controls), per the
oracle set in `docs/DESIGN.md`.

## Content discipline

This repo contains mechanism only. Production specs, oracle GLBs, and
character artefacts live in their own seats and repos and are
referenced by hash; the test suite uses synthetic mini-specs and digest
fixtures, never a production character's spec.

## Status

Development register (SemVer 0.x); the public surface is unstable while
the build tranches land. The programme charter is `docs/DESIGN.md`.

Licence: Apache-2.0.
