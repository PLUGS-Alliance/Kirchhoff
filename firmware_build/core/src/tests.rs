//! The core against firmware/build.py's own answers, made by Python 3.11.3 on the same texts and words.

use crate::{leave_out_contracts, sum};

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
