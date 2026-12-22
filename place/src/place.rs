//! What the five stages in place share, as `stages/place.py` has it: inputs read from the class's place files, each with a
//! mark and a source; draws over them; percentiles; predictions and verdicts; and the sorting of a pool.

use crate::common::{self, Context, Log, Stage};
use crate::sha;
use crate::value::{b, f, i, obj, round_to, s, Value};
use draw::{Draw, Xoshiro};

pub const MARKS: [&str; 3] = ["K", "E", "?"];

/// The 90th percentile of a standard normal, as `place.Z90` writes it.
pub const Z90: f64 = 1.2815515655446004;

pub fn place_file(ctx: &Context, pid: &str) -> Value {
    common::load(&ctx.root, &ctx.file(&format!("places.{}", pid)))
}

/// The place file by path and hash, for a stage's summary.
pub fn file_line(ctx: &Context, pid: &str) -> String {
    let path = ctx.file(&format!("places.{}", pid));
    format!("{}@{}", path, sha::short(&common::read_bytes(&ctx.root, &path), common::digits(&ctx.root)))
}

/// The product of the first words of the named fields of a device file.
pub fn device_figure(device: &Value, paths: &Value) -> f64 {
    let mut value = 1.0;
    let mut first = true;
    for path in paths.list() {
        let mut field = device;
        for key in path.text().split('.') {
            field = field.at(key);
        }
        let text = field.list()[0].text();
        let word = text.split(' ').next().unwrap();
        let number: f64 = word.parse().unwrap();
        value = if first { number } else { value * number };
        first = false;
    }
    value
}

/// The first word of one of the Specification's rules under its default profile, such as 300 for "300 s". The rules are
/// the Specification's, not the device's: a device file says what the device is, and its limits come from
/// `requirements/limits/`.
pub fn rule_figure(ctx: &Context, key: &str) -> f64 {
    let rules = match &ctx.rules {
        Ok(rules) => rules,
        Err(why) => panic!("{}", why),
    };
    for (name, text) in rules {
        if name.as_str() == key {
            return text.split(' ').next().unwrap().parse().unwrap();
        }
    }
    panic!("the Specification has no rule {}", key)
}

/// Whether a place's inputs read any of the Specification's rules.
pub fn needs_rules(ctx: &Context, id: &str) -> bool {
    for row in place_file(ctx, id).at("inputs").list() {
        if row.has("rule") {
            return true;
        }
    }
    false
}

pub enum Kind {
    Fixed(Value),
    Range { lo: f64, mid: f64, hi: f64, low: Option<f64>, high: Option<f64>, log: bool },
}

pub struct Row {
    pub name: String,
    pub kind: Kind,
    pub mark: String,
    /// The row as `place.Inputs` logs it, with its numbers as the file wrote them.
    pub logged: Value,
}

/// Every input figure of one stage.
pub struct Inputs {
    pub rows: Vec<Row>,
}

fn option(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Null) | None => None,
        Some(x) => Some(x.num()),
    }
}

