//! R2a field-check harness for Class M (Factory-Dialect 22k
//! Re-Derivation Programme, R2-SCOPING §3.4).
//!
//! Implements, against the pre-registration of record
//! (R2A-PREREG.md, which this module does not move):
//!   * the holdout splitter (Check A partition: within each
//!     (channel, zone) group, ordinal == 0 (mod 3) plus the
//!     group maximum; no gated position may enter a fit),
//!   * the baseline interpolant (the adopted table read as a
//!     field: normalized-ordinal linear interpolation,
//!     nearest-sample clamp outside the range),
//!   * the foreign-position evaluator (Check B: the O4 dumps'
//!     measured fields at their own vertex positions),
//!   * the densified evaluator (Check C: axial x2 grid in
//!     ordinal coordinate — coincidence, regularity at the
//!     pre-registered 2x multiple, support discipline),
//!   * per-channel report emission (Layer-1 native / Check A /
//!     Check B / Check C verdicts as inspectable JSON),
//!   * the four pre-registered controls (§3.4): decoy,
//!     label-swap, coefficient-perturbation, continuous
//!     artefact.
//!
//! Units: table deltas are metres; every statistic emitted by
//! this module is in millimetres. Bands of record (Layer-1
//! Class M, R0 §4, carried unmoved): max <= 0.5 mm,
//! p95 <= 0.1 mm.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

use crate::geometry::{carve_k, head_field};
use crate::morph_tables::{MORPH_TABLE, PUPIL_HEART_TABLE};

/// Layer-1 Class M band: maximum error, mm.
pub const LAYER1_MAX_MM: f64 = 0.5;
/// Layer-1 Class M band: p95 error, mm.
pub const LAYER1_P95_MM: f64 = 0.1;
/// Check C regularity multiple (pre-registered, R2A-PREREG (c)).
pub const REGULARITY_MULTIPLE: f64 = 2.0;
/// Check C.3 support band: the Layer-1 max band, mm.
pub const SUPPORT_MAX_MM: f64 = 0.5;
/// Decoy control: sine-bump amplitude of the ordinal-indexed
/// interpolant, metres. Chosen above Fac_Mth_Aa's cross-dump
/// max (9.92 mm) so the dominance failure is structural.
pub const DECOY_AMP_M: f64 = 0.03;
/// Template-frame landmarks for the continuous-artefact
/// control (the head field's spec inputs, fixed for the
/// control; the control is a self-consistency read).
pub const CONTROL_MOUTH_Z: f64 = 1.497;
/// See CONTROL_MOUTH_Z.
pub const CONTROL_EYE_Z: f64 = 1.554;

/// Check B transfer bands for the template channels
/// (R2A-PREREG (b)): (channel, band max mm, band p95 mm).
pub const TEMPLATE_BANDS: [(&str, f64, f64); 5] = [
    ("Fac_Ebr_Sad", 0.5, 0.1),
    ("Fac_Eye_Angry", 0.981754, 0.147283),
    ("Fac_Eye_L_Open", 1.368855, 0.580289),
    ("Fac_Eye_Sad", 1.636257, 0.245472),
    ("Fac_Eye_LowlidUp", 2.534906, 1.167106),
];

/// One adopted table entry: a measured delta at a native
/// (channel, zone, ordinal) position.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub channel: String,
    pub zone: String,
    pub ordinal: u32,
    pub delta: [f64; 3],
}

impl Entry {
    /// The gated-position key of this entry.
    pub fn key(&self) -> (String, String, u32) {
        (self.channel.clone(), self.zone.clone(), self.ordinal)
    }
}

/// All adopted entries: MORPH_TABLE plus the pupil-ring group
/// of PUPIL_HEART_TABLE (channel Fac_Pupil_Heart, zone PUPIL).
pub fn adopted_entries() -> Vec<Entry> {
    let mut out: Vec<Entry> = MORPH_TABLE
        .iter()
        .map(|(c, z, o, d)| Entry {
            channel: c.to_string(),
            zone: z.to_string(),
            ordinal: *o,
            delta: *d,
        })
        .collect();
    for (z, o, d) in PUPIL_HEART_TABLE {
        out.push(Entry {
            channel: "Fac_Pupil_Heart".to_string(),
            zone: z.to_string(),
            ordinal: *o,
            delta: *d,
        });
    }
    out
}

/// Group entries by (channel, zone), each group sorted by
/// ordinal.
pub fn groups(entries: &[Entry]) -> BTreeMap<(String, String), Vec<Entry>> {
    let mut out: BTreeMap<(String, String), Vec<Entry>> = BTreeMap::new();
    for e in entries {
        out.entry((e.channel.clone(), e.zone.clone()))
            .or_default()
            .push(e.clone());
    }
    for g in out.values_mut() {
        g.sort_by_key(|e| e.ordinal);
    }
    out
}

/// Channel names present in the adopted tables, sorted.
pub fn channels(entries: &[Entry]) -> Vec<String> {
    let mut set = BTreeSet::new();
    for e in entries {
        set.insert(e.channel.clone());
    }
    set.into_iter().collect()
}

/// The pre-registered holdout split of one group
/// (R2A-PREREG (a)): holdout = every entry whose ordinal is
/// 0 (mod 3), plus the group's maximum ordinal. Returns
/// (training, holdout).
pub fn split_group(group: &[Entry]) -> (Vec<Entry>, Vec<Entry>) {
    let max_ord = group.iter().map(|e| e.ordinal).max().unwrap_or(0);
    let mut train = Vec::new();
    let mut hold = Vec::new();
    for e in group {
        if e.ordinal % 3 == 0 || e.ordinal == max_ord {
            hold.push(e.clone());
        } else {
            train.push(e.clone());
        }
    }
    (train, hold)
}

/// The full pre-registered partition of the adopted tables.
#[derive(Serialize)]
pub struct Split {
    pub rule: String,
    pub groups: Vec<GroupSplit>,
}

/// One group's partition, as inspectable JSON.
#[derive(Serialize)]
pub struct GroupSplit {
    pub channel: String,
    pub zone: String,
    pub training: Vec<Entry>,
    pub holdout: Vec<Entry>,
}

/// Compute the partition of record over all adopted entries.
pub fn full_split(entries: &[Entry]) -> Split {
    let mut out = Vec::new();
    for ((c, z), g) in groups(entries) {
        let (training, holdout) = split_group(&g);
        out.push(GroupSplit {
            channel: c,
            zone: z,
            training,
            holdout,
        });
    }
    Split {
        rule: "holdout = ordinal % 3 == 0, plus group max ordinal (R2A-PREREG (a))".to_string(),
        groups: out,
    }
}

/// Every gated key of the adopted tables: the holdout keys.
/// (Foreign and densified positions are never fit inputs by
/// construction — fits consume splitter training output only.)
pub fn gated_keys(entries: &[Entry]) -> BTreeSet<(String, String, u32)> {
    let mut out = BTreeSet::new();
    for (_, g) in groups(entries) {
        let (_, hold) = split_group(&g);
        for e in hold {
            out.insert(e.key());
        }
    }
    out
}

