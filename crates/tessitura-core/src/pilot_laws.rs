//! R2a Lane B pilot laws for Class M (Factory-Dialect 22k
//! Re-Derivation Programme, R2-SCOPING §4.1/§4.2/§4.3).
//!
//! Three laws, each fitted on the harness training subset ONLY
//! (the R2A-PREREG (a) split; holdout / foreign / densified
//! positions never entered a fit), with coefficients frozen
//! below as data of record (mirrored in R2A-PILOT-LAWS.json).
//! Law inputs are rest position and construction topology
//! parameters only (DESIGN §2 clause 1): no ring ordinal,
//! vertex ordinal, or zone population is a law input. Zone
//! identity selects the law segment; within a segment the law
//! is a function of position only.
//!
//! The harness `Law` interface hands a law (channel, zone, t)
//! with t the normalized ordinal fraction, so each law first
//! reconstructs the rest position of that point from the
//! construction geometry (the brow / lash template tables in
//! `geometry`, the native LID_U rest positions, the pupil fan
//! construction), then evaluates the position law. Position
//! reconstruction between native verts is linear along the
//! strip — the densified evaluator's sampling of the same
//! construction. The (x, z) reconstruction of the brow and
//! lash tables was verified exact (max err 7e-18 m) against
//! the heir-b2 dump's build_head positions in this lane's
//! session; the tables' y rule is surface-coupled (see the
//! geometry module note) and no pilot law uses y except the
//! pupil law's constant term.
//!
//! Native-construction constants of record (the heir spec in
//! scaled space, as carried by the O4 heir-b2 dump):
/// Scaled eye_x of the native construction (spec 0.0325 at
/// radial_scale 0.97); also the pupil fan centres' |x|.
pub const EYE_X: f64 = 0.031525;
/// radial_scale of the native construction.
pub const RADIAL_SCALE: f64 = 0.97;
/// eye_z of the native construction (spec parameter).
pub const EYE_Z: f64 = 1.578;

use crate::fieldcheck::{DumpSpec, Law};
use crate::geometry::{BROW_TABLE, LASH_U_TABLE};

/// Linear interpolation of a per-ordinal series at a
/// fractional ordinal coordinate, clamped at the ends.
fn interp_series(series: &[f64], x: f64) -> f64 {
    if series.is_empty() {
        return 0.0;
    }
    if x <= 0.0 {
        return series[0];
    }
    let last = series.len() - 1;
    if x >= last as f64 {
        return series[last];
    }
    let lo = x.floor() as usize;
    let s = x - lo as f64;
    series[lo] + s * (series[lo + 1] - series[lo])
}

/// Linear interpolation of a per-ordinal (|x|, z) series.
fn interp_pos(series: &[[f64; 2]], x: f64) -> [f64; 2] {
    [
        interp_series(&series.iter().map(|p| p[0]).collect::<Vec<_>>(), x),
        interp_series(&series.iter().map(|p| p[1]).collect::<Vec<_>>(), x),
    ]
}

// ---------------------------------------------------------------------
// Pilot 1 — Fac_Ebr_Sad (§4.1): the brow station law.
//
// Form (pre-registered in this lane before fitting): a station
// law over brow-local position — dz affine in the station's
// own along-position |x| (world rest position; the stations'
// (y, z) ride deterministically with it along the brow
// construction), dx = dy = 0, one segment over both brow
// zones. Fitted by linear least squares on the 22 training
// entries; recovered a = 0.0084, b = -0.2 to f32 dust.

/// Frozen intercept of the Fac_Ebr_Sad law (metres).
pub const EBR_SAD_A: f64 = 0.008399999974372203;
/// Frozen slope of the Fac_Ebr_Sad law (per metre of |x|).
pub const EBR_SAD_B: f64 = -0.1999999988121453;

/// Position evaluation of the Fac_Ebr_Sad law at one rest
/// position (the R2d build-path form): dz affine in |x|,
/// read directly off the position. The harness foreign
/// path (eval_at) delegates here, so the gated law and the
/// build-path law are one evaluation.
pub fn brow_sad_at(pos: [f64; 3]) -> [f64; 3] {
    [0.0, 0.0, EBR_SAD_A + EBR_SAD_B * pos[0].abs()]
}

