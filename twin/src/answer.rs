//! Judges what ngspice answered. The laws come first: an answer that breaks one is refused, whatever else it says. Then
//! come the figures that the other stations rest on, and the limits of the parts.

use crate::circuit::{runs, Branch, Law, Run};
use crate::draw::{field, must};
use crate::plan::{self, Plan};
use crate::trip::save;
use device::amount::{read, round, si};
use device::Device;
use json::Json;
use std::f64::consts::PI;
use units::Quantity;

/// ngspice's binary file: a list of names, and then each moment as a row of numbers.
pub struct Answer {
    names: Vec<String>,
    bytes: Vec<u8>,
    start: usize,
    pub rows: usize,
}

impl Answer {
    pub fn open(path: &str) -> Result<Answer, String> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(_) => return Err(format!("there is no {}", path)),
        };
        let (mut names, mut rows, mut at) = (Vec::new(), 0, 0);
        let mut listing = false;
        loop {
            let mut end = at;
            while end < bytes.len() && bytes[end] != b'\n' {
                end += 1;
            }
            if end >= bytes.len() || end - at > 4000 {
                return Err(format!("{} isn't a binary file of ngspice", path));
            }
            let line = String::from_utf8_lossy(&bytes[at..end]).to_string();
            at = end + 1;
            if line.starts_with("Binary:") {
                break;
            }
            if line.starts_with("No. Points:") {
                rows = match line[11..].trim().parse::<usize>() {
                    Ok(rows) => rows,
                    Err(_) => return Err(format!("{} doesn't say how many points it has", path)),
                };
            } else if line.starts_with("Variables:") {
                listing = true;
            } else if listing {
                let mut words = line.split_whitespace();
                let _ = words.next();
                if let Some(name) = words.next() {
                    names.push(String::from(name));
                }
            }
        }
        if names.len() == 0 || rows < 100 || bytes.len() - at < rows * names.len() * 8 {
            return Err(format!("{} is cut short", path));
        }
        // No comparison holds for what is no number, so one would pass every check below. Its exponent is all ones.
        let last = at + rows * names.len() * 8;
        let mut k = at + 7;
        while k < last {
            if bytes[k] & 0x7f == 0x7f && bytes[k - 1] & 0xf0 == 0xf0 {
                return Err(format!("{} holds something that is no number, in row {}", path, (k - at) / 8 / names.len()));
            }
            k += 8;
        }
        Ok(Answer { names, bytes, start: at, rows })
    }

    pub fn column(&self, name: &str) -> Result<usize, String> {
        let mut k = 0;
        while k < self.names.len() {
            if self.names[k].as_str() == name {
                return Ok(k);
            }
            k += 1;
        }
        Err(format!("ngspice gave no {}", name))
    }

    pub fn value(&self, row: usize, column: usize) -> f64 {
        let at = self.start + (row * self.names.len() + column) * 8;
        let mut bits: u64 = 0;
        let mut k = 8;
        while k > 0 {
            k -= 1;
            bits = (bits << 8) | self.bytes[at + k] as u64;
        }
        f64::from_bits(bits)
    }
}

/// What one branch did over a run.
#[derive(Clone)]
pub struct Told {
    pub part: String,
    pub a: String,
    pub b: String,
    /// Whether it is a coil or a capacitor.
    pub stores: bool,
    /// Joules that it took in.
    pub energy: f64,
    pub most_volts: f64,
    pub least_volts: f64,
    pub most_amps: f64,
    /// Its current, squared and averaged.
    pub square: f64,
    /// How far it was off its own law, as a part of its largest value.
    pub off: f64,
}

pub struct Finding {
    pub name: String,
    pub says: String,
    pub holds: bool,
}

pub struct Judged {
    pub findings: Vec<Finding>,
    pub told: Vec<Told>,
    pub seconds: f64,
}

