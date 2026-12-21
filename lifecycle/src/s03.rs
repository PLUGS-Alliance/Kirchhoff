//! Stage 3, assembly: how the device is put together, how long that takes, what comes out wrong, and what catches it.
//! The port of `stages/s03_assembly.py`; its facts are in `worlds/assembly.json`.
//!
//! From the device file and its lands the stage plans the line, predicts the cycle time and the first-pass yield with
//! the defects by kind of joint, and runs a simulated line. The task is the inspection and end-of-line plan: each unit
//! of `stages/pool/s03-units.json` goes through a plan, step by step, and a faulty unit that passes is a miss, a sound
//! unit that fails a false alarm. score = detection(misses, faulty, false alarms, sound).
//!
//! Python's numbers keep their kind here: a sum of integers from the world file stays an integer and is written as one,
//! as Python writes `round(60, 1)` as 60 and `round(83.0, 1)` as 83.0.

use crate::device;
use draw::{Draw, Xoshiro};
use place::common::{self, Context, Measure, Stage};
use place::value::{b, f, fixed, general, i, obj, repr, round_to, s, Value};

/// math.pi, as Python holds it.
const PI: f64 = 3.141592653589793;

/// A Python number: an integer or a float, with its value as a double. Integers here are small enough to be exact.
#[derive(Clone, Copy)]
struct Num {
    x: f64,
    int: bool,
}

fn num_of(v: &Value) -> Num {
    match v {
        Value::Int(n) => Num { x: *n as f64, int: true },
        Value::Bool(t) => Num { x: if *t { 1.0 } else { 0.0 }, int: true },
        other => Num { x: other.num(), int: false },
    }
}

fn int_num(n: i64) -> Num {
    Num { x: n as f64, int: true }
}

fn add(a: Num, c: Num) -> Num {
    Num { x: a.x + c.x, int: a.int && c.int }
}

fn sub(a: Num, c: Num) -> Num {
    Num { x: a.x - c.x, int: a.int && c.int }
}

fn mul(a: Num, c: Num) -> Num {
    Num { x: a.x * c.x, int: a.int && c.int }
}

fn num_value(n: Num) -> Value {
    if n.int { i(n.x as i64) } else { f(n.x) }
}

/// `round(n, places)`: an integer stays the integer, a float is rounded.
fn round_num(n: Num, places: usize) -> Value {
    if n.int { i(n.x as i64) } else { f(round_to(n.x, places)) }
}

/// `str(v)`, as an f-string writes a value.
fn pystr(v: &Value) -> String {
    match v {
        Value::Null => String::from("None"),
        Value::Bool(true) => String::from("True"),
        Value::Bool(false) => String::from("False"),
        Value::Int(n) => format!("{}", n),
        Value::Float(x) => repr(*x),
        Value::Str(t) => t.clone(),
        other => other.dumps(false, false),
    }
}

/// `float(v or default)`.
fn float_or(v: Option<&Value>, default: f64) -> f64 {
    match v {
        Some(x) if x.truth() => match x {
            Value::Str(t) => match t.trim().parse::<f64>() {
                Ok(y) => y,
                Err(_) => default,
            },
            Value::Int(_) | Value::Float(_) | Value::Bool(_) => x.num(),
            _ => default,
        },
        _ => default,
    }
}

/// A number to compare, as Python compares numbers.
fn as_f64(v: &Value) -> f64 {
    match v {
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => v.num(),
        _ => f64::NAN,
    }
}

/// The items of `x or []`: a list's items, a text's characters, nothing otherwise.
fn items_of(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::List(items)) => items.clone(),
        Some(Value::Str(t)) => {
            let mut out = Vec::new();
            for c in t.chars() {
                out.push(Value::Str(c.to_string()));
            }
            out
        }
        _ => Vec::new(),
    }
}

/// `step.get(key)` as a text, if it is one.
fn text_at<'a>(step: &'a Value, key: &str) -> Option<&'a str> {
    match step.get(key) {
        Some(Value::Str(t)) => Some(t.as_str()),
        _ => None,
    }
}

fn is_obj(v: &Value) -> bool {
    matches!(v, Value::Obj(_))
}

/// `unit['seen_by'].get(key, 0.0)`.
fn seen_by(unit: &Value, key: &str) -> f64 {
    match unit.at("seen_by").get(key) {
        Some(v) => v.num(),
        None => 0.0,
    }
}

fn contains(list: &[String], key: &str) -> bool {
    for k in list {
        if k.as_str() == key {
            return true;
        }
    }
    false
}

/// Adds a key to a set kept as a list.
fn put(seen: &mut Vec<String>, key: String) {
    if !contains(seen, &key) {
        seen.push(key);
    }
}

/// `x in values` for a list of texts in the world file.
fn named_in(values: &Value, x: &str) -> bool {
    for v in values.list() {
        if let Value::Str(t) = v {
            if t.as_str() == x {
                return true;
            }
        }
    }
    false
}

/// The facts the stage reads from its world file.
struct World {
    w: Value,
    omega: f64,
    hipot: (Value, Value),
    earth: (Value, Value),
    strip: (Value, Value),
    spread_seconds: f64,
    spread_rates: f64,
    strip_gauge: f64,
    earth_meter: f64,
    hipot_meter: f64,
}

impl World {
    fn load(ctx: &Context) -> World {
        let w = common::world(&ctx.root, "assembly");
        let hertz = match device::number(ctx.device.at("rating").at("frequency")) {
            Some(x) => x,
            None => 60.0,
        };
        let spread = w.at("spread").clone();
        World {
            omega: 2.0 * PI * hertz,
            hipot: (w.at("hipot").at("volts").clone(), w.at("hipot").at("seconds").clone()),
            earth: (w.at("earth").at("amps").clone(), w.at("earth").at("seconds").clone()),
            strip: (w.at("strip").at("mm").clone(), w.at("strip").at("tolerance").clone()),
            spread_seconds: spread.at("seconds").at("value").num(),
            spread_rates: spread.at("rates").at("value").num(),
            strip_gauge: spread.at("strip_gauge").at("value").num(),
            earth_meter: spread.at("earth_meter").at("value").num(),
            hipot_meter: spread.at("hipot_meter").at("value").num(),
            w,
        }
    }

