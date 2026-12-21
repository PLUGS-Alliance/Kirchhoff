//! What bench/compare.py works out, without reading a file or starting a program: the circuit check's gate drives and
//! mains angle read out of its deck, this folder's deck given those orders, the figures side by side, and the lines and
//! the record it writes. The adapter (//compare) reads the files and has ngspice solve the deck through
//! //solver:docker. The deck and the figures are //circuit_stations'.

#[cfg(test)]
mod tests;

use circuit_stations::deck::{write, Deck, Run};
use circuit_stations::design::Design;
use circuit_stations::facts::Facts;
use circuit_stations::judge::{stands, steady};
use circuit_stations::pyfmt::g;
use pyjson::{Num, Value};
use solver::Answer;

/// bench/compare.json.
pub struct Set {
    pub stop: f64,
    pub record: f64,
    pub step: f64,
    pub title: String,
    pub deck: String,
    pub steady: String,
    pub losses: String,
    pub out: String,
    pub not_lost: Vec<String>,
    pub kinds: Vec<String>,
    pub shown: Vec<String>,
    pub workers: usize,
}

fn float(value: &Value, key: &str) -> Result<f64, String> {
    match value.get(key).and_then(pyjson::number) {
        Some(n) => Ok(n.float()),
        None => Err(format!("the class's compare file has no number `{}`", key)),
    }
}

fn text(value: &Value, key: &str) -> Result<String, String> {
    match value.get(key).and_then(|v| v.as_text()) {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("the class's compare file has no text `{}`", key)),
    }
}

fn texts(value: &Value, key: &str) -> Result<Vec<String>, String> {
    let Some(list) = value.get(key).and_then(|v| v.items()) else {
        return Err(format!("the class's compare file has no list `{}`", key));
    };
    let mut out = Vec::new();
    for one in list {
        match one.as_text() {
            Some(found) => out.push(String::from(found)),
            None => return Err(format!("the class's compare file: `{}` holds a value that is not a text", key)),
        }
    }
    Ok(out)
}

/// Reads bench/compare.json.
pub fn set(value: &Value) -> Result<Set, String> {
    let workers = match value.get("workers") {
        Some(Value::Int(digits)) => match digits.parse::<usize>() {
            Ok(n) => n,
            Err(_) => return Err(String::from("the class's compare file: workers is not a count")),
        },
        _ => return Err(String::from("the class's compare file has no `workers`")),
    };
    Ok(Set {
        stop: float(value, "stop")?,
        record: float(value, "record")?,
        step: float(value, "step")?,
        title: text(value, "title")?,
        deck: text(value, "deck")?,
        steady: text(value, "steady")?,
        losses: text(value, "losses")?,
        out: text(value, "out")?,
        not_lost: texts(value, "not_lost")?,
        kinds: texts(value, "kinds")?,
        shown: texts(value, "shown")?,
        workers,
    })
}

/// `re.split(r'\n(?!\+)', text)`: the deck's statements, each with its continued lines.
pub fn blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut now = String::new();
    let all: Vec<char> = text.chars().collect();
    let mut k = 0;
    while k < all.len() {
        if all[k] == '\n' && !(k + 1 < all.len() && all[k + 1] == '+') {
            out.push(now);
            now = String::new();
        } else {
            now.push(all[k]);
        }
        k += 1;
    }
    out.push(now);
    out
}

/// A character that `\w` takes.
fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The name in `V(\w+)g ` at the start of a statement, for a statement that `VQ\w+g ` starts: the gate it drives.
pub fn gate(block: &str) -> Option<String> {
    let rest = block.strip_prefix('V')?;
    let mut token = String::new();
    let mut after = None;
    for c in rest.chars() {
        if word(c) {
            token.push(c);
        } else {
            after = Some(c);
            break;
        }
    }
    // `\w+g ` backs off to the last `g` of the word, which has to be its last character, with a space after it.
    if after != Some(' ') || !token.ends_with('g') {
        return None;
    }
    let name: String = token.chars().take(token.chars().count() - 1).collect();
    if name.is_empty() || !name.starts_with('Q') || name.chars().count() < 2 {
        return None;
    }
    Some(name)
}

/// The circuit check's gate drives, each under its gate's name, in the order they first came; a later one of the
/// same name takes the earlier's place.
pub fn gates(theirs: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for block in theirs {
        if let Some(name) = gate(block) {
            let mut found = false;
            for one in out.iter_mut() {
                if one.0 == name {
                    one.1 = block.clone();
                    found = true;
                }
            }
            if !found {
                out.push((name, block.clone()));
            }
        }
    }
    out
}

