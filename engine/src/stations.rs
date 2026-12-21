//! The stations' adapters: how each kind of station named in `engine/engine.json` is run, behind the ports.
//!
//! - `twin`: the twin's program, started on the composed device file; its findings file is the station's result.
//! - `python`: `bench/score.py --judge`, started once on the composed device file, for the stations that are not in Rattle
//!   yet. Its stations are handed out by name.
//! - `gates`: the Rattle crate gates/, in this process: the completeness and the ratings.
//!
//! Each gives a station as the Python Bench writes it, so the core collects them alike.

use crate::config::{need_text, number, Config};
use crate::ports::{refused, Clock, Programs, Refused, Specification, Store};
use crate::pyjson;
use json::Json;

/// A whole number of an adapter's block, which engine.json must give: a count of characters, say.
fn count(block: &Json, adapter: &str, key: &str) -> Result<usize, Refused> {
    match block.get(key).and_then(number) {
        Some(x) if x >= 0.0 && x <= 1.0e9 => Ok(x as usize),
        _ => refused(format!("engine.json's adapters.{}.{} is not a whole number", adapter, key)),
    }
}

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
    let keep = count(block, "twin", "keep_said")?;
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

/// What `bench/score.py --judge` gives for a composed device file: its completeness, its stations in order, the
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
    // The low line is the circuit stations' fact: bench/circuit.json's stations.stage.low_mains. Which net, pin and
    // type plays which part is the family's: bench/family.json, with the chip's reads in bench/circuit.json.
    let facts = parse_input(store, &need_text(config.adapter("circuit")?, &["circuit"])?)?;
    let roles = roles_of(store, config, &facts)?;
    let circuit = gates::circuit::Circuit::new(device, &kinds, &roles).map_err(Refused)?;
    let limits = AtProfile { spec, profile: String::from(profile) };
    let low_line = match crate::config::need(&facts, &["stations", "stage", "low_mains"]).ok().and_then(number) {
        Some(x) => x,
        None => return refused(String::from("bench/circuit.json has no number at stations.stage.low_mains")),
    };
    let whole = gates::complete::completeness(&circuit, &limits, &table, low_line).map_err(Refused)?;
    let ratings = gates::complete::ratings(&circuit, &limits, low_line).map_err(Refused)?;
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

/// The ratings check, as `bench/score.py`'s `judge` writes it: each steady current and voltage beside its sheet's
/// most, the most rounded to the digits that engine.json gives.
pub fn ratings_station(config: &Config, found: &Gates, says: &str) -> Result<Json, Refused> {
    let digits = match config.adapter("gates")?.get("ratings_round").and_then(number) {
        Some(x) if x >= 0.0 && x <= 15.0 => x as u32,
        _ => return refused(format!("{}: adapters.gates.ratings_round is not a number of digits", crate::config::FILE)),
    };
    let mut findings = Vec::new();
    for r in &found.ratings {
        let on = vec![format!("part:{}", r.part)];
        findings.push(gates::stations::finding(on, r.what.clone(), r.seen, pyjson::round(r.most, digits), r.unit.as_str(), true));
    }
    let station = gates::stations::Station { name: String::from("ratings"), says: String::from(says), findings };
    Ok(station.to_json())
}

impl<'a, P: Specification> circuit_stations::Limits for AtProfile<'a, P> {
    fn limit(&self, key: &str) -> Result<f64, String> {
        match self.spec.limit(key, Some(self.profile.as_str())) {
            Ok(value) => Ok(value),
            Err(Refused(why)) => Err(why),
        }
    }

    fn table(&self, key: &str) -> Result<Json, String> {
        match self.spec.table(key) {
            Ok(value) => Ok(value),
            Err(Refused(why)) => Err(why),
        }
    }
}

/// What the circuit stations give a hand-in: the stations by name, the weighted efficiency from the loads, and each
/// part's estimated temperature from the heat estimate.
pub struct Circuit {
    pub stations: Vec<Json>,
    pub efficiency: Option<f64>,
    pub temperatures: Vec<Json>,
}

