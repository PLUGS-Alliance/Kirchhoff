//! Asks a model for a design, in a fresh conversation with no tools, and scores what comes back. It takes what
//! `python3 bench/ask.py` takes, and writes and prints what that does:
//!
//!     ask MODEL OUT --reference REFERENCE/score.json [--rounds 1] [--effort LEVEL] [--begin HAND_IN SCORE]
//!         [--workers 5] [--twin PATH] [--class CLASS]
//!
//! `--class` is the class of device to ask for, the pinned one if it is not set; its class file names the brief, the
//! family and the catalogue. The scorer takes the class that the hand-in names.
//!
//! Two settings, which `ask.py` does not have, name the programs it starts:
//!
//! - `BENCH_CLAUDE`: the model's program, `claude` if it is not set. A stand-in that prints a fixed answer tests this
//!   without a model.
//! - `BENCH_SCORE`: the scorer, which is run as `BENCH_SCORE HAND-IN OUT --reference R --twin T --workers N` and
//!   writes `OUT/score.json`. If it is not set, `ROOT/bazel-bin/engine/score`, the Bench's own scorer (`//engine:score`),
//!   which took the place of `bench/score.py`.
//!
//! This is the adapter: files, the two programs (through //run), and printing. What a turn asks, what is told back
//! and what each round keeps are the core's (`ask_core`).

use ask_core::{again, begun, brief, command, hand_in_of, printed, round_row, session_of, table, Fault};
use pyjson::args::{prog, python_int, read, usage, Count, Kind, Optional, Positional, Read};
use pyjson::Value;
use std::io::Write;

const POSITIONALS: [Positional; 2] = [
    Positional { name: "model", count: Count::One, choices: &[], kind: Kind::Text },
    Positional { name: "out", count: Count::One, choices: &[], kind: Kind::Text },
];

const OPTIONS: [Optional; 7] = [
    Optional { name: "--reference", count: Count::One, required: true, kind: Kind::Text },
    Optional { name: "--rounds", count: Count::One, required: false, kind: Kind::Int },
    Optional { name: "--effort", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--begin", count: Count::Two, required: false, kind: Kind::Text },
    Optional { name: "--workers", count: Count::One, required: false, kind: Kind::Int },
    Optional { name: "--twin", count: Count::One, required: false, kind: Kind::Text },
    Optional { name: "--class", count: Count::One, required: false, kind: Kind::Text },
];

const HELP: &str = "positional arguments:
  model
  out

options:
  -h, --help            show this help message and exit
  --reference REFERENCE
  --rounds ROUNDS
  --effort EFFORT
  --begin HAND_IN SCORE
                        a first answer of this model and its score, so that
                        round 2 begins from there in a fresh conversation
  --workers WORKERS
  --twin TWIN
  --class CLASS";

fn usage_of(name: &str) -> String {
    usage(
        name,
        &["[-h]", "--reference REFERENCE", "[--rounds ROUNDS]", "[--effort EFFORT]", "[--begin HAND_IN SCORE]", "[--workers WORKERS]", "[--twin TWIN]", "[--class CLASS]"],
        &["model", "out"],
    )
}

fn stop(why: Fault) -> ! {
    eprintln!("ask: {}", why.0);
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

fn is_dir(path: &str) -> bool {
    match std::fs::metadata(path) {
        Ok(status) => status.is_dir(),
        Err(_) => false,
    }
}

fn join(folder: &str, name: &str) -> String {
    if name.starts_with('/') {
        String::from(name)
    } else if folder.ends_with('/') {
        format!("{}{}", folder, name)
    } else {
        format!("{}/{}", folder, name)
    }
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
/// at or above the working folder that holds `ask/BUILD.bazel`.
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
        if exists(&join(&place, "ask/BUILD.bazel")) {
            return Ok(place);
        }
        let up = parent(&place);
        if up == place {
            return Err(Fault(String::from(
                "LookupError: no ask/BUILD.bazel here or above, so this is not in Kirchhoff's repository. Set KIRCHHOFF_ROOT.",
            )));
        }
        place = up;
    }
}

/// `path.read_text()`: UTF-8, with Python's text-mode newlines.
fn read_text(path: &str) -> Result<String, Fault> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(pyjson::text::universal(&text)),
            Err(_) => Err(Fault(format!("UnicodeDecodeError: {} is not UTF-8", path))),
        },
        Err(why) => Err(Fault(format!("FileNotFoundError: {}: {}", path, why))),
    }
}

