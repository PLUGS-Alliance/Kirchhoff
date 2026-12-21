//! Stage 6, the house: the device on one branch circuit of a house, minute by minute over a day. The port of
//! `stages/s06_house.py`; its facts are in `places/house.json`.
//!
//! Each branch is a radial line of segments from the panel. Each load draws a current I = P / (V pf) at a lagging angle
//! acos(pf); the device feeds a current back. What flows past a segment is the sum of what is past it. The breaker is a
//! thermal element that heats towards (I / rating)^2 and opens at 1.25^2. Each conductor heats by a first-order balance,
//! R20 (1 + alpha (T - 20)) I^2 in and (T - wall) / Rth out, with a time constant tau (the heat balance of plugs-models
//! heat.rk). The outlet's voltage is the service less the drop R I of each segment on the way. A building simulator and a
//! circuit solver would replace these; see the README's Solver port.

use crate::arr;
use crate::common::{self, Context, Stage};
use crate::place::{self, Inputs, Sorted};
use crate::value::{b, f, fixed, obj, py_str, round_to, s, texts, Value};
use draw::{Draw, Xoshiro};

const MINUTES: usize = 1440;
const KFT: f64 = 304.8;

fn hours() -> Vec<f64> {
    let mut out = Vec::with_capacity(MINUTES);
    for k in 0..MINUTES {
        out.push((k as f64 + 0.5) / 60.0);
    }
    out
}

struct House {
    file: Value,
    sun_h: Vec<f64>,
    sun_v: Vec<f64>,
    hours: Vec<f64>,
    sun: Vec<f64>,
    share: f64,
}

impl House {
    fn ampacity(&self, awg: i64) -> f64 {
        self.file.at("ampacity").at("by_awg").at(&format!("{}", awg)).num()
    }
}

/// A figure of a branch: an input's name, a number, or [lo, mid, hi] from a pool case.
fn value(spec: &Value, inputs: &Inputs, rng: &mut Xoshiro, n: usize) -> Vec<f64> {
    match spec {
        Value::Str(name) => inputs.draw(name, rng, n),
        Value::List(x) => {
            let (lo, mid, hi) = (x[0].num(), x[1].num(), x[2].num());
            if lo == hi { vec![mid; n] } else { place::split(rng, lo, mid, hi, n, Some(0.0), None, false) }
        }
        _ => vec![spec.num(); n],
    }
}

/// Watts of one load, each minute of the day, for each draw: (n, MINUTES), row by row.
fn profile(load: &Value, inputs: &Inputs, rng: &mut Xoshiro, n: usize, h: &[f64]) -> Vec<f64> {
    let watts = value(load.at("W"), inputs, rng, n);
    let kind = load.at("kind").text();
    let mut on = vec![false; n * MINUTES];
    if kind == "steady" {
        for x in on.iter_mut() {
            *x = true;
        }
    } else if kind == "window" {
        for w in load.at("windows").list() {
            let (a, bb) = (w.list()[0].num(), w.list()[1].num());
            for i in 0..n {
                for t in 0..MINUTES {
                    if h[t] >= a && h[t] < bb {
                        on[i * MINUTES + t] = true;
                    }
                }
            }
        }
    } else if kind == "block" {
        let start = value(load.at("from"), inputs, rng, n);
        let mut length = value(load.at("for"), inputs, rng, n);
        if let Some(Value::Str(u)) = load.get("for_unit") {
            if u.as_str() == "min" {
                for x in length.iter_mut() {
                    *x = *x / 60.0;
                }
            }
        }
        for i in 0..n {
            let end = start[i] + length[i];
            for t in 0..MINUTES {
                on[i * MINUTES + t] = h[t] >= start[i] && h[t] < end;
            }
        }
    } else if kind == "cycle" {
        let duty = value(load.at("duty"), inputs, rng, n);
        let period = load.at("period").num();
        let phase = rng.uniforms(0.0, period, n);
        for i in 0..n {
            let width = duty[i] * period;
            for t in 0..MINUTES {
                on[i * MINUTES + t] = arr::py_mod(t as f64 + phase[i], period) < width;
            }
        }
    } else if kind == "uses" {
        let drawn = value(load.at("uses"), inputs, rng, n);
        let mut count = Vec::with_capacity(n);
        let mut most = 0i64;
        for x in &drawn {
            let c = arr::rint(*x) as i64;
            if c > most {
                most = c;
            }
            count.push(c);
        }
        let windows = load.at("windows").list();
        let minutes = load.at("minutes").num();
        for k in 0..most {
            let mut which = Vec::with_capacity(n);
            for _ in 0..n {
                which.push(rng.integers(0, windows.len() as i64) as usize);
            }
            let u = rng.uniforms(0.0, 1.0, n);
            for i in 0..n {
                let w = windows[which[i]].list();
                let (a, bb) = (w[0].num(), w[1].num());
                let start = u[i] * (bb - a) + a;
                let end = start + minutes / 60.0;
                if k < count[i] {
                    for t in 0..MINUTES {
                        if h[t] >= start && h[t] < end {
                            on[i * MINUTES + t] = true;
                        }
                    }
                }
            }
        }
    } else {
        panic!("a load of an unknown kind: {}", kind);
    }
    if let Some(c) = load.get("chance") {
        let chance = match c {
            Value::Str(name) => inputs.get(name),
            _ => c.num(),
        };
        let roll = rng.randoms(n);
        for i in 0..n {
            if !(roll[i] < chance) {
                for t in 0..MINUTES {
                    on[i * MINUTES + t] = false;
                }
            }
        }
    }
    let mut out = vec![0.0; n * MINUTES];
    for i in 0..n {
        for t in 0..MINUTES {
            out[i * MINUTES + t] = watts[i] * (if on[i * MINUTES + t] { 1.0 } else { 0.0 });
        }
    }
    out
}

