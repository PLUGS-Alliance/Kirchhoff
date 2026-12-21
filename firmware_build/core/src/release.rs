//! What firmware/release.py decided, without a file or a program: two builds of the firmware, each with its own Rust
//! library, held against each other and against a kept record (release.json). The adapter, `//firmware_build:release`,
//! makes the two builds and reads the record.

use pyjson::Value;

/// `record[key]`, or Python's `KeyError` where the record lacks it.
fn field<'a>(record: &'a Value, key: &str) -> Result<&'a Value, String> {
    match record.get(key) {
        Some(found) => Ok(found),
        None => Err(format!("KeyError: '{}'", key)),
    }
}

/// Python's `!=` on two values of a record. A record holds texts here (hashes, the compiler), where equal JSON is
/// equal values.
fn differ(a: &Value, b: &Value) -> bool {
    pyjson::dumps(a) != pyjson::dumps(b)
}

/// A record's `sources`: each file's name and its hash.
fn sources(record: &Value) -> Result<&Vec<(String, Value)>, String> {
    let found = field(record, "sources")?;
    match found.fields() {
        Some(fields) => Ok(fields),
        None => Err(format!("AttributeError: '{}' object has no attribute 'get'", found.type_name())),
    }
}

/// `dict.get(name)`, with `None` for a name that is not there.
fn hash_of<'a>(fields: &'a Vec<(String, Value)>, name: &str) -> Option<&'a Value> {
    for (one, value) in fields {
        if one.as_str() == name {
            return Some(value);
        }
    }
    None
}

/// The names of the sources whose hash differs between the record and a build, or that only one of them has, sorted.
pub fn sources_that_differ(kept: &Value, made: &Value) -> Result<Vec<String>, String> {
    let had = sources(kept)?;
    let have = sources(made)?;
    let mut names: Vec<String> = Vec::new();
    for (name, _) in had.iter().chain(have.iter()) {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    let mut out = Vec::new();
    for name in names {
        let differs = match (hash_of(had, &name), hash_of(have, &name)) {
            (Some(a), Some(b)) => differ(a, b),
            (None, None) => false,
            _ => true,
        };
        if differs {
            out.push(name);
        }
    }
    out.sort();
    Ok(out)
}

/// release.py's verdict on the record `kept` and the two builds' release.json, `one` and `two`. `Ok` is the line it
/// prints; `Err` the message it stops with (exit code 1).
pub fn verdict(kept: &Value, one: &Value, two: &Value) -> Result<String, String> {
    if differ(field(one, "sha256")?, field(two, "sha256")?) {
        return Err(String::from("FAIL: two builds on this computer differ"));
    }
    if differ(field(one, "compiler")?, field(kept, "compiler")?) {
        return Err(format!(
            "not compared: the record is by {}, and here is {}",
            pyjson::str_of(field(kept, "compiler")?),
            pyjson::str_of(field(one, "compiler")?)
        ));
    }
    let other = sources_that_differ(kept, one)?;
    if differ(field(one, "sha256")?, field(kept, "sha256")?) {
        let named = if other.is_empty() { String::from("none") } else { other.join(", ") };
        return Err(format!(
            "FAIL: {} is not the record's {}. Sources that differ: {}",
            pyjson::str_of(field(one, "sha256")?),
            pyjson::str_of(field(kept, "sha256")?),
            named
        ));
    }
    Ok(format!("PASS: two builds, each with its own library, and the record agree: {}", pyjson::str_of(field(kept, "sha256")?)))
}
