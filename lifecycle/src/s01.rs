//! Stage 1, design, as `stages/s01_design.py` runs it: the twin's test stations and design checks on the device, the
//! Bench's score for each design that a model handed in, and the twin's own score on faults that another model planted.
//!
//! It runs no simulation. It reads what the twin kept in the device's results folder and the Bench in the class's
//! `results.bench` and `results.faults`, and writes it in the stages' form. Before anything is built it registers the range in which
//! each quantity that stage 4 would measure on a real unit should fall: the twin's own figure, with a spread for the
//! model's form from `worlds/design.json`, drawn from the stream `design` of the run's seed.
use draw::Draw;
use place::common::{self, Context, Measure, Stage};
use place::value::{f, i, int_thousands, obj, round_to, s, texts, Value};

/// A key's value, or null where the object has none, as Python's `dict.get`.
fn got(v: &Value, key: &str) -> Value {
    match v.get(key) {
        Some(x) => x.clone(),
        None => Value::Null,
    }
}

/// The station's figure whose text starts with these words (any, when there are none): the worst one, by its distance
/// to the limit, the first of equals.
fn figure(stations: &[Value], station: &str, words: &Value) -> Option<Value> {
    let mut best: Option<(f64, Value)> = None;
    for got_one in stations {
        if got_one.at("station").text() != station {
            continue;
        }
        for found in got_one.at("findings").list() {
            if !words.is_null() && !found.at("what").text().starts_with(words.text()) {
                continue;
            }
            let sign = if found.at("sense").text() == "at most" { 1.0 } else { -1.0 };
            let key = (found.at("limit").num() - found.at("value").num()) * sign;
            let better = match &best {
                Some((k, _)) => key < *k,
                None => true,
            };
            if better {
                best = Some((key, found.clone()));
            }
        }
    }
    match best {
        Some((_, found)) => Some(found),
        None => None,
    }
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\u{b}' || c == '\u{c}'
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_num(c: char) -> bool {
    c.is_ascii_digit() || c == '.'
}

/// One row of the heat section, `^\s+(\w+)\s+[\d.]+ W\s+([\d.]+) degC inside, and ([\d.]+) at most`: the part, its
/// temperature and its ceiling, as texts.
fn heat_row(line: &str) -> Option<(String, String, String)> {
    let c: Vec<char> = line.chars().collect();
    let mut k = 0;
    while k < c.len() && is_space(c[k]) {
        k += 1;
    }
    if k == 0 {
        return None;
    }
    let a = k;
    while k < c.len() && is_word(c[k]) {
        k += 1;
    }
    if k == a {
        return None;
    }
    let name: String = c[a..k].iter().collect();
    let b = k;
    while k < c.len() && is_space(c[k]) {
        k += 1;
    }
    if k == b {
        return None;
    }
    let d = k;
    while k < c.len() && is_num(c[k]) {
        k += 1;
    }
    if k == d || k >= c.len() || c[k] != ' ' || k + 1 >= c.len() || c[k + 1] != 'W' {
        return None;
    }
    k += 2;
    let e = k;
    while k < c.len() && is_space(c[k]) {
        k += 1;
    }
    if k == e {
        return None;
    }
    let g = k;
    while k < c.len() && is_num(c[k]) {
        k += 1;
    }
    if k == g {
        return None;
    }
    let temp: String = c[g..k].iter().collect();
    let rest: String = c[k..].iter().collect();
    let Some(more) = rest.strip_prefix(" degC inside, and ") else {
        return None;
    };
    let m: Vec<char> = more.chars().collect();
    let mut j = 0;
    while j < m.len() && is_num(m[j]) {
        j += 1;
    }
    if j == 0 {
        return None;
    }
    let most: String = m[..j].iter().collect();
    let tail: String = m[j..].iter().collect();
    if !tail.starts_with(" at most") {
        return None;
    }
    Some((name, temp, most))
}

fn number(text: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(x) => Ok(x),
        Err(_) => Err(format!("could not convert string to float: '{}'", text)),
    }
}

/// The first `n` characters of a text.
fn first(text: &str, n: usize) -> String {
    let mut out = String::new();
    for (k, c) in text.chars().enumerate() {
        if k >= n {
            break;
        }
        out.push(c);
    }
    out
}

/// A text in lower case, as far as ASCII goes.
fn lower(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c >= 'A' && c <= 'Z' {
            out.push(((c as u8) + 32) as char);
        } else {
            out.push(c);
        }
    }
    out
}

