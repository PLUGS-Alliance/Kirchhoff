//! A figure in SI units, read as `bench/spec.py`'s `amount()` reads it.
//!
//! A figure is `[amount, mark, source]` or the amount alone. The amount is a number and a unit, such as "160 ms",
//! "5 %" or "61.2 Hz". The number is a decimal with an optional exponent, read as the nearest double. The unit is one
//! of three kinds:
//!
//! - a share, `%`, which divides by 100;
//! - a plain unit, which the number keeps: none, `degC`, `K`, `readings`, `half-cycles`, `cycles`, `x`;
//! - a base unit with an SI prefix (BIPM, The International System of Units, 9th edition, 2019, section 3):
//!   p 1e-12, n 1e-9, u 1e-6 (for micro), m 1e-3, none, k 1e3, M 1e6, G 1e9, before `Hz`, `V`, `A`, `W`, `s`,
//!   `ohm`, `F`, `H`, `J`, `A2s`, `VA` or `Wh`. The number is multiplied by the prefix, and the base unit says what
//!   was measured. `Wh` stays in watt-hours: it is not turned into joules.
//!
//! and `min` and `h`, which are 60 and 3600 seconds.
//!
//! Python reads the amount with the pattern `\s*(-?[0-9.]+(?:e-?\d+)?)\s*(\S*)\s*$` and `float()`. This reads it the
//! same way. One difference is known: Python's `\d` and `float()` take digits of other scripts, and this takes only
//! 0 to 9 in an exponent.

use json::Json;
use crate::python;

/// The prefixes, and what each multiplies by.
const PREFIX: [(&str, f64); 8] =
    [("p", 1e-12), ("n", 1e-9), ("u", 1e-6), ("m", 1e-3), ("", 1.0), ("k", 1e3), ("M", 1e6), ("G", 1e9)];

/// The base units, longest first, in the order that Python's stable sort by length gives them.
const BASES: [&str; 12] = ["ohm", "A2s", "Hz", "VA", "Wh", "V", "A", "W", "s", "F", "H", "J"];

/// The units that keep the number as it is.
const PLAIN: [&str; 6] = ["degC", "K", "readings", "half-cycles", "cycles", "x"];

/// The figure's amount in SI units. An `Err` holds Python's `ValueError` text.
pub fn amount(figure: &Json) -> Result<f64, String> {
    let text = match figure {
        Json::List(items) => match items.first() {
            Some(first) => first,
            None => return Err(String::from("an empty figure has no amount")),
        },
        _ => figure,
    };
    // A number in the file is read through `str()` too, as Python does. So 1e16 and above, which Python writes as
    // `1e+16`, are refused as an unknown unit `e+16`, there and here.
    let written = python::str_of(text);
    let Some((number, unit)) = split(&written) else {
        return Err(format!("{} is no amount", python::repr(text)));
    };
    let value = match number.parse::<f64>() {
        Ok(value) => value,
        Err(_) => return Err(format!("could not convert string to float: {}", python::repr_text(&number))),
    };
    match scale(&unit) {
        Some(Scale::Divide(by)) => Ok(value / by),
        Some(Scale::Multiply(by)) => Ok(value * by),
        Some(Scale::Keep) => Ok(value),
        None => Err(format!("{} has a unit that this reader does not know", python::repr(text))),
    }
}

enum Scale {
    Keep,
    Multiply(f64),
    Divide(f64),
}

/// What a unit does to the number, or `None` for a unit that this reader does not know.
fn scale(unit: &str) -> Option<Scale> {
    if unit == "%" {
        return Some(Scale::Divide(100.0));
    }
    if unit.is_empty() || PLAIN.contains(&unit) {
        return Some(Scale::Keep);
    }
    if unit == "min" {
        return Some(Scale::Multiply(60.0));
    }
    if unit == "h" {
        return Some(Scale::Multiply(3600.0));
    }
    for base in BASES {
        if let Some(prefix) = unit.strip_suffix(base) {
            for (name, factor) in PREFIX {
                if prefix == name {
                    // Python multiplies by the factor even when it is 1.0, which changes nothing.
                    return Some(Scale::Multiply(factor));
                }
            }
        }
    }
    None
}

