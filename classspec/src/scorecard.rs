//! bench/scorecard.py: each score with the run that it's from, and how far the twin's word can be taken. It scores
//! nothing itself: it reads what was kept of each design, what the fault sets say of the twin and the list of
//! requirements, and looks up the figure each requirement names. Its facts are in bench/scorecard.json and
//! bench/classspec.json. Every file is read through the Store port, so the stamp names each.

use crate::facts::Class;
use crate::value::{at, float, fields, got, has, items, len, number, object, read, round, rounded, same, text, text_value};
use draw::{Draw, Xoshiro};
use engine::ports::{refused, Refused, Store};
use pyjson::{Num, Value};

/// bench/scorecard.json, with the class's facts that the scorecard reads.
pub struct Card {
    pub raw: Value,
    /// For each figure in order: its key, the class row it meets, its name, unit and factor, and the station that
    /// measures it (null for the margin).
    pub figures: Vec<(String, String, Value, Value, Value, Value)>,
    pub better: Vec<(String, String)>,
    pub files: Value,
    /// The class's own folders and device, by the keys that `files` would have them under: what its class file names.
    pub places: Vec<(String, String)>,
}

impl Card {
    pub fn read(raw: &Value, class: &Class) -> Result<Card, Refused> {
        let mut figures = Vec::new();
        for (key, shown) in fields(at(raw, "figures")?)? {
            let mut row = None;
            for meets in &class.merits {
                if let Some(figure) = &meets.figure {
                    if figure.as_str() == key.as_str() {
                        row = Some(meets.id.clone());
                    }
                }
            }
            let Some(row) = row else {
                return refused(format!("the class's merits file gives no class row for the figure {}", key));
            };
            figures.push((key.clone(), row, at(shown, "name")?.clone(), at(shown, "unit")?.clone(), at(shown, "times")?.clone(), at(shown, "station")?.clone()));
        }
        Ok(Card { raw: raw.clone(), figures, better: class.better_words.clone(), files: at(raw, "files")?.clone(), places: Vec::new() })
    }

    /// The card with the places of a class: where its hand-ins, fault sets and stages are kept, and its device's file.
    pub fn of(mut self, class: &classes::Class) -> Result<Card, Refused> {
        for (key, named) in [("bench", "results.bench"), ("faults", "results.faults"), ("stages", "results.stages"), ("device", "device")] {
            self.places.push((String::from(key), class.need(named).map_err(Refused)?));
        }
        let all = format!("{}/{}", self.file("stages")?, text(at(&self.files, "stages_all")?)?);
        self.places.push((String::from("stages_all"), all));
        Ok(self)
    }

    fn file(&self, key: &str) -> Result<String, Refused> {
        for (name, place) in &self.places {
            if name.as_str() == key {
                return Ok(place.clone());
            }
        }
        text(at(&self.files, key)?)
    }

    fn digits(&self, key: &str) -> Result<i64, Refused> {
        match number(at(at(&self.raw, "digits")?, key)?)? {
            Num::Int(i) if i >= 0 && i < 100 => Ok(i as i64),
            _ => refused(format!("the class's scorecard facts: the digits of {} are not a small whole number", key)),
        }
    }

    fn count(&self, keys: &[&str]) -> Result<usize, Refused> {
        let mut here = &self.raw;
        for key in keys {
            here = at(here, key)?;
        }
        match number(here)? {
            Num::Int(i) if i >= 0 && i < 1_000_000_000 => Ok(i as usize),
            _ => refused(format!("the class's scorecard facts: {} is not a count", keys.join("."))),
        }
    }

    fn better(&self, key: &str) -> Result<Value, Refused> {
        for (name, word) in &self.better {
            if name.as_str() == key {
                return Ok(text_value(word));
            }
        }
        refused(format!("engine/engine.json does not say which way {} is better", key))
    }
}

fn person(card: &Card, model: &Value) -> Result<Value, Refused> {
    let people = at(&card.raw, "people")?;
    at(people, &text(model)?).cloned()
}

/// `{k: f[k] for k in keys}`.
fn slim(finding: &Value, keys: &[String]) -> Result<Value, Refused> {
    let mut out = Vec::new();
    for key in keys {
        out.push((key.clone(), at(finding, key)?.clone()));
    }
    Ok(Value::Object(out))
}

