//! The engine's own facts, read from `engine/engine.json`: which stations each kind of design goes through and which
//! adapter runs each, the files the stamp hashes, and which graders are proved. Nothing here is a limit; the limits
//! come from the Specification port.

use crate::ports::{refused, Refused};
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
    pub device_has: Vec<String>,
    pub device_by: String,
    pub device_run: Vec<String>,
    /// The stations of a whole device of one class, where they are not `device_run`: `stations.device.classes`.
    pub device_classes: Vec<(String, Vec<String>)>,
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

impl Config {
    pub fn read(raw: Json) -> Result<Config, Refused> {
        let mut hand_in_run = Vec::new();
        if let Json::List(items) = need(&raw, &["stations", "hand-in", "run"])? {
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
        let mut device_classes = Vec::new();
        if let Ok(Json::Object(classes)) = need(&raw, &["stations", "device", "classes"]) {
            for (class, run) in classes {
                device_classes.push((class.clone(), texts(Some(run))));
            }
        }
        Ok(Config {
            device_has: texts(need(&raw, &["design", "device_has"]).ok()),
            device_by: need_text(&raw, &["stations", "device", "by"])?,
            device_run: texts(need(&raw, &["stations", "device", "run"]).ok()),
            device_classes,
            hand_in_run,
            completeness_by: need_text(&raw, &["stations", "hand-in", "completeness"])?,
            stations_list: need_text(&raw, &["stations", "list"])?,
            graders: texts(need(&raw, &["stamp", "graders"]).ok()),
            pool: texts(need(&raw, &["stamp", "pool"]).ok()),
            pool_files: need_text(&raw, &["stamp", "pool_files"])?,
            weights: need_text(&raw, &["score", "weights"])?,
            tests: need_text(&raw, &["stamp", "tests"])?,
            digits: if digits >= 1.0 && digits <= 64.0 { digits as usize } else { 12 },
            proved,
            raw,
        })
    }

    /// The stations that a whole device of a class goes through, in order.
    pub fn device_stations(&self, class: &str) -> Vec<String> {
        for (name, run) in &self.device_classes {
            if name.as_str() == class {
                return run.clone();
            }
        }
        self.device_run.clone()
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
