//! `tell`: misses and false alarms. A change counts when the planter and the reviewer agree on it; the others are
//! listed as disputed.

use crate::facts::Facts;
use crate::py::{self, Refused};
use pyjson::Value;

fn count_value(n: usize) -> Value {
    pyjson::int(n as i128)
}

fn texts_of(rows: &[Value], key: &str) -> Value {
    Value::List(rows.iter().map(|row| py::get(row, key)).collect())
}

fn field(row: &Value, key: &str) -> Value {
    py::get(row, key)
}

/// `result.json` and the lines `tell` prints. `planted` is the planted set, `review` its review file, and `verdicts`
/// the stations' verdict of each change that has one, by its id.
pub fn tell(planted: &Value, review: &Value, verdicts: &[(String, Value)], facts: &Facts) -> Result<(String, Vec<String>), Refused> {
    let judged = py::index(review, "verdicts")?;
    let changes = match py::index(planted, "changes")? {
        Value::List(changes) => changes.clone(),
        _ => Vec::new(),
    };
    let mut rows: Vec<Value> = Vec::new();
    for change in &changes {
        let id = py::key_text(py::index(change, "id")?);
        let verdict = match verdicts.iter().find(|(have, _)| have.as_str() == id.as_str()) {
            Some((_, verdict)) => verdict,
            None => continue,
        };
        let sound = py::truthy(py::index(change, "sound")?);
        let expected = if sound { &facts.sound_word } else { &facts.fault_word };
        let reviewer = match judged.get(&id) {
            Some(said) => py::get(said, "verdict"),
            None => Value::Null,
        };
        let agreed = match &reviewer {
            Value::Text(word) => word.as_str() == expected.as_str(),
            _ => false,
        };
        rows.push(pyjson::object(vec![
            ("id", py::index(change, "id")?.clone()),
            ("sound", py::index(change, "sound")?.clone()),
            ("seen", py::index(change, "seen")?.clone()),
            ("breaks", py::index(change, "breaks")?.clone()),
            ("agreed", Value::Bool(agreed)),
            ("reviewer", reviewer),
            ("stopped", py::index(verdict, "stopped")?.clone()),
            ("by", py::index(verdict, "by")?.clone()),
            ("edits", py::index(change, "edits")?.clone()),
            ("why", py::index(change, "why")?.clone()),
        ]));
    }
    let agreed = |row: &Value| py::truthy(&field(row, "agreed"));
    let sound = |row: &Value| py::truthy(&field(row, "sound"));
    let stopped = |row: &Value| py::truthy(&field(row, "stopped"));
    let counted: Vec<Value> = rows.iter().filter(|row| agreed(row)).cloned().collect();
    let bad: Vec<Value> = counted.iter().filter(|row| !sound(row)).cloned().collect();
    let good: Vec<Value> = counted.iter().filter(|row| sound(row)).cloned().collect();
    let missed: Vec<Value> = bad.iter().filter(|row| !stopped(row)).cloned().collect();
    let alarms: Vec<Value> = good.iter().filter(|row| stopped(row)).cloned().collect();
    let disputed: Vec<Value> = rows.iter().filter(|row| !agreed(row)).cloned().collect();
    // round(max(0.0, 1 - missed / max(1, faults) - alarms / max(1, sound)), 4), each division a float's.
    let raw = 1.0 - missed.len() as f64 / bad.len().max(1) as f64 - alarms.len() as f64 / good.len().max(1) as f64;
    let score = pyjson::round_float(if raw > 0.0 { raw } else { 0.0 }, 4);
    let mut easy: Vec<(String, Value)> = Vec::new();
    for how in &facts.seen {
        let mut of_it: Vec<&Value> = Vec::new();
        for row in &bad {
            if let Value::Text(seen) = field(row, "seen") {
                if seen.as_str() == how.as_str() {
                    of_it.push(row);
                }
            }
        }
        let caught = of_it.iter().filter(|row| stopped(row)).count();
        easy.push((how.clone(), Value::List(vec![count_value(caught), count_value(of_it.len())])));
    }
    let by_how_easy = Value::Object(easy);
    let result = pyjson::object(vec![
        ("by", py::index(planted, "by")?.clone()),
        ("faults", count_value(bad.len())),
        ("missed", texts_of(&missed, "id")),
        ("sound", count_value(good.len())),
        ("false_alarms", texts_of(&alarms, "id")),
        ("score", Value::Float(score)),
        ("disputed", texts_of(&disputed, "id")),
        ("by_how_easy", by_how_easy.clone()),
        ("rows", Value::List(rows.clone())),
    ]);
    let mut said: Vec<String> = Vec::new();
    said.push(format!(
        "score {}: {} of {} faults missed, {} of {} sound changes stopped, {} disputed",
        pyjson::float_repr(score),
        missed.len(),
        bad.len(),
        alarms.len(),
        good.len(),
        disputed.len()
    ));
    said.push(format!("by how easy they were meant to be: {}", pyjson::repr(&by_how_easy)));
    for row in &missed {
        said.push(format!(
            "  missed {} {} | {} | {}",
            py::str_of(&field(row, "id")),
            py::str_of(&field(row, "seen")),
            pyjson::text::first_chars(&pyjson::dumps(&field(row, "edits")), 130),
            pyjson::text::first_chars(&py::str_of(&field(row, "breaks")), 90)
        ));
    }
    for row in &alarms {
        said.push(format!(
            "  false alarm {} {} {}",
            py::str_of(&field(row, "id")),
            py::str_of(&field(row, "by")),
            pyjson::text::first_chars(&pyjson::dumps(&field(row, "edits")), 130)
        ));
    }
    Ok((format!("{}\n", pyjson::dumps_indent(&result, 1)), said))
}