/// The number's text and the unit's, as the pattern finds them, or `None` if it does not match.
///
/// The pattern is greedy and its parts are separated by what they may hold, so the first way that it can match is
/// found by reading from left to right: spaces, an optional minus, digits and points, an exponent if one follows,
/// spaces, the unit (no spaces), spaces, the end.
fn split(text: &str) -> Option<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    let start = at;
    if at < chars.len() && chars[at] == '-' {
        at += 1;
    }
    let digits_start = at;
    while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
        at += 1;
    }
    if at == digits_start {
        return None;
    }
    if at < chars.len() && chars[at] == 'e' {
        let mut next = at + 1;
        if next < chars.len() && chars[next] == '-' {
            next += 1;
        }
        let exponent_start = next;
        while next < chars.len() && chars[next].is_ascii_digit() {
            next += 1;
        }
        if next > exponent_start {
            at = next;
        }
    }
    let number = gather(&chars[start..at]);
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    let unit_start = at;
    while at < chars.len() && !chars[at].is_whitespace() {
        at += 1;
    }
    let unit = gather(&chars[unit_start..at]);
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    if at < chars.len() {
        return None;
    }
    Some((number, unit))
}

fn gather(chars: &[char]) -> String {
    let mut out = String::new();
    for c in chars {
        out.push(*c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> Result<f64, String> {
        amount(&Json::Text(String::from(text)))
    }

    fn near(x: f64, y: f64) -> bool {
        let scale = if x.abs() > y.abs() { x.abs() } else { y.abs() };
        (x - y).abs() <= 1e-12 * scale
    }

    #[test]
    fn units() {
        assert!(of("160 ms").unwrap() == 160.0 * 1e-3);
        assert!(of("5 %").unwrap() == 0.05);
        assert!(of("61.2 Hz").unwrap() == 61.2);
        assert!(of("250 kohm").unwrap() == 250.0 * 1e3);
        assert!(of("100 Mohm").unwrap() == 100.0 * 1e6);
        assert!(of("0.5 mA").unwrap() == 0.5 * 1e-3);
        assert!(of("50 degC").unwrap() == 50.0);
        assert!(of("5 min").unwrap() == 300.0);
        assert!(of("2 h").unwrap() == 7200.0);
        assert!(of("3 kA").unwrap() == 3000.0);
        assert!(of("12 Wh").unwrap() == 12.0);
        assert!(of("4 kA2s").unwrap() == 4000.0);
        assert!(of("1.5e-3 s").unwrap() == 1.5e-3);
        assert!(of("  7  ").unwrap() == 7.0);
        assert!(of("160ms").unwrap() == 160.0 * 1e-3);
        assert!(near(of("-2 uV").unwrap(), -2e-6));
    }

    #[test]
    fn a_figure_is_read_by_its_first_item() {
        let figure = json::parse("[\"100 ms\", \"K\", \"a source\"]").unwrap();
        assert!(amount(&figure).unwrap() == 100.0 * 1e-3);
        let number = json::parse("[0.25, \"K\", \"a source\"]").unwrap();
        assert!(amount(&number).unwrap() == 0.25);
    }

    #[test]
    fn refusals_say_what_python_says() {
        assert!(of("fast").unwrap_err() == "'fast' is no amount");
        assert!(of("5 m s").unwrap_err() == "'5 m s' is no amount");
        assert!(of("5 furlongs").unwrap_err() == "'5 furlongs' has a unit that this reader does not know");
        assert!(of("5 e").unwrap_err() == "'5 e' has a unit that this reader does not know");
        assert!(of("1.2.3 V").unwrap_err() == "could not convert string to float: '1.2.3'");
        assert!(amount(&Json::Null).unwrap_err() == "None is no amount");
        // Python writes 1e16 as `1e+16`, and its pattern reads `e+16` as a unit.
        let big = Json::Number(String::from("1e16"));
        assert!(amount(&big).unwrap_err() == "1e+16 has a unit that this reader does not know");
    }
}