fn json_of(text: &str) -> Result<Value, Fault> {
    match pyjson::loads(text) {
        Ok(value) => Ok(value),
        Err(why) => Err(Fault(format!("json.decoder.JSONDecodeError: {}", why.text()))),
    }
}

fn write_text(path: &str, text: &str) -> Result<(), Fault> {
    match std::fs::write(path, text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(why) => Err(Fault(format!("OSError: {}: {}", path, why))),
    }
}

/// `path.mkdir(exist_ok=True)`, with its parents if `parents`.
fn make_folder(path: &str, parents: bool) -> Result<(), Fault> {
    let made = if parents { std::fs::create_dir_all(path) } else { std::fs::create_dir(path) };
    if made.is_err() && !is_dir(path) {
        return Err(Fault(format!("FileExistsError: [Errno 17] File exists: '{}'", path)));
    }
    Ok(())
}

/// The twin's program, from the root: engine/engine.json's `adapters.twin.program`, as bench/ask.py reads it through
/// bench/score.py.
fn twin_program(root: &str) -> Result<String, Fault> {
    let engine = json_of(&read_text(&join(root, "engine/engine.json"))?)?;
    match engine.get("adapters").and_then(|a| a.get("twin")).and_then(|t| t.get("program")).and_then(|p| p.as_text()) {
        Some(program) => Ok(String::from(program)),
        None => Err(Fault(String::from("KeyError: 'program' (engine/engine.json's adapters.twin)"))),
    }
}

/// `brief()`: the brief, with the catalogue as the designer sees it.
fn the_brief(root: &str, class: Option<&str>) -> Result<String, Fault> {
    let class = classes::chosen(root, class).map_err(Fault)?;
    let file = |key: &str| -> Result<String, Fault> { Ok(classes::place(root, &class.need(key).map_err(Fault)?)) };
    let family = json_of(&read_text(&file("files.family")?)?)?;
    let mut offered: Vec<String> = Vec::new();
    match family.get("offered") {
        Some(Value::List(items)) => {
            for item in items {
                match item {
                    Value::Text(kind) => offered.push(kind.clone()),
                    _ => return Err(Fault(String::from("TypeError: a kind offered is not a text"))),
                }
            }
        }
        _ => return Err(Fault(String::from("KeyError: 'offered'"))),
    }
    let catalogue = json_of(&read_text(&file("files.catalogue")?)?)?;
    let Some(parts) = catalogue.get("parts") else {
        return Err(Fault(String::from("KeyError: 'parts'")));
    };
    let template = read_text(&file("files.brief")?)?;
    Ok(brief(&template, &table(&offered, parts)?))
}

/// The first `count` characters of a text.
fn first_chars(text: &str, count: usize) -> String {
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if i == count {
            break;
        }
        out.push(c);
    }
    out
}

/// `ask(model, prompt, session, effort)`: one turn with the model's program, at its desk, with the prompt on its
/// standard input. Its answer is what it prints, read as JSON.
fn ask(model: &str, prompt: &str, session: &Option<Value>, effort: Option<&str>, desk: &str) -> Result<Value, Fault> {
    let resume = match session {
        Some(Value::Text(text)) if !text.is_empty() => Some(text.as_str()),
        Some(value) if value.truthy() => {
            return Err(Fault(format!("TypeError: expected str, bytes or os.PathLike object, not {}", value.type_name())));
        }
        _ => None,
    };
    let program = variable("BENCH_CLAUDE").unwrap_or(String::from("claude"));
    let words = command(model, effort, resume);
    let mut arguments: Vec<&str> = Vec::new();
    for word in &words {
        arguments.push(word);
    }
    let done = match run::run(&program, &arguments, Some(desk), Some(prompt.as_bytes())) {
        Ok(done) => done,
        Err(why) => return Err(Fault(format!("FileNotFoundError: {}: {}", program, why))),
    };
    let stdout = pyjson::text::universal(&String::from_utf8_lossy(&done.stdout));
    match pyjson::loads(&stdout) {
        Ok(answer) => Ok(answer),
        Err(_) => {
            let stderr = pyjson::text::universal(&String::from_utf8_lossy(&done.stderr));
            let said = if stderr.is_empty() { stdout } else { stderr };
            eprintln!("{} gave no answer: {}", model, first_chars(&said, 500));
            std::process::exit(1);
        }
    }
}

