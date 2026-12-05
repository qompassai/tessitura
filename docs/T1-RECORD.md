# T1 record — host geometry core (partial landing, 2026-12-04)

This record is written under estate rule 13: what is measured is
stated with its numbers, what is not derived is named, and no reading
is claimed beyond its evidence. It accompanies the T1 commit.

## What T1 was asked to deliver (DESIGN §7)

Stages 1–6 of the geometry core in `tessitura-core`: spec load +
scale + canon-pin verification (landed in T0), lofts/tubes/welds,
weight fields, part builders, morph computation, bone table — with
the §2.1 measurements A (per-part dumps: per-vertex max delta +
per-part digests) and B (assembled body + all 36 morph delta sets)
against the Python reference dumps for heir (batch-2 seat) + sadie
(batch-2) + katya (batch-1), plus prima's canon-gap prefill spec as
a fourth, structurally reduced case.

## Landed and measured (measurement A)

Derivations were fitted against the oracle dumps in the T1 seat
(`~/.local/share/pax/tessitura-t1-20261204/`; drivers and dumps are
the working evidence). The reference builder's own seat build of the
heir spec reproduced the O1 GLB byte-identically (sha256
`ce9a30897…`) before derivation began, so the dumps are a verified
oracle.

| part | verts Δmax | weights Δmax | digests equal | reading |
|---|---|---|---|---|
| torso (×4 specs) | ≤ 5.9e-8 m | ≤ 1.7e-6 | zones, uv | first band (≤1e-6): byte-identity in play |
| pelvis+legs (×4) | ≤ 2.9e-8 m | ≤ 1.2e-6 | zones, uv | first band |
| arm L/R (×4) | ≤ 1.1e-7 m | 0 | faces, weights, zones, uv | first band |
| head loft (×3 template specs) | 1.21e-2 m | ≤ 1.5e-6 (heir weights digest EQ) | zones (heir/katya), uv | **fields not derived — see below** |

Vertex digests are not bit-equal for torso/pelvis/head-loft even at
these deltas: the reference's arithmetic path rounds differently in
the last bits (its own values carry ~1e-7 dust against every closed
form fitted). The arm — whose formula path was matched exactly —
shows digest equality is achievable where the path matches. Per the
pre-registered readings, deltas ≤ 1e-6 m put O1 byte-identity in
play for torso/pelvis/arm; the GLB-level byte check itself is
measurement B territory and is **NOT RUN** (below).

Derived laws of record (all fitted, then verified):

- **Loft**: eccentric-angle ellipse rings; bands triangulated
  (a, b+1, b) / (a, a+1, b+1); top cap centre at ring0 z − 0.008,
  fan (cap, k+1, k); u = k/n, v = 0.1·ring.
- **Bust field**: pure −Y displacement
  `amp · exp(−(z−bust.z)²/(2σ²)) · ey²/(ex²+ey²)` for ey < 0 —
  verified ≤ 2.1e-8 m on all displaced verts of all four dumps
  after ~15 simpler families were fitted and rejected with measured
  residuals, and the angular factor was isolated with synthetic
  cylinder probe specs run through the reference builder itself.
- **Spine weights**: top-down cascade of cubic-smoothstep
  transitions; window centres = α·ZS with α = [0.98, 1.10, 1.22,
  1.42, 1.475], width an absolute 0.05 m — exact at all 15
  transition/spec pairs.
- **Pelvis/leg weights**: rings 0–3 take the torso field; the hip
  and leg blends are constants in raw (template) space to ~1e-6
  (table in `geometry.rs`); the toe ring splits by local y sign
  (upper verts take Foot whole).
- **Arm tube**: rings at t = 0, ⅓, ⅔, 1 and 0, ¼, ½, ¾, 1 along
  shoulder→elbow→wrist; frame direction = central difference of
  ring centres (the elbow ring's frame follows the difference
  across the joint — 8e-8 m — not either segment direction); u =
  Gram–Schmidt projection of +X; quad faces; per-ring weight table.
- **Head loft**: per-row ring counts; the 24→32 band is an angle
  zipper (56 = 24+32 faces); cap centre at last-ring z + 0.010 with
  an ascending fan; per-ring Neck/Head weight table; LIP/LID zone
  windows (heir/katya exact; sadie's windows drift by two verts —
  the assignment follows her eye placement, rule not yet closed).

## Named open derivations (not defects in landed code)

1. **Loft diagonal rule.** Torso/pelvis/head band faces share the
   same quad set as the reference, but the reference flips the
   diagonal on a spec-independent (band, k) pattern. Five candidate
   rules were fitted and rejected with counts (min-diagonal,
   expansion, midpoint convexity 2-D/3-D, outward-normal,
   radial-difference); the best correlate (min signed volume about
   the ring centre) matches 227/264 quads. Faces digests therefore
   differ for the lofts; vertex geometry is unaffected.
