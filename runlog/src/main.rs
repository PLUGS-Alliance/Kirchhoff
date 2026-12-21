//! The run log on the command line. It takes what `python3 runs/log.py` takes and prints what that prints:
//!
//!     runlog LOG start PART [--note TEXT] [--at TIME]
//!     runlog LOG finish PART --verdict TEXT [--note TEXT] [--agents ID ...] [--outside FILE.json ...]
//!     runlog LOG note PART --note TEXT
//!     runlog LOG check
//!     runlog LOG table
//!
//! This is the adapter: it reads the log, the clock, Claude Code's transcripts (`RUN_TRANSCRIPT`) and the `--outside`
//! files, starts `git` through //run, appends the new line, and prints. What a line says, whether a log holds and
//! what its table is are the core's (`runlog_core`). Where Python would stop with a traceback, this writes the
//! exception's kind and message (`runlog: KeyError: 'after'`) to standard error and exits with 1, as Python does.

use pyjson::args::{prog, read, usage, Count, Given, Kind, Optional, Positional, Read};
use pyjson::Value;
use runlog_core::tokens::{messages, read_prices, used, Prices, Said, PRICES};
use runlog_core::{check, check_report, lines, new_row, Asked, Fault};

const EVENTS: [&str; 5] = ["start", "finish", "note", "check", "table"];

const POSITIONALS: [Positional; 3] = [
    Positional { name: "log", count: Count::One, choices: &[], kind: Kind::Text },
    Positional { name: "event", count: Count::One, choices: &EVENTS, kind: Kind::Text },
    Positional { name: "part", count: Count::Optional, choices: &[], kind: Kind::Text },
];

const OPTIONS: [Optional; 5] = [
    Optional { name: "--verdict", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--note", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--at", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--agents", count: Count::Star, required: false, kind: Kind::Text },
    Optional { name: "--outside", count: Count::Star, required: false, kind: Kind::Text },
];

const HELP: &str = "positional arguments:
  log
  {start,finish,note,check,table}
  part

options:
  -h, --help            show this help message and exit
  --verdict VERDICT
  --note NOTE
  --at AT               the clock time, if the line comes late
  --agents [AGENTS ...]
                        the agents that did the part, by the names of their
                        transcripts
  --outside [OUTSIDE ...]
                        what `claude -p --output-format json` printed";

fn usage_of(name: &str) -> String {
    usage(
        name,
        &["[-h]", "[--verdict VERDICT]", "[--note NOTE]", "[--at AT]", "[--agents [AGENTS ...]]", "[--outside [OUTSIDE ...]]"],
        &["log", "{start,finish,note,check,table}", "[part]"],
    )
}

fn wrong(name: &str, why: &str) -> ! {
    eprintln!("{}", usage_of(name));
    eprintln!("{}: error: {}", name, why);
    std::process::exit(2)
}

fn stop(name: &str, why: Fault) -> ! {
    eprintln!("{}: {}", name, why.0);
    std::process::exit(1)
}

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

fn exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok()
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

/// The root of Kirchhoff's repository: `$KIRCHHOFF_ROOT`; or, under `bazel run`, the workspace; or the nearest folder
/// at or above the working folder that holds `runlog/BUILD.bazel`. `git` starts in the root's `runs/`, where the retired
/// `runs/log.py` started it.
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
        if exists(&join(&place, "runlog/BUILD.bazel")) {
            return Ok(place);
        }
        let up = parent(&place);
        if up == place {
            return Err(Fault(String::from(
                "LookupError: no runlog/BUILD.bazel here or above, so this is not in Kirchhoff's repository. Set KIRCHHOFF_ROOT.",
            )));
        }
        place = up;
    }
}

/// `git(*words)`: what git printed, decoded and stripped, if it succeeded; `None` if it failed.
fn git(words: &[&str]) -> Result<Option<String>, Fault> {
    let runs = join(&root()?, "runs");
    let mut arguments: Vec<&str> = vec!["-C", runs.as_str()];
    for word in words {
        arguments.push(word);
    }
    match run::run("git", &arguments, None, None) {
        Ok(done) => {
            if done.succeeded() {
                let text = String::from_utf8_lossy(&done.stdout);
                let text = pyjson::text::universal(&text);
                Ok(Some(String::from(pyjson::strip(&text))))
            } else {
                Ok(None)
            }
        }
        Err(why) => Err(Fault(format!("FileNotFoundError: git: {}", why))),
    }
}

/// `log.read_text()`, or `None` if there is no such file.
fn read_text(path: &str) -> Result<Option<String>, Fault> {
    match std::fs::metadata(path) {
        Err(_) => Ok(None),
        Ok(_) => match std::fs::read(path) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => Ok(Some(text)),
                Err(_) => Err(Fault(format!("UnicodeDecodeError: {} is not UTF-8", path))),
            },
            Err(why) => Err(Fault(format!("OSError: {}: {}", path, why))),
        },
    }
}

fn log_lines(path: &str) -> Result<Vec<String>, Fault> {
    Ok(match read_text(path)? {
        Some(text) => lines(&text),
        None => Vec::new(),
    })
}

