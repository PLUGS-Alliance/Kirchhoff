//! How Python 3 writes values, so that this port prints what `bench/spec.py` prints, byte for byte.
//!
//! Each function names the Python behaviour it copies. They are here only so that the two can be compared while the
//! Python still runs; once the callers have moved, the plain formats can replace them.

use json::Json;

/// `repr(text)` for a `str`: single quotes, unless the text has a single quote and no double quote.
///
/// Printable characters stay as they are. The rest are escaped as Python escapes them: `\t`, `\n`, `\r`, then `\xhh`,
/// `\uhhhh` or `\Uhhhhhhhh`. Which characters Python calls printable is approximated: controls, separators other
/// than the space, and the common format characters are escaped.
pub fn repr_text(text: &str) -> String {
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
        } else if is_printable(c) {
            out.push(c);
        } else {
            let point = c as u32;
            if point < 0x100 {
                out.push_str(&format!("\\x{}", hex_digits(point, 2)));
            } else if point < 0x10000 {
                out.push_str(&format!("\\u{}", hex_digits(point, 4)));
            } else {
                out.push_str(&format!("\\U{}", hex_digits(point, 8)));
            }
        }
    }
    out.push(quote);
    out
}

fn is_printable(c: char) -> bool {
    if c == ' ' {
        return true;
    }
    if c.is_control() || c.is_whitespace() {
        return false;
    }
    let point = c as u32;
    // Format characters (category Cf) that Python does not print.
    let within = |low: u32, high: u32| low <= point && point <= high;
    !(point == 0xad
        || within(0x600, 0x605)
        || within(0x200b, 0x200f)
        || within(0x202a, 0x202e)
        || within(0x2060, 0x2064)
        || within(0x2066, 0x206f)
        || point == 0xfeff
        || within(0xfff9, 0xfffb))
}