/// `x ** y` of two numbers, as Python works it: an int to a whole power stays an int.
fn power(x: Num, y: Num) -> Num {
    match (x, y) {
        (Num::Int(a), Num::Int(b)) if b >= 0 && b < 64 => {
            let mut out: i128 = 1;
            let mut n = 0;
            while n < b {
                out = out.saturating_mul(a);
                n += 1;
            }
            Num::Int(out)
        }
        _ => Num::Float(x.float().powf(y.float())),
    }
}

/// One kept design, as the viewer shows it.
pub fn design(card: &Card, weights: &Value, path: &str, kept: &Value, base: &Value) -> Result<Value, Refused> {
    let named = at(&card.raw, "named")?;
    let held = at(&card.raw, "held")?;
    let (at_least, at_most) = (float(at(held, "at_least")?)?, float(at(held, "at_most")?)?);
    let cut = at(&card.raw, "gates")?;
    let keys = crate::value::texts(at(cut, "keys")?)?;
    let (broken_cut, nearest_cut) = (card.count(&["gates", "broken"])?, card.count(&["gates", "nearest"])?);
    let figures = at(kept, "figures")?;
    let mut merits = Vec::new();
    for (key, code, name, unit, times, station) in &card.figures {
        if !(has(figures, key) && got(kept, "ratios").truthy()) {
            continue;
        }
        let ratio = at(at(kept, "ratios")?, key)?.clone();
        let weight = at(weights, key)?.clone();
        let r = float(&ratio)?;
        let least_margin = got(kept, "least_margin");
        let seen_at = match station {
            other if other.truthy() => other.clone(),
            _ => {
                let said = text(&least_margin)?;
                let first = match said.find(',') {
                    Some(at) => String::from(&said[..at]),
                    None => said.clone(),
                };
                text_value(&first)
            }
        };
        let note = match station {
            Value::Null => at(kept, "least_margin")?.clone(),
            _ => text_value(""),
        };
        let times = number(times)?;
        merits.push(object(vec![
            ("id", text_value(code)),
            ("key", text_value(key)),
            ("name", name.clone()),
            ("unit", unit.clone()),
            ("value", round(number(at(figures, key)?)?.mul(times), card.digits("value")?)),
            ("reference", round(number(at(base, key)?)?.mul(times), card.digits("value")?)),
            ("better", card.better(key)?),
            ("ratio", ratio.clone()),
            ("held", Value::Bool(r >= at_least || r <= at_most)),
            ("weight", weight.clone()),
            ("adds", round(power(number(&ratio)?, number(&weight)?), card.digits("adds")?)),
            ("station", seen_at),
            ("note", note),
        ]));
    }
    let mut stations = Vec::new();
    for got_one in items(at(kept, "stations")?)? {
        let broken = items(at(got_one, "broken")?)?;
        let nearest = items(at(got_one, "nearest")?)?;
        let mut slim_broken = Vec::new();
        for f in broken {
            slim_broken.push(slim(f, &keys)?);
        }
        slim_broken.truncate(broken_cut);
        let mut slim_nearest = Vec::new();
        for f in nearest {
            slim_nearest.push(slim(f, &keys)?);
        }
        slim_nearest.truncate(nearest_cut);
        let more = if broken.len() > broken_cut { broken.len() - broken_cut } else { 0 };
        stations.push(object(vec![
            ("station", at(got_one, "station")?.clone()),
            ("verdict", at(got_one, "verdict")?.clone()),
            ("says", at(got_one, "says")?.clone()),
            ("broken", Value::List(slim_broken)),
            ("more_broken", pyjson::int(more as i128)),
            ("nearest", Value::List(slim_nearest)),
        ]));
    }
    let id = crate::value::stem_of(path);
    let name = match named.get(id) {
        Some(found) if found.truthy() => found.clone(),
        _ => person(card, at(kept, "model")?)?,
    };
    let mut missing = Vec::new();
    for row in items(at(kept, "missing")?)? {
        let mut one = vec![("function", at(row, "function")?.clone()), ("must", at(row, "must")?.clone()), ("why", at(row, "why")?.clone())];
        if let Some(counts) = row.get("in_score") {
            one.push(("in_score", counts.clone()));
        }
        missing.push(object(one));
    }
    let design = at(kept, "design")?;
    let parts = match design.get("parts") {
        Some(found) => len(found)?,
        None => 0,
    };
    let stamp = match kept.get("stamp") {
        Some(found) if found.truthy() => got(found, "id"),
        _ => Value::Null,
    };
    let mut said = vec![
        ("id", text_value(id)),
        ("name", name),
        ("round", got(kept, "round")),
        ("usd", got(kept, "usd")),
        ("score", at(kept, "score")?.clone()),
        ("ranked", at(kept, "ranked")?.clone()),
        ("completeness", at(kept, "completeness")?.clone()),
        ("index", at(kept, "index")?.clone()),
        ("progress", at(kept, "progress")?.clone()),
        ("missing", Value::List(missing)),
        ("merits", Value::List(merits)),
        ("gates", Value::List(stations)),
        ("file", text_value(&format!("{}/{}", card.file("bench")?, crate::value::name_of(path)))),
        ("parts", pyjson::int(parts as i128)),
        ("class_spec", got(kept, "class_spec")),
        ("specification", got(kept, "specification")),
        ("stamp", stamp),
    ];
    for since_2 in ["bench_version", "safety"] {
        if let Some(value) = kept.get(since_2) {
            said.push((since_2, value.clone()));
        }
    }
    Ok(object(said))
}

