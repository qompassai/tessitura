//! R2b Lane 2 eye-family laws for Class M (Factory-Dialect
//! 22k Re-Derivation Programme, R2-SCOPING §4.3): the four
//! remaining eye channels — Fac_Eye_Angry, Fac_Eye_L_Open,
//! Fac_Eye_LowlidUp, Fac_Eye_L_Wink.
//!
//! Each law was fitted on the harness training subset ONLY
//! (the R2A-PREREG (a) split), with the form pre-registered
//! in the lane's fit script before fitting; coefficients are
//! frozen below as data of record (mirrored in
//! R2B-EYE-LAWS.json). Law inputs are rest position, spec
//! parameters, and construction topology only (DESIGN §2
//! clause 1): no ordinal, vertex ordinal, or zone population
//! enters any law; zone identity selects the segment. All
//! four channels are planar: dx = 0 is part of each law's
//! form (the tables' dx is identically zero as well).
//!
//! Native evaluation reconstructs the rest position from the
//! construction geometry: lash strips from the LASH_U /
//! LASH_D template tables (ribbon emission order, the right
//! strip emitting the stations in reverse — reconstruction
//! verified exact against the heir-b2 dump at 7e-18 m,
//! y included), lid zones from the native LID rest positions
//! frozen below (heir-b2 build_head output; rest-position
//! data, not delta data). Foreign evaluation (eval_at) reads
//! the dump's own position and its own spec directly — no
//! native reconstruction anywhere in that path (the R2b
//! Lane 1 evaluator fix).

use crate::fieldcheck::{DumpSpec, Law};
use crate::geometry::{LASH_D_TABLE, LASH_U_TABLE};
use crate::pilot_laws::{EYE_X, EYE_Z, RADIAL_SCALE};

/// Native z_scale of the heir construction (spec_scaled).
pub const Z_SCALE: f64 = 1.0;
/// Native eyeball_centre_y (heir spec_scaled, scaled frame).
pub const EYEBALL_CENTRE_Y: f64 = -0.040158;
/// Native eyeball_r (heir spec_scaled, scaled frame).
pub const EYEBALL_R: f64 = 0.012416;

/// Piecewise-linear interpolation of a position series at a
/// fractional index, extrapolating linearly past both ends
/// (the densified evaluator samples a partial-coverage group
/// beyond its own maximum — e.g. Wink's LID_U_L tail — where
/// the true positions of the uncovered verts are the series
/// points themselves).
fn interp3(series: &[[f64; 3]], x: f64) -> [f64; 3] {
    let n = series.len();
    if n == 0 {
        return [0.0; 3];
    }
    if n == 1 {
        return series[0];
    }
    let (lo, s) = if x <= 0.0 {
        (0usize, x)
    } else if x >= (n - 1) as f64 {
        (n - 2, x - (n - 2) as f64)
    } else {
        let l = x.floor() as usize;
        (l, x - l as f64)
    };
    let (a, b) = (series[lo], series[lo + 1]);
    [
        a[0] + s * (b[0] - a[0]),
        a[1] + s * (b[1] - a[1]),
        a[2] + s * (b[2] - a[2]),
    ]
}

/// Rest position of a lash vert at an integer emitted
/// ordinal: the ribbon construction (template station rel
/// the eye centre; the right strip emits the station pairs
/// in reverse order, x mirrored).
fn lash_pos_at(table: &[[f64; 3]; 22], zone: &str, ord: u32) -> [f64; 3] {
    let row = if zone.ends_with("_R") {
        let (j, e) = (ord / 2, ord % 2);
        (10 - j) * 2 + e
    } else {
        ord
    };
    let s = table[row as usize];
    let side = if zone.ends_with("_R") { -1.0 } else { 1.0 };
    [
        side * EYE_X + side * s[0] * RADIAL_SCALE,
        EYEBALL_CENTRE_Y + s[1] * RADIAL_SCALE,
        EYE_Z + s[2] * Z_SCALE,
    ]
}

/// Rest position of a lash vert at a fractional ordinal
/// coordinate (linear along the strip, as the densified
/// evaluator samples it).
fn lash_pos(table: &[[f64; 3]; 22], zone: &str, x_ord: f64) -> [f64; 3] {
    let series: Vec<[f64; 3]> = (0..22).map(|o| lash_pos_at(table, zone, o)).collect();
    interp3(&series, x_ord)
}

