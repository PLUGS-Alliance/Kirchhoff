//! An answer of ngspice in its binary form, and the changes of tests/spoiled.json's `circuit` to one of its columns.
//!
//! The file starts with lines of text: `No. Points: N`, then `Variables:` and a line for each column (its number, its
//! name, its kind), then `Binary:`. After that come N rows of little-endian doubles, a double for each column. This reads
//! the text as tests/stations.py's `raw` does, and changes a column as its numpy expressions do.

/// The columns' names, how many rows there are, and where the first row starts.
pub struct Header {
    pub names: Vec<String>,
    pub rows: usize,
    pub at: usize,
}

/// `int(text)`: Python's `int` of a text, with spaces around it.
fn whole(text: &str) -> Result<usize, String> {
    match pyjson::strip(text).parse::<usize>() {
        Ok(n) => Ok(n),
        Err(_) => Err(format!("ValueError: invalid literal for int() with base 10: {}", pyjson::repr_text(text))),
    }
}

/// The header of an answer, read from the first bytes of its file. `None` if the bytes end before `Binary:`.
pub fn header(bytes: &[u8]) -> Result<Option<Header>, String> {
    let mut names = Vec::new();
    let mut rows = 0;
    let mut listing = false;
    let mut at = 0;
    let mut start = 0;
    let mut k = 0;
    while k < bytes.len() {
        if bytes[k] == b'\n' {
            let line = &bytes[start..k + 1];
            at += line.len();
            start = k + 1;
            let text = String::from_utf8_lossy(line).to_string();
            if text.starts_with("Binary:") {
                return Ok(Some(Header { names, rows, at }));
            }
            if let Some(rest) = text.strip_prefix("No. Points:") {
                rows = whole(rest)?;
            } else if text.starts_with("Variables:") {
                listing = true;
            } else if listing {
                let words: Vec<&str> = text.split_whitespace().collect();
                if !words.is_empty() {
                    match words.get(1) {
                        Some(name) => names.push(String::from(*name)),
                        None => return Err(String::from("IndexError: list index out of range")),
                    }
                }
            }
        }
        k += 1;
    }
    Ok(None)
}

/// The number of a column, by its name: the last of that name, as Python's `{name: k for k, name in ...}` keeps it.
pub fn column(header: &Header, name: &str) -> Result<usize, String> {
    let mut found = None;
    let mut k = 0;
    while k < header.names.len() {
        if header.names[k].as_str() == name {
            found = Some(k);
        }
        k += 1;
    }
    match found {
        Some(k) => Ok(k),
        None => Err(format!("KeyError: '{}'", name)),
    }
}

/// The currents: the columns whose names start with `starts` or hold `holds`, each name once, in the order the names
/// first stand, with the number `column` gives it.
pub fn currents(header: &Header, starts: &str, holds: &str) -> Result<Vec<usize>, String> {
    let mut out: Vec<usize> = Vec::new();
    let mut k = 0;
    while k < header.names.len() {
        let name = header.names[k].as_str();
        let seen = out.iter().any(|&j| header.names[j].as_str() == name);
        if !seen && (name.starts_with(starts) || name.contains(holds)) {
            out.push(column(header, name)?);
        }
        k += 1;
    }
    Ok(out)
}

/// numpy's `abs(values).max()`: a NaN anywhere makes it NaN.
pub fn largest_swing(values: &[f64]) -> f64 {
    let mut most = f64::NEG_INFINITY;
    for &x in values {
        if x.is_nan() {
            return f64::NAN;
        }
        if x.abs() > most {
            most = x.abs();
        }
    }
    most
}

/// `max(names, key=...)`: the first of those with the greatest key, as Python compares (a NaN is never greater).
pub fn first_greatest(keys: &[f64]) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut k = 0;
    while k < keys.len() {
        best = match best {
            None => Some(k),
            Some(at) => {
                if keys[k] > keys[at] {
                    Some(k)
                } else {
                    Some(at)
                }
            }
        };
        k += 1;
    }
    best
}

