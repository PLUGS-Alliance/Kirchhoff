//! The core against Python's own answers (golden.rs).

use crate::golden::{KEEP, NAMES, TABLE};
use crate::{keep, kept_text, row, HEAD};
use pyjson::{loads, Value};

fn json(text: &str) -> Value {
    let Ok(value) = loads(text) else {
        panic!("not JSON");
    };
    value
}

#[test]
fn a_design_is_kept_as_python_keeps_it() {
    for (hand_in, score, more, wanted) in KEEP {
        let Value::Object(more) = json(more) else {
            panic!("more is not an object");
        };
        let Ok(kept) = keep(&json(hand_in), &json(score), more) else {
            panic!("not kept");
        };
        let Ok(text) = kept_text(&kept) else {
            panic!("refused");
        };
        assert!(text.as_str() == wanted, "kept:\n{}", text);
    }
}

#[test]
fn the_table_is_pythons() {
    // Python's table lists the files sorted by name.
    let mut files: Vec<(&str, &str)> = Vec::new();
    let mut i = 0;
    while i < KEEP.len() {
        files.push((NAMES[i], KEEP[i].3));
        i += 1;
    }
    files.sort_by(|a, b| a.0.cmp(b.0));
    let mut text = String::from(HEAD);
    for (name, kept) in files {
        let Ok(line) = row(name, &json(kept)) else {
            panic!("no row");
        };
        text.push('\n');
        text.push_str(&line);
    }
    assert!(text.as_str() == TABLE, "table:\n{}", text);
}

#[test]
fn a_path_of_this_machine_is_refused() {
    let kept = pyjson::object(vec![("design", pyjson::text("/home/x"))]);
    assert!(kept_text(&kept).is_err());
}
