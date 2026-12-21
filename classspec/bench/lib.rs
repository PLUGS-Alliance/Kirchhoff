//! `bench/test.py`'s tests of the scorecard (`bench/scorecard.py`, ported in src/scorecard.rs), as `#[test]` functions:
//! `the_scorecard_adds_up` and `a_requirement_names_a_figure_that_is_there`. The third, `the_scorecard_is_of_this_run`,
//! stays in Python: it checks that the kept results/micro-inverter/scorecard.json is what the program makes now of the
//! live files, and a test that sees only pinned copies can't see a stale file.
//!
//! `given/` holds copies of the live files these read, as they were on 21 December 2026: bench/classspec.json,
//! bench/scorecard.json, bench/weights.json, results/bench/*.json, results/micro-inverter/findings.json (in pieces of
//! 30 kB) and results/stages/05-teardown/summary.json.

use classspec::facts::Class;
use classspec::scorecard::{design, look_up, Card};
use classspec::value::{at, parse};
use engine::ports::{Refused, Store};
use pyjson::Value;

macro_rules! joined {
    ($($piece:expr),+) => {{
        let mut whole = String::new();
        $(whole.push_str($piece);)+
        whole
    }};
}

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

fn card() -> Card {
    // The given copy is from before the directions and the low line had their homes, and still holds them; the scorecard
    // draws nothing, so the low line is not given.
    let raw = given(include_str!("given/classspec.json"), "classspec.json");
    let better = sure(classspec::value::at(&raw, "better")).clone();
    let class = sure(Class::read(&raw, &better, None));
    sure(Card::read(&given(include_str!("given/scorecard.json"), "scorecard.json"), &class))
}

fn results() -> Vec<(&'static str, &'static str)> {
    vec![
        ("fable-5-2-round-1", include_str!("given/results/fable-5-2-round-1.json")),
        ("fable-5-2-round-3", include_str!("given/results/fable-5-2-round-3.json")),
        ("haiku-5-5-round-1", include_str!("given/results/haiku-5-5-round-1.json")),
        ("haiku-5-5-round-3", include_str!("given/results/haiku-5-5-round-3.json")),
        ("last-night", include_str!("given/results/last-night.json")),
        ("opus-5-5-round-1", include_str!("given/results/opus-5-5-round-1.json")),
        ("opus-5-5-round-3", include_str!("given/results/opus-5-5-round-3.json")),
        ("reference", include_str!("given/results/reference.json")),
        ("sonnet-5-5-round-1", include_str!("given/results/sonnet-5-5-round-1.json")),
        ("sonnet-5-5-round-3", include_str!("given/results/sonnet-5-5-round-3.json")),
    ]
}

fn float(value: &Value) -> f64 {
    match pyjson::number(value) {
        Some(n) => n.float(),
        None => panic!("{} is no number", pyjson::dumps(value)),
    }
}

fn list(value: &Value) -> Vec<Value> {
    match value.items() {
        Some(items) => items.clone(),
        None => Vec::new(),
    }
}

/// A Store that holds stage 5's summary where the scorecard looks for it, and nothing else.
struct Stages {
    folder: String,
    summary: String,
}

impl Stages {
    fn new(card: &Card) -> Stages {
        let file = |key: &str| match card.files.get(key) {
            Some(Value::Text(name)) => name.clone(),
            _ => panic!("scorecard.json names no {}", key),
        };
        Stages { folder: format!("{}/05-teardown", file("stages")), summary: file("stages_summary") }
    }

    fn path(&self) -> String {
        format!("{}/{}", self.folder, self.summary)
    }
}