impl Inputs {
    /// A place's inputs, in its file's order. `fill` gives the words of a source that names its fields.
    pub fn load(ctx: &Context, file: &Value, fill: &[(&str, String)]) -> Inputs {
        let mut rows = Vec::new();
        for row in file.at("inputs").list() {
            let name = String::from(row.at("name").text());
            let mark = String::from(row.at("mark").text());
            if !MARKS.contains(&mark.as_str()) {
                panic!("input {}: the mark {} is not K, E or ?", name, mark);
            }
            let mut source = String::from(row.at("source").text());
            if row.has("fill") {
                for (key, words) in fill {
                    source = source.replace(&format!("{{{}}}", key), words);
                }
            }
            if row.has("lo") {
                let (lo, mid, hi) = (row.at("lo").num(), row.at("mid").num(), row.at("hi").num());
                if !(lo <= mid && mid <= hi) {
                    panic!("input {}: not in order", name);
                }
                let low_v = match row.get("low") {
                    Some(v) => v.clone(),
                    None => f(0.0),
                };
                let high_v = match row.get("high") {
                    Some(v) => v.clone(),
                    None => Value::Null,
                };
                let log = match row.get("log") {
                    Some(Value::Bool(x)) => *x,
                    _ => lo > 0.0 && hi / lo >= 10.0,
                };
                let logged = obj(vec![
                    ("lo", row.at("lo").clone()), ("mid", row.at("mid").clone()), ("hi", row.at("hi").clone()),
                    ("unit", row.at("unit").clone()), ("mark", s(&mark)), ("source", s(&source)),
                    ("low", low_v.clone()), ("high", high_v.clone()),
                    ("drawn", s(if log { "split normal in the logarithm" } else { "split normal" })),
                ]);
                rows.push(Row { name, kind: Kind::Range { lo, mid, hi, low: option(Some(&low_v)), high: option(Some(&high_v)), log }, mark, logged });
                continue;
            }
            let value = if row.has("device") || row.has("rule") {
                let mut v = if row.has("rule") { rule_figure(ctx, row.at("rule").text()) } else { device_figure(&ctx.device, row.at("device")) };
                if let Some(d) = row.get("divide") {
                    v = v / d.num();
                }
                if let Some(r) = row.get("round") {
                    v = round_to(v, r.int() as usize);
                }
                f(v)
            } else {
                row.at("value").clone()
            };
            let logged = obj(vec![("value", value.clone()), ("unit", row.at("unit").clone()), ("mark", s(&mark)), ("source", s(&source))]);
            rows.push(Row { name, kind: Kind::Fixed(value), mark, logged });
        }
        Inputs { rows }
    }

    pub fn row(&self, name: &str) -> &Row {
        for r in &self.rows {
            if r.name.as_str() == name {
                return r;
            }
        }
        panic!("no input {}", name)
    }

    /// The input's value, or the middle of its range.
    pub fn get(&self, name: &str) -> f64 {
        match &self.row(name).kind {
            Kind::Fixed(v) => v.num(),
            Kind::Range { mid, .. } => *mid,
        }
    }

    pub fn lo(&self, name: &str) -> f64 {
        match &self.row(name).kind {
            Kind::Fixed(v) => v.num(),
            Kind::Range { lo, .. } => *lo,
        }
    }

    pub fn hi(&self, name: &str) -> f64 {
        match &self.row(name).kind {
            Kind::Fixed(v) => v.num(),
            Kind::Range { hi, .. } => *hi,
        }
    }

    /// `n` draws of an input: its value n times, or a split normal over its range.
    pub fn draw(&self, name: &str, rng: &mut Xoshiro, n: usize) -> Vec<f64> {
        match &self.row(name).kind {
            Kind::Fixed(v) => vec![v.num(); n],
            Kind::Range { lo, mid, hi, low, high, log } => {
                if lo == hi {
                    return vec![*mid; n];
                }
                split(rng, *lo, *mid, *hi, n, *low, *high, *log)
            }
        }
    }

    /// The low and high cut of a range input, as a pool's figure uses them.
    pub fn cuts(&self, name: &str) -> (Option<f64>, Option<f64>) {
        match &self.row(name).kind {
            Kind::Fixed(_) => (Some(0.0), None),
            Kind::Range { low, high, .. } => (*low, *high),
        }
    }

    pub fn marks(&self) -> (i64, i64, i64) {
        let mut k = 0;
        let mut e = 0;
        let mut q = 0;
        for r in &self.rows {
            match r.mark.as_str() {
                "K" => k += 1,
                "E" => e += 1,
                _ => q += 1,
            }
        }
        (k, e, q)
    }

    pub fn marks_value(&self) -> Value {
        let (k, e, q) = self.marks();
        obj(vec![("K", i(k)), ("E", i(e)), ("?", i(q))])
    }

    pub fn log(&self, log: &mut Log) {
        for r in &self.rows {
            let mut fields = Vec::new();
            for (k, v) in r.logged.fields() {
                fields.push((k.as_str(), v.clone()));
            }
            log.write("input", &r.name, fields);
        }
    }

