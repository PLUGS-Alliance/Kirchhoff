//! Golden tests of the family's builder, which need no Python.
//!
//! `given/` holds a copy of the files that the builder reads (the larger ones in pieces, see `joined`), as they were when it was shown to give the same device
//! files and refusals as `bench/family.py` (see `family/README.md`). `golden/` holds the device files that Python built
//! from `hand-ins/` then, and what its `derive` made of the reference device. `cases.json` holds hand-ins that break
//! each rule, or keep them in odd ways, as edits on `hand-ins/reference.json`, with what Python said of each: the
//! refusals, or the parts of the device. So the tests check the builder's method on fixed data: a change to the live
//! data files doesn't break them.
//!
//! Each check is a function that returns what went wrong, so that a plain program can run them too.

use family::obj::{get, items_of, put, remove, text_of};
use family::py::{g, repr_float, round_even, si, text};
use family::{build, derive, Given, Refused};
use json::Json;

/// A file kept in pieces, joined again. Rattle can't yet prove a function that holds a string of much more than
/// 48 kB, nor an array of such strings, so `make_golden.py` cut each larger file into pieces of at most 40 kB, and
/// this macro pushes each piece in turn.
macro_rules! joined {
    ($($piece:expr),+) => {{
        let mut whole = String::new();
        $(whole.push_str($piece);)+
        whole
    }};
}

fn parsed(text: &str) -> Json {
    match json::parse(text) {
        Ok(value) => value,
        Err(fault) => panic!("{}", fault),
    }
}

fn written(value: &Json) -> String {
    let mut out = String::new();
    value.write(&mut out);
    out
}

pub fn given() -> Given {
    let catalogue = parsed(joined!(
        include_str!("given/parts.json.part1"),
        include_str!("given/parts.json.part2"),
        include_str!("given/parts.json.part3"),
        include_str!("given/parts.json.part4")
    ).as_str());
    Given {
        family: parsed(include_str!("given/family.json")),
        kinds: parsed(include_str!("given/kinds.json")),
        pins: parsed(include_str!("given/pins.json")),
        catalogue: match catalogue.get("parts") {
            Some(parts) => parts.clone(),
            None => panic!("the catalogue has no parts"),
        },
        reference: parsed(joined!(
            include_str!("given/micro-inverter.json.part1"),
            include_str!("given/micro-inverter.json.part2"),
            include_str!("given/micro-inverter.json.part3")
        ).as_str()),
    }
}

fn built(given: &Given, hand_in: &Json) -> Result<Json, Vec<String>> {
    let data = match given.read() {
        Ok(data) => data,
        Err(fault) => panic!("{}", fault),
    };
    match build(&data, hand_in) {
        Ok(device) => Ok(device),
        Err(Refused::Wrong(faults)) => Err(faults),
        Err(Refused::Broken(fault)) => panic!("{}", fault),
    }
}

/// What differs between the device file built from a hand-in and its golden copy, byte for byte.
fn same_device(name: &str, hand_in: &str, golden: &str) -> Vec<String> {
    match built(&given(), &parsed(hand_in)) {
        Ok(device) => {
            if written(&device).as_str() == golden.trim_end() {
                Vec::new()
            } else {
                vec![format!("{}: the device file differs from its golden copy", name)]
            }
        }
        Err(faults) => vec![format!("{}: refused: {}", name, faults.join("; "))],
    }
}

pub fn amounts() -> Vec<String> {
    let mut wrong = Vec::new();
    let read = [
        ("4.7 uF", Some(4.7e-6)),
        ("15 ms", Some(0.015)),
        ("93 %", Some(0.93)),
        ("12 parsecs", None),
        ("3.9.1 kohm", None),
        (".5 V", Some(0.5)),
        ("1e+16", None),
    ];
    for (said, wanted) in read {
        if si(said) != wanted {
            wrong.push(format!("si({:?}) is {:?}, not {:?}", said, si(said), wanted));
        }
    }
    let shown = [
        (g(0.0), "0"),
        (g(5.4e-6), "5.4e-06"),
        (g(170.0), "170"),
        (g(1234567.0), "1.23457e+06"),
        (g(0.0001), "0.0001"),
        (g(30.000000000000004), "30"),
        (repr_float(1e-5), "1e-05"),
        (repr_float(100000.0), "100000.0"),
        (repr_float(1e16), "1e+16"),
        (text(50000.0, "Hz"), "50 kHz"),
        (text(0.0, "%"), "0 %"),
        (text(0.05, "%"), "50 m%"),
    ];
    for (got, wanted) in shown {
        if got.as_str() != wanted {
            wrong.push(format!("{} is written {}", wanted, got));
        }
    }
    if round_even(2.5) != 2 || round_even(3.5) != 4 || round_even(1700.4) != 1700 {
        wrong.push(String::from("round_even doesn't round half to even"));
    }
    wrong
}

