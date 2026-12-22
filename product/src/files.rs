//! The files that the product designer reads: the product file, the device file and its board, the catalogue of parts,
//! and the limits. Nothing here holds a figure of its own.

use device::amount::read;
use device::Device;
use drawing::api;
use drawing::design::Design;
use json::Json;
use units::Quantity;

pub struct Files {
    pub product: Device,
    pub device: Device,
    pub limits: Device,
    /// Each part type's file, by the type's name.
    pub parts: Vec<(String, Device)>,
    pub kicad: String,
    pub design: Design,
}

fn load(path: &str) -> Result<Device, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    match Device::parse(&text) {
        Ok(file) => Ok(file),
        Err(fault) => Err(format!("{}: {}", path, fault)),
    }
}

/// Replays the board station's log into a design, as the twin's factory does.
fn replay(results: &str) -> Result<Design, String> {
    let path = format!("{}/board.jsonl", results);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Err(format!("there is no {}: run the twin's board station first", path)),
    };
    let mut design: Option<Design> = None;
    for line in text.lines() {
        if line.trim().len() == 0 {
            continue;
        }
        let entry = json::parse(line)?;
        let (Some(Json::Text(tool)), Some(args)) = (entry.get("tool"), entry.get("args")) else {
            return Err(format!("{} has a line that is no edit", path));
        };
        if let Err(fault) = api::apply(&mut design, tool, args) {
            return Err(format!("{}: {}", tool, fault));
        }
    }
    match design {
        Some(design) => Ok(design),
        None => Err(format!("{} holds no board", path)),
    }
}

impl Files {
    pub fn open(product_path: &str, results: &str) -> Result<Files, String> {
        let product = load(product_path)?;
        let device = load(product.text("device")?)?;
        let limits = load(product.text("limits")?)?;
        let folder = String::from(product.text("catalogue")?);
        let kicad = String::from(product.text("kicad")?);
        let mut names: Vec<String> = Vec::new();
        for (name, _) in device.fields("types")? {
            names.push(name.clone());
        }
        // The parts off the board that the product file names.
        let mut more = Vec::new();
        collect(product.root(), &mut more);
        for name in more {
            if !names.iter().any(|old| old.as_str() == name.as_str()) {
                names.push(name);
            }
        }
        let mut parts = Vec::new();
        for name in names {
            let file = load(&format!("{}/{}.json", folder, name))?;
            parts.push((name, file));
        }
        let design = replay(results)?;
        Ok(Files { product, device, limits, parts, kicad, design })
    }

    pub fn part(&self, name: &str) -> Result<&Device, String> {
        for (have, file) in &self.parts {
            if have.as_str() == name {
                return Ok(file);
            }
        }
        Err(format!("the catalogue has no part {}", name))
    }

    /// The type of a part on the board, by its designator.
    pub fn type_of(&self, designator: &str) -> Result<&str, String> {
        self.device.text(&format!("parts.{}.type", designator))
    }
}

/// The names of catalogue parts that the product file uses: every "part", "screw", "pillar", "nut" and "gasket" that it holds.
fn collect(value: &Json, out: &mut Vec<String>) {
    match value {
        Json::Object(fields) => {
            for (key, inner) in fields {
                if let Json::Text(text) = inner {
                    let k = key.as_str();
                    if k == "part" || k == "screw" || k == "pillar" || k == "nut" || k == "gasket" || k == "ferrule" {
                        out.push(text.clone());
                    }
                }
                collect(inner, out);
            }
        }
        Json::List(items) => {
            for inner in items {
                collect(inner, out);
            }
        }
        _ => {}
    }
}

/// A length from a file, in millimetres.
pub fn mm(file: &Device, path: &str) -> Result<f64, String> {
    Ok(file.get(path, Quantity::Length)? as f64 / 1.0e6)
}

/// A length that is either a figure or a bare amount, such as a land's height in the device file.
pub fn length(file: &Device, path: &str) -> Result<f64, String> {
    match file.at(path)? {
        Json::Text(text) => text_mm(text),
        _ => mm(file, path),
    }
}

/// A length written as a text, such as "12 mm", in millimetres.
pub fn text_mm(text: &str) -> Result<f64, String> {
    Ok(read(text, Quantity::Length)? as f64 / 1.0e6)
}

/// A length from a JSON value that is either a text or a figure, in millimetres.
pub fn value_mm(value: &Json) -> Result<f64, String> {
    match value {
        Json::Text(text) => text_mm(text),
        Json::List(items) if items.len() == 3 => match &items[0] {
            Json::Text(text) => text_mm(text),
            _ => Err(String::from("a figure without an amount")),
        },
        _ => Err(String::from("not a length")),
    }
}

/// A count written as a text, such as "3 pieces".
pub fn value_count(value: &Json) -> Result<usize, String> {
    match value {
        Json::Text(text) => Ok(read(text, Quantity::Count)? as usize),
        _ => Err(String::from("not a count")),
    }
}

pub fn share(file: &Device, path: &str) -> Result<f64, String> {
    Ok(file.get(path, Quantity::Share)? as f64 / 1.0e6)
}

pub fn count(file: &Device, path: &str) -> Result<i64, String> {
    file.count(path)
}

pub fn field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    match value.get(key) {
        Some(Json::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}
