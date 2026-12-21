//! The core against tests/planted.py's and tests/control.py's own answers, made by Python 3.11.3 on the same words.

use crate::finding::{figure, kind, why};
use crate::judge::judge;
use crate::report::{change_line, score, score_line, set_line, Verdicts};

/// The words of a trial, and the verdict and place that tests/planted.py gives them for the crate `board`.
const JUDGED: [(&str, &str, &str); 14] = [
    ("error: `a-b` has goals\nerror: `c` has goals that its tactic does not prove\n", "no proof", "a-b, c"),
    ("x\nerror: `` has goals\nerror: `ok` has goals", "no proof", "ok"),
    ("error: `spans\nlines` has goals\nerror: `next` has goals", "no proof", "spans\nlines, next"),
    ("error: `x` has goal\n", "BROKEN", "error: `x` has goal\n"),
    (" --> board/proofs/Lib.antt:12:3\n   --> board/proofs/Count.antt:7\n", "proof fails", "board/proofs/Lib.antt:12, board/proofs/Count.antt:7"),
    ("--> board/proofs/a:b:12\n --> board/proofs/c:x\n", "proof fails", "board/proofs/a:b:12"),
    ("  --> board/src/space.rt:44:5\n  --> board/proofs/Lib.antt:3\n", "BROKEN", "  --> board/src/space.rt:44:5\n  --> board/proofs/Lib.antt:3\n"),
    ("\t--> board/proofs/Lib.antt:1\n", "BROKEN", "\t--> board/proofs/Lib.antt:1\n"),
    ("-->  board/proofs/Lib.antt:1\n", "BROKEN", "-->  board/proofs/Lib.antt:1\n"),
    (" --> board/proofs/Lib.antt:\n --> board/proofs/xé.antt:9 more\n", "proof fails", "board/proofs/xé.antt:9"),
    ("warning: nothing\néééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééé", "BROKEN", "warning: nothing\nééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééééé"),
    ("", "BROKEN", ""),
    (" --> circuit/proofs/A.antt:1\n", "BROKEN", " --> circuit/proofs/A.antt:1\n"),
    ("anything", "passes", ""),
];

#[test]
fn trials_are_judged_as_planted_py_judges_them() {
    for (said, verdict, place) in JUDGED {
        let passes = said == "anything";
        let (v, w) = judge("board", passes, said);
        assert!(v.as_str() == verdict && w.as_str() == place, "{} / {}", v, w);
    }
}

/// A line, and the figure that tests/control.py reads in it, or its error.
const FIGURES: [(&str, bool, f64, &str); 15] = [
    ("fault: island 7: 4.50 s (at most 2 s)", true, 4.5, ""),
    ("a: b: 3 V (at most", true, 3.0, ""),
    (": 1.2.3 x (at most", false, 0.0, "ValueError: could not convert string to float: '1.2.3'"),
    ("x: 5 V(at most", true, 0.0, ""),
    ("x:  5 V (at most", true, 0.0, ""),
    ("x: 5 V  (at most", true, 0.0, ""),
    ("x: 5 V (at mostly", true, 5.0, ""),
    ("x: .5 mV (at most", true, 0.0, ""),
    ("x: 5 éV (at most 3)", true, 5.0, ""),
    ("y: 7 V (at least 3), z: 9 V (at most 4)", true, 9.0, ""),
    ("FAILS trip: 2 of 40", true, 0.0, ""),
    ("q: 1. A (at most", true, 1.0, ""),
    ("q: . A (at most", false, 0.0, "ValueError: could not convert string to float: '.'"),
    ("é: 12 é (at most", true, 12.0, ""),
    ("x: 3 V: 4 W (at most 2)", true, 4.0, ""),
];

#[test]
fn figures_are_read_as_control_py_reads_them() {
    for (line, read, value, error) in FIGURES {
        match figure(line, ": ", " (at most") {
            Ok(x) => assert!(read && x == value, "{}: {}", line, x),
            Err(why) => assert!(!read && why.as_str() == error, "{}: {}", line, why),
        }
    }
}

