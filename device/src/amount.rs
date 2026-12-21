//! An amount as a person writes it, "5.4 uH", and as every station counts it, in whole steps of the shared list.
//!
//! The exact part of the work is in the proved `units` crate. Here the text is read. An amount that isn't a whole number
//! of steps is refused, and so is one whose unit isn't made of what the quantity is made of.

use units::{made_of, same_kind, whole, Made, Quantity};

pub const ALL: [Quantity; 27] = [
    Quantity::Length, Quantity::Area, Quantity::Volume, Quantity::Mass, Quantity::Time, Quantity::Frequency,
    Quantity::Voltage, Quantity::Current, Quantity::Resistance, Quantity::Capacitance, Quantity::Inductance,
    Quantity::Power, Quantity::Energy, Quantity::Temperature, Quantity::Warming, Quantity::ThermalResistance,
    Quantity::HeatCapacity, Quantity::SpecificHeat, Quantity::Conductivity, Quantity::Density, Quantity::Force,
    Quantity::Pressure, Quantity::Sunlight, Quantity::Share, Quantity::Count, Quantity::Charge,
    Quantity::Field,
];

pub fn name(quantity: Quantity) -> &'static str {
    match quantity {
        Quantity::Length => "length",
        Quantity::Area => "area",
        Quantity::Volume => "volume",
        Quantity::Mass => "mass",
        Quantity::Time => "time",
        Quantity::Frequency => "frequency",
        Quantity::Voltage => "voltage",
        Quantity::Current => "current",
        Quantity::Resistance => "resistance",
        Quantity::Capacitance => "capacitance",
        Quantity::Inductance => "inductance",
        Quantity::Power => "power",
        Quantity::Energy => "energy",
        Quantity::Temperature => "temperature",
        Quantity::Warming => "temperature difference",
        Quantity::ThermalResistance => "thermal resistance",
        Quantity::HeatCapacity => "heat capacity",
        Quantity::SpecificHeat => "specific heat",
        Quantity::Conductivity => "heat conductivity",
        Quantity::Density => "density",
        Quantity::Force => "force",
        Quantity::Pressure => "pressure",
        Quantity::Sunlight => "sunlight",
        Quantity::Share => "share",
        Quantity::Count => "count",
        Quantity::Charge => "charge",
        Quantity::Field => "magnetic field",
    }
}

/// The step that each station counts in.
pub fn step(quantity: Quantity) -> &'static str {
    match quantity {
        Quantity::Length => "nm",
        Quantity::Area => "nm2",
        Quantity::Volume => "mm3",
        Quantity::Mass => "mg",
        Quantity::Time => "ns",
        Quantity::Frequency => "uHz",
        Quantity::Voltage => "uV",
        Quantity::Current => "uA",
        Quantity::Resistance => "uohm",
        Quantity::Capacitance => "fF",
        Quantity::Inductance => "pH",
        Quantity::Power => "uW",
        Quantity::Energy => "uJ",
        Quantity::Temperature => "uK",
        Quantity::Warming => "uK",
        Quantity::ThermalResistance => "mK/W",
        Quantity::HeatCapacity => "uJ/K",
        Quantity::SpecificHeat => "mJ/(kg K)",
        Quantity::Conductivity => "uW/(m K)",
        Quantity::Density => "g/m3",
        Quantity::Force => "mN",
        Quantity::Pressure => "Pa",
        Quantity::Sunlight => "mW/m2",
        Quantity::Share => "ppm",
        Quantity::Count => "steps",
        Quantity::Charge => "nC",
        Quantity::Field => "uT",
    }
}

/// A unit as it is written: what it is made of, and its power of ten. `per` is the quantity that its name belongs to.
struct Written {
    of: Made,
    power: i32,
}

fn unit(of: Quantity, power: i32) -> Option<Written> {
    Some(Written { of: made_of(of), power })
}

