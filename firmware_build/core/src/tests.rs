//! The core against firmware/build.py's own answers, made by Python 3.11.3 on the same texts and words.

use crate::{leave_out_contracts, release, sum};

/// A text, whether build.py takes it, and what it gives: the code, or its message.
const CONTRACTS: [(&str, bool, &str); 6] = [
    ("pub fn a(x: u8) -> u8\n    requires { x < 3 }\n    ensures { result ≡ x }\n{\n    x\n}\n", true, "pub fn a(x: u8) -> u8\n{\n    x\n}\n"),
    ("#[total]\npub fn b() {}\n  #[partial]  \n#[derive(Drop)]\nstruct S;\n", true, "pub fn b() {}\nstruct S;\n"),
    ("fn c()\n    ensures {\n        result ≡ 1\n    }\n{ 1 }\n// ensures in a comment\n", true, "fn c()\n{ 1 }\n// ensures in a comment\n"),
    ("fn d()\n    ensuresx { }\n", false, "the control code still holds `ensures` after its contracts were left out"),
    ("    requires_more\nfn e() {}\n", false, "the control code still holds `requires` after its contracts were left out"),
    ("fn f()\n\trequires { a\n\t}\n{}\n", true, "fn f()\n{}\n"),
];

#[test]
fn contracts_are_left_out_as_build_py_leaves_them() {
    for (text, taken, wanted) in CONTRACTS {
        match leave_out_contracts(text) {
            Ok(made) => assert!(taken && made.as_str() == wanted, "{}", made),
            Err(why) => assert!(!taken && why.as_str() == wanted, "{}", why),
        }
    }
}

#[test]
fn the_sum_is_the_programs() {
    assert!(sum::total(&[]) == 4294967295);
    assert!(sum::total(&[0]) == 1640531535);
    assert!(sum::total(&[1, 2, 3, 4]) == 2392255953);
    assert!(sum::total(&[4294967295, 4294967295, 4294967295, 4294967295, 4294967295]) == 3359605260);
    assert!(sum::total(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99]) == 1254356691);
}

/// The kept record, the two builds' release.json, whether release.py passed, and its line: what it printed, or the last
/// line of what it stopped with. Made by firmware/release.py itself (Python 3.11.3), with a stand-in for build.py that
/// wrote each build's release.json, on 21 December 2026.
const RELEASES: [(&str, &str, &str, &str, bool, &str); 8] = [
    ("pass", r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     true, "PASS: two builds, each with its own library, and the record agree: s1"),
    ("two builds differ", r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s2", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     false, "FAIL: two builds on this computer differ"),
    ("another compiler", r#"{"sha256": "s1", "compiler": "rustc 1.99.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     false, "not compared: the record is by rustc 1.99.0, and here is rustc 1.100.0"),
    ("another image, sources differ", r#"{"sha256": "s0", "compiler": "rustc 1.100.0", "sources": {"main.rs": "z", "guard.rs": "b", "old.rs": "o"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     false, "FAIL: s1 is not the record's s0. Sources that differ: main.rs, old.rs, wave.rs"),
    ("another image, same sources", r#"{"sha256": "s0", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     false, "FAIL: s1 is not the record's s0. Sources that differ: none"),
    ("a record without sha256", r#"{"compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     false, "KeyError: 'sha256'"),
    ("a record without sources", r#"{"sha256": "s0", "compiler": "rustc 1.100.0"}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     false, "KeyError: 'sources'"),
    ("a build without compiler", r#"{"sha256": "s1", "compiler": "rustc 1.100.0", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     r#"{"sha256": "s1", "sources": {"main.rs": "a", "guard.rs": "b", "wave.rs": "c"}}"#,
     false, "KeyError: 'compiler'"),
];

fn json(text: &str) -> pyjson::Value {
    match pyjson::loads(text) {
        Ok(value) => value,
        Err(why) => panic!("{}", why.text()),
    }
}

#[test]
fn a_release_is_judged_as_release_py_judges_it() {
    for (name, kept, one, two, passed, wanted) in RELEASES {
        match release::verdict(&json(kept), &json(one), &json(two)) {
            Ok(line) => assert!(passed && line.as_str() == wanted, "{}: {}", name, line),
            Err(why) => assert!(!passed && why.as_str() == wanted, "{}: {}", name, why),
        }
    }
}
