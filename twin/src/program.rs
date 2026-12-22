//! Which pin of the chip does what, and what stands behind each pin that reads, from the design itself.
//!
//! The class file names the nets by what the program does with them (`classes/CLASS.json`, `program`), and the composer
//! writes that into the device file. The pin is where the net ends at the chip. What a reading comes through is every
//! resistor at that net, each followed through the nets that the design calls divided, and the capacitors there.

use chip::{Board, Pad};
use device::amount::{read, si};
use device::Device;
use json::Json;
use units::Quantity;

/// The thermistor in a box at 50 degrees, in ohms.
pub const WARM: f64 = 4160.0;

/// The name that the class gives, such as `program.drives.stop`.
fn said<'a>(device: &'a Device, path: &str) -> Result<&'a str, String> {
    if !device.has("program") {
        return Err(String::from("the device file names no program, so nothing says which pin of its chip does what (classes/CLASS.json, program)"));
    }
    device.text(path)
}

fn names<const N: usize>(device: &Device, path: &str) -> Result<[String; N], String> {
    let mut all = Vec::new();
    said(device, "program.chip")?;
    for name in device.list(path)? {
        match name {
            Json::Text(name) => all.push(name.clone()),
            _ => return Err(format!("{} holds something that is no name", path)),
        }
    }
    let count = all.len();
    all.try_into().map_err(|_| format!("{} names {} nets, and the rig has {}", path, count, N))
}

/// The pin of the chip that a net ends at.
pub fn pin_of(device: &Device, net: &str) -> Result<Pad, String> {
    let chip = said(device, "program.chip")?;
    for (name, on) in device.fields(&format!("parts.{}.pins", chip))? {
        if let Json::Text(text) = on {
            if text.as_str() == net && name.len() >= 3 && name.starts_with('P') {
                let port = match &name[1..2] {
                    "A" => 0,
                    "B" => 1,
                    _ => continue,
                };
                if let Ok(number) = name[2..].parse::<u32>() {
                    return Ok((port, number));
                }
            }
        }
    }
    Err(format!("no pin of the chip {} is on the net {}", chip, net))
}

/// The net that the program reads something on: `line`, `neutral`, `panel`, `current`, `link` or `heat`.
pub fn read_net<'a>(device: &'a Device, what: &str) -> Result<&'a str, String> {
    said(device, &format!("program.reads.{}", what))
}

/// The pins that the program drives.
pub fn board(device: &Device) -> Result<Board, String> {
    let at = |net: &String| pin_of(device, net);
    let [first, second] = names(device, "program.drives.switches")?;
    let [a_high, a_low, b_high, b_low] = names(device, "program.drives.legs")?;
    let [line, neutral] = names(device, "program.drives.relays")?;
    let board = Board {
        stop: pin_of(device, said(device, "program.drives.stop")?)?,
        switches: [at(&first)?, at(&second)?],
        legs: [at(&a_high)?, at(&a_low)?, at(&b_high)?, at(&b_low)?],
        relays: [at(&line)?, at(&neutral)?],
        lamp: pin_of(device, said(device, "program.drives.lamp")?)?,
    };
    if board.switches != [(0, 8), (0, 9)] {
        return Err(String::from("the firmware needs the two switches at PA8 and PA9, where the timers are"));
    }
    Ok(board)
}

fn ohms(part: &Json) -> Result<Option<f64>, String> {
    match part.get("ohms") {
        Some(Json::Text(text)) => Ok(Some(si(read(text, Quantity::Resistance)?, Quantity::Resistance))),
        _ => Ok(None),
    }
}

fn ends(part: &Json) -> Option<(&str, &str)> {
    match part.get("pins") {
        Some(Json::Object(pins)) if pins.len() == 2 => match (&pins[0].1, &pins[1].1) {
            (Json::Text(one), Json::Text(other)) => Some((one.as_str(), other.as_str())),
            _ => None,
        },
        _ => None,
    }
}