/// The units that take no prefix here, because the prefix would belong to a part of them.
fn whole_unit(symbol: &str, for_what: Quantity) -> Option<Written> {
    match symbol {
        "nm2" => unit(Quantity::Area, -18),
        "mm2" => unit(Quantity::Area, -6),
        "cm2" => unit(Quantity::Area, -4),
        "m2" => unit(Quantity::Area, 0),
        "mm3" => unit(Quantity::Volume, -9),
        "cm3" => unit(Quantity::Volume, -6),
        "m3" => unit(Quantity::Volume, 0),
        "cm" => unit(Quantity::Length, -2),
        "kg" => unit(Quantity::Mass, 0),
        "g" => unit(Quantity::Mass, -3),
        "mg" => unit(Quantity::Mass, -6),
        "%" => unit(Quantity::Share, -2),
        "ppm" => unit(Quantity::Share, -6),
        // A count says what it counts, and that is for the reader alone.
        "steps" | "turns" | "cycles" | "pieces" | "bits" | "bytes" | "readings" | "half-cycles" => match for_what {
            Quantity::Count => unit(Quantity::Count, 0),
            _ => None,
        },
        "K/W" => unit(Quantity::ThermalResistance, 0),
        "mK/W" => unit(Quantity::ThermalResistance, -3),
        "J/K" => unit(Quantity::HeatCapacity, 0),
        "uJ/K" => unit(Quantity::HeatCapacity, -6),
        "J/(kg K)" => unit(Quantity::SpecificHeat, 0),
        "mJ/(kg K)" => unit(Quantity::SpecificHeat, -3),
        "W/(m K)" => unit(Quantity::Conductivity, 0),
        "uW/(m K)" => unit(Quantity::Conductivity, -6),
        "kg/m3" => unit(Quantity::Density, 0),
        "g/cm3" => unit(Quantity::Density, 3),
        "g/m3" => unit(Quantity::Density, -3),
        "W/m2" => unit(Quantity::Sunlight, 0),
        "mW/m2" => unit(Quantity::Sunlight, -3),
        _ => None,
    }
}

fn base_unit(symbol: &str) -> Option<Written> {
    match symbol {
        "m" => unit(Quantity::Length, 0),
        "s" => unit(Quantity::Time, 0),
        "Hz" => unit(Quantity::Frequency, 0),
        "V" => unit(Quantity::Voltage, 0),
        "A" => unit(Quantity::Current, 0),
        "ohm" => unit(Quantity::Resistance, 0),
        "F" => unit(Quantity::Capacitance, 0),
        "H" => unit(Quantity::Inductance, 0),
        "W" => unit(Quantity::Power, 0),
        "J" => unit(Quantity::Energy, 0),
        "K" => unit(Quantity::Warming, 0),
        "N" => unit(Quantity::Force, 0),
        "Pa" => unit(Quantity::Pressure, 0),
        "C" => unit(Quantity::Charge, 0),
        "T" => unit(Quantity::Field, 0),
        _ => None,
    }
}

fn prefix(letter: &str) -> Option<i32> {
    match letter {
        "f" => Some(-15),
        "p" => Some(-12),
        "n" => Some(-9),
        "u" => Some(-6),
        "m" => Some(-3),
        "k" => Some(3),
        "M" => Some(6),
        _ => None,
    }
}

fn read_unit(symbol: &str, for_what: Quantity) -> Option<Written> {
    if let Some(found) = whole_unit(symbol, for_what) {
        return Some(found);
    }
    if let Some(found) = base_unit(symbol) {
        return Some(found);
    }
    if symbol.len() < 2 || !symbol.is_char_boundary(1) {
        return None;
    }
    let power = prefix(&symbol[..1])?;
    let base = base_unit(&symbol[1..])?;
    Some(Written { of: base.of, power: base.power + power })
}

/// The number's digits as a whole number, and how many of them stand after the point.
fn digits(text: &str) -> Option<(bool, u64, i32)> {
    let bytes = text.as_bytes();
    let negative = bytes.len() > 0 && bytes[0] == b'-';
    let mut i = if negative { 1 } else { 0 };
    let (mut value, mut places, mut seen, mut pointed): (u64, i32, usize, bool) = (0, 0, 0, false);
    while i < bytes.len() {
        if bytes[i] == b'.' && !pointed && seen > 0 {
            pointed = true;
        } else if bytes[i].is_ascii_digit() && seen < 18 {
            value = value * 10 + (bytes[i] - b'0') as u64;
            seen += 1;
            if pointed {
                places += 1;
            }
        } else {
            return None;
        }
        i += 1;
    }
    if seen == 0 || bytes[bytes.len() - 1] == b'.' {
        return None;
    }
    Some((negative, value, places))
}

/// 0 degrees Celsius, in millionths of a kelvin.
const ICE: i64 = 273_150_000;

