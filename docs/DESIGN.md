# D6 — Clean-room Rust rebuild of the parametric character builder: design + partition census

**Commission:** Owner ruling 2026-12-04 09:04 PT (Pure Onyx D6, as amended
by the Owner: clean-room Rust rebuild instead of a repo home for the Python
builder). **Status: DESIGN ONLY — no builder code written.** This document
is the partition census, the driver contract, the oracle set, the home
recommendation, and the tranche plan the build itself will run under.

**Clean-room discipline (binding on every tranche below):** behaviour is
derived from the CONTRACTS — the foundry-spec format as consumed, the gate
definitions (A10.1/A10.2, panel bar, R-6 springs), the census rules, and
known-good outputs of record. The Python sources were read for exactly one
purpose: the stage inventory (WHAT each stage does, what it consumes, what
it emits). No Python expression, constant table, or control-flow shape is
transliterated; where a numeric behaviour matters (a weight falloff, a
morph relation), it is re-derived from the spec/gate that defines it or
measured against the oracle artefacts, and the measurement is the record.

---

## 1. Census — which builder, which copies

There is no single "the builder" on primo; the census names the copies of
record and scopes the rest out explicitly.

| Artefact | Canonical copy for this census | sha256 | Notes |
|---|---|---|---|
| `build_character.py` (D-654 parametric builder, batch-2 of record) | `~/.local/share/pax/fleet-rigs-batch2-20261201/src/build_character.py` | `70d2e685a273c2a0bb…` | 1,746 lines. Byte-identical copies in the Desperado spike seat and the 2.5D rebuild seat; this is the copy B10 wrapped and the copy that produced the batch-2 fleet + the heir spike GLB. **The census baseline.** |
| `build_character.py` (batch-1) | `~/.local/share/pax/fleet-rigs-batch1-20261201/src/build_character.py` | `b50faeb219afea96…` | 1,838 lines; ~27 copies, mostly vendored into torogao worktrees under `estate-records/`. Stage inventory (def/class list) is **identical** to batch-2 — same architecture, differing internals. The Rust tool must accept batch-1 specs; output equivalence for batch-1 girls is gated against their pins (§5). |
| `build_extended_rig.py` **v2** (the cured rig builder) | `~/.local/share/pax/wrenna-dance-20261203/v2/scripts/build_extended_rig.py` | `6ac5062144c7851e…` | 273 lines, pure Python (no `bpy` — parses GLB itself). The template-collision cure of record (`rig-template-collision-audit-20261203/CURE-RECORD.md`). v1 preserved beside it (`474a33af45b1…`) as the negative control. **Its behaviour is the baseline for the rig-derivation stage** (§6). |
| Companion gate/tool scripts (batch-2 `src/` set) | `fleet-rigs-batch2-20261201/src/` + Desperado rebuild `src/` | various | `expect.py`, `census_glb.py`, `measure_battery.py`, `controls2.py`, `springs2.py`, `digest.py`, `render_front.py`; batch-1 adds `gate_fleet.py`, `fleet_census.py`, `fleet_controls.py`, `fleet_springs.py`, `construct.py`, `dump_npz.py`. Censused in §2 as pipeline stages, not as builder internals. |
| Panel-completion tooling | `~/workspace/panel-completion-cure-20261201/scripts/` | — | `construct.py` (algebra), `apply_blender.py` (append), `gates.py`, `dump_npz.py`, `glb_append.py`. A pipeline stage after the build (§2, stage P). |

**Out of census scope, named:** the per-character `build_character.py`
copies under `estate-records/torogao-models-20261104/<girl>/` (two further
hash lineages, ~150 copies each) are the Nov-04 model-record lineage, not
the fleet factory. They are not inputs to this design and the Rust tool
owes them nothing.

**Invocation of record (the contract surface):** `build_character.py` is
not a CLI — Blender runs it: `blender -b -Y --factory-startup
--offline-mode -noaudio --python-exit-code 1 -P build_character.py --
<workdir> <spec.json>`, official Blender 5.3.0 at its explicit primo path.
Inputs: the spec JSON in the workdir (`z_scale`/`radial_scale` default
1.0). Outputs in the workdir: `<name>.blend`, `<name>.glb`,
`build_record.json`. The per-girl chain of record is `run_girl.sh <girl>
<BodyObjName>`: **build → expect → census → battery → controls → springs →
probe**, each step's exit code echoed; the springs probe is already a Rust
binary (`lux-springs-probe`, torogao-rig SoftbodySim harness).

