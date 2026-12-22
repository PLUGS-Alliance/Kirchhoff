//! `grade(design, specification, profile) -> stamped result`: the core of the engine.
//!
//! It reads the design through the Store, tells a whole device file from a hand-in, builds a hand-in through the
//! Builder (the family's builder), composes the device with the profile through the Specification port, runs the
//! stations that `engine/engine.json` names for its kind, collects what they find, scores a hand-in, stamps the result
//! and writes OUT/grade.json. It is `bench/grade.py`'s `grade`, and with a hand-in `bench/score.py`'s `score`, and
//! writes what they write.

use crate::config::{self, need, need_number, need_text, Config, Station};
use crate::ports::{refused, Builder, Clock, Programs, Refused, Solver, Specification, Store, Tell};
use crate::pyjson::{self, float, round, set};
use crate::score;
use crate::stamp;
use crate::stations;
use json::Json;

/// What a grade is asked to do.
pub struct Ask {
    /// The design: a hand-in or a whole device file.
    pub design: String,
    /// The folder for what the grade writes.
    pub out: String,
    pub profile: Option<String>,
    /// A reference's kept score, whose figures a hand-in's are set beside. Without one, its own.
    pub reference: Option<String>,
    /// The device stations to run, in place of the engine's list.
    pub stations: Option<Vec<String>>,
    /// The twin's program.
    pub twin: String,
    /// How many simulations the circuit stations may run at once.
    pub workers: u32,
}

/// The engine's own facts and the file of the design's class, read through the Store so the stamp names them. The class
/// is the one that the Specification port loaded for the design (`spec.class()`).
pub fn config<S: Store>(store: &mut S, class: &str) -> Result<Config, Refused> {
    let raw = parse(store, config::FILE)?;
    let named = classes::path(class);
    if !store.exists(&named) {
        return refused(format!("no file for the {} class at {}", class, named));
    }
    let class = classes::Class::new(class, parse(store, &named)?).map_err(Refused)?;
    Config::read(raw, class)
}

/// An input, parsed as JSON.
pub fn parse<S: Store>(store: &mut S, path: &str) -> Result<Json, Refused> {
    let bytes = store.input(path)?;
    let Ok(text) = String::from_utf8(bytes) else {
        return refused(format!("{} is not UTF-8", path));
    };
    match json::parse(&text) {
        Ok(value) => Ok(value),
        Err(fault) => refused(format!("{}: {}", path, fault)),
    }
}

/// `kind`: a device file says its types and nets; a hand-in names parts and the control numbers alone.
pub fn kind(config: &Config, design: &Json) -> &'static str {
    let Json::Object(_) = design else {
        return "hand-in";
    };
    for key in &config.device_has {
        if design.get(key).is_none() {
            return "hand-in";
        }
    }
    "device"
}

fn text(value: &str) -> Json {
    Json::Text(String::from(value))
}

fn texts(list: &[String]) -> Json {
    let mut out = Vec::new();
    for one in list {
        out.push(text(one));
    }
    Json::List(out)
}

fn field_text(value: &Json, key: &str) -> String {
    match value.get(key) {
        Some(Json::Text(said)) => said.clone(),
        _ => String::new(),
    }
}

fn write_json<S: Store>(store: &mut S, path: &str, value: &Json, indent: usize, ascii: bool, newline: bool) -> Result<(), Refused> {
    let mut written = pyjson::dumps(value, Some(indent), false, ascii);
    if newline {
        written.push('\n');
    }
    store.write(path, written.as_bytes())
}

