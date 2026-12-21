//! Reads figures out of what ngspice answered, as bench/judge.py does: power, losses, distortion, what each part has
//! to stand, and radio noise. The sums, the interpolation and the transform follow numpy's order (`numpy`, //fft).

use crate::deck::{Deck, Run, What, RIG};
use crate::design::{low, named, Design};
use crate::facts::Facts;
use crate::numpy;
use crate::station::{json_num, Num};
use fft::{rfft, rfftfreq, size, Complex};
use json::Json;
use solver::Answer;

/// The average of a quantity over time, from `start` on: the trapezoid rule over the time it covers
/// (`Answer.mean` of bench/solve.py).
pub fn mean(answer: &Answer, values: &[f64], start: f64) -> Result<f64, String> {
    let t = answer.time();
    let keep_t: Vec<f64> = kept_from(t, start);
    if keep_t.is_empty() {
        return Err(String::from("IndexError: index -1 is out of bounds for axis 0 with size 0"));
    }
    let keep_v: Vec<f64> = kept_by(values, t, start);
    let span = keep_t[keep_t.len() - 1] - keep_t[0];
    Ok(numpy::trapezoid(&keep_v, &keep_t) / span)
}

fn kept_from(t: &[f64], start: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for value in t {
        if *value >= start {
            out.push(*value);
        }
    }
    out
}

fn kept_by(values: &[f64], t: &[f64], start: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < values.len() && k < t.len() {
        if t[k] >= start {
            out.push(values[k]);
        }
        k += 1;
    }
    out
}

fn product(a: &[f64], b: &[f64], over: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < a.len() && k < b.len() {
        out.push(a[k] * b[k] / over);
        k += 1;
    }
    out
}

/// `total[part] = watts`, keeping the place that the part first had.
fn set(total: &mut Vec<(String, f64)>, part: &str, watts: f64) {
    for entry in total.iter_mut() {
        if entry.0.as_str() == part {
            entry.1 = watts;
            return;
        }
    }
    total.push((String::from(part), watts));
}

/// `total[part] = total.get(part, 0.0) + watts`.
fn add(total: &mut Vec<(String, f64)>, part: &str, watts: f64) {
    for entry in total.iter_mut() {
        if entry.0.as_str() == part {
            entry.1 += watts;
            return;
        }
    }
    total.push((String::from(part), 0.0 + watts));
}

/// Watts that each part turns into heat, on average from `start` on.
pub fn losses(deck: &Deck, answer: &Answer, facts: &Facts, start: f64) -> Result<Vec<(String, f64)>, String> {
    let mut total = Vec::new();
    let least = facts.amount(&["defaults", "clamp", "least_series"])?;
    for e in &deck.elements {
        let mut rig = false;
        for name in RIG {
            if e.part.as_str() == name {
                rig = true;
            }
        }
        if rig {
            continue;
        }
        let watts = match e.what {
            What::R => {
                let drop = answer.v(e.a.as_str(), e.b.as_str())?;
                product(&drop, &drop, e.value)
            }
            What::D | What::S => product(&answer.v(e.more.as_str(), e.b.as_str())?, &answer.v(e.a.as_str(), e.more.as_str())?, e.value),
            What::V => {
                let over = if e.ohms > least { e.ohms } else { least };
                product(&answer.v(e.a.as_str(), e.b.as_str())?, &answer.v(e.more.as_str(), e.a.as_str())?, over)
            }
            _ => continue,
        };
        add(&mut total, e.part.as_str(), mean(answer, &watts, start)?);
    }
    Ok(total)
}

