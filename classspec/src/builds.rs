//! M8, builds that pass: bench/classspec.py's `builds`. Each design's hand-formula checks are run again on draws of
//! its uncertain figures, from the Draw port (draw/, the same numbers as stages/draw.py), and M8 is the share of draws
//! in which the stage still empties in each period and every steady rating holds. What is drawn, how and with what
//! spread is in bench/classspec.json; the limits come from the specification.

use crate::facts::{Class, Drawn};
use draw::{Draw, Xoshiro};
use engine::ports::{refused, Builder, Refused};
use gates::amount::si;
use gates::circuit::{Circuit, Kinds};
use gates::data::Limits;
use gates::roles::Roles;
use json::Json;

fn figure<'a>(device: &'a Json, keys: &[&str]) -> Result<&'a Json, String> {
    let mut here = device;
    for key in keys {
        here = match here.get(key) {
            Some(found) => found,
            None => return Err(format!("the device has no {}", keys.join("."))),
        };
    }
    Ok(here)
}

fn amount(device: &Json, keys: &[&str]) -> Result<f64, String> {
    si(figure(device, keys)?)
}

/// The share of each switching period that the stage's switch is on, and the share it takes to empty, at the mains'
/// peak and full load (bench/score.py's `drained`). `low_line` is the share of the rated voltage taken as the line.
pub fn drained(device: &Json, low_line: f64) -> Result<(f64, f64), String> {
    let volts = amount(device, &["panel", "best_voltage"])?;
    let henries = amount(device, &["stage", "magnetising"])?;
    let watts = 2.0 * amount(device, &["rating", "power"])? / amount(device, &["stage", "share"])? / amount(device, &["stage", "phases"])?;
    let period = 1.0 / amount(device, &["stage", "switching"])?;
    let on = (2.0 * henries * watts * period).sqrt() / volts;
    let peak = amount(device, &["rating", "voltage"])? * low_line * 2.0f64.sqrt();
    let off = on * volts * amount(device, &["stage", "secondary"])? / amount(device, &["stage", "primary"])? / peak;
    Ok((on / period, off / period))
}

/// A figure of a device file times a number, written back in the form the file has it: an amount with six
/// significant digits and the unit, alone or first in `[amount, mark, source]`.
pub fn scale(device: &mut Json, at: &[String], times: f64, unit: &str) -> Result<(), String> {
    let Some((last, before)) = at.split_last() else {
        return Err(String::from("a drawn figure names no place"));
    };
    let mut here = device;
    for key in before {
        here = match slot(here, key) {
            Some(inner) => inner,
            None => return Err(format!("the device has no {}", key)),
        };
    }
    let Some(said) = slot(here, last) else {
        return Err(format!("the device has no {}", last));
    };
    let written = format!("{} {}", pyjson::general(si(said)? * times, 6), unit);
    match said {
        Json::List(items) if !items.is_empty() => items[0] = Json::Text(written),
        _ => *said = Json::Text(written),
    }
    Ok(())
}

/// The value of a key in an object, to change.
fn slot<'a>(value: &'a mut Json, key: &str) -> Option<&'a mut Json> {
    let Json::Object(fields) = value else {
        return None;
    };
    let mut i = 0;
    while i < fields.len() {
        if fields[i].0.as_str() == key {
            return Some(&mut fields[i].1);
        }
        i += 1;
    }
    None
}

/// The low line that the class's facts were read with: bench/circuit.json's, which M8's draws need.
fn low_line(class: &Class) -> Result<f64, Refused> {
    match class.plan.low_line {
        Some(x) => Ok(x),
        None => refused(String::from("the class's facts were read without bench/circuit.json's low line, which M8's draws need")),
    }
}

/// One draw for one figure: a normal of mean 1 and the spread's sigma, or a uniform over its range, divided by the low
/// line where the figure says so.
fn times(dice: &mut Xoshiro, class: &Class, drawn: &Drawn) -> Result<f64, Refused> {
    let Some(spread) = class.spread(&drawn.spread) else {
        return refused(format!("there is no spread {}", drawn.spread));
    };
    let mut x = match (spread.range, spread.sigma) {
        (Some((low, high)), _) => dice.uniform(low, high),
        (None, Some(sigma)) => dice.normal(1.0, sigma),
        (None, None) => return refused(format!("the spread {} has neither a sigma nor a range", spread.key)),
    };
    if drawn.over_low_line {
        x = x / low_line(class)?;
    }
    Ok(x)
}

/// The share of draws in which a built device's stage empties in each period and every steady rating holds; `None`
/// for a hand-in that the family's builder refuses.
pub fn share<B: Builder, L: Limits>(builder: &mut B, kinds: &Kinds, roles: &Roles, limits: &L, class: &Class, hand_in: &Json) -> Result<Option<f64>, Refused> {
    let device = match builder.build(hand_in)? {
        Ok(device) => device,
        Err(_) => return Ok(None),
    };
    let plan = &class.plan;
    let mut dice = Xoshiro::salted(plan.seed, &plan.salt);
    let fill_and_empty = limit(limits, &plan.fill_and_empty)?;
    let on_most = limit(limits, &plan.on)?;
    let mut held = 0usize;
    let mut n = 0usize;
    while n < plan.draws {
        let mut trial = device.clone();
        for drawn in &plan.figures {
            let x = times(&mut dice, class, drawn)?;
            scale(&mut trial, &drawn.at, x, &drawn.unit).map_err(Refused)?;
        }
        let circuit = Circuit::new(&trial, kinds, roles).map_err(Refused)?;
        let (on, off) = drained(&trial, low_line(class)?).map_err(Refused)?;
        let mut ok = on + off <= fill_and_empty && on <= on_most;
        if ok {
            for rating in gates::complete::ratings(&circuit, limits, Some(low_line(class)?)).map_err(Refused)? {
                if !(rating.seen <= rating.most) {
                    ok = false;
                }
            }
        }
        if ok {
            held += 1;
        }
        n += 1;
    }
    if plan.draws == 0 {
        return refused(String::from("M8 has no draws"));
    }
    Ok(Some(held as f64 / plan.draws as f64))
}

fn limit<L: Limits>(limits: &L, key: &str) -> Result<f64, Refused> {
    limits.limit(key).map_err(Refused)
}
