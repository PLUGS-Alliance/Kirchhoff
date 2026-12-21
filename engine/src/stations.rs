//! The stations' adapters: how each kind of station named in `engine/engine.json` is run, behind the ports.
//!
//! - `twin`: the twin's program, started on the composed device file; its findings file is the station's result.
//! - `python`: `bench/score.py --judge`, started once on the composed device file, for the rooms that are not in Rattle
//!   yet. Its rooms are handed out by name.
//! - `gates`: the Rattle crate gates/, in this process: the completeness and the ratings.
//!
//! Each gives a room as the Python Bench writes it, so the core collects them alike.

use crate::config::{need_text, number, Config};
use crate::ports::{refused, Clock, Programs, Refused, Specification, Store};
use crate::pyjson;
use json::Json;

/// What `bench/grade.py`'s `twin_station` gives: the twin's findings for one station, or `not run` with what it said.
pub fn twin<W: Store + Programs + Clock>(
    world: &mut W,
    config: &Config,
    program: &str,
    station: &str,
    device: &str,
    out: &str,
) -> Result<Json, Refused> {
    let block = config.adapter("twin")?;
    let ends_at = need_text(block, &["base_ends_at"])?;
    let answer = need_text(block, &["answer"])?;
    let keep = match block.get("keep_said").and_then(number) {
        Some(x) if x >= 0.0 => x as usize,
        _ => 400,
    };
    let words = vec![String::from(device), String::from(station), String::from(out)];
    let begun = world.seconds();
    let ran = world.run(program, &words, None)?;
    let base = match station.find(ends_at.as_str()) {
        Some(at) => &station[..at],
        None => station,
    };
    let found = format!("{}/{}", out, answer.replace("{base}", base));
    let mut got = match world.output(&found) {
        Some(bytes) => match json::parse(&String::from_utf8(bytes).unwrap_or_default()) {
            Ok(Json::Object(fields)) => fields,
            _ => return refused(format!("{} is not a JSON object", found)),
        },
        None => {
            let said = if ran.stderr.is_empty() { &ran.stdout } else { &ran.stderr };
            vec![
                (String::from("verdict"), Json::Text(String::from("not run"))),
                (String::from("says"), Json::Text(pyjson::last_chars(said, keep))),
                (String::from("findings"), Json::List(Vec::new())),
            ]
        }
    };
    pyjson::set(&mut got, "station", Json::Text(String::from(station)));
    pyjson::set(&mut got, "exit", Json::Number(format!("{}", ran.code)));
    let took = world.seconds() - begun;
    pyjson::set(&mut got, "seconds", pyjson::float(pyjson::round(took, 1)));
    Ok(Json::Object(got))
}

/// What `bench/score.py --judge` gives for a composed device file: its completeness, its rooms in order, the
/// weighted efficiency and each part's estimated temperature. It is started once a grade.
pub fn python<W: Store + Programs>(
    world: &mut W,
    config: &Config,
    device: &str,
    out: &str,
    twin: &str,
    workers: u32,
    profile: &str,
) -> Result<(Json, String), Refused> {
    let block = config.adapter("python")?;
    let program = need_text(block, &["program"])?;
    let answer = need_text(block, &["answer"])?;
    let mut words = Vec::new();
    if let Some(Json::List(items)) = block.get("arguments") {
        for item in items {
            if let Json::Text(word) = item {
                words.push(
                    word.replace("{device}", device)
                        .replace("{out}", out)
                        .replace("{twin}", twin)
                        .replace("{workers}", &format!("{}", workers))
                        .replace("{profile}", profile),
                );
            }
        }
    }
    let ran = world.run(&program, &words, None)?;
    let found = format!("{}/{}", out, answer);
    let said = format!("{}{}", ran.stdout, ran.stderr);
    if ran.code != 0 {
        return refused(format!("{} {} ended with {}: {}", program, words.join(" "), ran.code, pyjson::last_chars(&said, 400)));
    }
    match world.output(&found) {
        Some(bytes) => match json::parse(&String::from_utf8(bytes).unwrap_or_default()) {
            Ok(judged) => Ok((judged, ran.stdout)),
            Err(fault) => refused(format!("{}: {}", found, fault)),
        },
        None => refused(format!("{} wrote no {}", program, found)),
    }
}

/// The Specification port under one profile, as gates/ asks for a limit.
pub struct AtProfile<'a, P: Specification> {
    pub spec: &'a P,
    pub profile: String,
}

impl<'a, P: Specification> gates::data::Limits for AtProfile<'a, P> {
    fn limit(&self, key: &str) -> Result<f64, String> {
        match self.spec.limit(key, Some(self.profile.as_str())) {
            Ok(value) => Ok(value),
            Err(Refused(why)) => Err(why),
        }
    }
}

