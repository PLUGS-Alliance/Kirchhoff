//! What `bench/keep.py` keeps of a scored design: the hand-in, the score, and each station's verdict with what broke and
//! the three findings nearest their limits. And the table of what was kept.
//!
//! This is the core, and it is pure: it is given the hand-in, the score and the kept files' texts, and returns what
//! is written and printed. The binary `//keep` reads and writes the files.

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;

use pyjson::{fixed, number, percent, Num, Value};

/// Why the work can't go on: what Python would have raised, and its message.
pub struct Fault(pub String);

fn fault<T>(kind: &str, message: String) -> Result<T, Fault> {
    Err(Fault(format!("{}: {}", kind, message)))
}

/// The score's fields that are kept, in the order they are kept.
pub const KEPT: [&str; 11] =
    ["built", "score", "ranked", "completeness", "index", "progress", "missing", "figures", "ratios", "least_margin", "faults"];

/// The fields that a score has since version 2 of the Bench: its version, and what the safety rows of the list of functions
/// leave of the score. A score of version 1 has neither, and is kept as it was.
pub const SINCE_2: [&str; 2] = ["bench_version", "safety"];

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, Fault> {
    match value {
        Value::Object(_) => match value.get(name) {
            Some(found) => Ok(found),
            None => fault("KeyError", format!("'{}'", name)),
        },
        other => fault("TypeError", format!("{} indices must be integers", other.type_name())),
    }
}

fn get<'a>(value: &'a Value, name: &str) -> Result<Option<&'a Value>, Fault> {
    match value {
        Value::Object(_) => Ok(value.get(name)),
        other => fault("AttributeError", format!("'{}' object has no attribute 'get'", other.type_name())),
    }
}

/// What `for item in value` gives: a list's items, a text's characters, a dict's names.
fn iterate(value: &Value) -> Result<Vec<Value>, Fault> {
    match value {
        Value::List(items) => Ok(items.clone()),
        Value::Text(text) => {
            let mut items = Vec::new();
            for c in text.chars() {
                items.push(pyjson::text(&format!("{}", c)));
            }
            Ok(items)
        }
        Value::Object(fields) => {
            let mut items = Vec::new();
            for (name, _) in fields {
                items.push(pyjson::text(name));
            }
            Ok(items)
        }
        other => fault("TypeError", format!("'{}' object is not iterable", other.type_name())),
    }
}

fn number_of(value: &Value, what: &str) -> Result<Num, Fault> {
    match number(value) {
        Some(n) => Ok(n),
        None => fault("TypeError", format!("unsupported operand type(s) for {}: '{}'", what, value.type_name())),
    }
}

/// How near a finding is to its limit: `abs(limit - value) / abs(limit)`.
fn nearness(finding: &Value) -> Result<f64, Fault> {
    let limit = number_of(field(finding, "limit")?, "-")?;
    let value = number_of(field(finding, "value")?, "-")?;
    let gap = limit.sub(value).abs();
    let scale = limit.abs();
    if scale.is_zero() {
        return fault("ZeroDivisionError", String::from("division by zero"));
    }
    Ok(gap.div(scale).float())
}

