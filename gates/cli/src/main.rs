//! The gates and the score from the command line. This is the adapter that reads files; the `gates` crate judges.
//!
//!     gates complete DEVICE.json [--kinds FILE] [--limits LIMITS.json] [--functions FILE] [--circuit FILE] [--family FILE]
//!     gates small DEVICE.json [--kinds FILE] [--board FILE] [--limits LIMITS.json] [--circuit FILE] [--family FILE]
//!     gates score RESULT.json REFERENCE.json [--weights FILE] [--engine engine/engine.json]
//!     gates best RESULT.json... [--weights FILE] [--engine engine/engine.json] [--class FILE]
//!     gates check gates/golden [--kinds FILE] [--limits gates/tests/limits.json]
//!
//! `check` runs `complete` and `small` on each device that the golden folder's `list.json` names, and compares the answers
//! with the ones kept beside it (which the Python Bench gave, but for what Bench version 2 changed): the same keys in the same order, the same text, and numbers
//! within 1e-12 of each other, relatively. It prints what differs and exits 1 if anything does.
//!
//! A file that no flag names is the one that the class file names, for the class of the device given first (or the pinned
//! class): the kinds, the functions, the board, the circuit facts, the family, the weights and the merits (`--class`).
//!
//! Each prints one JSON value. LIMITS.json is `{key: value in SI units}` for one profile, as `bench/spec.py` reads them.
//! Which net, pin and type of the device plays which part is read from `--family` and `--circuit` (`gates::roles`), so
//! a copy of the device and those files with every net renamed gives the same answers under the new names.
//! The score's facts (which way each figure is better, the clamp, the floor, what the least margin leaves out, the digits)
//! are read from engine/engine.json's `score`, and the bounds against the best so far from the class's merits
//! file's `against_best`: each is written there once.

use gates::amount::{num, round_to};
use gates::circuit::{Circuit, Kinds};
use gates::data::Given;
use gates::output;
use gates::roles::Roles;
use gates::score;
use json::{object, parse, text, Json};

fn read(path: &str) -> Result<Json, String> {
    let said = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    match parse(said.as_str()) {
        Ok(value) => Ok(value),
        Err(why) => Err(format!("{}: {}", path, why)),
    }
}

struct Call {
    plain: Vec<String>,
    kinds: String,
    limits: String,
    weights: String,
    functions: String,
    board: String,
    engine: String,
    class: String,
    circuit_facts: String,
    family: String,
}

fn call(args: &[String]) -> Result<Call, String> {
    let mut plain = Vec::new();
    let mut kinds = String::new();
    let mut limits = String::from("gates/tests/limits.json");
    let mut weights = String::new();
    let mut functions = String::new();
    let mut board = String::new();
    let mut engine = String::from("engine/engine.json");
    let mut class = String::new();
    let mut circuit_facts = String::new();
    let mut family = String::new();
    let mut at = 0;
    while at < args.len() {
        let word = args[at].clone();
        if ["--kinds", "--limits", "--weights", "--functions", "--board", "--engine", "--class", "--circuit", "--family"].contains(&word.as_str()) {
            if at + 1 >= args.len() {
                return Err(format!("{} needs a path", word));
            }
            let path = args[at + 1].clone();
            match word.as_str() {
                "--kinds" => kinds = path,
                "--limits" => limits = path,
                "--functions" => functions = path,
                "--board" => board = path,
                "--engine" => engine = path,
                "--class" => class = path,
                "--circuit" => circuit_facts = path,
                "--family" => family = path,
                _ => weights = path,
            }
            at += 2;
        } else {
            plain.push(word);
            at += 1;
        }
    }
    // The class is the first design's. `check` is given a folder, whose devices are the pinned class's.
    let design = plain.first().map(|path| path.as_str()).filter(|path| path.ends_with(".json"));
    let given = classes::open(".", design);
    for (path, name) in [
        (&mut kinds, "kinds"),
        (&mut weights, "weights"),
        (&mut functions, "functions"),
        (&mut board, "board"),
        (&mut class, "merits"),
        (&mut circuit_facts, "circuit"),
        (&mut family, "family"),
    ] {
        if path.is_empty() {
            // A file that is missing matters only to a command that reads it: reading it then says why.
            *path = match &given {
                // Its absence is known, and is no fault: `facts` gives null for it.
                Ok(class) if name == "circuit" && !class.has("files.circuit") => String::new(),
                // The names stand in the file of the builder of hand-ins, or alone, for a class that has no builder.
                Ok(class) if name == "family" && class.has("files.roles") => class.need("files.roles")?,
                Ok(class) => match class.need(&format!("files.{}", name)) {
                    Ok(found) => found,
                    Err(why) => format!("the {} file: {}", name, why),
                },
                Err(why) => format!("the {} file: {}", name, why),
            };
        }
    }
    Ok(Call { plain, kinds, limits, weights, functions, board, engine, class, circuit_facts, family })
}

