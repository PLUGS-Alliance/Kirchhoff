//! Numbers and texts as the Python Bench read and wrote them, so that both builders give the same device file and the
//! same sentences. These are methods of reading and writing, and hold no figure of a part or of the family.
//!
//! `si` reads an amount as `bench/deck.py`'s `si` does. `g` writes a number as Python's `'%.6g'`, `text` as
//! `bench/family.py`'s `text`. `str_of` and `repr_of` are Python's `str()` and `repr()` of a value that `json.loads`
//! gave. `round_even` is Python's `round()`.

use json::Json;

/// The prefixes that a unit may have.
const PREFIXES: [(&str, f64); 8] = [
    ("p", 1e-12),
    ("n", 1e-9),
    ("u", 1e-6),
    ("m", 1e-3),
    ("", 1.0),
    ("k", 1e3),
    ("M", 1e6),
    ("G", 1e9),
];

/// The units that a prefix may stand before, in the order that they are tried.
const BASES: [&str; 20] = [
    "ohm", "mm2", "mm3", "degC", "K/W", "Hz", "VAC", "VDC", "ppm", "V", "A", "F", "H", "W", "C", "s", "T", "g", "J", "%",
];

/// Units whose number is taken as it stands. A unit in no list is an error, so that no figure is read a million times
/// too large.
const COUNTS: [&str; 13] = [
    "", "turns", "pieces", "steps", "half-cycles", "readings", "operations", "bytes", "USD", "h", "A2s", "V/us", "W/(m",
];

/// The sizes that `text` writes with a prefix, from the largest.
const SIZES: [(f64, &str); 7] = [(1e6, "M"), (1e3, "k"), (1.0, ""), (1e-3, "m"), (1e-6, "u"), (1e-9, "n"), (1e-12, "p")];

fn is_space(byte: u8) -> bool {
    byte == b' ' || (byte >= 9 && byte <= 13) || (byte >= 28 && byte <= 31)
}

fn prefix(name: &str) -> Option<f64> {
    for (said, size) in PREFIXES {
        if said == name {
            return Some(size);
        }
    }
    None
}

fn among(name: &str, list: &[&str]) -> bool {
    for item in list {
        if *item == name {
            return true;
        }
    }
    false
}

/// A number as Python's `float()` reads the text that `si`'s pattern found: digits with at most one point, and an
/// exponent.
fn float_of(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let mut at = 0;
    let mut out = String::new();
    if at < bytes.len() && bytes[at] == b'-' {
        out.push('-');
        at += 1;
    }
    let mut digits = 0;
    let mut points = 0;
    let mut mantissa = String::new();
    while at < bytes.len() && (bytes[at].is_ascii_digit() || bytes[at] == b'.') {
        if bytes[at] == b'.' {
            points += 1;
        } else {
            digits += 1;
        }
        mantissa.push(bytes[at] as char);
        at += 1;
    }
    if digits == 0 || points > 1 {
        return None;
    }
    if mantissa.starts_with('.') {
        out.push('0');
    }
    out.push_str(mantissa.as_str());
    if mantissa.ends_with('.') {
        out.push('0');
    }
    out.push_str(&text[at..]);
    match out.parse::<f64>() {
        Ok(value) => Some(value),
        Err(_) => None,
    }
}

/// An amount in SI units, as `bench/deck.py`'s `si` reads it: `"4.7 uF"`, `"15 ms"`, `"93 %"`. None where Python
/// raises.
pub fn si(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() && is_space(bytes[at]) {
        at += 1;
    }
    let start = at;
    if at < bytes.len() && bytes[at] == b'-' {
        at += 1;
    }
    let first = at;
    while at < bytes.len() && (bytes[at].is_ascii_digit() || bytes[at] == b'.') {
        at += 1;
    }
    if at == first {
        return None;
    }
    if at < bytes.len() && bytes[at] == b'e' {
        let mut end = at + 1;
        if end < bytes.len() && bytes[end] == b'-' {
            end += 1;
        }
        let digits = end;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end > digits {
            at = end;
        }
    }
    let number = float_of(&text[start..at])?;
    while at < bytes.len() && is_space(bytes[at]) {
        at += 1;
    }
    let unit_start = at;
    while at < bytes.len() && !is_space(bytes[at]) {
        at += 1;
    }
    scaled(number, &text[unit_start..at])
}

