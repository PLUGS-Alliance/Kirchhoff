//! The run log of a long run, as `runs/log.py` keeps it: one line when a part starts and one when it ends, each with
//! the clock, the commit and the tokens used by then, each chained to the line before it by a hash.
//!
//! This is the core, and it is pure: it reads no file, no clock and no transcript, and starts no program. The binary
//! `//runlog` is the adapter that does, and hands the core what it read. See README.md.

pub mod chain;
pub mod table;
pub mod tokens;

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests;

use pyjson::text::universal;
use pyjson::{loads, splitlines, Value};

/// Why a command can't go on: what Python would have raised, and its message.
pub struct Fault(pub String);

pub fn fault<T>(kind: &str, message: String) -> Result<T, Fault> {
    Err(Fault(format!("{}: {}", kind, message)))
}

/// A line's link: the first 16 hex digits of its SHA-256 (FIPS 180-4), as `hashlib.sha256(line.encode())` gives it.
pub fn link(line: &str) -> String {
    let whole = sha256::hex(line.as_bytes());
    String::from(&whole[..16])
}

/// `log.read_text().splitlines()`: newlines read as Python's text mode reads them, then split as `splitlines` splits.
pub fn lines(text: &str) -> Vec<String> {
    splitlines(&universal(text))
}

/// One line of the log, read as JSON. Python's `json.loads` refuses what this refuses, with the same message.
pub fn row_of(line: &str) -> Result<Value, Fault> {
    match loads(line) {
        Ok(value) => Ok(value),
        Err(why) => fault("json.decoder.JSONDecodeError", why.text()),
    }
}

/// What `check` finds wrong with a log, given its lines and, if the last commit holds the log and it is not empty,
/// the lines there. A line that does not follow the line before it is named; a committed line that changed is said.
pub fn check(lines: &[String], committed: Option<&[String]>) -> Result<Vec<String>, Fault> {
    let mut afters: Vec<String> = Vec::new();
    let mut links: Vec<String> = Vec::new();
    for line in lines {
        let row = row_of(line)?;
        let after = match &row {
            Value::Object(_) => match row.get("after") {
                Some(Value::Text(text)) => text.clone(),
                // Python compares any other value with a text, and finds them different. No link is empty.
                Some(_) => String::new(),
                None => return fault("KeyError", String::from("'after'")),
            },
            other => {
                return fault("TypeError", format!("'{}' object is not subscriptable", other.type_name()));
            }
        };
        afters.push(after);
        links.push(link(line));
    }
    // Each line is named if it does not follow (`follows` is proved both ways), and the whole chain is judged by
    // `holds` (proved: true only if every line follows).
    let first = link("");
    let mut faults = Vec::new();
    let mut i = 0;
    while i < afters.len() {
        if !chain::follows(&afters, &links, &first, i) {
            faults.push(format!("line {} does not follow the line before it", i + 1));
        }
        i += 1;
    }
    if !chain::holds(&afters, &links, &first) && faults.is_empty() {
        faults.push(String::from("the chain does not hold"));
    }
    if let Some(committed) = committed {
        if !chain::kept(lines, committed) {
            faults.push(String::from("a line that was committed has changed"));
        }
    }
    Ok(faults)
}

/// What `check` prints, and its exit status.
pub fn check_report(lines: &[String], faults: &[String]) -> (String, i32) {
    if faults.is_empty() {
        (format!("{} lines, none changed", lines.len()), 0)
    } else {
        (faults.join("\n"), 1)
    }
}

/// What was asked of `start`, `finish` or `note`, and what the adapter found.
pub struct Asked {
    pub at: Option<String>,
    pub now: String,
    pub event: String,
    pub part: String,
    pub commit: Option<String>,
    pub branch: Option<String>,
    /// The tokens of every transcript together, and of each by its name; `None` if there is no transcript.
    pub tokens: Option<(tokens::Sums, Vec<(String, tokens::Sums)>)>,
    pub agents: Vec<String>,
    pub verdict: Option<String>,
    pub note: Option<String>,
    /// Each `--outside` file: its name, and what `claude -p --output-format json` printed in it.
    pub outside: Vec<(String, Value)>,
    /// The log's last line, or the empty text.
    pub before: String,
}

fn optional_text(value: &Option<String>) -> Value {
    match value {
        Some(text) => pyjson::text(text),
        None => Value::Null,
    }
}

