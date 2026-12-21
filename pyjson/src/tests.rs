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

/// `argparse`'s answers for `runs/log.py`'s command line, from a run of Python 3.11.3: each line is the words, then
/// what was read (log, event, part, verdict, agents) or the error.
const ARGPARSE: [(&str, &str); 14] = [
    ("L start P", "L|start|P|-|"),
    ("L finish P --verdict ok", "L|finish|P|ok|"),
    ("L finish --verdict ok P", "error: unrecognized arguments: P"),
    ("--verdict ok L finish P", "L|finish|P|ok|"),
    ("L finish P --agents a b --verdict v", "L|finish|P|v|a,b"),
    ("L finish --agents a b P", "L|finish|-|-|a,b,P"),
    ("L start", "L|start|-|-|"),
    ("L bad", "error: argument event: invalid choice: 'bad' (choose from 'start', 'finish', 'note', 'check', 'table')"),
    ("L", "error: the following arguments are required: event"),
    ("L start P extra", "error: unrecognized arguments: extra"),
    ("L start P --ver=x", "L|start|P|x|"),
    ("L start P --a x", "error: ambiguous option: --a could match --at, --agents"),
    ("L start P --at", "error: argument --at: expected one argument"),
    ("L start P --verdict -x", "error: argument --verdict: expected one argument"),
];

#[test]
fn a_command_line_is_read_as_argparse_reads_it() {
    use crate::args::{read, Count, Kind, Optional, Positional, Read};
    let positionals = [
        Positional { name: "log", count: Count::One, choices: &[], kind: Kind::Text },
        Positional { name: "event", count: Count::One, choices: &["start", "finish", "note", "check", "table"], kind: Kind::Text },
        Positional { name: "part", count: Count::Optional, choices: &[], kind: Kind::Text },
    ];
    let options = [
        Optional { name: "--verdict", count: Count::One, required: false, kind: Kind::Text },
        Optional { name: "--note", count: Count::One, required: false, kind: Kind::Text },
        Optional { name: "--at", count: Count::One, required: false, kind: Kind::Text },
        Optional { name: "--agents", count: Count::Star, required: false, kind: Kind::Text },
        Optional { name: "--outside", count: Count::Star, required: false, kind: Kind::Text },
    ];
    for (words, wanted) in ARGPARSE {
        let mut given_words: Vec<String> = Vec::new();
        for word in words.split(' ') {
            given_words.push(String::from(word));
        }
        let got = match read(&positionals, &options, &given_words) {
            Read::Given(given) => {
                let mut agents = String::new();
                if let Some(list) = given.option(3) {
                    agents = list.join(",");
                }
                format!(
                    "{}|{}|{}|{}|{}",
                    given.positional(0).unwrap_or("-"),
                    given.positional(1).unwrap_or("-"),
                    given.positional(2).unwrap_or("-"),
                    given.word(0).unwrap_or("-"),
                    agents
                )
            }
            Read::Help => String::from("help"),
            Read::Wrong(why) => format!("error: {}", why),
        };
        assert!(got.as_str() == wanted, "{}: {} is not {}", words, got, wanted);
    }
}

#[test]
fn a_long_usage_is_wrapped_as_argparse_wraps_it() {
    let text = crate::args::usage(
        "runlog",
        &["[-h]", "[--verdict VERDICT]", "[--note NOTE]", "[--at AT]", "[--agents [AGENTS ...]]", "[--outside [OUTSIDE ...]]"],
        &["log", "{start,finish,note,check,table}", "[part]"],
    );
    assert!(text.as_str() == "usage: runlog [-h] [--verdict VERDICT] [--note NOTE] [--at AT]\n              [--agents [AGENTS ...]] [--outside [OUTSIDE ...]]\n              log {start,finish,note,check,table} [part]");
}
