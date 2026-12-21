//! The edits of a device file, as tests/spoiled.json writes them and tests/stations.py makes them:
//!
//! - `{"set": PATH, "to": FIELDS}`: the object at PATH takes the fields, as Python's `dict.update` gives them (a field
//!   it has keeps its place and takes the new value; a new one goes at the end).
//! - `{"set_where": PATH, "field": NAME, "is": VALUE, "to": FIELDS}`: each item of the list at PATH whose field NAME is
//!   VALUE takes the fields.
//! - `{"reverse": PATH}`: the object at PATH has its fields turned round, and keeps its place in its own object.

use pyjson::{put, Value};

fn key_text(key: &Value) -> Result<&str, String> {
    match key.as_text() {
        Some(text) => Ok(text),
        None => Err(format!("tests/spoiled.json: a path holds a {}, not a name", key.type_name())),
    }
}

/// The value at a path of names, to change.
fn inside<'a>(mut d: &'a mut Value, path: &[Value]) -> Result<&'a mut Value, String> {
    for key in path {
        let name = key_text(key)?;
        d = match d {
            Value::Object(fields) => {
                let mut found = None;
                for (field, value) in fields.iter_mut() {
                    if found.is_none() && field.as_str() == name {
                        found = Some(value);
                    }
                }
                match found {
                    Some(value) => value,
                    None => return Err(format!("KeyError: '{}'", name)),
                }
            }
            other => return Err(format!("TypeError: a {} has no field '{}'", other.type_name(), name)),
        };
    }
    Ok(d)
}

/// `d.update(fields)`.
fn update(d: &mut Value, fields: &Value) -> Result<(), String> {
    let Some(given) = fields.fields() else {
        return Err(String::from("tests/spoiled.json: `to` is not an object"));
    };
    match d {
        Value::Object(own) => {
            for (name, value) in given {
                put(own, name, value.clone());
            }
            Ok(())
        }
        other => Err(format!("AttributeError: '{}' object has no attribute 'update'", other.type_name())),
    }
}

/// Python's `==` between two values of JSON: numbers by their value, whatever their type.
pub fn same(a: &Value, b: &Value) -> bool {
    if let (Some(x), Some(y)) = (pyjson::number(a), pyjson::number(b)) {
        return match (x, y) {
            (pyjson::Num::Int(i), pyjson::Num::Int(j)) => i == j,
            _ => x.float() == y.float(),
        };
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Text(x), Value::Text(y)) => x == y,
        (Value::List(xs), Value::List(ys)) => {
            if xs.len() != ys.len() {
                return false;
            }
            let mut k = 0;
            while k < xs.len() {
                if !same(&xs[k], &ys[k]) {
                    return false;
                }
                k += 1;
            }
            true
        }
        (Value::Object(xs), Value::Object(ys)) => {
            if xs.len() != ys.len() {
                return false;
            }
            for (name, x) in xs {
                match b.get(name) {
                    Some(y) if same(x, y) => {}
                    _ => return false,
                }
            }
            true
        }
        _ => false,
    }
}

fn path<'a>(how: &'a Value, name: &str) -> Result<&'a Vec<Value>, String> {
    match how.get(name).and_then(|p| p.items()) {
        Some(items) => Ok(items),
        None => Err(format!("tests/spoiled.json: `{}` is not a list of names", name)),
    }
}

fn field<'a>(how: &'a Value, name: &str) -> Result<&'a Value, String> {
    match how.get(name) {
        Some(value) => Ok(value),
        None => Err(format!("tests/spoiled.json: an edit has no `{}`", name)),
    }
}

/// Makes one edit in the device file `d`.
pub fn edit(d: &mut Value, how: &Value) -> Result<(), String> {
    if how.get("set").is_some() {
        let place = inside(d, path(how, "set")?)?;
        return update(place, field(how, "to")?);
    }
    if how.get("set_where").is_some() {
        let name = key_text(field(how, "field")?)?;
        let wanted = field(how, "is")?;
        let to = field(how, "to")?;
        let place = inside(d, path(how, "set_where")?)?;
        let Value::List(items) = place else {
            return Err(String::from("tests/spoiled.json: `set_where` names no list"));
        };
        for item in items.iter_mut() {
            let matches = match item.get(name) {
                Some(value) => same(value, wanted),
                None => return Err(format!("KeyError: '{}'", name)),
            };
            if matches {
                update(item, to)?;
            }
        }
        return Ok(());
    }
    if how.get("reverse").is_some() {
        let whole = path(how, "reverse")?;
        if whole.is_empty() {
            return Err(String::from("tests/spoiled.json: `reverse` names nothing"));
        }
        let place = inside(d, whole)?;
        let Value::Object(fields) = place else {
            return Err(String::from("tests/spoiled.json: `reverse` names no object"));
        };
        fields.reverse();
        return Ok(());
    }
    Err(format!("tests/spoiled.json: an edit of the device that this program does not know: {}", pyjson::dumps(how)))
}

/// The device file with a case's edits, in their order.
pub fn spoiled(design: &Value, edits: &[Value]) -> Result<Value, String> {
    let mut d = design.clone();
    for how in edits {
        edit(&mut d, how)?;
    }
    Ok(d)
}
