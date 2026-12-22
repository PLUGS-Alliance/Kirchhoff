//! The Kirchhoff Bench's circuit stations: each writes SPICE decks for a design, has a solver answer them, and judges
//! what it answered against limits read through a port. Ported from bench/deck.py, bench/judge.py and
//! bench/stations.py, which read the same data files, and found equal to them on the same answers (README.md).
//!
//! This crate reads and writes nothing. Its caller gives it the design, the facts (bench/circuit.json,
//! bench/family.json, bench/kinds.json, bench/board.json), the limits (the `Limits` port) and a solver (the
//! `solver::Solver` port).

pub mod deck;
pub mod design;
pub mod facts;
pub mod heat;
pub mod judge;
pub mod numpy;
pub mod pyfmt;
pub mod station;
pub mod stations;
mod verdict;

use json::Json;
use station::{finding, on, station as make_station, Finding, Num};
use solver::Solver;
use stations::{Bench, Fault};

/// The limits port: one limit in SI units by its key, and one of the Bench's tables, its values as written. A key
/// that the specification lacks is refused.
pub trait Limits {
    fn limit(&self, key: &str) -> Result<f64, String>;
    fn table(&self, key: &str) -> Result<Json, String>;
}

/// The stations' limits, as gates/'s Specification port asks for them (the control board's rules read three).
struct Gated<'a, L: Limits> {
    limits: &'a L,
}

impl<'a, L: Limits> gates::data::Limits for Gated<'a, L> {
    fn limit(&self, key: &str) -> Result<f64, String> {
        self.limits.limit(key)
    }
}

fn listed(only: &[String], name: &str) -> bool {
    for one in only {
        if one.as_str() == name {
            return true;
        }
    }
    false
}

fn trim_of(figures: &Json) -> Option<f64> {
    match figures.get("trim") {
        Some(found) => facts::number(found).ok(),
        None => None,
    }
}

fn with_seconds(found: Json, seconds: f64) -> Json {
    match found {
        Json::Object(mut fields) => {
            fields.push((String::from("seconds"), station::float(pyfmt::round_to(seconds, 1))));
            Json::Object(fields)
        }
        other => other,
    }
}

/// Runs the stations named in `only`, as bench/stations.py's `judge` does. A station that the design has no part for
/// is not run; one whose run ends with no answer fails, with what ngspice said. A fault of another kind ends the
/// whole run, as it ends Python's.
pub fn judge<S: Solver, L: Limits>(device: &Json, facts: &facts::Facts, limits: &L, solver: &mut S, only: &[String], workers: usize) -> Result<Json, String> {
    let design = design::Design::new(device, facts)?;
    let mut ran = Vec::new();
    let mut trim = 1.0;
    for name in facts.order()? {
        let name = name.as_str();
        if !listed(only, name) {
            continue;
        }
        let begun = std::time::Instant::now();
        let mut bench = Bench { design: &design, facts, limits, solver: &mut *solver, workers };
        let got: Result<Option<Json>, Fault> = match name {
            "loads" => stations::loads(&mut bench).map(|r| r.map(|r| r.json())),
            "surge" => stations::surge(&mut bench).map(|r| r.map(|r| r.json())),
            "closing" => stations::closing(&mut bench).map(|r| r.map(|r| r.json())),
            "weld" => stations::weld(&mut bench).map(|r| r.map(|r| r.json())),
            "sensing" => stations::sensing(&mut bench).map(|r| r.map(|r| r.json())),
            "unplugged" => stations::unplugged(&mut bench).map(|r| r.map(|r| r.json())),
            "small" => match gates::small::BoardFacts::from_json(&facts.board) {
                Ok(board) => match gates::small::small(&design.c, &board, &Gated { limits }) {
                    Ok(found) => Ok(Some(small_station(found).json())),
                    Err(why) => Err(stations::fault(why)),
                },
                Err(why) => Err(Fault::Crash(why)),
            },
            "broken" => stations::broken(&mut bench).map(|r| r.map(|r| r.json())),
            "noise" => stations::radio(&mut bench, trim).map(|r| r.map(|r| r.json())),
            _ => Err(Fault::Crash(format!("the circuit facts of the class: run.order names {}, a station this crate does not have", name))),
        };
        let found = match got {
            Ok(Some(found)) => found,
            Ok(None) => {
                let mut nothing = make_station(name, String::from("the design has no relay in both lines, so there is nothing to run"), Vec::new(), Vec::new());
                nothing.given = Some(String::from("not run"));
                nothing.json()
            }
            Err(Fault::Station(why)) => {
                let ended = finding(&on("device"), "runs that ended", 0.0, Num::Int(1), "run", false);
                make_station(name, format!("no answer: {}", why), vec![ended], Vec::new()).json()
            }
            Err(Fault::Crash(why)) => return Err(format!("{}: {}", name, why)),
        };
        if name == "loads" {
            if let Some(figures) = found.get("figures") {
                if let Some(t) = trim_of(figures) {
                    trim = t;
                }
            }
        }
        let seconds = begun.elapsed().as_secs_f64();
        ran.push(with_seconds(found, seconds));
    }
    let name = match device.get("name") {
        Some(Json::Text(t)) => Json::Text(t.clone()),
        _ => Json::Text(String::new()),
    };
    Ok(json::object(vec![("device", name), ("stations", Json::List(ran))]))
}

/// The stage's check, that bench/score.py adds to every hand-in: whether it fills and empties in each period.
pub fn stage<L: Limits>(device: &Json, facts: &facts::Facts, limits: &L) -> Result<Json, String> {
    let design = design::Design::new(device, facts)?;
    match stations::stage(&design, facts, limits) {
        Ok(found) => Ok(found.json()),
        Err(Fault::Station(why)) | Err(Fault::Crash(why)) => Err(why),
    }
}

/// The heat station from the loads' station among `stations`, as bench/score.py adds it after the others, with the rows
/// `[part, degrees, limit]` that the score's heat figure reads. `None` when the loads have no figures at full load.
pub fn heat<L: Limits>(device: &Json, facts: &facts::Facts, limits: &L, stations: &[Json]) -> Result<Option<(Json, Json)>, String> {
    let design = design::Design::new(device, facts)?;
    let mut loads = None;
    for one in stations {
        if let Some(Json::Text(name)) = one.get("station") {
            if name.as_str() == "loads" {
                loads = one.get("figures");
                break;
            }
        }
    }
    let Some(loads) = loads else {
        return Err(String::from("StopIteration: no loads station"));
    };
    match heat::heat(&design, facts, limits, loads)? {
        Some((found, rows)) => Ok(Some((found.json(), rows))),
        None => Ok(None),
    }
}

/// gates' small check as Python writes it. gates keeps each number as f64, and bench/small.py gives some limits as
/// whole numbers: each rule with no unit counts something or says yes or no, with a limit of `1`, `0`, `2` or a `sum`;
/// and the one rule in mT, a transformer's flux, rounds its limit with no places. Every other limit is a float, and
/// every value is, as `finding` makes it.
fn small_station(found: gates::stations::Station) -> station::Station {
    let mut findings = Vec::new();
    for f in found.findings {
        let whole = f.unit.is_empty() || f.unit.as_str() == "mT";
        let limit = if whole && f.limit.fract() == 0.0 && f.limit.abs() < 9.0e15 { Num::Int(f.limit as i64) } else { Num::Float(f.limit) };
        findings.push(Finding { on: f.on, what: f.what, value: f.value, limit, unit: f.unit, at_most: f.at_most, holds: f.holds });
    }
    make_station(found.name.as_str(), found.says, findings, Vec::new())
}
