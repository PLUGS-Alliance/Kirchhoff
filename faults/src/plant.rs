//! `plant`: the prompt a model that hasn't seen the stations is given, and what is kept of its answer.

use crate::apply::apply;
use crate::facts::Facts;
use crate::py::{self, Refused};
use crate::texts::fill;
use pyjson::Value;

/// The prompt: the template filled with the counts, the requirements and the design, and, when other sets are given,
/// the changes they made, which the new set may not repeat.
pub fn prompt(template: &str, faults: i64, sound: i64, requirements: &str, design: &str, beside: Option<(&str, &[Value])>) -> String {
    let mut text = fill(template, &[
        ("FAULTS", format!("{}", faults)),
        ("SOUND", format!("{}", sound)),
        ("REQUIREMENTS", String::from(requirements)),
        ("DESIGN", String::from(design)),
    ]);
    if let Some((words, made)) = beside {
        let listed: Vec<String> = made.iter().map(|edits| format!("- {}", pyjson::dumps(edits))).collect();
        text.push_str("\n\n");
        text.push_str(words);
        text.push_str("\n\n");
        text.push_str(&listed.join("\n"));
        text.push('\n');
    }
    text
}

/// The edits of every change of the sets given, as `plant --beside` lists them.
pub fn made(sets: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for set in sets {
        if let Some(Value::List(changes)) = set.get("changes") {
            for change in changes {
                out.push(py::get(change, "edits"));
            }
        }
    }
    out
}

/// The models that answered, as `list((answer.get('modelUsage') or {}).keys())`.
pub fn by(answer: &Value) -> Value {
    let mut names = Vec::new();
    if let Some(Value::Object(usage)) = answer.get("modelUsage") {
        for (name, _) in usage {
            names.push(Value::Text(name.clone()));
        }
    }
    Value::List(names)
}

/// What a turn cost, as `f'US${answer.get("total_cost_usd", 0):.3f}'` prints it.
pub fn cost(answer: &Value) -> String {
    let dollars = match answer.get("total_cost_usd") {
        Some(value) => match pyjson::number(value) {
            Some(n) => n.float(),
            None => 0.0,
        },
        None => 0.0,
    };
    format!("US${}", pyjson::fixed(dollars, 3))
}

/// The changes in a model's answer.
pub fn changes_in(answer: &Value) -> Result<Vec<Value>, Refused> {
    let result = match py::index(answer, "result")? {
        Value::Text(text) => text.clone(),
        other => return Err(Refused::Type(format!("argument of type '{}' is not iterable", py::type_name(other)))),
    };
    let object = ask_core::object_in(&result);
    match object.get("changes") {
        Some(Value::List(changes)) => Ok(changes.clone()),
        Some(_) => Err(Refused::Type(String::from("the answer's changes are not a list"))),
        None => Ok(Vec::new()),
    }
}

/// `planted{SET}.json` from a model's answer, and the lines `plant` prints: each change that cannot be made, and the
/// count. A change that can't be made is left out. An `AttributeError` or a fault here stops it, as in Python.
pub fn planted(answer: &Value, device: &Value, faults: i64, sound: i64, facts: &Facts) -> Result<(String, Vec<String>), Refused> {
    let changes = changes_in(answer)?;
    let mut kept: Vec<Value> = Vec::new();
    let mut said: Vec<String> = Vec::new();
    for change in &changes {
        let tried = match py::index(change, "edits") {
            Ok(edits) => apply(device, edits, &facts.edits).map(|_| ()),
            Err(fault) => Err(fault),
        };
        match tried {
            Ok(()) => kept.push(change.clone()),
            Err(Refused::Value(why)) => said.push(cannot(change, &Refused::Value(why))),
            Err(Refused::Key(why)) => said.push(cannot(change, &Refused::Key(why))),
            Err(Refused::Type(why)) => said.push(cannot(change, &Refused::Type(why))),
            Err(other) => return Err(other),
        }
    }
    let file = pyjson::object(vec![
        ("by", by(answer)),
        ("asked", pyjson::object(vec![("faults", pyjson::int(faults as i128)), ("sound", pyjson::int(sound as i128))])),
        ("given", pyjson::int(changes.len() as i128)),
        ("changes", Value::List(kept.clone())),
    ]);
    said.push(format!("{} of {} changes can be made. {}", kept.len(), changes.len(), cost(answer)));
    Ok((format!("{}\n", pyjson::dumps_indent(&file, 1)), said))
}

fn cannot(change: &Value, fault: &Refused) -> String {
    format!("{} cannot be made: {}", py::str_of(&py::get(change, "id")), fault.text())
}