fn abs(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn larger(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

impl Judged {
    fn find(&mut self, name: &str, says: String, holds: bool) {
        self.findings.push(Finding { name: String::from(name), says, holds });
    }

    /// The joules that became heat in a part. What its coils and capacitors took in, they still hold or gave back.
    pub fn lost(&self, part: &str) -> f64 {
        let mut sum = 0.0;
        for told in &self.told {
            if told.part.as_str() == part && !told.stores {
                sum += told.energy;
            }
        }
        sum
    }
}

/// Holds an answer against the laws. `agree` is how well they have to close.
fn laws(answer: &Answer, branches: &Vec<Branch>, agree: f64, law: f64) -> Result<Judged, String> {
    let mut nodes: Vec<String> = Vec::new();
    let mut places = Vec::new();
    for branch in branches {
        let mut ends = Vec::new();
        for node in [&branch.a, &branch.b] {
            let mut k = 0;
            while k < nodes.len() && nodes[k] != *node {
                k += 1;
            }
            if k == nodes.len() {
                nodes.push(node.clone());
            }
            ends.push(k);
        }
        let current = if branch.current.ends_with("#branch") {
            format!("i({})", &branch.current[..branch.current.len() - 7])
        } else {
            format!("i({})", branch.current)
        };
        places.push((ends[0], ends[1], answer.column(&current)?));
    }
    let mut columns = Vec::new();
    for node in &nodes {
        columns.push(if node.as_str() == "0" { None } else { Some(answer.column(&format!("v({})", node))?) });
    }
    let time = answer.column("time")?;
    let mut told = Vec::new();
    for branch in branches {
        told.push(Told {
            part: branch.part.clone(), a: branch.a.clone(), b: branch.b.clone(), stores: match branch.law { Law::Henries(_) | Law::Farads(_) => true, _ => false }, energy: 0.0, most_volts: -1.0e9, least_volts: 1.0e9,
            most_amps: 0.0, square: 0.0, off: 0.0,
        });
    }
    let zeros = |count: usize| {
        let mut all: Vec<f64> = Vec::new();
        let mut k = 0;
        while k < count {
            all.push(0.0);
            k += 1;
        }
        all
    };
    let (mut worst, mut busy) = (zeros(nodes.len()), zeros(nodes.len()));
    let (mut volts, mut amps) = (zeros(branches.len()), zeros(branches.len()));
    let (mut old_volts, mut old_amps) = (zeros(branches.len()), zeros(branches.len()));
    // For a coil and a capacitor, how far the law is off since the last mark, and the most that it was.
    let (mut slip, mut slid) = (zeros(branches.len()), zeros(branches.len()));
    let mut level = zeros(nodes.len());
    let mut before = answer.value(0, time);
    let began = before;
    let mut mark = before;
    let mut still = 0;
    let mut row = 0;
    while row < answer.rows {
        let now = answer.value(row, time);
        let h = now - before;
        if h < 0.0 || !(now < 1.0e9) {
            return Err(String::from("the answer's time runs backwards"));
        }
        if row > 0 && h < 1.0e-12 {
            // Where an edge of the drive falls on a step of its own, ngspice writes a moment twice and more, and then doubles its
            // step from there. Over so little time, the current of a capacitor is what rounding makes it: 9 mF times the last
            // digit of 32 V is 0.06 A in a femtosecond. Nothing here moves in a picosecond, so such a moment is counted and not
            // judged.
            still += 1;
            row += 1;
            continue;
        }
        let mut k = 0;
        while k < nodes.len() {
            level[k] = match columns[k] {
                Some(column) => answer.value(row, column),
                None => 0.0,
            };
            k += 1;
        }
        let mut sums = zeros(nodes.len());
        k = 0;
        while k < branches.len() {
            let (a, b, column) = places[k];
            let (v, i) = (level[a] - level[b], answer.value(row, column) * branches[k].gain);
            volts[k] = v;
            amps[k] = i;
            sums[a] += i;
            sums[b] -= i;
            busy[a] = larger(busy[a], abs(i));
            busy[b] = larger(busy[b], abs(i));
            let one = &mut told[k];
            one.most_volts = larger(one.most_volts, v);
            one.least_volts = if v < one.least_volts { v } else { one.least_volts };
            one.most_amps = larger(one.most_amps, abs(i));
            if row > 0 {
                one.energy += 0.5 * (v * i + old_volts[k] * old_amps[k]) * h;
                one.square += 0.5 * (i * i + old_amps[k] * old_amps[k]) * h;
                match branches[k].law {
                    Law::Ohms(ohms) => slid[k] = larger(slid[k], abs(v - i * ohms)),
                    Law::Henries(henries) => {
                        slip[k] += henries * (i - old_amps[k]) - 0.5 * (v + old_volts[k]) * h;
                        slid[k] = larger(slid[k], abs(slip[k]));
                    }
                    Law::Farads(farads) => {
                        slip[k] += farads * (v - old_volts[k]) - 0.5 * (i + old_amps[k]) * h;
                        slid[k] = larger(slid[k], abs(slip[k]));
                    }
                    _ => {}
                }
            }
            old_volts[k] = v;
            old_amps[k] = i;
            k += 1;
        }
        // Nothing comes from nowhere at the zero, since both sides are tied to it by a branch of their own.
        k = 0;
        while k < nodes.len() {
            worst[k] = larger(worst[k], abs(sums[k]));
            k += 1;
        }
        if now - mark > 1.0e-5 {
            mark = now;
            slip = zeros(branches.len());
        }
        before = now;
        row += 1;
    }
    let seconds = before - began;
    let mut judged = Judged { findings: Vec::new(), told, seconds };
    let (mut far, mut at) = (0.0, String::new());
    let mut k = 0;
    while k < nodes.len() {
        // A milliampere is allowed anywhere.
        let off = worst[k] / (busy[k] + 0.001 / agree);
        if off > far {
            far = off;
            at = nodes[k].clone();
        }
        k += 1;
    }
    let twice = if still > 0 { format!(", and {} more within a picosecond of the one before were not judged", still) } else { String::new() };
    judged.find("Kirchhoff's current law", format!("the currents at {} nodes close within {} % at {} moments, worst at {}{}", nodes.len(), round(far * 100.0, 3), answer.rows - still, at, twice), far <= agree && still <= answer.rows / 10000);
    let (mut far, mut at) = (0.0, String::new());
    k = 0;
    while k < branches.len() {
        let one = &judged.told[k];
        let size = larger(one.most_volts, -one.least_volts);
        let off = match branches[k].law {
            Law::Ohms(_) => slid[k] / (size + 0.001 / agree),
            Law::Henries(henries) => slid[k] / (henries * one.most_amps + 1.0e-5 * 0.01 / agree),
            Law::Farads(farads) => slid[k] / (farads * size + 1.0e-5 * 0.001 / agree),
            Law::Takes => {
                let turned = size * one.most_amps * seconds;
                if one.energy < 0.0 && turned > 0.0 { -one.energy / turned } else { 0.0 }
            }
            Law::Free => 0.0,
        };
        judged.told[k].off = off;
        if off > far {
            far = off;
            at = format!("{} between {} and {}", branches[k].part, branches[k].a, branches[k].b);
        }
        k += 1;
    }
    judged.find("each part's own law", format!("{} branches keep theirs within {} %, worst {}", branches.len(), round(far * 100.0, 3), at), far <= law);
    Ok(judged)
}

/// The least and the most of one node against another over the run.
fn range(answer: &Answer, one: &str, from: &str, ready: f64) -> Result<(f64, f64), String> {
    let time = answer.column("time")?;
    let a = answer.column(&format!("v({})", one.to_lowercase()))?;
    let b = if from == "" { None } else { Some(answer.column(&format!("v({})", from.to_lowercase()))?) };
    let (mut least, mut most) = (1.0e9, -1.0e9);
    let mut row = 0;
    while row < answer.rows {
        if answer.value(row, time) < ready {
            row += 1;
            continue;
        }
        let v = answer.value(row, a) - match b { Some(b) => answer.value(row, b), None => 0.0 };
        least = if v < least { v } else { least };
        most = larger(most, v);
        row += 1;
    }
    Ok((least, most))
}

/// The net that this one stands on. A net of the panel's side stands on nothing, for that side is the deck's zero. One of the
/// mains' side stands on neutral, which only capacitors tie to that zero.
fn stands<'a>(device: &'a Device, net: &str) -> Result<&'a str, String> {
    for one in device.list("nets")? {
        if must(one, "name", "a net")? == net {
            let other = match must(one, "kind", net)? {
                "low" | "swing" | "battery" => "",
                _ => "N",
            };
            return Ok(field(one, "stands_on").unwrap_or(other));
        }
    }
    Ok("")
}

