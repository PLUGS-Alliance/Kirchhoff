//! The full run's adapters: they start the twin, rustc and Docker through //run, read and write the run's files, and
//! print. What they decide is //fullrun/core's.
//!
//! - `carry`: tests/carry.py, the run through every station.
//! - `keep`: tests/keep.py, the run put into the results the repository keeps.
//! - `spice`: tests/spice.py, ngspice on every deck of a folder, through //solver:docker.

use pyjson::Value;
use pypath::join;
use solver::Solver;
use std::time::Instant;

/// A JSON file under the repository's root.
pub fn json_file(root: &str, name: &str) -> Result<Value, String> {
    let read = pypath::read_text(&join(root, name))?;
    match pyjson::loads(&read) {
        Ok(value) => Ok(value),
        Err(why) => Err(format!("{}: {}", name, why.text())),
    }
}

/// The run's file, tests/run.json.
pub fn run_file(root: &str) -> Result<Value, String> {
    json_file(root, "tests/run.json")
}

/// What `spice` uses: how many decks are solved at once, and the solver of engine/engine.json's adapters.
pub struct Spice {
    pub workers: usize,
    pub image: String,
    pub code: String,
    pub inside: String,
}

/// tests/run.json's `spice`, and the solver it names.
pub fn spice_settings(root: &str, run: &Value) -> Result<Spice, String> {
    let Some(spice) = run.get("spice") else {
        return Err(String::from("tests/run.json has no `spice`"));
    };
    let workers = match spice.get("workers") {
        Some(Value::Int(digits)) => match digits.parse::<usize>() {
            Ok(n) => n,
            Err(_) => return Err(String::from("tests/run.json's spice.workers is not a count")),
        },
        _ => return Err(String::from("tests/run.json's spice has no `workers`")),
    };
    let Some(engine) = spice.get("solver").and_then(|v| v.as_text()) else {
        return Err(String::from("tests/run.json's spice has no `solver`"));
    };
    let engine = json_file(root, engine)?;
    let Some(adapter) = engine.get("adapters").and_then(|a| a.get("solver")) else {
        return Err(String::from("engine/engine.json has no adapters.solver"));
    };
    let field = |name: &str| -> Result<String, String> {
        match adapter.get(name).and_then(|v| v.as_text()) {
            Some(found) => Ok(String::from(found)),
            None => Err(format!("engine/engine.json's adapters.solver has no `{}`", name)),
        }
    };
    Ok(Spice { workers, image: field("image")?, code: join(root, &field("code")?), inside: field("inside")? })
}

/// One deck's end: where it is under the folder, how long it took, the size of its answer and what ngspice said.
pub struct Solved {
    pub relative: String,
    pub seconds: f64,
    pub size: u64,
    pub said: String,
}

/// The line `spice` prints for one deck.
pub fn solved_line(one: &Solved) -> String {
    let mut line = format!("{}: {} s, {} MB", one.relative, pyjson::fixed(one.seconds, 0), pyjson::fixed(one.size as f64 / 1e6, 1));
    if !one.said.is_empty() {
        line.push('\n');
        line.push_str(&pyjson::text::first_chars(&one.said, 2000));
    }
    line
}

fn solve_one(settings: &Spice, folder: &str, deck: &str) -> Result<Solved, String> {
    let began = Instant::now();
    let parent = pypath::resolve(&pypath::parent(deck))?;
    let file = pypath::name(deck);
    let stem = match file.strip_suffix(".cir") {
        Some(stem) => String::from(stem),
        None => file.clone(),
    };
    let text = match std::fs::read(deck) {
        // The deck is written again as it was: Docker's adapter writes NAME.cir before it starts ngspice.
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => return Err(format!("{} is not UTF-8", deck)),
        },
        Err(_) => return Err(format!("{} can't be read", deck)),
    };
    let mut docker = docker::Docker {
        image: settings.image.clone(),
        code: settings.code.clone(),
        inside: settings.inside.clone(),
        folder: parent.clone(),
    };
    let told = docker.solve(&[(stem.clone(), text)], 1);
    let said = match told.first() {
        Some(one) => one.said.clone(),
        None => String::new(),
    };
    let raw = join(&parent, &format!("{}.raw", stem));
    // `deck.relative_to(folder)`: the glob gives `folder/...`, and with the folder `.` the bare name.
    let relative = if folder == "." {
        String::from(deck)
    } else {
        match deck.strip_prefix(folder) {
            Some(rest) => String::from(rest.trim_start_matches('/')),
            None => String::from(deck),
        }
    };
    Ok(Solved { relative, seconds: began.elapsed().as_secs_f64(), size: pypath::size(&raw), said })
}

/// tests/spice.py: has ngspice solve every deck under `folder`, `workers` at once, and prints a line for each deck, in
/// the decks' order. Returns how many decks have no answer.
pub fn spice(settings: &Spice, folder: &str, print: bool) -> Result<usize, String> {
    let folder = pypath::normal(folder);
    let decks = pypath::glob_under(&folder, "*.cir");
    let threads = if settings.workers == 0 { 1 } else if settings.workers > decks.len() { decks.len() } else { settings.workers };
    let mut found: Vec<Option<Result<Solved, String>>> = Vec::new();
    for _ in &decks {
        found.push(None);
    }
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        let mut k = 0;
        while k < threads {
            let mut mine = Vec::new();
            let mut i = k;
            while i < decks.len() {
                mine.push((i, decks[i].clone()));
                i += threads;
            }
            let settings = &*settings;
            let folder = folder.as_str();
            handles.push(scope.spawn(move || {
                let mut out = Vec::new();
                for (i, deck) in mine {
                    out.push((i, solve_one(settings, folder, &deck)));
                }
                out
            }));
            k += 1;
        }
        for handle in handles {
            if let Ok(part) = handle.join() {
                for (i, done) in part {
                    found[i] = Some(done);
                }
            }
        }
    });
    let mut bad = 0;
    for slot in found {
        match slot {
            Some(Ok(one)) => {
                if print {
                    println!("{}", solved_line(&one));
                }
                if one.size == 0 {
                    bad += 1;
                }
            }
            Some(Err(why)) => return Err(why),
            None => return Err(String::from("a deck was not solved")),
        }
    }
    Ok(bad)
}
