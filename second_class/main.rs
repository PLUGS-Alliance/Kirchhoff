//! The class test, which took the place of `tests/second-class/run.py` on 21 December 2026. It loads a class that is
//! not the micro-inverter, step by step, and says what stops it.
//!
//!     bazel build //spec:spec //twin:twin //engine:grade //viewer_build:viewer_build_cli \
//!         //papers_build:papers_build_cli //product:product //place:stages //gates/cli:gates_cli \
//!         //circuit_stations/cli:stations //firmware_build:build
//!     bazel run //second_class -- [--show]
//!
//! The class is PLUGS's smart-plug draft (tests/second-class/pin.json), with three stand-in limits (limits.json), no
//! test rows (rows.json) and a six-part test device (device.json). Its class file is the repository's own,
//! classes/smart-plug.json. They are laid over a folder of links to this repository, so nothing here is changed and
//! the class never looks like one that this repository supports. tests/second-class/steps.json holds the steps and
//! what each one does today. The run fails when a step does something else: when one that loaded stops loading, and
//! also when one that stopped goes further, because then steps.json has to say so. `--show` prints each step's own
//! words.
//!
//! Each program runs through `env`, which sets `KIRCHHOFF_ROOT` to the folder of links, and `PLUGS_REPOSITORY` to the
//! folder beside this repository named `plugs` if it is not set: //run passes this program's own settings on as they
//! are. The root is `$KIRCHHOFF_ROOT`, or the workspace under `bazel run`, or the nearest folder at or above the
//! working folder that holds the specification's pin.

use pypath::{exists, join, parent};

/// Where the test's own files are, under the root.
const HERE: &str = "tests/second-class";

/// How many chains run at once.
const AT_ONCE: usize = 4;

/// What one step did.
struct Ran {
    name: String,
    loaded: bool,
    said: String,
    right: bool,
}

fn stop(why: &str) -> ! {
    eprintln!("{}", why);
    std::process::exit(1)
}

fn or_stop<T>(found: Result<T, String>) -> T {
    match found {
        Ok(value) => value,
        Err(why) => stop(&why),
    }
}

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

/// The root of Kirchhoff's repository.
fn root() -> Result<String, String> {
    if let Some(named) = variable("KIRCHHOFF_ROOT") {
        return Ok(named);
    }
    if let Some(workspace) = variable("BUILD_WORKSPACE_DIRECTORY") {
        return Ok(workspace);
    }
    let here = match std::env::current_dir() {
        Ok(here) => here,
        Err(_) => return Err(String::from("OSError: the working folder can't be read")),
    };
    let mut place = match here.to_str() {
        Some(here) => String::from(here),
        None => return Err(String::from("OSError: the working folder's name is not UTF-8")),
    };
    loop {
        if exists(&join(&place, classes::PIN)) {
            return Ok(place);
        }
        let up = parent(&place);
        if up == place {
            return Err(format!("LookupError: no {} here or above. Set KIRCHHOFF_ROOT.", classes::PIN));
        }
        place = up;
    }
}

fn make_folder(path: &str) -> Result<(), String> {
    match std::fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(_) => Err(format!("FileExistsError: {} can't be made", path)),
    }
}

/// A folder of links to the repository, with the test class's files in it. `requirements/` is made, not linked, and
/// so are its `specifications/` and `limits/`, so that the test class's files go beside the repository's own.
fn overlay(repository: &str, root: &str) -> Result<(), String> {
    let held = ["specifications", "limits"];
    for (name, _) in pypath::listing(repository) {
        if name == ".git" || name == "requirements" || name.starts_with("bazel-") {
            continue;
        }
        planted::symlink(&join(repository, &name), &join(root, &name))?;
    }
    let (from, to) = (join(repository, "requirements"), join(root, "requirements"));
    make_folder(&to)?;
    for (name, _) in pypath::listing(&from) {
        if !held.contains(&name.as_str()) {
            planted::symlink(&join(&from, &name), &join(&to, &name))?;
        }
    }
    for inner in held {
        let (inner_from, inner_to) = (join(&from, inner), join(&to, inner));
        make_folder(&inner_to)?;
        if exists(&inner_from) {
            for (name, _) in pypath::listing(&inner_from) {
                planted::symlink(&join(&inner_from, &name), &join(&inner_to, &name))?;
            }
        }
    }
    let here = join(repository, HERE);
    let laid = [
        ("pin.json", "requirements/specifications/smart-plug.json"),
        ("limits.json", "requirements/limits/smart-plug.json"),
        ("rows.json", "requirements/smart-plug.json"),
    ];
    for (source, target) in laid {
        let place = join(root, target);
        if planted::is_link(&place) && std::fs::remove_file(place.as_str()).is_err() {
            return Err(format!("PermissionError: the link {} can't be removed", place));
        }
        planted::copy_file(&join(&here, source), &place)?;
    }
    Ok(())
}

