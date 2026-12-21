//! Reads a chip's file, `chips/<id>.json`. Each figure in it is `[value, mark, source]`, as in the rest of the stack.

use crate::amplifier::AmplifierFacts;
use crate::board::Pin;
use crate::clocks::ClockFacts;
use crate::converter::{ConverterFacts, Input};
use crate::flash::FlashFacts;
use crate::nvic::Settings;
use crate::pins::PortFacts;
use crate::timer::TimerFacts;
use crate::watchdog::Slow;
use json::Json;

#[derive(Clone)]
pub struct Region {
    pub id: String,
    /// Every address at which it answers. The first is the one its maker uses.
    pub bases: Vec<u32>,
    pub size: u32,
    /// It keeps what it holds without power, and a program can't just store into it.
    pub fixed: bool,
}

#[derive(Clone)]
pub enum PartKind {
    Independent(Slow),
    Requests(Slow),
    Clocks(ClockFacts),
    Supply,
    Flash(FlashFacts),
    Port(PortFacts),
    Timer(TimerFacts),
    Converters(ConverterFacts),
    Amplifier(AmplifierFacts),
}

#[derive(Clone)]
pub struct PartFacts {
    pub id: String,
    pub kind: PartKind,
    pub base: u32,
    pub size: u32,
    pub interrupt: Option<u32>,
    /// The register of the clock controller, and the bit in it, that lets a clock through to this part.
    pub gate: Option<(u32, u32)>,
}

/// A timer's output at a pin: the pin, the number of the role that lends it, the timer's place among the parts, and
/// its channel from 0.
pub type Wire = (Pin, u32, usize, usize);

#[derive(Clone)]
pub struct Facts {
    pub id: String,
    pub processor: Settings,
    /// The processor's clock as it is after a reset.
    pub hertz: u64,
    pub bit_band: bool,
    pub memories: Vec<Region>,
    pub parts: Vec<PartFacts>,
    pub wires: Vec<Wire>,
}

/// The value of a figure, after a look at its mark and its source.
fn figure<'a>(of: &'a Json, key: &str, file: &Json) -> Result<&'a Json, String> {
    let Some(Json::List(three)) = of.get(key) else { return Err(format!("no figure '{}'", key)) };
    if three.len() != 3 {
        return Err(format!("'{}' is not a value, a mark and a source", key));
    }
    match &three[1] {
        Json::Text(mark) if mark == "K" || mark == "E" || mark == "?" => {}
        _ => return Err(format!("'{}' has no mark K, E or ?", key)),
    }
    match (&three[2], file.get("sources")) {
        (Json::Text(source), Some(sources)) if sources.get(source).is_some() => {}
        _ => return Err(format!("'{}' names no source of the file", key)),
    }
    Ok(&three[0])
}

fn digits(text: &str) -> Option<u64> {
    match text.strip_prefix("0x") {
        Some(rest) => u64::from_str_radix(rest, 16).ok(),
        None => text.parse().ok(),
    }
}

/// A whole number: as it stands, as text in base 16, or with a unit.
fn whole(value: &Json, key: &str) -> Result<u64, String> {
    let text = match value {
        Json::Number(text) => text,
        Json::Text(text) => text,
        _ => return Err(format!("'{}' is not a number", key)),
    };
    let mut words = text.split(' ');
    let first = words.next().unwrap_or("");
    let unit = match words.next() {
        None => 1,
        Some("KiB") => 1024,
        Some("MiB") => 1024 * 1024,
        Some("Hz") => 1,
        Some("kHz") => 1000,
        Some("MHz") => 1_000_000,
        Some("bits" | "clocks") => 1,
        Some(other) => return Err(format!("'{}' has the unit '{}', which this reader doesn't know", key, other)),
    };
    // A number with a point is as good as a whole one, if its unit makes it whole.
    let number = match first.split_once('.') {
        None => digits(first).and_then(|number| number.checked_mul(unit)),
        Some((before, after)) => {
            let parts = 10u64.pow(after.len().min(9) as u32);
            match (digits(before), digits(after)) {
                (Some(whole), Some(rest)) if unit % parts == 0 => Some(whole * unit + rest * (unit / parts)),
                _ => None,
            }
        }
    };
    match number {
        Some(number) if words.next().is_none() => Ok(number),
        _ => Err(format!("'{}' is not a number: '{}'", key, text)),
    }
}