/// The stations that keep their word in `verdicts.txt` alone: each one's first line, and for heat each part's station.
fn verdicts(text: &str) -> Result<Vec<Value>, String> {
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        if line.starts_with("== ") {
            let name = String::from(line[3..].trim());
            let mut found = false;
            for section in sections.iter_mut() {
                if section.0 == name {
                    section.1 = Vec::new();
                    found = true;
                }
            }
            if !found {
                sections.push((name, Vec::new()));
            }
        } else if sections.len() > 0 {
            let at = sections.len() - 1;
            sections[at].1.push(String::from(line));
        }
    }
    let mut out = Vec::new();
    for (name, lines) in &sections {
        let joined = lines.join(" ");
        let mut passed = !joined.contains("FAIL") && lower(&joined).contains("pass");
        let mut findings = Vec::new();
        if name.as_str() == "heat" {
            let mut all = true;
            for line in lines {
                if let Some((part, temp, most)) = heat_row(line) {
                    let t = number(&temp)?;
                    let m = number(&most)?;
                    let holds = t <= m;
                    all = all && holds;
                    findings.push(obj(vec![
                        ("on", texts(&[format!("part:{}", part)])), ("what", s("temperature inside at 50 degC and full load")),
                        ("value", f(t)), ("limit", f(m)), ("unit", s("degC")), ("sense", s("at most")), ("holds", Value::Bool(holds)),
                    ]));
                }
            }
            passed = passed && all;
        }
        let says = if lines.len() > 0 { first(&lines[0], 300) } else { String::new() };
        out.push(obj(vec![
            ("station", s(name)), ("verdict", s(if passed { "pass" } else { "fail" })), ("says", s(&says)), ("findings", Value::List(findings)),
        ]));
    }
    Ok(out)
}

/// The number before the first `% on the weighted mean` that has one, as `re.search(r'([\d.]+)% on the weighted mean')`.
fn weighted_mean(says: &str) -> Option<String> {
    let c: Vec<char> = says.chars().collect();
    let words: Vec<char> = "% on the weighted mean".chars().collect();
    let mut at = 0;
    while at + words.len() <= c.len() {
        let mut same = true;
        for k in 0..words.len() {
            if c[at + k] != words[k] {
                same = false;
                break;
            }
        }
        if same {
            let mut start = at;
            while start > 0 && is_num(c[start - 1]) {
                start -= 1;
            }
            if start < at {
                return Some(c[start..at].iter().collect());
            }
        }
        at += 1;
    }
    None
}

/// The stem of a path: its last part without `.json`.
fn stem(path: &str) -> String {
    let name = match path.rfind('/') {
        Some(at) => &path[at + 1..],
        None => path,
    };
    match name.rfind('.') {
        Some(at) if at > 0 => String::from(&name[..at]),
        _ => String::from(name),
    }
}

/// The paths under a folder whose names start and end so, in the order of Python's `sorted`.
fn listed(root: &str, folder: &str, start: &str, end: &str) -> Vec<String> {
    let mut out = Vec::new();
    for path in common::glob_one(root, &format!("{}/*{}", folder, end)) {
        if stem(&path).starts_with(start) {
            out.push(path);
        }
    }
    common::sort_paths(&mut out);
    out
}

/// The predictions' fields of a logged row.
fn fields_of(row: &Value, keys: &[&str]) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for k in keys {
        out.push((String::from(*k), row.at(k).clone()));
    }
    out
}