2. **Band-0 zipper tie-breaks.** At exact angle ties (i+1 ∈ {6, 12,
   18, 24}) the reference's advance order is not reproduced by the
   angle rule, the chord rule, arc-length, or f32-accumulation
   variants (best 52/56 faces). Confined to the head loft's first
   band; geometry identical.
3. **face2 displacement fields (head).** The loft is landed as the
   pure ellipse. The fields are pure-Y, gaussian-family, driven by
   the ~40 face2 parameters (nose/tip/bridge/nostril, lips, lids,
   cheeks, chin, jaw). Measured residual of the unfielded loft:
   median 0, p90 0.5 mm, worst 12.1 mm at the nose-tip vert. This
   is the single largest remaining geometry derivation.
4. **Reduced (prefill) head form.** Prima's prefill spec carries a
   13-section head with a different weight profile (Δw up to 0.205)
   and an offset cap; the landed loft covers the 18-section
   template form. Prefill torso/pelvis/arm measure in the first
   band like the template specs.

## NOT RUN

- **Measurement B** (assembled body per-vertex deltas + digests;
  morph deltas for all 36 Fac_ sets): the head eye assemblies
  (sclera/iris/pupil/heart grids, lashes, brows, teeth, mouth
  interior, socket fillers), the hand builder (palm + finger tubes
  + joint computation), hair, outfit, the bridge/assembly stage,
  morph computation, and the bone table are **not yet derived or
  implemented**. Their structural censuses are in the T1 seat
  drivers (`an_survey.py`, `an_headfit.py`): e.g. head = loft 569 +
  per-eye assemblies of 258 verts in fixed zone runs; hand = 534
  verts (PALM 48 / FINGER 480 / SKIN 6) with a measured joint-chain
  dictionary per finger. These are the remaining T1 stages, in
  derivation order: face2 fields → eye assemblies → hand →
  bridges/assembly → morphs → bone table → hair/outfit.
- O1 GLB byte-identity: not claimed and not tested; it becomes
  testable only when measurement B's parts exist.

## Gates (this commit)

- `cargo test` in the Nix devshell: **22/22** (18 T0 + 4 geometry:
  smoothstep, torso weight samples against dump values, torso shape
  + uv-hash constant, part counts for pelvis/arm/head-loft).
- `cargo clippy --all-targets -- -D warnings`: **clean**.
- `cargo fmt --check`: **clean**.

## What T2 needs

T2 (the Blender shim) is unaffected in shape: the eleven frozen ops
stand. The host side it will drive now covers torso, pelvis+legs,
both arms, and the unfielded head loft. The remaining T1 stages
above should land before or alongside T2's application stage,
since expect-dump parity for the head and hands depends on them.
The `t1-build` CLI subcommand is the measurement harness used for
this record (spec → per-part JSON in dump format); it is tooling,
not a build route.


---

## Inherited question from T7 tranche 3 (2026-12-04, transfer note)

Appended uncommitted by the T7 tranche-3 lane; its landing rides
tessitura's own next commit (a tessitura-side act, not a T7 push).

**Physio MCP evaluation.** T7's tranche-3 remainder carried one
open question: whether `physio_profile_validate` (over the B6
`physio-profile` crate, format `physio-profile/1`, CLI
`canon|check|eval`) earns an MCP server face. Under the T7 plan
the hook was justified only if the factory surface calls the
physio evaluator in-line. The factory's permanent home is
tessitura (Owner ruling 2026-12-04 12:08 PT), so the question
moves with it: **does tessitura's factory call the physio hook
in-line?** That is a tessitura-side design input for the tranche
planning after T1/T2. Until it is answered yes, the B6 CLI
remains the surface of record and no MCP face is built. Full
disposition: `~/workspace/pure-onyx-audit-20261204/T7-TRANCHE3-RECORD.md`.

**Amendment — question ANSWERED (Owner ruling 2026-12-04 13:53 PT).**
The question above is closed: the physio MCP face
(`physio_profile_validate`) and the in-line factory hook are IN
tessitura T2's scope by Owner ruling, under the need-evidence
caveat (the demonstrated-need trigger the note above waits for is
suspended for capabilities in pipelines not yet runnable
end-to-end). Source: need-evidence sweep candidate 1,
~/workspace/need-evidence-sweep-20261204/SWEEP.md. The build
executes when T2 is commissioned; T1's remainder remains the
order of record ahead of it. This amendment rides the same
uncommitted state as the note it amends.
