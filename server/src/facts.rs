//! What is true of a board, in a few words with numbers.

use crate::api::{kind_name, role_name, try_release, try_schematic, Admitted, Sound};
use crate::design::{Design, Shape};
use crate::json::{object, text, Json};
use crate::schematic::{check_voltages, Reach};
use crate::units::{amps, millimetres, volts};
use board::{limits, width_for, Released};

/// What an agent has to do next.
pub fn open(design: &Design, admitted: Admitted) -> String {
    let mut waiting = String::new();
    let mut count = 0;
    for part in &design.parts {
        if part.place.is_none() {
            if count > 0 {
                waiting.push_str(", ");
            }
            waiting.push_str(&part.name);
            count += 1;
        }
    }
    if count > 0 {
        return match try_schematic(design) {
            Ok(_) => format!("The schematic passes. Still open: place {}.", waiting),
            Err(fault) => format!("Still open: {}. Not placed: {}.", fault, waiting),
        };
    }
    if count == 0 && design.parts.len() == 0 {
        return String::from("Still open: the schematic has no parts.");
    }
    match try_release(design, admitted) {
        Ok(_) => String::from("Every check passes, so the board can be released."),
        Err(fault) => format!("Still open: {}.", fault),
    }
}

fn narrowest(design: &Design, net: usize) -> Option<i64> {
    let mut least = None;
    for copper in &design.copper {
        if design.net_of(&copper.on) == Some(net) {
            let width = match &copper.shape {
                Shape::Plate { x0, y0, x1, y1, .. } => {
                    let (w, h) = (*x1 - *x0, *y1 - *y0);
                    if w < h { w } else { h }
                }
                Shape::Track { width, .. } => *width,
                Shape::Via { size, .. } => *size,
            };
            least = match least {
                Some(old) if old <= width => Some(old),
                _ => Some(width),
            };
        }
    }
    least
}

/// The facts of a released board. Each net that a fuse feeds gets a line.
pub fn released(design: &Design, released: &Released, sound: &Sound) -> String {
    let flat = released.flat();
    let mut out = format!(
        "Every check passes: {} pins on {} nets, {} of them compared with their voltage limits, {} pieces of copper.",
        sound.wired.wiring().terminals.len(),
        design.nets.len(),
        sound.voltages.checked,
        design.copper.len()
    );
    let found = match limits(flat) {
        Ok(found) => found,
        Err(_) => Vec::new(),
    };
    let mut net = 0;
    while net < design.nets.len() && net < found.len() {
        if found[net] > 0 {
            let needs = match width_for(found[net]) {
                Some(width) => millimetres(width as i64),
                None => String::from("?"),
            };
            let has = match narrowest(design, net) {
                Some(width) => format!("{} mm", millimetres(width)),
                None => String::from("only pads"),
            };
            out.push_str(&format!(
                "\n{} ({}): its fuses let {} A through, so it needs {} mm of 2 oz copper, narrowest {}.",
                design.nets[net].name,
                kind_name(design.nets[net].kind),
                amps(found[net] as i64),
                needs,
                has
            ));
        }
        net += 1;
    }
    out
}

fn corners(x0: i64, y0: i64, x1: i64, y1: i64) -> Json {
    let mut all = Vec::new();
    for value in [x0, y0, x1, y1] {
        all.push(Json::Number(millimetres(value)));
    }
    Json::List(all)
}

fn box_of(rect: &board::Rect) -> Json {
    corners(rect.x0 as i64, rect.y0 as i64, rect.x1 as i64, rect.y1 as i64)
}

/// The pads and pieces of copper, as the very shapes that the proved crate checks. `part` or `net` picks some.
pub fn copper(design: &Design, args: &Json) -> Result<String, String> {
    let (flat, names) = design.flat()?;
    let part = match args.get("part") {
        Some(Json::Text(name)) => {
            let _ = design.part(name)?;
            Some(format!("pad {}.", name))
        }
        _ => None,
    };
    let net = match args.get("net") {
        Some(Json::Text(name)) => Some(design.net(name)?),
        _ => None,
    };
    let mut out = String::from(
        "`box` is x0, y0, x1, y1. Every point of the copper is within `radius` of `core`, and it covers `inner`. \
         Where there is a `slant`, that is the least and the greatest x + y, and then x - y, of those points of `core`.",
    );
    let mut i = 0;
    while i < flat.items.len() {
        let item = &flat.items[i];
        let wanted = match &part {
            Some(start) => names.items[i].starts_with(start.as_str()),
            None => true,
        };
        let wanted = wanted && match net {
            Some(net) => net == item.net,
            None => true,
        };
        if wanted {
            let (core, radius) = (&item.core, item.radius as i64);
            let whole = corners(
                core.x0 as i64 - radius,
                core.y0 as i64 - radius,
                core.x1 as i64 + radius,
                core.y1 as i64 + radius,
            );
            out.push('\n');
            let mut row = vec![
                ("item", text(&names.items[i])),
                ("net", text(&names.nets[item.net])),
                ("front", Json::Bool(item.front)),
                ("back", Json::Bool(item.back)),
                ("box", whole),
                ("core", box_of(core)),
                ("radius", Json::Number(millimetres(radius))),
                ("inner", box_of(&item.inner)),
            ];
            let (p0, p1) = (item.slant.p0 as i64, item.slant.p1 as i64);
            let (q0, q1) = (item.slant.q0 as i64 - 1_000_000_000, item.slant.q1 as i64 - 1_000_000_000);
            if p0 == p1 || q0 == q1 {
                row.push(("slant", corners(p0, p1, q0, q1)));
            }
            object(row).write(&mut out);
        }
        i += 1;
    }
    Ok(out)
}

fn reach(reach: &Option<Reach>) -> String {
    match reach {
        Some(reach) => format!(
            "{} to {} V, {} ({})",
            volts(reach.low),
            volts(reach.high),
            if reach.free { "proved from its resistors" } else { "taken as given" },
            reach.why
        ),
        None => String::from("not known"),
    }
}

/// What voltages each net can have, and where each figure comes from.
pub fn voltages(design: &Design) -> Result<String, String> {
    let found = check_voltages(design)?;
    let mut out = format!(
        "{} pins are within their limits, and {} pins with limits are on nets whose voltage isn't known.",
        found.checked,
        found.unknown.len()
    );
    let mut net = 0;
    while net < design.nets.len() {
        out.push_str(&format!("\n{}: {}", design.nets[net].name, reach(&found.nets[net])));
        net += 1;
    }
    for (part, pin) in &found.unknown {
        out.push_str(&format!("\nNot compared: {}", design.pin_name(*part, *pin)));
    }
    Ok(out)
}

/// A device as an agent reads it before it connects one.
pub fn device(design: &Design, args: &Json) -> Result<String, String> {
    let name = match args.get("name") {
        Some(Json::Text(name)) => name,
        _ => return Err(String::from("name is missing")),
    };
    let device = &design.devices[design.device(name)?];
    let mut out = format!("{}: {} pins. Pinout from: {}", device.name, device.pins.len(), device.source);
    for pin in &device.pins {
        let side = &device.sides[pin.side];
        out.push_str(&format!("\n{} {} is {}", pin.number, pin.name, role_name(pin.role)));
        if device.sides.len() > 1 {
            out.push_str(&format!(" on side {}", side.name));
        }
        if let Some(least) = pin.least {
            out.push_str(&format!(", from {} V", volts(least)));
        }
        if let Some(most) = pin.most {
            out.push_str(&format!(", up to {} V", volts(most)));
        }
    }
    Ok(out)
}
