//! Numbers as materials/check.py computes them. A figure there is a Python float or a numpy float64, and the two are
//! summed and rounded differently, so a figure here carries which it is.
//!
//! - `sum()` of Python floats is compensated (CPython 3.12 and later, Neumaier's sum); once a numpy float joins it,
//!   the rest is added plainly. An empty sum is the whole number 0.
//! - `round(x, n)` of a Python float is the decimal nearest x (CPython's `double_round`); of a numpy float it is
//!   `rint(x * 10**n) / 10**n`.
//! - An operation with a numpy float gives a numpy float.
//!
//! `/tmp/.../scratchpad/rattle-tests/sum_round_check.py` checked both models against Python 3.13 and numpy 2.4 on
//! 20,000 sums and 200,000 roundings.

/// A float of check.py: its value, and whether it is numpy's.
#[derive(Clone, Copy)]
pub struct F {
    pub v: f64,
    pub np: bool,
}

/// A Python float.
pub fn py(v: f64) -> F {
    F { v, np: false }
}

/// A numpy float64.
pub fn np(v: f64) -> F {
    F { v, np: true }
}

impl F {
    pub fn add(self, o: F) -> F {
        F { v: self.v + o.v, np: self.np || o.np }
    }
    pub fn sub(self, o: F) -> F {
        F { v: self.v - o.v, np: self.np || o.np }
    }
    pub fn mul(self, o: F) -> F {
        F { v: self.v * o.v, np: self.np || o.np }
    }
    pub fn div(self, o: F) -> F {
        F { v: self.v / o.v, np: self.np || o.np }
    }
}

/// What `sum()` gives: the whole number 0 for no items, else a float.
#[derive(Clone, Copy)]
pub enum Sum {
    Zero,
    Of(F),
}

impl Sum {
    /// As a float in arithmetic: Python's 0 then acts as 0.0.
    pub fn f(self) -> F {
        match self {
            Sum::Zero => py(0.0),
            Sum::Of(x) => x,
        }
    }
}

fn cs_add(hi: f64, lo: f64, x: f64) -> (f64, f64) {
    let t = hi + x;
    let lo = if hi.abs() >= x.abs() { lo + ((hi - t) + x) } else { lo + ((x - t) + hi) };
    (t, lo)
}

fn cs_value(hi: f64, lo: f64) -> f64 {
    if lo != 0.0 && lo.is_finite() {
        hi + lo
    } else {
        hi
    }
}

/// `sum(items)` as CPython 3.13 adds Python and numpy floats.
pub fn sum(items: &[F]) -> Sum {
    if items.is_empty() {
        return Sum::Zero;
    }
    // 0 + the first item.
    let first = items[0];
    let mut i = 1;
    if first.np {
        let mut total = np(0.0 + first.v);
        while i < items.len() {
            total = total.add(items[i]);
            i += 1;
        }
        return Sum::Of(total);
    }
    let mut hi = 0.0 + first.v;
    let mut lo = 0.0;
    while i < items.len() {
        let item = items[i];
        if !item.np {
            let (t, l) = cs_add(hi, lo, item.v);
            hi = t;
            lo = l;
            i += 1;
            continue;
        }
        let mut total = py(cs_value(hi, lo)).add(item);
        i += 1;
        while i < items.len() {
            total = total.add(items[i]);
            i += 1;
        }
        return Sum::Of(total);
    }
    Sum::Of(py(cs_value(hi, lo)))
}

/// Round half to even to a whole number, keeping the sign of zero, as numpy's `rint`.
pub fn rint(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let below = x.floor();
    let part = x - below;
    let whole = if part < 0.5 {
        below
    } else if part > 0.5 {
        below + 1.0
    } else if (below / 2.0).floor() * 2.0 == below {
        below
    } else {
        below + 1.0
    };
    if whole == 0.0 {
        if x.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else {
        whole
    }
}

/// `round(x, places)`, Python's or numpy's as the figure is.
pub fn round(x: F, places: i64) -> F {
    if x.np {
        let mut scale = 1.0;
        let mut k = 0;
        while k < places {
            scale *= 10.0;
            k += 1;
        }
        np(rint(x.v * scale) / scale)
    } else {
        py(pyjson::round_float(x.v, places))
    }
}

/// `round(s, places)` of a sum: the whole number 0 stays 0.
pub fn round_sum(s: Sum, places: i64) -> pyjson::Value {
    match s {
        Sum::Zero => pyjson::int(0),
        Sum::Of(x) => pyjson::Value::Float(round(x, places).v),
    }
}

/// The JSON of a float.
pub fn value(x: F) -> pyjson::Value {
    pyjson::Value::Float(x.v)
}
