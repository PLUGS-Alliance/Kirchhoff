//! The only way to change a board. Each edit is tried on a copy, and the copy is kept only if the proved crate admits it.

use crate::design::{
    is_battery,
    explain, Copper, Design, Device, DevicePin, Footprint, Held, Names, Net, Pad, Part, Path, Place, Shape, Side, LEAST_VOLTS,
    MOST_VOLTS,
};
use json::Json;
use crate::schematic::{check_batteries, check_voltages, check_wiring, Voltages};
use crate::units::{amps as to_amps, amps, decimal, millimetres, ohms, volts};
use board::{needs_fuse, admit, new_ones_fit, release, Draft, Kind, Released};
use circuit::{Role, Wired};

/// What an edit's arguments are, with errors that name the field.
struct Args<'a> {
    json: &'a Json,
}

const MOST_ITEMS: usize = 20000;

impl<'a> Args<'a> {
    fn text(&self, key: &str) -> Result<&'a str, String> {
        match self.json.get(key) {
            Some(Json::Text(text)) => Ok(text.as_str()),
            Some(_) => Err(format!("{} has to be a text", key)),
            None => Err(format!("{} is missing", key)),
        }
    }

    /// A name that is safe in every file that we write.
    fn name(&self, key: &str) -> Result<String, String> {
        let text = self.text(key)?;
        check_name(text)?;
        Ok(String::from(text))
    }

    /// A number, as a whole count of its last place.
    fn number(&self, key: &str, places: u32, unit: &str) -> Result<i64, String> {
        match self.json.get(key) {
            Some(Json::Number(text)) => match decimal(text, places) {
                Some(value) => Ok(value),
                None => Err(format!("{}: {} isn't a number of {} with at most {} decimals", key, text, unit, places)),
            },
            Some(_) => Err(format!("{} has to be a number of {}", key, unit)),
            None => Err(format!("{} is missing", key)),
        }
    }

    fn length(&self, key: &str) -> Result<i64, String> {
        let value = self.number(key, 6, "millimetres")?;
        if value < -2_000_000_000 || value > 2_000_000_000 {
            return Err(format!("{} has to be within 2000 mm of 0", key));
        }
        Ok(value)
    }

    fn voltage(&self, key: &str) -> Result<i64, String> {
        let value = self.number(key, 6, "volts")?;
        if value < LEAST_VOLTS || value > MOST_VOLTS {
            return Err(format!("{} has to be from -1000 to 3000 V", key));
        }
        Ok(value)
    }

    fn list(&self, key: &str) -> Result<&'a Vec<Json>, String> {
        match self.json.get(key) {
            Some(Json::List(list)) => Ok(list),
            Some(_) => Err(format!("{} has to be a list", key)),
            None => Err(format!("{} is missing", key)),
        }
    }

    fn size(&self, key: &str) -> Result<i64, String> {
        let value = self.length(key)?;
        if value <= 0 {
            return Err(format!("{} has to be more than 0", key));
        }
        Ok(value)
    }

    fn flag(&self, key: &str) -> Result<bool, String> {
        match self.json.get(key) {
            None => Ok(false),
            Some(Json::Bool(value)) => Ok(*value),
            Some(_) => Err(format!("{} has to be true or false", key)),
        }
    }

    /// Whether the copper goes on the back. The front is the default.
    fn back(&self) -> Result<bool, String> {
        match self.json.get("side") {
            None => Ok(false),
            Some(Json::Text(side)) => match side.as_str() {
                "front" => Ok(false),
                "back" => Ok(true),
                _ => Err(String::from("side has to be front or back")),
            },
            Some(_) => Err(String::from("side has to be front or back")),
        }
    }
}

fn check_name(text: &str) -> Result<(), String> {
    let bytes = text.as_bytes();
    if bytes.len() == 0 || bytes.len() > 40 {
        return Err(String::from("a name has 1 to 40 characters"));
    }
    for &byte in bytes {
        let fine = byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' || byte == b'+' || byte == b'.';
        if !fine {
            return Err(format!("the name {} may have only letters, digits and _ - + .", text));
        }
    }
    Ok(())
}

fn check_label(key: &str, text: &str, most: usize) -> Result<(), String> {
    if text.len() > most {
        return Err(format!("{} has at most {} characters", key, most));
    }
    for c in text.chars() {
        if c == '"' || c == '\\' || (c as u32) < 32 {
            return Err(format!("{} can't have quotes, backslashes or control characters", key));
        }
    }
    Ok(())
}

