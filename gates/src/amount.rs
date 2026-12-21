//! Amounts as a device file writes them, and numbers as the Bench writes them.
//!
//! `si` reads "4.7 uF" or `["4.7 uF", "K", "source"]` in SI units, as `bench/deck.py`'s `si` does. The unit words are the
//! method's vocabulary, not facts of a device. `round_to` is Python's `round(x, n)`: correctly rounded, ties to even, on
//! the exact value of the double. `fixed`, `general` and `share` are Python's `.Nf`, `g` and `.N%`.

use json::Json;

const PREFIXES: [(&str, f64); 8] = [("p", 1e-12), ("n", 1e-9), ("u", 1e-6), ("m", 1e-3), ("", 1.0), ("k", 1e3), ("M", 1e6), ("G", 1e9)];
const BASES: [&str; 20] = ["ohm", "mm2", "mm3", "degC", "K/W", "Hz", "VAC", "VDC", "ppm", "V", "A", "F", "H", "W", "C", "s", "T", "g", "J", "%"];
/// Units whose number is taken as it stands. A unit in no list is refused, so that no figure is read a million times too large.
const COUNTS: [&str; 13] = ["", "turns", "pieces", "steps", "half-cycles", "readings", "operations", "bytes", "USD", "h", "A2s", "V/us", "W/(m"];

fn prefix(unit: &str) -> Option<f64> {
    for (name, times) in PREFIXES {
        if name == unit {
            return Some(times);
        }
    }
    None
}

fn listed(unit: &str, list: &[&str]) -> bool {
    for name in list {
        if *name == unit {
            return true;
        }
    }
    false
}

/// The number and the unit of an amount, as `\s*(-?[0-9.]+(?:e-?\d+)?)\s*(\S*)` finds them at the start of the text.
fn split(text: &str) -> Option<(String, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    let mut number = String::new();
    if at < chars.len() && chars[at] == '-' {
        number.push('-');
        at += 1;
    }
    let digits = at;
    while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
        number.push(chars[at]);
        at += 1;
    }
    if at == digits {
        return None;
    }
    if at < chars.len() && chars[at] == 'e' {
        let mut ahead = at + 1;
        let mut power = String::from("e");
        if ahead < chars.len() && chars[ahead] == '-' {
            power.push('-');
            ahead += 1;
        }
        let first = ahead;
        while ahead < chars.len() && chars[ahead].is_ascii_digit() {
            power.push(chars[ahead]);
            ahead += 1;
        }
        if ahead > first {
            number.push_str(power.as_str());
            at = ahead;
        }
    }
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    let mut unit = String::new();
    while at < chars.len() && !chars[at].is_whitespace() {
        unit.push(chars[at]);
        at += 1;
    }
    Some((number, unit))
}

/// A number as Python's `float` reads it, for the forms an amount can take.
pub fn number(text: &str) -> Result<f64, String> {
    let trimmed = text.trim();
    let mut plain = String::new();
    // Python reads "5." and ".5"; say them in full so that no reader has to.
    let body = trimmed.strip_prefix('-').unwrap_or(trimmed);
    if trimmed.starts_with('-') {
        plain.push('-');
    }
    if body.starts_with('.') {
        plain.push('0');
    }
    let mut last = ' ';
    for c in body.chars() {
        if (c == 'e' || c == 'E') && last == '.' {
            plain.push('0');
        }
        plain.push(c);
        last = c;
    }
    if last == '.' {
        plain.push('0');
    }
    match plain.parse::<f64>() {
        Ok(value) => Ok(value),
        Err(_) => Err(format!("could not convert string to float: '{}'", text)),
    }
}

/// An amount's text in SI units.
pub fn si_text(text: &str) -> Result<f64, String> {
    let (said, unit) = match split(text) {
        Some(found) => found,
        None => return Err(format!("'{}' is no amount", text)),
    };
    let number = number(said.as_str())?;
    let unit = unit.as_str();
    if unit == "mm2" {
        return Ok(number * 1e-6);
    }
    if unit == "mm3" {
        return Ok(number * 1e-9);
    }
    if unit == "mm" {
        return Ok(number * 1e-3);
    }
    if unit == "um" {
        return Ok(number * 1e-6);
    }
    if unit == "g" {
        return Ok(number * 1e-3);
    }
    if unit == "kg" {
        return Ok(number);
    }
    if unit == "%" {
        return Ok(number / 100.0);
    }
    if unit == "degC" || unit == "K/W" || unit == "VAC" || unit == "VDC" || (prefix(unit).is_none() && listed(unit, &BASES)) {
        return Ok(number);
    }
    for base in BASES {
        if unit.len() >= base.len() && unit.ends_with(base) {
            if let Some(times) = prefix(&unit[..unit.len() - base.len()]) {
                return Ok(number * times);
            }
        }
    }
    if listed(unit, &COUNTS) {
        return Ok(number);
    }
    Err(format!("'{}' has a unit that nobody here knows", text))
}