/// The version of the Bench that scored a design: 1 where the score doesn't say, for version 1 didn't.
fn version_of(design: &Value) -> Result<f64, Refused> {
    match design.get("bench_version") {
        Some(said) => float(said),
        None => Ok(1.0),
    }
}

/// The designs sorted as Python sorts them: by score and progress, highest first, then by name; a tie keeps the
/// order the folder gave them in.
pub fn sort_designs(designs: &mut Vec<Value>) -> Result<(), Refused> {
    let mut keyed = Vec::new();
    for d in designs.iter() {
        keyed.push((float(at(d, "score")?)?, float(at(d, "progress")?)?, text(at(d, "name")?)?, d.clone()));
    }
    keyed.sort_by(|a, b| {
        if a.0 != b.0 {
            return if a.0 > b.0 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
        }
        if a.1 != b.1 {
            return if a.1 > b.1 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
        }
        a.2.as_bytes().cmp(b.2.as_bytes())
    });
    designs.clear();
    for (_, _, _, d) in keyed {
        designs.push(d);
    }
    Ok(())
}

/// How often each ranked design comes first when nobody knows the weights: each weight an exponential draw of mean
/// 1 from the Draw port, so that each set of weights, once its sum is divided out, is as likely as any other.
pub fn steady(card: &Card, designs: &[Value]) -> Result<Value, Refused> {
    let plan = at(&card.raw, "steady")?;
    let runs = card.count(&["steady", "runs"])?;
    let seed = card.count(&["steady", "seed"])? as u64;
    let mut dice = Xoshiro::salted(seed, &text(at(plan, "salt")?)?);
    let mut ranked = Vec::new();
    for d in designs {
        if version_of(d)? != version_of(&designs[0])? {
            return Err(Refused(format!("{} was scored under another version of the Bench: scores of two versions are not compared", text(at(d, "id")?)?)));
        }
        if at(d, "ranked")?.truthy() {
            let mut ratios = Vec::new();
            for m in items(at(d, "merits")?)? {
                ratios.push(float(at(m, "ratio")?)?.ln_nearest());
            }
            ranked.push((text(at(d, "id")?)?, float(match d.get("safety") {
                Some(since_2) => since_2,
                None => at(d, "completeness")?,
            })?, ratios));
        }
    }
    let mut first = vec![0usize; ranked.len()];
    let mut n = 0;
    while n < runs {
        let mut weights = Vec::new();
        for _ in &card.figures {
            weights.push(-(1.0 - dice.random()).ln_nearest());
        }
        let mut sum = 0.0;
        for w in &weights {
            sum = sum + *w;
        }
        let mut best: Option<(usize, f64)> = None;
        let mut i = 0;
        while i < ranked.len() {
            let mut total = 0.0;
            let mut k = 0;
            while k < weights.len() && k < ranked[i].2.len() {
                total = total + weights[k] / sum * ranked[i].2[k];
                k += 1;
            }
            let index = ranked[i].1 * total.exp_nearest();
            best = match best {
                Some((j, top)) if !(index > top) => Some((j, top)),
                _ => Some((i, index)),
            };
            i += 1;
        }
        if let Some((j, _)) = best {
            first[j] += 1;
        }
        n += 1;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < ranked.len() {
        out.push((ranked[i].0.clone(), rounded(first[i] as f64 / runs as f64, card.digits("first")?)));
        i += 1;
    }
    Ok(Value::Object(out))
}

/// `round(max(0, x), d)` and `round(min(1, x), d)`: Python keeps the int bound when it wins.
fn floor_zero(x: f64, digits: i64) -> Value {
    if x > 0.0 {
        rounded(x, digits)
    } else {
        pyjson::int(0)
    }
}

fn ceiling_one(x: f64, digits: i64) -> Value {
    if x < 1.0 {
        rounded(x, digits)
    } else {
        pyjson::int(1)
    }
}

/// Wilson's interval: what the true share could be, when `hits` of `of` were seen.
pub fn likely(card: &Card, hits: i128, of: i128) -> Result<Value, Refused> {
    if of == 0 {
        return refused(String::from("a share of nothing: the fault set has no faults or no sound units"));
    }
    let z = float(at(at(&card.raw, "likely")?, "z")?)?;
    let n = of as f64;
    let p = hits as f64 / n;
    let mid = (p + z * z / 2.0 / n) / (1.0 + z * z / n);
    let off = z / (1.0 + z * z / n) * (p * (1.0 - p) / n + z * z / 4.0 / n / n).sqrt();
    let digits = card.digits("likely")?;
    Ok(Value::List(vec![floor_zero(mid - off, digits), ceiling_one(mid + off, digits)]))
}

fn int_of(value: &Value) -> Result<i128, Refused> {
    match number(value)? {
        Num::Int(i) => Ok(i),
        Num::Float(_) => refused(String::from("a count that is not a whole number")),
    }
}

/// The station a fault set's line names: the words before the first colon, comma or " station".
fn station_named(word: &str) -> String {
    let bytes = word.as_bytes();
    let mut end = bytes.len();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b':' || bytes[i] == b',' || bytes[i..].starts_with(b" station") {
            end = i;
            break;
        }
        i += 1;
    }
    String::from(pyjson::strip(&word[..end]))
}

