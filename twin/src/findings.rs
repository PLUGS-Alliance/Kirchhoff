//! What a station found, in the form that every station and every bench of this repository shares: each figure with its limit, and
//! the part or the net that it is about.

use crate::trip::save;
use device::amount::round;

#[derive(Clone)]
pub struct Finding {
    /// Such as `part:K1`, `net:LF` or `device`.
    pub on: Vec<String>,
    pub what: String,
    pub value: f64,
    pub limit: f64,
    pub unit: String,
    /// Whether the value may be at most the limit, or has to be at least that.
    pub most: bool,
}

impl Finding {
    pub fn holds(&self) -> bool {
        if self.most { self.value <= self.limit } else { self.value >= self.limit }
    }

    fn written(&self) -> String {
        let mut on = Vec::new();
        for one in &self.on {
            on.push(format!("\"{}\"", one));
        }
        format!(
            "    {{\"on\": [{}], \"what\": \"{}\", \"value\": {}, \"limit\": {}, \"unit\": \"{}\", \"sense\": \"{}\", \"holds\": {}}}",
            on.join(", "), self.what, round(self.value, 3), round(self.limit, 3), self.unit, if self.most { "at most" } else { "at least" }, self.holds()
        )
    }
}

pub fn most(on: &[&str], what: &str, value: f64, limit: f64, unit: &str) -> Finding {
    finding(on, what, value, limit, unit, true)
}

pub fn least(on: &[&str], what: &str, value: f64, limit: f64, unit: &str) -> Finding {
    finding(on, what, value, limit, unit, false)
}

fn finding(on: &[&str], what: &str, value: f64, limit: f64, unit: &str, most: bool) -> Finding {
    let mut names = Vec::new();
    for one in on {
        names.push(String::from(*one));
    }
    Finding { on: names, what: String::from(what), value, limit, unit: String::from(unit), most }
}

/// Writes `findings-STATION.json`, prints the same in short, and says whether every finding holds.
pub fn report(out: &str, station: &str, says: &str, all: &Vec<Finding>, figures: &str) -> Result<bool, String> {
    let mut pass = all.len() > 0;
    let mut rows = Vec::new();
    for one in all {
        pass = pass && one.holds();
        rows.push(one.written());
    }
    write(out, station, if pass { "pass" } else { "fail" }, says, &rows, figures)?;
    println!("{}: {}", if pass { "PASS" } else { "FAIL" }, says);
    for one in all {
        println!("  {} {}: {} {} ({} {}) on {}", if one.holds() { "holds" } else { "FAILS" }, one.what, round(one.value, 2), one.unit,
            if one.most { "at most" } else { "at least" }, round(one.limit, 2), one.on.join(" "));
    }
    Ok(pass)
}

/// The same file for a station that says the rest itself, with its own verdict.
pub fn note(out: &str, station: &str, pass: bool, says: &str, all: &Vec<Finding>) -> Result<(), String> {
    let mut rows = Vec::new();
    for one in all {
        rows.push(one.written());
    }
    write(out, station, if pass { "pass" } else { "fail" }, says, &rows, "")
}

/// For a design that has nothing which the station looks at.
pub fn not_run(out: &str, station: &str, why: &str) -> Result<bool, String> {
    println!("not run: {}", why);
    write(out, station, "not run", why, &Vec::new(), "")?;
    Ok(true)
}

/// What each station's name carries under a settings profile, such as `-hydro-quebec`: the name that stands after the
/// device file's, in the twin's first argument.
fn suffix() -> String {
    match std::env::args().nth(1) {
        Some(first) => match first.rsplit_once(':') {
            Some((_, name)) if !name.contains('/') && !name.is_empty() => format!("-{}", name),
            _ => String::new(),
        },
        None => String::new(),
    }
}

fn write(out: &str, station: &str, verdict: &str, says: &str, rows: &Vec<String>, figures: &str) -> Result<(), String> {
    let named = format!("{}{}", station, suffix());
    let station = named.as_str();
    let more = if figures.len() == 0 { String::new() } else { format!(",\n  \"figures\": {{\n{}\n  }}", figures) };
    save(out, &format!("findings-{}.json", station), &format!(
        "{{\n  \"station\": \"{}\",\n  \"verdict\": \"{}\",\n  \"says\": \"{}\",\n  \"findings\": [\n{}\n  ]{}\n}}\n", station, verdict, says, rows.join(",\n"), more
    ))
}
