//! A device as its leaves, for the proved check in `changed.rt`, and the area of each edit.
//!
//! A leaf is a scalar of the JSON (or an empty list or dict), with the path that leads to it as its key, and the value
//! as `json.dumps` writes it. A key is its steps joined by a NUL: `.name` for a field of a dict, `#k` for the k-th item
//! of a list. The device's `paths` are the one exception: each is keyed by the part it belongs to and its place among
//! that part's paths (`@"F1"#0`), so that taking a part's paths out moves no other path's key. A name that holds a
//! NUL is refused, so a key stands for one path only.
//!
//! The area of an edit, and what its row says should be there, are worked out from the device before the edit and the
//! edit alone, never from the device after it: that is what the check compares the device after the edit with.

use crate::facts::Edits;
use crate::py::{self, Refused};
use pyjson::Value;

/// The leaves of a device: keys and values, in the order of the file.
pub struct Leaves {
    pub keys: Vec<String>,
    pub values: Vec<String>,
}

impl Leaves {
    fn new() -> Leaves {
        Leaves { keys: Vec::new(), values: Vec::new() }
    }

    fn push(&mut self, key: String, value: String) {
        self.keys.push(key);
        self.values.push(value);
    }
}

/// A step of a key: a field of a dict.
pub fn field(name: &str) -> Result<String, Refused> {
    if name.contains('\u{0}') {
        return Err(Refused::Broken(format!("the name {} holds a NUL", pyjson::repr_text(name))));
    }
    Ok(format!(".{}", name))
}

/// A step of a key: the k-th item of a list.
pub fn item(k: usize) -> String {
    format!("#{}", k)
}

/// A step of a key: the k-th path of a part.
pub fn path_of(part: &Value, k: usize) -> Result<String, Refused> {
    let name = pyjson::dumps(part);
    if name.contains('\u{0}') {
        return Err(Refused::Broken(String::from("a path names a part whose name holds a NUL")));
    }
    Ok(format!("@{}#{}", name, k))
}

/// A key from its steps.
pub fn key(steps: &[String]) -> String {
    steps.join("\u{0}")
}

/// The leaves of `value` under the key `steps`, added to `out`.
pub fn under(steps: &mut Vec<String>, value: &Value, out: &mut Leaves) -> Result<(), Refused> {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (name, item) in fields {
                steps.push(field(name)?);
                under(steps, item, out)?;
                steps.pop();
            }
        }
        Value::List(items) if !items.is_empty() => {
            let mut k = 0;
            while k < items.len() {
                steps.push(item(k));
                under(steps, &items[k], out)?;
                steps.pop();
                k += 1;
            }
        }
        _ => out.push(key(steps), pyjson::dumps(value)),
    }
    Ok(())
}

/// The leaves of a whole device.
pub fn leaves(device: &Value) -> Result<Leaves, Refused> {
    let mut out = Leaves::new();
    let mut steps: Vec<String> = Vec::new();
    match device {
        Value::Object(fields) if !fields.is_empty() => {
            for (name, value) in fields {
                steps.push(field(name)?);
                if name.as_str() == "paths" {
                    paths(&mut steps, value, &mut out)?;
                } else {
                    under(&mut steps, value, &mut out)?;
                }
                steps.pop();
            }
        }
        other => under(&mut steps, other, &mut out)?,
    }
    Ok(out)
}

/// The device's paths, each keyed by its part and its place among that part's paths.
fn paths(steps: &mut Vec<String>, value: &Value, out: &mut Leaves) -> Result<(), Refused> {
    let items = match value {
        Value::List(items) if !items.is_empty() => items,
        other => return under(steps, other, out),
    };
    let mut seen: Vec<Value> = Vec::new();
    for path in items {
        let part = py::get(path, "part");
        let k = seen.iter().filter(|other| py::equal(other, &part)).count();
        seen.push(part.clone());
        steps.push(path_of(&part, k)?);
        under(steps, path, out)?;
        steps.pop();
    }
    Ok(())
}

/// An edit's area and what its row says is in it.
pub struct Area {
    pub allowed: Vec<String>,
    pub wanted: Leaves,
}

impl Area {
    pub fn new() -> Area {
        Area { allowed: Vec::new(), wanted: Leaves::new() }
    }

    /// The place `steps` takes `value`: every key the device had under it may go, and the value's leaves come.
    pub fn set(&mut self, before: &Leaves, steps: &[String], value: &Value) -> Result<(), Refused> {
        self.clear(before, steps);
        let mut at = steps.to_vec();
        let mut wanted = Leaves::new();
        under(&mut at, value, &mut wanted)?;
        let mut i = 0;
        while i < wanted.keys.len() {
            self.allowed.push(wanted.keys[i].clone());
            self.wanted.push(wanted.keys[i].clone(), wanted.values[i].clone());
            i += 1;
        }
        Ok(())
    }

    /// The place `steps` empties: every key the device had under it may go, and nothing comes.
    pub fn clear(&mut self, before: &Leaves, steps: &[String]) {
        let whole = key(steps);
        let below = format!("{}\u{0}", whole);
        for name in &before.keys {
            if name.as_str() == whole.as_str() || name.starts_with(below.as_str()) {
                self.allowed.push(name.clone());
            }
        }
    }
}

fn steps(names: &[&str]) -> Result<Vec<String>, Refused> {
    let mut out = Vec::new();
    for name in names {
        out.push(field(name)?);
    }
    Ok(out)
}