pub const KINDS: [Kind; 11] = [
    Kind::Live, Kind::Rectified, Kind::Divided, Kind::Neutral, Kind::Hot, Kind::Earth, Kind::Low, Kind::Contact,
    Kind::Riding, Kind::Swing, Kind::Battery,
];

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Live => "live",
        Kind::Rectified => "rectified",
        Kind::Divided => "divided",
        Kind::Neutral => "neutral",
        Kind::Hot => "hot",
        Kind::Earth => "earth",
        Kind::Low => "low",
        Kind::Contact => "contact",
        Kind::Riding => "riding",
        Kind::Swing => "swing",
        Kind::Battery => "battery",
    }
}

fn kind(text: &str) -> Result<Kind, String> {
    for kind in KINDS {
        // Only a pin that is left open can be a switch's unused contact, so no net gets to say that it is one.
        if kind_name(kind) == text && text != "contact" {
            return Ok(kind);
        }
    }
    Err(String::from("kind has to be live, rectified, divided, neutral, hot, earth, low, riding, swing or battery"))
}

const ROLES: [Role; 12] = [
    Role::Input, Role::Pulled, Role::Asked, Role::Output, Role::Both, Role::TriState, Role::Pulls, Role::PowerIn, Role::PowerOut,
    Role::Return, Role::Passive, Role::Unused,
];

pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::Input => "input",
        Role::Pulled => "pulled_input",
        Role::Asked => "asked",
        Role::Output => "output",
        Role::Both => "both",
        Role::TriState => "tri_state",
        Role::Pulls => "pulls",
        Role::PowerIn => "power_in",
        Role::PowerOut => "power_out",
        Role::Return => "power_return",
        Role::Passive => "passive",
        Role::Unused => "unused",
    }
}

fn role(text: &str) -> Result<Role, String> {
    for role in ROLES {
        if role_name(role) == text {
            return Ok(role);
        }
    }
    Err(format!("there is no role {}", text))
}

/// The names of the tools that change a board. Only these go into the log.
pub fn is_edit(tool: &str) -> bool {
    match tool {
        "new_board" | "add_net" | "set_level" | "define_device" | "define_footprint" | "add_part" | "set_footprint"
        | "connect" | "add_path" | "place_part" | "add_plate" | "add_track" | "add_via" | "remove" | "edits" => true,
        _ => false,
    }
}

/// Applies one edit, or a list of them as one. The result says what changed, and the design is untouched if there is
/// an error.
pub fn edit(current: &Option<Design>, tool: &str, args: &Json) -> Result<(Design, Admitted, String), String> {
    let mut next = current.clone();
    let said = apply(&mut next, tool, args)?;
    match next {
        Some(design) => {
            let admitted = admitted(&design)?;
            Ok((design, admitted, said))
        }
        None => Err(String::from("there is no board yet. Call new_board first.")),
    }
}

/// A board whose distances all hold, and what its numbers are called.
pub struct Admitted {
    draft: Draft,
    names: Names,
}

/// Has the proved crate check every distance of a board.
pub fn admitted(design: &Design) -> Result<Admitted, String> {
    let (flat, names) = design.flat()?;
    if flat.items.len() > MOST_ITEMS {
        return Err(format!("a board can have at most {} pads and pieces of copper", MOST_ITEMS));
    }
    match admit(flat) {
        Ok(draft) => Ok(Admitted { draft, names }),
        Err(fault) => Err(explain(fault, &names)),
    }
}

/// How many pads and pieces of copper the proved crate would check on a board, if it can be put to it.
pub fn items(design: &Design) -> Option<usize> {
    match design.flat() {
        Ok((flat, _)) => Some(flat.items.len()),
        Err(_) => None,
    }
}

/// Whether a board that `admitted` takes would still be taken with the copper that was added after its first so many items.
pub fn takes_more(design: &Design, from: usize) -> bool {
    match design.flat() {
        Ok((flat, _)) => flat.items.len() <= MOST_ITEMS && new_ones_fit(&flat, from),
        Err(_) => false,
    }
}

