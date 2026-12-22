//! The stamp: what a grade rests on, each by its hash, as `stages/common.py`'s `stamp()` and `bench/grade.py`'s
//! `stamped()` make it, with three fields more: `version`, the Bench's (engine/engine.json's `version.bench`), `inputs`,
//! every file that the engine read, by path and sha256, and `proved`, which graders of this run are proved and which
//! are not.
//!
//! The stamp is sealed (`seal.rt`) before any result is written: a stamp that lacks a key, or leaves out an input that
//! was read, is refused, and with it the result.

use crate::config::{Config, Grader};
use crate::ports::{refused, Refused, Specification, Store};
use crate::pyjson;
use crate::seal::{Sealed, Unsealed};
use json::Json;

/// The keys that every stamp names, with a value that is not empty: `stages/common.py`'s `STAMP_KEYS` and the other
/// fields of its stamp, the profile that `bench/grade.py` adds, and this engine's three.
pub const REQUIRED: [&str; 12] =
    ["specification", "specification_files", "limits", "tests", "bench", "pool", "weights", "version", "id", "profile", "inputs", "proved"];

/// The first `digits` hexadecimal digits of a sha256.
pub fn sha(bytes: &[u8], digits: usize) -> String {
    let whole = sha256::hex(bytes);
    pyjson::first_chars(&whole, digits)
}

/// A path's parts, for sorting as Python's `pathlib` sorts paths.
fn parts(path: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for part in path.split('/') {
        if !part.is_empty() && part != "." {
            out.push(part);
        }
    }
    out
}

fn before(a: &str, b: &str) -> bool {
    let (x, y) = (parts(a), parts(b));
    let mut i = 0;
    while i < x.len() && i < y.len() {
        if x[i].as_bytes() != y[i].as_bytes() {
            return x[i].as_bytes() < y[i].as_bytes();
        }
        i += 1;
    }
    x.len() < y.len()
}

/// Sorts paths as `sorted()` sorts `pathlib` paths: part by part.
pub fn sort_paths(paths: &mut Vec<String>) {
    let mut i = 1;
    while i < paths.len() {
        let mut j = i;
        while j > 0 && before(&paths[j], &paths[j - 1]) {
            paths.swap(j - 1, j);
            j -= 1;
        }
        i += 1;
    }
}

/// `N files ...@HASH` of a set of files: their bytes joined in sorted order, hashed.
fn set_hash<S: Store>(store: &mut S, mut paths: Vec<String>, digits: usize) -> Result<(usize, String), Refused> {
    sort_paths(&mut paths);
    let mut all = Vec::new();
    for path in &paths {
        all.extend_from_slice(&store.hashed(path)?);
    }
    Ok((paths.len(), sha(&all, digits)))
}

/// Refuses a specification of one class beside the stations and facts of another.
pub fn one_class<P: Specification>(spec: &P, config: &Config) -> Result<(), Refused> {
    if spec.class() != config.class.name {
        return refused(format!("the specification is of the {} class and the stations and facts are of the {} class", spec.class(), config.class.name));
    }
    Ok(())
}

/// One Bazel rule's text, by its name, from a BUILD file: from the rule's first line to its closing parenthesis.
fn rule<'a>(build: &'a str, name: &str) -> Option<String> {
    let wanted = format!("name = \"{}\"", name);
    let mut block = String::new();
    let mut found = false;
    for line in build.lines() {
        let opens = line.len() > 0 && !line.starts_with(' ') && !line.starts_with('#') && line.ends_with('(');
        if opens {
            block.clear();
        }
        block.push_str(line);
        block.push('\n');
        if line.contains(wanted.as_str()) {
            found = true;
        }
        if line == ")" {
            if found {
                return Some(block);
            }
            block.clear();
        }
    }
    None
}

/// Checks a grader's claim against its Bazel rule: a crate said to be proved or checked must not be built with
/// `proved = False`. The rule's file is an input, so the stamp names it.
fn check_claim<S: Store>(store: &mut S, grader: &Grader) -> Result<(), Refused> {
    if grader.state.as_str() != "proved" && grader.state.as_str() != "checked" {
        return Ok(());
    }
    let label = grader.crate_name.as_str();
    let Some(rest) = label.strip_prefix("//") else {
        return refused(format!("{} is said to be {}, but it is no Bazel crate", label, grader.state));
    };
    let (package, name) = match rest.find(':') {
        Some(at) => (&rest[..at], &rest[at + 1..]),
        None => (rest, rest.rsplit('/').next().unwrap_or(rest)),
    };
    let path = format!("{}/BUILD.bazel", package);
    let bytes = store.input(&path)?;
    let text = String::from_utf8(bytes).unwrap_or_default();
    match rule(&text, name) {
        None => refused(format!("{} is said to be {}, but {} has no rule named {}", label, grader.state, path, name)),
        Some(block) => {
            let squeezed: String = block.chars().filter(|c| *c != ' ').collect();
            if squeezed.contains("proved=False") {
                refused(format!("{} is said to be {}, but its rule in {} has proved = False", label, grader.state, path))
            } else {
                Ok(())
            }
        }
    }
}

