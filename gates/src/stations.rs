//! A finding and a station, as `bench/stations.py`'s `finding` and `station` give them.

use crate::amount::{num, round_to};
use json::{object, text, Json};

#[derive(Clone)]
pub struct Finding {
    pub on: Vec<String>,
    pub what: String,
    /// Rounded to four places, as the file keeps it. `holds` was judged on the value before that.
    pub value: f64,
    pub limit: f64,
    pub unit: String,
    pub at_most: bool,
    pub holds: bool,
}

/// One finding. A limit is `at most` unless `at_most` is false.
pub fn finding(on: Vec<String>, what: String, value: f64, limit: f64, unit: &str, at_most: bool) -> Finding {
    let holds = if at_most { value <= limit } else { value >= limit };
    Finding { on, what, value: round_to(value, 4), limit, unit: String::from(unit), at_most, holds }
}

impl Finding {
    pub fn sense(&self) -> &str {
        if self.at_most { "at most" } else { "at least" }
    }

    pub fn to_json(&self) -> Json {
        let mut on = Vec::new();
        for place in &self.on {
            on.push(text(place.as_str()));
        }
        object(vec![
            ("on", Json::List(on)),
            ("what", text(self.what.as_str())),
            ("value", num(self.value)),
            ("limit", num(self.limit)),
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
}

impl Station {
    pub fn passes(&self) -> bool {
        for f in &self.findings {
            if !f.holds {
                return false;
            }
        }
        true
    }

    pub fn to_json(&self) -> Json {
        let mut all = Vec::new();
        for f in &self.findings {
            all.push(f.to_json());
        }
        object(vec![
            ("station", text(self.name.as_str())),
            ("verdict", text(if self.passes() { "pass" } else { "fail" })),
            ("says", text(self.says.as_str())),
            ("findings", Json::List(all)),
            ("figures", Json::Object(Vec::new())),
        ])
    }
}
