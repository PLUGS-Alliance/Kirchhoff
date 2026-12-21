//! `review`: another model judges each change without the answers. The changes are shown in an order drawn from
//! draw/, under names X01, X02, ...; the order shown is kept in `shown.json`, so the answer can be read back by them.

use crate::facts::Facts;
use crate::plant::{by, cost};
use crate::py::{self, Refused};
use crate::texts::fill;
use draw::{Draw, Xoshiro};
use pyjson::Value;

/// The order the reviewer sees `count` changes in: a Fisher-Yates shuffle, walked as Python's `random.shuffle` walks
/// it, from the last place down, each swap drawn by draw/'s bounded integer from the seed and the salt.
pub fn order(count: usize, seed: u64, salt: &str) -> Vec<usize> {
    let mut drawn = Xoshiro::salted(seed, salt);
    let mut at: Vec<usize> = (0..count).collect();
    let mut i = count;
    while i > 1 {
        i -= 1;
        let j = drawn.below((i + 1) as u64) as usize;
        at.swap(i, j);
    }
    at
}

/// The name of the k-th change shown: the label and k + 1 in two digits or more.
pub fn name(label: &str, k: usize) -> String {
    format!("{}{:02}", label, k + 1)
}

/// The list the reviewer is shown: one line per change, its name and its edits as JSON.
pub fn listed(changes: &[Value], label: &str) -> String {
    let mut rows: Vec<String> = Vec::new();
    let mut k = 0;
    while k < changes.len() {
        let edits: Vec<String> = match changes[k].get("edits") {
            Some(Value::List(edits)) => edits.iter().map(|edit| pyjson::dumps(edit)).collect(),
            _ => Vec::new(),
        };
        rows.push(format!("- {}: {}", name(label, k), edits.join("; ")));
        k += 1;
    }
    rows.join("\n")
}

/// The reviewer's prompt.
pub fn prompt(template: &str, requirements: &str, design: &str, listed: &str) -> String {
    fill(template, &[
        ("REQUIREMENTS", String::from(requirements)),
        ("DESIGN", String::from(design)),
        ("CHANGES", String::from(listed)),
    ])
}

/// The changes of a planted set, in the order drawn.
pub fn shown(changes: &[Value], facts: &Facts) -> Vec<Value> {
    order(changes.len(), facts.review_seed, &facts.review_salt).into_iter().map(|k| changes[k].clone()).collect()
}

/// `shown.json` with the ids of a set in the order shown.
pub fn keep_shown(file: &Value, set: &str, changes: &[Value]) -> String {
    let mut out = file.clone();
    let ids: Vec<Value> = changes.iter().map(|change| py::get(change, "id")).collect();
    if let Value::Object(fields) = &mut out {
        let mut i = 0;
        while i < fields.len() {
            if fields[i].0.as_str() == "sets" {
                fields[i].1.put(set, Value::List(ids.clone()));
            }
            i += 1;
        }
    }
    format!("{}\n", pyjson::dumps_indent(&out, 1))
}

/// The ids of a set in the order shown, from `shown.json`.
pub fn ids_shown(file: &Value, set: &str) -> Result<Vec<Value>, Refused> {
    match py::index(py::index(file, "sets")?, set)? {
        Value::List(ids) => Ok(ids.clone()),
        other => Err(Refused::Type(format!("the set {} in shown.json is a {}", set, py::type_name(other)))),
    }
}

/// `review{SET}.json` from the reviewer's answer, and the line `review` prints. `planted` is the planted set, `ids`
/// the changes' ids in the order shown.
pub fn reviewed(answer: &Value, planted: &Value, ids: &[Value], facts: &Facts) -> Result<(String, String), Refused> {
    let result = match py::index(answer, "result")? {
        Value::Text(text) => text.clone(),
        other => return Err(Refused::Type(format!("argument of type '{}' is not iterable", py::type_name(other)))),
    };
    let names: Vec<(String, Value)> = (0..ids.len()).map(|k| (name(&facts.review_label, k), ids[k].clone())).collect();
    let said = match ask_core::object_in(&result).get("verdicts") {
        Some(Value::List(verdicts)) => verdicts.clone(),
        _ => Vec::new(),
    };
    // {names[v['id']]: v for v in verdicts if v.get('id') in names}: a later verdict of the same change wins.
    let mut verdicts: Vec<(String, Value)> = Vec::new();
    for verdict in &said {
        let id = py::get(verdict, "id");
        py::hashable(&id)?;
        if let Value::Text(id) = &id {
            if let Some((_, change)) = names.iter().find(|(shown_as, _)| shown_as.as_str() == id.as_str()) {
                let key = py::key_text(change);
                match verdicts.iter_mut().find(|(have, _)| have.as_str() == key.as_str()) {
                    Some(slot) => slot.1 = verdict.clone(),
                    None => verdicts.push((key, verdict.clone())),
                }
            }
        }
    }
    verdicts.sort_by(|a, b| a.0.cmp(&b.0));
    let mut written: Vec<(String, Value)> = Vec::new();
    for (id, verdict) in &verdicts {
        let why = match verdict.get("why") {
            Some(why) => why.clone(),
            None => Value::Text(String::new()),
        };
        written.push((id.clone(), pyjson::object(vec![("verdict", py::index(verdict, "verdict")?.clone()), ("why", why)])));
    }
    let file = pyjson::object(vec![("by", by(answer)), ("verdicts", Value::Object(written))]);
    let changes = match py::index(planted, "changes")? {
        Value::List(changes) => changes.clone(),
        _ => Vec::new(),
    };
    let mut agree = 0;
    for change in &changes {
        let expected = if py::truthy(py::index(change, "sound")?) { &facts.sound_word } else { &facts.fault_word };
        let id = py::key_text(&py::get(change, "id"));
        if let Some((_, verdict)) = verdicts.iter().find(|(have, _)| have.as_str() == id.as_str()) {
            if let Some(Value::Text(word)) = verdict.get("verdict") {
                if word.as_str() == expected.as_str() {
                    agree += 1;
                }
            }
        }
    }
    let line = format!("{} judged, and {} of {} as the planter has them. {}", verdicts.len(), agree, changes.len(), cost(answer));
    Ok((format!("{}\n", pyjson::dumps_indent(&file, 1)), line))
}
