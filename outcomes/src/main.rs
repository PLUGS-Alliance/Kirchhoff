//! `outcomes`: holds audit.json to the files it speaks of (`outcomes_core`), and says what is left for David.
//!
//! `check [--root DIR] [--folder DIR] [--outcomes FILE] [--open]`. The root is `$KIRCHHOFF_ROOT`, or the workspace under
//! `bazel run`, or the working folder; `--root` names another repository. The folder, `outcomes` if left out, holds
//! surfaces.json and audit.json. `--outcomes` names the list of outcomes if it is not in that folder. Exit status 1 if a
//! row is missing or wrong, 2 if a file can't be read.

use outcomes_core::{files, judge};
use pyjson::Value;

fn stop(why: &str) -> ! {
    eprintln!("outcomes: {}", why);
    std::process::exit(2)
}

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

fn join(folder: &str, name: &str) -> String {
    if name.starts_with('/') {
        return String::from(name);
    }
    if folder.ends_with('/') { format!("{}{}", folder, name) } else { format!("{}/{}", folder, name) }
}

fn read(path: &str) -> Option<String> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Some(text),
            Err(_) => None,
        },
        Err(_) => None,
    }
}

fn json(path: &str) -> Value {
    let Some(text) = read(path) else {
        stop(&format!("{} can't be read", path));
    };
    match pyjson::loads(&text) {
        Ok(value) => value,
        Err(why) => stop(&format!("{}: {}", path, why.text())),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut root = match variable("KIRCHHOFF_ROOT") {
        Some(r) => r,
        None => match variable("BUILD_WORKSPACE_DIRECTORY") {
            Some(r) => r,
            None => String::from("."),
        },
    };
    let mut folder = String::from("outcomes");
    let mut list: Option<String> = None;
    let mut show = false;
    let mut i = 1;
    while i < args.len() {
        let word = args[i].as_str();
        if word == "--open" {
            show = true;
            i += 1;
            continue;
        }
        if i + 1 >= args.len() {
            stop(&format!("{} needs a value", word));
        }
        let value = args[i + 1].clone();
        match word {
            "--root" => root = value,
            "--folder" => folder = value,
            "--outcomes" => list = Some(value),
            _ => stop(&format!("{} is not an option", word)),
        }
        i += 2;
    }
    let base = join(&root, &folder);
    let outcomes = json(&match list {
        Some(path) => join(&root, &path),
        None => join(&base, "outcomes.json"),
    });
    let audit = json(&join(&base, "audit.json"));
    let surfaces = json(&join(&base, "surfaces.json"));
    let mut texts: Vec<(String, String)> = Vec::new();
    for name in files(&audit, &surfaces) {
        if let Some(text) = read(&join(&root, &name)) {
            texts.push((name, text));
        }
    }
    let report = judge(&outcomes, &audit, &surfaces, &texts);
    for one in &report.faults {
        eprintln!("FAIL {}", one);
    }
    if show {
        for one in &report.open {
            println!("OPEN {}", one);
        }
    }
    let mut said: Vec<String> = Vec::new();
    for (label, count) in &report.counts {
        said.push(format!("{} {}", count, label));
    }
    println!("{} rows: {}. {} left for David. {} faults.", report.rows, said.join(", "), report.open.len(), report.faults.len());
    if !report.faults.is_empty() {
        std::process::exit(1);
    }
}