fn scaled(number: f64, unit: &str) -> Option<f64> {
    match unit {
        "mm2" => return Some(number * 1e-6),
        "mm3" => return Some(number * 1e-9),
        "mm" => return Some(number * 1e-3),
        "um" => return Some(number * 1e-6),
        "g" => return Some(number * 1e-3),
        "kg" => return Some(number),
        "%" => return Some(number / 100.0),
        _ => {}
    }
    if among(unit, &["degC", "K/W", "VAC", "VDC"]) || (prefix(unit).is_none() && among(unit, &BASES)) {
        return Some(number);
    }
    for base in BASES {
        if unit.ends_with(base) {
            if let Some(size) = prefix(&unit[..unit.len() - base.len()]) {
                return Some(number * size);
            }
        }
    }
    if among(unit, &COUNTS) {
        return Some(number);
    }
    None
}

/// A figure of a device file in SI units: `[amount, mark, source]` or the amount alone.
pub fn si_of(figure: &Json) -> Option<f64> {
    match figure {
        Json::Text(text) => si(text.as_str()),
        Json::List(items) => {
            if items.is_empty() {
                return None;
            }
            match &items[0] {
                Json::Text(text) => si(text.as_str()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The digits and the exponent of a number as `{:.Ne}` or `{:e}` writes it: `"-1.23457e5"`.
fn parts_of(written: &str) -> (bool, String, i32) {
    let negative = written.starts_with('-');
    let mut digits = String::new();
    let mut exponent = String::new();
    let mut after = false;
    for c in written.chars() {
        if c == 'e' {
            after = true;
        } else if after {
            exponent.push(c);
        } else if c.is_ascii_digit() {
            digits.push(c);
        }
    }
    let power = match exponent.parse::<i32>() {
        Ok(power) => power,
        Err(_) => 0,
    };
    (negative, digits, power)
}

fn trimmed(digits: &str) -> &str {
    digits.trim_end_matches('0')
}

/// Python's exponent: a sign and at least two digits.
fn exponent_text(power: i32) -> String {
    let size = if power < 0 { -power } else { power };
    let sign = if power < 0 { "-" } else { "+" };
    if size < 10 {
        format!("e{}0{}", sign, size)
    } else {
        format!("e{}{}", sign, size)
    }
}

/// The digits laid out with the point after `power + 1` of them, and no trailing zeros after the point. With
/// `point_zero`, a whole number keeps `.0`, as Python's `repr` writes it.
fn positional(digits: &str, power: i32, point_zero: bool) -> String {
    let mut whole = String::new();
    let mut fraction = String::new();
    if power >= 0 {
        let take = (power + 1) as usize;
        let mut at = 0;
        for c in digits.chars() {
            if at < take {
                whole.push(c);
            } else {
                fraction.push(c);
            }
            at += 1;
        }
        while at < take {
            whole.push('0');
            at += 1;
        }
    } else {
        whole.push('0');
        let mut zeros = -power - 1;
        while zeros > 0 {
            fraction.push('0');
            zeros -= 1;
        }
        fraction.push_str(digits);
    }
    let fraction = String::from(trimmed(fraction.as_str()));
    if fraction.is_empty() {
        if point_zero {
            whole.push_str(".0");
        }
        whole
    } else {
        format!("{}.{}", whole, fraction)
    }
}

fn not_finite(value: f64) -> Option<String> {
    if value.is_nan() {
        return Some(String::from("nan"));
    }
    if value.is_infinite() {
        return Some(String::from(if value < 0.0 { "-inf" } else { "inf" }));
    }
    None
}

/// Python's `'%.6g' % value`, which is also `format(value, 'g')`.
pub fn g(value: f64) -> String {
    if let Some(text) = not_finite(value) {
        return text;
    }
    let (negative, digits, power) = parts_of(format!("{:.5e}", value).as_str());
    let body = if power >= -4 && power < 6 {
        positional(digits.as_str(), power, false)
    } else {
        let (first, rest) = digits.split_at(1);
        let rest = trimmed(rest);
        if rest.is_empty() {
            format!("{}{}", first, exponent_text(power))
        } else {
            format!("{}.{}{}", first, rest, exponent_text(power))
        }
    };
    if negative { format!("-{}", body) } else { body }
}

/// Python's `repr()` of a float: the fewest digits that read back as it.
pub fn repr_float(value: f64) -> String {
    if let Some(text) = not_finite(value) {
        return text;
    }
    let (negative, digits, power) = parts_of(format!("{:e}", value).as_str());
    let body = if power >= -4 && power < 16 {
        positional(digits.as_str(), power, true)
    } else {
        let (first, rest) = digits.split_at(1);
        let rest = trimmed(rest);
        if rest.is_empty() {
            format!("{}{}", first, exponent_text(power))
        } else {
            format!("{}.{}{}", first, rest, exponent_text(power))
        }
    };
    if negative { format!("-{}", body) } else { body }
}

/// `bench/family.py`'s `text`: a number with a prefix and its unit, `"5.4 uH"`.
pub fn text(number: f64, unit: &str) -> String {
    let size = if number < 0.0 { -number } else { number };
    for (step, name) in SIZES {
        if size >= step * 0.9999 {
            return format!("{} {}{}", g(number / step), name, unit);
        }
    }
    format!("0 {}", unit)
}

/// Python's `round()`: to the nearest whole number, and a half to the even one.
pub fn round_even(value: f64) -> i64 {
    let below = value.floor();
    let over = value - below;
    let whole = if over < 0.5 {
        below
    } else if over > 0.5 {
        below + 1.0
    } else if (below / 2.0).floor() * 2.0 == below {
        below
    } else {
        below + 1.0
    };
    whole as i64
}

/// Whether a JSON number is an integer to Python's `json`.
fn is_whole(text: &str) -> bool {
    !(text.contains('.') || text.contains('e') || text.contains('E'))
}

/// A JSON number as Python's `str()` writes what `json.loads` gave.
pub fn number_text(text: &str) -> String {
    if is_whole(text) {
        if text == "-0" {
            return String::from("0");
        }
        return String::from(text);
    }
    match text.parse::<f64>() {
        Ok(value) => repr_float(value),
        Err(_) => String::from(text),
    }
}

/// Python's `str()` of a value that `json.loads` gave.
pub fn str_of(value: &Json) -> String {
    match value {
        Json::Text(text) => text.clone(),
        _ => repr_of(value),
    }
}

/// Python's `repr()` of a value that `json.loads` gave.
pub fn repr_of(value: &Json) -> String {
    match value {
        Json::Null => String::from("None"),
        Json::Bool(true) => String::from("True"),
        Json::Bool(false) => String::from("False"),
        Json::Number(text) => number_text(text.as_str()),
        Json::Text(text) => quoted(text.as_str()),
        Json::List(items) => {
            let mut out = String::from("[");
            let mut first = true;
            for item in items {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                out.push_str(repr_of(item).as_str());
            }
            out.push(']');
            out
        }
        Json::Object(fields) => {
            let mut out = String::from("{");
            let mut first = true;
            for (name, item) in fields {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                out.push_str(quoted(name.as_str()).as_str());
                out.push_str(": ");
                out.push_str(repr_of(item).as_str());
            }
            out.push('}');
            out
        }
    }
}

fn hex_digits(value: u32, count: u32) -> String {
    let mut out = String::new();
    let mut left = count;
    while left > 0 {
        left -= 1;
        let digit = (value >> (4 * left)) & 15;
        out.push(if digit < 10 { (b'0' + digit as u8) as char } else { (b'a' + (digit as u8 - 10)) as char });
    }
    out
}

/// Whether Python's `str.isprintable` holds for a character, near enough for names: the controls and the spaces
/// other than ' ' are not.
fn printable(c: char) -> bool {
    let code = c as u32;
    !(code < 32 || (code >= 127 && code <= 160) || code == 173 || code == 0x2028 || code == 0x2029)
}

/// Python's `repr()` of a text.
pub fn quoted(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in text.chars() {
        if c == quote || c == '\\' {
            out.push('\\');
            out.push(c);
        } else if c == '\t' {
            out.push_str("\\t");
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if !printable(c) {
            let code = c as u32;
            if code < 256 {
                out.push_str("\\x");
                out.push_str(hex_digits(code, 2).as_str());
            } else if code < 65536 {
                out.push_str("\\u");
                out.push_str(hex_digits(code, 4).as_str());
            } else {
                out.push_str("\\U");
                out.push_str(hex_digits(code, 8).as_str());
            }
        } else {
            out.push(c);
        }
    }
    out.push(quote);
    out
}

/// Python's `str.upper()`.
pub fn upper(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        for big in c.to_uppercase() {
            out.push(big);
        }
    }
    out
}

/// A number for a device file. Any text that reads back as the same float will do.
pub fn number(value: f64) -> Json {
    Json::Number(repr_float(value))
}

/// A whole number for a device file.
pub fn whole(value: i64) -> Json {
    Json::Number(format!("{}", value))
}
