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

1. **Loft diagonal rule.** Torso/pelvis/~~head~~ band faces share
   the same quad set as the reference, but the reference flips the
   diagonal on a spec-independent (band, k) pattern.
   *Correction (2026-12-04, T1 remainder stage 1): the head-loft
   diagonal rule is CLOSED — flip quad k ⟺ tet(k) > 0 ∨ tet(k+1) > 0
   on the pure-ellipse verts (512/512 on heir/sadie/katya; prima's
   bands 1–3 excepted under open item 4). The pattern is therefore
   NOT spec-independent for the head. Torso/pelvis remain open as
   written; the head rule does not transfer to them (measured).*
 Five candidate
   rules were fitted and rejected with counts (min-diagonal,
   expansion, midpoint convexity 2-D/3-D, outward-normal,
   radial-difference); the best correlate (min signed volume about
   the ring centre) matches 227/264 quads. Faces digests therefore
   differ for the lofts; vertex geometry is unaffected.
2. **Band-0 zipper tie-breaks.** ~~At exact angle ties (i+1 ∈ {6, 12,
   18, 24}) the reference's advance order is not reproduced by the
   angle rule, the chord rule, arc-length, or f32-accumulation
   variants (best 52/56 faces). Confined to the head loft's first
   band; geometry identical.~~
   *Struck (2026-12-04, T1 remainder stage 1): CLOSED. The
   polar-angle zipper — phis = atan2(y − off, x) in [0, 2π),
   advance_j ⟺ nxt(phis_B, j) < nxt(phis_A, i), exact ties advance
   the first ring — matches the oracle face sequence exactly,
   56/56 on all four dumps including prima. The earlier candidates
   failed on the angle definition (signed atan2 / wrong centre),
   not on the tie-break.*