/// Native rest position of a point in an eye zone at
/// normalized ordinal fraction t over the group's own range
/// (group_max supplied by the caller, since partial-coverage
/// groups — Wink's LID_U_L — run over a shorter range than
/// the zone's position series).
fn native_pos(zone: &str, t: f64, group_max: u32) -> Option<[f64; 3]> {
    let x = t * group_max as f64;
    match zone {
        "LASH_U_L" | "LASH_U_R" => Some(lash_pos(&LASH_U_TABLE, zone, x)),
        "LASH_D_L" | "LASH_D_R" => Some(lash_pos(&LASH_D_TABLE, zone, x)),
        "LID_U_L" => Some(interp3(&LID_U_L_POS3, x)),
        "LID_U_R" => Some(interp3(&LID_U_R_POS3, x)),
        "LID_L_L" => Some(interp3(&LID_L_L_POS, x)),
        "LID_L_R" => Some(interp3(&LID_L_R_POS, x)),
        _ => None,
    }
}

const UP_ZONES: [&str; 4] = ["LID_U_L", "LID_U_R", "LASH_U_L", "LASH_U_R"];
const DOWN_ZONES: [&str; 4] = ["LID_L_L", "LID_L_R", "LASH_D_L", "LASH_D_R"];
/// Group maxima of the native groups (the t ranges).
const LID_MAX: u32 = 19;
const LASH_MAX: u32 = 21;
const LID_L_MAX: u32 = 3;

fn group_max(zone: &str) -> u32 {
    if zone.starts_with("LASH") {
        LASH_MAX
    } else if zone.starts_with("LID_L") {
        LID_L_MAX
    } else {
        LID_MAX
    }
}

// ---------------------------------------------------------------------
// Fac_Eye_Angry (§4.3): one segment over the four upper zones.
//
// Form (pre-registered in the lane fit script before
// fitting): dz = A + B * inner, dx = dy = 0, with
//   inner = exp(-(((|x| - MU)/SIG)^2) - (((z - EZ)/SIG)^2))
// — the Eye_Sad pilot's gaussian species. Fitted by
// nonlinear least squares on the 52 training entries;
// recovered the builder form A = -0.0024, B = -0.0036,
// MU = 0.006, SIG = 0.014 to f32 dust.

/// Frozen plateau of the Fac_Eye_Angry law (metres).
pub const ANGRY_A: f64 = -0.0023999999835156195;
/// Frozen gaussian amplitude of the Fac_Eye_Angry law.
pub const ANGRY_B: f64 = -0.0036000004211175145;
/// Frozen gaussian centre in |x| (metres).
pub const ANGRY_MU: f64 = 0.005999998465658599;
/// Frozen gaussian width (metres).
pub const ANGRY_SIG: f64 = 0.014000000325333085;

fn angry_dz(ax: f64, z: f64, ez: f64) -> f64 {
    let gx = (ax - ANGRY_MU) / ANGRY_SIG;
    let gz = (z - ez) / ANGRY_SIG;
    ANGRY_A + ANGRY_B * (-(gx * gx) - (gz * gz)).exp()
}

/// Position evaluation of the Fac_Eye_Angry law at one
/// rest position under one spec's eye_z (the R2d
/// build-path form; the harness foreign path delegates
/// here).
pub fn eye_angry_at(zone: &str, pos: [f64; 3], eye_z: f64) -> [f64; 3] {
    if !UP_ZONES.contains(&zone) {
        return [0.0; 3];
    }
    [0.0, 0.0, angry_dz(pos[0].abs(), pos[2], eye_z)]
}

/// The Fac_Eye_Angry law.
pub struct EyeAngryLaw;

impl Law for EyeAngryLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != "Fac_Eye_Angry" || !UP_ZONES.contains(&zone) {
            return [0.0; 3];
        }
        let Some(pos) = native_pos(zone, t, group_max(zone)) else {
            return [0.0; 3];
        };
        [0.0, 0.0, angry_dz(pos[0].abs(), pos[2], EYE_Z)]
    }
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        pos: [f64; 3],
        spec: &DumpSpec,
        _t: f64,
    ) -> [f64; 3] {
        if channel != "Fac_Eye_Angry" {
            return [0.0; 3];
        }
        eye_angry_at(zone, pos, spec.eye_z)
    }
    fn describe(&self) -> String {
        format!(
            "Fac_Eye_Angry law: dz = {ANGRY_A} + {ANGRY_B} * exp(-(((|x|-{ANGRY_MU})/{ANGRY_SIG})^2) - (((z-EZ)/{ANGRY_SIG})^2)) (upper-zone segment, nonlinear LSQ on training subset)"
        )
    }
}