/// One change of a column, as tests/spoiled.json names it.
pub enum Change {
    /// `t * by`.
    Scale(f64),
    /// `t + by`.
    Add(f64),
    /// `numpy.roll(t, rows)`.
    Roll(i64),
    /// 0 in each row whose number leaves less than 1 when divided by this.
    ZeroEvery(u64),
    /// A NaN in the row `len // 2`.
    NanAtMiddle,
    /// 0 in each row whose time is past the switch's opening and this.
    ZeroAfterOpen(f64),
    /// `t * (1 + by * z)`, with a normal draw z for each row.
    NoiseTimes(f64),
    /// `t + by * z`.
    NoisePlus(f64),
}

/// Whether the change takes a normal draw for each row.
pub fn noisy(change: &Change) -> bool {
    match change {
        Change::NoiseTimes(_) | Change::NoisePlus(_) => true,
        _ => false,
    }
}

/// The column changed. `time` is the time column, `opened` when the switch opened, `normals` a draw for each row (for
/// the noise only).
pub fn changed(column: &[f64], time: &[f64], opened: f64, normals: &[f64], change: &Change) -> Vec<f64> {
    let n = column.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let x = column[i];
        let y = match change {
            Change::Scale(by) => x * *by,
            Change::Add(by) => x + *by,
            Change::Roll(rows) => {
                let shift = (*rows).rem_euclid(n as i64) as usize;
                column[(i + n - shift) % n]
            }
            Change::ZeroEvery(every) => {
                if (i as u64) % *every < 1 {
                    0.0
                } else {
                    x
                }
            }
            Change::NanAtMiddle => {
                if i == n / 2 {
                    f64::NAN
                } else {
                    x
                }
            }
            Change::ZeroAfterOpen(after) => {
                if time[i] > opened + *after {
                    0.0
                } else {
                    x
                }
            }
            Change::NoiseTimes(by) => x * (1.0 + *by * normals[i]),
            Change::NoisePlus(by) => x + *by * normals[i],
        };
        out.push(y);
        i += 1;
    }
    out
}

fn number(value: &pyjson::Value) -> Result<f64, String> {
    match pyjson::number(value) {
        Some(n) => Ok(n.float()),
        None => Err(String::from("tests/spoiled.json: a change's figure is no number")),
    }
}

/// A change as tests/spoiled.json writes it.
pub fn read_change(how: &pyjson::Value) -> Result<Change, String> {
    if let Some(by) = how.get("scale") {
        return Ok(Change::Scale(number(by)?));
    }
    if let Some(by) = how.get("add") {
        return Ok(Change::Add(number(by)?));
    }
    if let Some(rows) = how.get("roll") {
        return match pyjson::number(rows) {
            Some(pyjson::Num::Int(r)) => Ok(Change::Roll(r as i64)),
            _ => Err(String::from("tests/spoiled.json: `roll` is not a whole number")),
        };
    }
    if let Some(every) = how.get("zero_every") {
        return match pyjson::number(every) {
            Some(pyjson::Num::Int(r)) if r > 0 => Ok(Change::ZeroEvery(r as u64)),
            _ => Err(String::from("tests/spoiled.json: `zero_every` is not a whole number above 0")),
        };
    }
    if how.get("nan_at_middle").is_some() {
        return Ok(Change::NanAtMiddle);
    }
    if let Some(after) = how.get("zero_after_open") {
        return Ok(Change::ZeroAfterOpen(number(after)?));
    }
    if let Some(by) = how.get("noise_times") {
        return Ok(Change::NoiseTimes(number(by)?));
    }
    if let Some(by) = how.get("noise_plus") {
        return Ok(Change::NoisePlus(number(by)?));
    }
    Err(format!("tests/spoiled.json: a change of the circuit that this program does not know: {}", pyjson::dumps(how)))
}

/// The time the switch opened: the word of the deck's line that starts with `line`, as `float` reads it.
pub fn opened(deck: &str, line: &str, word: usize) -> Result<f64, String> {
    for one in pyjson::splitlines(deck) {
        if one.starts_with(line) {
            let words: Vec<&str> = one.split_whitespace().collect();
            let Some(found) = words.get(word) else {
                return Err(String::from("IndexError: list index out of range"));
            };
            return match found.parse::<f64>() {
                Ok(x) => Ok(x),
                Err(_) => Err(format!("ValueError: could not convert string to float: '{}'", found)),
            };
        }
    }
    Err(String::from("StopIteration"))
}