/// The key steps of `parts[ref]...`.
fn of_part(reference: &str, rest: &[&str]) -> Result<Vec<String>, Refused> {
    let mut out = steps(&["parts", reference])?;
    out.extend(steps(rest)?);
    Ok(out)
}

/// The area of one edit and what its row says, from the device before it and the edit. `apply` has checked the
/// edit already, so this reads only what the edit names.
pub fn area(device: &Value, before: &Leaves, edit: &Value, facts: &Edits) -> Result<Area, Refused> {
    let mut made = Area::new();
    let op = py::str_of(&py::get(edit, "op"));
    let part = py::get(edit, "part");
    let reference = py::key_text(&part);
    match op.as_str() {
        "value" => {
            let value = py::get(edit, "value");
            made.set(before, &of_part(&reference, &["value"])?, &value)?;
            let had = py::index(py::index(device, "parts")?, &reference)?;
            if had.get("ohms").is_some() {
                made.set(before, &of_part(&reference, &["ohms"])?, &value)?;
            }
        }
        "type" => made.set(before, &of_part(&reference, &["type"])?, &py::get(edit, "type"))?,
        "pin" => {
            let pin = py::str_of(&py::get(edit, "pin"));
            let net = py::get(edit, "net");
            made.set(before, &of_part(&reference, &["pins", &pin])?, &net)?;
            let nets = match device.get("nets") {
                Some(Value::List(nets)) => nets.clone(),
                _ => Vec::new(),
            };
            let named: Vec<Value> = nets.iter().map(|one| py::get(one, "name")).collect();
            if py::truthy(&net) && !py::member(&named, &net) {
                let mut at = steps(&["nets"])?;
                at.push(item(nets.len()));
                let new = pyjson::object(vec![("name", net.clone()), ("kind", Value::Text(facts.new_net_kind.clone()))]);
                made.set(before, &at, &new)?;
            }
        }
        "remove" => {
            made.clear(before, &steps(&["parts", &reference])?);
            if let Some(Value::List(paths)) = device.get("paths") {
                let mut k = 0;
                for path in paths {
                    if py::equal(&py::get(path, "part"), &part) {
                        let mut at = steps(&["paths"])?;
                        at.push(path_of(&part, k)?);
                        made.clear(before, &at);
                        k += 1;
                    }
                }
            }
            let join = py::get(edit, "join");
            if py::truthy(&join) {
                let (keep, gone) = py::two(&join)?;
                if let Some(Value::Object(parts)) = device.get("parts") {
                    for (name, other) in parts {
                        if name.as_str() == reference.as_str() {
                            continue;
                        }
                        if let Some(Value::Object(pins)) = other.get("pins") {
                            for (pin, net) in pins {
                                if py::equal(net, &gone) {
                                    made.set(before, &of_part(name, &["pins", pin])?, &keep)?;
                                }
                            }
                        }
                    }
                }
            }
        }
        "add" => {
            let mut part = pyjson::object(vec![("type", py::get(edit, "type")), ("pins", py::get(edit, "pins"))]);
            let value = py::get(edit, "value");
            if py::truthy(&value) {
                part.put("value", value.clone());
                if let Value::Text(text) = &value {
                    if text.ends_with(facts.resistor_ends.as_str()) {
                        part.put("ohms", value.clone());
                        part.put("tolerance", Value::Text(facts.resistor_tolerance.clone()));
                    }
                }
            }
            made.set(before, &steps(&["parts", &reference])?, &part)?;
        }
        "control" => {
            let name = py::str_of(&py::get(edit, "name"));
            let mut at = steps(&["control", &name])?;
            at.push(item(0));
            made.set(before, &at, &py::get(edit, "value"))?;
        }
        _ => return Err(Refused::Broken(format!("no area for the edit {}", op))),
    }
    Ok(made)
}

/// The area of the last step of `apply`, which gives each new net the figures of the net that a resistor joins it
/// to, from the device before that step: the net at `nets[k]`, `k` at least `known`, becomes itself updated with
/// every field but the name of the first such net among the first `known`.
pub fn settled(device: &Value, before: &Leaves, known: usize) -> Result<Area, Refused> {
    let mut made = Area::new();
    let nets = match device.get("nets") {
        Some(Value::List(nets)) => nets,
        _ => return Ok(made),
    };
    let parts = match device.get("parts") {
        Some(Value::Object(parts)) => parts,
        _ => return Ok(made),
    };
    let mut k = known;
    while k < nets.len() {
        let new = &nets[k];
        let name = py::get(new, "name");
        let mut beside: Option<&Value> = None;
        for (_, part) in parts {
            let ends: Vec<Value> = match part.get("pins") {
                Some(Value::Object(pins)) => pins.iter().map(|(_, net)| net.clone()).collect(),
                _ => Vec::new(),
            };
            if ends.len() != 2 || part.get("ohms").is_none() || !py::member(&ends, &name) {
                continue;
            }
            let mut j = 0;
            while j < known && j < nets.len() {
                if py::member(&ends, &py::get(&nets[j], "name")) {
                    beside = Some(&nets[j]);
                    break;
                }
                j += 1;
            }
            if beside.is_some() {
                break;
            }
        }
        if let Some(found) = beside {
            let mut merged = new.clone();
            if let Value::Object(fields) = found {
                for (field_name, value) in fields {
                    if field_name.as_str() != "name" {
                        merged.put(field_name, value.clone());
                    }
                }
            }
            let mut at = steps(&["nets"])?;
            at.push(item(k));
            made.set(before, &at, &merged)?;
        }
        k += 1;
    }
    Ok(made)
}