/// Grades one design, writes OUT/grade.json, and returns the stamped result.
pub fn grade<W, P, B, V>(world: &mut W, spec: &P, builder: &mut B, solver: &mut V, config: &Config, ask: &Ask) -> Result<Json, Refused>
where
    W: Store + Programs + Clock + Tell,
    P: Specification,
    B: Builder,
    V: Solver,
{
    stamp::one_class(spec, config)?;
    let design = parse(world, &ask.design)?;
    let profile = spec.profile_name(ask.profile.as_deref())?;
    let begun = world.seconds();
    world.tell(&format!("graded against {}, profile {} ({})", spec.line(), profile, spec.checked()));
    let kind = kind(config, &design);
    // The keys of bench/score.py's own file: what the hand-in's score holds, before the grade adds its kind.
    let mut score_keys = Vec::new();
    let mut result = if kind == "hand-in" {
        let mut got = hand_in(world, spec, builder, solver, config, ask, &design, &profile)?;
        // As bench/score.py: the specification and the stamp come last, and are filled in when the stamp is sealed.
        set(&mut got, "specification", Json::Null);
        set(&mut got, "stamp", Json::Null);
        for (key, _) in &got {
            score_keys.push(key.clone());
        }
        set(&mut got, "kind", text("hand-in"));
        got
    } else {
        device(world, spec, config, ask, &design, &profile)?
    };
    set(&mut result, "seconds", float(round(world.seconds() - begun, 1)));
    let sealed = stamp::make(world, spec, config, &profile, kind)?;
    stamp::stamped(&mut result, spec, &profile, &sealed);
    if kind == "hand-in" {
        let mut kept = Vec::new();
        for (key, value) in &result {
            if score_keys.contains(key) {
                kept.push((key.clone(), value.clone()));
            }
        }
        write_json(world, &format!("{}/score.json", ask.out), &Json::Object(kept), 1, true, true)?;
    }
    let whole = Json::Object(result);
    write_json(world, &format!("{}/grade.json", ask.out), &whole, 1, false, true)?;
    Ok(whole)
}

/// A hand-in's score, as bench/score.py's command line made it, which this took the place of: what `grade` does for a
/// hand-in, without the line that names the specification and without OUT/grade.json. It writes OUT/score.json and
/// gives what it holds. A whole device file is refused: `grade` takes it.
pub fn score<W, P, B, V>(world: &mut W, spec: &P, builder: &mut B, solver: &mut V, config: &Config, ask: &Ask) -> Result<Json, Refused>
where
    W: Store + Programs + Clock + Tell,
    P: Specification,
    B: Builder,
    V: Solver,
{
    stamp::one_class(spec, config)?;
    let design = parse(world, &ask.design)?;
    if kind(config, &design) != "hand-in" {
        return refused(format!("{} is a whole device file; score takes a hand-in, and grade takes both", ask.design));
    }
    let profile = spec.profile_name(ask.profile.as_deref())?;
    let mut got = hand_in(world, spec, builder, solver, config, ask, &design, &profile)?;
    // As bench/score.py: the specification and the stamp come last.
    set(&mut got, "specification", Json::Null);
    set(&mut got, "stamp", Json::Null);
    let mut keys = Vec::new();
    for (key, _) in &got {
        keys.push(key.clone());
    }
    let sealed = stamp::make(world, spec, config, &profile, "hand-in")?;
    stamp::stamped(&mut got, spec, &profile, &sealed);
    let mut kept = Vec::new();
    for (key, value) in &got {
        if keys.contains(key) {
            kept.push((key.clone(), value.clone()));
        }
    }
    let kept = Json::Object(kept);
    write_json(world, &format!("{}/score.json", ask.out), &kept, 1, true, true)?;
    Ok(kept)
}

