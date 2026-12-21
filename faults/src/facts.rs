//! The facts of the planted faults, read from `bench/faults/faults.json`: which design, what a model is shown of it,
//! how each edit is made, the reviewer's order and the tally's words. The code holds none of them.

use pyjson::Value;

/// How an edit is made: what may not take a new value, what a new net is, what an added resistor carries.
#[derive(Clone)]
pub struct Edits {
    /// Kinds of part whose value is set in the stage, so an edit of their value is refused.
    pub fixed_kinds: Vec<String>,
    /// Types whose name begins so are set in the stage too.
    pub fixed_types: Vec<String>,
    /// The kind of a net that an edit names and the design doesn't have.
    pub new_net_kind: String,
    /// An added part whose value ends so is a resistor, and gets these ohms and this tolerance.
    pub resistor_ends: String,
    pub resistor_tolerance: String,
}

/// Every fact of faults.json.
#[derive(Clone)]
pub struct Facts {
    pub device: String,
    pub brief: String,
    pub from: String,
    pub to: String,
    pub parts_heading: String,
    pub types_heading: String,
    pub groups: Vec<String>,
    pub plant_prompt: String,
    pub plant_faults: i64,
    pub plant_sound: i64,
    pub plant_beside: String,
    pub review_prompt: String,
    pub review_seed: u64,
    pub review_salt: String,
    pub review_label: String,
    pub review_shown: String,
    pub edits: Edits,
    pub as_built: String,
    pub unread: String,
    pub shares: Vec<f64>,
    pub workers: i64,
    pub at_once: i64,
    pub sound_word: String,
    pub fault_word: String,
    pub seen: Vec<String>,
}

fn at<'a>(value: &'a Value, path: &[&str]) -> Result<&'a Value, String> {
    let mut here = value;
    let mut i = 0;
    while i < path.len() {
        here = match here.get(path[i]) {
            Some(next) => next,
            None => return Err(format!("faults.json has no {}", path.join("."))),
        };
        i += 1;
    }
    Ok(here)
}

fn text(value: &Value, path: &[&str]) -> Result<String, String> {
    match at(value, path)? {
        Value::Text(text) => Ok(text.clone()),
        _ => Err(format!("faults.json: {} is not a text", path.join("."))),
    }
}

fn texts(value: &Value, path: &[&str]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    match at(value, path)? {
        Value::List(items) => {
            for item in items {
                match item {
                    Value::Text(text) => out.push(text.clone()),
                    _ => return Err(format!("faults.json: {} holds something that is not a text", path.join("."))),
                }
            }
        }
        _ => return Err(format!("faults.json: {} is not a list", path.join("."))),
    }
    Ok(out)
}

fn whole(value: &Value, path: &[&str]) -> Result<i64, String> {
    match at(value, path)? {
        Value::Int(text) => match text.parse::<i64>() {
            Ok(n) => Ok(n),
            Err(_) => Err(format!("faults.json: {} is too large", path.join("."))),
        },
        _ => Err(format!("faults.json: {} is not a whole number", path.join("."))),
    }
}

fn numbers(value: &Value, path: &[&str]) -> Result<Vec<f64>, String> {
    let mut out = Vec::new();
    match at(value, path)? {
        Value::List(items) => {
            for item in items {
                match pyjson::number(item) {
                    Some(n) => out.push(n.float()),
                    None => return Err(format!("faults.json: {} holds something that is not a number", path.join("."))),
                }
            }
        }
        _ => return Err(format!("faults.json: {} is not a list", path.join("."))),
    }
    Ok(out)
}

impl Facts {
    /// The facts in faults.json, or what is missing.
    pub fn read(value: &Value) -> Result<Facts, String> {
        let seed = whole(value, &["review", "seed"])?;
        if seed < 0 {
            return Err(String::from("faults.json: review.seed is below 0"));
        }
        Ok(Facts {
            device: text(value, &["device"])?,
            brief: text(value, &["requirements", "brief"])?,
            from: text(value, &["requirements", "from"])?,
            to: text(value, &["requirements", "to"])?,
            parts_heading: text(value, &["design", "parts"])?,
            types_heading: text(value, &["design", "types"])?,
            groups: texts(value, &["design", "groups"])?,
            plant_prompt: text(value, &["plant", "prompt"])?,
            plant_faults: whole(value, &["plant", "faults"])?,
            plant_sound: whole(value, &["plant", "sound"])?,
            plant_beside: text(value, &["plant", "beside"])?,
            review_prompt: text(value, &["review", "prompt"])?,
            review_seed: seed as u64,
            review_salt: text(value, &["review", "salt"])?,
            review_label: text(value, &["review", "label"])?,
            review_shown: text(value, &["review", "shown"])?,
            edits: Edits {
                fixed_kinds: texts(value, &["edits", "set_in_the_stage", "kinds"])?,
                fixed_types: texts(value, &["edits", "set_in_the_stage", "types_beginning"])?,
                new_net_kind: text(value, &["edits", "new_net", "kind"])?,
                resistor_ends: text(value, &["edits", "resistor", "value_ends"])?,
                resistor_tolerance: text(value, &["edits", "resistor", "tolerance"])?,
            },
            as_built: text(value, &["run", "as_built"])?,
            unread: text(value, &["run", "unread"])?,
            shares: numbers(value, &["run", "shares"])?,
            workers: whole(value, &["run", "workers"])?,
            at_once: whole(value, &["run", "at_once"])?,
            sound_word: text(value, &["tell", "sound"])?,
            fault_word: text(value, &["tell", "fault"])?,
            seen: texts(value, &["tell", "seen"])?,
        })
    }
}
