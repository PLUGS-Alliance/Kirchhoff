//! The core against tests/keep.py's and tests/carry.py's own answers, made by Python 3.11.3 on the same values.

use crate::keep::{findings_text, rules, stations, summary, verdicts_text, without_paths, Rules};
use crate::kept::{failing, Verdict};
use crate::pairs::each_profile;
use crate::verdict::all_passed;
use pyjson::{loads, Value};

/// tests/run.json's `keep`, as it is in the file, but with `users` for the top folder of the people's homes.
const KEEP: &str = r#"{"keep": {"twin": ["schematic", "trip", "heat"], "files": ["trip.json"], "looked_in": ["", "firmware", "circuit"],
 "circuit": "circuit/circuit.json", "factory": "factory", "bench": "stations.json", "device": "the run that verdicts.txt is of",
 "verdicts": {"pass": "pass", "fail": "fail", "not_run": "not run"}, "paths": {"machine": ["users", "tmp"], "refused": "users"}}}"#;

fn kept_rules() -> Rules {
    match loads(KEEP) {
        Ok(value) => match rules(&value) {
            Ok(rules) => rules,
            Err(why) => panic!("{}", why),
        },
        Err(_) => panic!("KEEP is no JSON"),
    }
}

const FOUND: [&str; 3] = [
    r#"{"station": "trip", "verdict": "fail", "says": "é at /tmp/c/x", "findings": [{"what": "a", "holds": false}, {"what": "b", "holds": true}], "figures": {}}"#,
    r#"{"station": "trip-hydro-one", "verdict": "pass", "says": "ok", "findings": [], "figures": {"x": 1.5e-7, "y": 100.0, "z": 12345678901234567890}}"#,
    r#"{"station": "papers", "verdict": "not run", "says": "", "findings": [{"q": 1}]}"#,
];

fn found() -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for text in FOUND {
        match loads(text) {
            Ok(value) => out.push((String::from("a findings file"), value)),
            Err(_) => panic!("a finding is no JSON"),
        }
    }
    out
}

/// `json.dumps({'device': ..., 'stations': found}, indent=1)`, from Python.
const TOLD: &str = "{\n \"device\": \"the run that verdicts.txt is of\",\n \"stations\": [\n  {\n   \"station\": \"trip\",\n   \"verdict\": \"fail\",\n   \"says\": \"\\u00e9 at /tmp/c/x\",\n   \"findings\": [\n    {\n     \"what\": \"a\",\n     \"holds\": false\n    },\n    {\n     \"what\": \"b\",\n     \"holds\": true\n    }\n   ],\n   \"figures\": {}\n  },\n  {\n   \"station\": \"trip-hydro-one\",\n   \"verdict\": \"pass\",\n   \"says\": \"ok\",\n   \"findings\": [],\n   \"figures\": {\n    \"x\": 1.5e-07,\n    \"y\": 100.0,\n    \"z\": 12345678901234567890\n   }\n  },\n  {\n   \"station\": \"papers\",\n   \"verdict\": \"not run\",\n   \"says\": \"\",\n   \"findings\": [\n    {\n     \"q\": 1\n    }\n   ]\n  }\n ]\n}";

#[test]
fn findings_json_is_python_s() {
    let made = findings_text(&kept_rules(), &found());
    assert!(made.as_str() == TOLD, "{}", made);
}

#[test]
fn verdicts_txt_is_python_s() {
    let said = [Some(String::from("  schematic holds \n\n")), None, Some(String::from("a\nb\n"))];
    let made = verdicts_text(&kept_rules(), &said);
    assert!(made.as_str() == "== schematic\nschematic holds\n== trip\nnot run\n== heat\na\nb\n", "{}", made);
}

#[test]
fn paths_are_taken_out_as_python_takes_them_out() {
    let rules = kept_rules();
    let told = findings_text(&rules, &found());
    match without_paths(&rules, "== schematic\nschematic holds\n", &told, "/tmp/c", "/tmp/b") {
        Ok((_, told)) => assert!(told.as_str() == TOLD.replace("/tmp/c", ".").as_str()),
        Err(why) => panic!("{}", why),
    }
    match without_paths(&rules, "at /users/d/c/a\n", "{}", "/users/d/c", "/x") {
        Ok((text, told)) => assert!(text.as_str() == "at ./a\n" && told.as_str() == "{}"),
        Err(why) => panic!("{}", why),
    }
    assert!(without_paths(&rules, "at /users/d/q/a\n", "{}", "/users/d/c", "/x").is_err());
    match without_paths(&rules, "at /tmp/q/a\n", "B /tmp/b", "/tmp/c", "/tmp/b") {
        Ok((text, told)) => assert!(text.as_str() == "at /tmp/q/a\n" && told.as_str() == "B ."),
        Err(why) => panic!("{}", why),
    }
}

#[test]
fn the_summary_is_python_s() {
    match stations(&kept_rules(), &found()) {
        Ok(read) => {
            let made = summary(&read);
            assert!(made.as_str() == "3 stations with figures, 3 figures. Failing: trip", "{}", made);
        }
        Err(why) => panic!("{}", why),
    }
}

#[test]
fn a_station_that_did_not_finish_is_refused() {
    let rules = kept_rules();
    for text in [
        r#"{"station": "trip", "says": "", "findings": []}"#,
        r#"{"station": "trip", "verdict": "running", "says": "", "findings": []}"#,
        r#"{"station": "trip", "verdict": "pass", "says": ""}"#,
        r#"{"verdict": "pass", "says": "", "findings": []}"#,
    ] {
        let Ok(value) = loads(text) else {
            panic!("no JSON");
        };
        let mut all = found();
        all.push((String::from("the last file"), value));
        assert!(stations(&rules, &all).is_err());
    }
}

