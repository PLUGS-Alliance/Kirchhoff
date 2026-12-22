//! The made feeder with the device in its homes, one home after another (`film street`).
//!
//! It runs the made feeder of `scale/` as it is, but for the solar: the made arrays, batteries and inverter curves are
//! taken out, and each home gets the film's own device, with what its files say of it. So the only thing that differs
//! between the runs is the device. Three runs go side by side, with the same homes, weather and draws of chance: no home
//! has one; the homes plug one in, one after another, through a morning; and every home has one all day. A first day
//! lets the homes settle, and the second is kept.

use feeder::case::*;
use feeder::grid;
use feeder::run::Part;
use json::Json;
use std::sync::Arc;

use crate::facts::{figure, load, need, share_of};

const DAY: i64 = 86400;
/// 2^20, a voltage's one, as `scale/feeder` has it.
const VOLT: f64 = 1048576.0;

pub fn case(path: &str) -> Result<Case, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    let mut row = Vec::with_capacity(bytes.len() / 8);
    let mut k = 0;
    while k + 8 <= bytes.len() {
        let mut x = 0u64;
        for b in 0..8 {
            x |= (bytes[k + b] as u64) << (8 * b);
        }
        row.push(x as i64);
        k += 8;
    }
    match Case::from_row(&row) {
        Some(case) => Ok(case),
        None => Err(format!("{} is not a case", path)),
    }
}

/// What a run keeps: the feeder's load in each minute, W, and in each tenth minute every transformer's voltage and every
/// home's net draw, each the mean over the time.
struct Kept {
    load: Vec<f64>,
    volts: Vec<f64>,
    homes: Vec<f64>,
    trips: i64,
}

const SLOT: i64 = 600;

/// `joins[h]` is the second of the kept day at which home `h` has its device, or a time past the day for never.
fn day(case: &Case, joins: &Vec<i64>, watts: i64) -> Kept {
    let mut case = case.clone();
    let n = case.transformers();
    let mut part = Part::new(&case, 0, 0, n);
    let (mut lp, mut lq, mut heads) = (vec![0; case.laterals], vec![0; case.laterals], vec![0; case.laterals]);
    let mut kept = Kept { load: Vec::new(), volts: Vec::new(), homes: Vec::new(), trips: 0 };
    let (mut minute, mut slot_volts, mut before) = (0i64, vec![0i64; n], vec![0i64; case.count()]);
    for t in 0..2 * DAY {
        let kept_day = t >= DAY;
        if t % 60 == 0 {
            for h in 0..case.count() {
                case.own[h * P + PV_W] = if t - DAY >= joins[h] || joins[h] == 0 { watts } else { 0 };
            }
        }
        if t == DAY {
            for h in 0..case.count() {
                before[h] = part.s[h * S + JOULES];
            }
        }
        part.homes(&case, t);
        let mut load = 0;
        for l in 0..case.laterals {
            let (p, q) = part.total(l * case.depth, case.depth);
            lp[l] = p;
            lq[l] = q;
            load += p;
        }
        grid::backbone(&case.shared, &lp, &lq, &mut heads);
        for l in 0..case.laterals {
            part.lateral(&case, l * case.depth, heads[l]);
        }
        if !kept_day {
            continue;
        }
        minute += load;
        for k in 0..n {
            slot_volts[k] += part.volts[k];
        }
        if (t + 1) % 60 == 0 {
            kept.load.push(minute as f64 / 60.0);
            minute = 0;
        }
        if (t + 1) % SLOT == 0 {
            for k in 0..n {
                kept.volts.push(slot_volts[k] as f64 / SLOT as f64 / VOLT);
                slot_volts[k] = 0;
            }
            for h in 0..case.count() {
                let now = part.s[h * S + JOULES];
                kept.homes.push((now - before[h]) as f64 / SLOT as f64);
                before[h] = now;
            }
        }
    }
    for h in 0..case.count() {
        kept.trips += part.s[h * S + TRIPS];
    }
    kept
}

fn row(name: &str, values: &[f64], places: usize) -> String {
    let words: Vec<String> = values.iter().map(|v| format!("{:.*}", places, v)).collect();
    format!("\"{}\": [{}]", name, words.join(","))
}

