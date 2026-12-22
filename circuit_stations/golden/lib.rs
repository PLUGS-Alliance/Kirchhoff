//! Golden tests: the whole device file devices/micro-inverter.json, with the facts in given/ (copies of bench/'s)
//! and the limits in limits.json, judged by every station with a solver that answers nothing. What the Python Bench
//! gives the same file that way is kept here: each deck's name and sha256 (decks.json) and each station (stations.json).
//! So the decks are Python's byte for byte, and the stations that need no answer (the stage, the small parts) are its
//! too, but for one rule: since Bench version 2 (outcomes/VERSION-2.md) the control board's rule 4 judges what the
//! transistor of a relay's coil sees, where Python's counted the diodes. Its three findings, and `stray` in
//! given/board.json, are this code's own. The decks are also checked to name only the design's parts and nets, and the rig's own.

use circuit_stations::facts::Facts;
use circuit_stations::Limits;
use json::{parse, Json};
use solver::{Solver, Told};

macro_rules! joined {
    ($($piece:expr),+) => {{
        let mut whole = String::new();
        $(whole.push_str($piece);)+
        whole
    }};
}

fn parsed(text: &str) -> Json {
    match parse(text) {
        Ok(value) => value,
        Err(why) => panic!("a golden file is no JSON: {}", why),
    }
}

/// The limits as bench/spec.py's `L` and `T` gave them under the default profile.
struct Kept {
    file: Json,
}

impl Limits for Kept {
    fn limit(&self, key: &str) -> Result<f64, String> {
        match self.file.get("limits").and_then(|l| l.get(key)) {
            Some(found) => circuit_stations::facts::number(found),
            None => Err(format!("no limit {}", key)),
        }
    }

    fn table(&self, key: &str) -> Result<Json, String> {
        match self.file.get("tables").and_then(|t| t.get(key)) {
            Some(found) => Ok(found.clone()),
            None => Err(format!("no table {}", key)),
        }
    }
}

/// A solver that keeps each deck and answers none, as the Python golden's did.
struct Keeping {
    decks: Vec<(String, String)>,
}

impl Solver for Keeping {
    fn solve(&mut self, decks: &[(String, String)], _workers: usize) -> Vec<Told> {
        let mut out = Vec::new();
        for (name, text) in decks {
            self.decks.push((name.clone(), text.clone()));
            out.push(Told { name: name.clone(), answer: Err(String::from("no answer in the golden test")), said: String::new() });
        }
        out
    }
}

fn device() -> Json {
    parsed(&joined!(include_str!("device.json.part1"), include_str!("device.json.part2"), include_str!("device.json.part3")))
}

fn facts() -> Facts {
    let made = Facts::new(
        parsed(include_str!("given/circuit.json")),
        parsed(include_str!("given/family.json")),
        &parsed(include_str!("given/kinds.json")),
        parsed(include_str!("given/board.json")),
    );
    match made {
        Ok(facts) => facts,
        Err(why) => panic!("the facts: {}", why),
    }
}

fn judged() -> (Json, Vec<(String, String)>) {
    let limits = Kept { file: parsed(include_str!("limits.json")) };
    let mut solver = Keeping { decks: Vec::new() };
    let facts = facts();
    let only = match facts.order() {
        Ok(order) => order,
        Err(why) => panic!("the facts: {}", why),
    };
    let device = device();
    let found = match circuit_stations::judge(&device, &facts, &limits, &mut solver, &only, 1) {
        Ok(found) => found,
        Err(why) => panic!("the stations stopped: {}", why),
    };
    let stage = match circuit_stations::stage(&device, &facts, &limits) {
        Ok(stage) => stage,
        Err(why) => panic!("the stage: {}", why),
    };
    let mut stations = vec![stage];
    if let Some(Json::List(all)) = found.get("stations") {
        for station in all {
            let Json::Object(fields) = station else {
                continue;
            };
            let mut kept = Vec::new();
            for (key, value) in fields {
                if key.as_str() != "seconds" {
                    kept.push((key.clone(), value.clone()));
                }
            }
            stations.push(Json::Object(kept));
        }
    }
    (Json::Object(vec![(String::from("stations"), Json::List(stations))]), solver.decks)
}

fn written(value: &Json) -> String {
    let mut out = String::new();
    value.write(&mut out);
    out
}