/// Changes a design, with no check of its copper yet. `edit` and `main::replay` do that.
pub fn apply(current: &mut Option<Design>, tool: &str, json: &Json) -> Result<String, String> {
    let args = Args { json };
    if tool == "edits" {
        let mut said = String::new();
        let mut number = 0;
        for edit in args.list("edits")? {
            number += 1;
            let one = Args { json: edit };
            let tool = one.text("tool")?;
            if tool == "edits" || !is_edit(tool) {
                return Err(format!("edit {}: {} can't be in a list of edits", number, tool));
            }
            let args = match edit.get("args") {
                Some(args) => args,
                None => return Err(format!("edit {}: args is missing", number)),
            };
            match apply(current, tool, args) {
                Ok(_) => {}
                Err(fault) => return Err(format!("edit {}, {}: {}", number, tool, fault)),
            }
        }
        said.push_str(&format!("{} edits", number));
        return Ok(said);
    }
    if tool == "new_board" {
        if current.is_some() {
            return Err(String::from("this file already has a board. Start the server on another file."));
        }
        let (design, said) = new_board(&args)?;
        *current = Some(design);
        return Ok(said);
    }
    let design = match current {
        Some(design) => design,
        None => return Err(String::from("there is no board yet. Call new_board first.")),
    };
    match tool {
        "add_net" => add_net(design, &args),
        "set_level" => set_level(design, &args),
        "define_device" => define_device(design, &args),
        "define_footprint" => define_footprint(design, &args),
        "add_part" => add_part(design, &args),
        "set_footprint" => set_footprint(design, &args),
        "connect" => connect(design, &args),
        "add_path" => add_path(design, &args),
        "place_part" => place_part(design, &args),
        "add_plate" => add_plate(design, &args),
        "add_track" => add_track(design, &args),
        "add_via" => add_via(design, &args),
        "remove" => remove(design, &args),
        _ => Err(format!("there is no tool {}", tool)),
    }
}

/// A schematic that passed every check of its own.
pub struct Sound {
    pub wired: Wired,
    pub voltages: Voltages,
}

/// Puts the schematic alone through every check. It needs no footprints and no copper.
pub fn try_schematic(design: &Design) -> Result<Sound, String> {
    check_batteries(design)?;
    let wired = check_wiring(design)?;
    let voltages = check_voltages(design)?;
    if voltages.unknown.len() > 0 {
        let (part, pin) = voltages.unknown[0];
        let net = match design.parts[part].nets[pin] {
            Some(net) => design.nets[net].name.as_str(),
            None => "?",
        };
        return Err(format!(
            "voltage: {} has limits, and nothing says what voltages {} or its ground can have. Use set_level. {} pins wait for this",
            design.pin_name(part, pin), net, voltages.unknown.len()
        ));
    }
    Ok(Sound { wired, voltages })
}

/// Puts a board through every check of the class.
pub fn try_release(design: &Design, admitted: Admitted) -> Result<(Released, Sound), String> {
    let sound = try_schematic(design)?;
    match release(admitted.draft) {
        Ok(released) => Ok((released, sound)),
        Err(fault) => Err(explain(fault, &admitted.names)),
    }
}

fn new_board(args: &Args) -> Result<(Design, String), String> {
    let name = args.name("name")?;
    let width = args.size("width")?;
    let height = args.size("height")?;
    if width > 1_000_000_000 || height > 1_000_000_000 {
        return Err(String::from("a board can be at most 1000 mm wide and high"));
    }
    let said = format!("board {}, {} x {} mm", name, millimetres(width), millimetres(height));
    let design = Design {
        name,
        width,
        height,
        nets: Vec::new(),
        devices: Vec::new(),
        footprints: Vec::new(),
        parts: Vec::new(),
        paths: Vec::new(),
        copper: Vec::new(),
        made: 0,
    };
    Ok((design, said))
}

fn add_net(design: &mut Design, args: &Args) -> Result<String, String> {
    let name = args.name("name")?;
    let kind = kind(args.text("kind")?)?;
    if design.net(&name).is_ok() {
        return Err(format!("there is already a net {}", name));
    }
    let mut said = format!("net {} is {}", name, kind_name(kind));
    let stands_on = match args.json.get("stands_on") {
        None => None,
        Some(_) => {
            let on = design.net(args.text("stands_on")?)?;
            let under = &design.nets[on];
            if under.stands_on.is_some() {
                return Err(format!("{} stands on another net itself, so name that one", under.name));
            }
            if insulated(under.kind) != insulated(kind) {
                return Err(format!("{} is on the other side of the insulation", under.name));
            }
            if is_battery(kind) {
                return Err(String::from("a battery net's voltage is told from the board's 0 V, so it can't stand on another net"));
            }
            said.push_str(&format!(" and stands on {}", under.name));
            Some(on)
        }
    };
    if let (Kind::Riding, None) = (kind, stands_on) {
        return Err(String::from("a riding net needs stands_on, the net that it stands on"));
    }
    let stated = match args.json.get("amps") {
        None => None,
        Some(_) => {
            if needs_fuse(kind) {
                return Err(format!("a {} net is sized by its fuse, so it takes no amps", kind_name(kind)));
            }
            let amps = args.number("amps", 3, "amperes")?;
            if amps <= 0 || amps > 20_000 {
                return Err(String::from("amps has to be above 0 and at most 20"));
            }
            let why = args.text("why")?;
            check_label("why", why, 200)?;
            said.push_str(&format!(", for {} A", to_amps(amps)));
            Some((amps as u32, String::from(why)))
        }
    };
    design.nets.push(Net { name, kind, held: None, stands_on, seen: Vec::new(), stated });
    Ok(said)
}

