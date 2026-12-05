//! The measure layer: measurements as first-class data over a
//! built body (platform plan items M-1 + B-1). Two external
//! witnesses converge on the same mechanism — MakeHuman's
//! measure sliders (a proportion parameter defined by the
//! measurement it controls) and MB-Lab's measure files (girth
//! loops and length pairs as data beside the morphs). The
//! estate's landmark instrument defines its measures in code;
//! here the definitions are **data rows** — named, serialised
//! into the `proportion-definition/1` artefact, and parsed back
//! by this engine unchanged — so a measure is inspectable,
//! diffable, and portable between bodies without a code change.
//! (Knowledge only crosses: MB-Lab's loops are keyed to its own
//! topology and none of its data is used here.)
//!
//! The instrument consumes the A1 `BABDUMP1` dump format and
//! nothing from the parameter layer: it measures geometry, so
//! it works on any dump in that format, from any builder.
//!
//! Measurement semantics (stated, deterministic): bands sit
//! in the measured body's OWN frame (zmin and height taken
//! from the dump's vertices; the band fractions are
//! `gates/landmarks.py`'s) — the frame the BaB census of
//! record is expressed in, verified by reproduction against
//! `census_builder.json` (own-frame agreement 4.8e-08; the
//! Python gates' fixed REF_FRAME mode diverges on the
//! builder body by exactly the arm contamination it was
//! designed to cancel in delta comparisons, and is not the
//! census frame). Distance measures reuse the landmark
//! selection (band half-width 0.012·H; per-side split at
//! x·sgn > 0.005·H, L = +x as in the Python instrument). Girth is the perimeter of
//! the band's outline: verts in the band (half-width 0.006·H;
//! arm stations are ±0.02 m x-slices projected to the yz
//! plane), the outline radius in each of 360 angular bins
//! about the selection centroid taken as the maximum vert
//! radius in the bin, the girth the perimeter of the resulting
//! 360-gon. A measure whose selection is too sparse (< 4 verts
//! for a distance, < 12 occupied bins for a girth) is refused
//! by name — fail-closed, never defaulted.

use serde_json::{json, Value};

const DUMP_MAGIC: &[u8; 8] = b"BABDUMP1";
/// Band half-width for distance measures (fraction of H) — the
/// landmark instrument's own selection.
const DIST_HALF_FRAC: f64 = 0.012;
/// Band half-width for girth measures (fraction of H).
const GIRTH_HALF_FRAC: f64 = 0.006;
/// Angular bins of the girth outline.
const GIRTH_BINS: usize = 360;
/// Minimum occupied outline bins for a girth to be a measure.
const GIRTH_MIN_BINS: usize = 12;
/// Arm station slice half-width (metres).
const ARM_SLICE_HALF_M: f64 = 0.02;

/// A refusal, named. The instrument fails closed: a dump it
/// cannot parse and a measure it cannot take are errors, not
/// zeroes.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureError(pub String);

impl std::fmt::Display for MeasureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for MeasureError {}

/// Body side. L is +x, as in the landmark instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    L,
    R,
}

impl Side {
    pub fn as_str(&self) -> &'static str {
        match self {
            Side::L => "L",
            Side::R => "R",
        }
    }
    pub fn sign(&self) -> f64 {
        match self {
            Side::L => 1.0,
            Side::R => -1.0,
        }
    }
    fn from_str(s: &str) -> Option<Side> {
        match s {
            "L" => Some(Side::L),
            "R" => Some(Side::R),
            _ => None,
        }
    }
}

/// A horizontal band of the body's own frame (fractions are
/// the landmark instrument's `BAND_FR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Ankle,
    Calf,
    Knee,
    Midthigh,
    Hip,
    Waist,
    Underbust,
    Bust,
    Shoulder,
    Neck,
}

