//! R2c Lane 1 mouth-family laws for Class M (Factory-Dialect
//! 22k Re-Derivation Programme, R2-SCOPING §4.4): the ten full
//! viseme channels (Fac_Mth_Aa/Ee/Ii/Oo/Uu/Talk/Laugh/Shout/
//! Open/Triangle, 29 entries each) and Fac_Mth_Smile (20
//! entries, partial support), fitted JOINTLY as one law family.
//! R2c Lane 2 adds the four sparse channels Fac_Mth_L_Up/
//! Down/In/Out (10 entries each) and their mirrors
//! Fac_Mth_R_{Up,Down,In,Out}: a side-gated cf ramp whose
//! support {side * x > 0.006} is position-defined (the
//! reproduce-first diagnostic in R2C-LANE-2-REPORT.md:
//! the verbatim builder form reproduces all four dumps
//! over every mouth-zone vert to <= 1.5e-07 mm, the
//! measured support is exactly the position set on each
//! dump's own sampling -- 10 points on heir/katya, 9 on
//! sadie/prima-prefill -- and the ramp is live at
//! non-native positions inside the set).
//!
//! The shared family form (pre-registered in the lane fit
//! script before fitting; hypothesis from the reference
//! builders' compute_morphs mouth block, confirmed by the
//! reproduce-first diagnostic: the verbatim builder form
//! reproduces all four dumps' measured fields for all eleven
//! channels at their own positions/specs to <= 3.6e-07 mm):
//!
//!   cf    = sstep(0.006, 0.016, |x|)   (corner falloff)
//!   sgn   = +1 if x > 0 else -1
//!   upper = z > mouth_z   (the evaluating spec's mouth_z)
//!   S     = zone scale: LIP 1.0, MOUTH_IN 0.55, TEETH 0.25
//!           (mouth-construction constants, shared across the
//!           family -- part of the form, not fit outputs)
//!   dx = S * sgn * cf * PX
//!   dy = S * (Y0 + Y1 * cf)
//!   dz = S * (U0 + U1 * cf) if upper, else S * (L0 + L1 * cf)
//!
//! Per-channel coefficients (PX, Y0, Y1, U0, U1, L0, L1) were
//! fitted by linear least squares on the harness training
//! subset ONLY (R2A-PREREG (a) split) and are frozen below as
//! data of record (mirrored in R2C-MOUTH-LAWS.json). Every
//! channel's fit recovered the builders' constants to f32
//! dust (max deviation 2.7e-10) -- the hero rule 4
//! cross-check. Law inputs are rest position and spec
//! parameters only (DESIGN §2 clause 1): no ordinal, vertex
//! ordinal, or zone population enters any law; zone identity
//! selects the segment scale.
//!
//! Native evaluation reconstructs the rest position from the
//! native position series frozen below (heir-b2 dump
//! build_head output; rest-position data, not delta data),
//! linear along the series between native verts (the
//! densified evaluator's sampling of the same construction).
//! Foreign evaluation (eval_at) reads the dump's own position
//! and its own spec mouth_z directly.

use crate::fieldcheck::{DumpSpec, Law};

/// Native mouth_z of the heir construction (spec_scaled).
pub const MOUTH_Z: f64 = 1.514;

/// The builders' corner-falloff smoothstep, edges in metres
/// (shared family constants of the form).
fn sstep(a: f64, b: f64, x: f64) -> f64 {
    if x <= a {
        return 0.0;
    }
    if x >= b {
        return 1.0;
    }
    let t = (x - a) / (b - a);
    t * t * (3.0 - 2.0 * t)
}

/// Zone scale of the mouth construction (shared family
/// constants): LIP 1.0, MOUTH_IN 0.55, TEETH 0.25.
fn zone_scale(zone: &str) -> Option<f64> {
    match zone {
        "LIP" => Some(1.0),
        "MOUTH_IN" => Some(0.55),
        "TEETH" => Some(0.25),
        _ => None,
    }
}

/// Group maxima of the native groups (the t ranges; every
/// channel of the family, Smile included, reaches its zone's
/// maximum ordinal -- Smile's partial support is interior
/// gaps, not a shortened range).
fn group_max(zone: &str) -> u32 {
    match zone {
        "LIP" => 7,
        "MOUTH_IN" => 12,
        "TEETH" => 7,
        _ => 0,
    }
}