/// The scorer: it scores the hand-in in `place` and writes `place/score.json`, which is read back. What it prints is
/// printed, as `score.score` printed it in `ask.py`. The engine's scorer (`//engine:score`), built in the repository,
/// unless `BENCH_SCORE` names another.
fn score(root: &str, place: &str, reference: &str, twin: &str, workers: &str) -> Result<Value, Fault> {
    let hand_in = join(place, "hand-in.json");
    let program = match variable("BENCH_SCORE") {
        Some(program) => program,
        None => join(root, "bazel-bin/engine/score"),
    };
    let mut arguments: Vec<&str> = Vec::new();
    for word in [hand_in.as_str(), place, "--reference", reference, "--twin", twin, "--workers", workers] {
        arguments.push(word);
    }
    let done = match run::run(&program, &arguments, None, None) {
        Ok(done) => done,
        Err(why) => return Err(Fault(format!("FileNotFoundError: {}: {}", program, why))),
    };
    let mut out = std::io::stdout();
    let _ = out.write_all(&done.stdout);
    let _ = out.flush();
    let mut err = std::io::stderr();
    let _ = err.write_all(&done.stderr);
    if !done.succeeded() {
        return Err(Fault(format!("RuntimeError: the scorer {} failed", program)));
    }
    json_of(&read_text(&join(place, "score.json"))?)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let name = match arguments.first() {
        Some(first) => prog(first),
        None => String::from("ask"),
    };
    let given = match read(&POSITIONALS, &OPTIONS, &arguments[1..]) {
        Read::Given(given) => given,
        Read::Help => {
            println!("{}", usage_of(&name));
            println!();
            println!("{}", HELP);
            std::process::exit(0);
        }
        Read::Wrong(why) => {
            eprintln!("{}", usage_of(&name));
            eprintln!("{}: error: {}", name, why);
            std::process::exit(2);
        }
    };
    if let Err(why) = rounds(&given) {
        stop(why);
    }
}

fn rounds(given: &pyjson::args::Given) -> Result<(), Fault> {
    let model = given.positional(0).unwrap_or("");
    let out = match given.positional(1) {
        Some("") | None => String::from("."),
        Some(out) => String::from(out),
    };
    let reference = given.word(0).unwrap_or("");
    let rounds: i128 = match given.word(1) {
        Some(text) => python_int(text).unwrap_or(1),
        None => 1,
    };
    let effort = given.word(2);
    let workers: i128 = match given.word(4) {
        Some(text) => python_int(text).unwrap_or(5),
        None => 5,
    };
    let root = root()?;
    let twin = match given.word(5) {
        Some(twin) => String::from(twin),
        None => join(&root, &twin_program(&root)?),
    };
    make_folder(&out, true)?;
    let desk = join(&out, "desk");
    make_folder(&desk, false)?;
    let desk = match std::fs::canonicalize(&desk) {
        Ok(real) => match real.to_str() {
            Some(real) => String::from(real),
            None => return Err(Fault(String::from("OSError: the desk's name is not UTF-8"))),
        },
        Err(why) => return Err(Fault(format!("OSError: {}: {}", desk, why))),
    };
    let mut prompt = the_brief(&root, given.word(6))?;
    write_text(&join(&out, "prompt.md"), &prompt)?;
    let mut first: i128 = 1;
    if let Some(begin) = given.option(3) {
        let hand_in = json_of(&read_text(&begin[0])?)?;
        let result = json_of(&read_text(&begin[1])?)?;
        prompt = begun(&prompt, &hand_in, &result)?;
        first = 2;
    }
    let mut session: Option<Value> = None;
    let mut kept: Vec<Value> = Vec::new();
    let mut k = first;
    while k <= rounds {
        let place = join(&out, &format!("round-{}", k));
        make_folder(&place, false)?;
        let answer = ask(model, &prompt, &session, effort, &desk)?;
        write_text(&join(&place, "answer.json"), &pyjson::dumps_indent(&answer, 1))?;
        session = session_of(&answer)?;
        let hand_in = hand_in_of(&answer)?;
        write_text(&join(&place, "hand-in.json"), &pyjson::dumps_indent(&hand_in, 1))?;
        println!("{}", printed(model, k as usize, &hand_in, &answer)?);
        let _ = std::io::stdout().flush();
        let result = score(&root, &place, reference, &twin, &format!("{}", workers))?;
        kept.push(round_row(k as usize, model, &answer, &prompt, &hand_in, &result)?);
        write_text(&join(&out, "rounds.json"), &format!("{}\n", pyjson::dumps_indent(&Value::List(kept.clone()), 1)))?;
        prompt = again(&result)?;
        k += 1;
    }
    Ok(())
}
