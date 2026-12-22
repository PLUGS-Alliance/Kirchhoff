//! What tests/firmware.py decides, without reading a file or starting a program: its cases from
//! tests/firmware-faults.json, a change to a text, what the build's refusal and a station's words say, each case's line,
//! and the record firmware-planted.json. The counts are //spoil/core's proved tally. The adapter (//firmware_planted)
//! builds each changed program and runs the stations.

#[cfg(test)]
mod tests;

use pyjson::Value;

/// One planted change: a fault, or a sound change that has to pass.
#[derive(Clone)]
pub struct Case {
    pub name: String,
    pub faulty: bool,
    /// (file, old, new): a file of the firmware's source, or the settings that the build writes.
    pub edits: Vec<(String, String, String)>,
    pub level: Option<String>,
    /// (old, new) in the device file the program is built for.
    pub device: Option<(String, String)>,
    /// (old, new) in the board that the stations run it on.
    pub board: Option<(String, String)>,
}

/// tests/firmware-faults.json.
pub struct Planted {
    pub design: String,
    pub composed: String,
    pub source: String,
    pub settings: String,
    pub level: String,
    /// The station of //cortexcheck that starts each program on the crate cortex, beside the first station.
    pub start: String,
    /// The station that runs first, and the one that runs only if nothing was found before it.
    pub first: String,
    pub then: String,
    /// How many of each run at once.
    pub first_workers: usize,
    pub then_workers: usize,
    /// The faults first, then the sound changes, each in the file's order.
    pub cases: Vec<Case>,
}

fn text(value: &Value, key: &str, of: &str) -> Result<String, String> {
    match value.get(key).and_then(|v| v.as_text()) {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("{} has no text `{}`", of, key)),
    }
}

fn pair(value: &Value, key: &str, of: &str) -> Result<Option<(String, String)>, String> {
    let Some(found) = value.get(key) else {
        return Ok(None);
    };
    match found.items() {
        Some(items) if items.len() == 2 => match (items[0].as_text(), items[1].as_text()) {
            (Some(old), Some(new)) => Ok(Some((String::from(old), String::from(new)))),
            _ => Err(format!("{}'s `{}` is not two texts", of, key)),
        },
        _ => Err(format!("{}'s `{}` is not two texts", of, key)),
    }
}

fn count(value: &Value, key: &str) -> Result<usize, String> {
    match value.get(key) {
        Some(Value::Int(digits)) => match digits.parse::<usize>() {
            Ok(n) => Ok(n),
            Err(_) => Err(format!("tests/firmware-faults.json's workers.{} is not a count", key)),
        },
        _ => Err(format!("tests/firmware-faults.json's workers has no `{}`", key)),
    }
}

fn case(value: &Value) -> Result<Case, String> {
    let of = "a case of tests/firmware-faults.json";
    let name = text(value, "name", of)?;
    let faulty = match value.get("faulty") {
        Some(Value::Bool(faulty)) => *faulty,
        _ => return Err(format!("{}: `faulty` is not true or false", name)),
    };
    let Some(list) = value.get("edits").and_then(|v| v.items()) else {
        return Err(format!("{}: no list of edits", name));
    };
    let mut edits = Vec::new();
    for edit in list {
        let Some(three) = edit.items() else {
            return Err(format!("{}: an edit is not a list", name));
        };
        if three.len() != 3 {
            return Err(format!("{}: an edit is not a file, an old text and a new one", name));
        }
        match (three[0].as_text(), three[1].as_text(), three[2].as_text()) {
            (Some(file), Some(old), Some(new)) => edits.push((String::from(file), String::from(old), String::from(new))),
            _ => return Err(format!("{}: an edit holds a value that is not a text", name)),
        }
    }
    let level = match value.get("level") {
        None => None,
        Some(found) => match found.as_text() {
            Some(level) => Some(String::from(level)),
            None => return Err(format!("{}: `level` is not a text", name)),
        },
    };
    Ok(Case { device: pair(value, "device", of)?, board: pair(value, "board", of)?, name, faulty, edits, level })
}