/// Reads an amount in whole steps of the quantity, or says why there is none.
pub fn read(text: &str, quantity: Quantity) -> Result<i64, String> {
    let (number, symbol) = match text.find(' ') {
        Some(at) => (&text[..at], &text[at + 1..]),
        None => return Err(format!("{:?} has no unit", text)),
    };
    let (negative, value, places) = match digits(number) {
        Some(found) => found,
        None => return Err(format!("{:?} isn't a plain decimal number and a unit", text)),
    };
    let celsius = symbol == "degC";
    let written = if celsius {
        match quantity {
            Quantity::Temperature => Written { of: made_of(Quantity::Temperature), power: 0 },
            _ => return Err(format!("{:?} is a temperature, and a {} belongs here", text, name(quantity))),
        }
    } else {
        match read_unit(symbol, quantity) {
            Some(written) => written,
            None => return Err(format!("{:?}: the unit {:?} isn't in the list for a {}", text, symbol, name(quantity))),
        }
    };
    let of = made_of(quantity);
    if !same_kind(written.of, of) {
        return Err(format!("{:?} is no {}", text, name(quantity)));
    }
    let shift = written.power - places - (of.step as i32 - 24);
    let (up, down) = if shift < 0 { (0, -shift) } else { (shift, 0) };
    let steps = match whole(value, up as u32, down as u32) {
        Some(steps) if steps < 9_000_000_000_000_000_000 => steps as i64,
        _ => return Err(format!("{:?} isn't a whole number of {} that fits", text, step(quantity))),
    };
    let steps = if negative { -steps } else { steps };
    if celsius {
        let above = steps + ICE;
        if above < 0 {
            return Err(format!("{:?} is below absolute zero", text));
        }
        return Ok(above);
    }
    Ok(steps)
}

/// The value in SI units, for a simulator. This is the one place where an amount becomes a float.
pub fn si(steps: i64, quantity: Quantity) -> f64 {
    let power = made_of(quantity).step as i32 - 24;
    let mut scale: f64 = 1.0;
    let mut k = 0;
    while k < (if power < 0 { -power } else { power }) {
        scale *= 10.0;
        k += 1;
    }
    if power < 0 { steps as f64 / scale } else { steps as f64 * scale }
}

/// A simulator's answer back in whole steps, to the nearest one. It is refused if it is no number or doesn't fit.
pub fn steps(value: f64, quantity: Quantity) -> Option<i64> {
    let one = si(1, quantity);
    let scaled = value / one;
    if !(scaled > -9.0e18 && scaled < 9.0e18) {
        return None;
    }
    Some(if scaled < 0.0 { (scaled - 0.5) as i64 } else { (scaled + 0.5) as i64 })
}

/// An amount for a person, with a prefix that suits it.
pub fn show(steps: i64, quantity: Quantity) -> String {
    let value = si(steps, quantity);
    match quantity {
        Quantity::Temperature => return format!("{} degC", round(value - 273.15, 1)),
        Quantity::Share => return format!("{} %", round(value * 100.0, 3)),
        Quantity::Count => return format!("{}", steps),
        _ => {}
    }
    let base = match quantity {
        Quantity::Length => "m",
        Quantity::Time => "s",
        Quantity::Frequency => "Hz",
        Quantity::Voltage => "V",
        Quantity::Current => "A",
        Quantity::Resistance => "ohm",
        Quantity::Capacitance => "F",
        Quantity::Inductance => "H",
        Quantity::Power => "W",
        Quantity::Energy => "J",
        Quantity::Force => "N",
        Quantity::Pressure => "Pa",
        Quantity::Charge => "C",
        Quantity::Field => "T",
        Quantity::Warming => return format!("{} K", round(value, 2)),
        _ => return format!("{} {}", steps, step(quantity)),
    };
    let size = if value < 0.0 { -value } else { value };
    let table: [(f64, &str); 8] = [
        (1.0e6, "M"), (1.0e3, "k"), (1.0, ""), (1.0e-3, "m"), (1.0e-6, "u"), (1.0e-9, "n"), (1.0e-12, "p"), (1.0e-15, "f"),
    ];
    for (scale, letter) in table {
        if size >= scale {
            return format!("{} {}{}", round(value / scale, 3), letter, base);
        }
    }
    format!("0 {}", base)
}

/// A float as a decimal with at most `places` places and no needless zeros.
pub fn round(value: f64, places: u32) -> String {
    let mut scale: i64 = 1;
    let mut k = 0;
    while k < places {
        scale *= 10;
        k += 1;
    }
    let size = if value < 0.0 { -value } else { value };
    if !(size < 9.0e15 / scale as f64) {
        return format!("{:?}", value);
    }
    let whole = (size * scale as f64 + 0.5) as i64;
    let mut text = String::new();
    if value < 0.0 && whole > 0 {
        text.push('-');
    }
    text.push_str(&format!("{}", whole / scale));
    let mut rest = whole % scale;
    if rest > 0 {
        text.push('.');
        while rest > 0 {
            scale /= 10;
            text.push((b'0' + (rest / scale) as u8) as char);
            rest %= scale;
        }
    }
    text
}