/// What the fault sets say of the twin.
pub fn trust<S: Store>(store: &mut S, card: &Card) -> Result<Value, Refused> {
    let folder = card.file("faults")?;
    let mut sets = Vec::new();
    let mut stations: Vec<(String, i128, i128)> = Vec::new();
    for path in crate::value::sorted_matching(store, &folder, &card.file("faults_glob")?, ".json")? {
        let told = read(store, &path)?;
        let faults = int_of(at(&told, "faults")?)?;
        let missed_list = at(&told, "missed")?;
        let caught = faults - len(missed_list)? as i128;
        let mut by = Vec::new();
        for m in items(at(&told, "by")?)? {
            let people = at(&card.raw, "people")?;
            let name = text(m)?;
            by.push(match people.get(&name) {
                Some(found) => pyjson::str_of(found),
                None => name,
            });
        }
        let mut missed = Vec::new();
        for row in items(at(&told, "rows")?)? {
            if crate::value::contains(missed_list, at(row, "id")?) {
                missed.push(object(vec![("id", at(row, "id")?.clone()), ("breaks", at(row, "breaks")?.clone())]));
            }
        }
        sets.push(object(vec![
            ("id", text_value(crate::value::stem_of(&path))),
            ("by", text_value(&by.join(" and "))),
            ("faults", at(&told, "faults")?.clone()),
            ("caught", pyjson::int(caught)),
            ("sound", at(&told, "sound")?.clone()),
            ("refused", pyjson::int(len(at(&told, "false_alarms")?)? as i128)),
            ("score", at(&told, "score")?.clone()),
            ("missed", Value::List(missed)),
            ("alarms", at(&told, "false_alarms")?.clone()),
            ("file", text_value(&format!("{}/{}", folder, crate::value::name_of(&path)))),
        ]));
        let disputed = at(&told, "disputed")?;
        for row in items(at(&told, "rows")?)? {
            if at(row, "sound")?.truthy() || crate::value::contains(disputed, at(row, "id")?) || !at(row, "stopped")?.truthy() {
                continue;
            }
            // Python makes a set of the names; each name is counted once, in the order the row first gives it.
            let mut named: Vec<String> = Vec::new();
            for word in items(at(row, "by")?)? {
                let one = station_named(&text(word)?);
                let mut seen = false;
                for had in &named {
                    if had.as_str() == one.as_str() {
                        seen = true;
                    }
                }
                if !seen {
                    named.push(one);
                }
            }
            let alone = named.len() == 1;
            for one in &named {
                let mut found = false;
                for cell in stations.iter_mut() {
                    if cell.0.as_str() == one.as_str() {
                        cell.1 += 1;
                        if alone {
                            cell.2 += 1;
                        }
                        found = true;
                    }
                }
                if !found {
                    stations.push((one.clone(), 1, if alone { 1 } else { 0 }));
                }
            }
        }
    }
    let Some(last) = sets.last() else {
        return refused(format!("there is no fault set in {}", folder));
    };
    let last_faults = int_of(at(last, "faults")?)?;
    let last_caught = int_of(at(last, "caught")?)?;
    let refused_count = int_of(at(last, "refused")?)?;
    let sound = int_of(at(last, "sound")?)?;
    let missed = last_faults - last_caught;
    let newest = object(vec![
        ("missed", pyjson::int(missed)),
        ("faults", at(last, "faults")?.clone()),
        ("missed_likely", likely(card, missed, last_faults)?),
        ("refused", pyjson::int(refused_count)),
        ("sound", at(last, "sound")?.clone()),
        ("refused_likely", likely(card, refused_count, sound)?),
    ]);
    stations.sort_by(|a, b| b.1.cmp(&a.1));
    let mut tally = Vec::new();
    for (name, caught, alone) in stations {
        tally.push((name, object(vec![("caught", pyjson::int(caught)), ("alone", pyjson::int(alone))])));
    }
    Ok(object(vec![("sets", Value::List(sets)), ("stations", Value::Object(tally)), ("newest", newest)]))
}