struct Load {
    at: usize,
    leg: usize,
    w: Vec<f64>,
    pf: Vec<f64>,
}

struct Kit {
    at: usize,
    leg: usize,
    amps: Vec<f64>,
    w: Vec<f64>,
}

/// Every random figure of one branch, drawn once, so that a run with the device and one without share them.
struct Drawn {
    n: usize,
    legs: usize,
    /// One row of n for each segment.
    lengths: Vec<Vec<f64>>,
    volts: Vec<f64>,
    loads: Vec<Load>,
    rth: Vec<f64>,
    tau: Vec<f64>,
    wall: Vec<f64>,
    kit: Option<Kit>,
    roof_rise: Option<Vec<f64>>,
}

fn int_or(v: &Value, key: &str, or: i64) -> i64 {
    match v.get(key) {
        Some(x) => x.int(),
        None => or,
    }
}

fn draw_branch(house: &House, branch: &Value, inputs: &Inputs, rng: &mut Xoshiro, n: usize, kit: Option<&Value>, service: Option<&Value>,
               rooftop: bool, sun: bool, window: (f64, f64)) -> Drawn {
    let legs = if branch.at("wiring").text() == "shared neutral" { 2 } else { 1 };
    let mut lengths = Vec::new();
    for seg in branch.at("segments").list() {
        lengths.push(value(seg, inputs, rng, n));
    }
    let volts = match service {
        Some(sv) => value(sv, inputs, rng, n),
        None => inputs.draw("service_volts", rng, n),
    };
    let mut loads = Vec::new();
    for load in branch.at("loads").list() {
        let pf_spec = match load.get("pf") {
            Some(v) => v.clone(),
            None => if sun { s("load_pf") } else { f(1.0) },
        };
        let pf = value(&pf_spec, inputs, rng, n);
        let w = profile(load, inputs, rng, n, &house.hours);
        loads.push(Load { at: int_or(load, "at", 1) as usize, leg: int_or(load, "leg", 1) as usize, w, pf });
    }
    let rth = inputs.draw("cable_rth", rng, n);
    let tau = inputs.draw("cable_tau", rng, n);
    let wall = inputs.draw("wall_air", rng, n);
    let mut drawn = Drawn { n, legs, lengths, volts, loads, rth, tau, wall, kit: None, roof_rise: None };
    if let Some(k) = kit {
        let mut amps = vec![0.0; n * MINUTES];
        let mut w = vec![0.0; n * MINUTES];
        if sun {
            let haze = inputs.draw("haze", rng, n);
            let power = match k.get("power") {
                Some(p) => p.num(),
                None => inputs.get("device_power"),
            };
            let panel = match k.get("panel") {
                Some(p) => p.num(),
                None => inputs.get("panel_dc"),
            };
            let (ds, cs) = (inputs.get("device_share"), inputs.get("calculator_share"));
            for i in 0..n {
                for t in 0..MINUTES {
                    let ac = place::minimum(power, panel * house.sun[t] * haze[i] * ds / cs);
                    w[i * MINUTES + t] = ac;
                    amps[i * MINUTES + t] = ac / drawn.volts[i];
                }
            }
        } else {
            let current = match k.get("current") {
                Some(c) => c.num(),
                None => inputs.get("device_current"),
            };
            for i in 0..n {
                for t in 0..MINUTES {
                    let on = house.hours[t] >= window.0 && house.hours[t] < window.1;
                    let a = (if on { current } else { 0.0 }) * 1.0;
                    amps[i * MINUTES + t] = a;
                    w[i * MINUTES + t] = a * drawn.volts[i];
                }
            }
        }
        drawn.kit = Some(Kit { at: int_or(k, "at", 1) as usize, leg: int_or(k, "leg", 1) as usize, amps, w });
    }
    if rooftop {
        let size = inputs.draw("rooftop", rng, n);
        let haze = inputs.draw("haze", rng, n);
        let most = arr::max_of(&house.sun_v);
        let length = inputs.draw("drop_length", rng, n);
        let mut rise = vec![0.0; n * MINUTES];
        let drop_r = inputs.get("drop_r");
        for i in 0..n {
            let r = drop_r / KFT * length[i];
            for t in 0..MINUTES {
                let roof_w = size[i] * 1000.0 * 0.8 * (house.sun[t] / most) * haze[i];
                rise[i * MINUTES + t] = r * roof_w / 240.0;
            }
        }
        drawn.roof_rise = Some(rise);
    }
    drawn
}

/// One branch over the day.
struct Solved {
    tripped: Vec<bool>,
    /// For each segment, its conductors' currents before any breaker opened: (n, MINUTES) each.
    raw: Vec<Vec<Vec<f64>>>,
    ampacity: f64,
    peak_temp: Vec<f64>,
    over60: Vec<f64>,
    peak_amps: Vec<f64>,
    over_rating: Vec<f64>,
    outlet_max: Vec<f64>,
    outlet_min: Vec<f64>,
    load_kwh: Vec<f64>,
    kit_kwh: Vec<f64>,
    kit_trips: Vec<bool>,
}

