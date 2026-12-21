//! What the two command lines share: where the repository is, and reading and writing files.

use pyjson::Value;

pub fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

pub fn join(folder: &str, name: &str) -> String {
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

/// A path as given: under `bazel run`, from the folder it was run in.
pub fn given(path: &str) -> String {
    if path.starts_with('/') {
        return String::from(path);
    }
    match variable("BUILD_WORKING_DIRECTORY") {
        Some(folder) => join(&folder, path),
        None => String::from(path),
    }
}

/// The root of Kirchhoff's repository: `$KIRCHHOFF_ROOT`; or, under `bazel run`, the workspace; or the nearest folder
/// at or above the working folder that holds `materials/check.json`.
pub fn root() -> Result<String, String> {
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
        if std::fs::metadata(join(&place, "materials/check.json")).is_ok() {
            return Ok(place);
        }
        let up = parent(&place);
        if up == place {
            return Err(String::from("LookupError: no materials/check.json here or above. Set KIRCHHOFF_ROOT."));
        }
        place = up;
    }
}

/// A file's text, named as given and read from where `given` puts it; a fault as Python words it.
pub fn read_text(path: &str) -> Result<String, String> {
    match std::fs::read(given(path)) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(pyjson::text::universal(&text)),
            Err(_) => Err(format!("UnicodeDecodeError: 'utf-8' codec can't decode {}", pyjson::repr_text(path))),
        },
        Err(why) => Err(match why.kind() {
            std::io::ErrorKind::NotFound => format!("FileNotFoundError: [Errno 2] No such file or directory: {}", pyjson::repr_text(path)),
            std::io::ErrorKind::PermissionDenied => format!("PermissionError: [Errno 13] Permission denied: {}", pyjson::repr_text(path)),
            _ => format!("OSError: {}: {}", pyjson::repr_text(path), why),
        }),
    }
}

pub fn json_of(path: &str) -> Result<Value, String> {
    match pyjson::loads(&read_text(path)?) {
        Ok(value) => Ok(value),
        Err(fault) => Err(format!("json.decoder.JSONDecodeError: {}", fault.text())),
    }
}

pub fn write_text(path: &str, text: &str) -> Result<(), String> {
    match std::fs::write(given(path), text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(why) => Err(match why.kind() {
            std::io::ErrorKind::NotFound => format!("FileNotFoundError: [Errno 2] No such file or directory: {}", pyjson::repr_text(path)),
            std::io::ErrorKind::PermissionDenied => format!("PermissionError: [Errno 13] Permission denied: {}", pyjson::repr_text(path)),
            _ => format!("OSError: {}: {}", pyjson::repr_text(path), why),
        }),
    }
}

/// A fault that ends the program: the exit status and the last line printed to stderr.
pub struct Stop {
    pub code: i32,
    pub line: String,
}

/// A fault while running, as Python prints an exception it doesn't catch: exit 1.
pub fn stop(line: String) -> Stop {
    Stop { code: 1, line }
}

/// What `argparse` makes of the arguments, for programs whose options each take one value.
pub struct Said {
    /// Each positional's words, in the order the program names them.
    pub plain: Vec<Vec<String>>,
    /// Each option given, with its value, in the order given.
    pub named: Vec<(String, String)>,
}

fn negative_number(word: &str) -> bool {
    let rest = &word[1..];
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    match rest.find('.') {
        None => digits(rest),
        Some(at) => (at == 0 || digits(&rest[..at])) && digits(&rest[at + 1..]),
    }
}

/// Whether argparse would read a word as an option, known or not.
fn looks_like_option(word: &str) -> bool {
    word.starts_with('-') && word != "-" && !negative_number(word) && !word.contains(' ')
}

/// The arguments as Python's `argparse` reads them (3.13, `parse_args`): `--name value`, `--name=value` and a unique
/// prefix of a name; `--` before positional words; positionals filled left to right from each run of plain words,
/// `many` taking a whole run; and the faults in its order and words, as `PROGRAM: error: ...` with exit 2. `-h` is not
/// served.
pub fn said(program: &str, arguments: &[String], positionals: &[(&str, bool)], options: &[&str]) -> Result<Said, Stop> {
    let usage = |text: String| Stop { code: 2, line: format!("{}: error: {}", program, text) };
    let mut chunks: Vec<Vec<String>> = vec![Vec::new()];
    let mut named = Vec::new();
    let mut extras: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    let mut only_plain = false;
    while i < arguments.len() {
        let word = arguments[i].as_str();
        if only_plain || !looks_like_option(word) {
            if let Some(last) = chunks.last_mut() {
                last.push(String::from(word));
            }
            i += 1;
            continue;
        }
        if word == "--" {
            only_plain = true;
            i += 1;
            continue;
        }
        let (head, value) = match word.find('=') {
            Some(at) => (&word[..at], Some(String::from(&word[at + 1..]))),
            None => (word, None),
        };
        let found: Vec<&str> = if options.iter().any(|o| *o == head) {
            vec![head]
        } else if head.starts_with("--") {
            options.iter().copied().filter(|o| o.starts_with(head)).collect()
        } else {
            Vec::new()
        };
        if found.len() > 1 {
            return Err(usage(format!("ambiguous option: {} could match {}", head, found.join(", "))));
        }
        if found.is_empty() {
            extras.push((i, String::from(word)));
            chunks.push(Vec::new());
            i += 1;
            continue;
        }
        let name = String::from(found[0]);
        match value {
            Some(value) => {
                named.push((name, value));
                i += 1;
            }
            None => match arguments.get(i + 1) {
                Some(next) if !looks_like_option(next) => {
                    named.push((name, next.clone()));
                    i += 2;
                }
                _ => return Err(usage(format!("argument {}: expected one argument", name))),
            },
        }
        chunks.push(Vec::new());
    }
    let mut plain: Vec<Vec<String>> = Vec::new();
    let mut leftover: Vec<String> = Vec::new();
    for chunk in chunks {
        let mut at = 0;
        while at < chunk.len() && plain.len() < positionals.len() {
            if positionals[plain.len()].1 {
                plain.push(chunk[at..].to_vec());
                at = chunk.len();
            } else {
                plain.push(vec![chunk[at].clone()]);
                at += 1;
            }
        }
        leftover.extend(chunk[at..].iter().cloned());
    }
    if plain.len() < positionals.len() {
        let missing: Vec<&str> = positionals[plain.len()..].iter().map(|(name, _)| *name).collect();
        return Err(usage(format!("the following arguments are required: {}", missing.join(", "))));
    }
    // The unknown options and the plain words left over, in the order argparse lists them.
    let mut unknown: Vec<String> = extras.into_iter().map(|(_, word)| word).collect();
    unknown.extend(leftover);
    if !unknown.is_empty() {
        return Err(usage(format!("unrecognized arguments: {}", unknown.join(" "))));
    }
    Ok(Said { plain, named })
}

/// The last value given for an option.
pub fn option(named: &[(String, String)], name: &str) -> Option<String> {
    named.iter().rev().find(|(have, _)| have.as_str() == name).map(|(_, value)| value.clone())
}

/// A float option, or argparse's fault.
pub fn float_option(program: &str, named: &[(String, String)], name: &str) -> Result<Option<f64>, Stop> {
    match option(named, name) {
        Some(word) => match pyjson::args::python_float(&word) {
            Some(value) => Ok(Some(value)),
            None => Err(Stop { code: 2, line: format!("{}: error: argument {}: invalid float value: {}", program, name, pyjson::repr_text(&word)) }),
        },
        None => Ok(None),
    }
}
