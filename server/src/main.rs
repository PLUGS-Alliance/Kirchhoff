//! An MCP server for one board, over standard input and output.
//!
//! Start it with the board's log file: `kirchhoff FILE.jsonl`. Every accepted edit is one line of that log,
//! and opening the file replays the lines through the same API. So a log that was changed by hand
//! gets the same checks as an agent does.
//!
//! The session, and every answer, are the `drawing_server` crate's (`server/session/`), which the tests in
//! `server_tests/` call in process. This file only reads the lines and writes the answers.

use drawing_server::{open, protocol};
use std::io::{self, BufRead, Write};

fn run(path: String) -> Result<(), String> {
    let mut session = open(path)?;
    let input = io::stdin();
    let mut line = String::new();
    loop {
        line.clear();
        match input.lock().read_line(&mut line) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(_) => return Err(String::from("couldn't read the input")),
        }
        if let Some(out) = protocol::respond(&mut session, &line) {
            let mut output = io::stdout();
            if output.write_all(out.as_bytes()).is_err() || output.flush().is_err() {
                return Err(String::from("couldn't write the output"));
            }
        }
    }
}

fn main() {
    let mut args = std::env::args();
    let _ = args.next();
    let path = match args.next() {
        Some(path) => path,
        None => {
            eprintln!("usage: kirchhoff FILE.jsonl");
            std::process::exit(2);
        }
    };
    if let Err(fault) = run(path) {
        eprintln!("kirchhoff: {}", fault);
        std::process::exit(1);
    }
}
