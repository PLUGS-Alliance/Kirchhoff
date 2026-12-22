//! The audit of the Bench's checks, held to the files it speaks of.
//!
//! `audit.json` has one row for each thing that is checked, scored, gated or told to an agent. `surfaces.json` says in
//! which files those things stand. This crate finds the ids in the files and says what is wrong: a thing with no row, a
//! row whose thing is gone, a row that names no outcome, a habit that is kept as a gate, a safety rule that is loosened.
//! It reads no file itself.

use pyjson::Value;

pub const OUTCOME: &str = "outcome";
pub const STANDS: &str = "stand-in";
pub const LAW: &str = "law or safety rule";
pub const HABIT: &str = "human habit";
pub const NONE: &str = "no opinion";

const LABELS: [&str; 5] = [OUTCOME, STANDS, LAW, HABIT, NONE];
const TODAY: [&str; 5] = ["gate", "weight", "shown", "told", "condition"];
const DAVID: &str = "leave for David";
const VERDICTS: [&str; 9] = [
    "keep as a gate",
    "keep the weight",
    "keep as information",
    "keep as it is",
    "widen",
    "replace with the outcome",
    "move to information",
    "drop",
    "leave for David",
];
/// What a law or a safety rule may be told: nothing here takes one away.
const FOR_A_LAW: [&str; 5] = ["keep as a gate", "keep the weight", "keep as it is", "widen", "leave for David"];

/// One id that a live file holds, with its weight if the file gives one.
pub struct Found {
    pub id: String,
    pub weight: Option<bool>,
}

pub struct Report {
    pub faults: Vec<String>,
    pub open: Vec<String>,
    pub rows: usize,
    pub counts: Vec<(String, usize)>,
}

fn has(list: &[&str], word: &str) -> bool {
    for one in list {
        if *one == word {
            return true;
        }
    }
    false
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(t)) => t.clone(),
        Some(Value::Int(t)) => t.clone(),
        _ => String::new(),
    }
}

fn words(value: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(Value::List(items)) = value {
        for one in items {
            out.push(text_of(Some(one)));
        }
    }
    out
}

/// `a.b.c` in nested objects.
fn at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut here = value;
    for step in path.split('.') {
        here = match here.get(step) {
            Some(v) => v,
            None => return None,
        };
    }
    Some(here)
}

fn is_zero(value: &Value) -> bool {
    match value {
        Value::Int(t) => t.as_str() == "0",
        Value::Float(x) => *x == 0.0,
        _ => false,
    }
}

fn all_digits(word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    for c in word.chars() {
        if !c.is_ascii_digit() {
            return false;
        }
    }
    true
}

/// Each word in double quotes on one line.
fn quoted(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    for piece in line.split('"') {
        if i % 2 == 1 {
            out.push(String::from(piece));
        }
        i += 1;
    }
    out
}

/// The ids that one surface holds in its file's text. A surface that finds none is a fault: its pattern has gone stale.
pub fn ids(surface: &Value, file: &str) -> Result<Vec<Found>, String> {
    let prefix = text_of(surface.get("prefix"));
    let name = text_of(surface.get("file"));
    let mut found: Vec<Found> = Vec::new();
    let weighs = match surface.get("weights") {
        Some(v) => v.truthy(),
        None => false,
    };
    if let Some(lines) = surface.get("lines") {
        let starts = text_of(lines.get("starts"));
        let ends = text_of(lines.get("ends"));
        let number = match lines.get("number") {
            Some(v) => v.truthy(),
            None => false,
        };
        for line in file.lines() {
            if !line.starts_with(starts.as_str()) {
                continue;
            }
            let rest = &line[starts.len()..];
            if let Some(end) = rest.find(ends.as_str()) {
                let id = &rest[..end];
                if number && !all_digits(id) {
                    continue;
                }
                found.push(Found { id: format!("{}:{}", prefix, id), weight: None });
            }
        }
    } else if surface.get("quoted").is_some() {
        let starts = text_of(surface.get("quoted"));
        for line in file.lines() {
            if line.starts_with(starts.as_str()) {
                for id in quoted(line) {
                    found.push(Found { id: format!("{}:{}", prefix, id), weight: None });
                }
            }
        }
    } else {
        let read = match pyjson::loads(file) {
            Ok(v) => v,
            Err(why) => return Err(format!("{} can't be read: {}", name, why.text())),
        };
        if surface.get("list").is_some() {
            let key = text_of(surface.get("key"));
            if let Some(Value::List(items)) = at(&read, text_of(surface.get("list")).as_str()) {
                for one in items {
                    found.push(Found { id: format!("{}:{}", prefix, text_of(one.get(key.as_str()))), weight: None });
                }
            }
        } else if let Some(Value::Object(fields)) = at(&read, text_of(surface.get("keys")).as_str()) {
            for (id, value) in fields {
                found.push(Found { id: format!("{}:{}", prefix, id), weight: if weighs { Some(!is_zero(value)) } else { None } });
            }
        }
    }
    if found.is_empty() {
        return Err(format!("{}: no {} was found there, so surfaces.json is out of step with the file", name, prefix));
    }
    Ok(found)
}

