//! Golden tests of the planted faults, which need no Python and no model.
//!
//! `given/` holds a copy of the files that faults.py reads (the device in pieces, see `joined`), as they were when the
//! port was shown equal to it on 21 December 2026. `golden/` holds what the Python made of them then: the sha256 of
//! each faulted device (or its error), of the texts a model is shown, and what `tell` printed. The kept planted and
//! review files are rebuilt from the kept answers, and the kept tallies (results/faults/set-N.json) from the stations'
//! verdicts that they list, byte for byte. A change to the live files doesn't break these tests.
//!
//! Each check returns what went wrong, so that the test can say all of it at once.

use faults::{apply, plant, review, tell, texts, Facts, Refused};
use pyjson::Value;

/// A file kept in pieces, joined again. Rattle can't yet prove a function that holds a string of much more than
/// 48 kB, so the golden script cut each larger file into pieces of at most 30 kB.
macro_rules! joined {
    ($($piece:expr),+) => {{
        let mut whole = String::new();
        $(whole.push_str($piece);)+
        whole
    }};
}

fn parsed(text: &str) -> Value {
    match pyjson::loads(text) {
        Ok(value) => value,
        Err(fault) => panic!("{}", fault.text()),
    }
}

fn device_text() -> String {
    joined!(
        include_str!("given/micro-inverter.json.part1"),
        include_str!("given/micro-inverter.json.part2"),
        include_str!("given/micro-inverter.json.part3"),
        include_str!("given/micro-inverter.json.part4")
    )
}

fn facts() -> Facts {
    match Facts::read(&parsed(include_str!("given/faults.json"))) {
        Ok(facts) => facts,
        Err(fault) => panic!("{}", fault),
    }
}

fn expected() -> Value {
    parsed(include_str!("golden/expected.json"))
}

fn cases() -> Value {
    parsed(joined!(include_str!("golden/cases.json.part1"), include_str!("golden/cases.json.part2")).as_str())
}

/// The kept files of a set: its planted file, the planter's answer, its review and the reviewer's answer, and the tally.
struct Set {
    name: &'static str,
    planted: &'static str,
    planted_answer: &'static str,
    review: &'static str,
    review_answer: &'static str,
    told: &'static str,
}

fn sets() -> Vec<Set> {
    vec![
        Set {
            name: "1",
            planted: include_str!("given/planted.json"),
            planted_answer: include_str!("given/planted-answer.json"),
            review: include_str!("given/review.json"),
            review_answer: include_str!("given/review-answer.json"),
            told: include_str!("given/set-1.json"),
        },
        Set {
            name: "2",
            planted: include_str!("given/planted-2.json"),
            planted_answer: include_str!("given/planted-answer-2.json"),
            review: include_str!("given/review-2.json"),
            review_answer: include_str!("given/review-answer-2.json"),
            told: include_str!("given/set-2.json"),
        },
        Set {
            name: "3",
            planted: include_str!("given/planted-3.json"),
            planted_answer: include_str!("given/planted-answer-3.json"),
            review: include_str!("given/review-3.json"),
            review_answer: include_str!("given/review-answer-3.json"),
            told: include_str!("given/set-3.json"),
        },
    ]
}

fn text_at(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::Text(text)) => text.clone(),
        _ => panic!("no text at {}", key),
    }
}

fn whole_at(value: &Value, path: &[&str]) -> i64 {
    let mut here = value;
    for key in path {
        here = match here.get(key) {
            Some(next) => next,
            None => panic!("no {}", key),
        };
    }
    match here {
        Value::Int(text) => text.parse::<i64>().unwrap_or(-1),
        _ => panic!("not a whole number"),
    }
}

