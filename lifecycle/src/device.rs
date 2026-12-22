//! What stages 1 to 5 share, as `stages/bench_device.py` and `stages/common.py` hold it: the device's files, the twin's
//! findings, a figure's number, a mark's order, the kept answers of models and the hash of the prompt they answered.
use place::common::{self, Context};
use place::sha;
use place::value::{self, f, obj, s, Value};

/// A file under the root, read as JSON.
pub fn load(root: &str, path: &str) -> Value {
    common::load(root, path)
}

/// The catalogue's parts, by key.
pub fn catalogue(ctx: &Context) -> Value {
    load(&ctx.root, &ctx.file("files.catalogue")).at("parts").clone()
}

/// `<name>.json` of the device's kept run: the materials file, or the filled box's.
pub fn materials(ctx: &Context, name: &str) -> Value {
    load(&ctx.root, &ctx.kept(&format!("{}.json", name)))
}

/// The twin's findings, by station: the key `station` of each station of `findings.json`, in its order.
pub fn findings(ctx: &Context) -> Value {
    let mut out = Vec::new();
    for station in load(&ctx.root, &ctx.kept("findings.json")).at("stations").list() {
        out.push((String::from(station.at("station").text()), station.clone()));
    }
    Value::Obj(out)
}

/// The first finding of a station whose words start with `what`.
pub fn finding(stations: &Value, station: &str, what: &str) -> Result<Value, String> {
    if let Some(r) = stations.get(station) {
        for found in r.at("findings").list() {
            if found.at("what").text().starts_with(what) {
                return Ok(found.clone());
            }
        }
    }
    Err(format!("the twin has no figure in {} that starts with: {}", station, what))
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_num(c: char) -> bool {
    c.is_ascii_digit() || c == '.'
}

/// Python's `float` of text made of digits and points, as `[\d.]+` takes it.
fn float_of(text: &str) -> Option<f64> {
    match text.parse::<f64>() {
        Ok(x) => Some(x),
        Err(_) => None,
    }
}

/// One line of the heat section: `\s+(\w+)\s+[\d.]+ W\s+([\d.]+) degC inside, and ([\d.]+) at most`, from the start.
fn heat_line(line: &str) -> Option<(String, f64, f64)> {
    let c: Vec<char> = line.chars().collect();
    let mut k = 0;
    let space = |c: char| c == ' ' || c == '\t';
    let start = k;
    while k < c.len() && space(c[k]) { k += 1; }
    if k == start { return None; }
    let a = k;
    while k < c.len() && is_word(c[k]) { k += 1; }
    if k == a { return None; }
    let name: String = c[a..k].iter().collect();
    let b = k;
    while k < c.len() && space(c[k]) { k += 1; }
    if k == b { return None; }
    let d = k;
    while k < c.len() && is_num(c[k]) { k += 1; }
    if k == d { return None; }
    let rest: String = c[k..].iter().collect();
    let Some(after) = rest.strip_prefix(" W") else { return None; };
    let ac: Vec<char> = after.chars().collect();
    let mut j = 0;
    while j < ac.len() && space(ac[j]) { j += 1; }
    if j == 0 { return None; }
    let e = j;
    while j < ac.len() && is_num(ac[j]) { j += 1; }
    if j == e { return None; }
    let inside: String = ac[e..j].iter().collect();
    let tail: String = ac[j..].iter().collect();
    let Some(more) = tail.strip_prefix(" degC inside, and ") else { return None; };
    let mc: Vec<char> = more.chars().collect();
    let mut m = 0;
    while m < mc.len() && is_num(mc[m]) { m += 1; }
    if m == 0 { return None; }
    let most: String = mc[..m].iter().collect();
    let last: String = mc[m..].iter().collect();
    if !last.starts_with(" at most") { return None; }
    Some((name, float_of(&inside)?, float_of(&most)?))
}

/// Each part's temperature from the heat station, and its ceiling, from the verdicts of the twin's full run, in the
/// order a Python dict keeps them.
pub fn heat_rows(ctx: &Context) -> Result<Vec<(String, f64, f64)>, String> {
    let path = ctx.kept("verdicts.txt");
    let text = common::read(&ctx.root, &path);
    let mut rows: Vec<(String, f64, f64)> = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.starts_with("== ") {
            inside = line.trim() == "== heat";
            continue;
        }
        if !inside {
            continue;
        }
        if let Some((name, t, c)) = heat_line(line) {
            let mut found = false;
            for row in rows.iter_mut() {
                if row.0 == name {
                    row.1 = t;
                    row.2 = c;
                    found = true;
                }
            }
            if !found {
                rows.push((name, t, c));
            }
        }
    }
    if rows.len() == 0 {
        return Err(format!("the heat station left no temperatures in {}", path));
    }
    Ok(rows)
}

/// The text of a figure: its first item when it is a list, `str` of it otherwise.
fn figure_text(v: &Value) -> String {
    match v {
        Value::List(items) if items.len() > 0 => figure_text(&items[0]),
        Value::Str(t) => t.clone(),
        other => value::py_str(other),
    }
}