**Spec format (as consumed — the input contract):** a single JSON object;
the heir spec (a batch-2-format spec) carries 34 top-level keys —
parametric section tables (`torso_sections` ×12, `pelvis_sections` ×7,
`head_sections` ×18 ring sections), part parameter blocks (`arm`, `leg`,
`hand`, `face`, `face2`, `bust`, `bust_parametric`), the `morphs` list
(36 entries), `palette` (27 named colours), `garment1`/`garment2` outfit
blocks, `physics` (incl. `spring_profile_ref`), `weld_rings`, scales
(`z_scale`, `radial_scale`, `height`), and provenance/epistemic blocks
(`provenance`, `epistemic_key`, `canon_gap_fills`, `record`). The Rust
parser validates against this consumed shape — including refusing a spec
whose canon pin (sha256 of the spec bytes) does not match the caller's
pin, before any build work (the B10 contract).

---

## 2. Partition census — every stage, classed

Classes: **(a)** host-side deterministic computation the Rust tool owns
outright · **(b)** Blender-resident execution, reached only through the
driver contract (§3) · **(c)** ambiguous — class decided by the named
measurement, taken in the tranche that owns the stage.

| # | Stage (source of record) | What it does | Class | Evidence / notes |
|---|---|---|---|---|
| 1 | Spec load + scale (`_scale_spec`, ZS/RS application) | Parse spec JSON; apply `z_scale`/`radial_scale` to a working copy | **(a)** | Pure JSON + arithmetic on the spec structure. Canon-pin verification joins here (B10: refusal before any subprocess). |
| 2 | Part geometry — lofts & tubes (`Part`, `loft`, `connect_rings`, `tube`, `frame_at`, `ring_angles`, `mirror_part`, `bridge`) | Parametric ring-section lofts and tube sweeps producing vertex/face arrays in plain Python lists; ring welds and bridge bands join parts with **no new verts at welds**; UVs assigned per part before any join and snapshot-hashed (`uv_hash`) | **(a)**, with a (c) rider | The construction operates on in-memory arrays; `bpy` is touched only later, at object creation (stage 9). Rider = float determinism, §2.1 item A. The UV snapshot-hash discipline is already a digest contract — the Rust stage emits the same digests. |
| 3 | Weight fields (`w_torso`, `w_leg`, `w_head`, per-loft `weight_fn` closures, `gauss`, `sstep`, `ang_norm`) | Analytic weight functions of position/zone producing per-vertex bone weights | **(a)** | Pure functions of vertex position and spec parameters. Behaviour re-derived from the functions' defining contracts + verified per-bone mass against oracle `expect.json` files (stage 11's evidence format already carries per-bone mass — the L-157 tell). |
| 4 | Part builders (`build_torso`, `build_pelvis_legs`, `build_arm`, `build_head`, `build_hand`, `_prepare_right_hand`, `build_hair`, `build_outfit`, `_post_scale`) | Compose stages 2–3 per body part: torso, pelvis+legs, arms, head (the largest block), hands (right hand = mirrored left), hair, two outfit variants | **(a)** as composition of 2–3 | No stage here calls `bpy` for construction; they return `Part` arrays + joint tables (hand joints are returned as data). |
| 5 | Morph computation (`compute_morphs`) | From the assembled body part + heart targets, compute the 36 authored `Fac_`/body morph delta sets | **(c)** → expected **(a)** | Operates on `Part` arrays, not `bpy` objects — but it consumes the *assembled* body, so its class is proven only by reproducing its deltas from dumped arrays. Deciding measurement: §2.1 item B. |
| 6 | Bone table (`bone_table`) | From left/right joint sets, produce the full armature joint table (names, heads, tails, parents) | **(a)** | Pure table construction. The 54-joint second-cast shape and Alma's 162-joint shape are both outputs of this stage's contract, not constants. |
| 7 | Materials (`make_materials`, `_srgb2lin`) | Build the material set from `palette` (27 named colours, sRGB→linear) | **(a)** table / **(b)** creation | The palette→parameter table is host computation; `bpy.data.materials` creation is resident (§3, one shim op). |
| 8 | Object/armature application (`make_object`) | Create Blender meshes from `Part` arrays; assign UVs, vertex groups from stage-3 weights, shape keys from stage-5 deltas; create the armature from stage 6; parent with armature modifier | **(b)** | The one genuinely resident construction stage. It *applies* host-computed data; it computes nothing the census could find. This is the shim's core op set (§3). |
| 9 | Save + export (`main` tail) | Save `.blend`; build the export copy (single-primitive merge per skinned mesh — the glTF bone-weight job constraint named in the source); export GLB (`export_apply=False`) | **(b)** | Blender's glTF exporter is the export contract of record (skill §3 step 7: never claim engine compatibility until exercised in the real tool — the exporter stays Blender's). |
| 10 | Posed strain (`posed_strain`) | Post-build measurement recorded in `build_record.json` (oracle values of record: heir hip_L 0.6259 · neck_weld 0.0432 · shoulder_L 0.0351 · wrist_weld_L 0.0832) | **(c)** | Today computed in-Blender from posed objects. Deciding measurement: §2.1 item C — recompute host-side from the exported GLB + bone table and compare against the recorded values across the oracle set. If it matches within the pre-registered tolerance it is (a) and the shim never poses anything for the build path; if not, it stays a shim measurement op. |
| 11 | Expect dump (`expect.py`) | Open the built `.blend` in Blender; dump joints, per-mesh morphs, zero-weight / over-4 verts, per-bone-group mass → `expect.json` | **(b)** | Reads Blender's own view of the blend — that is its evidentiary value (the blend census must agree with the GLB census; L-160: GLB alone never carries the verdict because the exporter hides unskinned verts behind a `neutral_bone`). Becomes a shim gate op (§3). |
| 12 | Export census (`census_glb.py`) | Parse the GLB directly (struct + JSON, no Blender); compare skins/joints/morphs/weights against `expect.json`; exit 0 / 2 | **(a)** | Already host-side pure Python — a direct Rust port *of the contract* (GLB layout + comparison rules), and the A10.2 gate of record. |
| 13 | Bend battery (`measure_battery.py`) | Pose the armature (5 poses: elbow, knee, hip, shoulder, spine, rotation-from-rest, ±2.0°) in Blender; measure vertex response + weight leak | **(b)** | It evaluates Blender's pose/depsgraph — resident by nature. Becomes a shim gate op driven by a pose table (data), returning measurements as JSON. |
| 14 | Verifier controls (`controls2.py`) | Plant 50 zeroed verts + a bone rename in a copy of the blend; require the census chain to detect both exactly | **(b)** planting / **(a)** verdict | Planting mutates a blend (resident); detection is stages 11–12. In the Rust tool this is a test harness, not a build stage: the shim plants, the host census convicts. |
| 15 | Springs derivation (`springs2.py` / batch-1 `fleet_springs.py`) | Derive the softbody payload **by key** from the defaults table (v1.1.0 of record) per the spec's `spring_profile_ref`; unbound bindings stay UNBOUND and named; equality with the table row asserted, never hand-copied | **(a)** | Pure JSON in/out (spec + defaults table → payload + derivation record, both hash-stamped). The probe half is already Rust (torogao-rig SoftbodySim via `lux-springs-probe`) — the Rust tool calls the same probe contract, incl. C1 parser-refusal and C2 drag-zero controls. |
| P | Panel completion (`construct.py` + `apply_blender.py`) | Dump the girl's own body deltas; construct the 21 base-only `Fac_` keys from her deltas by the panel algebra (sparse measured relations; coefficients of record in the cure record §2); append in the blend; verify (GLB identity + formula gates; panelbar 56/56) | algebra **(a)** / append **(b)** | A post-build pipeline stage, not part of `build_character.py` — included because the production route is not complete without it and its partition is the same shape: host algebra over dumped delta data (`.npz`), one resident append op. Construction-probe preconditions (MidUp uniform slide, std 0.000) are host checks on the dumped data. |
| R | Extended-rig derivation (`build_extended_rig.py` v2) | From a character GLB + the canonical162 template: derive the clip rig — accessory rests from the GLB's IBMs always, body rests canonical by design, collisions named with deltas (tolerance 5 mm / 2°), phantoms named and excluded, GLB-only joints added; rig JSON + full report out | **(a)** — entirely | No `bpy` anywhere: it parses the GLB and does matrix math host-side today. The Rust stage reproduces v2's *rules* (from the cure record, §6), not its code. Exit discipline 0 / 3 / 2-strict is part of the contract. |

