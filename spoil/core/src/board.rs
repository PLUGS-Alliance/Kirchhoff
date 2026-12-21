//! The edits of the board, as tests/spoiled.json writes them and tests/stations.py makes them on board.jsonl.
//!
//! An edit picks one line of board.jsonl: `{"part": NAME}` is where a part is placed; `{"straight": "first"}` or
//! `"longest"` is one of the straight tracks (of the width the file names, longer than its length, along x or y);
//! `{"net": NET, "tool": TOOL, "which": "first"}` or `"longest"` is one of the copper of a net. Then it drops it,
//! shortens it, moves it, moves it to another's place, halves it, splits it, or copies it; or it adds a new line whose
//! figures may come from another line, with something added; or it turns the copper round, or drops the last line.
//! The figures follow Python's arithmetic: whole numbers stay whole, and `round(x, 6)` is CPython's.

use pyjson::{put, Num, Value};

/// tests/spoiled.json's `board`: the tools of the copper, of a track, of a plate and of a placed part, and what makes a
/// track straight.
pub struct Rules {
    pub copper: Vec<String>,
    pub track: String,
    pub plate: String,
    pub place: String,
    pub width: Value,
    pub longer_than: Value,
}

fn named(value: &Value, name: &str) -> Result<String, String> {
    match value.get(name).and_then(|v| v.as_text()) {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("tests/spoiled.json's board has no text `{}`", name)),
    }
}

fn got<'a>(value: &'a Value, name: &str) -> Result<&'a Value, String> {
    match value.get(name) {
        Some(found) => Ok(found),
        None => Err(format!("KeyError: '{}'", name)),
    }
}

impl Rules {
    pub fn read(group: &Value) -> Result<Rules, String> {
        let Some(tools) = group.get("copper").and_then(|v| v.items()) else {
            return Err(String::from("tests/spoiled.json's board has no list `copper`"));
        };
        let mut copper = Vec::new();
        for one in tools {
            match one.as_text() {
                Some(tool) => copper.push(String::from(tool)),
                None => return Err(String::from("tests/spoiled.json's board.copper holds a value that is not a text")),
            }
        }
        let straight = got(group, "straight")?;
        Ok(Rules {
            copper,
            track: named(group, "track")?,
            plate: named(group, "plate")?,
            place: named(group, "place")?,
            width: got(straight, "width")?.clone(),
            longer_than: got(straight, "longer_than")?.clone(),
        })
    }
}

/// A figure of a line as Python's number.
fn num(value: &Value) -> Result<Num, String> {
    match pyjson::number(value) {
        Some(n) => Ok(n),
        None => Err(format!("TypeError: a {} is no number", value.type_name())),
    }
}

/// `a < b` between Python's numbers.
fn less(a: Num, b: Num) -> bool {
    match (a, b) {
        (Num::Int(i), Num::Int(j)) => i < j,
        _ => a.float() < b.float(),
    }
}

/// `a == b` between Python's numbers.
fn equal(a: Num, b: Num) -> bool {
    match (a, b) {
        (Num::Int(i), Num::Int(j)) => i == j,
        _ => a.float() == b.float(),
    }
}

/// `round(x, places)`: a whole number stays as it is.
fn round(x: Num, places: i64) -> Num {
    match x {
        Num::Int(i) => Num::Int(i),
        Num::Float(f) => Num::Float(pyjson::round_float(f, places)),
    }
}

/// `-x`.
fn negative(x: Num) -> Num {
    match x {
        Num::Int(i) => Num::Int(-i),
        Num::Float(f) => Num::Float(-f),
    }
}

/// `(a + b) / 2`, which is a float in Python 3 whatever a and b are.
fn middle(a: Num, b: Num) -> f64 {
    match (a, b) {
        (Num::Int(i), Num::Int(j)) => (i + j) as f64 / 2.0,
        _ => (a.float() + b.float()) / 2.0,
    }
}

fn args(edit: &Value) -> Result<&Value, String> {
    got(edit, "args")
}

fn args_mut(edit: &mut Value) -> Result<&mut Value, String> {
    if let Value::Object(fields) = edit {
        for (name, value) in fields.iter_mut() {
            if name.as_str() == "args" {
                return Ok(value);
            }
        }
    }
    Err(String::from("KeyError: 'args'"))
}

fn figure_of(a: &Value, name: &str) -> Result<Num, String> {
    num(got(a, name)?)
}

/// The board's edits, with the lines that every case picks from: the copper, the tracks and the straight tracks.
pub struct Board {
    pub edits: Vec<Value>,
    pub rules: Rules,
    copper: Vec<usize>,
    straight: Vec<usize>,
}

fn tool(edit: &Value) -> Result<&str, String> {
    match got(edit, "tool")?.as_text() {
        Some(found) => Ok(found),
        None => Err(String::from("TypeError: a tool that is not a text")),
    }
}