fn number_at(chars: &[char], from: usize) -> (String, usize) {
    let mut out = String::new();
    let mut k = from;
    while k < chars.len() && (chars[k].is_ascii_digit() || chars[k] == '.' || chars[k] == 'e' || chars[k] == '-') {
        out.push(chars[k]);
        k += 1;
    }
    (out, k)
}

/// The mains' angle at time 0, as a part of a turn: `sin\([\d.e-]+\*time\+([\d.e-]+)\)` in the mains' statement.
pub fn angle(mains: &str) -> Result<f64, String> {
    let chars: Vec<char> = mains.chars().collect();
    let mut k = 0;
    while k + 4 <= chars.len() {
        if chars[k..k + 4] == ['s', 'i', 'n', '('] {
            let (first, at) = number_at(&chars, k + 4);
            let tail: String = chars[at..].iter().take(6).collect();
            if !first.is_empty() && tail == "*time+" {
                let (second, end) = number_at(&chars, at + 6);
                if !second.is_empty() && end < chars.len() && chars[end] == ')' {
                    return match second.parse::<f64>() {
                        Ok(x) => Ok(x / 6.283185307179586),
                        Err(_) => Err(format!("ValueError: could not convert string to float: '{}'", second)),
                    };
                }
            }
        }
        k += 1;
    }
    Err(String::from("TypeError: 'NoneType' object is not subscriptable"))
}

/// The first word of a line made of `\S`, after `from`, and where it ends.
fn nonspace(line: &str, from: usize) -> Option<(String, usize)> {
    let rest = &line[from..];
    let end = match rest.find(' ') {
        Some(at) => at,
        None => rest.len(),
    };
    if end == 0 {
        return None;
    }
    Some((String::from(&rest[..end]), from + end))
}

/// `S(q\w+) (\S+) (\S+) way[pn] 0 switch` at the start of a line: (name, a, b).
fn switch(line: &str) -> Option<(String, String, String)> {
    let rest = line.strip_prefix('S')?;
    if !rest.starts_with('q') {
        return None;
    }
    let name: String = rest.chars().take_while(|c| word(*c)).collect();
    if name.chars().count() < 2 {
        return None;
    }
    let at = 1 + name.len();
    if !line[at..].starts_with(' ') {
        return None;
    }
    let (a, at) = nonspace(line, at + 1)?;
    if !line[at..].starts_with(' ') {
        return None;
    }
    let (b, at) = nonspace(line, at + 1)?;
    let tail = &line[at..];
    if tail.starts_with(" wayp 0 switch") || tail.starts_with(" wayn 0 switch") {
        return Some((name, a, b));
    }
    None
}

/// This folder's deck, given the circuit check's orders: its own gate drives and the way they are steered left out,
/// each switch driven by its gate, and the circuit check's drives after the rest.
pub fn kept(lines: &[String], gates: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        let own_gate = line.starts_with("Vq") && gate(&format!("VQ{}", &line[2..])).is_some();
        if own_gate || line.starts_with("Vway") {
            continue;
        }
        match switch(line) {
            Some((name, a, b)) => out.push(format!("S{} {} {} {}_g 0 switch", name, a, b, name)),
            None => out.push(line.clone()),
        }
    }
    for (_, block) in gates {
        out.push(block.clone());
    }
    out
}

/// The deck, written with the circuit check's orders and its text for ngspice: `deck.text(step, stop, record)` of
/// bench/deck.py, which records from `record` on.
pub fn deck(design: &Design, facts: &Facts, set: &Set, theirs: &str) -> Result<(Deck, Run, String), String> {
    let blocks = blocks(theirs);
    let gates = gates(&blocks);
    let mut mains = None;
    for block in &blocks {
        if mains.is_none() && block.starts_with("Bmains") {
            mains = Some(block.clone());
        }
    }
    let Some(mains) = mains else {
        return Err(String::from("StopIteration"));
    };
    let mut run = Run::new(facts, set.stop)?;
    run.angle = angle(&mains)?;
    let mut deck = write(design, facts, &run, &set.title)?;
    deck.lines = kept(&deck.lines, &gates);
    let text = deck.text(set.step, set.stop);
    let plain = format!(".tran {} {} {} {} uic", g(set.step, 6), g(set.stop, 9), g(0.0, 9), g(set.step, 6));
    let recorded = format!(".tran {} {} {} {} uic", g(set.step, 6), g(set.stop, 9), g(set.record, 9), g(set.step, 6));
    let text = text.replace(&plain, &recorded);
    Ok((deck, run, text))
}

/// Python's `+`.
fn add(a: Num, b: Num) -> Num {
    match (a, b) {
        (Num::Int(x), Num::Int(y)) => Num::Int(x + y),
        (x, y) => Num::Float(x.float() + y.float()),
    }
}