### 2.1 The (c) items and their deciding measurements

- **A. Float determinism of stages 2–4 (the central ambiguity).** Python
  floats and Rust `f64` are both IEEE-754 doubles, but libm transcendentals
  (the loft math uses trig and gaussian falloffs) can differ in the last
  ulp, and Blender's exporter serialises what it is fed. *Measurement
  (Tranche 1):* for the heir spec + one batch-2 girl + one batch-1 girl,
  dump the Python builder's per-part vertex arrays and compare the Rust
  stage's arrays per-vertex: max delta and digest equality per part (the
  builder's own `uv_hash` precedent makes digest-per-part a native
  instrument). **Pre-registered reading:** digest-equal or max delta
  ≤ 1e-6 m ⇒ the GLB byte-identity oracle (§4) is in play; larger but
  ≤ 1e-4 m ⇒ geometry-equivalence oracles govern and byte-identity is
  recorded as NOT CLAIMED with the measured delta as the reason; anything
  larger is a stage defect, not a tolerance question.
- **B. `compute_morphs` (stage 5).** *Measurement (Tranche 1):* dump the
  assembled-body arrays + heart targets from a Python reference build;
  the Rust stage must reproduce all 36 morph delta sets per-vertex within
  the item-A tolerance class. If any morph's construction reads Blender
  object state the census missed, the dump exposes it (the delta won't
  reproduce) and the stage moves to (b) with the specific read named.
