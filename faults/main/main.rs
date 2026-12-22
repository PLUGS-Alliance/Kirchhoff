//! The command line of the planted faults, which took the place of `bench/faults/faults.py` on 21 December 2026, for
//! the steps that need no station:
//!
//!     faults plant MODEL [--faults 30] [--sound 15] [--set N] [--beside 1,2]
//!     faults review MODEL [--set N]
//!     faults tell OUT [--set N]
//!
//! Each takes `--class CLASS`, the pinned class if it is not set: the class's file names its faults file, and the sets
//! are kept beside that. It reads and writes the files that faults.py read and wrote, in bench/faults/, and prints what it printed. `run` is
//! not ported yet: it put each change through `score.judge`, the twin and ngspice. faults.py's `run` had not worked
//! since bench/stations.py lost `SHARES` (29273fd), so nothing that worked went with it.
//!
//! Two settings name places, as in //ask:
//!
//! - `BENCH_CLAUDE`: the model's program, `claude` if it is not set. A stand-in that prints a kept answer tests this
//!   without a model.
//! - `BENCH_DESK`: the folder the model's program runs in; a fresh empty one if it is not set.
//!
//! This is the adapter: files, the model's program (through //run), and printing. Everything else is the core's.

use faults::{plant, review, tell, texts, Facts, Refused};
use pyjson::Value;
use std::io::Write;

struct Fault(String);

impl From<Refused> for Fault {
    fn from(fault: Refused) -> Fault {
        Fault(format!("{}: {}", fault.name(), fault.text()))
    }
}

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

fn join(folder: &str, name: &str) -> String {
    if folder.ends_with('/') {
        format!("{}{}", folder, name)
    } else {
        format!("{}/{}", folder, name)
    }
}

fn parent(path: &str) -> String {
    match path.rfind('/') {
        Some(0) => String::from("/"),
        Some(at) => String::from(&path[..at]),
        None => String::from(path),
    }
}

fn exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok()
}

fn read_text(path: &str) -> Result<String, Fault> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(pyjson::text::universal(&text)),
            Err(_) => Err(Fault(format!("UnicodeDecodeError: {} is not UTF-8", path))),
        },
        Err(why) => Err(Fault(format!("FileNotFoundError: {}: {}", path, why))),
    }
}

fn write_text(path: &str, text: &str) -> Result<(), Fault> {
    match std::fs::write(path, text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(why) => Err(Fault(format!("OSError: {}: {}", path, why))),
    }
}

fn json_of(text: &str) -> Result<Value, Fault> {
    match pyjson::loads(text) {
        Ok(value) => Ok(value),
        Err(fault) => Err(Fault(format!("json.decoder.JSONDecodeError: {}", fault.text()))),
    }
}

/// The root of Kirchhoff's repository: `$KIRCHHOFF_ROOT`; or, under `bazel run`, the workspace; or the nearest folder
/// at or above the working folder that holds the specification's pin.
fn root() -> Result<String, Fault> {
    if let Some(named) = variable("KIRCHHOFF_ROOT") {
        return Ok(named);
    }
    if let Some(workspace) = variable("BUILD_WORKSPACE_DIRECTORY") {
        return Ok(workspace);
    }
    let here = match std::env::current_dir() {
        Ok(here) => here,
        Err(_) => return Err(Fault(String::from("OSError: the working folder can't be read"))),
    };
    let mut place = match here.to_str() {
        Some(here) => String::from(here),
        None => return Err(Fault(String::from("OSError: the working folder's name is not UTF-8"))),
    };
    loop {
        if exists(&join(&place, classes::PIN)) {
            return Ok(place);
        }
        let up = parent(&place);
        if up == place {
            return Err(Fault(format!("LookupError: no {} here or above. Set KIRCHHOFF_ROOT.", classes::PIN)));
        }
        place = up;
    }
}

