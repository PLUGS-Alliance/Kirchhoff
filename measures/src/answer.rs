//! An answer in the form that the Bench gives a reading: a quantity, at a place, its value and range, its mark, what it
//! was read from and by what, with what it does and doesn't say. The words come from `measures.json`.

use pyjson::{round_float, Value};

use crate::Reading;

/// Every measure that this crate can make, by what it is made on.
pub const NETS: [&str; 11] =
    ["parts", "nets", "pins", "pins_per_net", "widest_net", "kinds", "loops", "flat", "jumps", "cut", "rent"];
pub const BOARD: [&str; 12] = [
    "tracks", "track_mm", "track_over_tree", "bends", "vias", "holes", "drills", "copper_sides", "part_share",
    "pads_per_cm2", "joined_pads", "narrowest_mm",
];
pub const CODE: [&str; 10] = [
    "lines", "functions", "longest_function", "branches", "nesting", "states", "statics", "program_bytes",
    "longest_step_us", "stack_used",
];

pub fn number(x: f64) -> Value {
    let x = round_float(x, 4);
    if x == x.trunc() && x.abs() < 1.0e15 { pyjson::int(x as i128) } else { Value::Float(x) }
}

fn maybe(x: Option<f64>) -> Value {
    match x {
        Some(x) => number(x),
        None => Value::Null,
    }
}

/// The entry of a measure in the words.
pub fn entry<'a>(words: &'a Value, name: &str) -> Option<&'a Value> {
    for one in words.get("measures")?.items()? {
        if one.get("name").and_then(|n| n.as_text()) == Some(name) {
            return Some(one);
        }
    }
    None
}

fn word(entry: &Value, key: &str) -> Value {
    match entry.get(key) {
        Some(value) => value.clone(),
        None => Value::Null,
    }
}

/// The answer for one reading. `at` is what it was measured on, and `source` the file.
pub fn answer(words: &Value, reading: &Reading, at: &str, source: &str) -> Result<Value, String> {
    let Some(entry) = entry(words, reading.name) else {
        return Err(format!("measures.json has no measure {}", reading.name));
    };
    let mut range = Vec::new();
    range.push(maybe(reading.low));
    range.push(maybe(reading.high));
    Ok(pyjson::object(vec![
        ("quantity", pyjson::text(reading.name)),
        ("means", word(entry, "means")),
        ("at", pyjson::text(at)),
        ("value", maybe(reading.value)),
        ("range", if reading.value.is_some() { Value::List(range) } else { Value::Null }),
        ("unit", word(entry, "unit")),
        ("mark", pyjson::text(reading.mark)),
        ("source", pyjson::text(source)),
        ("by", pyjson::text(&reading.how)),
        ("says", word(entry, "known_to_predict")),
        ("does_not_say", word(entry, "not_known_to_predict")),
        ("definition_from", word(entry, "sources")),
        ("scored", Value::Bool(false)),
    ]))
}

/// `{measure: number}`, without those that aren't known.
pub fn row(readings: &Vec<Reading>) -> Value {
    let mut fields = Vec::new();
    for reading in readings {
        if let Some(value) = reading.value {
            pyjson::put(&mut fields, reading.name, number(value));
        }
    }
    Value::Object(fields)
}

/// What is wrong with the words: a measure with no entry, an entry with no measure or a hole in it, a source that isn't
/// listed or that doesn't say what was read of it, or anything that isn't marked as unscored.
pub fn faults(words: &Value) -> Vec<String> {
    let mut faults = Vec::new();
    match words.get("scored") {
        Some(Value::Bool(false)) => {}
        _ => faults.push(String::from("`scored` must be false: these are for information")),
    }
    let none = Vec::new();
    let sources = words.get("sources").and_then(|s| s.fields()).unwrap_or(&none);
    for (id, source) in sources {
        for key in ["title", "url", "read"] {
            if !source.get(key).map_or(false, |v| v.truthy()) {
                faults.push(format!("source {} has no {}", id, key));
            }
        }
    }
    let empty = Vec::new();
    let listed = words.get("measures").and_then(|m| m.items()).unwrap_or(&empty);
    let mut seen: Vec<String> = Vec::new();
    for one in listed {
        let Some(name) = one.get("name").and_then(|n| n.as_text()) else {
            faults.push(String::from("a measure has no name"));
            continue;
        };
        if seen.iter().any(|other| other.as_str() == name) {
            faults.push(format!("{} is there twice", name));
        }
        seen.push(String::from(name));
        let on = one.get("on").and_then(|n| n.as_text()).unwrap_or("");
        let known = match on {
            "nets" => NETS.contains(&name),
            "board" => BOARD.contains(&name),
            "code" => CODE.contains(&name),
            _ => false,
        };
        if !known {
            faults.push(format!("{} on `{}` is no measure that the program makes", name, on));
        }
        for key in ["means", "unit", "known_to_predict", "not_known_to_predict", "sources"] {
            if !one.get(key).map_or(false, |v| v.truthy()) {
                faults.push(format!("{} has no {}", name, key));
            }
        }
        for source in one.get("sources").and_then(|s| s.items()).unwrap_or(&empty) {
            let id = source.as_text().unwrap_or("");
            if !sources.iter().any(|(other, _)| other.as_str() == id) {
                faults.push(format!("{} names the source `{}`, which is not listed", name, id));
            }
        }
    }
    for name in NETS.iter().chain(BOARD.iter()).chain(CODE.iter()) {
        if !seen.iter().any(|other| other.as_str() == *name) {
            faults.push(format!("{} has no entry", name));
        }
    }
    faults
}
