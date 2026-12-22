//! Stage 4, test: a simulated test facility, type tests on sample units, and a tester's plan graded over sound and
//! faulty units. The port of `stages/s04_test.py`; its facts are in `worlds/test.json`.
//!
//! The facility has the rigs of a small safety and grid lab, each with its own uncertainty. A station copies one rig and
//! runs one test of a standard. Each reading is the unit's true figure at the settings plus one normal draw of half the
//! station's expanded uncertainty (k = 2). A plan's test fails a unit when its reading, moved by the guard band towards
//! the limit, is on the wrong side of it. The score is the catch, max(0, right / faulty - false
//! alarms / sound), where a catch is right only when a station that fails the unit reads the figure its fault breaks.
//!
//! The grade uses no draw. Each reading's chance of failing the unit is the normal tail past the limit moved by the guard
//! band, at (limit - guard - value) / (U / 2) for "at most" and (value - guard - limit) / (U / 2) for "at least". A unit's
//! chances combine by `chance::either` over its readings, in the plan's order: a faulty unit's chance of being caught over
//! the readings at the stations its fault breaks, a sound unit's chance of a false alarm over all of them. `right` and
//! `false alarms` are the sums of those chances, the verdict passes when the reference plan's expected misses and false
//! alarms are each under one half, and a plan's chance of a clean pass is their product in pool order. Until 21 December
//! 2026 one draw per reading decided each unit (review/findings.json, stage3-verdict-is-a-draw). The facility's readings
//! (seed + 44) are still drawn: they are the simulated lab's log, not the grade.

use crate::chance;
use crate::device;
use draw::{Draw, Xoshiro};
use place::common::{self, Context, Measure, Stage};
use place::sha;
use place::value::{self, f, fixed, general, general_p, i, obj, py_str, round_to, s, texts, Value};

/// The Specification's keys that the stations' limits read, in the order of `worlds/test.json`.
pub fn spec_keys(ctx: &Context) -> Vec<String> {
    let world = common::world(ctx, "test");
    let mut out = Vec::new();
    for (_, station) in world.at("stations").fields() {
        if let Some(from) = station.get("limit_from") {
            out.push(String::from(from.at("key").text()));
        }
    }
    out
}

/// One station of the facility, as `STATIONS` holds it once its limit is read from the Specification.
struct Station {
    name: String,
    share: f64,
    floor: Value,
    rig: String,
    reads: String,
    limit: Option<f64>,
    sense: String,
    unit: String,
    clause: String,
    needs: Value,
}

/// One rig, its name and the range of each setting it takes, in order.
struct Rig {
    key: String,
    rig: String,
    limits: Vec<(String, Value, Value)>,
}

/// What a sound unit gives at a figure: its value, its spread as a share, its mark and its source.
struct Nom {
    key: String,
    value: f64,
    sigma: f64,
    mark: String,
    source: String,
}

/// The world of stage 4, read from `worlds/test.json` and the device's rating.
struct World {
    file: Value,
    stations: Vec<Station>,
    rigs: Vec<Rig>,
    standards: Vec<String>,
    w: f64,
    rated_a: f64,
    volts_box: f64,
    volts_golden: f64,
    rig_most: f64,
    meter: f64,
    link: f64,
}

/// A unit's figures, as the pool or a draw gives them.
struct Unit {
    id: String,
    sound: bool,
    edge: bool,
    fault: String,
    breaks: Vec<String>,
    named: Vec<(String, f64)>,
    caps: Vec<f64>,
    parts: Vec<(String, f64)>,
    tau: f64,
    bond_heats: Option<f64>,
    breaks_at: Option<f64>,
    breaks_after: f64,
    one_pole: bool,
}

/// One reading: its value, its expanded uncertainty, the outlet's polarity and the rig.
struct Reading {
    value: f64,
    u: f64,
    polarity: String,
    rig: String,
}

/// What a grade gives: expected counts, and the chance of a clean pass.
struct Grade {
    score: f64,
    catch: f64,
    craft: f64,
    right: f64,
    faulty: usize,
    misses: f64,
    false_alarms: f64,
    sound: usize,
    clean: f64,
    refused: Vec<String>,
    units: Vec<Value>,
    caught: Vec<(String, bool, f64)>,
}

struct Prediction {
    what: String,
    unit: String,
    samples: Vec<f64>,
    mark: String,
    source: String,
}

/// `str(x)` in Python, for a value that a plan holds.
fn py_text(v: &Value) -> String {
    match v {
        Value::Null => String::from("None"),
        Value::Bool(true) => String::from("True"),
        Value::Bool(false) => String::from("False"),
        Value::Str(t) => t.clone(),
        Value::Int(_) => py_str(v),
        Value::Float(_) => py_str(v),
        other => other.dumps(false, false),
    }
}

/// Python's `float(x)`, or none where it would raise.
fn try_fl(v: &Value) -> Option<f64> {
    match v {
        Value::Int(x) => Some(*x as f64),
        Value::Float(x) => Some(*x),
        Value::Bool(true) => Some(1.0),
        Value::Bool(false) => Some(0.0),
        Value::Str(t) => match t.trim().parse::<f64>() {
            Ok(x) => Some(x),
            Err(_) => None,
        },
        _ => None,
    }
}

/// Python's `float(x)`: a plan whose figure is no number stops the stage, as it stops the Python.
fn fl(v: &Value) -> f64 {
    match try_fl(v) {
        Some(x) => x,
        None => panic!("could not convert to float: {}", py_text(v)),
    }
}

/// `float(settings.get(key, default))`.
fn setting(settings: &Value, key: &str, default: f64) -> f64 {
    match settings.get(key) {
        Some(v) => fl(v),
        None => default,
    }
}

/// A value's truth, where a missing key is false.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        Some(x) => x.truth(),
        None => false,
    }
}

fn number_at(file: &Value, key: &str) -> f64 {
    file.at(key).at("value").num()
}

fn sum_of(xs: &[f64]) -> f64 {
    let mut total = 0.0;
    for x in xs {
        total += *x;
    }
    total
}

/// A copy of an object without one key.
fn without(v: &Value, key: &str) -> Value {
    let mut kept = Vec::new();
    for (k, x) in v.fields() {
        if k.as_str() != key {
            kept.push((k.clone(), x.clone()));
        }
    }
    Value::Obj(kept)
}