// ---------------------------------------------------------------------
// The wf species shared by Fac_Eye_L_Open and
// Fac_Eye_LowlidUp: wf = exp(-(lx2/WX^2) - (((z-EZ)/WZ)^2))
// with lx2 = (|x| - EX)^2 — a gaussian falloff about the eye
// centre in strip-local coordinates. Each channel carries
// its own frozen widths (fitted independently; both
// recovered WX = 0.020, WZ = 0.024).

fn wf(ax: f64, z: f64, ex: f64, ez: f64, wx: f64, wz: f64) -> f64 {
    let lx = ax - ex;
    let gx = lx / wx;
    let gz = (z - ez) / wz;
    (-(gx * gx) - (gz * gz)).exp()
}

// ---------------------------------------------------------------------
// Fac_Eye_L_Open (§4.3): L zones only; two segments.
//
// Form (pre-registered): up segment (LID_U_L, LASH_U_L)
// dy = C1 * wf, dz = C2 * wf; down segment (LID_L_L,
// LASH_D_L) dy = 0, dz = C3 * wf; dx = 0 throughout.
// Fitted by nonlinear LSQ on the 42 training entries;
// recovered C1 = -0.0012, C2 = 0.0052, C3 = -0.0016,
// WX = 0.020, WZ = 0.024 to f32 dust.

/// Frozen up-segment dy coefficient of Fac_Eye_L_Open.
pub const OPEN_C1: f64 = -0.0012000000414315096;
/// Frozen up-segment dz coefficient of Fac_Eye_L_Open.
pub const OPEN_C2: f64 = 0.005200000006838245;
/// Frozen down-segment dz coefficient of Fac_Eye_L_Open.
pub const OPEN_C3: f64 = -0.001599999998654305;
/// Frozen wf x-width of Fac_Eye_L_Open (metres).
pub const OPEN_WX: f64 = 0.02000000008528502;
/// Frozen wf z-width of Fac_Eye_L_Open (metres).
pub const OPEN_WZ: f64 = 0.02400000026225835;

fn open_delta(zone: &str, pos: [f64; 3], ex: f64, ez: f64) -> [f64; 3] {
    let w = wf(pos[0].abs(), pos[2], ex, ez, OPEN_WX, OPEN_WZ);
    if UP_ZONES.contains(&zone) {
        [0.0, OPEN_C1 * w, OPEN_C2 * w]
    } else {
        [0.0, 0.0, OPEN_C3 * w]
    }
}

/// Position evaluation of the Fac_Eye_L_Open law at one
/// rest position under one spec's eye centre (the R2d
/// build-path form; the harness foreign path delegates
/// here).
pub fn eye_l_open_at(zone: &str, pos: [f64; 3], eye_x: f64, eye_z: f64) -> [f64; 3] {
    if !zone.ends_with("_L") {
        return [0.0; 3];
    }
    open_delta(zone, pos, eye_x, eye_z)
}

/// The Fac_Eye_L_Open law.
pub struct EyeLOpenLaw;

impl Law for EyeLOpenLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != "Fac_Eye_L_Open" || !zone.ends_with("_L") {
            return [0.0; 3];
        }
        let Some(pos) = native_pos(zone, t, group_max(zone)) else {
            return [0.0; 3];
        };
        open_delta(zone, pos, EYE_X, EYE_Z)
    }
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        pos: [f64; 3],
        spec: &DumpSpec,
        _t: f64,
    ) -> [f64; 3] {
        if channel != "Fac_Eye_L_Open" {
            return [0.0; 3];
        }
        eye_l_open_at(zone, pos, spec.eye_x, spec.eye_z)
    }
    fn describe(&self) -> String {
        format!(
            "Fac_Eye_L_Open law: up segment dy = {OPEN_C1}*wf, dz = {OPEN_C2}*wf; down segment dz = {OPEN_C3}*wf; wf widths ({OPEN_WX}, {OPEN_WZ}) (L zones, nonlinear LSQ on training subset)"
        )
    }
}

