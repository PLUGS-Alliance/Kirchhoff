//! One run's files, gathered into one bundle: the view model that the page draws.
//!
//! Every input comes with its role (a key of the request's `files`, or `trace:N` and `watch:N`), its path and its
//! sha256. A role that is missing leaves its part of the bundle empty and is listed under `missing`: the page says
//! what it lacks rather than stopping.

use crate::util::{at, copy, f, fields, items, n, num, opt, round, t, text, texts};
use pyjson::Value;

pub struct Input {
    pub role: String,
    pub path: String,
    pub sha256: String,
    pub text: String,
}

struct Files<'a> {
    inputs: &'a [Input],
    parsed: Vec<(String, Value)>,
    faults: Vec<String>,
}

impl<'a> Files<'a> {
    fn new(inputs: &'a [Input]) -> Files<'a> {
        let mut parsed = Vec::new();
        let mut faults = Vec::new();
        for i in inputs {
            if i.path.ends_with(".json") {
                match pyjson::loads(&i.text) {
                    Ok(v) => parsed.push((i.role.clone(), v)),
                    Err(e) => faults.push(format!("{}: {}", i.path, e.text())),
                }
            }
        }
        Files { inputs: inputs, parsed: parsed, faults: faults }
    }

    fn json(&self, role: &str) -> Option<&Value> {
        for (r, v) in &self.parsed {
            if r == role {
                return Some(v);
            }
        }
        None
    }

    fn raw(&self, role: &str) -> Option<&Input> {
        for i in self.inputs {
            if i.role == role {
                return Some(i);
            }
        }
        None
    }
}

/// A finding's headroom under its limit, as a share of the limit: (limit - value) / limit for "at most", and
/// (value - limit) / limit for "at least". None where the limit is 0 or a figure is missing.
pub fn headroom(value: Option<f64>, limit: Option<f64>, sense: &str) -> Option<f64> {
    match (value, limit) {
        (Some(v), Some(l)) if l != 0.0 => {
            if sense == "at most" {
                Some((l - v) / l.abs())
            } else if sense == "at least" {
                Some((v - l) / l.abs())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The station that a run's station id stands for: the longest id of bench/stations.json that is the run's id or
/// begins it followed by `-` (so `trip-deep-short-hydro-one` stands for `trip`), and the profile at its end, if any.
pub fn base_of(id: &str, known: &[String], profiles: &[String]) -> (String, String) {
    let mut profile = String::new();
    for p in profiles {
        let tail = format!("-{}", p);
        if id.ends_with(&tail) && p.len() > profile.len() {
            profile = p.clone();
        }
    }
    let mut best = String::new();
    for k in known {
        let fits = id == k.as_str() || id.starts_with(&format!("{}-", k));
        if fits && k.len() > best.len() {
            best = k.clone();
        }
    }
    (best, profile)
}

/// A sheet's sentence names figures of the device file in braces, as `{panel.best_voltage}`: this puts each figure in.
/// A figure is a list whose first item is its text, or a text or a number. A name the device file doesn't have stays as it
/// is, braces and all, so a reader sees what is missing.
pub fn put_figures(said: &str, device: &Value) -> String {
    let mut out = String::new();
    let mut name = String::new();
    let mut inside = false;
    for c in said.chars() {
        if inside {
            if c == '}' {
                match figure_at(device, &name) {
                    Some(f) => out.push_str(&f),
                    None => {
                        out.push('{');
                        out.push_str(&name);
                        out.push('}');
                    }
                }
                name = String::new();
                inside = false;
            } else {
                name.push(c);
            }
        } else if c == '{' {
            inside = true;
        } else {
            out.push(c);
        }
    }
    if inside {
        out.push('{');
        out.push_str(&name);
    }
    out
}

fn figure_at(device: &Value, path: &str) -> Option<String> {
    // A name that begins with a part, as `{U2.value}`, reads that part; any other reads the device file from its top.
    let mut v = device;
    let mut first = true;
    for key in path.split('.') {
        v = match (first, device.get("parts").and_then(|ps| ps.get(key))) {
            (true, Some(part)) => part,
            _ => v.get(key)?,
        };
        first = false;
    }
    match v {
        Value::List(xs) => xs.first().map(|x| text(Some(x))),
        Value::Text(t) => Some(t.clone()),
        Value::Int(i) => Some(i.clone()),
        _ => None,
    }
}

/// An object with one field set, the rest as they were.
fn with_field(v: &Value, key: &str, value: Value) -> Value {
    let mut out: Vec<(String, Value)> = Vec::new();
    let mut found = false;
    for (k, x) in fields(Some(v)) {
        if k == key {
            out.push((String::from(k), value.clone()));
            found = true;
        } else {
            out.push((String::from(k), x.clone()));
        }
    }
    if !found {
        out.push((String::from(key), value));
    }
    Value::Object(out)
}

/// verdicts.txt: blocks that begin `== name`, the next line saying PASS or FAIL. Returns (name, verdict, first line).
pub fn verdicts(text: &str) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    let mut name: Option<String> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("== ") {
            name = Some(String::from(rest.trim()));
            continue;
        }
        if let Some(nm) = name.take() {
            let verdict = if line.contains("FAIL") {
                "fail"
            } else if line.contains("PASS") {
                "pass"
            } else {
                "said"
            };
            out.push((nm, String::from(verdict), String::from(line.trim())));
        }
    }
    out
}

pub struct Facts {
    pub design_stage: i64,
    pub design_score_key: String,
    pub trace_from: f64,
    pub trace_to: f64,
    pub trace_most: usize,
    pub top_stuffs: usize,
}

impl Facts {
    pub fn read(v: &Value) -> Result<Facts, String> {
        let need = |path: &[&str]| -> Result<f64, String> {
            match num(at(v, path)) {
                Some(x) => Ok(x),
                None => Err(format!("runview.json has no number at {}", path.join("."))),
            }
        };
        let key = text(v.get("design_score_key"));
        if key.is_empty() {
            return Err(String::from("runview.json has no design_score_key"));
        }
        Ok(Facts {
            design_stage: need(&["design_stage"])? as i64,
            design_score_key: key,
            trace_from: need(&["trace", "from"])?,
            trace_to: need(&["trace", "to"])?,
            trace_most: need(&["trace", "most"])? as usize,
            top_stuffs: need(&["top_stuffs"])? as usize,
        })
    }
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    pyjson::object(pairs)
}

/// The bundle. `commit` is what the command line read from git, or "".
pub fn compose(inputs: &[Input], facts: &Facts, commit: &str) -> Result<Value, String> {
    let files = Files::new(inputs);
    let request = match files.json("request") {
        Some(r) => r,
        None => return Err(String::from("the run has no request.json")),
    };
    let profiles: Vec<String> = items(request.get("profiles")).iter().map(|p| text(Some(p))).collect();
    let empty = Value::Null;
    let device = files.json("device").unwrap_or(&empty);
    let sheets = files.json("sheets").unwrap_or(&empty);

    // Blocks of the schematic, and each part's block.
    let mut blocks: Vec<(String, String, String, Vec<String>)> = Vec::new();
    for b in items(sheets.get("blocks")) {
        // A block's parts are the keys of its place map: each part's place on the schematic.
        let parts: Vec<String> = fields(b.get("parts")).iter().map(|(k, _)| String::from(*k)).collect();
        blocks.push((text(b.get("id")), text(b.get("name")), put_figures(&text(b.get("does")), device), parts));
    }
    let block_of = |part: &str| -> String {
        for (id, _, _, parts) in &blocks {
            for p in parts {
                if p == part {
                    return id.clone();
                }
            }
        }
        String::new()
    };

    // Stations: what bench/stations.json says of each, then each run of one in findings.json and verdicts.txt.
    let catalogue = files.json("stations");
    let mut known: Vec<String> = Vec::new();
    if let Some(c) = catalogue {
        for s in items(c.get("stations")) {
            known.push(text(s.get("id")));
        }
    }
    let about_station = |base: &str| -> Value {
        if let Some(c) = catalogue {
            for s in items(c.get("stations")) {
                if text(s.get("id")) == base {
                    return s.clone();
                }
            }
        }
        Value::Null
    };

    // Each finding gets an id `station#k`, and each thing it stands on (part:X, net:Y, device) collects the ids.
    let mut on_index: Vec<(String, Vec<String>)> = Vec::new();
    let mut stations_out = Vec::new();
    let mut gates_failed = Vec::new();
    let mut seen_ids: Vec<String> = Vec::new();
    let mut findings_count = 0;
    if let Some(fd) = files.json("findings") {
        for s in items(fd.get("stations")) {
            let id = text(s.get("station"));
            seen_ids.push(id.clone());
            let (base, profile) = base_of(&id, &known, &profiles);
            let verdict = text(s.get("verdict"));
            let mut found = Vec::new();
            let mut k = 0;
            for x in items(s.get("findings")) {
                k += 1;
                findings_count += 1;
                let fid = format!("{}#{}", id, k);
                let sense = text(x.get("sense"));
                let value = num(x.get("value"));
                let limit = num(x.get("limit"));
                let room = headroom(value, limit, &sense);
                let mut ons = Vec::new();
                for o in items(x.get("on")) {
                    let key = text(Some(o));
                    ons.push(key.clone());
                    let mut placed = false;
                    for entry in on_index.iter_mut() {
                        if entry.0 == key {
                            entry.1.push(fid.clone());
                            placed = true;
                        }
                    }
                    if !placed {
                        on_index.push((key, vec![fid.clone()]));
                    }
                }
                found.push(obj(vec![
                    ("id", t(&fid)),
                    ("on", texts(&ons)),
                    ("what", copy(x.get("what"))),
                    ("value", copy(x.get("value"))),
                    ("limit", copy(x.get("limit"))),
                    ("unit", copy(x.get("unit"))),
                    ("sense", t(&sense)),
                    ("holds", copy(x.get("holds"))),
                    ("headroom", opt(room.map(|r| round(r, 4)))),
                ]));
            }
            if verdict != "pass" {
                gates_failed.push(obj(vec![
                    ("station", t(&id)),
                    ("base", t(&base)),
                    ("profile", t(&profile)),
                    ("verdict", t(&verdict)),
                    ("says", copy(s.get("says"))),
                ]));
            }
            stations_out.push(obj(vec![
                ("id", t(&id)),
                ("base", t(&base)),
                ("profile", t(&profile)),
                ("verdict", t(&verdict)),
                ("says", copy(s.get("says"))),
                ("seconds", copy(s.get("seconds"))),
                ("figures", copy(s.get("figures"))),
                ("findings", Value::List(found)),
            ]));
        }
    }
    if let Some(v) = files.raw("verdicts") {
        for (name, verdict, line) in verdicts(&v.text) {
            if seen_ids.iter().any(|s| *s == name) {
                continue;
            }
            seen_ids.push(name.clone());
            let (base, profile) = base_of(&name, &known, &profiles);
            if verdict == "fail" {
                gates_failed.push(obj(vec![
                    ("station", t(&name)),
                    ("base", t(&base)),
                    ("profile", t(&profile)),
                    ("verdict", t(&verdict)),
                    ("says", t(&line)),
                ]));
            }
            stations_out.push(obj(vec![
                ("id", t(&name)),
                ("base", t(&base)),
                ("profile", t(&profile)),
                ("verdict", t(&verdict)),
                ("says", t(&line)),
                ("seconds", Value::Null),
                ("figures", Value::Null),
                ("findings", Value::List(Vec::new())),
            ]));
        }
    }
    let mut catalogue_out = Vec::new();
    for k in &known {
        catalogue_out.push(about_station(k));
    }
    let ids_on = |key: &str| -> Vec<String> {
        for (k, ids) in &on_index {
            if k == key {
                return ids.clone();
            }
        }
        Vec::new()
    };

    // Parts: the device file's, with block, type, the type's maker and number, pins, findings and mass.
    let materials = files.json("materials");
    let mut parts_out = Vec::new();
    let mut nets_members: Vec<(String, Vec<String>)> = Vec::new();
    for (part, p) in fields(device.get("parts")) {
        let type_name = text(p.get("type"));
        let ty = at(device, &["types", type_name.as_str()]);
        let mut pins = Vec::new();
        for (pin, net) in fields(p.get("pins")) {
            let net = text(Some(net));
            pins.push((String::from(pin), t(&net)));
            let member = format!("{}.{}", part, pin);
            let mut placed = false;
            for entry in nets_members.iter_mut() {
                if entry.0 == net {
                    entry.1.push(member.clone());
                    placed = true;
                }
            }
            if !placed {
                nets_members.push((net.clone(), vec![member]));
            }
        }
        let mut grams = 0.0;
        let mut stuffs: Vec<(String, f64)> = Vec::new();
        let mut marks: Vec<(String, f64)> = Vec::new();
        let mut place = String::new();
        if let Some(m) = materials {
            for row in items(m.get("rows")) {
                if text(row.get("what")) != part {
                    continue;
                }
                let g = num(row.get("grams")).unwrap_or(0.0);
                grams += g;
                place = text(row.get("place"));
                add(&mut stuffs, &text(row.get("stuff")), g);
                add(&mut marks, &text(row.get("mark")), g);
            }
        }
        let stream = match materials {
            Some(m) => text(at(m, &["places", place.as_str(), "stream"])),
            None => String::new(),
        };
        let mut stuff_out = Vec::new();
        for (s, g) in &stuffs {
            stuff_out.push((s.clone(), f(round(*g, 4))));
        }
        let mut mark_out = Vec::new();
        for (s, g) in &marks {
            mark_out.push((s.clone(), f(round(*g, 4))));
        }
        let key = format!("part:{}", part);
        parts_out.push(obj(vec![
            ("ref", t(part)),
            ("block", t(&block_of(part))),
            ("type", t(&type_name)),
            ("value", copy(p.get("value"))),
            ("number", match ty {
                Some(x) => copy(x.get("part")),
                None => Value::Null,
            }),
            ("maker", match ty {
                Some(x) => copy(x.get("maker")),
                None => Value::Null,
            }),
            ("land", match ty {
                Some(x) => copy(x.get("land")),
                None => Value::Null,
            }),
            ("source", match ty {
                Some(x) => copy(x.get("source")),
                None => Value::Null,
            }),
            ("mark", match ty {
                Some(x) => copy(x.get("mark")),
                None => Value::Null,
            }),
            ("pins", Value::Object(pins)),
            ("findings", texts(&ids_on(&key))),
            ("grams", f(round(grams, 4))),
            ("place", t(&place)),
            ("stream", t(&stream)),
            ("stuffs", Value::Object(stuff_out)),
            ("marks", Value::Object(mark_out)),
        ]));
    }

    // Nets: the device file's, with the pins on each and the findings on it.
    let mut nets_out = Vec::new();
    for net in items(device.get("nets")) {
        let name = text(net.get("name"));
        let mut members = Vec::new();
        for (k, m) in &nets_members {
            if *k == name {
                members = m.clone();
            }
        }
        nets_out.push(obj(vec![
            ("name", t(&name)),
            ("kind", copy(net.get("kind"))),
            ("amps", copy(net.get("amps"))),
            ("why", copy(net.get("why"))),
            ("pins", texts(&members)),
            ("findings", texts(&ids_on(&format!("net:{}", name)))),
        ]));
    }

    // Blocks with their parts' findings.
    let mut blocks_out = Vec::new();
    for (id, name, does, parts) in &blocks {
        let mut ids: Vec<String> = Vec::new();
        for p in parts {
            for fid in ids_on(&format!("part:{}", p)) {
                if !ids.iter().any(|x| *x == fid) {
                    ids.push(fid);
                }
            }
        }
        blocks_out.push(obj(vec![
            ("id", t(id)),
            ("name", t(name)),
            ("does", t(does)),
            ("parts", texts(parts)),
            ("findings", texts(&ids)),
        ]));
    }

    // The integrated score.
    let stages = files.json("stages");
    let weights = files.json("weights");
    let weights_for = text(request.get("weights_for"));
    let design_score = files.json("design_score").and_then(|d| num(d.get(facts.design_score_key.as_str())));
    let mut stage_rows = Vec::new();
    let mut score_in = Vec::new();
    let mut trust = Value::Null;
    if let Some(st) = stages {
        for s in items(st.get("stages")) {
            let k = num(s.get("stage")).unwrap_or(0.0) as i64;
            let verdict = text(s.get("verdict"));
            if verdict == "fail" {
                for fl in items(s.get("failed")) {
                    let station = text(Some(fl));
                    let already = gates_failed.iter().any(|g| text(g.get("station")) == station);
                    if !already {
                        gates_failed.push(obj(vec![
                            ("station", t(&station)),
                            ("stage", n(k as usize)),
                            ("verdict", t("fail")),
                            ("says", t("")),
                        ]));
                    }
                }
            }
            let own = num(s.get("score"));
            let s_value = if k == facts.design_stage { design_score } else { own };
            if k == facts.design_stage {
                trust = obj(vec![("catch", opt(own)), ("pool", copy(s.get("pool")))]);
            }
            let mut w = None;
            let mut weight_row = Value::Null;
            if let Some(wf) = weights {
                for ws in items(at(wf, &[weights_for.as_str(), "stages"])) {
                    if num(ws.get("stage")).map(|x| x as i64) == Some(k) {
                        w = num(ws.get("W"));
                        weight_row = obj(vec![
                            ("do", copy(ws.get("do"))),
                            ("fix", copy(ws.get("fix"))),
                            ("harm", copy(ws.get("harm"))),
                            ("W", copy(ws.get("W"))),
                            ("top", copy(ws.get("top"))),
                        ]);
                    }
                }
            }
            score_in.push(crate::score::Stage { stage: k, s: s_value.unwrap_or(0.0), w: w.unwrap_or(0.0) });
            stage_rows.push((k, s.clone(), s_value, weight_row));
        }
    }
    let held = gates_failed.is_empty();
    let c = crate::score::composite(&score_in, held);
    let mut stage_out = Vec::new();
    for (k, s, s_value, weight_row) in &stage_rows {
        let mut row = None;
        for r in &c.rows {
            if r.stage == *k {
                row = Some(r);
            }
        }
        stage_out.push(obj(vec![
            ("stage", n(*k as usize)),
            ("name", copy(s.get("name"))),
            ("title", copy(s.get("title"))),
            ("verdict", copy(s.get("verdict"))),
            ("S", opt(row.map(|r| round(r.s, 4)))),
            ("S_from", t(if *k == facts.design_stage { "design" } else { "stage" })),
            ("own", copy(s.get("score"))),
            ("given", opt(*s_value)),
            ("share", opt(row.map(|r| round(r.share, 4)))),
            ("points", opt(row.map(|r| round(r.points, 4)))),
            ("says", copy(s.get("says"))),
            ("rev", copy(s.get("rev"))),
            ("physical", copy(s.get("physical"))),
            ("why_not_yet", copy(s.get("why_not_yet"))),
            ("finding", copy(s.get("finding"))),
            ("dollars", weight_row.clone()),
        ]));
    }
    let score_out = obj(vec![
        ("score", f(round(c.score, 4))),
        ("A", f(c.a)),
        ("Q", f(round(c.q, 4))),
        ("if_gates_held", f(round(c.held, 4))),
        ("gates_failed", Value::List(gates_failed)),
        ("stages", Value::List(stage_out)),
        ("trust", trust),
        ("design", match files.json("design_score") {
            Some(d) => obj(vec![
                ("score", copy(d.get("score"))),
                ("completeness", copy(d.get("completeness"))),
                ("bench_version", copy(d.get("bench_version"))),
                ("safety", copy(d.get("safety"))),
                ("index", copy(d.get("index"))),
                ("figures", copy(d.get("figures"))),
                ("least_margin", copy(d.get("least_margin"))),
            ]),
            None => Value::Null,
        }),
        ("weights", match weights {
            Some(wf) => obj(vec![
                ("for", t(&weights_for)),
                ("label", copy(at(wf, &[weights_for.as_str(), "label"]))),
                ("as_of", copy(wf.get("as_of"))),
                ("about", copy(wf.get("about"))),
                ("source", copy(wf.get("source"))),
            ]),
            None => Value::Null,
        }),
    ]);

    // Requirements: the scorecard's rows, each check led to the findings it reads.
    let mut reqs = Vec::new();
    if let Some(sc) = files.json("scorecard") {
        for r in items(at(sc, &["requirements", "rows"])) {
            let mut checks = Vec::new();
            for ch in items(r.get("checks")) {
                let station = text(ch.get("station"));
                let what = text(ch.get("what"));
                let mut ids = Vec::new();
                for s in &stations_out {
                    if text(s.get("base")) != station && text(s.get("id")) != station {
                        continue;
                    }
                    for x in items(s.get("findings")) {
                        if text(x.get("what")) == what {
                            ids.push(text(x.get("id")));
                        }
                    }
                }
                checks.push(obj(vec![("station", t(&station)), ("what", t(&what)), ("findings", texts(&ids))]));
            }
            reqs.push(obj(vec![
                ("part", copy(r.get("part"))),
                ("id", copy(r.get("id"))),
                ("title", copy(r.get("title"))),
                ("asks", copy(r.get("asks"))),
                ("state", copy(r.get("state"))),
                ("how", copy(r.get("how"))),
                ("to_do", copy(r.get("to_do"))),
                ("holds", copy(r.get("holds"))),
                ("source", copy(r.get("source"))),
                ("checks", Value::List(checks)),
            ]));
        }
    }
    let req_parts = match files.json("scorecard") {
        Some(sc) => copy(at(sc, &["requirements", "parts"])),
        None => Value::Null,
    };

    // Circularity: the materials file and stage 5's teardown.
    let circular = match materials {
        Some(m) => {
            let mut stuffs: Vec<(String, f64, Value)> = Vec::new();
            for (k, v) in fields(m.get("stuffs")) {
                stuffs.push((String::from(k), num(v.get("grams")).unwrap_or(0.0), copy(v.get("marks"))));
            }
            stuffs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let mut top = Vec::new();
            for (k, g, marks) in stuffs.iter().take(facts.top_stuffs) {
                top.push(obj(vec![("stuff", t(k)), ("grams", f(round(*g, 2))), ("marks", marks.clone())]));
            }
            let mut critical = Vec::new();
            for (k, v) in fields(m.get("critical")) {
                critical.push(obj(vec![
                    ("key", t(k)),
                    ("list", copy(v.get("list"))),
                    ("date", copy(v.get("date"))),
                    ("url", copy(v.get("url"))),
                    ("grams", copy(v.get("grams"))),
                    ("metals", copy(v.get("metals"))),
                ]));
            }
            let td = files.json("teardown");
            obj(vec![
                ("mass", copy(m.get("mass"))),
                ("sure", copy(m.get("sure"))),
                ("places", copy(m.get("places"))),
                ("stuffs", Value::List(top)),
                ("critical", Value::List(critical)),
                ("stream", copy(m.get("stream"))),
                ("worth", match m.get("worth") {
                    Some(w) => obj(vec![
                        ("metals_cad", copy(w.get("metals_cad"))),
                        ("paid_cad", copy(w.get("paid_cad"))),
                        ("paid", copy(w.get("paid"))),
                    ]),
                    None => Value::Null,
                }),
                ("measured", copy(m.get("measured"))),
                ("teardown", match td {
                    Some(d) => obj(vec![
                        ("says", copy(d.get("says"))),
                        ("score", copy(d.get("score"))),
                        ("steps", copy(d.get("steps"))),
                        ("streams", copy(d.get("streams"))),
                        ("swaps", copy(d.get("swaps"))),
                        ("figures", copy(d.get("figures"))),
                        ("balance", copy(d.get("balance"))),
                        ("tools", copy(d.get("tools"))),
                    ]),
                    None => Value::Null,
                }),
            ])
        }
        None => Value::Null,
    };

    // Firmware and simulation.
    let mut traces = Vec::new();
    let mut i = 0;
    loop {
        i += 1;
        let role = format!("trace:{}", i);
        let input = match files.raw(&role) {
            Some(x) => x,
            None => break,
        };
        let about = items(request.get("traces"));
        let asked = if i <= about.len() { about[i - 1].clone() } else { Value::Null };
        // A run that made its own traces kept what the station printed: its line for this side stands as `said`.
        let meta = match files.raw(&format!("said:{}", i)) {
            Some(printed) => match crate::plan::said_line(&printed.text, &text(asked.get("side"))) {
                Some(line) => with_field(&asked, "said", Value::Text(line)),
                None => asked,
            },
            None => asked,
        };
        // A trace may name its own window, [from, to], in its first column's unit; else runview.json's.
        let window = items(meta.get("window"));
        let (from, to) = if window.len() == 2 {
            (num(Some(window[0])).unwrap_or(facts.trace_from), num(Some(window[1])).unwrap_or(facts.trace_to))
        } else {
            (facts.trace_from, facts.trace_to)
        };
        let cut = crate::trace::cut(&input.text, from, to, facts.trace_most);
        let watch = match files.raw(&format!("watch:{}", i)) {
            Some(w) => crate::trace::to_value("watch", &w.path, &crate::trace::cut(&w.text, from, to, facts.trace_most)),
            None => Value::Null,
        };
        traces.push(obj(vec![
            ("about", meta.clone()),
            ("trace", crate::trace::to_value(&text(meta.get("name")), &input.path, &cut)),
            ("watch", watch),
        ]));
    }
    let firmware = obj(vec![
        ("release", copy(files.json("release"))),
        ("station", copy(files.json("firmware"))),
        ("trip", copy(files.json("trip"))),
        ("worst_island", copy(files.json("worst_island"))),
        ("traces", Value::List(traces)),
    ]);
    let simulation = obj(vec![("circuit", copy(files.json("circuit").and_then(|c| c.get("runs"))))]);

    // The board.
    let board = match files.raw("board") {
        Some(b) => crate::board::to_value(&crate::board::read(&b.text)),
        None => Value::Null,
    };

    // The stamp: every input by path and sha256, and what the request and the specification say.
    let mut stamp_inputs = Vec::new();
    for i in inputs {
        stamp_inputs.push(obj(vec![("role", t(&i.role)), ("path", t(&i.path)), ("sha256", t(&i.sha256)), ("bytes", n(i.text.len()))]));
    }
    let scorecard_stamp = files.json("scorecard").and_then(|s| s.get("stamp"));
    let stamp = obj(vec![
        ("commit", t(commit)),
        ("inputs", Value::List(stamp_inputs)),
        ("specification", copy(scorecard_stamp.and_then(|s| s.get("specification")))),
        ("limits", copy(scorecard_stamp.and_then(|s| s.get("limits")))),
        ("tests", copy(scorecard_stamp.and_then(|s| s.get("tests")))),
        ("proved", copy(scorecard_stamp.and_then(|s| s.get("proved")))),
        ("faults", texts(&files.faults)),
    ]);

    let mut missing = Vec::new();
    for (role, _) in fields(request.get("files")) {
        if files.raw(role).is_none() {
            missing.push(String::from(role));
        }
    }

    Ok(obj(vec![
        ("run", obj(vec![
            ("id", copy(request.get("id"))),
            ("asked_by", copy(request.get("asked_by"))),
            ("asked", copy(request.get("asked"))),
            ("made", copy(request.get("made"))),
            ("class", copy(request.get("class"))),
            ("design", copy(request.get("design"))),
            ("device", copy(device.get("name"))),
            ("about", copy(device.get("about"))),
            ("rating", copy(device.get("rating"))),
            ("profiles", copy(request.get("profiles"))),
            ("stages", copy(request.get("stages"))),
            ("seed", copy(request.get("seed"))),
            ("note", copy(request.get("note"))),
            // What `runview run` did, when it made this run's results: its commit, its key, its steps and their times.
            ("rerun", copy(files.json("rerun"))),
        ])),
        ("score", score_out),
        ("blocks", Value::List(blocks_out)),
        ("parts", Value::List(parts_out)),
        ("nets", Value::List(nets_out)),
        ("stations", Value::List(stations_out)),
        ("catalogue", Value::List(catalogue_out)),
        ("findings", n(findings_count)),
        ("device_findings", texts(&ids_on("device"))),
        ("requirements", obj(vec![("parts", req_parts), ("rows", Value::List(reqs))])),
        ("circular", circular),
        ("firmware", firmware),
        ("simulation", simulation),
        ("board", board),
        ("stamp", stamp),
        ("missing", texts(&missing)),
    ]))
}

fn add(list: &mut Vec<(String, f64)>, key: &str, g: f64) {
    for e in list.iter_mut() {
        if e.0 == key {
            e.1 += g;
            return;
        }
    }
    list.push((String::from(key), g));
}
