//! Reads the device file and what the stations gave for it, and works the page's model out of them: viewer/model.py.
//!
//! Nothing here knows a part of the device by its name. Every figure is copied from a file, never worked out again,
//! apart from the share of a limit that is used and the sums that are named so. The words, the patterns that find a
//! figure in verdicts.txt, and the file names are viewer.json's.

use crate::facts::Facts;
use crate::py::{self, Fault};
use crate::sheet;
use crate::{Inputs, World};
use pyjson::Value;
use pyre::{Match, Regex};

/// Joins a folder and a name, as `pathlib`'s `/`.
pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        return String::from(name);
    }
    if folder.ends_with('/') { format!("{}{}", folder, name) } else { format!("{}/{}", folder, name) }
}

/// A path's last part, as `Path(path).name`.
pub fn name_of(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(at) => String::from(&trimmed[at + 1..]),
        None => String::from(trimmed),
    }
}

/// A path's last part without its last suffix, as `Path(path).stem`.
pub fn stem_of(path: &str) -> String {
    let name = name_of(path);
    match name.rfind('.') {
        Some(at) if at > 0 => String::from(&name[..at]),
        _ => name,
    }
}

fn compile(pattern: &str) -> Result<Regex, Fault> {
    pyre::compile(pattern, 0)
}

fn compile_lines(pattern: &str) -> Result<Regex, Fault> {
    pyre::compile(pattern, pyre::MULTILINE)
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key)
}

fn get_or(value: &Value, key: &str, or: Value) -> Value {
    match value.get(key) {
        Some(v) => v.clone(),
        None => or,
    }
}

fn text_or(value: &Value, key: &str, or: &str, what: &str) -> Result<String, Fault> {
    match value.get(key) {
        Some(Value::Text(t)) => Ok(t.clone()),
        None => Ok(String::from(or)),
        Some(_) => Err(format!("{} {} is not a text", what, key)),
    }
}

fn text_at(value: &Value, key: &str, what: &str) -> Result<String, Fault> {
    match value.get(key) {
        Some(Value::Text(t)) => Ok(t.clone()),
        Some(_) => Err(format!("{} {} is not a text", what, key)),
        None => Err(format!("{} has no {}", what, key)),
    }
}

fn fields_of<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<(String, Value)>, Fault> {
    match value {
        Value::Object(fields) => Ok(fields),
        _ => Err(format!("{} is not an object", what)),
    }
}

fn items_of<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>, Fault> {
    match value {
        Value::List(items) => Ok(items),
        _ => Err(format!("{} is not a list", what)),
    }
}

fn texts_value(values: &[String]) -> Value {
    py::texts(values)
}

fn group(m: &Match, n: usize) -> Option<String> {
    match m.group(n) {
        Some(t) => Some(String::from(t)),
        None => None,
    }
}

fn group_text(m: &Match, n: usize) -> Result<String, Fault> {
    match m.group(n) {
        Some(t) => Ok(String::from(t)),
        None => Err(format!("a figure's pattern took no group {}", n)),
    }
}

fn group_value(m: &Match, n: usize) -> Value {
    match m.group(n) {
        Some(t) => py::text(t),
        None => Value::Null,
    }
}

/// The texts of the device file with the usual signs for their units, as `nice()`: its patterns are compiled once.
pub struct Nice {
    signs: Vec<(Regex, String)>,
    micro: Regex,
    to: String,
}

impl Nice {
    pub fn new(facts: &Facts) -> Result<Nice, Fault> {
        let mut signs = Vec::new();
        for pair in facts.items(&["signs"])? {
            let (Some(Value::Text(ugly)), Some(Value::Text(sign))) = (nth(pair, 0), nth(pair, 1)) else {
                return Err(String::from("viewer.json[\"signs\"] holds a pair that is not two texts"));
            };
            if sign.contains('\\') {
                return Err(String::from("a sign in viewer.json holds a backslash, which re.sub would read as an escape"));
            }
            signs.push((compile(&format!("(?<![A-Za-z]){}\\b", ugly))?, sign.clone()));
        }
        let units = facts.texts(&["micro", "units"])?;
        let from = facts.text(&["micro", "from"])?;
        let to = facts.text(&["micro", "to"])?;
        if to.contains('\\') {
            return Err(String::from("viewer.json[\"micro\"][\"to\"] holds a backslash"));
        }
        let micro = compile(&format!("(?<=\\d ){}(?=({})\\b)", from, py::join(&units, "|")))?;
        Ok(Nice { signs, micro, to })
    }

    pub fn text(&self, text: &str) -> String {
        let mut out = String::from(text);
        for (rx, sign) in &self.signs {
            out = rx.sub(&out, |_| sign.clone());
        }
        self.micro.sub(&out, |_| self.to.clone())
    }

    /// `nice(value)` where the value has to be a text.
    pub fn value(&self, value: &Value, what: &str) -> Result<String, Fault> {
        match value {
            Value::Text(t) => Ok(self.text(t)),
            _ => Err(format!("{} is not a text", what)),
        }
    }
}

fn nth(v: &Value, k: usize) -> Option<&Value> {
    match v {
        Value::List(items) if k < items.len() => Some(&items[k]),
        _ => None,
    }
}

/// A length such as "1.6 mm", in mm, rounded to 6 places.
pub fn mm(facts: &Facts, text: &Value) -> Result<f64, Fault> {
    let Value::Text(text) = text else {
        return Err(String::from("a length is not a text"));
    };
    let words = py::words(text);
    if words.len() != 2 {
        return Err(format!("the length {} is not an amount and a unit", text));
    }
    let amount = py::float_of(&words[0])?;
    let Some(unit) = facts.value(&["lengths"])?.get(&words[1]) else {
        return Err(format!("the unit {} is not in viewer.json's lengths", words[1]));
    };
    let Some(n) = pyjson::number(unit) else {
        return Err(format!("the length of {} in viewer.json is not a number", words[1]));
    };
    Ok(py::round_to(amount * n.float(), 6))
}

/// The leading letters of a reference, in capitals: "RV2" gives "RV".
pub fn letters(reference: &str) -> String {
    let mut out = String::new();
    for c in reference.chars() {
        if c.is_ascii_alphabetic() {
            out.push(c);
        } else {
            break;
        }
    }
    py::upper(&out)
}

fn kind_entry(facts: &Facts, word: &str) -> Result<Option<(String, String, String)>, Fault> {
    let Some(v) = facts.value(&["kinds"])?.get(word) else {
        return Ok(None);
    };
    triple(v).map(Some)
}

fn triple(v: &Value) -> Result<(String, String, String), Fault> {
    match (nth(v, 0), nth(v, 1), nth(v, 2)) {
        (Some(Value::Text(a)), Some(Value::Text(b)), Some(Value::Text(c))) => Ok((a.clone(), b.clone(), c.clone())),
        _ => Err(String::from("a kind in viewer.json is not three texts")),
    }
}

/// What a part is, from the letters of its reference and the words of its type's name: its symbol, its name and
/// what it does.
pub fn kind_of(facts: &Facts, reference: &str, name: &str) -> Result<(String, String, String), Fault> {
    let mut word = letters(reference);
    while !word.is_empty() && kind_entry(facts, &word)?.is_none() {
        let n = py::char_count(&word);
        word = py::first_chars(&word, n - 1);
    }
    let (sym, says, does) = match kind_entry(facts, &word)? {
        Some(t) => t,
        None => triple(facts.value(&["other_kind"])?)?,
    };
    let low = py::lower(name);
    let split = compile("[^a-z]")?.split(&low);
    for row in facts.items(&["named", "rows"])? {
        let row_sym = match row.get("sym") {
            Some(v) => v.clone(),
            None => py::text(&sym),
        };
        let row_letters = match row.get("letters") {
            Some(v) => v.clone(),
            None => py::text(&word),
        };
        if !py::same(&row_sym, &py::text(&sym)) || !py::same(&row_letters, &py::text(&word)) {
            continue;
        }
        let Some(Value::Text(w)) = row.get("word") else {
            return Err(String::from("a named row in viewer.json has no word"));
        };
        let whole = match row.get("whole") {
            Some(v) => v.truthy(),
            None => false,
        };
        let hit = if whole { split.contains(w) } else { low.contains(w.as_str()) };
        if hit {
            let Some(told) = row.get("is") else {
                return Err(String::from("a named row in viewer.json has no is"));
            };
            let pick = |k: usize, or: &String| -> String {
                match nth(told, k) {
                    Some(Value::Text(t)) if !t.is_empty() => t.clone(),
                    _ => or.clone(),
                }
            };
            return Ok((pick(0, &sym), pick(1, &says), pick(2, &does)));
        }
    }
    Ok((sym, says, does))
}

/// The simple solid that stands for a part in the 3D view.
pub fn shape_of(facts: &Facts, sym: &str, land: &str, name: &str, height: f64, body: &[f64; 4]) -> Result<String, Fault> {
    let land = py::lower(land);
    let name = py::lower(name);
    let w = body[2] - body[0];
    let d = body[3] - body[1];
    let shape = |k: &str| facts.number(&["shapes", k]);
    let out = if sym == "capacitor" && (land.contains("radial") || name.contains("bulk")) && (w - d).abs() < shape("square_within")? {
        "can"
    } else if land.contains("axial") || (sym == "fuse" && height > shape("glass_fuse_over")?) {
        if sym == "fuse" { "rod-glass" } else { "rod" }
    } else if sym == "varistor" || land.starts_with("disc") {
        "disc"
    } else if sym == "choke" {
        "ring"
    } else if sym == "transformer" {
        "core"
    } else if sym == "coil" {
        if height > shape("drum_over")? { "drum" } else { "chip2" }
    } else if sym == "connector" {
        if land.contains("header") || name.contains("header") { "pins" } else { "terminal" }
    } else if sym == "crystal" {
        "metal"
    } else if sym == "relay" {
        "box"
    } else if (sym == "transistor" || sym == "chip" || sym == "diode") && height <= shape("case_at_most")? {
        "case"
    } else if sym == "chip" {
        "module"
    } else if sym == "capacitor" && height > shape("film_over")? {
        "film"
    } else if sym == "resistor" || sym == "capacitor" || sym == "led" || sym == "thermistor" || sym == "fuse" {
        "chip2"
    } else {
        "box"
    };
    Ok(String::from(out))
}