const KINDS: [(&str, &str); 17] = [
    ("fault: island 7: 4.50 s (at most 2 s)", "fault"),
    ("a: b: 3 V (at most", "a"),
    (": 1.2.3 x (at most", ""),
    ("x: 5 V(at most", "x"),
    ("x:  5 V (at most", "x"),
    ("x: 5 V  (at most", "x"),
    ("x: 5 V (at mostly", "x"),
    ("x: .5 mV (at most", "x"),
    ("x: 5 éV (at most 3)", "x"),
    ("y: 7 V (at least 3), z: 9 V (at most 4)", "y"),
    ("FAILS trip: 2 of 40", "FAILS trip"),
    ("q: 1. A (at most", "q"),
    ("q: . A (at most", "q"),
    ("é: 12 é (at most", "é"),
    ("x: 3 V: 4 W (at most 2)", "x"),
    ("no colon 1.5 here", "no colon  here"),
    ("jumps 3: of 40 bad", "jumps "),
];

#[test]
fn kinds_are_read_as_control_py_reads_them() {
    for (line, wanted) in KINDS {
        assert!(kind(line).as_str() == wanted, "{}", line);
    }
}

const WHYS: [(&str, &[&str]); 5] = [
    ("trip: 40\nFAILS trip: 2\n  fault: x: 1 s (at most 2 s)\r\n", &["FAILS trip: 2", "fault: x: 1 s (at most 2 s)"]),
    ("jumps 3: of 40 bad\r\n  see jump.json", &["jumps 3: of 40 bad", "see jump.json"]),
    ("", &["it stopped"]),
    ("\n\n", &["", ""]),
    ("a\u{1c}b cd  \t", &["a", "b", "c", "d"]),
];

#[test]
fn the_lines_of_a_refusal_are_picked_as_control_py_picks_them() {
    let starts = [String::from("FAILS"), String::from("fault:"), String::from("twin:")];
    for (said, wanted) in WHYS {
        let got = why(said, &starts);
        assert!(got.len() == wanted.len(), "{}", said);
        let mut k = 0;
        while k < got.len() {
            assert!(got[k].as_str() == wanted[k], "{}", got[k]);
            k += 1;
        }
    }
}

#[test]
fn the_lines_are_printed_as_planted_py_prints_them() {
    assert!(change_line("no proof", "a pad’s radius left out of the distance", "x, y").as_str() == "    no proof     a pad’s radius left out of the distance            x, y");
    assert!(change_line("passes", "nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn", "").as_str() == "    passes       nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn ");
    let mut verdicts = Verdicts::new();
    for (verdict, n) in [("passes", 6), ("no proof", 11), ("BROKEN", 7), ("proof fails", 7)] {
        let mut k = 0;
        while k < n {
            verdicts.add(verdict);
            k += 1;
        }
    }
    assert!(set_line(31, "bugs", &verdicts).as_str() == "31 bugs: 7 BROKEN, 11 no proof, 6 passes, 7 proof fails");
    match score(13, 31, 5, 13) {
        Ok(x) => assert!(score_line(13, 5, x).as_str() == "13 bugs missed, 5 false alarms, score 0.196"),
        Err(why) => panic!("{}", why),
    }
    match score(0, 31, 0, 13) {
        Ok(x) => assert!(score_line(0, 0, x).as_str() == "0 bugs missed, 0 false alarms, score 1.000"),
        Err(why) => panic!("{}", why),
    }
    match score(31, 31, 13, 13) {
        Ok(x) => assert!(score_line(31, 13, x).as_str() == "31 bugs missed, 13 false alarms, score 0.000"),
        Err(why) => panic!("{}", why),
    }
    match score(1, 3, 1, 3) {
        Ok(x) => assert!(score_line(1, 1, x).as_str() == "1 bugs missed, 1 false alarms, score 0.333"),
        Err(why) => panic!("{}", why),
    }
}

/// A run of stations, the first two on the code as it is, and what tests/control.py counts against each.
const STATIONS: [(&str, &str, bool, &str); 7] = [
    ("trip-quick", "FAILS trip: 2 of 40\n  fault: island 7: 2.00 s (at most 2 s)\n  fault: island 9: 3.10 s (at most 2 s)", false, "trip-quick: FAILS trip: 2 of 40"),
    ("wave-quick", "", false, "wave-quick: it stopped"),
    ("trip-quick", "FAILS trip: 2 of 40\n  fault: island 7: 3.80 s (at most 2 s)", true, ""),
    ("trip-quick", "FAILS trip: 2 of 40\n  fault: island 7: 3.90 s (at most 2 s)", true, "trip-quick: fault: island 7: 3.90 s (at most 2 s)"),
    ("wave-quick", "", true, ""),
    ("relay-quick", "fault: relay 2: welded", true, "relay-quick: fault: relay 2: welded"),
    ("trip-quick", "FAILS trip: 3 of 40", true, ""),
];