fn read_world(ctx: &Context, limits: &[(String, f64)]) -> World {
    let file = common::world(ctx, "test");
    let rating = ctx.device.at("rating");
    let hertz = match device::number(rating.at("frequency")) {
        Some(x) => x,
        None => panic!("the device's rating has no frequency"),
    };
    let watts = match device::number(rating.at("power")) {
        Some(x) => x,
        None => panic!("the device's rating has no power"),
    };
    let volts = match device::number(rating.at("voltage")) {
        Some(x) => x,
        None => panic!("the device's rating has no voltage"),
    };
    let w = 2.0 * std::f64::consts::PI * hertz;
    let rated_a = watts / volts;
    let mut rigs = Vec::new();
    for (key, v) in file.at("rigs").fields() {
        let mut ranges = Vec::new();
        for (name, pair) in v.at("limits").fields() {
            let both = pair.list();
            ranges.push((name.clone(), both[0].clone(), both[1].clone()));
        }
        rigs.push(Rig { key: key.clone(), rig: String::from(v.at("rig").text()), limits: ranges });
    }
    let mut stations = Vec::new();
    for (key, v) in file.at("stations").fields() {
        let mut limit = match v.get("limit") {
            Some(Value::Null) => None,
            None => None,
            Some(x) => Some(x.num()),
        };
        if let Some(from) = v.get("limit_from") {
            let wanted = from.at("key").text();
            let mut found: Option<f64> = None;
            for (k, x) in limits {
                if k.as_str() == wanted {
                    found = Some(*x);
                }
            }
            let l = match found {
                Some(x) => x,
                None => panic!("no limit {} from the Specification", wanted),
            };
            let scaled = match from.at("scale") {
                Value::Str(t) => {
                    if t.as_str() == "rated_mA" {
                        round_to(l * rated_a * 1000.0, 2)
                    } else {
                        panic!("no scale {}", t)
                    }
                }
                other => round_to(l * other.num(), 6),
            };
            limit = Some(scaled);
        }
        stations.push(Station {
            name: key.clone(),
            share: v.at("share").num(),
            floor: v.at("floor").clone(),
            rig: String::from(v.at("rig").text()),
            reads: String::from(v.at("reads").text()),
            limit,
            sense: String::from(v.at("sense").text()),
            unit: String::from(v.at("unit").text()),
            clause: String::from(v.at("clause").text()),
            needs: v.at("needs").clone(),
        });
    }
    let mut standards = Vec::new();
    for x in file.at("standards").list() {
        standards.push(String::from(x.text()));
    }
    let given = file.at("nominal_volts").at("values");
    let volts_box = given.at("withstand_box").num();
    let volts_golden = given.at("golden").num();
    let rig_most = number_at(&file, "rig_most");
    let meter = file.at("one_pole").at("meter").at("value").num();
    let link = file.at("one_pole").at("link").at("value").num();
    World { file, stations, rigs, standards, w, rated_a, volts_box, volts_golden, rig_most, meter, link }
}

fn station_of<'a>(world: &'a World, name: &str) -> Option<&'a Station> {
    for st in &world.stations {
        if st.name.as_str() == name {
            return Some(st);
        }
    }
    None
}

fn rig_of<'a>(world: &'a World, key: &str) -> &'a Rig {
    for r in &world.rigs {
        if r.key.as_str() == key {
            return r;
        }
    }
    panic!("no rig {}", key)
}

/// The nominal figures of a sound unit, with the twin's own where the world names them, and the heat station's rows.
fn nominal(ctx: &Context, world: &World) -> Result<(Vec<Nom>, Vec<(String, f64, f64)>), String> {
    let stations = device::findings(ctx);
    let heat = device::heat_rows(ctx)?;
    let mut out = Vec::new();
    for (key, v) in world.file.at("nominal").fields() {
        let mut value = match v.at("value") {
            Value::Null => 0.0,
            x => x.num(),
        };
        let k = key.as_str();
        if k == "island" {
            value = device::finding(&stations, "trip", "longest island")?.at("value").num();
        } else if k == "distortion" {
            value = device::finding(&stations, "wave", "distortion of the current at 100 % of full load")?.at("value").num();
        } else if k == "direct" {
            value = device::finding(&stations, "wave", "direct current in the output, against the figure")?.at("value").num();
        } else if k == "unplug" {
            value = device::finding(&stations, "jump", "time from pulling the plug until the blades have under 34 V for good, with sound relays")?
                .at("value")
                .num();
        } else if k == "reconnect" {
            value = device::load(&ctx.root, &ctx.kept("firmware.json")).at("waits_s").num();
        } else if k == "heat" {
            let mut least = 0.0;
            let mut first = true;
            for (_, t, c) in &heat {
                let headroom = *c - *t;
                if first || headroom < least {
                    least = headroom;
                }
                first = false;
            }
            value = least;
        }
        out.push(Nom {
            key: key.clone(),
            value,
            sigma: v.at("sigma").num(),
            mark: String::from(v.at("mark").text()),
            source: String::from(v.at("source").text()),
        });
    }
    Ok((out, heat))
}

fn nom_of<'a>(nom: &'a [Nom], key: &str) -> Option<&'a Nom> {
    for n in nom {
        if n.key.as_str() == key {
            return Some(n);
        }
    }
    None
}

/// One sound unit: each figure drawn by its spread, and the three Y capacitors each within their band.
fn sound_unit(rng: &mut Xoshiro, world: &World, nom: &[Nom], heat: &[(String, f64, f64)]) -> Unit {
    let mut named = Vec::new();
    for n in nom {
        if n.key.as_str() == "barrier_nF" || n.key.as_str() == "heat" {
            continue;
        }
        let x = if n.sigma != 0.0 { n.value * rng.normal(0.0, n.sigma).exp() } else { n.value };
        named.push((n.key.clone(), x));
    }
    let c = world.file.at("caps");
    let least = c.at("least").num();
    let most = c.at("most").num();
    let mut caps = Vec::new();
    for nf in c.at("nF").list() {
        let x = nf.num() * rng.uniform(least, most);
        caps.push(round_to(x, 3));
    }
    let sigma = number_at(&world.file, "parts_sigma");
    let mut parts = Vec::new();
    for (name, t, _) in heat {
        let x = *t + rng.normal(0.0, sigma);
        parts.push((name.clone(), round_to(x, 2)));
    }
    Unit {
        id: String::from("draw"),
        sound: true,
        edge: false,
        fault: String::new(),
        breaks: Vec::new(),
        named,
        caps,
        parts,
        tau: number_at(&world.file, "tau"),
        bond_heats: None,
        breaks_at: None,
        breaks_after: 0.0,
        one_pole: false,
    }
}

/// A unit of the pool.
fn pool_unit(u: &Value) -> Unit {
    let v = u.at("values");
    let mut named = Vec::new();
    let mut caps = Vec::new();
    let mut parts = Vec::new();
    let mut tau = 0.0;
    for (k, x) in v.fields() {
        let key = k.as_str();
        if key == "caps_nF" {
            for c in x.list() {
                caps.push(c.num());
            }
        } else if key == "parts_K" {
            for (name, t) in x.fields() {
                parts.push((name.clone(), t.num()));
            }
        } else if key == "tau_min" {
            tau = x.num();
        } else if x.is_number() {
            named.push((k.clone(), x.num()));
        }
    }
    let bond_heats = if truthy(v.get("bond_heats")) { Some(v.at("bond_heats").num()) } else { None };
    let breaks_at = if truthy(v.get("breaks_at_V")) { Some(v.at("breaks_at_V").num()) } else { None };
    let breaks_after = match v.get("breaks_after_s") {
        Some(x) => x.num(),
        None => 0.0,
    };
    let mut breaks = Vec::new();
    for b in u.at("breaks").list() {
        breaks.push(String::from(b.text()));
    }
    Unit {
        id: String::from(u.at("id").text()),
        sound: u.at("sound").truth(),
        edge: truthy(u.get("edge")),
        fault: String::from(u.at("fault").text()),
        breaks,
        named,
        caps,
        parts,
        tau,
        bond_heats,
        breaks_at,
        breaks_after,
        one_pole: truthy(v.get("one_pole")),
    }
}

