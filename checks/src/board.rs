//! The routed board, replayed from its `board.jsonl` as viewer/model.py replays it, and the figures read out of a
//! device file.

use crate::facts::Facts;
use pyjson::Value;

/// A piece of copper: its kind (`plate`, `track` or `via`), its id, and what drew it.
#[derive(Clone)]
pub struct Copper {
    pub kind: String,
    pub id: String,
    pub args: Value,
}

/// Where a part stands: x and y in mm, and how far it is turned.
#[derive(Clone, Copy)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub turn: i64,
}

/// The board after every edit.
#[derive(Clone)]
pub struct Board {
    pub w: f64,
    pub h: f64,
    pub name: String,
    pub places: Vec<(String, Place)>,
    pub copper: Vec<Copper>,
    /// Each part and its type.
    pub parts: Vec<(String, String)>,
}

impl Board {
    pub fn place_of(&self, part: &str) -> Option<Place> {
        self.places.iter().find(|(name, _)| name.as_str() == part).map(|(_, place)| *place)
    }

    pub fn type_of(&self, part: &str) -> Option<String> {
        self.parts.iter().find(|(name, _)| name.as_str() == part).map(|(_, kind)| kind.clone())
    }
}

fn key_error(key: &str) -> String {
    format!("KeyError: {}", pyjson::repr_text(key))
}

/// `d[key]`.
pub fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value, String> {
    match value {
        Value::Object(_) => match value.get(key) {
            Some(found) => Ok(found),
            None => Err(key_error(key)),
        },
        other => Err(format!("TypeError: '{}' object is not subscriptable", other.type_name())),
    }
}

/// A number of a JSON file as a float.
pub fn float_of(value: &Value) -> Result<f64, String> {
    match pyjson::number(value) {
        Some(n) => Ok(n.float()),
        None => Err(format!("TypeError: unsupported operand type(s) for +: 'float' and '{}'", value.type_name())),
    }
}

fn text_of(value: &Value) -> String {
    pyjson::str_of(value)
}

/// `int(value)`.
fn whole_of(value: &Value) -> Result<i64, String> {
    match value {
        Value::Int(text) => match text.parse::<i64>() {
            Ok(n) => Ok(n),
            Err(_) => Err(String::from("OverflowError: a turn too large")),
        },
        Value::Float(x) => Ok(x.trunc() as i64),
        Value::Bool(b) => Ok(if *b { 1 } else { 0 }),
        Value::Text(text) => match pyjson::args::python_int(text) {
            Some(n) => Ok(n as i64),
            None => Err(format!("ValueError: invalid literal for int() with base 10: {}", pyjson::repr_text(text))),
        },
        other => Err(format!("TypeError: int() argument must be a string, a bytes-like object or a real number, not '{}'", other.type_name())),
    }
}

/// `read_lines(path)`: each line of the file that is not blank, read as JSON.
pub fn read_lines(text: &str) -> Result<Vec<Value>, String> {
    let mut edits = Vec::new();
    for line in pyjson::splitlines(text) {
        if !pyjson::strip(&line).is_empty() {
            match pyjson::loads(&line) {
                Ok(edit) => edits.push(edit),
                Err(fault) => return Err(format!("json.decoder.JSONDecodeError: {}", fault.text())),
            }
        }
    }
    Ok(edits)
}

fn put_place(places: &mut Vec<(String, Place)>, name: &str, place: Place) {
    match places.iter_mut().find(|(have, _)| have.as_str() == name) {
        Some(slot) => slot.1 = place,
        None => places.push((String::from(name), place)),
    }
}

