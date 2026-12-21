//! GridLAB-D's units, as it counts them.
//!
//! GridLAB-D counts 3,412 Btu an hour to a kilowatt (`residential/residential.h`, `BTUPHPKW`), where the international
//! table's Btu gives 3,412.14. Its R-values, capacities and gains are all in that Btu, so a house converted with it
//! comes out the same in either set of units. The difference from the table's Btu is 4 parts in 100,000.

/// One of GridLAB-D's Btu, in joules: an hour of a kilowatt is 3,412 of them.
pub const BTU: f64 = 3.6e6 / 3412.0;
/// One foot, in metres.
pub const FOOT: f64 = 0.3048;
/// One inch, in metres.
pub const INCH: f64 = 0.0254;
/// One square foot, in square metres.
pub const SQUARE_FOOT: f64 = FOOT * FOOT;
/// One cubic foot, in cubic metres.
pub const CUBIC_FOOT: f64 = FOOT * FOOT * FOOT;
/// One degree Fahrenheit of difference, in kelvins.
pub const DEGREE_F: f64 = 5.0 / 9.0;
/// One hour, in seconds.
pub const HOUR: f64 = 3600.0;
/// One pound, in kilograms. Only a pound per cubic foot times a Btu per pound is used, so the pound cancels.
pub const POUND: f64 = 0.45359237;

/// An R-value in ft²·°F·h/Btu, as RSI in m²·K/W.
pub fn rsi(r: f64) -> f64 {
    r * SQUARE_FOOT * DEGREE_F * HOUR / BTU
}

/// RSI in m²·K/W, as an R-value in ft²·°F·h/Btu.
pub fn r_value(rsi: f64) -> f64 {
    rsi * BTU / (SQUARE_FOOT * DEGREE_F * HOUR)
}

/// A temperature in °F, in °C.
pub fn celsius(f: f64) -> f64 {
    (f - 32.0) * DEGREE_F
}

/// A temperature in °C, in °F.
pub fn fahrenheit(c: f64) -> f64 {
    c / DEGREE_F + 32.0
}

/// Btu an hour, in watts.
pub fn watts(btu_per_hour: f64) -> f64 {
    btu_per_hour * BTU / HOUR
}

/// Watts, in Btu an hour.
pub fn btu_per_hour(watts: f64) -> f64 {
    watts * HOUR / BTU
}

/// A conductance in Btu/(h·°F), in W/K.
pub fn w_per_k(btu_per_hour_f: f64) -> f64 {
    btu_per_hour_f * BTU / HOUR / DEGREE_F
}

/// A capacity in Btu/°F, in J/K.
pub fn j_per_k(btu_per_f: f64) -> f64 {
    btu_per_f * BTU / DEGREE_F
}
