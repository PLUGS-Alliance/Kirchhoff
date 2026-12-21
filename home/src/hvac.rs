//! Machines that move heat: a heat pump that heats, and an air conditioner that cools, as GridLAB-D's house runs them
//! (`house_e::update_system`, `residential/house_e.cpp` lines 2273 to 2530, version 5.3.0).
//!
//! A machine is rated at its design conditions: a capacity, W, and a coefficient of performance, the heat it moves
//! for each joule it draws. Away from them, both change with the outdoor temperature by curves: polynomials in the
//! outdoor temperature on some scale, perhaps held within limits, that multiply the rated figure or divide it.
//! GridLAB-D's own curves are in degrees Fahrenheit. None of their numbers is here: a curve comes from a part's file.
//!
//! An air conditioner also takes water out of the air. Of what it moves, GridLAB-D counts only part as cooling the air:
//! its capacity over 1 plus a base, plus a share that grows with the outdoor humidity along a logistic curve. The rest
//! is the latent load, the water, which the two-node house doesn't hold.

/// A polynomial in the outdoor temperature.
#[derive(Clone)]
pub struct Curve {
    /// The coefficients from the constant term up.
    pub coefficients: Vec<f64>,
    /// The curve's temperature is (t − zero) / step for t in °C: for Fahrenheit, zero is −160/9 °C and step 5/9 K.
    pub zero: f64,
    pub step: f64,
    /// The curve's temperature is held within these, on its own scale.
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// Whether the curve divides the rated figure, as GridLAB-D's curves of efficiency do, or multiplies it.
    pub divides: bool,
}

impl Curve {
    /// The figure at outdoor temperature `t`, °C, for the rated figure `rated`.
    pub fn at(&self, rated: f64, t: f64) -> f64 {
        let mut x = (t - self.zero) / self.step;
        if let Some(l) = self.low {
            if x < l {
                x = l;
            }
        }
        if let Some(h) = self.high {
            if x > h {
                x = h;
            }
        }
        // Each term is its coefficient times x, times x again, left to right, as GridLAB-D writes them.
        let mut sum = 0.0;
        let mut k = 0;
        while k < self.coefficients.len() {
            let mut term = self.coefficients[k];
            let mut j = 0;
            while j < k {
                term *= x;
                j += 1;
            }
            sum = if k == 0 { term } else { sum + term };
            k += 1;
        }
        if self.divides {
            rated / sum
        } else {
            rated * sum
        }
    }
}

/// A machine that moves heat.
#[derive(Clone)]
pub struct Pump {
    /// The heat it moves at its design conditions, W.
    pub capacity: f64,
    /// The heat it moves for each joule it draws, at its design conditions.
    pub cop: f64,
    pub capacity_curve: Curve,
    pub cop_curve: Curve,
}

impl Pump {
    /// The heat it moves, W, at outdoor temperature `t`, °C.
    pub fn capacity_at(&self, t: f64) -> f64 {
        self.capacity_curve.at(self.capacity, t)
    }

    /// The power it draws, W, at outdoor temperature `t`, °C: its capacity over its coefficient of performance there.
    pub fn draws_at(&self, t: f64) -> f64 {
        self.capacity_at(t) / self.cop_curve.at(self.cop, t)
    }
}

/// How much of what an air conditioner moves is the water it takes from the air.
#[derive(Clone, Copy)]
pub struct Latent {
    /// The sensible part is the capacity over 1 + base + share / (1 + e^(center − slope × humidity)), with the outdoor
    /// humidity as a fraction.
    pub base: f64,
    pub share: f64,
    pub center: f64,
    pub slope: f64,
}

impl Latent {
    /// The part of `capacity` that cools the air, at outdoor humidity `humidity`, a fraction.
    pub fn sensible(&self, capacity: f64, humidity: f64) -> f64 {
        capacity / (1.0 + self.base + self.share / (1.0 + (self.center - self.slope * humidity).exp()))
    }
}

/// An air conditioner: a machine that moves heat out, and how much of that is water.
#[derive(Clone)]
pub struct Cooler {
    pub pump: Pump,
    pub latent: Option<Latent>,
}