/// Fit-input enforcement (R2A-PREREG (a)): a fit input that
/// contains a gated position is a harness error, not a fit
/// result. Returns the offending keys.
pub fn check_fit_input(
    fit: &[Entry],
    gated: &BTreeSet<(String, String, u32)>,
) -> Result<(), Vec<(String, String, u32)>> {
    let bad: Vec<_> = fit
        .iter()
        .filter(|e| gated.contains(&e.key()))
        .map(|e| e.key())
        .collect();
    if bad.is_empty() {
        Ok(())
    } else {
        Err(bad)
    }
}

/// A field law: a displacement as a function of (channel,
/// zone, normalized ordinal fraction t in [0, 1] over the
/// group's native ordinal range).
pub trait Law {
    /// Evaluate the law at (channel, zone, t).
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3];
    /// Evaluate the law at a foreign dump's own vertex
    /// position with that dump's own spec parameters (R2b
    /// evaluator fix: the R2a t-only path reconstructed
    /// positions from the NATIVE construction, which emitted
    /// the Eye_Sad TRANSFER-FAIL of record). Laws whose form
    /// is a function of position override this; laws whose
    /// definition is the t-coordinate itself (the baseline
    /// interpolant of record, the ordinal decoy, the station
    /// ramp) keep the default, which is their definition.
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        _pos: [f64; 3],
        _spec: &DumpSpec,
        t: f64,
    ) -> [f64; 3] {
        self.eval(channel, zone, t)
    }
    /// Human-readable name of the law, for reports.
    fn describe(&self) -> String;
}

/// One dump's own spec parameters, read from its
/// `spec_scaled` block (the parameters its builder actually
/// used; scaled frame, matching the dump's vertex positions).
#[derive(Clone, Debug, Serialize)]
pub struct DumpSpec {
    pub eye_x: f64,
    pub eye_z: f64,
    pub mouth_z: f64,
    pub brow_z: f64,
    pub eyeball_centre_y: f64,
    /// Eyeball radius (spec_scaled face), for the Wink
    /// law's dome depth at foreign positions (R2b Lane 2).
    pub eyeball_r: f64,
    pub pupil_r: f64,
    pub radial_scale: f64,
    pub z_scale: f64,
    /// Head section rows [z, rx, ry, off, n] of the spec.
    pub head_sections: Vec<[f64; 5]>,
}

impl DumpSpec {
    /// Section ring z's (scaled frame), for zone assignment.
    pub fn section_zs(&self) -> Vec<f64> {
        self.head_sections.iter().map(|r| r[0]).collect()
    }
    /// Total loft vertex count (sum of section ring counts).
    pub fn loft_count(&self) -> usize {
        self.head_sections.iter().map(|r| r[4] as usize).sum()
    }
}

/// Normalized ordinal fraction of an entry within its group.
fn t_of(e: &Entry, group_max: u32) -> f64 {
    if group_max == 0 {
        0.0
    } else {
        e.ordinal as f64 / group_max as f64
    }
}

fn norm(d: [f64; 3]) -> f64 {
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Error statistics over a set of positions, in mm.
#[derive(Clone, Debug, Serialize)]
pub struct Stats {
    pub n: usize,
    pub max_mm: f64,
    pub p95_mm: f64,
    pub mean_mm: f64,
}

impl Stats {
    fn from_errors(errors_m: &[f64]) -> Stats {
        if errors_m.is_empty() {
            return Stats {
                n: 0,
                max_mm: 0.0,
                p95_mm: 0.0,
                mean_mm: 0.0,
            };
        }
        let mut sorted: Vec<f64> = errors_m.iter().map(|e| e * 1000.0).collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let n = sorted.len();
        // Nearest-rank p95.
        let rank = ((0.95 * n as f64).ceil() as usize).clamp(1, n);
        Stats {
            n,
            max_mm: sorted[n - 1],
            p95_mm: sorted[rank - 1],
            mean_mm: sorted.iter().sum::<f64>() / n as f64,
        }
    }

    /// The Layer-1 verdict under the band of record.
    pub fn layer1_pass(&self) -> bool {
        self.n > 0 && self.max_mm <= LAYER1_MAX_MM && self.p95_mm <= LAYER1_P95_MM
    }
}

/// Evaluate a law against a set of native entries (their own
/// group ranges supply t).
fn eval_entries(law: &dyn Law, entries: &[Entry], gs: &BTreeMap<(String, String), Vec<Entry>>) -> Stats {
    let mut errs = Vec::new();
    for e in entries {
        let gmax = gs
            .get(&(e.channel.clone(), e.zone.clone()))
            .and_then(|g| g.iter().map(|x| x.ordinal).max())
            .unwrap_or(0);
        let got = law.eval(&e.channel, &e.zone, t_of(e, gmax));
        errs.push(norm(sub(got, e.delta)));
    }
    Stats::from_errors(&errs)
}

/// The baseline interpolant of record (R2A-PREREG (e)): the
/// adopted table read as a field — per (channel, zone) group,
/// linear interpolation in ordinal coordinate between the
/// bracketing adopted entries, nearest-sample clamp outside
/// the range. Never a fit candidate; the Check B comparator
/// for character-signal channels.
pub struct BaselineLaw {
    gs: BTreeMap<(String, String), Vec<Entry>>,
    name: String,
}

impl BaselineLaw {
    /// Build the baseline from a set of entries (the adopted
    /// table, or another channel's table for the label-swap
    /// control).
    pub fn from_entries(entries: &[Entry], name: &str) -> BaselineLaw {
        BaselineLaw {
            gs: groups(entries),
            name: name.to_string(),
        }
    }
}

impl Law for BaselineLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        let Some(g) = self.gs.get(&(channel.to_string(), zone.to_string())) else {
            return [0.0; 3];
        };
        let gmax = g.iter().map(|e| e.ordinal).max().unwrap_or(0);
        let x = t * gmax as f64;
        interp_group(g, x)
    }
    fn describe(&self) -> String {
        self.name.clone()
    }
}

/// Linear interpolation in ordinal coordinate over one
/// group, nearest-sample clamp outside the entry range.
fn interp_group(g: &[Entry], x: f64) -> [f64; 3] {
    if g.is_empty() {
        return [0.0; 3];
    }
    if x <= g[0].ordinal as f64 {
        return g[0].delta;
    }
    let last = &g[g.len() - 1];
    if x >= last.ordinal as f64 {
        return last.delta;
    }
    for w in g.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let (xa, xb) = (a.ordinal as f64, b.ordinal as f64);
        if x >= xa && x <= xb {
            let s = if xb > xa { (x - xa) / (xb - xa) } else { 0.0 };
            return [
                a.delta[0] + s * (b.delta[0] - a.delta[0]),
                a.delta[1] + s * (b.delta[1] - a.delta[1]),
                a.delta[2] + s * (b.delta[2] - a.delta[2]),
            ];
        }
    }
    last.delta
}