/// Piecewise-linear interpolation of a position series at a
/// fractional index, extrapolating linearly past both ends
/// (the eye_laws precedent).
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

/// Native rest position of a point in a mouth zone at
/// normalized ordinal fraction t over the group's own range.
fn native_pos(zone: &str, t: f64) -> Option<[f64; 3]> {
    let x = t * group_max(zone) as f64;
    match zone {
        "LIP" => Some(interp3(&LIP_POS3, x)),
        "MOUTH_IN" => Some(interp3(&MOUTH_IN_POS3, x)),
        "TEETH" => Some(interp3(&TEETH_POS3, x)),
        _ => None,
    }
}

/// One channel's frozen coefficients of the shared family
/// form (metres).
#[derive(Clone, Copy)]
pub struct MouthCoef {
    /// dx corner coefficient (times sgn * cf * S).
    pub px: f64,
    /// dy constant term (times S).
    pub y0: f64,
    /// dy corner term (times cf * S).
    pub y1: f64,
    /// dz upper constant term (times S).
    pub u0: f64,
    /// dz upper corner term (times cf * S).
    pub u1: f64,
    /// dz lower constant term (times S).
    pub l0: f64,
    /// dz lower corner term (times cf * S).
    pub l1: f64,
}

/// The shared family form at one rest position, under one
/// spec's mouth_z.
fn mouth_delta(c: &MouthCoef, zone: &str, pos: [f64; 3], mouth_z: f64) -> [f64; 3] {
    let Some(s) = zone_scale(zone) else {
        return [0.0; 3];
    };
    let cf = sstep(0.006, 0.016, pos[0].abs());
    let sgn = if pos[0] > 0.0 { 1.0 } else { -1.0 };
    let dz = if pos[2] > mouth_z {
        c.u0 + c.u1 * cf
    } else {
        c.l0 + c.l1 * cf
    };
    [s * sgn * cf * c.px, s * (c.y0 + c.y1 * cf), s * dz]
}

/// Frozen coefficients of Fac_Mth_Aa (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const AA: MouthCoef = MouthCoef {
    px: 0.0,
    y0: 0.0,
    y1: 0.0,
    u0: 0.0025999998994881888,
    u1: 1.8478880387491894e-10,
    l0: -0.009200000095119034,
    l1: 0.004140000266630127,
};

/// Frozen coefficients of Fac_Mth_Ee (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const EE: MouthCoef = MouthCoef {
    px: 0.0038000000622595504,
    y0: 0.0,
    y1: 0.0,
    u0: 0.00199999998740504,
    u1: 1.8478880264349896e-10,
    l0: -0.002000000037838755,
    l1: -6.493630503104364e-11,
};

/// Frozen coefficients of Fac_Mth_Ii (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const II: MouthCoef = MouthCoef {
    px: 0.005799999977047896,
    y0: 0.0012000000432819213,
    y1: 1.7652721505828928e-11,
    u0: 0.001200000035478969,
    u1: 3.695776059307194e-11,
    l0: -0.0012000000455657123,
    l1: -1.2987261223049162e-11,
};

/// Frozen coefficients of Fac_Mth_Oo (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const OO: MouthCoef = MouthCoef {
    px: -0.002000000050598593,
    y0: -0.004999999943101373,
    y1: 7.061088494192644e-11,
    u0: 0.0034000000665939858,
    u1: -3.6957760356913784e-11,
    l0: -0.0034000000565072444,
    l1: 1.2987257970442645e-11,
};

/// Frozen coefficients of Fac_Mth_Uu (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const UU: MouthCoef = MouthCoef {
    px: -0.0038000000622595504,
    y0: -0.00419999982281329,
    y1: -3.530544319073746e-11,
    u0: 0.0017999999475621182,
    u1: 3.695776055393711e-11,
    l0: -0.0017999999576488617,
    l1: -1.2987261439889597e-11,
};

/// Frozen coefficients of Fac_Mth_Talk (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const TALK: MouthCoef = MouthCoef {
    px: 0.0026000000195193886,
    y0: 0.0,
    y1: 0.0,
    u0: 0.0014299999887212131,
    u1: -7.391552105863857e-11,
    l0: -0.005059999970209331,
    l1: 0.002276999944984539,
};

