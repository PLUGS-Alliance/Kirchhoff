//! One turn with a model, and the rounds, as `bench/ask.py` has them: the catalogue as the designer sees it, the
//! brief, the command line of `claude -p`, the JSON object in an answer, what the judge's verdicts tell the model for
//! the next round, and the row each round adds to `rounds.json`.
//!
//! This is the core, and it is pure. The binary `//ask` reads and writes the files, starts the model's program and
//! the scorer, and prints.

#[cfg(test)]
mod golden;
#[cfg(test)]
mod tests;

use pyjson::{general, number, percent, str_of, Value};

/// Why the work can't go on: what Python would have raised, and its message.
pub struct Fault(pub String);

fn fault<T>(kind: &str, message: String) -> Result<T, Fault> {
    Err(Fault(format!("{}: {}", kind, message)))
}

/// What the designer is not shown of a catalogue entry: the collector's remarks, and what the table gives otherwise.
pub const HIDDEN: [&str; 11] = ["source", "note", "kind", "part", "maker", "price", "mass", "size", "land", "life", "gap"];

/// The system prompt of every turn.
pub const SYSTEM: &str = "You design power electronics. Answer with one JSON object and nothing else.";

/// The fields of a score that each round's row repeats.
pub const REPEATED: [&str; 10] =
    ["built", "score", "ranked", "completeness", "index", "progress", "failed_stations", "not_run", "missing_musts", "figures"];

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, Fault> {
    match value {
        Value::Object(_) => match value.get(name) {
            Some(found) => Ok(found),
            None => fault("KeyError", format!("'{}'", name)),
        },
        other => fault("TypeError", format!("{} indices must be integers", other.type_name())),
    }
}

fn get<'a>(value: &'a Value, name: &str) -> Result<Option<&'a Value>, Fault> {
    match value {
        Value::Object(_) => Ok(value.get(name)),
        other => fault("AttributeError", format!("'{}' object has no attribute 'get'", other.type_name())),
    }
}

/// What `for item in value` gives: a list's items, a text's characters, a dict's names.
fn iterate(value: &Value) -> Result<Vec<Value>, Fault> {
    match value {
        Value::List(items) => Ok(items.clone()),
        Value::Text(text) => {
            let mut items = Vec::new();
            for c in text.chars() {
                items.push(pyjson::text(&format!("{}", c)));
            }
            Ok(items)
        }
        Value::Object(fields) => {
            let mut items = Vec::new();
            for (name, _) in fields {
                items.push(pyjson::text(name));
            }
            Ok(items)
        }
        other => fault("TypeError", format!("'{}' object is not iterable", other.type_name())),
    }
}

/// `value[0]`, of a list or a text.
fn first(value: &Value) -> Result<Value, Fault> {
    match value {
        Value::List(items) if !items.is_empty() => Ok(items[0].clone()),
        Value::Text(text) if !text.is_empty() => {
            let mut chars = text.chars();
            Ok(pyjson::text(&format!("{}", chars.next().unwrap_or(' '))))
        }
        Value::List(_) | Value::Text(_) => fault("IndexError", String::from("index out of range")),
        other => fault("TypeError", format!("'{}' object is not subscriptable", other.type_name())),
    }
}

/// `len(value)`.
fn length(value: &Value) -> Result<usize, Fault> {
    match value {
        Value::List(items) => Ok(items.len()),
        Value::Object(fields) => Ok(fields.len()),
        Value::Text(text) => Ok(text.chars().count()),
        other => fault("TypeError", format!("object of type '{}' has no len()", other.type_name())),
    }
}

/// `format(value, spec)` of a number with `g`, `.0%` or `.3f`, or Python's refusal.
fn formatted(value: &Value, code: char) -> Result<String, Fault> {
    match number(value) {
        Some(n) => Ok(match code {
            'g' => general(n.float(), 6),
            '%' => percent(n.float(), 0),
            _ => pyjson::fixed(n.float(), 3),
        }),
        None => match value {
            Value::Null => fault("TypeError", String::from("unsupported format string passed to NoneType.__format__")),
            other => fault("ValueError", format!("Unknown format code '{}' for object of type '{}'", code, other.type_name())),
        },
    }
}