impl Band {
    pub fn name(&self) -> &'static str {
        match self {
            Band::Ankle => "ankle",
            Band::Calf => "calf",
            Band::Knee => "knee",
            Band::Midthigh => "midthigh",
            Band::Hip => "hip",
            Band::Waist => "waist",
            Band::Underbust => "underbust",
            Band::Bust => "bust",
            Band::Shoulder => "shoulder",
            Band::Neck => "neck",
        }
    }
    pub fn frac(&self) -> f64 {
        match self {
            Band::Ankle => 0.04,
            Band::Calf => 0.17,
            Band::Knee => 0.285,
            Band::Midthigh => 0.38,
            Band::Hip => 0.52,
            Band::Waist => 0.615,
            Band::Underbust => 0.665,
            Band::Bust => 0.715,
            Band::Shoulder => 0.815,
            Band::Neck => 0.865,
        }
    }
    fn from_name(s: &str) -> Option<Band> {
        Some(match s {
            "ankle" => Band::Ankle,
            "calf" => Band::Calf,
            "knee" => Band::Knee,
            "midthigh" => Band::Midthigh,
            "hip" => Band::Hip,
            "waist" => Band::Waist,
            "underbust" => Band::Underbust,
            "bust" => Band::Bust,
            "shoulder" => Band::Shoulder,
            "neck" => Band::Neck,
            _ => return None,
        })
    }
    const ALL: &[Band] = &[
        Band::Ankle,
        Band::Calf,
        Band::Knee,
        Band::Midthigh,
        Band::Hip,
        Band::Waist,
        Band::Underbust,
        Band::Bust,
        Band::Shoulder,
        Band::Neck,
    ];
    /// Bands the landmark instrument also reads per side.
    const SIDE_BANDS: &[Band] = &[Band::Calf, Band::Knee, Band::Midthigh];
    /// Bands whose girth is taken per leg.
    const LEG_GIRTH_BANDS: &[Band] = &[Band::Ankle, Band::Calf, Band::Knee, Band::Midthigh];
}

/// An arm station: an x position along the arm tube.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmStation {
    Upperarm,
    Forearm,
    Wrist,
}

impl ArmStation {
    pub fn name(&self) -> &'static str {
        match self {
            ArmStation::Upperarm => "upperarm",
            ArmStation::Forearm => "forearm",
            ArmStation::Wrist => "wrist",
        }
    }
    /// The station's x coordinate (metres, unsigned; the side
    /// supplies the sign).
    pub fn x(&self) -> f64 {
        match self {
            ArmStation::Upperarm => 0.24,
            ArmStation::Forearm => 0.55,
            ArmStation::Wrist => 0.75,
        }
    }
    fn from_name(s: &str) -> Option<ArmStation> {
        match s {
            "upperarm" => Some(ArmStation::Upperarm),
            "forearm" => Some(ArmStation::Forearm),
            "wrist" => Some(ArmStation::Wrist),
            _ => None,
        }
    }
}

/// What a measure measures — the data row's shape. Every
/// variant is a complete, portable definition: band, side,
/// station, nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureShape {
    Height,
    BboxWidth,
    BboxDepth,
    BandWidth { band: Band },
    BandDepth { band: Band },
    SideBandWidth { band: Band, side: Side },
    SideBandDepth { band: Band, side: Side },
    BandGirth { band: Band },
    SideBandGirth { band: Band, side: Side },
    ArmGirth { station: ArmStation, side: Side },
}

impl MeasureShape {
    pub fn is_girth(&self) -> bool {
        matches!(
            self,
            MeasureShape::BandGirth { .. }
                | MeasureShape::SideBandGirth { .. }
                | MeasureShape::ArmGirth { .. }
        )
    }