fn names(list: &Vec<Found>, id: &str) -> bool {
    for one in list {
        if one.id.as_str() == id {
            return true;
        }
    }
    false
}

fn text_named<'a>(texts: &'a Vec<(String, String)>, name: &str) -> Option<&'a str> {
    for (path, text) in texts {
        if path.as_str() == name {
            return Some(text.as_str());
        }
    }
    None
}

/// What one row must say. `id` is its name in the audit.
fn row_faults(id: &str, row: &Value, outcomes: &Value, rows: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let label = text_of(row.get("label"));
    let today = text_of(row.get("today"));
    let verdict = text_of(row.get("verdict"));
    if !has(&LABELS, label.as_str()) {
        out.push(format!("{}: its label is \"{}\". It takes one of: {}", id, label, LABELS.join(", ")));
    }
    if !has(&TODAY, today.as_str()) {
        out.push(format!("{}: `today` is \"{}\". It takes one of: {}", id, today, TODAY.join(", ")));
    }
    if !has(&VERDICTS, verdict.as_str()) {
        out.push(format!("{}: its verdict is \"{}\". It takes one of: {}", id, verdict, VERDICTS.join(", ")));
    }
    if text_of(row.get("why")).is_empty() {
        out.push(format!("{}: it gives no reason", id));
    }
    let serves = words(row.get("outcomes"));
    if serves.is_empty() {
        out.push(format!("{}: it names no outcome. Say which one it serves, or don't score it", id));
    }
    for one in &serves {
        if outcomes.get(one.as_str()).is_none() {
            out.push(format!("{}: {} is not an outcome of outcomes.json", id, one));
        }
    }
    let scored = today.as_str() == "gate" || today.as_str() == "weight";
    if label.as_str() == STANDS || label.as_str() == HABIT {
        let direct = text_of(row.get("direct"));
        let by = words(row.get("by"));
        if !has(&["yes", "partly", "no"], direct.as_str()) {
            out.push(format!("{}: say in `direct` whether its outcome is measured directly: yes, partly or no", id));
        }
        if direct.as_str() != "no" && by.is_empty() {
            out.push(format!("{}: say in `by` what measures its outcome", id));
        }
        for one in &by {
            if one.as_str() == id || rows.get(one.as_str()).is_none() {
                out.push(format!("{}: `by` names {}, which is not another row", id, one));
            }
        }
    }
    if label.as_str() == HABIT && scored && (verdict.as_str() == "keep as a gate" || verdict.as_str() == "keep the weight") {
        out.push(format!("{}: a human habit may not stay as a gate or a weight. Name the outcome and score that, or show it as information", id));
    }
    if label.as_str() == NONE && scored {
        out.push(format!("{}: it moves the score, so it can't be without an opinion", id));
    }
    if label.as_str() == LAW && !has(&FOR_A_LAW, verdict.as_str()) {
        out.push(format!("{}: it is a law or a safety rule, and this audit loosens none. Leave it for David", id));
    }
    let david = !text_of(row.get("david")).is_empty();
    if david != (verdict.as_str() == DAVID) {
        out.push(format!("{}: `david` and the verdict \"{}\" go together", id, DAVID));
    }
    out
}

/// The rows of the specification that an outcome names have to be there. `surfaces.json` names the files, and an id such as "H2 C7" holds two.
fn requirement_faults(outcomes: &Value, surfaces: &Value, texts: &Vec<(String, String)>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut there: Vec<String> = Vec::new();
    let places = match surfaces.get("requirements") {
        Some(Value::List(items)) => items,
        _ => return out,
    };
    for place in places {
        let file = text_of(place.get("file"));
        match text_named(texts, file.as_str()) {
            Some(text) => match ids(place, text) {
                Ok(found) => {
                    for one in found {
                        for word in one.id.trim_start_matches(':').split_whitespace() {
                            there.push(String::from(word));
                        }
                    }
                }
                Err(why) => out.push(why),
            },
            None => out.push(format!("{}: surfaces.json names it, and it is not there", file)),
        }
    }
    if let Some(fields) = outcomes.fields() {
        for (name, outcome) in fields {
            if let Some(Value::List(items)) = outcome.get("rows") {
                for item in items {
                    let id = text_of(Some(item));
                    if !there.contains(&id) {
                        out.push(format!("outcome {}: it names the requirement {}, and the specification has none of that name", name, id));
                    }
                }
            }
        }
    }
    out
}

