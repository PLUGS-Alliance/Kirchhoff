//! What tests/control.py and tests/planted.py print and write, from what they found.

use crate::tally::{alarms, missed};
use pyjson::Value;

/// One changed case of tests/control.py: its name, whether it is faulty, and what refused it.
pub struct Tried {
    pub name: String,
    pub faulty: bool,
    pub refused_by: Vec<String>,
}

fn joined_or_passed(refused: &[String]) -> String {
    if refused.is_empty() {
        String::from("passed")
    } else {
        refused.join("; ")
    }
}

/// The line about the code as it is.
pub fn known_line(known: &[String]) -> String {
    format!("known          the code as it is: {}", joined_or_passed(known))
}

/// The line about one case.
pub fn case_line(one: &Tried) -> String {
    let wrong = one.refused_by.is_empty() == one.faulty;
    format!(
        "{}  {}  {}: {}",
        if wrong { "WRONG" } else { "right" },
        if one.faulty { "fault" } else { "sound" },
        one.name,
        joined_or_passed(&one.refused_by)
    )
}

/// Each case as the proved tallies take it: its name, whether it is faulty, and whether something refused it.
pub fn as_cases(tried: &[Tried]) -> Vec<(String, (bool, bool))> {
    let mut out = Vec::new();
    for one in tried {
        out.push((one.name.clone(), (one.faulty, !one.refused_by.is_empty())));
    }
    out
}

/// How many cases are faulty, how many missed, how many sound and how many false alarms.
pub struct Counted {
    pub faulty: usize,
    pub missed: usize,
    pub sound: usize,
    pub alarms: usize,
}

/// The counts of tests/control.py, from the proved tallies.
pub fn counted(tried: &[Tried]) -> Counted {
    let cases = as_cases(tried);
    Counted {
        faulty: crate::tally::faulty(&cases).len(),
        missed: missed(&cases).len(),
        sound: crate::tally::sound(&cases).len(),
        alarms: alarms(&cases).len(),
    }
}

/// The last line of tests/control.py.
pub fn control_summary(counts: &Counted) -> String {
    format!(
        "missed {} of {} planted faults, refused {} of {} sound changes",
        counts.missed, counts.faulty, counts.alarms, counts.sound
    )
}

fn texts(items: &[String]) -> Value {
    let mut out = Vec::new();
    for one in items {
        out.push(pyjson::text(one));
    }
    Value::List(out)
}

/// control-planted.json: `json.dumps({...}, indent=1)` and a newline.
pub fn control_json(known: &[String], tried: &[Tried], counts: &Counted) -> String {
    let mut cases = Vec::new();
    for one in tried {
        cases.push(Value::Object(vec![
            (String::from("name"), pyjson::text(&one.name)),
            (String::from("faulty"), Value::Bool(one.faulty)),
            (String::from("refused_by"), texts(&one.refused_by)),
        ]));
    }
    let whole = Value::Object(vec![
        (String::from("known"), texts(known)),
        (String::from("faulty"), pyjson::int(counts.faulty as i128)),
        (String::from("missed"), pyjson::int(counts.missed as i128)),
        (String::from("sound"), pyjson::int(counts.sound as i128)),
        (String::from("false_alarms"), pyjson::int(counts.alarms as i128)),
        (String::from("cases"), Value::List(cases)),
    ]);
    let mut text = pyjson::dumps_indent(&whole, 1);
    text.push('\n');
    text
}

/// The line about one change of tests/planted.py: `'    %-11s  %-50s %s'`.
pub fn change_line(verdict: &str, name: &str, place: &str) -> String {
    format!("    {:<11}  {:<50} {}", verdict, name, place)
}

/// How many of a set's changes got each verdict, in the order they first came.
pub struct Verdicts {
    pub counts: Vec<(String, usize)>,
}

impl Verdicts {
    pub fn new() -> Verdicts {
        Verdicts { counts: Vec::new() }
    }

    pub fn add(&mut self, verdict: &str) {
        for one in self.counts.iter_mut() {
            if one.0.as_str() == verdict {
                one.1 += 1;
                return;
            }
        }
        self.counts.push((String::from(verdict), 1));
    }

    pub fn has(&self, verdict: &str) -> bool {
        for one in &self.counts {
            if one.0.as_str() == verdict {
                return true;
            }
        }
        false
    }
}

/// A set's line at the end: `'%d %s: %s'`, with the verdicts sorted.
pub fn set_line(changes: usize, title: &str, verdicts: &Verdicts) -> String {
    let mut sorted = verdicts.counts.clone();
    sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut parts = Vec::new();
    for (verdict, n) in &sorted {
        parts.push(format!("{} {}", n, verdict));
    }
    format!("{} {}: {}", changes, title, parts.join(", "))
}

/// The score of tests/planted.py: 1, less the share of bugs missed, less the share of false alarms, and no less than 0.
pub fn score(missed: usize, bugs: usize, alarms: usize, harmless: usize) -> Result<f64, String> {
    if bugs == 0 || harmless == 0 {
        return Err(String::from("ZeroDivisionError: division by zero"));
    }
    let left = 1.0 - missed as f64 / bugs as f64 - alarms as f64 / harmless as f64;
    Ok(if left > 0.0 { left } else { 0.0 })
}

/// The last line of tests/planted.py.
pub fn score_line(missed: usize, alarms: usize, score: f64) -> String {
    format!("{} bugs missed, {} false alarms, score {}", missed, alarms, pyjson::fixed(score, 3))
}
