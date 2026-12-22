//! The engine's own facts, read from `engine/engine.json`: how each adapter runs, the files the stamp hashes, and which
//! graders are proved; and the class's, read from its class file (`classes/CLASS.json`): which stations each kind of
//! design goes through and which adapter runs each, and where the class's fact files are. Nothing here is a limit; the
//! limits come from the Specification port.

use crate::ports::{refused, Refused};
use classes::Class;
use json::Json;

pub const FILE: &str = "engine/engine.json";

/// One station of a run, and the adapter that runs it.
#[derive(Clone)]
pub struct Station {
    pub id: String,
    pub by: String,
    /// What the station says when it judges, for stations whose words are not their adapter's.
    pub says: String,
}

/// One grader and how far it is proved.
#[derive(Clone)]
pub struct Grader {
    pub crate_name: String,
    pub state: String,
    pub proved: String,
    pub why: String,
    pub kinds: Vec<String>,
}

pub struct Config {
    pub raw: Json,
    /// The Bench's version, `version.bench`: which rules a score was made by.
    pub version: i64,
    /// The class of the design that is graded, whose file names every other file of the class.
    pub class: Class,
    pub device_has: Vec<String>,
    pub device_by: String,
    pub device_run: Vec<String>,
    pub hand_in_run: Vec<Station>,
    pub completeness_by: String,
    pub stations_list: String,
    pub graders: Vec<String>,
    pub pool: Vec<String>,
    pub pool_files: String,
    pub weights: String,
    pub tests: String,
    pub digits: usize,
    pub proved: Vec<Grader>,
}

pub fn text(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

pub fn texts(value: Option<&Json>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(Json::List(items)) = value {
        for item in items {
            if let Json::Text(text) = item {
                out.push(text.clone());
            }
        }
    }
    out
}

pub fn need<'a>(value: &'a Json, keys: &[&str]) -> Result<&'a Json, Refused> {
    let mut at = value;
    let mut path = String::new();
    for key in keys {
        if !path.is_empty() {
            path.push('.');
        }
        path.push_str(key);
        at = match at.get(key) {
            Some(found) => found,
            None => return refused(format!("{} has no {}", FILE, path)),
        };
    }
    Ok(at)
}

pub fn need_text(value: &Json, keys: &[&str]) -> Result<String, Refused> {
    match need(value, keys)? {
        Json::Text(text) => Ok(text.clone()),
        _ => refused(format!("{}: {} is not a text", FILE, keys.join("."))),
    }
}

pub fn number(value: &Json) -> Option<f64> {
    match value {
        Json::Number(text) => match text.parse::<f64>() {
            Ok(x) => Some(x),
            Err(_) => None,
        },
        _ => None,
    }
}

pub fn need_number(value: &Json, keys: &[&str]) -> Result<f64, Refused> {
    match number(need(value, keys)?) {
        Some(x) => Ok(x),
        None => refused(format!("{}: {} is not a number", FILE, keys.join("."))),
    }
}

/// The graders' files, as patterns: those of every class (`stamp.graders`), the class file, and what it names under each
/// key of `stamp.class_graders`. A key that the class lacks adds nothing.
fn graders(raw: &Json, class: &Class) -> Vec<String> {
    let mut out = texts(need(raw, &["stamp", "graders"]).ok());
    out.push(classes::path(&class.name));
    for key in texts(need(raw, &["stamp", "class_graders"]).ok()) {
        out.extend(class.all(&key));
    }
    out
}

impl Config {
    /// `raw` is engine/engine.json, and `class` the file of the design's class. A class that takes no hand-in has no
    /// `stations.hand-in`: its list is empty, and `grade` refuses a hand-in of it.
    pub fn read(raw: Json, class: Class) -> Result<Config, Refused> {
        let mut hand_in_run = Vec::new();
        if let Some(Json::List(items)) = class.get("stations.hand-in.run") {
            for item in items {
                let id = need_text(item, &["id"])?;
                let by = need_text(item, &["by"])?;
                let says = match text(item.get("says")) {
                    Some(says) => says,
                    None => String::new(),
                };
                hand_in_run.push(Station { id, by, says });
            }
        }
        let mut proved = Vec::new();
        if let Json::List(items) = need(&raw, &["proved", "graders"])? {
            for item in items {
                proved.push(Grader {
                    crate_name: need_text(item, &["crate"])?,
                    state: need_text(item, &["state"])?,
                    proved: text(item.get("proved")).unwrap_or_default(),
                    why: text(item.get("why")).unwrap_or_default(),
                    kinds: texts(item.get("in")),
                });
            }
        }
        let digits = need_number(&raw, &["stamp", "digits"])?;
        let version = need_number(&raw, &["version", "bench"])?;
        if !(version >= 1.0 && version <= 1000000.0) {
            return refused(format!("{}: version.bench is no version number", FILE));
        }
        Ok(Config {
            device_has: texts(need(&raw, &["design", "device_has"]).ok()),
            device_by: class.need("stations.device.by").map_err(Refused)?,
            device_run: class.all("stations.device.run"),
            hand_in_run,
            completeness_by: text(class.get("stations.hand-in.completeness")).unwrap_or_default(),
            stations_list: class.need("stations.list").map_err(Refused)?,
            graders: graders(&raw, &class),
            pool: class.all("pool"),
            pool_files: need_text(&raw, &["stamp", "pool_files"])?,
            weights: class.need("files.weights").map_err(Refused)?,
            tests: need_text(&raw, &["stamp", "tests"])?,
            digits: if digits >= 1.0 && digits <= 64.0 { digits as usize } else { 12 },
            proved,
            version: version as i64,
            raw,
            class,
        })
    }

    /// The class's fact file of one name, such as `family` or `circuit`; refused, by name, if the class has none.
    pub fn file(&self, name: &str) -> Result<String, Refused> {
        self.class.need(&format!("files.{}", name)).map_err(Refused)
    }

    /// One adapter's block.
    pub fn adapter(&self, name: &str) -> Result<&Json, Refused> {
        need(&self.raw, &["adapters", name])
    }

    /// The score's block.
    pub fn score(&self) -> Result<&Json, Refused> {
        need(&self.raw, &["score"])
    }

    /// The bill's block.
    pub fn bill(&self) -> Result<&Json, Refused> {
        need(&self.raw, &["bill"])
    }
}