fn insulated(kind: Kind) -> bool {
    match kind {
        Kind::Low | Kind::Swing | Kind::Battery => true,
        _ => false,
    }
}

fn set_level(design: &mut Design, args: &Args) -> Result<String, String> {
    let net = design.net(args.text("net")?)?;
    let low = args.voltage("min_v")?;
    let high = args.voltage("max_v")?;
    let why = args.text("why")?;
    check_label("why", why, 200)?;
    if why.trim().len() == 0 {
        return Err(String::from("why has to say what holds the net there"));
    }
    if low > high {
        return Err(String::from("min_v is above max_v"));
    }
    let held = Held { low, high, why: String::from(why) };
    let name = design.nets[net].name.clone();
    let from = match args.json.get("from") {
        Some(_) => Some(design.net(args.text("from")?)?),
        None => design.nets[net].stands_on,
    };
    if let Some(from) = from {
        if !design.is_stand(from) {
            return Err(format!("no net stands on {}", design.nets[from].name));
        }
        let mut seen: Vec<(usize, Held)> = Vec::new();
        for (other, old) in &design.nets[net].seen {
            if *other != from {
                seen.push((*other, old.clone()));
            }
        }
        seen.push((from, held));
        design.nets[net].seen = seen;
        return Ok(format!("{} stays from {} to {} V, seen from {}", name, volts(low), volts(high), design.nets[from].name));
    }
    design.nets[net].held = Some(held);
    Ok(format!("{} stays from {} to {} V", name, volts(low), volts(high)))
}

fn define_device(design: &mut Design, args: &Args) -> Result<String, String> {
    let name = args.name("name")?;
    if design.device(&name).is_ok() {
        return Err(format!("there is already a device {}", name));
    }
    let source = args.text("source")?;
    check_label("source", source, 300)?;
    if source.trim().len() == 0 {
        return Err(String::from("source has to say where you read the pinout, such as a datasheet and its page"));
    }
    let mut device = Device {
        name: name.clone(),
        source: String::from(source),
        sides: Vec::new(),
        pins: Vec::new(),
        capacitor: args.flag("capacitor")?,
        battery: args.flag("battery")?,
    };
    let mut given = Vec::new();
    if args.json.get("sides").is_some() {
        for json in args.list("sides")? {
            let side = Args { json };
            let name = side.name("name")?;
            for other in &device.sides {
                if other.name == name {
                    return Err(format!("there are two sides {}", name));
                }
            }
            device.sides.push(Side { name, ground: None, supply: None });
            given.push(json);
        }
    }
    let alone = device.sides.len() == 0;
    if alone {
        device.sides.push(Side { name: String::from("all"), ground: None, supply: None });
    }
    for json in args.list("pins")? {
        let pin = Args { json };
        let number = pin.name("number")?;
        let label = if json.get("name").is_some() { pin.name("name")? } else { number.clone() };
        for other in &device.pins {
            if other.number == number {
                return Err(format!("there are two pins {}", number));
            }
        }
        let role = role(pin.text("role")?)?;
        let mut side = 0;
        if !alone {
            let wanted = match json.get("side") {
                Some(Json::Text(wanted)) => wanted,
                _ => return Err(format!("pin {} needs a side", number)),
            };
            while side < device.sides.len() && device.sides[side].name != *wanted {
                side += 1;
            }
            if side == device.sides.len() {
                return Err(format!("pin {}: there is no side {}", number, wanted));
            }
        }
        let least = if json.get("min_v").is_some() { Some(pin.voltage("min_v")?) } else { None };
        let most = if json.get("max_v").is_some() { Some(pin.voltage("max_v")?) } else { None };
        if let (Some(least), Some(most)) = (least, most) {
            if least > most {
                return Err(format!("pin {}: min_v is above max_v", number));
            }
        }
        device.pins.push(DevicePin { number, name: label, role, answers: None, side, least, most });
    }
    if device.pins.len() == 0 {
        return Err(String::from("a device needs a pin"));
    }
    if device.capacitor && device.pins.len() != 2 {
        return Err(String::from("a capacitor has two pins"));
    }
    if device.battery {
        let (mut supplies, mut returns) = (0, 0);
        for pin in &device.pins {
            match pin.role {
                Role::PowerOut => supplies += 1,
                Role::Return => returns += 1,
                _ => {}
            }
        }
        if supplies == 0 || returns == 0 {
            return Err(String::from("a battery needs a power_out pin and a power_return pin, so that its current can be followed"));
        }
    }
    // A pin that has to be spoken to names the output that waits for it.
    let mut k = 0;
    for json in args.list("pins")? {
        let asked = match device.pins[k].role {
            Role::Asked => true,
            _ => false,
        };
        if asked != json.get("answers").is_some() {
            return Err(format!("pin {}: an asked pin, and no other, names the output that answers it", device.pins[k].number));
        }
        if asked {
            let output = device.pin(Args { json }.text("answers")?)?;
            device.pins[k].answers = Some(output);
        }
        k += 1;
    }
    // A device with one side gives its ground and supply itself.
    let mut side = 0;
    while side < device.sides.len() {
        let json = if alone { args.json } else { given[side] };
        for what in ["ground", "supply"] {
            if json.get(what).is_none() {
                continue;
            }
            let pin = Args { json }.text(what)?;
            let found = device.pins_of(pin);
            if found.len() == 0 {
                return Err(format!("{}: there is no pin {}", what, pin));
            }
            if device.pins[found[0]].side != side {
                return Err(format!("{}: pin {} is on another side", what, pin));
            }
            if what == "ground" {
                device.sides[side].ground = Some(found[0]);
            } else {
                device.sides[side].supply = Some(found[0]);
            }
        }
        side += 1;
    }
    for pin in &device.pins {
        if (pin.least.is_some() || pin.most.is_some()) && device.sides[pin.side].ground.is_none() {
            return Err(format!("pin {} has limits, so its side needs a ground to measure them from", pin.number));
        }
    }
    let said = format!("device {} with {} pins on {} sides", name, device.pins.len(), device.sides.len());
    design.devices.push(device);
    Ok(said)
}

