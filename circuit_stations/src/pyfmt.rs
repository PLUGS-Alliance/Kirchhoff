//! Numbers written as the Python Bench writes them, so that a deck is the same text, byte for byte, and a finding the
//! same words: `format(x, '.Ng')`, `format(x, '.Nf')`, `format(x, '.N%')`, `repr(x)`, `round(x)` and `round(x, n)`.

/// Python's `round(x, digits)` for a double.
pub fn round_to(x: f64, digits: u32) -> f64 {
    gates::amount::round_to(x, digits)
}

/// Python's `round(x)`: the nearest whole number, ties to even, as an integer.
pub fn round_int(x: f64) -> i64 {
    round_to(x, 0) as i64
}

/// `repr(x)` of a float.
pub fn repr(x: f64) -> String {
    spec_core::python::float_repr(x)
}

/// x in exponent form with `after` digits after the point, rounded once and correctly: "d.ddde±n".
fn science(x: f64, after: usize) -> String {
    match after {
        0 => format!("{:.0e}", x),
        1 => format!("{:.1e}", x),
        2 => format!("{:.2e}", x),
        3 => format!("{:.3e}", x),
        4 => format!("{:.4e}", x),
        5 => format!("{:.5e}", x),
        6 => format!("{:.6e}", x),
        7 => format!("{:.7e}", x),
        8 => format!("{:.8e}", x),
        9 => format!("{:.9e}", x),
        10 => format!("{:.10e}", x),
        11 => format!("{:.11e}", x),
        12 => format!("{:.12e}", x),
        13 => format!("{:.13e}", x),
        14 => format!("{:.14e}", x),
        15 => format!("{:.15e}", x),
        _ => format!("{:.16e}", x),
    }
}

fn strip(text: String) -> String {
    if !text.contains('.') {
        return text;
    }
    let kept = text.trim_end_matches('0');
    String::from(kept.trim_end_matches('.'))
}