/// A whole device file: the twin's stations, each on the design composed with the profile.
fn device<W, P>(world: &mut W, spec: &P, config: &Config, ask: &Ask, design: &Json, profile: &str) -> Result<Vec<(String, Json)>, Refused>
where
    W: Store + Programs + Clock + Tell,
    P: Specification,
{
    let composed = spec.compose(design, Some(profile))?;
    let path = format!("{}/device.json", ask.out);
    let mut written = spec_core::python::dumps(&composed);
    written.push('\n');
    world.write(&path, written.as_bytes())?;
    if config.device_by.as_str() != "twin" {
        return refused(format!("{} names the adapter {} for a device; this engine has twin", classes::path(&config.class.name), config.device_by));
    }
    let run = match &ask.stations {
        Some(named) => named.clone(),
        None => config.device_run.clone(),
    };
    let mut found = Vec::new();
    for station in &run {
        let got = stations::twin(world, config, &ask.twin, station, &path, &ask.out)?;
        let verdict = field_text(&got, "verdict");
        let says = field_text(&got, "says");
        world.tell(&format!("{} {} {}", pyjson::left(station, 14), pyjson::left(&verdict, 8), pyjson::first_chars(&says, 120)));
        found.push(got);
    }
    let mut passed = 0;
    let mut failed = Vec::new();
    let mut not_run = Vec::new();
    let mut ran = 0;
    for got in &found {
        let verdict = field_text(got, "verdict");
        let station = field_text(got, "station");
        if verdict.as_str() == "not run" {
            not_run.push(station);
            continue;
        }
        ran += 1;
        if verdict.as_str() == "pass" {
            passed += 1;
        } else if verdict.as_str() == "fail" {
            failed.push(station);
        }
    }
    let whole = ran > 0 && passed == ran && ran == found.len();
    let name = match design.get("name") {
        Some(name) => name.clone(),
        None => Json::Null,
    };
    Ok(vec![
        (String::from("name"), name),
        (String::from("kind"), text("device")),
        (String::from("stations"), Json::List(found)),
        (String::from("passed"), Json::Number(format!("{}", passed))),
        (String::from("failed"), texts(&failed)),
        (String::from("not_run"), texts(&not_run)),
        (String::from("verdict"), text(if whole { "pass" } else { "fail" })),
    ])
}

fn station_named<'a>(stations: &'a [Json], id: &str) -> Option<&'a Json> {
    for station in stations {
        if field_text(station, "station").as_str() == id {
            return Some(station);
        }
    }
    None
}

fn number(value: Option<&Json>) -> Option<f64> {
    value.and_then(config::number)
}