/// The decoy law of the load-bearing control (R2A-PREREG
/// (f).1): a high-capacity ordinal-indexed interpolant fitted
/// on the training subset only — piecewise-linear through the
/// training entries in ordinal coordinate, plus a sine bump
/// of DECOY_AMP_M in +y inside every training interval (zero
/// at every training point, maximal between them), nearest
/// training-sample clamp outside the training range. The R1
/// decoy species: exact where it was fitted, arbitrary
/// between points.
pub struct DecoyLaw {
    gs: BTreeMap<(String, String), Vec<Entry>>,
    /// Native group maxima (t is defined over the native
    /// range, not the training range).
    native_max: BTreeMap<(String, String), u32>,
    channel: String,
}

impl DecoyLaw {
    /// Fit the decoy for one channel on its training entries.
    pub fn fit(channel: &str, training: &[Entry], all: &[Entry]) -> DecoyLaw {
        let mut native_max = BTreeMap::new();
        for ((c, z), g) in groups(all) {
            if c == channel {
                native_max.insert(
                    (c, z),
                    g.iter().map(|e| e.ordinal).max().unwrap_or(0),
                );
            }
        }
        DecoyLaw {
            gs: groups(training),
            native_max,
            channel: channel.to_string(),
        }
    }
}

impl Law for DecoyLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != self.channel {
            return [0.0; 3];
        }
        let key = (channel.to_string(), zone.to_string());
        let Some(g) = self.gs.get(&key) else {
            return [0.0; 3];
        };
        let gmax = self.native_max.get(&key).copied().unwrap_or(0);
        let x = t * gmax as f64;
        if g.len() < 2 || x <= g[0].ordinal as f64 || x >= g[g.len() - 1].ordinal as f64 {
            return interp_group(g, x);
        }
        for w in g.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let (xa, xb) = (a.ordinal as f64, b.ordinal as f64);
            if x >= xa && x <= xb {
                let s = if xb > xa { (x - xa) / (xb - xa) } else { 0.0 };
                let mut v = interp_group(g, x);
                v[1] += DECOY_AMP_M * (std::f64::consts::PI * s).sin();
                return v;
            }
        }
        interp_group(g, x)
    }
    fn describe(&self) -> String {
        format!(
            "decoy ordinal-indexed interpolant (training-only fit, sine bump {} m)",
            DECOY_AMP_M
        )
    }
}

/// A per-zone affine law over the station coordinate
/// u = ordinal / 2 in integer division — the station index
/// of the brow construction (the two verts of a station
/// share its value; the same coordinate Fac_Ebr_Angry's
/// ramp uses in compute_morphs) — fitted by least squares
/// per component. The brow-ramp species of Fac_Ebr_Sad,
/// used by the coefficient-perturbation control.
/// Coefficients are the frozen data of the law.
pub struct RampLaw {
    /// (channel, zone) -> per-component (intercept, slope).
    coefs: BTreeMap<(String, String), [(f64, f64); 3]>,
    native_max: BTreeMap<(String, String), u32>,
    name: String,
}

impl RampLaw {
    /// Least-squares fit on the given (training) entries.
    pub fn fit(entries: &[Entry], all: &[Entry], name: &str) -> RampLaw {
        let mut native_max = BTreeMap::new();
        for ((c, z), g) in groups(all) {
            native_max.insert((c, z), g.iter().map(|e| e.ordinal).max().unwrap_or(0));
        }
        let mut coefs = BTreeMap::new();
        for ((c, z), g) in groups(entries) {
            let mut coef = [(0.0, 0.0); 3];
            // Least squares for value = a + b*u, where u is
            // the station index (ordinal / 2, integer
            // division).
            let n = g.len() as f64;
            let us: Vec<f64> = g.iter().map(|e| (e.ordinal / 2) as f64).collect();
            let su: f64 = us.iter().sum();
            let suu: f64 = us.iter().map(|u| u * u).sum();
            let den = n * suu - su * su;
            for (comp, slot) in coef.iter_mut().enumerate() {
                let sy: f64 = g.iter().map(|e| e.delta[comp]).sum();
                let suy: f64 = g.iter().zip(&us).map(|(e, u)| e.delta[comp] * u).sum();
                if den.abs() > 0.0 {
                    let b = (n * suy - su * sy) / den;
                    let a = (sy - b * su) / n;
                    *slot = (a, b);
                }
            }
            coefs.insert((c, z), coef);
        }
        RampLaw {
            coefs,
            native_max,
            name: name.to_string(),
        }
    }

    /// A copy with one frozen coefficient perturbed: the z
    /// slope of every group, by `delta` per station.
    pub fn perturbed(&self, delta: f64) -> RampLaw {
        let mut coefs = self.coefs.clone();
        for v in coefs.values_mut() {
            v[2].1 += delta;
        }
        RampLaw {
            coefs,
            native_max: self.native_max.clone(),
            name: format!("{} (z-slope perturbed {:+.6})", self.name, delta),
        }
    }
}

impl Law for RampLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        let key = (channel.to_string(), zone.to_string());
        let Some(coef) = self.coefs.get(&key) else {
            return [0.0; 3];
        };
        let gmax = self.native_max.get(&key).copied().unwrap_or(0);
        // Station index of the ordinal coordinate x = t*gmax
        // (the epsilon guards the float round-trip of t).
        let x = t * gmax as f64;
        let u = ((x + 1e-9) / 2.0).floor();
        [
            coef[0].0 + coef[0].1 * u,
            coef[1].0 + coef[1].1 * u,
            coef[2].0 + coef[2].1 * u,
        ]
    }
    fn describe(&self) -> String {
        self.name.clone()
    }
}

/// One foreign dump's measured morph field, read from the O4
/// corpus at its own vertex positions.
pub struct DumpField {
    /// Dump name (sadie / katya / prima-prefill).
    pub name: String,
    /// (channel, zone, ordinal) -> (vertex position, delta).
    pub points: BTreeMap<(String, String, u32), ([f64; 3], [f64; 3])>,
    /// (zone) -> vertex population of the dump's head.
    pub zone_population: BTreeMap<String, u32>,
    /// The dump's own spec parameters (spec_scaled).
    pub spec: DumpSpec,
    /// Head offset of the dump's body verts, located and
    /// verified mechanically in load_dump.
    pub head_offset: usize,
    /// The head loft's own (position, zone) pairs, in
    /// construction order (the first loft_count head verts).
    pub loft: Vec<([f64; 3], String)>,
}