fn define_footprint(design: &mut Design, args: &Args) -> Result<String, String> {
    let name = args.name("name")?;
    if design.footprint(&name).is_ok() {
        return Err(format!("there is already a footprint {}", name));
    }
    let mut pads = Vec::new();
    for json in args.list("pads")? {
        let pad = Args { json };
        let pin = pad.name("pin")?;
        let x = pad.length("x")?;
        let y = pad.length("y")?;
        let w = pad.size("w")?;
        let h = pad.size("h")?;
        let drill = if json.get("drill").is_some() { pad.size("drill")? } else { 0 };
        let half = if w < h { w / 2 } else { h / 2 };
        let radius = if pad.flag("round")? {
            half
        } else if json.get("radius").is_some() {
            pad.length("radius")?
        } else {
            0
        };
        if radius < 0 || radius > half {
            return Err(format!("pad {}: radius is at most half the lesser side", pin));
        }
        if w > 50_000_000 || h > 50_000_000 {
            return Err(format!("pad {} is larger than 50 mm", pin));
        }
        if w < 100_000 || h < 100_000 {
            return Err(format!("pad {} is smaller than 0.1 mm", pin));
        }
        if drill > 0 && (drill + 200_000 > w || drill + 200_000 > h) {
            return Err(format!("pad {} has to be at least 0.2 mm wider than its hole", pin));
        }
        pads.push(Pad { pin, x, y, w, h, radius, drill });
    }
    if pads.len() == 0 {
        return Err(String::from("a footprint needs a pad"));
    }
    let body = match args.json.get("body") {
        None => None,
        Some(json) => {
            let body = Args { json };
            Some((body.length("x0")?, body.length("y0")?, body.length("x1")?, body.length("y1")?))
        }
    };
    let said = format!("footprint {} with {} pads", name, pads.len());
    design.footprints.push(Footprint { name, pads, body });
    Ok(said)
}

/// Whether a device's pins are exactly the pads of a footprint.
fn check_pads(design: &Design, device: usize, footprint: usize) -> Result<(), String> {
    let (device, footprint) = (&design.devices[device], &design.footprints[footprint]);
    for pad in &footprint.pads {
        let mut found = false;
        for pin in &device.pins {
            if pin.number == pad.pin {
                found = true;
            }
        }
        if !found {
            return Err(format!("{} has a pad {}, and {} has no pin of that number", footprint.name, pad.pin, device.name));
        }
    }
    for pin in &device.pins {
        let mut found = false;
        for pad in &footprint.pads {
            if pin.number == pad.pin {
                found = true;
            }
        }
        if !found {
            return Err(format!("{} has a pin {}, and {} has no pad of that number", device.name, pin.number, footprint.name));
        }
    }
    Ok(())
}