fn number(of: &Json, key: &str, file: &Json) -> Result<u32, String> {
    let value = whole(figure(of, key, file)?, key)?;
    u32::try_from(value).map_err(|_| format!("'{}' doesn't fit in 32 bits", key))
}

fn yes(of: &Json, key: &str, file: &Json) -> Result<bool, String> {
    match figure(of, key, file)? {
        Json::Bool(value) => Ok(*value),
        _ => Err(format!("'{}' is not true or false", key)),
    }
}

/// A number, or null for a thing that the chip doesn't have.
fn maybe(of: &Json, key: &str, file: &Json) -> Result<Option<u32>, String> {
    match figure(of, key, file)? {
        Json::Null => Ok(None),
        _ => Ok(Some(number(of, key, file)?)),
    }
}

fn name(of: &Json, key: &str) -> Result<String, String> {
    match of.get(key) {
        Some(Json::Text(text)) => Ok(text.clone()),
        _ => Err(format!("no text '{}'", key)),
    }
}

fn list<'a>(of: &'a Json, key: &str) -> Result<&'a [Json], String> {
    match of.get(key) {
        Some(Json::List(items)) => Ok(items),
        _ => Err(format!("no list '{}'", key)),
    }
}

pub fn read(text: &str) -> Result<Facts, String> {
    let file = &json::parse(text)?;
    name(file, "about")?;
    let Some(core) = file.get("processor") else { return Err(String::from("no 'processor'")) };
    if name(core, "kind")? != "cortex-m4" {
        return Err(String::from("this crate only has a cortex-m4"));
    }
    let processor = Settings {
        interrupts: number(core, "interrupts", file)?,
        priority_bits: number(core, "priority_bits", file)?,
        cpuid: number(core, "cpuid", file)?,
        mpu_regions: number(core, "mpu_regions", file)?,
        floating_point: yes(core, "floating_point", file)?,
        calibration: number(core, "tick_calibration", file)?,
        reference_divider: maybe(core, "tick_reference_divider", file)?,
    };
    if processor.interrupts == 0 || processor.interrupts > 240 {
        return Err(String::from("a cortex-m4 has 1 to 240 interrupts"));
    }
    if processor.priority_bits < 3 || processor.priority_bits > 8 {
        return Err(String::from("a cortex-m4 has 3 to 8 bits of priority"));
    }
    let hertz = whole(figure(core, "clock_after_reset", file)?, "clock_after_reset")?;
    if hertz == 0 {
        return Err(String::from("the clock stands still"));
    }
    let mut memories = Vec::new();
    for item in list(file, "memories")? {
        let bases = match figure(item, "at", file)? {
            Json::List(places) => {
                let mut bases = Vec::new();
                for place in places.iter() {
                    bases.push(whole(place, "at")? as u32);
                }
                bases
            }
            _ => return Err(String::from("a memory's 'at' is not a list of addresses")),
        };
        let size = number(item, "size", file)?;
        if bases.is_empty() || size == 0 || size & 3 != 0 || bases.iter().any(|base| base & 3 != 0) {
            return Err(String::from("a memory has no address, or isn't made of whole words"));
        }
        let fixed = match name(item, "kind")?.as_str() {
            "flash" => true,
            "ram" => false,
            other => return Err(format!("no kind of memory '{}'", other)),
        };
        memories.push(Region { id: name(item, "id")?, bases, size, fixed });
    }
    let mut names = Vec::new();
    for item in list(file, "parts")? {
        names.push(name(item, "id")?);
    }
    let mut parts = Vec::new();
    for item in list(file, "parts")? {
        let gate = match item.get("gate") {
            None => None,
            Some(_) => match numbers(item, "gate", file)?[..] {
                [offset, bit] if bit < 32 => Some((offset as u32, bit as u32)),
                _ => return Err(String::from("a 'gate' is not a register's offset and a bit")),
            },
        };
        parts.push(PartFacts {
            id: name(item, "id")?,
            kind: kind(item, file, &names, &memories)?,
            base: number(item, "at", file)?,
            size: number(item, "size", file)?,
            interrupt: maybe(item, "interrupt", file)?,
            gate,
        });
    }
    let clocks = |part: &PartFacts| matches!(part.kind, PartKind::Clocks(_));
    if parts.iter().any(|part| part.gate.is_some()) && !parts.iter().any(clocks) {
        return Err(String::from("a part has a gate for its clock, and the file has no clock controller"));
    }
    for part in parts.iter() {
        if let PartKind::Clocks(clocks) = &part.kind {
            if clocks.inner != hertz {
                return Err(String::from("the inner oscillator isn't the clock after a reset"));
            }
        }
    }
    let mut wires = Vec::new();
    if file.get("wires").is_some() {
        for wire in items(file, "wires", file)? {
            let Json::List(four) = wire else { return Err(String::from("a wire is not a list")) };
            let [Json::Text(pin), role, Json::Text(timer), channel] = &four[..] else {
                return Err(String::from("a wire is not a pin, a role, a timer and a channel"));
            };
            let (role, channel) = (whole(role, "wires")?, whole(channel, "wires")?);
            if role > 15 || channel < 1 || channel > 4 {
                return Err(String::from("a wire has no such role or channel"));
            }
            wires.push((pin_named(pin)?, role as u32, place(&names, timer)?, channel as usize - 1));
        }
    }
    Ok(Facts { id: name(file, "id")?, processor, hertz, bit_band: yes(core, "bit_band", file)?, memories, parts, wires })
}