/// Frozen coefficients of Fac_Mth_Laugh (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const LAUGH: MouthCoef = MouthCoef {
    px: 0.004800000163344857,
    y0: 0.0,
    y1: 0.0,
    u0: 0.002999999983041088,
    u1: 7.391551892336071e-11,
    l0: -0.012000000004607311,
    l1: 0.00860000000373948,
};

/// Frozen coefficients of Fac_Mth_Shout (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const SHOUT: MouthCoef = MouthCoef {
    px: 0.003000000007743333,
    y0: 0.0,
    y1: 0.0,
    u0: 0.004199999807207386,
    u1: 7.391551897982843e-11,
    l0: -0.013500000121552704,
    l1: -2.597452235936215e-10,
};

/// Frozen coefficients of Fac_Mth_Open (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const OPEN: MouthCoef = MouthCoef {
    px: 0.0,
    y0: 0.0,
    y1: 0.0,
    u0: 0.0019999999874050394,
    u1: 1.8478880373274864e-10,
    l0: -0.006800000130044272,
    l1: 0.002720000191064392,
};

/// Frozen coefficients of Fac_Mth_Triangle (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const TRIANGLE: MouthCoef = MouthCoef {
    px: 0.0,
    y0: -0.0022000000329498856,
    y1: 0.002200000035687703,
    u0: 3.422783147257562e-13,
    u1: -0.00420000004729171,
    l0: -8.949846072581202e-12,
    l1: -0.00419999985117473,
};

/// Frozen coefficients of Fac_Mth_Smile (linear LSQ on the training
/// subset; builder constants recovered to f32 dust).
pub const SMILE: MouthCoef = MouthCoef {
    px: 0.002799999926329956,
    y0: 0.0,
    y1: 0.0,
    u0: 4.546926769489266e-12,
    u1: 0.004599999958639608,
    l0: -4.9841670101482046e-11,
    l1: 0.004600000125683242,
};

macro_rules! mouth_law {
    ($name:ident, $ch:expr, $coef:expr) => {
        /// One channel of the joint mouth family (see the
        /// module documentation for the shared form).
        pub struct $name;

        impl Law for $name {
            fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
                if channel != $ch {
                    return [0.0; 3];
                }
                let Some(pos) = native_pos(zone, t) else {
                    return [0.0; 3];
                };
                mouth_delta(&$coef, zone, pos, MOUTH_Z)
            }
            fn eval_at(
                &self,
                channel: &str,
                zone: &str,
                pos: [f64; 3],
                spec: &DumpSpec,
                _t: f64,
            ) -> [f64; 3] {
                if channel != $ch {
                    return [0.0; 3];
                }
                mouth_delta(&$coef, zone, pos, spec.mouth_z)
            }
            fn describe(&self) -> String {
                let c = $coef;
                format!(
                    "{} mouth-family law: dx = S*sgn*cf*({}), dy = S*({} + {}*cf), dz = S*(upper ? {} + {}*cf : {} + {}*cf), cf = sstep(0.006, 0.016, |x|), S = zone scale (LIP 1.0 / MOUTH_IN 0.55 / TEETH 0.25) (linear LSQ on training subset)",
                    $ch, c.px, c.y0, c.y1, c.u0, c.u1, c.l0, c.l1
                )
            }
        }
    };
}
mouth_law!(MthAaLaw, "Fac_Mth_Aa", AA);mouth_law!(MthEeLaw, "Fac_Mth_Ee", EE);mouth_law!(MthIiLaw, "Fac_Mth_Ii", II);mouth_law!(MthOoLaw, "Fac_Mth_Oo", OO);mouth_law!(MthUuLaw, "Fac_Mth_Uu", UU);mouth_law!(MthTalkLaw, "Fac_Mth_Talk", TALK);mouth_law!(MthLaughLaw, "Fac_Mth_Laugh", LAUGH);mouth_law!(MthShoutLaw, "Fac_Mth_Shout", SHOUT);mouth_law!(MthOpenLaw, "Fac_Mth_Open", OPEN);mouth_law!(MthTriangleLaw, "Fac_Mth_Triangle", TRIANGLE);mouth_law!(MthSmileLaw, "Fac_Mth_Smile", SMILE);