    fn seconds(&self, key: &str) -> Num {
        num_of(self.w.at("seconds").at("values").at(key))
    }

    fn sees(&self, kind: &str) -> &Value {
        self.w.at("sees").at("values").at(kind)
    }
}

/// The line's parts for one unit: (ref, land), by machine and with leads; and the joints of each kind, in the order
/// they are first met.
struct Line {
    smd: Vec<(String, String)>,
    tht: Vec<(String, String)>,
    joints: Vec<(String, i64)>,
}

fn leaded(pads: &Value) -> bool {
    pads.list()[0].list().len() == 6
}

fn joint_kind(world: &World, land: &str, pads: &Value) -> String {
    if leaded(pads) {
        return String::from(if named_in(world.w.at("heavy"), land) { "leads, by hand" } else { "leads, selective solder" });
    }
    for (kind, lands) in world.w.at("joint_kinds").fields() {
        if named_in(lands, land) {
            return kind.clone();
        }
    }
    String::from("chip")
}

fn line_of(world: &World, dev: &Value) -> Line {
    let mut parts: Vec<(String, Value)> = dev.at("parts").fields().clone();
    parts.sort_by(|a, c| a.0.cmp(&c.0));
    let mut line = Line { smd: Vec::new(), tht: Vec::new(), joints: Vec::new() };
    for (reference, part) in parts.iter() {
        let t = dev.at("types").at(part.at("type").text());
        let land = String::from(t.at("land").text());
        if named_in(world.w.at("skip_lands"), &land) {
            continue;
        }
        let pads = dev.at("lands").at(&land).at("pads");
        let kind = joint_kind(world, &land, pads);
        if leaded(pads) {
            line.tht.push((reference.clone(), land.clone()));
        } else {
            line.smd.push((reference.clone(), land.clone()));
        }
        let count = pads.list().len() as i64;
        let mut found = false;
        for pair in line.joints.iter_mut() {
            if pair.0 == kind {
                pair.1 += count;
                found = true;
            }
        }
        if !found {
            line.joints.push((kind, count));
        }
    }
    line
}

fn joints_of(line: &Line, kind: &str) -> i64 {
    for (k, n) in line.joints.iter() {
        if k.as_str() == kind {
            return *n;
        }
    }
    0
}

fn heavy_count(world: &World, line: &Line) -> i64 {
    let mut n = 0;
    for (_, land) in line.tht.iter() {
        if named_in(world.w.at("heavy"), land) {
            n += 1;
        }
    }
    n
}

/// A station of the line: its name, its seconds for one unit, and whether hands do it.
#[derive(Clone)]
struct Station {
    name: String,
    seconds: Num,
    hands: bool,
}

fn station(out: &mut Vec<Station>, name: String, seconds: Num, hands: bool) {
    out.push(Station { name, seconds, hands });
}

/// Seconds at each station for one unit, and the function test's seconds, which run on positions side by side.
fn seconds_of(world: &World, line: &Line, wait: Num) -> (Vec<Station>, Num) {
    let heavy = heavy_count(world, line);
    let screws = num_of(world.w.at("counts").at("values").at("screw"));
    let smd = line.smd.len() as i64;
    let tht = line.tht.len() as i64;
    let mut out = Vec::new();
    station(&mut out, String::from("print and place, by machine"),
            add(world.seconds("print"), mul(world.seconds("place each part"), int_num(smd))), false);
    station(&mut out, String::from("reflow"), world.seconds("reflow, the line's beat"), false);
    station(&mut out, String::from("optical inspection"), world.seconds("aoi"), false);
    station(&mut out, String::from("insert the leaded parts"),
            add(mul(world.seconds("insert each part"), int_num(tht - heavy)), mul(world.seconds("insert a heavy part"), int_num(heavy))), true);
    station(&mut out, String::from("selective solder"),
            mul(world.seconds("selective solder each joint"), int_num(joints_of(line, "leads, selective solder"))), false);
    station(&mut out, String::from("hand solder the heavy parts"),
            mul(world.seconds("hand solder each joint"), int_num(joints_of(line, "leads, by hand"))), true);
    station(&mut out, String::from("program and lock"), world.seconds("program and lock"), true);
    let mut into = int_num(0);
    for k in ["pads on the blocks", "board into the box", "earth lug and nut", "cord into J2, stripped and ferruled", "panel leads into J1"] {
        into = add(into, world.seconds(k));
    }
    station(&mut out, String::from("into the box: pads, board, earth lug, cord, panel leads"), into, true);
    let close = add(add(add(add(world.seconds("foam ring"), world.seconds("lid")), mul(screws, world.seconds("each screw"))),
                        world.seconds("light pipe")), world.seconds("label"));
    station(&mut out, format!("close the box: foam ring, lid, {} screws, light pipe, label", pystr(&num_value(screws))), close, true);
    station(&mut out, String::from("look at the wiring"), world.seconds("look at the wiring"), true);
    let tests = add(add(add(add(world.seconds("earth test, with connecting"), mul(int_num(2), world.seconds("dielectric test, with connecting"))),
                            world.seconds("polarity")), world.seconds("discharge test")), world.seconds("pack"));
    station(&mut out, String::from("earth, dielectric, polarity, discharge and pack"), tests, true);
    (out, add(wait, world.seconds("function test at power")))
}