fn sha(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

fn told(fault: &Refused) -> String {
    format!("{}: {}\n", fault.name(), fault.text())
}

fn say(wrong: &[String]) {
    for line in wrong {
        eprintln!("{}", line);
    }
}

/// Each faulted device, or its error, is the Python's to the byte.
fn each_device_is_pythons() -> Vec<String> {
    let device = parsed(device_text().as_str());
    let facts = facts();
    let mut wrong = Vec::new();
    let all = cases();
    let items = match all {
        Value::List(items) => items,
        _ => panic!("cases.json is not a list"),
    };
    for case in &items {
        let name = text_at(case, "name");
        let edits = match case.get("edits") {
            Some(edits) => edits.clone(),
            None => panic!("{} has no edits", name),
        };
        let made = match apply(&device, &edits, &facts.edits) {
            Ok(changed) => format!("{}\n", pyjson::dumps_indent(&changed, 1)),
            Err(fault) => told(&fault),
        };
        if sha(&made) != text_at(case, "sha256") {
            let shown: String = made.chars().take(200).collect();
            wrong.push(format!("{}: not the Python's device: {}", name, shown));
        }
    }
    if items.len() != 156 {
        wrong.push(format!("{} cases, not 156", items.len()));
    }
    wrong
}

/// The design, the requirements and the plant prompts are the Python's.
fn texts_are_pythons() -> Vec<String> {
    let device = parsed(device_text().as_str());
    let facts = facts();
    let golden = expected();
    let mut wrong = Vec::new();
    let design = match texts::design(&device, &facts) {
        Ok(text) => text,
        Err(fault) => panic!("{}", fault.text()),
    };
    let requirements = match texts::requirements(include_str!("given/brief.md"), &facts) {
        Ok(text) => text,
        Err(fault) => panic!("{}", fault.text()),
    };
    if sha(&design) != text_at(&golden, "design") {
        wrong.push(String::from("the design is not the Python's"));
    }
    if sha(&requirements) != text_at(&golden, "requirements") {
        wrong.push(String::from("the requirements are not the Python's"));
    }
    let template = include_str!("given/plant.md");
    let alone = plant::prompt(template, facts.plant_faults, facts.plant_sound, &requirements, &design, None);
    if sha(&alone) != text_at(&golden, "plant") {
        wrong.push(String::from("the plant prompt is not the Python's"));
    }
    let made = plant::made(&[parsed(include_str!("given/planted.json")), parsed(include_str!("given/planted-2.json"))]);
    let beside = plant::prompt(template, facts.plant_faults, facts.plant_sound, &requirements, &design, Some((&facts.plant_beside, &made)));
    if sha(&beside) != text_at(&golden, "plant_beside_1_2") {
        wrong.push(String::from("the plant prompt beside sets 1 and 2 is not the Python's"));
    }
    for set in sets() {
        let planted = parsed(set.planted);
        let changes = match planted.get("changes") {
            Some(Value::List(changes)) => changes.clone(),
            _ => panic!("no changes"),
        };
        let shown = review::shown(&changes, &facts);
        let prompt = review::prompt(include_str!("given/judge.md"), &requirements, &design, &review::listed(&shown, &facts.review_label));
        let judge = match golden.get("judge").and_then(|all| all.get(set.name)) {
            Some(judge) => judge.clone(),
            None => panic!("no judge for {}", set.name),
        };
        if sha(&prompt) != text_at(&judge, "sha256") {
            wrong.push(format!("set {}: the reviewer's prompt is not the Python's", set.name));
        }
        let ids: Vec<Value> = shown.iter().map(|change| change.get("id").cloned().unwrap_or(Value::Null)).collect();
        if pyjson::dumps(&Value::List(ids)) != pyjson::dumps(judge.get("ids").unwrap_or(&Value::Null)) {
            wrong.push(format!("set {}: not the Python's order", set.name));
        }
    }
    wrong
}

/// planted*.json and review*.json, rebuilt from the kept answers, are the kept files to the byte, and the answers
/// write back as they were read.
fn kept_files_are_rebuilt() -> Vec<String> {
    let device = parsed(device_text().as_str());
    let facts = facts();
    let shown = parsed(include_str!("given/shown.json"));
    let mut wrong = Vec::new();
    for set in sets() {
        let kept = parsed(set.planted);
        let answer = parsed(set.planted_answer);
        if pyjson::dumps_indent(&answer, 1) != set.planted_answer {
            wrong.push(format!("set {}: the planter's answer does not write back as it was", set.name));
        }
        let faults = whole_at(&kept, &["asked", "faults"]);
        let sound = whole_at(&kept, &["asked", "sound"]);
        match plant::planted(&answer, &device, faults, sound, &facts) {
            Ok((text, said)) => {
                if text != set.planted {
                    wrong.push(format!("set {}: planted is not rebuilt", set.name));
                }
                if said.len() != 1 {
                    wrong.push(format!("set {}: a change was refused: {}", set.name, said.join(" / ")));
                }
            }
            Err(fault) => wrong.push(format!("set {}: {}", set.name, fault.text())),
        }
        let answer = parsed(set.review_answer);
        if pyjson::dumps_indent(&answer, 1) != set.review_answer {
            wrong.push(format!("set {}: the reviewer's answer does not write back as it was", set.name));
        }
        let ids = match review::ids_shown(&shown, set.name) {
            Ok(ids) => ids,
            Err(fault) => panic!("{}", fault.text()),
        };
        match review::reviewed(&answer, &kept, &ids, &facts) {
            Ok((text, _)) => {
                if text != set.review {
                    wrong.push(format!("set {}: review is not rebuilt", set.name));
                }
            }
            Err(fault) => wrong.push(format!("set {}: {}", set.name, fault.text())),
        }
    }
    wrong
}

/// Each kept tally, made again from the verdicts it lists, is the kept file to the byte, and prints what the Python
/// printed.
fn tallies_are_rebuilt() -> Vec<String> {
    let facts = facts();
    let golden = expected();
    let mut wrong = Vec::new();
    for set in sets() {
        let kept = parsed(set.told);
        let rows = match kept.get("rows") {
            Some(Value::List(rows)) => rows.clone(),
            _ => panic!("no rows"),
        };
        let verdicts: Vec<(String, Value)> = rows
            .iter()
            .map(|row| {
                let id = text_at(row, "id");
                let verdict = pyjson::object(vec![
                    ("id", Value::Text(id.clone())),
                    ("stopped", row.get("stopped").cloned().unwrap_or(Value::Null)),
                    ("by", row.get("by").cloned().unwrap_or(Value::Null)),
                ]);
                (id, verdict)
            })
            .collect();
        match tell::tell(&parsed(set.planted), &parsed(set.review), &verdicts, &facts) {
            Ok((text, said)) => {
                if text != set.told {
                    wrong.push(format!("set {}: the tally is not rebuilt", set.name));
                }
                let printed: Vec<String> = match golden.get("tell").and_then(|all| all.get(set.name)) {
                    Some(Value::List(lines)) => lines.iter().map(|line| pyjson::str_of(line)).collect(),
                    _ => panic!("no printed lines"),
                };
                if said != printed {
                    wrong.push(format!("set {}: prints {}", set.name, said.join(" / ")));
                }
            }
            Err(fault) => wrong.push(format!("set {}: {}", set.name, fault.text())),
        }
    }
    wrong
}

#[test]
fn each_device_and_refusal_is_pythons() {
    let wrong = each_device_is_pythons();
    say(&wrong);
    assert!(wrong.is_empty());
}

#[test]
fn what_a_model_is_shown_is_pythons() {
    let wrong = texts_are_pythons();
    say(&wrong);
    assert!(wrong.is_empty());
}

#[test]
fn the_kept_files_are_rebuilt_from_the_answers() {
    let wrong = kept_files_are_rebuilt();
    say(&wrong);
    assert!(wrong.is_empty());
}

#[test]
fn the_kept_tallies_are_rebuilt() {
    let wrong = tallies_are_rebuilt();
    say(&wrong);
    assert!(wrong.is_empty());
}

/// bench/test.py's `a_planted_number_keeps_its_source`: a changed control number keeps the mark and the source it had.
#[test]
fn a_planted_number_keeps_its_source() {
    let device = parsed(&device_text());
    let edits = parsed("[{\"op\": \"control\", \"name\": \"low_frequency\", \"value\": \"55 Hz\"}]");
    let changed = match faults::apply(&device, &edits, &facts().edits) {
        Ok(changed) => changed,
        Err(fault) => panic!("{}", told(&fault)),
    };
    let figure = |of: &Value| -> Vec<Value> {
        match of.get("control").and_then(|c| c.get("low_frequency")).and_then(|f| f.items()) {
            Some(items) => items.clone(),
            None => panic!("no control.low_frequency"),
        }
    };
    let mut want = vec![Value::Text(String::from("55 Hz"))];
    want.extend(figure(&device)[1..].iter().cloned());
    assert!(pyjson::dumps(&Value::List(figure(&changed))) == pyjson::dumps(&Value::List(want)));
}