/// A figure of a device file in SI units: `[amount, mark, source]` or the amount alone.
pub fn si(figure: &Json) -> Result<f64, String> {
    match figure {
        Json::Text(text) => si_text(text.as_str()),
        Json::List(items) => match items.first() {
            Some(Json::Text(text)) => si_text(text.as_str()),
            _ => Err(String::from("a figure that is no amount")),
        },
        _ => Err(String::from("a figure that is no amount")),
    }
}

/// Python's `round(x, digits)` for a double: the decimal nearest the exact value, ties to even, read back as a double.
pub fn round_to(x: f64, digits: u32) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let negative = x < 0.0;
    let bits = if negative { (-x).to_bits() } else { x.to_bits() };
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1u64 << 52) - 1);
    let (whole, power) = if exponent == 0 { (fraction, -1074i64) } else { (fraction | (1u64 << 52), exponent - 1075) };
    if power >= 0 {
        return x;
    }
    let scale = 10u128.pow(digits);
    let scaled = (whole as u128) * scale;
    let shift = (-power) as u32;
    let rounded: u128 = if shift >= 127 {
        0
    } else {
        let kept = scaled >> shift;
        let rest = scaled - (kept << shift);
        let half = 1u128 << (shift - 1);
        if rest > half || (rest == half && kept % 2 == 1) { kept + 1 } else { kept }
    };
    let value = (rounded as f64) / (scale as f64);
    if negative { -value } else { value }
}

/// Python's `f'{x:.Nf}'`.
pub fn fixed(x: f64, places: usize) -> String {
    match places {
        0 => format!("{:.0}", x),
        1 => format!("{:.1}", x),
        2 => format!("{:.2}", x),
        3 => format!("{:.3}", x),
        4 => format!("{:.4}", x),
        5 => format!("{:.5}", x),
        6 => format!("{:.6}", x),
        7 => format!("{:.7}", x),
        8 => format!("{:.8}", x),
        9 => format!("{:.9}", x),
        _ => format!("{:.10}", x),
    }
}

/// Python's `f'{x:.N%}'`.
pub fn share(x: f64, places: usize) -> String {
    format!("{}%", fixed(x * 100.0, places))
}

fn strip_zeros(text: &str) -> String {
    if !text.contains('.') {
        return String::from(text);
    }
    let kept = text.trim_end_matches('0');
    String::from(kept.trim_end_matches('.'))
}

/// Python's `f'{x:g}'`: six significant digits, the shorter of fixed and exponent, no trailing zeros.
pub fn general(x: f64) -> String {
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    if x == 0.0 {
        return String::from(if x.is_sign_negative() { "-0" } else { "0" });
    }
    let science = format!("{:.5e}", x);
    let (mantissa, power) = match science.find('e') {
        Some(at) => (String::from(&science[..at]), String::from(&science[at + 1..])),
        None => (science.clone(), String::from("0")),
    };
    let power: i64 = match power.parse::<i64>() {
        Ok(p) => p,
        Err(_) => 0,
    };
    if power >= -4 && power < 6 {
        return strip_zeros(fixed(x, (5 - power) as usize).as_str());
    }
    let sign = if power < 0 { '-' } else { '+' };
    let size = if power < 0 { -power } else { power };
    let digits = if size < 10 { format!("0{}", size) } else { format!("{}", size) };
    format!("{}e{}{}", strip_zeros(mantissa.as_str()), sign, digits)
}

/// A number for a JSON file, read back as the same double.
pub fn write_number(x: f64) -> String {
    if x.is_nan() {
        return String::from("NaN");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "Infinity" } else { "-Infinity" });
    }
    format!("{:e}", x)
}

pub fn num(x: f64) -> Json {
    Json::Number(write_number(x))
}

#[test]
fn reads_amounts_as_deck_does() {
    assert!(si_text("4.7 kohm").unwrap_or(-1.0) == 4700.0);
    assert!(si_text("100 nF").unwrap_or(-1.0) == 1.0000000000000001e-07);
    assert!(si_text("3.3 V").unwrap_or(-1.0) == 3.3);
    assert!(si_text("2 turns").unwrap_or(-1.0) == 2.0);
    assert!(si_text("1.5 mA").unwrap_or(-1.0) == 0.0015);
}

#[test]
fn rounds_as_python_does() {
    // Python rounds the binary value exactly, half to even: 2.675 is a little under, 0.125 is exact.
    assert!(round_to(2.675, 2) == 2.67);
    assert!(round_to(0.5, 0) == 0.0);
    assert!(round_to(1.5, 0) == 2.0);
    assert!(round_to(0.125, 2) == 0.12);
    assert!(round_to(1234.56785, 4) == 1234.5678);
}

#[test]
fn writes_as_python_does() {
    assert!(general(0.0001234).as_str() == "0.0001234");
    assert!(general(123456789.0).as_str() == "1.23457e+08");
    assert!(general(1.5).as_str() == "1.5");
    assert!(general(100.0).as_str() == "100");
    assert!(share(0.1, 1).as_str() == "10.0%");
}
