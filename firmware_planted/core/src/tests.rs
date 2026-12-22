//! The core against tests/firmware.py's own answers, made by Python 3.11.3 on the same values.

use crate::{both, build_refused, record, station_refused, summary, unescaped, Case};

fn case(name: &str, faulty: bool) -> Case {
    Case { name: String::from(name), faulty, edits: Vec::new(), level: None, device: None, board: None }
}

#[test]
fn the_record_and_the_last_line_are_python_s() {
    let cases = vec![(case("the lamp’s wink 😀", true), Some(String::from("firmware: a\tb \u{1} é"))), (case("built for size", false), None)];
    assert!(record(&cases, 1, 0, 1, 0).as_str() == "{\n \"faulty\": 1,\n \"missed\": 0,\n \"sound\": 1,\n \"false_alarms\": 0,\n \"score\": 1.0,\n \"cases\": [\n  {\n   \"name\": \"the lamp’s wink 😀\",\n   \"faulty\": true,\n   \"refused\": true,\n   \"why\": \"firmware: a\\tb \\u0001 é\"\n  },\n  {\n   \"name\": \"built for size\",\n   \"faulty\": false,\n   \"refused\": false,\n   \"why\": \"\"\n  }\n ]\n}\n");
    assert!(summary(1, 0, 1, 0).as_str() == "missed 0 of 1 planted faults, refused 0 of 1 sound changes, score 1.000");
    assert!(record(&cases, 3, 1, 4, 1).as_str() == "{\n \"faulty\": 3,\n \"missed\": 1,\n \"sound\": 4,\n \"false_alarms\": 1,\n \"score\": 0.417,\n \"cases\": [\n  {\n   \"name\": \"the lamp’s wink 😀\",\n   \"faulty\": true,\n   \"refused\": true,\n   \"why\": \"firmware: a\\tb \\u0001 é\"\n  },\n  {\n   \"name\": \"built for size\",\n   \"faulty\": false,\n   \"refused\": false,\n   \"why\": \"\"\n  }\n ]\n}\n");
    assert!(summary(3, 1, 4, 1).as_str() == "missed 1 of 3 planted faults, refused 1 of 4 sound changes, score 0.417");
    assert!(record(&cases, 2, 2, 1, 1).as_str() == "{\n \"faulty\": 2,\n \"missed\": 2,\n \"sound\": 1,\n \"false_alarms\": 1,\n \"score\": 0,\n \"cases\": [\n  {\n   \"name\": \"the lamp’s wink 😀\",\n   \"faulty\": true,\n   \"refused\": true,\n   \"why\": \"firmware: a\\tb \\u0001 é\"\n  },\n  {\n   \"name\": \"built for size\",\n   \"faulty\": false,\n   \"refused\": false,\n   \"why\": \"\"\n  }\n ]\n}\n");
    assert!(summary(2, 2, 1, 1).as_str() == "missed 2 of 2 planted faults, refused 1 of 1 sound changes, score 0.000");
    assert!(record(&[], 0, 0, 0, 0).as_str() == "{\n \"faulty\": 0,\n \"missed\": 0,\n \"sound\": 0,\n \"false_alarms\": 0,\n \"score\": 1.0,\n \"cases\": []\n}\n");
    assert!(summary(0, 0, 0, 0).as_str() == "missed 0 of 0 planted faults, refused 0 of 0 sound changes, score 1.000");
}

#[test]
fn a_station_s_words_are_read_as_python_reads_them() {
    assert!(station_refused("firmware", "line one\n  fault: the watchdog never bites  \nfault: second\n").as_str() == "firmware: the watchdog never bites");
    assert!(station_refused("trip-quick", "nothing here\ntwin: cannot read\n").as_str() == "trip-quick: twin: cannot read");
    assert!(station_refused("firmware", " twin: not at the start\n").as_str() == "firmware: it stopped");
    assert!(station_refused("firmware", "a fault: fault: twice\r\nb").as_str() == "firmware: a twice");
}

#[test]
fn either_check_can_refuse_a_program() {
    let (one, other) = (Some(String::from("firmware: a")), Some(String::from("cortex: b")));
    assert!(both(None, None).is_none());
    assert!(both(one.clone(), None).as_deref() == Some("firmware: a"));
    assert!(both(None, other.clone()).as_deref() == Some("cortex: b"));
    assert!(both(one, other).as_deref() == Some("firmware: a; cortex: b"));
}

#[test]
fn a_build_that_stops_is_read_as_python_reads_it() {
    match build_refused("x", "rustc ...\nerror[E0425]: cannot find value\n") {
        Err(why) => assert!(why.as_str() == "x: the changed program does not compile, which shows nothing\nrustc ...\nerror[E0425]: cannot find value\n", "{}", why),
        Ok(why) => panic!("{}", why),
    }
    match build_refused("y", "cmd\npanicked at ASSERT failed: error in timing\n\n") {
        Ok(why) => assert!(why.as_str() == "the build: panicked at ASSERT failed: error in timing", "{}", why),
        Err(why) => panic!("{}", why),
    }
    match build_refused("z", "cmd\nlink failed\nthe image does not end where the linker says\n") {
        Ok(why) => assert!(why.as_str() == "the build: the image does not end where the linker says", "{}", why),
        Err(why) => panic!("{}", why),
    }
}

#[test]
fn ensure_ascii_false_is_python_s() {
    assert!(unescaped("\"\\u00e9\"").as_str() == "\"é\"");
    assert!(unescaped("\"\\\\\"").as_str() == "\"\\\\\"");
    assert!(unescaped("\"a\\\"b\"").as_str() == "\"a\\\"b\"");
    assert!(unescaped("\"\\u007f\"").as_str() == "\"\"");
    assert!(unescaped("\"\\ud83d\\ude00\"").as_str() == "\"😀\"");
    assert!(unescaped("\"\\u001f\"").as_str() == "\"\\u001f\"");
    assert!(unescaped("\"\\\\u00e9 as text\"").as_str() == "\"\\\\u00e9 as text\"");
}