    pub fn line(&self) -> String {
        let (k, e, q) = self.marks();
        format!("{} inputs: {} K, {} E, {} ?", k + e + q, k, e, q)
    }
}

/// Draws whose 10th, 50th and 90th percentiles are lo, mid and hi: two half normals joined at mid, cut at the bounds.
pub fn split(rng: &mut Xoshiro, lo: f64, mid: f64, hi: f64, n: usize, low: Option<f64>, high: Option<f64>, log: bool) -> Vec<f64> {
    let mut x = if log {
        let inner = split(rng, lo.ln_nearest(), mid.ln_nearest(), hi.ln_nearest(), n, None, None, false);
        let mut out = Vec::with_capacity(n);
        for v in inner {
            out.push(v.exp_nearest());
        }
        out
    } else {
        let z = rng.normals(n);
        let mut out = Vec::with_capacity(n);
        for k in 0..n {
            let w = if z[k] < 0.0 { mid - lo } else { hi - mid };
            out.push(mid + w * z[k] / Z90);
        }
        out
    };
    if let Some(l) = low {
        for v in x.iter_mut() {
            *v = maximum(*v, l);
        }
    }
    if let Some(h) = high {
        for v in x.iter_mut() {
            *v = minimum(*v, h);
        }
    }
    x
}

