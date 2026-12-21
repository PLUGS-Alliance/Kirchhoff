//! What faults.py does with a JSON value, as Python does it: `d[key]` and its errors, `key in d`, `==`, truth, and
//! `str`. A refusal carries Python's kind of error and its text, so that `str(fault)` prints the same.

use pyjson::Value;

/// A Python error that `apply` raises: its kind and what `str(fault)` prints.
#[derive(Clone)]
pub enum Refused {
    /// `ValueError(text)`.
    Value(String),
    /// `KeyError(key)`: `str` of it is the key's `repr`.
    Key(String),
    /// `TypeError(text)`.
    Type(String),
    /// `AttributeError(text)`, which faults.py's `plant` does not catch.
    Attribute(String),
    /// The edit changed more or less than its row says. A fault of this program, never of a row: Python has none.
    Broken(String),
}

impl Refused {
    /// `str(fault)`.
    pub fn text(&self) -> String {
        match self {
            Refused::Value(text) => text.clone(),
            Refused::Key(key) => pyjson::repr_text(key),
            Refused::Type(text) => text.clone(),
            Refused::Attribute(text) => text.clone(),
            Refused::Broken(text) => text.clone(),
        }
    }

    /// `type(fault).__name__`.
    pub fn name(&self) -> &'static str {
        match self {
            Refused::Value(_) => "ValueError",
            Refused::Key(_) => "KeyError",
            Refused::Type(_) => "TypeError",
            Refused::Attribute(_) => "AttributeError",
            Refused::Broken(_) => "Broken",
        }
    }
}

/// `str(value)`.
pub fn str_of(value: &Value) -> String {
    pyjson::str_of(value)
}

/// Python's name of a value's type.
pub fn type_name(value: &Value) -> &'static str {
    value.type_name()
}

/// `value[key]` for a text key: the field of a dict, else Python's error.
pub fn index<'a>(value: &'a Value, key: &str) -> Result<&'a Value, Refused> {
    match value {
        Value::Object(fields) => {
            for (name, item) in fields {
                if name.as_str() == key {
                    return Ok(item);
                }
            }
            Err(Refused::Key(String::from(key)))
        }
        Value::List(_) => Err(Refused::Type(String::from("list indices must be integers or slices, not str"))),
        Value::Text(_) => Err(Refused::Type(String::from("string indices must be integers, not 'str'"))),
        other => Err(Refused::Type(format!("'{}' object is not subscriptable", type_name(other)))),
    }
}

/// `value[key]` to change: the field of a dict, else Python's error.
pub fn index_mut<'a>(value: &'a mut Value, key: &str) -> Result<&'a mut Value, Refused> {
    match value {
        Value::Object(fields) => {
            let mut i = 0;
            while i < fields.len() {
                if fields[i].0.as_str() == key {
                    return Ok(&mut fields[i].1);
                }
                i += 1;
            }
            Err(Refused::Key(String::from(key)))
        }
        Value::List(_) => Err(Refused::Type(String::from("list indices must be integers or slices, not str"))),
        Value::Text(_) => Err(Refused::Type(String::from("'str' object does not support item assignment"))),
        other => Err(Refused::Type(format!("'{}' object does not support item assignment", type_name(other)))),
    }
}

/// `value.get(key)`: the field, or `None` (`Value::Null` stands for it).
pub fn get(value: &Value, key: &str) -> Value {
    match value.get(key) {
        Some(item) => item.clone(),
        None => Value::Null,
    }
}

/// `bool(value)`.
pub fn truthy(value: &Value) -> bool {
    value.truthy()
}

/// `a == b`, as Python compares what `json.loads` gives: numbers by value (a `bool` is 0 or 1), texts by their
/// characters, lists in order and dicts by their fields in any order.
pub fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Text(x), Value::Text(y)) => x.as_bytes() == y.as_bytes(),
        (Value::List(xs), Value::List(ys)) => {
            if xs.len() != ys.len() {
                return false;
            }
            let mut i = 0;
            while i < xs.len() {
                if !equal(&xs[i], &ys[i]) {
                    return false;
                }
                i += 1;
            }
            true
        }
        (Value::Object(xs), Value::Object(ys)) => {
            if xs.len() != ys.len() {
                return false;
            }
            for (name, item) in xs {
                match b.get(name) {
                    Some(other) => {
                        if !equal(item, other) {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        }
        _ => match (pyjson::number(a), pyjson::number(b)) {
            (Some(x), Some(y)) => x.sub(y).is_zero(),
            _ => false,
        },
    }
}

/// Whether a value can be a key of a dict or a member of a set: Python refuses a list and a dict.
pub fn hashable(value: &Value) -> Result<(), Refused> {
    match value {
        Value::List(_) => Err(Refused::Type(String::from("unhashable type: 'list'"))),
        Value::Object(_) => Err(Refused::Type(String::from("unhashable type: 'dict'"))),
        _ => Ok(()),
    }
}

/// `key in d` for a dict whose keys are texts: only a text can be one of them.
pub fn has_key(d: &Value, key: &Value) -> Result<bool, Refused> {
    hashable(key)?;
    match (d, key) {
        (Value::Object(_), Value::Text(name)) => Ok(d.get(name).is_some()),
        (Value::Object(_), _) => Ok(false),
        (Value::List(items), _) => Ok(member(items, key)),
        (other, _) => Err(Refused::Type(format!("argument of type '{}' is not iterable", type_name(other)))),
    }
}

/// `x in items` for a list.
pub fn member(items: &[Value], x: &Value) -> bool {
    for item in items {
        if equal(item, x) {
            return true;
        }
    }
    false
}

/// The text of a dict's key as `json.dumps` writes it: a text as itself, `None` as `null`, a bool as `true` or
/// `false`, a number as its `repr`.
pub fn key_text(key: &Value) -> String {
    match key {
        Value::Text(text) => text.clone(),
        Value::Null => String::from("null"),
        Value::Bool(true) => String::from("true"),
        Value::Bool(false) => String::from("false"),
        Value::Float(x) => pyjson::value::float_text(*x),
        other => pyjson::str_of(other),
    }
}

/// `d[key] = value` on a dict: a key it has keeps its place.
pub fn put(d: &mut Value, key: &str, value: Value) {
    d.put(key, value);
}

/// `del d[key]`.
pub fn remove(d: &mut Value, key: &str) {
    if let Value::Object(fields) = d {
        let mut i = 0;
        while i < fields.len() {
            if fields[i].0.as_str() == key {
                fields.remove(i);
                return;
            }
            i += 1;
        }
    }
}

/// `keep, gone = value`: the two items, or Python's error.
pub fn two(value: &Value) -> Result<(Value, Value), Refused> {
    let items: Vec<Value> = match value {
        Value::List(items) => items.clone(),
        Value::Text(text) => text.chars().map(|c| Value::Text(c.to_string())).collect(),
        Value::Object(fields) => fields.iter().map(|(name, _)| Value::Text(name.clone())).collect(),
        other => return Err(Refused::Type(format!("cannot unpack non-iterable {} object", type_name(other)))),
    };
    if items.len() > 2 {
        return Err(Refused::Value(String::from("too many values to unpack (expected 2)")));
    }
    if items.len() < 2 {
        return Err(Refused::Value(format!("not enough values to unpack (expected 2, got {})", items.len())));
    }
    Ok((items[0].clone(), items[1].clone()))
}
