//! The loop review on the command line. It does what `python3 review/check.py` does and prints what that prints: the
//! two gates and the measures, with exit status 1 if a gate fails.
//!
//! This is the adapter: it finds the scores the Bench keeps, reads them and `review/findings.json`, and takes the
//! day from the local clock. What passes and what is printed are the core's (`loopcheck_core`). Where Python would
//! stop with a traceback, this writes the exception's kind and message to standard error and exits with 1, after
//! what Python would have printed before it stopped.
//!
//! Run it in Kirchhoff's repository, under `bazel run //loopcheck`, or with `KIRCHHOFF_ROOT` set.

use loopcheck_core::{report, Fault};
use pyjson::Value;

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

fn join(folder: &str, name: &str) -> String {
    if folder.ends_with('/') { format!("{}{}", folder, name) } else { format!("{}/{}", folder, name) }
}

fn parent(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => String::from("/"),
        Some(at) => String::from(&trimmed[..at]),
        None => String::from("."),
    }
}

fn exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok()
}

fn is_dir(path: &str) -> bool {
    match std::fs::metadata(path) {
        Ok(status) => status.is_dir(),
        Err(_) => false,
    }
}

/// The root of Kirchhoff's repository: `$KIRCHHOFF_ROOT`; or, under `bazel run`, the workspace; or the nearest folder
/// at or above the working folder that holds `review/findings.json`, the findings the review reads.
fn root() -> Result<String, Fault> {
    if let Some(named) = variable("KIRCHHOFF_ROOT") {
        return Ok(named);
    }
    if let Some(workspace) = variable("BUILD_WORKSPACE_DIRECTORY") {
        return Ok(workspace);
    }
    let Ok(here) = std::env::current_dir() else {
        return Err(Fault(String::from("OSError: the working folder can't be read")));
    };
    let Some(here) = here.to_str() else {
        return Err(Fault(String::from("OSError: the working folder's name is not UTF-8")));
    };
    let mut place = String::from(here);
    loop {
        if exists(&join(&place, "review/findings.json")) {
            return Ok(place);
        }
        let up = parent(&place);
        if up == place {
            return Err(Fault(String::from(
                "LookupError: no review/findings.json here or above, so this is not in Kirchhoff's repository. Set KIRCHHOFF_ROOT.",
            )));
        }
        place = up;
    }
}

/// `path.read_text()`: the file as UTF-8, with Python's text-mode newlines.
fn read_text(path: &str) -> Result<String, Fault> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(pyjson::text::universal(&text)),
            Err(_) => Err(Fault(format!("UnicodeDecodeError: {} is not UTF-8", path))),
        },
        Err(why) => Err(Fault(format!("OSError: {}: {}", path, why))),
    }
}

fn json_of(text: &str) -> Result<Value, Fault> {
    match pyjson::loads(text) {
        Ok(value) => Ok(value),
        Err(why) => Err(Fault(format!("json.decoder.JSONDecodeError: {}", why.text()))),
    }
}

/// The names in a folder that end in `ending`, sorted; none if it is not a folder. `pathlib`'s `glob('*' + ending)`
/// matches names that start with a dot too.
fn names_in(folder: &str, ending: &str, folders_only: bool) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if !is_dir(folder) {
        return names;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return names;
    };
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.ends_with(ending) {
            continue;
        }
        if folders_only && !is_dir(&join(folder, name)) {
            continue;
        }
        names.push(String::from(name));
    }
    names.sort();
    names
}

/// `scores()`: every file in which the Bench keeps a score, and the score rows in the stages' logs, by name, for each
/// class that has a file: its class file says where its results are.
fn scores(root: &str) -> Result<Vec<(String, Value)>, Fault> {
    let mut found: Vec<(String, Value)> = Vec::new();
    for class in classes::every(root).map_err(Fault)? {
        scores_of(root, &class, &mut found)?;
    }
    Ok(found)
}

/// The scores of one class. A class that keeps no results of a kind adds none.
fn scores_of(root: &str, class: &classes::Class, found: &mut Vec<(String, Value)>) -> Result<(), Fault> {
    if let Ok(bench) = class.need("results.bench") {
        for name in names_in(&join(root, &bench), ".json", false) {
            let place = format!("{}/{}", bench, name);
            found.push((place.clone(), json_of(&read_text(&join(root, &place))?)?));
        }
    }
    let kept_stages = class.need("results.stages");
    let mut wholes = Vec::new();
    if let Ok(device) = class.need("results.device") {
        wholes.push(format!("{}/scorecard.json", device));
    }
    if let Ok(stages) = &kept_stages {
        wholes.push(format!("{}/stages.json", stages));
    }
    for place in wholes {
        let path = join(root, &place);
        if exists(&path) {
            found.push((place, json_of(&read_text(&path)?)?));
        }
    }
    let Ok(kept_stages) = kept_stages else {
        return Ok(());
    };
    let stages = join(root, &kept_stages);
    let folders = names_in(&stages, "", true);
    for folder in &folders {
        let place = format!("{}/{}/summary.json", kept_stages, folder);
        let path = join(root, &place);
        if exists(&path) {
            found.push((place, json_of(&read_text(&path)?)?));
        }
    }
    for folder in &folders {
        for name in names_in(&join(&stages, folder), ".jsonl", false) {
            let place = format!("{}/{}/{}", kept_stages, folder, name);
            let text = read_text(&join(root, &place))?;
            let mut number = 0;
            for line in pyjson::splitlines(&text) {
                number += 1;
                let row = json_of(&line)?;
                let kind = match &row {
                    Value::Object(_) => row.get("kind"),
                    other => {
                        return Err(Fault(format!("AttributeError: '{}' object has no attribute 'get'", other.type_name())));
                    }
                };
                if let Some(Value::Text(kind)) = kind {
                    if kind.as_str() == "score" {
                        found.push((format!("{}:{}", place, number), row));
                    }
                }
            }
        }
    }
    Ok(())
}

/// The fields every score's stamp must have: engine/engine.json's `stamp.keys`, written there once.
fn stamp_keys(root: &str) -> Result<Vec<String>, Fault> {
    let engine = json_of(&read_text(&join(root, "engine/engine.json"))?)?;
    let mut keys = Vec::new();
    if let Some(stamp) = engine.get("stamp") {
        if let Some(listed) = stamp.get("keys").and_then(|k| k.items()) {
            for key in listed {
                match key {
                    Value::Text(text) => keys.push(text.clone()),
                    _ => return Err(Fault(String::from("engine/engine.json's stamp.keys holds a value that is no text"))),
                }
            }
            return Ok(keys);
        }
    }
    Err(Fault(String::from("engine/engine.json has no stamp.keys")))
}

fn stop(why: Fault) -> ! {
    eprintln!("loopcheck: {}", why.0);
    std::process::exit(1)
}

fn main() {
    let today = clock::today();
    let root = match root() {
        Ok(root) => root,
        Err(why) => stop(why),
    };
    let kept = match scores(&root) {
        Ok(kept) => kept,
        Err(why) => stop(why),
    };
    let findings = join(&root, "review/findings.json");
    let record = if exists(&findings) {
        match read_text(&findings) {
            Ok(text) => json_of(&text),
            Err(why) => Err(why),
        }
    } else {
        Err(Fault(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", findings)))
    };
    let keys = match stamp_keys(&root) {
        Ok(keys) => keys,
        Err(why) => stop(why),
    };
    let (printed, status) = report(&kept, &keys, record, today);
    print!("{}", printed);
    match status {
        Ok(code) => std::process::exit(code),
        Err(why) => stop(why),
    }
}