/// One sparse channel's frozen coefficients: the cf-ramp
/// gains of the side-gated form (metres).
#[derive(Clone, Copy)]
pub struct SparseCoef {
    /// dx ramp gain (times S * cf * gate).
    pub cx: f64,
    /// dz ramp gain (times S * cf * gate).
    pub cz: f64,
}

/// The sparse side-gated form at one rest position: the
/// builders' corner block, verbatim in structure -- the
/// channel acts only on the `side` half of the mouth
/// (gate: side * x > 0.006, a position predicate), with the
/// shared corner falloff cf and zone scale S. The support
/// {side * x > 0.006} is position-defined: on the heir
/// sampling it holds 10 verts, on sadie/prima-prefill 9
/// different ones, and the form carries its full ramp at
/// non-native positions inside the set (Lane 2 diagnostic,
/// diag_results.json) -- the adopted table's 10 points are
/// the native sampling of this law, not a point set.
fn sparse_delta(c: &SparseCoef, zone: &str, pos: [f64; 3], side: f64) -> [f64; 3] {
    let Some(s) = zone_scale(zone) else {
        return [0.0; 3];
    };
    if side * pos[0] <= 0.006 {
        return [0.0; 3];
    }
    let k = s * sstep(0.006, 0.016, pos[0].abs());
    [k * c.cx, 0.0, k * c.cz]
}

/// Frozen coefficients of Fac_Mth_L_Up (linear LSQ on the training
/// subset, 5 entries; builder constant
/// recovered to 1.452e-10 m -- hero
/// rule 4 cross-check).
pub const L_UP: SparseCoef = SparseCoef {
    cx: -0.0,
    cz: 0.004199999854768774,
};

/// Frozen coefficients of Fac_Mth_L_Down (linear LSQ on the training
/// subset, 5 entries; builder constant
/// recovered to 1.452e-10 m -- hero
/// rule 4 cross-check).
pub const L_DOWN: SparseCoef = SparseCoef {
    cx: -0.0,
    cz: -0.004199999854768774,
};

/// Frozen coefficients of Fac_Mth_L_In (linear LSQ on the training
/// subset, 5 entries; builder constant
/// recovered to 4.090e-11 m -- hero
/// rule 4 cross-check).
pub const L_IN: SparseCoef = SparseCoef {
    cx: -0.003400000040901954,
    cz: -0.0,
};

/// Frozen coefficients of Fac_Mth_L_Out (linear LSQ on the training
/// subset, 5 entries; builder constant
/// recovered to 4.090e-11 m -- hero
/// rule 4 cross-check).
pub const L_OUT: SparseCoef = SparseCoef {
    cx: 0.003400000040901954,
    cz: -0.0,
};

/// Frozen coefficients of Fac_Mth_R_Up: DERIVED-BY-RELATION -- the
/// position mirror of Fac_Mth_L_Up (dz carried, dx negated),
/// stated here as data so the relation is checkable in the
/// law set itself; the measured mirror identity on all four
/// dumps is exact 0.0 (Lane 2 diagnostic Q5).
pub const R_UP: SparseCoef = SparseCoef {
    cx: 0.0,
    cz: 0.004199999854768774,
};

/// Frozen coefficients of Fac_Mth_R_Down: DERIVED-BY-RELATION -- the
/// position mirror of Fac_Mth_L_Down (dz carried, dx negated),
/// stated here as data so the relation is checkable in the
/// law set itself; the measured mirror identity on all four
/// dumps is exact 0.0 (Lane 2 diagnostic Q5).
pub const R_DOWN: SparseCoef = SparseCoef {
    cx: 0.0,
    cz: -0.004199999854768774,
};

/// Frozen coefficients of Fac_Mth_R_In: DERIVED-BY-RELATION -- the
/// position mirror of Fac_Mth_L_In (dz carried, dx negated),
/// stated here as data so the relation is checkable in the
/// law set itself; the measured mirror identity on all four
/// dumps is exact 0.0 (Lane 2 diagnostic Q5).
pub const R_IN: SparseCoef = SparseCoef {
    cx: 0.003400000040901954,
    cz: -0.0,
};