/// Each station's seconds drawn with its spread: v exp(N(0, sigma)), in the stations' order.
fn drawn(stations: &[Station], rng: &mut Xoshiro, sigma: f64) -> Vec<(f64, bool)> {
    let mut out = Vec::with_capacity(stations.len());
    for st in stations {
        out.push((st.seconds.x * rng.normal(0.0, sigma).exp_nearest(), st.hands));
    }
    out
}

/// The slowest station: the first of the greatest, as Python's `max` gives it.
fn beat_of(t: &[(f64, bool)]) -> f64 {
    let mut most = t[0].0;
    for (v, _) in t.iter() {
        if *v > most {
            most = *v;
        }
    }
    most
}

fn beat_num(stations: &[Station]) -> Num {
    let mut most = stations[0].seconds;
    for st in stations {
        if st.seconds.x > most.x {
            most = st.seconds;
        }
    }
    most
}

fn labour_of(t: &[(f64, bool)]) -> f64 {
    let mut total = 0.0;
    for (v, hands) in t.iter() {
        if *hands {
            total += *v;
        }
    }
    total / 60.0
}

/// Sets a kind's defects, in place if it is there, as a Python dict does.
fn set_per(per: &mut Vec<(String, Num)>, k: &str, v: Num) {
    for pair in per.iter_mut() {
        if pair.0.as_str() == k {
            pair.1 = v;
            return;
        }
    }
    per.push((String::from(k), v));
}

/// Defects in a million units, by kind, in the order Python's dict keeps them.
fn defects(world: &World, line: &Line) -> Vec<(String, Num)> {
    let jv = world.w.at("joints").at("values");
    let sv = world.w.at("steps_ppm").at("values");
    let counts = world.w.at("counts").at("values");
    let mut per: Vec<(String, Num)> = Vec::new();
    for (k, n) in line.joints.iter() {
        set_per(&mut per, k, mul(num_of(jv.at(k)), int_num(*n)));
    }
    set_per(&mut per, "placed wrong", mul(num_of(sv.at("placed wrong")), int_num(line.smd.len() as i64)));
    set_per(&mut per, "inserted wrong", mul(num_of(sv.at("inserted wrong")), int_num(line.tht.len() as i64)));
    set_per(&mut per, "termination", mul(num_of(sv.at("termination")), num_of(counts.at("termination"))));
    set_per(&mut per, "screw", mul(num_of(sv.at("screw")), num_of(counts.at("screw"))));
    for k in ["foam ring", "pads", "program", "routing"] {
        set_per(&mut per, k, num_of(sv.at(k)));
    }
    per
}

/// What a plan looks with: `aoi`, `tht_visual:fillet`, `torque_log:J2` and so on.
fn keys(plan: &Value) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for step in items_of(plan.get("steps")) {
        if !is_obj(&step) {
            continue;
        }
        match text_at(&step, "step") {
            Some(k) if k == "aoi" || k == "hash" || k == "polarity" || k == "function" || k == "earth" || k == "discharge" || k == "xray" => {
                put(&mut seen, String::from(k));
            }
            Some(k) if k == "tht_visual" || k == "wiring_visual" || k == "routing_visual" || k == "box_visual" => {
                for c in items_of(step.get("criteria")) {
                    put(&mut seen, format!("{}:{}", k, pystr(&c)));
                }
            }
            Some("torque_log") => {
                for j in items_of(step.get("joints")) {
                    put(&mut seen, format!("torque_log:{}", pystr(&j)));
                }
                for k in ["count", "angle"] {
                    if let Some(v) = step.get(k) {
                        if v.truth() {
                            put(&mut seen, format!("torque_log:{}", k));
                        }
                    }
                }
            }
            Some("hipot") => {
                let between = match step.get("between") {
                    Some(v) => pystr(v),
                    None => String::from("None"),
                };
                put(&mut seen, format!("hipot:{}", between));
            }
            _ => {}
        }
    }
    seen
}

/// The share of a kind's defects that every step of a plan misses: the product of 1 - p over the steps that see it.
fn missed_share(world: &World, kind: &str, seen: &[String]) -> f64 {
    let mut missed = 1.0;
    for (key, p) in world.sees(kind).fields() {
        if contains(seen, key) {
            missed *= 1.0 - p.num();
        }
    }
    missed
}

/// Defects in a million that pass every step of a plan.
fn escapes(world: &World, per: &[(String, f64)], seen: &[String]) -> f64 {
    let mut left = 0.0;
    for (kind, ppm) in per.iter() {
        left += *ppm * missed_share(world, kind, seen);
    }
    left
}

/// The first two of `step.get(key) or default`, as Python unpacks `[:2]`.
fn band(step: &Value, key: &str, default: (Value, Value)) -> (Value, Value) {
    match step.get(key) {
        Some(Value::List(items)) if items.len() >= 2 => (items[0].clone(), items[1].clone()),
        _ => default,
    }
}

/// `unit['where'] in (step.get('parts') or [])`.
fn names_part(step: &Value, where_: &str) -> bool {
    match step.get("parts") {
        Some(Value::Str(t)) => t.contains(where_),
        other => {
            for p in items_of(other) {
                if let Value::Str(t) = p {
                    if t.as_str() == where_ {
                        return true;
                    }
                }
            }
            false
        }
    }
}