// ---------------------------------------------------------------------
// Fac_Eye_LowlidUp (§4.3): one segment over the four down
// zones (both sides).
//
// Form (pre-registered): dz = C * wf, dx = dy = 0. Fitted
// by nonlinear LSQ on the 32 training entries; recovered
// C = 0.0052, WX = 0.020, WZ = 0.024 to f32 dust.

/// Frozen dz coefficient of Fac_Eye_LowlidUp.
pub const LOWLID_C: f64 = 0.005199999986302835;
/// Frozen wf x-width of Fac_Eye_LowlidUp (metres).
pub const LOWLID_WX: f64 = 0.020000000242909977;
/// Frozen wf z-width of Fac_Eye_LowlidUp (metres).
pub const LOWLID_WZ: f64 = 0.023999999361729786;

/// Position evaluation of the Fac_Eye_LowlidUp law at
/// one rest position under one spec's eye centre (the
/// R2d build-path form; the harness foreign path
/// delegates here).
pub fn eye_lowlid_up_at(zone: &str, pos: [f64; 3], eye_x: f64, eye_z: f64) -> [f64; 3] {
    if !DOWN_ZONES.contains(&zone) {
        return [0.0; 3];
    }
    let w = wf(pos[0].abs(), pos[2], eye_x, eye_z, LOWLID_WX, LOWLID_WZ);
    [0.0, 0.0, LOWLID_C * w]
}

/// The Fac_Eye_LowlidUp law.
pub struct EyeLowlidUpLaw;

impl Law for EyeLowlidUpLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != "Fac_Eye_LowlidUp" || !DOWN_ZONES.contains(&zone) {
            return [0.0; 3];
        }
        let Some(pos) = native_pos(zone, t, group_max(zone)) else {
            return [0.0; 3];
        };
        let w = wf(pos[0].abs(), pos[2], EYE_X, EYE_Z, LOWLID_WX, LOWLID_WZ);
        [0.0, 0.0, LOWLID_C * w]
    }
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        pos: [f64; 3],
        spec: &DumpSpec,
        _t: f64,
    ) -> [f64; 3] {
        if channel != "Fac_Eye_LowlidUp" {
            return [0.0; 3];
        }
        eye_lowlid_up_at(zone, pos, spec.eye_x, spec.eye_z)
    }
    fn describe(&self) -> String {
        format!(
            "Fac_Eye_LowlidUp law: dz = {LOWLID_C} * wf, wf widths ({LOWLID_WX}, {LOWLID_WZ}) (down-zone segment, nonlinear LSQ on training subset)"
        )
    }
}

// ---------------------------------------------------------------------
// Fac_Eye_L_Wink (§4.3 + the R2-SCOPING §6 risk-2
// investigation): L zones only; three segments sharing one
// fx falloff and one spec-derived dome depth. The channel
// is the sculpted closed contour: each delta is the
// displacement TO a spec-derived target (the dome depth in
// y, the margin arc in z), weighted by a falloff — an
// absolute-target position law, which is why its matched-
// ordinal cross-dump spread (43.09 mm) exceeds its own
// table maximum: the delta carries the vert's own rest y.
//
// Form (pre-registered; confirmed by reproduction before
// fitting — the builders' form reproduces all four dumps'
// measured Wink fields at their own positions/specs to
// <= 2.9e-06 mm, and the LID_U_L 12-of-20 coverage is the
// form's own t_h clamp: h >= THR gives weight exactly 0):
//   fx = exp(-lx2/WFX^2), lx2 = (|x| - EX)^2
//   dome(spec) = eyeball_centre_y - eyeball_r + OFF
//   LASH_U_L: dy = (dome + AU - y) * fx
//             dz = (EZ - M0 + MQ*lx2 - z) * fx
//   LID_U_L:  h = max(0, z - EZ); th = clamp(1 - h/THR, 0, 1)
//             zt = EZ + h*(1 - DROP*th) - M0*th + MQ*lx2*th
//             dy = (dome - y) * th * fx
//             dz = (zt - z) * th * fx
//   down (LASH_D_L, LID_L_L):
//             dy = (dome + AD - y) * fx
//             dz = (EZ - D0 + DQ*lx2 - z) * fx
//   dx = 0 throughout.
// Fitted by nonlinear LSQ on the 37 training entries; all
// ten constants recovered the builder values to f32 dust
// (OFF -0.0018, AU -0.0008, AD +0.0010, WFX 0.024,
// M0 0.0105, MQ 0.004/0.016^2, THR 0.034, DROP 0.97,
// D0 0.0085, DQ 0.003/0.016^2).