/// The voltages that the schematic check took as given.
fn levels(device: &Device, answer: &Answer, ready: f64, judged: &mut Judged) -> Result<(), String> {
    let (mut count, mut bad) = (0, String::new());
    for level in device.list("levels")? {
        let net = must(level, "net", "a level")?;
        // A net that stands on another has its voltage from that one.
        let from = match field(level, "from") {
            Some(from) => from,
            None => stands(device, net)?,
        };
        let has = |name: &str| answer.column(&format!("v({})", name.to_lowercase())).is_ok();
        if !has(net) || (from != "" && !has(from)) {
            continue;
        }
        let least = si(read(must(level, "min", net)?, Quantity::Voltage)?, Quantity::Voltage);
        let most = si(read(must(level, "max", net)?, Quantity::Voltage)?, Quantity::Voltage);
        let (low, high) = range(answer, net, from, ready)?;
        count += 1;
        if low < least - 0.001 || high > most + 0.001 {
            bad.push_str(&format!(" {}{} went from {} to {} V, not {} to {}.", net, if from == "" { String::new() } else { format!(" against {}", from) },
                round(low, 1), round(high, 1), round(least, 1), round(most, 1)));
        }
    }
    let holds = bad.len() == 0;
    judged.find("the voltages that the schematic check took as given", if holds { format!("{} of them hold", count) } else { bad }, holds);
    Ok(())
}