/// `keep(hand_in, score, more)`: the kept design, as a JSON object.
pub fn keep(hand_in: &Value, score: &Value, more: Vec<(String, Value)>) -> Result<Value, Fault> {
    let mut stations: Vec<Value> = Vec::new();
    let listed = match get(score, "stations")? {
        Some(stations) => iterate(stations)?,
        None => Vec::new(),
    };
    for station in &listed {
        let findings = iterate(field(station, "findings")?)?;
        let mut bad: Vec<Value> = Vec::new();
        let mut near: Vec<(f64, Value)> = Vec::new();
        for finding in &findings {
            if !field(finding, "holds")?.truthy() {
                bad.push(finding.clone());
            }
        }
        for finding in &findings {
            if field(finding, "holds")?.truthy() {
                if let Some(limit) = get(finding, "limit")? {
                    if limit.truthy() {
                        near.push((nearness(finding)?, finding.clone()));
                    }
                }
            }
        }
        near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut nearest: Vec<Value> = Vec::new();
        for (_, finding) in near {
            if nearest.len() < 3 {
                nearest.push(finding);
            }
        }
        let station_name = field(station, "station")?.clone();
        let verdict = field(station, "verdict")?.clone();
        let says = field(station, "says")?.clone();
        stations.push(pyjson::object(vec![
            ("station", station_name),
            ("verdict", verdict),
            ("says", says),
            ("broken", Value::List(bad)),
            ("nearest", Value::List(nearest)),
        ]));
    }
    let mut kept: Vec<(String, Value)> = Vec::new();
    for (name, value) in more {
        pyjson::put(&mut kept, &name, value);
    }
    for name in KEPT {
        if let Some(value) = score.get(name) {
            pyjson::put(&mut kept, name, value.clone());
        }
    }
    for name in SINCE_2 {
        if let Some(value) = score.get(name) {
            pyjson::put(&mut kept, name, value.clone());
        }
    }
    pyjson::put(&mut kept, "stations", Value::List(stations));
    pyjson::put(&mut kept, "design", hand_in.clone());
    Ok(Value::Object(kept))
}

/// The text written for a kept design (`json.dumps(..., indent=1)`, and a newline), or why it is refused.
pub fn kept_text(kept: &Value) -> Result<String, String> {
    let text = pyjson::dumps_indent(kept, 1);
    if text.contains("/home/") || text.contains("/tmp/") {
        return Err(String::from("a path of this machine is in the score"));
    }
    Ok(format!("{}\n", text))
}

/// `format(value, spec)` of a number, or Python's refusal.
fn formatted(value: &Value, places: usize, percent_sign: bool) -> Result<String, Fault> {
    let code = if percent_sign { "%" } else { "f" };
    match number(value) {
        Some(n) => Ok(if percent_sign { percent(n.float(), places) } else { fixed(n.float(), places) }),
        None => match value {
            Value::Null => fault("TypeError", String::from("unsupported format string passed to NoneType.__format__")),
            other => fault("ValueError", format!("Unknown format code '{}' for object of type '{}'", code, other.type_name())),
        },
    }
}

/// `path.stem` of a file's name.
pub fn stem(name: &str) -> String {
    match name.rfind('.') {
        Some(at) if at > 0 && at + 1 < name.len() => String::from(&name[..at]),
        _ => String::from(name),
    }
}

/// One row of the table, for a kept file by its name and its JSON.
pub fn row(name: &str, kept: &Value) -> Result<String, Fault> {
    let mut bad: Vec<String> = Vec::new();
    for station in iterate(field(kept, "stations")?)? {
        let verdict = field(&station, "verdict")?;
        if verdict.as_text() != Some("pass") {
            let Value::Text(station_name) = field(&station, "station")? else {
                return fault("TypeError", String::from("unsupported operand type(s) for +"));
            };
            let note = if verdict.as_text() == Some("not run") { " (not run)" } else { "" };
            bad.push(format!("{}{}", station_name, note));
        }
    }
    let spent = match get(kept, "usd")? {
        Some(Value::Null) | None => String::new(),
        Some(usd) => formatted(usd, 2, false)?,
    };
    let score = formatted(field(kept, "score")?, 2, false)?;
    let complete = formatted(field(kept, "completeness")?, 0, true)?;
    let index = formatted(field(kept, "index")?, 2, false)?;
    let failing = if bad.is_empty() { String::from("none") } else { bad.join(", ") };
    Ok(format!("| [{}]({}) | {} | {} | {} | {} | {} |", stem(name), name, score, complete, index, failing, spent))
}

/// The table's head.
pub const HEAD: &str = "| Design | Score | Complete | Index | Stations that fail | US$ |\n|---|---|---|---|---|---|";