    fn to_json(self) -> Value {
        match self {
            MeasureShape::Height => json!({"shape": "height"}),
            MeasureShape::BboxWidth => json!({"shape": "bbox_width"}),
            MeasureShape::BboxDepth => json!({"shape": "bbox_depth"}),
            MeasureShape::BandWidth { band } => {
                json!({"shape": "band_width", "band": band.name()})
            }
            MeasureShape::BandDepth { band } => {
                json!({"shape": "band_depth", "band": band.name()})
            }
            MeasureShape::SideBandWidth { band, side } => {
                json!({"shape": "side_band_width", "band": band.name(), "side": side.as_str()})
            }
            MeasureShape::SideBandDepth { band, side } => {
                json!({"shape": "side_band_depth", "band": band.name(), "side": side.as_str()})
            }
            MeasureShape::BandGirth { band } => {
                json!({"shape": "band_girth", "band": band.name()})
            }
            MeasureShape::SideBandGirth { band, side } => {
                json!({"shape": "side_band_girth", "band": band.name(), "side": side.as_str()})
            }
            MeasureShape::ArmGirth { station, side } => {
                json!({"shape": "arm_girth", "station": station.name(), "side": side.as_str()})
            }
        }
    }

    fn from_json(v: &Value) -> Result<MeasureShape, MeasureError> {
        let bad = |what: &str| MeasureError(format!("measure definition: bad {what} in {v}"));
        let shape = v
            .get("shape")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("shape"))?;
        let band = |v: &Value| -> Result<Band, MeasureError> {
            v.get("band")
                .and_then(Value::as_str)
                .and_then(Band::from_name)
                .ok_or_else(|| bad("band"))
        };
        let side = |v: &Value| -> Result<Side, MeasureError> {
            v.get("side")
                .and_then(Value::as_str)
                .and_then(Side::from_str)
                .ok_or_else(|| bad("side"))
        };
        Ok(match shape {
            "height" => MeasureShape::Height,
            "bbox_width" => MeasureShape::BboxWidth,
            "bbox_depth" => MeasureShape::BboxDepth,
            "band_width" => MeasureShape::BandWidth { band: band(v)? },
            "band_depth" => MeasureShape::BandDepth { band: band(v)? },
            "side_band_width" => MeasureShape::SideBandWidth {
                band: band(v)?,
                side: side(v)?,
            },
            "side_band_depth" => MeasureShape::SideBandDepth {
                band: band(v)?,
                side: side(v)?,
            },
            "band_girth" => MeasureShape::BandGirth { band: band(v)? },
            "side_band_girth" => MeasureShape::SideBandGirth {
                band: band(v)?,
                side: side(v)?,
            },
            "arm_girth" => MeasureShape::ArmGirth {
                station: v
                    .get("station")
                    .and_then(Value::as_str)
                    .and_then(ArmStation::from_name)
                    .ok_or_else(|| bad("station"))?,
                side: side(v)?,
            },
            _ => return Err(bad("shape")),
        })
    }
}

/// One named measurement: an id and its definition. The id is
/// the vocabulary the constraint form cites.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureDef {
    pub id: String,
    pub shape: MeasureShape,
}

impl MeasureDef {
    pub fn kind(&self) -> &'static str {
        if self.shape.is_girth() {
            "girth"
        } else {
            "distance"
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.kind(),
            "definition": self.shape.to_json(),
        })
    }

    pub fn from_json(v: &Value) -> Result<MeasureDef, MeasureError> {
        let id = v
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| MeasureError(format!("measure definition: missing id in {v}")))?;
        let def = v
            .get("definition")
            .ok_or_else(|| MeasureError(format!("measure {id:?}: missing definition")))?;
        Ok(MeasureDef {
            id: id.to_string(),
            shape: MeasureShape::from_json(def)?,
        })
    }
}

