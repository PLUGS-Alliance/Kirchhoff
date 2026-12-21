//! The loop review's two gates and its measures, as `review/check.py` has them.
//!
//! Gate 1, the stamp: every score that the Bench keeps names the Specification revision it was graded against and the
//! four other things it rests on. Gate 2, a fate for each finding in `review/findings.json`. The measures are
//! diagnostics. This is the core, and it is pure: it is given the scores, the findings and the day, and it returns
//! what `check.py` prints. The binary `//loopcheck` reads the files and the clock.

pub mod stamp;

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;

use clock::iso::{read_date, write_date};
use pyjson::{str_of, Num, Value};

/// The fields every stamp must have (`stages/common.py`'s `STAMP_KEYS`).
pub const STAMP_KEYS: [&str; 6] = ["specification", "tests", "bench", "pool", "weights", "id"];

/// The fates a finding can have.
pub const FATES: [&str; 3] = ["changed", "parked", "dropped"];

/// Why the review can't go on: what Python would have raised, and its message.
pub struct Fault(pub String);

fn fault<T>(kind: &str, message: String) -> Result<T, Fault> {
    Err(Fault(format!("{}: {}", kind, message)))
}

/// `value.get(name)` of a value that must be a `dict`; JSON's `null` is `None`.
fn get<'a>(value: &'a Value, name: &str) -> Result<Option<&'a Value>, Fault> {
    match value {
        Value::Object(_) => Ok(match value.get(name) {
            Some(Value::Null) => None,
            other => other,
        }),
        other => fault("AttributeError", format!("'{}' object has no attribute 'get'", other.type_name())),
    }
}

/// `value[name]` of a value that must be a `dict` that has it.
fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, Fault> {
    match value {
        Value::Object(_) => match value.get(name) {
            Some(found) => Ok(found),
            None => fault("KeyError", format!("'{}'", name)),
        },
        other => fault("TypeError", format!("{} indices must be integers", other.type_name())),
    }
}

/// `value or {}`.
fn or_empty(value: Option<&Value>) -> Value {
    match value {
        Some(value) if value.truthy() => value.clone(),
        _ => Value::Object(Vec::new()),
    }
}

/// `datetime.date.fromisoformat(value)`, as days since 1970-01-01.
fn date_of(value: Option<&Value>) -> Result<i64, Fault> {
    match value {
        Some(Value::Text(text)) => match read_date(text) {
            Ok(days) => Ok(days),
            Err(why) => fault("ValueError", why),
        },
        _ => fault("TypeError", String::from("fromisoformat: argument must be str")),
    }
}

/// `stamped(row)`: the stamp's fields and whether each is true to Python, handed to the proved gate.
pub fn stamped(row: &Value) -> Result<bool, Fault> {
    let stamp = or_empty(get(row, "stamp")?);
    let Some(fields) = stamp.fields() else {
        return fault("AttributeError", format!("'{}' object has no attribute 'get'", stamp.type_name()));
    };
    let mut names: Vec<String> = Vec::new();
    let mut truthy: Vec<bool> = Vec::new();
    for (name, value) in fields {
        names.push(name.clone());
        truthy.push(value.truthy());
    }
    let mut keys: Vec<String> = Vec::new();
    for key in STAMP_KEYS {
        keys.push(String::from(key));
    }
    Ok(stamp::full(&names, &truthy, &keys))
}

/// `well_formed(fate)`: what is wrong with a fate or a proposal, or the empty text.
pub fn well_formed(fate: Option<&Value>) -> Result<String, Fault> {
    let Some(fate) = fate else {
        return Ok(String::from("no fate"));
    };
    if !fate.truthy() {
        return Ok(String::from("no fate"));
    }
    let kind = match get(fate, "fate")? {
        Some(Value::Text(text)) if FATES.contains(&text.as_str()) => text.clone(),
        _ => return Ok(String::from("no fate")),
    };
    match get(fate, "reason")? {
        Some(reason) if reason.truthy() => {}
        _ => return Ok(String::from("no reason")),
    }
    if kind == "changed" {
        match get(fate, "version")? {
            Some(version) if version.truthy() => {}
            _ => return Ok(String::from("changed, with no version")),
        }
    }
    if kind == "parked" {
        let look_again = match fate.get("look_again") {
            None => Value::Text(String::new()),
            Some(value) => value.clone(),
        };
        match &look_again {
            Value::Text(text) => {
                if read_date(text).is_err() {
                    return Ok(String::from("parked, with no date to look again"));
                }
            }
            _ => return fault("TypeError", String::from("fromisoformat: argument must be str")),
        }
    }
    Ok(String::new())
}

