//! The class file: one saved file for each class of device, `classes/CLASS.json`, that names what belongs to the class:
//! its own device, its stations, its fact files (family, functions, circuit facts and so on), its worlds and places, its
//! pools and its results folders. A program takes a design, asks for the class that the design names, and gets every
//! other path here, so no program names a class in its code.
//!
//! A class may lack any of these: a smart plug has no family of hand-ins. A program that needs one gets a refusal that
//! names the class, the key and the file (`Class::need`), never another class's file.
//!
//! The class's limits and pin are the Specification port's to find (`//spec/pinned`), by the class's name alone.

use json::Json;

/// The pin of the class that is graded when a design names none. //spec/pinned reads the specification from it.
pub const PIN: &str = "requirements/specification.json";

/// Where the file of a class is, under the root.
pub fn path(class: &str) -> String {
    format!("classes/{}.json", class)
}

/// Where a file named in a class file stands: under the root, or where it says if it is a whole path.
pub fn place(root: &str, path: &str) -> String {
    if path.starts_with('/') {
        return String::from(path);
    }
    if root.ends_with('/') { format!("{}{}", root, path) } else { format!("{}/{}", root, path) }
}

#[derive(Clone)]
pub struct Class {
    pub name: String,
    raw: Json,
}

/// The value at a key such as `files.family`. A `null` is a thing that the class says it has not.
fn at<'a>(raw: &'a Json, key: &str) -> Option<&'a Json> {
    let mut found = raw;
    for part in key.split('.') {
        found = match found.get(part) {
            Some(next) => next,
            None => return None,
        };
    }
    match found {
        Json::Null => None,
        _ => Some(found),
    }
}

/// The texts of a value: a text itself, each text of a list, or each text of an object, in the order written.
fn texts(value: &Json, out: &mut Vec<String>) {
    match value {
        Json::Text(text) => out.push(text.clone()),
        Json::List(items) => {
            for item in items {
                if let Json::Text(text) = item {
                    out.push(text.clone());
                }
            }
        }
        Json::Object(fields) => {
            for (_, item) in fields {
                if let Json::Text(text) = item {
                    out.push(text.clone());
                }
            }
        }
        _ => {}
    }
}

impl Class {
    /// The class file of `name`, already read. Refused if it is another class's.
    pub fn new(name: &str, raw: Json) -> Result<Class, String> {
        match raw.get("class") {
            Some(Json::Text(said)) if said.as_str() == name => Ok(Class { name: String::from(name), raw }),
            Some(Json::Text(said)) => Err(format!("{} is the file of the {} class, not {}", path(name), said, name)),
            _ => Err(format!("{} names no class", path(name))),
        }
    }

    /// The class file of `name`, from its bytes.
    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Class, String> {
        match spec_core::read_json(bytes, &path(name)) {
            Ok(raw) => Class::new(name, raw),
            Err(spec_core::Refused(why)) => Err(why),
        }
    }

    /// The class file of `name`, from the disk under `root`.
    pub fn read(root: &str, name: &str) -> Result<Class, String> {
        if name.is_empty() || name.contains('/') {
            return Err(format!("{:?} is not the name of a class", name));
        }
        match std::fs::read(place(root, &path(name))) {
            Ok(bytes) => Class::from_bytes(name, &bytes),
            Err(_) => Err(format!("no file for the {} class at {}", name, path(name))),
        }
    }

    /// The value at a key, if the class has it.
    pub fn get(&self, key: &str) -> Option<&Json> {
        at(&self.raw, key)
    }

    /// Whether the class has a key.
    pub fn has(&self, key: &str) -> bool {
        at(&self.raw, key).is_some()
    }

    /// The path at a key, such as `files.family`, `worlds.test` or `results.bench`, or why there is none.
    pub fn need(&self, key: &str) -> Result<String, String> {
        match at(&self.raw, key) {
            Some(Json::Text(text)) => Ok(text.clone()),
            Some(_) => Err(format!("{}: {} is not a path", path(&self.name), key)),
            None => Err(format!("the {} class has no {} ({})", self.name, key, path(&self.name))),
        }
    }

    /// Every path at a key: one, or each of a list or a group. None if the class lacks the key.
    pub fn all(&self, key: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(found) = at(&self.raw, key) {
            texts(found, &mut out);
        }
        out
    }
}

