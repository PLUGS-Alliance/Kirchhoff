//! A scored design kept in the repository, small, on the command line. It takes what `python3 bench/keep.py` takes
//! and writes and prints what that does:
//!
//!     keep OUT NAME HAND_IN SCORE [--round N] [--usd X] [--model M]
//!     keep OUT --table
//!
//! This is the adapter: it reads the hand-in and the score, writes `OUT/NAME.json`, and reads the kept files for the
//! table. What is kept and what the table says are the core's (`keep_core`). Where Python would stop with a
//! traceback, this writes the exception's kind and message to standard error and exits with 1.

use keep_core::{keep, kept_text, row, Fault, HEAD};
use pyjson::args::{prog, python_float, python_int, read, usage, Count, Kind, Optional, Positional, Read};
use pyjson::Value;

const POSITIONALS: [Positional; 4] = [
    Positional { name: "out", count: Count::One, choices: &[], kind: Kind::Text },
    Positional { name: "name", count: Count::Optional, choices: &[], kind: Kind::Text },
    Positional { name: "hand_in", count: Count::Optional, choices: &[], kind: Kind::Text },
    Positional { name: "score", count: Count::Optional, choices: &[], kind: Kind::Text },
];

const OPTIONS: [Optional; 4] = [
    Optional { name: "--round", count: Count::One, required: false, kind: Kind::Int },
    Optional { name: "--usd", count: Count::One, required: false, kind: Kind::Float },
    Optional { name: "--model", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--table", count: Count::Flag, required: false, kind: Kind::Text },
];

const HELP: &str = "positional arguments:
  out
  name
  hand_in
  score

options:
  -h, --help     show this help message and exit
  --round ROUND
  --usd USD
  --model MODEL
  --table";

fn usage_of(name: &str) -> String {
    usage(name, &["[-h]", "[--round ROUND]", "[--usd USD]", "[--model MODEL]", "[--table]"], &["out", "[name]", "[hand_in]", "[score]"])
}

fn stop(why: Fault) -> ! {
    eprintln!("keep: {}", why.0);
    std::process::exit(1)
}

/// `pathlib.Path(a) / b`: `b` itself if it is absolute.
fn join(folder: &str, name: &str) -> String {
    if name.starts_with('/') {
        String::from(name)
    } else if folder.ends_with('/') {
        format!("{}{}", folder, name)
    } else {
        format!("{}/{}", folder, name)
    }
}

/// `path.read_text()`: UTF-8, with Python's text-mode newlines.
fn read_text(path: &str) -> Result<String, Fault> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(pyjson::text::universal(&text)),
            Err(_) => Err(Fault(format!("UnicodeDecodeError: {} is not UTF-8", path))),
        },
        Err(why) => Err(Fault(format!("FileNotFoundError: {}: {}", path, why))),
    }
}

fn json_of(text: &str) -> Result<Value, Fault> {
    match pyjson::loads(text) {
        Ok(value) => Ok(value),
        Err(why) => Err(Fault(format!("json.decoder.JSONDecodeError: {}", why.text()))),
    }
}

/// `table(folder)`: the head, and a row for each `*.json` in the folder, sorted by name.
fn table(folder: &str) -> Result<String, Fault> {
    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries {
            let Ok(entry) = entry else {
                continue;
            };
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.ends_with(".json") {
                names.push(String::from(name));
            }
        }
    }
    names.sort();
    let mut text = String::from(HEAD);
    for name in names {
        let kept = json_of(&read_text(&join(folder, &name))?)?;
        text.push('\n');
        text.push_str(&row(&name, &kept)?);
    }
    Ok(text)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let name = match arguments.first() {
        Some(first) => prog(first),
        None => String::from("keep"),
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
    // `pathlib.Path('')` is the working folder.
    let out = match given.positional(0) {
        Some("") | None => String::from("."),
        Some(out) => String::from(out),
    };
    if std::fs::create_dir_all(&out).is_err() || !std::fs::metadata(&out).map_or(false, |m| m.is_dir()) {
        stop(Fault(format!("FileExistsError: [Errno 17] File exists: '{}'", out)));
    }
    if given.option(3).is_some() {
        match table(&out) {
            Ok(text) => println!("{}", text),
            Err(why) => stop(why),
        }
        return;
    }
    let mut more: Vec<(String, Value)> = Vec::new();
    if let Some(model) = given.word(2) {
        more.push((String::from("model"), pyjson::text(model)));
    }
    if let Some(round) = given.word(0) {
        if let Some(n) = python_int(round) {
            more.push((String::from("round"), pyjson::int(n)));
        }
    }
    if let Some(usd) = given.word(1) {
        if let Some(x) = python_float(usd) {
            more.push((String::from("usd"), Value::Float(x)));
        }
    }
    let Some(hand_in) = given.positional(2) else {
        stop(Fault(String::from("AttributeError: 'NoneType' object has no attribute 'read_text'")));
    };
    let hand_in = match read_text(if hand_in.is_empty() { "." } else { hand_in }).and_then(|text| json_of(&text)) {
        Ok(value) => value,
        Err(why) => stop(why),
    };
    let Some(score) = given.positional(3) else {
        stop(Fault(String::from("AttributeError: 'NoneType' object has no attribute 'read_text'")));
    };
    let score = match read_text(if score.is_empty() { "." } else { score }).and_then(|text| json_of(&text)) {
        Ok(value) => value,
        Err(why) => stop(why),
    };
    let kept = match keep(&hand_in, &score, more) {
        Ok(kept) => kept,
        Err(why) => stop(why),
    };
    let text = match kept_text(&kept) {
        Ok(text) => text,
        Err(why) => {
            eprintln!("{}", why);
            std::process::exit(1);
        }
    };
    let file_name = format!("{}.json", given.positional(1).unwrap_or("None"));
    let path = join(&out, &file_name);
    if std::fs::write(&path, text.as_bytes()).is_err() {
        stop(Fault(format!("OSError: can't write {}", path)));
    }
}
