//! The check that `DATA-MODEL.md` asks of every grader and simulator: no figure of a house, a test or a limit written
//! into the code.
//!
//! `homecheck literals STATION ALLOWED SOURCE...` gathers every number in the files the station's cases rest on, both
//! as the file writes it and in SI, and every number written in the source files given, outside comments. A number
//! in the code that is also in the data is refused, unless `ALLOWED` lists it, for the source files it names, with the
//! reason it belongs to the method, such as 86,400 seconds in a day. Small whole numbers, up to the bound `ALLOWED` sets, count and index things
//! in any code, so they are let through: a limit that is a small whole number, such as the 2 s allowed for a switch,
//! is not caught by this check. The check passes when nothing is refused.

use crate::case::{cases, read, root_of};
use crate::figure::amount;
use crate::place::load;
use json::Json;

fn numbers_in_json(j: &Json, out: &mut Vec<f64>) {
    match j {
        Json::Number(t) => {
            if let Ok(v) = t.parse::<f64>() {
                out.push(v);
            }
        }
        Json::Text(t) => {
            let first = match t.find(' ') {
                Some(at) => &t[..at],
                None => t.as_str(),
            };
            if let Ok(v) = first.parse::<f64>() {
                out.push(v);
                if let Ok(a) = amount(t) {
                    out.push(a.value);
                }
            }
        }
        Json::List(items) => {
            for item in items.iter() {
                numbers_in_json(item, out);
            }
        }
        Json::Object(fields) => {
            for (_, v) in fields.iter() {
                numbers_in_json(v, out);
            }
        }
        _ => {}
    }
}

/// The numbers written in Rust source, outside comments, with the line of each.
fn numbers_in_code(source: &str) -> Vec<(usize, String, f64)> {
    let mut out = Vec::new();
    let mut line_no = 0;
    for line in source.lines() {
        line_no += 1;
        let code = match line.find("//") {
            Some(at) => &line[..at],
            None => line,
        };
        let b = code.as_bytes();
        let mut k = 0;
        let mut in_text = false;
        while k < b.len() {
            let c = b[k];
            if c == b'"' {
                in_text = !in_text;
                k += 1;
                continue;
            }
            let starts = c >= b'0' && c <= b'9' && (k == 0 || !(b[k - 1].is_ascii_alphanumeric() || b[k - 1] == b'_'));
            if in_text || !starts {
                k += 1;
                continue;
            }
            let from = k;
            while k < b.len()
                && (b[k].is_ascii_digit()
                    || b[k] == b'.'
                    || b[k] == b'_'
                    || b[k] == b'e'
                    || ((b[k] == b'-' || b[k] == b'+') && k > from && b[k - 1] == b'e'))
            {
                k += 1;
            }
            // A literal's type suffix, such as `0i64` or `1.0f64`, ends it.
            let mut text: String = code[from..k].chars().filter(|ch| *ch != '_').collect();
            if text.ends_with('.') {
                text.pop();
            }
            if let Ok(v) = text.parse::<f64>() {
                out.push((line_no, text, v));
            }
            while k < b.len() && (b[k].is_ascii_alphanumeric() || b[k] == b'_') {
                k += 1;
            }
        }
    }
    out
}


pub fn check(station: &str, allowed: &str, sources: &[String]) -> Result<bool, String> {
    let root = root_of(station);
    let mut files: Vec<String> = Vec::new();
    for id in cases(station)?.iter() {
        let found = read(station, id)?;
        for f in found.files.iter() {
            if !files.contains(f) {
                files.push(f.clone());
            }
        }
    }
    let mut data: Vec<f64> = Vec::new();
    for f in files.iter() {
        // A file that isn't JSON, such as an EPW weather file, holds measurements, not figures a coder would copy.
        if !f.ends_with(".json") {
            continue;
        }
        // The station is named by its own path; the rest are from the root.
        let j = if f == station { load("", f)? } else { load(&root, f)? };
        numbers_in_json(&j, &mut data);
    }
    let a = load("", allowed)?;
    let mut allow: Vec<(f64, Vec<String>)> = Vec::new();
    let small = match a.get("small_whole_numbers") {
        Some(s) => match (s.get("up_to"), s.get("why")) {
            (Some(Json::Number(t)), Some(Json::Text(_))) => match t.parse::<f64>() {
                Ok(v) => v,
                Err(_) => return Err(format!("{}'s small_whole_numbers.up_to is not a number", allowed)),
            },
            _ => return Err(format!("{}'s small_whole_numbers needs up_to and why", allowed)),
        },
        None => return Err(format!("{} has no small_whole_numbers", allowed)),
    };
    match a.get("allowed") {
        Some(Json::List(items)) => {
            for item in items.iter() {
                match (item.get("value"), item.get("why"), item.get("in")) {
                    (Some(Json::Number(t)), Some(Json::Text(_)), Some(Json::List(places))) => match t.parse::<f64>() {
                        Ok(v) => {
                            let mut files = Vec::new();
                            for place in places.iter() {
                                if let Json::Text(f) = place {
                                    files.push(f.clone());
                                }
                            }
                            allow.push((v, files));
                        }
                        Err(_) => return Err(format!("{} lists {}, which is not a number", allowed, t)),
                    },
                    _ => return Err(format!("{} has an entry without a value, a why and the files it is in", allowed)),
                }
            }
        }
        _ => return Err(format!("{} has no allowed list", allowed)),
    }
    let mut refused = 0;
    for path in sources.iter() {
        let source = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(_) => return Err(format!("couldn't read {}", path)),
        };
        for (line, text, v) in numbers_in_code(&source).iter() {
            let listed = allow.iter().any(|(x, files)| *x == *v && files.iter().any(|f| path.ends_with(f.as_str())));
            if (*v == v.floor() && v.abs() <= small) || listed {
                continue;
            }
            if data.iter().any(|x| *x == *v) {
                println!("  {}:{}: {} is a figure of the data files", path, line, text);
                refused += 1;
            }
        }
    }
    println!(
        "literals: {} numbers in {} data files, {} source files read, {} refused",
        data.len(),
        files.len(),
        sources.len(),
        refused
    );
    Ok(refused == 0)
}