/// What each part can stand.
fn limits(device: &Device, plan: &Plan, judged: &mut Judged) -> Result<(), String> {
    let mut rows: Vec<(String, f64, f64, &str)> = Vec::new();
    for (name, part) in device.fields("parts")? {
        let kind = must(part, "type", name)?;
        let most = |figure: &str, quantity: Quantity| -> Option<f64> {
            let path = format!("types.{}.model.{}", kind, figure);
            if device.has(&path) { device.si(&path, quantity).ok() } else { None }
        };
        let net = |pin: &str| part.get("pins").and_then(|pins| field(pins, pin)).unwrap_or("").to_lowercase();
        // Between the outer pins, whatever is inside.
        let (mut volts, mut amps, mut square): (f64, f64, f64) = (0.0, 0.0, 0.0);
        for told in &judged.told {
            if told.part.as_str() != name.as_str() {
                continue;
            }
            match kind {
                "fet-200" | "fet-600" => {
                    if told.b == net("S") || told.a == net("D") {
                        volts = larger(volts, told.most_volts);
                    }
                }
                "diode-sic" | "diode-fast" | "diode-clamp" => volts = larger(volts, -told.least_volts),
                "coil" => {
                    volts = larger(volts, larger(told.most_volts, -told.least_volts));
                    amps = larger(amps, told.most_amps);
                }
                "bulk" => {
                    volts = larger(volts, told.most_volts);
                    square = larger(square, told.square / judged.seconds);
                }
                "flyback" | "flyback-sense" => {
                    if told.b == net("SW") {
                        amps = larger(amps, told.most_amps);
                    }
                }
                _ => {}
            }
        }
        if kind == "fet-200" {
            // What comes out of the winding. Inside the part, its own capacitance empties through it as well.
            for told in &judged.told {
                if told.part.starts_with("T") && told.b == net("D") {
                    amps = larger(amps, told.most_amps);
                }
            }
        }
        match kind {
            "fet-200" | "fet-600" | "diode-sic" | "diode-fast" | "diode-clamp" | "coil" | "bulk" => {
                if let Some(limit) = most("most_volts", Quantity::Voltage) {
                    rows.push((name.clone(), volts, limit, "V"));
                }
                if let (true, Some(limit)) = (amps > 0.0, most("most_peak", Quantity::Current)) {
                    rows.push((name.clone(), amps, limit, "A"));
                }
                if let (true, Some(limit)) = (kind == "bulk" && judged.seconds > 0.01, most("most_ripple", Quantity::Current)) {
                    rows.push((name.clone(), square.sqrt(), limit, "A of ripple"));
                }
            }
            "flyback" | "flyback-sense" => {
                // The flux that the storing coil's current makes in the core.
                let turns = device.si("stage.primary", Quantity::Count)?;
                let area = device.si(&format!("types.{}.model.area", kind), Quantity::Area)?;
                let flux = plan.coil_henries * amps / (turns * area);
                rows.push((name.clone(), flux * 1000.0, device.si(&format!("types.{}.model.most_flux", kind), Quantity::Field)? * 1000.0, "mT"));
            }
            _ => {}
        }
    }
    let (mut near, mut part, mut bad) = (0.0, String::new(), String::new());
    for (name, value, limit, unit) in &rows {
        if value / limit > near {
            near = value / limit;
            part = format!("{} at {} of {} {}", name, round(*value, 1), round(*limit, 1), unit);
        }
        if value > limit {
            bad.push_str(&format!(" {} has {} {}, and stands {}.", name, round(*value, 1), unit, round(*limit, 1)));
        }
    }
    let holds = bad.len() == 0 && rows.len() > 0;
    judged.find("what the parts stand", if holds { format!("{} limits hold, the nearest is {}", rows.len(), part) } else { bad }, holds);
    Ok(())
}

