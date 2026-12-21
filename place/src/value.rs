//! A JSON value as Python's `json` module sees one, and Python's ways of writing numbers and JSON, so that this crate
//! writes what `stages/` writes. An integer stays an integer and a float a float, as they do in Python. The writer is
//! `json.dumps`: `", "` and `": "` between items, `\uXXXX` for every character past ASCII, a float as `repr` writes it,
//! and `Infinity` and `NaN` as Python writes them.

use json::Json;

#[derive(Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

pub fn s(text: &str) -> Value {
    Value::Str(String::from(text))
}

pub fn f(x: f64) -> Value {
    Value::Float(x)
}

pub fn i(x: i64) -> Value {
    Value::Int(x)
}

pub fn b(x: bool) -> Value {
    Value::Bool(x)
}

pub fn floats(xs: &[f64]) -> Value {
    let mut out = Vec::new();
    for x in xs {
        out.push(Value::Float(*x));
    }
    Value::List(out)
}

pub fn texts(xs: &[String]) -> Value {
    let mut out = Vec::new();
    for x in xs {
        out.push(Value::Str(x.clone()));
    }
    Value::List(out)
}

pub fn obj(fields: Vec<(&str, Value)>) -> Value {
    let mut all = Vec::new();
    for (k, v) in fields {
        all.push((String::from(k), v));
    }
    Value::Obj(all)
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        if let Value::Obj(fields) = self {
            for (k, v) in fields {
                if k.as_str() == key {
                    return Some(v);
                }
            }
        }
        None
    }

    /// The value at a key, which must be there.
    pub fn at(&self, key: &str) -> &Value {
        match self.get(key) {
            Some(v) => v,
            None => panic!("no key {}", key),
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn num(&self) -> f64 {
        match self {
            Value::Int(x) => *x as f64,
            Value::Float(x) => *x,
            Value::Bool(true) => 1.0,
            Value::Bool(false) => 0.0,
            _ => panic!("not a number"),
        }
    }

    pub fn int(&self) -> i64 {
        match self {
            Value::Int(x) => *x,
            Value::Float(x) => *x as i64,
            _ => panic!("not an integer"),
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Value::Str(t) => t.as_str(),
            _ => panic!("not a text"),
        }
    }

    pub fn truth(&self) -> bool {
        match self {
            Value::Bool(x) => *x,
            Value::Null => false,
            Value::Int(x) => *x != 0,
            Value::Float(x) => *x != 0.0,
            Value::Str(t) => t.len() > 0,
            Value::List(x) => x.len() > 0,
            Value::Obj(x) => x.len() > 0,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Value::Int(_) | Value::Float(_))
    }

    pub fn list(&self) -> &Vec<Value> {
        match self {
            Value::List(x) => x,
            _ => panic!("not a list"),
        }
    }

    pub fn fields(&self) -> &Vec<(String, Value)> {
        match self {
            Value::Obj(x) => x,
            _ => panic!("not an object"),
        }
    }

    pub fn nums(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for v in self.list() {
            out.push(v.num());
        }
        out
    }

    /// Sets a key, replacing it in place if it is there, as a Python dict does.
    pub fn set(&mut self, key: &str, value: Value) {
        if let Value::Obj(fields) = self {
            for pair in fields.iter_mut() {
                if pair.0.as_str() == key {
                    pair.1 = value;
                    return;
                }
            }
            fields.push((String::from(key), value));
        }
    }

    pub fn get_mut(&mut self, key: &str) -> &mut Value {
        if let Value::Obj(fields) = self {
            for pair in fields.iter_mut() {
                if pair.0.as_str() == key {
                    return &mut pair.1;
                }
            }
        }
        panic!("no key {}", key)
    }

    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                for k in 0..a.len() {
                    if !a[k].equals(&b[k]) {
                        return false;
                    }
                }
                true
            }
            (Value::Obj(a), Value::Obj(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                for (k, v) in a {
                    match other.get(k) {
                        Some(w) => {
                            if !v.equals(w) {
                                return false;
                            }
                        }
                        None => return false,
                    }
                }
                true
            }
            (x, y) => x.is_number() && y.is_number() && x.num() == y.num(),
        }
    }

    /// `json.dumps(self)`, or with `indent=1` when `indent` is set; keys sorted when `sort` is set.
    pub fn dumps(&self, indent: bool, sort: bool) -> String {
        let mut out = String::new();
        self.write(&mut out, indent, sort, 0);
        out
    }

    /// `json.dumps(self, separators=(',', ':'))`: no spaces, keys in their order.
    pub fn dumps_compact(&self) -> String {
        let mut out = String::new();
        self.write_compact(&mut out);
        out
    }

    fn write_compact(&self, out: &mut String) {
        match self {
            Value::List(items) => {
                out.push('[');
                let mut first = true;
                for item in items {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    item.write_compact(out);
                }
                out.push(']');
            }
            Value::Obj(fields) => {
                out.push('{');
                let mut first = true;
                for (k, v) in fields {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    quote(k, out);
                    out.push(':');
                    v.write_compact(out);
                }
                out.push('}');
            }
            _ => self.write(out, false, false, 0),
        }
    }

    fn write(&self, out: &mut String, indent: bool, sort: bool, depth: usize) {
        match self {
            Value::Null => out.push_str("null"),
            Value::Bool(true) => out.push_str("true"),
            Value::Bool(false) => out.push_str("false"),
            Value::Int(x) => out.push_str(&format!("{}", x)),
            Value::Float(x) => out.push_str(&float_json(*x)),
            Value::Str(t) => quote(t, out),
            Value::List(items) => {
                if items.len() == 0 {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                let mut first = true;
                for item in items {
                    if !first {
                        out.push(',');
                        if !indent {
                            out.push(' ');
                        }
                    }
                    first = false;
                    if indent {
                        newline(out, depth + 1);
                    }
                    item.write(out, indent, sort, depth + 1);
                }
                if indent {
                    newline(out, depth);
                }
                out.push(']');
            }
            Value::Obj(fields) => {
                if fields.len() == 0 {
                    out.push_str("{}");
                    return;
                }
                let mut order: Vec<usize> = (0..fields.len()).collect();
                if sort {
                    order.sort_by(|a, b| fields[*a].0.cmp(&fields[*b].0));
                }
                out.push('{');
                let mut first = true;
                for k in order {
                    if !first {
                        out.push(',');
                        if !indent {
                            out.push(' ');
                        }
                    }
                    first = false;
                    if indent {
                        newline(out, depth + 1);
                    }
                    quote(&fields[k].0, out);
                    out.push_str(": ");
                    fields[k].1.write(out, indent, sort, depth + 1);
                }
                if indent {
                    newline(out, depth);
                }
                out.push('}');
            }
        }
    }
}