fn hex_digits(value: u32, places: usize) -> String {
    let digits = b"0123456789abcdef";
    let mut out = Vec::new();
    let mut rest = value;
    let mut i = 0;
    while i < places {
        out.push(digits[(rest % 16) as usize]);
        rest /= 16;
        i += 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

/// Whether a JSON number's text is an integer to Python's `json`: no point and no exponent.
fn is_integer(text: &str) -> bool {
    !text.contains('.') && !text.contains('e') && !text.contains('E')
}

/// The number as Python's `json` reads it and `str` writes it: an integer as itself, a float by `repr`.
pub fn number_text(text: &str) -> String {
    if is_integer(text) {
        let (sign, digits) = if let Some(rest) = text.strip_prefix('-') { ("-", rest) } else { ("", text) };
        let digits = digits.trim_start_matches('0');
        if digits.is_empty() {
            return String::from("0");
        }
        return format!("{}{}", sign, digits);
    }
    float_repr(number_value(text))
}

/// The value of a JSON number's text, as Python's `float` reads it: the nearest double.
pub fn number_value(text: &str) -> f64 {
    match text.parse::<f64>() {
        Ok(value) => value,
        Err(_) => f64::NAN,
    }
}

/// `repr(x)` for a float: the fewest digits that read back as `x`, with an exponent below 1e-4 and from 1e16 up,
/// written `1e-05` and `1e+16`.
pub fn float_repr(x: f64) -> String {
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    // Rust's `{:?}` chooses the same digits and the same switch to an exponent; only the exponent is written apart.
    let shown = format!("{:?}", x);
    match shown.find('e') {
        None => shown,
        Some(at) => {
            let (mantissa, exponent) = shown.split_at(at);
            with_python_exponent(mantissa, &exponent[1..])
        }
    }
}

/// `1.5` and `-7` become `1.5e-07`: a sign, and at least two digits.
fn with_python_exponent(mantissa: &str, exponent: &str) -> String {
    let (sign, digits) = if let Some(rest) = exponent.strip_prefix('-') { ('-', rest) } else { ('+', exponent) };
    let digits = digits.trim_start_matches('+');
    let padded = if digits.len() < 2 { format!("0{}", digits) } else { String::from(digits) };
    format!("{}e{}{}", mantissa, sign, padded)
}

/// Python's `format(x, '.6g')`.
///
/// The value is rounded to 6 significant digits, exactly, ties to even. Its exponent `e` after rounding decides the
/// form: a point if `-4 <= e < 6`, an exponent otherwise. Trailing zeros and a bare point are dropped.
pub fn general(x: f64) -> String {
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    // `{:.5e}` rounds exactly, as Python does: "-1.60000e-1".
    let shown = format!("{:.5e}", x);
    let (sign, unsigned) = if let Some(rest) = shown.strip_prefix('-') { ("-", rest) } else { ("", shown.as_str()) };
    let at = unsigned.find('e').unwrap();
    let (mantissa, exponent_text) = unsigned.split_at(at);
    let exponent: i32 = exponent_text[1..].parse().unwrap();
    let mut figures: Vec<u8> = Vec::new();
    for byte in mantissa.bytes() {
        if byte != b'.' {
            figures.push(byte);
        }
    }
    let precision = 6;
    let mut out = String::from(sign);
    if exponent >= -4 && exponent < precision {
        if exponent >= 0 {
            let whole = (exponent + 1) as usize;
            let mut i = 0;
            while i < whole {
                out.push(if i < figures.len() { figures[i] as char } else { '0' });
                i += 1;
            }
            let mut fraction = String::new();
            while i < figures.len() {
                fraction.push(figures[i] as char);
                i += 1;
            }
            let fraction = fraction.trim_end_matches('0');
            if !fraction.is_empty() {
                out.push('.');
                out.push_str(fraction);
            }
        } else {
            let mut fraction = String::new();
            let mut zeros = -exponent - 1;
            while zeros > 0 {
                fraction.push('0');
                zeros -= 1;
            }
            for figure in &figures {
                fraction.push(*figure as char);
            }
            let fraction = fraction.trim_end_matches('0');
            if fraction.is_empty() {
                out.push('0');
            } else {
                out.push_str("0.");
                out.push_str(fraction);
            }
        }
        return out;
    }
    out.push(figures[0] as char);
    let mut fraction = String::new();
    let mut i = 1;
    while i < figures.len() {
        fraction.push(figures[i] as char);
        i += 1;
    }
    let fraction = fraction.trim_end_matches('0');
    if !fraction.is_empty() {
        out.push('.');
        out.push_str(fraction);
    }
    let exponent_digits = format!("{}", exponent);
    out.push_str(&with_python_exponent("", &exponent_digits));
    out
}

/// `str(value)` of what Python's `json` reads: a text as itself, `None`, `True`, numbers, and `repr` inside lists and
/// objects.
pub fn str_of(value: &Json) -> String {
    match value {
        Json::Text(text) => text.clone(),
        _ => repr(value),
    }
}

/// `repr(value)` of what Python's `json` reads.
pub fn repr(value: &Json) -> String {
    match value {
        Json::Null => String::from("None"),
        Json::Bool(true) => String::from("True"),
        Json::Bool(false) => String::from("False"),
        Json::Number(text) => number_text(text),
        Json::Text(text) => repr_text(text),
        Json::List(items) => {
            let mut out = String::from("[");
            let mut first = true;
            for item in items {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                out.push_str(&repr(item));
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
                out.push_str(&repr_text(name));
                out.push_str(": ");
                out.push_str(&repr(item));
            }
            out.push('}');
            out
        }
    }
}

/// The first `count` characters, as `text[:count]` takes them.
pub fn first_chars(text: &str, count: usize) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if out.chars().count() >= count {
            break;
        }
        out.push(c);
    }
    out
}

/// `format(text, '<width')`: spaces after, to `width` characters.
pub fn left(text: &str, width: usize) -> String {
    let mut out = String::from(text);
    let mut have = text.chars().count();
    while have < width {
        out.push(' ');
        have += 1;
    }
    out
}