/// What the circuit loses that the model hasn't: in the core, and in the switch while it turns off. In joules over the run.
fn unmodelled(device: &Device, plan: &Plan, answer: &Answer, part: &str, kind: &str) -> Result<(f64, f64), String> {
    let current = answer.column(&format!("i(l{}m)", part.to_lowercase()))?;
    let time = answer.column("time")?;
    let turns = device.si("stage.primary", Quantity::Count)?;
    let area = device.si(&format!("types.{}.model.area", kind), Quantity::Area)?;
    let loss = device.si(&format!("types.{}.model.core_loss", kind), Quantity::Power)?;
    let steep = device.si(&format!("types.{}.model.steep", kind), Quantity::Share)?;
    let fall = device.si("types.fet-200.model.fall", Quantity::Time)?;
    let drain = answer.column(if part == "T1" { "v(sw1)" } else { "v(sw2)" })?;
    let zero = answer.column("v(pgnd)")?;
    let period = 1.0 / plan.switching;
    let (mut core, mut turning, mut peak, mut high) = (0.0, 0.0, 0.0, 0.0);
    let mut ends = answer.value(0, time) + period;
    let mut row = 0;
    while row < answer.rows {
        peak = larger(peak, answer.value(row, current));
        high = larger(high, answer.value(row, drain) - answer.value(row, zero));
        if answer.value(row, time) >= ends {
            // The flux swings from 0 to its peak, so its amplitude is half of that.
            let flux = plan.coil_henries * peak / (turns * area) / 2.0;
            core += loss * (flux / 0.2).powf(steep) * period;
            turning += 0.5 * high * peak * fall;
            peak = 0.0;
            high = 0.0;
            ends += period;
        }
        row += 1;
    }
    Ok((core, turning))
}

/// Whether a part belongs to the stage between the panel and the link.
fn of_stage(name: &str) -> bool {
    match name {
        "T1" | "T2" | "Q1" | "Q2" | "D1" | "D2" | "D3" | "D4" | "R1" | "R2" | "C9" | "C10" => true,
        _ => false,
    }
}