/// The circuit stations of circuit_stations/, in this process, on the composed device: the stage, the ngspice stations
/// that `ids` names (each deck solved through the Solver port) and the heat estimate, as bench/score.py's `judge` ran
/// them. Their facts are the files that `adapters.circuit` names, read through the Store so the stamp names them.
pub fn circuit<S: Store, P: Specification, V: solver::Solver>(
    store: &mut S,
    config: &Config,
    spec: &P,
    profile: &str,
    device: &Json,
    ids: &[String],
    solver: &mut V,
    workers: u32,
) -> Result<Circuit, Refused> {
    let block = config.adapter("circuit")?;
    let facts = circuit_stations::facts::Facts::new(
        parse_input(store, &need_text(block, &["circuit"])?)?,
        parse_input(store, &need_text(block, &["family"])?)?,
        &parse_input(store, &need_text(block, &["kinds"])?)?,
        parse_input(store, &need_text(block, &["board"])?)?,
    )
    .map_err(Refused)?;
    let limits = AtProfile { spec, profile: String::from(profile) };
    let named = |id: &str| ids.iter().any(|one| one.as_str() == id);
    let mut stations = Vec::new();
    if named("stage") {
        stations.push(circuit_stations::stage(device, &facts, &limits).map_err(Refused)?);
    }
    let order = facts.order().map_err(Refused)?;
    let mut only = Vec::new();
    for id in ids {
        if order.contains(id) {
            only.push(id.clone());
        }
    }
    let judged = circuit_stations::judge(device, &facts, &limits, solver, &only, workers as usize).map_err(Refused)?;
    if let Some(Json::List(found)) = judged.get("stations") {
        stations.extend(found.iter().cloned());
    }
    let mut efficiency = None;
    for station in &stations {
        if matches!(station.get("station"), Some(Json::Text(name)) if name.as_str() == "loads") {
            efficiency = station.get("figures").and_then(|f| f.get("weighted_efficiency")).and_then(number);
        }
    }
    let mut temperatures = Vec::new();
    if named("heat") {
        if let Some((heat, rows)) = circuit_stations::heat(device, &facts, &limits, &stations).map_err(Refused)? {
            stations.push(heat);
            if let Json::List(rows) = rows {
                temperatures = rows;
            }
        }
    }
    Ok(Circuit { stations, efficiency, temperatures })
}

/// One part of a pattern of the twin's words: text as it is, or a number. `{n}` is a whole number, `{N}` one that is
/// kept, `{x}` a kept number that may have a point: the regular expressions `\d+`, `(\d+)` and `([\d.]+)`.
enum Piece {
    Text(String),
    Digits(bool),
    Decimal,
}

fn pieces(pattern: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = pattern;
    while !rest.is_empty() {
        let next = [("{n}", 0), ("{N}", 1), ("{x}", 2)].iter().filter_map(|(mark, which)| rest.find(mark).map(|at| (at, *which))).min_by_key(|(at, _)| *at);
        match next {
            Some((at, which)) => {
                if at > 0 {
                    out.push(Piece::Text(String::from(&rest[..at])));
                }
                out.push(match which {
                    0 => Piece::Digits(false),
                    1 => Piece::Digits(true),
                    _ => Piece::Decimal,
                });
                rest = &rest[at + 3..];
            }
            None => {
                out.push(Piece::Text(String::from(rest)));
                rest = "";
            }
        }
    }
    out
}

/// Matches the pieces from `at`, greedily and backing off as a regular expression does; the kept numbers' texts.
fn match_from(text: &[char], at: usize, pieces: &[Piece], kept: &mut Vec<String>) -> bool {
    let Some(first) = pieces.first() else {
        return true;
    };
    match first {
        Piece::Text(t) => {
            let want: Vec<char> = t.chars().collect();
            if at + want.len() > text.len() || text[at..at + want.len()] != want[..] {
                return false;
            }
            match_from(text, at + want.len(), &pieces[1..], kept)
        }
        Piece::Digits(keep) => numbers(text, at, false, *keep, &pieces[1..], kept),
        Piece::Decimal => numbers(text, at, true, true, &pieces[1..], kept),
    }
}

