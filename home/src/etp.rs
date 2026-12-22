//! The air and the mass between two moments when nothing but the temperatures changes.
//!
//! With the outdoor temperature `Tout` and the gains held, the air `Ta` and the mass `Tm` follow
//!
//! ```text
//! Ca dTa/dt = Hm (Tm - Ta) - UA (Ta - Tout) + Qa
//! Cm dTm/dt = Hm (Ta - Tm) + Qm
//! ```
//!
//! whose solution is `Ta(t) = k1 e^(r1 t) + k2 e^(r2 t) + Teq`, with both rates below zero. This is GridLAB-D's
//! `house_e::update_model` and `house_e::presync`, in seconds and SI units, with the same algebra in the same order.

use crate::house::Etp;

/// Everything that the two temperatures need until the next change.
#[derive(Clone)]
pub struct Course {
    pub r1: f64,
    pub r2: f64,
    pub k1: f64,
    pub k2: f64,
    pub a3: f64,
    pub a4: f64,
    /// Where the air would settle, °C.
    pub teq: f64,
    /// How fast the air's temperature changes now, K/s.
    pub dta: f64,
    pub qa: f64,
    pub qm: f64,
    pub tout: f64,
    pub ua: f64,
    pub hm: f64,
}

/// The heat into the air and into the mass, W, from the heating, the devices and the sun, split as GridLAB-D splits
/// them: the heating all to the air, the rest by the house's fractions.
pub fn split(house: &Etp, heating: f64, internal: f64, solar: f64) -> (f64, f64) {
    let qa = heating + (1.0 - house.mass_internal_gain_fraction) * internal + (1.0 - house.mass_solar_gain_fraction) * solar;
    let qm = house.mass_internal_gain_fraction * internal + house.mass_solar_gain_fraction * solar;
    (qa, qm)
}

/// The course from the temperatures now, °C, the outdoor temperature, °C, and the gains, W.
pub fn course(house: &Etp, ta: f64, tm: f64, tout: f64, qa: f64, qm: f64) -> Course {
    let (ca, cm, hm, ua) = (house.ca, house.cm, house.hm, house.ua);
    let a = cm * ca / hm;
    let b = cm * (ua + hm) / hm + ca;
    let c = ua;
    let c1 = -(ua + hm) / ca;
    let c2 = hm / ca;
    let rr = (b * b - 4.0 * a * c).sqrt() / (2.0 * a);
    let r = -b / (2.0 * a);
    let r1 = r + rr;
    let r2 = r - rr;
    let a3 = ca / hm * r1 + (ua + hm) / hm;
    let a4 = ca / hm * r2 + (ua + hm) / hm;
    let d = qa + qm + ua * tout;
    let teq = d / c;
    let dta = c2 * tm + c1 * ta - (c1 + c2) * tout + qa / ca;
    let k1 = (r2 * ta - r2 * teq - dta) / (r2 - r1);
    let k2 = ta - teq - k1;
    Course { r1, r2, k1, k2, a3, a4, teq, dta, qa, qm, tout, ua, hm }
}

/// The air and the mass, °C, after `dt` seconds on this course.
pub fn after(c: &Course, dt: f64) -> (f64, f64) {
    let e1 = c.k1 * (c.r1 * dt).exp();
    let e2 = c.k2 * (c.r2 * dt).exp();
    let ta = e1 + e2 + c.teq;
    let tm = c.a3 * e1 + c.a4 * e2 + c.qm / c.hm + (c.qm + c.qa) / c.ua + c.tout;
    (ta, tm)
}

fn air(c: &Course, t: f64) -> f64 {
    c.k1 * (c.r1 * t).exp() + c.k2 * (c.r2 * t).exp() + c.teq
}

fn slope(c: &Course, t: f64) -> f64 {
    c.k1 * c.r1 * (c.r1 * t).exp() + c.k2 * c.r2 * (c.r2 * t).exp()
}

/// How many seconds until the air first reaches `target`, °C, or `None` if it never does.
///
/// The air's course has at most one turning point, so the time is found in the first stretch, from now to the turn or
/// from the turn on, whose ends lie on both sides of the target. A bisection narrows it to `within` seconds, a solver
/// setting of the station's. GridLAB-D's solver (`gldcore/solvers/etp.cpp`) asks for 1e-8 hours, 36 microseconds.
pub fn reaches(c: &Course, target: f64, within: f64) -> Option<f64> {
    let gap = |t: f64| air(c, t) - target;
    let now = gap(0.0);
    if now == 0.0 {
        return Some(0.0);
    }
    // A turning point where the slope is zero: k1 r1 e^(r1 t) = -k2 r2 e^(r2 t).
    let mut stops: Vec<f64> = Vec::new();
    let p = c.k1 * c.r1;
    let q = -c.k2 * c.r2;
    if p != 0.0 && q != 0.0 && (p > 0.0) == (q > 0.0) {
        let turn = (q / p).ln() / (c.r1 - c.r2);
        if turn > 0.0 && turn.is_finite() {
            stops.push(turn);
        }
    }
    let mut from = 0.0;
    let mut from_gap = now;
    for stop in stops.iter() {
        let there = gap(*stop);
        if there == 0.0 {
            return Some(*stop);
        }
        if (there > 0.0) != (from_gap > 0.0) {
            return Some(narrow(&gap, from, *stop, within));
        }
        from = *stop;
        from_gap = there;
    }
    // From the last turn on, the air goes steadily to `teq`.
    let end = c.teq - target;
    if end == 0.0 || (end > 0.0) == (from_gap > 0.0) {
        return None;
    }
    // Find a time past the crossing: the slowest decay sets how long to look.
    let slowest = if c.r1 > c.r2 { c.r1 } else { c.r2 };
    let mut to = from + 1.0;
    let mut tries = 0;
    while (gap(to) > 0.0) == (from_gap > 0.0) {
        to = from + (to - from) * 2.0;
        tries += 1;
        if tries > 200 || to * -slowest > 700.0 {
            return None;
        }
    }
    Some(narrow(&gap, from, to, within))
}

fn narrow<F: Fn(f64) -> f64>(gap: &F, low: f64, high: f64, within: f64) -> f64 {
    let mut lo = low;
    let mut hi = high;
    let below = gap(lo) < 0.0;
    let mut turns = 0;
    while hi - lo > within && turns < 200 {
        let mid = 0.5 * (lo + hi);
        if (gap(mid) < 0.0) == below {
            lo = mid;
        } else {
            hi = mid;
        }
        turns += 1;
    }
    0.5 * (lo + hi)
}