/// Reads tests/firmware-faults.json.
pub fn planted(value: &Value) -> Result<Planted, String> {
    let of = "tests/firmware-faults.json";
    let Some(stations) = value.get("stations").and_then(|v| v.items()) else {
        return Err(format!("{} has no list `stations`", of));
    };
    if stations.len() != 2 {
        return Err(format!("{} names {} stations, not 2", of, stations.len()));
    }
    let (Some(first), Some(then)) = (stations[0].as_text(), stations[1].as_text()) else {
        return Err(format!("{}'s stations are not texts", of));
    };
    let Some(workers) = value.get("workers") else {
        return Err(format!("{} has no `workers`", of));
    };
    let Some(list) = value.get("cases").and_then(|v| v.items()) else {
        return Err(format!("{} has no list `cases`", of));
    };
    let mut faults = Vec::new();
    let mut sound = Vec::new();
    for one in list {
        let made = case(one)?;
        if made.faulty {
            faults.push(made);
        } else {
            sound.push(made);
        }
    }
    faults.extend(sound);
    Ok(Planted {
        design: text(value, "design", of)?,
        composed: text(value, "composed", of)?,
        source: text(value, "source", of)?,
        settings: text(value, "settings", of)?,
        level: text(value, "level", of)?,
        start: text(value, "start", of)?,
        first_workers: count(workers, first)?,
        then_workers: count(workers, then)?,
        first: String::from(first),
        then: String::from(then),
        cases: faults,
    })
}

/// The cases whose name holds `only`, in order.
pub fn chosen(planted: &Planted, only: &str) -> Vec<Case> {
    let mut out = Vec::new();
    for one in &planted.cases {
        if one.name.contains(only) {
            out.push(one.clone());
        }
    }
    out
}

/// The text with `old` changed to `new`; `old` has to stand there once.
pub fn change(text: &str, old: &str, new: &str, name: &str) -> Result<String, String> {
    let times = text.matches(old).count();
    if times != 1 {
        return Err(format!("{}: the text to change stands there {} times: {}", name, times, pyjson::text::first_chars(old, 60)));
    }
    Ok(text.replacen(old, new, 1))
}

/// What a build that stopped says, from what it wrote on standard error: `Ok` the reason the case is refused for, the
/// last line; `Err` if the changed program does not compile at all, which shows nothing.
pub fn build_refused(name: &str, stderr: &str) -> Result<String, String> {
    if stderr.contains("error") && !stderr.contains("ASSERT") {
        return Err(format!("{}: the changed program does not compile, which shows nothing\n{}", name, pypath::last_chars(stderr, 2000)));
    }
    let lines = pyjson::splitlines(pyjson::strip(stderr));
    let last = match lines.last() {
        Some(line) => line.clone(),
        None => return Err(String::from("IndexError: list index out of range")),
    };
    Ok(format!("the build: {}", pyjson::text::first_chars(&last, 120)))
}

/// Why a station refused the program, from what it said: its first line with `fault:` in it or that starts with
/// `twin:`, stripped, without `fault: `.
pub fn station_refused(station: &str, said: &str) -> String {
    for line in pyjson::splitlines(said) {
        if line.contains("fault:") || line.starts_with("twin:") {
            return format!("{}: {}", station, pyjson::strip(&line).replace("fault: ", ""));
        }
    }
    format!("{}: it stopped", station)
}

/// What two checks of one program found: the reasons beside each other, or the one that there is.
pub fn both(one: Option<String>, other: Option<String>) -> Option<String> {
    match (one, other) {
        (Some(one), Some(other)) => Some(format!("{}; {}", one, other)),
        (one, other) => one.or(other),
    }
}

/// The line printed for one case.
pub fn line(case: &Case, why: &Option<String>) -> String {
    let wrong = why.is_none() == case.faulty;
    let said = match why {
        Some(why) if !why.is_empty() => why.clone(),
        _ => String::from("passed"),
    };
    format!(
        "{}  {}  {}: {}",
        if wrong { "WRONG" } else { "right" },
        if case.faulty { "fault" } else { "sound" },
        case.name,
        said
    )
}