/// The measure definitions of record: 54 named measures —
/// 35 distances (the landmark scalars as absolute measures)
/// and 19 girths (5 torso loops, 8 leg loops, 6 arm loops).
pub fn measure_defs_of_record() -> Vec<MeasureDef> {
    let mut defs: Vec<MeasureDef> = Vec::new();
    let mut push = |id: String, shape: MeasureShape| defs.push(MeasureDef { id, shape });
    push("height".into(), MeasureShape::Height);
    push("bbox_width".into(), MeasureShape::BboxWidth);
    push("bbox_depth".into(), MeasureShape::BboxDepth);
    for band in Band::ALL {
        push(
            format!("{}_width", band.name()),
            MeasureShape::BandWidth { band: *band },
        );
        push(
            format!("{}_depth", band.name()),
            MeasureShape::BandDepth { band: *band },
        );
    }
    for band in Band::SIDE_BANDS {
        for side in [Side::L, Side::R] {
            push(
                format!("{}_{}_width", band.name(), side.as_str()),
                MeasureShape::SideBandWidth { band: *band, side },
            );
            push(
                format!("{}_{}_depth", band.name(), side.as_str()),
                MeasureShape::SideBandDepth { band: *band, side },
            );
        }
    }
    for band in [
        Band::Neck,
        Band::Bust,
        Band::Underbust,
        Band::Waist,
        Band::Hip,
    ] {
        push(
            format!("girth_{}", band.name()),
            MeasureShape::BandGirth { band },
        );
    }
    for band in Band::LEG_GIRTH_BANDS {
        let label = if *band == Band::Midthigh {
            "thigh"
        } else {
            band.name()
        };
        for side in [Side::L, Side::R] {
            push(
                format!("girth_{label}_{}", side.as_str()),
                MeasureShape::SideBandGirth { band: *band, side },
            );
        }
    }
    for station in [ArmStation::Upperarm, ArmStation::Forearm, ArmStation::Wrist] {
        for side in [Side::L, Side::R] {
            push(
                format!("girth_{}_{}", station.name(), side.as_str()),
                MeasureShape::ArmGirth { station, side },
            );
        }
    }
    defs
}

/// A parsed `BABDUMP1` dump: the vertex positions are all the
/// measure layer reads.
#[derive(Debug, Clone)]
pub struct Dump {
    pub verts: Vec<[f64; 3]>,
}

/// Read a `BABDUMP1` dump (the A1 format: magic, counts, basis
/// / faces / widx / wval / uv / the full weight wall, all
/// little-endian). The byte length must match the counts
/// exactly — a truncated or padded dump is refused.
pub fn read_dump(bytes: &[u8]) -> Result<Dump, MeasureError> {
    let bad = |what: &str| MeasureError(format!("dump: {what}"));
    if bytes.len() < 20 || &bytes[..8] != DUMP_MAGIC {
        return Err(bad("bad magic (not a BABDUMP1 dump)"));
    }
    let u32_at =
        |off: usize| -> u32 { u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) };
    let (n, f, b) = (u32_at(8) as usize, u32_at(12) as usize, u32_at(16) as usize);
    let expected = 20 + n * 24 + f * 16 + n * 6 + n * 12 + n * 16 + n * b * 8;
    if bytes.len() != expected {
        return Err(bad(&format!(
            "length {} does not match counts (n={n}, f={f}, b={b} expect {expected})",
            bytes.len()
        )));
    }
    let mut verts = Vec::with_capacity(n);
    for i in 0..n {
        let off = 20 + i * 24;
        let mut v = [0.0f64; 3];
        for (k, c) in v.iter_mut().enumerate() {
            *c = f64::from_le_bytes(bytes[off + k * 8..off + k * 8 + 8].try_into().unwrap());
        }
        verts.push(v);
    }
    Ok(Dump { verts })
}

/// A measurement sheet: every definition's value in mm, and
/// every refusal by name. Both halves are always reported —
/// a sheet that silently dropped a measure would be a worse
/// instrument than one that refuses it.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub values: Vec<(String, f64)>,
    pub unavailable: Vec<(String, String)>,
}

impl Sheet {
    pub fn get(&self, id: &str) -> Option<f64> {
        self.values.iter().find(|(n, _)| n == id).map(|(_, v)| *v)
    }

    pub fn to_json(&self) -> Value {
        let values: serde_json::Map<String, Value> = self
            .values
            .iter()
            .map(|(id, v)| (id.clone(), json!(v)))
            .collect();
        let unavailable: serde_json::Map<String, Value> = self
            .unavailable
            .iter()
            .map(|(id, why)| (id.clone(), json!(why)))
            .collect();
        json!({"units": "mm", "measures": values, "unavailable": unavailable})
    }
}

