//! A finding and a station, as bench/stations.py's `finding` and `station` give them. A station's verdict is `verdict::passes` of
//! its findings and of nothing else (src/verdict.rt, proved), and a finding's `holds` is its value against its
//! limit, judged before the value is rounded.

use crate::pyfmt::{repr, round_to};
use crate::verdict;
use json::{text, Json};

/// A number as Python keeps it: a whole number or a float.
#[derive(Clone, Copy)]
pub enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    pub fn value(&self) -> f64 {
        match self {
            Num::Int(n) => *n as f64,
            Num::Float(x) => *x,
        }
    }

    pub fn json(&self) -> Json {
        match self {
            Num::Int(n) => Json::Number(format!("{}", n)),
            Num::Float(x) => Json::Number(repr(*x)),
        }
    }
}

/// A JSON number's text as Python's `json` reads it: a whole number when it has no point and no exponent.
pub fn json_num(t: &str) -> Num {
    let mut whole = true;
    for c in t.chars() {
        if c == '.' || c == 'e' || c == 'E' {
            whole = false;
        }
    }
    if whole {
        if let Ok(n) = t.parse::<i64>() {
            return Num::Int(n);
        }
    }
    Num::Float(t.parse::<f64>().unwrap_or(0.0))
}

/// Python's `round(x, places)`: a whole number stays as it is.
pub fn round_num(x: Num, places: u32) -> Num {
    match x {
        Num::Int(n) => Num::Int(n),
        Num::Float(v) => Num::Float(round_to(v, places)),
    }
}

pub fn float(x: f64) -> Json {
    Json::Number(repr(x))
}

pub fn int(n: i64) -> Json {
    Json::Number(format!("{}", n))
}

#[derive(Clone)]
pub struct Finding {
    pub on: Vec<String>,
    pub what: String,
    /// Rounded to four places, as the file keeps it.
    pub value: f64,
    pub limit: Num,
    pub unit: String,
    pub at_most: bool,
    pub holds: bool,
}

/// One finding: whether the value is at most (or at least) the limit, then the value rounded to four places.
pub fn finding(on: &[String], what: &str, value: f64, limit: Num, unit: &str, at_most: bool) -> Finding {
    let holds = if at_most { value <= limit.value() } else { value >= limit.value() };
    Finding { on: on.to_vec(), what: String::from(what), value: round_to(value, 4), limit, unit: String::from(unit), at_most, holds }
}

pub fn on(place: &str) -> Vec<String> {
    vec![String::from(place)]
}

impl Finding {
    pub fn sense(&self) -> &str {
        if self.at_most { "at most" } else { "at least" }
    }

    pub fn json(&self) -> Json {
        let mut places = Vec::new();
        for place in &self.on {
            places.push(text(place.as_str()));
        }
        json::object(vec![
            ("on", Json::List(places)),
            ("what", text(self.what.as_str())),
            ("value", float(self.value)),
            ("limit", self.limit.json()),
            ("unit", text(self.unit.as_str())),
            ("sense", text(self.sense())),
            ("holds", Json::Bool(self.holds)),
        ])
    }
}

pub struct Station {
    pub name: String,
    pub says: String,
    pub findings: Vec<Finding>,
    pub figures: Json,
    /// What the station's verdict is when it was not run, or the run could not finish.
    pub given: Option<String>,
}

pub fn station(name: &str, says: String, findings: Vec<Finding>, figures: Vec<(String, Json)>) -> Station {
    Station { name: String::from(name), says, findings, figures: Json::Object(figures), given: None }
}

impl Station {
    pub fn verdict(&self) -> String {
        if let Some(given) = &self.given {
            return given.clone();
        }
        let mut holds = Vec::new();
        for f in &self.findings {
            holds.push(f.holds);
        }
        String::from(if verdict::passes(&holds) { "pass" } else { "fail" })
    }

    pub fn json(&self) -> Json {
        let mut all = Vec::new();
        for f in &self.findings {
            all.push(f.json());
        }
        json::object(vec![
            ("station", text(self.name.as_str())),
            ("verdict", text(self.verdict().as_str())),
            ("says", text(self.says.as_str())),
            ("findings", Json::List(all)),
            ("figures", self.figures.clone()),
        ])
    }
}