fn newline(out: &mut String, depth: usize) {
    out.push('\n');
    for _ in 0..depth {
        out.push(' ');
    }
}

fn hex4(out: &mut String, unit: u32) {
    let digits = b"0123456789abcdef";
    out.push('\\');
    out.push('u');
    let mut shift = 12;
    loop {
        out.push(digits[((unit >> shift) & 15) as usize] as char);
        if shift == 0 {
            break;
        }
        shift -= 4;
    }
}

/// A text as `json.dumps` quotes it, with `ensure_ascii`.
fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        let code = c as u32;
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            _ => {
                if code < 32 || (code > 126 && code < 0x10000) {
                    hex4(out, code);
                } else if code >= 0x10000 {
                    let v = code - 0x10000;
                    hex4(out, 0xD800 + (v >> 10));
                    hex4(out, 0xDC00 + (v & 0x3FF));
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push('"');
}

/// The shortest digits that read back as `x`, and the exponent of the first: x = 0.d1d2... 10^point.
fn shortest(x: f64) -> (String, i32) {
    let text = format!("{:e}", x.abs());
    let (mantissa, exponent) = match text.find('e') {
        Some(at) => (&text[..at], &text[at + 1..]),
        None => (text.as_str(), "0"),
    };
    let mut digits = String::new();
    for c in mantissa.chars() {
        if c != '.' {
            digits.push(c);
        }
    }
    let e: i32 = exponent.parse().unwrap();
    (digits, e + 1)
}

/// `repr(x)` in Python.
pub fn repr(x: f64) -> String {
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    let sign = if x.is_sign_negative() { "-" } else { "" };
    if x == 0.0 {
        return format!("{}0.0", sign);
    }
    let (digits, point) = shortest(x);
    let n = digits.len() as i32;
    let mut out = String::from(sign);
    if point <= -4 || point > 16 {
        out.push_str(&digits[..1]);
        if n > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        let e = point - 1;
        out.push('e');
        out.push(if e < 0 { '-' } else { '+' });
        let size = e.abs();
        if size < 10 {
            out.push('0');
        }
        out.push_str(&format!("{}", size));
    } else if point <= 0 {
        out.push_str("0.");
        for _ in 0..(-point) {
            out.push('0');
        }
        out.push_str(&digits);
    } else if point < n {
        out.push_str(&digits[..point as usize]);
        out.push('.');
        out.push_str(&digits[point as usize..]);
    } else {
        out.push_str(&digits);
        for _ in 0..(point - n) {
            out.push('0');
        }
        out.push_str(".0");
    }
    out
}

/// A float as `json.dumps` writes it.
pub fn float_json(x: f64) -> String {
    if x.is_nan() {
        return String::from("NaN");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "Infinity" } else { "-Infinity" });
    }
    repr(x)
}

