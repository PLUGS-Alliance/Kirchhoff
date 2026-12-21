//! The command line of `materials/add.py`:
//!
//!     add COUNT=materials.json [COUNT=other.json ...] [--out FILE]
//!
//! It writes what add.py writes and prints what it prints.

mod common;

use common::{json_of, option, said, stop, write_text, Stop};

fn run(arguments: &[String]) -> Result<(), Stop> {
    let words = said("add.py", arguments, &[("what", true)], &["--out"])?;
    let mut pairs = Vec::new();
    for word in &words.plain[0] {
        let (count, path) = match word.find('=') {
            Some(at) => (&word[..at], &word[at + 1..]),
            None => return Err(stop(String::from("ValueError: not enough values to unpack (expected 2, got 1)"))),
        };
        let count = match pyjson::args::python_float(count) {
            Some(count) => count,
            None => return Err(stop(format!("ValueError: could not convert string to float: {}", pyjson::repr_text(count)))),
        };
        pairs.push((count, json_of(path).map_err(stop)?));
    }
    let (whole, lines) = checks::add::add(&pairs).map_err(stop)?;
    if let Some(out) = option(&words.named, "--out") {
        write_text(&out, &format!("{}\n", pyjson::dumps_indent(&whole, 1))).map_err(stop)?;
    }
    for line in lines {
        println!("{}", line);
    }
    Ok(())
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Err(fault) = run(&arguments) {
        eprintln!("{}", fault.line);
        std::process::exit(fault.code);
    }
}
