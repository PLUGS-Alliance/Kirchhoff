//! `table`: minutes and tokens for each part of a run, read from its log (`runs/log.py`'s `table`).
//!
//! A part that an agent did has that agent's tokens, from the agent's sums at the part's start and at its finish. The
//! session's own tokens between two lines are split evenly over the parts that were open then and that no agent did,
//! so the rows add up. What the session used while no such part was open has a row of its own.
//!
//! The arithmetic is Python's, step by step, so the rounding is the same: sums of `int`s are exact, a share is a
//! `float`, and each figure is written with Python's `.0f`, `,.0f` or `.2f`.

use crate::tokens::{dollars, python_sum, Prices, Sums, COLUMNS};
use crate::{fault, row_of, Fault};
use pyjson::{fixed, fixed_grouped, number, str_of, Num, Value};

/// A part's figures as they grow.
struct Part {
    name: Value,
    key: String,
    output: Num,
    all: Num,
    usd: Num,
    minutes: Num,
    verdict: Value,
}

/// A value as a key of a Python `dict`: equal keys give equal texts (`1`, `1.0` and `true` are one key).
fn key_of(value: &Value) -> Result<String, Fault> {
    match value {
        Value::Text(text) => Ok(format!("t{}", text)),
        Value::Null => Ok(String::from("None")),
        Value::List(_) | Value::Object(_) => fault("TypeError", format!("unhashable type: '{}'", value.type_name())),
        _ => match number(value) {
            Some(Num::Int(i)) => Ok(format!("n{}", i)),
            Some(Num::Float(x)) => {
                if x == x.trunc() && x.abs() < 1e30 {
                    Ok(format!("n{}", x as i128))
                } else {
                    Ok(format!("f{}", pyjson::float_repr(x)))
                }
            }
            None => Ok(pyjson::repr(value)),
        },
    }
}

/// `row[name]` of a row that must be a `dict`.
fn field<'a>(row: &'a Value, name: &str) -> Result<&'a Value, Fault> {
    match row {
        Value::Object(_) => match row.get(name) {
            Some(value) => Ok(value),
            None => fault("KeyError", format!("'{}'", name)),
        },
        other => fault("TypeError", format!("{} indices must be integers", other.type_name())),
    }
}

/// `value.get(name)` of a value that must be a `dict`; `None` for JSON's `null` too.
fn get<'a>(value: &'a Value, name: &str) -> Result<Option<&'a Value>, Fault> {
    match value {
        Value::Object(_) => Ok(match value.get(name) {
            Some(Value::Null) => None,
            other => other,
        }),
        other => fault("AttributeError", format!("'{}' object has no attribute 'get'", other.type_name())),
    }
}