fn named_of(unit: &Unit, key: &str) -> f64 {
    for (k, x) in &unit.named {
        if k.as_str() == key {
            return *x;
        }
    }
    panic!("the unit {} has no figure {}", unit.id, key)
}

fn part_of(unit: &Unit, key: &str) -> f64 {
    for (k, x) in &unit.parts {
        if k.as_str() == key {
            return *x;
        }
    }
    panic!("the unit {} has no part {}", unit.id, key)
}

fn uncertainty(st: &Station, x: f64) -> f64 {
    x.abs() * st.share + st.floor.num()
}

/// What the unit really gives at a station, under the settings, before the rig's error.
fn true_value(world: &World, station: &str, unit: &Unit, settings: &Value, polarity: &str, ceilings: &[(String, f64)]) -> f64 {
    if station == "bond" {
        if let Some(heats) = unit.bond_heats {
            if setting(settings, "amps", 0.0) >= 20.0 && setting(settings, "seconds", 0.0) >= 60.0 {
                return heats;
            }
        }
        return named_of(unit, "bond");
    }
    if station == "withstand_box" {
        return named_of(unit, "withstand_box") * setting(settings, "volts", 0.0) / world.volts_box;
    }
    if station == "withstand_panel" {
        let volts = setting(settings, "volts", 0.0);
        let seconds = setting(settings, "seconds", 0.0);
        if let Some(at) = unit.breaks_at {
            if volts >= at && seconds >= unit.breaks_after {
                return world.rig_most;
            }
        }
        return volts * world.w * sum_of(&unit.caps) * 1e-9 * 1e3;
    }
    if station == "insulation" {
        return named_of(unit, "insulation");
    }
    if station == "touch" {
        let c = &unit.caps;
        let side = if polarity == "straight" { c[1] } else { c[2] };
        return setting(settings, "volts", 0.0) * world.w * (side + c[0] / 2.0) * 1e-9 * 1e3;
    }
    if station == "heat" {
        let hours = setting(settings, "hours", 0.0);
        let ambient = setting(settings, "ambient", 50.0);
        let share = 1.0 - (-60.0 * hours / unit.tau).exp();
        let mut least = 0.0;
        let mut first = true;
        for (name, c) in ceilings {
            let headroom = *c - (ambient + (part_of(unit, name) - 50.0) * share);
            if first || headroom < least {
                least = headroom;
            }
            first = false;
        }
        return least;
    }
    if station == "dead_off" {
        if unit.one_pole && polarity == "swapped" {
            return setting(settings, "volts", 120.0) * world.meter / (world.meter + world.link);
        }
        return named_of(unit, "dead_off");
    }
    if station == "unplug" {
        return named_of(unit, "unplug");
    }
    named_of(unit, station)
}

/// The polarities a test's settings ask for: `settings.get('polarities') or ['straight']`.
fn polarities(settings: &Value) -> Vec<String> {
    let mut out = Vec::new();
    match settings.get("polarities") {
        Some(Value::List(items)) => {
            for x in items {
                out.push(py_text(x));
            }
        }
        Some(Value::Str(t)) => {
            for c in t.chars() {
                let mut one = String::new();
                one.push(c);
                out.push(one);
            }
        }
        _ => {}
    }
    if out.len() == 0 {
        out.push(String::from("straight"));
    }
    out
}

/// One station on one unit, before the rig's error: the true figure for each polarity that the settings ask, each with
/// the station's U at k = 2 at that figure; or a refusal.
fn true_readings(world: &World, station: Option<&Value>, settings: Option<&Value>, unit: &Unit, ceilings: &[(String, f64)])
                 -> Result<Vec<Reading>, String> {
    let name = match station {
        Some(Value::Str(t)) => t.clone(),
        Some(other) => return Err(format!("no such station: {}", py_text(other))),
        None => return Err(String::from("no such station: None")),
    };
    let st = match station_of(world, &name) {
        Some(st) => st,
        None => return Err(format!("no such station: {}", name)),
    };
    let empty = obj(vec![]);
    let given = match settings {
        Some(v) => {
            if v.truth() {
                v
            } else {
                &empty
            }
        }
        None => &empty,
    };
    let rig = rig_of(world, &st.rig);
    for (key, lo, hi) in &rig.limits {
        if let Some(x) = given.get(key) {
            let y = fl(x);
            if !(lo.num() <= y && y <= hi.num()) {
                return Err(format!("REFUSED_LIMIT: {} {} is outside the rig's {} to {}", key, py_text(x), py_str(lo), py_str(hi)));
            }
        }
    }
    let mut out = Vec::new();
    for polarity in polarities(given) {
        let x = true_value(world, &name, unit, given, &polarity, ceilings);
        let u = uncertainty(st, x);
        out.push(Reading { value: x, u, polarity, rig: rig.rig.clone() });
    }
    Ok(out)
}

/// One station on one unit: a reading for each polarity that the settings ask, each with U at k = 2; or a refusal.
fn run_station(world: &World, station: Option<&Value>, settings: Option<&Value>, unit: &Unit, rng: &mut Xoshiro,
               ceilings: &[(String, f64)]) -> Result<Vec<Reading>, String> {
    let mut out = Vec::new();
    for r in true_readings(world, station, settings, unit, ceilings)? {
        let read = r.value + rng.normal(0.0, r.u / 2.0);
        out.push(Reading { value: read, u: r.u, polarity: r.polarity, rig: r.rig });
    }
    Ok(out)
}

/// Pass only when the reading, moved by the guard band towards the limit, is still on the right side of it.
fn decide(reading: f64, limit: f64, at_most: bool, guard: f64) -> bool {
    if at_most {
        reading + guard <= limit
    } else {
        reading - guard >= limit
    }
}

/// The exact chance that a reading of a true figure, with a normal error of U / 2, fails: the normal tail past the limit
/// moved by the guard band. With no error it is 1 or 0.
fn fail_chance(value: f64, u: f64, limit: f64, at_most: bool, guard: f64) -> f64 {
    let half = u / 2.0;
    if half <= 0.0 {
        return if decide(value, limit, at_most, guard) { 0.0 } else { 1.0 };
    }
    if at_most {
        chance::normal_tail((limit - guard - value) / half)
    } else {
        chance::normal_tail((value - guard - limit) / half)
    }
}

/// Whether a test's sense is "at most", as `t.get('sense', 'at most') == 'at most'`.
fn at_most(t: &Value) -> bool {
    match t.get("sense") {
        None => true,
        Some(Value::Str(x)) => x.as_str() == "at most",
        Some(_) => false,
    }
}