#[test]
fn the_three_proved_functions_give_what_they_promise() {
    let made = each_profile(4, 7);
    assert!(made.len() == 28);
    assert!(made[0] == (0, 0) && made[7] == (1, 0) && made[27] == (3, 6));
    assert!(all_passed(&[0, 0, 0]));
    assert!(!all_passed(&[0, 1, 0]));
    assert!(all_passed(&[]));
    let named = [(String::from("a"), Verdict::Fail), (String::from("b"), Verdict::NotRun), (String::from("c"), Verdict::Fail)];
    let bad = failing(&named);
    assert!(bad.len() == 2 && bad[0].as_str() == "a" && bad[1].as_str() == "c");
}

/// The plan of tests/run.json (a copy, golden/run.json), against the commands that tests/carry.py starts, as a stand-in
/// for `subprocess.run` saw them (golden/quick.json and golden/full.json): the same twin commands, each as many times,
/// in each lane's order; the firmware built into the same folder; ngspice on the same folders.
fn same_commands(quick: bool, golden: &str) {
    use crate::plan::{read, twin_words, Action};
    let parsed = |text: &str| match loads(text) {
        Ok(value) => value,
        Err(_) => panic!("a golden file is no JSON"),
    };
    let run = parsed(include_str!("golden/run.json"));
    let stations = parsed(include_str!("golden/stations.json"));
    let wanted = parsed(golden);
    let profiles: Vec<String> = ["bc-hydro", "hydro-quebec", "fortisalberta", "hydro-one"].iter().map(|p| String::from(*p)).collect();
    let plan = match read(&run, &stations, &profiles, quick) {
        Ok(plan) => plan,
        Err(why) => panic!("{}", why),
    };
    let words = |value: &Value| -> Vec<String> {
        let mut out = Vec::new();
        if let Some(items) = value.items() {
            for one in items {
                if let Some(text) = one.as_text() {
                    out.push(String::from(text));
                }
            }
        }
        out
    };
    let mut started: Vec<Vec<String>> = Vec::new();
    if let Some(items) = wanted.get("twin").and_then(|v| v.items()) {
        for one in items {
            started.push(words(one));
        }
    }
    // Every lane: its twin commands, in its order, are the stand-in's, in the order they started.
    let mut all: Vec<&Action> = Vec::new();
    for one in &plan.first {
        all.push(one);
    }
    let mut lanes: Vec<Vec<&Action>> = Vec::new();
    for lane in &plan.lanes {
        let mut mine = Vec::new();
        for one in &lane.actions {
            mine.push(one);
            all.push(one);
        }
        lanes.push(mine);
    }
    for one in &plan.last {
        all.push(one);
    }
    let made = |action: &Action| -> Option<Vec<String>> {
        match action {
            Action::Twin(step) => Some(twin_words(step, "OUT/micro-inverter.json", "OUT", "OUT/firmware")),
            _ => None,
        }
    };
    let mut planned: Vec<Vec<String>> = Vec::new();
    for one in &all {
        if let Some(command) = made(one) {
            planned.push(command);
        }
    }
    assert!(planned.len() == started.len(), "{} and {}", planned.len(), started.len());
    for command in &planned {
        let times = |list: &Vec<Vec<String>>| list.iter().filter(|other| *other == command).count();
        assert!(times(&planned) == times(&started), "{}", command.join(" "));
    }
    for lane in &lanes {
        let mut at = 0;
        for one in lane {
            if let Some(command) = made(one) {
                let mut found = false;
                while at < started.len() && !found {
                    found = started[at] == command;
                    at += 1;
                }
                assert!(found, "out of order: {}", command.join(" "));
            }
        }
    }
    let mut built = Vec::new();
    let mut solved = Vec::new();
    for one in &all {
        match one {
            Action::Build { folder } => built.push(format!("OUT/{}", folder)),
            Action::Solve { folder } => solved.push(format!("OUT/{}", folder)),
            _ => {}
        }
    }
    let mut others = Vec::new();
    if let Some(items) = wanted.get("other").and_then(|v| v.items()) {
        for one in items {
            others.push(words(one));
        }
    }
    assert!(built.len() == 1 && others[0].last() == Some(&built[0]));
    assert!(solved.len() == 2 && others[1].last() == Some(&solved[0]) && others[2].last() == Some(&solved[1]));
}

#[test]
fn a_quick_run_starts_what_carry_py_starts() {
    same_commands(true, include_str!("golden/quick.json"));
}

#[test]
fn a_full_run_starts_what_carry_py_starts() {
    same_commands(false, include_str!("golden/full.json"));
}

/// The headline names the limit that golden/run.json's verdict gives, with its figure written as Python's `format(x, 'g')`:
/// the limits file's 160 ms, read by //spec as 160 times 0.001, is "0.16 s trip", as carry.py printed it.
#[test]
fn the_headline_names_the_limit_as_python_writes_it() {
    use crate::plan::read;
    let parsed = |text: &str| match loads(text) {
        Ok(value) => value,
        Err(_) => panic!("a golden file is no JSON"),
    };
    let run = parsed(include_str!("golden/run.json"));
    let stations = parsed(include_str!("golden/stations.json"));
    let profiles: Vec<String> = vec![String::from("bc-hydro")];
    let plan = match read(&run, &stations, &profiles, true) {
        Ok(plan) => plan,
        Err(why) => panic!("{}", why),
    };
    assert!(plan.verdict.limit.as_str() == "island");
    assert!(plan.verdict.headline_with(160.0 * 0.001).as_str() == "0.16 s trip");
    assert!(plan.verdict.headline_with(2.0).as_str() == "2 s trip");
}