/// A resistance and its tolerance, as the least and the greatest in milliohms, rounded outwards.
fn resistance(args: &Args) -> Result<Option<(i64, i64)>, String> {
    if args.json.get("ohms").is_none() {
        return Ok(None);
    }
    let middle = args.number("ohms", 3, "ohms")?;
    let percent = args.number("tolerance", 3, "percent")?;
    if middle <= 0 || middle > 1_000_000_000_000 {
        return Err(String::from("ohms has to be from 0.001 to 1000000000"));
    }
    if percent < 0 || percent > 50_000 {
        return Err(String::from("tolerance is a percentage from 0 to 50"));
    }
    let off = (middle * percent + 99_999) / 100_000;
    if off >= middle {
        return Err(String::from("ohms is too small for this tool. Use add_path for a shunt."));
    }
    Ok(Some((middle - off, middle + off)))
}

fn add_part(design: &mut Design, args: &Args) -> Result<String, String> {
    let name = args.name("name")?;
    if design.part(&name).is_ok() {
        return Err(format!("there is already a part {}", name));
    }
    let device = design.device(args.text("device")?)?;
    let footprint = match args.json.get("footprint") {
        None => None,
        Some(_) => {
            let footprint = design.footprint(args.text("footprint")?)?;
            check_pads(design, device, footprint)?;
            Some(footprint)
        }
    };
    let value = if args.json.get("value").is_some() { args.text("value")? } else { "" };
    check_label("value", value, 80)?;
    let ohms = resistance(args)?;
    let is = &design.devices[device];
    if ohms.is_some() && is.pins.len() != 2 {
        return Err(String::from("only a part with two pins can have ohms"));
    }
    let fields = match args.json.get("pins") {
        Some(Json::Object(fields)) => fields,
        _ => return Err(String::from("pins has to be an object from pin to net")),
    };
    let mut nets = Vec::new();
    let mut named = Vec::new();
    for _ in &is.pins {
        nets.push(None);
        named.push(false);
    }
    for (pin, net) in fields {
        let net = match net {
            Json::Text(net) => Some(design.net(net)?),
            Json::Null => None,
            _ => return Err(format!("pin {} needs the name of a net, or null to leave it open", pin)),
        };
        let found = is.pins_of(pin);
        if found.len() == 0 {
            return Err(format!("{} has no pin {}", is.name, pin));
        }
        for k in found {
            if named[k] {
                return Err(format!("pin {} is there twice", is.pins[k].number));
            }
            nets[k] = net;
            named[k] = true;
        }
    }
    let mut k = 0;
    while k < named.len() {
        if !named[k] {
            return Err(format!(
                "pin {} ({}, {}) of {} isn't mentioned. Give it a net, or null to leave it open.",
                is.pins[k].number, is.pins[k].name, role_name(is.pins[k].role), name
            ));
        }
        k += 1;
    }
    let said = format!("part {} with {} pins in the schematic", name, nets.len());
    design.parts.push(Part { name, device, footprint, value: String::from(value), ohms, nets, place: None });
    Ok(said)
}

fn set_footprint(design: &mut Design, args: &Args) -> Result<String, String> {
    let part = design.part(args.text("part")?)?;
    let footprint = design.footprint(args.text("footprint")?)?;
    check_pads(design, design.parts[part].device, footprint)?;
    design.parts[part].footprint = Some(footprint);
    Ok(format!("{} is in {}", design.parts[part].name, design.footprints[footprint].name))
}

fn connect(design: &mut Design, args: &Args) -> Result<String, String> {
    let part = design.part(args.text("part")?)?;
    let wanted = args.text("pin")?;
    let net = match args.json.get("net") {
        Some(Json::Null) => None,
        _ => Some(design.net(args.text("net")?)?),
    };
    let found = design.devices[design.parts[part].device].pins_of(wanted);
    if found.len() == 0 {
        return Err(format!("{} has no pin {}", design.parts[part].name, wanted));
    }
    for k in found {
        design.parts[part].nets[k] = net;
    }
    let on = match net {
        Some(net) => format!("on {}", design.nets[net].name),
        None => String::from("open"),
    };
    Ok(format!("{}.{} is {}", design.parts[part].name, wanted, on))
}