/// A stage of the Bench, read as a station: its verdict and the figures in its summary.
fn stage<S: Store>(store: &mut S, card: &Card, n: &Value, check: &Value) -> Result<Value, Refused> {
    let number_of = match number(n)? {
        Num::Int(i) => i,
        Num::Float(x) => x as i128,
    };
    let folder = card.file("stages")?;
    let summary = card.file("stages_summary")?;
    let prefix = format!("{}{}-", if number_of < 10 && number_of >= 0 { "0" } else { "" }, number_of);
    let mut hits = Vec::new();
    for path in store.under(&folder, &summary)? {
        let rest = match path.strip_prefix(&format!("{}/", folder)) {
            Some(rest) => String::from(rest),
            None => continue,
        };
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() == 2 && parts[1] == summary.as_str() && parts[0].starts_with(prefix.as_str()) && !parts[0].starts_with('.') {
            hits.push(path.clone());
        }
    }
    engine::stamp::sort_paths(&mut hits);
    let Some(last) = hits.last() else {
        return refused(format!("a requirement names stage {}, and it has no summary: run bazel run //place:stages -- --root \"$PWD\" --only {}", number_of, number_of));
    };
    let kept = read(store, last)?;
    let mut name = format!("stage {}, {}", pyjson::str_of(at(&kept, "stage")?), pyjson::str_of(at(&kept, "name")?));
    if check.truthy() {
        name.push_str(", ");
        name.push_str(&pyjson::str_of(check));
    }
    let findings = match kept.get("figures") {
        Some(found) if found.truthy() => found.clone(),
        _ => Value::List(Vec::new()),
    };
    Ok(object(vec![("station", text_value(&name)), ("verdict", at(&kept, "verdict")?.clone()), ("findings", findings)]))
}