/// One turn with the model's program, at its desk, with the prompt on its standard input; its answer is what it
/// prints, read as JSON.
fn ask(model: &str, prompt: &str) -> Result<Value, Fault> {
    let program = variable("BENCH_CLAUDE").unwrap_or(String::from("claude"));
    let words = ask_core::command(model, None, None);
    let arguments: Vec<&str> = words.iter().map(|word| word.as_str()).collect();
    let (desk, fresh) = match variable("BENCH_DESK") {
        Some(desk) => (desk, false),
        None => {
            let mut stamp = std::env::temp_dir();
            stamp.push(format!("faults-desk-{}", std::process::id()));
            match stamp.to_str() {
                Some(path) => (String::from(path), true),
                None => return Err(Fault(String::from("OSError: the temporary folder's name is not UTF-8"))),
            }
        }
    };
    if fresh {
        if let Err(why) = std::fs::create_dir_all(&desk) {
            return Err(Fault(format!("OSError: {}: {}", desk, why)));
        }
    }
    let done = run::run(&program, &arguments, Some(&desk), Some(prompt.as_bytes()));
    if fresh {
        let _ = std::fs::remove_dir_all(&desk);
    }
    let done = match done {
        Ok(done) => done,
        Err(why) => return Err(Fault(format!("FileNotFoundError: {}: {}", program, why))),
    };
    let stdout = pyjson::text::universal(&String::from_utf8_lossy(&done.stdout));
    match pyjson::loads(&stdout) {
        Ok(answer) => Ok(answer),
        Err(_) => {
            let stderr = pyjson::text::universal(&String::from_utf8_lossy(&done.stderr));
            let said = if stderr.is_empty() { stdout } else { stderr };
            Err(Fault(format!("{} gave no answer: {}", model, pyjson::text::first_chars(&said, 500))))
        }
    }
}

/// What was asked on the command line.
struct Said {
    what: String,
    who: String,
    faults: Option<i64>,
    sound: Option<i64>,
    set: String,
    beside: String,
    class: Option<String>,
}

fn whole(name: &str, word: &str) -> Result<i64, Fault> {
    match pyjson::args::python_int(word) {
        Some(n) => Ok(n as i64),
        None => Err(Fault(format!("argument {}: invalid int value: '{}'", name, word))),
    }
}

fn said(words: &[String]) -> Result<Said, Fault> {
    let mut plain: Vec<String> = Vec::new();
    let mut out = Said { what: String::new(), who: String::new(), faults: None, sound: None, set: String::new(), beside: String::new(), class: None };
    let mut i = 0;
    while i < words.len() {
        let word = words[i].as_str();
        let (name, value) = match word.find('=') {
            Some(at) if word.starts_with("--") => (String::from(&word[..at]), Some(String::from(&word[at + 1..]))),
            _ => (String::from(word), None),
        };
        if name.starts_with("--") {
            let value = match value {
                Some(value) => value,
                None => {
                    i += 1;
                    match words.get(i) {
                        Some(next) => next.clone(),
                        None => return Err(Fault(format!("argument {}: expected one argument", name))),
                    }
                }
            };
            match name.as_str() {
                "--faults" => out.faults = Some(whole("--faults", &value)?),
                "--sound" => out.sound = Some(whole("--sound", &value)?),
                "--set" => out.set = value,
                "--beside" => out.beside = value,
                "--class" => out.class = Some(value),
                _ => return Err(Fault(format!("unrecognized arguments: {}", name))),
            }
        } else {
            plain.push(String::from(word));
        }
        i += 1;
    }
    if plain.len() != 2 {
        return Err(Fault(String::from("usage: faults {plant,review,tell} WHO [--faults N] [--sound N] [--set N] [--beside 1,2] [--class CLASS]")));
    }
    out.what = plain[0].clone();
    out.who = plain[1].clone();
    Ok(out)
}

/// The suffix of a set's files: '' for the first set, '-2' for the second.
fn suffix(set: &str) -> String {
    if set.is_empty() {
        String::new()
    } else {
        format!("-{}", set)
    }
}

/// The set's name in shown.json.
fn shown_name(set: &str) -> String {
    if set.is_empty() {
        String::from("1")
    } else {
        String::from(set)
    }
}

/// The place, facts, device, requirements and design that plant and review share. The device is the design file
/// that faults.json names: what a model is shown of it and how an edit is made are the same on it as on the file
/// composed with the specification, which only `run` needs (tested on the 156 cases of the golden tests).
struct Ground {
    here: String,
    facts: Facts,
    device: Value,
    requirements: String,
    design: String,
}

/// The folder of the class's fault sets and the facts in it: the class file's `files.faults`.
fn faults_of(root: &str, class: Option<&str>) -> Result<(String, Facts), Fault> {
    let class = classes::chosen(root, class).map_err(Fault)?;
    let path = classes::place(root, &class.need("files.faults").map_err(Fault)?);
    match Facts::read(&json_of(&read_text(&path)?)?) {
        Ok(facts) => Ok((parent(&path), facts)),
        Err(why) => Err(Fault(format!("ValueError: faults.json: {}", why))),
    }
}

fn ground(class: Option<&str>) -> Result<Ground, Fault> {
    let root = root()?;
    let (here, facts) = faults_of(&root, class)?;
    let device = json_of(&read_text(&join(&root, &facts.device))?)?;
    let requirements = texts::requirements(&read_text(&join(&root, &facts.brief))?, &facts)?;
    let design = texts::design(&device, &facts)?;
    Ok(Ground { here, facts, device, requirements, design })
}

