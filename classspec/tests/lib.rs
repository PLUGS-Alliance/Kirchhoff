//! Golden tests of the class specification's scoring, the scorecard and the stations table, which need no Python, no
//! git and no file outside this folder.
//!
//! `given/` holds a copy of what the three programs read (the facts files, the weights, the class's merit rows, the
//! limits they take from the specification under the default profile, stage 4's world, and four kept designs as
//! bench/classspec.py left them), and `golden/` what Python made of it: STATIONS.md, each design's `class_spec`
//! block, the scorecard's view of each design and how often each comes first, and the requirements of a made-up list
//! with their look-ups and filled texts. classspec/README.md says how they were made. A change to the live data files
//! doesn't break these tests; a change to the method does.

use classspec::facts::{Class, Weights};
use classspec::judge::{judge, merit_rows};
use classspec::scorecard::{demands, design, sort_designs, steady, Card};
use classspec::value::{at, parse};
use engine::ports::{Refused, Store};
use pyjson::Value;

fn given(text: &str, name: &str) -> Value {
    match parse(text, name) {
        Ok(value) => value,
        Err(Refused(why)) => panic!("{}", why),
    }
}

fn sure<T>(said: Result<T, Refused>) -> T {
    match said {
        Ok(value) => value,
        Err(Refused(why)) => panic!("{}", why),
    }
}

fn class() -> Class {
    let raw = given(include_str!("given/classspec.json"), "classspec.json");
    // The given copy is from before the directions moved to engine/engine.json's score.better, and it still holds them:
    // the test gives them as the command lines give engine.json's.
    let better = sure(classspec::value::at(&raw, "better")).clone();
    let low_line = sure(classspec::value::float(sure(classspec::value::at(sure(classspec::value::at(&raw, "builds")), "low_line"))));
    sure(Class::read(&raw, &better, Some(low_line)))
}

fn weights_file() -> Value {
    given(include_str!("given/weights.json"), "weights.json")
}

fn card(class: &Class) -> Card {
    sure(Card::read(&given(include_str!("given/scorecard.json"), "scorecard.json"), class))
}

fn last_night() -> &'static str {
    include_str!("given/kept/last-night.json")
}

fn opus() -> &'static str {
    include_str!("given/kept/opus-5-5-round-3.json")
}

fn reference() -> &'static str {
    include_str!("given/kept/reference.json")
}

fn sonnet() -> &'static str {
    include_str!("given/kept/sonnet-5-5-round-3.json")
}

/// The four kept designs, in the order Python sorts their paths.
fn kept() -> Vec<(String, Value)> {
    vec![
        (String::from("last-night"), given(last_night(), "last-night.json")),
        (String::from("opus-5-5-round-3"), given(opus(), "opus-5-5-round-3.json")),
        (String::from("reference"), given(reference(), "reference.json")),
        (String::from("sonnet-5-5-round-3"), given(sonnet(), "sonnet-5-5-round-3.json")),
    ]
}

fn stations_md() -> &'static str {
    include_str!("golden/STATIONS.md")
}

fn design_0() -> &'static str {
    include_str!("golden/designs/0.json")
}

fn design_1() -> &'static str {
    include_str!("golden/designs/1.json")
}

fn design_2() -> &'static str {
    include_str!("golden/designs/2.json")
}

fn design_3() -> &'static str {
    include_str!("golden/designs/3.json")
}

/// The limits under the default profile, as the specification gave them when the goldens were made.
struct Limits(Value);

impl gates::data::Limits for Limits {
    fn limit(&self, key: &str) -> Result<f64, String> {
        match self.0.get(key) {
            Some(Value::Float(x)) => Ok(*x),
            Some(Value::Int(text)) => match text.parse::<f64>() {
                Ok(x) => Ok(x),
                Err(_) => Err(format!("{} is not a number", key)),
            },
            _ => Err(format!("no limit {}", key)),
        }
    }
}

/// A Store that holds no file: the made-up requirements below look up no stage, so nothing is read.
struct Nothing;