// ---- the board as its log of edits leaves it

pub struct Drawn {
    pub places: Vec<(String, (Value, Value, i64))>,
    pub copper: Vec<(String, String, Value)>,
    pub parts: Vec<(String, Value)>,
    pub w: Value,
    pub h: Value,
}

fn int_value(v: &Value) -> Result<i64, Fault> {
    match v {
        Value::Int(t) => match t.parse::<i64>() {
            Ok(n) => Ok(n),
            Err(_) => Err(format!("the whole number {} is too large", t)),
        },
        Value::Float(x) => Ok(py::trunc(*x)),
        Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
        Value::Text(t) => Ok(py::int_of(t)? as i64),
        _ => Err(String::from("a turn is not a number")),
    }
}

fn key_text(v: Option<&Value>, what: &str) -> Result<String, Fault> {
    match v {
        Some(Value::Text(t)) => Ok(t.clone()),
        _ => Err(format!("an edit's {} is not a name", what)),
    }
}

fn put_pair<T>(list: &mut Vec<(String, T)>, key: &str, value: T) {
    for entry in list.iter_mut() {
        if entry.0.as_str() == key {
            entry.1 = value;
            return;
        }
    }
    list.push((String::from(key), value));
}

fn find<'a, T>(list: &'a [(String, T)], key: &str) -> Option<&'a T> {
    for (k, v) in list {
        if k.as_str() == key {
            return Some(v);
        }
    }
    None
}

/// The board after every edit: where parts stand, and the copper in the order in which it was drawn.
pub fn replay(edits: Vec<Value>) -> Result<Drawn, Fault> {
    let mut board = Drawn { places: Vec::new(), copper: Vec::new(), parts: Vec::new(), w: py::int(0), h: py::int(0) };
    let mut made = 0;
    let mut todo: Vec<Value> = edits;
    todo.reverse();
    while let Some(edit) = todo.pop() {
        let tool = key_text(edit.get("tool"), "tool")?;
        let Some(args) = edit.get("args") else {
            return Err(String::from("an edit has no args"));
        };
        match tool.as_str() {
            "edits" => {
                let inner = items_of(get(args, "edits").unwrap_or(&Value::Null), "an edits edit's edits")?;
                let mut k = inner.len();
                while k > 0 {
                    k -= 1;
                    todo.push(inner[k].clone());
                }
            }
            "new_board" => {
                board.w = get_or(args, "width", Value::Null);
                board.h = get_or(args, "height", Value::Null);
                board.places = Vec::new();
                board.copper = Vec::new();
                board.parts = Vec::new();
            }
            "add_part" => {
                let name = key_text(args.get("name"), "name")?;
                let pins = match args.get("pins") {
                    Some(Value::Object(f)) => Value::Object(f.clone()),
                    _ => return Err(format!("the add_part of {} has no pins", name)),
                };
                let part = pyjson::object(vec![
                    ("type", get_or(args, "device", Value::Null)),
                    ("value", get_or(args, "value", py::text(""))),
                    ("pins", pins),
                ]);
                put_pair(&mut board.parts, &name, part);
            }
            "connect" => {
                let part = key_text(args.get("part"), "part")?;
                let pin = key_text(args.get("pin"), "pin")?;
                let net = get_or(args, "net", Value::Null);
                let mut done = false;
                for entry in board.parts.iter_mut() {
                    if entry.0 == part {
                        if let Value::Object(fields) = &mut entry.1 {
                            for f in fields.iter_mut() {
                                if f.0.as_str() == "pins" {
                                    f.1.put(&pin, net.clone());
                                    done = true;
                                }
                            }
                        }
                    }
                }
                if !done {
                    return Err(format!("the board's log connects {}, which it never added", part));
                }
            }
            "place_part" => {
                let part = key_text(args.get("part"), "part")?;
                let turn = match args.get("turn") {
                    Some(v) => int_value(v)?,
                    None => 0,
                };
                put_pair(&mut board.places, &part, (get_or(args, "x", Value::Null), get_or(args, "y", Value::Null), turn));
            }
            "add_plate" | "add_track" | "add_via" => {
                made += 1;
                let kind = py::after_chars(&tool, 4);
                board.copper.push((kind.clone(), format!("{}{}", kind, made), args.clone()));
            }
            "remove" => {
                let id = match args.get("id") {
                    Some(Value::Text(t)) => t.clone(),
                    _ => String::new(),
                };
                let mut kept = Vec::new();
                for p in board.places {
                    if p.0 != id {
                        kept.push(p);
                    }
                }
                board.places = kept;
                let mut copper = Vec::new();
                for c in board.copper {
                    if c.1 != id {
                        copper.push(c);
                    }
                }
                board.copper = copper;
            }
            _ => {}
        }
    }
    Ok(board)
}

/// The turn that drawing/src/design.rs makes: anticlockwise, with y pointing down.
pub fn turn(x: f64, y: f64, degrees: i64) -> (f64, f64) {
    let (mut x, mut y) = (x, y);
    let mut k = 0;
    let quarters = py::floor_mod(py::floor_div(degrees, 90), 4);
    while k < quarters {
        let old = x;
        x = y;
        y = -old;
        k += 1;
    }
    (py::round_to(x, 6) + 0.0, py::round_to(y, 6) + 0.0)
}

// ---- the stations

#[derive(Clone)]
pub struct Row {
    station: String,
    on: Value,
    what: Value,
    value: Value,
    limit: Value,
    unit: String,
    sense: Value,
    holds: Value,
    share: Value,
    note: Value,
    mark: Value,
    src: String,
}

impl Row {
    fn json(&self) -> Value {
        pyjson::object(vec![
            ("station", py::text(&self.station)),
            ("on", self.on.clone()),
            ("what", self.what.clone()),
            ("value", self.value.clone()),
            ("limit", self.limit.clone()),
            ("unit", py::text(&self.unit)),
            ("sense", self.sense.clone()),
            ("holds", self.holds.clone()),
            ("share", self.share.clone()),
            ("note", self.note.clone()),
            ("mark", self.mark.clone()),
            ("src", py::text(&self.src)),
        ])
    }
}

/// A figure to add: what Findings.add takes.
pub struct Figure {
    pub on: Value,
    pub what: Value,
    pub value: Value,
    pub limit: Value,
    pub unit: Value,
    pub sense: Value,
    pub holds: Value,
    pub note: Value,
    pub mark: Value,
    pub src: String,
}

impl Figure {
    fn new(on: Value, what: Value, value: Value, limit: Value, unit: &str, src: &str) -> Figure {
        Figure {
            on,
            what,
            value,
            limit,
            unit: py::text(unit),
            sense: py::text("at most"),
            holds: Value::Null,
            note: py::text(""),
            mark: py::text(""),
            src: String::from(src),
        }
    }

    fn note(mut self, note: &str) -> Figure {
        self.note = py::text(note);
        self
    }

    fn at_least(mut self) -> Figure {
        self.sense = py::text("at least");
        self
    }
}

pub struct Findings {
    parts: Vec<String>,
    nets: Vec<String>,
    pub rows: Vec<Row>,
}

impl Findings {
    fn add(&mut self, nice: &Nice, station: &str, f: Figure) -> Result<(), Fault> {
        let value = py::number(&f.value)?;
        let limit = if let Value::Null = f.limit { Value::Null } else { py::number(&f.limit)? };
        let at_most = match &f.sense {
            Value::Text(t) => t.as_str() == "at most",
            _ => false,
        };
        let mut holds = f.holds.clone();
        let has_limit = !matches!(limit, Value::Null);
        if has_limit {
            if let Value::Null = holds {
                let (v, l) = (py::float_of_value(&value), py::float_of_value(&limit));
                holds = Value::Bool(if at_most { v <= l } else { v >= l });
            }
        }
        let unit_text = match &f.unit {
            Value::Text(t) => t.clone(),
            _ => return Err(String::from("a figure's unit is not a text")),
        };
        let mut share = Value::Null;
        if has_limit {
            let (top, low) = if at_most { (&value, &limit) } else { (&limit, &value) };
            let (t, l) = (py::float_of_value(top), py::float_of_value(low));
            share = if l > 0.0 && t >= 0.0 {
                Value::Float(py::round_to(t / l, 4))
            } else if holds.truthy() {
                py::int(0)
            } else {
                py::int(1)
            };
            // All of them, none of them, three of something: such a check holds or it doesn't, and "100 % of its
            // limit" would look like a near miss.
            let lf = py::float_of_value(&limit);
            let whole = match &limit {
                Value::Int(_) => true,
                _ => lf == lf.trunc(),
            };
            let at_least = match &f.sense {
                Value::Text(t) => t.as_str() == "at least",
                _ => false,
            };
            if holds.truthy() && (lf == 0.0 || (at_least && ((lf == 100.0 && unit_text.as_str() == "%") || (unit_text.is_empty() && whole)))) {
                share = Value::Null;
            }
        }
        let on = match &f.on {
            Value::List(items) if !items.is_empty() => Value::List(items.clone()),
            Value::Text(t) if !t.is_empty() => {
                let mut chars = Vec::new();
                for c in t.chars() {
                    chars.push(Value::Text(c.to_string()));
                }
                Value::List(chars)
            }
            Value::List(_) | Value::Text(_) | Value::Null => Value::List(vec![py::text("device")]),
            _ => return Err(String::from("a figure's on is not a list")),
        };
        let unit = if unit_text.is_empty() { String::new() } else { py::after_chars(&nice.text(&format!("1 {}", unit_text)), 2) };
        let row = Row {
            station: String::from(station),
            on,
            what: f.what,
            value,
            limit,
            unit,
            sense: f.sense,
            holds,
            share,
            note: f.note,
            mark: f.mark,
            src: f.src,
        };
        for old in &self.rows {
            if old.station == row.station
                && py::same(&old.on, &row.on)
                && py::same(&old.what, &row.what)
                && py::same(&old.value, &row.value)
                && py::same(&old.limit, &row.limit)
                && old.unit == row.unit
            {
                return Ok(());
            }
        }
        self.rows.push(row);
        Ok(())
    }

