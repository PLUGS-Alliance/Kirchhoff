//! What every stage shares, as `stages/common.py` has it: the stamp, the log of JSON lines, the percentiles, the
//! register of predictions with its hash, the detection score and the summary.

use crate::sha;
use crate::value::{f, i, obj, s, Value};
use std::fs;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};


pub fn read(root: &str, path: &str) -> String {
    match fs::read_to_string(format!("{}/{}", root, path)) {
        Ok(text) => text,
        Err(_) => panic!("cannot read {}", path),
    }
}

pub fn read_bytes(root: &str, path: &str) -> Vec<u8> {
    match fs::read(format!("{}/{}", root, path)) {
        Ok(bytes) => bytes,
        Err(_) => panic!("cannot read {}", path),
    }
}

pub fn load(root: &str, path: &str) -> Value {
    match crate::value::parse(&read(root, path)) {
        Ok(v) => v,
        Err(why) => panic!("{}: {}", path, why),
    }
}

/// The names in a folder, files and folders both; none if it isn't there.
pub fn names(path: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries {
            if let Ok(entry) = entry {
                let name = entry.file_name().to_string_lossy().to_string();
                let folder = match entry.file_type() {
                    Ok(kind) => kind.is_dir(),
                    Err(_) => false,
                };
                out.push((name, folder));
            }
        }
    }
    out
}

/// The paths a pattern `dir/*.ext` or `dir/*` names, relative to the root, as Python's `Path.glob` finds them.
pub fn glob_one(root: &str, pattern: &str) -> Vec<String> {
    let cut = pattern.rfind('/').unwrap();
    let folder = &pattern[..cut];
    let tail = &pattern[cut + 1..];
    let mut out = Vec::new();
    if !tail.starts_with('*') {
        // A name with no star is that one file, if it is there.
        if fs::metadata(format!("{}/{}", root, pattern)).is_ok() {
            out.push(String::from(pattern));
        }
        return out;
    }
    let suffix = &tail[1..];
    for (name, _) in names(&format!("{}/{}", root, folder)) {
        if name.ends_with(suffix) {
            out.push(format!("{}/{}", folder, name));
        }
    }
    out
}

/// Every `.json` below a folder, at any depth, as `Path.glob('**/*.json')` finds them.
fn glob_deep(root: &str, folder: &str, ending: &str, out: &mut Vec<String>) {
    for (name, is_folder) in names(&format!("{}/{}", root, folder)) {
        let path = format!("{}/{}", folder, name);
        if is_folder {
            glob_deep(root, &path, ending, out);
        } else if name.ends_with(ending) {
            out.push(path);
        }
    }
}

/// Paths in the order of Python's `sorted` on `Path`: part by part.
pub fn sort_paths(paths: &mut Vec<String>) {
    paths.sort_by(|a, b| {
        let pa: Vec<&str> = a.split('/').collect();
        let pb: Vec<&str> = b.split('/').collect();
        pa.cmp(&pb)
    });
}

/// The revision of the Specification that a run is graded against, in one line, and its file.
pub fn specification(root: &str) -> (String, Value) {
    let spec = load(root, "requirements/specification.json");
    let line = format!(
        "{}, {} {}, {}@{}",
        spec.at("name").text(),
        spec.at("class").text(),
        spec.at("rev").text(),
        spec.at("repository").text(),
        spec.at("commit").text()
    );
    (line, spec)
}