/// A hand-in: built, composed, judged by the stations its run names, and scored beside the reference.
#[allow(clippy::too_many_arguments)]
fn hand_in<W, P, B, V>(world: &mut W, spec: &P, builder: &mut B, solver: &mut V, config: &Config, ask: &Ask, design: &Json, profile: &str) -> Result<Vec<(String, Json)>, Refused>
where
    W: Store + Programs + Clock + Tell,
    P: Specification,
    B: Builder,
    V: Solver,
{
    let name = match design {
        Json::Object(_) => match design.get("name") {
            Some(name) => name.clone(),
            None => Json::Null,
        },
        _ => Json::Null,
    };
    if !config.class.has("stations.hand-in") {
        return refused(format!("the {} class takes no hand-in: {} names no stations for one", config.class.name, classes::path(&config.class.name)));
    }
    let mut result = vec![(String::from("name"), name), (String::from("bench_version"), Json::Number(format!("{}", config.version)))];
    let begun = world.seconds();
    let mut device = match builder.build(design)? {
        Ok(device) => device,
        Err(faults) => {
            world.tell(&format!("it cannot be built:\n  {}", faults.join("\n  ")));
            set(&mut result, "built", Json::Bool(false));
            set(&mut result, "faults", texts(&faults));
            set(&mut result, "score", float(0.0));
            set(&mut result, "ranked", Json::Bool(false));
            set(&mut result, "progress", float(0.0));
            set(&mut result, "why", text("it cannot be built"));
            return Ok(result);
        }
    };
    // The design says what it is; the limits that it is judged by come from the specification, under one profile.
    if let Json::Object(fields) = &mut device {
        fields.retain(|(key, _)| key.as_str() != "rules");
    }
    let composed = spec.compose(&device, Some(profile))?;
    let path = format!("{}/device.json", ask.out);
    write_json(world, &path, &composed, 1, true, false)?;

    let gates = stations::gates_of(world, config, spec, profile, &composed)?;
    let mut said = format!("completeness {:.0}%", gates.share * 100.0);
    if let Some(Json::List(missing)) = gates.whole.get("missing") {
        for row in missing {
            let must = matches!(row.get("must"), Some(Json::Bool(true)));
            said.push_str(&format!("\n    {}{}: {}", if must { "MUST " } else { "" }, field_text(row, "function"), field_text(row, "wrong")));
        }
    }
    if config.completeness_by.as_str() != "gates" {
        return refused(format!("{} names the adapter {} for completeness; this engine has gates", classes::path(&config.class.name), config.completeness_by));
    }
    world.tell(&said);

    let mut circuit: Option<stations::Circuit> = None;
    let mut found: Vec<Json> = Vec::new();
    for step in &config.hand_in_run {
        match step.by.as_str() {
            "gates" => {
                let station = stations::ratings_station(config, &gates, &step.says)?;
                tell_station(world, &station, false);
                found.push(station);
            }
            "circuit" => {
                if circuit.is_none() {
                    let mut ids = Vec::new();
                    for one in &config.hand_in_run {
                        if one.by.as_str() == "circuit" {
                            ids.push(one.id.clone());
                        }
                    }
                    circuit = Some(stations::circuit(world, config, spec, profile, &composed, &ids, solver, ask.workers)?);
                }
                if let Some(got) = &circuit {
                    if let Some(station) = station_named(&got.stations, &step.id) {
                        tell_station(world, station, true);
                        found.push(station.clone());
                    }
                }
            }
            "trip" => {
                let station = stations::trip(world, config, spec, profile, &ask.twin, &composed, &ask.out)?;
                tell_station(world, &station, false);
                found.push(station);
            }
            other => return refused(unknown(step, other)),
        }
    }
    // The weighted efficiency and the temperatures, from the circuit stations.
    let (efficiency, temperatures) = match circuit {
        Some(got) => (got.efficiency, got.temperatures),
        None => (None, Vec::new()),
    };

    // The figures, in bench/score.py's order.
    let score_block = config.score()?;
    let floor = need_number(score_block, &["floor"])?;
    let hot_air = spec.limit(&need_text(score_block, &["hot_air"])?, Some(profile))?;
    let mut figures: Vec<(String, f64)> = Vec::new();
    if !temperatures.is_empty() {
        let mut least: Option<f64> = None;
        for row in &temperatures {
            let Json::List(cells) = row else {
                return refused(String::from("a temperature that is not [part, degC, limit]"));
            };
            let (Some(t), Some(limit)) = (number(cells.get(1)), number(cells.get(2))) else {
                return refused(String::from("a temperature that is not [part, degC, limit]"));
            };
            let headroom = (limit - t) / (limit - hot_air);
            least = Some(match least {
                None => headroom,
                Some(so_far) => if headroom < so_far { headroom } else { so_far },
            });
        }
        let least = least.unwrap_or(floor);
        figures.push((String::from("heat"), if least > floor { least } else { floor }));
        match efficiency {
            Some(e) => figures.push((String::from("loss"), 1.0 - e)),
            None => return refused(String::from("the loads station gave temperatures but no weighted efficiency")),
        }
    }
    let (share, least) = score::least_margin(config, &found)?;
    figures.push((String::from("margin"), if share > floor { share } else { floor }));
    let family_path = config.file("family")?;
    let family = parse(world, &family_path)?;
    let catalogue_path = config.file("catalogue")?;
    let catalogue_key = need_text(config.adapter("family")?, &["catalogue_key"])?;
    let catalogue = parse(world, &catalogue_path)?;
    let offer = match catalogue.get(&catalogue_key) {
        Some(offer) => offer.clone(),
        None => return refused(format!("{} has no {}", catalogue_path, catalogue_key)),
    };
    let (price, mass) = score::bill(config, &composed, &offer, &family)?;
    figures.push((String::from("price"), price));
    figures.push((String::from("mass"), mass));

    let mut failed = Vec::new();
    let mut skipped = Vec::new();
    let mut ran = 0usize;
    for station in &found {
        let verdict = field_text(station, "verdict");
        if verdict.as_str() == "not run" {
            skipped.push(field_text(station, "station"));
            continue;
        }
        ran += 1;
        if verdict.as_str() == "fail" {
            failed.push(field_text(station, "station"));
        }
    }
    let passed = (ran - failed.len()) as f64 / (ran + skipped.len()) as f64;
    let weights_path = config.weights.clone();
    let weights_file = parse(world, &weights_path)?;
    let weights = score::weights(config, &weights_file)?;
    let base = match &ask.reference {
        Some(reference) => {
            let kept = parse(world, reference)?;
            let mut base = Vec::new();
            if let Some(Json::Object(fields)) = kept.get("figures") {
                for (key, value) in fields {
                    if let Some(x) = config::number(value) {
                        base.push((key.clone(), x));
                    }
                }
            }
            base
        }
        None => figures.clone(),
    };
    let mut every = true;
    for (key, _) in &weights {
        if gates::score::look(&figures, key).is_none() {
            every = false;
        }
    }
    let (ratios, index) = if every {
        match score::against(config, &figures, &base, &weights)? {
            Some((ratios, index)) => (ratios, Some(index)),
            None => return refused(String::from("the reference lacks a figure that the weights name")),
        }
    } else {
        (Vec::new(), None)
    };
    let ranked = failed.is_empty() && gates.fails.is_empty() && index.is_some();
    let digits = need(score_block, &["digits"])?;
    let places = |key: &str| -> Result<u32, Refused> {
        match digits.get(key).and_then(config::number) {
            Some(x) if x >= 0.0 && x <= 15.0 => Ok(x as u32),
            _ => refused(format!("{}: score.digits.{} is not a number of digits", config::FILE, key)),
        }
    };
    // gates/'s score: safety x index, rounded to score.digits.score places, if the gate holds; else 0 (its decision is proved).
    let the_score = match index {
        Some(index) => gates::score::score(ranked, gates.safety, index, places("score")?),
        None => 0.0,
    };
    let mut figures_json = Vec::new();
    for (key, value) in &figures {
        figures_json.push((key.clone(), float(round(*value, places("figures")?))));
    }
    let figures_json_said = figures_json.clone();
    let mut ratios_json = Vec::new();
    for (key, value) in &ratios {
        ratios_json.push((key.clone(), float(round(*value, places("ratios")?))));
    }
    let mut missing = Vec::new();
    if let Some(Json::List(rows)) = gates.whole.get("missing") {
        for row in rows {
            let mut kept = Vec::new();
            for key in ["function", "must", "in_score", "why", "wrong"] {
                kept.push((String::from(key), match row.get(key) {
                    Some(value) => value.clone(),
                    None => Json::Null,
                }));
            }
            missing.push(Json::Object(kept));
        }
    }
    set(&mut result, "built", Json::Bool(true));
    set(&mut result, "ranked", Json::Bool(ranked));
    set(&mut result, "score", float(the_score));
    // How far a design has come: the share of its stations that pass. A diagnostic, and no part of the score.
    set(&mut result, "progress", float(round(passed, places("progress")?)));
    set(&mut result, "completeness", float(gates.share));
    set(&mut result, "safety", float(gates.safety));
    set(&mut result, "index", match index {
        Some(index) if index != 0.0 => float(round(index, places("index")?)),
        _ => Json::Null,
    });
    set(&mut result, "failed_stations", texts(&failed));
    set(&mut result, "not_run", texts(&skipped));
    set(&mut result, "missing_musts", texts(&gates.fails));
    set(&mut result, "figures", Json::Object(figures_json));
    set(&mut result, "ratios", Json::Object(ratios_json));
    set(&mut result, "least_margin", Json::Text(least));
    set(&mut result, "missing", Json::List(missing));
    set(&mut result, "functions", match gates.whole.get("functions") {
        Some(functions) => functions.clone(),
        None => Json::List(Vec::new()),
    });
    set(&mut result, "stations", Json::List(found));
    let seconds = round(world.seconds() - begun, places("seconds")?);
    set(&mut result, "seconds", float(seconds));
    // The line bench/score.py printed last.
    let index_said = match index {
        None => String::from("None"),
        Some(x) if x == 0.0 => spec_core::python::float_repr(x),
        Some(x) => spec_core::python::float_repr(round(x, 3)),
    };
    let progress = round(passed, places("progress")?);
    world.tell(&format!(
        "Bench version {}: score {} ({}), index {}, completeness {:.0}% (not scored), progress {:.0}%, figures {}, {} s",
        config.version,
        spec_core::python::float_repr(the_score),
        if ranked { "ranked" } else { "not ranked" },
        index_said,
        gates.share * 100.0,
        progress * 100.0,
        spec_core::python::repr(&Json::Object(figures_json_said)),
        spec_core::python::float_repr(seconds)
    ));
    Ok(result)
}

