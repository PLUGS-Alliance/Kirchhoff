//! How tests/planted.py judges a proof trial of a changed crate, from its exit and its words:
//!
//! - `passes`: the trial passed.
//! - `no proof`: a goal that the prover settled by itself has no proof now (a line `error: `NAME` has goals`).
//! - `proof fails`: a proof that was written is no proof of the changed code (every place the words point at, a line
//!   `--> FILE:LINE`, is in the crate's proofs/).
//! - `BROKEN`: anything else, such as code that no longer compiles.
//!
//! The two patterns of the Python, `^error: `([^`]+)` has goals` and `^ *--> (\S+?):(\d+)` with `re.M`, are read here
//! by hand, as `re.findall` reads them: from each start of a line, the next search after the end of the last match.

use pyjson::text::is_space;

/// Where each line starts: at 0, and after each `\n` (where `^` matches under `re.M`).
fn line_starts(said: &str) -> Vec<usize> {
    let mut out = vec![0];
    for (at, c) in said.char_indices() {
        if c == '\n' {
            out.push(at + 1);
        }
    }
    out
}

/// `error: `NAME` has goals` at `at`: the name, and where the match ends.
fn goal_at(said: &str, at: usize) -> Option<(String, usize)> {
    let head = "error: `";
    let tail = "` has goals";
    let rest = said.get(at..)?;
    let after = rest.strip_prefix(head)?;
    // `[^`]+` takes every character up to the next backtick, new lines too, and at least one.
    let close = after.find('`')?;
    if close == 0 {
        return None;
    }
    if !after[close..].starts_with(tail) {
        return None;
    }
    Some((String::from(&after[..close]), at + head.len() + close + tail.len()))
}

/// The names of the goals that have no proof, as `re.findall(r'^error: `([^`]+)` has goals', said, re.M)`.
pub fn goals(said: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    for start in line_starts(said) {
        if start < from {
            continue;
        }
        if let Some((name, end)) = goal_at(said, start) {
            out.push(name);
            from = end;
        }
    }
    out
}

/// ` *--> FILE:LINE` at `at`: the file, the line and where the match ends. The file is the shortest run of
/// characters that are not white space after which a `:` and a digit come; the line is every digit after the `:`.
/// Digits are 0 to 9: `\d` of Python's `re` also takes other scripts' digits, which no compiler here prints.
fn place_at(said: &str, at: usize) -> Option<(String, String, usize)> {
    let rest = said.get(at..)?;
    let spaced = rest.trim_start_matches(' ');
    let after = spaced.strip_prefix("--> ")?;
    let begin = at + (rest.len() - spaced.len()) + 4;
    let chars: Vec<(usize, char)> = after.char_indices().collect();
    let mut k = 1;
    while k < chars.len() {
        if is_space(chars[k - 1].1) {
            return None;
        }
        let (colon_at, colon) = chars[k];
        if colon == ':' && k + 1 < chars.len() && chars[k + 1].1.is_ascii_digit() {
            let mut end = k + 1;
            while end < chars.len() && chars[end].1.is_ascii_digit() {
                end += 1;
            }
            let end_at = if end < chars.len() { chars[end].0 } else { after.len() };
            let file = String::from(&after[..colon_at]);
            let line = String::from(&after[colon_at + 1..end_at]);
            return Some((file, line, begin + end_at));
        }
        k += 1;
    }
    None
}

/// The places the words point at, as `re.findall(r'^ *--> (\S+?):(\d+)', said, re.M)`.
pub fn places(said: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    for start in line_starts(said) {
        if start < from {
            continue;
        }
        if let Some((file, line, end)) = place_at(said, start) {
            out.push((file, line));
            from = end;
        }
    }
    out
}

/// The verdict on one trial and where it points: `judge` of tests/planted.py.
pub fn judge(krate: &str, passes: bool, said: &str) -> (String, String) {
    if passes {
        return (String::from("passes"), String::new());
    }
    let found = goals(said);
    if !found.is_empty() {
        return (String::from("no proof"), found.join(", "));
    }
    let pointed = places(said);
    let proofs = format!("{}/proofs/", krate);
    let mut all_in_proofs = true;
    for (file, _) in &pointed {
        if !file.starts_with(proofs.as_str()) {
            all_in_proofs = false;
        }
    }
    if !pointed.is_empty() && all_in_proofs {
        let mut named = Vec::new();
        for (file, line) in &pointed {
            named.push(format!("{}:{}", file, line));
        }
        return (String::from("proof fails"), named.join(", "));
    }
    (String::from("BROKEN"), pyjson::text::first_chars(said, 400))
}