fn parse_input<S: Store>(store: &mut S, path: &str) -> Result<Json, Refused> {
    let bytes = store.input(path)?;
    match json::parse(&String::from_utf8(bytes).unwrap_or_default()) {
        Ok(value) => Ok(value),
        Err(fault) => refused(format!("{}: {}", path, fault)),
    }
}

/// gates/ on one composed device: the circuit, the completeness and the ratings, in this process.
pub struct Gates {
    pub whole: Json,
    pub share: f64,
    pub fails: Vec<String>,
    pub ratings: Vec<gates::complete::Rating>,
}

pub fn gates_of<S: Store, P: Specification>(
    store: &mut S,
    config: &Config,
    spec: &P,
    profile: &str,
    device: &Json,
) -> Result<Gates, Refused> {
    let block = config.adapter("gates")?;
    let kinds = parse_input(store, &need_text(block, &["kinds"])?)?;
    let functions = parse_input(store, &need_text(block, &["functions"])?)?;
    let kinds = gates::circuit::Kinds::from_json(&kinds).map_err(Refused)?;
    let table = gates::complete::Functions::from_json(&functions).map_err(Refused)?;
    let circuit = gates::circuit::Circuit::new(device, &kinds).map_err(Refused)?;
    let limits = AtProfile { spec, profile: String::from(profile) };
    let whole = gates::complete::completeness(&circuit, &limits, &table).map_err(Refused)?;
    let ratings = gates::complete::ratings(&circuit, &limits).map_err(Refused)?;
    let mut written = gates::output::completeness(&whole, &ratings);
    let as_written = weights_as_written(&functions)?;
    if let Json::Object(fields) = &mut written {
        for (key, rows) in fields.iter_mut() {
            if key.as_str() == "functions" || key.as_str() == "missing" {
                rewrite_weights(rows, &as_written)?;
            }
        }
    }
    Ok(Gates { share: whole.share, fails: whole.fails(), whole: written, ratings })
}

/// Each weight of the function table as the file writes it. Python keeps a weight of 3 as 3, where gates/ holds it
/// as a number and writes 3.0; the engine writes it back as the file has it.
fn weights_as_written(functions: &Json) -> Result<Vec<(f64, Json)>, Refused> {
    let mut out: Vec<(f64, Json)> = Vec::new();
    if let Some(Json::Object(rows)) = functions.get("functions") {
        for (_, row) in rows {
            let Some(written) = row.get("weight") else {
                continue;
            };
            let Some(value) = number(written) else {
                continue;
            };
            let mut known = false;
            for (seen, how) in &out {
                if *seen == value {
                    known = true;
                    let (mut one, mut other) = (String::new(), String::new());
                    how.write(&mut one);
                    written.write(&mut other);
                    if one != other {
                        return refused(format!("the function table writes the weight {} two ways", pyjson::general(value)));
                    }
                }
            }
            if !known {
                out.push((value, written.clone()));
            }
        }
    }
    Ok(out)
}

fn rewrite_weights(rows: &mut Json, as_written: &[(f64, Json)]) -> Result<(), Refused> {
    let Json::List(rows) = rows else {
        return Ok(());
    };
    for row in rows.iter_mut() {
        let Json::Object(fields) = row else {
            continue;
        };
        for (key, value) in fields.iter_mut() {
            if key.as_str() != "weight" {
                continue;
            }
            let Some(x) = number(value) else {
                continue;
            };
            for (seen, how) in as_written {
                if *seen == x {
                    *value = how.clone();
                }
            }
        }
    }
    Ok(())
}

/// The ratings room, as `bench/score.py`'s `judge` writes it: each steady current and voltage beside its sheet's
/// most, the most rounded to the digits that engine.json gives.
pub fn ratings_room(config: &Config, found: &Gates, says: &str) -> Result<Json, Refused> {
    let digits = match config.adapter("gates")?.get("ratings_round").and_then(number) {
        Some(x) if x >= 0.0 && x <= 15.0 => x as u32,
        _ => return refused(format!("{}: adapters.gates.ratings_round is not a number of digits", crate::config::FILE)),
    };
    let mut findings = Vec::new();
    for r in &found.ratings {
        let on = vec![format!("part:{}", r.part)];
        findings.push(gates::rooms::finding(on, r.what.clone(), r.seen, pyjson::round(r.most, digits), r.unit.as_str(), true));
    }
    let room = gates::rooms::Room { name: String::from("ratings"), says: String::from(says), findings };
    Ok(room.to_json())
}