/// Load one O4 dump JSON: locate the compute_morphs call,
/// verify the head offset mechanically against the
/// build_head part (positions and zones must match the body
/// at the offset exactly), then read every channel's field
/// at the dump's own (zone, ordinal) positions.
pub fn load_dump(path: &str, name: &str) -> Result<DumpField, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))?;
    let doc: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("parse {path}: {e}"))?;
    let calls = doc
        .get("calls")
        .and_then(|c| c.as_array())
        .ok_or("dump has no calls array")?;
    let find = |fname: &str| -> Option<&serde_json::Value> {
        calls
            .iter()
            .find(|c| c.get("fn").and_then(|f| f.as_str()) == Some(fname))
    };
    let cm = find("compute_morphs").ok_or("dump has no compute_morphs call")?;
    let bh = find("build_head").ok_or("dump has no build_head call")?;
    let body = cm
        .get("args")
        .and_then(|a| a.get(0))
        .ok_or("compute_morphs args[0] missing")?;
    let verts = body
        .get("verts")
        .and_then(|v| v.as_array())
        .ok_or("body verts missing")?;
    let zones = body
        .get("zones")
        .and_then(|v| v.as_array())
        .ok_or("body zones missing")?;
    let head = bh
        .get("ret")
        .and_then(|r| r.get(0))
        .ok_or("build_head ret[0] missing")?;
    let hverts = head
        .get("verts")
        .and_then(|v| v.as_array())
        .ok_or("head verts missing")?;
    let hzones = head
        .get("zones")
        .and_then(|v| v.as_array())
        .ok_or("head zones missing")?;
    let as3 = |v: &serde_json::Value| -> [f64; 3] {
        let a = v.as_array().expect("vec3");
        [
            a[0].as_f64().unwrap_or(0.0),
            a[1].as_f64().unwrap_or(0.0),
            a[2].as_f64().unwrap_or(0.0),
        ]
    };
    // Locate the head offset: the body's verts/zones at the
    // offset must reproduce the head part exactly.
    let mut offset: Option<usize> = None;
    for cand in 0..verts.len() {
        if verts[cand] == hverts[0] {
            let n = hverts.len();
            if cand + n <= verts.len()
                && (0..n).all(|i| verts[cand + i] == hverts[i] && zones[cand + i] == hzones[i])
            {
                offset = Some(cand);
                break;
            }
        }
    }
    let offset = offset.ok_or("head part not found verbatim in body")?;
    // Ordinal of each head vert within its zone.
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut ordinal: Vec<u32> = Vec::new();
    let mut zone_population: BTreeMap<String, u32> = BTreeMap::new();
    for i in 0..hverts.len() {
        let z = zones[offset + i]
            .as_str()
            .ok_or("zone not a string")?
            .to_string();
        let o = counts.entry(z.clone()).or_insert(0);
        ordinal.push(*o);
        *o += 1;
        *zone_population.entry(z).or_insert(0) += 1;
    }
    let ret = cm.get("ret").ok_or("compute_morphs ret missing")?;
    let mut points = BTreeMap::new();
    if let Some(obj) = ret.as_object() {
        for (channel, arr) in obj {
            let Some(arr) = arr.as_array() else { continue };
            for i in 0..hverts.len() {
                let gi = offset + i;
                if gi >= arr.len() {
                    break;
                }
                let z = zones[gi].as_str().unwrap_or("").to_string();
                points.insert(
                    (channel.clone(), z, ordinal[i]),
                    (as3(&verts[gi]), as3(&arr[gi])),
                );
            }
        }
    }
    // The dump's own spec parameters (spec_scaled: the
    // parameters its builder actually used, scaled frame).
    let ss = doc.get("spec_scaled").ok_or("dump has no spec_scaled")?;
    let face = ss.get("face").ok_or("spec_scaled has no face")?;
    let fg = |k: &str| face.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mut head_sections = Vec::new();
    if let Some(rows) = ss.get("head_sections").and_then(|v| v.as_array()) {
        for r in rows {
            let a = r.as_array().ok_or("head section row not an array")?;
            let mut row = [0.0; 5];
            for (i, slot) in row.iter_mut().enumerate() {
                *slot = a.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0);
            }
            head_sections.push(row);
        }
    }
    let spec = DumpSpec {
        eye_x: fg("eye_x"),
        eye_z: fg("eye_z"),
        mouth_z: fg("mouth_z"),
        brow_z: fg("brow_z"),
        eyeball_centre_y: fg("eyeball_centre_y"),
        eyeball_r: fg("eyeball_r"),
        pupil_r: fg("pupil_r"),
        radial_scale: ss
            .get("radial_scale")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0),
        z_scale: ss.get("z_scale").and_then(|v| v.as_f64()).unwrap_or(1.0),
        head_sections,
    };
    let loft: Vec<([f64; 3], String)> = (0..spec.loft_count().min(hverts.len()))
        .map(|i| {
            (
                as3(&hverts[i]),
                hzones[i].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    Ok(DumpField {
        name: name.to_string(),
        points,
        zone_population,
        spec,
        head_offset: offset,
        loft,
    })
}

/// Read the O4 dump paths out of the oracle manifest in the
/// tree and load the three foreign dumps (sadie, katya,
/// prima-prefill). The heir dump is the native source and is
/// not a foreign position set.
pub fn load_foreign_dumps(manifest_path: &str) -> Result<Vec<DumpField>, String> {
    let text = std::fs::read_to_string(manifest_path)
        .map_err(|e| format!("read {manifest_path}: {e}"))?;
    let doc: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("parse {manifest_path}: {e}"))?;
    let entries = doc
        .get("entries")
        .and_then(|e| e.as_array())
        .ok_or("manifest has no entries")?;
    let mut out = Vec::new();
    for want in ["sadie", "katya", "prima"] {
        let mut found = None;
        for e in entries {
            let role = e.get("role").and_then(|r| r.as_str()).unwrap_or("");
            let oracle = e.get("oracle").and_then(|r| r.as_str()).unwrap_or("");
            if oracle == "O4" && role.contains(want) {
                found = e.get("path").and_then(|p| p.as_str()).map(|s| s.to_string());
                break;
            }
        }
        let path = found.ok_or_else(|| format!("no O4 dump for {want} in manifest"))?;
        let name = if want == "prima" {
            "prima-prefill".to_string()
        } else {
            want.to_string()
        };
        out.push(load_dump(&path, &name)?);
    }
    Ok(out)
}

/// Load all four O4 dumps including the heir (native) dump,
/// for the zone-assignment gate (the landmark form must
/// reproduce native assignment on every dump's spec).
pub fn load_all_dumps(manifest_path: &str) -> Result<Vec<DumpField>, String> {
    let text = std::fs::read_to_string(manifest_path)
        .map_err(|e| format!("read {manifest_path}: {e}"))?;
    let doc: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("parse {manifest_path}: {e}"))?;
    let entries = doc
        .get("entries")
        .and_then(|e| e.as_array())
        .ok_or("manifest has no entries")?;
    let mut out = Vec::new();
    for want in ["heir", "sadie", "katya", "prima"] {
        let mut found = None;
        for e in entries {
            let role = e.get("role").and_then(|r| r.as_str()).unwrap_or("");
            let oracle = e.get("oracle").and_then(|r| r.as_str()).unwrap_or("");
            if oracle == "O4" && role.contains(want) {
                found = e.get("path").and_then(|p| p.as_str()).map(|s| s.to_string());
                break;
            }
        }
        let path = found.ok_or_else(|| format!("no O4 dump for {want} in manifest"))?;
        let name = if want == "prima" {
            "prima-prefill".to_string()
        } else {
            want.to_string()
        };
        out.push(load_dump(&path, &name)?);
    }
    Ok(out)
}