/// The list inside a figure.
fn items<'a>(of: &'a Json, key: &str, file: &Json) -> Result<&'a [Json], String> {
    match figure(of, key, file)? {
        Json::List(items) => Ok(items),
        _ => Err(format!("'{}' is not a list", key)),
    }
}

fn numbers(of: &Json, key: &str, file: &Json) -> Result<Vec<u64>, String> {
    items(of, key, file)?.iter().map(|item| whole(item, key)).collect()
}

/// A figure of so many numbers.
fn several<const N: usize>(of: &Json, key: &str, file: &Json) -> Result<[u64; N], String> {
    <[u64; N]>::try_from(numbers(of, key, file)?).map_err(|_| format!("'{}' is not {} numbers", key, N))
}

/// A time in seconds, or a capacitance in farads.
fn amount(of: &Json, key: &str, file: &Json) -> Result<f64, String> {
    let wrong = || format!("'{}' is not an amount with a unit", key);
    let Json::Text(text) = figure(of, key, file)? else { return Err(wrong()) };
    measure(text).ok_or_else(wrong)
}

/// Reads a text such as `20 us`.
pub fn measure(text: &str) -> Option<f64> {
    let (number, unit) = text.split_once(' ')?;
    let scale = match unit {
        "s" | "F" | "V" | "ohm" => 1.0,
        "kohm" => 1e3,
        "ms" | "mV" => 1e-3,
        "us" | "uF" => 1e-6,
        "ns" | "nF" => 1e-9,
        "pF" => 1e-12,
        _ => return None,
    };
    Some(number.parse::<f64>().ok()? * scale)
}

/// Where an id stands in a list.
fn place(ids: &[String], id: &str) -> Result<usize, String> {
    ids.iter().position(|one| one == id).ok_or_else(|| format!("nothing in the file has the id '{}'", id))
}

fn pin_named(text: &str) -> Result<Pin, String> {
    Pin::named(text).ok_or_else(|| format!("'{}' is not a pin", text))
}

/// A list of a number and a pin or part for each.
fn joined<'a>(rows: &'a Json, key: &str) -> Result<Vec<(u32, &'a str)>, String> {
    let wrong = || format!("'{}' is not made of pairs of a number and a name", key);
    let Json::List(rows) = rows else { return Err(wrong()) };
    let mut made = Vec::new();
    for row in rows.iter() {
        let Json::List(pair) = row else { return Err(wrong()) };
        let [number, Json::Text(to)] = &pair[..] else { return Err(wrong()) };
        made.push((whole(number, key)? as u32, to.as_str()));
    }
    Ok(made)
}