/// The stamp: the Specification, the test list, the graders, the pool and the weights, each by a hash of its files.
/// `limits` is where the limits file is, from the root, as the Specification port names it (//spec/pinned's
/// `limits_path`): this library reads files but does not know where the port keeps them.
pub fn stamp(root: &str, limits: &str) -> Value {
    let (line, spec) = specification(root);
    let class = String::from(spec.at("class").text());
    // What the stamp names is written once, in engine/engine.json's `stamp`, for the engine, the Python stages and these alike.
    let engine = load(root, "engine/engine.json");
    let facts = engine.at("stamp");
    let digits = facts.at("digits").int() as usize;
    let mut pool = Vec::new();
    for folder in facts.at("pool").list() {
        glob_deep(root, folder.text(), facts.at("pool_files").text(), &mut pool);
    }
    sort_paths(&mut pool);
    let mut grader = Vec::new();
    for pattern in facts.at("graders").list() {
        let mut found = glob_one(root, pattern.text());
        grader.append(&mut found);
    }
    sort_paths(&mut grader);
    let mut all = Vec::new();
    for p in &grader {
        all.extend_from_slice(&read_bytes(root, p));
    }
    let mut pooled = Vec::new();
    for p in &pool {
        pooled.extend_from_slice(&read_bytes(root, p));
    }
    // The weights are the score's: engine/engine.json's score.weights.
    let told = engine.at("score").at("weights").text();
    let weights = if fs::metadata(format!("{}/{}", root, told)).is_ok() { told } else { facts.at("weights_else").text() };
    let tests = facts.at("tests").text().replace("{class}", &class);
    let mut whole = obj(vec![
        ("specification", s(&line)),
        ("specification_files", spec.at("files").clone()),
        ("limits", s(&format!("{}@{}", limits, sha::short(&read_bytes(root, limits), digits)))),
        ("tests", s(&format!("{}@{}", tests, sha::short(&read_bytes(root, &tests), digits)))),
        ("bench", s(&format!("{} files of graders@{}", grader.len(), sha::short(&all, digits)))),
        ("pool", s(&format!("{} files@{}", pool.len(), sha::short(&pooled, digits)))),
        ("weights", s(&format!("{}@{}", weights, sha::short(&read_bytes(root, weights), digits)))),
    ]);
    let id = sha::short(whole.dumps(false, true).as_bytes(), digits);
    whole.set("id", s(&id));
    whole
}

