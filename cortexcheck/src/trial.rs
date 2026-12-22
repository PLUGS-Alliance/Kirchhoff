//! Runs a device's own program on the crate `cortex`, and says whether it starts as it should.
//!
//! The station's file names the chip, the device, what is at each pin and what is expected. The crystal and the
//! converters' reference come from the device's file, so nothing here knows the chip or the device. A caller may give
//! another device file than the station's, such as one with a planted change.

use cortex::board::{Board, Pin, Source};
use cortex::clocks::Crystal;
use cortex::facts;
use cortex::{Cause, Chip};
use json::Json;

/// A voltage at a pin: a level, and a sine about it.
struct Wave {
    pin: Pin,
    level: f64,
    swing: f64,
    hertz: f64,
    turn: f64,
    ohms: f64,
    farads: f64,
}

fn text<'a>(of: &'a Json, key: &str) -> Result<&'a str, String> {
    match of.get(key) {
        Some(Json::Text(text)) => Ok(text),
        _ => Err(format!("no text '{}'", key)),
    }
}

fn number(of: &Json, key: &str) -> Result<f64, String> {
    match of.get(key) {
        Some(Json::Number(text)) => text.parse().map_err(|_| format!("'{}' is not a number", key)),
        _ => Err(format!("no number '{}'", key)),
    }
}

fn open(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|_| format!("can't read {}", path))
}

/// A figure of the device's file: a value with its unit, a mark and a source.
fn figure(device: &Json, group: &str, key: &str) -> Result<f64, String> {
    let Some(Json::List(three)) = device.get(group).and_then(|group| group.get(key)) else {
        return Err(format!("the device's file has no figure '{}.{}'", group, key));
    };
    let Some(Json::Text(value)) = three.first() else { return Err(format!("'{}.{}' has no unit", group, key)) };
    let mega = value.strip_suffix(" MHz").and_then(|number| number.parse::<f64>().ok()).map(|number| number * 1e6);
    mega.or_else(|| facts::measure(value)).ok_or_else(|| format!("'{}.{}' has a unit that isn't known here", group, key))
}

fn waves(station: &Json, full: f64) -> Result<Vec<Wave>, String> {
    let Some(Json::List(items)) = station.get("pins") else { return Err(String::from("no list 'pins'")) };
    let steps = number(station, "steps")?;
    let mut made = Vec::new();
    for item in items.iter() {
        let name = text(item, "pin")?;
        made.push(Wave {
            pin: Pin::named(name).ok_or_else(|| format!("'{}' is not a pin", name))?,
            level: number(item, "level")? / steps * full,
            swing: number(item, "swing")? / steps * full,
            hertz: number(item, "hertz")?,
            turn: number(item, "turn")?.to_radians(),
            ohms: number(item, "ohms")?,
            farads: number(item, "farads")?,
        });
    }
    Ok(made)
}

pub fn run(path: &str, folder: &str, other: Option<&str>) -> Result<bool, String> {
    let station = &json::parse(&open(path)?)?;
    let device = match other {
        Some(device) => device,
        None => text(station, "device")?,
    };
    let device = &json::parse(&open(device)?)?;
    let facts = facts::read(&open(&format!("chips/{}.json", text(station, "chip")?))?)?;
    let base = facts.memories.first().map_or(0, |memory| memory.bases[0]);
    let symbols = &json::parse(&open(&format!("{}/symbols.json", folder))?)?;
    let image = std::fs::read(format!("{}/firmware.bin", folder)).map_err(|_| String::from("can't read firmware.bin"))?;
    let reference = figure(device, "sense", "reference")?;
    let crystal = Crystal {
        hertz: figure(device, "chip", "crystal")? as u64,
        starts: figure(device, "chip", "crystal_starts")?,
    };
    let waves = waves(station, reference)?;
    let mut chip = Chip::on(facts, Board { crystal: Some(crystal), reference });
    if !chip.program(base, &image) {
        return Err(String::from("the program doesn't fit"));
    }
    chip.power_up();

    let seconds = number(station, "seconds")?;
    let apart = number(station, "inputs_change_every")?;
    let tick = number(station, "tick_exception")? as u32;
    let lamp = Pin::named(text(station, "lamp")?).ok_or_else(|| String::from("the lamp is at no pin"))?;
    let (mut lit, mut rises, mut at) = (false, 0, 0.0);
    while at < seconds && chip.halt.is_none() {
        for wave in waves.iter() {
            let volts = wave.level + wave.swing * (std::f64::consts::TAU * wave.hertz * at + wave.turn).sin();
            chip.drive(wave.pin, Source { volts, ohms: wave.ohms, farads: wave.farads });
        }
        at += apart;
        chip.run_until(at);
        let now = chip.level(lamp);
        rises += (now && !lit) as u32;
        lit = now;
    }

    let word = |name: &str| match symbols.get(name) {
        Some(Json::Number(at)) => at.parse().ok().and_then(|at| chip.peek(at, 4)),
        _ => None,
    };
    let held = word(text(station, "word")?);
    let (ticks, restarts) = (chip.taken(tick) as f64, chip.starts.len() - 1);
    let (fault, hard) = chip.faults();
    let bites = chip.starts.iter().filter(|start| matches!(start.1, Cause::Part(_))).count();
    let mut wrong = Vec::new();
    if let Some(why) = chip.halt.as_ref() {
        wrong.push(format!("the model stopped after {:.6} s: {}", chip.seconds(), why));
    }
    let most = number(station, "ticks_each_second")? * seconds;
    let least = most - number(station, "ticks_missing_at_most")?;
    if ticks < least || ticks > most {
        wrong.push(format!("{} control ticks in {} s, and not {}", ticks, seconds, most));
    }
    if restarts > 0 {
        wrong.push(format!("{} restarts, {} of them by a watchdog", restarts, bites));
    }
    if fault != 0 || hard != 0 {
        wrong.push(format!("a fault: {:#x}, {:#x}", fault, hard));
    }
    let wanted = number(station, "word_is")?;
    if held.map(|held| held as f64) != Some(wanted) {
        wrong.push(format!("{} is {:?}, and not {}", text(station, "word")?, held, wanted));
    }
    println!(
        "{}: {} control ticks in {} s, {} restarts, lamp rises {}, {} {:?}, faults {:#x} {:#x}, {} Hz at the end",
        if wrong.is_empty() { "PASS" } else { "FAIL" }, ticks, seconds, restarts, rises, text(station, "word")?,
        held, fault, hard, chip.hertz()
    );
    for line in wrong.iter() {
        println!("  fault: {}", line);
    }
    Ok(wrong.is_empty())
}