impl Board {
    pub fn new(edits: Vec<Value>, rules: Rules) -> Result<Board, String> {
        let mut copper = Vec::new();
        let mut k = 0;
        while k < edits.len() {
            let name = tool(&edits[k])?;
            if rules.copper.iter().any(|one| one.as_str() == name) {
                copper.push(k);
            }
            k += 1;
        }
        let mut board = Board { edits, rules, copper, straight: Vec::new() };
        let width = num(&board.rules.width)?;
        let longer = num(&board.rules.longer_than)?;
        let mut straight = Vec::new();
        for &k in &board.copper {
            if tool(&board.edits[k])? != board.rules.track.as_str() {
                continue;
            }
            let a = args(&board.edits[k])?;
            if !equal(figure_of(a, "width")?, width) || !less(longer, board.long(k)?) {
                continue;
            }
            if equal(figure_of(a, "x0")?, figure_of(a, "x1")?) || equal(figure_of(a, "y0")?, figure_of(a, "y1")?) {
                straight.push(k);
            }
        }
        board.straight = straight;
        Ok(board)
    }

    /// `abs(x1 - x0) + abs(y1 - y0)` of a line.
    fn long(&self, k: usize) -> Result<Num, String> {
        let a = args(&self.edits[k])?;
        let x = figure_of(a, "x1")?.sub(figure_of(a, "x0")?).abs();
        let y = figure_of(a, "y1")?.sub(figure_of(a, "y0")?).abs();
        Ok(x.add(y))
    }

    /// `max(lines, key=long)`: the first of the longest.
    fn longest(&self, lines: &[usize]) -> Result<usize, String> {
        let mut best: Option<(usize, Num)> = None;
        for &k in lines {
            let size = self.long(k)?;
            best = match best {
                None => Some((k, size)),
                Some((at, most)) => {
                    if less(most, size) {
                        Some((k, size))
                    } else {
                        Some((at, most))
                    }
                }
            };
        }
        match best {
            Some((k, _)) => Ok(k),
            None => Err(String::from("ValueError: max() arg is an empty sequence")),
        }
    }

    fn first(lines: &[usize]) -> Result<usize, String> {
        match lines.first() {
            Some(&k) => Ok(k),
            None => Err(String::from("IndexError: list index out of range")),
        }
    }

    /// The line that a case names.
    pub fn pick(&self, which: &Value) -> Result<usize, String> {
        if let Some(part) = which.get("part") {
            let mut k = 0;
            while k < self.edits.len() {
                let edit = &self.edits[k];
                if tool(edit)? == self.rules.place.as_str() && pyjson_same(got(args(edit)?, "part")?, part) {
                    return Ok(k);
                }
                k += 1;
            }
            return Err(String::from("StopIteration"));
        }
        if let Some(how) = which.get("straight") {
            return if how.as_text() == Some("first") { Board::first(&self.straight) } else { self.longest(&self.straight) };
        }
        let net = got(which, "net")?;
        let wanted = got(which, "tool")?;
        let mut found = Vec::new();
        for &k in &self.copper {
            let edit = &self.edits[k];
            if pyjson_same(got(edit, "tool")?, wanted) && pyjson_same(got(args(edit)?, "net")?, net) {
                found.push(k);
            }
        }
        if got(which, "which")?.as_text() == Some("first") {
            Board::first(&found)
        } else {
            self.longest(&found)
        }
    }

    /// A figure as it is, or one taken from another line, with something added.
    fn figure(&self, value: &Value) -> Result<Value, String> {
        if value.fields().is_none() {
            return Ok(value.clone());
        }
        let k = self.pick(got(value, "of")?)?;
        let name = match got(value, "take")?.as_text() {
            Some(name) => name,
            None => return Err(String::from("tests/spoiled.json: `take` is not a name")),
        };
        let taken = got(args(&self.edits[k])?, name)?;
        match value.get("plus") {
            Some(plus) => Ok(pyjson::value_of(num(taken)?.add(num(plus)?))),
            None => Ok(taken.clone()),
        }
    }