/// `table()`: the catalogue as the designer sees it, kind by kind in the order offered.
pub fn table(offered: &[String], parts: &Value) -> Result<String, Fault> {
    let Some(entries) = parts.fields() else {
        return fault("AttributeError", format!("'{}' object has no attribute 'items'", parts.type_name()));
    };
    let mut rows: Vec<String> = Vec::new();
    for kind in offered {
        rows.push(format!("\n### {}\n", kind));
        for (key, entry) in entries {
            let entry_kind = field(entry, "kind")?;
            if entry_kind.as_text() != Some(kind.as_str()) {
                continue;
            }
            let Some(figures_of) = entry.fields() else {
                return fault("AttributeError", String::from("an entry has no items"));
            };
            let mut figures: Vec<String> = Vec::new();
            for (name, value) in figures_of {
                if HIDDEN.contains(&name.as_str()) || (kind.as_str() == "core" && (name == "ceiling" || name == "resistance")) {
                    continue;
                }
                match value {
                    Value::Object(whiches) => {
                        for (which, v) in whiches {
                            figures.push(format!("{} {} {}", name, which, str_of(&first(v)?)));
                        }
                    }
                    other => figures.push(format!("{} {}", name.replace('_', " "), str_of(&first(other)?))),
                }
            }
            let mut sizes: Vec<String> = Vec::new();
            for v in iterate(field(entry, "size")?)? {
                match first(&v)? {
                    Value::Text(text) => sizes.push(text.replace(" mm", "")),
                    other => return fault("AttributeError", format!("'{}' object has no attribute 'replace'", other.type_name())),
                }
            }
            let price = match first(field(entry, "price")?)? {
                Value::Text(text) => match text.split_whitespace().next() {
                    Some(word) => String::from(word),
                    None => return fault("IndexError", String::from("list index out of range")),
                },
                other => return fault("AttributeError", format!("'{}' object has no attribute 'split'", other.type_name())),
            };
            rows.push(format!(
                "- `{}`: {} {}. {}. {} mm, {}, US${}",
                key,
                str_of(field(entry, "maker")?),
                str_of(field(entry, "part")?),
                figures.join(", "),
                sizes.join(" x "),
                str_of(&first(field(entry, "mass")?)?),
                price
            ));
        }
    }
    Ok(rows.join("\n"))
}

/// `brief()`: the brief with the catalogue in its place.
pub fn brief(template: &str, catalogue: &str) -> String {
    template.replace("{CATALOGUE}", catalogue)
}

/// The arguments of one turn with the model's program, after its name: no tools, no settings, no MCP servers.
pub fn command(model: &str, effort: Option<&str>, session: Option<&str>) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in ["-p", "--model", model, "--output-format", "json", "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--system-prompt", SYSTEM] {
        words.push(String::from(word));
    }
    if let Some(effort) = effort {
        if !effort.is_empty() {
            words.push(String::from("--effort"));
            words.push(String::from(effort));
        }
    }
    if let Some(session) = session {
        if !session.is_empty() {
            words.push(String::from("--resume"));
            words.push(String::from(session));
        }
    }
    words
}

/// `text[a:b]` by characters, as Python slices: a negative bound counts from the end, and bounds are clamped.
fn slice(chars: &[char], start: i64, stop: i64) -> String {
    let n = chars.len() as i64;
    let clamp = |i: i64| -> i64 {
        let i = if i < 0 { i + n } else { i };
        if i < 0 {
            0
        } else if i > n {
            n
        } else {
            i
        }
    };
    let (a, b) = (clamp(start), clamp(stop));
    let mut out = String::new();
    let mut i = a;
    while i < b {
        out.push(chars[i as usize]);
        i += 1;
    }
    out
}

