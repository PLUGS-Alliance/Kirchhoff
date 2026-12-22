//! The exact chance that a reading with a normal error falls past a limit, as `stages/common.py` writes it: erfc by
//! W. J. Cody's rational Chebyshev approximation ("Rational Chebyshev approximations for the error function",
//! Mathematics of Computation 23, 1969; Netlib specfun CALERF), step by step in the same order, with an exp in plain
//! arithmetic, so that both languages give the same bits. Stages 3 and 4 grade a plan by these chances rather than by
//! one draw.

const A: [f64; 5] = [3.16112374387056560e00, 1.13864154151050156e02, 3.77485237685302021e02, 3.20937758913846947e03, 1.85777706184603153e-1];
const B: [f64; 4] = [2.36012909523441209e01, 2.44024637934444173e02, 1.28261652607737228e03, 2.84423683343917062e03];
const C: [f64; 9] = [
    5.64188496988670089e-1, 8.88314979438837594e00, 6.61191906371416295e01, 2.98635138197400131e02, 8.81952221241769090e02,
    1.71204761263407058e03, 2.05107837782607147e03, 1.23033935479799725e03, 2.15311535474403846e-8,
];
const D: [f64; 8] = [
    1.57449261107098347e01, 1.17693950891312499e02, 5.37181101862009858e02, 1.62138957456669019e03, 3.29079923573345963e03,
    4.36261909014324716e03, 3.43936767414372164e03, 1.23033935480374942e03,
];
const P: [f64; 6] = [3.05326634961232344e-1, 3.60344899949804439e-1, 1.25781726111229246e-1, 1.60837851487422766e-2, 6.58749161529837803e-4, 1.63153871373020978e-2];
const Q: [f64; 5] = [2.56852019228982242e00, 1.87295284992346725e00, 5.27905102951428412e-1, 6.05183413124413191e-2, 2.33520497626869185e-3];

const TERMS: [f64; 17] = [1.0, 1.0, 0.5, 0.16666666666666666, 0.041666666666666664, 0.008333333333333333, 0.001388888888888889, 0.0001984126984126984, 2.48015873015873e-05, 2.7557319223985893e-06, 2.755731922398589e-07, 2.505210838544172e-08, 2.08767569878681e-09, 1.6059043836821613e-10, 1.1470745597729725e-11, 7.647163731819816e-13, 4.779477332387385e-14];

/// e^x for x from -40 to 0 in plain arithmetic, as `stages/common.py`'s `exp_plain`: x = k ln 2 + r with |r| <= ln 2 / 2
/// (ln 2 in fdlibm's two parts), e^r by its Taylor series to the 16th term in Horner's order, then halved k times.
pub fn exp_plain(x: f64) -> f64 {
    let k = (x / 0.6931471805599453 + 0.5).floor();
    let r = (x - k * 0.6931471803691238) - k * 1.9082149292705877e-10;
    let mut p = TERMS[16];
    let mut n = 16;
    while n > 0 {
        n -= 1;
        p = p * r + TERMS[n];
    }
    let mut halvings = -k;
    while halvings > 0.0 {
        p *= 0.5;
        halvings -= 1.0;
    }
    p
}

/// 1 - erf(x), to about 1e-16 relative, by Cody's three ranges: |x| <= 0.46875, up to 4, and past 4. From |x| = 6 on it
/// is 0 (or 2 below -6), as `stages/common.py` has it.
pub fn erfc(x: f64) -> f64 {
    let y = x.abs();
    if y <= 0.46875 {
        let ysq = if y > 1.11e-16 { y * y } else { 0.0 };
        let mut num = A[4] * ysq;
        let mut den = ysq;
        for k in 0..3 {
            num = (num + A[k]) * ysq;
            den = (den + B[k]) * ysq;
        }
        return 1.0 - x * (num + A[3]) / (den + B[3]);
    }
    let mut result;
    if y >= 6.0 {
        // Under 2.2e-17: taken as 0, as in Python.
        result = 0.0;
    } else {
        if y <= 4.0 {
            let mut num = C[8] * y;
            let mut den = y;
            for k in 0..7 {
                num = (num + C[k]) * y;
                den = (den + D[k]) * y;
            }
            result = (num + C[7]) / (den + D[7]);
        } else {
            let ysq = 1.0 / (y * y);
            let mut num = P[5] * ysq;
            let mut den = ysq;
            for k in 0..4 {
                num = (num + P[k]) * ysq;
                den = (den + Q[k]) * ysq;
            }
            result = ysq * (num + P[4]) / (den + Q[4]);
            result = (5.6418958354775628695e-1 - result) / y;
        }
        let ysq = (y * 16.0).trunc() / 16.0;
        let rest = (y - ysq) * (y + ysq);
        result = exp_plain(-ysq * ysq) * exp_plain(-rest) * result;
    }
    if x < 0.0 { 2.0 - result } else { result }
}

/// The chance that a standard normal draw is over z: erfc(z / sqrt 2) / 2.
pub fn normal_tail(z: f64) -> f64 {
    0.5 * erfc(z * 0.7071067811865476)
}

/// The chance that at least one of independent events happens: 1 - the product of (1 - p), in order from 1.
pub fn either(chances: &[f64]) -> f64 {
    let mut none = 1.0;
    for p in chances {
        none *= 1.0 - p;
    }
    1.0 - none
}

/// `common.detection` on expected counts: 1 - misses/faulty - false alarms/sound, never under 0 (`judge::at_least_zero`,
/// proved).
pub fn detection(misses: f64, faulty: usize, false_alarms: f64, sound: usize) -> f64 {
    if faulty == 0 || sound == 0 {
        panic!("a detection score needs faulty cases and sound cases both");
    }
    judge::at_least_zero(1.0 - misses / faulty as f64 - false_alarms / sound as f64)
}

/// A tester's catch on expected counts: the share of the faulty units caught, less the share of the sound ones refused,
/// never under 0 (`judge`, proved). It is stage 4's whole score since Bench version 2; until then it was multiplied by
/// 0.7 + 0.3 x craft, how the plan is worded.
pub fn tester(right: f64, faulty: usize, false_alarms: f64, sound: usize) -> f64 {
    if faulty > 0 && sound > 0 {
        judge::at_least_zero(right / faulty as f64 - false_alarms / sound as f64)
    } else {
        0.0
    }
}

/// The verdict of a stage graded by expected counts: the reference plan's expected misses and expected false alarms
/// are each under one half (`judge::verdict`, proved).
pub fn verdict(misses: f64, false_alarms: f64) -> bool {
    judge::verdict(misses, false_alarms)
}