fn sum(values: &[Num]) -> Num {
    let mut total = Num::Int(0);
    for value in values {
        total = add(total, *value);
    }
    total
}

/// The figures side by side: (name, the circuit check's, this deck's), in order.
pub fn rows(set: &Set, had: &Value, design: &Design, facts: &Facts, deck: &Deck, run: &Run, answer: &Answer) -> Result<Vec<(String, Num, Num)>, String> {
    let mine = steady(design, facts, deck, answer, run, 0.0)?;
    let Value::Object(fields) = had else {
        return Err(String::from("the circuit check's losses are not a dict"));
    };
    let figure = |key: &str| -> Result<Num, String> {
        match had.get(key).and_then(pyjson::number) {
            Some(n) => Ok(n),
            None => Err(format!("KeyError: '{}'", key)),
        }
    };
    let my = |key: &str| -> Num {
        for (name, value) in &mine.losses {
            if name.as_str() == key {
                return Num::Float(*value);
            }
        }
        Num::Int(0)
    };
    let mut lost: Vec<String> = Vec::new();
    for (key, _) in fields {
        if !set.not_lost.iter().any(|one| one == key) && !lost.iter().any(|one| one == key) {
            lost.push(key.clone());
        }
    }
    let mut out = vec![(String::from("sent"), figure("sent")?, Num::Float(mine.sent))];
    let mut theirs = Vec::new();
    let mut ours = Vec::new();
    for key in &lost {
        theirs.push(figure(key)?);
        ours.push(my(key));
    }
    out.push((String::from("lost, all parts together"), sum(&theirs), sum(&ours)));
    for kind in &set.kinds {
        let mut theirs = Vec::new();
        let mut ours = Vec::new();
        for key in &lost {
            if kind.chars().count() == 1 && key.chars().next() == kind.chars().next() {
                theirs.push(figure(key)?);
                ours.push(my(key));
            }
        }
        out.push((format!("lost in {}", kind), sum(&theirs), sum(&ours)));
    }
    Ok(out)
}

/// What each part has to stand in this deck, from `record` on: "PART WHAT" and the most it saw, a later one of the same
/// name taking the earlier's place.
pub fn seen(set: &Set, design: &Design, facts: &Facts, answer: &Answer) -> Result<Vec<(String, f64)>, String> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for one in stands(design, facts, answer, set.record, false)? {
        let key = format!("{} {}", one.part, one.what);
        let mut found = false;
        for row in out.iter_mut() {
            if row.0 == key {
                row.1 = one.seen;
                found = true;
            }
        }
        if !found {
            out.push((key, one.seen));
        }
    }
    Ok(out)
}

/// compare.json: `json.dumps({'figures': ..., 'stands': ..., 'seconds': ...}, indent=1)`, with no newline at the end.
pub fn record(rows: &[(String, Num, Num)], seen: &[(String, f64)], seconds: Option<f64>) -> String {
    let mut figures = Vec::new();
    for (name, a, b) in rows {
        figures.push((name.clone(), Value::List(vec![pyjson::value_of(*a), pyjson::value_of(*b)])));
    }
    let mut stood = Vec::new();
    for (name, x) in seen {
        stood.push((name.clone(), Value::Float(*x)));
    }
    let whole = Value::Object(vec![
        (String::from("figures"), Value::Object(figures)),
        (String::from("stands"), Value::Object(stood)),
        (String::from("seconds"), match seconds {
            Some(x) => Value::Float(x),
            None => Value::Null,
        }),
    ]);
    pyjson::dumps_indent(&whole, 1)
}

fn signed(x: f64) -> String {
    let made = pyjson::fixed(x, 1);
    if made.starts_with('-') {
        made
    } else {
        format!("+{}", made)
    }
}

/// The lines printed: each figure side by side, and the stresses that bench/compare.json shows.
pub fn lines(set: &Set, rows: &[(String, Num, Num)], seen: &[(String, f64)]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, a, b) in rows {
        let zero = a.float() == 0.0;
        let change = if zero { String::from("+0.0") } else { signed(100.0 * (b.float() / a.float() - 1.0)) };
        out.push(format!(
            "{:<28} circuit check {:>9}   here {:>9}   {} %",
            name,
            pyjson::fixed(a.float(), 3),
            pyjson::fixed(b.float(), 3),
            change
        ));
    }
    for name in &set.shown {
        let mut shown = String::from("0");
        for (key, x) in seen {
            if key == name {
                shown = pyjson::float_repr(pyjson::round_float(*x, 1));
            }
        }
        out.push(format!("{} {}", name, shown));
    }
    out
}
