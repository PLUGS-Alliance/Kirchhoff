//! JSON as Python holds it (`pyjson::Value`), read through the Store port, with the few lookups the three programs
//! make. A key that Python would read with `d[key]` and find missing is refused here, as Python stops there too.

use engine::ports::{refused, Refused, Store};
use pyjson::{Num, Value};

/// An input, parsed as Python's `json.loads` parses it, so that an int stays an int and a key keeps its place.
pub fn read<S: Store>(store: &mut S, path: &str) -> Result<Value, Refused> {
    let bytes = store.input(path)?;
    let Ok(text) = String::from_utf8(bytes) else {
        return refused(format!("{} is not UTF-8", path));
    };
    parse(&text, path)
}

pub fn parse(text: &str, path: &str) -> Result<Value, Refused> {
    match pyjson::loads(text) {
        Ok(value) => Ok(value),
        Err(fault) => refused(format!("{}: {}", path, fault.text())),
    }
}

/// `value[key]`.
pub fn at<'a>(value: &'a Value, key: &str) -> Result<&'a Value, Refused> {
    match value.get(key) {
        Some(found) => Ok(found),
        None => refused(format!("there is no {} in {}", key, short(value))),
    }
}

/// `value[k1][k2]...`.
pub fn path<'a>(value: &'a Value, keys: &[String]) -> Result<&'a Value, Refused> {
    let mut here = value;
    for key in keys {
        here = at(here, key)?;
    }
    Ok(here)
}

/// `value.get(key)`: the value, or `None` (null) when the key is missing.
pub fn got(value: &Value, key: &str) -> Value {
    match value.get(key) {
        Some(found) => found.clone(),
        None => Value::Null,
    }
}

/// Whether an object has a key: Python's `key in d`.
pub fn has(value: &Value, key: &str) -> bool {
    value.get(key).is_some()
}

/// A number, as Python holds it.
pub fn number(value: &Value) -> Result<Num, Refused> {
    match pyjson::number(value) {
        Some(n) => Ok(n),
        None => refused(format!("{} is not a number", short(value))),
    }
}

pub fn float(value: &Value) -> Result<f64, Refused> {
    Ok(number(value)?.float())
}

pub fn text(value: &Value) -> Result<String, Refused> {
    match value {
        Value::Text(text) => Ok(text.clone()),
        _ => refused(format!("{} is not a text", short(value))),
    }
}

pub fn texts(value: &Value) -> Result<Vec<String>, Refused> {
    let mut out = Vec::new();
    for item in items(value)? {
        out.push(text(item)?);
    }
    Ok(out)
}

pub fn items(value: &Value) -> Result<&Vec<Value>, Refused> {
    match value {
        Value::List(items) => Ok(items),
        _ => refused(format!("{} is not a list", short(value))),
    }
}

pub fn fields(value: &Value) -> Result<&Vec<(String, Value)>, Refused> {
    match value {
        Value::Object(fields) => Ok(fields),
        _ => refused(format!("{} is not an object", short(value))),
    }
}

/// `len(value)` of a list or an object.
pub fn len(value: &Value) -> Result<usize, Refused> {
    match value {
        Value::List(items) => Ok(items.len()),
        Value::Object(fields) => Ok(fields.len()),
        Value::Text(text) => Ok(text.chars().count()),
        _ => refused(format!("{} has no length", short(value))),
    }
}

/// `round(n, places)`: an int stays the int, a float is rounded as CPython rounds it.
pub fn round(n: Num, places: i64) -> Value {
    match n {
        Num::Int(i) => pyjson::value_of(Num::Int(i)),
        Num::Float(x) => Value::Float(pyjson::round_float(x, places)),
    }
}

/// `round(x, places)` of a float.
pub fn rounded(x: f64, places: i64) -> Value {
    Value::Float(pyjson::round_float(x, places))
}

/// `a == b` as Python compares two JSON values: numbers by value, so `1 == 1.0`.
pub fn same(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (pyjson::number(a), pyjson::number(b)) {
        return match (x, y) {
            (Num::Int(i), Num::Int(j)) => i == j,
            _ => x.float() == y.float(),
        };
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Text(x), Value::Text(y)) => x.as_str() == y.as_str(),
        (Value::List(x), Value::List(y)) => {
            if x.len() != y.len() {
                return false;
            }
            let mut i = 0;
            while i < x.len() {
                if !same(&x[i], &y[i]) {
                    return false;
                }
                i += 1;
            }
            true
        }
        (Value::Object(x), Value::Object(y)) => {
            if x.len() != y.len() {
                return false;
            }
            for (key, one) in x {
                match b.get(key) {
                    Some(other) => {
                        if !same(one, other) {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        }
        _ => false,
    }
}

/// Whether a list holds a value: Python's `x in list`.
pub fn contains(list: &Value, x: &Value) -> bool {
    if let Value::List(items) = list {
        for item in items {
            if same(item, x) {
                return true;
            }
        }
    }
    false
}

/// An object from pairs, in order.
pub fn object(pairs: Vec<(&str, Value)>) -> Value {
    pyjson::object(pairs)
}

pub fn text_value(text: &str) -> Value {
    Value::Text(String::from(text))
}

/// The start of a value, for a refusal.
fn short(value: &Value) -> String {
    let whole = pyjson::dumps(value);
    if whole.chars().count() > 60 {
        let mut out = pyjson::text::first_chars(&whole, 60);
        out.push_str("...");
        out
    } else {
        whole
    }
}

/// A value of the json crate, which gates/, family/ and engine/ read, as Python holds it.
pub fn from_json(value: &json::Json) -> Result<Value, Refused> {
    let mut written = String::new();
    value.write(&mut written);
    parse(&written, "a value")
}

/// A value as the json crate holds it.
pub fn to_json(value: &Value) -> Result<json::Json, Refused> {
    match json::parse(&pyjson::dumps(value)) {
        Ok(found) => Ok(found),
        Err(fault) => refused(fault),
    }
}

/// The files of a folder that a pattern `PREFIX*SUFFIX` matches, sorted as Python sorts `pathlib` paths. Python's
/// glob leaves out names that start with a dot, and so does this.
pub fn sorted_matching<S: Store>(store: &mut S, folder: &str, prefix: &str, suffix: &str) -> Result<Vec<String>, Refused> {
    let mut out = matching(store, folder, prefix, suffix)?;
    engine::stamp::sort_paths(&mut out);
    Ok(out)
}

/// The same, in the order the folder lists them, as `Path.glob` gives them.
pub fn matching<S: Store>(store: &mut S, folder: &str, prefix: &str, suffix: &str) -> Result<Vec<String>, Refused> {
    let mut out = Vec::new();
    for path in store.matching(&format!("{}/{}*{}", folder, prefix, suffix))? {
        if !name_of(&path).starts_with('.') {
            out.push(path);
        }
    }
    Ok(out)
}

/// A path's last part.
pub fn name_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(at) => &path[at + 1..],
        None => path,
    }
}

/// A path's last part without its last suffix: `pathlib`'s `stem`.
pub fn stem_of(path: &str) -> &str {
    let name = name_of(path);
    match name.rfind('.') {
        Some(0) | None => name,
        Some(at) => &name[..at],
    }
}