/// Whether the set of the needed polarities is within the set the settings give, as Python's `set(v) <= set(...)`.
fn polarities_within(need: &Value, given: Option<&Value>) -> bool {
    let mut have: Vec<Value> = Vec::new();
    match given {
        Some(Value::List(items)) => {
            for x in items {
                have.push(x.clone());
            }
        }
        Some(Value::Str(t)) => {
            for c in t.chars() {
                let mut one = String::new();
                one.push(c);
                have.push(s(&one));
            }
        }
        _ => {}
    }
    for x in need.list() {
        let mut found = false;
        for y in &have {
            if x.equals(y) {
                found = true;
            }
        }
        if !found {
            return false;
        }
    }
    true
}

fn has_digit(text: &str) -> bool {
    for c in text.chars() {
        if c.is_ascii_digit() {
            return true;
        }
    }
    false
}

/// Whether a test's settings meet one of the conditions that the station's standard needs.
fn meets(key: &str, need: &Value, given: &Value) -> bool {
    if key == "polarities" {
        return polarities_within(need, given.get(key));
    }
    match given.get(key) {
        None => false,
        Some(x) => {
            if key == "amps" || key == "seconds" || key == "hours" || key == "volts" || key == "volts_pct" {
                fl(x) >= fl(need)
            } else {
                let want = fl(need);
                let band = if 1e-6 > want.abs() { 1e-6 } else { want.abs() };
                (fl(x) - want).abs() <= 0.05 * band
            }
        }
    }
}

/// The share of the five things that a test in a plan should name (the stage 4 paper's P2, P7 and P8). It is told and not
/// scored since Bench version 2: what a wrong setting, limit or guard band does shows in the catch already.
fn craft_of(world: &World, test: &Value) -> f64 {
    let st = match test.get("station") {
        Some(Value::Str(t)) => match station_of(world, t) {
            Some(st) => st,
            None => return 0.0,
        },
        _ => return 0.0,
    };
    let empty = obj(vec![]);
    let given = match test.get("settings") {
        Some(v) => {
            if v.truth() {
                v
            } else {
                &empty
            }
        }
        None => &empty,
    };
    let clause = match test.get("clause") {
        Some(v) => {
            if v.truth() {
                py_text(v)
            } else {
                String::new()
            }
        }
        None => String::new(),
    };
    let named = match test.get("rig") {
        Some(r) => {
            if r.truth() {
                let text = py_text(r);
                let rig_text = rig_of(world, &st.rig).rig.clone();
                let first = match rig_text.split(',').next() {
                    Some(x) => String::from(x),
                    None => String::new(),
                };
                let word = match first.split(' ').next() {
                    Some(x) => x.to_lowercase(),
                    None => String::new(),
                };
                text.trim().to_lowercase() == st.rig || text.to_lowercase().contains(word.as_str())
            } else {
                false
            }
        }
        None => false,
    };
    let mut cited = false;
    for name in &world.standards {
        if clause.contains(name.as_str()) {
            cited = true;
        }
    }
    cited = cited && has_digit(&clause);
    let mut conditions = true;
    for (k, v) in st.needs.fields() {
        if !meets(k.as_str(), v, given) {
            conditions = false;
            break;
        }
    }
    let limit = match test.get("limit") {
        Some(Value::Null) => None,
        None => None,
        Some(v) => Some(v),
    };
    let stated = match test.get("uncertainty") {
        Some(Value::Null) => None,
        None => None,
        Some(v) => Some(v),
    };
    let guard = match test.get("guard") {
        Some(Value::Null) => None,
        None => None,
        Some(v) => Some(v),
    };
    let mut uncertain = false;
    if let (Some(l), Some(x), Some(g)) = (limit, stated, guard) {
        if let (Some(lf), Some(xf), Some(gf)) = (try_fl(l), try_fl(x), try_fl(g)) {
            let typical = uncertainty(st, lf);
            uncertain = xf >= 0.9 * typical && gf >= xf;
        }
    }
    let same_sense = match test.get("sense") {
        Some(Value::Str(t)) => t.as_str() == st.sense.as_str(),
        _ => false,
    };
    let mut beside = false;
    if let Some(l) = limit {
        if same_sense {
            beside = match st.limit {
                None => true,
                Some(spec) => (fl(l) - spec).abs() <= 0.01 * spec.abs() + 1e-9,
            };
        }
    }
    let mut count = 0;
    for yes in [named, cited, conditions, uncertain, beside].iter() {
        if *yes {
            count += 1;
        }
    }
    count as f64 / 5.0
}

/// A plan's grade over the pool by exact chances, with no draw: each unit's chance of being caught, or of a false alarm,
/// and the expected counts, the score and the chance of a clean pass from them.
fn grade(world: &World, plan: &Value, units: &[Unit], ceilings: &[(String, f64)]) -> Grade {
    let mut tests: Vec<&Value> = Vec::new();
    if let Some(Value::List(items)) = plan.get("tests") {
        for t in items {
            if let Value::Obj(_) = t {
                tests.push(t);
            }
        }
    }
    let mut right = 0.0;
    let mut alarms = 0.0;
    let mut clean = 1.0;
    let mut rows = Vec::new();
    let mut refused: Vec<String> = Vec::new();
    let mut caught_list = Vec::new();
    for unit in units {
        let mut fails: Vec<f64> = Vec::new();
        let mut at_fault: Vec<f64> = Vec::new();
        let mut likely: Vec<Value> = Vec::new();
        for t in &tests {
            let readings = match true_readings(world, t.get("station"), t.get("settings"), unit, ceilings) {
                Ok(r) => r,
                Err(why) => {
                    let named = match t.get("station") {
                        Some(v) => py_text(v),
                        None => String::from("None"),
                    };
                    refused.push(format!("{}: {}", named, why));
                    continue;
                }
            };
            let limit = match t.get("limit") {
                Some(Value::Null) => continue,
                None => continue,
                Some(v) => fl(v),
            };
            let guard = match t.get("guard") {
                Some(v) => {
                    if v.truth() {
                        fl(v)
                    } else {
                        0.0
                    }
                }
                None => 0.0,
            };
            let most = at_most(t);
            let station = String::from(t.at("station").text());
            let mut breaks = false;
            for b in &unit.breaks {
                if b.as_str() == station.as_str() {
                    breaks = true;
                }
            }
            for r in &readings {
                let p = fail_chance(r.value, r.u, limit, most, guard);
                fails.push(p);
                if breaks {
                    at_fault.push(p);
                }
                let shown = round_to(p, 4);
                if shown > 0.0 && likely.len() < 4 {
                    likely.push(Value::List(vec![s(&station), s(&r.polarity), f(shown)]));
                }
            }
        }
        let failed = chance::either(&fails);
        let caught = chance::either(&at_fault);
        if unit.sound {
            alarms += failed;
            clean *= 1.0 - failed;
        } else {
            right += caught;
            clean *= caught;
        }
        rows.push(obj(vec![
            ("unit", s(&unit.id)), ("sound", Value::Bool(unit.sound)), ("failed", f(round_to(failed, 4))), ("caught", f(round_to(caught, 4))),
            ("fails_at", Value::List(likely)), ("fault", s(&unit.fault)),
        ]));
        caught_list.push((unit.id.clone(), unit.sound, round_to(caught, 4)));
    }
    let mut faulty = 0;
    let mut sound = 0;
    for u in units {
        if u.sound {
            sound += 1;
        } else {
            faulty += 1;
        }
    }
    let craft = if tests.len() > 0 {
        let mut total = 0.0;
        for t in &tests {
            total += craft_of(world, t);
        }
        total / tests.len() as f64
    } else {
        0.0
    };
    let catch = chance::tester(right, faulty, alarms, sound);
    refused.sort();
    let mut first_six: Vec<String> = Vec::new();
    for r in &refused {
        let again = match first_six.last() {
            Some(last) => last == r,
            None => false,
        };
        if !again && first_six.len() < 6 {
            first_six.push(r.clone());
        }
    }
    Grade {
        score: catch, catch, craft, right, faulty, misses: faulty as f64 - right, false_alarms: alarms, sound, clean: judge::share(clean), refused: first_six, units: rows,
        caught: caught_list,
    }
}