/// The figure that a requirement names, out of the kept findings of this device, or out of a stage's summary when the
/// check names a stage.
pub fn look_up<S: Store>(store: &mut S, card: &Card, check: &Value, results: &Value) -> Result<Value, Refused> {
    let station = if has(check, "stage") {
        stage(store, card, at(check, "stage")?, &got(check, "check"))?
    } else {
        let wanted = at(check, "station")?;
        let mut found = None;
        for r in items(results)? {
            if same(at(r, "station")?, wanted) {
                found = Some(r.clone());
                break;
            }
        }
        match found {
            Some(r) => r,
            None => return refused(format!("a requirement names the station {}, and there is none", pyjson::str_of(wanted))),
        }
    };
    let name = at(&station, "station")?.clone();
    if !has(check, "what") {
        return Ok(object(vec![("station", name), ("verdict", at(&station, "verdict")?.clone())]));
    }
    let what = text(at(check, "what")?)?;
    let mut hits = Vec::new();
    for f in items(at(&station, "findings")?)? {
        if text(at(f, "what")?)?.starts_with(what.as_str()) {
            hits.push(f);
        }
    }
    if hits.is_empty() {
        return refused(format!("{} has no figure that starts with: {}", pyjson::str_of(&name), what));
    }
    let mut worst = hits[0];
    for f in &hits {
        if !at(f, "holds")?.truthy() {
            worst = f;
            break;
        }
    }
    let mut all = true;
    for f in &hits {
        if !at(f, "holds")?.truthy() {
            all = false;
        }
    }
    Ok(object(vec![
        ("station", name),
        ("what", at(worst, "what")?.clone()),
        ("value", at(worst, "value")?.clone()),
        ("limit", at(worst, "limit")?.clone()),
        ("unit", at(worst, "unit")?.clone()),
        ("sense", at(worst, "sense")?.clone()),
        ("holds", Value::Bool(all)),
        ("verdict", at(&station, "verdict")?.clone()),
    ]))
}

/// One `{...}` of a requirement's text, filled: `{station: what}` with the figure, `{a.b.0}` with a kept value,
/// `{a.b:12}` with its first characters, `{a.b%}` as a whole percent.
fn fill_one<S: Store>(store: &mut S, card: &Card, word: &str, kept: &Value, found: &Value) -> Result<String, Refused> {
    if let Some(at_colon) = word.find(": ") {
        let check = object(vec![("station", text_value(&word[..at_colon])), ("what", text_value(&word[at_colon + 2..]))]);
        let got_one = look_up(store, card, &check, found)?;
        return Ok(format!("{} {}", pyjson::general(float(at(&got_one, "value")?)?, 4), pyjson::str_of(at(&got_one, "unit")?)));
    }
    let (path, cut) = match word.find(':') {
        Some(at) => (&word[..at], &word[at + 1..]),
        None => (word, ""),
    };
    let share = path.ends_with('%');
    let trimmed = path.trim_end_matches('%');
    let mut here = kept.clone();
    for step in trimmed.split('.') {
        here = match &here {
            Value::List(items) => {
                let size = items.len() as i64;
                let i = match step.parse::<i64>() {
                    Ok(i) if i < 0 => i + size,
                    Ok(i) => i,
                    Err(_) => -1,
                };
                if i < 0 || i >= size {
                    return refused(format!("a requirement's text names {}, and there is no such place", word));
                }
                items[i as usize].clone()
            }
            _ => at(&here, step)?.clone(),
        };
    }
    if share {
        return Ok(pyjson::percent(float(&here)?, 0));
    }
    let shown = pyjson::str_of(&here);
    if cut.is_empty() {
        return Ok(shown);
    }
    match cut.parse::<usize>() {
        Ok(n) => Ok(pyjson::text::first_chars(&shown, n)),
        Err(_) => refused(format!("a requirement's text cuts at {}, which is not a count", cut)),
    }
}