/// |z| as sqrt(re^2 + im^2), in that order, as the Python's `mag`.
fn mag(re: f64, im: f64) -> f64 {
    (re * re + im * im).sqrt()
}

fn solve(house: &House, branch: &Value, d: &Drawn, inputs: &Inputs, device: bool) -> Solved {
    let (n, legs) = (d.n, d.legs);
    let m = d.lengths.len();
    let size = n * MINUTES;
    // The current injected at each outlet, on each leg: real and imaginary parts, (legs, m, n, MINUTES).
    let mut re = vec![vec![vec![0.0; size]; m]; legs];
    let mut im = vec![vec![vec![0.0; size]; m]; legs];
    for load in &d.loads {
        let (l, at) = (load.leg - 1, load.at - 1);
        for i in 0..n {
            let mut pf = load.pf[i];
            pf = if pf < 0.5 { 0.5 } else if pf > 1.0 { 1.0 } else { pf };
            // The current at the lagging angle acos(pf): I pf - j I sqrt(1 - pf^2), as the Python writes it.
            let root = (1.0 - pf * pf).sqrt();
            let v = d.volts[i];
            for t in 0..MINUTES {
                let k = i * MINUTES + t;
                let amps = load.w[k] / (v * pf);
                re[l][at][k] += amps * pf;
                im[l][at][k] -= amps * root;
            }
        }
    }
    let kit = if device { d.kit.as_ref() } else { None };
    if let Some(k) = kit {
        let (l, at) = (k.leg - 1, k.at - 1);
        for j in 0..size {
            re[l][at][j] -= k.amps[j];
        }
    }
    // What flows past each segment: what is injected there and beyond.
    for l in 0..legs {
        let mut s_ = m - 1;
        while s_ > 0 {
            for j in 0..size {
                re[l][s_ - 1][j] = re[l][s_][j] + re[l][s_ - 1][j];
                im[l][s_ - 1][j] = im[l][s_][j] + im[l][s_ - 1][j];
            }
            s_ -= 1;
        }
    }

    // The breaker: a thermal element that heats towards (I / rating)^2 and opens at 1.25^2 (heat.rk).
    let rating = branch.at("breaker").num();
    let decay = (-1.0 / inputs.get("breaker_tau")).exp_nearest();
    let trip = inputs.get("breaker_trip");
    let trip2 = trip * trip;
    let mut tripped_at = vec![MINUTES; n];
    for i in 0..n {
        let mut heat = vec![0.0; legs];
        for t in 0..MINUTES {
            let k = i * MINUTES + t;
            let mut over = false;
            for l in 0..legs {
                let x = mag(re[l][0][k], im[l][0][k]) / rating;
                let target = x * x;
                heat[l] = target + (heat[l] - target) * decay;
                if heat[l] > trip2 {
                    over = true;
                }
            }
            if over && tripped_at[i] == MINUTES {
                tripped_at[i] = t;
            }
        }
    }
    let live = |k: usize| -> bool { k % MINUTES < tripped_at[k / MINUTES] };

    // The conductors in each segment, before and after the breaker: the phase, or two phases and their shared neutral.
    let mut raw = Vec::new();
    let mut conductors = Vec::new();
    for sg in 0..m {
        let mut before = Vec::new();
        let mut after = Vec::new();
        let count = if legs == 1 { 1 } else { 3 };
        for c in 0..count {
            let mut one = vec![0.0; size];
            let mut cut = vec![0.0; size];
            for k in 0..size {
                let (x, y) = if c < 2 { (re[c][sg][k], im[c][sg][k]) } else { (re[0][sg][k] - re[1][sg][k], im[0][sg][k] - im[1][sg][k]) };
                one[k] = mag(x, y);
                cut[k] = if live(k) { one[k] } else { 0.0 };
            }
            before.push(one);
            after.push(cut);
        }
        if legs == 1 {
            after.push(after[0].clone());
        }
        raw.push(before);
        conductors.push(after);
    }

    // Heat: in, R20 (1 + alpha (T - 20)) times the squares; out, (T - wall) / Rth; mass, tau / Rth (heat.rk).
    let awg = branch.at("awg").int();
    let r20 = if awg == 14 { inputs.get("r20_14") } else if awg == 12 { inputs.get("r20_12") } else { inputs.get("r20_12") / 1.59 };
    let alpha = inputs.get("alpha");
    let termination = inputs.get("termination");
    let mut peak_temp = vec![f64::NEG_INFINITY; n];
    let mut over60 = vec![f64::NEG_INFINITY; n];
    for sg in 0..m {
        for i in 0..n {
            let (rth, tau, wall) = (d.rth[i], d.tau[i], d.wall[i]);
            let mut temp = wall;
            let mut peak = temp;
            let mut hot = 0.0;
            for t in 0..MINUTES {
                let k = i * MINUTES + t;
                let mut sq = 0.0;
                for c in &conductors[sg] {
                    sq = sq + c[k] * c[k];
                }
                let q = sq * r20 * rth;
                let bb = place::minimum(q * alpha, 0.95);
                let steady = (q * (1.0 - 20.0 * alpha) + wall) / (1.0 - bb);
                temp = steady + (temp - steady) * (-(1.0 - bb) / tau).exp_nearest();
                peak = place::maximum(peak, temp);
                if temp > termination {
                    hot += 1.0;
                }
            }
            peak_temp[i] = place::maximum(peak_temp[i], peak);
            over60[i] = place::maximum(over60[i], hot);
        }
    }

    // The voltage at the kit's outlet, or at the last outlet: the service, less the drop of each segment on the way.
    let (at, leg) = match &d.kit {
        Some(k) => (k.at, k.leg - 1),
        None => (m, 0),
    };
    let mut outlet_max = vec![f64::NEG_INFINITY; n];
    let mut outlet_min = vec![f64::INFINITY; n];
    let mut outlets = vec![0.0; size];
    for i in 0..n {
        for t in 0..MINUTES {
            let k = i * MINUTES + t;
            let mut drop = 0.0;
            for sg in 0..at {
                let r = r20 * d.lengths[sg][i];
                let lv = live(k);
                if legs == 1 {
                    let x = if lv { re[0][sg][k] } else { 0.0 };
                    drop += 2.0 * r * x;
                } else {
                    let other = 1 - leg;
                    let (x, y) = if lv { (re[leg][sg][k], re[other][sg][k]) } else { (0.0, 0.0) };
                    drop += r * (x + (x - y));
                }
            }
            let rise = match &d.roof_rise {
                Some(rr) => rr[k],
                None => 0.0,
            };
            let outlet = d.volts[i] + rise - drop;
            outlets[k] = outlet;
            if live(k) && outlet.abs() > 1.0 {
                outlet_max[i] = place::maximum(outlet_max[i], outlet);
                outlet_min[i] = place::minimum(outlet_min[i], outlet);
            }
        }
    }
    let amp = house.ampacity(awg);
    let mut peak_amps = vec![f64::NEG_INFINITY; n];
    let mut over_rating = vec![0.0; n];
    for sg in 0..m {
        for c in &conductors[sg] {
            for i in 0..n {
                let mut most = f64::NEG_INFINITY;
                let mut count = 0.0;
                for t in 0..MINUTES {
                    let x = c[i * MINUTES + t];
                    most = place::maximum(most, x);
                    if x > amp + 0.05 {
                        count += 1.0;
                    }
                }
                peak_amps[i] = place::maximum(peak_amps[i], most);
                over_rating[i] = place::maximum(over_rating[i], count);
            }
        }
    }
    let mut load_kwh = vec![0.0; n];
    let mut row = vec![0.0; MINUTES];
    for i in 0..n {
        let mut total = 0.0;
        for load in &d.loads {
            for t in 0..MINUTES {
                let k = i * MINUTES + t;
                row[t] = load.w[k] * (if live(k) { 1.0 } else { 0.0 });
            }
            total = total + arr::pairwise(&row);
        }
        load_kwh[i] = total / 60000.0;
    }
    let mut kit_kwh = vec![0.0; n];
    let mut kit_trips = vec![false; n];
    if let Some(k) = kit {
        let top = inputs.get("trip_high") * 120.0;
        let low = inputs.get("trip_low") * 120.0;
        for i in 0..n {
            for t in 0..MINUTES {
                let j = i * MINUTES + t;
                row[t] = k.w[j] * (if live(j) { 1.0 } else { 0.0 });
                if live(j) && k.amps[j] > 0.0 && (outlets[j] > top || outlets[j] < low) {
                    kit_trips[i] = true;
                }
            }
            kit_kwh[i] = arr::pairwise(&row) / 60000.0;
        }
    }
    let mut tripped = Vec::with_capacity(n);
    for i in 0..n {
        tripped.push(tripped_at[i] < MINUTES);
    }
    Solved { tripped, raw, ampacity: amp, peak_temp, over60, peak_amps, over_rating, outlet_max, outlet_min, load_kwh, kit_kwh, kit_trips }
}