/// Frozen coefficients of Fac_Mth_R_Out: DERIVED-BY-RELATION -- the
/// position mirror of Fac_Mth_L_Out (dz carried, dx negated),
/// stated here as data so the relation is checkable in the
/// law set itself; the measured mirror identity on all four
/// dumps is exact 0.0 (Lane 2 diagnostic Q5).
pub const R_OUT: SparseCoef = SparseCoef {
    cx: -0.003400000040901954,
    cz: -0.0,
};

macro_rules! sparse_law {
    ($name:ident, $ch:expr, $coef:expr, $side:expr) => {
        /// One sparse side-gated channel (see the sparse
        /// form above).
        pub struct $name;

        impl Law for $name {
            fn eval(&self, channel: &str, zone: &str, t: f64) -> [f64; 3] {
                if channel != $ch {
                    return [0.0; 3];
                }
                let Some(pos) = native_pos(zone, t) else {
                    return [0.0; 3];
                };
                sparse_delta(&$coef, zone, pos, $side)
            }
            fn eval_at(
                &self,
                channel: &str,
                zone: &str,
                pos: [f64; 3],
                _spec: &DumpSpec,
                _t: f64,
            ) -> [f64; 3] {
                if channel != $ch {
                    return [0.0; 3];
                }
                sparse_delta(&$coef, zone, pos, $side)
            }
            fn describe(&self) -> String {
                let c = $coef;
                format!(
                    "{} sparse law: gate side*x > 0.006 (side {}), dx = S*cf*gate*({}), dz = S*cf*gate*({}), cf = sstep(0.006, 0.016, |x|), S = zone scale (LIP 1.0 / MOUTH_IN 0.55 / TEETH 0.25) (linear LSQ on training subset)",
                    $ch, $side, c.cx, c.cz
                )
            }
        }
    };
}
sparse_law!(MthLUpLaw, "Fac_Mth_L_Up", L_UP, 1.0);sparse_law!(MthLDownLaw, "Fac_Mth_L_Down", L_DOWN, 1.0);sparse_law!(MthLInLaw, "Fac_Mth_L_In", L_IN, 1.0);sparse_law!(MthLOutLaw, "Fac_Mth_L_Out", L_OUT, 1.0);/// Position evaluation of the mouth family at one rest
/// position (the R2d build-path form): dispatch on
/// channel to the frozen coefficients — the eleven joint
/// viseme/Smile channels through the shared family form
/// under the evaluating spec's mouth_z, the four sparse
/// L channels through the side-gated cf ramp (no spec
/// input). The R sparse channels are not evaluated here:
/// in the build path they are the position mirror of
/// their L sources (DERIVED-BY-RELATION, R2c Lane 2 §4).
/// Channels outside the family evaluate to zero.
pub fn mouth_at(channel: &str, zone: &str, pos: [f64; 3], mouth_z: f64) -> [f64; 3] {
    match channel {
        "Fac_Mth_Aa" => mouth_delta(&AA, zone, pos, mouth_z),
        "Fac_Mth_Ee" => mouth_delta(&EE, zone, pos, mouth_z),
        "Fac_Mth_Ii" => mouth_delta(&II, zone, pos, mouth_z),
        "Fac_Mth_Oo" => mouth_delta(&OO, zone, pos, mouth_z),
        "Fac_Mth_Uu" => mouth_delta(&UU, zone, pos, mouth_z),
        "Fac_Mth_Talk" => mouth_delta(&TALK, zone, pos, mouth_z),
        "Fac_Mth_Laugh" => mouth_delta(&LAUGH, zone, pos, mouth_z),
        "Fac_Mth_Shout" => mouth_delta(&SHOUT, zone, pos, mouth_z),
        "Fac_Mth_Open" => mouth_delta(&OPEN, zone, pos, mouth_z),
        "Fac_Mth_Triangle" => mouth_delta(&TRIANGLE, zone, pos, mouth_z),
        "Fac_Mth_Smile" => mouth_delta(&SMILE, zone, pos, mouth_z),
        "Fac_Mth_L_Up" => sparse_delta(&L_UP, zone, pos, 1.0),
        "Fac_Mth_L_Down" => sparse_delta(&L_DOWN, zone, pos, 1.0),
        "Fac_Mth_L_In" => sparse_delta(&L_IN, zone, pos, 1.0),
        "Fac_Mth_L_Out" => sparse_delta(&L_OUT, zone, pos, 1.0),
        _ => [0.0; 3],
    }
}

