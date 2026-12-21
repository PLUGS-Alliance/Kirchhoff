//! What tests/keep.py keeps of a whole run: `verdicts.txt`, what each station of the twin said, and `findings.json`,
//! the figures of the stations that write them one by one, with the Bench's stations after them. It is given the texts
//! and returns what is written and printed; the binary `keep_run` reads and writes the files.
//!
//! The station names, the files copied, the folders looked in and the words of a verdict are tests/run.json's `keep`.
//! A findings file whose verdict is not one of those words, or that has no station's name or no findings, is refused
//! before anything is written: a station that did not finish its file is never kept. tests/keep.py writes both files
//! first and then stops on such a file with a KeyError.

use crate::kept::{failing, Verdict};
use pyjson::Value;

/// tests/run.json's `keep`.
#[derive(Clone)]
pub struct Rules {
    /// The twin's stations whose words go to verdicts.txt, in order.
    pub twin: Vec<String>,
    /// The files copied to the results, and the folders of the run they are looked for in, in order.
    pub files: Vec<String>,
    pub looked_in: Vec<String>,
    /// The circuit station's answer, copied to the results under its own name.
    pub circuit: String,
    /// The factory's folder, copied whole.
    pub factory: String,
    /// The Bench's stations file, in the Bench's folder.
    pub bench: String,
    /// What findings.json says it is of.
    pub device: String,
    /// The words of a verdict.
    pub pass: String,
    pub fail: String,
    pub not_run: String,
    /// The marks of a path of this machine, `/NAME/` for each top folder that tests/run.json names: both make the paths
    /// of the run's folders `.`; the first refuses.
    pub refused: String,
    pub machine: Vec<String>,
}

fn texts(value: &Value, name: &str) -> Result<Vec<String>, String> {
    let Some(list) = value.get(name).and_then(|found| found.items()) else {
        return Err(format!("tests/run.json's keep has no list `{}`", name));
    };
    let mut out = Vec::new();
    for one in list {
        match one.as_text() {
            Some(text) => out.push(String::from(text)),
            None => return Err(format!("tests/run.json's keep.{} holds a value that is not a text", name)),
        }
    }
    Ok(out)
}

fn text(value: &Value, name: &str) -> Result<String, String> {
    match value.get(name).and_then(|found| found.as_text()) {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("tests/run.json's keep has no text `{}`", name)),
    }
}

/// Reads tests/run.json's `keep`.
pub fn rules(run: &Value) -> Result<Rules, String> {
    let Some(keep) = run.get("keep") else {
        return Err(String::from("tests/run.json has no `keep`"));
    };
    let Some(verdicts) = keep.get("verdicts") else {
        return Err(String::from("tests/run.json's keep has no `verdicts`"));
    };
    let Some(paths) = keep.get("paths") else {
        return Err(String::from("tests/run.json's keep has no `paths`"));
    };
    Ok(Rules {
        twin: texts(keep, "twin")?,
        files: texts(keep, "files")?,
        looked_in: texts(keep, "looked_in")?,
        circuit: text(keep, "circuit")?,
        factory: text(keep, "factory")?,
        bench: text(keep, "bench")?,
        device: text(keep, "device")?,
        pass: text(verdicts, "pass")?,
        fail: text(verdicts, "fail")?,
        not_run: text(verdicts, "not_run")?,
        refused: format!("/{}/", text(paths, "refused")?),
        machine: texts(paths, "machine")?.iter().map(|top| format!("/{}/", top)).collect(),
    })
}

/// verdicts.txt: for each of the twin's stations, `== NAME` and what it said, stripped, or `not run`.
pub fn verdicts_text(rules: &Rules, said: &[Option<String>]) -> String {
    let mut parts = Vec::new();
    let mut k = 0;
    while k < rules.twin.len() {
        let words = match said.get(k) {
            Some(Some(text)) => String::from(pyjson::strip(text)),
            _ => String::from("not run"),
        };
        parts.push(format!("== {}\n{}", rules.twin[k], words));
        k += 1;
    }
    let mut text = parts.join("\n");
    text.push('\n');
    text
}

/// One station of findings.json, read: its name, its verdict and how many findings it has.
pub struct Station {
    pub name: String,
    pub verdict: Verdict,
    pub findings: usize,
}

/// Each station's name, verdict and count of findings; a station whose verdict is not one of the words, or that has no
/// name or no list of findings, is refused, with where it came from.
pub fn stations(rules: &Rules, found: &[(String, Value)]) -> Result<Vec<Station>, String> {
    let mut out = Vec::new();
    for (whence, value) in found {
        let verdict = match value.get("verdict").and_then(|v| v.as_text()) {
            Some(word) if word == rules.pass.as_str() => Verdict::Pass,
            Some(word) if word == rules.fail.as_str() => Verdict::Fail,
            Some(word) if word == rules.not_run.as_str() => Verdict::NotRun,
            Some(word) => return Err(format!("{} has the verdict {}, which no finished station writes", whence, word)),
            None => return Err(format!("{} has no verdict, so its station did not finish", whence)),
        };
        let Some(name) = value.get("station").and_then(|v| v.as_text()) else {
            return Err(format!("{} names no station", whence));
        };
        let Some(findings) = value.get("findings").and_then(|v| v.items()) else {
            return Err(format!("{} has no findings", whence));
        };
        out.push(Station { name: String::from(name), verdict, findings: findings.len() });
    }
    Ok(out)
}

/// findings.json's text, without its last newline: `json.dumps({'device': ..., 'stations': found}, indent=1)`.
pub fn findings_text(rules: &Rules, found: &[(String, Value)]) -> String {
    let mut list = Vec::new();
    for (_, value) in found {
        list.push(value.clone());
    }
    let whole = Value::Object(vec![
        (String::from("device"), pyjson::text(&rules.device)),
        (String::from("stations"), Value::List(list)),
    ]);
    pyjson::dumps_indent(&whole, 1)
}

/// The two texts with the run's folders written `.`, as tests/keep.py does when either has a path of this machine in
/// it; `Err` if a path of this machine is still there.
pub fn without_paths(rules: &Rules, text: &str, told: &str, carried: &str, bench: &str) -> Result<(String, String), String> {
    let mut text = String::from(text);
    let mut told = String::from(told);
    // tests/keep.py looks at each of the two as they were, and replaces in both each time.
    let given = [text.clone(), told.clone()];
    for what in given.iter() {
        let mut marked = false;
        for mark in &rules.machine {
            if what.contains(mark.as_str()) {
                marked = true;
            }
        }
        if marked {
            text = text.replace(carried, ".").replace(bench, ".");
            told = told.replace(carried, ".").replace(bench, ".");
        }
    }
    if format!("{}{}", text, told).contains(rules.refused.as_str()) {
        return Err(String::from("a path of this machine is in the results"));
    }
    Ok((text, told))
}

/// The line printed at the end: how many stations and figures, and which failed.
pub fn summary(found: &[Station]) -> String {
    let mut named = Vec::new();
    let mut figures = 0;
    for one in found {
        named.push((one.name.clone(), one.verdict));
        figures += one.findings;
    }
    let bad = failing(&named);
    let failed = if bad.is_empty() { String::from("none") } else { bad.join(", ") };
    format!("{} stations with figures, {} figures. Failing: {}", found.len(), figures, failed)
}