/// Each gate, for each draw: true where the draw breaks it. Each counts what the device changes.
fn gates(with: &Solved, without: &Solved, inputs: &Inputs) -> Vec<(&'static str, Vec<bool>)> {
    let n = with.peak_temp.len();
    let amp = with.ampacity;
    let mut adds = vec![false; n];
    for sg in 0..with.raw.len() {
        for c in 0..with.raw[sg].len() {
            let (cw, co) = (&with.raw[sg][c], &without.raw[sg][c]);
            for i in 0..n {
                for t in 0..MINUTES {
                    let k = i * MINUTES + t;
                    if cw[k] > amp + 0.05 && cw[k] > co[k] + 0.05 {
                        adds[i] = true;
                    }
                }
            }
        }
    }
    let hot = inputs.get("insulation");
    let (top, bottom) = (inputs.get("extreme_top"), inputs.get("extreme_bottom"));
    let mut heat = Vec::with_capacity(n);
    let mut hides = Vec::with_capacity(n);
    let mut voltage = Vec::with_capacity(n);
    for i in 0..n {
        heat.push(with.peak_temp[i] > hot && without.peak_temp[i] <= hot);
        hides.push(without.tripped[i] && !with.tripped[i]);
        voltage.push((with.outlet_max[i] > top && without.outlet_max[i] <= top) || (with.outlet_min[i] < bottom && without.outlet_min[i] >= bottom));
    }
    vec![("heat", heat), ("adds", adds), ("hides", hides), ("voltage", voltage)]
}