/// `object_in(text)`: the JSON object of an answer, with or without a fence around it, or a stand-in that says why
/// there is none.
pub fn object_in(text: &str) -> Value {
    let chars: Vec<char> = text.chars().collect();
    let mut start: i64 = -1;
    let mut end: i64 = -1;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' && start < 0 {
            start = i as i64;
        }
        if chars[i] == '}' {
            end = i as i64;
        }
        i += 1;
    }
    let inner = slice(&chars, start, end + 1);
    match pyjson::loads(&inner) {
        Ok(value) => value,
        Err(why) => pyjson::object(vec![("name", pyjson::text("no JSON")), ("parts", Value::Null), ("fault", pyjson::text(&why.text()))]),
    }
}

/// `told_back(result)`: what a round's verdicts say, for the next round.
pub fn told_back(result: &Value) -> Result<String, Fault> {
    if !field(result, "built")?.truthy() {
        let mut lines: Vec<String> = Vec::new();
        for fault_said in iterate(field(result, "faults")?)? {
            lines.push(format!("- {}", str_of(&fault_said)));
        }
        return Ok(format!("Your design could not be built:\n{}", lines.join("\n")));
    }
    let mut rows: Vec<String> = Vec::new();
    // Since version 2 of the Bench the list of functions is information, but for its safety rows (outcomes/VERSION-2.md).
    let version_1 = get(result, "safety")?.is_none();
    if version_1 {
        rows.push(format!(
            "Score {}, completeness {}, index {}.",
            str_of(field(result, "score")?),
            formatted(field(result, "completeness")?, '%')?,
            str_of(field(result, "index")?)
        ));
    } else {
        rows.push(format!(
            "Score {}, index {}. The safety rules of the list leave {} of the index.",
            str_of(field(result, "score")?),
            str_of(field(result, "index")?),
            formatted(field(result, "safety")?, '%')?
        ));
    }
    for row in iterate(field(result, "missing")?)? {
        let counts = match get(&row, "in_score")? {
            Some(said) => said.truthy(),
            None => version_1,
        };
        let must = if field(&row, "must")?.truthy() {
            "it fails the design"
        } else if counts {
            "it lowers the score"
        } else {
            "told only, not scored: the stations measure what it is for"
        };
        rows.push(format!(
            "- Missing ({}): {}. {}. {}",
            must,
            str_of(field(&row, "function")?),
            str_of(field(&row, "wrong")?),
            str_of(field(&row, "why")?)
        ));
    }
    for station in iterate(field(result, "stations")?)? {
        rows.push(format!(
            "- {}: {}. {}",
            str_of(field(&station, "station")?),
            str_of(field(&station, "verdict")?),
            str_of(field(&station, "says")?)
        ));
        let mut bad: Vec<Value> = Vec::new();
        for finding in iterate(field(&station, "findings")?)? {
            if !field(&finding, "holds")?.truthy() {
                bad.push(finding);
            }
        }
        let mut shown = 0;
        for finding in &bad {
            if shown == 12 {
                break;
            }
            let mut on: Vec<String> = Vec::new();
            for item in iterate(field(finding, "on")?)? {
                match item {
                    Value::Text(text) => on.push(text),
                    other => {
                        return fault("TypeError", format!("sequence item {}: expected str instance, {} found", on.len(), other.type_name()));
                    }
                }
            }
            rows.push(format!(
                "  - {}: {}: {} {}, {} {}",
                on.join(" "),
                str_of(field(finding, "what")?),
                formatted(field(finding, "value")?, 'g')?,
                str_of(field(finding, "unit")?),
                str_of(field(finding, "sense")?),
                formatted(field(finding, "limit")?, 'g')?
            ));
            shown += 1;
        }
    }
    let figures = field(result, "figures")?;
    if figures.truthy() {
        rows.push(format!(
            "- Figures: {}. Their ratios to the reference, where more is better: {}. The least margin: {}.",
            pyjson::dumps(figures),
            pyjson::dumps(field(result, "ratios")?),
            str_of(field(result, "least_margin")?)
        ));
    }
    Ok(rows.join("\n"))
}

