//! The BaB landmark instrument: the Rust port of the Python
//! instrument of record, `gates/landmarks.py` in the Build-A-Bod
//! seat (absorption phase A2, 2026-12-04).
//!
//! One instrument measures both bodies, on identical absolute
//! bands: fixed-frame mode takes the band centres from a
//! REFERENCE frame (zmin, height) rather than from the body
//! being measured, so a 3,774-vert builder body and the
//! 22,008-vert reference are read on the same slices. The
//! instrument is verified against the Python instrument on the
//! census dumps before any parity verdict reads it (assessment
//! §A2.0, gate 1); a clean parity result measured by an
//! unverified instrument is UNVERIFIED, not PASS.
//!
//! Semantics carried exactly from the Python source:
//! - a band with fewer than 4 verts in slice is absent (None),
//!   and landmark deltas skip absent bands on either side;
//! - `height` and the bbox are always measured on the point
//!   set itself, never on the frame;
//! - region bands truncate toward zero (numpy `astype(int)`),
//!   then clip to 0..=9; histogram argmax keeps the FIRST peak;
//! - the moved threshold is a strict `> 5e-4`.

use serde_json::Value;

/// The reference frame of record: (zmin, height) of the
/// reference body, metres.
pub const REF_FRAME: (f64, f64) = (-0.002, 1.8023);

/// Band centres as fractions of the frame height, in the
/// Python instrument's `BAND_FR` order.
pub const BAND_FR: [(&str, f64); 10] = [
    ("ankle", 0.04),
    ("calf", 0.17),
    ("knee", 0.285),
    ("midthigh", 0.38),
    ("hip", 0.52),
    ("waist", 0.615),
    ("underbust", 0.665),
    ("bust", 0.715),
    ("shoulder", 0.815),
    ("neck", 0.865),
];

/// The per-side bands, in the Python instrument's emission
/// order: (band name, frame fraction) pairs read per side.
const SIDE_BANDS: [(&str, f64); 3] = [("calf", 0.17), ("knee", 0.285), ("midthigh", 0.38)];

/// Half-width of a measurement slice, as a fraction of the
/// frame height (`0.012 * H` in the Python instrument).
const BAND_HALF_FR: f64 = 0.012;

/// A band needs at least this many verts in slice to exist.
const BAND_MIN_POPULATION: usize = 4;

/// The moved-vert threshold of the parity gate, metres.
pub const MOVED_THRESHOLD: f64 = 5e-4;

/// One measured band slice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    /// x extent of the slice, metres.
    pub width: f64,
    /// y extent of the slice, metres.
    pub depth: f64,
    /// Mean x of the slice population.
    pub cx: f64,
    /// Mean y of the slice population.
    pub cy: f64,
    /// Slice population.
    pub n: usize,
}

/// One per-side band slice (the Python instrument records no
/// cy or population for these).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SideBand {
    /// x extent of the side population, metres.
    pub width: f64,
    /// y extent of the side population, metres.
    pub depth: f64,
    /// Mean x of the side population.
    pub cx: f64,
}

/// The landmark table of one point set.
#[derive(Debug, Clone, PartialEq)]
pub struct Landmarks {
    /// z extent of the point set itself, metres.
    pub height: f64,
    /// x extent of the point set itself, metres.
    pub bbox_width: f64,
    /// y extent of the point set itself, metres.
    pub bbox_depth: f64,
    /// The ten frame bands, in `BAND_FR` order.
    pub bands: [Option<Band>; 10],
    /// Per-side bands: (calf, knee, midthigh) × (L, R),
    /// flattened in the Python instrument's emission order
    /// (calf_L, calf_R, knee_L, knee_R, midthigh_L, midthigh_R).
    pub sides: [Option<SideBand>; 6],
}