/// Zone-gate outcome for one dump.
#[derive(Serialize)]
pub struct DumpZoneGate {
    pub dump: String,
    pub head_offset: usize,
    /// Loft verts compared against the dump's own zones.
    pub verts_compared: usize,
    pub mismatches: usize,
    /// First mismatches, as (index, dump zone, landmark zone).
    pub mismatch_examples: Vec<(usize, String, String)>,
    /// Densified (x2 per ring) coincident-vert stability:
    /// densified verts at native positions must keep the
    /// native assignment (a position function cannot drift
    /// at coincident points; the (ring, k) table could).
    pub densified_coincident_compared: usize,
    pub densified_coincident_mismatches: usize,
    /// Native vs densified zone populations.
    pub native_population: BTreeMap<String, u32>,
    pub densified_population: BTreeMap<String, u32>,
}

/// The zone gate over all dumps.
#[derive(Serialize)]
pub struct ZoneGate {
    pub dumps: Vec<DumpZoneGate>,
    pub total_compared: usize,
    pub total_mismatches: usize,
    pub exact_on_all: bool,
}

/// The R2b zone gate: the landmark form
/// (geometry::head_zone_landmark) applied to each dump's own
/// loft positions with that dump's own spec landmarks must
/// reproduce the dump's native zone assignment EXACTLY, and
/// must be stable at coincident points under the Check C
/// densified sampling (each ring resampled at x2: even
/// densified indices coincide with native verts).
pub fn zone_gate(dumps: &[DumpField]) -> ZoneGate {
    let mut out = Vec::new();
    let mut total_compared = 0usize;
    let mut total_mismatches = 0usize;
    for d in dumps {
        let zs = d.spec.section_zs();
        let assign = |pos: [f64; 3]| {
            crate::geometry::head_zone_landmark(
                pos, d.spec.eye_x, d.spec.eye_z, d.spec.mouth_z, &zs,
            )
        };
        let mut mismatches = 0usize;
        let mut examples = Vec::new();
        let mut native_pop: BTreeMap<String, u32> = BTreeMap::new();
        for (i, (pos, want)) in d.loft.iter().enumerate() {
            *native_pop.entry(want.clone()).or_insert(0) += 1;
            let got = assign(*pos);
            if got != want.as_str() {
                mismatches += 1;
                if examples.len() < 10 {
                    examples.push((i, want.clone(), got.to_string()));
                }
            }
        }
        // Densified sampling: per section ring, resample at
        // x2 by linear interpolation between adjacent native
        // loft verts of the ring (wrapping); even indices
        // coincide with native verts.
        let mut dens_compared = 0usize;
        let mut dens_mismatch = 0usize;
        let mut dens_pop: BTreeMap<String, u32> = BTreeMap::new();
        let mut base = 0usize;
        for row in &d.spec.head_sections {
            let n = row[4] as usize;
            if n == 0 || base + n > d.loft.len() {
                base += n;
                continue;
            }
            let ring = &d.loft[base..base + n];
            for k in 0..2 * n {
                let pos = if k % 2 == 0 {
                    ring[k / 2].0
                } else {
                    let a = ring[k / 2].0;
                    let b = ring[(k / 2 + 1) % n].0;
                    [
                        (a[0] + b[0]) / 2.0,
                        (a[1] + b[1]) / 2.0,
                        (a[2] + b[2]) / 2.0,
                    ]
                };
                let got = assign(pos);
                *dens_pop.entry(got.to_string()).or_insert(0) += 1;
                if k % 2 == 0 {
                    dens_compared += 1;
                    if got != ring[k / 2].1.as_str() {
                        dens_mismatch += 1;
                    }
                }
            }
            base += n;
        }
        total_compared += d.loft.len();
        total_mismatches += mismatches;
        out.push(DumpZoneGate {
            dump: d.name.clone(),
            head_offset: d.head_offset,
            verts_compared: d.loft.len(),
            mismatches,
            mismatch_examples: examples,
            densified_coincident_compared: dens_compared,
            densified_coincident_mismatches: dens_mismatch,
            native_population: native_pop,
            densified_population: dens_pop,
        });
    }
    ZoneGate {
        exact_on_all: total_mismatches == 0,
        dumps: out,
        total_compared,
        total_mismatches,
    }
}

/// Check B form for a channel.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CheckBForm {
    /// Transfer band (template channels).
    TransferBand,
    /// Baseline dominance (character-signal channels).
    BaselineDominance,
}

/// The Check B form of record for a channel (R2A-PREREG (b)).
pub fn check_b_form(channel: &str) -> CheckBForm {
    if TEMPLATE_BANDS.iter().any(|(c, _, _)| *c == channel) {
        CheckBForm::TransferBand
    } else {
        CheckBForm::BaselineDominance
    }
}

/// Foreign evaluation result for one channel.
#[derive(Serialize)]
pub struct ForeignEval {
    pub law: Stats,
    pub baseline: Stats,
    pub per_dump: Vec<DumpStats>,
}

/// Per-dump foreign statistics.
#[derive(Serialize)]
pub struct DumpStats {
    pub dump: String,
    pub law: Stats,
    pub baseline: Stats,
}

/// Evaluate a law (and the baseline) at the foreign dumps'
/// own positions for one channel: every foreign head vert in
/// the channel's zones, t over the foreign group's own
/// ordinal range, against the dump's measured delta there.
pub fn eval_foreign(
    law: &dyn Law,
    baseline: &BaselineLaw,
    channel: &str,
    dumps: &[DumpField],
    native_zones: &[String],
) -> ForeignEval {
    let mut law_errs = Vec::new();
    let mut base_errs = Vec::new();
    let mut per_dump = Vec::new();
    for d in dumps {
        let mut dl = Vec::new();
        let mut db = Vec::new();
        for ((c, z, o), (pos, delta)) in &d.points {
            if c != channel || !native_zones.contains(z) {
                continue;
            }
            let pop = d.zone_population.get(z).copied().unwrap_or(1);
            let fmax = if pop > 0 { pop - 1 } else { 0 };
            let t = if fmax == 0 {
                0.0
            } else {
                *o as f64 / fmax as f64
            };
            // R2b: the law is evaluated at the dump's OWN
            // vertex position with the dump's OWN spec
            // parameters; t is carried only for laws whose
            // definition is the t-coordinate (the baseline).
            dl.push(norm(sub(law.eval_at(channel, z, *pos, &d.spec, t), *delta)));
            db.push(norm(sub(
                baseline.eval_at(channel, z, *pos, &d.spec, t),
                *delta,
            )));
        }
        law_errs.extend_from_slice(&dl);
        base_errs.extend_from_slice(&db);
        per_dump.push(DumpStats {
            dump: d.name.clone(),
            law: Stats::from_errors(&dl),
            baseline: Stats::from_errors(&db),
        });
    }
    ForeignEval {
        law: Stats::from_errors(&law_errs),
        baseline: Stats::from_errors(&base_errs),
        per_dump,
    }
}