pub fn reference() -> Vec<String> {
    same_device("reference", include_str!("hand-ins/reference.json"), joined!(
        include_str!("golden/reference.json.part1"),
        include_str!("golden/reference.json.part2"),
        include_str!("golden/reference.json.part3")
    ).as_str())
}

pub fn last_night() -> Vec<String> {
    same_device("last-night", include_str!("hand-ins/last-night.json"), joined!(
        include_str!("golden/last-night.json.part1"),
        include_str!("golden/last-night.json.part2"),
        include_str!("golden/last-night.json.part3")
    ).as_str())
}

/// The reference hand-in with a case's edits made: each puts a value at a place, or drops the key there.
fn edited(reference: &Json, edits: &Json) -> Json {
    let mut hand_in = reference.clone();
    for edit in items_of(edits) {
        let at = items_of(edit.get("at").unwrap_or(&Json::Null));
        let dropped = match edit.get("drop") {
            Some(Json::Bool(true)) => true,
            _ => false,
        };
        let to = edit.get("to").cloned().unwrap_or(Json::Null);
        if at.is_empty() {
            hand_in = to;
            continue;
        }
        let mut node = &mut hand_in;
        let mut i = 0;
        while i + 1 < at.len() {
            let key = text_of(&at[i]).unwrap_or("");
            node = match family::obj::get_mut(node, key) {
                Some(inner) => inner,
                None => panic!("an edit goes through {}, which isn't there", key),
            };
            i += 1;
        }
        let last = text_of(&at[at.len() - 1]).unwrap_or("");
        if dropped {
            remove(node, last);
        } else {
            put(node, last, to);
        }
    }
    hand_in
}

pub fn cases() -> Vec<String> {
    let given = given();
    let reference = parsed(include_str!("hand-ins/reference.json"));
    let cases = parsed(joined!(
        include_str!("cases.json.part1"),
        include_str!("cases.json.part2")
    ).as_str());
    let mut wrong = Vec::new();
    let mut checked = 0;
    for case in items_of(&cases) {
        let name = case.get("name").and_then(text_of).unwrap_or("");
        let hand_in = edited(&reference, case.get("edits").unwrap_or(&Json::Null));
        let got = built(&given, &hand_in);
        match (case.get("refused"), got) {
            (Some(said), Err(faults)) => {
                let mut wanted = Vec::new();
                for line in items_of(said) {
                    wanted.push(String::from(text_of(line).unwrap_or("")));
                }
                if faults != wanted {
                    wrong.push(format!("{} was refused otherwise: {}", name, faults.join("; ")));
                }
            }
            (Some(_), Ok(_)) => wrong.push(format!("{} was built", name)),
            (None, Err(faults)) => wrong.push(format!("{} was refused: {}", name, faults.join("; "))),
            (None, Ok(device)) => {
                let mut names = Vec::new();
                if let Some(Json::Object(parts)) = device.get("parts") {
                    for (part, _) in parts {
                        names.push(Json::Text(part.clone()));
                    }
                }
                let wanted = case.get("parts").cloned().unwrap_or(Json::Null);
                if written(&Json::List(names)) != written(&wanted) {
                    wrong.push(format!("{} was built with other parts", name));
                }
            }
        }
        checked += 1;
    }
    if checked == 0 {
        wrong.push(String::from("cases.json holds no case"));
    }
    wrong
}

/// A hand-in part named as a board part is once marked would take that part's place. Python's builder lets it, and
/// builds a device without the board's part, so here the Rattle builder parts from it: it refuses the name.
pub fn board_name() -> Vec<String> {
    let mut hand_in = parsed(include_str!("hand-ins/reference.json"));
    let first = match hand_in.get("parts") {
        Some(Json::Object(fields)) if !fields.is_empty() => fields[0].clone(),
        _ => return vec![String::from("the reference hand-in has no parts")],
    };
    if let Some(parts) = family::obj::get_mut(&mut hand_in, "parts") {
        remove(parts, first.0.as_str());
        put(parts, "J1_B", first.1);
    }
    let wanted = vec![String::from("'J1_B' is no name for a part: use letters and digits")];
    match built(&given(), &hand_in) {
        Ok(_) => vec![String::from("a hand-in part named J1_B was built in place of the board's J1")],
        Err(faults) if faults == wanted => Vec::new(),
        Err(faults) => vec![format!("a hand-in part named J1_B was refused otherwise: {}", faults.join("; "))],
    }
}