/// The graders of one kind of run, and how far each is proved, after checking each claim.
pub fn proved<S: Store>(store: &mut S, config: &Config, kind: &str) -> Result<Json, Refused> {
    let mut out = Vec::new();
    for grader in &config.proved {
        let mut used = false;
        for one in &grader.kinds {
            if one.as_str() == kind {
                used = true;
            }
        }
        if !used {
            continue;
        }
        check_claim(store, grader)?;
        let mut said = grader.state.clone();
        if !grader.proved.is_empty() {
            said.push_str("; proved: ");
            said.push_str(&grader.proved);
        }
        if !grader.why.is_empty() {
            said.push_str(": ");
            said.push_str(&grader.why);
        }
        out.push((grader.crate_name.clone(), Json::Text(said)));
    }
    Ok(Json::Object(out))
}

/// The stamp of one grade, sealed. It reads the weights, the requirement rows and the proof claims' rules as inputs,
/// and the graders and the pool as sets; then it names every input read so far.
pub fn make<S: Store, P: Specification>(
    store: &mut S,
    spec: &P,
    config: &Config,
    profile: &str,
    kind: &str,
) -> Result<Sealed, Refused> {
    one_class(spec, config)?;
    let digits = config.digits;
    let mut files = Vec::new();
    for (path, hash) in spec.pinned_files() {
        files.push((path, Json::Text(hash)));
    }
    let tests_path = config.tests.replace("{class}", &spec.class());
    let tests = format!("{}@{}", tests_path, sha(&store.input(&tests_path)?, digits));
    let mut graders = Vec::new();
    for pattern in &config.graders {
        graders.extend(store.matching(pattern)?);
    }
    let (count, hash) = set_hash(store, graders, digits)?;
    let bench = format!("{} files of graders@{}", count, hash);
    let mut pool = Vec::new();
    for folder in &config.pool {
        pool.extend(store.under(folder, &config.pool_files)?);
    }
    let (count, hash) = set_hash(store, pool, digits)?;
    let pool = format!("{} files@{}", count, hash);
    if !store.exists(&config.weights) {
        return refused(format!("there are no weights at {}, so nothing can be scored", config.weights));
    }
    let weights = format!("{}@{}", config.weights, sha(&store.input(&config.weights)?, digits));
    let proved = proved(store, config, kind)?;

    let ledger = store.ledger();
    let mut inputs = Vec::new();
    for (path, hash) in &ledger {
        inputs.push((path.clone(), Json::Text(hash.clone())));
    }
    let mut whole: Vec<(String, Json)> = vec![
        (String::from("specification"), Json::Text(spec.line())),
        (String::from("specification_files"), Json::Object(files)),
        (String::from("limits"), Json::Text(spec.limits_name())),
        (String::from("tests"), Json::Text(tests)),
        (String::from("bench"), Json::Text(bench)),
        (String::from("pool"), Json::Text(pool)),
        (String::from("weights"), Json::Text(weights)),
        (String::from("version"), Json::Text(format!("{}", config.version))),
        (String::from("profile"), Json::Text(String::from(profile))),
        (String::from("inputs"), Json::Object(inputs)),
        (String::from("proved"), proved),
    ];
    // The id is of everything else, written as Python's json.dumps(sort_keys=True) writes it, and stands before the
    // profile as in bench/grade.py.
    let id = sha(pyjson::dumps(&Json::Object(whole.clone()), None, true, true).as_bytes(), digits);
    whole.insert(8, (String::from("id"), Json::Text(id)));
    seal(Json::Object(whole), &ledger)
}

/// A field's value as the stamp's check reads it: a text as itself, anything else as its JSON, and an empty object or
/// list as empty.
fn written(value: &Json) -> String {
    match value {
        Json::Text(text) => text.clone(),
        Json::Object(fields) if fields.is_empty() => String::new(),
        Json::List(items) if items.is_empty() => String::new(),
        Json::Null => String::new(),
        _ => {
            let mut out = String::new();
            value.write(&mut out);
            out
        }
    }
}

/// Seals a stamp against the inputs that were read: each required key with a value, each input named with its hash.
pub fn seal(stamp: Json, ledger: &[(String, String)]) -> Result<Sealed, Refused> {
    let mut keys = Vec::new();
    let mut values = Vec::new();
    let mut paths = Vec::new();
    let mut hashes = Vec::new();
    if let Json::Object(fields) = &stamp {
        for (key, value) in fields {
            keys.push(key.clone());
            values.push(written(value));
            if key.as_str() == "inputs" {
                if let Json::Object(named) = value {
                    for (path, hash) in named {
                        paths.push(path.clone());
                        hashes.push(written(hash));
                    }
                }
            }
        }
    }
    let mut required = Vec::new();
    for key in REQUIRED {
        required.push(String::from(key));
    }
    let mut read = Vec::new();
    let mut read_hashes = Vec::new();
    for (path, hash) in ledger {
        read.push(path.clone());
        read_hashes.push(hash.clone());
    }
    match Sealed::seal(stamp, keys, values, required, paths, hashes, read, read_hashes) {
        Ok(sealed) => Ok(sealed),
        Err(Unsealed::Incomplete) => refused(String::from("the stamp lacks a field that every stamp names, so nothing is written")),
        Err(Unsealed::Unnamed) => refused(String::from("the stamp leaves out a file that the engine read, so nothing is written")),
    }
}

/// `bench/grade.py`'s `stamped`: the specification, the profile, how the pin was checked and the stamp, on the result.
pub fn stamped<P: Specification>(result: &mut Vec<(String, Json)>, spec: &P, profile: &str, sealed: &Sealed) {
    pyjson::set(result, "specification", Json::Text(spec.line()));
    pyjson::set(result, "profile", Json::Text(String::from(profile)));
    pyjson::set(result, "checked", Json::Text(spec.checked()));
    pyjson::set(result, "stamp", sealed.stamp().clone());
}