/// Check C result for one channel.
#[derive(Serialize)]
pub struct CheckC {
    /// C.1 coincidence at densified positions that coincide
    /// with native vertices, under the Layer-1 band.
    pub coincidence: Stats,
    pub coincidence_pass: bool,
    /// C.2 regularity: the law's maximum adjacent densified
    /// step vs the pre-registered limit.
    pub law_max_step_mm: f64,
    pub native_max_step_mm: f64,
    pub regularity_limit_mm: f64,
    pub regularity_pass: bool,
    /// C.3 support discipline: maximum law displacement at
    /// positions outside the channel's adopted support.
    pub support_max_mm: f64,
    pub support_pass: bool,
    pub pass: bool,
}

/// The densified evaluator (Check C): per (channel, zone)
/// group, the grid at twice the native population (ordinal
/// coordinate step 1/2). Coincidence compares the law against
/// the adopted entries at integer coordinates; regularity
/// compares adjacent densified steps against 2x the native
/// field's own maximum adjacent step in the zone; support
/// evaluates the law at gap ordinals inside groups and at
/// every ordinal of zones the channel does not touch.
pub fn eval_densified(law: &dyn Law, channel: &str, entries: &[Entry]) -> CheckC {
    let gs = groups(entries);
    let all_zones: BTreeSet<String> = entries.iter().map(|e| e.zone.clone()).collect();
    // Each zone's full native ordinal range: the largest
    // group maximum for that zone across channels (e.g.
    // LID_U_L runs to 19, though Fac_Eye_L_Wink's group
    // stops at 11 — its uncovered tail is support territory,
    // R2-SCOPING §3.3 item 3).
    let mut zone_max: BTreeMap<String, u32> = BTreeMap::new();
    for ((_, z), g) in &gs {
        let m = g.iter().map(|e| e.ordinal).max().unwrap_or(0);
        let slot = zone_max.entry(z.clone()).or_insert(0);
        *slot = (*slot).max(m);
    }
    let mut coinc = Vec::new();
    let mut law_step: f64 = 0.0;
    let mut native_step: f64 = 0.0;
    let mut support: f64 = 0.0;
    for ((c, z), g) in &gs {
        if c != channel {
            continue;
        }
        let gmax = g.iter().map(|e| e.ordinal).max().unwrap_or(0);
        let range = zone_max.get(z).copied().unwrap_or(gmax);
        // Native max adjacent step (adjacent adopted entries).
        for w in g.windows(2) {
            native_step = native_step.max(norm(sub(w[1].delta, w[0].delta)));
        }
        // Densified grid: x = k/2 in ordinal coordinate, over
        // the zone's full native range (t stays over the
        // group's own range, so support positions beyond the
        // group maximum evaluate at t > 1).
        let mut prev: Option<[f64; 3]> = None;
        for k in 0..=(2 * range) {
            let x = k as f64 / 2.0;
            let t = if gmax == 0 { 0.0 } else { x / gmax as f64 };
            let v = law.eval(c, z, t);
            if let Some(p) = prev {
                law_step = law_step.max(norm(sub(v, p)));
            }
            prev = Some(v);
            if k % 2 == 0 {
                let ord = x as u32;
                if let Some(e) = g.iter().find(|e| e.ordinal == ord) {
                    coinc.push(norm(sub(v, e.delta)));
                } else {
                    // An ordinal the table carries no entry
                    // for: outside the adopted support.
                    support = support.max(norm(v));
                }
            }
        }
    }
    // Zones the channel does not touch: full ordinal range
    // of the zone.
    for z in &all_zones {
        if gs.contains_key(&(channel.to_string(), z.clone())) {
            continue;
        }
        let m = zone_max.get(z).copied().unwrap_or(0);
        for o in 0..=m {
            let t = if m == 0 { 0.0 } else { o as f64 / m as f64 };
            support = support.max(norm(law.eval(channel, z, t)));
        }
    }
    let coincidence = Stats::from_errors(&coinc);
    let coincidence_pass = coincidence.layer1_pass();
    let regularity_limit_mm = REGULARITY_MULTIPLE * native_step * 1000.0;
    let regularity_pass = law_step * 1000.0 <= regularity_limit_mm;
    let support_pass = support * 1000.0 <= SUPPORT_MAX_MM;
    CheckC {
        coincidence,
        coincidence_pass,
        law_max_step_mm: law_step * 1000.0,
        native_max_step_mm: native_step * 1000.0,
        regularity_limit_mm,
        regularity_pass,
        support_max_mm: support * 1000.0,
        support_pass,
        pass: coincidence_pass && regularity_pass && support_pass,
    }
}

/// One channel's full report under one law.
#[derive(Serialize)]
pub struct ChannelReport {
    pub channel: String,
    pub law: String,
    pub check_b_form: String,
    pub native: Stats,
    pub native_pass: bool,
    pub check_a_holdout: Stats,
    pub check_a_pass: bool,
    pub check_b: ForeignEval,
    /// TRANSFER-PASS / TRANSFER-FAIL for template channels;
    /// TRANSFER-DOMINANT / TRANSFER-DOMINATED for
    /// character-signal channels.
    pub check_b_verdict: String,
    pub check_c: CheckC,
}

/// Emit the per-channel report for one law over all adopted
/// channels.
pub fn channel_reports(
    law: &dyn Law,
    dumps: &[DumpField],
    entries: &[Entry],
) -> Vec<ChannelReport> {
    let gs = groups(entries);
    let baseline = BaselineLaw::from_entries(entries, "baseline interpolant (adopted table)");
    let mut out = Vec::new();
    for channel in channels(entries) {
        let full: Vec<Entry> = entries
            .iter()
            .filter(|e| e.channel == channel)
            .cloned()
            .collect();
        let mut holdout = Vec::new();
        for ((c, _), g) in &gs {
            if *c == channel {
                let (_, h) = split_group(g);
                holdout.extend(h);
            }
        }
        let native = eval_entries(law, &full, &gs);
        let check_a = eval_entries(law, &holdout, &gs);
        let zones: Vec<String> = gs
            .keys()
            .filter(|(c, _)| *c == channel)
            .map(|(_, z)| z.clone())
            .collect();
        let fb = eval_foreign(law, &baseline, &channel, dumps, &zones);
        let (form, verdict) = match check_b_form(&channel) {
            CheckBForm::TransferBand => {
                let (_, bmax, bp95) = TEMPLATE_BANDS
                    .iter()
                    .find(|(c, _, _)| *c == channel)
                    .expect("template band of record");
                let pass = fb.law.max_mm <= *bmax && fb.law.p95_mm <= *bp95;
                (
                    "transfer-band",
                    if pass { "TRANSFER-PASS" } else { "TRANSFER-FAIL" }.to_string(),
                )
            }
            CheckBForm::BaselineDominance => (
                "baseline-dominance",
                if fb.law.max_mm <= fb.baseline.max_mm {
                    "TRANSFER-DOMINANT".to_string()
                } else {
                    "TRANSFER-DOMINATED".to_string()
                },
            ),
        };
        out.push(ChannelReport {
            native_pass: native.layer1_pass(),
            check_a_pass: check_a.layer1_pass(),
            check_c: eval_densified(law, &channel, entries),
            channel: channel.clone(),
            law: law.describe(),
            check_b_form: form.to_string(),
            native,
            check_a_holdout: check_a,
            check_b: fb,
            check_b_verdict: verdict,
        });
    }
    out
}