/// What each part loses on average, in watts.
fn losses(device: &Device, plan: &Plan, answer: &Answer, judged: &Judged) -> Result<Vec<(String, f64)>, String> {
    let seconds = judged.seconds;
    let mut all = Vec::new();
    let mut extra_at_fets = Vec::new();
    for (name, part) in device.fields("parts")? {
        let kind = must(part, "type", name)?;
        if kind == "panel-terminal" || kind == "mains-terminal" || kind == "panel-header" || kind == "mains-header" {
            continue;
        }
        let mut watts = judged.lost(name) / seconds;
        if watts == 0.0 {
            continue;
        }
        if kind.starts_with("flyback") {
            let (core, turning) = unmodelled(device, plan, answer, name, kind)?;
            watts += core / seconds;
            extra_at_fets.push((if name.as_str() == "T1" { "Q1" } else { "Q2" }, turning / seconds));
        }
        for (fet, more) in &extra_at_fets {
            if *fet == name.as_str() {
                watts += *more;
            }
        }
        all.push((name.clone(), watts));
    }
    Ok(all)
}

/// The share of the power that gets from the panel's side to the link, the power sent, and the current's distortion.
/// Gives the last lines of the list of losses.
fn steady(device: &Device, plan: &Plan, answer: &Answer, judged: &mut Judged, lost: &Vec<(String, f64)>) -> Result<String, String> {
    let seconds = judged.seconds;
    let (mut stage, mut all) = (0.0, 0.0);
    for (name, watts) in lost {
        if of_stage(name) {
            stage += watts;
        }
        all += watts;
    }
    // What the two diodes hand to the link.
    let (link, back) = (answer.column("v(link)")?, answer.column("v(hret)")?);
    let (one, two) = (answer.column("i(@rd3[i])")?, answer.column("i(@rd4[i])")?);
    let (time, line, neutral, amps) = (answer.column("time")?, answer.column("v(l)")?, answer.column("v(n)")?, answer.column("i(@rf1[i])")?);
    let (mut handed, mut sent, mut c1, mut s1, mut squares) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut row = 1;
    while row < answer.rows {
        let (before, now) = (answer.value(row - 1, time), answer.value(row, time));
        let h = now - before;
        let middle = |column: usize| 0.5 * (answer.value(row - 1, column) + answer.value(row, column));
        handed += (middle(link) - middle(back)) * (middle(one) + middle(two)) * h;
        let (v, i) = (middle(line) - middle(neutral), middle(amps));
        sent += v * i * h;
        let angle = 2.0 * PI * plan.hertz * 0.5 * (before + now);
        c1 += i * angle.cos() * h;
        s1 += i * angle.sin() * h;
        squares += i * i * h;
        row += 1;
    }
    let share = handed / (handed + stage * seconds);
    let (handed, sent) = (handed / seconds, sent / seconds);
    let first = 2.0 * (c1 * c1 + s1 * s1) / (seconds * seconds);
    let total = squares / seconds;
    let distortion = if total > first { (total - first).sqrt() / (plan.watts / plan.volts) } else { 0.0 };
    let same = device.si("circuit.same", Quantity::Share)?;
    judged.find("the stage's share, as the trip station took it", format!("{} % by ngspice, and {} % in the device file", round(share * 100.0, 1), round(plan.stage_share * 100.0, 1)),
        abs(share - plan.stage_share) <= same);
    judged.find("the power sent", format!("{} W into the mains at {} W rated, and {} W lost in the parts", round(sent, 1), round(plan.watts, 0), round(all, 1)),
        abs(sent / plan.watts - 1.0) <= 2.0 * same);
    judged.find("the current's distortion", format!("{} % by ngspice over one cycle, and the rule allows {} %", round(distortion * 100.0, 2), round(plan.rules.distortion * 100.0, 1)),
        distortion <= plan.rules.distortion);
    Ok(format!("  \"sent\": {},\n  \"handed\": {},\n  \"share\": {},\n  \"distortion\": {}\n}}\n", round(sent, 3), round(handed, 3), round(share, 4), round(distortion, 5)))
}