fn band_selection(dump: &Dump, band: Band, half_frac: f64, zmin: f64, h: f64) -> Vec<[f64; 3]> {
    let zc = zmin + band.frac() * h;
    let half = half_frac * h;
    dump.verts
        .iter()
        .filter(|v| (v[2] - zc).abs() <= half)
        .copied()
        .collect()
}

fn side_filter(points: &[[f64; 3]], side: Side, h: f64) -> Vec<[f64; 3]> {
    let sgn = side.sign();
    points
        .iter()
        .filter(|v| v[0] * sgn > 0.005 * h)
        .copied()
        .collect()
}

fn extent(points: &[[f64; 3]], axis: usize) -> Option<f64> {
    if points.len() < 4 {
        return None;
    }
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        lo = lo.min(p[axis]);
        hi = hi.max(p[axis]);
    }
    Some((hi - lo) * 1000.0)
}

/// The girth outline: the perimeter (mm) of the K-gon whose
/// vertices sit at bin-centre angles about the centroid, at
/// the maximum vert radius seen in each bin.
fn outline_girth(points: &[[f64; 2]]) -> Result<f64, String> {
    if points.len() < GIRTH_MIN_BINS {
        return Err(format!("only {} verts in selection", points.len()));
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    for p in points {
        cx += p[0];
        cy += p[1];
    }
    cx /= points.len() as f64;
    cy /= points.len() as f64;
    let mut radii: [Option<f64>; GIRTH_BINS] = [None; GIRTH_BINS];
    for p in points {
        let (dx, dy) = (p[0] - cx, p[1] - cy);
        let r = dx.hypot(dy);
        let ang = dy.atan2(dx);
        let bin = (((ang + std::f64::consts::PI) / (2.0 * std::f64::consts::PI))
            * GIRTH_BINS as f64) as usize
            % GIRTH_BINS;
        radii[bin] = Some(radii[bin].map_or(r, |old: f64| old.max(r)));
    }
    let occupied: Vec<usize> = (0..GIRTH_BINS).filter(|&i| radii[i].is_some()).collect();
    if occupied.len() < GIRTH_MIN_BINS {
        return Err(format!(
            "only {} occupied outline bins (need {GIRTH_MIN_BINS})",
            occupied.len()
        ));
    }
    let outline = |bin: usize| -> [f64; 2] {
        let theta = (bin as f64 + 0.5) / GIRTH_BINS as f64 * 2.0 * std::f64::consts::PI
            - std::f64::consts::PI;
        let r = radii[bin].unwrap();
        [cx + r * theta.cos(), cy + r * theta.sin()]
    };
    let mut perimeter = 0.0;
    for w in 0..occupied.len() {
        let a = outline(occupied[w]);
        let b = outline(occupied[(w + 1) % occupied.len()]);
        perimeter += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    Ok(perimeter * 1000.0)
}

fn measure_one(dump: &Dump, def: &MeasureDef) -> Result<f64, String> {
    let refuse = |what: &str| format!("{}: {what}", def.id);
    // The body's own frame, as the landmark instrument's
    // default mode computes it.
    let (mut zmin, mut zmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in &dump.verts {
        zmin = zmin.min(v[2]);
        zmax = zmax.max(v[2]);
    }
    let h = zmax - zmin;
    match def.shape {
        MeasureShape::Height => extent(&dump.verts, 2).ok_or_else(|| refuse("too few verts")),
        MeasureShape::BboxWidth => extent(&dump.verts, 0).ok_or_else(|| refuse("too few verts")),
        MeasureShape::BboxDepth => extent(&dump.verts, 1).ok_or_else(|| refuse("too few verts")),
        MeasureShape::BandWidth { band } => {
            extent(&band_selection(dump, band, DIST_HALF_FRAC, zmin, h), 0)
                .ok_or_else(|| refuse("band selection too sparse"))
        }
        MeasureShape::BandDepth { band } => {
            extent(&band_selection(dump, band, DIST_HALF_FRAC, zmin, h), 1)
                .ok_or_else(|| refuse("band selection too sparse"))
        }
        MeasureShape::SideBandWidth { band, side } => {
            let sel = side_filter(
                &band_selection(dump, band, DIST_HALF_FRAC, zmin, h),
                side,
                h,
            );
            extent(&sel, 0).ok_or_else(|| refuse("side band selection too sparse"))
        }
        MeasureShape::SideBandDepth { band, side } => {
            let sel = side_filter(
                &band_selection(dump, band, DIST_HALF_FRAC, zmin, h),
                side,
                h,
            );
            extent(&sel, 1).ok_or_else(|| refuse("side band selection too sparse"))
        }
        MeasureShape::BandGirth { band } => {
            let sel = band_selection(dump, band, GIRTH_HALF_FRAC, zmin, h);
            let pts: Vec<[f64; 2]> = sel.iter().map(|v| [v[0], v[1]]).collect();
            outline_girth(&pts).map_err(|e| refuse(&e))
        }
        MeasureShape::SideBandGirth { band, side } => {
            let sel = side_filter(
                &band_selection(dump, band, GIRTH_HALF_FRAC, zmin, h),
                side,
                h,
            );
            let pts: Vec<[f64; 2]> = sel.iter().map(|v| [v[0], v[1]]).collect();
            outline_girth(&pts).map_err(|e| refuse(&e))
        }
        MeasureShape::ArmGirth { station, side } => {
            let sgn = side.sign();
            let xc = station.x() * sgn;
            let pts: Vec<[f64; 2]> = dump
                .verts
                .iter()
                .filter(|v| v[0] * sgn > 0.0 && (v[0] - xc).abs() <= ARM_SLICE_HALF_M)
                .map(|v| [v[1], v[2]])
                .collect();
            outline_girth(&pts).map_err(|e| refuse(&e))
        }
    }
}

/// Measure a dump against a definition set.
pub fn measure(dump: &Dump, defs: &[MeasureDef]) -> Sheet {
    let mut sheet = Sheet::default();
    for def in defs {
        match measure_one(dump, def) {
            Ok(v) => sheet.values.push((def.id.clone(), v)),
            Err(why) => sheet.unavailable.push((def.id.clone(), why)),
        }
    }
    sheet
}

/// One measurement constraint's verdict against a sheet.
#[derive(Debug, Clone)]
pub struct ConstraintVerdict {
    pub measure: String,
    pub target_mm: f64,
    pub tolerance_mm: f64,
    pub measured_mm: Option<f64>,
    pub pass: bool,
}

impl ConstraintVerdict {
    pub fn to_json(&self) -> Value {
        json!({
            "measure": self.measure,
            "target_mm": self.target_mm,
            "tolerance_mm": self.tolerance_mm,
            "measured_mm": self.measured_mm,
            "pass": self.pass,
        })
    }
}

/// Check a validated `proportion-constraint/1` document against
/// a measured sheet: each measurement constraint passes iff
/// the instrument measured it and |measured − target| ≤
/// tolerance. An unmeasured constraint fails — a body that
/// cannot be measured on a named axis does not satisfy a
/// constraint on it.
pub fn check_constraint(doc: &Value, sheet: &Sheet) -> Vec<ConstraintVerdict> {
    let mut verdicts = Vec::new();
    if let Some(rows) = doc.get("measurements").and_then(Value::as_array) {
        for row in rows {
            let id = row.get("measure").and_then(Value::as_str).unwrap_or("");
            let target = row.get("target_mm").and_then(Value::as_f64).unwrap_or(0.0);
            let tol = row
                .get("tolerance_mm")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let measured = sheet.get(id);
            let pass = measured.map(|m| (m - target).abs() <= tol).unwrap_or(false);
            verdicts.push(ConstraintVerdict {
                measure: id.to_string(),
                target_mm: target,
                tolerance_mm: tol,
                measured_mm: measured,
                pass,
            });
        }
    }
    verdicts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bab_proportion::{FRAME_ZMIN_M, REFERENCE_HEIGHT_M};

    /// A synthetic body with analytically known measures:
    /// circular rings at every torso band, two circular lobes
    /// at every leg band, and an elliptical arm tube — all
    /// z-invariant inside each band's selection window.
    fn synthetic_verts(waist_scale: f64) -> Vec<[f64; 3]> {
        let mut verts: Vec<[f64; 3]> = Vec::new();
        let ring = |verts: &mut Vec<[f64; 3]>, cx: f64, cy: f64, z: f64, r: f64, n: usize| {
            for k in 0..n {
                let t = k as f64 / n as f64 * 2.0 * std::f64::consts::PI;
                verts.push([cx + r * t.cos(), cy + r * t.sin(), z]);
            }
        };
        let band_z = |b: Band| FRAME_ZMIN_M + b.frac() * REFERENCE_HEIGHT_M;
        // Frame sentinels: the instrument frames a body by
        // its own zmin/height, so pin the synthetic's frame to
        // the reference frame the rings are placed in. The
        // sentinels sit on the axis, outside every band, and
        // move no extent.
        verts.push([0.0, 0.0, FRAME_ZMIN_M]);
        verts.push([0.0, 0.0, FRAME_ZMIN_M + REFERENCE_HEIGHT_M]);
        // Torso bands: one circle at the origin.
        for (band, r) in [
            (Band::Hip, 0.16),
            (Band::Waist, 0.10),
            (Band::Underbust, 0.11),
            (Band::Bust, 0.12),
            (Band::Shoulder, 0.15),
            (Band::Neck, 0.05),
        ] {
            let scale = if band == Band::Waist {
                waist_scale
            } else {
                1.0
            };
            for dz in [-0.010, 0.0, 0.010] {
                ring(&mut verts, 0.0, 0.0, band_z(band) + dz, r * scale, 720);
            }
        }
        // Leg bands: two lobes at x = ±0.09.
        for (band, r) in [
            (Band::Ankle, 0.045),
            (Band::Calf, 0.06),
            (Band::Knee, 0.055),
            (Band::Midthigh, 0.07),
        ] {
            for dz in [-0.010, 0.0, 0.010] {
                ring(&mut verts, 0.09, 0.0, band_z(band) + dz, r, 720);
                ring(&mut verts, -0.09, 0.0, band_z(band) + dz, r, 720);
            }
        }
        // Arms: elliptical tubes (ry 0.05, rz 0.06) at z = ARM_Z.
        for side in [1.0, -1.0] {
            let mut x = 0.10;
            while x <= 0.85 {
                for k in 0..64 {
                    let t = k as f64 / 64.0 * 2.0 * std::f64::consts::PI;
                    verts.push([side * x, -0.01 + 0.05 * t.cos(), 1.445 + 0.06 * t.sin()]);
                }
                x += 0.025;
            }
        }
        verts
    }

    fn dump_bytes(verts: &[[f64; 3]]) -> Vec<u8> {
        let n = verts.len();
        let mut out = Vec::new();
        out.extend_from_slice(DUMP_MAGIC);
        out.extend_from_slice(&(n as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&19u32.to_le_bytes());
        for v in verts {
            for c in v {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        // widx (i16 x3), wval (f32 x3), uv (f64 x2), wall (f64 x19)
        out.resize(out.len() + n * 6 + n * 12 + n * 16 + n * 19 * 8, 0);
        out
    }

    fn synthetic_sheet(waist_scale: f64) -> Sheet {
        let bytes = dump_bytes(&synthetic_verts(waist_scale));
        let dump = read_dump(&bytes).unwrap();
        measure(&dump, &measure_defs_of_record())
    }

    fn kgon_perimeter_mm(r: f64) -> f64 {
        2.0 * GIRTH_BINS as f64 * r * (std::f64::consts::PI / GIRTH_BINS as f64).sin() * 1000.0
    }

    #[test]
    fn gate_a_synthetic_girths_match_the_analytic_kgon() {
        let sheet = synthetic_sheet(1.0);
        assert!(sheet.unavailable.is_empty(), "{:?}", sheet.unavailable);
        for (id, r) in [
            ("girth_hip", 0.16),
            ("girth_waist", 0.10),
            ("girth_underbust", 0.11),
            ("girth_bust", 0.12),
            ("girth_neck", 0.05),
            ("girth_ankle_L", 0.045),
            ("girth_calf_R", 0.06),
            ("girth_knee_L", 0.055),
            ("girth_thigh_R", 0.07),
        ] {
            let measured = sheet.get(id).unwrap();
            let expected = kgon_perimeter_mm(r);
            assert!(
                (measured - expected).abs() <= 0.5,
                "{id}: measured {measured}, analytic {expected}"
            );
        }
        // And the waist girth is the true circumference to 0.1%.
        let waist = sheet.get("girth_waist").unwrap();
        let truth = 2.0 * std::f64::consts::PI * 0.10 * 1000.0;
        assert!((waist - truth).abs() / truth <= 0.001, "{waist} vs {truth}");
    }

    #[test]
    fn gate_a_arm_girth_matches_independent_integration() {
        let sheet = synthetic_sheet(1.0);
        // Ellipse perimeter by fine trapezoid integration of the
        // parametric speed — an independent code path from the
        // instrument's polar outline.
        let (ry, rz) = (0.05f64, 0.06f64);
        let steps = 200_000usize;
        let mut sum = 0.0;
        for i in 0..steps {
            let t = (i as f64 + 0.5) / steps as f64 * 2.0 * std::f64::consts::PI;
            sum += (ry * ry * t.sin().powi(2) + rz * rz * t.cos().powi(2)).sqrt();
        }
        let truth_mm = sum / steps as f64 * 2.0 * std::f64::consts::PI * 1000.0;
        for id in ["girth_upperarm_L", "girth_forearm_R", "girth_wrist_L"] {
            let measured = sheet.get(id).unwrap();
            assert!(
                (measured - truth_mm).abs() / truth_mm <= 0.005,
                "{id}: measured {measured}, integrated {truth_mm}"
            );
        }
    }

    #[test]
    fn gate_b_perturbation_moves_only_the_planted_measure() {
        let base = synthetic_sheet(1.0);
        let perturbed = synthetic_sheet(1.10);
        let ratio = perturbed.get("girth_waist").unwrap() / base.get("girth_waist").unwrap();
        assert!(
            (1.095..=1.105).contains(&ratio),
            "waist girth ratio {ratio} for a x1.10 plant"
        );
        let neck_move =
            (perturbed.get("girth_neck").unwrap() - base.get("girth_neck").unwrap()).abs();
        assert!(neck_move <= 0.1, "neck girth moved {neck_move} mm");
    }

    #[test]
    fn dump_reader_refuses_bad_input() {
        assert!(read_dump(b"BABDUMP2........").is_err());
        let bytes = dump_bytes(&synthetic_verts(1.0));
        assert!(read_dump(&bytes[..bytes.len() - 8]).is_err());
        assert!(read_dump(&bytes).is_ok());
    }

    #[test]
    fn definitions_round_trip_through_json() {
        let defs = measure_defs_of_record();
        assert_eq!(defs.len(), 54);
        let mut ids: Vec<&str> = defs.iter().map(|d| d.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 54, "measure ids must be unique");
        for def in &defs {
            let back = MeasureDef::from_json(&def.to_json()).unwrap();
            assert_eq!(&back, def);
        }
    }

    #[test]
    fn constraint_check_passes_and_fails_by_name() {
        let sheet = synthetic_sheet(1.0);
        let waist = sheet.get("girth_waist").unwrap();
        let doc = json!({
            "format": "proportion-constraint/1",
            "measurements": [
                {"measure": "girth_waist", "target_mm": waist, "tolerance_mm": 1.0},
                {"measure": "girth_neck", "target_mm": sheet.get("girth_neck").unwrap() + 50.0,
                 "tolerance_mm": 1.0}
            ]
        });
        let verdicts = check_constraint(&doc, &sheet);
        assert_eq!(verdicts.len(), 2);
        assert!(verdicts[0].pass);
        assert!(!verdicts[1].pass);
        assert_eq!(verdicts[1].measure, "girth_neck");
    }
}