/// `f'{x:.Nf}'` in Python: the exact value of the double, rounded half to even at N places.
pub fn fixed(x: f64, places: usize) -> String {
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    format!("{:.*}", places, x)
}

/// `round(x, N)` in Python: the double nearest the exact value rounded half to even at N places.
pub fn round_to(x: f64, places: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    fixed(x, places).parse().unwrap()
}

/// `f'{x:.Pg}'` in Python: P significant digits (at least 1), trailing zeros dropped, and an exponent when the decimal
/// exponent is under -4 or at least P.
pub fn general_p(x: f64, precision: usize) -> String {
    let p = if precision == 0 { 1 } else { precision };
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    if x == 0.0 {
        return String::from(if x.is_sign_negative() { "-0" } else { "0" });
    }
    let text = format!("{:.*e}", p - 1, x);
    let at = text.find('e').unwrap();
    let e: i32 = text[at + 1..].parse().unwrap();
    if e < -4 || e >= p as i32 {
        let mut mantissa = String::from(&text[..at]);
        if mantissa.contains('.') {
            while mantissa.ends_with('0') {
                mantissa.pop();
            }
            if mantissa.ends_with('.') {
                mantissa.pop();
            }
        }
        let size = e.abs();
        return format!("{}e{}{}{}", mantissa, if e < 0 { '-' } else { '+' }, if size < 10 { "0" } else { "" }, size);
    }
    let mut out = format!("{:.*}", (p as i32 - 1 - e) as usize, x);
    if out.contains('.') {
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with('.') {
            out.pop();
        }
    }
    out
}

/// `f'{x:.N%}'` in Python: x times 100 as a double, at N places, and a percent sign.
pub fn percent(x: f64, places: usize) -> String {
    let mut out = fixed(x * 100.0, places);
    out.push('%');
    out
}

/// Commas between each three digits of the whole part of a number already written out, as Python's `,` option.
fn commas(text: &str) -> String {
    let (sign, rest) = if text.starts_with('-') { ("-", &text[1..]) } else { ("", text) };
    let (whole, tail) = match rest.find('.') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    let digits: Vec<char> = whole.chars().collect();
    let mut out = String::from(sign);
    for (k, c) in digits.iter().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            out.push(',');
        }
        out.push(*c);
    }
    out.push_str(tail);
    out
}

/// `f'{x:,.Nf}'` in Python.
pub fn thousands(x: f64, places: usize) -> String {
    commas(&fixed(x, places))
}

/// `f'{n:,}'` of a Python int.
pub fn int_thousands(n: i64) -> String {
    commas(&format!("{}", n))
}

/// `f'{x:g}'` in Python: six significant digits, trailing zeros dropped, and an exponent outside 1e-4 to 1e6.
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
    let text = format!("{:.5e}", x);
    let at = text.find('e').unwrap();
    let e: i32 = text[at + 1..].parse().unwrap();
    if e < -4 || e >= 6 {
        let mut mantissa = String::from(&text[..at]);
        if mantissa.contains('.') {
            while mantissa.ends_with('0') {
                mantissa.pop();
            }
            if mantissa.ends_with('.') {
                mantissa.pop();
            }
        }
        let size = e.abs();
        return format!("{}e{}{}{}", mantissa, if e < 0 { '-' } else { '+' }, if size < 10 { "0" } else { "" }, size);
    }
    let mut out = format!("{:.*}", (5 - e) as usize, x);
    if out.contains('.') {
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with('.') {
            out.pop();
        }
    }
    out
}

/// `str(x)` of a Python number held as a value: an int as it is, a float as `repr`.
pub fn py_str(v: &Value) -> String {
    match v {
        Value::Int(x) => format!("{}", x),
        Value::Float(x) => repr(*x),
        Value::Str(t) => t.clone(),
        _ => String::from("?"),
    }
}

/// Reads JSON text into a value, through the repository's JSON reader. A number with a point or an exponent is a float.
pub fn parse(text: &str) -> Result<Value, String> {
    let read = json::parse(text)?;
    Ok(from_json(&read))
}

fn from_json(j: &Json) -> Value {
    match j {
        Json::Null => Value::Null,
        Json::Bool(x) => Value::Bool(*x),
        Json::Number(text) => {
            if text.contains('.') || text.contains('e') || text.contains('E') {
                Value::Float(text.parse().unwrap())
            } else {
                Value::Int(text.parse().unwrap())
            }
        }
        Json::Text(t) => Value::Str(t.clone()),
        Json::List(items) => {
            let mut out = Vec::new();
            for item in items {
                out.push(from_json(item));
            }
            Value::List(out)
        }
        Json::Object(fields) => {
            let mut out = Vec::new();
            for (k, v) in fields {
                out.push((k.clone(), from_json(v)));
            }
            Value::Obj(out)
        }
    }
}