/// A step's words with `{root}`, `{design}`, `{composed}`, `{out}` and `{bin}` filled in.
fn filled(word: &str, words: &[(&str, String)]) -> String {
    let mut out = String::from(word);
    for (key, value) in words {
        out = out.replace(key, value);
    }
    out
}

/// Runs one chain's steps in order, each in the folder of links, and says what each did.
fn chain(steps: &pyjson::Value, words: &[(&str, String)], settings: &[String], root: &str) -> Result<Vec<Ran>, String> {
    let mut found = Vec::new();
    let Some(steps) = steps.items() else {
        return Err(String::from("tests/second-class/steps.json: a chain is not a list"));
    };
    for step in steps {
        let name = step.get("step").and_then(|one| one.as_text()).unwrap_or("");
        let mut line: Vec<String> = settings.to_vec();
        if let Some(run) = step.get("run").and_then(|run| run.items()) {
            for word in run {
                line.push(filled(word.as_text().unwrap_or(""), words));
            }
        }
        let ran = planted::start("env", &line, Some(root))?;
        let mut said = ran.stdout.clone();
        said.push_str(&ran.stderr);
        let loads = step.get("loads").map(|loads| loads.truthy()).unwrap_or(false);
        let says = step.get("says").and_then(|says| says.as_text()).unwrap_or("");
        let right = ran.passed == loads && said.contains(says);
        found.push(Ran { name: String::from(name), loaded: ran.passed, said, right });
    }
    Ok(found)
}

/// The lines of what a step said that hold more than spaces, as `said.strip().splitlines()` with the blank ones left out.
fn lines_of(said: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in pyjson::strip(said).split('\n') {
        if !pyjson::strip(line).is_empty() {
            out.push(String::from(line));
        }
    }
    out
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let show = arguments.iter().skip(1).any(|one| one == "--show");
    let repository = or_stop(root());
    let here = join(&repository, HERE);
    let plan = or_stop(planted::json_file(&join(&here, "steps.json")));
    let chains: Vec<pyjson::Value> = match plan.get("chains").and_then(|chains| chains.items()) {
        Some(chains) => chains.clone(),
        None => stop("tests/second-class/steps.json: no list of chains"),
    };
    let folder = or_stop(planted::temporary_folder());
    let (root, out) = (join(&folder, "root"), join(&folder, "out"));
    let ready = make_folder(&root).and_then(|_| make_folder(&out)).and_then(|_| overlay(&repository, &root));
    let design = join(&root, "smart-plug-test.json");
    let ready = ready.and_then(|_| planted::copy_file(&join(&here, "device.json"), &design));
    if let Err(why) = ready {
        planted::remove_temporary(&folder);
        stop(&why);
    }
    let words = [
        ("{root}", root.clone()),
        ("{design}", design.clone()),
        ("{composed}", join(&out, "device.json")),
        ("{out}", out.clone()),
        ("{bin}", join(&repository, "bazel-bin")),
    ];
    let mut settings = vec![format!("KIRCHHOFF_ROOT={}", root)];
    if std::env::var("PLUGS_REPOSITORY").is_err() {
        settings.push(format!("PLUGS_REPOSITORY={}", join(&parent(&repository), "plugs")));
    }
    let mut found: Vec<Option<Result<Vec<Ran>, String>>> = Vec::new();
    for _ in &chains {
        found.push(None);
    }
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        let mut k = 0;
        while k < AT_ONCE {
            let mut mine = Vec::new();
            let mut i = k;
            while i < chains.len() {
                mine.push(i);
                i += AT_ONCE;
            }
            let (chains, words, settings, root) = (&chains, &words, &settings, root.as_str());
            handles.push(scope.spawn(move || {
                let mut part = Vec::new();
                for i in mine {
                    part.push((i, chain(&chains[i], words, settings, root)));
                }
                part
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
    planted::remove_temporary(&folder);
    let mut changed = 0;
    for slot in found {
        let steps = match slot {
            Some(Ok(steps)) => steps,
            Some(Err(why)) => stop(&why),
            None => stop("a chain did not finish"),
        };
        for step in steps {
            let lines = lines_of(&step.said);
            let last: String = match lines.last() {
                Some(last) => last.chars().take(150).collect(),
                None => String::new(),
            };
            let verdict = if step.right { "as before" } else { "CHANGED" };
            let loaded = if step.loaded { "loads" } else { "stops" };
            println!("{:<10} {:<6} {:<30} {}", verdict, loaded, step.name, last);
            if show {
                for line in lines.iter().take(20) {
                    println!("    {}", line);
                }
            }
            if !step.right {
                changed += 1;
            }
        }
    }
    if changed > 0 {
        println!("{} steps differ from tests/second-class/steps.json", changed);
        std::process::exit(1);
    }
    println!("each step did what tests/second-class/steps.json says");
}
