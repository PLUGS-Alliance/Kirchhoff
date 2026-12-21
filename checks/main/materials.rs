//! The command line of `materials/check.py`:
//!
//!     materials DEVICE.json RESULTS_DIR [--out materials.json] [--count N] [--before EARLIER.json]
//!
//! It reads the facts from materials/check.json, the parts from materials/parts.json and the prices from
//! materials/market.json, writes what check.py writes and prints what it prints. A fault that check.py would raise is
//! printed as Python's last line of it, `ValueError: ...`, and the exit is 1.

mod common;

use checks::board::{read_lines, replay};
use checks::report::{before, report, same_parts, tell};
use checks::weigh::weigh;
use checks::Facts;
use common::{float_option, join, json_of, option, read_text, root, said, stop, write_text, Stop};
use pyjson::Value;

fn run(arguments: &[String]) -> Result<(), Stop> {
    let root = root().map_err(stop)?;
    let here = join(&root, "materials");
    let facts = Facts::read(&json_of(&join(&here, "check.json")).map_err(stop)?).map_err(stop)?;
    let parts = json_of(&join(&here, "parts.json")).map_err(stop)?;
    let words = said("check.py", arguments, &[("device", false), ("results", false)], &["--out", "--count", "--before"])?;
    let count = float_option("check.py", &words.named, "--count")?.unwrap_or(facts.count);
    let fault = |line: String| stop(line);
    let device = json_of(&words.plain[0][0]).map_err(fault)?;
    let board = replay(&read_lines(&read_text(&join(&words.plain[1][0], "board.jsonl")).map_err(fault)?).map_err(fault)?).map_err(fault)?;
    let in_board: Vec<String> = board.parts.iter().map(|(name, _)| name.clone()).collect();
    let in_device: Vec<String> = match checks::board::field(&device, "parts").map_err(fault)?.fields() {
        Some(fields) => fields.iter().map(|(name, _)| name.clone()).collect(),
        None => Vec::new(),
    };
    if let Some(why) = same_parts(&in_board, &in_device) {
        return Err(stop(why));
    }
    let market = json_of(&join(&here, "market.json")).map_err(fault)?;
    let (pile, measured) = weigh(&device, &board, &parts, &facts).map_err(fault)?;
    let mut result = report(&device, &pile, &measured, &market, count, &facts).map_err(fault)?;
    if let Some(earlier) = option(&words.named, "--before") {
        let old = json_of(&earlier).map_err(fault)?;
        let line = before(&old, &measured).map_err(fault)?;
        result.put("before", Value::Text(line));
    }
    if let Some(out) = option(&words.named, "--out") {
        write_text(&out, &format!("{}\n", pyjson::dumps_indent(&result, 1))).map_err(fault)?;
    }
    for line in tell(&result) {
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