/// What the deck's parts don't show: the core's loss, by Steinmetz, and the switch's while its current falls.
pub fn unmodelled(design: &Design, facts: &Facts, answer: &Answer, start: f64) -> Result<Vec<(String, f64)>, String> {
    let mut total = Vec::new();
    let period = 1.0 / design.device_figure(&["stage", "switching"])?;
    let t = answer.time();
    for part in design.of(&["transformer"]) {
        let coil = format!("l{}m", low(part.as_str()));
        if !answer.has(format!("i({})", coil).as_str()) {
            continue;
        }
        let lm = design.device_figure(&["stage", "magnetising"])?;
        let turns = design.device_figure(&["stage", "primary"])?;
        let area = design.figure(part.as_str(), "area")?;
        // The switch on the primary's switched end: the drain of a fet-low, as bench/kinds.json names its ends.
        let joins = design.joins(part.as_str())?;
        if joins.is_empty() {
            return Err(String::from("IndexError: list index out of range"));
        }
        let switched = joins[0].1.clone();
        let mut fet = None;
        for f in design.of(&["fet-low"]) {
            if design.ends(f.as_str())?.0 == switched {
                fet = Some(f);
                break;
            }
        }
        let from = if t[0] > start { t[0] } else { start };
        let edges = numpy::arange(from, t[t.len() - 1] - period, period);
        let mut cut = Vec::new();
        for edge in &edges {
            cut.push(numpy::searchsorted(t, *edge));
        }
        let peak = numpy::max_reduceat(answer.i(coil.as_str())?, &cut);
        let ground = low(design.roles.panel_return.as_str());
        let source = if answer.has(format!("v({})", ground).as_str()) { ground } else { String::from("0") };
        let high = numpy::max_reduceat(&answer.v(low(named(&switched)?.as_str()).as_str(), source.as_str())?, &cut);
        let steep = design.figure_or(part.as_str(), "steep", facts.amount(&["defaults", "transformer", "steep"])?)?;
        let reference = facts.amount(&["defaults", "transformer", "reference_flux"])?;
        let loss = design.figure(part.as_str(), "core_loss")?;
        let mut each = Vec::new();
        let mut fall_each = Vec::new();
        let fall = match &fet {
            Some(f) => design.figure_or(f.as_str(), "fall", facts.amount(&["defaults", "fet-low", "fall"])?)?,
            None => 0.0,
        };
        let mut k = 0;
        while k < peak.len() {
            // The flux swings from 0 to its peak, so its amplitude is half of that.
            let held = numpy::maximum(peak[k], 0.0);
            let flux = lm * held / (turns * area) / 2.0;
            each.push(loss * (flux / reference).powf_almost_nearest(steep));
            fall_each.push(0.5 * high[k] * held * fall);
            k += 1;
        }
        set(&mut total, part.as_str(), numpy::mean(&each));
        if let Some(f) = fet {
            set(&mut total, f.as_str(), numpy::mean(&fall_each) / period);
        }
    }
    Ok(total)
}

/// The size of each harmonic of the mains in a curve of half a cycle, whose other half is its mirror, and the
/// curve's root mean square.
pub fn fourier(answer: &Answer, values: &[f64], facts: &Facts) -> Result<(Vec<f64>, f64), String> {
    let time = answer.time();
    let points = facts.number(&["judge", "points"])? as usize;
    let mut t = numpy::linspace(time[0], time[time.len() - 1], points);
    t.pop();
    let half = numpy::interp(&t, time, values);
    let mut y = half.clone();
    for value in &half {
        y.push(-*value);
    }
    let spectrum = rfft(&y);
    // numpy divides by the count as a complex number, which is a product with its inverse, and doubles.
    let scale = 1.0 / ((y.len() as f64) + 0.0 * 0.0);
    let mut sizes = Vec::new();
    for order in facts.numbers(&["judge", "orders"])? {
        let k = order as usize;
        if k >= spectrum.len() {
            return Err(String::from("IndexError: index out of bounds"));
        }
        let bin = spectrum[k];
        let scaled = Complex { re: (bin.re + bin.im * 0.0) * scale, im: (bin.im - bin.re * 0.0) * scale };
        let doubled = Complex { re: scaled.re * 2.0 - scaled.im * 0.0, im: scaled.re * 0.0 + scaled.im * 2.0 };
        sizes.push(size(doubled));
    }
    let mut squares = Vec::new();
    for value in &y {
        squares.push(value * value);
    }
    Ok((sizes, numpy::mean(&squares).sqrt()))
}

/// Power in and out, distortion, and losses over half a cycle of the mains.
pub struct Steady {
    pub sent: f64,
    pub losses: Vec<(String, f64)>,
    pub lost: f64,
    pub distortion: f64,
}