pub fn run(ctx: &Context) -> Result<Value, String> {
    let world = common::world(ctx, "design");
    let stage = Stage::from(world.at("stage"));
    let st = &stage;
    let kept = common::load(&ctx.root, &ctx.kept("findings.json"));
    let mut stations: Vec<Value> = kept.at("stations").list().clone();
    let mut have: Vec<String> = Vec::new();
    for station in &stations {
        have.push(String::from(station.at("station").text()));
    }
    for station in verdicts(&common::read(&ctx.root, &ctx.kept("verdicts.txt")))? {
        let name = String::from(station.at("station").text());
        if !have.contains(&name) && name.as_str() != "heat-answer" {
            stations.push(station);
        }
    }
    for station in stations.iter_mut() {
        if station.at("station").text() != "loads" {
            continue;
        }
        if let Some(mean) = weighted_mean(station.at("says").text()) {
            let x = number(&mean)?;
            let row = obj(vec![
                ("on", texts(&[String::from("device")])), ("what", s("weighted efficiency, on the weighted mean")), ("value", f(x)),
                ("limit", f(0.0)), ("unit", s("%")), ("sense", s("at least")), ("holds", Value::Bool(true)),
            ]);
            if let Value::List(items) = station.get_mut("findings") {
                items.push(row);
            }
        }
        break;
    }
    let mut rng = ctx.rng("design");

    // The twin's verdicts, station by station.
    let mut log = ctx.log(st, "stations");
    let mut failed: Vec<String> = Vec::new();
    for station in &stations {
        let name = station.at("station").text();
        for found in station.at("findings").list() {
            let mut on = Vec::new();
            for part in found.at("on").list() {
                on.push(String::from(part.text()));
            }
            let mut m = Measure::new().limit(found.at("limit").clone()).mark("E")
                .source(&format!("{}, {}", ctx.kept("findings.json"), name)).station(s(name)).case(s(&on.join(" ")));
            m.better = found.at("sense").clone();
            m.passed = found.at("holds").clone();
            log.measure(found.at("what").text(), found.at("value").clone(), found.at("unit").text(), m);
        }
        log.verdict(name, station.at("verdict").text() == "pass", station.at("says").text(), Value::Null, s(name), Value::Null);
        if station.at("verdict").text() == "fail" {
            failed.push(String::from(name));
        }
    }

    // What stage 4 should find on a real unit, registered before anything is built.
    let mut log = ctx.log(st, "predictions");
    let mut predictions: Vec<Value> = Vec::new();
    let n = world.at("draws").at("value").int() as usize;
    for p in world.at("predict").list() {
        let name = p.at("what").text();
        let station = p.at("station").text();
        let sigma = p.at("sigma").at("value").num();
        let how = p.at("sigma").at("how").text();
        let why = p.at("sigma").at("source").text();
        let Some(found) = figure(&stations, station, p.at("words")) else {
            log.note(name, &format!("no figure in the {} station's findings", station));
            continue;
        };
        let twin = if station == "heat" {
            f(round_to(found.at("limit").num() - found.at("value").num(), 2))
        } else {
            found.at("value").clone()
        };
        let value = twin.num();
        let mut draws = Vec::with_capacity(n);
        for _ in 0..n {
            if how == "abs" {
                draws.push(value + rng.normal(0.0, sigma));
            } else {
                draws.push(value * rng.normal(1.0, sigma));
            }
        }
        let row = log.predict(name, &draws, p.at("unit").text(), p.at("mark").text(), why, s(station));
        let mut entry = fields_of(&row, &["what", "unit", "p5", "p50", "p95", "mark", "source"]);
        entry.push((String::from("station"), s(station)));
        entry.push((String::from("twin"), twin));
        entry.push((String::from("limit"), found.at("limit").clone()));
        predictions.push(Value::Obj(entry));
    }
    let false_trips = world.at("false_trips");
    let trip_name = false_trips.at("station").text();
    let mut trip: Option<&Value> = None;
    for station in &stations {
        if station.at("station").text() == trip_name {
            trip = Some(station);
            break;
        }
    }
    let Some(trip) = trip else {
        return Err(String::from("no trip station in the twin's findings"));
    };
    let mut alarms = false;
    for found in trip.at("findings").list() {
        let what = found.at("what").text();
        if what.contains(false_trips.at("finding").text()) || what.contains("false") {
            alarms = true;
            break;
        }
    }
    if alarms {
        // Wilson's interval on the share of healthy runs that cut it off. The count and the runs are the trip station's
        // own, summed over its healthy groups in its file.
        let file = common::load(&ctx.root, false_trips.at("file").text());
        let mut hits: i64 = 0;
        let mut of: i64 = 0;
        for group in file.at("groups").list() {
            if group.at("name").text().starts_with(false_trips.at("groups").text()) {
                hits += group.at("wrong").int();
                of += group.at("runs").int();
            }
        }
        let z = false_trips.at("z").at("value").num();
        let runs = of as f64;
        let p = hits as f64 / runs;
        let mid = (p + z * z / 2.0 / runs) / (1.0 + z * z / runs);
        let off = z / (1.0 + z * z / runs) * (p * (1.0 - p) / runs + z * z / 4.0 / runs / runs).sqrt();
        let row = log.write("predict", false_trips.at("what").text(), vec![
            ("unit", false_trips.at("unit").clone()), ("p5", f(100.0 * (mid - off))), ("p50", f(100.0 * p)), ("p95", f(100.0 * (mid + off))),
            ("draws", i(of)), ("mark", false_trips.at("mark").clone()),
            ("source", s(&format!("the trip station on the chip, {} of {} healthy runs, Wilson 90 % interval", hits, int_thousands(of)))),
            ("case", s(trip_name)),
        ]);
        let mut entry = fields_of(&row, &["what", "unit", "p5", "p50", "p95", "mark", "source"]);
        entry.push((String::from("station"), s(trip_name)));
        predictions.push(Value::Obj(entry));
    }
    let count = predictions.len();
    let digest = common::register(ctx, st, predictions);

    // The Bench's score for each design that a model handed in, with the class specification's view beside it.
    let mut log = ctx.log(st, "designs");
    let mut designs: Vec<(String, Value)> = Vec::new();
    for path in listed(&ctx.root, &ctx.file("results.bench"), "", ".json") {
        let kept = common::load(&ctx.root, &path);
        let spec = match kept.get("class_spec") {
            Some(v) => v.clone(),
            None => obj(vec![]),
        };
        let core = match spec.get("core") {
            Some(v) if v.truth() => v.clone(),
            _ => obj(vec![]),
        };
        let name = stem(&path);
        log.write("score", &name, vec![
            ("case", Value::Null), ("value", kept.at("score").clone()),
            ("how", s("what the safety rows of the list leave x the weighted geometric mean of each figure against PLUGS's reference; 0 if a gate fails")),
            ("ranked", kept.at("ranked").clone()), ("index_reference", got(&kept, "index")), ("index_best", got(&spec, "index_best")),
            ("builds_that_pass", got(&core, "builds_that_pass")), ("model", got(&kept, "model")), ("round", got(&kept, "round")),
        ]);
        designs.push((name, obj(vec![
            ("score", kept.at("score").clone()), ("ranked", kept.at("ranked").clone()), ("index_best", got(&spec, "index_best")),
        ])));
    }

    // How far the stations can be trusted: the sets of faults that another model planted, and a third judged blind.
    let mut log = ctx.log(st, "pool");
    let mut sets: Vec<Value> = Vec::new();
    let mut latest = Value::Null;
    for path in listed(&ctx.root, &ctx.file("results.faults"), "set-", ".json") {
        let told = common::load(&ctx.root, &path);
        let misses = told.at("missed").list().len();
        let faulty = told.at("faults").int() as usize;
        let alarms_n = told.at("false_alarms").list().len();
        let sound = told.at("sound").int() as usize;
        let score = round_to(common::detection(misses, faulty, alarms_n, sound), 4);
        let name = stem(&path);
        log.score(&name, score, "1 - missed/faulty - refused/sound", vec![
            ("misses", i(misses as i64)), ("faulty", told.at("faults").clone()), ("false_alarms", i(alarms_n as i64)),
            ("sound", told.at("sound").clone()), ("by", told.at("by").clone()),
        ]);
        sets.push(obj(vec![
            ("set", s(&name)), ("score", f(score)), ("missed", i(misses as i64)), ("faulty", told.at("faults").clone()),
            ("refused", i(alarms_n as i64)), ("sound", told.at("sound").clone()),
        ]));
        latest = f(score);
    }
    log.write("score", "stage 1, the stations on the newest set of planted faults", vec![
        ("case", Value::Null), ("value", latest.clone()), ("how", s("the newest set: the stations were frozen before it ran")),
    ]);

    let verdict = if failed.len() > 0 { "fail" } else { "pass" };
    let passed = stations.len() - failed.len();
    Ok(common::summary(ctx, st, verdict, latest, &["stations", "predictions", "designs", "pool"], vec![
        ("failed", texts(&failed)), ("stations", i(stations.len() as i64)), ("predictions", i(count as i64)),
        ("predictions_sha256", s(&digest)), ("designs", Value::Obj(designs)), ("pool", Value::List(sets)),
        ("why_not_yet", world.at("stage").at("why_not_yet").clone()),
        ("figures", obj(vec![("stations passed", i(passed as i64)), ("stations", i(stations.len() as i64))])),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heat_row() {
        let row = heat_row("  Q1      3.2 W    91.5 degC inside, and 150 at most");
        assert!(row.is_some());
        let (part, temp, most) = row.unwrap();
        assert!(part.as_str() == "Q1" && temp.as_str() == "91.5" && most.as_str() == "150");
        assert!(heat_row("Q1 3.2 W 91.5 degC inside, and 150 at most").is_none());
    }

    #[test]
    fn the_weighted_mean() {
        let said = weighted_mean("250.55 W sent and 19.96 W lost at full load; 93.22% on the weighted mean");
        assert!(said.is_some() && said.unwrap().as_str() == "93.22");
        assert!(weighted_mean("% on the weighted mean").is_none());
    }

    #[test]
    fn the_worst_figure() {
        let stations = vec![obj(vec![("station", s("wave")), ("findings", Value::List(vec![
            obj(vec![("what", s("a")), ("value", f(3.0)), ("limit", f(5.0)), ("sense", s("at most"))]),
            obj(vec![("what", s("a")), ("value", f(4.5)), ("limit", f(5.0)), ("sense", s("at most"))]),
        ]))])];
        let found = figure(&stations, "wave", &s("a"));
        assert!(found.is_some() && found.unwrap().at("value").num() == 4.5);
    }
}