/// The low line, as a share of the rated voltage: the circuit facts' `stations.stage.low_mains`.
/// None for a class with no circuit facts, whose device carries its rated current.
fn low_line(c: &Call) -> Result<Option<f64>, String> {
    match facts(c)? {
        Json::Null => Ok(None),
        facts => Ok(Some(number_at(&facts, &["stations", "stage", "low_mains"], c.circuit_facts.as_str())?)),
    }
}

/// The class's circuit facts, or null for a class whose file names none.
fn facts(c: &Call) -> Result<Json, String> {
    if c.circuit_facts.is_empty() { Ok(Json::Null) } else { read(c.circuit_facts.as_str()) }
}

/// engine/engine.json's `score` block.
fn score_facts(c: &Call) -> Result<Json, String> {
    match read(c.engine.as_str())?.get("score") {
        Some(found) => Ok(found.clone()),
        None => Err(format!("{} has no score", c.engine)),
    }
}

fn at<'a>(value: &'a Json, keys: &[&str], file: &str) -> Result<&'a Json, String> {
    match gates::data::path(value, keys) {
        Ok(found) => Ok(found),
        Err(_) => Err(format!("{} has no {}", file, keys.join("."))),
    }
}

fn number_at(value: &Json, keys: &[&str], file: &str) -> Result<f64, String> {
    gates::data::number(at(value, keys, file)?)
}

fn places(value: &Json, keys: &[&str], file: &str) -> Result<u32, String> {
    let x = number_at(value, keys, file)?;
    if x >= 0.0 && x <= 15.0 { Ok(x as u32) } else { Err(format!("{}: {} is not a number of digits", file, keys.join("."))) }
}

fn texts_at(value: &Json, keys: &[&str], file: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for item in gates::data::items(at(value, keys, file)?) {
        match gates::data::text(&item) {
            Some(word) => out.push(String::from(word)),
            None => return Err(format!("{}: {} holds a value that is no text", file, keys.join("."))),
        }
    }
    Ok(out)
}

fn circuit(path: &str, c: &Call) -> Result<Circuit, String> {
    let device = read(path)?;
    let kinds = Kinds::from_json(&read(c.kinds.as_str())?)?;
    let roles = Roles::from_json(&read(c.family.as_str())?, &facts(c)?)?;
    Circuit::new(&device, &kinds, &roles)
}

fn complete(c: &Call) -> Result<Json, String> {
    let device = match c.plain.first() {
        Some(p) => p.clone(),
        None => return Err(String::from("usage: gates complete DEVICE.json")),
    };
    let circuit = circuit(device.as_str(), c)?;
    let limits = Given::from_json(&read(c.limits.as_str())?)?;
    let table = gates::complete::Functions::from_json(&read(c.functions.as_str())?)?;
    let low = low_line(c)?;
    let whole = gates::complete::completeness(&circuit, &limits, &table, low)?;
    let ratings = gates::complete::ratings(&circuit, &limits, low)?;
    Ok(output::completeness(&whole, &ratings))
}

fn small(c: &Call) -> Result<Json, String> {
    let device = match c.plain.first() {
        Some(p) => p.clone(),
        None => return Err(String::from("usage: gates small DEVICE.json")),
    };
    let circuit = circuit(device.as_str(), c)?;
    let facts = gates::small::BoardFacts::from_json(&read(c.board.as_str())?)?;
    let limits = Given::from_json(&read(c.limits.as_str())?)?;
    Ok(gates::small::small(&circuit, &facts, &limits)?.to_json())
}