/// One `--outside` file as a row records it: its name, the models, the dollars, the output tokens and the minutes.
fn outside_row(name: &str, said: &Value) -> Result<Value, Fault> {
    if said.fields().is_none() {
        return fault("AttributeError", format!("'{}' object has no attribute 'get'", said.type_name()));
    }
    let mut models: Vec<String> = Vec::new();
    match said.get("modelUsage") {
        None => {}
        Some(Value::Object(fields)) => {
            for (model, _) in fields {
                models.push(model.clone());
            }
        }
        Some(Value::List(items)) => {
            for item in items {
                match item {
                    Value::Text(text) => models.push(text.clone()),
                    _ => return fault("TypeError", String::from("sequence item 0: expected str instance")),
                }
            }
        }
        Some(Value::Text(text)) => {
            for c in text.chars() {
                models.push(format!("{}", c));
            }
        }
        Some(other) => return fault("TypeError", format!("can only join an iterable, not {}", other.type_name())),
    }
    let usd = match said.get("total_cost_usd") {
        None => Value::Int(String::from("0")),
        Some(Value::Float(x)) => Value::Float(pyjson::round_float(*x, 2)),
        Some(Value::Int(text)) => Value::Int(text.clone()),
        Some(Value::Bool(b)) => Value::Int(String::from(if *b { "1" } else { "0" })),
        Some(other) => return fault("TypeError", format!("type {} doesn't define __round__ method", other.type_name())),
    };
    let output = match said.get("usage") {
        Some(usage) if usage.truthy() => match usage {
            Value::Object(_) => match usage.get("output_tokens") {
                Some(value) => value.clone(),
                None => Value::Null,
            },
            other => return fault("AttributeError", format!("'{}' object has no attribute 'get'", other.type_name())),
        },
        _ => Value::Null,
    };
    let duration = match said.get("duration_ms") {
        None => pyjson::Num::Int(0),
        Some(value) => match pyjson::number(value) {
            Some(n) => n,
            None => return fault("TypeError", format!("unsupported operand type(s) for /: '{}' and 'int'", value.type_name())),
        },
    };
    let minutes = pyjson::round_float(duration.div(pyjson::Num::Int(60000)).float(), 1);
    Ok(pyjson::object(vec![
        ("file", pyjson::text(name)),
        ("model", pyjson::text(&models.join(", "))),
        ("usd", usd),
        ("output", output),
        ("minutes", Value::Float(minutes)),
    ]))
}

/// The new line of the log, as `json.dumps` writes it (without its newline), and what is printed after it is added.
pub fn new_row(asked: &Asked, prices: &tokens::Prices) -> Result<(String, String), Fault> {
    let at = match &asked.at {
        Some(at) if !at.is_empty() => at.clone(),
        _ => asked.now.clone(),
    };
    let late = match &asked.at {
        Some(at) => !at.is_empty(),
        None => false,
    };
    let mut row = vec![
        ("at", pyjson::text(&at)),
        ("event", pyjson::text(&asked.event)),
        ("part", pyjson::text(&asked.part)),
        ("commit", optional_text(&asked.commit)),
        ("branch", optional_text(&asked.branch)),
    ];
    if late {
        row.push(("written", pyjson::text(&asked.now)));
    }
    let mut usd = Value::Null;
    if let Some((all, each)) = &asked.tokens {
        if !late {
            usd = tokens::dollars_value(all, prices)?;
            let mut who = Vec::new();
            for (name, sums) in each {
                pyjson::put(&mut who, name, tokens::sums_value(sums));
            }
            row.push(("tokens", tokens::sums_value(all)));
            row.push(("usd", usd.clone()));
            row.push(("who", Value::Object(who)));
        }
    }
    if !asked.agents.is_empty() {
        let mut agents = Vec::new();
        for agent in &asked.agents {
            agents.push(pyjson::text(agent));
        }
        row.push(("agents", Value::List(agents)));
    }
    if let Some(verdict) = &asked.verdict {
        if !verdict.is_empty() {
            row.push(("verdict", pyjson::text(verdict)));
        }
    }
    if let Some(note) = &asked.note {
        if !note.is_empty() {
            row.push(("note", pyjson::text(note)));
        }
    }
    if !asked.outside.is_empty() {
        let mut outside = Vec::new();
        for (name, said) in &asked.outside {
            outside.push(outside_row(name, said)?);
        }
        row.push(("outside", Value::List(outside)));
    }
    let after = link(&asked.before);
    row.push(("after", pyjson::text(&after)));
    let row = pyjson::object(row);
    let shown = pyjson::object(vec![
        ("at", pyjson::text(&at)),
        ("event", pyjson::text(&asked.event)),
        ("part", pyjson::text(&asked.part)),
        ("usd", usd),
        (
            "verdict",
            match row.get("verdict") {
                Some(value) => value.clone(),
                None => Value::Null,
            },
        ),
    ]);
    Ok((pyjson::dumps(&row), pyjson::dumps(&shown)))
}