#[test]
fn the_decks_are_pythons_byte_for_byte() {
    let (_, decks) = judged();
    let kept = parsed(include_str!("decks.json"));
    let Json::List(kept) = kept else {
        panic!("decks.json is no list");
    };
    assert!(kept.len() == decks.len(), "{} decks, and Python wrote {}", decks.len(), kept.len());
    let mut k = 0;
    while k < kept.len() {
        let (name, sha) = match &kept[k] {
            Json::List(row) => match (row.first(), row.get(1)) {
                (Some(Json::Text(name)), Some(Json::Text(sha))) => (name.clone(), sha.clone()),
                _ => panic!("a row of decks.json is not [name, sha256]"),
            },
            _ => panic!("a row of decks.json is not [name, sha256]"),
        };
        assert!(decks[k].0 == name, "deck {} is {}, and Python's is {}", k, decks[k].0, name);
        assert!(sha256::hex(decks[k].1.as_bytes()) == sha, "the deck {} differs from Python's", name);
        k += 1;
    }
}

#[test]
fn the_stations_are_pythons() {
    let (stations, _) = judged();
    let kept = parsed(&joined!(include_str!("stations.json.part1"), include_str!("stations.json.part2")));
    let (mine, python) = (written(&stations), written(&kept));
    if mine != python {
        let a: Vec<char> = mine.chars().collect();
        let b: Vec<char> = python.chars().collect();
        let mut at = 0;
        while at < a.len() && at < b.len() && a[at] == b[at] {
            at += 1;
        }
        let from = if at > 200 { at - 200 } else { 0 };
        let mine_near: String = a[from..(at + 200).min(a.len())].iter().collect();
        let python_near: String = b[from..(at + 200).min(b.len())].iter().collect();
        panic!("the stations differ from Python's at {}:\n  Rattle: {}\n  Python: {}", at, mine_near, python_near);
    }
}

/// A deck's nodes: each element's, from its line. A line that starts with `*`, `.` or `+` names none.
fn nodes(line: &str) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some(first) = words.first() else {
        return Vec::new();
    };
    let count = match first.chars().next().map(|c| c.to_ascii_uppercase()) {
        Some('R') | Some('C') | Some('L') | Some('D') | Some('V') | Some('B') | Some('I') => 2,
        Some('S') | Some('E') | Some('G') => 4,
        _ => 0,
    };
    let mut out = Vec::new();
    let mut k = 1;
    while k <= count && k < words.len() {
        out.push(words[k].to_lowercase());
        k += 1;
    }
    out
}

/// The nodes that the deck makes for its rig round the design: the mains and its plug, the network that a test
/// house measures noise with, the combination wave's generator, the stage's drive, the pulled plug and the short.
const RIG: [&str; 17] = [
    "mains", "mains_l", "earth", "plug", "plug_l", "plug_n", "plug_l_50", "plug_n_50", "plug_l_m", "plug_n_m", "plugl_s", "plugn_s",
    "wayp", "wayn", "broken", "broken_s", "gen_",
];

#[test]
fn the_decks_name_only_the_designs_parts_and_nets_and_the_rigs() {
    let (_, decks) = judged();
    let device = device();
    let low = |name: &str| circuit_stations::design::low(name);
    let mut nets = Vec::new();
    if let Some(Json::List(all)) = device.get("nets") {
        for net in all {
            if let Some(Json::Text(name)) = net.get("name") {
                nets.push(low(name.as_str()));
            }
        }
    }
    let mut parts = Vec::new();
    if let Some(Json::Object(all)) = device.get("parts") {
        for (name, _) in all {
            parts.push(low(name.as_str()));
        }
    }
    for (name, text) in &decks {
        for line in text.lines() {
            if line.starts_with('*') || line.starts_with('.') || line.starts_with('+') {
                continue;
            }
            for node in nodes(line) {
                let known = node == "0"
                    || nets.contains(&node)
                    || parts.iter().any(|p| node.starts_with(p.as_str()))
                    || RIG.iter().any(|r| if r.ends_with('_') { node.starts_with(r) } else { node == *r });
                assert!(known, "the deck {} names the node {}, which is neither the design's nor the rig's: {}", name, node, line);
            }
        }
    }
}
