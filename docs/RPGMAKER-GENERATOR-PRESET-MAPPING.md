# RPG Maker Character-Generator Presets → Estate Character Vocabulary — Mapping

Harvest fan-out item ⑥ (HARVEST-AUDIT gap 6), game #14 *All Body, No
Talent EN*, 2026-12-05. Fences (programme Amendment #3, Bloch law):
this is a **data/grammar mapping only** — preset data values (part
ids, colour values) are data facts of the holding's configuration and
are carried as data; the game's art assets are never read, referenced,
or shipped.

## Source material (census, mechanical)

Seat (primo, read-only):
`~/.local/share/pax/originals-cleanroom-20261204/all-body-no-talent-en/breakdown/All Body No Talent EN/`

| File | Bytes | sha256 | Gender | Patterns set | Colours | Offsets |
|---|---|---|---|---|---|---|
| `GAKUENTYOU.json` | 1,072 | `36130288959beaf36ef5e637996c751a7872a35d2a5692deadf1f058eae8f620` | female | 11 of 19 | 24 (5 non-zero) | 18, all zero |
| `mob.json` | 1,066 | `a1e2423f470f23bf7c53b1fc004ed247b057560736e87e62c8989e43524cf07c` | male | 10 of 19 | 24 (1 non-zero) | 18, all zero |
| `mob_famale.json` | 1,070 | `bb4b5437ce7beb958483641f9f55a130ea954a29dfaf460ee987137fa1af0dff` | female | 10 of 19 | 24 (3 non-zero) | 18, all zero |

Structure (identical in all three): `identity`
(`CharacterGeneratorSettings`), `version` (`2.0.0`), `gender`,
`patterns` (19 part categories, each `""` = unset or a `pNN` part
id), `colors` (24 entries: `#RRGGBB` hex → integer palette value),
`offsets` (18 part categories — the pattern categories minus `body` —
each `{x, y}` integers; **every offset in all three files is zero**,
so the offset layer carries no information in this holding beyond its
shape).

## Estate vocabularies of record (orientation, first lane)

- **Y-1 panel vocabulary** (`panel-vocabulary.json`): 10 functional
  groups, 56 base `Fac_` keys.
- **Y-1 partition vocabulary** (`partition-vocabulary.json`): 9
  partition classes + builder zone families.
- **Foundry spec format** (Sadie spec of record): 24 palette keys,
  `garment1`/`garment2` blocks (bodice/top/sleeves/skirt/jewellery),
  `hair_style`, `face` (8 keys) / `face2` (41 keys), 36 authored
  morphs.
- **Build-A-Bod `bab-spec/1`**: exactly 51 SIG parameters
  (9 FBM + 36 PBM + 6 SCL).

The converter's vocabulary manifest
(`tools/rpgmaker_generator_vocab.json`) is generated mechanically
from these four sources, and every estate target the converter names
is checked against it at run time.

## Category mapping (19 generator part categories)

Tier meanings — **clean**: a dedicated named estate counterpart
exists (named slot, channel family, or parameter family).
**Partial**: a counterpart exists but coarser — merged into a broader
estate block, split across families, or carried in a narrower form.
**None**: no counterpart in any of the four vocabularies (named, so
the gap is data, not silence).

| Generator category | Tier | Estate targets | Note |
|---|---|---|---|
| body | partial | BaB SIG-51 space; partition `neck-skin`; palette `Skin` | Estate body is parametric, not a discrete body-pattern slot |
| face | partial | foundry `face` + `face2`; partition `face-base` | Geometry parameters, no face-pattern slot |
| fronthair | clean | foundry `hair_style`; partition `hair-and-shell`; palette `Hair`, `HairShine` | |
| rearhair | partial | foundry `hair_style`; partition `hair-and-shell` | Front/rear split merged into one hair style/mesh |
| beard | **none** | — | No beard slot/channel/parameter anywhere |
| ears | **none** | — | No ear part slot or parameter family; undifferentiated head geometry only |
| eyes | clean | panel `eye-lid`/`gaze`/`pupil`; partition `eye-assembly`; palette `Iris`, `Pupil`, `Sclera` | |
| eyebrows | clean | panel `brow`; partition `brow-lash`; palette `Brow` | |
| nose | clean | foundry `face2` nose family (`nose_depth`, `nose_side_carve`, `nose_sig`, `nose_z`, `nostril_depth`, `tip_depth`, `tip_sig`, `tip_under`, `tip_z`) | |
| mouth | clean | panel `mouth-viseme`/`mouth-shape`/`mouth-corner-kit`/`mouth-shift`; partitions `mouth-interior-teeth`, `mouth-line` | |
| facialmark | partial | foundry `freckles`; palette `Freckle` | Only the freckle mark is carried; no generic mark slot |
| beastears | **none** | — | No beast-ear part anywhere |
| tail | **none** | — | No tail part anywhere |
| wing | **none** | — | No wing part anywhere |
| clothing | clean | foundry `garment1`/`garment2`; partition `garment-accessory` | |
| cloak | partial | foundry `garment1`/`garment2`; partition `garment-accessory` | No cloak-specific slot; merges into garment blocks |
| acca | partial | partition `garment-accessory`; `garment*.jewellery` | Only named accessory subslot estate-side is jewellery |
| accb | partial | partition `garment-accessory`; `garment*.jewellery` | No second accessory slot |
| glasses | partial | partition `garment-accessory` | Subject vocabulary names a lenses partition, but estate carriage is NOT CARRIED (partition gap G-PART-6); no foundry glasses slot |

Colours and offsets map as classes, not per entry: **colours —
partial** (the swatch table's hex + integer value + RGB triple carry
into the foundry palette's value space, but the source names no
palette slot, so no palette key is assigned); **offsets — none**
(per-part 2D sprite offsets have no estate counterpart; the panel
`mouth-shift` group is a mouth morph function, not a part-offset
table; all values here are zero in any case). **Gender — partial**
(carried as data; the foundry spec has no gender field and the BaB
SIG space is female-bodied).

## Coverage (converter-counted, never hand-tallied)

All three files combined — 183 entries (57 pattern + 72 colour +
54 offset):

| Class | Clean | Partial | None | Total |
|---|---|---|---|---|
| Pattern entries (19 × 3) | 18 | 24 | 15 | 57 |
| — of which **set** (non-empty part id) | 18 | 9 | 4 | 31 |
| — of which unset (`""`) | 0 | 15 | 11 | 26 |
| Colour entries (24 × 3) | 0 | 72 | 0 | 72 |
| Offset entries (18 × 3) | 0 | 0 | 54 | 54 |
| **All entries** | **18** | **96** | **69** | **183** |

Per file (pattern entries): each file is 6 clean / 8 partial /
5 none by category; set entries are GAKUENTYOU 6/3/2 of 11,
mob 6/3/1 of 10, mob_famale 6/3/1 of 10.

Reading of the result: every *set* entry in a clean category maps
onto a dedicated estate family (18/18). The set entries with no
estate counterpart are exactly four: `ears = p01` in all three files
and `beastears = p03` in GAKUENTYOU — the crowd generator's ear/beast-ear
parts are the holding's only configured parts the estate character
pipeline cannot express at all. The large "none" share of the total
is structural, not configured: 54 zero offset entries plus 11 unset
pattern entries in none-tier categories.

## Converter

`tools/rpgmaker_generator_preset.py` (stdlib-only Python, tessitura
tree) + `tools/rpgmaker_generator_vocab.json` (vocabulary manifest) +
`tools/test_rpgmaker_generator_preset.py` (9 tests). It emits
`rpgmaker-generator-preset/estate-1` JSON: per-category part entries
with pattern id, tier, and validated estate targets; colour entries
as hex/RGB/source-value data; offset entries as data; and the
coverage block above, counted by the converter itself. Output is
deterministic (twin runs byte-identical). Malformed settings files
are **refused by name** (file + reason, exit 2, no output written):
truncated JSON, wrong identity/version, bad pattern values, unknown
categories, and non-hex colour keys all refuse — proven by the test
suite's adversarial half and a corruption control run on the gate
seat.

Converted presets of record (this lane's gate run, from the primo
seat files): `tools/rpgmaker_generator_presets/` —
`GAKUENTYOU.estate.json`, `mob.estate.json`, `mob_famale.estate.json`.