/// One unit through one plan: the first step that fails it, with what that step read, or none.
fn through(world: &World, plan: &Value, unit: &Value, rng: &mut Xoshiro) -> Option<String> {
    let v = unit.at("values");
    let where_ = unit.at("where").text();
    for step in items_of(plan.get("steps")) {
        if !is_obj(&step) {
            continue;
        }
        let kind = text_at(&step, "step");
        let roll = rng.random();
        match kind {
            Some("xray") => {
                if names_part(&step, where_) && roll < seen_by(unit, "xray") {
                    return Some(format!("X-ray sees it at {}", where_));
                }
            }
            Some(k) if k == "aoi" || k == "hash" => {
                if roll < seen_by(unit, k) || (k == "hash" && !v.at("hash_ok").truth()) {
                    return Some(format!("{} sees it", k));
                }
            }
            Some(k) if k == "tht_visual" || k == "routing_visual" || k == "box_visual" || k == "wiring_visual" => {
                for c in items_of(step.get("criteria")) {
                    let strip = match &c {
                        Value::Str(t) => t.as_str() == "strip_length",
                        _ => false,
                    };
                    if strip {
                        let mm = num_of(&world.strip.0);
                        let one = int_num(1);
                        let (lo, hi) = band(&step, "strip_mm", (num_value(sub(mm, one)), num_value(add(mm, one))));
                        let read = v.at("strip_mm").num() + rng.normal(0.0, world.strip_gauge);
                        if !(as_f64(&lo) <= read && read <= as_f64(&hi)) {
                            return Some(format!("strip length {} mm, outside {} to {}", fixed(read, 2), pystr(&lo), pystr(&hi)));
                        }
                    } else {
                        let key = format!("{}:{}", k, pystr(&c));
                        if rng.random() < seen_by(unit, &key) {
                            return Some(format!("{} sees it: {}", k, pystr(&c)));
                        }
                    }
                }
            }
            Some("torque_log") => {
                let mut joints = items_of(step.get("joints"));
                for k in ["count", "angle"] {
                    if let Some(x) = step.get(k) {
                        if x.truth() {
                            joints.push(s(k));
                        }
                    }
                }
                for j in joints.iter() {
                    let key = format!("torque_log:{}", pystr(j));
                    if rng.random() < seen_by(unit, &key) {
                        return Some(format!("torque log: {}", pystr(j)));
                    }
                }
            }
            Some("earth") => {
                let amps = float_or(step.get("amps"), 0.0);
                let limit = float_or(step.get("limit_mohm"), 1e9);
                if amps >= 1.0 {
                    let read = v.at("bond_mohm").num() + rng.normal(0.0, world.earth_meter);
                    if read > limit {
                        return Some(format!("earth {} mohm, over {}", fixed(read, 0), fixed(limit, 0)));
                    }
                }
            }
            Some("hipot") => {
                let volts = float_or(step.get("volts"), 0.0);
                let trip = float_or(step.get("trip_mA"), 1e9);
                if volts > 0.0 {
                    let mut read = f64::NAN;
                    let mut tested = false;
                    match text_at(&step, "between") {
                        Some("mains-box") => {
                            if v.at("breakdown_box").truth() && volts >= 1000.0 {
                                return Some(String::from("dielectric, mains to box: breaks down"));
                            }
                            read = v.at("hipot_box_mA").num() * volts / 1500.0;
                            tested = true;
                        }
                        Some("mains-panel") => {
                            read = volts * world.omega * v.at("barrier_nF").num() * 1e-9 * 1e3 * (1.0 + rng.normal(0.0, world.hipot_meter));
                            tested = true;
                        }
                        _ => {}
                    }
                    if tested && read > trip {
                        let name = match text_at(&step, "between") {
                            Some(t) => String::from(t),
                            None => String::from("None"),
                        };
                        return Some(format!("dielectric, {}: {} mA, over {}", name, fixed(read, 2), repr(trip)));
                    }
                }
            }
            Some("polarity") => {
                if !v.at("polarity_ok").truth() {
                    return Some(String::from("polarity: the line blade does not reach F1"));
                }
            }
            Some("function") => {
                let (lo, hi) = band(&step, "power_band_pct", (i(0), i(1000)));
                if !v.at("starts").truth() {
                    return Some(format!("function: no power, the lamp says {}", pystr(v.at("lamp"))));
                }
                let power = v.at("power_pct");
                if !(as_f64(&lo) <= power.num() && power.num() <= as_f64(&hi)) {
                    return Some(format!("function: {} % of the rated power, outside {} to {}", pystr(power), pystr(&lo), pystr(&hi)));
                }
            }
            Some("discharge") => {
                let limit = float_or(step.get("limit_V"), 1e9);
                let blades = v.at("blades_V");
                if blades.num() > limit {
                    return Some(format!("discharge: {} V on the blades, over {}", pystr(blades), repr(limit)));
                }
            }
            _ => {}
        }
    }
    None
}

/// A plan's grade over the pool.
struct Grade {
    score: f64,
    misses: usize,
    faulty: usize,
    false_alarms: usize,
    sound: usize,
    units: Vec<Value>,
}

fn grade(ctx: &Context, world: &World, plan: &Value, pool: &Value, who: &str) -> Grade {
    let mut rng = ctx.rng(&format!("s03-grade-{}", who));
    let mut misses = 0usize;
    let mut alarms = 0usize;
    let mut faulty = 0usize;
    let mut sound = 0usize;
    let mut rows = Vec::new();
    for unit in pool.at("units").list() {
        let why = through(world, plan, unit, &mut rng);
        let failed = why.is_some();
        let is_sound = unit.at("sound").truth();
        if is_sound {
            sound += 1;
        } else {
            faulty += 1;
        }
        if is_sound && failed {
            alarms += 1;
        }
        if !is_sound && !failed {
            misses += 1;
        }
        let said = match why {
            Some(t) => s(&t),
            None => Value::Null,
        };
        rows.push(obj(vec![
            ("unit", unit.at("id").clone()), ("sound", unit.at("sound").clone()), ("failed", b(failed)), ("why", said),
            ("fault", unit.at("fault").clone()),
        ]));
    }
    Grade { score: common::detection(misses, faulty, alarms, sound), misses, faulty, false_alarms: alarms, sound, units: rows }
}

