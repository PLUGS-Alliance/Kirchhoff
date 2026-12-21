//! The viewer's and the papers' adapter to the world: files through the standard library, the specification through
//! //spec/pinned, git through //run. It calls the C library, so no proof covers it; the decisions are the cores'.

use pyjson::Value;
use viewer_build::{Fault, World};

pub struct Disk {
    spec: Option<spec_core::Spec>,
    root: String,
}

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(v) if !v.is_empty() => Some(v),
        _ => None,
    }
}

/// A path as `Path(path).resolve()` gives it, without following links: absolute, with `.` and `..` worked out.
/// Under `bazel run` a relative path is read from the folder where the command was typed.
pub fn absolute(path: &str) -> String {
    let base = match variable("BUILD_WORKING_DIRECTORY") {
        Some(b) => b,
        None => match std::env::current_dir() {
            Ok(d) => match d.to_str() {
                Some(s) => String::from(s),
                None => String::from("/"),
            },
            Err(_) => String::from("/"),
        },
    };
    let joined = if path.starts_with('/') { String::from(path) } else { format!("{}/{}", base, path) };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            parts.pop();
            continue;
        }
        parts.push(part);
    }
    let mut out = String::new();
    for part in parts {
        out.push('/');
        out.push_str(part);
    }
    if out.is_empty() {
        out.push('/');
    }
    out
}

fn to_json(value: &Value) -> Result<json::Json, Fault> {
    // pyjson writes ints and floats as Python does, and json keeps a number's text, so the text carries them over.
    match json::parse(&pyjson::dumps(value)) {
        Ok(j) => Ok(j),
        Err(why) => Err(format!("the design can't be handed to the specification: {}", why)),
    }
}

fn from_json(value: &json::Json) -> Result<Value, Fault> {
    let mut text = String::new();
    value.write(&mut text);
    match pyjson::loads(&text) {
        Ok(v) => Ok(v),
        Err(fault) => Err(format!("the composed design can't be read: {}", fault.text())),
    }
}

impl Disk {
    /// A disk under ROOT, which holds requirements/specification.json.
    pub fn new(root: &str) -> Disk {
        Disk { spec: None, root: String::from(root) }
    }
}

impl World for Disk {
    fn read(&mut self, path: &str) -> Result<Vec<u8>, Fault> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(bytes),
            Err(why) => Err(format!("{} can't be read: {}", path, why)),
        }
    }

    fn exists(&mut self, path: &str) -> bool {
        std::fs::metadata(path).is_ok()
    }

    fn compose(&mut self, design: &Value) -> Result<Value, Fault> {
        if self.spec.is_none() {
            // The class that the design names; the pinned one if it names none.
            let class = spec_core::declared_class(&to_json(design)?);
            let class = match &class {
                Some(class) => Some(class.as_str()),
                None => None,
            };
            match spec_pinned::load(&self.root, class, false) {
                Ok(spec) => self.spec = Some(spec),
                Err(spec_core::Refused(why)) => return Err(why),
            }
        }
        let Some(spec) = &self.spec else {
            return Err(String::from("the specification could not be loaded"));
        };
        match spec.compose(&to_json(design)?, None) {
            Ok(composed) => from_json(&composed),
            Err(spec_core::Refused(why)) => Err(why),
        }
    }

    fn commit_of(&mut self, root: &str, paths: &[String], dirty: &str) -> String {
        let git = |words: &[&str]| -> Option<(bool, String)> {
            let mut all: Vec<&str> = vec!["-C", root];
            for w in words {
                all.push(w);
            }
            for p in paths {
                all.push(p.as_str());
            }
            match run::run("git", &all, None, None) {
                Ok(done) => {
                    let out = match String::from_utf8(done.stdout.clone()) {
                        Ok(t) => t,
                        Err(_) => String::new(),
                    };
                    Some((done.succeeded(), out))
                }
                Err(_) => None,
            }
        };
        // The last commit that touched the inputs, so that a commit of something else doesn't change the page.
        let Some((ok, last)) = git(&["log", "-1", "--format=%h", "--abbrev=7", "--"]) else {
            return String::new();
        };
        let last = String::from(pyjson::strip(&last));
        if !ok || last.is_empty() {
            return String::new();
        }
        let changed = match git(&["status", "--porcelain", "--"]) {
            Some((_, out)) => !pyjson::strip(&out).is_empty(),
            None => return String::new(),
        };
        if changed { format!("{}{}", last, dirty) } else { last }
    }
}