/// Frozen dome offset of Fac_Eye_L_Wink (metres, added to
/// eyeball_centre_y - eyeball_r).
pub const WINK_OFF: f64 = -0.0018000000518483077;
/// Frozen LASH_U dome adjustment of Fac_Eye_L_Wink.
pub const WINK_AU: f64 = -0.0008000000029910408;
/// Frozen down-segment dome adjustment of Fac_Eye_L_Wink.
pub const WINK_AD: f64 = 0.0010000000689494976;
/// Frozen fx width of Fac_Eye_L_Wink (metres).
pub const WINK_WFX: f64 = 0.02399999957774793;
/// Frozen margin base of Fac_Eye_L_Wink (metres).
pub const WINK_M0: f64 = 0.010499999481983196;
/// Frozen margin quadratic of Fac_Eye_L_Wink (per m^2).
pub const WINK_MQ: f64 = 15.624997902967761;
/// Frozen t_h range of Fac_Eye_L_Wink (metres of h).
pub const WINK_THR: f64 = 0.03400000030824581;
/// Frozen t_h drop of Fac_Eye_L_Wink.
pub const WINK_DROP: f64 = 0.969999970814966;
/// Frozen down-target base of Fac_Eye_L_Wink (metres).
pub const WINK_D0: f64 = 0.008500000005260596;
/// Frozen down-target quadratic of Fac_Eye_L_Wink (per m^2).
pub const WINK_DQ: f64 = 11.718750022401359;
/// Wink's LID_U_L group maximum (partial coverage: the
/// group's own t range; the uncovered tail evaluates at its
/// true positions through the position series).
pub const WINK_LID_U_MAX: u32 = 11;

fn wink_delta(zone: &str, pos: [f64; 3], ex: f64, ez: f64, dome: f64) -> [f64; 3] {
    let lx = pos[0].abs() - ex;
    let fx = (-(lx * lx) / (WINK_WFX * WINK_WFX)).exp();
    let lx2 = lx * lx;
    match zone {
        "LASH_U_L" => [
            0.0,
            (dome + WINK_AU - pos[1]) * fx,
            (ez - WINK_M0 + WINK_MQ * lx2 - pos[2]) * fx,
        ],
        "LID_U_L" => {
            let h = (pos[2] - ez).max(0.0);
            let th = (1.0 - h / WINK_THR).clamp(0.0, 1.0);
            let zt = ez + h * (1.0 - WINK_DROP * th) - WINK_M0 * th + WINK_MQ * lx2 * th;
            let w = th * fx;
            [0.0, (dome - pos[1]) * w, (zt - pos[2]) * w]
        }
        "LASH_D_L" | "LID_L_L" => [
            0.0,
            (dome + WINK_AD - pos[1]) * fx,
            (ez - WINK_D0 + WINK_DQ * lx2 - pos[2]) * fx,
        ],
        _ => [0.0; 3],
    }
}

/// Position evaluation of the Fac_Eye_L_Wink law at one
/// rest position under one spec (the R2d build-path
/// form; the harness foreign path delegates here). The
/// dome depth is the spec's own:
/// eyeball_centre_y - eyeball_r + WINK_OFF.
pub fn eye_l_wink_at(
    zone: &str,
    pos: [f64; 3],
    eye_x: f64,
    eye_z: f64,
    eyeball_centre_y: f64,
    eyeball_r: f64,
) -> [f64; 3] {
    if !zone.ends_with("_L") {
        return [0.0; 3];
    }
    let dome = eyeball_centre_y - eyeball_r + WINK_OFF;
    wink_delta(zone, pos, eye_x, eye_z, dome)
}

/// The Fac_Eye_L_Wink law.
pub struct EyeLWinkLaw;

