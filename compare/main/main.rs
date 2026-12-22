//! bench/compare.py: `compare DEVICE.json FOLDER-OF-THE-CIRCUIT-STATION OUT`. Does this folder's netlist agree with the
//! circuit check's? Both get the same orders, those of the control code in the trip station, and the two sets of
//! figures are laid side by side. It writes OUT/compare.json and prints a line for each figure.
//!
//! What it compares is bench/compare.json; the circuit facts and the solver are engine/engine.json's adapters. A deck
//! already answered (OUT/compare.raw) is read again; otherwise ngspice solves it in KiCad's image through
//! //solver:docker.

use circuit_stations::design::Design;
use circuit_stations::facts::Facts;
use compare_core::{deck, lines, record, rows, seen, set};
use pyjson::Value;
use pypath::join;
use solver::{Answer, Solver};
use std::time::Instant;

fn stop(why: String) -> ! {
    eprintln!("{}", why);
    std::process::exit(1)
}

fn or_stop<T>(done: Result<T, String>) -> T {
    match done {
        Ok(value) => value,
        Err(why) => stop(why),
    }
}

fn loaded(path: &str) -> Value {
    match pyjson::loads(&or_stop(pypath::read_text(path))) {
        Ok(value) => value,
        Err(why) => stop(format!("{}: {}", path, why.text())),
    }
}

fn parsed(path: &str) -> json::Json {
    match json::parse(&or_stop(pypath::read_text(path))) {
        Ok(value) => value,
        Err(why) => stop(format!("{}: {}", path, why)),
    }
}

fn named(block: &Value, key: &str) -> String {
    match block.get(key).and_then(|v| v.as_text()) {
        Some(found) => String::from(found),
        None => stop(format!("engine/engine.json's adapter has no `{}`", key)),
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() < 4 {
        stop(format!("ValueError: not enough values to unpack (expected 3, got {})", arguments.len().saturating_sub(1)));
    }
    let (device, station, out) = (pypath::normal(&arguments[1]), pypath::normal(&arguments[2]), pypath::normal(&arguments[3]));
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(why.0),
    };
    // The class of the device: its class file names the facts.
    let class = or_stop(classes::open(&root, Some(&device)));
    let file = |name: &str| -> String { classes::place(&root, &or_stop(class.need(&format!("files.{}", name)))) };
    let set = or_stop(set(&loaded(&file("compare"))));
    let engine = loaded(&join(&root, "engine/engine.json"));
    let Some(adapters) = engine.get("adapters") else {
        stop(String::from("engine/engine.json has no adapters"));
    };
    let Some(solver_block) = adapters.get("solver") else {
        stop(String::from("engine/engine.json's adapters have no solver"));
    };
    let facts = or_stop(Facts::new(
        parsed(&file("circuit")),
        parsed(&file("family")),
        &parsed(&file("kinds")),
        parsed(&file("board")),
    ));
    let design = or_stop(Design::new(&parsed(&device), &facts));
    let theirs = or_stop(pypath::read_text(&join(&station, &set.steady)));
    let (deck, run, text) = or_stop(deck(&design, &facts, &set, &theirs));
    let raw = join(&out, &format!("{}.raw", set.deck));
    let (answer, seconds): (Answer, Option<f64>) = if pypath::exists(&raw) {
        let bytes = match std::fs::read(raw.as_str()) {
            Ok(bytes) => bytes,
            Err(_) => stop(format!("{} can't be read", raw)),
        };
        match Answer::from_raw(&bytes) {
            Ok(answer) => (answer, None),
            Err(fault) => stop(format!("{}", fault)),
        }
    } else {
        or_stop(pypath::make_folder(&out));
        let mut docker = docker::Docker {
            image: named(solver_block, "image"),
            code: join(&root, &named(solver_block, "code")),
            inside: named(solver_block, "inside"),
            folder: or_stop(pypath::resolve(&out)),
        };
        let began = Instant::now();
        let mut told = docker.solve(&[(set.deck.clone(), text)], set.workers);
        let took = began.elapsed().as_secs_f64();
        match told.pop() {
            Some(one) => match one.answer {
                Ok(answer) => (answer, Some(took)),
                Err(why) => stop(why),
            },
            None => stop(String::from("no answer")),
        }
    };
    let had = loaded(&join(&station, &set.losses));
    let figures = or_stop(rows(&set, &had, &design, &facts, &deck, &run, &answer));
    let stood = or_stop(seen(&set, &design, &facts, &answer));
    or_stop(pypath::write_text(&join(&out, &set.out), &record(&figures, &stood, seconds)));
    for line in lines(&set, &figures, &stood) {
        println!("{}", line);
    }
}