/// The island once more: how long the power went on by ngspice, and how near the trip station's own rig came to it.
fn island(device: &Device, plan: &Plan, answer: &Answer, run: &Run, judged: &mut Judged) -> Result<(), String> {
    let (time, line, amps) = (answer.column("time")?, answer.column("v(l)")?, answer.column("i(@rf1[i])")?);
    let (mut last, mut row) = (run.opens, 0);
    let cycle = 1.0 / plan.hertz;
    let (mut next, mut wrong, mut size, mut count) = (0, 0.0, 0.0, 0);
    while row < answer.rows {
        let now = answer.value(row, time);
        let v = answer.value(row, line);
        if now > run.opens && v * answer.value(row, amps) > 0.5 {
            last = now;
        }
        while next < run.rig.len() && run.rig[next][0] <= now {
            // From a cycle before the switch opens, once the deck has settled, and while the power is on.
            if now > run.opens - cycle && now < run.last {
                let off = v - run.rig[next][1];
                wrong += off * off;
                size += v * v;
                count += 1;
            }
            next += 1;
        }
        row += 1;
    }
    let lived = last - run.opens;
    let rig = run.last - run.opens;
    judged.find("the longest island by ngspice", format!("power goes out for {} ms after the switch opens, and the rule allows {} ms", round(lived * 1000.0, 1), round(plan.rules.island * 1000.0, 0)),
        lived <= plan.rules.island && count > 100);
    let off = if size > 0.0 { (wrong / size).sqrt() } else { 1.0 };
    let same = device.si("circuit.same", Quantity::Share)?;
    judged.find("the trip station's own rig against ngspice", format!("{} ms by the rig and {} ms by ngspice, and the voltage is {} % apart", round(rig * 1000.0, 1), round(lived * 1000.0, 1), round(off * 100.0, 2)),
        off <= same && abs(lived - rig) < 0.5 / plan.hertz);
    Ok(())
}

/// Whether the sums that the trip station uses are the sums of the parts.
fn agreement(device: &Device, findings: &mut Vec<Finding>) -> Result<(), String> {
    let value = |name: &str, quantity: Quantity| -> Result<f64, String> {
        Ok(si(read(device.text(&format!("parts.{}.value", name))?, quantity)?, quantity))
    };
    let ohms = |name: &str| -> Result<f64, String> {
        Ok(si(read(device.text(&format!("parts.{}.ohms", name))?, Quantity::Resistance)?, Quantity::Resistance))
    };
    // Two resistors to two supplies count as one beside the other.
    let beside = |one: &str, other: &str| -> Result<f64, String> {
        let first = ohms(one)?;
        if !device.has(&format!("parts.{}", other)) {
            return Ok(first);
        }
        let second = ohms(other)?;
        Ok(first * second / (first + second))
    };
    let series = |kind: &str| device.si(&format!("types.{}.model.series", kind), Quantity::Resistance);
    let mut store = 0.0;
    for name in ["C1", "C2", "C3", "C4"] {
        store += value(name, Quantity::Capacitance)?;
    }
    // The parts between the bridge and the terminal, counted by their types, for a design can have more than one stage there.
    let (mut coils, mut across, mut along) = (0.0, 0.0, ohms("R22")?);
    for (name, part) in device.fields("parts")? {
        let kind = must(part, "type", name)?;
        match kind {
            "coil" => {
                coils += value(name, Quantity::Inductance)?;
                along += series(kind)?;
            }
            "choke" => along += 2.0 * series(kind)?,
            "fuse" => along += series(kind)?,
            "relay" => along += device.si("types.relay.model.contact", Quantity::Resistance)?,
            "film-x2-small" | "film-x2-330" => across += value(name, Quantity::Capacitance)?,
            _ => {}
        }
    }
    let rows = [
        ("stage.link", device.si("stage.link", Quantity::Capacitance)?, value("C16", Quantity::Capacitance)?),
        ("filter.coil", device.si("filter.coil", Quantity::Inductance)?, coils),
        ("filter.capacitor", device.si("filter.capacitor", Quantity::Capacitance)?, across),
        ("filter.resistance", device.si("filter.resistance", Quantity::Resistance)?, along),
        ("filter.bridge_resistance", device.si("filter.bridge_resistance", Quantity::Resistance)?, 2.0 * device.si("types.fet-600.model.on", Quantity::Resistance)?),
        ("panel.store", device.si("panel.store", Quantity::Capacitance)?, store),
        ("sense.shunt", device.si("sense.shunt", Quantity::Resistance)?, ohms("R22")?),
        ("sense.panel_top", device.si("sense.panel_top", Quantity::Resistance)?, ohms("R36")?),
        ("sense.panel_bottom", device.si("sense.panel_bottom", Quantity::Resistance)?, ohms("R37")?),
        ("sense.line_top", device.si("sense.line_top", Quantity::Resistance)?, ohms("R27")? + ohms("R28")?),
        ("sense.line_bottom", device.si("sense.line_bottom", Quantity::Resistance)?, beside("R29", "R44")?),
        ("sense.link_top", device.si("sense.link_top", Quantity::Resistance)?, ohms("R33")? + ohms("R34")?),
        ("sense.link_bottom", device.si("sense.link_bottom", Quantity::Resistance)?, ohms("R35")?),
    ];
    let mut bad = String::new();
    for (name, says, parts) in &rows {
        if abs(says - parts) > 0.001 * parts {
            bad.push_str(&format!(" {} is {} and the parts make {}.", name, says, parts));
        }
    }
    let holds = bad.len() == 0;
    findings.push(Finding { name: String::from("the stations' figures are the parts' figures"), says: if holds { format!("{} of them agree", rows.len()) } else { bad }, holds });
    Ok(())
}