3. **face2 displacement fields (head).** ~~The loft is landed as
   the pure ellipse. The fields are pure-Y, gaussian-family, driven
   by the ~40 face2 parameters (nose/tip/bridge/nostril, lips, lids,
   cheeks, chin, jaw).~~ Measured residual of the unfielded loft:
   median 0, p90 0.5 mm, worst 12.1 mm at the nose-tip vert.
   *Struck and corrected (2026-12-04, T1 remainder stage 1): the
   fields ARE landed (see the remainder section). Probe-verified
   exhaustively, the batch-2 builder does not consume the spec's
   `face2` block at all — zeroing, doubling, shifting, or deleting
   it changes nothing. The measured drivers are the `face`
   landmarks (eye_z drives the carve, mouth_z the lip component;
   eye_x shapes only the carve's (x, y) profile) and the head
   geometry itself. `brow_z` is likewise not consumed by the loft,
   and there is no brow component. The field's five components and
   their constants are in the remainder section.*
4. **Reduced (prefill) head form.** Prima's prefill spec carries a
   13-section head with a different weight profile (Δw up to 0.205)
   and an offset cap; the landed loft covers the 18-section
   template form. Prefill torso/pelvis/arm measure in the first
   band like the template specs.

## NOT RUN

- **Measurement B** (assembled body per-vertex deltas + digests;
  morph deltas for all 36 Fac_ sets): ~~the head eye assemblies
  (sclera/iris/pupil/heart grids, lashes, brows, teeth, mouth
  interior, socket fillers), the hand builder (palm + finger tubes
  + joint computation), hair, outfit, the bridge/assembly stage,
  morph computation, and the bone table are **not yet derived or
  implemented**.~~ *Superseded (2026-12-04, T1 remainder): stages
  2–6 (eye assemblies, hand, bridges/assembly, morphs, bone table)
  are derived, implemented, and measured — see the remainder
  section. Hair and outfit remain census-only (stage 7).* Their
  structural censuses are in the T1 seat drivers (`an_survey.py`,
  `an_headfit.py`): e.g. head = loft 569 + per-eye assemblies of
  258 verts in fixed zone runs; hand = 534 verts (PALM 48 /
  FINGER 480 / SKIN 6) with a measured joint-chain dictionary per
  finger. These are the remaining T1 stages, in derivation order:
  face2 fields → eye assemblies → hand → bridges/assembly → morphs
  → bone table → hair/outfit.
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
both arms, and the unfielded head loft. *(2026-12-04: the loft is
now fielded and stages 2–6 are landed; see the remainder section.
The stage-7 builders and the named open derivations are what
remain ahead of / alongside T2.)* The remaining T1 stages
above should land before or alongside T2's application stage,
since expect-dump parity for the head and hands depends on them.
The `t1-build` CLI subcommand is the measurement harness used for
this record (spec → per-part JSON in dump format); it is tooling,
not a build route.

---

## T1 remainder (2026-12-04, branch `t1-remainder`)

Stages 1–6 landed as local commits on `t1-remainder`
(`cab4e87`, `7ce924a`, `ecd2757`, `e2b3f17`, `3298084`, `8bd804b`,
battery hygiene `09c6724`); nothing pushed. Measurement harness:
`tessitura t1-build` extended per stage, seat driver
`drivers/compare.py` comparing every stage against all four dumps
of record (heir-b2, sadie-b2, katya-b1, prima-prefill). Every stage
carries a planted control; each is recorded with its stage.

### Stage 1 — head-loft displacement field (was open item 3)

The field is pure-Y, pointwise, evaluated in template space, of
rank 5, and the batch-2 builder does not consume the spec's
`face2` block at all (zeroing, doubling, shifting, or deleting it
changes nothing — probe-verified exhaustively). The measured
components: chin `−0.0042 · ĝ(0.26) · g(z; 1.480, 0.006)` (centre
an internal constant, NOT mouth-following), lip
`−0.0038 · ĝ(0.30) · g(z; mouth_z, 0.006)`, nose1
`−0.0115 · ĝ(0.17) · g(z; 1.554, 0.0095)`, nose2
`−0.0035 · ĝ(0.13) · g(z; 1.568, 0.010)`, and the eye carve
`K_mix(x, y_rel) · g(z; eye_z, 0.014)`, masked to zero for
y_rel ≥ 0, where K_mix is an 11-gaussian mixture in raw (x, y)
carried as a named surrogate (closed-form hunt exhausted: every
analytic family tried fits worse). `brow_z` is not consumed by the
loft; there is no brow component. Dump loft maxima: heir 89.4 µm,
prima 93.3 µm (inside the pre-registered ≤100 µm band); sadie
175.6 µm (2 verts over), katya 286.4 µm (8 verts over) — the
over-band verts are front-centre carve-peak rings, a mixture
cancellation residual, not a per-girl parameter (fitted per-girl
scales 0.83–1.50 follow no (ZS, RS) or spec law). The cylinder
corpus band of ≤1e-6 m is NOT met, for the same surrogate reason.
Planted control: heir spec with mouth_z +0.010 → head_loft error
1.208e-3 m against the 1e-4 band — TRIPPED.

Diagonal rule for the head loft — CLOSED (template form): for
equal-ring bands, flip quad k ⟺ tet(k) > 0 ∨ tet(k+1) > 0, tet
evaluated on the pure-ellipse verts. 512/512 quads on heir, sadie,
katya; prima 313/352, the failures confined to her bands 1–3 (her
reduced-form exception, open item 4). Band-0 zipper — CLOSED: the
polar-angle zipper (advance_j ⟺ nxt(phis_B, j) < nxt(phis_A, i),
phis = atan2(y − off, x) about the section centre) matches the
oracle face sequence exactly, 56/56 on all four dumps including
prima. Lip face material — CLOSED: a loft face is "Lip" iff it
sits in the mouth-bracketing band and ≥2 of its 3 verts are
LIP-zone. Head_loft faces digest is EQ on all four dumps.

### Stage 2 — full head builder (eye assemblies, ears, teeth, mouth, freckles)

All constructions measured and landed: sclera sphere (8×12, quad
bands), flat disc fans for irisA/pupil/heart (absolute y-offsets
rel eyeball centre; the heart fan is collapsed to a point and its
outline lives in the anchors table), irisB (absolute radius
0.0016, mirrored x offset), ear polar grid (template-identical on
all four dumps), teeth box (absolute x/y, ZS-scaled z centre),
mouth-interior fan, freckle hexagon fans (sadie only; single-
instance derivation, recorded as such). Head counts match the
oracle on all dumps; zones and weights EQ everywhere; faces
digest EQ on heir/sadie/katya (prima `ne` only via her stage-1
bands 1–3); uv digest EQ everywhere; anchors 28/28, max delta
≤4.9e-7. HEIR IS EXACT IN EVERY RANGE (≤1.1e-7). One remainder:
lash/brow vert y is the template girl's — the per-girl y rule is
not closed (sadie 4.42e-2, katya 4.24e-2, prima 2.40e-2 max vert
error in the lashbrow ranges; (x, z) are template-exact). Falsified
y hypotheses are listed in the lane record: analytic loft surface,
barycentric sampling of the discrete loft, planar fit, template
identity. Katya (batch-1) appears to use a different lash frame
convention. This remainder propagates into stages 4–5 wherever
lash positions are inputs.

### Stage 3 — hand builder

Landed exact on all four dumps: hand part ≤9.6e-8, faces/zones/
weights/uv digests EQ, chains ≤4.6e-8, tail EQ. The hand spec is
consumed unscaled. Palm band diagonals are TABLED as measured
(`PALM_FLIP`): every per-quad geometric rule was falsified (the
loft tet-OR rule scores 27/36; two band-0 quads share an identical
tet sign pair with opposite choices, so no function of the pair
separates them). Finger frames are central differences of the ring
centres with the reference axis +X, or +Z when |d.x| > 0.5 (the
thumb on every dump); joint rings bulge as
r · (1 + (flare − 1) · max(0, sinθ)) on the bend's outer side.
Webbing stitches anatomical order [index, middle, ring, pinky],
not spec emission order. Planted control: index finger radius
+0.001 → hand error 1.176e-3 m — TRIPPED. Only the left hand is
an oracle call; the right hand is assembly's mirror (stage 4).

### Stage 4 — mirror, bridges, assembly (measurement B)

Assembly accounting closes exactly (3,244 verts, 4,622 faces on
heir). `mirror_part` (negate x, flip all faces, rename Left→Right
in weight bones) is bit-exact against the oracle's right-hand
block. Bridges are a two-pointer zipper walk; the neck bridge is
reproduced exactly by the polar-angle rule around the builder's
passed centre — which is the TEMPLATE head-base centre
[0, 0.002, 1.452], unscaled, on every dump (neither ring's
centroid reproduces it; the rule is sensitive at sub-degree
margins). The two wrist advance sequences are TABLED as measured
constants (`WRIST_L_SEQ`, `WRIST_R_SEQ`), identical on all four
dumps. THE GENERAL BRIDGE RULE IS NOT CLOSED: an extensive hunt
(angle zippers in every atan2 convention and frame, arc rules,
greedy distance/area/tet rules, correspondence walks, Delaunay
band sets, global-optimum walks, ~34-feature decision trees over
3,540 probe steps) found no rule that reproduces the synthetic
probe corpora (60 randomized + 80 asymmetric + 192 micro bridges,
all replay-verified against the oracle's emission model). The
walk/emission model itself is confirmed on 152/152 bridges; only
the advance predicate is open. Body face slices are EQ everywhere
except the standing open items (torso/pelvis diagonals, prima head
bands 1–3). Planted control: the stage-3 perturbed hand spec trips
the BODY gate at 1.176e-3 m — TRIPPED.

### Stage 5 — morphs (36 Fac_ sets)

Exact closed forms: the uniform morphs (Eye_MidUp/Down
(0, 0, ±0.0034) on the eyeball group; Ebr_Up (0, 0, 0.006),
Ebr_Down (0, −0.0008, −0.0052), Ebr_Relax (0, 0, 0.0018) — all
absolute constants, bit-identical on all four dumps), Ebr_Angry's
station ramp dz = −0.0075 + (0.0097/8)·j, Ebr_Sad's ramp (tabled),
and Pupil_Heart's heart ring (delta = anchor − rest, exact 0.0).
Algebraic relations hold exactly: HalfClose = Close/2,
MidDown = −MidUp, Close = Wink_L + Wink_R (disjoint supports),
every R morph is the position-mirror of its L morph. The remaining
fields (Wink, Open, Eye_Sad, Eye_Angry, LowlidUp, the Mth set,
Pupil_Heart's pupil ring) are position-derived in the reference
builder and are carried as measured tables keyed by (zone,
ordinal within zone) from the heir dump
(`crates/tessitura-core/src/morph_tables.rs`, generator in the
seat). Results: HEIR — all 36 morphs ≤4.5e-7. Katya — 32/36
≤1e-3; the wink family carries 4.12e-2 from her lash rest
positions (stage-2 remainder). Sadie — wink family 4.31e-2, Mth
set up to 1.35e-2 where her drifted zone windows move the
supports (open zone item). Prima — residuals from her reduced
form's zone counts (LID_U 8 vs 12 per side, LIP −2). Planted
control: a mutated table entry is caught by the morph gate at
9.0e-3 — TRIPPED.

### Stage 6 — bone table

54 rows, names and parents EQ, positions ≤5.9e-8 on all four
dumps. Sources: spine z template constants × ZS; clavicle
+0.144·RS from the scaled spec shoulder; hand tail = wrist +
(±0.014·RS, 0.004·RS, −0.088·ZS); finger bones along the
build_hand chains; leg joints from the scaled hip_x with constant
knee (0.096·RS, 0.475·ZS), ankle (0.1·RS, 0.004·RS, 0.095·ZS),
foot and toe tails; eye bones at the scaled eye centres with a
−0.0336·RS tail offset. Planted control: wrist z +0.01 → bone
error 1.0e-2 — TRIPPED.

### Stage 7 — hair and outfit: CENSUS ONLY (builders not landed)

The two remaining builders are multi-variant parametric systems;
their structural censuses are banked here and in the seat, and
their derivation is the named T1 follow-on.

Hair (no args; driven by spec `hair_style` + head geometry):
hime 730 verts / 712 faces (716 HAIR + 14 SKIN verts; 592 quads +
120 tris; bbox z 0.996–1.667), waves (prima) identical counts and
bbox to hime, bob 310/252, bob_messy 297/236 (z from 1.465). All
faces material "Hair".

Outfit (args = the spec's garment dicts; two calls per girl):
heir's DusterRust top (top 1.4, sleeves long, no skirt) = 315
verts / 480 faces (384 tris + 96 quads), decomposed exactly:
bodice = 8 torso-section rings of 24 at the sections with
z ≤ top, plus a bottom cap centre at last-ring z − 0.008 (360
tris with the cap fan); sleeves = 2 × (5 rings × 12 + cap centre
= 61 verts), quad bands (96 quads) + cap fans (24 tris). The
bodice ring is the body ring displaced outward by a ~0.016–0.018 m
ease: an expanded-ellipse fit is exact at the waist ring
(1.6e-7) and degrades upward (to 2.4e-2 at the bust ring), i.e.
the upper bodice follows the bust-field body surface, not the
plain ellipse — the offset law is the open derivation. Skirted
garments (sadie DressEmerald 433/840, katya DressDark 555/960,
prima Shirt+SkirtP 627/1056) add a skirt shell and collar
variants (turtle, scrub); the extra `bridge` calls in those dumps
stitch outfit sub-parts and are not covered by the stage-4
sequences.

### Standing open items after the remainder

- Zone-window rule (head): sadie's windows drift by two verts,
  prima's are ring-shifted; governs zone assignment, the Lip
  derivation, and morph supports. (Was part of the stage-2 notes;
  still open.)
- Lash/brow per-girl y rule (stage 2): template y carried;
  residuals named per girl. Propagates to stages 4–5.
- Carve closed form (stage 1): the 11-gaussian surrogate stands;
  cylinder band ≤1e-6 m not met.
- General bridge advance rule (stage 4): wrist sequences tabled;
  neck rule closed.
- Torso/pelvis diagonal rule: still open and separate (the head
  tet rule does not transfer — measured worse than always-std on
  torso/pelvis samples).
- Prima reduced form (open item 4): her head faces in bands 1–3
  and her head weight profile (Δw 0.205) remain un-derived; her
  counts, zones (modulo the zone item), uv, bones, and assembly
  otherwise reproduce.
- Hair and outfit builders (stage 7): census banked above.

### Gates (remainder battery, commit `09c6724`)

- `cargo test`: **23/23**.
- `cargo clippy --all-targets -- -D warnings`: **clean** (the
  stage-2/5 table lints and loop idioms were cured in `09c6724`).
- `cargo fmt --check`: **clean**.
- `tessitura oracle-verify`: 17/17 VERIFIED (unchanged surface).
- O1 GLB byte-identity: still not claimed and not tested.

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

## Landing amendment (2026-12-04, rule 13)

The branch-state statements in this record are superseded by
the A5 adoption landing (Owner ruling 2026-12-04 21:42 PT on
`~/workspace/buildabod-cleanroom-20261204/ADOPTION-PACK.md`):

- ~~"Stages 1–6 landed as local commits on `t1-remainder`"~~
  as a terminal state, and the title's "(partial landing)" —
  the t1-remainder stack landed on `main` in the pack's
  verified order (t1-remainder → A0 → A1 → A2 → A3 → A4,
  C12 merged at its A1 fork point). Main's tree at the
  landing commit `58611c8` is byte-identical to the verified
  A5 candidate (tree `28854b023045793047d8d085a3b81d83aa2d64bb`;
  `git diff` candidate↔main empty), followed on main by the
  landing fix `5de6d42` (G-D checker root derivation) and
  the A6 retirement commits.
- ~~"Appended uncommitted … its landing rides tessitura's
  own next commit"~~ and ~~"This amendment rides the same
  uncommitted state"~~ (the T7 transfer note above and its
  amendment) — both were committed with the t1-remainder
  stack and are landed on main by the same act.

The post-landing battery on main reproduced the candidate
numbers exactly (cargo test 89/89; oracle-verify factory
17/17 + BaB 2/2; A2 parity 44 + the same 7; A4 density
23/23; C12 G-D PASS from a separate clean checkout).
Landing record of the whole act: ABSORPTION-ASSESSMENT.md
§A6 in the BaB record tree. Stage 7 (hair/outfit census)
remains census-only; T2 remains uncommissioned.