    fn known(&self, refs: &[String]) -> Value {
        let mut out = Vec::new();
        for r in refs {
            if self.parts.contains(r) {
                out.push(py::text(&format!("part:{}", r)));
            }
        }
        Value::List(out)
    }

    fn known_one(&self, r: &Option<String>) -> Value {
        match r {
            Some(r) => self.known(&[r.clone()]),
            None => Value::List(Vec::new()),
        }
    }
}

/// verdicts.txt, cut at its headings. What stands after the last station is the carry's own summary.
pub fn sections(facts: &Facts, text: &str) -> Result<Vec<(String, Vec<String>)>, Fault> {
    let head = facts.text(&["figures", "heading"])?;
    let end = compile(&facts.text(&["figures", "end"])?)?;
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut name: Option<String> = None;
    for line in pyjson::splitlines(text) {
        if line.starts_with(head.as_str()) {
            let n = py::strip(&py::after_chars(&line, py::char_count(&head)));
            put_pair(&mut out, &n, Vec::new());
            name = Some(n);
        } else if name.as_ref().map(|n| !n.is_empty()).unwrap_or(false) && end.match_at_start(&line).is_some() {
            name = None;
        } else if let Some(n) = &name {
            for entry in out.iter_mut() {
                if entry.0 == *n {
                    entry.1.push(py::rstrip(&line));
                }
            }
        }
    }
    let mut kept = Vec::new();
    for (k, lines) in out {
        let mut some = Vec::new();
        for l in lines {
            if !py::strip(&l).is_empty() {
                some.push(l);
            }
        }
        kept.push((k, some));
    }
    Ok(kept)
}

/// How bad a verdict is: `{"not run": 0, "pass": 1, "fail": 2}.get(verdict, 0)`.
fn rank(verdict: &Value) -> u8 {
    match verdict {
        Value::Text(t) if t.as_str() == "pass" => 1,
        Value::Text(t) if t.as_str() == "fail" => 2,
        _ => 0,
    }
}

fn verdict_of(facts: &Facts, lines: &[String]) -> Result<String, Fault> {
    let rx = compile(&facts.text(&["figures", "verdict"])?)?;
    let mut words = Vec::new();
    for l in lines {
        if let Some(m) = rx.search(l) {
            if !l.starts_with("  ") {
                words.push(m.text(0));
            }
        }
    }
    Ok(String::from(if words.iter().any(|w| w.as_str() == "FAIL") {
        "fail"
    } else if !words.is_empty() {
        "pass"
    } else {
        "not run"
    }))
}

fn line_after(facts: &Facts, lines: &[String]) -> Result<String, Fault> {
    let rx = compile(&facts.text(&["figures", "said"])?)?;
    for l in lines {
        if let Some(m) = rx.match_at_start(l) {
            if let Some(g) = m.group(2) {
                if !g.is_empty() {
                    let said = py::rstrip_chars(g, ".");
                    if said.is_empty() {
                        return Err(format!("the verdict line {} says nothing after its verdict", l));
                    }
                    return Ok(format!("{}.", py::first_upper(&said)));
                }
            }
        }
    }
    Ok(String::new())
}

/// A station of the page: what it asks, its verdict, what it says, its lines of verdicts.txt.
#[derive(Clone)]
struct Station {
    station: String,
    asks: Value,
    verdict: Value,
    says: Value,
    lines: Vec<String>,
    odd: Option<Value>,
}

impl Station {
    fn new(name: &str, asks: Value) -> Station {
        Station { station: String::from(name), asks, verdict: py::text("not run"), says: py::text(""), lines: Vec::new(), odd: None }
    }

    fn json(&self) -> Value {
        let mut v = pyjson::object(vec![
            ("station", py::text(&self.station)),
            ("asks", self.asks.clone()),
            ("verdict", self.verdict.clone()),
            ("says", self.says.clone()),
            ("lines", texts_value(&self.lines)),
        ]);
        if let Some(odd) = &self.odd {
            v.put("odd", odd.clone());
        }
        v
    }
}

fn station_at(stations: &[(String, Station)], name: &str) -> Option<usize> {
    let mut k = 0;
    while k < stations.len() {
        if stations[k].0.as_str() == name {
            return Some(k);
        }
        k += 1;
    }
    None
}

fn setdefault(stations: &mut Vec<(String, Station)>, name: &str, asks: Value) -> usize {
    match station_at(stations, name) {
        Some(k) => k,
        None => {
            stations.push((String::from(name), Station::new(name, asks)));
            stations.len() - 1
        }
    }
}

/// What the parts are, for reading the stations.
pub struct PartFacts {
    pub reference: String,
    pub sym: String,
    pub what: String,
    pub pins: Vec<(Value, Value)>,
}

fn row_text(row: &Value, key: &str) -> Result<String, Fault> {
    text_at(row, key, "a figure of viewer.json")
}

/// A limit that the device file states, such as rules.island, as an amount and a unit.
fn limit_of(device: &Value, key: &str) -> Result<Option<(String, String)>, Fault> {
    let mut here: Option<&Value> = Some(device);
    for step in py::split_on(key, ".") {
        here = match here {
            Some(v @ Value::Object(_)) => v.get(&step),
            _ => None,
        };
    }
    let Some(v) = here else {
        return Ok(None);
    };
    if !v.truthy() {
        return Ok(None);
    }
    let amount = match v {
        Value::List(items) => &items[0],
        _ => v,
    };
    let Value::Text(amount) = amount else {
        return Err(format!("the limit {} is not a text", key));
    };
    let words = py::words(amount);
    if words.len() < 2 {
        return Err(format!("the limit {} has no unit", key));
    }
    Ok(Some((words[0].clone(), words[1].clone())))
}

fn max_first<T>(hits: &[(f64, T)]) -> usize {
    let mut best = 0;
    let mut k = 1;
    while k < hits.len() {
        if hits[k].0 > hits[best].0 {
            best = k;
        }
        k += 1;
    }
    best
}

pub struct Read {
    pub stations: Vec<Value>,
    pub findings: Vec<Value>,
    pub widths: Vec<(String, Value)>,
}

