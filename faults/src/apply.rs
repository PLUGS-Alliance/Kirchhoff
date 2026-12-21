//! `apply(device, edits)`: the device with a planted change made, as `bench/faults/faults.py` makes it, or Python's
//! error when an edit fits nothing.
//!
//! Each edit is made on a copy, and then the proved check in `changed.rt` compares the device before and after it, by
//! their leaves (`flat.rs`): outside the edit's area nothing may change, and inside it the device must hold exactly
//! what the edit's row says. The last step, which gives each new net the figures of the net that a resistor joins it
//! to, is checked the same way. A device that fails a check is refused as `Broken`; that would be a fault here.

use crate::changed::exactly;
use crate::facts::Edits;
use crate::flat::{self, Area, Leaves};
use crate::py::{self, Refused};
use pyjson::Value;

/// The device with the edits made, each checked to change exactly what it says.
pub fn apply(device: &Value, edits: &Value, facts: &Edits) -> Result<Value, Refused> {
    let mut device = device.clone();
    let known = match py::index(&device, "nets")? {
        Value::List(nets) => nets.len(),
        other => return Err(Refused::Type(format!("object of type '{}' has no len()", py::type_name(other)))),
    };
    let edits = match edits {
        Value::List(edits) => edits.clone(),
        other => return Err(Refused::Type(format!("'{}' object is not iterable", py::type_name(other)))),
    };
    for edit in &edits {
        let before = flat::leaves(&device)?;
        let next = one(&device, edit, facts)?;
        let area = flat::area(&device, &before, edit, facts)?;
        certify(&before, &next, &area, edit)?;
        device = next;
    }
    let before = flat::leaves(&device)?;
    let area = flat::settled(&device, &before, known)?;
    settle(&mut device, known)?;
    certify(&before, &device, &area, &Value::Text(String::from("the new nets")))?;
    Ok(device)
}

/// Refuses a device that the proved check says changed other than its row says.
fn certify(before: &Leaves, after: &Value, area: &Area, edit: &Value) -> Result<(), Refused> {
    let after = flat::leaves(after)?;
    if exactly(
        before.keys.as_slice(),
        before.values.as_slice(),
        after.keys.as_slice(),
        after.values.as_slice(),
        area.allowed.as_slice(),
        area.wanted.keys.as_slice(),
        area.wanted.values.as_slice(),
    ) {
        Ok(())
    } else {
        Err(Refused::Broken(format!("{} changed other than it says", pyjson::dumps(edit))))
    }
}

fn text_of(value: &Value) -> Option<&str> {
    match value {
        Value::Text(text) => Some(text.as_str()),
        _ => None,
    }
}

