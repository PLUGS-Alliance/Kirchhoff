//! What tests/stations.py prints for a group: a line for each case, and the tally with its score.

use crate::tally::tally;

/// One case's end: its title, whether it is faulty, whether a station refused it, and why.
pub struct Ended {
    pub title: String,
    pub faulty: bool,
    pub refused: bool,
    pub why: String,
}

/// What the twin said of a case: whether it refused (any exit but 0), and the first line that holds `FAIL`, stripped,
/// or else the first line, or nothing; at most 150 characters. `None` for an exit that is no verdict: a panic or a
/// signal, which tests/stations.py stops at.
pub fn judged(code: u64, said: &str) -> Option<(bool, String)> {
    if code > 2 {
        return None;
    }
    let lines = pyjson::splitlines(said);
    let mut first = None;
    for line in &lines {
        if first.is_none() && line.contains("FAIL") {
            first = Some(String::from(pyjson::strip(line)));
        }
    }
    let why = match first {
        Some(line) => line,
        None => match lines.first() {
            Some(line) => line.clone(),
            None => String::new(),
        },
    };
    Some((code != 0, pyjson::text::first_chars(&why, 150)))
}

/// The lines of a group and how many faulty cases it missed: `Err` where Python divides by zero.
pub fn lines(name: &str, ended: &[Ended]) -> Result<(Vec<String>, usize), String> {
    let mut out = Vec::new();
    let mut pairs = Vec::new();
    for one in ended {
        let word = if one.refused == one.faulty { "right" } else { "WRONG" };
        let why = if one.refused { one.why.clone() } else { String::from("passed") };
        out.push(format!("  {} {}: {}", word, one.title, why));
        pairs.push((one.faulty, one.refused));
    }
    let (faulty, sound, missed, alarms) = tally(&pairs);
    if faulty == 0 || sound == 0 {
        return Err(String::from("ZeroDivisionError: division by zero"));
    }
    let score = 1.0 - missed as f64 / faulty as f64 - alarms as f64 / sound as f64;
    // `max(0, score)` keeps 0 unless the score is greater, so no -0.000.
    let score = if score > 0.0 { score } else { 0.0 };
    out.push(format!(
        "{}: missed {} of {}, refused {} of {} sound ones, score {}",
        name,
        missed,
        faulty,
        alarms,
        sound,
        pyjson::fixed(score, 3)
    ));
    Ok((out, missed))
}