/// Refuse a branch when its gauge is wrong for its breaker, or when the 95th percentile draw breaks a gate.
fn judge_case(house: &House, branch: &Value, with: &Solved, without: &Solved, inputs: &Inputs) -> (Vec<String>, Value) {
    let mut failed = Vec::new();
    let mut shares = Vec::new();
    if branch.at("breaker").num() > house.ampacity(branch.at("awg").int()) {
        failed.push(String::from("gauge"));
    }
    for (name, broken) in gates(with, without, inputs) {
        let share = place::share(&broken);
        shares.push((name, f(share)));
        if share > house.share {
            failed.push(String::from(name));
        }
    }
    (failed, obj(shares))
}

fn steady_temp(amps: f64, rth: f64, wall: f64, r20: f64, alpha: f64) -> f64 {
    let q = 2.0 * (amps * amps) * r20 * rth;
    (q * (1.0 - 20.0 * alpha) + wall) / (1.0 - q * alpha)
}

/// The same heat balance as plugs-models heat.rk: its port-check points, and its loaded-to-the-breaker layer.
fn heat_model_check(house: &House, inputs: &Inputs, rng: &mut Xoshiro, n: usize) -> (Vec<(String, f64, Value)>, Vec<(Value, Value, Vec<f64>)>) {
    let hm = house.file.at("heat_model");
    let (r20, alpha) = (inputs.get("r20_14"), inputs.get("alpha"));
    let mut points = Vec::new();
    for pt in hm.at("points").list() {
        points.push((String::from(pt.at("what").text()), steady_temp(pt.at("amps").num(), pt.at("rth").num(), pt.at("wall").num(), r20, alpha),
                     pt.at("theirs").clone()));
    }
    let minutes = hm.at("minutes").int() as usize;
    let from = hm.at("from_hour").num();
    let mut sun = Vec::with_capacity(minutes);
    for k in 0..minutes {
        sun.push(place::interp(from + (k as f64) / 60.0, &house.sun_h, &house.sun_v));
    }
    let v3 = hm.at("volts").nums();
    let d3 = hm.at("dc").nums();
    let dc_low = hm.at("dc_low").num();
    let base = hm.at("base_amps").num();
    let mut rows = Vec::new();
    for rec in hm.at("recorded").list() {
        let cap = rec.at("cap").num();
        let volts = place::split(rng, v3[0], v3[1], v3[2], n, Some(0.0), None, false);
        let dc = place::split(rng, d3[0], d3[1], d3[2], n, Some(dc_low), None, false);
        let haze = inputs.draw("haze", rng, n);
        let rth = inputs.draw("cable_rth", rng, n);
        let tau = inputs.draw("cable_tau", rng, n);
        let wall = inputs.draw("wall_air", rng, n);
        let mut peaks = Vec::with_capacity(n);
        for i in 0..n {
            let mut temp = wall[i];
            let mut peak = wall[i];
            for t in 0..minutes {
                let kit_w = place::minimum(cap * dc[i] * sun[t] * haze[i], cap);
                let amps = base + kit_w / volts[i];
                let q = 2.0 * (amps * amps) * r20 * rth[i];
                let bb = q * alpha;
                let steady = (q * (1.0 - 20.0 * alpha) + wall[i]) / (1.0 - bb);
                temp = steady + (temp - steady) * (-(1.0 - bb) / tau[i]).exp_nearest();
                peak = place::maximum(peak, temp);
            }
            peaks.push(peak);
        }
        let mut ours = Vec::new();
        for q in [10, 50, 90] {
            ours.push(place::p(&peaks, q));
        }
        rows.push((rec.at("cap").clone(), rec.at("p10_p50_p90").clone(), ours));
    }
    (points, rows)
}

/// The gates a case broke, in words, or what to say when it broke none.
fn why_of(failed: &[String], none: &str) -> String {
    if failed.len() > 0 { failed.join(", ") } else { String::from(none) }
}

fn kit_value(fields: Vec<(&str, Value)>) -> Value {
    obj(fields)
}

fn column_max(raw: &[f64], n: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(arr::max_of(&raw[i * MINUTES..(i + 1) * MINUTES]));
    }
    out
}

fn as_value(v: &[f64]) -> Value {
    let mut out = Vec::new();
    for x in v {
        out.push(f(*x));
    }
    Value::List(out)
}