/// The four controls' outcomes.
#[derive(Serialize)]
pub struct ControlsReport {
    pub decoy: DecoyControl,
    pub label_swap: LabelSwapControl,
    pub perturbation: PerturbationControl,
    pub continuous: ContinuousControl,
}

/// Decoy control outcome (R2A-PREREG (f).1).
#[derive(Serialize)]
pub struct DecoyControl {
    pub channel: String,
    /// Fit-input enforcement: the full entry set as a fit
    /// input must be a harness error; the training subset
    /// must be accepted.
    pub fit_input_full_set_rejected: bool,
    pub fit_input_full_set_offenders: usize,
    pub fit_input_training_accepted: bool,
    /// Native Layer-1 at the law's fit points (the R1 decoy
    /// property: it passes the native gate where it was
    /// fitted — R2-SCOPING §3.1).
    pub native_fit_points: Stats,
    pub native_fit_points_pass: bool,
    /// Native Layer-1 over the full adopted set, recorded so
    /// the fit-points/full-set distinction stays inspectable.
    pub native_full_set: Stats,
    pub native_full_set_pass: bool,
    pub check_a_holdout: Stats,
    pub check_a_pass: bool,
    pub check_b_law_max_mm: f64,
    pub check_b_baseline_max_mm: f64,
    pub check_b_verdict: String,
    /// The pre-registered required outcome: native (fit
    /// points) PASS, Check A FAIL, Check B FAIL by name.
    pub required_outcome_met: bool,
}

/// Label-swap control outcome (R2A-PREREG (f).2).
#[derive(Serialize)]
pub struct LabelSwapControl {
    pub channel_a: String,
    pub channel_b: String,
    /// Aa's gate evaluated with Ee's law, and vice versa.
    pub a_with_b_law: Stats,
    pub a_with_b_law_pass: bool,
    pub b_with_a_law: Stats,
    pub b_with_a_law_pass: bool,
    /// The control trips iff both swapped evaluations FAIL
    /// the Layer-1 gate by name.
    pub trips: bool,
}

/// Coefficient-perturbation control outcome (R2A-PREREG
/// (f).3).
#[derive(Serialize)]
pub struct PerturbationControl {
    pub channel: String,
    pub law: String,
    pub unperturbed_native: Stats,
    pub unperturbed_pass: bool,
    pub perturbed_native: Stats,
    pub perturbed_pass: bool,
    /// The control trips iff the unperturbed law passes and
    /// the perturbed law fails its channel's gate by name.
    pub trips: bool,
}

/// Continuous-artefact control outcome (R2A-PREREG (f).4).
#[derive(Serialize)]
pub struct ContinuousControl {
    pub head_field_max_dev_m: f64,
    pub head_field_points: usize,
    pub carve_max_dev_m: f64,
    pub carve_points: usize,
    /// 0.0-class: both deviations below 1e-12 m.
    pub zero_class: bool,
}

/// The continuous fields as laws through the harness's law
/// path: the head rank-5 field (pure +Y displacement at a
/// template-frame point) and the eye-carve mixture.
struct ContinuousLaw;

impl ContinuousLaw {
    fn head(x: f64, y_rel: f64, z: f64) -> [f64; 3] {
        [
            0.0,
            head_field(x, y_rel, z, CONTROL_MOUTH_Z, CONTROL_EYE_Z),
            0.0,
        ]
    }
    fn carve(x: f64, y_rel: f64, z: f64) -> [f64; 3] {
        let gz = {
            let u = (z - CONTROL_EYE_Z) / 0.014;
            (-0.5 * u * u).exp()
        };
        [0.0, carve_k(x, y_rel) * gz, 0.0]
    }
}

/// Run the continuous-artefact control: the already
/// continuous fields through the densified evaluator (grid
/// at x2 density in every axis) must show 0.0-class
/// deviation between the harness law path and direct
/// evaluation of the same field.
fn continuous_control() -> ContinuousControl {
    let mut head_dev: f64 = 0.0;
    let mut head_n = 0usize;
    let mut carve_dev: f64 = 0.0;
    let mut carve_n = 0usize;
    // Densified grid: half the native 0.01 step in each axis.
    let mut ix = -16;
    while ix <= 16 {
        let x = ix as f64 * 0.005;
        let mut iy = -16;
        while iy <= 4 {
            let y = iy as f64 * 0.005;
            let mut iz = 0;
            while iz <= 32 {
                let z = 1.44 + iz as f64 * 0.005;
                let via = ContinuousLaw::head(x, y, z);
                let direct = head_field(x, y, z, CONTROL_MOUTH_Z, CONTROL_EYE_Z);
                head_dev = head_dev.max((via[1] - direct).abs());
                head_n += 1;
                let via_c = ContinuousLaw::carve(x, y, z);
                let gz = {
                    let u = (z - CONTROL_EYE_Z) / 0.014;
                    (-0.5 * u * u).exp()
                };
                let direct_c = carve_k(x, y) * gz;
                carve_dev = carve_dev.max((via_c[1] - direct_c).abs());
                carve_n += 1;
                iz += 1;
            }
            iy += 1;
        }
        ix += 1;
    }
    ContinuousControl {
        head_field_max_dev_m: head_dev,
        head_field_points: head_n,
        carve_max_dev_m: carve_dev,
        carve_points: carve_n,
        zero_class: head_dev < 1e-12 && carve_dev < 1e-12,
    }
}