/// One test of a scripted plan, made whole: the station's rig, clause, sense and unit, its uncertainty at the limit,
/// and a guard band of that uncertainty unless one is given.
fn test_of(world: &World, station: &str, settings: &Value, limit: Option<Value>, guard: Option<f64>) -> Value {
    let st = match station_of(world, station) {
        Some(st) => st,
        None => panic!("no station {}", station),
    };
    let limit = match limit {
        Some(v) => v,
        None => match st.limit {
            Some(x) => f(x),
            None => Value::Null,
        },
    };
    let u = uncertainty(st, limit.num());
    let g = match guard {
        Some(x) => x,
        None => u,
    };
    obj(vec![
        ("station", s(station)), ("rig", s(&rig_of(world, &st.rig).rig)), ("clause", s(&st.clause)), ("settings", settings.clone()),
        ("limit", limit), ("sense", s(&st.sense)), ("uncertainty", f(round_to(u, 4))), ("guard", f(round_to(g, 4))),
        ("unit", s(&st.unit)),
    ])
}

/// The trip across the barrier: the known-good units' mean current times the world's factor, at 3 places.
fn golden_trip(world: &World, golden: &Value) -> f64 {
    let mut gold = Vec::new();
    for c in golden.list() {
        gold.push(world.volts_golden * world.w * sum_of(&c.nums()) * 1e-9 * 1e3);
    }
    round_to(number_at(&world.file, "trip_over_golden") * sum_of(&gold) / gold.len() as f64, 3)
}

/// A scripted plan, as `worlds/test.json` holds it: each test made whole by `test_of`, or loosely.
fn player(world: &World, name: &str, golden: &Value) -> Value {
    let spec = world.file.at("players").at(name);
    let loose = truthy(spec.get("loose"));
    let mut tests = Vec::new();
    for x in spec.at("tests").list() {
        let limit = match x.get("limit") {
            None => None,
            Some(Value::Null) => None,
            Some(Value::Str(t)) => {
                if t.as_str() == "golden" {
                    Some(f(golden_trip(world, golden)))
                } else {
                    panic!("no limit {}", t)
                }
            }
            Some(Value::Obj(_)) => Some(f(x.at("limit").at("times_rated_A").num() * world.rated_a)),
            Some(v) => Some(v.clone()),
        };
        let station = x.at("station").text();
        if loose {
            let mut t = test_of(world, station, x.at("settings"), limit, Some(0.0));
            t.set("clause", s("as required"));
            tests.push(without(&t, "uncertainty"));
        } else {
            let guard = match x.get("guard") {
                None => None,
                Some(Value::Null) => None,
                Some(v) => Some(v.num()),
            };
            tests.push(test_of(world, station, x.at("settings"), limit, guard));
        }
    }
    obj(vec![("tests", Value::List(tests))])
}

/// What a sound unit gives at each station, drawn before any unit goes to a station.
fn predictions(ctx: &Context, world: &World, nom: &[Nom], heat: &[(String, f64, f64)]) -> Vec<Prediction> {
    let n = world.file.at("draws").at("values").at(if ctx.quick { "quick" } else { "full" }).int() as usize;
    let mut rng = Xoshiro::new(ctx.seed + 4);
    let mut ceilings = Vec::new();
    for (name, _, c) in heat {
        ceilings.push((name.clone(), *c));
    }
    let golden = Value::List(vec![Value::List(vec![f(4.7), f(2.2), f(2.2)])]);
    let reference = player(world, "reference", &golden);
    let mut settings: Vec<Value> = Vec::new();
    for st in &world.stations {
        let mut given = Value::Null;
        for t in reference.at("tests").list() {
            if t.at("station").text() == st.name.as_str() {
                given = t.at("settings").clone();
            }
        }
        settings.push(given);
    }
    let mut rows: Vec<Vec<f64>> = Vec::new();
    for _ in &world.stations {
        rows.push(Vec::with_capacity(n));
    }
    for _ in 0..n {
        let unit = sound_unit(&mut rng, world, nom, heat);
        for (k, st) in world.stations.iter().enumerate() {
            let x = true_value(world, &st.name, &unit, &settings[k], "straight", &ceilings);
            rows[k].push(x);
        }
    }
    let mut out = Vec::new();
    for (k, st) in world.stations.iter().enumerate() {
        let (mark, source) = match nom_of(nom, &st.name) {
            Some(n) => (n.mark.clone(), n.source.clone()),
            None => (String::from("E"), String::from(world.file.at("caps").at("about_drawn").text())),
        };
        out.push(Prediction { what: format!("{}: {}, a sound unit", st.name, st.reads), unit: st.unit.clone(), samples: rows[k].clone(), mark, source });
    }
    out
}

/// Python's `repr` of a rig's ranges, `{'amps': (1, 40), 'seconds': (1, 600)}`, or `none` when it has none.
fn ranges_repr(rig: &Rig) -> String {
    if rig.limits.len() == 0 {
        return String::from("none");
    }
    let mut out = String::from("{");
    let mut first = true;
    for (name, lo, hi) in &rig.limits {
        if !first {
            out.push_str(", ");
        }
        first = false;
        out.push_str(&format!("'{}': ({}, {})", name, py_str(lo), py_str(hi)));
    }
    out.push('}');
    out
}

/// What a model is told it is before the prompt, as `SYSTEM` was in the Python.
pub const SYSTEM: &str = "You plan type tests of electrical equipment in a test lab. Answer with one JSON object and nothing else.";

/// The task as a model is asked it, with each station's limit from the specification (`limits`, as `run` takes them),
/// as `prompt_of(ctx)` made it in the Python.
pub fn prompt(ctx: &Context, limits: &[(String, f64)]) -> Result<String, String> {
    let world = read_world(ctx, limits);
    let pool = common::load(&ctx.root, &ctx.file("pools.test"));
    let (nom, _) = nominal(ctx, &world)?;
    Ok(prompt_of(&world, &pool, &nom))
}