fn divided(device: &Device, net: &str) -> Result<bool, String> {
    for one in device.list("nets")? {
        if let (Some(Json::Text(name)), Some(Json::Text(kind))) = (one.get("name"), one.get("kind")) {
            if name.as_str() == net {
                return Ok(kind.as_str() == "divided");
            }
        }
    }
    Ok(false)
}

/// Each way out of a net through resistors: the first resistor's name, and the sum up to a net that isn't divided.
fn ways(device: &Device, net: &str) -> Result<Vec<(String, f64)>, String> {
    let mut all = Vec::new();
    for (name, part) in device.fields("parts")? {
        let (Some(first), Some((one, other))) = (ohms(part)?, ends(part)) else {
            continue;
        };
        if one != net && other != net {
            continue;
        }
        let (mut sum, mut used) = (first, vec![name.as_str()]);
        let mut here = if one == net { other } else { one };
        while divided(device, here)? {
            let mut next = None;
            for (name, part) in device.fields("parts")? {
                if let (Some(more), Some((one, other)), false) = (ohms(part)?, ends(part), used.contains(&name.as_str())) {
                    if one == here || other == here {
                        if next.is_some() {
                            return Err(format!("the net {} is divided more than once, and the twin follows one way", here));
                        }
                        next = Some((name.as_str(), more, if one == here { other } else { one }));
                    }
                }
            }
            let Some((name, more, far)) = next else {
                return Err(format!("the net {} leads nowhere", here));
            };
            sum += more;
            used.push(name);
            here = far;
        }
        all.push((name.clone(), sum));
    }
    Ok(all)
}

/// The resistor that the thermistor stands against.
pub fn above_heat(device: &Device) -> Result<f64, String> {
    let net = read_net(device, "heat")?;
    let ways = ways(device, net)?;
    match ways.as_slice() {
        [(_, ohms)] => Ok(*ohms),
        _ => Err(format!("{} resistors are at the net {}, and the twin knows one beside a thermistor", ways.len(), net)),
    }
}

/// The pins of port A that read the line, the neutral, the panel, the link, the current and the heat, in that order.
pub fn reads(device: &Device) -> Result<[usize; 6], String> {
    let mut all = [0; 6];
    for (k, what) in ["line", "neutral", "panel", "link", "current", "heat"].iter().enumerate() {
        let net = read_net(device, what)?;
        let (port, pin) = pin_of(device, net)?;
        if port != 0 || pin > 7 {
            return Err(format!("the model of the chip reads at PA0 to PA7, and {} is elsewhere", net));
        }
        all[k] = pin as usize;
    }
    Ok(all)
}

/// The resistance and the capacitance behind each pin of port A that reads, from the parts of the schematic.
pub fn sources(device: &Device) -> Result<[(f64, f64); 8], String> {
    let mut all = [(0.0, 0.0); 8];
    for (what, pin) in ["line", "neutral", "panel", "link", "current", "heat"].iter().zip(reads(device)?) {
        let net = read_net(device, what)?;
        let mut whole = if *what == "heat" { Some(WARM) } else { None };
        for (_, ohms) in ways(device, net)? {
            whole = Some(match whole {
                Some(so_far) => so_far * ohms / (so_far + ohms),
                None => ohms,
            });
        }
        let mut farads = 0.0;
        for (_, part) in device.fields("parts")? {
            if let (Some(Json::Text(value)), Some((one, other)), None) = (part.get("value"), ends(part), ohms(part)?) {
                if one == net || other == net {
                    if let Ok(value) = read(value, Quantity::Capacitance) {
                        farads += si(value, Quantity::Capacitance);
                    }
                }
            }
        }
        match whole {
            Some(ohms) if farads > 0.0 => all[pin] = (ohms, farads),
            _ => return Err(format!("nothing says what stands behind the net {}: it needs a resistor and a capacitor", net)),
        }
    }
    Ok(all)
}