impl Law for EyeLWinkLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != "Fac_Eye_L_Wink" || !zone.ends_with("_L") {
            return [0.0; 3];
        }
        let gmax = if zone == "LID_U_L" {
            WINK_LID_U_MAX
        } else {
            group_max(zone)
        };
        let Some(pos) = native_pos(zone, t, gmax) else {
            return [0.0; 3];
        };
        let dome = EYEBALL_CENTRE_Y - EYEBALL_R + WINK_OFF;
        wink_delta(zone, pos, EYE_X, EYE_Z, dome)
    }
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        pos: [f64; 3],
        spec: &DumpSpec,
        _t: f64,
    ) -> [f64; 3] {
        if channel != "Fac_Eye_L_Wink" {
            return [0.0; 3];
        }
        eye_l_wink_at(
            zone,
            pos,
            spec.eye_x,
            spec.eye_z,
            spec.eyeball_centre_y,
            spec.eyeball_r,
        )
    }
    fn describe(&self) -> String {
        format!(
            "Fac_Eye_L_Wink law: sculpted-contour absolute-target form, fx width {WINK_WFX}, dome = eyeball_centre_y - eyeball_r + ({WINK_OFF}), M0 {WINK_M0}, MQ {WINK_MQ}, THR {WINK_THR}, DROP {WINK_DROP}, D0 {WINK_D0}, DQ {WINK_DQ}, AU {WINK_AU}, AD {WINK_AD} (L zones, nonlinear LSQ on training subset)"
        )
    }
}

// Native LID rest positions (heir-b2 dump build_head output;
// rest-position data, not delta data — these extend the
// pilot laws' (|x|, z) LID_U record with the y coordinate
// the Wink law's dome term reads).
pub const LID_U_L_POS3: [[f64; 3]; 20] = [
    [0.012962776236236095, -0.055225670337677, 1.5779999494552612],
    [0.025427401065826416, -0.049778252840042114, 1.5779999494552612],
    [0.03691486269235611, -0.044797249138355255, 1.5779999494552612],
    [0.046983711421489716, -0.039119742810726166, 1.5779999494552612],
    [0.012868157587945461, -0.05417690798640251, 1.590000033378601],
    [0.025241799652576447, -0.04983725771307945, 1.590000033378601],
    [0.03664541244506836, -0.04484076052904129, 1.590000033378601],
    [0.04664076492190361, -0.03882833570241928, 1.590000033378601],
    [0.012641072273254395, -0.053482990711927414, 1.6039999723434448],
    [0.02479635551571846, -0.050091031938791275, 1.6039999723434448],
    [0.03599872812628746, -0.04506359621882439, 1.6039999723434448],
    [0.04581769183278084, -0.03849320113658905, 1.6039999723434448],
    [0.012395063415169716, -0.051824234426021576, 1.6180000305175781],
    [0.0243137925863266, -0.0487905852496624, 1.6180000305175781],
    [0.03529815375804901, -0.04390741139650345, 1.6180000305175781],
    [0.011732731945812702, -0.04899466410279274, 1.6339999437332153],
    [0.023014580830931664, -0.046151451766490936, 1.6339999437332153],
    [0.03341199457645416, -0.04153507947921753, 1.6339999437332153],
    [0.010597306303679943, -0.04471399635076523, 1.649999976158142],
    [0.02078736387193203, -0.04211966320872307, 1.649999976158142],
];

pub const LID_U_R_POS3: [[f64; 3]; 20] = [
    [-0.046983711421489716, -0.039119742810726166, 1.5779999494552612],
    [-0.03691486269235611, -0.044797249138355255, 1.5779999494552612],
    [-0.025427401065826416, -0.049778252840042114, 1.5779999494552612],
    [-0.012962776236236095, -0.055225670337677, 1.5779999494552612],
    [-0.04664076492190361, -0.03882833570241928, 1.590000033378601],
    [-0.03664541244506836, -0.04484076052904129, 1.590000033378601],
    [-0.025241799652576447, -0.04983725771307945, 1.590000033378601],
    [-0.012868157587945461, -0.05417690798640251, 1.590000033378601],
    [-0.04581769183278084, -0.03849320113658905, 1.6039999723434448],
    [-0.03599872812628746, -0.04506359621882439, 1.6039999723434448],
    [-0.02479635551571846, -0.050091031938791275, 1.6039999723434448],
    [-0.012641072273254395, -0.053482990711927414, 1.6039999723434448],
    [-0.03529815375804901, -0.04390741139650345, 1.6180000305175781],
    [-0.0243137925863266, -0.0487905852496624, 1.6180000305175781],
    [-0.012395063415169716, -0.051824234426021576, 1.6180000305175781],
    [-0.03341199457645416, -0.04153507947921753, 1.6339999437332153],
    [-0.023014580830931664, -0.046151451766490936, 1.6339999437332153],
    [-0.011732731945812702, -0.04899466410279274, 1.6339999437332153],
    [-0.02078736387193203, -0.04211966320872307, 1.649999976158142],
    [-0.010597306303679943, -0.04471399635076523, 1.649999976158142],
];