#[test]
fn findings_count_against_a_change_as_control_py_counts_them() {
    let value = match pyjson::loads(PLAN) {
        Ok(value) => value,
        Err(_) => panic!("PLAN is no JSON"),
    };
    let plan = match crate::plan::control_plan(&value) {
        Ok(plan) => plan,
        Err(why) => panic!("{}", why),
    };
    let mut known = crate::finding::Known::new();
    for (station, said, edited, wanted) in STATIONS {
        match crate::finding::refusal(&plan, &mut known, station, said, edited) {
            Ok(Some(line)) => assert!(line.as_str() == wanted, "{}", line),
            Ok(None) => assert!(wanted.is_empty(), "{}", wanted),
            Err(why) => panic!("{}", why),
        }
    }
}

/// A small plan in the shape of tests/control-faults.json.
const PLAN: &str = r#"{"stations": ["relay-quick", "trip-quick"], "leave_out": [".git", "bazel-*"], "crate": "control",
 "folders": ["src", "specs"], "plain": "src",
 "design": "devices/d.json", "proof": ["run", "//control:control.dev"], "build": ["build", "//twin"], "twin": "bazel-bin/twin/twin",
 "build_edit": {"file": "twin/BUILD.bazel", "old": "a", "new": "b"}, "proof_error": "error",
 "finding": {"starts": ["FAILS", "fault:", "twin:"], "figure": {"before": ": ", "after": " (at most"}, "worse": 1.25},
 "cases": [{"name": "s", "faulty": false, "edits": []}, {"name": "f", "faulty": true, "edits": [["wave.rt", "x", "y"]]}]}"#;

#[test]
fn faulty_cases_come_first_and_a_refused_fault_asks_no_more() {
    let value = match pyjson::loads(PLAN) {
        Ok(value) => value,
        Err(_) => panic!("PLAN is no JSON"),
    };
    let plan = match crate::plan::control_plan(&value) {
        Ok(plan) => plan,
        Err(why) => panic!("{}", why),
    };
    let turn = crate::plan::in_turn(&plan.cases);
    assert!(turn[0].name.as_str() == "f" && turn[1].name.as_str() == "s");
    assert!(plan.worse == 1.25 && plan.cases[1].edits[0].file.as_str() == "wave.rt");
    assert!(crate::ask::ask_next(true, &[false, false]));
    assert!(!crate::ask::ask_next(true, &[false, true]));
    assert!(crate::ask::ask_next(false, &[true, true]));
    let cases = [(String::from("a"), (true, false)), (String::from("b"), (true, true)), (String::from("c"), (false, true)), (String::from("d"), (false, false))];
    let m = crate::tally::missed(&cases);
    let a = crate::tally::alarms(&cases);
    assert!(m.len() == 1 && m[0].as_str() == "a" && a.len() == 1 && a[0].as_str() == "c");
    assert!(crate::tally::faulty(&cases).len() == 2 && crate::tally::sound(&cases).len() == 2);
}

/// What tests/control.py printed and wrote with the stand-in bazel and twin (see planted/README.md), and what
/// tests/planted.py printed with the stand-in trial.
const CONTROL_JSON: &str = include_str!("golden/control-planted.json");
const CONTROL_OUT: &str = include_str!("golden/control.out");
const PROOFS_OUT: &str = include_str!("golden/proofs.out");

fn texts_of(value: Option<&pyjson::Value>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(items) = value.and_then(|found| found.items()) {
        for one in items {
            if let Some(text) = one.as_text() {
                out.push(String::from(text));
            }
        }
    }
    out
}