fn unknown(step: &Station, by: &str) -> String {
    format!("the class file runs {} by {}, an adapter this engine does not have", step.id, by)
}

/// A station's line and each finding that doesn't hold, as bench/score.py's `judge` told them; with `timed`, the
/// seconds the station took after its line, as bench/stations.py told a circuit station's.
fn tell_station<W: Tell>(world: &mut W, station: &Json, timed: bool) {
    let name = field_text(station, "station");
    let mut line = format!("{} {} {}", pyjson::left(&name, 10), pyjson::left(&field_text(station, "verdict"), 8), field_text(station, "says"));
    if timed {
        if let Some(Json::Number(seconds)) = station.get("seconds") {
            line.push_str(&format!("  ({} s)", spec_core::python::number_text(seconds)));
        }
    }
    world.tell(&line);
    if let Some(Json::List(findings)) = station.get("findings") {
        for f in findings {
            if matches!(f.get("holds"), Some(Json::Bool(false))) {
                let mut on = Vec::new();
                if let Some(Json::List(places)) = f.get("on") {
                    for place in places {
                        if let Json::Text(t) = place {
                            on.push(t.clone());
                        }
                    }
                }
                world.tell(&format!(
                    "    {}: {}: {} {}, {} {}",
                    on.join(" "),
                    field_text(f, "what"),
                    pyjson::general(number(f.get("value")).unwrap_or(0.0)),
                    field_text(f, "unit"),
                    field_text(f, "sense"),
                    pyjson::general(number(f.get("limit")).unwrap_or(0.0))
                ));
            }
        }
    }
}