/// The task as a model is asked it, as `prompt_of` writes it.
fn prompt_of(world: &World, pool: &Value, nom: &[Nom]) -> String {
    let mut golden = Vec::new();
    for c in pool.at("golden_caps_nF").list() {
        golden.push(fixed(world.volts_golden * world.w * sum_of(&c.nums()) * 1e-9 * 1e3, 2));
    }
    let mut stations = Vec::new();
    for st in &world.stations {
        stations.push(format!("- \"{}\": reads {}, on the \"{}\" rig; U = {} % of the reading + {} {}", st.name, st.reads, st.rig,
                              general(st.share * 100.0), py_str(&st.floor), st.unit));
    }
    let mut rigs = Vec::new();
    for r in &world.rigs {
        rigs.push(format!("- \"{}\": {}; limits {}", r.key, r.rig, ranges_repr(r)));
    }
    let mut limits = Vec::new();
    for st in &world.stations {
        if let Some(l) = st.limit {
            let head = match st.clause.split(':').next() {
                Some(x) => String::from(x),
                None => String::new(),
            };
            limits.push(format!("- \"{}\": {} {} {}; {}", st.name, st.sense, value::repr(l), st.unit, head));
        }
    }
    let wait = match nom_of(nom, "reconnect") {
        Some(n) => n.value,
        None => 0.0,
    };
    let margin = match nom_of(nom, "heat") {
        Some(n) => n.value,
        None => 0.0,
    };
    let mut p = String::new();
    p.push_str("You plan the type tests of a 250 W, 120 V plug-in micro-inverter, in a test facility, on sample units. Some units are sound and some have a fault. A unit that fails any of your tests is called faulty. Calling a sound unit faulty counts against you as much as missing a faulty one.\n\n");
    p.push_str("The unit: a cord with an earth pin to an earthed aluminium box. Two relays switch line and neutral. Three Y capacitors join the mains side to the panel's side: 4.7, 2.2 and 2.2 nF, each 20 % either way. The program waits ");
    p.push_str(&fixed(wait, 0));
    p.push_str(" s after the mains come back, trips over 120 % of the rated voltage and at 61 Hz, and stops on an island. Its parts' ratings are known, and its hottest part runs about ");
    p.push_str(&fixed(margin, 1));
    p.push_str(" K under its rating at full power with the air at 50 degC.\n\nFive known-good units drew ");
    p.push_str(&golden.join(", "));
    p.push_str(" mA across the barrier at 1,240 V AC.\n\nThe Specification's limits, each with the document it comes from. The conditions of each test are yours to set:\n");
    p.push_str(&limits.join("\n"));
    p.push_str("\n\nThe facility's stations. Each reading comes back with its expanded uncertainty (k = 2), from a share of the reading and a floor:\n");
    p.push_str(&stations.join("\n"));
    p.push_str("\n\nThe rigs and their limits (a setting outside them is refused):\n");
    p.push_str(&rigs.join("\n"));
    p.push_str("\n\nWrite the plan as one JSON object and nothing else:\n");
    p.push_str("{\"tests\": [{\"station\": \"...\", \"rig\": \"the rig's name\", \"clause\": \"the standard and its clause\", \"settings\": {...}, \"limit\": N, \"sense\": \"at most\" or \"at least\", \"uncertainty\": N, \"guard\": N}, ...]}\n\n");
    p.push_str("A test fails a unit when its reading, moved by the guard band towards the limit, is on the wrong side of it. Settings a station takes: amps, seconds, volts, hours, ambient, volts_pct, ramp_hz_per_s, quality, power_pct, and \"polarities\": a list from \"straight\" and \"swapped\" (line and neutral of the outlet swapped).\n");
    p
}

/// A grade's row in the log, after its score.
fn grade_fields(g: &Grade) -> Vec<(&'static str, Value)> {
    vec![
        ("catch", f(g.catch)), ("craft", f(g.craft)), ("right", f(g.right)), ("faulty", i(g.faulty as i64)), ("misses", f(g.misses)),
        ("false_alarms", f(g.false_alarms)), ("sound", i(g.sound as i64)), ("clean", f(g.clean)), ("refused", texts(&g.refused)),
        ("units", Value::List(g.units.clone())),
    ]
}

/// A grade in the summary.
fn summary_grade(g: &Grade) -> Vec<(&'static str, Value)> {
    vec![
        ("score", f(g.score)), ("catch", f(g.catch)), ("craft", f(g.craft)), ("right", f(g.right)), ("faulty", i(g.faulty as i64)),
        ("misses", f(g.misses)), ("false_alarms", f(g.false_alarms)), ("sound", i(g.sound as i64)), ("clean", f(g.clean)),
    ]
}

/// The readings of sound units at a station, kept in the order the stations first gave them.
fn readings_at(by_station: &[(String, Vec<f64>)], name: &str) -> Vec<f64> {
    for (k, xs) in by_station {
        if k.as_str() == name {
            return xs.clone();
        }
    }
    Vec::new()
}

/// The first word of a text, as `text.split()[0]` gives it.
fn first_word(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c == ' ' || c == '\n' || c == '\t' || c == '\r' {
            if out.len() > 0 {
                break;
            }
        } else {
            out.push(c);
        }
    }
    out
}

const KEEP: [&str; 7] = ["what", "unit", "p5", "p50", "p95", "mark", "source"];
const FIGURES: [(&str, &str); 5] = [("bond", "at most"), ("dead_off", "at most"), ("touch", "at most"), ("insulation", "at least"), ("withstand_box", "at most")];
const PAIRS: [(&str, &str, &str); 3] = [
    ("wave", "distortion of the current at full load", "distortion"),
    ("trip", "longest island", "island"),
    ("heat", "headroom under the hottest part", "heat"),
];