/// `again(result)`: the next round's prompt.
pub fn again(result: &Value) -> Result<String, Fault> {
    Ok(format!(
        "The judge has simulated your design. This is what it found.\n\n{}\n\nHand in the whole design again, improved. Answer with one JSON object and nothing else.",
        told_back(result)?
    ))
}

/// The prompt of a round that begins from a first answer and its score.
pub fn begun(prompt: &str, hand_in: &Value, result: &Value) -> Result<String, Fault> {
    Ok(format!("{}\n\n# Your first design\n\nYou handed this in:\n\n{}\n\n{}", prompt, pyjson::dumps(hand_in), again(result)?))
}

/// `len(hand_in.get("parts") or {})`.
pub fn parts(hand_in: &Value) -> Result<usize, Fault> {
    match get(hand_in, "parts")? {
        Some(parts) if parts.truthy() => length(parts),
        _ => Ok(0),
    }
}

/// The line printed when an answer comes back.
pub fn printed(model: &str, k: usize, hand_in: &Value, answer: &Value) -> Result<String, Fault> {
    let count = parts(hand_in)?;
    let cost = match get(answer, "total_cost_usd")? {
        None => String::from("0.000"),
        Some(value) => formatted(value, 'f')?,
    };
    Ok(format!("== {}, round {}: {} parts, US${}", model, k, count, cost))
}

/// The session to resume in the next round, from an answer's `session_id`.
pub fn session_of(answer: &Value) -> Result<Option<Value>, Fault> {
    Ok(get(answer, "session_id")?.cloned())
}

/// The design in an answer: `object_in(answer.get('result', ''))`.
pub fn hand_in_of(answer: &Value) -> Result<Value, Fault> {
    match get(answer, "result")? {
        None => Ok(object_in("")),
        Some(Value::Text(text)) => Ok(object_in(text)),
        Some(other) => fault("AttributeError", format!("'{}' object has no attribute 'find'", other.type_name())),
    }
}

/// The row a round adds to `rounds.json`.
pub fn round_row(k: usize, model: &str, answer: &Value, prompt: &str, hand_in: &Value, result: &Value) -> Result<Value, Fault> {
    let mut used: Vec<Value> = Vec::new();
    match get(answer, "modelUsage")? {
        Some(usage) if usage.truthy() => match usage {
            Value::Object(fields) => {
                for (name, _) in fields {
                    used.push(pyjson::text(name));
                }
            }
            other => return fault("AttributeError", format!("'{}' object has no attribute 'keys'", other.type_name())),
        },
        _ => {}
    }
    let usd = match get(answer, "total_cost_usd")? {
        Some(value) => value.clone(),
        None => Value::Null,
    };
    let output = match get(answer, "usage")? {
        Some(usage) if usage.truthy() => match get(usage, "output_tokens")? {
            Some(value) => value.clone(),
            None => Value::Null,
        },
        _ => Value::Null,
    };
    let seconds = match get(answer, "duration_ms")? {
        None => Value::Int(String::from("0")),
        Some(value) => match number(value) {
            Some(n) => Value::Int(pyjson::round_whole(n.div(pyjson::Num::Int(1000)).float())),
            None => return fault("TypeError", format!("unsupported operand type(s) for /: '{}' and 'int'", value.type_name())),
        },
    };
    let mut row = vec![
        (String::from("round"), pyjson::int(k as i128)),
        (String::from("model"), pyjson::text(model)),
        (String::from("models_used"), Value::List(used)),
        (String::from("prompt_sha256"), pyjson::text(&sha256::hex(prompt.as_bytes()))),
        (String::from("usd"), usd),
        (String::from("output_tokens"), output),
        (String::from("seconds"), seconds),
        (String::from("parts"), pyjson::int(parts(hand_in)? as i128)),
    ];
    for name in REPEATED {
        let value = match get(result, name)? {
            Some(value) => value.clone(),
            None => Value::Null,
        };
        pyjson::put(&mut row, name, value);
    }
    for name in ["bench_version", "safety"] {
        if let Some(value) = get(result, name)? {
            pyjson::put(&mut row, name, value.clone());
        }
    }
    Ok(Value::Object(row))
}