/// Reads a rating in amperes as milliamperes.
fn rating(args: &Args) -> Result<Option<u32>, String> {
    if args.json.get("fuse_amps").is_none() {
        return Ok(None);
    }
    let milliamps = args.number("fuse_amps", 3, "amperes")?;
    if milliamps <= 0 || milliamps > 1_000_000 {
        return Err(String::from("fuse_amps has to be more than 0 and at most 1000"));
    }
    Ok(Some(milliamps as u32))
}

fn device_pin(design: &Design, part: usize, pin: usize) -> &str {
    design.devices[design.parts[part].device].pins[pin].number.as_str()
}

fn add_path(design: &mut Design, args: &Args) -> Result<String, String> {
    let part = design.part(args.text("part")?)?;
    let device = &design.devices[design.parts[part].device];
    let a = device.pin(args.text("a")?)?;
    let b = device.pin(args.text("b")?)?;
    if a == b {
        return Err(String::from("a path needs two pins"));
    }
    let milliamps = rating(args)?;
    if device.pins[a].side != device.pins[b].side {
        return Err(String::from("those pins are on two sides of the part, which are insulated from each other"));
    }
    let nets = &design.parts[part].nets;
    if nets[a].is_some() && nets[a] == nets[b] {
        return Err(String::from("both pins are on one net, so this part does nothing there"));
    }
    for path in &design.paths {
        if path.part == part && ((path.a == a && path.b == b) || (path.a == b && path.b == a)) {
            return Err(String::from("that path is already there"));
        }
    }
    design.paths.push(Path { part, a, b, milliamps });
    let name = design.parts[part].name.as_str();
    Ok(match milliamps {
        Some(milliamps) => format!("{} is a fuse of {} A", name, amps(milliamps as i64)),
        None => format!("{} joins its pins {} and {}", name, device_pin(design, part, a), device_pin(design, part, b)),
    })
}

fn place_part(design: &mut Design, args: &Args) -> Result<String, String> {
    let part = design.part(args.text("part")?)?;
    if design.parts[part].footprint.is_none() {
        return Err(format!("{} has no footprint yet. Use set_footprint.", design.parts[part].name));
    }
    let x = args.length("x")?;
    let y = args.length("y")?;
    let turns = match args.json.get("turn") {
        None => 0,
        Some(Json::Number(text)) => match text.as_str() {
            "0" => 0,
            "90" => 1,
            "180" => 2,
            "270" => 3,
            _ => return Err(String::from("turn has to be 0, 90, 180 or 270")),
        },
        Some(_) => return Err(String::from("turn has to be 0, 90, 180 or 270")),
    };
    design.parts[part].place = Some(Place { x, y, turns });
    Ok(format!("{} is at {}, {}", design.parts[part].name, millimetres(x), millimetres(y)))
}

fn add_copper(design: &mut Design, args: &Args, what: &str, shape: Shape) -> Result<String, String> {
    let on = design.on(args.text("net")?)?;
    if design.made >= 1_000_000 {
        return Err(String::from("this board has had too many pieces of copper"));
    }
    design.made += 1;
    let id = format!("{}{}", what, design.made);
    let said = format!("{} is on {}", id, design.name_of(&on));
    design.copper.push(Copper { id, on, shape });
    Ok(said)
}

fn add_plate(design: &mut Design, args: &Args) -> Result<String, String> {
    let (x0, y0) = (args.length("x0")?, args.length("y0")?);
    let (x1, y1) = (args.length("x1")?, args.length("y1")?);
    if x0 >= x1 || y0 >= y1 {
        return Err(String::from("x0 has to be less than x1, and y0 less than y1"));
    }
    if x1 - x0 < 100_000 || y1 - y0 < 100_000 {
        return Err(String::from("a plate has to be at least 0.1 mm wide and high"));
    }
    let back = args.back()?;
    add_copper(design, args, "plate", Shape::Plate { x0, y0, x1, y1, back })
}

fn add_track(design: &mut Design, args: &Args) -> Result<String, String> {
    let (x0, y0) = (args.length("x0")?, args.length("y0")?);
    let (x1, y1) = (args.length("x1")?, args.length("y1")?);
    let width = args.size("width")?;
    let (across, down) = (x1 - x0, y1 - y0);
    if across == 0 && down == 0 {
        return Err(String::from("a track has to have a length"));
    }
    if across != 0 && down != 0 && across != down && across != -down {
        return Err(String::from("a track has to run along x, along y or at 45 degrees. Use two for a corner."));
    }
    if width % 2 != 0 || width < 100_000 {
        return Err(String::from("a track's width has to be at least 0.1 mm, in steps of 0.000002 mm"));
    }
    let back = args.back()?;
    add_copper(design, args, "track", Shape::Track { x0, y0, x1, y1, width, back })
}