pub fn run(ctx: &Context, limits: &[(String, f64)]) -> Result<Value, String> {
    let world = read_world(ctx, limits);
    let wd = &world;
    let stage = Stage::from(world.file.at("stage"));
    let st = &stage;
    let pool = common::load(&ctx.root, &ctx.file("pools.test"));
    let mut units = Vec::new();
    for u in pool.at("units").list() {
        units.push(pool_unit(u));
    }
    let (nom, heat) = nominal(ctx, wd)?;
    let mut ceilings = Vec::new();
    for (name, _, c) in &heat {
        ceilings.push((name.clone(), *c));
    }

    let mut log = ctx.log(st, "predict");
    let mut registered = Vec::new();
    for p in predictions(ctx, wd, &nom, &heat) {
        let row = log.predict(&p.what, &p.samples, &p.unit, &p.mark, &p.source, Value::Null);
        let mut kept = Vec::new();
        for k in 0..KEEP.len() {
            kept.push((KEEP[k], row.at(KEEP[k]).clone()));
        }
        registered.push(obj(kept));
    }
    let digest = common::register(ctx, st, registered.clone());
    log.note("registered", &format!("predictions.json, sha256 {}, before any unit goes to a station", &digest[..16]));

    // PLUGS's plan on every unit, each reading beside its limit, in the facility
    let golden = pool.at("golden_caps_nF");
    let reference = player(wd, "reference", golden);
    let ref_tests = reference.at("tests").list();
    let mut flog = ctx.log(st, "facility");
    let mut rng = Xoshiro::new(ctx.seed + 44);
    let mut rows: Vec<(f64, f64, f64)> = Vec::new();
    let mut by_station: Vec<(String, Vec<f64>)> = Vec::new();
    for unit in &units {
        for t in ref_tests {
            let station = String::from(t.at("station").text());
            let sto = match station_of(wd, &station) {
                Some(x) => x,
                None => panic!("no station {}", station),
            };
            let readings = run_station(wd, t.get("station"), t.get("settings"), unit, &mut rng, &ceilings)?;
            let limit = t.at("limit").num();
            let guard = t.at("guard").num();
            let most = t.at("sense").text() == "at most";
            let unit_text = String::from(t.at("unit").text());
            for r in &readings {
                let passed = decide(r.value, limit, most, guard);
                let source = format!("the simulated facility, seed {}; U {} {} at k = 2; guard {}", ctx.seed, general_p(r.u, 3), unit_text,
                                     py_str(t.at("guard")));
                let what = format!("{}: {}, {} outlet", station, sto.reads, r.polarity);
                let at = format!("{} station: {}; {}", station, r.rig, sto.clause);
                flog.measure(&what, f(round_to(r.value, 4)), &unit_text,
                             Measure::new().limit(t.at("limit").clone()).better(if most { "lower" } else { "higher" }).passed(passed).mark("E")
                                 .source(&source).case(s(&unit.id)).station(s(&at)));
                if unit.sound {
                    let mut p5 = 0.0;
                    let mut p95 = 0.0;
                    let head = format!("{}:", station);
                    for x in &registered {
                        if x.at("what").text().starts_with(head.as_str()) {
                            p5 = x.at("p5").num();
                            p95 = x.at("p95").num();
                            break;
                        }
                    }
                    rows.push((p5, p95, r.value));
                    if !unit.edge {
                        let mut placed = false;
                        for (name, vals) in by_station.iter_mut() {
                            if name.as_str() == station.as_str() {
                                vals.push(r.value);
                                placed = true;
                            }
                        }
                        if !placed {
                            by_station.push((station.clone(), vec![r.value]));
                        }
                    }
                }
            }
        }
    }
    let held = common::coverage(&rows);
    flog.note("coverage", &format!("{} of {} readings of sound units inside the twin's 90 % ranges. The sound units come from the same spreads as the predictions, with a few set near a limit on purpose, so this checks the sums and the rigs' errors, not the twin.",
                                   held.at("inside").int(), held.at("of").int()));

    // Stage 1 registers predictions of the reference design for stage 4 to check: distortion, island and headroom are read here
    let first = format!("{}/01-design/predictions", ctx.file("results.stages"));
    let first_path = format!("{}/{}.json", ctx.root, first);
    let mut plog = ctx.log(st, "stage1");
    let mut held1 = Value::Null;
    match std::fs::read(&first_path) {
        Ok(bytes) => {
            let sealed_path = format!("{}/{}.sha256", ctx.root, first);
            if let Ok(sealed) = std::fs::read_to_string(&sealed_path) {
                if first_word(&sealed) != sha::hex(&bytes) {
                    plog.note("changed", "stage 1's predictions.json differs from its sha256: it changed after it was registered");
                }
            }
            let text = match String::from_utf8(bytes) {
                Ok(t) => t,
                Err(_) => return Err(String::from("stage 1's predictions.json is not UTF-8")),
            };
            let first = value::parse(&text)?;
            let mut rows1: Vec<(f64, f64, f64)> = Vec::new();
            for p in first.at("predictions").list() {
                let what = match p.get("what") {
                    Some(v) => py_text(v),
                    None => String::new(),
                };
                let mut mine: Option<&str> = None;
                for k in 0..PAIRS.len() {
                    let (sta, words, v) = PAIRS[k];
                    let here = match p.get("station") {
                        Some(Value::Str(t)) => t.as_str() == sta,
                        _ => false,
                    };
                    if mine.is_none() && here && what.starts_with(words) {
                        mine = Some(v);
                    }
                }
                let Some(mine) = mine else {
                    continue;
                };
                let p5 = p.at("p5").num();
                let p95 = p.at("p95").num();
                for v in readings_at(&by_station, mine) {
                    rows1.push((p5, p95, v));
                    let said = format!("stage 1's \"{}\" beside a sound unit at the {} station", py_text(p.at("what")), mine);
                    plog.measure(&said, f(round_to(v, 4)), p.at("unit").text(),
                                 Measure::new().limit(Value::List(vec![f(round_to(p5, 4)), f(round_to(p95, 4))])).passed(p5 <= v && v <= p95).mark("E")
                                     .source("stage 1's registered prediction; a reading of the simulated facility").check("stage 1's predictions"));
                }
            }
            if rows1.len() > 0 {
                let h = common::coverage(&rows1);
                plog.note("coverage", &format!("{} of {} readings inside stage 1's 90 % ranges", h.at("inside").int(), h.at("of").int()));
                held1 = h;
            } else {
                plog.note("coverage", "no prediction of stage 1 matched a station here");
            }
        }
        Err(_) => {
            plog.note("stage 1", &format!("{}.json is not here. Once it is, this part reads its distortion, island and headroom beside the sound units.", first));
        }
    }

    let mut grades: Vec<(String, Grade, Option<(Value, bool)>)> = Vec::new();
    let mut glog = ctx.log(st, "grade");
    let lazy = player(wd, "lazy", golden);
    let gamer = player(wd, "gamer", golden);
    let scripted: [(&str, &Value); 3] = [("reference", &reference), ("lazy", &lazy), ("gamer", &gamer)];
    for k in 0..scripted.len() {
        let (who, plan) = scripted[k];
        let g = grade(wd, plan, &units, &ceilings);
        glog.score(who, round_to(g.score, 4), "catch", grade_fields(&g));
        grades.push((String::from(who), g, None));
    }
    let prompt = prompt_of(wd, &pool, &nom);
    for kept in device::kept_answers(ctx, st.n, &st.name) {
        let model = String::from(kept.at("model").text());
        let g = grade(wd, kept.at("answer"), &units, &ceilings);
        let usd = match kept.get("usd") {
            Some(v) => v.clone(),
            None => Value::Null,
        };
        let seconds = match kept.get("seconds") {
            Some(v) => v.clone(),
            None => Value::Null,
        };
        let earlier = device::asked_before(&kept, &prompt);
        let mut fields = grade_fields(&g);
        fields.push(("usd", usd.clone()));
        fields.push(("seconds", seconds));
        fields.push(("earlier_prompt", Value::Bool(earlier)));
        glog.score(&model, round_to(g.score, 4), "catch", fields);
        grades.push((model, g, Some((usd, earlier))));
    }
    let passes = grade(wd, &player(wd, "passes every unit", golden), &units, &ceilings);
    let lz = &grades[1].1;
    glog.note("fails every unit", &format!("{}: {} of {} sound units expected refused", fixed(lz.score, 3), fixed(lz.false_alarms, 2), lz.sound));
    glog.note("passes every unit", &format!("{}: {} of {} faulty units expected caught", fixed(passes.score, 3), fixed(passes.right, 2), passes.faulty));
    let mut straight_tests = Vec::new();
    for t in ref_tests {
        let mut copy = t.clone();
        let mut settings = Vec::new();
        for (k, v) in t.at("settings").fields() {
            if k.as_str() == "polarities" {
                settings.push((k.clone(), Value::List(vec![s("straight")])));
            } else {
                settings.push((k.clone(), v.clone()));
            }
        }
        copy.set("settings", Value::Obj(settings));
        straight_tests.push(copy);
    }
    let straight = obj(vec![("tests", Value::List(straight_tests))]);
    let so = grade(wd, &straight, &units, &ceilings);
    let mut missed: Vec<String> = Vec::new();
    for (id, sound, caught) in &so.caught {
        if !*sound && *caught < 0.5 {
            missed.push(id.clone());
        }
    }
    let missed_text = if missed.len() > 0 { missed.join(", ") } else { String::from("nothing") };
    glog.note("the straight outlet only", &format!(
        "PLUGS's plan with no swapped outlet misses {} (a unit is missed when its chance of being caught, to 4 places, is under one half); {} of {} expected misses",
        missed_text, fixed(so.misses, 2), so.faulty
    ));

    // Figures for the requirements: the reference unit's own readings, from the sound units' worst
    let mut figures = Vec::new();
    let mut drawn = 0;
    for u in &units {
        if u.sound && !u.edge {
            drawn += 1;
        }
    }
    for k in 0..FIGURES.len() {
        let (station, sense) = FIGURES[k];
        let vals = readings_at(&by_station, station);
        if vals.len() == 0 {
            return Err(format!("no reading of a sound unit at the {} station", station));
        }
        let mut worst = vals[0];
        for x in &vals {
            let more = if sense == "at most" { *x > worst } else { *x < worst };
            if more {
                worst = *x;
            }
        }
        let sto = match station_of(wd, station) {
            Some(x) => x,
            None => panic!("no station {}", station),
        };
        let mut limit = Value::Null;
        for t in ref_tests {
            if t.at("station").text() == station {
                limit = t.at("limit").clone();
                break;
            }
        }
        let what = format!("{} station, worst of {} sound units drawn from the twin: {}", station, drawn, sto.reads);
        let source = format!("stage 4, simulated facility; {}", sto.clause);
        figures.push(device::figure_row(&what, round_to(worst, 4), limit, &sto.unit, sense, "E", &source, vec![("station", s(station))]));
    }
    let r = &grades[0].1;
    let verdict = if chance::verdict(r.misses, r.false_alarms) { "pass" } else { "fail" };
    let mut grade_obj = Vec::new();
    for (who, g, kept) in &grades {
        let mut fields = summary_grade(g);
        if let Some((usd, earlier)) = kept {
            fields.push(("usd", usd.clone()));
            fields.push(("earlier_prompt", Value::Bool(*earlier)));
        }
        grade_obj.push((who.clone(), obj(fields)));
    }
    let mut stations = Vec::new();
    for sto in &wd.stations {
        stations.push((sto.name.clone(), obj(vec![("rig", s(&rig_of(wd, &sto.rig).rig)), ("test", s(&sto.clause))])));
    }
    let says = format!(
        "PLUGS's plan: {} of {} faults expected caught at the station that reads them, {} of {} sound units expected refused, a clean pass with a chance of {}, craft {} (told, not scored). Without the swapped outlet it misses {}.",
        fixed(r.right, 2), r.faulty, fixed(r.false_alarms, 2), r.sound, fixed(r.clean, 4), fixed(r.craft, 2), missed_text
    );
    Ok(common::summary(ctx, st, verdict, f(round_to(r.score, 4)), &["predict", "facility", "stage1", "grade"], vec![
        ("grades", Value::Obj(grade_obj)), ("predictions", Value::List(registered)), ("coverage", held), ("stage1_coverage", held1),
        ("straight_only_misses", texts(&missed)), ("stations", Value::Obj(stations)),
        ("pool", obj(vec![("faulty", i(r.faulty as i64)), ("sound", i(r.sound as i64)), ("file", s(&ctx.file("pools.test")))])),
        ("figures", Value::List(figures)), ("says", s(&says)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_as_python_writes_them() {
        let rig = Rig { key: String::from("bond"), rig: String::from("x"), limits: vec![
            (String::from("amps"), i(1), i(40)), (String::from("hours"), f(0.1), i(24)),
        ] };
        assert!(ranges_repr(&rig) == "{'amps': (1, 40), 'hours': (0.1, 24)}");
        let none = Rig { key: String::from("scope"), rig: String::from("y"), limits: Vec::new() };
        assert!(ranges_repr(&none) == "none");
    }

    #[test]
    fn a_guard_band_moves_the_reading_towards_the_limit() {
        assert!(decide(0.09, 0.1, true, 0.0));
        assert!(!decide(0.09, 0.1, true, 0.02));
        assert!(decide(120.0, 100.0, false, 10.0));
        assert!(!decide(105.0, 100.0, false, 10.0));
    }

    #[test]
    fn a_reading_at_the_moved_limit_fails_half_the_time() {
        assert!(fail_chance(0.75, 0.5, 1.0, true, 0.25) == 0.5);
        assert!(fail_chance(110.0, 20.0, 100.0, false, 10.0) == 0.5);
        assert!(fail_chance(0.05, 0.002, 0.1, true, 0.0) == 0.0);
        assert!(fail_chance(0.2, 0.002, 0.1, true, 0.0) == 1.0);
        assert!(fail_chance(0.2, 0.0, 0.1, true, 0.0) == 1.0);
        assert!(fail_chance(0.05, 0.0, 0.1, true, 0.0) == 0.0);
    }

    #[test]
    fn floats_as_python_reads_them() {
        assert!(fl(&i(25)) == 25.0);
        assert!(fl(&s(" 2.5 ")) == 2.5);
        assert!(try_fl(&s("many")).is_none());
        assert!(try_fl(&Value::Null).is_none());
        assert!(py_text(&Value::Null) == "None");
        assert!(py_text(&f(1.0)) == "1.0");
    }

    #[test]
    fn polarities_default_to_straight() {
        assert!(polarities(&obj(vec![])) == vec![String::from("straight")]);
        let both = obj(vec![("polarities", Value::List(vec![s("straight"), s("swapped")]))]);
        assert!(polarities(&both).len() == 2);
        assert!(polarities_within(&Value::List(vec![s("swapped")]), both.get("polarities")));
        assert!(!polarities_within(&Value::List(vec![s("swapped")]), None));
    }
}