#[allow(clippy::too_many_arguments)]
pub fn read_stations<W: World>(
    facts: &Facts,
    nice: &Nice,
    world: &mut W,
    inputs: &mut Inputs,
    device: &Value,
    results: &str,
    parts: &[PartFacts],
    nets: &[(String, Value)],
    asks: &[(String, Value)],
) -> Result<Read, Fault> {
    let mut found = Findings { parts: Vec::new(), nets: Vec::new(), rows: Vec::new() };
    for p in parts {
        found.parts.push(p.reference.clone());
    }
    for (n, _) in nets {
        found.nets.push(n.clone());
    }
    let verdicts_name = facts.text(&["verdicts"])?;
    let path = join(results, &verdicts_name);
    let cut = if world.exists(&path) { sections(facts, &inputs.text(world, &path)?)? } else { Vec::new() };
    let mut stations: Vec<(String, Station)> = Vec::new();
    for (name, ask) in asks {
        put_pair(&mut stations, name, Station::new(name, ask.clone()));
    }

    let role_is = |v: &Value, roles: &[&str]| -> bool {
        match v {
            Value::Text(t) => roles.contains(&t.as_str()),
            _ => false,
        }
    };
    let mut live: Vec<Value> = Vec::new();
    for (n, kind) in nets {
        if py::same(kind, &py::text("live")) {
            live.push(py::text(n));
        }
    }
    let is_live = |net: &Value| live.iter().any(|l| py::same(l, net));
    let mut mains: Vec<String> = Vec::new();
    for p in parts {
        if p.sym.as_str() == "connector" && p.pins.iter().any(|(role, _)| role_is(role, &["power_out"])) {
            let mut on_live = false;
            for q in parts {
                if q.reference == p.reference {
                    for (_, net) in &q.pins {
                        if is_live(net) {
                            on_live = true;
                        }
                    }
                }
            }
            if on_live {
                mains.push(p.reference.clone());
            }
        }
    }
    let mut at_mains = match found.known(&mains) {
        Value::List(items) => items,
        _ => Vec::new(),
    };
    for p in parts {
        if mains.contains(&p.reference) {
            for (_, net) in &p.pins {
                if is_live(net) {
                    at_mains.push(py::text(&format!("net:{}", py::str_of(net))));
                }
            }
        }
    }
    let at_mains = Value::List(at_mains);
    let brains_word = facts.text(&["brains"])?;
    let mut brains = Vec::new();
    let mut cores = Vec::new();
    for p in parts {
        if p.what == brains_word {
            brains.push(p.reference.clone());
        }
        if p.sym.as_str() == "transformer" {
            cores.push(p.reference.clone());
        }
    }
    let device_only = Value::List(vec![py::text("device")]);
    let src = verdicts_name.clone();

    for (name, lines) in &cut {
        let base = if station_at(&stations, name).is_some() || !name.contains('-') {
            name.clone()
        } else {
            py::split_on(name, "-")[0].clone()
        };
        let merged = match station_at(&stations, &base) {
            Some(k) => base != *name && !stations[k].1.lines.is_empty(),
            None => false,
        };
        let k = if merged {
            let k = station_at(&stations, &base).unwrap_or(0);
            for l in lines {
                stations[k].1.lines.push(l.clone());
            }
            if verdict_of(facts, lines)?.as_str() == "fail" {
                stations[k].1.verdict = py::text("fail");
            }
            k
        } else {
            let k = setdefault(&mut stations, name, py::text(""));
            stations[k].1.verdict = py::text(&verdict_of(facts, lines)?);
            stations[k].1.says = py::text(&line_after(facts, lines)?);
            stations[k].1.lines = lines.clone();
            k
        };
        let place = stations[k].1.station.clone();
        let text = py::join(lines, "\n");

        // "<what> is 6.075 mm, and has to be 6.000"
        for m in compile_lines(&facts.text(&["figures", "has_to_be"])?)?.find_all(&text) {
            let what = py::first_upper(&group_text(&m, 1)?);
            found.add(nice, &place, Figure::new(device_only.clone(), py::text(&what), group_value(&m, 2), group_value(&m, 4), &group_text(&m, 3)?, &src).at_least())?;
        }

        let heat = facts.value(&["figures", "heat"])?;
        let heat_station = row_text(heat, "station")?;
        if place == heat_station && *name == heat_station {
            let case_rx = compile(&row_text(heat, "case")?)?;
            let part_rx = compile(&row_text(heat, "part")?)?;
            let board_rx = compile(&row_text(heat, "board")?)?;
            // (degrees, as written, at most, watts, case) for each part, and " board" for the board.
            let mut rows: Vec<(String, Vec<(f64, String, Option<String>, String, String)>)> = Vec::new();
            let mut case = String::new();
            for l in lines {
                if let Some(m) = case_rx.match_at_start(l) {
                    case = group_text(&m, 1)?;
                }
                if let Some(m) = part_rx.match_at_start(l) {
                    let r = group_text(&m, 1)?;
                    let entry = (py::float_of(&group_text(&m, 3)?)?, group_text(&m, 3)?, group(&m, 4), group_text(&m, 2)?, case.clone());
                    push_row(&mut rows, &r, entry);
                }
                if let Some(m) = board_rx.search(l) {
                    let entry = (py::float_of(&group_text(&m, 1)?)?, group_text(&m, 1)?, None, String::new(), case.clone());
                    push_row(&mut rows, " board", entry);
                }
            }
            for (r, mut cases) in rows {
                cases.sort_by(|a, b| (-a.0).partial_cmp(&(-b.0)).unwrap_or(std::cmp::Ordering::Equal));
                let worst = cases[0].clone();
                let mut note = if !worst.3.is_empty() { py::format(&row_text(heat, "goes_in")?, &[Some(worst.3.clone())])? } else { String::new() };
                if !worst.4.is_empty() {
                    note.push_str(&py::format(&row_text(heat, "with")?, &[Some(worst.4.clone())])?);
                }
                for other in &cases[1..] {
                    note.push_str(&py::format(&row_text(heat, "other")?, &[Some(other.4.clone()), Some(other.1.clone())])?);
                }
                let note = py::strip(&note);
                let unit = row_text(heat, "unit")?;
                if r.as_str() == " board" {
                    let most = match limit_of(device, &row_text(heat, "board_key")?)? {
                        Some((amount, _)) => py::text(&amount),
                        None => Value::Null,
                    };
                    found.add(nice, &place, Figure::new(device_only.clone(), get_or(heat, "board_what", Value::Null), py::text(&worst.1), most, &unit, &src).note(&note))?;
                } else if found.parts.contains(&r) {
                    let limit = match &worst.2 {
                        Some(t) => py::text(t),
                        None => Value::Null,
                    };
                    let on = Value::List(vec![py::text(&format!("part:{}", r))]);
                    found.add(nice, &place, Figure::new(on, get_or(heat, "part_what", Value::Null), py::text(&worst.1), limit, &unit, &src).note(&note))?;
                }
            }
        }

        let stands = facts.value(&["figures", "stands"])?;
        for m in compile_lines(&row_text(stands, "pattern")?)?.find_all(&text) {
            let g = m.groups();
            if g.len() != 6 {
                return Err(String::from("the stands pattern of viewer.json does not take six groups"));
            }
            let unit = match &g[5] {
                Some(u) => u.clone(),
                None => return Err(String::from("the stands pattern took no unit")),
            };
            let what = match facts.value(&["by_unit"])?.get(&unit) {
                Some(v) => v.clone(),
                None => facts.value(&["by_unit_else"])?.clone(),
            };
            let note = py::format(&row_text(stands, "note")?, &g)?;
            let value = match &g[3] {
                Some(v) => py::text(v),
                None => Value::Null,
            };
            let most = match &g[4] {
                Some(v) => py::text(v),
                None => Value::Null,
            };
            found.add(nice, &place, Figure::new(found.known_one(&g[2]), what, value, most, &unit, &src).note(&note))?;
        }
        let laws = facts.value(&["figures", "laws"])?;
        for row in items_of(get(laws, "rows").unwrap_or(&Value::Null), "viewer.json's laws rows")? {
            let rx = compile(&row_text(row, "pattern")?)?;
            let mut hits = Vec::new();
            for m in rx.find_all(&text) {
                hits.push((py::float_of(&group_text(&m, 1)?)?, m));
            }
            let key = row_text(row, "key")?;
            if hits.is_empty() {
                continue;
            }
            let Some((most, _)) = limit_of(device, &key)? else {
                continue;
            };
            let m = &hits[max_first(&hits)].1;
            let r = if rx.groups() > 1 { group(m, 2) } else { None };
            let on = match &r {
                Some(t) if !t.is_empty() => found.known_one(&r),
                _ => device_only.clone(),
            };
            found.add(nice, &place, Figure::new(on, get_or(row, "what", Value::Null), group_value(m, 1), py::text(&most), &row_text(laws, "unit")?, &src).note(&row_text(laws, "note")?))?;
        }
        for which in ["distortion", "lives"] {
            let row = facts.value(&["figures", which])?;
            if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&text) {
                found.add(nice, &place, Figure::new(at_mains.clone(), get_or(row, "what", Value::Null), group_value(&m, 1), group_value(&m, 2), &row_text(row, "unit")?, &src).note(&row_text(row, "note")?))?;
            }
        }
        let row = facts.value(&["figures", "sent"])?;
        if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&text) {
            let note = py::format(&row_text(row, "note")?, &m.groups())?;
            found.add(nice, &place, Figure::new(at_mains.clone(), get_or(row, "what", Value::Null), group_value(&m, 1), Value::Null, &row_text(row, "unit")?, &src).note(&note))?;
        }

        let trip = facts.value(&["figures", "trip"])?;
        let trip_station = row_text(trip, "station")?;
        if place == trip_station && *name == trip_station {
            let row = get(trip, "islands").unwrap_or(&Value::Null);
            if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&text) {
                let note = py::format(&row_text(row, "note")?, &m.groups())?;
                found.add(nice, &place, Figure::new(at_mains.clone(), get_or(row, "what", Value::Null), group_value(&m, 2), group_value(&m, 3), &row_text(row, "unit")?, &src).note(&note))?;
            }
            let row = get(trip, "distortion").unwrap_or(&Value::Null);
            if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&text) {
                if let Some((most, _)) = limit_of(device, &row_text(row, "key")?)? {
                    found.add(nice, &place, Figure::new(at_mains.clone(), get_or(row, "what", Value::Null), group_value(&m, 1), py::text(&most), &row_text(row, "unit")?, &src))?;
                }
            }
            let groups = get(trip, "groups").unwrap_or(&Value::Null);
            for pair in items_of(get(groups, "rows").unwrap_or(&Value::Null), "viewer.json's trip groups rows")? {
                let (Some(Value::Text(g)), Some(Value::Text(key))) = (nth(pair, 0), nth(pair, 1)) else {
                    return Err(String::from("a trip group in viewer.json is not a group and a key"));
                };
                let rx = compile(&py::replace(&row_text(groups, "pattern")?, "{group}", g))?;
                let m = rx.search(&text);
                let most = limit_of(device, key)?;
                if let (Some(m), Some((amount, unit))) = (m, most) {
                    let most_ms = py::float_of(&amount)? * (if unit.as_str() == "s" { 1000.0 } else { 1.0 });
                    let note = py::format(&row_text(groups, "note")?, &m.groups())?;
                    let what = py::replace(&row_text(groups, "what")?, "{group}", g);
                    found.add(nice, &place, Figure::new(at_mains.clone(), py::text(&what), group_value(&m, 2), Value::Float(most_ms), &row_text(groups, "unit")?, &src).note(&note))?;
                }
            }
            let row = get(trip, "tick").unwrap_or(&Value::Null);
            if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&text) {
                let busy = limit_of(device, &row_text(row, "busy")?)?;
                let tick = limit_of(device, &row_text(row, "tick")?)?;
                if let (Some((b, _)), Some((t, _))) = (busy, tick) {
                    let most = py::float_of(&t)? * py::float_of(&b)? / 100.0;
                    found.add(nice, &place, Figure::new(found.known(&brains), get_or(row, "what", Value::Null), group_value(&m, 1), Value::Float(most), &row_text(row, "unit")?, &src))?;
                }
            }
        }

        let firmware = facts.value(&["figures", "firmware"])?;
        let firmware_station = row_text(firmware, "station")?;
        if place == firmware_station && *name == firmware_station {
            let row = get(firmware, "tick").unwrap_or(&Value::Null);
            if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&text) {
                found.add(nice, &place, Figure::new(found.known(&brains), get_or(row, "what", Value::Null), group_value(&m, 1), group_value(&m, 2), &row_text(row, "unit")?, &src))?;
            }
            let row = get(firmware, "wait").unwrap_or(&Value::Null);
            if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&text) {
                if let Some((most, _)) = limit_of(device, &row_text(row, "key")?)? {
                    found.add(nice, &place, Figure::new(found.known(&brains), get_or(row, "what", Value::Null), group_value(&m, 1), py::text(&most), &row_text(row, "unit")?, &src).at_least())?;
                }
            }
            let row = get(firmware, "faults").unwrap_or(&Value::Null);
            let mut hits = Vec::new();
            for m in compile_lines(&row_text(row, "pattern")?)?.find_all(&text) {
                hits.push((py::float_of(&group_text(&m, 2)?)?, m));
            }
            if !hits.is_empty() {
                let m = &hits[max_first(&hits)].1;
                let template = py::replace(&row_text(row, "note")?, "{n}", &format!("{}", hits.len()));
                let note = py::format(&template, &[Some(py::strip(&group_text(m, 1)?))])?;
                found.add(nice, &place, Figure::new(found.known(&cores), get_or(row, "what", Value::Null), group_value(m, 2), group_value(m, 3), &row_text(row, "unit")?, &src).note(&note))?;
            }
            let row = get(firmware, "stacks").unwrap_or(&Value::Null);
            let mut hits = Vec::new();
            for m in compile(&row_text(row, "pattern")?)?.find_all(&text) {
                let used = py::int_of(&group_text(&m, 2)?)?;
                let all = py::int_of(&group_text(&m, 3)?)?;
                if all == 0 {
                    return Err(String::from("division by zero: a stack of 0 bytes"));
                }
                hits.push(((used as f64) / (all as f64), m));
            }
            if !hits.is_empty() {
                let m = &hits[max_first(&hits)].1;
                let what = py::format(&row_text(row, "what")?, &[group(m, 1)])?;
                let mut figure = Figure::new(found.known(&brains), py::text(&what), group_value(m, 2), group_value(m, 3), &row_text(row, "unit")?, &src);
                figure.note = get_or(row, "note", Value::Null);
                found.add(nice, &place, figure)?;
            }
        }
    }

    let mut notes: Vec<(String, Value)> = Vec::new();
    let widths = facts.value(&["figures", "widths"])?;
    let widths_station = row_text(widths, "station")?;
    let widths_rx = compile(&row_text(widths, "pattern")?)?;
    if let Some(board_lines) = find(&cut, &widths_station) {
        for l in board_lines {
            if let Some(m) = widths_rx.match_at_start(l) {
                let words = py::words(&group_text(&m, 1)?);
                let mut fresh: Vec<(String, Value)> = Vec::new();
                let mut k = 0;
                while k + 1 < words.len() {
                    if found.nets.contains(&words[k]) {
                        put_pair(&mut fresh, &words[k], py::number(&py::text(&words[k + 1]))?);
                    }
                    k += 2;
                }
                notes = fresh;
            }
        }
    }

    // A sentence of our own where the verdict's line says little.
    for row in facts.items(&["figures", "says"])? {
        let name = row_text(row, "station")?;
        if let (Some(k), Some(lines)) = (station_at(&stations, &name), find(&cut, &name)) {
            if let Some(m) = compile(&row_text(row, "pattern")?)?.search(&py::join(lines, "\n")) {
                stations[k].1.says = py::text(&py::format(&row_text(row, "words")?, &m.groups())?);
            }
        }
    }
    let checks = facts.value(&["figures", "checks"])?;
    let checks_station = row_text(checks, "station")?;
    if let Some(lines) = find(&cut, &checks_station) {
        let rx = compile(&row_text(checks, "pattern")?)?;
        let not_a_run = row_text(checks, "not_a_run")?;
        let mut held = Vec::new();
        for l in lines {
            if rx.search(l).is_some() {
                held.push(l.clone());
            }
        }
        let mut runs: Vec<String> = Vec::new();
        for l in &held {
            let w = py::words(l);
            if w.is_empty() {
                return Err(String::from("a held line is empty"));
            }
            if w[0] != not_a_run && !runs.contains(&w[0]) {
                runs.push(w[0].clone());
            }
        }
        let Some(k) = station_at(&stations, &checks_station) else {
            return Err(format!("no station {}", checks_station));
        };
        if py::same(&stations[k].1.verdict, &py::text("pass")) && !held.is_empty() {
            let words = py::format(&row_text(checks, "words")?, &[Some(format!("{}", held.len())), Some(format!("{}", runs.len()))])?;
            stations[k].1.says = py::text(&words);
        }
    }

    let findings_name = facts.text(&["findings"])?;
    let extra = join(results, &findings_name);
    if world.exists(&extra) {
        let loaded = loads(&inputs.text(world, &extra)?, &findings_name)?;
        let Some(list) = loaded.get("stations") else {
            return Err(format!("{} has no stations", findings_name));
        };
        for new in items_of(list, "findings.json's stations")? {
            let name = text_at(new, "station", "a station of findings.json")?;
            let k = setdefault(&mut stations, &name, get_or(new, "asks", py::text("")));
            let Some(verdict) = new.get("verdict") else {
                return Err(format!("station {} of findings.json has no verdict", name));
            };
            // findings.json's verdict replaces ours when it is as bad or worse (page_safe::takes proves the order).
            if page_safe::takes(rank(&stations[k].1.verdict), rank(verdict)) {
                stations[k].1.verdict = verdict.clone();
            }
            if let Some(says) = new.get("says") {
                if says.truthy() {
                    stations[k].1.says = says.clone();
                }
            }
            if let Some(Value::List(figures)) = new.get("findings") {
                for f in figures {
                    let on = match f.get("on") {
                        Some(v) if v.truthy() => v.clone(),
                        _ => device_only.clone(),
                    };
                    let Some(what) = f.get("what") else {
                        return Err(format!("a finding of {} has no what", name));
                    };
                    let Some(value) = f.get("value") else {
                        return Err(format!("a finding of {} has no value", name));
                    };
                    let figure = Figure {
                        on,
                        what: what.clone(),
                        value: value.clone(),
                        limit: get_or(f, "limit", Value::Null),
                        unit: get_or(f, "unit", py::text("")),
                        sense: get_or(f, "sense", py::text("at most")),
                        holds: get_or(f, "holds", Value::Null),
                        note: get_or(f, "note", py::text("")),
                        mark: get_or(f, "mark", py::text("")),
                        src: findings_name.clone(),
                    };
                    found.add(nice, &name, figure)?;
                }
            }
        }
    }

    let mut rows = found.rows.clone();
    let key = |r: &Row| -> (bool, f64) {
        let not_false = !matches!(r.holds, Value::Bool(false));
        let share = match &r.share {
            Value::Null => -1.0,
            v => py::float_of_value(v),
        };
        (not_false, -share)
    };
    rows.sort_by(|a, b| {
        let (ka, kb) = (key(a), key(b));
        match ka.0.cmp(&kb.0) {
            std::cmp::Ordering::Equal => ka.1.partial_cmp(&kb.1).unwrap_or(std::cmp::Ordering::Equal),
            other => other,
        }
    });
    let odd = facts.value(&["odd"])?.clone();
    for (_, station) in stations.iter_mut() {
        let failed = rows.iter().any(|f| f.station == station.station && matches!(f.holds, Value::Bool(false)));
        if failed && py::same(&station.verdict, &py::text("pass")) {
            station.odd = Some(odd.clone());
        }
    }
    let mut out_stations = Vec::new();
    for (_, s) in &stations {
        out_stations.push(s.json());
    }
    let mut out_rows = Vec::new();
    for r in &rows {
        out_rows.push(r.json());
    }
    Ok(Read { stations: out_stations, findings: out_rows, widths: notes })
}