/// The Fac_Ebr_Sad pilot law.
pub struct BrowSadLaw;

impl Law for BrowSadLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != "Fac_Ebr_Sad" || (zone != "BROW_L" && zone != "BROW_R") {
            return [0.0; 3];
        }
        // Rest position: the station template x at this
        // ordinal coordinate (both brow zones emit the table
        // in the same order), in world scaled space.
        let x_ord = t * 17.0;
        let s0 = interp_series(&BROW_TABLE.iter().map(|r| r[0]).collect::<Vec<_>>(), x_ord);
        let u = (EYE_X + s0 * RADIAL_SCALE).abs();
        [0.0, 0.0, EBR_SAD_A + EBR_SAD_B * u]
    }
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        pos: [f64; 3],
        _spec: &DumpSpec,
        _t: f64,
    ) -> [f64; 3] {
        // Foreign evaluation at the dump's own position: the
        // law is a function of |x| alone, read directly.
        if channel != "Fac_Ebr_Sad" || (zone != "BROW_L" && zone != "BROW_R") {
            return [0.0; 3];
        }
        brow_sad_at(pos)
    }
    fn describe(&self) -> String {
        format!(
            "Fac_Ebr_Sad pilot law: dz = {EBR_SAD_A} + {EBR_SAD_B} * |x| (station law over brow-local position, LSQ on training subset)"
        )
    }
}

// ---------------------------------------------------------------------
// Pilot 2 — Fac_Eye_Sad (§4.3): per-zone-segment laws over
// strip-local position coordinates, (y, z)-planar by form —
// the fit found dy identically zero in the table as well, so
// the law is dz-only: dx = dy = 0 is part of the law's form.
//
// Form (pre-registered in this lane before fitting): one
// segment over the four upper zones (LID_U_L/R, LASH_U_L/R —
// zone identity selects this segment), dz a gaussian falloff
// in position about the inner-eye centre point:
//   dz = A + B * exp(-(((|x| - MU) / SIG)^2)
//                    - (((z - EYE_Z) / SIG)^2))
// Fitted by nonlinear least squares on the 52 training
// entries; recovered A = 0.0015, B = -0.006, MU = 0.006,
// SIG = 0.014 to f32 dust.

/// Frozen plateau of the Fac_Eye_Sad law (metres).
pub const EYE_SAD_A: f64 = 0.0014999999946032;
/// Frozen gaussian amplitude of the Fac_Eye_Sad law (metres).
pub const EYE_SAD_B: f64 = -0.005999999989522786;
/// Frozen gaussian centre in |x| (metres).
pub const EYE_SAD_MU: f64 = 0.005999999792849973;
/// Frozen gaussian width (metres).
pub const EYE_SAD_SIG: f64 = 0.014000000153178725;

/// Native LID_U_L rest positions (|x|, z) per ordinal, from
/// the heir-b2 dump's build_head output (the native
/// construction's loft positions; rest-position data, not
/// delta data). Provenance: R2A-PILOT-LAWS.json.
pub const LID_U_L_POS: [[f64; 2]; 20] = [
    [0.012962776236236095, 1.5779999494552612],
    [0.025427401065826416, 1.5779999494552612],
    [0.03691486269235611, 1.5779999494552612],
    [0.046983711421489716, 1.5779999494552612],
    [0.012868157587945461, 1.5900000333786011],
    [0.025241799652576447, 1.5900000333786011],
    [0.036645412445068359, 1.5900000333786011],
    [0.04664076492190361, 1.5900000333786011],
    [0.012641072273254395, 1.6039999723434448],
    [0.02479635551571846, 1.6039999723434448],
    [0.03599872812628746, 1.6039999723434448],
    [0.045817691832780838, 1.6039999723434448],
    [0.012395063415169716, 1.6180000305175781],
    [0.024313792586326599, 1.6180000305175781],
    [0.035298153758049011, 1.6180000305175781],
    [0.011732731945812702, 1.6339999437332153],
    [0.023014580830931664, 1.6339999437332153],
    [0.033411994576454163, 1.6339999437332153],
    [0.010597306303679943, 1.6499999761581421],
    [0.02078736387193203, 1.6499999761581421],
];

