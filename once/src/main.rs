//! Each fact is written once: the check that was `each_fact_is_written_once` in bench/test.py.
//!
//! once/once.json names each fact that was written in more than one place, its home, and the patterns that found a
//! copy before. This reads every file that git tracks in the repository, as text, and fails when a home no longer
//! holds its fact or when any other file has a copy. Results, a run's folder, fixtures, tests, prose and pictures are
//! not read, nor once/once.json itself: they may quote a fact.
//!
//! Run it in Kirchhoff's repository: `bazel run //once`, or with `KIRCHHOFF_ROOT` set. //once:live_test runs it under
//! `bazel test` on the working tree. It prints one line and exits 0 when each fact is written once; it writes each
//! fault to standard error and exits 1 when not, and exits 2 when it can't read what it needs.

use pyjson::Value;

/// The table, from the root.
const TABLE: &str = "once/once.json";
/// Folders whose files may quote a fact: what was found, and fixtures.
const QUOTED: [&str; 2] = ["results/", "fixtures/"];
/// The folder of the runs. A file in a run's own folder, `runs/<run>/...`, is what that run found, as `results/` is.
const RUNS: &str = "runs/";
/// Parts of a path that make it a test's fixture.
const FIXTURE: [&str; 3] = ["/given/", "/golden/", "/tests/"];
/// Endings of files that are tests, prose or pictures.
const ENDS: [&str; 9] = ["tests.rs", ".md", ".svg", ".html", ".jsonl", ".woff2", ".pdf", ".png", ".txt"];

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

fn stop(why: String) -> ! {
    eprintln!("once: {}", why);
    std::process::exit(2);
}

/// The root of Kirchhoff's repository: `$KIRCHHOFF_ROOT`; or, under `bazel run`, the workspace; or the nearest folder
/// at or above the working folder that holds once/once.json.
fn root() -> String {
    if let Some(named) = variable("KIRCHHOFF_ROOT") {
        return named;
    }
    if let Some(workspace) = variable("BUILD_WORKSPACE_DIRECTORY") {
        return workspace;
    }
    let Ok(here) = std::env::current_dir() else {
        stop(String::from("the working folder can't be read"));
    };
    let Some(here) = here.to_str() else {
        stop(String::from("the working folder's name is not UTF-8"));
    };
    let mut place = String::from(here);
    loop {
        if std::fs::metadata(join(&place, TABLE)).is_ok() {
            return place;
        }
        let up = parent(&place);
        if up == place {
            stop(format!("no {} here or above, so this is not in Kirchhoff's repository. Set KIRCHHOFF_ROOT.", TABLE));
        }
        place = up;
    }
}

/// A file's text with its line ends made `\n`, as Python's `read_text` gives it; `None` if it can't be read as UTF-8.
fn text_of(path: &str) -> Option<String> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Some(pyjson::text::universal(&text)),
            Err(_) => None,
        },
        Err(_) => None,
    }
}

/// Whether a tracked file is read: not the table, a result, a fixture, a test, prose or a picture.
fn looked_at(file: &str) -> bool {
    if file == TABLE {
        return false;
    }
    for start in QUOTED {
        if file.starts_with(start) {
            return false;
        }
    }
    if file.starts_with(RUNS) && file[RUNS.len()..].contains('/') {
        return false;
    }
    let rooted = format!("/{}", file);
    for part in FIXTURE {
        if rooted.contains(part) {
            return false;
        }
    }
    for end in ENDS {
        if file.ends_with(end) {
            return false;
        }
    }
    true
}

/// The files git tracks under the root, in its order.
fn tracked(root: &str) -> Vec<String> {
    let done = match run::run("git", &["-C", root, "ls-files", "-z"], None, None) {
        Ok(done) => done,
        Err(why) => stop(format!("git can't be started: {}", why)),
    };
    if !done.succeeded() {
        stop(format!("git ls-files failed: {}", String::from_utf8_lossy(&done.stderr).trim()));
    }
    let mut files = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < done.stdout.len() {
        if done.stdout[at] == 0 {
            if at > start {
                files.push(String::from_utf8_lossy(&done.stdout[start..at]).into_owned());
            }
            start = at + 1;
        }
        at += 1;
    }
    files
}

/// One home of a fact, as the table has it, and the files it stands for: itself, each file that a name with one `*`
/// matches in its folder, or for `@KEY` the file that each class's file names at that key.
struct Home {
    said: String,
    files: Vec<String>,
}