/// A scripted player's plan, as the world file holds it.
fn player(world: &World, name: &str) -> Value {
    let mut steps = Vec::new();
    for step in world.w.at("players").at(name).at("steps").list() {
        steps.push(step.clone());
    }
    obj(vec![("steps", Value::List(steps))])
}

/// PLUGS's plan. Its settings come from the world's hipot, earth and strip, and the trip across the barrier from the
/// known-good units' mean (synthesis, conflict 11).
fn reference(world: &World, pool: &Value) -> Value {
    let golden = pool.at("golden_barrier_nF").list();
    let volts = world.hipot.0.num();
    let mut total = 0.0;
    for c in golden {
        total += volts * world.omega * c.num() * 1e-9 * 1e3;
    }
    let mean = total / golden.len() as f64;
    let trip = round_to(mean * world.w.at("trip_over_golden").at("value").num(), 2);
    let plan = player(world, "reference");
    let mut steps = Vec::new();
    for step in plan.at("steps").list() {
        let mut out = Vec::new();
        for (key, value) in step.fields() {
            let marker = match value {
                Value::Str(t) => t.as_str(),
                _ => "",
            };
            let given = if marker == "=hipot" {
                if key.as_str() == "volts" { world.hipot.0.clone() } else { world.hipot.1.clone() }
            } else if marker == "=earth" {
                if key.as_str() == "amps" { world.earth.0.clone() } else { world.earth.1.clone() }
            } else if marker == "=strip" {
                let mm = num_of(&world.strip.0);
                let tol = num_of(&world.strip.1);
                Value::List(vec![num_value(sub(mm, tol)), num_value(add(mm, tol))])
            } else if marker == "=golden" {
                f(trip)
            } else {
                value.clone()
            };
            out.push((key.clone(), given));
        }
        steps.push(Value::Obj(out));
    }
    obj(vec![("steps", Value::List(steps))])
}

/// One prediction, drawn before any unit is built.
struct Made {
    what: &'static str,
    unit: &'static str,
    samples: Vec<f64>,
    source: &'static str,
}

fn predictions(ctx: &Context, world: &World, per: &[(String, Num)], seen: &[String], stations: &[Station]) -> Vec<Made> {
    let n = world.w.at("draws").at("values").at(if ctx.quick { "quick" } else { "full" }).int() as usize;
    let mut rng = Xoshiro::new(ctx.seed + 3);
    let mut yields = Vec::with_capacity(n);
    let mut faults = Vec::with_capacity(n);
    let mut escaped = Vec::with_capacity(n);
    let mut labour = Vec::with_capacity(n);
    let mut beat = Vec::with_capacity(n);
    for _ in 0..n {
        let mut scale = Vec::with_capacity(per.len());
        for _ in per.iter() {
            scale.push(rng.normal(0.0, world.spread_rates).exp_nearest());
        }
        let mut rates: Vec<(String, f64)> = Vec::with_capacity(per.len());
        let mut sum = 0.0;
        for (k, pair) in per.iter().enumerate() {
            let r = pair.1.x * scale[k];
            sum += r;
            rates.push((pair.0.clone(), r));
        }
        let total = sum / 1e6;
        yields.push(100.0 * (-total).exp_nearest());
        faults.push(total);
        escaped.push(escapes(world, &rates, seen) / 1e3);
        let t = drawn(stations, &mut rng, world.spread_seconds);
        labour.push(labour_of(&t));
        beat.push(beat_of(&t));
    }
    vec![
        Made { what: "first-pass yield, units with no defect", unit: "%", samples: yields,
               source: "defects in a million by joint and step, all guesses, a factor of two either way" },
        Made { what: "defects in one unit, on average", unit: "defects", samples: faults, source: "the same" },
        Made { what: "units with a defect that pass PLUGS's plan, in 1,000", unit: "units", samples: escaped,
               source: "the same, and what each step sees, as guesses" },
        Made { what: "minutes of hands for one unit, tests included", unit: "min", samples: labour,
               source: "seconds for each step, guesses, 25 % either way" },
        Made { what: "the line's beat: seconds between two units at its slowest station", unit: "s", samples: beat, source: "the same" },
    ]
}

/// The task as a model is asked it, byte for byte as `prompt_of` writes it.
fn prompt_of(ctx: &Context, world: &World, line: &Line, pool: &Value, wait: &Value) -> String {
    let smd = format!("{}", line.smd.len());
    let tht = format!("{}", line.tht.len());
    let bond = pystr(&ctx.device.at("case").at("bond").list()[0]);
    let strip = general(world.strip.0.num());
    let tol = general(world.strip.1.num());
    let wait = fixed(wait.num(), 0);
    let mut currents = Vec::new();
    for c in pool.at("golden_barrier_nF").list() {
        currents.push(fixed(1500.0 * world.omega * c.num() * 1e-9 * 1e3, 2));
    }
    let golden = currents.join(", ");
    let mut lines = Vec::new();
    for (k, v) in world.w.at("menu").fields() {
        lines.push(format!("- \"{}\": {}", k, pystr(v)));
    }
    let menu = lines.join("\n");
    let mut out = String::new();
    out.push_str("You plan the inspection and the end-of-line tests for a 250 W plug-in micro-inverter, built on a small line. Every unit goes through your plan, and a unit that fails any step is set aside.\n\nThe unit: ");
    out.push_str(&smd);
    out.push_str(" parts placed by machine on the face of the board, ");
    out.push_str(&tht);
    out.push_str(" parts with leads (T1, T2, L3, L4, K1 and K2 are heavy and soldered by hand). The chip U6 is programmed and locked through four bare holes J3, and its program has a release record with a SHA-256 hash. The board lies on soft pads in an aluminium box. A cord of three 14 AWG wires goes to the mains terminal J2 (line and neutral) and to an earth stud on the box with a ring lug under a nut. The panel's leads go to J1. A ring of silicone foam lies loose in the rim, and the lid is held by 8 M4 screws. The lid has blocks that press on the hot parts through pads.\n\nThe device's own figures:\n- the most between the plug's earth pin and any point of the box: ");
    out.push_str(&bond);
    out.push_str(", for the factory to measure on each unit\n- the voltage on the blades 0.1 s after the plug is pulled: under 34 V\n- the fuse F1 is in the line\n- J2 takes the cord's wires stripped ");
    out.push_str(&strip);
    out.push_str(" mm, ");
    out.push_str(&tol);
    out.push_str(" either way, each in a ferrule\n- the program waits ");
    out.push_str(&wait);
    out.push_str(" s before it feeds, and then ramps up over 300 s; a sound unit gives 97 to 100 % of its rated 250 W at full sun\n- three Y capacitors, 4.7, 2.2 and 2.2 nF, each 20 % either way, join the mains side to the panel's side\n- five known-good units drew these currents at 1,500 V AC from the mains side to the panel's side: ");
    out.push_str(&golden);
    out.push_str(" mA\n\nThe menu of steps. Use only these, with these fields:\n");
    out.push_str(&menu);
    out.push_str("\n\nAnswer with one JSON object and nothing else:\n{\"steps\": [{\"step\": \"...\", ...}, ...], \"why\": \"one or two sentences\"}\n");
    out
}

