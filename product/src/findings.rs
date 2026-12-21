//! What a check found, in the form that every station of the twin writes: each figure with its limit, and the part or net
//! that it is about. The same as the twin's own, which lives in a program and not a library.

use device::amount::round;

#[derive(Clone)]
pub struct Finding {
    pub on: Vec<String>,
    pub what: String,
    pub value: f64,
    pub limit: f64,
    pub unit: String,
    pub most: bool,
}

impl Finding {
    pub fn holds(&self) -> bool {
        if self.most { self.value <= self.limit } else { self.value >= self.limit }
    }

    fn written(&self) -> String {
        let mut on = Vec::new();
        for one in &self.on {
            on.push(quote(one));
        }
        format!(
            "    {{\"on\": [{}], \"what\": {}, \"value\": {}, \"limit\": {}, \"unit\": \"{}\", \"sense\": \"{}\", \"holds\": {}}}",
            on.join(", "), quote(&self.what), round(self.value, 3), round(self.limit, 3), self.unit, if self.most { "at most" } else { "at least" }, self.holds()
        )
    }
}

/// A text as JSON writes it.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        if c == '\n' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.push('"');
    out
}

pub fn most(on: Vec<String>, what: &str, value: f64, limit: f64, unit: &str) -> Finding {
    Finding { on, what: String::from(what), value, limit, unit: String::from(unit), most: true }
}

pub fn least(on: Vec<String>, what: &str, value: f64, limit: f64, unit: &str) -> Finding {
    Finding { on, what: String::from(what), value, limit, unit: String::from(unit), most: false }
}

pub fn one(name: &str) -> Vec<String> {
    vec![String::from(name)]
}

pub fn save(out: &str, name: &str, text: &str) -> Result<(), String> {
    let _ = std::fs::create_dir_all(out);
    let path = format!("{}/{}", out, name);
    match std::fs::write(&path, text) {
        Ok(_) => Ok(()),
        Err(_) => Err(format!("couldn't write {}", path)),
    }
}

/// Writes `findings-ROOM.json`, prints the failures and a count of the rest, and says whether every finding holds.
pub fn report(out: &str, station: &str, says: &str, all: &Vec<Finding>) -> Result<bool, String> {
    let mut pass = all.len() > 0;
    let mut rows = Vec::new();
    let mut held = 0;
    for one in all {
        pass = pass && one.holds();
        held += if one.holds() { 1 } else { 0 };
        rows.push(one.written());
    }
    save(out, &format!("findings-{}.json", station), &format!(
        "{{\n  \"station\": \"{}\",\n  \"verdict\": \"{}\",\n  \"says\": {},\n  \"findings\": [\n{}\n  ]\n}}\n",
        station, if pass { "pass" } else { "fail" }, quote(says), rows.join(",\n")
    ))?;
    println!("{}: {}: {} of {} findings hold", station, if pass { "PASS" } else { "FAIL" }, held, all.len());
    for one in all {
        if !one.holds() {
            println!("  FAILS {}: {} {} ({} {}) on {}", one.what, round(one.value, 2), one.unit,
                if one.most { "at most" } else { "at least" }, round(one.limit, 2), one.on.join(" "));
        }
    }
    Ok(pass)
}

pub fn save_bytes(out: &str, name: &str, bytes: &Vec<u8>) -> Result<(), String> {
    let _ = std::fs::create_dir_all(out);
    let path = format!("{}/{}", out, name);
    match std::fs::write(&path, bytes) {
        Ok(_) => Ok(()),
        Err(_) => Err(format!("couldn't write {}", path)),
    }
}