#[test]
fn control_planted_json_and_the_lines_are_as_control_py_wrote_them() {
    let whole = match pyjson::loads(CONTROL_JSON) {
        Ok(whole) => whole,
        Err(_) => panic!("the golden control-planted.json is no JSON"),
    };
    let known = texts_of(whole.get("known"));
    let mut tried = Vec::new();
    if let Some(cases) = whole.get("cases").and_then(|found| found.items()) {
        for one in cases {
            let name = match one.get("name").and_then(|found| found.as_text()) {
                Some(name) => String::from(name),
                None => panic!("a case has no name"),
            };
            let faulty = matches!(one.get("faulty"), Some(pyjson::Value::Bool(true)));
            tried.push(crate::report::Tried { name, faulty, refused_by: texts_of(one.get("refused_by")) });
        }
    }
    let counts = crate::report::counted(&tried);
    assert!(crate::report::control_json(&known, &tried, &counts).as_str() == CONTROL_JSON);
    let mut lines = vec![crate::report::known_line(&known)];
    for one in &tried {
        lines.push(crate::report::case_line(one));
    }
    lines.push(crate::report::control_summary(&counts));
    let mut printed = lines.join("\n");
    printed.push('\n');
    assert!(printed.as_str() == CONTROL_OUT);
}

#[test]
fn the_sets_and_the_score_are_as_planted_py_printed_them() {
    // The sets' titles of tests/proof-faults.json, and the verdicts. A BROKEN line goes on over the lines of what the
    // trial said, so a line counts only if it is a title, a change's line, or one of the last lines, which start with
    // a figure.
    let titles = ["bugs", "harmless changes", "checkers that are too strict"];
    let verdicts = ["passes", "no proof", "proof fails", "BROKEN"];
    let mut counts: Vec<(Verdicts, usize)> = Vec::new();
    for _ in titles {
        counts.push((Verdicts::new(), 0));
    }
    let mut at = 0;
    let mut ended = Vec::new();
    for line in PROOFS_OUT.lines() {
        let mut k = 0;
        while k < titles.len() {
            if line.strip_prefix("  ") == Some(titles[k]) {
                at = k;
            }
            k += 1;
        }
        if let Some(change) = line.strip_prefix("    ") {
            let verdict: String = change.chars().take(11).collect();
            let gap: String = change.chars().skip(11).take(2).collect();
            if verdicts.contains(&verdict.trim_end()) && gap.as_str() == "  " {
                counts[at].0.add(verdict.trim_end());
                counts[at].1 += 1;
            }
        } else if line.starts_with(|c: char| c.is_ascii_digit()) {
            ended.push(String::from(line));
        }
    }
    let mut wanted = Vec::new();
    let mut k = 0;
    while k < titles.len() {
        wanted.push(set_line(counts[k].1, titles[k], &counts[k].0));
        k += 1;
    }
    let refused = |verdicts: &Verdicts| {
        let mut n = 0;
        for (verdict, count) in &verdicts.counts {
            if verdict.as_str() == "no proof" || verdict.as_str() == "proof fails" {
                n += count;
            }
        }
        n
    };
    let missed = counts[0].1 - refused(&counts[0].0);
    let alarms = refused(&counts[1].0);
    match score(missed, counts[0].1, alarms, counts[1].1) {
        Ok(x) => wanted.push(score_line(missed, alarms, x)),
        Err(why) => panic!("{}", why),
    }
    assert!(ended.len() == wanted.len(), "{} lines at the end", ended.len());
    let mut k = 0;
    while k < wanted.len() {
        assert!(ended[k].as_str() == wanted[k].as_str(), "{} / {}", ended[k], wanted[k]);
        k += 1;
    }
}

#[test]
fn a_file_named_with_its_folder_is_of_the_crate_and_one_without_is_of_the_plain_folder() {
    use crate::plan::place;
    let value = match pyjson::loads(PLAN) {
        Ok(value) => value,
        Err(_) => panic!("PLAN is no JSON"),
    };
    let plan = match crate::plan::control_plan(&value) {
        Ok(plan) => plan,
        Err(why) => panic!("{}", why),
    };
    assert!(plan.crate_folder.as_str() == "control" && plan.folders.len() == 2 && plan.folders[1].as_str() == "specs");
    assert!(place(&plan, "guard.rt").as_str() == "src/guard.rt");
    assert!(place(&plan, "specs/Lib.antt").as_str() == "specs/Lib.antt");
}