    /// The edits with one case's change.
    pub fn spoiled(&self, how: &Value) -> Result<Vec<Value>, String> {
        let mut e = self.edits.clone();
        if let Some(which) = how.get("drop") {
            e.remove(self.pick(which)?);
        } else if let Some(which) = how.get("shorten") {
            let k = self.pick(which)?;
            let by = num(got(how, "by")?)?;
            let a = args_mut(&mut e[k])?;
            let (key, more) = if equal(figure_of(a, "y0")?, figure_of(a, "y1")?) {
                ("x1", if less(figure_of(a, "x1")?, figure_of(a, "x0")?) { by } else { negative(by) })
            } else {
                ("y1", if less(figure_of(a, "y1")?, figure_of(a, "y0")?) { by } else { negative(by) })
            };
            let moved = round(figure_of(a, key)?.add(more), 6);
            a.put(key, pyjson::value_of(moved));
        } else if let Some(which) = how.get("move") {
            let k = self.pick(which)?;
            let Some(by) = got(how, "by")?.fields() else {
                return Err(String::from("tests/spoiled.json: `by` is not an object"));
            };
            let a = args_mut(&mut e[k])?;
            for (key, more) in by {
                let moved = round(figure_of(a, key)?.add(num(more)?), 6);
                a.put(key, pyjson::value_of(moved));
            }
        } else if let Some(which) = how.get("move_to") {
            let there = args(&self.edits[self.pick(got(how, "at")?)?])?.clone();
            let k = self.pick(which)?;
            let Some(fields) = got(how, "fields")?.items() else {
                return Err(String::from("tests/spoiled.json: `fields` is not a list"));
            };
            let a = args_mut(&mut e[k])?;
            for one in fields {
                let Some(key) = one.as_text() else {
                    return Err(String::from("tests/spoiled.json: a field that is not a name"));
                };
                a.put(key, got(&there, key)?.clone());
            }
        } else if let Some(which) = how.get("halve") {
            let k = self.pick(which)?;
            let a = args_mut(&mut e[k])?;
            let along_x = figure_of(a, "x1")?.sub(figure_of(a, "x0")?);
            let along_y = figure_of(a, "y1")?.sub(figure_of(a, "y0")?);
            // `min` keeps the first of two equal.
            let (low, high) = if less(along_y, along_x) { ("y0", "y1") } else { ("x0", "x1") };
            let half = pyjson::round_float(middle(figure_of(a, low)?, figure_of(a, high)?), 6);
            a.put(high, Value::Float(half));
        } else if let Some(which) = how.get("split") {
            let k = self.pick(which)?;
            let a = args(&self.edits[k])?.clone();
            let mx = pyjson::round_float(middle(figure_of(&a, "x0")?, figure_of(&a, "x1")?), 1);
            let my = pyjson::round_float(middle(figure_of(&a, "y0")?, figure_of(&a, "y1")?), 1);
            let mut one = a.clone();
            one.put("x1", Value::Float(mx));
            one.put("y1", Value::Float(my));
            let mut two = a.clone();
            two.put("x0", Value::Float(mx));
            two.put("y0", Value::Float(my));
            e[k].put("args", one);
            e.push(pyjson::object(vec![("tool", pyjson::text(&self.rules.track)), ("args", two)]));
            // A square where they meet, as the router puts one at each end.
            let w = figure_of(&a, "width")?.float() / 2.0;
            let square = pyjson::object(vec![
                ("net", got(&a, "net")?.clone()),
                ("side", got(&a, "side")?.clone()),
                ("x0", Value::Float(pyjson::round_float(mx - w, 6))),
                ("x1", Value::Float(pyjson::round_float(mx + w, 6))),
                ("y0", Value::Float(pyjson::round_float(my - w, 6))),
                ("y1", Value::Float(pyjson::round_float(my + w, 6))),
            ]);
            e.push(pyjson::object(vec![("tool", pyjson::text(&self.rules.plate)), ("args", square)]));
        } else if let Some(made) = how.get("add") {
            let Some(given) = got(how, "args")?.fields() else {
                return Err(String::from("tests/spoiled.json: `args` is not an object"));
            };
            let mut fields = Vec::new();
            for (key, value) in given {
                put(&mut fields, key, self.figure(value)?);
            }
            e.push(pyjson::object(vec![("tool", made.clone()), ("args", Value::Object(fields))]));
        } else if let Some(which) = how.get("copy") {
            let k = self.pick(which)?;
            let copied = e[k].clone();
            e.push(copied);
        } else if how.get("reverse_copper").is_some() {
            let (Some(&first), Some(&last)) = (self.copper.first(), self.copper.last()) else {
                return Err(String::from("IndexError: list index out of range"));
            };
            e[first..last + 1].reverse();
        } else if how.get("drop_last").is_some() {
            if e.pop().is_none() {
                return Err(String::from("IndexError: pop from empty list"));
            }
        } else {
            return Err(format!("tests/spoiled.json: an edit of the board that this program does not know: {}", pyjson::dumps(how)));
        }
        Ok(e)
    }
}

fn pyjson_same(a: &Value, b: &Value) -> bool {
    crate::device::same(a, b)
}

/// The edits as board.jsonl holds them: `''.join(json.dumps(x) + '\n' for x in e)`.
pub fn text(edits: &[Value]) -> String {
    let mut out = String::new();
    for one in edits {
        out.push_str(&pyjson::dumps(one));
        out.push('\n');
    }
    out
}

/// The edits of board.jsonl: `[json.loads(line) for line in text.splitlines()]`.
pub fn read(text: &str) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for line in pyjson::splitlines(text) {
        match pyjson::loads(&line) {
            Ok(value) => out.push(value),
            Err(why) => return Err(format!("json.decoder.JSONDecodeError: {}", why.text())),
        }
    }
    Ok(out)
}
