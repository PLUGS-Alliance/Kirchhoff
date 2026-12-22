//! Compares two memories that the same program left behind, ours and the referee's.

use crate::one::{self, Test};
use crate::station::Departure;

/// One test or line that differs.
pub struct Apart {
    pub at: u32,
    pub kind: String,
    pub what: String,
    /// The words that differ and that no departure explains: which, ours, the referee's.
    pub words: Words,
    /// The departure that explains all of it, if one does.
    pub known: Option<String>,
}

pub fn word(bytes: &[u8], at: u32) -> Option<u32> {
    let at = at as usize;
    let four = bytes.get(at..at + 4)?;
    Some(four[0] as u32 | (four[1] as u32) << 8 | (four[2] as u32) << 16 | (four[3] as u32) << 24)
}

/// All the words from a place on.
pub fn words(ram: &[u8], from: u32) -> Vec<u32> {
    (from as usize / 4..ram.len() / 4).map(|k| word(ram, 4 * k as u32).unwrap_or(0)).collect()
}

/// Whether the program wrote that it finished.
pub fn finished(ram: &[u8], variables: u32) -> bool {
    word(ram, variables + 12) == Some(0x600D_F00D)
}

type Words = Vec<(&'static str, u32, u32)>;

/// Takes out the words whose every differing bit is explained by a departure, and names the departures. What is left
/// is not explained.
fn explain(departures: &[Departure], check: &str, kind: &str, code: (u32, u32), words: Words) -> (Words, Option<String>) {
    let mut left = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for word in words {
        let mut bits = word.1 ^ word.2;
        for departure in departures {
            let kinds = departure.kinds.iter().any(|one| one == kind || one == "any");
            let field = departure.fields.iter().any(|field| field == word.0);
            let first = code.0 & departure.first.0 == departure.first.1;
            let code = first && code.1 & departure.second.0 == departure.second.1;
            // Where the departure says what ours has to be, any other answer is a fault of ours.
            let right = departure.ours.map_or(true, |ours| word.1 & departure.bits == ours);
            if departure.check == check && kinds && field && code && right && bits & departure.bits != 0 {
                bits &= !departure.bits;
                if !names.contains(&departure.id) {
                    names.push(departure.id.clone());
                }
            }
        }
        if bits != 0 {
            left.push(word);
        }
    }
    let known = if left.is_empty() { Some(names.join(" and ")) } else { None };
    (left, known)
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
        let (kind, what, code) = if k == 0 {
            (String::from("Start"), String::new(), (0, 0))
        } else {
            let test = &tests[k as usize - 1];
            let mut what = String::new();
            for half in test.halfwords.iter() {
                what.push_str(&format!("{:04x} ", half));
            }
            let code = (test.halfwords[0], test.halfwords.get(1).copied().unwrap_or(0));
            (format!("{:?}", test.kind), what, code)
        };
        let (words, known) = explain(departures, "instructions", &kind, code, words);
        out.push(Apart { at: k, kind, what, words, known });
    }
    out
}

/// A scene of a log: the lines of the handlers, and the main program's line that ends it.
type Scene = (Vec<Vec<u32>>, Vec<u32>);

/// Cuts a log into its scenes.
fn cut(ram: &[u8], variables: u32, (start, base): (u32, u32), long: u32) -> Vec<Scene> {
    let end = word(ram, variables).unwrap_or(0).wrapping_sub(base).min(ram.len() as u32);
    let (mut out, mut lines, mut at) = (Vec::new(), Vec::new(), start);
    while at < end {
        let main = word(ram, at).unwrap_or(0) >> 16 == 0x7EAD;
        let count = if main { 3 } else { long };
        let line: Vec<u32> = (0..count).map(|j| word(ram, at + 4 * j).unwrap_or(0)).collect();
        at += 4 * count;
        if main {
            out.push((std::mem::take(&mut lines), line));
        } else {
            lines.push(line);
        }
    }
    out
}

/// What our model leaves behind when it follows the referee where that leaves Arm's manual: the departure's name, and
/// the memory.
pub type Follower = (String, Vec<u8>);

/// Compares two logs scene by scene, so that a line too many in one doesn't shift the others. A scene that differs is
/// explained only if a follower's is the referee's, word by word. Gives the scenes that were compared, and those that
/// differ.
pub fn by_scene(
    followers: &[Follower],
    ours: &[u8],
    theirs: &[u8],
    variables: u32,
    records: (u32, u32),
    main_names: &[&'static str; 3],
    names: &[&'static str],
) -> (u32, Vec<Apart>) {
    let follow: Vec<(&String, Vec<Scene>)> =
        followers.iter().map(|(name, ram)| (name, cut(ram, variables, records, names.len() as u32))).collect();
    let mine = cut(ours, variables, records, names.len() as u32);
    let other = cut(theirs, variables, records, names.len() as u32);
    let mut out = Vec::new();
    // A log ends where it is full, so one may hold a few scenes more.
    for (k, (a, b)) in mine.iter().zip(other.iter()).enumerate() {
        let mut words: Words = Vec::new();
        if a.0.len() != b.0.len() {
            words.push(("lines", a.0.len() as u32, b.0.len() as u32));
        }
        for (one, two) in a.0.iter().zip(b.0.iter()) {
            for (j, &name) in names.iter().enumerate() {
                if one[j] != two[j] {
                    words.push((name, one[j], two[j]));
                }
            }
        }
        for (j, &name) in main_names.iter().enumerate() {
            if a.1[j] != b.1[j] {
                words.push((name, a.1[j], b.1[j]));
            }
        }
        if !words.is_empty() {
            let what = format!("{} from the end", a.1[0] & 0xFFFF);
            let known = follow.iter().find(|(_, scenes)| scenes.get(k) == Some(b)).map(|(name, _)| (*name).clone());
            out.push(Apart { at: k as u32, kind: String::from("scene"), what, words, known });
        }
    }
    (mine.len().min(other.len()) as u32, out)
}

/// Compares two logs, line by line, up to the end of the longer one. `main` and `names` are the words of a line of the
/// main program and of a handler.
pub fn logs(
    check: &str,
    ours: &[u8],
    theirs: &[u8],
    variables: u32,
    records: (u32, u32),
    main_names: &[&'static str; 3],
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
                let name = if main { main_names[j as usize] } else { names[j as usize] };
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
            let (words, known) = explain(departures, check, &kind, (0, 0), words);
            let what = if main { format!("scene {} from the end", line & 0xFFFF) } else { format!("exception {}", line & 511) };
            out.push(Apart { at: lines, kind, what, words, known });
        }
        at += 4 * long;
        lines += 1;
    }
    (lines, out)
}