/// A run of digits (and points, for a decimal) from `at`, the longest first, then the rest of the pieces after it.
fn numbers(text: &[char], at: usize, decimal: bool, keep: bool, rest: &[Piece], kept: &mut Vec<String>) -> bool {
    let mut end = at;
    while end < text.len() && (text[end].is_ascii_digit() || (decimal && text[end] == '.')) {
        end += 1;
    }
    while end > at {
        let mark = kept.len();
        if keep {
            kept.push(text[at..end].iter().collect());
        }
        if match_from(text, end, rest, kept) {
            return true;
        }
        kept.truncate(mark);
        end -= 1;
    }
    false
}

/// `re.search(pattern, text)`: the kept numbers of the first place the pattern matches, or `None`.
fn search(pattern: &str, text: &str) -> Option<Vec<String>> {
    let pieces = pieces(pattern);
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at <= chars.len() {
        let mut kept = Vec::new();
        if match_from(&chars, at, &pieces, &mut kept) {
            return Some(kept);
        }
        at += 1;
    }
    None
}

fn texts_at(block: &Json, keys: &[&str]) -> Result<Vec<String>, Refused> {
    match crate::config::need(block, keys)? {
        Json::List(items) => {
            let mut out = Vec::new();
            for item in items {
                match item {
                    Json::Text(t) => out.push(t.clone()),
                    _ => return refused(format!("adapters.trip.{} holds a value that is no text", keys.join("."))),
                }
            }
            Ok(out)
        }
        _ => refused(format!("adapters.trip.{} is no list", keys.join("."))),
    }
}

/// Whether two JSON values are the same, as Python's `==` finds two nets' names.
fn same(a: &Json, b: &Json) -> bool {
    let (mut one, mut other) = (String::new(), String::new());
    a.write(&mut one);
    b.write(&mut other);
    one == other
}

fn pins_of(part: &Json) -> Vec<(String, Json)> {
    match part.get("pins") {
        Some(Json::Object(pins)) => pins.clone(),
        _ => Vec::new(),
    }
}

fn set_field(value: &mut Json, key: &str, to: Json) {
    if let Json::Object(fields) = value {
        pyjson::set(fields, key, to);
    }
}

/// Which net, pin and type of the device plays which part, for gates/: the family file that `adapters.circuit` names,
/// with the circuit stations' facts (bench/circuit.json) already read.
fn roles_of<S: Store>(store: &mut S, config: &Config, facts: &Json) -> Result<gates::roles::Roles, Refused> {
    let family = parse_input(store, &need_text(config.adapter("circuit")?, &["family"])?)?;
    gates::roles::Roles::from_json(&family, facts).map_err(Refused)
}