fn band_at(points: &[[f64; 3]], zc: f64, half: f64) -> Option<Band> {
    let mut n = 0usize;
    let (mut xmin, mut xmax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut sx, mut sy) = (0.0f64, 0.0f64);
    for p in points {
        if (p[2] - zc).abs() <= half {
            n += 1;
            xmin = xmin.min(p[0]);
            xmax = xmax.max(p[0]);
            ymin = ymin.min(p[1]);
            ymax = ymax.max(p[1]);
            sx += p[0];
            sy += p[1];
        }
    }
    if n < BAND_MIN_POPULATION {
        return None;
    }
    let nf = n as f64;
    Some(Band {
        width: xmax - xmin,
        depth: ymax - ymin,
        cx: sx / nf,
        cy: sy / nf,
        n,
    })
}

/// Measure the landmark table of a point set. With
/// `frame = Some((zmin, height))` the band centres come from
/// the frame (the cross-body mode of record); with `None`
/// they come from the point set's own z extent.
pub fn landmarks(points: &[[f64; 3]], frame: Option<(f64, f64)>) -> Landmarks {
    assert!(!points.is_empty(), "landmarks of an empty point set");
    let (mut zmin, mut zmax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut xmin, mut xmax) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        zmin = zmin.min(p[2]);
        zmax = zmax.max(p[2]);
        xmin = xmin.min(p[0]);
        xmax = xmax.max(p[0]);
        ymin = ymin.min(p[1]);
        ymax = ymax.max(p[1]);
    }
    let (fzmin, fh) = frame.unwrap_or((zmin, zmax - zmin));
    let half = BAND_HALF_FR * fh;
    let mut bands = [None; 10];
    for (i, (_, f)) in BAND_FR.iter().enumerate() {
        bands[i] = band_at(points, fzmin + f * fh, half);
    }
    let mut sides = [None; 6];
    for (bi, (_, f)) in SIDE_BANDS.iter().enumerate() {
        let zc = fzmin + f * fh;
        for (si, sgn) in [(0usize, 1.0f64), (1usize, -1.0f64)] {
            let mut n = 0usize;
            let (mut sxmin, mut sxmax) = (f64::INFINITY, f64::NEG_INFINITY);
            let (mut symin, mut symax) = (f64::INFINITY, f64::NEG_INFINITY);
            let mut sx = 0.0f64;
            for p in points {
                if (p[2] - zc).abs() <= half && p[0] * sgn > 0.005 * fh {
                    n += 1;
                    sxmin = sxmin.min(p[0]);
                    sxmax = sxmax.max(p[0]);
                    symin = symin.min(p[1]);
                    symax = symax.max(p[1]);
                    sx += p[0];
                }
            }
            if n >= BAND_MIN_POPULATION {
                sides[bi * 2 + si] = Some(SideBand {
                    width: sxmax - sxmin,
                    depth: symax - symin,
                    cx: sx / n as f64,
                });
            }
        }
    }
    Landmarks {
        height: zmax - zmin,
        bbox_width: xmax - xmin,
        bbox_depth: ymax - ymin,
        bands,
        sides,
    }
}

/// The band name of a per-side entry, in emission order:
/// `calf_L`, `calf_R`, `knee_L`, …
pub fn side_name(index: usize) -> String {
    let (name, _) = SIDE_BANDS[index / 2];
    format!(
        "{}_{}",
        name,
        if index.is_multiple_of(2) { "L" } else { "R" }
    )
}

/// The flat delta vocabulary of the Python instrument's
/// `landmark_deltas`: the three bbox scalars, then per-band
/// and per-side width/depth deltas for bands present on both
/// sides. Order matches the Python dict's emission order.
pub fn landmark_deltas(lm0: &Landmarks, lm1: &Landmarks) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    out.push(("height".to_string(), lm1.height - lm0.height));
    out.push(("bbox_width".to_string(), lm1.bbox_width - lm0.bbox_width));
    out.push(("bbox_depth".to_string(), lm1.bbox_depth - lm0.bbox_depth));
    for (i, (name, _)) in BAND_FR.iter().enumerate() {
        if let (Some(a), Some(b)) = (lm0.bands[i], lm1.bands[i]) {
            out.push((format!("{name}_width"), b.width - a.width));
            out.push((format!("{name}_depth"), b.depth - a.depth));
        }
    }
    for i in 0..6 {
        if let (Some(a), Some(b)) = (lm0.sides[i], lm1.sides[i]) {
            let name = side_name(i);
            out.push((format!("{name}_width"), b.width - a.width));
            out.push((format!("{name}_depth"), b.depth - a.depth));
        }
    }
    out
}

