//! The core against tests/keep.py's and tests/carry.py's own answers, made by Python 3.11.3 on the same values.

use crate::keep::{findings_text, rules, stations, summary, verdicts_text, without_paths, Rules};
use crate::kept::{failing, Verdict};
use crate::pairs::each_profile;
use crate::verdict::all_passed;
use pyjson::{loads, Value};

/// tests/run.json's `keep`, as it is in the file.
const KEEP: &str = r#"{"keep": {"twin": ["schematic", "trip", "heat"], "files": ["trip.json"], "looked_in": ["", "firmware", "circuit"],
 "circuit": "circuit/circuit.json", "factory": "factory", "bench": "stations.json", "device": "the run that verdicts.txt is of",
 "verdicts": {"pass": "pass", "fail": "fail", "not_run": "not run"}, "paths": {"machine": ["/home/", "/tmp/"], "refused": "/home/"}}}"#;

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
    match without_paths(&rules, "at /home/d/c/a\n", "{}", "/home/d/c", "/x") {
        Ok((text, told)) => assert!(text.as_str() == "at ./a\n" && told.as_str() == "{}"),
        Err(why) => panic!("{}", why),
    }
    assert!(without_paths(&rules, "at /home/d/q/a\n", "{}", "/home/d/c", "/x").is_err());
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