fn print(line: &str) {
    let mut out = std::io::stdout();
    let _ = out.write_all(line.as_bytes());
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

fn plant_step(said: &Said) -> Result<(), Fault> {
    let at = ground(said.class.as_deref())?;
    let faults = said.faults.unwrap_or(at.facts.plant_faults);
    let sound = said.sound.unwrap_or(at.facts.plant_sound);
    let template = read_text(&join(&at.here, &at.facts.plant_prompt))?;
    let mut others: Vec<Value> = Vec::new();
    if !said.beside.is_empty() {
        for name in said.beside.split(',') {
            let file = if name == "1" { String::from("planted.json") } else { format!("planted-{}.json", name) };
            others.push(json_of(&read_text(&join(&at.here, &file))?)?);
        }
    }
    let made = plant::made(&others);
    let beside = if said.beside.is_empty() { None } else { Some((at.facts.plant_beside.as_str(), made.as_slice())) };
    let prompt = plant::prompt(&template, faults, sound, &at.requirements, &at.design, beside);
    let answer = ask(&said.who, &prompt)?;
    let set = suffix(&said.set);
    write_text(&join(&at.here, &format!("planted-answer{}.json", set)), &pyjson::dumps_indent(&answer, 1))?;
    let (file, lines) = plant::planted(&answer, &at.device, faults, sound, &at.facts)?;
    // faults.py prints each change that can't be made as it goes, then writes the file, then prints the count.
    let mut k = 0;
    while k + 1 < lines.len() {
        print(&lines[k]);
        k += 1;
    }
    write_text(&join(&at.here, &format!("planted{}.json", set)), &file)?;
    if let Some(last) = lines.last() {
        print(last);
    }
    Ok(())
}

fn review_step(said: &Said) -> Result<(), Fault> {
    let at = ground(said.class.as_deref())?;
    let set = suffix(&said.set);
    let planted = json_of(&read_text(&join(&at.here, &format!("planted{}.json", set)))?)?;
    let changes = match planted.get("changes") {
        Some(Value::List(changes)) => changes.clone(),
        _ => return Err(Fault(String::from("KeyError: 'changes'"))),
    };
    let shown = review::shown(&changes, &at.facts);
    let listed = review::listed(&shown, &at.facts.review_label);
    let shown_path = join(&at.here, &at.facts.review_shown);
    let kept = json_of(&read_text(&shown_path)?)?;
    let name = shown_name(&said.set);
    write_text(&shown_path, &review::keep_shown(&kept, &name, &shown))?;
    let template = read_text(&join(&at.here, &at.facts.review_prompt))?;
    let answer = ask(&said.who, &review::prompt(&template, &at.requirements, &at.design, &listed))?;
    write_text(&join(&at.here, &format!("review-answer{}.json", set)), &pyjson::dumps_indent(&answer, 1))?;
    let ids = review::ids_shown(&json_of(&read_text(&shown_path)?)?, &name)?;
    let (file, line) = review::reviewed(&answer, &planted, &ids, &at.facts)?;
    write_text(&join(&at.here, &format!("review{}.json", set)), &file)?;
    print(&line);
    Ok(())
}

fn tell_step(said: &Said) -> Result<(), Fault> {
    let (here, facts) = faults_of(&root()?, said.class.as_deref())?;
    let set = suffix(&said.set);
    let planted = json_of(&read_text(&join(&here, &format!("planted{}.json", set)))?)?;
    let review = json_of(&read_text(&join(&here, &format!("review{}.json", set)))?)?;
    let mut verdicts: Vec<(String, Value)> = Vec::new();
    if let Some(Value::List(changes)) = planted.get("changes") {
        for change in changes {
            if let Some(Value::Text(id)) = change.get("id") {
                let path = join(&join(&said.who, id), "verdict.json");
                if exists(&path) {
                    verdicts.push((id.clone(), json_of(&read_text(&path)?)?));
                }
            }
        }
    }
    let (file, lines) = tell::tell(&planted, &review, &verdicts, &facts)?;
    write_text(&join(&said.who, "result.json"), &file)?;
    for line in &lines {
        print(line);
    }
    Ok(())
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = match said(&words) {
        Ok(said) => match said.what.as_str() {
            "plant" => plant_step(&said),
            "review" => review_step(&said),
            "tell" => tell_step(&said),
            "run" => Err(Fault(String::from(
                "run is not ported yet: it puts each change through the stations, the twin and ngspice (faults/README.md)",
            ))),
            other => Err(Fault(format!("argument what: invalid choice: '{}' (choose from 'plant', 'review', 'run', 'tell')", other))),
        },
        Err(fault) => Err(fault),
    };
    if let Err(fault) = done {
        eprintln!("faults: {}", fault.0);
        std::process::exit(1);
    }
}