/// The revisions graded against: `sorted({...} - {None})` of texts, or of numbers.
fn revisions(values: &[Value]) -> Result<Vec<String>, Fault> {
    let mut texts: Vec<String> = Vec::new();
    let mut numbers: Vec<(f64, Value)> = Vec::new();
    for value in values {
        match value {
            Value::Null => {}
            Value::Text(text) => {
                if !texts.contains(text) {
                    texts.push(text.clone());
                }
            }
            Value::List(_) | Value::Object(_) => {
                return fault("TypeError", format!("unhashable type: '{}'", value.type_name()));
            }
            other => {
                let Some(n) = pyjson::number(other) else {
                    return fault("TypeError", String::from("a revision that can't be compared"));
                };
                let mut seen = false;
                for (x, _) in &numbers {
                    if *x == n.float() {
                        seen = true;
                    }
                }
                if !seen {
                    numbers.push((n.float(), other.clone()));
                }
            }
        }
    }
    if !texts.is_empty() && !numbers.is_empty() {
        return fault("TypeError", String::from("'<' not supported between instances of 'int' and 'str'"));
    }
    texts.sort();
    numbers.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = texts;
    for (_, value) in numbers {
        out.push(str_of(&value));
    }
    Ok(out)
}

/// `statistics.median` of whole numbers: the middle one, or the mean of the middle two as a `float`.
pub fn median(values: &[i64]) -> Num {
    let mut sorted: Vec<i64> = values.to_vec();
    sorted.sort();
    let n = sorted.len();
    if n % 2 == 1 {
        Num::Int(sorted[n / 2] as i128)
    } else {
        Num::Int(sorted[n / 2 - 1] as i128).add(Num::Int(sorted[n / 2] as i128)).div(Num::Int(2))
    }
}

/// A list of the findings, which must be `dict`s.
fn findings_of(record: &Value) -> Result<Vec<Value>, Fault> {
    let findings = field(record, "findings")?;
    match findings {
        Value::List(items) => Ok(items.clone()),
        other => fault("TypeError", format!("the findings are a {}, not a list", other.type_name())),
    }
}

/// `x >= y` of two values that must be texts.
fn at_least(x: &Value, y: &str) -> Result<bool, Fault> {
    match x {
        Value::Text(text) => Ok(text.as_str() >= y),
        other => fault("TypeError", format!("'>=' not supported between instances of '{}' and 'str'", other.type_name())),
    }
}

/// Gate 1's lines, given every kept score by its name, and its fault if it fails.
pub fn gate_one(kept: &[(String, Value)], out: &mut String) -> Result<Option<String>, Fault> {
    let mut bare: Vec<&str> = Vec::new();
    for (name, row) in kept {
        if !stamped(row)? {
            bare.push(name);
        }
    }
    out.push_str(&format!(
        "Gate 1, the stamp: {} of {} scores name the Specification revision and the rest\n",
        kept.len() - bare.len(),
        kept.len()
    ));
    let mut i = 0;
    while i < bare.len() && i < 10 {
        out.push_str(&format!("    no full stamp: {}\n", bare[i]));
        i += 1;
    }
    let failed = if bare.is_empty() { None } else { Some(format!("{} scores without a full stamp", bare.len())) };
    let mut named: Vec<Value> = Vec::new();
    for (_, row) in kept {
        let own = get(row, "specification")?;
        let value = match own {
            Some(value) if value.truthy() => value.clone(),
            _ => {
                let stamp = or_empty(get(row, "stamp")?);
                match get(&stamp, "specification")? {
                    Some(value) => value.clone(),
                    None => Value::Null,
                }
            }
        };
        named.push(value);
    }
    for line in revisions(&named)? {
        out.push_str(&format!("    graded against: {}\n", line));
    }
    Ok(failed)
}