pub fn write(made: &str, film: &str, device: &str, place: &str, out: &str) -> Result<(), String> {
    let mut made = case(made)?;
    let (film, device, place): (Json, Json, Json) = (load(film)?, load(device)?, load(place)?);
    let street = need(&film, "street")?;
    let (first, last) = ((figure(street, "first")? * 3600.0) as i64, (figure(street, "last")? * 3600.0) as i64);
    let sheet = need(&device, "panel")?;
    let watts = figure(sheet, "best_voltage")? * figure(sheet, "best_current")? * share_of(&place, "device_share")?;
    let rated = figure(need(&device, "rating")?, "power")?;
    let watts = if watts > rated { rated } else { watts };

    // Out with the made solar and batteries, and with the made inverter's answer to the voltage. The device's own answer is
    // to let go, at the high voltage that its rule states.
    let count = made.count();
    for h in 0..count {
        for k in [PV_W, BAT_J, BAT_W, PLUG_J, PLUG_W] {
            made.own[h * P + k] = 0;
        }
    }
    let high = figure(need(&device, "control")?, "high_voltage")? / 100.0;
    made.shared[Q_MOST] = 0;
    made.shared[V_TRIP] = (high * VOLT) as i64;
    made.shared[VW_FROM] = (2.0 * VOLT) as i64;
    made.shared[VW_TO] = (3.0 * VOLT) as i64;

    // The order in which the homes plug in is drawn from their own keys.
    let mut order: Vec<(u64, usize)> = Vec::new();
    for h in 0..count {
        order.push((mix((made.own[h * P + KEY] as u64).wrapping_add(77)), h));
    }
    order.sort();
    let mut joins = vec![0i64; count];
    for (k, (_, h)) in order.iter().enumerate() {
        joins[*h] = first + (last - first) * k as i64 / count as i64;
    }

    let shared = Arc::new(made);
    let mut runs = Vec::new();
    for plan in [vec![i64::MAX / 2; count], joins.clone(), vec![0; count]] {
        let made = shared.clone();
        runs.push(std::thread::spawn(move || day(&made, &plan, watts.round() as i64)));
    }
    let mut said = Vec::new();
    for run in runs {
        match run.join() {
            Ok(kept) => said.push(kept),
            Err(_) => return Err(String::from("a run stopped")),
        }
    }
    let mut text = String::from("{\n\"about\": \"Three runs of the made feeder of scale/ over one made day, from film street. The homes, their loads and the day are made: do not quote these figures as findings.\",\n");
    text.push_str(&format!("\"laterals\": {}, \"transformers\": {}, \"homes\": {}, \"watts\": {}, \"slot_seconds\": {},\n", shared.laterals, shared.depth, shared.homes, watts.round(), SLOT));
    let times: Vec<f64> = joins.iter().map(|t| *t as f64).collect();
    text.push_str(&row("joins", &times, 0));
    let mut sun = Vec::new();
    for m in 0..MINUTES {
        sun.push(shared.minutes[m * M + SUN] as f64 / 1.024);
    }
    text.push_str(",\n");
    text.push_str(&row("sun", &sun, 0));
    for (name, kept) in ["none", "joining", "all"].iter().zip(said.iter()) {
        let (mut most, mut least, mut energy) = (0.0f64, f64::INFINITY, 0.0);
        for w in kept.load.iter() {
            most = most.max(*w);
            least = least.min(*w);
            energy += *w / 60.0e6;
        }
        let (mut low, mut top) = (f64::INFINITY, 0.0f64);
        for v in kept.volts.iter() {
            low = low.min(*v);
            top = top.max(*v);
        }
        println!("{}: load {:.0} to {:.0} kW, {:.2} MWh, voltage {:.4} to {:.4} of nominal, {} trips", name, least / 1000.0, most / 1000.0, energy, low, top, kept.trips);
        text.push_str(&format!(",\n\"{}\": {{\"trips\": {}, {},\n{},\n{}}}", name, kept.trips, row("load", &kept.load, 0), row("volts", &kept.volts, 5), row("net", &kept.homes, 0)));
    }
    text.push_str("\n}\n");
    match std::fs::write(out, &text) {
        Ok(_) => Ok(()),
        Err(_) => Err(format!("couldn't write {}", out)),
    }
}
