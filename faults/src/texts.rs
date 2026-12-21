//! What a model is shown: the requirements cut from the brief, the design as a list, and a template filled in.

use crate::facts::Facts;
use crate::py::{self, Refused};
use pyjson::Value;

/// `requirements()`: the brief from the first marker up to the second, stripped as Python strips.
pub fn requirements(brief: &str, facts: &Facts) -> Result<String, Refused> {
    let start = match brief.find(facts.from.as_str()) {
        Some(at) => at,
        None => return Err(Refused::Value(String::from("substring not found"))),
    };
    let end = match brief.find(facts.to.as_str()) {
        Some(at) => at,
        None => return Err(Refused::Value(String::from("substring not found"))),
    };
    if end <= start {
        return Ok(String::new());
    }
    Ok(String::from(pyjson::strip(&brief[start..end])))
}

fn items(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(fields) => fields.clone(),
        _ => Vec::new(),
    }
}

fn first(value: &Value) -> Result<String, Refused> {
    match value {
        Value::List(items) if !items.is_empty() => Ok(py::str_of(&items[0])),
        _ => Err(Refused::Value(String::from("list index out of range"))),
    }
}

/// `design(device)`: each part with its type, value and the nets of its pins; each type with its maker, its part and
/// the figures of its model; and the groups of figures that faults.json names.
pub fn design(device: &Value, facts: &Facts) -> Result<String, Refused> {
    let mut rows: Vec<String> = vec![facts.parts_heading.clone(), String::new()];
    for (reference, part) in items(py::index(device, "parts")?) {
        let value = py::get(&part, "value");
        let shown = if py::truthy(&value) { format!(", {}", py::str_of(&value)) } else { String::new() };
        let mut pins: Vec<String> = Vec::new();
        for (pin, net) in items(py::index(&part, "pins")?) {
            if py::truthy(&net) {
                pins.push(format!("{}={}", pin, py::str_of(&net)));
            }
        }
        rows.push(format!("- {}: {}{}: {}", reference, py::str_of(py::index(&part, "type")?), shown, pins.join(", ")));
    }
    rows.push(String::new());
    rows.push(facts.types_heading.clone());
    rows.push(String::new());
    for (name, kind) in items(py::index(device, "types")?) {
        let mut figures: Vec<String> = Vec::new();
        for (key, value) in items(&py::get(&kind, "model")) {
            if let Value::List(_) = value {
                figures.push(format!("{} {}", key.replace('_', " "), first(&value)?));
            }
        }
        let maker = match kind.get("maker") {
            Some(maker) => py::str_of(maker),
            None => String::new(),
        };
        let part = match kind.get("part") {
            Some(part) => py::str_of(part),
            None => String::new(),
        };
        let shown = if figures.is_empty() { String::new() } else { format!(". {}", figures.join(", ")) };
        rows.push(format!("- {}: {} {}{}", name, maker, part, shown));
    }
    for group in &facts.groups {
        let mut said: Vec<String> = Vec::new();
        for (key, value) in items(py::index(device, group)?) {
            if let Value::List(_) = value {
                said.push(format!("{} {}", key, first(&value)?));
            }
        }
        rows.push(String::new());
        rows.push(format!("{}: {}", group, said.join(", ")));
    }
    Ok(rows.join("\n"))
}

/// `fill(template, KEY=value, ...)`: each `{KEY}` replaced in turn, in the order given.
pub fn fill(template: &str, what: &[(&str, String)]) -> String {
    let mut text = String::from(template);
    for (key, value) in what {
        text = text.replace(format!("{{{}}}", key).as_str(), value.as_str());
    }
    text
}