/// numpy's maximum and minimum, for numbers that are not NaN.
pub fn maximum(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

pub fn minimum(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

pub fn draws(ctx: &Context, full: usize, quick: usize) -> usize {
    if ctx.quick { quick } else { full }
}

/// The q-th percentile, as `place.p`.
pub fn p(samples: &[f64], q: i64) -> f64 {
    common::quantile(&common::sorted(samples), q as f64 / 100.0)
}

pub fn triple(samples: &[f64]) -> Value {
    let sorted = common::sorted(samples);
    obj(vec![("p5", f(common::quantile(&sorted, 0.05))), ("p50", f(common::quantile(&sorted, 0.5))), ("p95", f(common::quantile(&sorted, 0.95)))])
}

/// Linear interpolation in a table, as numpy's `interp`.
pub fn interp(x: f64, xp: &[f64], fp: &[f64]) -> f64 {
    let last = xp.len() - 1;
    if x < xp[0] {
        return fp[0];
    }
    if x > xp[last] {
        return fp[last];
    }
    if x == xp[last] {
        return fp[last];
    }
    let mut j = 0;
    while xp[j + 1] <= x {
        j += 1;
    }
    if xp[j] == x {
        return fp[j];
    }
    let slope = (fp[j + 1] - fp[j]) / (xp[j + 1] - xp[j]);
    slope * (x - xp[j]) + fp[j]
}

/// Write one prediction and keep it for the register.
pub fn predict(log: &mut Log, preds: &mut Vec<Value>, what: &str, samples: &[f64], unit: &str, mark: &str, source: &str, case: Value) -> Value {
    let row = log.predict(what, samples, unit, mark, source, case.clone());
    preds.push(obj(vec![
        ("what", s(what)), ("case", case), ("unit", s(unit)), ("mark", s(mark)), ("source", s(source)),
        ("p5", row.at("p5").clone()), ("p50", row.at("p50").clone()), ("p95", row.at("p95").clone()), ("draws", row.at("draws").clone()),
    ]));
    row
}

/// A twin figure against a limit from whoever is harmed, written as a verdict.
pub fn judge(log: &mut Log, what: &str, value: Value, limit: Value, unit: &str, better: &str, source: &str, mark: &str, check: &str, case: Value, station: Value) -> Value {
    let passed = if better == "lower" { value.num() <= limit.num() } else { value.num() >= limit.num() };
    log.write("verdict", what, vec![
        ("case", case), ("passed", b(passed)), ("value", value), ("limit", limit), ("unit", s(unit)), ("better", s(better)),
        ("limit_source", s(source)), ("limit_mark", s(mark)), ("check", s(check)), ("station", station),
    ])
}

pub fn load_pool(ctx: &Context, stage: &Stage) -> (Value, String) {
    let path = ctx.file(&format!("pools.{}", stage.name));
    let name = String::from(path.rsplit('/').next().unwrap_or(&path));
    let pool = common::load(&ctx.root, &path);
    let cases = pool.at("cases").list();
    let mut any = false;
    let mut all = true;
    for c in cases {
        if c.at("faulty").truth() {
            any = true;
        } else {
            all = false;
        }
    }
    if !any || all {
        panic!("{}: a pool needs faulty cases and sound cases both", name);
    }
    (pool, name)
}

/// One case of a pool, as a stage sorted it.
pub struct Sorted {
    pub case: String,
    pub faulty: bool,
    pub refused: bool,
    pub why: String,
    pub check: String,
    pub shares: Option<Value>,
    pub detail: Option<Value>,
}

/// Score how well a stage's checks sort its pool.
pub fn sort_pool(log: &mut Log, results: &[Sorted], about: &str) -> Value {
    let mut misses = Vec::new();
    let mut alarms = Vec::new();
    let mut faulty = 0;
    let mut sound = 0;
    for r in results {
        if r.faulty {
            faulty += 1;
            if !r.refused {
                misses.push(s(&r.case));
            }
        } else {
            sound += 1;
            if r.refused {
                alarms.push(s(&r.case));
            }
        }
    }
    for r in results {
        let mut fields = vec![
            ("case", s(&r.case)), ("passed", b(r.refused == r.faulty)), ("faulty", b(r.faulty)), ("refused", b(r.refused)),
            ("why", s(&r.why)), ("check", s(&r.check)),
        ];
        if let Some(v) = &r.shares {
            fields.push(("shares", v.clone()));
        }
        if let Some(v) = &r.detail {
            fields.push(("detail", v.clone()));
        }
        log.write("verdict", &format!("pool case {}", r.case), fields);
    }
    let value = common::detection(misses.len(), faulty, alarms.len(), sound);
    log.score("pool", value, "1, less the share of faulty cases passed, less the share of sound cases refused", vec![
        ("misses", Value::List(misses.clone())), ("faulty", i(faulty as i64)), ("false_alarms", Value::List(alarms.clone())),
        ("sound", i(sound as i64)), ("about", s(about)),
    ]);
    obj(vec![("score", f(value)), ("faulty", i(faulty as i64)), ("missed", Value::List(misses)), ("sound", i(sound as i64)), ("refused_sound", Value::List(alarms))])
}

/// The share of draws for which a test holds, as numpy's mean of a bool array.
pub fn share(flags: &[bool]) -> f64 {
    let mut k = 0;
    for x in flags {
        if *x {
            k += 1;
        }
    }
    k as f64 / flags.len() as f64
}

/// What the adapter found when it asked `git` for a pinned file of another of PLUGS's repositories.
pub enum Shown {
    /// No copy of the repository beside Kirchhoff, and none named by the environment.
    NoRepository,
    /// `git show COMMIT:PATH` could not be started, or failed.
    Failed,
    /// The file's bytes at the commit.
    Bytes(Vec<u8>),
}

/// A pinned file, checked: its bytes if their sha256 is the pin's, or the refusal in the words that
/// `stages/place.py`'s `pinned` uses. The pin is `{"repository", "commit", "path", "sha256"}`.
pub fn pinned(pin: &Value, shown: Shown) -> Result<Vec<u8>, String> {
    let named = format!("{} of {}@{}", pin.at("path").text(), pin.at("repository").text(), pin.at("commit").text());
    let want = pin.at("sha256").text();
    match shown {
        Shown::NoRepository => Err(format!("{} is needed, and PLUGS's models repository is not here. Set PLUGS_MODELS_REPOSITORY.", named)),
        Shown::Failed => Err(format!("{} can't be read: git show failed", named)),
        Shown::Bytes(bytes) => {
            let got = sha::hex(&bytes);
            if got.as_str() != want {
                return Err(format!("{} has sha256 {}, and the pin says {}", named, first(&got, 12), first(want, 12)));
            }
            Ok(bytes)
        }
    }
}

/// The first `n` characters of a text, as Python's `text[:n]`.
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