/// The z-band index of one height, the Python instrument's
/// formula: truncate toward zero, then clip to 0..=9.
fn z_band(z: f64, zmin: f64, h: f64) -> usize {
    let raw = ((z - zmin) / h * 10.0) as i32;
    raw.clamp(0, 9) as usize
}

/// The count-based region peak band of a moved set, with its
/// full histogram: the peak z-band (of 10) of the moved
/// verts, fixed frame.
pub fn region_peak_band(
    points: &[[f64; 3]],
    moved: &[bool],
    frame: (f64, f64),
) -> (usize, [u64; 10]) {
    assert_eq!(points.len(), moved.len(), "moved mask length");
    let (zmin, h) = frame;
    let mut hist = [0u64; 10];
    for (p, &m) in points.iter().zip(moved.iter()) {
        if m {
            hist[z_band(p[2], zmin, h)] += 1;
        }
    }
    let mut peak = 0usize;
    for i in 1..10 {
        if hist[i] > hist[peak] {
            peak = i;
        }
    }
    (peak, hist)
}

/// The amplitude-weighted region band (`gates.py`'s
/// `amp_band`): every vert votes for its z-band with its
/// displacement magnitude; the band with the most mass wins,
/// first peak on ties.
pub fn amp_band(points: &[[f64; 3]], delta: &[[f64; 3]], frame: (f64, f64)) -> usize {
    assert_eq!(points.len(), delta.len(), "delta length");
    let (zmin, h) = frame;
    let mut mass = [0.0f64; 10];
    for (p, d) in points.iter().zip(delta.iter()) {
        mass[z_band(p[2], zmin, h)] += norm(d);
    }
    let mut peak = 0usize;
    for i in 1..10 {
        if mass[i] > mass[peak] {
            peak = i;
        }
    }
    peak
}