/// The whole judgement. `texts` holds every file that the surfaces and the rows name, by its path.
pub fn judge(outcomes: &Value, audit: &Value, surfaces: &Value, texts: &Vec<(String, String)>) -> Report {
    let mut faults: Vec<String> = Vec::new();
    let mut open: Vec<String> = Vec::new();
    let empty = Value::Object(Vec::new());
    let known = match outcomes.get("outcomes") {
        Some(v) => v,
        None => &empty,
    };
    let rows = match audit.get("rows") {
        Some(v) => v,
        None => &empty,
    };
    let mut live: Vec<Found> = Vec::new();
    let mut prefixes: Vec<String> = Vec::new();
    if let Some(Value::List(items)) = surfaces.get("surfaces") {
        for surface in items {
            let file = text_of(surface.get("file"));
            let prefix = text_of(surface.get("prefix"));
            match text_named(texts, file.as_str()) {
                Some(text) => match ids(surface, text) {
                    Ok(found) => {
                        for one in found {
                            live.push(one);
                        }
                    }
                    Err(why) => faults.push(why),
                },
                None => faults.push(format!("{}: surfaces.json names it, and it is not there", file)),
            }
            if !prefixes.contains(&prefix) {
                prefixes.push(prefix);
            }
        }
    }
    for one in &live {
        match rows.get(one.id.as_str()) {
            None => faults.push(format!("{}: it is live and has no row in audit.json. Say which outcome it serves before it scores anything", one.id)),
            Some(row) => {
                if one.weight == Some(true) && text_of(row.get("today")).as_str() != "weight" {
                    faults.push(format!("{}: it has a weight now, and its row says it is only shown", one.id));
                }
                if one.weight == Some(false) && text_of(row.get("today")).as_str() == "weight" {
                    faults.push(format!("{}: its weight is 0 now, and its row says it has one", one.id));
                }
            }
        }
    }
    for one in requirement_faults(known, surfaces, texts) {
        faults.push(one);
    }
    let mut counts: Vec<(String, usize)> = Vec::new();
    for label in LABELS {
        counts.push((String::from(label), 0));
    }
    let mut total = 0;
    if let Some(fields) = rows.fields() {
        for (id, row) in fields {
            total += 1;
            let label = text_of(row.get("label"));
            for pair in counts.iter_mut() {
                if pair.0 == label {
                    pair.1 += 1;
                }
            }
            for one in row_faults(id.as_str(), row, known, rows) {
                faults.push(one);
            }
            let quote = text_of(row.get("quote"));
            if row.get("at").is_some() {
                let file = text_of(row.get("at"));
                match text_named(texts, file.as_str()) {
                    Some(text) => {
                        if quote.is_empty() || !text.contains(quote.as_str()) {
                            faults.push(format!("{}: {} no longer says \"{}\". Read the new words and judge them again", id, file, quote));
                        }
                    }
                    None => faults.push(format!("{}: {} is not there", id, file)),
                }
            } else {
                let mut its = String::new();
                if let Some(end) = id.find(':') {
                    its = String::from(&id[..end]);
                }
                if !prefixes.contains(&its) {
                    faults.push(format!("{}: no file is named for it. Give it `at` and `quote`, or a surface", id));
                } else if !names(&live, id.as_str()) {
                    faults.push(format!("{}: it has a row, and no live file holds it any more", id));
                }
            }
            let david = text_of(row.get("david"));
            if !david.is_empty() {
                open.push(format!("{}: {}", id, david));
            }
        }
    }
    Report { faults, open, rows: total, counts }
}