/// A path made absolute, with `.` and `..` taken out by their names, as `os.path.abspath` does.
fn absolute(path: &str) -> Result<String, Fault> {
    let whole = if path.starts_with('/') {
        String::from(path)
    } else {
        let Ok(here) = std::env::current_dir() else {
            return Err(Fault(String::from("OSError: the working folder can't be read")));
        };
        let Some(here) = here.to_str() else {
            return Err(Fault(String::from("OSError: the working folder's name is not UTF-8")));
        };
        join(here, path)
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in whole.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            parts.pop();
            continue;
        }
        parts.push(part);
    }
    Ok(format!("/{}", parts.join("/")))
}

/// `pathlib.Path(path).resolve()`: links followed where the path exists, the rest kept as it is named.
fn resolve(path: &str) -> Result<String, Fault> {
    let whole = absolute(path)?;
    let mut head = whole.clone();
    let mut tail: Vec<String> = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(&head) {
            if let Some(real) = real.to_str() {
                let mut out = String::from(real);
                let mut i = tail.len();
                while i > 0 {
                    i -= 1;
                    out = join(&out, &tail[i]);
                }
                return Ok(out);
            }
        }
        if head == "/" {
            return Ok(whole);
        }
        let name = match head.rfind('/') {
            Some(at) => String::from(&head[at + 1..]),
            None => head.clone(),
        };
        tail.push(name);
        head = parent(&head);
    }
}

/// `check(log)`: the faults, with the log compared to the one in the last commit.
fn checked(path: &str) -> Result<Vec<String>, Fault> {
    let all = log_lines(path)?;
    // Python reads every line before it asks git anything, so a line that is not JSON stops it first.
    let _ = check(&all, None)?;
    let committed = match git(&["rev-parse", "--show-toplevel"])? {
        Some(top) if !top.is_empty() => {
            let real = resolve(path)?;
            let inside = if top == "/" {
                Some(String::from(&real[1..]))
            } else if real.starts_with(&format!("{}/", top)) {
                Some(String::from(&real[top.len() + 1..]))
            } else if real == top {
                Some(String::new())
            } else {
                None
            };
            let Some(inside) = inside else {
                return Err(Fault(format!("ValueError: '{}' is not in the subpath of '{}'", real, top)));
            };
            let place = if inside.is_empty() { String::from("HEAD:.") } else { format!("HEAD:{}", inside) };
            git(&["show", &place])?
        }
        _ => None,
    };
    let kept = match &committed {
        Some(text) if !text.is_empty() => Some(pyjson::splitlines(text)),
        _ => None,
    };
    match &kept {
        Some(kept) => check(&all, Some(&kept[..])),
        None => check(&all, None),
    }
}

/// The transcripts: the session's own (`RUN_TRANSCRIPT`) as `session`, then each agent's, found as Python's
/// `glob(path[:-6] + '/**/*.jsonl', recursive=True)` finds them, sorted, by name without `agent-`.
fn transcripts() -> Vec<(String, String)> {
    let Some(path) = variable("RUN_TRANSCRIPT") else {
        return Vec::new();
    };
    if !exists(&path) {
        return Vec::new();
    }
    let count = path.chars().count();
    let folder: String = if count >= 6 { path.chars().take(count - 6).collect() } else { String::new() };
    let mut found: Vec<String> = Vec::new();
    if !folder.is_empty() {
        walk(&folder, &mut found, 0);
    }
    found.sort();
    let mut files: Vec<(String, String)> = vec![(String::from("session"), path.clone())];
    for file in found {
        let base = match file.rfind('/') {
            Some(at) => String::from(&file[at + 1..]),
            None => file.clone(),
        };
        let stem = match base.rfind('.') {
            Some(at) if at > 0 => String::from(&base[..at]),
            _ => base.clone(),
        };
        let name = match stem.strip_prefix("agent-") {
            Some(rest) => String::from(rest),
            None => stem,
        };
        let mut placed = false;
        for entry in files.iter_mut() {
            if entry.0 == name {
                entry.1 = file.clone();
                placed = true;
            }
        }
        if !placed {
            files.push((name, file));
        }
    }
    files
}

/// Every `*.jsonl` file at or under `folder`, leaving out names that start with a dot, as `glob` does.
fn walk(folder: &str, found: &mut Vec<String>, depth: usize) {
    if depth > 64 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        names.push(String::from(name));
    }
    for name in names {
        if name.starts_with('.') {
            continue;
        }
        let path = join(folder, &name);
        let Ok(status) = std::fs::metadata(&path) else {
            continue;
        };
        if status.is_dir() {
            walk(&path, found, depth + 1);
        } else if name.ends_with(".jsonl") {
            found.push(path);
        }
    }
}

/// A transcript read as `open(file, errors='replace')` reads it.
fn transcript(path: &str) -> Result<Vec<Said>, Fault> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(why) => return Err(Fault(format!("OSError: {}: {}", path, why))),
    };
    messages(&String::from_utf8_lossy(&bytes))
}