/// Gate 2 and the measures, given the findings record and the day (days since 1970-01-01).
pub fn gate_two(record: &Value, today: i64, faults: &mut Vec<String>, out: &mut String) -> Result<(), Fault> {
    let findings = findings_of(record)?;
    let reviews = match get(record, "reviews")? {
        None => {
            if record.get("reviews").is_some() {
                return fault("TypeError", String::from("'NoneType' object is not iterable"));
            }
            Vec::new()
        }
        Some(Value::List(items)) => items.clone(),
        Some(other) => return fault("TypeError", format!("the reviews are a {}, not a list", other.type_name())),
    };
    let mut held: Vec<i64> = Vec::new();
    for review in &reviews {
        let day = date_of(Some(field(review, "date")?))?;
        if day <= today {
            held.push(day);
        }
    }
    let mut last: Option<i64> = None;
    for day in &held {
        last = match last {
            Some(before) if before >= *day => Some(before),
            _ => Some(*day),
        };
    }
    let mut decided: Vec<&Value> = Vec::new();
    let mut waiting: Vec<&Value> = Vec::new();
    for finding in &findings {
        match get(finding, "fate")? {
            Some(fate) if fate.truthy() => decided.push(finding),
            _ => waiting.push(finding),
        }
    }
    let mut bad: Vec<(String, String)> = Vec::new();
    for finding in &findings {
        let id = str_of(field(finding, "id")?);
        let fate = match get(finding, "fate")? {
            Some(fate) if fate.truthy() => Some(fate),
            _ => get(finding, "proposed")?,
        };
        let why = well_formed(fate)?;
        if !why.is_empty() {
            bad.push((id, why));
        }
    }
    let mut late: Vec<Value> = Vec::new();
    if let Some(last) = last {
        for finding in &waiting {
            if date_of(Some(field(finding, "found")?))? < last {
                late.push(field(finding, "id")?.clone());
            }
        }
    }
    out.push_str(&format!(
        "\nGate 2, a fate for each finding: {} decided, {} waiting for a review, {} in all\n",
        decided.len(),
        waiting.len(),
        findings.len()
    ));
    for (id, why) in &bad {
        out.push_str(&format!("    {}: {}\n", id, why));
    }
    if !bad.is_empty() {
        faults.push(format!("{} findings without a well-formed fate or proposal", bad.len()));
    }
    if !late.is_empty() {
        let mut ids: Vec<String> = Vec::new();
        let mut i = 0;
        while i < late.len() && i < 8 {
            match &late[i] {
                Value::Text(text) => ids.push(text.clone()),
                other => {
                    return fault("TypeError", format!("sequence item {}: expected str instance, {} found", i, other.type_name()));
                }
            }
            i += 1;
        }
        faults.push(format!("{} findings older than the last review with no fate: {}", late.len(), ids.join(", ")));
    }
    let mut next: Option<String> = None;
    for review in &reviews {
        let date = field(review, "date")?;
        if date_of(Some(date))? > today {
            if let Value::Text(text) = date {
                next = match next {
                    Some(before) if before.as_str() <= text.as_str() => Some(before),
                    _ => Some(text.clone()),
                };
            }
        }
    }
    let next_text = match next {
        Some(text) if !text.is_empty() => text,
        _ => String::from("none set"),
    };
    out.push_str(&format!("    reviews held: {}; next: {}\n", held.len(), next_text));

    let mut ages: Vec<i64> = Vec::new();
    for finding in &waiting {
        ages.push(today - date_of(Some(field(finding, "found")?))?);
    }
    let mut proposed = [0usize, 0usize, 0usize];
    let mut k = 0;
    while k < 3 {
        for finding in &waiting {
            let proposal = or_empty(get(finding, "proposed")?);
            if let Some(Value::Text(fate)) = get(&proposal, "fate")? {
                if fate.as_str() == FATES[k] {
                    proposed[k] += 1;
                }
            }
        }
        k += 1;
    }
    out.push_str("\nMeasures, diagnostics only\n");
    let middle = if ages.is_empty() { Num::Int(0) } else { median(&ages) };
    out.push_str(&format!("    median age of the findings that wait: {} days\n", middle.text()));
    out.push_str(&format!(
        "    proposed fates of the waiting: {} changed, {} parked, {} dropped\n",
        proposed[0], proposed[1], proposed[2]
    ));
    let since = match last {
        Some(day) => write_date(day),
        None => String::new(),
    };
    let mut closed = 0;
    for finding in &decided {
        let fate = field(finding, "fate")?;
        let on = match get(fate, "on")? {
            Some(on) => on.clone(),
            None => match fate.get("on") {
                Some(Value::Null) => Value::Null,
                _ => Value::Text(String::new()),
            },
        };
        if at_least(&on, &since)? {
            closed += 1;
        }
    }
    let mut opened = 0;
    for finding in &findings {
        if at_least(field(finding, "found")?, &since)? {
            opened += 1;
        }
    }
    out.push_str(&format!("    closed in this pass against opened: {} against {}\n", closed, opened));
    let mut regressions = 0;
    for finding in &findings {
        if let Some(value) = get(finding, "regression")? {
            if value.truthy() {
                regressions += 1;
            }
        }
    }
    out.push_str(&format!("    regressions, a right verdict turned wrong: {}\n", regressions));
    Ok(())
}

/// What `check.py` prints and its exit status; or what it printed before it stopped, and why it stopped.
pub fn report(kept: &[(String, Value)], record: Result<Value, Fault>, today: i64) -> (String, Result<i32, Fault>) {
    let mut out = String::new();
    let mut faults: Vec<String> = Vec::new();
    match gate_one(kept, &mut out) {
        Ok(Some(failed)) => faults.push(failed),
        Ok(None) => {}
        Err(why) => return (out, Err(why)),
    }
    let record = match record {
        Ok(record) => record,
        Err(why) => return (out, Err(why)),
    };
    if let Err(why) = gate_two(&record, today, &mut faults, &mut out) {
        return (out, Err(why));
    }
    if !faults.is_empty() {
        out.push_str(&format!("\nFAIL: {}\n", faults.join("; ")));
        return (out, Ok(1));
    }
    out.push_str("\nBoth gates hold.\n");
    (out, Ok(0))
}