/// Whether a score row carries a full stamp: each of `keys`, engine/engine.json's `stamp.keys`, with a true value.
pub fn stamped(row: &Value, keys: &[String]) -> bool {
    match row.get("stamp") {
        Some(st) => {
            for k in keys {
                match st.get(k) {
                    Some(v) => {
                        if !v.truth() {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        }
        None => false,
    }
}

/// A stage's number, name and title.
#[derive(Clone)]
pub struct Stage {
    pub n: i64,
    pub name: String,
    pub title: String,
    pub physical: String,
    pub rev: String,
}

impl Stage {
    pub fn from(v: &Value) -> Stage {
        Stage {
            n: v.at("n").int(),
            name: String::from(v.at("name").text()),
            title: String::from(v.at("title").text()),
            physical: String::from(v.at("physical").text()),
            rev: String::from(v.at("rev").text()),
        }
    }
}

pub struct Context {
    pub quick: bool,
    pub seed: u64,
    pub root: String,
    pub out: String,
    pub device: Value,
    pub stamp: Value,
    /// The fields every score's stamp must have: engine/engine.json's `stamp.keys`.
    pub keys: Vec<String>,
    /// The Specification's rules under its default profile, each as its figure's text ("300 s"), which the binary reads
    /// through the Specification port; or why they could not be read.
    pub rules: Result<Vec<(String, String)>, String>,
}

impl Context {
    /// `limits` is the limits file's path from the root, as the Specification port names it, for the stamp.
    pub fn new(root: &str, out: &str, quick: bool, seed: u64, limits: &str) -> Context {
        Context {
            quick,
            seed,
            root: String::from(root),
            out: String::from(out),
            device: load(root, "devices/micro-inverter.json"),
            stamp: stamp(root, limits),
            keys: load(root, "engine/engine.json").at("stamp").at("keys").list().iter().map(|k| String::from(k.text())).collect(),
            rules: Err(String::from("the Specification's rules were not read")),
        }
    }

    pub fn folder(&self, stage: &Stage) -> String {
        let folder = format!("{}/{:02}-{}", self.out, stage.n, stage.name);
        let _ = fs::create_dir_all(&folder);
        folder
    }

    pub fn log(&self, stage: &Stage, part: &str) -> Log {
        let path = format!("{}/{}.jsonl", self.folder(stage), part);
        let _ = fs::write(&path, "");
        Log { stage: stage.n, part: String::from(part), path, specification: self.stamp.at("specification").clone(), stamp: self.stamp.clone(), keys: self.keys.clone() }
    }

    /// The Draw port: one stream from the run's seed and a salt.
    pub fn rng(&self, salt: &str) -> draw::Xoshiro {
        draw::Xoshiro::salted(self.seed, salt)
    }
}

/// The time now, in UTC, as `datetime.isoformat(timespec='seconds')` writes it.
pub fn now() -> String {
    let secs = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(_) => 0,
    };
    let days = secs.div_euclid(86400);
    let rest = secs.rem_euclid(86400);
    // Days to a civil date (H. Hinnant, "chrono-compatible low-level date algorithms").
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (if m <= 2 { 1 } else { 0 });
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00", y, m, d, rest / 3600, rest % 3600 / 60, rest % 60)
}

/// One file of JSON lines for one part of a stage. It starts empty on each run.
pub struct Log {
    pub stage: i64,
    pub part: String,
    pub path: String,
    specification: Value,
    stamp: Value,
    keys: Vec<String>,
}

impl Log {
    pub fn write(&mut self, kind: &str, what: &str, fields: Vec<(&str, Value)>) -> Value {
        let mut row = obj(vec![("at", s(&now())), ("stage", i(self.stage)), ("part", s(&self.part)), ("kind", s(kind)), ("what", s(what))]);
        for (k, v) in fields {
            row.set(k, v);
        }
        row.set("specification", self.specification.clone());
        row.set("stamp", self.stamp.clone());
        if kind == "score" && !stamped(&row, &self.keys) {
            panic!("a score without a full stamp: {}", what);
        }
        let mut line = row.dumps(false, false);
        line.push('\n');
        if let Ok(mut file) = fs::OpenOptions::new().append(true).open(&self.path) {
            let _ = file.write_all(line.as_bytes());
        }
        row
    }

    pub fn predict(&mut self, what: &str, samples: &[f64], unit: &str, mark: &str, source: &str, case: Value) -> Value {
        let sp = spread(samples);
        self.write("predict", what, vec![
            ("case", case), ("unit", s(unit)), ("mark", s(mark)), ("source", s(source)),
            ("p5", f(sp.0)), ("p50", f(sp.1)), ("p95", f(sp.2)), ("draws", i(samples.len() as i64)),
        ])
    }

    pub fn score(&mut self, what: &str, value: f64, how: &str, mut fields: Vec<(&str, Value)>) -> Value {
        let mut all = vec![("case", Value::Null), ("value", f(value)), ("how", s(how))];
        all.append(&mut fields);
        self.write("score", what, all)
    }

    pub fn note(&mut self, what: &str, text: &str) -> Value {
        self.write("note", what, vec![("text", s(text))])
    }

    /// `Log.measure`: a figure beside its limit. `limit`, `better`, `passed`, `case`, `station` and `check` may be null.
    pub fn measure(&mut self, what: &str, value: Value, unit: &str, m: Measure) -> Value {
        self.write("measure", what, vec![
            ("case", m.case), ("value", value), ("unit", s(unit)), ("limit", m.limit), ("better", m.better), ("passed", m.passed),
            ("mark", s(&m.mark)), ("source", s(&m.source)), ("station", m.station), ("check", m.check),
        ])
    }

    /// `Log.verdict`: a pass or a fail, and why.
    pub fn verdict(&mut self, what: &str, passed: bool, why: &str, case: Value, station: Value, check: Value) -> Value {
        self.write("verdict", what, vec![("case", case), ("passed", Value::Bool(passed)), ("why", s(why)), ("station", station), ("check", check)])
    }
}

/// The keywords of `Log.measure` past its first three, with Python's defaults: all null, mark E, source empty.
pub struct Measure {
    pub limit: Value,
    pub better: Value,
    pub passed: Value,
    pub mark: String,
    pub source: String,
    pub case: Value,
    pub station: Value,
    pub check: Value,
}

impl Measure {
    pub fn new() -> Measure {
        Measure { limit: Value::Null, better: Value::Null, passed: Value::Null, mark: String::from("E"), source: String::new(),
                  case: Value::Null, station: Value::Null, check: Value::Null }
    }
    pub fn limit(mut self, v: Value) -> Measure { self.limit = v; self }
    pub fn better(mut self, v: &str) -> Measure { self.better = s(v); self }
    pub fn passed(mut self, v: bool) -> Measure { self.passed = Value::Bool(v); self }
    pub fn mark(mut self, v: &str) -> Measure { self.mark = String::from(v); self }
    pub fn source(mut self, v: &str) -> Measure { self.source = String::from(v); self }
    pub fn case(mut self, v: Value) -> Measure { self.case = v; self }
    pub fn station(mut self, v: Value) -> Measure { self.station = v; self }
    pub fn check(mut self, v: &str) -> Measure { self.check = s(v); self }
}

/// `common.tester`: catch x (0.7 + 0.3 craft), and the catch. A tester that fails every unit scores 0.
pub fn tester(right: usize, faulty: usize, false_alarms: usize, sound: usize, craft: f64) -> (f64, f64) {
    let catch = if faulty > 0 && sound > 0 {
        let v = right as f64 / faulty as f64 - false_alarms as f64 / sound as f64;
        if v > 0.0 { v } else { 0.0 }
    } else {
        0.0
    };
    let c = if craft < 0.0 { 0.0 } else if craft > 1.0 { 1.0 } else { craft };
    (catch * (0.7 + 0.3 * c), catch)
}

/// `common.coverage`: how often the 90 % ranges held, and the interval score. Each row is (p5, p95, measured).
pub fn coverage(rows: &[(f64, f64, f64)]) -> Value {
    let mut inside = 0;
    let alpha = 0.10;
    let mut total = 0.0;
    for (lo, hi, x) in rows {
        if lo <= x && x <= hi {
            inside += 1;
        }
        let below = if lo - x > 0.0 { lo - x } else { 0.0 };
        let above = if x - hi > 0.0 { x - hi } else { 0.0 };
        total += (hi - lo) + (2.0 / alpha) * below + (2.0 / alpha) * above;
    }
    let n = rows.len();
    obj(vec![("inside", i(inside as i64)), ("of", i(n as i64)), ("share", f(inside as f64 / n as f64)), ("interval_score", f(total / n as f64))])
}

/// A world file of stages 1 to 5: `worlds/<id>.json`.
pub fn world(root: &str, wid: &str) -> Value {
    load(root, &format!("worlds/{}.json", wid))
}

/// How many hex digits a file's hash is cut to in a stamp or a summary's line: engine/engine.json's `stamp.digits`.
pub fn digits(root: &str) -> usize {
    load(root, "engine/engine.json").at("stamp").at("digits").int() as usize
}

/// The world file by path and hash, for a stage's summary.
pub fn world_line(root: &str, wid: &str) -> String {
    let path = format!("worlds/{}.json", wid);
    format!("{}@{}", path, sha::short(&read_bytes(root, &path), digits(root)))
}

/// Python's `sorted` on floats: ascending, with infinities at the ends. No draw here is NaN.
pub fn sorted(samples: &[f64]) -> Vec<f64> {
    let mut v: Vec<f64> = samples.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

/// The q-quantile of sorted draws, by linear interpolation, as `common.quantile`.
pub fn quantile(s: &[f64], q: f64) -> f64 {
    let x = q * ((s.len() - 1) as f64);
    let lo = x.floor() as usize;
    let hi = if lo + 1 < s.len() - 1 { lo + 1 } else { s.len() - 1 };
    s[lo] + (s[hi] - s[lo]) * (x - lo as f64)
}

/// The 5th, 50th and 95th percentiles.
pub fn spread(samples: &[f64]) -> (f64, f64, f64) {
    if samples.len() == 0 {
        panic!("a prediction with no draws");
    }
    let s = sorted(samples);
    (quantile(&s, 0.05), quantile(&s, 0.5), quantile(&s, 0.95))
}

/// Store a stage's predictions with their hash before anything is measured.
pub fn register(ctx: &Context, stage: &Stage, predictions: Vec<Value>) -> String {
    let whole = obj(vec![("stage", i(stage.n)), ("stamp", ctx.stamp.clone()), ("predictions", Value::List(predictions))]);
    let text = whole.dumps(true, true);
    let folder = ctx.folder(stage);
    let _ = fs::write(format!("{}/predictions.json", folder), &text);
    let digest = sha::hex(text.as_bytes());
    let _ = fs::write(format!("{}/predictions.sha256", folder), format!("{}  predictions.json\n", digest));
    digest
}

/// 1, less the share of faulty cases passed, less the share of sound cases refused, and never under 0.
pub fn detection(misses: usize, faulty: usize, false_alarms: usize, sound: usize) -> f64 {
    if faulty == 0 || sound == 0 {
        panic!("a detection score needs faulty cases and sound cases both");
    }
    let v = 1.0 - misses as f64 / faulty as f64 - false_alarms as f64 / sound as f64;
    if v > 0.0 { v } else { 0.0 }
}

/// The stage's summary file.
pub fn summary(ctx: &Context, stage: &Stage, verdict: &str, score: Value, parts: &[&str], mut more: Vec<(&str, Value)>) -> Value {
    let mut names = Vec::new();
    for p in parts {
        names.push(s(p));
    }
    let mut all = vec![
        ("stage", i(stage.n)), ("name", s(&stage.name)), ("title", s(&stage.title)), ("verdict", s(verdict)),
        ("score", score), ("parts", Value::List(names)), ("physical", s(&stage.physical)), ("rev", s(&stage.rev)),
        ("specification", ctx.stamp.at("specification").clone()), ("stamp", ctx.stamp.clone()),
    ];
    all.append(&mut more);
    let row = obj(all);
    let _ = fs::write(format!("{}/summary.json", ctx.folder(stage)), row.dumps(true, false));
    row
}