fn scored(c: &Call) -> Result<Json, String> {
    if c.plain.len() < 2 {
        return Err(String::from("usage: gates score RESULT.json REFERENCE.json"));
    }
    let result = read(c.plain[0].as_str())?;
    let reference = read(c.plain[1].as_str())?;
    let weights = score::weights(&read(c.weights.as_str())?)?;
    let facts = score_facts(c)?;
    let file = c.engine.as_str();
    let held = score::Held::read(at(&facts, &["better"], file)?, number_at(&facts, &["least_ratio"], file)?, number_at(&facts, &["most_ratio"], file)?)?;
    let leave = score::Leave {
        stations: texts_at(&facts, &["margin", "leave_out_stations"], file)?,
        words: texts_at(&facts, &["margin", "leave_out_words"], file)?,
        decibels: String::from(gates::data::text(at(&facts, &["margin", "decibels"], file)?).unwrap_or("")),
    };
    let floor = number_at(&facts, &["floor"], file)?;
    let figures = score::figures_of(&result)?;
    let base = score::figures_of(&reference)?;
    let gate = score::Gate::of_result(&result);
    // A score of Bench version 1 has no `safety`, and is not scored again here under another version's rule.
    let safety = match (result.get("safety"), result.get("completeness")) {
        (Some(v), _) => gates::data::number(v)?,
        (None, None) => 1.0,
        (None, Some(_)) => return Err(String::from("the result has a completeness and no safety, so it was scored under Bench version 1: score its design again")),
    };
    let mut fields = Vec::new();
    match score::against(&figures, &base, &weights, &held)? {
        Some((ratios, index)) => {
            let passed = gate.holds();
            let mut rounded = Vec::new();
            for (key, value) in &ratios {
                rounded.push((key.clone(), round_to(*value, places(&facts, &["digits", "ratios"], file)?)));
            }
            fields.push((String::from("ranked"), Json::Bool(passed)));
            fields.push((String::from("ratios"), output::pairs(&ratios)));
            fields.push((String::from("ratios_kept"), output::pairs(&rounded)));
            fields.push((String::from("index"), num(index)));
            fields.push((String::from("index_kept"), num(round_to(index, places(&facts, &["digits", "index"], file)?))));
            fields.push((String::from("score"), num(score::score(passed, safety, index, places(&facts, &["digits", "score"], file)?))));
        }
        None => {
            fields.push((String::from("ranked"), Json::Bool(false)));
            fields.push((String::from("index"), Json::Null));
            fields.push((String::from("score"), num(0.0)));
        }
    }
    let mut failed = Vec::new();
    for station in &gate.failed_stations {
        failed.push(text(station.as_str()));
    }
    let mut musts = Vec::new();
    for must in &gate.missing_musts {
        musts.push(text(must.as_str()));
    }
    fields.push((String::from("failed_stations"), Json::List(failed)));
    fields.push((String::from("missing_musts"), Json::List(musts)));
    if let Some(stations) = result.get("stations") {
        match score::least_margin(stations, &leave) {
            Ok(Some((share, says))) => fields.push((String::from("least_margin"), object(vec![("share", num(share)), ("says", text(says.as_str())), ("margin", num(round_to(if floor < share { share } else { floor }, places(&facts, &["digits", "figures"], file)?)))]))),
            Ok(None) => fields.push((String::from("least_margin"), Json::Null)),
            Err(why) => fields.push((String::from("least_margin"), object(vec![("error", text(why.as_str()))]))),
        }
    }
    Ok(Json::Object(fields))
}

fn stem(path: &str) -> String {
    let file = match path.rfind('/') {
        Some(at) => &path[at + 1..],
        None => path,
    };
    match file.strip_suffix(".json") {
        Some(name) => String::from(name),
        None => String::from(file),
    }
}

fn best(c: &Call) -> Result<Json, String> {
    let weights = score::weights(&read(c.weights.as_str())?)?;
    let facts = score_facts(c)?;
    let class = read(c.class.as_str())?;
    let file = c.class.as_str();
    let held = score::Held::read(at(&facts, &["better"], c.engine.as_str())?, number_at(&class, &["against_best", "least"], file)?, number_at(&class, &["against_best", "most"], file)?)?;
    let digits = places(&class, &["against_best", "digits"], file)?;
    let mut kept = Vec::new();
    for path in &c.plain {
        kept.push((stem(path.as_str()), read(path.as_str())?));
    }
    kept.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    let best = score::best_so_far(&kept, &held)?;
    let mut bests = Vec::new();
    for (key, value, name) in &best {
        bests.push((key.clone(), object(vec![("value", num(*value)), ("design", text(name.as_str()))])));
    }
    let mut designs = Vec::new();
    for (name, result) in &kept {
        let ranked = gates::data::is_true(result, "ranked");
        let (ratios, index) = if ranked { score::against_best(&score::figures_of(result)?, &best, &weights, &held)? } else { (Vec::new(), None) };
        let mut rounded = Vec::new();
        for (key, value) in &ratios {
            rounded.push((key.clone(), round_to(*value, digits)));
        }
        designs.push((
            name.clone(),
            object(vec![
                ("vs_best", output::pairs(&rounded)),
                ("index_best", match index {
                    Some(i) => num(round_to(i, digits)),
                    None => Json::Null,
                }),
                ("index_best_exact", match index {
                    Some(i) => num(i),
                    None => Json::Null,
                }),
            ]),
        ));
    }
    Ok(object(vec![("best", Json::Object(bests)), ("designs", Json::Object(designs))]))
}