/// Puts the run's own figures where a requirement's text says `{...}`: Python's `re.sub(r'\{([^{}]+)\}', ...)`.
pub fn fill<S: Store>(store: &mut S, card: &Card, said: &str, kept: &Value, found: &Value) -> Result<String, Refused> {
    let bytes = said.as_bytes();
    let mut out = String::new();
    let mut from = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'{' && bytes[j] != b'}' {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b'}' {
                out.push_str(&said[from..i]);
                out.push_str(&fill_one(store, card, &said[i + 1..j], kept, found)?);
                i = j + 1;
                from = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&said[from..]);
    Ok(out)
}

/// The requirements, each with the figures that check it, and the count of each part's rows by state.
pub fn demands<S: Store>(store: &mut S, card: &Card, told: &Value, found: &Value, kept: &Value) -> Result<Value, Refused> {
    let states = crate::value::texts(at(&card.raw, "states")?)?;
    let mut rows = Vec::new();
    for row in items(at(told, "rows")?)? {
        let state = text(at(row, "state")?)?;
        let mut known = false;
        for one in &states {
            if one.as_str() == state.as_str() {
                known = true;
            }
        }
        let title = pyjson::str_of(&got(row, "title"));
        if !known {
            return refused(format!("{}: there is no state {}", title, state));
        }
        let mut checks = Vec::new();
        if let Some(asked) = row.get("checks") {
            for check in items(asked)? {
                checks.push(look_up(store, card, check, found)?);
            }
        }
        if (state.as_str() == "checked") != !checks.is_empty() {
            return refused(format!("{}: it is {} and has {} checks", title, state, checks.len()));
        }
        let how = fill(store, card, &text(at(row, "how")?)?, kept, found)?;
        let mut whole = Vec::new();
        for (key, value) in fields(row)? {
            if key.as_str() == "checks" {
                continue;
            }
            if key.as_str() == "how" {
                whole.push((key.clone(), text_value(&how)));
            } else {
                whole.push((key.clone(), value.clone()));
            }
        }
        let holds = if checks.is_empty() {
            Value::Null
        } else {
            let mut all = true;
            for c in &checks {
                let one = match c.get("holds") {
                    Some(said) => said.truthy(),
                    None => match c.get("verdict") {
                        Some(Value::Text(v)) => v.as_str() == "pass",
                        _ => false,
                    },
                };
                if !one {
                    all = false;
                }
            }
            Value::Bool(all)
        };
        whole.push((String::from("checks"), Value::List(checks)));
        whole.push((String::from("holds"), holds));
        rows.push(Value::Object(whole));
    }
    let keys = crate::value::texts(at(&card.raw, "parts")?)?;
    let mut parts: Vec<(String, Vec<(String, i128)>)> = Vec::new();
    for row in &rows {
        let part = text(at(row, "part")?)?;
        let mut place = None;
        let mut i = 0;
        while i < parts.len() {
            if parts[i].0.as_str() == part.as_str() {
                place = Some(i);
            }
            i += 1;
        }
        let place = match place {
            Some(i) => i,
            None => {
                let mut cell = Vec::new();
                for key in &keys {
                    cell.push((key.clone(), 0));
                }
                parts.push((part.clone(), cell));
                parts.len() - 1
            }
        };
        let state = text(at(row, "state")?)?;
        if state.as_str() == "not asked" {
            continue;
        }
        let broken = match row.get("holds") {
            Some(Value::Bool(false)) => true,
            _ => false,
        };
        let which = if broken { String::from("broken") } else { state };
        let mut asked = false;
        let mut counted = false;
        for (key, n) in parts[place].1.iter_mut() {
            if key.as_str() == "asked" {
                *n += 1;
                asked = true;
            }
            if key.as_str() == which.as_str() {
                *n += 1;
                counted = true;
            }
        }
        if !asked || !counted {
            return refused(format!("the class's scorecard facts' parts have no {} or no asked", which));
        }
    }
    let mut cells = Vec::new();
    for (part, cell) in parts {
        let mut counts = Vec::new();
        for (key, n) in cell {
            counts.push((key, pyjson::int(n)));
        }
        cells.push((part, Value::Object(counts)));
    }
    Ok(object(vec![("about", at(told, "about")?.clone()), ("parts", Value::Object(cells)), ("rows", Value::List(rows))]))
}

/// The ten stages of the Bench, as stages/run.py left them, without the stamp each repeats.
pub fn stages<S: Store>(store: &mut S, card: &Card) -> Result<Value, Refused> {
    let path = card.file("stages_all")?;
    if !store.exists(&path) {
        return Ok(Value::Null);
    }
    let told = read(store, &path)?;
    let mut rows = Vec::new();
    for row in items(at(&told, "stages")?)? {
        let mut kept = Vec::new();
        for (key, value) in fields(row)? {
            if key.as_str() != "stamp" && key.as_str() != "specification" {
                kept.push((key.clone(), value.clone()));
            }
        }
        rows.push(Value::Object(kept));
    }
    Ok(object(vec![
        ("specification", at(&told, "specification")?.clone()),
        ("stamp", at(at(&told, "stamp")?, "id")?.clone()),
        ("stages", Value::List(rows)),
    ]))
}

/// The loop review's record: each finding with its fate, or the fate a session proposes for David to decide.
pub fn review<S: Store>(store: &mut S, card: &Card) -> Result<Value, Refused> {
    let path = card.file("loop")?;
    if !store.exists(&path) {
        return Ok(Value::Null);
    }
    let told = read(store, &path)?;
    let rows = at(&told, "findings")?;
    let mut decided = Vec::new();
    for fate in crate::value::texts(at(&card.raw, "fates")?)? {
        let mut n = 0i128;
        for f in items(rows)? {
            let said = match f.get("fate") {
                Some(one) if one.truthy() => got(one, "fate"),
                _ => Value::Null,
            };
            if let Value::Text(word) = said {
                if word.as_str() == fate.as_str() {
                    n += 1;
                }
            }
        }
        decided.push((fate, pyjson::int(n)));
    }
    let mut waiting = 0i128;
    for f in items(rows)? {
        if !got(f, "fate").truthy() {
            waiting += 1;
        }
    }
    Ok(object(vec![
        ("about", got(&told, "about")),
        ("reviews", match told.get("reviews") {
            Some(found) => found.clone(),
            None => Value::List(Vec::new()),
        }),
        ("decided", Value::Object(decided)),
        ("waiting", pyjson::int(waiting)),
        ("findings", rows.clone()),
    ]))
}

/// What the scorecard is asked: the results folder, the requirements file and where to write; and the class's
/// weights file and the table in it, engine/engine.json's `score.weights_key`.
pub struct Asked {
    pub results: String,
    pub requirements: String,
    pub weights: String,
    pub weights_key: String,
}

/// Everything of the scorecard but the stamp: the designs, how often each comes first, the twin's trust, the
/// requirements, the stages and the loop.
pub fn card<S: Store>(store: &mut S, card: &Card, asked: &Asked) -> Result<Vec<(String, Value)>, Refused> {
    let weights = at(&read(store, &asked.weights)?, &asked.weights_key)?.clone();
    let folder = card.file("bench")?;
    let reference = read(store, &format!("{}/{}.json", folder, card.file("reference")?))?;
    let base = at(&reference, "figures")?.clone();
    let mut designs = Vec::new();
    for path in crate::value::matching(store, &folder, "", ".json")? {
        let kept = read(store, &path)?;
        designs.push(design(card, &weights, &path, &kept, &base)?);
    }
    sort_designs(&mut designs)?;
    let findings = read(store, &format!("{}/{}", asked.results, card.file("findings")?))?;
    let found = at(&findings, "stations")?.clone();
    let mut kept = vec![(
        String::from("device"),
        read(store, &card.file("device")?)?,
    )];
    let wanted = crate::value::texts(at(&card.files, "kept")?)?;
    for path in crate::value::matching(store, &asked.results, "", ".json")? {
        let stem = crate::value::stem_of(&path);
        let mut wanted_here = false;
        for one in &wanted {
            if one.as_str() == stem {
                wanted_here = true;
            }
        }
        if wanted_here {
            kept.push((String::from(stem), read(store, &path)?));
        }
    }
    let box_path = format!("{}/{}", asked.results, card.file("box")?);
    if store.exists(&box_path) {
        kept.push((String::from("box"), read(store, &box_path)?));
    }
    let kept = Value::Object(kept);
    let first = steady(card, &designs)?;
    let trusted = trust(store, card)?;
    let told = read(store, &asked.requirements)?;
    let required = demands(store, card, &told, &found, &kept)?;
    let staged = stages(store, card)?;
    let reviewed = review(store, card)?;
    Ok(vec![
        (String::from("designs"), Value::List(designs)),
        (String::from("first_under_any_weights"), first),
        (String::from("trust"), trusted),
        (String::from("requirements"), required),
        (String::from("stages"), staged),
        (String::from("loop"), reviewed),
    ])
}

/// What bench/scorecard.py prints after it writes the card.
pub fn said(whole: &Value) -> Result<Vec<String>, Refused> {
    let designs = items(at(whole, "designs")?)?;
    let mut ranked = 0;
    for d in designs {
        if at(d, "ranked")?.truthy() {
            ranked += 1;
        }
    }
    let mut out = vec![format!(
        "{} designs, {} of them ranked. First under any weights: {}",
        designs.len(),
        ranked,
        pyjson::repr(at(whole, "first_under_any_weights")?)
    )];
    for (part, cell) in fields(at(at(whole, "requirements")?, "parts")?)? {
        let mut name = part.clone();
        while name.chars().count() < 10 {
            name.push(' ');
        }
        out.push(format!("  {} {}", name, pyjson::repr(cell)));
    }
    Ok(out)
}