/// The class of a design: the one that it names, or for no design and for one that names none, the class that `pin`, the
/// pin's own text, names.
pub fn name_of(design: Option<&Json>, pin: &Json) -> Result<String, String> {
    if let Some(design) = design {
        if let Some(said) = spec_core::declared_class(design) {
            return Ok(said);
        }
    }
    match spec_core::class_of(pin) {
        Ok(name) => Ok(name),
        Err(spec_core::Refused(why)) => Err(why),
    }
}

/// The class of the design file at `design`, a path as the caller has it, or the pinned class for `None`. A file that
/// can't be read, or is not JSON, names no class: the program that grades it says what is wrong with it.
pub fn name_for(root: &str, design: Option<&str>) -> Result<String, String> {
    let mut read = None;
    if let Some(design) = design {
        if let Ok(bytes) = std::fs::read(design) {
            if let Ok(found) = spec_core::read_json(&bytes, design) {
                read = Some(found);
            }
        }
    }
    let bytes = match std::fs::read(place(root, PIN)) {
        Ok(bytes) => bytes,
        Err(_) => return Err(format!("{} can't be read", PIN)),
    };
    match spec_core::read_json(&bytes, PIN) {
        Ok(pin) => name_of(read.as_ref(), &pin),
        Err(spec_core::Refused(why)) => Err(why),
    }
}

/// The class file for the design file at `design`, or the pinned class's for `None`.
pub fn open(root: &str, design: Option<&str>) -> Result<Class, String> {
    Class::read(root, &name_for(root, design)?)
}

/// The class file of `name`, or the pinned class's for `None`: for a program that is told a class and has no design yet.
pub fn chosen(root: &str, name: Option<&str>) -> Result<Class, String> {
    match name {
        Some(name) => Class::read(root, name),
        None => open(root, None),
    }
}

/// Every class that has a file, by name, in the order of the names.
pub fn every(root: &str) -> Result<Vec<Class>, String> {
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(place(root, "classes")) {
        for entry in entries {
            if let Ok(entry) = entry {
                let file = entry.file_name().to_string_lossy().to_string();
                if let Some(name) = file.strip_suffix(".json") {
                    names.push(String::from(name));
                }
            }
        }
    }
    names.sort();
    let mut out = Vec::new();
    for name in &names {
        out.push(Class::read(root, name)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOY: &str = r#"{"class": "toy", "device": null, "stations": {"device": {"run": ["first", "second"]}},
        "files": {"family": "toy/family.json"}, "worlds": {"design": "toy/design.json", "test": "toy/test.json"}, "pool": ["toy/pool"]}"#;

    fn toy() -> Class {
        Class::from_bytes("toy", TOY.as_bytes()).unwrap()
    }

    fn why<T>(got: Result<T, String>) -> String {
        match got {
            Ok(_) => String::from("not refused"),
            Err(why) => why,
        }
    }

    #[test]
    fn a_path_is_found_by_its_key() {
        assert!(toy().need("files.family").unwrap() == "toy/family.json");
        assert!(toy().all("worlds").len() == 2);
        assert!(toy().all("stations.device.run")[1] == "second");
        assert!(toy().all("places").is_empty());
    }

    #[test]
    fn what_a_class_lacks_is_refused_by_name() {
        assert!(why(toy().need("files.functions")) == "the toy class has no files.functions (classes/toy.json)");
        assert!(why(toy().need("device")) == "the toy class has no device (classes/toy.json)");
        assert!(!toy().has("device"));
        assert!(why(toy().need("worlds")).contains("is not a path"));
    }

    #[test]
    fn another_class_s_file_is_refused() {
        assert!(why(Class::from_bytes("plug", TOY.as_bytes())).contains("is the file of the toy class, not plug"));
        assert!(why(Class::from_bytes("plug", b"{}")).contains("names no class"));
        assert!(why(Class::read(".", "../toy")).contains("is not the name of a class"));
    }

    #[test]
    fn a_design_s_own_class_comes_before_the_pin_s() {
        let pin = json::parse("{\"class\": \"pinned\"}").unwrap();
        let named = json::parse("{\"class\": \"toy\"}").unwrap();
        let silent = json::parse("{\"name\": \"x\"}").unwrap();
        assert!(name_of(Some(&named), &pin).unwrap() == "toy");
        assert!(name_of(Some(&silent), &pin).unwrap() == "pinned");
        assert!(name_of(None, &pin).unwrap() == "pinned");
        assert!(why(name_of(None, &silent)).contains("names no class"));
    }
}