/// The hand-in's device as the twin's rig reads it, as bench/score.py's `told_to_the_twin` makes it: each catalogue
/// type keeps only the figures that the rig reads, with the hand-in as their source; a fuse in a line that is not the
/// main fuse is taken as a wire, since the rig finds the relay of the neutral by the terminal's own net; and a relay
/// drawn the other way round is turned so that its first contact pin is on the terminal's side.
pub fn told_to_the_twin(device: &Json, block: &Json, kinds: &gates::circuit::Kinds, roles: &gates::roles::Roles) -> Result<Json, Refused> {
    let mut device = device.clone();
    let models = crate::config::need(block, &["models"])?.clone();
    let cut = need_text(block, &["model_cut"])?;
    let source = need_text(block, &["model_source"])?;
    if let Json::Object(fields) = &mut device {
        for (key, types) in fields.iter_mut() {
            if key.as_str() != "types" {
                continue;
            }
            let Json::Object(types) = types else {
                continue;
            };
            for (_, kind) in types.iter_mut() {
                let wanted = kind.get("catalogue").is_some() || matches!(kind.get("part"), None | Some(Json::Null));
                if !wanted {
                    continue;
                }
                let Some(Json::Text(of)) = kind.get("kind") else {
                    return refused(String::from("KeyError: 'kind'"));
                };
                let mut model = Vec::new();
                if let Some(Json::Object(keep)) = models.get(of.as_str()) {
                    for (name, said) in keep {
                        let Json::Text(said) = said else {
                            continue;
                        };
                        let Some(Json::List(figure)) = kind.get("model").and_then(|m| m.get(said.as_str())) else {
                            return refused(format!("KeyError: '{}'", said));
                        };
                        let (Some(Json::Text(first)), Some(second)) = (figure.first(), figure.get(1)) else {
                            return refused(format!("the figure {} of a {} is not [amount, mark, ...]", said, of));
                        };
                        let amount = match first.find(cut.as_str()) {
                            Some(at) => String::from(&first[..at]),
                            None => first.clone(),
                        };
                        model.push((name.clone(), Json::List(vec![Json::Text(amount), second.clone(), Json::Text(source.clone())])));
                    }
                }
                set_field(kind, "model", Json::Object(model));
            }
        }
    }
    let circuit = gates::circuit::Circuit::new(&device, kinds, roles).map_err(Refused)?;
    let terminal_type = need_text(block, &["terminal_type"])?;
    let main_fuse = need_text(block, &["main_fuse_type"])?;
    let terminal_pins = texts_at(block, &["terminal_pins"])?;
    let relay_pins = texts_at(block, &["relay_pins"])?;
    if relay_pins.len() != 2 {
        return refused(String::from("adapters.trip.relay_pins names two pins"));
    }
    let mut parts = match device.get("parts") {
        Some(Json::Object(parts)) => parts.clone(),
        _ => return refused(String::from("KeyError: 'parts'")),
    };
    let Some((_, terminal)) = parts.iter().find(|(_, part)| matches!(part.get("type"), Some(Json::Text(t)) if *t == terminal_type)) else {
        return refused(String::from("StopIteration: no mains terminal"));
    };
    let mut mains = Vec::new();
    for pin in &terminal_pins {
        match terminal.get("pins").and_then(|p| p.get(pin.as_str())) {
            Some(net) => mains.push(net.clone()),
            None => return refused(format!("KeyError: '{}'", pin)),
        }
    }
    let mut paths = device.get("paths").cloned();
    for fuse in circuit.of(&["fuse"]) {
        let Some(part) = circuit.part(fuse.as_str()) else {
            return refused(format!("KeyError: '{}'", fuse));
        };
        let ends = part.ends().map_err(Refused)?;
        let as_json = |net: &gates::circuit::Net| match net {
            Some(name) => Json::Text(name.clone()),
            None => Json::Null,
        };
        let (a, b) = (as_json(&ends.0), as_json(&ends.1));
        for mine in &mains {
            let main = matches!(parts.iter().find(|(name, _)| *name == fuse).and_then(|(_, p)| p.get("type")), Some(Json::Text(t)) if *t == main_fuse);
            if (same(mine, &a) || same(mine, &b)) && !main {
                let gone = if same(&a, mine) { b.clone() } else { a.clone() };
                parts.retain(|(name, _)| *name != fuse);
                if let Some(Json::List(all)) = &mut paths {
                    all.retain(|path| !matches!(path.get("part"), Some(Json::Text(p)) if *p == fuse));
                } else if paths.is_none() {
                    paths = Some(Json::List(Vec::new()));
                }
                for (_, part) in parts.iter_mut() {
                    let mut pins = pins_of(part);
                    for (_, net) in pins.iter_mut() {
                        if same(net, &gone) {
                            *net = mine.clone();
                        }
                    }
                    set_field(part, "pins", Json::Object(pins));
                }
                break;
            }
        }
    }
    for relay in circuit.of(&["relay"]) {
        for (name, part) in parts.iter_mut() {
            if *name != relay {
                continue;
            }
            let mut pins = pins_of(part);
            let second = pins.iter().find(|(pin, _)| *pin == relay_pins[1]).map(|(_, net)| net.clone());
            if matches!(&second, Some(net) if mains.iter().any(|m| same(m, net))) {
                let first = pins.iter().find(|(pin, _)| *pin == relay_pins[0]).map(|(_, net)| net.clone()).unwrap_or(Json::Null);
                pyjson::set(&mut pins, relay_pins[0].as_str(), second.unwrap_or(Json::Null));
                pyjson::set(&mut pins, relay_pins[1].as_str(), first);
                set_field(part, "pins", Json::Object(pins));
            }
        }
    }
    set_field(&mut device, "parts", Json::Object(parts));
    if let Some(paths) = paths {
        set_field(&mut device, "paths", paths);
    }
    Ok(device)
}

