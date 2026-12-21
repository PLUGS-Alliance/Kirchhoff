//! The viewer's facts, read from viewer/viewer.json: the file that viewer/model.py, sheet.py and symbols.py read
//! too, until they were retired. The type's widths and the sheet's sizes are read once into structs, since the drawing asks for them often; the
//! rest is read where it is used, by its path, as the Python reads `FACTS[...]`. A path that the file lacks is refused
//! with its name.

use crate::py::Fault;
use pyjson::Value;

/// The page's typeface: each letter's width in parts of the type size, and the sizes of the schematic's words.
pub struct Type {
    ascii: Vec<f64>,
    others: Vec<(char, f64)>,
    pub other: f64,
    pub bold: f64,
    pub reference: Value,
    pub value: Value,
    pub pin: Value,
    pub tag: Value,
}

impl Type {
    /// A letter's width, or `other` for a letter that the file doesn't list.
    pub fn width(&self, c: char) -> f64 {
        let point = c as usize;
        if point < self.ascii.len() {
            let w = self.ascii[point];
            if !w.is_nan() {
                return w;
            }
            return self.other;
        }
        for (letter, width) in &self.others {
            if *letter == c {
                return *width;
            }
        }
        self.other
    }
}

/// The schematic's sizes, in grid steps.
pub struct Sheet {
    pub width: i64,
    pub head: f64,
    pub says: f64,
    pub per_row: usize,
    pub names_only_from: usize,
    pub ground_has: String,
    pub grounds: Vec<String>,
    pub own_id: String,
    pub own_name: String,
}

pub struct Facts {
    pub all: Value,
    pub ty: Type,
    pub sheet: Sheet,
}

fn named(path: &[&str]) -> String {
    let mut out = String::from("viewer.json");
    for step in path {
        out.push_str("[\"");
        out.push_str(step);
        out.push_str("\"]");
    }
    out
}

/// The value at a path of names, in any value.
pub fn at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut here = value;
    for step in path {
        here = here.get(step)?;
    }
    Some(here)
}

fn float_at(all: &Value, path: &[&str]) -> Result<f64, Fault> {
    match at(all, path) {
        Some(v) => match pyjson::number(v) {
            Some(n) => Ok(n.float()),
            None => Err(format!("{} is not a number", named(path))),
        },
        None => Err(format!("{} is missing", named(path))),
    }
}

fn whole_at(all: &Value, path: &[&str]) -> Result<i64, Fault> {
    match at(all, path) {
        Some(Value::Int(text)) => match text.parse::<i64>() {
            Ok(n) => Ok(n),
            Err(_) => Err(format!("{} is too large", named(path))),
        },
        Some(_) => Err(format!("{} is not a whole number", named(path))),
        None => Err(format!("{} is missing", named(path))),
    }
}

impl Facts {
    /// Reads the text of viewer.json.
    pub fn read(text: &str) -> Result<Facts, Fault> {
        let all = match pyjson::loads(text) {
            Ok(v) => v,
            Err(fault) => return Err(format!("viewer.json can't be read: {}", fault.text())),
        };
        let mut ascii = vec![f64::NAN; 128];
        let mut others = Vec::new();
        let Some(Value::Object(widths)) = at(&all, &["type", "widths"]) else {
            return Err(format!("{} is not an object", named(&["type", "widths"])));
        };
        for (letter, width) in widths {
            let chars = pyre::chars_of(letter);
            let w = match pyjson::number(width) {
                Some(n) => n.float(),
                None => return Err(format!("the width of {} in viewer.json is not a number", letter)),
            };
            if chars.len() != 1 {
                continue; // a key of more than one letter is never one letter of a text
            }
            let c = chars[0];
            if (c as usize) < 128 {
                ascii[c as usize] = w;
            } else {
                others.push((c, w));
            }
        }
        let size = |k: &str| -> Result<Value, Fault> {
            match at(&all, &["type", "sizes", k]) {
                Some(v) => Ok(v.clone()),
                None => Err(format!("{} is missing", named(&["type", "sizes", k]))),
            }
        };
        let ty = Type {
            ascii,
            others,
            other: float_at(&all, &["type", "other"])?,
            bold: float_at(&all, &["type", "bold"])?,
            reference: size("ref")?,
            value: size("value")?,
            pin: size("pin")?,
            tag: size("tag")?,
        };
        let grounds = texts_of(&all, &["sheet", "grounds"])?;
        let sheet = Sheet {
            width: whole_at(&all, &["sheet", "width"])?,
            head: float_at(&all, &["sheet", "head"])?,
            says: float_at(&all, &["sheet", "says"])?,
            per_row: whole_at(&all, &["sheet", "per_row"])? as usize,
            names_only_from: whole_at(&all, &["sheet", "names_only_from"])? as usize,
            ground_has: text_of(&all, &["sheet", "ground_has"])?,
            grounds,
            own_id: text_of(&all, &["sheet", "own_block", "id"])?,
            own_name: text_of(&all, &["sheet", "own_block", "name"])?,
        };
        if sheet.per_row == 0 {
            return Err(String::from("viewer.json[\"sheet\"][\"per_row\"] is 0"));
        }
        Ok(Facts { all, ty, sheet })
    }

    pub fn value(&self, path: &[&str]) -> Result<&Value, Fault> {
        match at(&self.all, path) {
            Some(v) => Ok(v),
            None => Err(format!("{} is missing", named(path))),
        }
    }

    pub fn text(&self, path: &[&str]) -> Result<String, Fault> {
        text_of(&self.all, path)
    }

    pub fn texts(&self, path: &[&str]) -> Result<Vec<String>, Fault> {
        texts_of(&self.all, path)
    }

    pub fn whole(&self, path: &[&str]) -> Result<i64, Fault> {
        whole_at(&self.all, path)
    }

    pub fn number(&self, path: &[&str]) -> Result<f64, Fault> {
        float_at(&self.all, path)
    }

    /// The fields of an object, in their order.
    pub fn fields(&self, path: &[&str]) -> Result<&Vec<(String, Value)>, Fault> {
        match self.value(path)? {
            Value::Object(fields) => Ok(fields),
            _ => Err(format!("{} is not an object", named(path))),
        }
    }

    /// The items of a list.
    pub fn items(&self, path: &[&str]) -> Result<&Vec<Value>, Fault> {
        match self.value(path)? {
            Value::List(items) => Ok(items),
            _ => Err(format!("{} is not a list", named(path))),
        }
    }
}

fn text_of(all: &Value, path: &[&str]) -> Result<String, Fault> {
    match at(all, path) {
        Some(Value::Text(text)) => Ok(text.clone()),
        Some(_) => Err(format!("{} is not a text", named(path))),
        None => Err(format!("{} is missing", named(path))),
    }
}

fn texts_of(all: &Value, path: &[&str]) -> Result<Vec<String>, Fault> {
    match at(all, path) {
        Some(Value::List(items)) => {
            let mut out = Vec::new();
            for item in items {
                match item {
                    Value::Text(text) => out.push(text.clone()),
                    _ => return Err(format!("{} holds something that is not a text", named(path))),
                }
            }
            Ok(out)
        }
        Some(_) => Err(format!("{} is not a list", named(path))),
        None => Err(format!("{} is missing", named(path))),
    }
}

/// A text inside any value, by its path; `None` where it is missing or not a text.
pub fn text_in(value: &Value, path: &[&str]) -> Option<String> {
    match at(value, path) {
        Some(Value::Text(text)) => Some(text.clone()),
        _ => None,
    }
}