fn push_row<T>(rows: &mut Vec<(String, Vec<T>)>, key: &str, entry: T) {
    for r in rows.iter_mut() {
        if r.0.as_str() == key {
            r.1.push(entry);
            return;
        }
    }
    rows.push((String::from(key), vec![entry]));
}

pub fn loads(text: &str, named: &str) -> Result<Value, Fault> {
    match pyjson::loads(text) {
        Ok(v) => Ok(v),
        Err(fault) => Err(format!("{} can't be read: {}", named, fault.text())),
    }
}

// ---- the whole model

/// What each station asks, from the table in twin/README.md, and the stations' order.
pub fn asks_of<W: World>(facts: &Facts, world: &mut W, inputs: &mut Inputs, root: &str) -> Result<Vec<(String, Value)>, Fault> {
    let readme = facts.text(&["twin", "readme"])?;
    let table = compile(&facts.text(&["twin", "table"])?)?;
    let path = join(root, &readme);
    let mut out: Vec<(String, Value)> = Vec::new();
    if world.exists(&path) {
        let text = pyjson::text::universal(&utf8(world.read(&path)?, &readme)?);
        for line in pyjson::splitlines(&text) {
            if let Some(m) = table.match_at_start(&line) {
                let key = group_text(&m, 1)?;
                if find(&out, &key).is_none() {
                    out.push((key, py::text(&py::strip(&group_text(&m, 2)?))));
                }
            }
        }
    }
    if (out.len() as i64) < facts.whole(&["twin", "least"])? {
        out = Vec::new();
        for (k, v) in facts.fields(&["stations"])? {
            if k.as_str() != "about" {
                out.push((k.clone(), v.clone()));
            }
        }
    }
    let mut text = String::new();
    py::dumps_unicode(&Value::Object(out.clone()), &mut text);
    inputs.note(&facts.text(&["twin", "named"])?, &text);
    Ok(out)
}