/// The trip station's quick run for a hand-in, as bench/score.py's `trip` ran it: islands, bad mains and healthy mains,
/// with the program compiled and the parts' tolerances, on the device as `told_to_the_twin` writes it.
pub fn trip<W: Store + Programs, P: Specification>(world: &mut W, config: &Config, spec: &P, profile: &str, twin: &str, device: &Json, out: &str) -> Result<Json, Refused> {
    use circuit_stations::station::{finding, on, Num};
    let block = config.adapter("trip")?;
    let kinds_path = need_text(config.adapter("gates")?, &["kinds"])?;
    let kinds = gates::circuit::Kinds::from_json(&parse_input(world, &kinds_path)?).map_err(Refused)?;
    let facts = parse_input(world, &need_text(config.adapter("circuit")?, &["circuit"])?)?;
    let roles = roles_of(world, config, &facts)?;
    let told = told_to_the_twin(device, block, &kinds, &roles)?;
    let path = format!("{}/{}", out, need_text(block, &["device"])?);
    world.write(&path, pyjson::dumps(&told, None, false, true).as_bytes())?;
    let station = need_text(block, &["station"])?;
    let ran = world.run(twin, &[path.clone(), station, String::from(out)], None)?;
    let said = String::from(format!("{}{}", ran.stdout, ran.stderr).trim());
    let figures = match world.output(&format!("{}/{}", out, need_text(block, &["answer"])?)) {
        Some(bytes) => json::parse(&String::from_utf8(bytes).unwrap_or_default()).unwrap_or(Json::Object(Vec::new())),
        None => Json::Object(Vec::new()),
    };
    let limit = |key: &str| spec.limit(key, Some(profile));
    let words = |key: &str| need_text(block, &["findings", key]);
    let mut found = Vec::new();
    if let Some(n) = search(&need_text(block, &["counts"])?, &said) {
        let mut x = Vec::new();
        for one in &n {
            x.push(one.parse::<f64>().map_err(|_| Refused(format!("ValueError: could not convert string to float: '{}'", one)))?);
        }
        if x.len() != 7 {
            return refused(String::from("adapters.trip.counts keeps seven numbers"));
        }
        if x[5] == 0.0 {
            return refused(String::from("ZeroDivisionError: float division by zero"));
        }
        let island_ms = circuit_stations::pyfmt::fixed(limit("island")? * 1000.0, 0);
        found.push(finding(&on("device"), &words("islands")?.replace("{island_ms}", &island_ms), x[0], Num::Int(0), &format!("of {}", circuit_stations::pyfmt::fixed(x[1], 0)), true));
        found.push(finding(&on("device"), &words("bad")?, x[2], Num::Int(0), &format!("of {}", circuit_stations::pyfmt::fixed(x[3], 0)), true));
        found.push(finding(&on("device"), &words("healthy")?, pyjson::round(x[4] / x[5] * 100.0, 3), Num::Float(limit("nuisance")? * 100.0), "%", true));
        found.push(finding(&on("device"), &words("distortion")?, x[6], Num::Float(limit("distortion")? * 100.0), "%", true));
    }
    if let Some(n) = search(&need_text(block, &["longest"])?, &said) {
        let Some(first) = n.first() else {
            return refused(String::from("adapters.trip.longest keeps no number"));
        };
        let x = first.parse::<f64>().map_err(|_| Refused(format!("ValueError: could not convert string to float: '{}'", first)))?;
        found.push(finding(&on("device"), &words("longest")?, x, Num::Float(limit("island")? * 1000.0), "ms", true));
    }
    let holds = !found.is_empty() && found.iter().all(|f| f.holds);
    let ok = ran.code == 0 && holds;
    let keep = count(block, "trip", "keep_said")?;
    let under = count(block, "trip", "figures_under")?;
    let says = match said.lines().next() {
        Some(line) if !said.is_empty() => pyjson::first_chars(line, keep),
        _ => need_text(block, &["said_nothing"])?,
    };
    if found.is_empty() {
        found.push(finding(&on("device"), "runs that ended", 0.0, Num::Int(1), "run", false));
    }
    let mut judged = circuit_stations::station::station("trip", says, found, Vec::new());
    judged.given = Some(String::from(if ok { "pass" } else { "fail" }));
    let mut written = judged.json();
    let small = pyjson::dumps(&figures, None, false, true).chars().count() < under;
    set_field(&mut written, "figures", if small { figures } else { Json::Object(Vec::new()) });
    Ok(written)
}