/// `pathlib.Path(file).name`.
fn file_name(path: &str) -> String {
    let mut last = "";
    for part in path.split('/') {
        if !part.is_empty() && part != "." {
            last = part;
        }
    }
    if path.split('/').last() == Some("..") {
        return String::from("..");
    }
    String::from(last)
}

fn written(name: &str, given: &Given, prices: &Prices) -> Result<(), Fault> {
    let log = given.positional(0).unwrap_or("");
    let event = given.positional(1).unwrap_or("");
    let part = given.positional(2).unwrap_or("");
    let verdict = given.word(0);
    if part.is_empty() || (event == "finish" && verdict.map_or(true, |v| v.is_empty())) {
        wrong(name, "a start needs a part, and a finish needs a part and a verdict");
    }
    let now = clock::now_text();
    let files = transcripts();
    let tokens = if files.is_empty() {
        None
    } else {
        let mut each: Vec<Vec<Said>> = Vec::new();
        for (_, path) in &files {
            each.push(transcript(path)?);
        }
        let mut lists: Vec<&[Said]> = Vec::new();
        for list in &each {
            lists.push(&list[..]);
        }
        let all = used(&lists)?;
        let mut who = Vec::new();
        let mut i = 0;
        while i < files.len() {
            who.push((files[i].0.clone(), used(&[&each[i][..]])?));
            i += 1;
        }
        Some((all, who))
    };
    let commit = git(&["rev-parse", "--short", "HEAD"])?;
    let branch = git(&["branch", "--show-current"])?;
    let mut outside: Vec<(String, Value)> = Vec::new();
    if let Some(files) = given.option(4) {
        for file in files {
            let Some(text) = read_text(file)? else {
                return Err(Fault(format!("FileNotFoundError: [Errno 2] No such file or directory: {}", pyjson::repr_text(file))));
            };
            let said = match pyjson::loads(&pyjson::text::universal(&text)) {
                Ok(value) => value,
                Err(why) => return Err(Fault(format!("json.decoder.JSONDecodeError: {}", why.text()))),
            };
            outside.push((file_name(file), said));
        }
    }
    let all = log_lines(log)?;
    let before = match all.last() {
        Some(line) => line.clone(),
        None => String::new(),
    };
    let mut agents = Vec::new();
    if let Some(named) = given.option(3) {
        for agent in named {
            agents.push(agent.clone());
        }
    }
    let asked = Asked {
        at: given.word(2).map(String::from),
        now,
        event: String::from(event),
        part: String::from(part),
        commit,
        branch,
        tokens,
        agents,
        verdict: verdict.map(String::from),
        note: given.word(1).map(String::from),
        outside,
        before,
    };
    let (row, shown) = new_row(&asked, prices)?;
    let folder = parent(log);
    if folder != "." && std::fs::create_dir_all(&folder).is_err() {
        return Err(Fault(format!("OSError: can't make {}", folder)));
    }
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    let Ok(mut out) = options.open(log) else {
        return Err(Fault(format!("OSError: can't open {}", log)));
    };
    use std::io::Write;
    if out.write_all(format!("{}\n", row).as_bytes()).is_err() {
        return Err(Fault(format!("OSError: can't write {}", log)));
    }
    println!("{}", shown);
    Ok(())
}

fn main() {
    // Under `bazel run`, a path on the command line is read from the folder it was started in, not the runfiles.
    if let Some(caller) = variable("BUILD_WORKING_DIRECTORY") {
        if std::env::set_current_dir(caller.as_str()).is_err() {
            stop("runlog", Fault(format!("OSError: can't go to {}", caller)));
        }
    }
    let arguments: Vec<String> = std::env::args().collect();
    let name = match arguments.first() {
        Some(first) => prog(first),
        None => String::from("runlog"),
    };
    let given = match read(&POSITIONALS, &OPTIONS, &arguments[1..]) {
        Read::Given(given) => given,
        Read::Help => {
            println!("{}", usage_of(&name));
            println!();
            println!("{}", HELP);
            std::process::exit(0);
        }
        Read::Wrong(why) => wrong(&name, &why),
    };
    let prices = match pyjson::loads(PRICES) {
        Ok(value) => match read_prices(&value) {
            Ok(prices) => prices,
            Err(why) => stop(&name, Fault(format!("ValueError: {}", why))),
        },
        Err(why) => stop(&name, Fault(format!("ValueError: the prices are not JSON: {}", why.text()))),
    };
    let log = given.positional(0).unwrap_or("");
    match given.positional(1).unwrap_or("") {
        "check" => match checked(log) {
            Ok(faults) => {
                let all = match log_lines(log) {
                    Ok(all) => all,
                    Err(why) => stop(&name, why),
                };
                let (said, status) = check_report(&all, &faults);
                println!("{}", said);
                std::process::exit(status);
            }
            Err(why) => stop(&name, why),
        },
        "table" => {
            let all = match log_lines(log) {
                Ok(all) => all,
                Err(why) => stop(&name, why),
            };
            match runlog_core::table::table(&all, &prices) {
                Ok(text) => print!("{}", text),
                Err(why) => stop(&name, why),
            }
        }
        _ => {
            if let Err(why) = written(&name, &given, &prices) {
                stop(&name, why);
            }
        }
    }
}