/// Euclidean norm of one displacement.
pub fn norm(d: &[f64; 3]) -> f64 {
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Max displacement magnitude over a delta field.
pub fn max_disp(delta: &[[f64; 3]]) -> f64 {
    delta.iter().map(norm).fold(0.0f64, f64::max)
}

/// The moved mask of a delta field: norm strictly above the
/// gate threshold.
pub fn moved_mask(delta: &[[f64; 3]]) -> Vec<bool> {
    delta.iter().map(|d| norm(d) > MOVED_THRESHOLD).collect()
}

fn band_json(band: Option<Band>) -> Value {
    match band {
        Some(b) => serde_json::json!({
            "width": b.width, "depth": b.depth, "cx": b.cx, "cy": b.cy, "n": b.n,
        }),
        None => Value::Null,
    }
}

fn side_json(band: Option<SideBand>) -> Value {
    match band {
        Some(b) => serde_json::json!({"width": b.width, "depth": b.depth, "cx": b.cx}),
        None => Value::Null,
    }
}

fn landmarks_json(lm: &Landmarks) -> Value {
    let mut bands = serde_json::Map::new();
    for (i, (name, _)) in BAND_FR.iter().enumerate() {
        bands.insert((*name).to_string(), band_json(lm.bands[i]));
    }
    let mut sides = serde_json::Map::new();
    for i in 0..6 {
        sides.insert(side_name(i), side_json(lm.sides[i]));
    }
    serde_json::json!({
        "height": lm.height, "bbox_width": lm.bbox_width, "bbox_depth": lm.bbox_depth,
        "bands": bands, "sides": sides,
    })
}

/// Measure one dump — a basis plus named delta fields — the
/// way the parity gate reads it: the basis landmark table,
/// and per delta the flat landmark deltas, max displacement,
/// moved count, count-based peak band + histogram, and the
/// amplitude-weighted band. All measurements on `REF_FRAME`.
/// This is the instrument's report surface; the harness
/// compares it field-by-field against the Python
/// instrument's report on the same dumps.
pub fn measure_dump(basis: &[[f64; 3]], deltas: &[(String, Vec<[f64; 3]>)]) -> Value {
    let lm0 = landmarks(basis, Some(REF_FRAME));
    let mut per_delta = serde_json::Map::new();
    for (name, delta) in deltas {
        assert_eq!(basis.len(), delta.len(), "delta length for {name}");
        let moved = moved_mask(delta);
        let (peak, hist) = region_peak_band(basis, &moved, REF_FRAME);
        let mut displaced = basis.to_vec();
        for (p, d) in displaced.iter_mut().zip(delta.iter()) {
            p[0] += d[0];
            p[1] += d[1];
            p[2] += d[2];
        }
        let lm1 = landmarks(&displaced, Some(REF_FRAME));
        let flat: serde_json::Map<String, Value> = landmark_deltas(&lm0, &lm1)
            .into_iter()
            .map(|(k, v)| (k, serde_json::json!(v)))
            .collect();
        per_delta.insert(
            name.clone(),
            serde_json::json!({
                "landmark_deltas": flat,
                "maxdisp": max_disp(delta),
                "moved": moved.iter().filter(|&&m| m).count(),
                "peak_band": peak,
                "peak_hist": hist,
                "amp_band": amp_band(basis, delta, REF_FRAME),
            }),
        );
    }
    serde_json::json!({"basis": landmarks_json(&lm0), "deltas": per_delta})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square ring of 8 points at height z, radius r in x/y.
    fn ring(z: f64, r: f64) -> Vec<[f64; 3]> {
        let mut out = Vec::new();
        for i in 0..8 {
            let a = std::f64::consts::PI * i as f64 / 4.0;
            out.push([r * a.cos(), r * a.sin(), z]);
        }
        out
    }

    #[test]
    fn frame_bands_read_the_frame_not_the_body() {
        // A short body measured on the tall reference frame:
        // its own height is its z extent, but the bands sit at
        // frame fractions — the ankle band (0.04 * 1.8023)
        // finds the ring at z 0.07, the neck band finds none.
        let mut pts = ring(0.0, 0.1);
        pts.extend(ring(0.07, 0.05));
        pts.extend(ring(0.5, 0.08));
        let lm = landmarks(&pts, Some(REF_FRAME));
        assert!((lm.height - 0.5).abs() < 1e-12);
        let ankle = lm.bands[0].expect("ankle band populated");
        assert_eq!(ankle.n, 8);
        assert!((ankle.width - 0.1).abs() < 1e-12);
        assert!(lm.bands[9].is_none(), "neck band must be absent");
    }

    #[test]
    fn band_below_population_floor_is_absent() {
        // Three points in the ankle slice: below the floor of
        // 4, so the band is absent, exactly as the Python
        // instrument's `_band` returns None.
        let mut pts = ring(0.5, 0.1);
        pts.extend(ring(0.0721, 0.05).into_iter().take(3));
        let lm = landmarks(&pts, Some(REF_FRAME));
        assert!(lm.bands[0].is_none());
    }

    #[test]
    fn region_band_truncates_toward_zero() {
        // A vert just below the frame zmin truncates to band
        // 0 (numpy astype(int) semantics), not band -1 clipped
        // from a floor.
        let pts = vec![[0.0, 0.0, -0.0025]];
        let moved = vec![true];
        let (peak, hist) = region_peak_band(&pts, &moved, REF_FRAME);
        assert_eq!(peak, 0);
        assert_eq!(hist[0], 1);
    }

    #[test]
    fn deltas_skip_absent_bands() {
        let mut a = ring(0.0, 0.1);
        a.extend(ring(0.5, 0.1));
        let lm0 = landmarks(&a, Some(REF_FRAME));
        let lm1 = landmarks(&a, Some(REF_FRAME));
        let d = landmark_deltas(&lm0, &lm1);
        // height + bbox pair + the populated bands only; the
        // identical tables delta to exactly zero everywhere.
        assert!(d.iter().all(|(_, v)| *v == 0.0));
        assert!(d.iter().any(|(k, _)| k == "height"));
    }
}