fn add_via(design: &mut Design, args: &Args) -> Result<String, String> {
    let x = args.length("x")?;
    let y = args.length("y")?;
    let size = args.size("size")?;
    let drill = args.size("drill")?;
    if size % 2 != 0 || drill + 200_000 > size {
        return Err(String::from("a via has to be at least 0.2 mm wider than its hole, in steps of 0.000002 mm"));
    }
    add_copper(design, args, "via", Shape::Via { x, y, size, drill })
}

/// Takes copper away, or lifts a part off the board. The schematic stays.
fn remove(design: &mut Design, args: &Args) -> Result<String, String> {
    let id = args.text("id")?;
    let mut i = 0;
    while i < design.copper.len() {
        if design.copper[i].id.as_str() == id {
            design.copper.remove(i);
            return Ok(format!("{} is gone", id));
        }
        i += 1;
    }
    if let Ok(part) = design.part(id) {
        if design.parts[part].place.is_none() {
            return Err(format!("{} isn't on the board", id));
        }
        design.parts[part].place = None;
        return Ok(format!("{} is off the board, and still in the schematic", id));
    }
    Err(format!("there is nothing called {}", id))
}

/// The whole board in a few lines, so that an agent can pick up where another stopped.
pub fn describe(design: &Design) -> String {
    let mut out = format!(
        "board {}: {} x {} mm. Lengths are in mm, y points down, and a turn is anticlockwise.\n",
        design.name,
        millimetres(design.width),
        millimetres(design.height)
    );
    for net in &design.nets {
        out.push_str(&format!("net {}: {}", net.name, kind_name(net.kind)));
        if let Some(held) = &net.held {
            out.push_str(&format!(", {} to {} V ({})", volts(held.low), volts(held.high), held.why));
        }
        out.push('\n');
    }
    for part in &design.parts {
        let device = &design.devices[part.device];
        out.push_str(&format!("{} = {}", part.name, device.name));
        if part.value.len() > 0 {
            out.push_str(&format!(", {}", part.value));
        }
        if let Some((least, most)) = &part.ohms {
            out.push_str(&format!(", {} to {} ohms", ohms(*least), ohms(*most)));
        }
        out.push(':');
        let mut k = 0;
        while k < device.pins.len() {
            let net = match part.nets[k] {
                Some(net) => design.nets[net].name.as_str(),
                None => "open",
            };
            let pin = &device.pins[k];
            if pin.name == pin.number {
                out.push_str(&format!(" {}={}", pin.number, net));
            } else {
                out.push_str(&format!(" {}/{}={}", pin.number, pin.name, net));
            }
            k += 1;
        }
        if let Some(footprint) = part.footprint {
            out.push_str(&format!(", in {}", design.footprints[footprint].name));
        }
        match &part.place {
            Some(place) => out.push_str(&format!(
                ", at {}, {} turned {}\n",
                millimetres(place.x),
                millimetres(place.y),
                place.turns as u32 * 90
            )),
            None => out.push_str(", not placed\n"),
        }
    }
    for path in &design.paths {
        let part = &design.parts[path.part];
        let pins = &design.devices[part.device].pins;
        let what = match path.milliamps {
            Some(milliamps) => format!("a fuse of {} A", amps(milliamps as i64)),
            None => String::from("joins its pins"),
        };
        out.push_str(&format!("{}: {} from {} to {}\n", part.name, what, pins[path.a].number, pins[path.b].number));
    }
    for copper in &design.copper {
        out.push_str(&format!("{} on {}: ", copper.id, design.name_of(&copper.on)));
        match &copper.shape {
            Shape::Plate { x0, y0, x1, y1, back } => out.push_str(&format!(
                "{}, {} to {}, {} on the {}\n",
                millimetres(*x0),
                millimetres(*y0),
                millimetres(*x1),
                millimetres(*y1),
                side(*back)
            )),
            Shape::Track { x0, y0, x1, y1, width, back } => out.push_str(&format!(
                "{}, {} to {}, {}, {} wide, on the {}\n",
                millimetres(*x0),
                millimetres(*y0),
                millimetres(*x1),
                millimetres(*y1),
                millimetres(*width),
                side(*back)
            )),
            Shape::Via { x, y, size, drill } => out.push_str(&format!(
                "at {}, {}, {} wide with a hole of {}\n",
                millimetres(*x),
                millimetres(*y),
                millimetres(*size),
                millimetres(*drill)
            )),
        }
    }
    out
}

fn side(back: bool) -> &'static str {
    if back { "back" } else { "front" }
}