fn kind(item: &Json, file: &Json, names: &[String], memories: &[Region]) -> Result<PartKind, String> {
    let rate = |key: &str| whole(figure(item, key, file)?, key);
    let slow = || Ok::<Slow, String>(Slow { hertz: rate("clock")?, window: yes(item, "window", file)? });
    Ok(match name(item, "kind")?.as_str() {
        "st-independent-watchdog" => PartKind::Independent(slow()?),
        "nordic-watchdog" => PartKind::Requests(slow()?),
        "st-g4-clocks" => {
            let [least_feed, most_feed] = several::<2>(item, "loop_feed", file)?;
            let [least_swing, most_swing] = several::<2>(item, "loop_swing", file)?;
            PartKind::Clocks(ClockFacts {
                inner: rate("inner")?,
                locks: amount(item, "loop_locks", file)?,
                feed: (least_feed, most_feed),
                swing: (least_swing, most_swing),
            })
        }
        "st-g4-supply" => PartKind::Supply,
        "st-g4-flash" => {
            let ids: Vec<String> = memories.iter().map(|memory| memory.id.clone()).collect();
            let options = several::<4>(item, "options", file)?;
            PartKind::Flash(FlashFacts {
                main: place(&ids, &name(item, "main")?)?,
                once: place(&ids, &name(item, "once")?)?,
                page: number(item, "page", file)?.max(1),
                steps: several::<3>(item, "steps", file)?,
                most: several::<3>(item, "most", file)?,
                writes: amount(item, "writes", file)?,
                options: options.map(|option| option as u32),
            })
        }
        "st-port" => {
            let letter = Pin::named(&format!("P{}0", name(item, "letter")?));
            PartKind::Port(PortFacts {
                letter: letter.ok_or_else(|| String::from("a port has no letter"))?.letter,
                mode: number(item, "mode", file)?,
                speed: number(item, "speed", file)?,
                pull: number(item, "pull", file)?,
            })
        }
        "st-timer" => {
            let facts = TimerFacts {
                bus: number(item, "bus", file)?,
                channels: number(item, "channels", file)?,
                wide: yes(item, "wide", file)?,
                advanced: yes(item, "advanced", file)?,
                compare_interrupt: maybe(item, "compare_interrupt", file)?,
            };
            if facts.channels > 4 || facts.bus < 1 || facts.bus > 2 {
                return Err(String::from("a timer has 0 to 4 channels, and is on bus 1 or 2"));
            }
            PartKind::Timer(facts)
        }
        "st-g4-converters" => {
            let mut inputs = Vec::new();
            for rows in items(item, "inputs", file)? {
                let mut channels = Vec::new();
                for (channel, from) in joined(rows, "inputs")? {
                    let from = match Pin::named(from) {
                        Some(pin) => Input::Pin(pin),
                        None => Input::Amplifier(place(names, from)?),
                    };
                    channels.push((channel, from));
                }
                inputs.push(channels);
            }
            if inputs.is_empty() || inputs.len() > 2 {
                return Err(String::from("there are one or two converters in a block"));
            }
            let mut triggers = Vec::new();
            for (key, injected) in [("regular_triggers", false), ("injected_triggers", true)] {
                for (number, timer) in joined(figure(item, key, file)?, key)? {
                    triggers.push((injected, number, place(names, timer)?));
                }
            }
            let bits = number(item, "bits", file)?;
            if bits < 8 || bits > 16 {
                return Err(String::from("a converter has 8 to 16 bits"));
            }
            PartKind::Converters(ConverterFacts {
                inputs,
                triggers,
                bits,
                hold: amount(item, "hold", file)?,
                supply: amount(item, "supply", file)?,
                calibrates: rate("calibrates")?,
                readies: rate("readies")?,
                starts: rate("starts")?,
                most: rate("most")?,
            })
        }
        "st-g4-amplifier" => {
            let mut inputs = Vec::new();
            for (choice, pin) in joined(figure(item, "inputs", file)?, "inputs")? {
                inputs.push((choice, pin_named(pin)?));
            }
            PartKind::Amplifier(AmplifierFacts { inputs })
        }
        other => return Err(format!("no kind of part '{}'", other)),
    })
}
