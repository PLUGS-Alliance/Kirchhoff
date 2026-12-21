//! The core against Python's own answers (golden.rs), and gate 1's contract on its own.

use crate::golden::CASES;
use crate::{report, stamp, Fault};
use pyjson::{loads, Value};

fn kept_of(text: &str) -> Vec<(String, Value)> {
    let Ok(Value::List(pairs)) = loads(text) else {
        panic!("the kept scores are not a list");
    };
    let mut kept = Vec::new();
    for pair in pairs {
        let Value::List(two) = pair else {
            panic!("a kept score is not a pair");
        };
        let Value::Text(name) = &two[0] else {
            panic!("a kept score has no name");
        };
        kept.push((name.clone(), two[1].clone()));
    }
    kept
}

#[test]
fn the_review_prints_what_python_prints() {
    for case in CASES {
        let kept = kept_of(case.kept);
        let record = match case.record {
            None => Err(Fault(String::from("FileNotFoundError: review/findings.json"))),
            Some(text) => match loads(text) {
                Ok(value) => Ok(value),
                Err(why) => Err(Fault(format!("json.decoder.JSONDecodeError: {}", why.text()))),
            },
        };
        // The keys as engine/engine.json's stamp.keys held them when these cases were written.
        let keys: Vec<String> = ["specification", "tests", "bench", "pool", "weights", "id"].iter().map(|k| String::from(*k)).collect();
        let (printed, status) = report(&kept, &keys, record, case.today);
        assert!(printed.as_str() == case.printed, "printed:\n{}\nPython printed:\n{}", printed, case.printed);
        match status {
            Ok(code) => assert!(format!("{}", code).as_str() == case.status, "status {} is not {}", code, case.status),
            Err(why) => assert!(case.status.starts_with("error"), "stopped ({}) where Python ended with {}", why.0, case.status),
        }
    }
}

#[test]
fn a_stamp_needs_every_field_true() {
    let keys: Vec<String> = vec![String::from("a"), String::from("b")];
    let names: Vec<String> = vec![String::from("b"), String::from("a"), String::from("c")];
    assert!(stamp::full(&names, &[true, true, false], &keys));
    assert!(!stamp::full(&names, &[true, false, true], &keys));
    assert!(!stamp::full(&names[..2], &[true], &keys));
    assert!(!stamp::full(&names[2..], &[true], &keys));
    assert!(stamp::full(&names, &[false, false, false], &[]));
}