/// A hand-in or a family file of another shape is refused by the name of its rig, and neither is built as a flyback.
pub fn other_shapes() -> Vec<String> {
    let mut wrong = Vec::new();
    let mut hand_in = parsed(include_str!("hand-ins/reference.json"));
    put(&mut hand_in, "rig", Json::Text(String::from("half-bridge")));
    let wanted = vec![String::from("the design is for the rig half-bridge, and this family's designs are for the rig flyback-bridge")];
    match built(&given(), &hand_in) {
        Ok(_) => wrong.push(String::from("a hand-in for a half-bridge was built as a flyback")),
        Err(faults) if faults == wanted => {}
        Err(faults) => wrong.push(format!("a hand-in for a half-bridge was refused otherwise: {}", faults.join("; "))),
    }
    let mut other = given();
    put(&mut other.family, "rig", Json::Text(String::from("half-bridge")));
    match other.read() {
        Ok(_) => wrong.push(String::from("the builder read a family of half-bridges")),
        Err(fault) if fault.contains("half-bridge") => {}
        Err(fault) => wrong.push(format!("a family of half-bridges was refused otherwise: {}", fault)),
    }
    remove(&mut other.family, "rig");
    if other.read().is_ok() {
        wrong.push(String::from("the builder read a family that names no rig"));
    }
    wrong
}

/// The refusals that state no rule of the brief: a model that reads only the brief can't know them.
const UNSTATED: [&str; 3] = ["alone", "both_ends", "reach"];

/// Each refusal names a line of the brief that states its rule, and that line is in the brief word for word. Those
/// in `UNSTATED` name none, and no other may join them unnoticed.
pub fn brief() -> Vec<String> {
    let family = parsed(include_str!("given/family.json"));
    let brief = include_str!("given/brief.md");
    let mut wrong = Vec::new();
    let refusals = match family.get("refusals") {
        Some(Json::Object(fields)) => fields.clone(),
        _ => return vec![String::from("the family file has no refusals")],
    };
    for (rule, said) in &refusals {
        if rule.as_str() == "about" {
            continue;
        }
        match said.get("brief") {
            Some(Json::Text(line)) => {
                if !brief.contains(line.as_str()) {
                    wrong.push(format!("the refusal {} quotes a line that the brief lacks: {}", rule, line));
                }
                if UNSTATED.contains(&rule.as_str()) {
                    wrong.push(format!("the refusal {} now names a line of the brief; take it from UNSTATED", rule));
                }
            }
            _ => {
                if !UNSTATED.contains(&rule.as_str()) {
                    wrong.push(format!("the refusal {} names no line of the brief", rule));
                }
            }
        }
    }
    wrong
}

pub fn derived() -> Vec<String> {
    let given = given();
    let data = match given.read() {
        Ok(data) => data,
        Err(fault) => panic!("{}", fault),
    };
    let device = match derive(&given.reference, &data) {
        Ok(device) => device,
        Err(fault) => return vec![format!("derive: {}", fault)],
    };
    let golden = parsed(include_str!("golden/derived.json"));
    let mut wrong = Vec::new();
    if let Json::Object(fields) = &golden {
        for (key, wanted) in fields {
            let got = get(&device, key.as_str()).cloned().unwrap_or(Json::Null);
            if written(&got) != written(wanted) {
                wrong.push(format!("derive: {} differs from its golden copy", key));
            }
        }
    }
    wrong
}

/// Every check, for a plain program to run.
pub fn all() -> Vec<String> {
    let mut wrong = amounts();
    wrong.extend(reference());
    wrong.extend(last_night());
    wrong.extend(cases());
    wrong.extend(board_name());
    wrong.extend(other_shapes());
    wrong.extend(brief());
    wrong.extend(derived());
    wrong
}

fn holds(wrong: Vec<String>) {
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn reads_and_writes_amounts_as_python_did() {
    holds(amounts());
}

#[test]
fn builds_the_reference() {
    holds(reference());
}

#[test]
fn builds_last_night() {
    holds(last_night());
}

#[test]
fn refuses_each_broken_rule_as_python_did() {
    holds(cases());
}

#[test]
fn refuses_a_board_part_s_name() {
    holds(board_name());
}

#[test]
fn refuses_another_shape_by_its_name() {
    holds(other_shapes());
}

#[test]
fn each_refusal_names_a_line_of_the_brief() {
    holds(brief());
}

#[test]
fn derives_the_sums_as_python_did() {
    holds(derived());
}