pub const LID_L_L_POS: [[f64; 3]; 4] = [
    [0.01305739488452673, -0.057746753096580505, 1.5679999589920044],
    [0.025613002479076385, -0.05102357640862465, 1.5679999589920044],
    [0.03718431666493416, -0.04584553837776184, 1.5679999589920044],
    [0.04732665792107582, -0.0397937148809433, 1.5679999589920044],
];

pub const LID_L_R_POS: [[f64; 3]; 4] = [
    [-0.04732665792107582, -0.0397937148809433, 1.5679999589920044],
    [-0.03718431666493416, -0.04584553837776184, 1.5679999589920044],
    [-0.025613002479076385, -0.05102357640862465, 1.5679999589920044],
    [-0.01305739488452673, -0.057746753096580505, 1.5679999589920044],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angry_planarity_and_plateau() {
        let law = EyeAngryLaw;
        // Far corner of LID_U_L (ordinal 19): the gaussian is
        // dead, dz is the plateau A.
        let d = law.eval("Fac_Eye_Angry", "LID_U_L", 1.0);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[1], 0.0);
        assert!((d[2] - ANGRY_A).abs() < 1e-9, "dz {d:?}");
        // Down zones and other channels are outside the law.
        assert_eq!(law.eval("Fac_Eye_Angry", "LID_L_L", 0.5), [0.0; 3]);
        assert_eq!(law.eval("Fac_Eye_Sad", "LID_U_L", 0.5), [0.0; 3]);
    }

    #[test]
    fn open_segments_and_sides() {
        let law = EyeLOpenLaw;
        // Up segment at the first LASH_U_L vert: dy < 0, dz > 0.
        let d = law.eval("Fac_Eye_L_Open", "LASH_U_L", 0.0);
        assert_eq!(d[0], 0.0);
        assert!(d[1] < 0.0 && d[2] > 0.0, "d {d:?}");
        // Down segment is dz-only.
        let d = law.eval("Fac_Eye_L_Open", "LID_L_L", 0.0);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[1], 0.0);
        assert!(d[2] < 0.0, "d {d:?}");
        // The R side is the mirror channel's, not this law's.
        assert_eq!(law.eval("Fac_Eye_L_Open", "LASH_U_R", 0.0), [0.0; 3]);
    }

    #[test]
    fn lowlid_down_only() {
        let law = EyeLowlidUpLaw;
        let d = law.eval("Fac_Eye_LowlidUp", "LASH_D_R", 0.0);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[1], 0.0);
        assert!(d[2] > 0.0, "d {d:?}");
        assert_eq!(law.eval("Fac_Eye_LowlidUp", "LID_U_L", 0.5), [0.0; 3]);
    }

    #[test]
    fn wink_tail_is_exactly_zero() {
        let law = EyeLWinkLaw;
        // The uncovered LID_U_L tail (ordinals 12..19) sits at
        // h >= 0.040 > THR: the t_h clamp makes the law
        // exactly zero at the tail's own positions (densified
        // t over the group's own range, 11).
        for ord in 12..=19u32 {
            let d = law.eval("Fac_Eye_L_Wink", "LID_U_L", ord as f64 / 11.0);
            assert_eq!(d, [0.0; 3], "ord {ord}");
        }
        // Inside the covered range the fold is live.
        let d = law.eval("Fac_Eye_L_Wink", "LID_U_L", 0.0);
        assert!(d[1].abs() + d[2].abs() > 0.001, "d {d:?}");
        // R zones belong to the mirror channel.
        assert_eq!(law.eval("Fac_Eye_L_Wink", "LID_U_R", 0.0), [0.0; 3]);
    }
}