sparse_law!(MthRUpLaw, "Fac_Mth_R_Up", R_UP, -1.0);sparse_law!(MthRDownLaw, "Fac_Mth_R_Down", R_DOWN, -1.0);sparse_law!(MthRInLaw, "Fac_Mth_R_In", R_IN, -1.0);sparse_law!(MthROutLaw, "Fac_Mth_R_Out", R_OUT, -1.0);// Native mouth-zone rest positions (heir-b2 dump build_head
// output; rest-position data, not delta data).
pub const LIP_POS3: [[f64; 3]; 8] = [
    [-0.020972965285182, -0.0475132130086422, 1.5049999952316284],
    [-0.010691924951970577, -0.050910621881484985, 1.5049999952316284],
    [-1.0067515146528781e-17, -0.05215940997004509, 1.5049999952316284],
    [0.010691924951970577, -0.050910621881484985, 1.5049999952316284],
    [0.020972965285182, -0.0475132130086422, 1.5049999952316284],
    [-0.011638113297522068, -0.05458326265215874, 1.5199999809265137],
    [-1.0958445741710658e-17, -0.05615876987576485, 1.5199999809265137],
    [0.011638113297522068, -0.05458326265215874, 1.5199999809265137],
];pub const MOUTH_IN_POS3: [[f64; 3]; 13] = [
    [0.0, -0.049800001084804535, 1.5134999752044678],
    [0.008500000461935997, -0.049800001084804535, 1.5134999752044678],
    [0.007361216004937887, -0.049800001084804535, 1.5163999795913696],
    [0.0042500002309679985, -0.049800001084804535, 1.5185229778289795],
    [5.204749144166479e-19, -0.049800001084804535, 1.5192999839782715],
    [-0.0042500002309679985, -0.049800001084804535, 1.5185229778289795],
    [-0.007361216004937887, -0.049800001084804535, 1.5163999795913696],
    [-0.008500000461935997, -0.049800001084804535, 1.5134999752044678],
    [-0.007361216004937887, -0.049800001084804535, 1.510599970817566],
    [-0.0042500002309679985, -0.049800001084804535, 1.5084770917892456],
    [-1.5614246915511553e-18, -0.049800001084804535, 1.507699966430664],
    [0.0042500002309679985, -0.049800001084804535, 1.5084770917892456],
    [0.007361216004937887, -0.049800001084804535, 1.510599970817566],
];pub const TEETH_POS3: [[f64; 3]; 8] = [
    [-0.010499999858438969, -0.052000001072883606, 1.513200044631958],
    [-0.010499999858438969, -0.052000001072883606, 1.5188000202178955],
    [-0.010499999858438969, -0.04959999769926071, 1.513200044631958],
    [-0.010499999858438969, -0.04959999769926071, 1.5188000202178955],
    [0.010499999858438969, -0.052000001072883606, 1.513200044631958],
    [0.010499999858438969, -0.052000001072883606, 1.5188000202178955],
    [0.010499999858438969, -0.04959999769926071, 1.513200044631958],
    [0.010499999858438969, -0.04959999769926071, 1.5188000202178955],
];
#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn sparse_support_is_position_defined() {
        // Outside {x > 0.006} the L laws are exactly zero at
        // native verts: LIP ordinals 0,1,2,5,6 (x <= 0.006 or
        // the R half), MOUTH_IN 0,3,4,5,6,7,8,9,10,11, TEETH
        // 0,1,2,3 -- the adopted table's gaps are the form's
        // own zero set (Check C.3), as Smile's were.
        let law = MthLUpLaw;
        for ord in [0u32, 1, 2, 5, 6] {
            assert_eq!(law.eval("Fac_Mth_L_Up", "LIP", ord as f64 / 7.0), [0.0; 3]);
        }
        for ord in [0u32, 3, 4, 5, 6, 7, 8, 9, 10, 11] {
            assert_eq!(law.eval("Fac_Mth_L_Up", "MOUTH_IN", ord as f64 / 12.0), [0.0; 3]);
        }
        for ord in [0u32, 1, 2, 3] {
            assert_eq!(law.eval("Fac_Mth_L_Up", "TEETH", ord as f64 / 7.0), [0.0; 3]);
        }
        // Inside the set the ramp is live at native verts and
        // between them (densified midpoint of LIP 3..4).
        let d = law.eval("Fac_Mth_L_Up", "LIP", 3.5 / 7.0);
        assert!(d[2] > 0.004, "densified midpoint dz {d:?}");
        // The R law is exactly zero on the L half.
        let r = MthRUpLaw;
        assert_eq!(r.eval("Fac_Mth_R_Up", "LIP", 4.0 / 7.0), [0.0; 3]);
        assert!(r.eval("Fac_Mth_R_Up", "LIP", 0.0)[2] > 0.004);
    }

    #[test]
    fn sparse_mirror_identity() {
        // For every sampled position, the R sparse delta at
        // the mirrored position is the mirror of the L sparse
        // delta -- the DERIVED-BY-RELATION identity, checked
        // on the law pair itself over a position grid.
        let pairs = [
            (L_UP, R_UP),
            (L_DOWN, R_DOWN),
            (L_IN, R_IN),
            (L_OUT, R_OUT),
        ];
        for (lc, rc) in pairs {
            for zone in ["LIP", "MOUTH_IN", "TEETH"] {
                for i in 0..=40 {
                    let x = -0.024 + 0.0012 * i as f64;
                    let pos = [x, -0.05, 1.51];
                    let l = sparse_delta(&lc, zone, pos, 1.0);
                    let r = sparse_delta(&rc, zone, [-x, -0.05, 1.51], -1.0);
                    assert_eq!(r, [-l[0], l[1], l[2]], "zone {zone} x {x}");
                }
            }
        }
    }

    #[test]
    fn smile_support_is_zero_to_dust() {
        let law = MthSmileLaw;
        // LIP ordinals 2 and 6 sit at x ~ 0 (cf = 0): the
        // builder form is exactly zero there, which is why
        // the adopted table carries no entry -- the law must
        // not bleed into Smile's support gaps (Check C.3).
        // The fitted law carries f32-dust coefficients, so
        // the read is |d| <= 1e-9 m (the harness C.3 support
        // max for Smile is 4.98e-08 mm), not bit-exact zero.
        for ord in [2u32, 6] {
            let d = law.eval("Fac_Mth_Smile", "LIP", ord as f64 / 7.0);
            assert!(d.iter().all(|v| v.abs() <= 1e-9), "LIP ord {ord}: {d:?}");
        }
        // MOUTH_IN centre ordinals with |x| <= 0.006 likewise.
        for ord in [0u32, 3, 4, 5, 9, 10, 11] {
            let d = law.eval("Fac_Mth_Smile", "MOUTH_IN", ord as f64 / 12.0);
            assert!(d.iter().all(|v| v.abs() <= 1e-9), "MOUTH_IN ord {ord}: {d:?}");
        }
        // At a covered corner the smile is live.
        let d = law.eval("Fac_Mth_Smile", "LIP", 0.0);
        assert!(d[0].abs() + d[2].abs() > 0.001, "d {d:?}");
    }

    #[test]
    fn aa_centre_jaw_drop() {
        let law = MthAaLaw;
        // LIP ordinal 2: x ~ 0 (cf = 0), lower segment: dz is
        // the frozen lower constant L0.
        let d = law.eval("Fac_Mth_Aa", "LIP", 2.0 / 7.0);
        assert_eq!(d[0], 0.0);
        assert_eq!(d[1], 0.0);
        assert!((d[2] - -0.009200000095119034).abs() < 1e-9, "dz {d:?}");
        // Zones and channels outside the family are zero.
        assert_eq!(law.eval("Fac_Mth_Aa", "SKIN", 0.5), [0.0; 3]);
        assert_eq!(law.eval("Fac_Mth_Ee", "LIP", 0.5), [0.0; 3]);
    }

    #[test]
    fn zone_scales_apply() {
        let law = MthAaLaw;
        // MOUTH_IN ordinal 0 is the fan centre (x = 0, lower):
        // dz = 0.55 * L0.
        let d = law.eval("Fac_Mth_Aa", "MOUTH_IN", 0.0);
        assert!((d[2] - 0.55 * -0.009200000095119034).abs() < 1e-9, "dz {d:?}");
    }
}