impl Store for Nothing {
    fn input(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        Err(Refused(format!("{} is not held here", path)))
    }
    fn hashed(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        Err(Refused(format!("{} is not held here", path)))
    }
    fn output(&mut self, _path: &str) -> Option<Vec<u8>> {
        None
    }
    fn write(&mut self, _path: &str, _bytes: &[u8]) -> Result<(), Refused> {
        Ok(())
    }
    fn exists(&mut self, _path: &str) -> bool {
        false
    }
    fn matching(&mut self, _pattern: &str) -> Result<Vec<String>, Refused> {
        Ok(Vec::new())
    }
    fn under(&mut self, _folder: &str, _ending: &str) -> Result<Vec<String>, Refused> {
        Ok(Vec::new())
    }
    fn ledger(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// What went wrong between a value and Python's, or nothing: compared as Python writes them, so key order, ints and
/// floats all count.
fn differs(what: &str, ours: &Value, python: &Value) -> Option<String> {
    let (a, b) = (pyjson::dumps(ours), pyjson::dumps(python));
    if a == b {
        None
    } else {
        Some(format!("{}: ours {} / Python's {}", what, a, b))
    }
}

pub fn stations_table() -> Option<String> {
    let limits = Limits(given(include_str!("given/limits.json"), "limits.json"));
    let text = sure(classspec::stations::table(
        &given(include_str!("given/stations.json"), "stations.json"),
        &given(include_str!("given/test.json"), "test.json"),
        &given(include_str!("given/rating.json"), "rating.json"),
        &limits,
    ));
    if text.as_str() == stations_md() {
        None
    } else {
        Some(String::from("STATIONS.md is not Python's"))
    }
}

pub fn class_spec() -> Option<String> {
    let class = class();
    let weights = sure(Weights::read(&weights_file(), "index", &class));
    let merits = sure(merit_rows(&given(include_str!("given/merits.json"), "merits.json"), &class));
    let golden = given(include_str!("golden/class_spec.json"), "class_spec.json");
    let kept = kept();
    let mut shares = Vec::new();
    let mut line = String::new();
    for (name, _) in &kept {
        let block = sure(at(&golden, name));
        line = sure(classspec::value::text(sure(at(block, "specification"))));
        shares.push(match sure(at(sure(at(block, "core")), "builds_that_pass")) {
            Value::Null => None,
            other => Some(sure(classspec::value::float(other))),
        });
    }
    let judged = sure(judge(&kept, &shares, &class, &weights, &merits, &line));
    for one in &judged {
        if let Some(wrong) = differs(&one.name, &one.class_spec, sure(at(&golden, &one.name))) {
            return Some(wrong);
        }
    }
    None
}

pub fn designs() -> Option<String> {
    let class = class();
    let card = card(&class);
    let weights = sure(at(&weights_file(), "index")).clone();
    let kept = kept();
    let base = sure(at(&kept[2].1, "figures")).clone();
    let mut designs = Vec::new();
    for (name, result) in &kept {
        designs.push(sure(design(&card, &weights, &format!("given/kept/{}.json", name), result, &base)));
    }
    sure(sort_designs(&mut designs));
    let golden = [design_0(), design_1(), design_2(), design_3()];
    let mut i = 0;
    while i < designs.len() {
        if let Some(wrong) = differs("a design", &designs[i], &given(golden[i], "a design")) {
            return Some(wrong);
        }
        i += 1;
    }
    differs("first under any weights", &sure(steady(&card, &designs)), &given(include_str!("golden/first.json"), "first.json"))
}

pub fn requirements() -> Option<String> {
    let class = class();
    let card = card(&class);
    let made_up = given(include_str!("given/demands.json"), "demands.json");
    let said = sure(demands(&mut Nothing, &card, sure(at(&made_up, "told")), sure(at(&made_up, "found")), sure(at(&made_up, "kept"))));
    differs("the requirements", &said, &given(include_str!("golden/demands.json"), "demands.json"))
}

#[cfg(test)]
mod tests {
    fn check(wrong: Option<String>) {
        if let Some(why) = wrong {
            panic!("{}", why);
        }
    }

    #[test]
    fn stations_table_is_python_s() {
        check(super::stations_table());
    }

    #[test]
    fn class_spec_is_python_s() {
        check(super::class_spec());
    }

    #[test]
    fn designs_and_first_under_any_weights_are_python_s() {
        check(super::designs());
    }

    #[test]
    fn requirements_are_looked_up_and_filled_as_python_does() {
        check(super::requirements());
    }
}