/// Every file that the surfaces and the rows name, each once.
pub fn files(audit: &Value, surfaces: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in ["surfaces", "requirements"] {
        if let Some(Value::List(items)) = surfaces.get(part) {
            for one in items {
                let file = text_of(one.get("file"));
                if !out.contains(&file) {
                    out.push(file);
                }
            }
        }
    }
    if let Some(rows) = audit.get("rows") {
        if let Some(fields) = rows.fields() {
            for (_, row) in fields {
                let file = text_of(row.get("at"));
                if !file.is_empty() && !out.contains(&file) {
                    out.push(file);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Value {
        match pyjson::loads(text) {
            Ok(v) => v,
            Err(_) => Value::Null,
        }
    }

    const OUT: &str = r#"{"outcomes": {"no-fire": {"says": "Nothing burns."}}}"#;
    const SURF: &str = r#"{"surfaces": [{"prefix": "figure", "file": "w.json", "keys": "index", "weights": true}]}"#;

    fn faults(audit: &str, weights: &str) -> Vec<String> {
        let texts = vec![(String::from("w.json"), String::from(weights)), (String::from("b.md"), String::from("Use a fuse."))];
        judge(&read(OUT), &read(audit), &read(SURF), &texts).faults
    }

    #[test]
    fn a_row_that_names_its_outcome_holds() {
        let good = r#"{"rows": {"figure:heat": {"label": "outcome", "outcomes": ["no-fire"], "today": "weight", "verdict": "keep the weight", "why": "heat burns"}}}"#;
        assert!(faults(good, r#"{"index": {"heat": 0.2}}"#).is_empty());
    }

    #[test]
    fn an_outcome_names_only_requirements_that_are_there() {
        let surf = read(r#"{"surfaces": [], "requirements": [{"file": "r.json", "list": "rows", "key": "id"}]}"#);
        let texts = vec![(String::from("r.json"), String::from(r#"{"rows": [{"id": "H2 C7"}]}"#))];
        let none = read(r#"{"rows": {}}"#);
        let good = read(r#"{"outcomes": {"works": {"says": "It works.", "rows": ["H2", "C7"]}}}"#);
        assert!(judge(&good, &none, &surf, &texts).faults.is_empty());
        let bad = read(r#"{"outcomes": {"works": {"says": "It works.", "rows": ["H3"]}}}"#);
        assert_eq!(judge(&bad, &none, &surf, &texts).faults.len(), 1);
    }

    #[test]
    fn a_new_score_with_no_row_fails() {
        let found = faults(r#"{"rows": {"figure:heat": {"label": "outcome", "outcomes": ["no-fire"], "today": "weight", "verdict": "keep the weight", "why": "x"}}}"#, r#"{"index": {"heat": 0.2, "tidiness": 0.1}}"#);
        assert!(found.len() == 1 && found[0].contains("figure:tidiness"));
    }

    #[test]
    fn a_row_with_no_outcome_fails() {
        let found = faults(r#"{"rows": {"figure:heat": {"label": "outcome", "outcomes": [], "today": "weight", "verdict": "keep the weight", "why": "x"}}}"#, r#"{"index": {"heat": 0.2}}"#);
        assert!(found.len() == 1 && found[0].contains("names no outcome"));
    }

    #[test]
    fn a_habit_may_not_stay_a_weight() {
        let row = r#"{"rows": {"figure:parts": {"label": "human habit", "outcomes": ["no-fire"], "today": "weight", "direct": "no", "by": [], "verdict": "keep the weight", "why": "x"}}}"#;
        let found = faults(row, r#"{"index": {"parts": 1}}"#);
        assert!(found.len() == 1 && found[0].contains("human habit"));
    }

    #[test]
    fn a_figure_that_is_only_shown_may_not_gain_a_weight() {
        let row = r#"{"rows": {"figure:parts": {"label": "human habit", "outcomes": ["no-fire"], "today": "shown", "direct": "no", "by": [], "verdict": "keep as information", "why": "x"}}}"#;
        assert!(faults(row, r#"{"index": {"parts": 0}}"#).is_empty());
        let found = faults(row, r#"{"index": {"parts": 0.1}}"#);
        assert!(found.len() == 1 && found[0].contains("has a weight now"));
    }

    #[test]
    fn a_safety_rule_is_never_loosened() {
        let row = r#"{"rows": {"figure:heat": {"label": "law or safety rule", "outcomes": ["no-fire"], "today": "weight", "verdict": "drop", "why": "x"}}}"#;
        let found = faults(row, r#"{"index": {"heat": 0.2}}"#);
        assert!(found.len() == 1 && found[0].contains("loosens none"));
    }

    #[test]
    fn words_that_changed_are_read_again() {
        let row = r#"{"rows": {"figure:heat": {"label": "outcome", "outcomes": ["no-fire"], "today": "weight", "verdict": "keep the weight", "why": "x"}, "told:fuse": {"label": "no opinion", "outcomes": ["no-fire"], "today": "told", "verdict": "keep as it is", "why": "x", "at": "b.md", "quote": "Use two fuses."}}}"#;
        let found = faults(row, r#"{"index": {"heat": 0.2}}"#);
        assert!(found.len() == 1 && found[0].contains("no longer says"));
    }

    #[test]
    fn ids_are_found_in_code() {
        let rules = read(r#"{"prefix": "small", "file": "s", "lines": {"starts": "    // ", "ends": ". ", "number": true}}"#);
        let found = match ids(&rules, "    // 12. Between the two.\n    // Not a rule. No.\n    // 13. Next.\n") {
            Ok(f) => f,
            Err(_) => Vec::new(),
        };
        assert!(found.len() == 2 && found[0].id == "small:12" && found[1].id == "small:13");
        let words = read(r#"{"prefix": "figure", "file": "q", "quoted": "CORE = {"}"#);
        let found = match ids(&words, "x\nCORE = {\"stress\": 3, \"parts\": 1}\n") {
            Ok(f) => f,
            Err(_) => Vec::new(),
        };
        assert!(found.len() == 2 && found[1].id == "figure:parts");
        assert!(ids(&words, "nothing").is_err());
    }
}
