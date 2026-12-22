//! The command line of firmware/build.py:
//!
//!     build TWIN OUT [--source FOLDER] [--control FOLDER] [--level 2] [--device FILE] [--setting OLD NEW]... [--cache FOLDER]
//!
//! It writes and prints what build.py writes and prints, and stops where it stops, with its message and exit code 1.

use pyjson::args::{prog, read, usage, Count, Kind, Optional, Positional, Read};

const POSITIONALS: [Positional; 2] = [
    Positional { name: "twin", count: Count::One, choices: &[], kind: Kind::Text },
    Positional { name: "out", count: Count::One, choices: &[], kind: Kind::Text },
];

const OPTIONS: [Optional; 6] = [
    Optional { name: "--source", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--control", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--device", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--level", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--setting", count: Count::Two, required: false, kind: Kind::Text },
    Optional { name: "--cache", count: Count::One, required: false, kind: Kind::Text },
];

const HELP: &str = "positional arguments:
  twin
  out

options:
  -h, --help            show this help message and exit
  --source SOURCE
  --control CONTROL
  --device DEVICE
  --level LEVEL
  --setting SETTING SETTING
                        a text in settings.rs and what to put there, to plant
                        a fault
  --cache CACHE";

fn usage_of(name: &str) -> String {
    usage(
        name,
        &["[-h]", "[--source SOURCE]", "[--control CONTROL]", "[--device DEVICE]", "[--level LEVEL]", "[--setting SETTING SETTING]", "[--cache CACHE]"],
        &["twin", "out"],
    )
}

/// Every `--setting OLD NEW`, in order: argparse's `action='append'`. A word that is `--setting` or a prefix of it
/// that no other option has takes the two words after it; nothing after `--` is an option.
fn settings(words: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let word = words[at].as_str();
        if word == "--" {
            break;
        }
        // `--se` is the shortest prefix that no other option shares.
        if word.len() >= 4 && "--setting".starts_with(word) && at + 2 < words.len() {
            out.push((words[at + 1].clone(), words[at + 2].clone()));
            at += 3;
        } else {
            at += 1;
        }
    }
    out
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let name = match arguments.first() {
        Some(first) => prog(first),
        None => String::from("build.py"),
    };
    let given = match read(&POSITIONALS, &OPTIONS, &arguments[1..]) {
        Read::Given(given) => given,
        Read::Help => {
            println!("{}", usage_of(&name));
            println!();
            println!("{}", HELP);
            std::process::exit(0);
        }
        Read::Wrong(why) => {
            eprintln!("{}", usage_of(&name));
            eprintln!("{}: error: {}", name, why);
            std::process::exit(2);
        }
    };
    let stop = |why: String| -> ! {
        eprintln!("{}", why);
        std::process::exit(1)
    };
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(why.0),
    };
    let facts = match firmware_build::facts(&root, given.word(2)) {
        Ok(facts) => facts,
        Err(why) => stop(why),
    };
    let mut asked = firmware_build::Asked::new(&facts, given.positional(0).unwrap_or(""), given.positional(1).unwrap_or(""));
    if let Some(word) = given.word(0) {
        asked.source = String::from(word);
    }
    if let Some(word) = given.word(1) {
        asked.control = String::from(word);
    }
    if let Some(word) = given.word(2) {
        asked.device = String::from(word);
    }
    if let Some(word) = given.word(3) {
        asked.level = String::from(word);
    }
    if let Some(word) = given.word(5) {
        asked.cache = String::from(word);
    }
    asked.settings = settings(&arguments[1..]);
    let spec = match spec_pinned::load_for(&root, &asked.device, false) {
        Ok(spec) => spec,
        Err(why) => stop(why.0),
    };
    match firmware_build::build(&facts, &spec, &asked) {
        Ok(line) => println!("{}", line),
        Err(why) => stop(why),
    }
}