/// One edit, made on a copy of the device.
fn one(device: &Value, edit: &Value, facts: &Edits) -> Result<Value, Refused> {
    let mut device = device.clone();
    let op = py::index(edit, "op")?.clone();
    let part = py::get(edit, "part");
    let is = |name: &str| text_of(&op) == Some(name);
    if !is("add") && !is("control") && !py::has_key(py::index(&device, "parts")?, &part)? {
        return Err(Refused::Value(format!("there is no part {}", py::str_of(&part))));
    }
    let reference = py::key_text(&part);
    if is("value") {
        let value = py::index(edit, "value")?.clone();
        let parts = py::index_mut(&mut device, "parts")?;
        let it = py::index_mut(parts, &reference)?;
        py::put(it, "value", value.clone());
        if it.get("ohms").is_some() {
            py::put(it, "ohms", value);
        }
        let kind_of = py::index(it, "type")?.clone();
        let named = py::key_text(&kind_of);
        let types = py::index(&device, "types")?;
        py::hashable(&kind_of)?;
        let kind = py::get(py::index(types, &named)?, "kind");
        let fixed_kind = match &kind {
            Value::Text(kind) => facts.fixed_kinds.iter().any(|one| one.as_str() == kind.as_str()),
            _ => false,
        };
        // Python's `or` reads the type's name only when the kind is not set in the stage.
        let fixed = fixed_kind
            || match &kind_of {
                Value::Text(name) => facts.fixed_types.iter().any(|one| name.starts_with(one.as_str())),
                other => {
                    return Err(Refused::Attribute(format!("'{}' object has no attribute 'startswith'", py::type_name(other))))
                }
            };
        if fixed {
            return Err(Refused::Value(String::from("a transformer is set in the stage")));
        }
    } else if is("type") {
        let kind = py::index(edit, "type")?.clone();
        if !py::has_key(py::index(&device, "types")?, &kind)? {
            return Err(Refused::Value(format!("there is no type {}", py::str_of(&kind))));
        }
        let parts = py::index_mut(&mut device, "parts")?;
        py::put(py::index_mut(parts, &reference)?, "type", kind);
    } else if is("pin") {
        let pin = py::index(edit, "pin")?.clone();
        let pins = py::index(py::index(py::index(&device, "parts")?, &reference)?, "pins")?;
        if !py::has_key(pins, &pin)? {
            return Err(Refused::Value(format!("{} has no pin {}", py::str_of(&part), py::str_of(&pin))));
        }
        let net = py::index(edit, "net")?.clone();
        let parts = py::index_mut(&mut device, "parts")?;
        let pins = py::index_mut(py::index_mut(parts, &reference)?, "pins")?;
        py::put(pins, &py::key_text(&pin), net.clone());
        if py::truthy(&net) {
            py::hashable(&net)?;
            let named: Vec<Value> = match py::index(&device, "nets")? {
                Value::List(nets) => nets.iter().map(|one| py::get(one, "name")).collect(),
                _ => Vec::new(),
            };
            if !py::member(&named, &net) {
                let new = pyjson::object(vec![("name", net), ("kind", Value::Text(facts.new_net_kind.clone()))]);
                if let Value::List(nets) = py::index_mut(&mut device, "nets")? {
                    nets.push(new);
                }
            }
        }
    } else if is("remove") {
        py::remove(py::index_mut(&mut device, "parts")?, &reference);
        if let Value::List(paths) = py::index_mut(&mut device, "paths")? {
            paths.retain(|path| !py::equal(&py::get(path, "part"), &part));
        }
        let join = py::get(edit, "join");
        if py::truthy(&join) {
            let (keep, gone) = py::two(&join)?;
            if let Value::Object(parts) = py::index_mut(&mut device, "parts")? {
                for (_, other) in parts.iter_mut() {
                    if let Some(Value::Object(pins)) = other.get("pins") {
                        let moved: Vec<(String, Value)> = pins
                            .iter()
                            .map(|(pin, net)| (pin.clone(), if py::equal(net, &gone) { keep.clone() } else { net.clone() }))
                            .collect();
                        py::put(other, "pins", Value::Object(moved));
                    }
                }
            }
        }
    } else if is("add") {
        let kind = py::index(edit, "type")?.clone();
        let pins = py::index(edit, "pins")?.clone();
        let mut made = pyjson::object(vec![("type", kind.clone()), ("pins", pins)]);
        if !py::has_key(py::index(&device, "types")?, &kind)? {
            return Err(Refused::Value(format!("there is no type {}", py::str_of(&kind))));
        }
        let value = py::get(edit, "value");
        if py::truthy(&value) {
            made.put("value", value.clone());
            match &value {
                Value::Text(text) => {
                    if text.ends_with(facts.resistor_ends.as_str()) {
                        made.put("ohms", value.clone());
                        made.put("tolerance", Value::Text(facts.resistor_tolerance.clone()));
                    }
                }
                other => {
                    return Err(Refused::Attribute(format!("'{}' object has no attribute 'endswith'", py::type_name(other))))
                }
            }
        }
        py::hashable(&part)?;
        py::put(py::index_mut(&mut device, "parts")?, &reference, made);
    } else if is("control") {
        let name = py::index(edit, "name")?.clone();
        if !py::has_key(py::index(&device, "control")?, &name)? {
            return Err(Refused::Value(format!("the program has no number {}", py::str_of(&name))));
        }
        let value = py::index(edit, "value")?.clone();
        let control = py::index_mut(&mut device, "control")?;
        let key = py::key_text(&name);
        let old = py::index(control, &key)?.clone();
        let mut kept = vec![value];
        match &old {
            Value::List(items) => {
                let mut k = 1;
                while k < items.len() {
                    kept.push(items[k].clone());
                    k += 1;
                }
            }
            other => return Err(Refused::Type(format!("'{}' object is not subscriptable", py::type_name(other)))),
        }
        py::put(control, &key, Value::List(kept));
    } else {
        return Err(Refused::Value(format!("there is no edit {}", py::str_of(&op))));
    }
    Ok(device)
}

/// A net that the file doesn't have yet stands where the one stands that a resistor joins it to.
fn settle(device: &mut Value, known: usize) -> Result<(), Refused> {
    let parts: Vec<Value> = match py::index(device, "parts")? {
        Value::Object(parts) => parts.iter().map(|(_, part)| part.clone()).collect(),
        _ => Vec::new(),
    };
    if let Value::List(nets) = py::index_mut(device, "nets")? {
        let mut k = known;
        while k < nets.len() {
            let name = py::get(&nets[k], "name");
            let mut beside: Option<Value> = None;
            for part in &parts {
                let ends: Vec<Value> = match part.get("pins") {
                    Some(Value::Object(pins)) => pins.iter().map(|(_, net)| net.clone()).collect(),
                    _ => Vec::new(),
                };
                let mut j = 0;
                while j < known {
                    let other = py::get(&nets[j], "name");
                    if ends.len() == 2 && part.get("ohms").is_some() && py::member(&ends, &name) && py::member(&ends, &other) {
                        beside = Some(nets[j].clone());
                        break;
                    }
                    j += 1;
                }
                if beside.is_some() {
                    break;
                }
            }
            if let Some(Value::Object(fields)) = beside {
                for (field, value) in fields {
                    if field.as_str() != "name" {
                        nets[k].put(&field, value);
                    }
                }
            }
            k += 1;
        }
    }
    Ok(())
}