/// Native LID_U_R rest positions (|x|, z) per ordinal; see
/// LID_U_L_POS.
pub const LID_U_R_POS: [[f64; 2]; 20] = [
    [0.046983711421489716, 1.5779999494552612],
    [0.03691486269235611, 1.5779999494552612],
    [0.025427401065826416, 1.5779999494552612],
    [0.012962776236236095, 1.5779999494552612],
    [0.04664076492190361, 1.5900000333786011],
    [0.036645412445068359, 1.5900000333786011],
    [0.025241799652576447, 1.5900000333786011],
    [0.012868157587945461, 1.5900000333786011],
    [0.045817691832780838, 1.6039999723434448],
    [0.03599872812628746, 1.6039999723434448],
    [0.02479635551571846, 1.6039999723434448],
    [0.012641072273254395, 1.6039999723434448],
    [0.035298153758049011, 1.6180000305175781],
    [0.024313792586326599, 1.6180000305175781],
    [0.012395063415169716, 1.6180000305175781],
    [0.033411994576454163, 1.6339999437332153],
    [0.023014580830931664, 1.6339999437332153],
    [0.011732731945812702, 1.6339999437332153],
    [0.02078736387193203, 1.6499999761581421],
    [0.010597306303679943, 1.6499999761581421],
];

/// The (|x|, z) rest position of a LASH_U vert at an integer
/// emitted ordinal. The right strip emits the template
/// stations in reverse order (the ribbon construction).
fn lash_u_pos(zone: &str, ord: u32) -> [f64; 2] {
    let row = if zone == "LASH_U_R" {
        let (j, e) = (ord / 2, ord % 2);
        (10 - j) * 2 + e
    } else {
        ord
    };
    let s = LASH_U_TABLE[row as usize];
    [(EYE_X + s[0] * RADIAL_SCALE).abs(), EYE_Z + s[2]]
}

/// Position evaluation of the Fac_Eye_Sad law at one rest
/// position under one spec's eye_z (the R2d build-path
/// form; the harness foreign path delegates here).
pub fn eye_sad_at(zone: &str, pos: [f64; 3], eye_z: f64) -> [f64; 3] {
    if !matches!(zone, "LID_U_L" | "LID_U_R" | "LASH_U_L" | "LASH_U_R") {
        return [0.0; 3];
    }
    let gx = (pos[0].abs() - EYE_SAD_MU) / EYE_SAD_SIG;
    let gz = (pos[2] - eye_z) / EYE_SAD_SIG;
    [0.0, 0.0, EYE_SAD_A + EYE_SAD_B * (-(gx * gx) - (gz * gz)).exp()]
}

/// The Fac_Eye_Sad pilot law.
pub struct EyeSadLaw;

impl EyeSadLaw {
    fn pos(&self, zone: &str, t: f64) -> Option<[f64; 2]> {
        match zone {
            "LASH_U_L" | "LASH_U_R" => {
                let x_ord = t * 21.0;
                let lo = x_ord.floor().clamp(0.0, 21.0) as u32;
                let hi = (lo + 1).min(21);
                let s = x_ord - lo as f64;
                let a = lash_u_pos(zone, lo);
                let b = lash_u_pos(zone, hi);
                Some([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])])
            }
            "LID_U_L" => Some(interp_pos(&LID_U_L_POS, t * 19.0)),
            "LID_U_R" => Some(interp_pos(&LID_U_R_POS, t * 19.0)),
            _ => None,
        }
    }
}