/// The lines of `bench/grade.py --list`: the specification, its profiles, and the stations.
pub fn listing<S: Store, P: Specification>(store: &mut S, spec: &P, config: &Config) -> Result<Vec<String>, Refused> {
    let mut lines = vec![format!("{} \n {}", spec.line(), spec.checked())];
    let default = spec.default_profile();
    let mut names = Vec::new();
    for name in spec.profiles() {
        names.push(if name.as_str() == default.as_str() { format!("{} (default)", name) } else { name.clone() });
    }
    lines.push(format!("profiles: {}", names.join(", ")));
    for station in station_list(store, config)? {
        lines.push(format!(
            "  {} {} {}",
            pyjson::left(&field_text(&station, "kind"), 13),
            pyjson::left(&field_text(&station, "id"), 18),
            pyjson::first_chars(&field_text(&station, "asks"), 90)
        ));
    }
    Ok(lines)
}

/// The stations of `bench/stations.json`.
pub fn station_list<S: Store>(store: &mut S, config: &Config) -> Result<Vec<Json>, Refused> {
    let file = parse(store, &config.stations_list)?;
    match file.get("stations") {
        Some(Json::List(stations)) => Ok(stations.clone()),
        _ => refused(format!("{} has no stations", config.stations_list)),
    }
}
