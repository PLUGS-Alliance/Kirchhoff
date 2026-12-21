//! Compares two memories that the same program left behind, ours and the referee's.

use crate::one::{self, Test};
use crate::station::Departure;

/// One test or line that differs.
pub struct Apart {
    pub at: u32,
    pub kind: String,
    pub what: String,
    /// The words that differ: which, ours, the referee's.
    pub words: Vec<(&'static str, u32, u32)>,
    /// The departure that explains all of it, if one does.
    pub known: Option<String>,
}

pub fn word(bytes: &[u8], at: u32) -> Option<u32> {
    let at = at as usize;
    let four = bytes.get(at..at + 4)?;
    Some(four[0] as u32 | (four[1] as u32) << 8 | (four[2] as u32) << 16 | (four[3] as u32) << 24)
}

/// Whether the program wrote that it finished.
pub fn finished(ram: &[u8], variables: u32) -> bool {
    word(ram, variables + 12) == Some(0x600D_F00D)
}

/// The departure that covers these words of this kind, if there is one.
fn known(departures: &[Departure], check: &str, kind: &str, words: &[(&'static str, u32, u32)]) -> Option<String> {
    for departure in departures {
        let kinds = departure.kinds.iter().any(|one| one == kind || one == "any");
        let fields = words.iter().all(|word| {
            (word.1 ^ word.2) & !departure.bits == 0 && departure.fields.iter().any(|field| field == word.0)
        });
        if departure.check == check && kinds && fields {
            return Some(departure.id.clone());
        }
    }
    None
}

/// Compares the records of one batch of tests. `records` is where they start in the RAM.
pub fn tests(tests: &[Test], ours: &[u8], theirs: &[u8], records: u32, departures: &[Departure]) -> Vec<Apart> {
    let mut out = Vec::new();
    // The first record is the program's own start.
    for k in 0..tests.len() as u32 + 1 {
        let mut words = Vec::new();
        for (j, &name) in one::FIELDS.iter().enumerate() {
            let at = records + 4 * (k * one::RECORD + j as u32);
            let (mine, other) = (word(ours, at).unwrap_or(0), word(theirs, at).unwrap_or(1));
            if mine != other {
                words.push((name, mine, other));
            }
        }
        if words.is_empty() {
            continue;
        }
        let (kind, what) = if k == 0 {
            (String::from("Start"), String::new())
        } else {
            let test = &tests[k as usize - 1];
            let mut what = String::new();
            for half in test.halfwords.iter() {
                what.push_str(&format!("{:04x} ", half));
            }
            (format!("{:?}", test.kind), what)
        };
        let known = known(departures, "instructions", &kind, &words);
        out.push(Apart { at: k, kind, what, words, known });
    }
    out
}

/// Compares two logs, line by line, up to the end of the longer one.
pub fn logs(
    ours: &[u8],
    theirs: &[u8],
    variables: u32,
    records: (u32, u32),
    names: &[&'static str],
    departures: &[Departure],
) -> (u32, Vec<Apart>) {
    let (start, base) = records;
    let end = |ram: &[u8]| word(ram, variables).unwrap_or(0).wrapping_sub(base).min(ram.len() as u32);
    let end = end(ours).max(end(theirs));
    let mut out = Vec::new();
    let mut at = start;
    let mut lines = 0;
    while at < end {
        let main = word(ours, at).unwrap_or(0) >> 16 == 0x7EAD;
        let long = if main { 3 } else { names.len() as u32 };
        let mut words = Vec::new();
        for j in 0..long {
            let (mine, other) = (word(ours, at + 4 * j).unwrap_or(0), word(theirs, at + 4 * j).unwrap_or(1));
            if mine != other {
                let name = if main && j == 2 { "stack pointer" } else { names[j as usize] };
                words.push((name, mine, other));
            }
        }
        if !words.is_empty() {
            let line = word(ours, at).unwrap_or(0);
            let kind = String::from(match line >> 28 {
                5 => "handler starts",
                6 => "between its jobs",
                _ if main => "main program",
                _ => "handler ends",
            });
            let known = known(departures, "exceptions", &kind, &words);
            out.push(Apart { at: lines, kind, what: format!("exception {}", line & 511), words, known });
        }
        at += 4 * long;
        lines += 1;
    }
    (lines, out)
}