impl Law for EyeSadLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != "Fac_Eye_Sad" {
            return [0.0; 3];
        }
        let Some([ax, z]) = self.pos(zone, t) else {
            return [0.0; 3];
        };
        let gx = (ax - EYE_SAD_MU) / EYE_SAD_SIG;
        let gz = (z - EYE_Z) / EYE_SAD_SIG;
        [0.0, 0.0, EYE_SAD_A + EYE_SAD_B * (-(gx * gx) - (gz * gz)).exp()]
    }
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        pos: [f64; 3],
        spec: &DumpSpec,
        _t: f64,
    ) -> [f64; 3] {
        // Foreign evaluation at the dump's OWN position with
        // the dump's OWN spec eye_z (what its builder
        // evaluated). This is the R2b fix for the R2a
        // TRANSFER-FAIL of record: no native reconstruction
        // enters here.
        if channel != "Fac_Eye_Sad"
            || !matches!(zone, "LID_U_L" | "LID_U_R" | "LASH_U_L" | "LASH_U_R")
        {
            return [0.0; 3];
        }
        eye_sad_at(zone, pos, spec.eye_z)
    }
    fn describe(&self) -> String {
        format!(
            "Fac_Eye_Sad pilot law: dz = {EYE_SAD_A} + {EYE_SAD_B} * exp(-(((|x|-{EYE_SAD_MU})/{EYE_SAD_SIG})^2) - (((z-EYE_Z)/{EYE_SAD_SIG})^2)) (upper-zone segment, nonlinear LSQ on training subset)"
        )
    }
}

// ---------------------------------------------------------------------
// Pilot 3 — Fac_Pupil_Heart pupil ring (§4.2): polar species.
//
// Form PRE-REGISTERED in this lane before fitting: FOURIER
// ORDER 1 in the polar angle theta about the ring centre —
//   dx = r * (A1 cos th + B1 sin th)
//   dz = r * (A2 cos th + B2 sin th)
//   dy = D0 (constant)
// with (r, th) the rest position's polar coordinates about
// the fan centre of its eye (construction topology: centre +
// 14 ring verts per fan, two fans in the PUPIL zone). Fitted
// by linear least squares on the 19 training entries;
// recovered A1 = B2 = -0.88, B1 = A2 = 0 to f32 dust (a pure
// radial contraction), D0 = -8.8e-5 m.

/// Frozen Fourier coefficient A1 of the pupil law.
pub const PUPIL_A1: f64 = -0.879999984147468;
/// Frozen Fourier coefficient B1 of the pupil law.
pub const PUPIL_B1: f64 = -2.003260492449502e-09;
/// Frozen Fourier coefficient A2 of the pupil law.
pub const PUPIL_A2: f64 = 7.643725226481077e-10;
/// Frozen Fourier coefficient B2 of the pupil law.
pub const PUPIL_B2: f64 = -0.8799999924763672;
/// Frozen constant y term of the pupil law (metres).
pub const PUPIL_D0: f64 = -8.799821080174297e-05;
/// Pupil ring radius of the native construction (scaled
/// pupil_r; measured on the heir-b2 build_head output as the
/// centre-to-ring distance, 0.003686 m).
pub const PUPIL_R: f64 = 0.0036859996616840363;

/// Position evaluation of the Fac_Pupil_Heart pupil-ring
/// law at one rest position (the R2d build-path form):
/// polar coordinates about the fan centre of the vert's
/// own eye (centre at (+/-eye_x, eye_z) in the (x, z)
/// plane), the ring radius read from the position itself.
/// The harness foreign path (eval_at) delegates here.
pub fn pupil_heart_at(pos: [f64; 3], eye_x: f64, eye_z: f64) -> [f64; 3] {
    let cx = if pos[0] >= 0.0 { eye_x } else { -eye_x };
    let dx = pos[0] - cx;
    let dz = pos[2] - eye_z;
    let r = (dx * dx + dz * dz).sqrt();
    if r == 0.0 {
        return [0.0, PUPIL_D0, 0.0];
    }
    let (c, s) = (dx / r, dz / r);
    [
        r * (PUPIL_A1 * c + PUPIL_B1 * s),
        PUPIL_D0,
        r * (PUPIL_A2 * c + PUPIL_B2 * s),
    ]
}

/// The Fac_Pupil_Heart pupil-ring pilot law. (The heart-ring
/// half of the channel is already law — anchor − rest in
/// compute_morphs — and is not touched.)
pub struct PupilHeartLaw;