pub fn steady(design: &Design, facts: &Facts, deck: &Deck, answer: &Answer, run: &Run, start: f64) -> Result<Steady, String> {
    let current = if run.lisn { answer.i("lplug_l")? } else { answer.i("lmains")? };
    let (live, neutral) = design.blades()?;
    let volts = answer.v(low(named(&live)?.as_str()).as_str(), low(named(&neutral)?.as_str()).as_str())?;
    let mut out = Vec::new();
    let mut k = 0;
    while k < volts.len() {
        out.push(-volts[k] * current[k]);
        k += 1;
    }
    let sent = mean(answer, &out, start)?;
    let mut found = losses(deck, answer, facts, start)?;
    for (part, watts) in unmodelled(design, facts, answer, start)? {
        add(&mut found, part.as_str(), watts);
    }
    let rated = design.device_figure(&["rating", "power"])? / design.device_figure(&["rating", "voltage"])?;
    let mut against = Vec::new();
    for value in current {
        against.push(-*value);
    }
    let (sizes, rms) = fourier(answer, &against, facts)?;
    let first = sizes[0];
    let rest = numpy::maximum(0.0, rms * rms - first * first / 2.0).sqrt();
    let mut lost = 0.0;
    for (_, watts) in &found {
        lost += *watts;
    }
    Ok(Steady { sent, losses: found, lost, distortion: rest / rated })
}

/// One thing a part has to stand: (part, what, seen, most, unit).
pub struct Stress {
    pub part: String,
    pub what: String,
    pub seen: f64,
    pub most: Num,
    pub unit: String,
}

/// A number of a table as Python reads it from JSON: a whole number stays one.
fn table_number(table: &Json, key: &str) -> Option<Num> {
    match table.get(key) {
        Some(Json::Number(t)) => Some(json_num(t.as_str())),
        _ => None,
    }
}

/// What each part has to stand, beside what it may. In a surge a safety capacitor has its impulse rating.
pub fn stands(design: &Design, facts: &Facts, answer: &Answer, start: f64, surge: bool) -> Result<Vec<Stress>, String> {
    let mut rows = Vec::new();
    let t = answer.time();
    let most = |values: &[f64]| -> Result<f64, String> { numpy::most_size(&kept_by(values, t, start)) };
    let ground = low(design.roles.panel_return.as_str());
    let grounded = !answer.has(format!("v({})", ground).as_str());
    let at = |net: &gates::circuit::Net| -> Result<String, String> {
        let name = named(net)?;
        if name == design.roles.panel_return && grounded {
            return Ok(String::from("0"));
        }
        Ok(low(name.as_str()))
    };
    let have = |net: &gates::circuit::Net| -> Result<bool, String> {
        let node = at(net)?;
        Ok(node.as_str() == "0" || answer.has(format!("v({})", node).as_str()))
    };
    let impulse = facts.fact(&["defaults", "ratings", "impulse"])?;
    let volts = facts.fact(&["defaults", "ratings", "volts"])?;
    let own_volts = facts.texts(&["defaults", "ratings", "own_volts"])?;
    for part in design.names() {
        let p = part.as_str();
        let kind = design.kind(p)?;
        if kind == "fet-low" || kind == "fet-high" || kind == "diode" || kind == "cap" || kind == "tvs" {
            let (a, b) = design.ends(p)?;
            if !design.power.has(&a) || !design.power.has(&b) || !have(&a)? || !have(&b)? {
                continue;
            }
            let mut limit = Num::Float(design.figure_or(p, "most_dc", 0.0)?);
            if limit.value() == 0.0 {
                limit = Num::Float(design.figure_or(p, "most_volts", 0.0)?);
            }
            let own = design.part(p)?;
            if let Some(Json::Text(plain)) = own.body.get("plain") {
                for named_plain in &own_volts {
                    if named_plain == plain {
                        limit = Num::Float(design.figure(p, "volts")?);
                    }
                }
            }
            if kind == "cap" && limit.value() == 0.0 {
                limit = table_number(volts, own.type_name.as_str()).unwrap_or(Num::Int(0));
            }
            if surge && kind == "cap" {
                let own_kind = match design.c.type_of(own)?.get("kind") {
                    Some(Json::Text(k)) => Some(k.clone()),
                    _ => None,
                };
                limit = match table_number(impulse, own.type_name.as_str()) {
                    Some(x) => x,
                    None => match own_kind.and_then(|k| table_number(impulse, k.as_str())) {
                        Some(x) => x,
                        None => limit,
                    },
                };
            }
            if limit.value() != 0.0 && kind != "tvs" {
                rows.push(Stress { part: part.clone(), what: String::from("voltage"), seen: most(&answer.v(at(&a)?.as_str(), at(&b)?.as_str())?)?, most: limit, unit: String::from("V") });
            }
        }
        if kind == "transformer" && answer.has(format!("i(l{}m)", low(p)).as_str()) {
            let lm = design.device_figure(&["stage", "magnetising"])?;
            let turns = design.device_figure(&["stage", "primary"])?;
            let flux = most(answer.i(format!("l{}m", low(p)).as_str())?)? * lm / turns / design.figure(p, "area")?;
            rows.push(Stress { part: part.clone(), what: String::from("flux"), seen: flux * 1000.0, most: Num::Float(design.figure(p, "most_flux")? * 1000.0), unit: String::from("mT") });
        }
        if kind == "coil" && answer.has(format!("i(l{})", low(p)).as_str()) {
            rows.push(Stress { part: part.clone(), what: String::from("peak current"), seen: most(answer.i(format!("l{}", low(p)).as_str())?)?, most: Num::Float(design.figure(p, "most_peak")?), unit: String::from("A") });
        }
    }
    Ok(rows)
}