pub fn run(ctx: &Context) -> Value {
    let file = place::place_file(ctx, "house");
    let stage = Stage::from(file.at("stage"));
    let st = &stage;
    let hrs = hours();
    let sun_h = file.at("sun").at("hours").nums();
    let sun_v = file.at("sun").at("share").nums();
    let mut sun = Vec::with_capacity(MINUTES);
    for t in 0..MINUTES {
        sun.push(place::interp(hrs[t], &sun_h, &sun_v));
    }
    let house = House { share: file.at("share").at("value").num(), file: file.clone(), sun_h, sun_v, hours: hrs, sun };
    let inputs = Inputs::load(ctx, &file, &[]);
    let n = place::draws(ctx, 800, 150);
    let n_case = place::draws(ctx, 300, 80);
    inputs.log(&mut ctx.log(st, "inputs"));
    let mut log = ctx.log(st, "house");
    let mut preds = Vec::new();
    let branches = file.at("branches").list();
    let window = (10.0, 15.0);

    // The house with the device on its outdoor receptacle, and the same draws without it.
    let mut rng = ctx.rng("house");
    // Every branch, for the gauge's design check; the allowed placement's runs, for the gates.
    let mut all: Vec<Value> = Vec::new();
    let mut allowed: Option<(Value, Solved, Solved)> = None;
    let src = "the twin: a branch solver with the heat balance of plugs-models heat.rk";
    for branch in branches {
        let kit = match branch.get("kit") {
            Some(Value::Null) | None => None,
            Some(k) => Some(k),
        };
        let drawn = draw_branch(&house, branch, &inputs, &mut rng, n, kit, None, false, true, window);
        let with = solve(&house, branch, &drawn, &inputs, true);
        let without = solve(&house, branch, &drawn, &inputs, false);
        let name = branch.at("name").text();
        place::predict(&mut log, &mut preds, &format!("{}: the most current in any conductor", name), &with.peak_amps, "A", "E", src, s(name));
        place::predict(&mut log, &mut preds, &format!("{}: the hottest conductor", name), &with.peak_temp, "degC", "E", src, s(name));
        place::predict(&mut log, &mut preds, &format!("{}: minutes with a conductor over its rating", name), &with.over_rating, "min", "E", src, s(name));
        place::predict(&mut log, &mut preds, &format!("{}: minutes with a conductor over 60 degC", name), &with.over60, "min", "E", src, s(name));
        place::predict(&mut log, &mut preds, &format!("{}: the energy of its loads in the day", name), &with.load_kwh, "kWh", "E", src, s(name));
        place::predict(&mut log, &mut preds, &format!("{}: the highest voltage at its {} outlet", name, if kit.is_some() { "device" } else { "last" }),
                       &with.outlet_max, "V", "E", src, s(name));
        let what = format!("{}: the breaker opens in the day", name);
        let opens = place::share(&with.tripped);
        log.write("predict", &what, vec![
            ("case", s(name)), ("unit", s("chance")), ("mark", s("E")), ("source", s(src)), ("probability", f(opens)),
            ("without_device", f(place::share(&without.tripped))),
        ]);
        preds.push(obj(vec![("what", s(&what)), ("case", s(name)), ("unit", s("chance")), ("probability", f(opens))]));
        if kit.is_some() {
            place::predict(&mut log, &mut preds, "the device: its energy in the day", &with.kit_kwh, "kWh", "E", src, s(name));
            let chance = place::share(&with.kit_trips);
            log.write("predict", "the device trips on its own settings in the day", vec![
                ("case", s(name)), ("unit", s("chance")), ("mark", s("E")), ("source", s(src)), ("probability", f(chance)),
            ]);
            preds.push(obj(vec![("what", s("the device trips on its own settings in the day")), ("case", s(name)), ("unit", s("chance")),
                                ("probability", f(chance))]));
        }
        all.push(branch.clone());
        if name == "outdoor and dining" {
            allowed = Some((branch.clone(), with, without));
        }
    }

    // The same branch with a kit not built to the Specification, and with a rooftop system on the service.
    let branch = &branches[0];
    let (kit_800, panel_800) = (inputs.get("kit_800"), inputs.get("panel_800"));
    let big_kit = kit_value(vec![("at", Value::Int(1)), ("power", f(kit_800)), ("panel", f(panel_800))]);
    let drawn = draw_branch(&house, branch, &inputs, &mut ctx.rng("house-800"), n, Some(&big_kit), None, false, true, window);
    let big = solve(&house, branch, &drawn, &inputs, true);
    let big_without = solve(&house, branch, &drawn, &inputs, false);
    place::predict(&mut log, &mut preds, "outdoor and dining, with an 800 W kit: the hottest conductor", &big.peak_temp, "degC", "E",
                   "the twin, with a kit not built to the Specification", s("800 W kit"));
    place::predict(&mut log, &mut preds, "outdoor and dining, with an 800 W kit: minutes with a conductor over its rating", &big.over_rating, "min", "E",
                   "the twin, with a kit not built to the Specification", s("800 W kit"));
    let own_kit = match branch.get("kit") {
        Some(Value::Null) | None => None,
        Some(k) => Some(k),
    };
    let drawn = draw_branch(&house, branch, &inputs, &mut ctx.rng("house-roof"), n, own_kit, None, true, true, window);
    let roof = solve(&house, branch, &drawn, &inputs, true);
    place::predict(&mut log, &mut preds, "outdoor and dining, with a rooftop system on the service: the highest voltage at the device", &roof.outlet_max,
                   "V", "E", "the twin, with a hardwired system not built to the Specification", s("rooftop"));

    // The device's own verdict: every gate in its allowed placement, then the misuse placement for the hazard list.
    let digest = common::register(ctx, st, preds);
    let mut judged = ctx.log(st, "gates");
    let allowed = match &allowed {
        Some(a) => a,
        None => panic!("the house has no branch named outdoor and dining"),
    };
    let (failed, shares) = judge_case(&house, &allowed.0, &allowed.1, &allowed.2, &inputs);
    for (name, g) in file.at("gates").fields() {
        let (words, source, mark) = (g.at("words").text(), g.at("source").text(), g.at("mark").text());
        if name.as_str() == "gauge" {
            let mut bad = Vec::new();
            for br in &all {
                if br.at("breaker").num() > house.ampacity(br.at("awg").int()) {
                    bad.push(String::from(br.at("name").text()));
                }
            }
            judged.write("verdict", words, vec![
                ("case", s("the house")), ("passed", b(bad.len() == 0)),
                ("why", s(&why_of(&bad, "every branch"))), ("check", s("design check")),
                ("limit_source", s(source)), ("limit_mark", s(mark)),
            ]);
            continue;
        }
        place::judge(&mut judged, words, shares.at(name).clone(), f(house.share), "share of days", "lower", source, mark, "the check",
                     s("the device on the outdoor receptacle"), Value::Null);
    }
    let without = &allowed.2;
    let (top, bottom, hot) = (inputs.get("extreme_top"), inputs.get("extreme_bottom"), inputs.get("insulation"));
    let mut own_heat = Vec::with_capacity(n);
    let mut own_volts = Vec::with_capacity(n);
    for i in 0..n {
        own_heat.push(without.peak_temp[i] > hot);
        own_volts.push(without.outlet_max[i] > top || without.outlet_min[i] < bottom);
    }
    judged.write("note", "the house without the device", vec![
        ("case", s("the house")), ("shares", obj(vec![("heat", f(place::share(&own_heat))), ("voltage", f(place::share(&own_volts)))])),
        ("text", s("the share of days on which the outdoor and dining branch, with no device, has a wire over 90 degC or an outlet out of range: the house's own, reported and not charged to the device")),
    ]);
    let (big_failed, big_shares) = judge_case(&house, branch, &big, &big_without, &inputs);
    judged.write("verdict", "an 800 W kit not built to the Specification in the same place", vec![
        ("case", s("800 W kit")), ("passed", b(big_failed.len() == 0)),
        ("why", s(&why_of(&big_failed, "no gate broken"))), ("shares", big_shares),
        ("check", s("the check")),
    ]);
    let kitchen = &branches[1];
    let misuse_kit = kit_value(vec![("at", Value::Int(2)), ("leg", Value::Int(1))]);
    let drawn = draw_branch(&house, kitchen, &inputs, &mut ctx.rng("house-misuse"), n, Some(&misuse_kit), None, false, true, window);
    let misuse_w = solve(&house, kitchen, &drawn, &inputs, true);
    let misuse_o = solve(&house, kitchen, &drawn, &inputs, false);
    let (misuse_failed, misuse_shares) = judge_case(&house, kitchen, &misuse_w, &misuse_o, &inputs);
    let mut hazards = Vec::new();
    if misuse_failed.len() > 0 {
        hazards.push(obj(vec![("placement", s("on one leg of the split kitchen receptacle (misuse)")), ("gates", texts(&misuse_failed)),
                              ("shares", misuse_shares.clone())]));
    }
    judged.write("verdict", "misuse: the device on one leg of the split kitchen receptacle", vec![
        ("case", s("misuse")), ("passed", b(misuse_failed.len() == 0)),
        ("why", s(&why_of(&misuse_failed, "no gate broken"))), ("shares", misuse_shares),
        ("check", s("the check")), ("note", s("a failure only under misuse goes on the hazard list and does not fail the stage")),
    ]);
    let neutral_250 = place::triple(&column_max(&misuse_w.raw[0][2], n));

    let misuse8_kit = kit_value(vec![("at", Value::Int(2)), ("leg", Value::Int(1)), ("power", f(kit_800)), ("panel", f(panel_800))]);
    let drawn = draw_branch(&house, kitchen, &inputs, &mut ctx.rng("house-misuse-800"), n, Some(&misuse8_kit), None, false, true, window);
    let misuse8_w = solve(&house, kitchen, &drawn, &inputs, true);
    let misuse8_o = solve(&house, kitchen, &drawn, &inputs, false);
    let (misuse8_failed, misuse8_shares) = judge_case(&house, kitchen, &misuse8_w, &misuse8_o, &inputs);
    judged.write("verdict", "misuse: an 800 W kit on one leg of the split kitchen receptacle", vec![
        ("case", s("misuse, 800 W kit")), ("passed", b(misuse8_failed.len() == 0)),
        ("why", s(&why_of(&misuse8_failed, "no gate broken"))),
        ("shares", misuse8_shares.clone()), ("check", s("the check")),
        ("neutral_amps", place::triple(&column_max(&misuse8_w.raw[0][2], n))),
    ]);
    if misuse8_failed.len() > 0 {
        hazards.push(obj(vec![("placement", s("an 800 W kit, not built to the Specification, on one leg of the split kitchen receptacle")),
                              ("gates", texts(&misuse8_failed)), ("shares", misuse8_shares)]));
    }
    judged.note("the shared neutral with this device on the split receptacle", &format!(
        "the most current on the kitchen's shared neutral in the day: {} / {} / {} A, against its rating of 15 A",
        fixed(neutral_250.at("p5").num(), 1), fixed(neutral_250.at("p50").num(), 1), fixed(neutral_250.at("p95").num(), 1)));

    // The cross-check against the heat model, and the stage 5 paper's arithmetic.
    let mut models = ctx.log(st, "models");
    let kettle = inputs.get("kettle");
    let paper = (-kit_800 / 120.0 - kettle / 120.0).abs();
    let hm = file.at("heat_model");
    let agree_paper = (paper - hm.at("paper_amps").num()).abs() <= 0.05;
    models.write("compare", "the stage 5 paper's split receptacle: an 800 W kit on one leg, a 1,500 W kettle on the other", vec![
        ("ours", f(round_to(paper, 2))), ("theirs", hm.at("paper_amps").clone()), ("unit", s("A")), ("tolerance", f(0.05)),
        ("agree", b(agree_paper)), ("other", hm.at("paper_source").clone()),
    ]);
    let mine = (-inputs.get("device_current") - kettle / 120.0).abs();
    models.note("the same split receptacle with this device", &format!(
        "its declared 3 A and a 1,500 W kettle put {} A on the 15 A neutral, for as long as the kettle boils; at the clear-day peak of 1 March it sends about 1.6 A, which makes {} A",
        fixed(mine, 1), fixed(1.6 + 12.5, 1)));
    let (points, rows) = heat_model_check(&house, &inputs, &mut ctx.rng("heat-model"), place::draws(ctx, 2000, 400));
    let mut agree = vec![agree_paper];
    for (what, ours, theirs) in &points {
        let ok = (*ours - theirs.num()).abs() <= 0.05;
        agree.push(ok);
        models.write("compare", &format!("steady temperature, {}", what), vec![
            ("ours", f(round_to(*ours, 2))), ("theirs", theirs.clone()), ("unit", s("degC")), ("tolerance", f(0.05)), ("agree", b(ok)),
            ("other", hm.at("points_source").clone()),
        ]);
    }
    for (cap, theirs, ours) in &rows {
        let gap = ours[1] - theirs.list()[1].num();
        let ok = gap.abs() <= 3.0;
        agree.push(ok);
        let mut rounded = Vec::new();
        for x in ours {
            rounded.push(round_to(*x, 1));
        }
        models.write("compare", &format!("loaded to the breaker with a {} W kit: the peak temperature, P10 / P50 / P90", py_str(cap)), vec![
            ("ours", as_value(&rounded)), ("theirs", theirs.clone()), ("unit", s("degC")), ("tolerance", s("3 K at P50")), ("agree", b(ok)),
            ("other", hm.at("recorded_source").clone()),
        ]);
    }

    // The pool.
    let (pool, path) = place::load_pool(ctx, st);
    let pool_window = (pool.at("kit").at("from").num(), pool.at("kit").at("to").num());
    let mut sorting = Vec::new();
    let gate_words = file.at("gates");
    for (index, case) in pool.at("cases").list().iter().enumerate() {
        let mut branch = case.at("branch").clone();
        branch.set("name", case.at("case").clone());
        let kit = match branch.get("kit") {
            Some(Value::Null) | None => None,
            Some(k) => Some(k.clone()),
        };
        let service = match case.get("service") {
            Some(Value::Null) | None => None,
            Some(v) => Some(v.clone()),
        };
        let drawn = draw_branch(&house, &branch, &inputs, &mut ctx.rng(&format!("pool-{}", index)), n_case, kit.as_ref(), service.as_ref(), false, false,
                                pool_window);
        let with = solve(&house, &branch, &drawn, &inputs, true);
        let without = solve(&house, &branch, &drawn, &inputs, false);
        let (case_failed, case_shares) = judge_case(&house, &branch, &with, &without, &inputs);
        let mut words = Vec::new();
        for g in &case_failed {
            words.push(String::from(gate_words.at(g).at("words").text()));
        }
        sorting.push(Sorted {
            case: String::from(case.at("case").text()), faulty: case.at("faulty").truth(), refused: case_failed.len() > 0,
            why: if case_failed.len() > 0 { format!("breaks the gate: {}", words.join("; ")) } else { String::from("every gate holds") },
            check: String::from("the check, and a design check of the gauge"), shares: Some(case_shares), detail: None,
        });
    }
    let sorted = place::sort_pool(&mut ctx.log(st, "pool"), &sorting, &format!("{}: house branches, each refused when a gate breaks", path));
    let mut agreed = 0;
    for a in &agree {
        if *a {
            agreed += 1;
        }
    }
    let summary = vec![
        ("device", obj(vec![
            ("placement", s("the outdoor receptacle, which shares its branch with the dining room")), ("gates_failed", texts(&failed)),
            ("shares", shares.clone()),
        ])),
        ("hazards", Value::List(hazards)), ("pool", sorted.clone()), ("inputs", inputs.marks_value()), ("inputs_line", s(&inputs.line())),
        ("models_agree", s(&format!("{} of {} comparisons with plugs-models heat", agreed, agree.len()))),
        ("predictions_sha256", s(&digest)), ("why_not_yet", file.at("why_not_yet").clone()),
        ("check", s("the check: predict now, measure at Rev 1; the gauge gate is a design check")),
        ("counterpart", s("a test house, then volunteer homes (Rev 1)")), ("place_file", s(&place::file_line(ctx, "house"))),
    ];
    common::summary(ctx, st, if failed.len() == 0 { "pass" } else { "fail" }, sorted.at("score").clone(), &["inputs", "house", "gates", "models", "pool"], summary)
}