impl Law for PupilHeartLaw {
    fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
        if channel != "Fac_Pupil_Heart" || zone != "PUPIL" {
            return [0.0; 3];
        }
        // Rest position in the fan construction: ordinal
        // coordinate x over the two fans (centre + 14 ring
        // verts each). l is the within-fan coordinate.
        let x_ord = t * 29.0;
        let l = if x_ord < 15.0 { x_ord } else { x_ord - 15.0 };
        if l <= 0.0 {
            return [0.0, PUPIL_D0, 0.0];
        }
        let (r, th) = if l < 1.0 {
            // Between the fan centre and the first ring vert:
            // the radial segment at angle 0.
            (PUPIL_R * l, 0.0)
        } else {
            (PUPIL_R, (l - 1.0) * std::f64::consts::TAU / 14.0)
        };
        [
            r * (PUPIL_A1 * th.cos() + PUPIL_B1 * th.sin()),
            PUPIL_D0,
            r * (PUPIL_A2 * th.cos() + PUPIL_B2 * th.sin()),
        ]
    }
    fn eval_at(
        &self,
        channel: &str,
        zone: &str,
        pos: [f64; 3],
        spec: &DumpSpec,
        _t: f64,
    ) -> [f64; 3] {
        // Foreign evaluation at the dump's own position: the
        // polar coordinates are taken about the dump's own
        // fan centre (±spec eye_x, spec eye_z) in the (x, z)
        // plane, with the dump's own ring radius in the
        // position itself.
        if channel != "Fac_Pupil_Heart" || zone != "PUPIL" {
            return [0.0; 3];
        }
        pupil_heart_at(pos, spec.eye_x, spec.eye_z)
    }
    fn describe(&self) -> String {
        format!(
            "Fac_Pupil_Heart pupil-ring pilot law: Fourier order 1 in polar angle about the ring centre (A1={PUPIL_A1}, B1={PUPIL_B1}, A2={PUPIL_A2}, B2={PUPIL_B2}, D0={PUPIL_D0}), LSQ on training subset"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brow_law_endpoints() {
        let law = BrowSadLaw;
        // Station 0 (|x| = 0.011): dz = 0.0062; station 8
        // (|x| = 0.052): dz = -0.002 (the table's own ends).
        let d0 = law.eval("Fac_Ebr_Sad", "BROW_L", 0.0);
        assert!((d0[2] - 0.0062).abs() < 1e-6, "dz {d0:?}");
        let d8 = law.eval("Fac_Ebr_Sad", "BROW_R", 1.0);
        assert!((d8[2] + 0.002).abs() < 1e-6, "dz {d8:?}");
        assert_eq!(law.eval("Fac_Ebr_Sad", "LID_U_L", 0.5), [0.0; 3]);
    }

    #[test]
    fn eye_law_plateau_and_planarity() {
        let law = EyeSadLaw;
        // LID_U_L ordinal 19 sits far outside the gaussian:
        // dz is the plateau A.
        let d = law.eval("Fac_Eye_Sad", "LID_U_L", 1.0);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[1], 0.0);
        assert!((d[2] - EYE_SAD_A).abs() < 1e-9, "dz {d:?}");
        assert_eq!(law.eval("Fac_Eye_Sad", "BROW_L", 0.5), [0.0; 3]);
        assert_eq!(law.eval("Fac_Mth_Aa", "LID_U_L", 0.5), [0.0; 3]);
    }

    #[test]
    fn pupil_law_angle_zero_and_centre() {
        let law = PupilHeartLaw;
        // Centre vert: (0, D0, 0).
        assert_eq!(law.eval("Fac_Pupil_Heart", "PUPIL", 0.0), [0.0, PUPIL_D0, 0.0]);
        // First ring vert (t = 1/29, angle 0): dx = R * A1.
        let d = law.eval("Fac_Pupil_Heart", "PUPIL", 1.0 / 29.0);
        assert!((d[0] - PUPIL_R * PUPIL_A1).abs() < 1e-12, "dx {d:?}");
        assert!((d[0] + 0.0032437).abs() < 1e-6, "dx {d:?}");
        assert_eq!(law.eval("Fac_Pupil_Heart", "HEART", 0.5), [0.0; 3]);
    }
}