/// Python's `format(x, '.{precision}g')`: `precision` significant digits, rounded once, in fixed form when the
/// exponent is from -4 to below the precision, and with no zeros at the end.
pub fn g(x: f64, precision: usize) -> String {
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    let precision = if precision == 0 { 1 } else { precision };
    if x == 0.0 {
        return String::from(if x.is_sign_negative() { "-0" } else { "0" });
    }
    let text = science(x, precision - 1);
    let (negative, body) = if text.starts_with('-') { (true, &text[1..]) } else { (false, &text[..]) };
    let (mantissa, power) = match body.find('e') {
        Some(at) => (&body[..at], &body[at + 1..]),
        None => (body, "0"),
    };
    let power: i64 = match power.parse::<i64>() {
        Ok(p) => p,
        Err(_) => 0,
    };
    let mut digits = String::new();
    for c in mantissa.chars() {
        if c != '.' {
            digits.push(c);
        }
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if power >= -4 && power < precision as i64 {
        if power >= 0 {
            let whole = (power + 1) as usize;
            out.push_str(&digits[..whole]);
            out.push_str(&strip(format!(".{}", &digits[whole..])));
            if out.ends_with('.') {
                out.pop();
            }
        } else {
            let mut fraction = String::new();
            let mut k = 0;
            while k < (-power - 1) as usize {
                fraction.push('0');
                k += 1;
            }
            fraction.push_str(&digits);
            out.push_str(&strip(format!("0.{}", fraction)));
        }
        return out;
    }
    let mut lead = String::new();
    lead.push_str(&digits[..1]);
    if digits.len() > 1 {
        lead.push('.');
        lead.push_str(&digits[1..]);
    }
    out.push_str(&strip(lead));
    let size = if power < 0 { -power } else { power };
    out.push_str(&format!("e{}{}{}", if power < 0 { '-' } else { '+' }, if size < 10 { "0" } else { "" }, size));
    out
}

/// Python's `format(x, 'g')`.
pub fn general(x: f64) -> String {
    g(x, 6)
}

/// Python's `format(x, '.{places}f')`.
pub fn fixed(x: f64, places: usize) -> String {
    gates::amount::fixed(x, places)
}

/// Python's `format(x, '.{places}%')`.
pub fn percent(x: f64, places: usize) -> String {
    format!("{}%", fixed(x * 100.0, places))
}

/// A number of a JSON file as Python's `str` writes what `json.load` made of it: an int as it stands, a float as its
/// `repr`.
pub fn json_number(text: &str) -> String {
    if text.contains('.') || text.contains('e') || text.contains('E') {
        match text.parse::<f64>() {
            Ok(x) => repr(x),
            Err(_) => String::from(text),
        }
    } else {
        String::from(text)
    }
}

/// Fills a template of bench/circuit.json, as Python's `str.format` does with keywords: `{name}` takes the value's
/// text as it stands, `{name:.Ng}` and `{name:g}` format a number.
pub fn fill(template: &str, values: &[(&str, Value)]) -> Result<String, String> {
    let mut out = String::new();
    let bytes = template.as_bytes();
    let mut k = 0;
    while k < bytes.len() {
        if bytes[k] == b'{' {
            let mut end = k + 1;
            while end < bytes.len() && bytes[end] != b'}' {
                end += 1;
            }
            if end >= bytes.len() {
                return Err(format!("a template with an open brace: {}", template));
            }
            let inside = &template[k + 1..end];
            let (name, spec) = match inside.find(':') {
                Some(at) => (&inside[..at], &inside[at + 1..]),
                None => (inside, ""),
            };
            let mut found = None;
            for (key, value) in values {
                if *key == name {
                    found = Some(value);
                }
            }
            let Some(value) = found else {
                return Err(format!("KeyError: '{}'", name));
            };
            out.push_str(&value.format(spec)?);
            k = end + 1;
        } else {
            let start = k;
            while k < bytes.len() && bytes[k] != b'{' {
                k += 1;
            }
            out.push_str(&template[start..k]);
        }
    }
    Ok(out)
}

/// A value for a template.
pub enum Value {
    Number(f64),
    Text(String),
}

impl Value {
    fn format(&self, spec: &str) -> Result<String, String> {
        match self {
            Value::Text(text) => {
                if spec.is_empty() {
                    Ok(text.clone())
                } else {
                    Err(format!("a text with a format: {}", spec))
                }
            }
            Value::Number(x) => {
                if spec.is_empty() {
                    Ok(repr(*x))
                } else if spec == "g" {
                    Ok(general(*x))
                } else if spec.starts_with('.') && spec.ends_with('g') {
                    match spec[1..spec.len() - 1].parse::<usize>() {
                        Ok(p) => Ok(g(*x, p)),
                        Err(_) => Err(format!("a format that nobody here knows: {}", spec)),
                    }
                } else {
                    Err(format!("a format that nobody here knows: {}", spec))
                }
            }
        }
    }
}

#[test]
fn writes_g_as_python_does() {
    assert!(g(1.0, 9).as_str() == "1");
    assert!(g(-0.0, 6).as_str() == "-0");
    assert!(g(0.0001, 6).as_str() == "0.0001");
    assert!(g(0.00001, 6).as_str() == "1e-05");
    assert!(g(123456789.0, 6).as_str() == "1.23457e+08");
    assert!(g(123456789.0, 9).as_str() == "123456789");
    assert!(g(1234567890.0, 9).as_str() == "1.23456789e+09");
    assert!(g(169.70562748477141, 9).as_str() == "169.705627");
    assert!(g(376.99111843077515, 9).as_str() == "376.991118");
    assert!(g(6.04e-6, 6).as_str() == "6.04e-06");
    assert!(g(0.0125, 12).as_str() == "0.0125");
    assert!(g(1e-8 + 0.0001, 12).as_str() == "0.00010001");
    assert!(g(100.0, 6).as_str() == "100");
    assert!(g(1e16, 12).as_str() == "1e+16");
}

#[test]
fn rounds_ties_to_even_as_python_does() {
    assert!(fixed(0.5, 0).as_str() == "0");
    assert!(fixed(2.5, 0).as_str() == "2");
    assert!(fixed(0.125, 2).as_str() == "0.12");
    assert!(percent(0.125, 0).as_str() == "12%");
    assert!(percent(0.25, 0).as_str() == "25%");
    assert!(g(0.5, 1).as_str() == "0.5");
    assert!(g(2.5, 1).as_str() == "2");
    assert!(g(0.125, 2).as_str() == "0.12");
}

#[test]
fn fills_templates() {
    let got = fill("Cgen a b 6.04e-6 IC={charged:.6g} {line} {x:g}", &[("charged", Value::Number(1234.5678)), ("line", Value::Text(String::from("plug_l"))), ("x", Value::Number(1.0))]);
    assert!(matches!(got, Ok(text) if text.as_str() == "Cgen a b 6.04e-6 IC=1234.57 plug_l 1"));
}