/// The score: 1, less the share of faults missed, less the share of sound changes refused, and not below 0. `None` is
/// Python's integer 0, which `max(0, …)` gives when the rest is not above it.
pub fn score(faults: usize, missed: usize, sound: usize, alarms: usize) -> Option<f64> {
    let rest = 1.0 - missed as f64 / faults.max(1) as f64 - alarms as f64 / sound.max(1) as f64;
    if rest > 0.0 {
        Some(rest)
    } else {
        None
    }
}

/// The last line printed.
pub fn summary(faults: usize, missed: usize, sound: usize, alarms: usize) -> String {
    let shown = match score(faults, missed, sound, alarms) {
        Some(value) => pyjson::fixed(value, 3),
        None => pyjson::fixed(0.0, 3),
    };
    format!("missed {} of {} planted faults, refused {} of {} sound changes, score {}", missed, faults, alarms, sound, shown)
}

/// firmware-planted.json: `json.dumps(..., indent=1, ensure_ascii=False)` and a newline. Each case's `why` is its
/// reason, or empty.
pub fn record(cases: &[(Case, Option<String>)], faults: usize, missed: usize, sound: usize, alarms: usize) -> String {
    let mut list = Vec::new();
    for (one, why) in cases {
        list.push(Value::Object(vec![
            (String::from("name"), pyjson::text(&one.name)),
            (String::from("faulty"), Value::Bool(one.faulty)),
            (String::from("refused"), Value::Bool(why.is_some())),
            (String::from("why"), pyjson::text(why.as_deref().unwrap_or(""))),
        ]));
    }
    let shown = match score(faults, missed, sound, alarms) {
        Some(value) => Value::Float(pyjson::round_float(value, 3)),
        None => pyjson::int(0),
    };
    let whole = Value::Object(vec![
        (String::from("faulty"), pyjson::int(faults as i128)),
        (String::from("missed"), pyjson::int(missed as i128)),
        (String::from("sound"), pyjson::int(sound as i128)),
        (String::from("false_alarms"), pyjson::int(alarms as i128)),
        (String::from("score"), shown),
        (String::from("cases"), Value::List(list)),
    ]);
    let mut text = unescaped(&pyjson::dumps_indent(&whole, 1));
    text.push('\n');
    text
}

fn hex(digits: &[char]) -> Option<u32> {
    let mut value = 0u32;
    for c in digits {
        value = value * 16 + c.to_digit(16)?;
    }
    Some(value)
}

/// JSON written with `ensure_ascii=True` as `ensure_ascii=False` writes it: each `\uXXXX` of a character from U+007F on
/// (a pair of them for a character beyond U+FFFF) as the character itself. The escapes of control characters stay.
pub fn unescaped(json: &str) -> String {
    let all: Vec<char> = json.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    while k < all.len() {
        if all[k] == '\\' && k + 1 < all.len() {
            if all[k + 1] == 'u' && k + 6 <= all.len() {
                if let Some(high) = hex(&all[k + 2..k + 6]) {
                    if (0xD800..0xDC00).contains(&high) && k + 12 <= all.len() && all[k + 6] == '\\' && all[k + 7] == 'u' {
                        if let Some(low) = hex(&all[k + 8..k + 12]) {
                            if let Some(c) = char::from_u32(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)) {
                                out.push(c);
                                k += 12;
                                continue;
                            }
                        }
                    }
                    if high >= 0x7F {
                        if let Some(c) = char::from_u32(high) {
                            out.push(c);
                            k += 6;
                            continue;
                        }
                    }
                }
            }
            // Any other escape stands as it is, both its characters.
            out.push(all[k]);
            out.push(all[k + 1]);
            k += 2;
            continue;
        }
        out.push(all[k]);
        k += 1;
    }
    out
}
