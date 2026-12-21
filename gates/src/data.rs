//! Reading the data files: small helpers over `json::Json`, and the ports through which the core gets its limits.

use json::Json;

pub fn field<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key)
}

pub fn text<'a>(value: &'a Json) -> Option<&'a str> {
    match value {
        Json::Text(t) => Some(t.as_str()),
        _ => None,
    }
}

pub fn text_at<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    match value.get(key) {
        Some(found) => text(found),
        None => None,
    }
}

pub fn fields(value: &Json) -> Vec<(String, Json)> {
    match value {
        Json::Object(all) => all.clone(),
        _ => Vec::new(),
    }
}

pub fn items(value: &Json) -> Vec<Json> {
    match value {
        Json::List(all) => all.clone(),
        _ => Vec::new(),
    }
}

pub fn has(value: &Json, key: &str) -> bool {
    value.get(key).is_some()
}

pub fn number(value: &Json) -> Result<f64, String> {
    match value {
        Json::Number(t) => crate::amount::number(t.as_str()),
        Json::Bool(true) => Ok(1.0),
        Json::Bool(false) => Ok(0.0),
        _ => Err(String::from("a value that is no number")),
    }
}

pub fn number_at(value: &Json, key: &str) -> Result<f64, String> {
    match value.get(key) {
        Some(found) => number(found),
        None => Err(format!("no number '{}'", key)),
    }
}

/// `value[a][b]...`, as Python's indexing: a key that is missing is an error that names it.
pub fn path<'a>(value: &'a Json, keys: &[&str]) -> Result<&'a Json, String> {
    let mut at = value;
    for key in keys {
        at = match at.get(key) {
            Some(found) => found,
            None => return Err(format!("KeyError: '{}'", key)),
        };
    }
    Ok(at)
}

/// The Specification port: one limit, in SI units, by its key. A key that the specification lacks is refused, never guessed.
pub trait Limits {
    fn limit(&self, key: &str) -> Result<f64, String>;
}

/// An adapter: limits that the caller has read already, as `{key: value}` in SI units, such as what
/// `bench/spec.py`'s `limit` gives for each key under one profile.
pub struct Given {
    pub values: Vec<(String, f64)>,
}

impl Given {
    pub fn from_json(value: &Json) -> Result<Given, String> {
        let mut values = Vec::new();
        for (key, said) in fields(value) {
            if let Ok(amount) = number(&said) {
                values.push((key, amount));
            }
        }
        Ok(Given { values })
    }
}

impl Limits for Given {
    fn limit(&self, key: &str) -> Result<f64, String> {
        for (name, value) in &self.values {
            if name.as_str() == key {
                return Ok(*value);
            }
        }
        Err(format!("the class has no limit '{}'", key))
    }
}

/// Whether this field of an object is `true`.
pub fn is_true(value: &Json, key: &str) -> bool {
    match value.get(key) {
        Some(Json::Bool(yes)) => *yes,
        _ => false,
    }
}