/// `value or {}`, where a truthy value must be a `dict`.
fn or_empty(value: Option<&Value>) -> Value {
    match value {
        Some(value) if value.truthy() => value.clone(),
        _ => Value::Object(Vec::new()),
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

/// `who.get(agent, {})`: an agent named by a text is looked up; any other name finds nothing.
fn agent_sums(who: &Value, agent: &Value) -> Result<Value, Fault> {
    match agent {
        Value::List(_) | Value::Object(_) => fault("TypeError", format!("unhashable type: '{}'", agent.type_name())),
        Value::Text(name) => Ok(match get(who, name)? {
            Some(found) => found.clone(),
            None => match who.get(name) {
                Some(Value::Null) => Value::Null,
                _ => Value::Object(Vec::new()),
            },
        }),
        _ => {
            get(who, "")?;
            Ok(Value::Object(Vec::new()))
        }
    }
}

/// `less(now, then)`: each model's sums now, less its sums then (none if it had none then).
fn less(now: &Value, then: &Value) -> Result<Sums, Fault> {
    let Some(fields) = now.fields() else {
        return fault("AttributeError", format!("'{}' object has no attribute 'items'", now.type_name()));
    };
    let mut sums: Sums = Vec::new();
    for (model, each) in fields {
        let before = match get(then, model)? {
            Some(found) => found.clone(),
            None => match then.get(model) {
                Some(Value::Null) => Value::Null,
                _ => Value::Object(Vec::new()),
            },
        };
        let mut sum = [Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0)];
        let mut k = 0;
        while k < 5 {
            let found = field(each, COLUMNS[k])?;
            let Some(n) = number(found) else {
                return fault("TypeError", format!("unsupported operand type(s) for -: '{}' and 'int'", found.type_name()));
            };
            let gone = match get(&before, COLUMNS[k])? {
                None => match before.get(COLUMNS[k]) {
                    Some(Value::Null) => {
                        return fault("TypeError", format!("unsupported operand type(s) for -: '{}' and 'NoneType'", found.type_name()));
                    }
                    _ => Num::Int(0),
                },
                Some(value) => match number(value) {
                    Some(n) => n,
                    None => {
                        return fault("TypeError", format!("unsupported operand type(s) for -: 'int' and '{}'", value.type_name()));
                    }
                },
            };
            sum[k] = n.sub(gone);
            k += 1;
        }
        let mut place = sums.len();
        let mut i = 0;
        while i < sums.len() {
            if sums[i].0 == *model {
                place = i;
            }
            i += 1;
        }
        if place == sums.len() {
            sums.push((model.clone(), sum));
        } else {
            sums[place].1 = sum;
        }
    }
    Ok(sums)
}

/// `add(to, sums, share)`.
fn add(part: &mut Part, sums: &Sums, share: Num, prices: &Prices) {
    let mut outputs = Vec::new();
    let mut every = Vec::new();
    for (_, sum) in sums {
        outputs.push(sum[4]);
        let mut k = 0;
        while k < 5 {
            every.push(sum[k]);
            k += 1;
        }
    }
    part.output = part.output.add(share.mul(python_sum(&outputs)));
    part.all = part.all.add(share.mul(python_sum(&every)));
    let usd = match dollars(sums, prices) {
        Some(n) if !n.is_zero() => n,
        _ => Num::Int(0),
    };
    part.usd = part.usd.add(share.mul(usd));
}

fn place_of(parts: &[Part], key: &str) -> Option<usize> {
    let mut i = 0;
    while i < parts.len() {
        if parts[i].key == key {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// One `--outside` figure summed over a finish: `sum(o.get(name) or 0 for o in outside)`.
fn outside_sum(outside: &[Value], name: &str) -> Result<Num, Fault> {
    let mut items = Vec::new();
    for o in outside {
        let found = get(o, name)?;
        match found {
            Some(value) if value.truthy() => match number(value) {
                Some(n) => items.push(n),
                None => {
                    return fault("TypeError", format!("unsupported operand type(s) for +: 'int' and '{}'", value.type_name()));
                }
            },
            _ => items.push(Num::Int(0)),
        }
    }
    Ok(python_sum(&items))
}

/// A moment's place in time, for a difference: UTC for an aware one, its own clock for a naive one.
fn minutes_between(began: &clock::iso::Moment, when: &clock::iso::Moment) -> Result<Num, Fault> {
    let micros = match (began.offset, when.offset) {
        (Some(_), Some(_)) => when.utc() - began.utc(),
        (None, None) => when.local - began.local,
        _ => return fault("TypeError", String::from("can't subtract offset-naive and offset-aware datetimes")),
    };
    let seconds = (micros as f64) / 1e6;
    Ok(Num::Float(seconds / 60.0))
}

/// The table, as `table` prints it, from the log's lines.
pub fn table(lines: &[String], prices: &Prices) -> Result<String, Fault> {
    let mut rows = Vec::new();
    for line in lines {
        rows.push(row_of(line)?);
    }
    // Who did each part: the agents named at any of its finishes.
    let mut doers: Vec<(String, bool)> = Vec::new();
    for row in &rows {
        let event = field(row, "event")?;
        if event.as_text() == Some("finish") {
            let key = key_of(field(row, "part")?)?;
            let mut named = false;
            if let Some(agents) = get(row, "agents")? {
                if agents.truthy() {
                    for agent in iterate(agents)? {
                        key_of(&agent)?;
                        named = true;
                    }
                }
            }
            let mut found = false;
            for doer in doers.iter_mut() {
                if doer.0 == key {
                    doer.1 = doer.1 || named;
                    found = true;
                }
            }
            if !found {
                doers.push((key, named));
            }
        }
    }
    let done_by_agents = |key: &str| -> bool {
        for doer in &doers {
            if doer.0 == key {
                return doer.1;
            }
        }
        false
    };
    let mut parts: Vec<Part> = Vec::new();
    let mut open: Vec<(String, clock::iso::Moment, Value)> = Vec::new();
    let mut last: Option<Value> = None;
    let mut loose = Part {
        name: pyjson::text("between the parts"),
        key: String::new(),
        output: Num::Int(0),
        all: Num::Int(0),
        usd: Num::Int(0),
        minutes: Num::Int(0),
        verdict: pyjson::text(""),
    };
    for row in &rows {
        let who = or_empty(get(row, "who")?);
        let mine = get(&who, "session")?.cloned();
        if let Some(mine) = mine {
            if let Some(then) = &last {
                let mut busy: Vec<String> = Vec::new();
                for (key, _, _) in &open {
                    if !done_by_agents(key) {
                        busy.push(key.clone());
                    }
                }
                if !busy.is_empty() {
                    let share = Num::Int(1).div(Num::Int(busy.len() as i128));
                    let spent = less(&mine, then)?;
                    for key in &busy {
                        if let Some(place) = place_of(&parts, key) {
                            add(&mut parts[place], &spent, share, prices);
                        }
                    }
                } else {
                    let spent = less(&mine, then)?;
                    add(&mut loose, &spent, Num::Float(1.0), prices);
                }
            }
            last = Some(mine);
        }
        let name = field(row, "part")?.clone();
        let at = field(row, "at")?;
        let when = match at {
            Value::Text(text) => match clock::iso::read(text) {
                Ok(moment) => moment,
                Err(why) => return fault("ValueError", why),
            },
            _ => return fault("TypeError", String::from("fromisoformat: argument must be str")),
        };
        let event = field(row, "event")?.as_text();
        if event == Some("start") {
            let key = key_of(&name)?;
            if place_of(&parts, &key).is_none() {
                parts.push(Part {
                    name: name.clone(),
                    key: key.clone(),
                    output: Num::Int(0),
                    all: Num::Int(0),
                    usd: Num::Int(0),
                    minutes: Num::Int(0),
                    verdict: pyjson::text("open"),
                });
            }
            let mut found = false;
            for entry in open.iter_mut() {
                if entry.0 == key {
                    entry.1 = when;
                    entry.2 = who.clone();
                    found = true;
                }
            }
            if !found {
                open.push((key, when, who.clone()));
            }
        } else if event == Some("finish") {
            let key = key_of(&name)?;
            let mut at_open = None;
            let mut i = 0;
            while i < open.len() {
                if open[i].0 == key {
                    at_open = Some(i);
                }
                i += 1;
            }
            let Some(i) = at_open else {
                continue;
            };
            let (_, began, then) = open.remove(i);
            let Some(place) = place_of(&parts, &key) else {
                continue;
            };
            let minutes = minutes_between(&began, &when)?;
            parts[place].minutes = parts[place].minutes.add(minutes);
            parts[place].verdict = match row.get("verdict") {
                Some(verdict) => verdict.clone(),
                None => pyjson::text(""),
            };
            if let Some(agents) = get(row, "agents")? {
                if agents.truthy() {
                    for agent in iterate(agents)? {
                        let now = agent_sums(&who, &agent)?;
                        let before = agent_sums(&then, &agent)?;
                        let spent = less(&now, &before)?;
                        add(&mut parts[place], &spent, Num::Float(1.0), prices);
                    }
                }
            }
            let outside = match row.get("outside") {
                None => Vec::new(),
                Some(value) => iterate(value)?,
            };
            let usd = outside_sum(&outside, "usd")?;
            parts[place].usd = parts[place].usd.add(usd);
            let output = outside_sum(&outside, "output")?;
            parts[place].output = parts[place].output.add(output);
        }
    }
    let mut out = String::from("| Part | Minutes | Output tokens | All tokens | USD at list price | Verdict |\n|---|---|---|---|---|---|\n");
    parts.push(loose);
    for part in &parts {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            str_of(&part.name),
            fixed(part.minutes.float(), 0),
            fixed_grouped(part.output.float(), 0),
            fixed_grouped(part.all.float(), 0),
            fixed(part.usd.float(), 2),
            str_of(&part.verdict)
        ));
    }
    Ok(out)
}
