//! Reads a chip's file, `chips/<id>.json`. Each figure in it is `[value, mark, source]`, as in the rest of the stack.

use crate::nvic::Settings;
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

#[derive(Clone, Copy)]
pub enum PartKind {
    Independent(Slow),
    Requests(Slow),
}

#[derive(Clone)]
pub struct PartFacts {
    pub id: String,
    pub kind: PartKind,
    pub base: u32,
    pub size: u32,
    pub interrupt: Option<u32>,
}

#[derive(Clone)]
pub struct Facts {
    pub id: String,
    pub processor: Settings,
    /// The processor's clock as it is after a reset.
    pub hertz: u64,
    pub bit_band: bool,
    pub memories: Vec<Region>,
    pub parts: Vec<PartFacts>,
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
    let number = words.next().and_then(digits);
    let unit = match words.next() {
        None => 1,
        Some("KiB") => 1024,
        Some("MiB") => 1024 * 1024,
        Some("Hz") => 1,
        Some("kHz") => 1000,
        Some("MHz") => 1_000_000,
        Some("bits") => 1,
        Some(other) => return Err(format!("'{}' has the unit '{}', which this reader doesn't know", key, other)),
    };
    match number {
        Some(number) if words.next().is_none() => Ok(number * unit),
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
    let mut parts = Vec::new();
    for item in list(file, "parts")? {
        let slow = Slow {
            hertz: whole(figure(item, "clock", file)?, "clock")?,
            window: yes(item, "window", file)?,
        };
        let kind = match name(item, "kind")?.as_str() {
            "st-independent-watchdog" => PartKind::Independent(slow),
            "nordic-watchdog" => PartKind::Requests(slow),
            other => return Err(format!("no kind of part '{}'", other)),
        };
        parts.push(PartFacts {
            id: name(item, "id")?,
            kind,
            base: number(item, "at", file)?,
            size: number(item, "size", file)?,
            interrupt: maybe(item, "interrupt", file)?,
        });
    }
    Ok(Facts { id: name(file, "id")?, processor, hertz, bit_band: yes(core, "bit_band", file)?, memories, parts })
}
