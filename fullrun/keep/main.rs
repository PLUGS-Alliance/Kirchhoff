//! tests/keep.py: `keep CARRIED STATIONS RESULTS` puts a whole run into the results that the repository keeps.
//!
//! CARRIED is the folder that `carry` filled, STATIONS the one of bench/stations.py, and RESULTS such as
//! results/micro-inverter. It writes verdicts.txt and findings.json, copies the files the viewer reads, and prints a line.
//! The names are tests/run.json's `keep`. A findings file whose station did not finish (no verdict, or a verdict that no
//! station writes, or no findings) stops it before it writes anything.

use fullrun_core::keep::{findings_text, rules, stations, summary, verdicts_text, without_paths};
use pyjson::Value;
use pypath::join;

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

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() < 4 {
        stop(format!("ValueError: not enough values to unpack (expected 3, got {})", arguments.len().saturating_sub(1)));
    }
    let carried = pypath::normal(&arguments[1]);
    let bench = pypath::normal(&arguments[2]);
    let results = pypath::normal(&arguments[3]);
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(why.0),
    };
    let rules = or_stop(rules(&or_stop(fullrun::run_file(&root))));
    or_stop(pypath::make_folder(&results));
    let mut said = Vec::new();
    for name in &rules.twin {
        let mut words = None;
        for path in [join(&carried, &format!("{}.txt", name)), join(&carried, &format!("{}-quick.txt", name))] {
            if words.is_none() && pypath::exists(&path) {
                words = Some(or_stop(pypath::read_text(&path)));
            }
        }
        said.push(words);
    }
    let text = verdicts_text(&rules, &said);
    let mut found: Vec<(String, Value)> = Vec::new();
    for path in pypath::glob_under(&carried, "findings-*.json") {
        let value = match pyjson::loads(&or_stop(pypath::read_text(&path))) {
            Ok(value) => value,
            Err(why) => stop(format!("{}: {}", path, why.text())),
        };
        found.push((path, value));
    }
    let listed = join(&bench, &rules.bench);
    if pypath::exists(&listed) {
        let value = match pyjson::loads(&or_stop(pypath::read_text(&listed))) {
            Ok(value) => value,
            Err(why) => stop(format!("{}: {}", listed, why.text())),
        };
        let Some(items) = value.get("stations").and_then(|v| v.items()) else {
            stop(format!("KeyError: 'stations' in {}", listed));
        };
        for one in items {
            found.push((listed.clone(), one.clone()));
        }
    }
    // Every station is read before a file is written: one that did not finish stops the keeping here.
    let read = or_stop(stations(&rules, &found));
    let told = findings_text(&rules, &found);
    let (text, told) = or_stop(without_paths(&rules, &text, &told, &carried, &bench));
    or_stop(pypath::write_text(&join(&results, "verdicts.txt"), &text));
    or_stop(pypath::write_text(&join(&results, "findings.json"), &format!("{}\n", told)));
    for name in &rules.files {
        let mut done = false;
        for place in &rules.looked_in {
            let path = join(&join(&carried, place), name);
            if !done && pypath::exists(&path) {
                or_stop(pypath::copy_file(&path, &join(&results, name)));
                done = true;
            }
        }
    }
    let circuit = join(&carried, &rules.circuit);
    if pypath::exists(&circuit) {
        or_stop(pypath::copy_file(&circuit, &join(&results, &pypath::name(&rules.circuit))));
    }
    let factory = join(&carried, &rules.factory);
    if pypath::is_dir(&factory) {
        let kept = join(&results, &rules.factory);
        pypath::remove_tree(&kept);
        or_stop(pypath::copy_tree(&factory, &kept));
    }
    println!("{}", summary(&read));
}