fn home_of(said: String, classes: &[classes::Class], tracked: &[String]) -> Home {
    let mut files = Vec::new();
    if let Some(key) = said.strip_prefix('@') {
        for class in classes {
            for file in class.all(key) {
                if !files.contains(&file) {
                    files.push(file);
                }
            }
        }
    } else if let Some(at) = said.find('*') {
        let (before, after) = (&said[..at], &said[at + 1..]);
        for file in tracked {
            if let Some(rest) = file.strip_prefix(before) {
                if let Some(middle) = rest.strip_suffix(after) {
                    if !middle.contains('/') {
                        files.push(file.clone());
                    }
                }
            }
        }
    } else {
        files.push(said.clone());
    }
    Home { said, files }
}

/// One fact of the table: what it is, its homes and its patterns, compiled.
struct Fact {
    fact: String,
    homes: Vec<Home>,
    patterns: Vec<pyre::Regex>,
}

fn texts(value: Option<&Value>, what: &str, fact: &str) -> Vec<String> {
    let items = match value {
        Some(Value::List(items)) => items,
        _ => stop(format!("{}: {} of \"{}\" is not a list", TABLE, what, fact)),
    };
    let mut out = Vec::new();
    for item in items {
        match item.as_text() {
            Some(text) => out.push(String::from(text)),
            None => stop(format!("{}: {} of \"{}\" holds a {}, not a text", TABLE, what, fact, item.type_name())),
        }
    }
    out
}

fn table(root: &str, tracked: &[String]) -> Vec<Fact> {
    let classes = match classes::every(root) {
        Ok(classes) => classes,
        Err(why) => stop(why),
    };
    let Some(source) = text_of(&join(root, TABLE)) else {
        stop(format!("{} can't be read", TABLE));
    };
    let doc = match pyjson::loads(&source) {
        Ok(doc) => doc,
        Err(fault) => stop(format!("{}: {}", TABLE, fault.message)),
    };
    let rows = match doc.get("facts") {
        Some(Value::List(rows)) => rows.clone(),
        _ => stop(format!("{} has no list of facts", TABLE)),
    };
    let mut facts = Vec::new();
    for row in &rows {
        let fact = match row.get("fact") {
            Some(Value::Text(fact)) => fact.as_str(),
            _ => stop(format!("{}: a fact has no name", TABLE)),
        };
        let mut homes = Vec::new();
        for said in texts(row.get("homes"), "the homes", fact) {
            homes.push(home_of(said, &classes, tracked));
        }
        let mut patterns = Vec::new();
        for pattern in texts(row.get("patterns"), "the patterns", fact) {
            match pyre::compile(&pattern, 0) {
                Ok(compiled) => patterns.push(compiled),
                Err(why) => stop(format!("{}: \"{}\" has a pattern that can't be read, {}: {}", TABLE, fact, pattern, why)),
            }
        }
        facts.push(Fact { fact: String::from(fact), homes, patterns });
    }
    facts
}

fn holds(fact: &Fact, text: &[char]) -> bool {
    for pattern in &fact.patterns {
        if pattern.search_chars(text, 0).is_some() {
            return true;
        }
    }
    false
}

fn main() {
    let root = root();
    let tracked = tracked(&root);
    let facts = table(&root, &tracked);
    let mut files: Vec<(String, Vec<char>)> = Vec::new();
    for file in &tracked {
        if !looked_at(file) {
            continue;
        }
        if let Some(text) = text_of(&join(&root, file)) {
            files.push((file.clone(), pyre::chars_of(&text)));
        }
    }
    let mut faults = Vec::new();
    for fact in &facts {
        let mut said = Vec::new();
        let mut may = Vec::new();
        for home in &fact.homes {
            said.push(home.said.clone());
            may.extend(home.files.iter().cloned());
            let mut held = false;
            for (file, text) in &files {
                if home.files.contains(file) && holds(fact, text) {
                    held = true;
                }
            }
            if !held {
                faults.push(format!("{}: {} no longer holds it", fact.fact, home.said));
            }
        }
        for (file, text) in &files {
            if !may.contains(file) && holds(fact, text) {
                faults.push(format!("{}: {} has a copy; its home is {}", fact.fact, file, said.join(" and ")));
            }
        }
    }
    if !faults.is_empty() {
        for fault in &faults {
            eprintln!("{}", fault);
        }
        std::process::exit(1);
    }
    println!("{} facts, each written once, in the {} tracked files read", facts.len(), files.len());
}
