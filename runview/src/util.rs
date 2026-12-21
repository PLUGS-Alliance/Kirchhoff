//! Small readers of pyjson values, so that a missing key reads as nothing and never stops the page.

use pyjson::Value;

/// A number, from an int or a float; None for anything else.
pub fn num(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Int(text)) => Some(pyjson::format::read_float(text)),
        Some(Value::Float(x)) => Some(*x),
        _ => None,
    }
}

/// A text, or "" for anything else.
pub fn text(v: Option<&Value>) -> String {
    match v {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// The items of a list, or none.
pub fn items(v: Option<&Value>) -> Vec<&Value> {
    let mut out = Vec::new();
    if let Some(Value::List(xs)) = v {
        for x in xs {
            out.push(x);
        }
    }
    out
}

/// The fields of an object, or none.
pub fn fields(v: Option<&Value>) -> Vec<(&str, &Value)> {
    let mut out = Vec::new();
    if let Some(Value::Object(fs)) = v {
        for (k, x) in fs {
            out.push((k.as_str(), x));
        }
    }
    out
}

/// A value at a path of keys.
pub fn at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut here = v;
    for key in path {
        match here.get(key) {
            Some(next) => here = next,
            None => return None,
        }
    }
    Some(here)
}

pub fn t(s: &str) -> Value {
    Value::Text(String::from(s))
}

pub fn f(x: f64) -> Value {
    if x.is_finite() {
        Value::Float(x)
    } else {
        Value::Null
    }
}

pub fn opt(x: Option<f64>) -> Value {
    match x {
        Some(v) => f(v),
        None => Value::Null,
    }
}

pub fn n(x: usize) -> Value {
    pyjson::int(x as i128)
}

/// `x` rounded to `places` decimals, as Python's `round` gives it.
pub fn round(x: f64, places: i64) -> f64 {
    if x.is_finite() {
        pyjson::round_float(x, places)
    } else {
        x
    }
}

/// The copy of a value, or null.
pub fn copy(v: Option<&Value>) -> Value {
    match v {
        Some(x) => x.clone(),
        None => Value::Null,
    }
}

/// A list of texts.
pub fn texts(words: &[String]) -> Value {
    let mut out = Vec::new();
    for w in words {
        out.push(Value::Text(w.clone()));
    }
    Value::List(out)
}
