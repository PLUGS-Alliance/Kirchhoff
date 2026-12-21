//! The circuit stations from the command line: the adapter that reads the files, starts the solver and writes what
//! the `circuit_stations` crate finds. As `bench/stations.py` does, for a whole device file:
//!
//!     stations DEVICE.json OUT [--only loads,surge,...] [--workers 4] [--profile NAME] [--score]
//!              [--cache DIR] [--no-solve] [--root DIR]
//!
//! It writes OUT/stations.json: `{"device": ..., "stations": [...]}`. With `--score` the stage's check comes first and the
//! heat estimate's last, as bench/score.py puts them, with the estimate's rows as `temperatures`. The facts are bench/circuit.json, bench/family.json, bench/kinds.json and bench/board.json
//! under the root; the limits come through the pinned specification (`spec_pinned`), under the profile; the solver is
//! the one that engine/engine.json's `adapters.solver` names: ngspice in KiCad's image, run as tests/spice.py runs it.
//! With `--cache` each answer is kept by the sha256 of its deck, and with `--no-solve` a deck that is not there is a
//! run with no answer, so a rerun shows that the decks are the same bytes.

use circuit_stations::facts::Facts;
use circuit_stations::Limits;
use json::{parse, Json};
use solver::{Solver, Told};
use docker::{Cached, Docker};

fn read(path: &str) -> Result<Json, String> {
    let said = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    parse(said.as_str()).map_err(|why| format!("{}: {}", path, why))
}

fn text_at(value: &Json, keys: &[&str]) -> Result<String, String> {
    match circuit_stations::facts::path(value, keys)? {
        Json::Text(t) => Ok(t.clone()),
        _ => Err(format!("{} is no text", keys.join("."))),
    }
}

/// The limits port over the pinned specification, under one profile.
struct Pinned {
    spec: spec_core::Spec,
    profile: Option<String>,
}

impl Limits for Pinned {
    fn limit(&self, key: &str) -> Result<f64, String> {
        self.spec.limit(key, self.profile.as_deref()).map_err(|r| r.0)
    }

    fn table(&self, key: &str) -> Result<Json, String> {
        let table = self.spec.table(key).map_err(|r| r.0)?;
        match table.get("values") {
            Some(values) => Ok(values.clone()),
            None => Err(format!("the table {} has no values", key)),
        }
    }
}

/// Either solver: the cache over Docker, or Docker alone.
enum Either {
    Kept(Cached<Docker>),
    Plain(Docker),
}

impl Solver for Either {
    fn solve(&mut self, decks: &[(String, String)], workers: usize) -> Vec<Told> {
        match self {
            Either::Kept(s) => s.solve(decks, workers),
            Either::Plain(s) => s.solve(decks, workers),
        }
    }
}

struct Call {
    device: String,
    out: String,
    only: Vec<String>,
    workers: usize,
    profile: Option<String>,
    stage: bool,
    cache: Option<String>,
    solve: bool,
    root: Option<String>,
}

fn call(args: &[String]) -> Result<Call, String> {
    let mut plain = Vec::new();
    // No --only runs every station of bench/circuit.json's run.order, as bench/stations.py's default does.
    let only = Vec::new();
    let mut c = Call { device: String::new(), out: String::new(), only, workers: 4, profile: None, stage: false, cache: None, solve: true, root: None };
    let mut at = 0;
    while at < args.len() {
        let word = args[at].clone();
        let value = |at: usize| -> Result<String, String> {
            if at + 1 >= args.len() {
                return Err(format!("{} needs a value", word));
            }
            Ok(args[at + 1].clone())
        };
        match word.as_str() {
            "--only" => {
                let mut names = Vec::new();
                for name in value(at)?.split(',') {
                    names.push(String::from(name));
                }
                c.only = names;
                at += 1;
            }
            "--workers" => {
                c.workers = match value(at)?.parse::<usize>() {
                    Ok(n) => n,
                    Err(_) => return Err(String::from("--workers needs a number")),
                };
                at += 1;
            }
            "--profile" => {
                c.profile = Some(value(at)?);
                at += 1;
            }
            "--cache" => {
                c.cache = Some(value(at)?);
                at += 1;
            }
            "--root" => {
                c.root = Some(value(at)?);
                at += 1;
            }
            "--score" | "--stage" => c.stage = true,
            "--no-solve" => c.solve = false,
            _ => plain.push(word.clone()),
        }
        at += 1;
    }
    if plain.len() != 2 {
        return Err(String::from("usage: stations DEVICE.json OUT [--only a,b] [--workers N] [--profile NAME] [--score] [--cache DIR] [--no-solve] [--root DIR]"));
    }
    c.device = plain[0].clone();
    c.out = plain[1].clone();
    Ok(c)
}