/// The station: every answer against the laws, and then what it says.
pub fn station(device: &Device, out: &str, short: bool, firmware: &str) -> Result<bool, String> {
    let plan = plan::read(device)?;
    let agree = device.si("circuit.agree", Quantity::Share)?;
    let mut pass = true;
    let mut text = String::from("{\n  \"runs\": [\n");
    let mut first = Vec::new();
    agreement(device, &mut first)?;
    let mut all = Vec::new();
    all.push((String::from("parts"), first, 0));
    // What the parts lose in the steady run, and what those of the stage lose when the clamp's diodes are quick.
    let (mut most, mut clamp, mut ends) = (Vec::new(), Vec::new(), String::new());
    for run in runs(device, out, short, firmware)? {
        let answer = Answer::open(&format!("{}/{}.raw", out, run.name))?;
        let mut judged = laws(&answer, &run.deck.branches, agree, device.si("circuit.law", Quantity::Share)?)?;
        if run.name.as_str() == "island" {
            levels(device, &answer, run.ready, &mut judged)?;
            island(device, &plan, &answer, &run, &mut judged)?;
        } else {
            levels(device, &answer, run.ready, &mut judged)?;
            limits(device, &plan, &mut judged)?;
            if run.name.as_str() == "steady" {
                most = losses(device, &plan, &answer, &judged)?;
                ends = steady(device, &plan, &answer, &mut judged, &most)?;
            }
            if run.name.as_str() == "clamp" {
                clamp = losses(device, &plan, &answer, &judged)?;
            }
        }
        all.push((run.name.clone(), judged.findings, answer.rows));
    }
    for (name, findings, rows) in &all {
        for finding in findings {
            pass = pass && finding.holds;
            println!("  {:6} {} {}: {}", name, if finding.holds { "holds" } else { "FAILS" }, finding.name, finding.says);
            text.push_str(&format!("    {{\"run\": \"{}\", \"moments\": {}, \"name\": \"{}\", \"holds\": {}, \"says\": \"{}\"}},\n", name, rows, finding.name, finding.holds, finding.says));
        }
    }
    if most.len() > 0 {
        let list = |one: &dyn Fn(&str, f64) -> f64| {
            let mut list = String::from("{\n");
            for (name, watts) in &most {
                list.push_str(&format!("  \"{}\": {},\n", name, round(one(name, *watts), 4)));
            }
            format!("{}{}", list, ends)
        };
        save(out, "losses.json", &list(&|_, watts| watts))?;
        save(out, "losses-clamp.json", &list(&|name, watts| {
            let quick = clamp.iter().find(|(other, _)| other.as_str() == name && of_stage(name));
            quick.map(|(_, watts)| *watts).unwrap_or(watts)
        }))?;
    }
    text.pop();
    text.pop();
    text.push_str("\n  ]\n}\n");
    save(out, "circuit.json", &text)?;
    println!("circuit: {}", if pass { "PASS" } else { "FAIL" });
    Ok(pass)
}