fn grade_fields(g: &Grade) -> Vec<(&'static str, Value)> {
    vec![
        ("misses", i(g.misses as i64)), ("faulty", i(g.faulty as i64)), ("false_alarms", i(g.false_alarms as i64)),
        ("sound", i(g.sound as i64)), ("units", Value::List(g.units.clone())),
    ]
}

fn grade_summary(g: &Grade) -> Vec<(&'static str, Value)> {
    vec![
        ("score", f(g.score)), ("misses", i(g.misses as i64)), ("faulty", i(g.faulty as i64)),
        ("false_alarms", i(g.false_alarms as i64)), ("sound", i(g.sound as i64)),
    ]
}

fn or_null(v: Option<&Value>) -> Value {
    match v {
        Some(x) => x.clone(),
        None => Value::Null,
    }
}

pub fn run(ctx: &Context) -> Result<Value, String> {
    let world = World::load(ctx);
    let stage = Stage::from(world.w.at("stage"));
    let st = &stage;
    let wait_value = device::load(&ctx.root, "results/micro-inverter/firmware.json").at("waits_s").clone();
    let wait = num_of(&wait_value);
    let pool = common::load(&ctx.root, "stages/pool/s03-units.json");
    let line = line_of(&world, &ctx.device);
    let ref_plan = reference(&world, &pool);

    // Predictions, registered before any unit is built
    let mut log = ctx.log(st, "predict");
    let per = defects(&world, &line);
    let seen = keys(&ref_plan);
    let (stations, function) = seconds_of(&world, &line, wait);
    let made = predictions(ctx, &world, &per, &seen, &stations);
    let mut registered = Vec::new();
    for p in made.iter() {
        let row = log.predict(p.what, &p.samples, p.unit, "?", p.source, Value::Null);
        let mut kept = Vec::new();
        for k in ["what", "unit", "p5", "p50", "p95", "mark", "source"] {
            kept.push((k, row.at(k).clone()));
        }
        registered.push(obj(kept));
    }
    let digest = common::register(ctx, st, registered.clone());
    log.note("registered", &format!("predictions.json, sha256 {}, before any unit is built", &digest[..16]));

    // The line's plan
    let mut plan_log = ctx.log(st, "line");
    plan_log.note("parts", &format!("{} parts on the face by machine, {} with leads, of which {} heavy ones by hand: T1, T2, L3, L4, K1, K2",
                                    line.smd.len(), line.tht.len(), heavy_count(&world, &line)));
    let mut joints_sorted = line.joints.clone();
    joints_sorted.sort_by(|a, c| a.0.cmp(&c.0));
    for (kind, n) in joints_sorted.iter() {
        plan_log.measure(&format!("joints, {}", kind), i(*n), "joints", Measure::new().mark("K").source("the device file's lands").check("line plan"));
    }
    let mut per_sorted = per.clone();
    per_sorted.sort_by(|a, c| c.1.x.partial_cmp(&a.1.x).unwrap());
    for (kind, ppm) in per_sorted.iter() {
        plan_log.measure(&format!("defects in a million units, {}", kind), round_num(*ppm, 1), "ppm",
                         Measure::new().mark("?").source("JOINTS and STEPS_PPM, guesses").check("line plan"));
    }
    let waits = format!("results/micro-inverter/firmware.json: the program waits {} s before it feeds", pystr(&wait_value));
    plan_log.measure("seconds of the function test, of which the program waits out", round_num(function, 1), "s",
                     Measure::new().mark("K").source(&waits).check("line plan"));
    for one in stations.iter() {
        let name = format!("seconds at the station: {}{}", one.name, if one.hands { "" } else { ", by machine" });
        plan_log.measure(&name, round_num(one.seconds, 1), "s", Measure::new().mark("?").source("SECONDS, guesses of a small line").check("line plan"));
    }
    let beat = beat_num(&stations);
    let positions = (function.x / beat.x).ceil() as i64;
    plan_log.note("function test", &format!("The program waits {} s before it feeds, and has no factory mode. At a beat of {} s the line needs {} test positions side by side for it.",
                                            fixed(wait.x, 0), fixed(beat.x, 0), positions));
    plan_log.note("cord entry", "The box has no hole for the cord (GAPS.md, open 6). The plan takes a gland that the box doesn't have yet.");
    plan_log.note("test pads", "With the relays open, a dielectric test through the plug stresses only the plug's side. The barrier from the mains' side to the panel's side is tested on the board, before the box, through pads behind the relays. The board has no such pads yet.");

    // The world: a run of units, with the world's own defect rates, through PLUGS's plan
    let mut wlog = ctx.log(st, "world");
    let mut wrng = Xoshiro::new(ctx.seed + 30);
    let mut truth: Vec<(String, f64)> = Vec::with_capacity(per.len());
    for pair in per.iter() {
        truth.push((pair.0.clone(), pair.1.x * wrng.normal(0.0, world.spread_rates).exp_nearest()));
    }
    let units = world.w.at("world_units").at("value").int();
    let mut good = 0i64;
    let mut escaped = 0i64;
    for _ in 0..units {
        let mut bad: Vec<String> = Vec::new();
        for pair in truth.iter() {
            if wrng.random() < pair.1 / 1e6 {
                bad.push(pair.0.clone());
            }
        }
        if bad.len() == 0 {
            good += 1;
        } else {
            let mut all = true;
            for k in bad.iter() {
                let draw = wrng.random();
                if !(draw > 1.0 - missed_share(&world, k, &seen)) {
                    all = false;
                    break;
                }
            }
            if all {
                escaped += 1;
            }
        }
    }
    let t = drawn(&stations, &mut wrng, world.spread_seconds);
    let mut truth_total = 0.0;
    for pair in truth.iter() {
        truth_total += pair.1;
    }
    let measured: Vec<(&str, f64, &str)> = vec![
        ("first-pass yield, units with no defect", (100 * good) as f64 / units as f64, "%"),
        ("defects in one unit, on average", truth_total / 1e6, "defects"),
        ("units with a defect that pass PLUGS's plan, in 1,000", (1000 * escaped) as f64 / units as f64, "units"),
        ("minutes of hands for one unit, tests included", labour_of(&t), "min"),
        ("the line's beat: seconds between two units at its slowest station", beat_of(&t), "s"),
    ];
    let mut rows = Vec::new();
    let source = format!("a simulated run of {} units, seed {}; not a real line", units, ctx.seed);
    for (k, m) in measured.iter().enumerate() {
        let p = &registered[k];
        let p5 = p.at("p5").num();
        let p95 = p.at("p95").num();
        let x = m.1;
        rows.push((p5, p95, x));
        let limit = Value::List(vec![f(round_to(p5, 4)), f(round_to(p95, 4))]);
        wlog.measure(m.0, f(round_to(x, 4)), m.2,
                     Measure::new().limit(limit).passed(p5 <= x && x <= p95).mark("?").source(&source).check("assembly world"));
    }
    let held = common::coverage(&rows);
    wlog.note("coverage", &format!("{} of {} inside the 90 % ranges. The world draws its rates from the same guesses as the twin, so this checks the sums, not the guesses. A real line's records are what Rev 1 puts beside them.",
                                   pystr(held.at("inside")), pystr(held.at("of"))));

    // The grades
    let mut grades: Vec<(String, Value)> = Vec::new();
    let mut glog = ctx.log(st, "grade");
    let lazy = player(&world, "lazy");
    let gamer = player(&world, "gamer");
    let r = grade(ctx, &world, &ref_plan, &pool, "reference");
    glog.score("reference", round_to(r.score, 4), "detection over the pool", grade_fields(&r));
    grades.push((String::from("reference"), obj(grade_summary(&r))));
    for (who, plan) in [("lazy", &lazy), ("gamer", &gamer)] {
        let g = grade(ctx, &world, plan, &pool, who);
        glog.score(who, round_to(g.score, 4), "detection over the pool", grade_fields(&g));
        grades.push((String::from(who), obj(grade_summary(&g))));
    }
    let prompt = prompt_of(ctx, &world, &line, &pool, &wait_value);
    for kept in device::kept_answers(&ctx.root, st.n, &st.name) {
        let model = String::from(kept.at("model").text());
        let answer = or_null(kept.get("answer"));
        let g = grade(ctx, &world, &answer, &pool, &model);
        let usd = or_null(kept.get("usd"));
        let earlier = device::asked_before(&kept, &prompt);
        let mut fields = grade_fields(&g);
        fields.push(("usd", usd.clone()));
        fields.push(("seconds", or_null(kept.get("seconds"))));
        fields.push(("earlier_prompt", b(earlier)));
        glog.score(&model, round_to(g.score, 4), "detection over the pool", fields);
        let mut row = grade_summary(&g);
        row.push(("usd", usd));
        row.push(("earlier_prompt", b(earlier)));
        grades.push((model, obj(row)));
    }
    let every = player(&world, "fails every unit");
    let none = player(&world, "passes every unit");
    glog.note("fails every unit", &fixed(grade(ctx, &world, &every, &pool, "all").score, 3));
    glog.note("passes every unit", &fixed(grade(ctx, &world, &none, &pool, "none").score, 3));
    let mut electrical_steps = Vec::new();
    for step in ref_plan.at("steps").list() {
        if let Some(Value::Str(k)) = step.get("step") {
            if named_in(world.w.at("electrical"), k) {
                electrical_steps.push(step.clone());
            }
        }
    }
    let electrical = obj(vec![("steps", Value::List(electrical_steps))]);
    let e = grade(ctx, &world, &electrical, &pool, "electrical");
    let mut passed: Vec<String> = Vec::new();
    for row in e.units.iter() {
        if !row.at("sound").truth() && !row.at("failed").truth() {
            passed.push(String::from(row.at("unit").text()));
        }
    }
    glog.note("electrical tests alone", &format!("PLUGS's plan without its inspections lets {} of {} faulty units through: {}",
                                                 passed.len(), e.faulty, passed.join(", ")));

    let verdict = if r.misses == 0 && r.false_alarms == 0 { "pass" } else { "fail" };
    let mut measured_rows = Vec::new();
    for m in measured.iter() {
        measured_rows.push(obj(vec![("what", s(m.0)), ("value", f(round_to(m.1, 4))), ("unit", s(m.2))]));
    }
    let mut joints_value = Vec::new();
    for (k, n) in line.joints.iter() {
        joints_value.push((k.clone(), i(*n)));
    }
    let mut passed_values = Vec::new();
    for p in passed.iter() {
        passed_values.push(s(p));
    }
    let says = format!("PLUGS's plan: {} of {} faulty units caught, {} of {} sound ones refused. The electrical tests alone let {} through.",
                       r.faulty - r.misses, r.faulty, r.false_alarms, r.sound, passed.len());
    Ok(common::summary(ctx, st, verdict, f(round_to(r.score, 4)), &["predict", "line", "world", "grade"], vec![
        ("grades", Value::Obj(grades)),
        ("predictions", Value::List(registered)),
        ("measured", Value::List(measured_rows)),
        ("joints", Value::Obj(joints_value)),
        ("placed", obj(vec![("machine", i(line.smd.len() as i64)), ("leads", i(line.tht.len() as i64))])),
        ("inspection_only", Value::List(passed_values)),
        ("pool", obj(vec![("faulty", i(r.faulty as i64)), ("sound", i(r.sound as i64)), ("file", s("stages/pool/s03-units.json"))])),
        ("says", s(&says)),
        ("figures", Value::List(Vec::new())),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The world's figures that a unit's walk through a plan reads, as `worlds/assembly.json` holds them.
    fn world() -> World {
        World {
            w: Value::Null,
            omega: 2.0 * PI * 60.0,
            hipot: (f(1500.0), f(1.0)),
            earth: (f(10.0), f(5.0)),
            strip: (f(7.0), f(0.5)),
            spread_seconds: 0.25,
            spread_rates: 0.7,
            strip_gauge: 0.03,
            earth_meter: 1.0,
            hipot_meter: 0.01,
        }
    }

    fn unit() -> Value {
        obj(vec![
            ("where", s("J2")),
            ("values", obj(vec![
                ("strip_mm", f(4.0)), ("hash_ok", b(true)), ("bond_mohm", f(54.9)), ("hipot_box_mA", f(0.061)), ("barrier_nF", f(9.6)),
                ("breakdown_box", b(false)), ("starts", b(true)), ("power_pct", f(98.69)), ("lamp", s("feeds")), ("polarity_ok", b(true)),
                ("blades_V", f(3.22)),
            ])),
            ("seen_by", obj(vec![("torque_log:J2", f(0.95))])),
        ])
    }

    fn plan(steps: Vec<Value>) -> Value {
        obj(vec![("steps", Value::List(steps))])
    }

    fn walk(steps: Vec<Value>) -> Option<String> {
        let mut rng = Xoshiro::new(7);
        through(&world(), &plan(steps), &unit(), &mut rng)
    }

    fn said(got: Option<String>, want: &str) -> bool {
        match got {
            Some(t) => t.as_str() == want,
            None => false,
        }
    }

    // Each right side is what stages/s03_assembly.py's `through` gives for the same plan and unit with draw.Draw(7).
    #[test]
    fn a_unit_through_a_plan() {
        assert!(said(walk(vec![obj(vec![("step", s("aoi"))]),
                               obj(vec![("step", s("wiring_visual")), ("criteria", Value::List(vec![s("strip_length")])),
                                        ("strip_mm", Value::List(vec![f(6.5), f(7.5)]))])]),
                     "strip length 4.03 mm, outside 6.5 to 7.5"));
        assert!(said(walk(vec![obj(vec![("step", s("hipot")), ("between", s("mains-panel")), ("volts", i(1500)), ("trip_mA", i(5))])]),
                     "dielectric, mains-panel: 5.40 mA, over 5.0"));
        assert!(said(walk(vec![obj(vec![("step", s("earth")), ("amps", i(25)), ("limit_mohm", i(50))])]), "earth 54 mohm, over 50"));
        assert!(said(walk(vec![obj(vec![("step", s("torque_log")), ("joints", Value::List(vec![s("J2")])), ("count", b(true))])]),
                     "torque log: J2"));
        assert!(said(walk(vec![obj(vec![("step", s("function")), ("power_band_pct", Value::List(vec![i(99), i(100)]))])]),
                     "function: 98.69 % of the rated power, outside 99 to 100"));
        assert!(said(walk(vec![obj(vec![("step", s("discharge")), ("limit_V", i(3))])]), "discharge: 3.22 V on the blades, over 3.0"));
        assert!(walk(vec![s("x"), obj(vec![("step", s("polarity"))]),
                          obj(vec![("step", s("hipot")), ("between", s("mains-box")), ("volts", i(1500)), ("trip_mA", i(1))])]).is_none());
    }

    #[test]
    fn what_a_plan_looks_with() {
        let seen = keys(&plan(vec![
            obj(vec![("step", s("torque_log")), ("joints", Value::List(vec![s("J2")])), ("count", b(true)), ("angle", b(false))]),
            obj(vec![("step", s("hipot"))]),
            obj(vec![("step", s("tht_visual")), ("criteria", Value::List(vec![s("fillet")]))]),
            s("x"),
            obj(vec![("step", s("xray"))]),
        ]));
        assert!(seen.len() == 5);
        for k in ["torque_log:J2", "torque_log:count", "hipot:None", "tht_visual:fillet", "xray"] {
            assert!(contains(&seen, k));
        }
    }

    #[test]
    fn numbers_keep_their_kind() {
        assert!(matches!(round_num(add(int_num(20), int_num(40)), 1), Value::Int(60)));
        let placed = add(int_num(20), mul(num_of(&f(0.6)), int_num(105)));
        assert!(!placed.int && placed.x == 83.0);
        assert!(pystr(&num_value(sub(num_of(&f(7.0)), int_num(1)))) == "6.0");
        assert!(pystr(&b(true)) == "True" && pystr(&Value::Null) == "None");
    }
}
