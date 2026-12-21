//! How tests/control.py reads what refuses a change: the proof's words, and a station's findings held against those of
//! the code as it is. The words that mark a finding and its figure are tests/control-faults.json's.

use crate::plan::ControlPlan;
use pyjson::text::{first_chars, is_space, splitlines, strip};

/// Where `[0-9.]+` can end, longest first, from `at`.
fn number_ends(chars: &[(usize, char)], at: usize) -> Vec<usize> {
    let mut end = at;
    while end < chars.len() && (chars[end].1.is_ascii_digit() || chars[end].1 == '.') {
        end += 1;
    }
    let mut out = Vec::new();
    while end > at {
        out.push(end);
        end -= 1;
    }
    out
}

/// Where `\S+` can end, longest first, from `at`.
fn word_ends(chars: &[(usize, char)], at: usize) -> Vec<usize> {
    let mut end = at;
    while end < chars.len() && !is_space(chars[end].1) {
        end += 1;
    }
    let mut out = Vec::new();
    while end > at {
        out.push(end);
        end -= 1;
    }
    out
}

fn byte_at(chars: &[(usize, char)], k: usize, whole: usize) -> usize {
    if k < chars.len() {
        chars[k].0
    } else {
        whole
    }
}

/// The figure that a finding ends with, or 0: `re.search(BEFORE + r'([0-9.]+) \S+' + AFTER, line)` and `float()` of
/// what it found, from the first place where it matches, with the regular expression's backtracking. A figure that
/// `float()` can't read, such as `1.2.3`, is Python's `ValueError`.
pub fn figure(line: &str, before: &str, after: &str) -> Result<f64, String> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut k = 0;
    while k <= chars.len() {
        let at = byte_at(&chars, k, line.len());
        if line[at..].starts_with(before) {
            // The characters of `before`, from `k`.
            let skip = before.chars().count();
            let number_at = k + skip;
            for number_end in number_ends(&chars, number_at) {
                if number_end < chars.len() && chars[number_end].1 == ' ' {
                    let word_at = number_end + 1;
                    for word_end in word_ends(&chars, word_at) {
                        if line[byte_at(&chars, word_end, line.len())..].starts_with(after) {
                            let found = &line[byte_at(&chars, number_at, line.len())..byte_at(&chars, number_end, line.len())];
                            return match found.parse::<f64>() {
                                Ok(x) => Ok(x),
                                Err(_) => Err(format!("ValueError: could not convert string to float: '{}'", found)),
                            };
                        }
                    }
                }
            }
        }
        k += 1;
    }
    Ok(0.0)
}

/// What a station says of a finding, without its figures: the part before the first `:`, without digits and dots.
pub fn kind(line: &str) -> String {
    let head = match line.find(':') {
        Some(at) => &line[..at],
        None => line,
    };
    let mut out = String::new();
    for c in head.chars() {
        if !(c.is_ascii_digit() || c == '.') {
            out.push(c);
        }
    }
    out
}

/// The lines that tell why a station refused: its findings, or else all it said, or else that it stopped.
pub fn why(said: &str, starts: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    for line in splitlines(said) {
        lines.push(String::from(strip(&line)));
    }
    let mut found = Vec::new();
    for line in &lines {
        let mut marked = false;
        for start in starts {
            if line.starts_with(start.as_str()) {
                marked = true;
            }
        }
        if marked {
            found.push(line.clone());
        }
    }
    if !found.is_empty() {
        return found;
    }
    if !lines.is_empty() {
        return lines;
    }
    vec![String::from("it stopped")]
}

/// What the code as it is refuses: each station's kind of finding and its figure, the last one of each.
#[derive(Clone)]
pub struct Known {
    pub found: Vec<((String, String), f64)>,
}

impl Known {
    pub fn new() -> Known {
        Known { found: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.found.clear();
    }

    /// `KNOWN[station, kind] = figure`.
    pub fn put(&mut self, station: &str, kind: &str, figure: f64) {
        for one in self.found.iter_mut() {
            if (one.0).0.as_str() == station && (one.0).1.as_str() == kind {
                one.1 = figure;
                return;
            }
        }
        self.found.push(((String::from(station), String::from(kind)), figure));
    }

    pub fn get(&self, station: &str, kind: &str) -> Option<f64> {
        for one in &self.found {
            if (one.0).0.as_str() == station && (one.0).1.as_str() == kind {
                return Some(one.1);
            }
        }
        None
    }
}

/// What a station that refused says against a change, as tests/control.py reads it: `Some` of the line that counts,
/// or `None` if all it found the code as it is finds too, no worse than `worse` times. With no edits (the code as it
/// is), what it found becomes the known findings first, and it always counts.
pub fn refusal(plan: &ControlPlan, known: &mut Known, station: &str, said: &str, edited: bool) -> Result<Option<String>, String> {
    let lines = why(said, &plan.starts);
    let mut kinds = Vec::new();
    for line in &lines {
        kinds.push(kind(line));
    }
    if !edited {
        let mut k = 0;
        while k < lines.len() {
            let found = figure(&lines[k], &plan.before, &plan.after)?;
            known.put(station, &kinds[k], found);
            k += 1;
        }
    }
    let mut new = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        match known.get(station, &kinds[k]) {
            None => new.push(lines[k].clone()),
            Some(had) => {
                let bound = plan.worse * had;
                if figure(&lines[k], &plan.before, &plan.after)? > bound && bound > 0.0 {
                    new.push(lines[k].clone());
                }
            }
        }
        k += 1;
    }
    if !new.is_empty() || !edited {
        let first = if !new.is_empty() { new[0].clone() } else { lines[0].clone() };
        return Ok(Some(format!("{}: {}", station, first_chars(&first, 170))));
    }
    Ok(None)
}

/// What the proof's words say against a change: its first line that starts as a refusal does, cut short.
pub fn proof_refusal(plan: &ControlPlan, said: &str) -> Option<String> {
    for line in splitlines(said) {
        if line.starts_with(plan.proof_error.as_str()) {
            return Some(format!("proof: {}", first_chars(&line, 110)));
        }
    }
    None
}