/// `replay(edits)`: the board after every edit, where parts stand, and the copper in the order it was drawn.
pub fn replay(edits: &[Value]) -> Result<Board, String> {
    let mut board = Board { w: 0.0, h: 0.0, name: String::new(), places: Vec::new(), copper: Vec::new(), parts: Vec::new() };
    let mut made: usize = 0;
    let mut todo: Vec<Value> = edits.iter().rev().cloned().collect();
    while let Some(edit) = todo.pop() {
        let tool = text_of(field(&edit, "tool")?);
        let args = field(&edit, "args")?.clone();
        match tool.as_str() {
            "edits" => {
                if let Some(inner) = field(&args, "edits")?.items() {
                    let mut k = inner.len();
                    while k > 0 {
                        k -= 1;
                        todo.push(inner[k].clone());
                    }
                }
            }
            "new_board" => {
                board.w = float_of(field(&args, "width")?)?;
                board.h = float_of(field(&args, "height")?)?;
                board.name = text_of(field(&args, "name")?);
                board.places = Vec::new();
                board.copper = Vec::new();
                board.parts = Vec::new();
            }
            "add_part" => {
                let name = text_of(field(&args, "name")?);
                let kind = text_of(field(&args, "device")?);
                field(&args, "pins")?;
                match board.parts.iter_mut().find(|(have, _)| have.as_str() == name.as_str()) {
                    Some(slot) => slot.1 = kind,
                    None => board.parts.push((name, kind)),
                }
            }
            "connect" => {
                let part = text_of(field(&args, "part")?);
                if board.type_of(&part).is_none() {
                    return Err(key_error(&part));
                }
                field(&args, "pin")?;
                field(&args, "net")?;
            }
            "place_part" => {
                let part = text_of(field(&args, "part")?);
                let x = float_of(field(&args, "x")?)?;
                let y = float_of(field(&args, "y")?)?;
                let turn = match args.get("turn") {
                    Some(turn) => whole_of(turn)?,
                    None => 0,
                };
                put_place(&mut board.places, &part, Place { x, y, turn });
            }
            "add_plate" | "add_track" | "add_via" => {
                made += 1;
                let kind = String::from(&tool[4..]);
                let id = format!("{}{}", kind, made);
                board.copper.push(Copper { kind, id, args });
            }
            "remove" => {
                let id = text_of(field(&args, "id")?);
                board.places.retain(|(name, _)| name.as_str() != id.as_str());
                board.copper.retain(|piece| piece.id.as_str() != id.as_str());
            }
            _ => {}
        }
    }
    Ok(board)
}

/// The turn that drawing/src/design.rs makes: anticlockwise, with y pointing down, to six places.
pub fn turn(x: f64, y: f64, degrees: i64) -> (f64, f64) {
    let mut x = x;
    let mut y = y;
    let mut k = degrees.div_euclid(90).rem_euclid(4);
    while k > 0 {
        let was = x;
        x = y;
        y = -was;
        k -= 1;
    }
    (pyjson::round_float(x, 6) + 0.0, pyjson::round_float(y, 6) + 0.0)
}

/// Whether a part turned so lies across: `turned // 90 % 2`.
pub fn across(degrees: i64) -> bool {
    degrees.div_euclid(90).rem_euclid(2) == 1
}

/// `amount(text)`: a length in mm, a share or a plain figure out of the device file.
pub fn amount(value: &Value, facts: &Facts) -> Result<f64, String> {
    let text = match value {
        Value::List(items) if !items.is_empty() => &items[0],
        Value::List(_) => return Err(String::from("IndexError: list index out of range")),
        other => other,
    };
    let text = match text {
        Value::Text(text) => text.as_str(),
        other => return Err(format!("TypeError: expected string or bytes-like object, got '{}'", other.type_name())),
    };
    // (-?[\d.]+) ?(.*), the whole of it.
    let bytes = text.as_bytes();
    let mut i = 0;
    if i < bytes.len() && bytes[i] == b'-' {
        i += 1;
    }
    let digits = i;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        i += 1;
    }
    if i == digits || text[i..].contains('\n') {
        return Err(String::from("AttributeError: 'NoneType' object has no attribute 'groups'"));
    }
    let number = &text[..i];
    let mut rest = &text[i..];
    if rest.starts_with(' ') {
        rest = &rest[1..];
    }
    let value = match pyjson::args::python_float(number) {
        Some(value) => value,
        None => return Err(format!("ValueError: could not convert string to float: {}", pyjson::repr_text(number))),
    };
    match facts.units.iter().find(|(unit, _)| unit.as_str() == rest) {
        Some((_, factor)) => Ok(value * factor),
        None => Err(key_error(rest)),
    }
}

/// `float(text.split()[0])` of a figure's first item, as `case['screws'][0].split()[0]`.
pub fn first_figure(value: &Value) -> Result<f64, String> {
    let text = match value {
        Value::List(items) if !items.is_empty() => text_of(&items[0]),
        _ => return Err(String::from("IndexError: list index out of range")),
    };
    let word = match text.split_whitespace().next() {
        Some(word) => String::from(word),
        None => return Err(String::from("IndexError: list index out of range")),
    };
    match pyjson::args::python_float(&word) {
        Some(value) => Ok(value),
        None => Err(format!("ValueError: could not convert string to float: {}", pyjson::repr_text(&word))),
    }
}
