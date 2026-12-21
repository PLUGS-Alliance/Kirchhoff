//! Each answer here is Python 3.11's, from `golden.rs`.

use crate::format::{exact, fixed, fixed_grouped, float_repr, general, percent, round_float, round_whole};
use crate::golden::{DUMPS, FLOATS, LOADS, SPLITLINES};
use crate::text::{splitlines, strip};
use crate::value::{dumps, dumps_indent, loads};

#[test]
fn floats_are_written_as_python_writes_them() {
    let mut wrong = 0;
    for row in FLOATS {
        let x = f64::from_bits(row.0);
        let wants = [row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9, row.10];
        let mut k = 0;
        while k < wants.len() {
            let want = wants[k];
            if !want.is_empty() {
                let got = match k {
                    0 => float_repr(x),
                    1 => fixed(x, 2),
                    2 => fixed(x, 0),
                    3 => fixed_grouped(x, 0),
                    4 => percent(x, 0),
                    5 => general(x, 6),
                    6 => fixed(x, 3),
                    7 => float_repr(round_float(x, 2)),
                    8 => float_repr(round_float(x, 4)),
                    _ => round_whole(x),
                };
                if got.as_str() != want {
                    eprintln!("{:?} case {}: got {} want {}", x, k, got, want);
                    wrong += 1;
                }
            }
            k += 1;
        }
    }
    assert!(wrong == 0);
}

#[test]
fn an_exact_value_has_every_digit() {
    let half = exact(0.5);
    assert!(half.digits == [5] && half.scale == -1);
    let tenth = exact(0.1);
    // 0.1 is 0.1000000000000000055511151231257827021181583404541015625.
    assert!(tenth.digits.len() == 55 && tenth.scale == -55);
    assert!(exact(0.0).digits.is_empty());
    let big = exact(1e22);
    assert!(big.digits == [1] && big.scale == 22);
}

#[test]
fn json_is_read_as_python_reads_it() {
    let mut wrong = 0;
    for (source, want) in LOADS {
        let got = match loads(source) {
            Ok(value) => format!("ok:{}", dumps(&value)),
            Err(fault) => format!("fault:{}", fault.text()),
        };
        if got.as_str() != *want {
            eprintln!("{:?}: got {} want {}", source, got, want);
            wrong += 1;
        }
    }
    assert!(wrong == 0);
}

#[test]
fn json_is_written_as_python_writes_it() {
    let Ok(value) = loads(DUMPS.0) else {
        panic!("the value can't be read");
    };
    assert!(dumps(&value).as_str() == DUMPS.1);
    assert!(dumps_indent(&value, 1).as_str() == DUMPS.2);
}

#[test]
fn lines_are_split_as_python_splits_them() {
    for (source, want) in SPLITLINES {
        assert!(splitlines(source).join("|").as_str() == *want);
    }
    assert!(strip("  a b\u{1c}\n") == "a b");
    assert!(strip(" \t ") == "");
}

#[test]
fn a_surrogate_alone_becomes_a_replacement_character() {
    // Python keeps "\ud800" as a lone surrogate, which a Rust text can't hold. A known difference (README.md).
    let Ok(value) = loads("\"\\ud800\\u0041\"") else {
        panic!("the text can't be read");
    };
    assert!(dumps(&value).as_str() == "\"\\ufffdA\"");
}