impl Store for Stages {
    fn input(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        if path == self.path() {
            Ok(include_str!("given/stage-5-summary.json").as_bytes().to_vec())
        } else {
            Err(Refused(format!("{} is not held here", path)))
        }
    }
    fn hashed(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        self.input(path)
    }
    fn output(&mut self, _path: &str) -> Option<Vec<u8>> {
        None
    }
    fn write(&mut self, _path: &str, _bytes: &[u8]) -> Result<(), Refused> {
        Ok(())
    }
    fn exists(&mut self, path: &str) -> bool {
        path == self.path()
    }
    fn matching(&mut self, _pattern: &str) -> Result<Vec<String>, Refused> {
        Ok(Vec::new())
    }
    fn under(&mut self, folder: &str, ending: &str) -> Result<Vec<String>, Refused> {
        let path = self.path();
        Ok(if path.starts_with(&format!("{}/", folder)) && path.ends_with(ending) { vec![path] } else { Vec::new() })
    }
    fn ledger(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

#[test]
fn the_scorecard_adds_up() {
    // What each figure of merit adds has to multiply to the score that the run gave.
    let card = card();
    let weights = sure(at(&given(include_str!("given/weights.json"), "weights.json"), "index")).clone();
    let base = sure(at(&given(include_str!("given/results/reference.json"), "reference.json"), "figures")).clone();
    for (name, text) in results() {
        let kept = given(text, name);
        let got = sure(design(&card, &weights, &format!("results/bench/{}.json", name), &kept, &base));
        let whole: f64 = list(sure(at(&got, "merits"))).iter().map(|m| float(sure(at(m, "adds")))).product();
        assert!((whole - float(sure(at(&got, "index")))).abs() < 0.001, "{} {}", name, whole);
        let ranked = sure(at(&got, "ranked")).truthy();
        let passes = list(sure(at(&got, "gates"))).iter().all(|g| pyjson::str_of(sure(at(g, "verdict"))) == "pass");
        let must = list(sure(at(&got, "missing"))).iter().any(|m| sure(at(m, "must")).truthy());
        assert!(ranked == (float(sure(at(&got, "score"))) > 0.0) && ranked == (passes && !must), "{}", name);
    }
}

#[test]
fn a_requirement_names_a_figure_that_is_there() {
    // A requirement that points at nothing would look like one that holds.
    let card = card();
    let found = sure(at(
        &given(
            &joined!(
                include_str!("given/findings.json.part1"),
                include_str!("given/findings.json.part2"),
                include_str!("given/findings.json.part3"),
                include_str!("given/findings.json.part4"),
                include_str!("given/findings.json.part5"),
                include_str!("given/findings.json.part6"),
                include_str!("given/findings.json.part7")
            ),
            "findings.json",
        ),
        "stations",
    ))
    .clone();
    let mut store = Stages::new(&card);
    for check in [
        "{\"station\": \"nowhere\"}",
        "{\"station\": \"trip\", \"what\": \"a figure that was renamed\"}",
        "{\"stage\": 99, \"what\": \"anything\"}",
        "{\"stage\": 5, \"check\": \"teardown check\", \"what\": \"a figure that was renamed\"}",
    ] {
        assert!(look_up(&mut store, &card, &given(check, "a check"), &found).is_err(), "{} was found", check);
    }
    // The stage itself is there: a check that names it and no figure is found.
    assert!(look_up(&mut store, &card, &given("{\"stage\": 5, \"check\": \"teardown check\"}", "a check"), &found).is_ok());
    let mut worse = Vec::new();
    for station in list(&found) {
        let mut station = station.clone();
        if pyjson::str_of(sure(at(&station, "station"))) == "trip" {
            let mut findings = list(sure(at(&station, "findings")));
            if let Some(f) = findings.iter_mut().find(|f| pyjson::str_of(sure(at(f, "what"))) == "longest island") {
                f.put("holds", Value::Bool(false));
            }
            station.put("findings", Value::List(findings));
        }
        worse.push(station);
    }
    let got = sure(look_up(&mut store, &card, &given("{\"station\": \"trip\", \"what\": \"longest island\"}", "a check"), &Value::List(worse)));
    assert!(matches!(got.get("holds"), Some(Value::Bool(false))));
}