pub fn utf8(bytes: Vec<u8>, named: &str) -> Result<String, Fault> {
    match String::from_utf8(bytes) {
        Ok(t) => Ok(t),
        Err(_) => Err(format!("{} is not UTF-8", named)),
    }
}

/// A part as the model keeps it until it is written out.
struct Made {
    reference: String,
    fields: Vec<(String, Value)>,
    sheet: sheet::Part,
    land: String,
    body: [f64; 4],
    pin_numbers: Vec<Vec<Value>>,
}

/// The page's model of a device, from its file, its results, the schematic's hints and the specification.
pub fn build<W: World>(facts: &Facts, world: &mut W, inputs: &mut Inputs, device_path: &str, results: &str, sheets: &str, root: &str) -> Result<Value, Fault> {
    let nice = Nice::new(facts)?;
    let mut device = loads(&inputs.text(world, device_path)?, &name_of(device_path))?;
    if device.get("rules").is_none() {
        // The limits are the specification's, not the design's. Read them as the Bench does, and count the file they
        // came from as an input: the limits of this device's own class, which the composed design names.
        device = world.compose(&device)?;
        let limits = match device.get("graded_against").and_then(|g| g.get("limits")) {
            // The path and the first digits of its sha256, as spec_core's `limits_name` writes them.
            Some(Value::Text(named)) => match named.split_once('@') {
                Some((path, _)) => String::from(path),
                None => named.clone(),
            },
            _ => facts.text(&["limits"])?,
        };
        inputs.text(world, &join(root, &limits))?;
    }
    let empty = Value::Object(Vec::new());
    let sources = match device.get("sources") {
        Some(v) => v.clone(),
        None => empty.clone(),
    };
    let link_rx = compile("https?://[^\\s]+")?;
    let source = |text: &str| -> Result<Value, Fault> {
        let key = py::strip(&py::split_on(text, ",")[0]);
        let known = sources.get(&key).is_some();
        let rest = if known { py::lstrip_chars(&py::after_chars(text, py::char_count(&key)), ", ") } else { String::new() };
        let long = match sources.get(&key) {
            Some(Value::Text(t)) => t.clone(),
            Some(_) => return Err(format!("the source {} is not a text", key)),
            None => String::new(),
        };
        let link = link_rx.search(&long);
        let url = match &link {
            Some(m) if !m.text(0).ends_with("...") => m.text(0),
            _ => String::new(),
        };
        let said = match &link {
            Some(m) => py::rstrip_chars(&py::first_chars(&long, m.start), " ,"),
            None => long.clone(),
        };
        let shown = if said.is_empty() { String::from(text) } else { said };
        Ok(pyjson::object(vec![("text", py::text(&nice.text(&shown))), ("more", py::text(&nice.text(&rest))), ("url", py::text(&url))]))
    };
    let figure = |f: Option<&Value>| -> Result<Option<Value>, Fault> {
        match f {
            Some(Value::Text(t)) if !t.is_empty() => Ok(Some(pyjson::object(vec![("amount", py::text(&nice.text(t))), ("mark", py::text("")), ("from", py::text(""))]))),
            Some(Value::List(items)) if items.len() == 3 => Ok(Some(pyjson::object(vec![
                ("amount", py::text(&nice.value(&items[0], "a figure's amount")?)),
                ("mark", items[1].clone()),
                ("from", py::text(&nice.value(&items[2], "a figure's source")?)),
            ]))),
            _ => Ok(None),
        }
    };

    let mut nets: Vec<Value> = Vec::new();
    let mut net_names: Vec<String> = Vec::new();
    let mut net_kinds: Vec<Value> = Vec::new();
    let levels = match device.get("levels") {
        Some(v) => items_of(v, "the device's levels")?.clone(),
        None => Vec::new(),
    };
    let insulated = facts.items(&["insulated"])?;
    for n in items_of(get(&device, "nets").unwrap_or(&Value::Null), "the device's nets")? {
        let name = text_at(n, "name", "a net")?;
        let kind = get_or(n, "kind", Value::Null);
        if n.get("kind").is_none() {
            return Err(format!("net {} has no kind", name));
        }
        let (word, says) = match &kind {
            Value::Text(k) => match facts.value(&["net_kinds"])?.get(k) {
                Some(pair) => match (nth(pair, 0), nth(pair, 1)) {
                    (Some(a), Some(b)) => (a.clone(), b.clone()),
                    _ => return Err(String::from("a net kind in viewer.json is not two texts")),
                },
                None => (kind.clone(), py::text("")),
            },
            _ => (kind.clone(), py::text("")),
        };
        let mut lv = Vec::new();
        for l in &levels {
            if py::same(&get_or(l, "net", Value::Null), &py::text(&name)) {
                lv.push(pyjson::object(vec![
                    ("min", get_or(l, "min", Value::Null)),
                    ("max", get_or(l, "max", Value::Null)),
                    ("from", get_or(l, "from", py::text(""))),
                    ("why", py::text(&nice.value(&get_or(l, "why", py::text("")), "a level's why")?)),
                ]));
            }
        }
        let mains = !insulated.iter().any(|i| py::same(i, &kind));
        nets.push(pyjson::object(vec![
            ("name", py::text(&name)),
            ("kind", kind.clone()),
            ("word", word),
            ("says", says),
            ("amps", py::text(&nice.value(&get_or(n, "amps", py::text("")), "a net's amps")?)),
            ("why", py::text(&nice.value(&get_or(n, "why", py::text("")), "a net's why")?)),
            ("stands_on", get_or(n, "stands_on", py::text(""))),
            ("mains", Value::Bool(mains)),
            ("levels", Value::List(lv)),
        ]));
        net_names.push(name);
        net_kinds.push(kind);
    }
    let mut names: Vec<String> = net_names.clone();

    let unlisted = facts.value(&["unlisted_net"])?.clone();
    let roles = facts.value(&["roles"])?.clone();
    let types = get(&device, "types").unwrap_or(&Value::Null).clone();
    let lands = get(&device, "lands").unwrap_or(&Value::Null).clone();
    let device_parts = fields_of(get(&device, "parts").unwrap_or(&Value::Null), "the device's parts")?.clone();
    let mut made: Vec<Made> = Vec::new();
    for (reference, p) in &device_parts {
        let type_name = text_at(p, "type", &format!("part {}", reference))?;
        let Some(t) = types.get(&type_name) else {
            return Err(format!("the type {} of {} is not in the device's types", type_name, reference));
        };
        let (sym, what, does) = kind_of(facts, reference, &type_name)?;
        let part_pins = match p.get("pins") {
            Some(Value::Object(f)) => f.clone(),
            _ => return Err(format!("part {} has no pins", reference)),
        };
        let net_of = |pin: &str| -> Value {
            match find(&part_pins, pin) {
                Some(v) => v.clone(),
                None => Value::Null,
            }
        };
        // name, numbers, net, role, does, min, max, side
        let mut pins: Vec<(String, Vec<Value>, Value, Value, Value, Value, Value, Value)> = Vec::new();
        for pin in items_of(get(t, "pins").unwrap_or(&Value::Null), &format!("the pins of {}", type_name))? {
            let pname = text_at(pin, "name", "a pin")?;
            let number = get_or(pin, "pin", Value::Null);
            if pin.get("pin").is_none() {
                return Err(format!("a pin of {} has no pin number", type_name));
            }
            let mut seen = false;
            for entry in pins.iter_mut() {
                if entry.0 == pname {
                    entry.1.push(number.clone());
                    seen = true;
                }
            }
            if seen {
                continue;
            }
            let Some(role) = pin.get("role") else {
                return Err(format!("pin {} of {} has no role", pname, type_name));
            };
            let does = match role {
                Value::Text(r) => match roles.get(r) {
                    Some(v) => v.clone(),
                    None => role.clone(),
                },
                _ => role.clone(),
            };
            pins.push((
                pname.clone(),
                vec![number],
                net_of(&pname),
                role.clone(),
                does,
                get_or(pin, "min", py::text("")),
                get_or(pin, "max", py::text("")),
                get_or(pin, "side", py::text("")),
            ));
        }
        for (pname, net) in &part_pins {
            if !pins.iter().any(|e| e.0 == *pname) {
                pins.push((pname.clone(), Vec::new(), net.clone(), py::text("passive"), py::text(""), py::text(""), py::text(""), py::text("")));
            }
        }
        for pin in &pins {
            if let Value::Text(n) = &pin.2 {
                if !n.is_empty() && !names.contains(n) {
                    names.push(n.clone());
                    nets.push(pyjson::object(vec![
                        ("name", py::text(n)),
                        ("kind", py::text("")),
                        ("word", unlisted.clone()),
                        ("says", py::text("")),
                        ("amps", py::text("")),
                        ("why", py::text("")),
                        ("stands_on", py::text("")),
                        ("mains", Value::Bool(false)),
                        ("levels", Value::List(Vec::new())),
                    ]));
                    net_names.push(n.clone());
                    net_kinds.push(py::text(""));
                }
            } else if pin.2.truthy() {
                return Err(format!("a net of {} is not a name", reference));
            }
        }
        let mut sides: Vec<(String, Vec<String>)> = Vec::new();
        if let Some(list) = t.get("sides") {
            for side in items_of(list, "a type's sides")? {
                let sname = get_or(side, "name", Value::Null);
                let mut on = Vec::new();
                for q in &pins {
                    if py::same(&q.7, &sname) {
                        on.push(q.0.clone());
                    }
                }
                let Value::Text(sname) = sname else {
                    return Err(format!("a side of {} has no name", type_name));
                };
                sides.push((sname, on));
            }
        }
        let land_name = text_at(t, "land", &format!("type {}", type_name))?;
        let land = match lands.get(&land_name) {
            Some(v) => v.clone(),
            None => empty.clone(),
        };
        let zero = py::text("0 mm");
        let mut body = [0.0; 4];
        match land.get("body") {
            Some(Value::List(items)) => {
                if items.len() != 4 {
                    return Err(format!("the body of {} is not four lengths", land_name));
                }
                let mut k = 0;
                while k < 4 {
                    body[k] = mm(facts, &items[k])?;
                    k += 1;
                }
            }
            Some(_) => return Err(format!("the body of {} is not a list", land_name)),
            None => {
                let z = mm(facts, &zero)?;
                body = [z, z, z, z];
            }
        }
        let height = mm(facts, &get_or(&land, "height", zero.clone()))?;
        let heat = get_or(t, "heat", empty.clone());
        let value = nice.value(&get_or(p, "value", py::text("")), &format!("the value of {}", reference))?;
        let source_text = match t.get("source") {
            Some(Value::Text(s)) => s.clone(),
            None => String::new(),
            Some(_) => return Err(format!("the source of {} is not a text", type_name)),
        };
        let mut fact_list = Vec::new();
        if let Some(Value::Object(model)) = t.get("model") {
            for (k, v) in model {
                if let Some(mut f) = figure(Some(v))? {
                    f.put("name", py::text(&py::replace(k, "_", " ")));
                    fact_list.push(f);
                }
            }
        }
        let ceiling = match figure(heat.get("ceiling"))? {
            Some(v) => v,
            None => Value::Null,
        };
        let shape = shape_of(facts, &sym, &land_name, &type_name, height, &body)?;
        let mut pin_values = Vec::new();
        let mut sheet_pins = Vec::new();
        let mut numbers = Vec::new();
        for pin in &pins {
            pin_values.push(pyjson::object(vec![
                ("name", py::text(&pin.0)),
                ("numbers", Value::List(pin.1.clone())),
                ("net", pin.2.clone()),
                ("role", pin.3.clone()),
                ("does", pin.4.clone()),
                ("min", pin.5.clone()),
                ("max", pin.6.clone()),
                ("side", pin.7.clone()),
            ]));
            let net = match &pin.2 {
                Value::Text(t) => Some(t.clone()),
                Value::Null => None,
                _ => return Err(format!("a net of {} is not a name", reference)),
            };
            let role = match &pin.3 {
                Value::Text(t) => t.clone(),
                _ => String::from("\u{0}"),
            };
            sheet_pins.push(sheet::PartPin { name: pin.0.clone(), net, role });
            numbers.push(pin.1.clone());
        }
        let fields = vec![
            (String::from("ref"), py::text(reference)),
            (String::from("type"), py::text(&type_name)),
            (String::from("sym"), py::text(&sym)),
            (String::from("what"), py::text(&what)),
            (String::from("does"), py::text(&does)),
            (String::from("value"), py::text(&value)),
            (String::from("number"), get_or(t, "part", py::text(""))),
            (String::from("maker"), get_or(t, "maker", py::text(""))),
            (String::from("source"), source(&source_text)?),
            (String::from("mark"), get_or(t, "mark", py::text("?"))),
            (String::from("land"), py::text(&land_name)),
            (String::from("height"), Value::Float(height)),
            (String::from("tolerance"), get_or(p, "tolerance", py::text(""))),
            (String::from("shape"), py::text(&shape)),
            (String::from("pins"), Value::List(pin_values)),
            (String::from("facts"), Value::List(fact_list)),
            (String::from("ceiling"), ceiling),
        ];
        made.push(Made {
            reference: reference.clone(),
            fields,
            sheet: sheet::Part { reference: reference.clone(), sym: sym.clone(), shown: value.clone(), pins: sheet_pins, sides },
            land: land_name,
            body,
            pin_numbers: numbers,
        });
    }

    // ---- the board
    let log = join(results, &facts.text(&["board_log"])?);
    let mut drawn = None;
    if world.exists(&log) {
        let text = inputs.text(world, &log)?;
        let mut edits = Vec::new();
        for l in pyjson::splitlines(&text) {
            if !py::strip(&l).is_empty() {
                edits.push(loads(&l, "a line of the board's log")?);
            }
        }
        let d = replay(edits)?;
        if !d.places.is_empty() {
            drawn = Some(d);
        }
    }
    let mut off: Vec<String> = Vec::new();
    let mut changed: Vec<String> = Vec::new();
    let mut board = Value::Null;
    if let Some(drawn) = &drawn {
        for m in made.iter_mut() {
            let Some((x, y, degrees)) = find(&drawn.places, &m.reference) else {
                off.push(m.reference.clone());
                continue;
            };
            let degrees = *degrees;
            let new = match find(&device_parts, &m.reference) {
                Some(v) => v.clone(),
                None => Value::Null,
            };
            if let Some(old) = find(&drawn.parts, &m.reference) {
                let differs = !py::same(&get_or(old, "type", Value::Null), &get_or(&new, "type", Value::Null))
                    || !py::same(&get_or(old, "value", Value::Null), &get_or(&new, "value", py::text("")))
                    || !py::same(&get_or(old, "pins", Value::Null), &get_or(&new, "pins", Value::Null));
                if differs {
                    changed.push(m.reference.clone());
                }
            }
            let (xf, yf) = (py::float_value(x)?, py::float_value(y)?);
            let (ax, ay) = turn(m.body[0], m.body[1], degrees);
            let (bx, by) = turn(m.body[2], m.body[3], degrees);
            let lo = |a: f64, b: f64| if b < a { b } else { a };
            let hi = |a: f64, b: f64| if b > a { b } else { a };
            let place = pyjson::object(vec![
                ("x", x.clone()),
                ("y", y.clone()),
                ("turn", py::int(degrees)),
                (
                    "box",
                    Value::List(vec![
                        Value::Float(py::round_to(xf + lo(ax, bx), 4)),
                        Value::Float(py::round_to(yf + lo(ay, by), 4)),
                        Value::Float(py::round_to(xf + hi(ax, bx), 4)),
                        Value::Float(py::round_to(yf + hi(ay, by), 4)),
                    ]),
                ),
            ]);
            m.fields.push((String::from("place"), place));
            let Some(land) = lands.get(&m.land) else {
                return Err(format!("the land {} of {} is not in the device's lands", m.land, m.reference));
            };
            let mut pads = Vec::new();
            for pad in items_of(get(land, "pads").unwrap_or(&Value::Null), &format!("the pads of {}", m.land))? {
                let pad = items_of(pad, "a pad")?;
                if pad.len() < 5 {
                    return Err(format!("a pad of {} is short", m.land));
                }
                let (dx, dy) = turn(mm(facts, &pad[1])?, mm(facts, &pad[2])?, degrees);
                let (mut w, mut h) = (mm(facts, &pad[3])?, mm(facts, &pad[4])?);
                if py::floor_mod(degrees, 180) != 0 {
                    std::mem::swap(&mut w, &mut h);
                }
                let hole = if pad.len() > 5 { Value::Float(mm(facts, &pad[5])?) } else { py::int(0) };
                let mut number = -1i64;
                let mut k = 0;
                while k < m.pin_numbers.len() {
                    for n in &m.pin_numbers[k] {
                        if py::same(n, &pad[0]) {
                            number = k as i64;
                        }
                    }
                    k += 1;
                }
                let round_hole = hole.truthy() && py::same(&pad[3], &pad[4]);
                pads.push(Value::List(vec![
                    py::int(number),
                    Value::Float(py::round_to(xf + dx, 4)),
                    Value::Float(py::round_to(yf + dy, 4)),
                    Value::Float(w),
                    Value::Float(h),
                    hole,
                    py::int(if round_hole { 1 } else { 0 }),
                    pad[0].clone(),
                ]));
            }
            m.fields.push((String::from("pads"), Value::List(pads)));
        }
        let thick = match device.get("box") {
            Some(b @ Value::Object(_)) if b.get("board").is_some() => match b.get("board") {
                Some(Value::List(items)) if !items.is_empty() => Value::Float(mm(facts, &items[0])?),
                _ => return Err(String::from("the device's box board is not a list of lengths")),
            },
            _ => facts.value(&["board_thickness"])?.clone(),
        };
        let mut plates = Vec::new();
        let mut tracks = Vec::new();
        let mut vias = Vec::new();
        for (what, _, a) in &drawn.copper {
            let net = match a.get("net") {
                Some(Value::Text(n)) => {
                    // {name: i for i, n in enumerate(nets)}: a name given twice keeps its last place.
                    let mut found = -1;
                    let mut k = 0;
                    while k < net_names.len() {
                        if net_names[k] == *n {
                            found = k as i64;
                        }
                        k += 1;
                    }
                    found
                }
                _ => -1,
            };
            let back = if py::same(&get_or(a, "side", Value::Null), &py::text("back")) { 1 } else { 0 };
            let f = |k: &str| -> Result<Value, Fault> {
                match a.get(k) {
                    Some(v) => Ok(v.clone()),
                    None => Err(format!("a copper edit has no {}", k)),
                }
            };
            if what.as_str() == "plate" {
                plates.push(Value::List(vec![py::int(net), py::int(back), f("x0")?, f("y0")?, f("x1")?, f("y1")?]));
            } else if what.as_str() == "track" {
                tracks.push(Value::List(vec![py::int(net), py::int(back), f("x0")?, f("y0")?, f("x1")?, f("y1")?, f("width")?]));
            } else {
                vias.push(Value::List(vec![py::int(net), f("x")?, f("y")?, f("size")?, f("drill")?]));
            }
        }
        board = pyjson::object(vec![
            ("w", drawn.w.clone()),
            ("h", drawn.h.clone()),
            ("thick", thick),
            ("plates", Value::List(plates)),
            ("tracks", Value::List(tracks)),
            ("vias", Value::List(vias)),
        ]);
    } else {
        for m in &made {
            off.push(m.reference.clone());
        }
    }
    let mut gone: Vec<String> = Vec::new();
    if let Some(drawn) = &drawn {
        for (r, _) in &drawn.places {
            if find(&device_parts, r).is_none() && !gone.contains(r) {
                gone.push(r.clone());
            }
        }
        gone.sort();
    }

    let mut part_facts = Vec::new();
    for m in &made {
        let mut pins = Vec::new();
        if let Some(Value::List(pv)) = find(&m.fields, "pins") {
            for pin in pv {
                pins.push((get_or(pin, "role", Value::Null), get_or(pin, "net", Value::Null)));
            }
        }
        let what = match find(&m.fields, "what") {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        };
        part_facts.push(PartFacts { reference: m.reference.clone(), sym: m.sheet.sym.clone(), what, pins });
    }
    let mut net_pairs = Vec::new();
    let mut k = 0;
    while k < net_names.len() {
        net_pairs.push((net_names[k].clone(), net_kinds[k].clone()));
        k += 1;
    }
    let asks = asks_of(facts, world, inputs, root)?;
    let read = read_stations(facts, &nice, world, inputs, &device, results, &part_facts, &net_pairs, &asks)?;
    // Each station's kind, test station or design check, from bench/stations.json: a figure says "Trip station." or
    // "Schematic check.".
    let sorted_by = join(root, &facts.text(&["sorted"])?);
    let mut kinds: Vec<(String, Value)> = Vec::new();
    if world.exists(&sorted_by) {
        let all = loads(&inputs.text(world, &sorted_by)?, "bench/stations.json")?;
        for s in items_of(get(&all, "stations").unwrap_or(&Value::Null), "bench/stations.json's stations")? {
            let id = text_at(s, "id", "a station of bench/stations.json")?;
            put_pair(&mut kinds, &id, get_or(s, "kind", Value::Null));
        }
    }
    for net in nets.iter_mut() {
        let name = match net.get("name") {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        };
        if let Some(w) = find(&read.widths, &name) {
            net.put("width", w.clone());
        }
    }

    // ---- the schematic
    let hints_path = join(sheets, &format!("{}.json", stem_of(device_path)));
    let hints = if world.exists(&hints_path) { loads(&inputs.text(world, &hints_path)?, &name_of(&hints_path))? } else { empty.clone() };
    let device_ref = &device;
    let parts_of_device = get(device_ref, "parts").unwrap_or(&Value::Null).clone();
    let fill_rx = compile("\\{([\\w.]+)\\}")?;
    let fill = |text: &str| -> Result<String, Fault> {
        let mut fault: Option<Fault> = None;
        let out = fill_rx.sub(text, |m| {
            let steps = py::split_on(&m.text(1), ".");
            let mut here: Option<&Value> = Some(device_ref);
            if parts_of_device.get(&steps[0]).is_some() {
                here = Some(&parts_of_device);
            }
            for step in &steps {
                here = match here {
                    Some(v @ Value::Object(_)) => v.get(step),
                    _ => None,
                };
            }
            let here = match here {
                Some(Value::List(items)) => {
                    if items.is_empty() {
                        fault = Some(String::from("list index out of range"));
                        None
                    } else {
                        Some(&items[0])
                    }
                }
                other => other,
            };
            match here {
                Some(Value::Text(t)) => nice.text(t),
                _ => String::from("?"),
            }
        });
        match fault {
            Some(f) => Err(f),
            None => Ok(out),
        }
    };
    let mut refs: Vec<String> = Vec::new();
    for m in &made {
        refs.push(m.reference.clone());
    }
    let split_rx = compile("(?<=\\.) ")?;
    let ref_rx = compile("\\b[A-Z]{1,2}\\d+\\b")?;
    let kinds_known = facts.value(&["kinds"])?.clone();
    // Leaves out each sentence that names a part which is gone, or a figure which is gone.
    let sound = |text: &str| -> Result<String, Fault> {
        let mut out = Vec::new();
        for one in split_rx.split(text) {
            let said = fill(&one)?;
            let mut all_here = true;
            for r in ref_rx.find_texts(&one) {
                if kinds_known.get(&letters(&r)).is_some() && !refs.contains(&r) {
                    all_here = false;
                }
            }
            if !said.contains('?') && all_here {
                out.push(said);
            }
        }
        Ok(py::join(&out, " "))
    };
    if let Some(Value::Object(says)) = hints.get("says") {
        for (said, text) in says {
            let Value::Text(text) = text else {
                return Err(String::from("a sentence of the hints is not a text"));
            };
            let words = py::words(said);
            for m in made.iter_mut() {
                if words.contains(&m.reference) {
                    let s = sound(text)?;
                    put_pair(&mut m.fields, "says", py::text(&s));
                }
            }
        }
    }
    let mut sheet_parts = Vec::new();
    for m in &made {
        sheet_parts.push(m.sheet.clone());
    }
    let blocks = sheet::lay_out(facts, &sheet_parts, &hints, &sound)?;
    let mut placed: Vec<String> = Vec::new();
    for b in &blocks {
        if let Some(Value::Text(id)) = b.get("id") {
            placed.push(id.clone());
        }
    }
    let mut wide_rows: Vec<Value> = Vec::new();
    let mut told: Vec<String> = Vec::new();
    if let Some(Value::List(rows)) = hints.get("wide") {
        for row in rows {
            let mut columns = Vec::new();
            for column in items_of(row, "a row of the hints' wide")? {
                let mut kept = Vec::new();
                for b in items_of(column, "a column of the hints' wide")? {
                    if let Value::Text(t) = b {
                        if placed.contains(t) {
                            kept.push(py::text(t));
                            told.push(t.clone());
                        }
                    }
                }
                if !kept.is_empty() {
                    columns.push(Value::List(kept));
                }
            }
            wide_rows.push(Value::List(columns));
        }
    }
    let mut rest: Vec<String> = Vec::new();
    for id in &placed {
        if !told.contains(id) {
            rest.push(id.clone());
        }
    }
    let per = facts.sheet.per_row;
    let mut i = 0;
    while i < rest.len() {
        let mut columns = Vec::new();
        let mut k = i;
        while k < i + per && k < rest.len() {
            columns.push(Value::List(vec![py::text(&rest[k])]));
            k += 1;
        }
        wide_rows.push(Value::List(columns));
        i += per;
    }
    let mut flow = Vec::new();
    if let Some(Value::List(items)) = hints.get("flow") {
        for b in items {
            if let Value::Text(t) = b {
                if placed.contains(t) {
                    flow.push(b.clone());
                }
            }
        }
    }

    // What another program left beside the results. The page shows it as it is, without the rows that only a
    // program wants.
    let mut beside = |which: &str, inputs: &mut Inputs, world: &mut W| -> Result<Value, Fault> {
        let path = join(results, &facts.text(&["beside", which])?);
        if !world.exists(&path) {
            return Ok(Value::Null);
        }
        let all = loads(&inputs.text(world, &path)?, &name_of(&path))?;
        let mut kept = Vec::new();
        for (k, v) in fields_of(&all, &name_of(&path))? {
            if k.as_str() != "rows" {
                put_pair(&mut kept, k, v.clone());
            }
        }
        Ok(Value::Object(kept))
    };
    let scores = beside("scores", inputs, world)?;
    let materials = beside("materials", inputs, world)?;
    // The box and the label that papers_build drew, as they are.
    let folder = join(results, &facts.text(&["papers", "folder"])?);
    let box_json = join(&folder, &facts.text(&["papers", "box"])?);
    let papers = if world.exists(&box_json) {
        let b = loads(&inputs.text(world, &box_json)?, "box.json")?;
        let drawing = inputs.text(world, &join(&folder, &facts.text(&["papers", "drawing"])?))?;
        let label = inputs.text(world, &join(&folder, &facts.text(&["papers", "label"])?))?;
        pyjson::object(vec![("box", b), ("drawing", py::text(&drawing)), ("label", py::text(&label))])
    } else {
        Value::Null
    };

    let name = text_at(&device, "name", "the device")?;
    let title = py::capitalize(&compile("-(?=\\d)")?.sub(&name, |_| String::from(" ")));
    let mut rating_parts = Vec::new();
    if let Some(Value::Object(rating)) = device.get("rating") {
        for (_, v) in rating {
            match nth(v, 0) {
                Some(first) => rating_parts.push(nice.value(first, "a rating")?),
                None => return Err(String::from("a rating is not a list")),
            }
        }
    }
    let mut rating = py::join(&rating_parts, " ");
    for pair in facts.items(&["rating_joins"])? {
        let (Some(Value::Text(plain)), Some(Value::Text(joined))) = (nth(pair, 0), nth(pair, 1)) else {
            return Err(String::from("a rating join in viewer.json is not two texts"));
        };
        rating = py::replace(&rating, plain, joined);
    }
    let mut parts_out = Vec::new();
    for m in made {
        parts_out.push(Value::Object(m.fields));
    }
    let about = nice.value(&get_or(&device, "about", py::text("")), "the device's about")?;
    Ok(pyjson::object(vec![
        ("name", py::text(&name)),
        ("title", py::text(&title)),
        ("about", py::text(&about)),
        ("rating", py::text(&rating)),
        ("parts", Value::List(parts_out)),
        ("nets", Value::List(nets)),
        ("board", board),
        ("off", texts_value(&off)),
        ("changed", texts_value(&changed)),
        ("gone", texts_value(&gone)),
        ("stations", Value::List(read.stations)),
        ("kinds", Value::Object(kinds)),
        ("findings", Value::List(read.findings)),
        ("marks", facts.value(&["marks"])?.clone()),
        ("scores", scores),
        ("materials", materials),
        ("papers", papers),
        ("sheet", pyjson::object(vec![("blocks", Value::List(blocks)), ("wide", Value::List(wide_rows)), ("flow", Value::List(flow))])),
    ]))
}
