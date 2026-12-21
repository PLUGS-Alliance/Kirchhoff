//! Small questions of a JSON value: a field, a text, a list of texts. A field that is set keeps its place, as a key of
//! a Python dict does.

use json::Json;

pub fn get<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key)
}

pub fn get_mut<'a>(value: &'a mut Json, key: &str) -> Option<&'a mut Json> {
    if let Json::Object(fields) = value {
        for field in fields.iter_mut() {
            if field.0.as_str() == key {
                return Some(&mut field.1);
            }
        }
    }
    None
}

pub fn has(value: &Json, key: &str) -> bool {
    value.get(key).is_some()
}

/// Sets a field: in its place if it is there, and at the end if not.
pub fn put(value: &mut Json, key: &str, item: Json) {
    if let Json::Object(fields) = value {
        let mut at = fields.len();
        let mut i = 0;
        while i < fields.len() {
            if fields[i].0.as_str() == key {
                at = i;
                break;
            }
            i += 1;
        }
        if at < fields.len() {
            fields[at].1 = item;
        } else {
            fields.push((String::from(key), item));
        }
    }
}

pub fn remove(value: &mut Json, key: &str) {
    if let Json::Object(fields) = value {
        let mut i = 0;
        while i < fields.len() {
            if fields[i].0.as_str() == key {
                fields.remove(i);
                return;
            }
            i += 1;
        }
    }
}

pub fn text_of(value: &Json) -> Option<&str> {
    match value {
        Json::Text(text) => Some(text.as_str()),
        _ => None,
    }
}

pub fn fields_of(value: &Json) -> &[(String, Json)] {
    match value {
        Json::Object(fields) => fields.as_slice(),
        _ => &[],
    }
}

pub fn items_of(value: &Json) -> &[Json] {
    match value {
        Json::List(items) => items.as_slice(),
        _ => &[],
    }
}

pub fn is_object(value: &Json) -> bool {
    match value {
        Json::Object(_) => true,
        _ => false,
    }
}

/// A field that has to be there, as a text.
pub fn need_text(value: &Json, key: &str, whose: &str) -> Result<String, String> {
    match value.get(key) {
        Some(Json::Text(text)) => Ok(text.clone()),
        _ => Err(format!("{} has no text {}", whose, key)),
    }
}

/// A field that has to be there, as a list of texts.
pub fn need_texts(value: &Json, key: &str, whose: &str) -> Result<Vec<String>, String> {
    match value.get(key) {
        Some(Json::List(items)) => {
            let mut out = Vec::new();
            for item in items {
                match item {
                    Json::Text(text) => out.push(text.clone()),
                    _ => return Err(format!("{}'s {} has an item that isn't a text", whose, key)),
                }
            }
            Ok(out)
        }
        _ => Err(format!("{} has no list {}", whose, key)),
    }
}

/// A field that has to be there, as a number.
pub fn need_number(value: &Json, key: &str, whose: &str) -> Result<f64, String> {
    match value.get(key) {
        Some(Json::Number(text)) => match text.parse::<f64>() {
            Ok(number) => Ok(number),
            Err(_) => Err(format!("{}'s {} is no number", whose, key)),
        },
        _ => Err(format!("{} has no number {}", whose, key)),
    }
}

pub fn need<'a>(value: &'a Json, key: &str, whose: &str) -> Result<&'a Json, String> {
    match value.get(key) {
        Some(item) => Ok(item),
        None => Err(format!("{} has no {}", whose, key)),
    }
}

pub fn contains(list: &[String], name: &str) -> bool {
    for item in list {
        if item.as_str() == name {
            return true;
        }
    }
    false
}

pub fn text(value: &str) -> Json {
    Json::Text(String::from(value))
}

/// A figure: `[amount, mark, source]`.
pub fn figure(amount: &str, mark: &str, source: &str) -> Json {
    Json::List(vec![text(amount), text(mark), text(source)])
}