/// `format(text, '>width')`: spaces before, to `width` characters.
pub fn right(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut have = text.chars().count();
    while have < width {
        out.push(' ');
        have += 1;
    }
    out.push_str(text);
    out
}

/// `json.dumps(value, indent=2, ensure_ascii=False)`.
pub fn dumps(value: &Json) -> String {
    let mut out = String::new();
    dump(value, 0, &mut out);
    out
}

fn indent(level: usize, out: &mut String) {
    let mut i = 0;
    while i < level {
        out.push_str("  ");
        i += 1;
    }
}

fn dump(value: &Json, level: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Number(text) => {
            if is_integer(text) {
                out.push_str(&number_text(text));
            } else {
                let x = number_value(text);
                if x.is_infinite() {
                    out.push_str(if x > 0.0 { "Infinity" } else { "-Infinity" });
                } else {
                    out.push_str(&float_repr(x));
                }
            }
        }
        Json::Text(text) => dump_text(text, out),
        Json::List(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            let mut first = true;
            for item in items {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push('\n');
                indent(level + 1, out);
                dump(item, level + 1, out);
            }
            out.push('\n');
            indent(level, out);
            out.push(']');
        }
        Json::Object(fields) => {
            if fields.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            let mut first = true;
            for (name, item) in fields {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push('\n');
                indent(level + 1, out);
                dump_text(name, out);
                out.push_str(": ");
                dump(item, level + 1, out);
            }
            out.push('\n');
            indent(level, out);
            out.push('}');
        }
    }
}

/// A JSON string as Python's `json` writes it with `ensure_ascii=False`: only `"`, `\` and the controls escaped.
fn dump_text(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            _ => {
                if (c as u32) < 0x20 {
                    out.push_str("\\u");
                    out.push_str(&hex_digits(c as u32, 4));
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_is_python_g() {
        // Each right side is Python's format(x, '.6g').
        assert!(general(0.16) == "0.16");
        assert!(general(1e8) == "1e+08");
        assert!(general(250000.0) == "250000");
        assert!(general(1000000.0) == "1e+06");
        assert!(general(0.0012) == "0.0012");
        assert!(general(0.00001) == "1e-05");
        assert!(general(0.0001) == "0.0001");
        assert!(general(0.0) == "0");
        assert!(general(-0.0) == "-0");
        assert!(general(-2.5) == "-2.5");
        assert!(general(123456789.0) == "1.23457e+08");
        assert!(general(999999.5) == "1e+06");
        assert!(general(1.25) == "1.25");
        assert!(general(61.0) == "61");
        assert!(general(1e-300) == "1e-300");
    }

    #[test]
    fn floats_are_python_repr() {
        assert!(float_repr(0.1) == "0.1");
        assert!(float_repr(1.0) == "1.0");
        assert!(float_repr(1e-5) == "1e-05");
        assert!(float_repr(1e16) == "1e+16");
        assert!(float_repr(1e15) == "1000000000000000.0");
        assert!(float_repr(150000.0) == "150000.0");
        assert!(float_repr(-0.0) == "-0.0");
        assert!(number_text("-0") == "0");
        assert!(number_text("1E2") == "100.0");
    }

    #[test]
    fn texts_are_python_repr() {
        assert!(repr_text("abc") == "'abc'");
        assert!(repr_text("it's") == "\"it's\"");
        assert!(repr_text("a'b\"c") == "'a\\'b\"c'");
        assert!(repr_text("x\ny") == "'x\\ny'");
        assert!(repr_text("é") == "'é'");
    }

    #[test]
    fn dumps_is_python_json() {
        let value = json::parse("{\"a\": [1, 2.50, {}], \"b\": {\"c\": \"d\\u0008é\"}, \"e\": []}").unwrap();
        let want = "{\n  \"a\": [\n    1,\n    2.5,\n    {}\n  ],\n  \"b\": {\n    \"c\": \"d\\bé\"\n  },\n  \"e\": []\n}";
        assert!(dumps(&value) == want);
    }
}