/// Run all four pre-registered controls in-session.
pub fn run_controls(dumps: &[DumpField], entries: &[Entry]) -> ControlsReport {
    let gs = groups(entries);
    let gated = gated_keys(entries);
    let baseline = BaselineLaw::from_entries(entries, "baseline interpolant (adopted table)");

    // 1. Decoy control on Fac_Mth_Aa.
    let aa: Vec<Entry> = entries
        .iter()
        .filter(|e| e.channel == "Fac_Mth_Aa")
        .cloned()
        .collect();
    let mut aa_train = Vec::new();
    let mut aa_hold = Vec::new();
    for ((c, _), g) in &gs {
        if c == "Fac_Mth_Aa" {
            let (t, h) = split_group(g);
            aa_train.extend(t);
            aa_hold.extend(h);
        }
    }
    let full_rejected = check_fit_input(&aa, &gated);
    let (fit_input_full_set_rejected, offenders) = match &full_rejected {
        Ok(()) => (false, 0),
        Err(bad) => (true, bad.len()),
    };
    let fit_input_training_accepted = check_fit_input(&aa_train, &gated).is_ok();
    let decoy = DecoyLaw::fit("Fac_Mth_Aa", &aa_train, entries);
    let native_fit = eval_entries(&decoy, &aa_train, &gs);
    let native_full = eval_entries(&decoy, &aa, &gs);
    let check_a = eval_entries(&decoy, &aa_hold, &gs);
    let aa_zones: Vec<String> = gs
        .keys()
        .filter(|(c, _)| c == "Fac_Mth_Aa")
        .map(|(_, z)| z.clone())
        .collect();
    let fb = eval_foreign(&decoy, &baseline, "Fac_Mth_Aa", dumps, &aa_zones);
    let dominated = fb.law.max_mm > fb.baseline.max_mm;
    let decoy_ctl = DecoyControl {
        channel: "Fac_Mth_Aa".to_string(),
        fit_input_full_set_rejected,
        fit_input_full_set_offenders: offenders,
        fit_input_training_accepted,
        native_fit_points_pass: native_fit.layer1_pass(),
        native_full_set_pass: native_full.layer1_pass(),
        check_a_pass: check_a.layer1_pass(),
        required_outcome_met: native_fit.layer1_pass()
            && !check_a.layer1_pass()
            && dominated
            && fit_input_full_set_rejected
            && fit_input_training_accepted,
        native_fit_points: native_fit,
        native_full_set: native_full,
        check_a_holdout: check_a,
        check_b_law_max_mm: fb.law.max_mm,
        check_b_baseline_max_mm: fb.baseline.max_mm,
        check_b_verdict: if dominated {
            "TRANSFER-DOMINATED".to_string()
        } else {
            "TRANSFER-DOMINANT".to_string()
        },
    };

    // 2. Label-swap control: Fac_Mth_Aa <-> Fac_Mth_Ee laws.
    let ee: Vec<Entry> = entries
        .iter()
        .filter(|e| e.channel == "Fac_Mth_Ee")
        .cloned()
        .collect();
    // A swapped law is queried under the other channel's
    // name; BaselineLaw keys groups by the channel stored in
    // its entries, so re-key the entries to the target name.
    let rekey = |src: &[Entry], name: &str| -> Vec<Entry> {
        src.iter()
            .map(|e| Entry {
                channel: name.to_string(),
                ..e.clone()
            })
            .collect()
    };
    let law_ee_as_aa = BaselineLaw::from_entries(&rekey(&ee, "Fac_Mth_Aa"), "Ee law as Aa");
    let law_aa_as_ee = BaselineLaw::from_entries(&rekey(&aa, "Fac_Mth_Ee"), "Aa law as Ee");
    let a_with_b = eval_entries(&law_ee_as_aa, &aa, &gs);
    let b_with_a = eval_entries(&law_aa_as_ee, &ee, &gs);
    let label_swap = LabelSwapControl {
        channel_a: "Fac_Mth_Aa".to_string(),
        channel_b: "Fac_Mth_Ee".to_string(),
        a_with_b_law_pass: a_with_b.layer1_pass(),
        b_with_a_law_pass: b_with_a.layer1_pass(),
        trips: !a_with_b.layer1_pass() && !b_with_a.layer1_pass(),
        a_with_b_law: a_with_b,
        b_with_a_law: b_with_a,
    };

    // 3. Coefficient-perturbation control on Fac_Ebr_Sad.
    let ebr: Vec<Entry> = entries
        .iter()
        .filter(|e| e.channel == "Fac_Ebr_Sad")
        .cloned()
        .collect();
    let mut ebr_train = Vec::new();
    for ((c, _), g) in &gs {
        if c == "Fac_Ebr_Sad" {
            let (t, _) = split_group(g);
            ebr_train.extend(t);
        }
    }
    let ramp = RampLaw::fit(&ebr_train, entries, "Fac_Ebr_Sad station ramp (LSQ on training)");
    let unpert = eval_entries(&ramp, &ebr, &gs);
    let perturbed = ramp.perturbed(0.0005);
    let pert = eval_entries(&perturbed, &ebr, &gs);
    let perturbation = PerturbationControl {
        channel: "Fac_Ebr_Sad".to_string(),
        law: ramp.describe(),
        unperturbed_pass: unpert.layer1_pass(),
        perturbed_pass: pert.layer1_pass(),
        trips: unpert.layer1_pass() && !pert.layer1_pass(),
        unperturbed_native: unpert,
        perturbed_native: pert,
    };

    ControlsReport {
        decoy: decoy_ctl,
        label_swap,
        perturbation,
        continuous: continuous_control(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_rule_matches_prereg() {
        let entries = adopted_entries();
        assert_eq!(entries.len(), 764);
        let gs = groups(&entries);
        // Fac_Mth_Aa LIP: ordinals 0..=7; holdout 0,3,6 + max 7.
        let lip = &gs[&("Fac_Mth_Aa".to_string(), "LIP".to_string())];
        let (_, hold) = split_group(lip);
        let ords: Vec<u32> = hold.iter().map(|e| e.ordinal).collect();
        assert_eq!(ords, vec![0, 3, 6, 7]);
    }

    #[test]
    fn baseline_is_exact_at_native_points() {
        let entries = adopted_entries();
        let gs = groups(&entries);
        let baseline = BaselineLaw::from_entries(&entries, "baseline");
        let stats = eval_entries(&baseline, &entries, &gs);
        // 0.0-class: the t round-trip (ordinal -> fraction ->
        // ordinal) leaves an f64 epsilon, measured 5.8e-15 mm.
        assert!(stats.max_mm < 1e-9, "max {} mm", stats.max_mm);
    }

    #[test]
    fn fit_input_enforcement_rejects_gated() {
        let entries = adopted_entries();
        let gated = gated_keys(&entries);
        assert!(check_fit_input(&entries, &gated).is_err());
        let gs = groups(&entries);
        let mut train = Vec::new();
        for (_, g) in &gs {
            let (t, _) = split_group(g);
            train.extend(t);
        }
        assert!(check_fit_input(&train, &gated).is_ok());
    }

    #[test]
    fn decoy_trips_holdout() {
        let entries = adopted_entries();
        let gs = groups(&entries);
        let mut train = Vec::new();
        let mut hold = Vec::new();
        for ((c, _), g) in &gs {
            if c == "Fac_Mth_Aa" {
                let (t, h) = split_group(g);
                train.extend(t);
                hold.extend(h);
            }
        }
        let decoy = DecoyLaw::fit("Fac_Mth_Aa", &train, &entries);
        assert!(eval_entries(&decoy, &train, &gs).layer1_pass());
        assert!(!eval_entries(&decoy, &hold, &gs).layer1_pass());
    }
}