fn whole(root: &str, path: &str) -> String {
    if path.starts_with('/') { String::from(path) } else { format!("{}/{}", root, path) }
}

fn run(c: &Call) -> Result<(), String> {
    let root = match &c.root {
        Some(r) => r.clone(),
        None => spec_pinned::root().map_err(|r| r.0)?,
    };
    let engine = read(whole(root.as_str(), "engine/engine.json").as_str())?;
    // The class of the device: its class file names the stations' facts, and its limits are read below.
    let class = classes::open(root.as_str(), Some(c.device.as_str()))?;
    let named = |key: &str| -> Result<String, String> { Ok(whole(root.as_str(), class.need(&format!("files.{}", key))?.as_str())) };
    let facts = Facts::new(read(named("circuit")?.as_str())?, read(named("family")?.as_str())?, &read(named("kinds")?.as_str())?, read(named("board")?.as_str())?)?;
    let limits = Pinned { spec: spec_pinned::load(root.as_str(), Some(class.name.as_str()), false).map_err(|r| r.0)?, profile: c.profile.clone() };
    let device = read(c.device.as_str())?;
    let out = if c.out.starts_with('/') { c.out.clone() } else { format!("{}/{}", std::env::current_dir().map_err(|_| String::from("no working folder"))?.to_str().unwrap_or("."), c.out) };
    let folder = match &c.cache {
        Some(cache) => cache.clone(),
        None => format!("{}/decks", out),
    };
    let docker = Docker {
        image: text_at(&engine, &["adapters", "solver", "image"])?,
        code: whole(root.as_str(), text_at(&engine, &["adapters", "solver", "code"])?.as_str()),
        inside: text_at(&engine, &["adapters", "solver", "inside"])?,
        folder: folder.clone(),
    };
    let mut solver = match &c.cache {
        Some(_) => Either::Kept(Cached::new(docker, folder.as_str(), c.solve)),
        None => Either::Plain(docker),
    };
    let only = if c.only.is_empty() { facts.order()? } else { c.only.clone() };
    let mut found = circuit_stations::judge(&device, &facts, &limits, &mut solver, &only, c.workers)?;
    if c.stage {
        let stage = circuit_stations::stage(&device, &facts, &limits)?;
        let mut temperatures = Json::Null;
        if let Json::Object(fields) = &mut found {
            for field in fields.iter_mut() {
                if field.0.as_str() == "stations" {
                    if let Json::List(stations) = &mut field.1 {
                        stations.insert(0, stage.clone());
                        if let Some((heat, rows)) = circuit_stations::heat(&device, &facts, &limits, stations)? {
                            stations.push(heat);
                            temperatures = rows;
                        }
                    }
                }
            }
            fields.push((String::from("temperatures"), temperatures));
        }
    }
    if let Either::Kept(kept) = &solver {
        if !kept.missed.is_empty() {
            eprintln!("{} decks were not in the cache: {}", kept.missed.len(), kept.missed.join(", "));
        }
    }
    std::fs::create_dir_all(out.as_str()).map_err(|_| format!("couldn't make {}", out))?;
    let mut text = String::new();
    found.write(&mut text);
    text.push('\n');
    std::fs::write(format!("{}/stations.json", out).as_str(), text.as_bytes()).map_err(|_| format!("couldn't write {}/stations.json", out))?;
    if let Some(Json::List(stations)) = found.get("stations") {
        for station in stations {
            let field = |key: &str| -> String {
                match station.get(key) {
                    Some(Json::Text(t)) => t.clone(),
                    _ => String::new(),
                }
            };
            println!("{:10} {:8} {}", field("station"), field("verdict"), field("says"));
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let c = match call(&args[1..]) {
        Ok(c) => c,
        Err(why) => {
            eprintln!("stations: {}", why);
            std::process::exit(2);
        }
    };
    if let Err(why) = run(&c) {
        eprintln!("stations: {}", why);
        std::process::exit(1);
    }
}
