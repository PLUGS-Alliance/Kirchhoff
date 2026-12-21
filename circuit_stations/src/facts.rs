//! The facts that the stations read, from the files that hold them: bench/circuit.json (the mains, the rig, the
//! solver's settings, the figures that a part's sheet may lack, what each station runs), the nets' roles in
//! bench/family.json, which pins carry the main current in bench/kinds.json, and the tie in bench/board.json. The
//! Python Bench (bench/deck.py, judge.py, stations.py) reads the same files. The caller reads them; this keeps them.

use gates::amount::si;
use gates::circuit::Kinds;
use json::Json;

pub struct Facts {
    pub circuit: Json,
    pub family: Json,
    pub kinds: Kinds,
    pub board: Json,
    /// A resistor of this or less joins two grounds.
    pub ties: f64,
}

/// Which net plays which part: bench/family.json's `roles` and `sense`.
#[derive(Clone)]
pub struct Roles {
    pub panel: String,
    pub panel_return: String,
    pub line: String,
    pub neutral: String,
    pub link: String,
    pub link_return: String,
    pub bridge_return: String,
    pub path: Vec<String>,
    pub ground: String,
    pub supply: String,
    pub board_line: String,
}

pub fn path<'a>(value: &'a Json, keys: &[&str]) -> Result<&'a Json, String> {
    let mut found = value;
    for key in keys {
        found = match found.get(key) {
            Some(next) => next,
            None => return Err(format!("KeyError: '{}'", key)),
        };
    }
    Ok(found)
}

pub fn number(value: &Json) -> Result<f64, String> {
    match value {
        Json::Number(text) => match text.parse::<f64>() {
            Ok(x) => Ok(x),
            Err(_) => Err(format!("{} is no number", text)),
        },
        _ => Err(String::from("a fact that is no number")),
    }
}

pub fn text(value: &Json) -> Result<String, String> {
    match value {
        Json::Text(t) => Ok(t.clone()),
        _ => Err(String::from("a fact that is no text")),
    }
}

pub fn list(value: &Json) -> Result<&Vec<Json>, String> {
    match value {
        Json::List(items) => Ok(items),
        _ => Err(String::from("a fact that is no list")),
    }
}

impl Facts {
    pub fn new(circuit: Json, family: Json, kinds: &Json, board: Json) -> Result<Facts, String> {
        let ties = number(path(&board, &["ties", "value"])?)?;
        Ok(Facts { circuit, family, kinds: Kinds::from_json(kinds)?, board, ties })
    }

    /// A fact of bench/circuit.json, as written: `fact` in bench/deck.py.
    pub fn fact(&self, keys: &[&str]) -> Result<&Json, String> {
        path(&self.circuit, keys)
    }

    /// A figure of bench/circuit.json in SI units: `amount` in bench/deck.py.
    pub fn amount(&self, keys: &[&str]) -> Result<f64, String> {
        si(self.fact(keys)?)
    }

    /// A plain number of bench/circuit.json.
    pub fn number(&self, keys: &[&str]) -> Result<f64, String> {
        number(self.fact(keys)?)
    }

    pub fn text(&self, keys: &[&str]) -> Result<String, String> {
        text(self.fact(keys)?)
    }

    pub fn numbers(&self, keys: &[&str]) -> Result<Vec<f64>, String> {
        let mut out = Vec::new();
        for item in list(self.fact(keys)?)? {
            out.push(number(item)?);
        }
        Ok(out)
    }

    pub fn texts(&self, keys: &[&str]) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for item in list(self.fact(keys)?)? {
            out.push(text(item)?);
        }
        Ok(out)
    }

    /// The stations in the order they run: bench/circuit.json's `run.order`.
    pub fn order(&self) -> Result<Vec<String>, String> {
        self.texts(&["run", "order"])
    }

    /// The stations for a whole device file, which no hand-in is judged by: bench/circuit.json's `run.whole_device`.
    pub fn whole_device(&self) -> Result<Vec<String>, String> {
        self.texts(&["run", "whole_device"])
    }

    /// The stations that a hand-in is judged by: the order, without those for a whole device file.
    pub fn stations(&self) -> Result<Vec<String>, String> {
        let more = self.whole_device()?;
        let mut out = Vec::new();
        for name in self.order()? {
            if !more.contains(&name) {
                out.push(name);
            }
        }
        Ok(out)
    }

    pub fn roles(&self) -> Result<Roles, String> {
        let role = |name: &str| -> Result<String, String> { text(path(&self.family, &["roles", name])?) };
        let mut route = Vec::new();
        for item in list(path(&self.family, &["roles", "path"])?)? {
            route.push(text(item)?);
        }
        Ok(Roles {
            panel: role("panel")?,
            panel_return: role("panel_return")?,
            line: role("line")?,
            neutral: role("neutral")?,
            link: role("link")?,
            link_return: role("link_return")?,
            bridge_return: role("bridge_return")?,
            path: route,
            ground: text(path(&self.family, &["sense", "ground"])?)?,
            supply: text(path(&self.family, &["sense", "supply"])?)?,
            board_line: text(path(&self.family, &["board", "line"])?)?,
        })
    }
}