/// Where two answers differ, each as a line: the place, then the two values.
fn differ(want: &Json, got: &Json, at: &str, out: &mut Vec<String>) {
    match (want, got) {
        (Json::Number(_), Json::Number(_)) => {
            let (a, b) = match (gates::data::number(want), gates::data::number(got)) {
                (Ok(a), Ok(b)) => (a, b),
                _ => {
                    out.push(format!("{}: a number that does not read", at));
                    return;
                }
            };
            let most = if a.abs() > b.abs() { a.abs() } else { b.abs() };
            if !(a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-12 * most) {
                out.push(format!("{}: {} != {}", at, a, b));
            }
        }
        (Json::List(a), Json::List(b)) => {
            if a.len() != b.len() {
                out.push(format!("{}: {} items != {}", at, a.len(), b.len()));
            }
            let mut i = 0;
            while i < a.len() && i < b.len() {
                differ(&a[i], &b[i], format!("{}[{}]", at, i).as_str(), out);
                i += 1;
            }
        }
        (Json::Object(a), Json::Object(b)) => {
            let mut keys_a = Vec::new();
            for (k, _) in a {
                keys_a.push(k.clone());
            }
            let mut keys_b = Vec::new();
            for (k, _) in b {
                keys_b.push(k.clone());
            }
            if keys_a != keys_b {
                out.push(format!("{}: keys {:?} != {:?}", at, keys_a, keys_b));
            }
            for (k, v) in a {
                if let Some(w) = got.get(k.as_str()) {
                    differ(v, w, format!("{}.{}", at, k).as_str(), out);
                }
            }
        }
        (Json::Text(a), Json::Text(b)) => {
            if a != b {
                out.push(format!("{}: {:?} != {:?}", at, a, b));
            }
        }
        (Json::Bool(a), Json::Bool(b)) => {
            if a != b {
                out.push(format!("{}: {} != {}", at, a, b));
            }
        }
        (Json::Null, Json::Null) => {}
        _ => out.push(format!("{}: different kinds of value", at)),
    }
}

fn check(c: &Call) -> Result<bool, String> {
    let folder = match c.plain.first() {
        Some(p) => p.clone(),
        None => return Err(String::from("usage: gates check GOLDEN-FOLDER")),
    };
    let list = read(format!("{}/list.json", folder).as_str())?;
    let mut all_same = true;
    for case in gates::data::items(&list) {
        let name = match gates::data::text(&case) {
            Some(n) => String::from(n),
            None => continue,
        };
        let device = format!("{}/{}.device.json", folder, name);
        let one = Call { plain: vec![device], kinds: c.kinds.clone(), limits: c.limits.clone(), weights: c.weights.clone(), functions: c.functions.clone(), board: c.board.clone(), engine: c.engine.clone(), class: c.class.clone(), circuit_facts: c.circuit_facts.clone(), family: c.family.clone() };
        for (command, got) in [("complete", complete(&one)), ("small", small(&one))] {
            let want = read(format!("{}/{}.{}.json", folder, name, command).as_str())?;
            let got = match got {
                Ok(answer) => answer,
                Err(fault) => object(vec![("error", text(fault.as_str()))]),
            };
            let mut out = Vec::new();
            differ(&want, &got, command, &mut out);
            if out.is_empty() {
                println!("same  {} {}", name, command);
            } else {
                all_same = false;
                println!("DIFF  {} {}: {} places", name, command, out.len());
                let mut shown = 0;
                for line in &out {
                    if shown < 10 {
                        println!("      {}", line);
                    }
                    shown += 1;
                }
            }
        }
    }
    Ok(all_same)
}

fn run(args: &[String]) -> Result<Json, String> {
    if args.len() < 2 {
        return Err(String::from("usage: gates complete|small|score|best ..."));
    }
    let c = call(&args[2..])?;
    match args[1].as_str() {
        "complete" => complete(&c),
        "small" => small(&c),
        "score" => scored(&c),
        "best" => best(&c),
        other => Err(format!("no command '{}'", other)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1].as_str() == "check" {
        let c = match call(&args[2..]) {
            Ok(c) => c,
            Err(fault) => {
                eprintln!("gates: {}", fault);
                std::process::exit(2);
            }
        };
        match check(&c) {
            Ok(true) => println!("all the same"),
            Ok(false) => std::process::exit(1),
            Err(fault) => {
                eprintln!("gates: {}", fault);
                std::process::exit(2);
            }
        }
        return;
    }
    match run(&args) {
        Ok(answer) => {
            let mut out = String::new();
            answer.write(&mut out);
            println!("{}", out);
        }
        Err(fault) => {
            let mut out = String::new();
            object(vec![("error", text(fault.as_str()))]).write(&mut out);
            println!("{}", out);
            std::process::exit(2);
        }
    }
}