/// What a radio-noise test reads on one line: microvolts in dB over frequency, with a window of 9 kHz, at its worst
/// moment. A peak reading is never under the quasi-peak reading that the rule means, so a pass here is a pass there.
pub fn noise(answer: &Answer, facts: &Facts, side: &str) -> Result<(Vec<f64>, Vec<f64>), String> {
    let t = answer.time();
    let step = facts.number(&["judge", "noise", "step"])?;
    let bandwidth = facts.number(&["judge", "noise", "bandwidth"])?;
    let spread = facts.number(&["judge", "noise", "spread"])?;
    let floor = facts.number(&["judge", "noise", "floor"])?;
    let grid = numpy::arange(t[0], t[t.len() - 1], step);
    let volts = numpy::interp(&grid, t, &answer.v(format!("{}_50", side).as_str(), "earth")?);
    let size_f = crate::pyfmt::round_to(1.0 / bandwidth * 2.0 / step, 0);
    let size_n = size_f as usize;
    let mut window = Vec::new();
    let mut k = 0;
    while k < size_n {
        let x = ((k as f64) - (size_n as f64) / 2.0) / ((size_n as f64) / spread);
        window.push((-0.5 * (x * x)).exp_nearest());
        k += 1;
    }
    let gain = numpy::sum(&window);
    let mut worst: Option<Vec<f64>> = None;
    let mut start = 0;
    let hop = size_n / 2;
    while volts.len() > size_n && start < volts.len() - size_n {
        let mut piece = Vec::new();
        let mut j = 0;
        while j < size_n {
            piece.push(volts[start + j] * window[j]);
            j += 1;
        }
        let mut level = Vec::new();
        for bin in rfft(&piece) {
            level.push(size(bin) * 2.0 / gain / 2.0f64.sqrt());
        }
        worst = Some(match worst {
            None => level,
            Some(before) => {
                let mut most = Vec::new();
                let mut k = 0;
                while k < before.len() {
                    most.push(numpy::maximum(before[k], level[k]));
                    k += 1;
                }
                most
            }
        });
        if hop == 0 {
            break;
        }
        start += hop;
    }
    let Some(worst) = worst else {
        return Err(String::from("TypeError: no window of noise fits the run"));
    };
    let hertz = rfftfreq(size_n, step);
    let mut level = Vec::new();
    for value in &worst {
        level.push(20.0 * (numpy::maximum(*value, floor) / 1e-6).log10_nearest());
    }
    Ok((hertz, level))
}

/// The quasi-peak limit at the mains for homes, in dB over a microvolt, from the specification's table
/// `noise_line`: each pair of points a straight line over the log of the frequency, a repeated frequency a step.
/// Below the first segment its line goes on.
pub fn class_b(hertz: &[f64], points: &[(f64, f64)]) -> Vec<f64> {
    let mut out = Vec::new();
    let last = if points.is_empty() { 0.0 } else { points[points.len() - 1].1 };
    for _ in hertz {
        out.push(last);
    }
    let mut segments = Vec::new();
    let mut k = 1;
    while k < points.len() {
        if points[k].0 > points[k - 1].0 {
            segments.push((points[k - 1], points[k]));
        }
        k += 1;
    }
    let mut n = 0;
    for ((f0, v0), (f1, v1)) in segments {
        let slope = (v1 - v0) / (f1 / f0).log10_nearest();
        let mut k = 0;
        while k < hertz.len() {
            let h = hertz[k];
            let inside = if n == 0 { h < f1 } else { h >= f0 && h < f1 };
            if inside {
                out[k] = v0 + slope * (numpy::maximum(h, 1.0) / f0).log10_nearest();
            }
            k += 1;
        }
        n += 1;
    }
    out
}
