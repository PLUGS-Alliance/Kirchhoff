//! The core against Python's own answers (golden.rs).

use crate::golden::{BRIEF_SHA256, OBJECTS, OFFERED, PARTS, RESULTS, ROUNDS, TABLE, TEMPLATE};
use crate::{again, brief, command, hand_in_of, object_in, printed, round_row, table};
use pyjson::{loads, Value};

fn json(text: &str) -> Value {
    let Ok(value) = loads(text) else {
        panic!("not JSON: {}", text);
    };
    value
}

fn offered() -> Vec<String> {
    let Value::List(items) = json(OFFERED) else {
        panic!("not a list");
    };
    let mut kinds = Vec::new();
    for item in items {
        let Value::Text(kind) = item else {
            panic!("not a text");
        };
        kinds.push(kind);
    }
    kinds
}

#[test]
fn the_catalogue_and_the_brief_are_pythons() {
    let Ok(made) = table(&offered(), &json(&PARTS.concat())) else {
        panic!("no table");
    };
    assert!(made.as_str() == TABLE, "table:\n{}", made);
    let whole = brief(TEMPLATE, &made);
    assert!(sha256::hex(whole.as_bytes()).as_str() == BRIEF_SHA256);
}

#[test]
fn the_object_in_an_answer_is_pythons() {
    for (text, wanted) in OBJECTS {
        let got = pyjson::dumps(&object_in(text));
        assert!(got.as_str() == wanted, "{:?}: {} is not {}", text, got, wanted);
    }
}

#[test]
fn what_is_told_back_is_pythons() {
    for (result, wanted) in RESULTS {
        let Ok(said) = again(&json(result)) else {
            panic!("nothing told");
        };
        assert!(said.as_str() == wanted, "told:\n{}", said);
    }
}

#[test]
fn each_round_is_printed_and_kept_as_python_does() {
    let mut k = 0;
    for (answer, result, line, row) in ROUNDS {
        k += 1;
        let answer = json(answer);
        let Ok(hand_in) = hand_in_of(&answer) else {
            panic!("no hand-in");
        };
        let Ok(said) = printed("m", k, &hand_in, &answer) else {
            panic!("nothing printed");
        };
        assert!(said.as_str() == line, "{} is not {}", said, line);
        let prompt = format!("prompt {} é", k);
        let Ok(made) = round_row(k, "m", &answer, &prompt, &hand_in, &json(result)) else {
            panic!("no row");
        };
        let text = pyjson::dumps_indent(&made, 1);
        assert!(text.as_str() == row, "row:\n{}", text);
    }
}

#[test]
fn a_turn_has_no_tools_and_resumes_its_session() {
    let words = command("claude-opus-5-5", Some("high"), Some("s-1"));
    assert!(words.len() == 16);
    assert!(words[6].is_empty() && words[8].is_empty());
    assert!(words[12].as_str() == "--effort" && words[15].as_str() == "s-1");
    assert!(command("m", Some(""), None).len() == 12);
}
