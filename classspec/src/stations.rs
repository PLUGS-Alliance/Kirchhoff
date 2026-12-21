//! bench/stations_table.py: STATIONS.md from bench/stations.json, with stage 4's test facility from worlds/test.json.
//! Each facility station's limit is read from the specification under the default profile, as stages/s04_test.py
//! reads it: the limit times the station's scale, or for a scale of `rated_mA` the limit times the rated current in mA.

use crate::value::{at, float, got, has, items, len, text};
use engine::ports::{refused, Refused};
use gates::data::Limits;
use pyjson::Value;

/// `str(text or '')` with each `|` made `/` and each line break a space, so that it sits in one cell.
pub fn cell(value: &Value) -> String {
    let said = if value.truthy() { pyjson::str_of(value) } else { String::new() };
    said.replace('|', "/").replace('\n', " ")
}

/// stages/bench_device.py's `number`: the leading number of a figure, in its own unit, or `None`.
pub fn leading(value: &Value) -> Option<f64> {
    let said = match value {
        Value::List(items) if !items.is_empty() => pyjson::str_of(&items[0]),
        other => pyjson::str_of(other),
    };
    let bytes = said.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t' || bytes[i] == b'\n' || bytes[i] == b'\r' || bytes[i] == 0x0b || bytes[i] == 0x0c) {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && bytes[i] == b'-' {
        i += 1;
    }
    let digits = i;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        i += 1;
    }
    if i == digits {
        return None;
    }
    said[start..i].parse::<f64>().ok()
}

fn limit<L: Limits>(limits: &L, key: &str) -> Result<f64, Refused> {
    limits.limit(key).map_err(Refused)
}

/// The text of STATIONS.md.
pub fn table<L: Limits>(stations: &Value, world: &Value, device: &Value, limits: &L) -> Result<String, Refused> {
    let mut tests = Vec::new();
    let mut checks = Vec::new();
    for s in items(at(stations, "stations")?)? {
        let kind = text(at(s, "kind")?)?;
        if kind.as_str() == "test station" {
            tests.push(s);
        } else if kind.as_str() == "design check" {
            checks.push(s);
        }
    }
    let mut lines: Vec<String> = Vec::new();
    lines.push(String::from("# Test stations and design checks"));
    lines.push(String::new());
    lines.push(String::from("Generated from [`bench/stations.json`](bench/stations.json) by `bazel run //classspec:stations_table`. Do not edit by hand."));
    lines.push(String::new());
    lines.push(pyjson::str_of(at(stations, "about")?));
    lines.push(String::new());
    lines.push(format!(
        "**{} test stations and {} design checks.** In the code, files and the viewer, the word `station` names either kind.",
        tests.len(),
        checks.len()
    ));
    lines.push(String::new());
    lines.push(String::from("## Test stations"));
    lines.push(String::new());
    lines.push(String::from("| Station | What it asks | The rig it copies | The standard's test | How we know the test |"));
    lines.push(String::from("| --- | --- | --- | --- | --- |"));
    for s in &tests {
        lines.push(format!(
            "| `{}` | {} | {} | {} | {} |",
            pyjson::str_of(at(s, "id")?),
            cell(&got(s, "asks")),
            cell(&got(s, "rig")),
            cell(&got(s, "test")),
            cell(&got(s, "read"))
        ));
    }
    lines.push(String::new());
    lines.push(String::from("## Design checks"));
    lines.push(String::new());
    lines.push(String::from("| Check | What it asks | What it reads | Who answers |"));
    lines.push(String::from("| --- | --- | --- | --- |"));
    for s in &checks {
        lines.push(format!("| `{}` | {} | {} | {} |", pyjson::str_of(at(s, "id")?), cell(&got(s, "asks")), cell(&got(s, "of")), cell(&got(s, "by"))));
    }
    for line in facility(world, device, limits)? {
        lines.push(line);
    }
    // How the word changed, from stations.json's `word`, as bench/stations_table.py's `word` writes it.
    let word = got(stations, "word");
    if word.truthy() {
        lines.push(String::new());
        lines.push(format!("## {}", text(at(&word, "title")?)?));
        lines.push(String::new());
        for line in items(at(&word, "lines")?)? {
            lines.push(pyjson::str_of(line));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    Ok(out)
}

/// Stage 4's simulated test facility: the end-of-line tests on a built unit, each on a rig, with its limit.
fn facility<L: Limits>(world: &Value, device: &Value, limits: &L) -> Result<Vec<String>, Refused> {
    let rating = at(device, "rating")?;
    let (Some(watts), Some(volts)) = (leading(at(rating, "power")?), leading(at(rating, "voltage")?)) else {
        return refused(String::from("the device's rating has no power or no voltage"));
    };
    let rated_a = watts / volts;
    let stations = at(world, "stations")?;
    let rigs = at(world, "rigs")?;
    let mut lines = vec![
        String::new(),
        String::from("## Stage 4's test facility"),
        String::new(),
        format!(
            "Stage 4 tests built units in a simulated facility of {} test stations on {} rigs. Each limit is read from the specification under the default profile.",
            len(stations)?,
            len(rigs)?
        ),
        String::new(),
        String::from("| Station | What it reads | Limit | The rig | The standard's test |"),
        String::from("| --- | --- | --- | --- | --- |"),
    ];
    for (name, st) in crate::value::fields(stations)? {
        let mut said = got(st, "limit");
        if has(st, "limit_from") {
            let from = at(st, "limit_from")?;
            let key = text(at(from, "key")?)?;
            let l = limit(limits, &key)?;
            said = match at(from, "scale")? {
                Value::Text(word) if word.as_str() == "rated_mA" => Value::Float(pyjson::round_float(l * rated_a * 1000.0, 2)),
                Value::Text(word) => return refused(format!("the class's test world: no scale {}", word)),
                other => Value::Float(pyjson::round_float(l * float(other)?, 6)),
            };
        }
        let shown = match said {
            Value::Null => String::from("the known-good mean and 25 %"),
            other => format!("{} {} {}", pyjson::str_of(at(st, "sense")?), pyjson::general(float(&other)?, 6), pyjson::str_of(at(st, "unit")?)),
        };
        let rig = at(at(rigs, &text(at(st, "rig")?)?)?, "rig")?;
        lines.push(format!(
            "| `{}` | {} | {} | {} | {} |",
            name,
            cell(at(st, "reads")?),
            shown,
            cell(rig),
            cell(&got(st, "clause"))
        ));
    }
    Ok(lines)
}
