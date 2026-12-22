//! Reading the figures of the repository's data files.

use json::Json;

pub fn load(path: &str) -> Result<Json, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => json::parse(&text),
        Err(_) => Err(format!("couldn't read {}", path)),
    }
}

pub fn need<'a>(j: &'a Json, key: &str) -> Result<&'a Json, String> {
    match j.get(key) {
        Some(p) => Ok(p),
        None => Err(format!("{} is missing", key)),
    }
}

/// The number at the front of a figure, `["155 W/K", mark, source]`.
pub fn figure(j: &Json, key: &str) -> Result<f64, String> {
    if let Some(Json::List(items)) = j.get(key) {
        if let Some(Json::Text(said)) = items.first() {
            if let Some(word) = said.split(' ').next() {
                if let Ok(x) = word.parse::<f64>() {
                    return Ok(x);
                }
            }
        }
    }
    Err(format!("{} is not a figure", key))
}

/// A named input of a place's file, such as `device_share` of `places/house.json`.
pub fn share_of(place: &Json, name: &str) -> Result<f64, String> {
    if let Some(Json::List(inputs)) = place.get("inputs") {
        for input in inputs.iter() {
            if let (Some(Json::Text(called)), Some(Json::Number(value))) = (input.get("name"), input.get("value")) {
                if called == name {
                    if let Ok(x) = value.as_str().parse::<f64>() {
                        return Ok(x);
                    }
                }
            }
        }
    }
    Err(format!("the place has no {}", name))
}