- **C. `posed_strain` (stage 10).** *Measurement (Tranche 2):*
  recompute from GLB + bone table for every oracle build that records
  strain values; agreement within 1e-3 of the recorded values on all
  four heir components and the batch equivalents ⇒ (a). Disagreement ⇒
  stays a shim op, and the disagreement magnitude is recorded as the
  reason.

---

## 3. Driver contract — how (b) executes

One fixed shim, data in, measurements out. **No generated code crosses
the boundary.**

- **The shim** is a single versioned Python file (`foundry_shim.py`),
  checked into the tool's repo, hash-pinned in every build record, and
  changed only by a versioned commit — never emitted, patched, or
  specialised by the Rust tool. It runs under the official Blender 5.3.0
  build at its explicit path (the IK rule: official build only), invoked
  exactly as today's builder is: `blender -b -Y --factory-startup
  --offline-mode -noaudio --python-exit-code 1 -P foundry_shim.py --
  <job.json>`.
- **Job file (Rust → shim):** one JSON document, `foundry-job/1`:
  - `plan`: the build plan — per part: vertex/face arrays (or a
    binary sidecar path + sha256 when arrays are large; the format
    names both encodings), UVs, material-zone map, per-vertex weight
    tables, morph delta sets, the bone table, the palette/material
    table. All numbers are data the host computed; the shim contains
    no spec logic, no weight function, no morph relation.
  - `ops`: an ordered op list from a closed vocabulary — `create_mesh`,
    `apply_weights`, `apply_morphs`, `create_armature`, `parent_skin`,
    `save_blend`, `export_glb`, `dump_expect`, `bend_battery`,
    `plant_controls`, `panel_append`. The shim refuses an op it does
    not know by name (fail-closed), and refuses a plan whose sha256
    does not match the job's declared pin.
- **Result file (shim → Rust):** `foundry-result/1` JSON — per-op
  status, output artefact paths + sha256s (blend, GLB), the
  `expect.json` payload (stage 11), battery measurements (stage 13),
  and a verbatim error channel. The host tool — never the shim —
  renders every verdict (A10.1/A10.2 PASS/FAIL, control TRIPPED or
  not) from the returned measurements.
- **Why data + fixed shim over a generated driver:** a generated
  script makes the artefact under test partly unwritten code, different
  on every run; a fixed shim is itself gateable once (its op semantics
  are the contract) and every build thereafter differs only in data,
  which is hashable. This is also the estate's standing shape — lanes
  already drive Blender through fixed scripts with data arguments; the
  contract formalises it.
- **Failure discipline:** shim failure = nonzero exit + result file
  naming the failed op; the host tool surfaces it as a build refusal,
  never a partial artefact. A run directory is created only after the
  canon pin verifies (B10 contract, unchanged).

---

## 4. Oracle set — equivalence without transliteration

The Rust implementation is proven against outputs and gates, never
against the Python text.

| Oracle | Artefact / values of record | What it proves |
|---|---|---|
| **O1 — B10 byte-identity** | Heir spec `6ff25c95…` → GLB `ce9a308970f9a766…` (3,085,828 B), `cmp`-identical across the Python tool build (B10-RECORD) | The end-to-end build for the spike spec. For the Rust tool this is the stretch oracle: claimed only if §2.1-A measures digest-equal geometry; otherwise replaced by O2+O3 with the delta recorded. |
| **O2 — A10.2 export census** | `expect.json` + census verdicts for every fleet build of record (batch-1: 4 girls + principals; batch-2: 5 girls; heir) | Blend census ≡ GLB census: joints, per-mesh morphs, 0 zero-weight, 0 over-4 — the gate as defined, run by the Rust census (stage 12) on Rust-built artefacts. |
| **O3 — A10.1 bend battery** | 5/5 poses + leak PASS per girl of record, ±2.0° | The built rig deforms as the gate defines, measured through the shim battery op. |
| **O4 — Per-stage intermediates** | Python-reference dumps taken once, hash-listed: per-part vertex digests, per-bone mass tables (from `expect.json`), morph delta sets, bone tables, springs payloads | Stage-level equivalence (Tranche 1–4 gates) — a failing stage is located, not inferred from a bad GLB. |
| **O5 — Planted controls** | 50 zeroed verts detected exactly; planted bone rename detected by name (both of record in RIGS-BATCH1 step 5 and B10) | The Rust gate chain trips on the same plants. A clean run without its control is UNVERIFIED, per the verifier clause. |
| **O6 — Cure-record control set (stage R)** | Wrenna: 50 collisions / 58 phantoms / exit 3, Hair_Front_L_3 Δ 376.61 mm; Alma: 108 collisions / exit 3; Prima: 0 / 0 / exit 0; strict mode: exit 2, no rig written; final rig hierarchy `f9e1bd25eae49f6f…`, twin-path byte-equality | The Rust rig-derivation reproduces v2's verdicts *and numbers* on the three characters that defined the cure — including reproducing the hand-repaired Hair_Front rests at 0.0 mm / 0.0°. |
| **O7 — Panel + springs records** | Panelbar 56/56 (principals); batch-2 springs payloads + derivation records (hash-stamped); probe C1/C2 controls TRIPPED | Stages P and 15 reproduce the production route's tail, not just the build. |
| **O8 — Wrong-pin refusal** | B10's control: pin `0000…` → refusal naming supplied vs actual, `blender_launched: false`, no run directory | The pin-first contract survives the rebuild intact. |

---

## 5. Crate shape, home, versioning

**Shape:** one library crate + one thin binary, following the estate's
dual-usability doctrine (surgical through code, usable by hand):

- `foundry-core` (library): spec parsing + pin verification, stages
  1–7/10(a)/12/15/P-algebra/R as pure functions over data, the job/
  result format types, all gate verdicts. No Blender, no subprocess —
  fully unit-testable, and consumable by any host (the B10 tool surface
  re-implemented against it keeps its exact contract).
- `foundry` (binary): the CLI a human drives — `foundry build
  <spec> --pin <sha256>`, `foundry census`, `foundry battery`,
  `foundry derive-rig`, `foundry springs` — orchestrating core + the
  shim, printing the build record in the shape lanes already read.
- The shim (`foundry_shim.py`) ships *in the repo* as a versioned
  artefact with its own hash, but is not code the crates generate.

**Home — recommendation: its own repo, consumed by vendoring, NOT a
torogao workspace crate.** Reasoning, against the alternatives:

- *Torogao crate (the B10 landing shape):* the Rust-pure objection is
  gone, and torogao-cli is where B10 proposed the tool surface land.
  But the production route is **lumen's** skill and lumen's factory
  programme as much as torogao's fleet programme, and the
  lumen/torogao independence ruling binds: shared mechanisms land as
  self-contained shared-core crates each app bundles — neither engine
  may become a runtime dependency of the other. A torogao-workspace
  crate makes lumen's factory depend on the torogao tree.
- *Lumen crate:* symmetric problem, and lumen already carries a
  different `lumen-factory` (PMX/glTF conversion) — a name collision
  and a conceptual muddying.
- *Standalone repo (recommended):* `foundry` as its own small repo
  (org is the Owner's naming call; the repo contains **mechanism
  only**). Bloch analysis: the builder consumes foundry specs but
  contains none — production specs, oracle GLBs, and girl artefacts
  stay in their seats and repos, referenced by hash; the repo's own
  tests use synthetic mini-specs and digest fixtures, never a girl's
  spec. Nothing NSFW crosses anywhere because nothing content-bearing
  is in the repo at all. Torogao and lumen each vendor the identical
  crate at adoption (the lane-gate transplant precedent: byte-identical
  bundled copies, oracle parity checked), and `factory_build_character`
  lands in torogao-cli as a thin caller of the vendored core — which
  is B10's proposal with the dependency direction fixed.

**Versioning (two-register scheme):** development register — SemVer
`0.MINOR.PATCH`, surface explicitly unstable while tranches land.
Crossing to the production register (SemVer ≥ 1.0 for a library) is an
Owner act on the standing criteria: gates green (the §4 oracle set,
in full) + public surface stable across two consecutive releases +
Owner ruling. The job/result formats carry their own version tags
(`foundry-job/1`) independent of the crate version, as estate formats
do.

---

## 6. Migration — seats, pins, and the cured baseline

- **The baseline is the cured behaviour, in both halves:** the
  parametric baseline is batch-2 `70d2e685…` (batch-1 specs still
  accepted; their girls' pins are batch-1 outputs and equivalence for
  them is proven against batch-1 oracles, not silently re-based); the
  rig-derivation baseline is `build_extended_rig.py` **v2**
  (`6ac50621…`) — IBM-derived accessory rests, collisions named,
  phantoms excluded, exit discipline **0 clean / 3 findings corrected
  and reported / 2 strict-refusal with no rig written**. The Rust tool
  adopts the same exit discipline at its own CLI, so lane scripts that
  branch on those codes keep working.
- **Pins:** a production pin today is effectively (spec sha256, output
  blend/GLB sha256). Migration adds one recorded field — builder
  identity (`python-70d2e685` vs `foundry-<version>+shim-<sha>`) — to
  the build record; existing pins are **not** rewritten (rule 13: the
  record that carried the verdict keeps it; the new field appears from
  the first Rust build forward).
- **Frozen artefacts are untouched:** frozen clips pin rig hierarchy
  hashes, not builders; the cured rig `f9e1bd25…` remains the rig of
  record and the Rust stage R must reproduce it byte-equal (O6), not
  supersede it.
- **Seats:** Python copies stay in place, read-only, as the oracle
  reference implementation until the Owner rules adoption (the pin-act
  precedent: adoption is a separate Owner act, executed as one
  re-pointing of the named call sites — `run_girl.sh` equivalents and
  the B10 tool's builder path). No seat is re-pointed by any tranche
  below; Tranche 6 *prepares* the re-pointing as a diff for the
  Owner's word.
- **Dual-run rule during migration:** any production build run under
  the Rust tool before adoption is dual-run against the Python builder
  and both records kept; a divergence in any §4 oracle is a stop, not
  a footnote.

---

## 7. Tranche plan for the build (each tranche gated; no tranche re-points a live seat)

| Tranche | Scope | Gate (all with positive controls in-session) |
|---|---|---|
| **T0 — Contract freeze** | Spec-schema validator from the consumed format; `foundry-job/1` + `foundry-result/1` schemas; shim op vocabulary frozen; oracle artefact set assembled + hash-listed (O1–O8) | Validator accepts all fleet specs of record (batch-1 + batch-2 + heir + principals' specs) and refuses a mutated spec by name; oracle manifest verifies by hash. |
| **T1 — Host geometry core** | Stages 1–6 in `foundry-core` (spec/scale, lofts/tubes/welds, weight fields, part builders, morphs, bone table) | §2.1 measurements A + B taken and recorded; per-part digests + morph deltas + bone tables match O4 dumps within the pre-registered tolerance class on heir + one batch-2 + one batch-1 spec. |
| **T2 — Shim + application** | `foundry_shim.py` (ops through `export_glb`), stages 7–9, `posed_strain` measurement C | Full heir build through the contract: O2 census PASS + O3 battery 5/5 run by the *existing* Python gate scripts against the Rust-built artefacts (the old instruments convict or clear the new builder); O1 claimed or formally not-claimed per §2.1-A. |
| **T3 — Rig derivation** | Stage R in Rust (GLB parse, IBM rest derivation, collision/phantom reporting, exit discipline) | O6 in full: Wrenna/Alma/Prima verdicts and numbers reproduced, strict mode exit 2 with no rig written, cured-rig byte-equality; v1-behaviour negative control (the Rust tool run in a forced-template mode is NOT built — instead the Python v1 copy remains the control artefact, and the Rust tool must *flag* a v1-produced rig with exactly the audit's 50-collision set). |
| **T4 — Route tail** | Stage 15 springs derivation + stage P panel algebra (host halves; panel append joins the shim op set) | O7: springs payloads byte-equal to `springs2.py` outputs for the batch-2 girls, UNBOUND bindings preserved and named, probe C1/C2 trip; panel construction reproduces the cure's construction table on a principal's dumped deltas, panelbar 56/56 after shim append. |
| **T5 — Gate suite + tool surface** | Stages 11–14 as tool subcommands (expect via shim, census host-side, battery via shim, controls harness); `factory_build_character` contract on top (pin-first refusal, in-call gates, residuals out) | A full `run_girl`-equivalent chain on two girls driven only by the Rust tool: O2/O3/O5 all pass/trip as designed; O8 wrong-pin refusal with `blender_launched: false` proven through the real MCP surface (B10's test shape). |
| **T6 — Migration pack** | Build-record builder-identity field; dual-run harness; the seat re-pointing prepared as a reviewed diff (run_girl equivalents, B10 builder path); adoption recommendation written | Dual-run on one new production-intent build: Python and Rust records side by side, every §4 oracle green on both or the divergence named as the adoption blocker. **Adoption itself is an Owner act after T6.** |

**Effort shape (honest):** T1 is the mass of the work — the part
builders, head above all, are the builder's 1,746 lines' worth of
construction knowledge re-derived stage by stage against dumps. T2's
risk is concentrated in §2.1-A. T3 is the smallest tranche and the
most completely oracle-covered. No tranche needs spend, a new
dependency beyond the estate's existing Rust stack, or a Blender
version change.

---

## 8. What this design does not decide

- The standalone repo's name and org (Owner naming call; §5 gives the
  shape and the Bloch reasoning).
- Whether O1 byte-identity is achievable — that is §2.1-A's
  measurement to make in T1, and the design pre-registers the fallback
  (O2+O3 equivalence with the delta named) so a not-claimed O1 is a
  measured outcome, not a failure narrative.
- Adoption timing (T6 prepares; the Owner rules).
- The `lumen-factory` PMX-conversion crate: a different tool with a
  different contract; nothing here touches it.

*Record of sources: lumen sprite-to-3D skill (production route);
B10-RECORD (tool contract + byte-identity oracle);
rig-template-collision CURE-RECORD (v2 rules, control set, exit
discipline); firsthand primo census 2026-12-04 (hash census of all
`build_character.py` / `build_extended_rig*.py` copies, stage
inventories of the canonical copies, `run_girl.sh` chain, heir spec
key census).*