/// The leading number of a figure, in its own unit: `\s*(-?[\d.]+)`.
pub fn number(v: &Value) -> Option<f64> {
    let text = figure_text(v);
    let t = text.trim_start();
    let c: Vec<char> = t.chars().collect();
    let mut k = 0;
    if k < c.len() && c[k] == '-' { k += 1; }
    let d = k;
    while k < c.len() && is_num(c[k]) { k += 1; }
    if k == d { return None; }
    let n: String = c[..k].iter().collect();
    float_of(&n)
}

const UNITS: [(&str, f64); 35] = [
    ("", 1.0), ("mm", 1e-3), ("um", 1e-6), ("m", 1.0), ("g", 1e-3), ("mg", 1e-6), ("kg", 1.0), ("A", 1.0), ("mA", 1e-3),
    ("V", 1.0), ("kV", 1e3), ("ohm", 1.0), ("mohm", 1e-3), ("kohm", 1e3), ("uF", 1e-6), ("nF", 1e-9), ("pF", 1e-12),
    ("mF", 1e-3), ("uH", 1e-6), ("mH", 1e-3), ("W", 1.0), ("mW", 1e-3), ("ms", 1e-3), ("s", 1.0), ("h", 3600.0),
    ("degC", 1.0), ("A2s", 1.0), ("operations", 1.0), ("pieces", 1.0), ("%", 0.01), ("USD", 1.0), ("V AC", 1.0),
    ("A peak", 1.0), ("K/W", 1.0), ("mK/W", 1e-3),
];

fn unit_scale(unit: &str) -> Option<f64> {
    for (name, scale) in UNITS.iter() {
        if *name == unit {
            return Some(*scale);
        }
    }
    None
}

/// An amount out of a figure, in base units: `4.7 nF` is 4.7e-9. A figure that is no number gives none.
pub fn si(v: &Value) -> Option<f64> {
    let text = figure_text(v);
    let t = text.trim_start();
    let c: Vec<char> = t.chars().collect();
    let mut k = 0;
    if k < c.len() && c[k] == '-' { k += 1; }
    let d = k;
    while k < c.len() && is_num(c[k]) { k += 1; }
    if k == d { return None; }
    let n: String = c[..k].iter().collect();
    let amount = float_of(&n)?;
    while k < c.len() && (c[k] == ' ' || c[k] == '\t') { k += 1; }
    let u0 = k;
    while k < c.len() && (c[k].is_ascii_alphabetic() || c[k] == '%' || c[k] == '/' || c[k] == '2' || c[k] == ' ') { k += 1; }
    let raw: String = c[u0..k].iter().collect();
    let unit = raw.trim();
    let named = if unit_scale(unit).is_some() { String::from(unit) } else { String::from(unit.split(' ').next().unwrap_or("")) };
    let scale = match unit_scale(&named) { Some(x) => x, None => 1.0 };
    Some(amount * scale)
}

/// The worst of marks: K, then E, then ?.
pub fn worst(marks: &[&str]) -> String {
    let order = |m: &str| if m == "K" { 0 } else if m == "E" { 1 } else { 2 };
    let mut best = marks[0];
    for m in marks {
        if order(m) > order(best) {
            best = m;
        }
    }
    String::from(best)
}

/// The hash of a prompt, as a kept answer records it: SHA-256 of the prompt without its trailing newlines.
pub fn prompt_sha(prompt: &str) -> String {
    sha::hex(prompt.trim_end_matches('\n').as_bytes())
}

/// Whether a kept answer was asked with another prompt than the stage's prompt now.
pub fn asked_before(kept: &Value, prompt: &str) -> bool {
    match kept.get("prompt_sha256") {
        None | Some(Value::Null) => false,
        Some(v) => v.text() != prompt_sha(prompt),
    }
}

/// The folder of a stage's kept answers, from the root: `NN-name/answers` in the class's `results.stages`.
pub fn answers(ctx: &Context, n: i64, name: &str) -> String {
    format!("{}/{:02}-{}/answers", ctx.file("results.stages"), n, name)
}

/// The kept answers of models for a stage, in the order of their paths.
pub fn kept_answers(ctx: &Context, n: i64, name: &str) -> Vec<Value> {
    let pattern = format!("{}/*.json", answers(ctx, n, name));
    let mut paths = common::glob_one(&ctx.root, &pattern);
    common::sort_paths(&mut paths);
    let mut out = Vec::new();
    for path in paths {
        out.push(load(&ctx.root, &path));
    }
    out
}

/// A figure in the shape of the twin's findings, so that the scorecard finds it in a stage's summary.
pub fn figure_row(what: &str, x: f64, limit: Value, unit: &str, sense: &str, mark: &str, source: &str, mut more: Vec<(&str, Value)>) -> Value {
    let holds = if sense == "at most" { x <= limit.num() } else { x >= limit.num() };
    let mut fields = vec![
        ("what", s(what)), ("value", f(value::round_to(x, 4))), ("limit", limit), ("unit", s(unit)), ("sense", s(sense)),
        ("holds", Value::Bool(holds)), ("mark", s(mark)), ("source", s(source)),
    ];
    fields.append(&mut more);
    obj(fields)
}
