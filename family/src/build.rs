//! Turns a hand-in, a list of catalogue parts and the nets that they join, into a device file that the stations can read.
//!
//! The family is data, in `bench/family.json`: one or two flyback phases that empty in each period feed a half-sine
//! link, four switches unfold it onto the mains, and a filter follows. The control board and its program are given, and
//! come from the family's reference device file. The hand-in brings everything that carries the power. This is a port
//! of `bench/family.py`'s `build`, and gives the same device file and the same refusals.

use crate::circuit::{kind_of, Circuit};
use crate::data::{number_of, Data, RIG};
use crate::obj::{contains, fields_of, figure, get, get_mut, has, is_object, put, remove, text, text_of};
use crate::py::{g, number, repr_of, round_even, si, si_of, str_of, text as amount_text, upper, whole};
use crate::wires::{summed, wrong_wires};
use json::Json;

/// Why there is no device file.
pub enum Refused {
    /// The hand-in breaks the family's rules: every reason found, worded as the family file words it.
    Wrong(Vec<String>),
    /// The files that the builder reads don't hold what it needs.
    Broken(String),
}

/// A part of the hand-in that the builder took: its name, its kind and the part as the device file will hold it.
pub struct Taken {
    pub name: String,
    pub kind: String,
    pub part: Json,
}

pub fn taken_pins(part: &Json) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(pins) = part.get("pins") {
        for (pin, net) in fields_of(pins) {
            if let Some(net) = text_of(net) {
                out.push((pin.clone(), String::from(net)));
            }
        }
    }
    out
}

pub fn pin_of(part: &Json, pin: &str) -> String {
    match part.get("pins").and_then(|pins| pins.get(pin)).and_then(text_of) {
        Some(net) => String::from(net),
        None => String::new(),
    }
}

fn broken(why: String) -> Refused {
    Refused::Broken(why)
}

/// Whether a name is a letter and then up to `longest - 1` letters, digits or underscores.
fn is_name(name: &str, longest: f64) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() || (bytes.len() as f64) > longest {
        return false;
    }
    for byte in bytes {
        if !(byte.is_ascii_alphanumeric() || *byte == b'_') {
            return false;
        }
    }
    true
}

/// A figure of the hand-in as a number, inside what it may be. A fault names it otherwise.
fn amount(said: &Json, unit: &str, least: f64, most: f64, name: &str, data: &Data, faults: &mut Vec<String>) -> Option<f64> {
    let value = match said {
        Json::Text(_) | Json::List(_) => si_of(said),
        _ => si(str_of(said).as_str()),
    };
    let value = match value {
        Some(value) => value,
        None => {
            faults.push(data.say("no_amount", &[("name", String::from(name)), ("said", repr_of(said))]));
            return None;
        }
    };
    if !(least <= value && value <= most) {
        faults.push(data.say(
            "outside",
            &[
                ("name", String::from(name)),
                ("said", repr_of(said)),
                ("least", amount_text(least, unit)),
                ("most", amount_text(most, unit)),
            ],
        ));
        return None;
    }
    Some(value)
}

/// An amount of the hand-in whose limits the builder's block in the family file gives.
fn bounded(said: &Json, key: &str, name: &str, data: &Data, faults: &mut Vec<String>) -> Result<Option<f64>, Refused> {
    let limits = match data.figure("amounts").map_err(broken)?.get(key) {
        Some(limits) => limits,
        None => return Err(broken(format!("the class's family file: its builder has no amount {}", key))),
    };
    let unit = match limits.get("unit").and_then(text_of) {
        Some(unit) => String::from(unit),
        None => return Err(broken(format!("the amount {} has no unit", key))),
    };
    let least = number_of(limits.get("least").unwrap_or(&Json::Null), key).map_err(broken)?;
    let most = number_of(limits.get("most").unwrap_or(&Json::Null), key).map_err(broken)?;
    Ok(amount(said, unit.as_str(), least, most, name, data, faults))
}

fn said_or_null(part: &Json, key: &str) -> Json {
    match part.get(key) {
        Some(value) => value.clone(),
        None => Json::Null,
    }
}

/// The parts without resistors in and at the gates. The board has those already, and a designer who adds his own isn't
/// wrong.
fn without_gate_parts(given: &Json, data: &Data) -> (Vec<(String, Json)>, Vec<String>) {
    let mut drives = data.family.gates.clone();
    drives.extend_from_slice(data.family.phases.as_slice());
    let mut parts: Vec<(String, Json)> = fields_of(given).to_vec();
    let gate_pin = data.family.gate_pin.as_str();
    let mut gates: Vec<String> = Vec::new();
    for (_, said) in &parts {
        for (pin, net) in pins_said(said) {
            if pin.as_str() == gate_pin {
                gates.push(str_of(&net));
            }
        }
    }
    let mut left = Vec::new();
    let first: Vec<String> = small_ones(&parts);
    for name in first {
        let at = match position(&parts, name.as_str()) {
            Some(at) => at,
            None => continue,
        };
        let ends = pins_said(&parts[at].1);
        let (a, b) = (str_of(&ends[0].1), str_of(&ends[1].1));
        let (drive, gate) = if contains(&drives, a.as_str()) { (a, b) } else { (b, a) };
        if contains(&drives, drive.as_str()) && contains(&gates, gate.as_str()) && !contains(&drives, gate.as_str()) {
            for entry in parts.iter_mut() {
                if let Json::Object(_) = &entry.1 {
                    if let Some(pins) = get_mut(&mut entry.1, "pins") {
                        if let Json::Object(fields) = pins {
                            for field in fields.iter_mut() {
                                let same = match &field.1 {
                                    Json::Text(net) => net.as_str() == gate.as_str(),
                                    _ => false,
                                };
                                if same {
                                    field.1 = Json::Text(drive.clone());
                                }
                            }
                        }
                    }
                }
            }
            left.push(name.clone());
            parts.remove(at);
        }
    }
    let second: Vec<String> = small_ones(&parts);
    for name in second {
        let at = match position(&parts, name.as_str()) {
            Some(at) => at,
            None => continue,
        };
        let mut touches = false;
        for (_, net) in pins_said(&parts[at].1) {
            if contains(&drives, str_of(&net).as_str()) {
                touches = true;
            }
        }
        if touches {
            left.push(name.clone());
            parts.remove(at);
        }
    }
    (parts, left)
}

fn position(parts: &[(String, Json)], name: &str) -> Option<usize> {
    let mut i = 0;
    while i < parts.len() {
        if parts[i].0.as_str() == name {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// The pins of a part as the hand-in says them, if it says them as an object.
fn pins_said(said: &Json) -> Vec<(String, Json)> {
    if !is_object(said) {
        return Vec::new();
    }
    match said.get("pins") {
        Some(Json::Object(fields)) => fields.clone(),
        _ => Vec::new(),
    }
}

/// The resistors with two pins, which may be the gate resistors that the board already has.
fn small_ones(parts: &[(String, Json)]) -> Vec<String> {
    let mut out = Vec::new();
    for (name, said) in parts {
        let is_res = match said.get("type") {
            Some(Json::Text(kind)) => kind.as_str() == "res",
            _ => false,
        };
        if is_object(said) && is_res && pins_said(said).len() == 2 {
            out.push(name.clone());
        }
    }
    out
}

fn reference_parts(device: &Json) -> Vec<(String, Json)> {
    match device.get("parts") {
        Some(parts) => fields_of(parts).to_vec(),
        None => Vec::new(),
    }
}

/// The board of the reference, with its names marked, its line and neutral on the hand-in's sense nets, and its parts
/// on the cut nets left out. Also the board's inner nets, which a hand-in can't reach.
fn board(device: &Json, hand_in: &Json, data: &Data) -> Result<(Json, Vec<String>, String, String), Refused> {
    let family = &data.family;
    let parts = reference_parts(device);
    let mut missing = Vec::new();
    for name in &family.board_parts {
        if position(&parts, name.as_str()).is_none() {
            missing.push(name.clone());
        }
    }
    if !missing.is_empty() {
        return Err(broken(format!("the family file lists board parts that its reference lacks: {}", missing.join(", "))));
    }
    let mark = data.word("names.board_mark").map_err(broken)?;
    let mut marked: Vec<(String, Json)> = Vec::new();
    for (name, part) in &parts {
        if contains(&family.board_parts, name.as_str()) {
            marked.push((format!("{}{}", name, mark), part.clone()));
        }
    }
    let mut outside = family.given_nets.clone();
    outside.extend_from_slice(family.phases.as_slice());
    outside.extend_from_slice(family.gates.as_slice());
    outside.extend_from_slice(family.coils.as_slice());
    outside.push(family.board_line.clone());
    outside.extend_from_slice(family.board_cut.as_slice());
    let mut inner: Vec<String> = Vec::new();
    for (_, part) in &marked {
        for (_, net) in pins_said(part) {
            if let Some(net) = text_of(&net) {
                if !contains(&outside, net) && !contains(&inner, net) {
                    inner.push(String::from(net));
                }
            }
        }
    }
    let sense = match hand_in.get("sense") {
        Some(sense) if is_object(sense) => sense.clone(),
        _ => Json::Object(Vec::new()),
    };
    let own_mark = data.word("names.own_mark").map_err(broken)?;
    let line = own(upper(str_of(sense.get("line").unwrap_or(&Json::Text(family.line.clone()))).as_str()), &inner, own_mark.as_str());
    let neutral = own(upper(str_of(sense.get("neutral").unwrap_or(&Json::Text(family.neutral.clone()))).as_str()), &inner, own_mark.as_str());
    let mut kept: Vec<(String, Json)> = Vec::new();
    for (name, mut part) in marked {
        let type_name = match part.get("type") {
            Some(Json::Text(said)) => said.clone(),
            _ => String::new(),
        };
        let is_mains = kind_of(type_name.as_str(), &Json::Object(Vec::new()), data).as_str() == "mains";
        if let Some(Json::Object(fields)) = get_mut(&mut part, "pins") {
            for field in fields.iter_mut() {
                let net = match &field.1 {
                    Json::Text(net) => net.clone(),
                    _ => continue,
                };
                if net.as_str() == family.board_line.as_str() && !is_mains {
                    field.1 = Json::Text(line.clone());
                } else if net.as_str() == family.board_neutral.as_str() && !is_mains {
                    field.1 = Json::Text(neutral.clone());
                } else if contains(&family.board_cut, net.as_str()) {
                    field.1 = Json::Null;
                }
            }
        }
        let cut = |pin: &str| match part.get("pins").and_then(|pins| pins.get(pin)) {
            Some(Json::Null) => true,
            _ => false,
        };
        if !(cut(family.two_ends[0].as_str()) || cut(family.two_ends[1].as_str())) {
            kept.push((name, part));
        }
    }
    Ok((Json::Object(kept), inner, line, neutral))
}

/// A net of the hand-in that has the name of one of the board's inner nets gets a mark.
fn own(net: String, inner: &[String], mark: &str) -> String {
    if contains(inner, net.as_str()) {
        format!("{}{}", net, mark)
    } else {
        net
    }
}

/// A catalogue entry as a type of the device file, with the model figures that the decks ask for.
fn a_type(key: &str, entry: &Json, data: &Data) -> Result<Json, Refused> {
    let kind = entry.get("kind").and_then(text_of).unwrap_or("");
    let mut model: Vec<(String, Json)> = Vec::new();
    for (name, value) in fields_of(entry) {
        if let Json::List(items) = value {
            if items.len() == 3 {
                if let Json::Text(_) = &items[0] {
                    model.push((name.clone(), value.clone()));
                }
            }
        }
    }
    let mut model = Json::Object(model);
    let estimate = |value: f64, unit: &str, why: String| figure(amount_text(value, unit).as_str(), "E", why.as_str());
    let sheet = |name: &str| -> Result<f64, Refused> {
        match entry.get(name).and_then(si_of) {
            Some(value) => Ok(value),
            None => Err(broken(format!("the catalogue's {} has no amount {}", key, name))),
        }
    };
    if kind == "fet-low" || kind == "fet-high" {
        // The sheets give the output capacitance at some voltage, and the decks want it at 0 V.
        let at = match data.figure(format!("output_at.{}", key).as_str()) {
            Ok(at) => at.clone(),
            Err(_) => data.figure("output_at.otherwise").map_err(broken)?.clone(),
        };
        let volts = number_of(&at, "output_at").map_err(broken)?;
        let knee = data.number("output_at.knee").map_err(broken)?;
        let output = sheet("output")? * (1.0 + volts / knee).sqrt();
        put(&mut model, "output", estimate(output, "F", format!("its sheet's figure at {} V, taken to 0 V", repr_of(&at))));
    }
    if kind == "diode-out" || kind == "diode-clamp" {
        let forward = sheet("forward")?;
        if kind == "diode-out" {
            let amps = data.number("diodes.out_amps").map_err(broken)?;
            let knee = data.number("diodes.out_knee").map_err(broken)?;
            let hot_said = match entry.get("forward_hot") {
                Some(said) => si_of(said),
                None => Some(forward),
            };
            let hot_said = match hot_said {
                Some(value) => value,
                None => return Err(broken(format!("the catalogue's {} has no amount forward_hot", key))),
            };
            let hot = (forward + hot_said) / 2.0;
            put(&mut model, "forward", estimate(knee, "V", String::from("silicon carbide, its knee")));
            put(&mut model, "slope", estimate((hot - knee) / amps, "ohm", String::from("the rest of its drop over its current")));
            remove(&mut model, "recovery");
        } else {
            let amps = data.number("diodes.clamp_amps").map_err(broken)?;
            let knee = data.number("diodes.clamp_knee").map_err(broken)?;
            let slope = data.number("diodes.clamp_slope").map_err(broken)?;
            put(&mut model, "forward", estimate(knee * forward, "V", String::from("its knee")));
            put(&mut model, "slope", estimate(slope * forward / amps, "ohm", String::from("the rest of its drop over its current")));
        }
    }
    if kind == "varistor" {
        match entry.get("knee").and_then(|knee| knee.get("nominal")) {
            Some(nominal) => put(&mut model, "knee", nominal.clone()),
            None => return Err(broken(format!("the catalogue's {} has no knee.nominal", key))),
        }
    }
    if kind == "coil" {
        put(&mut model, "core", data.figure("coil_core").map_err(broken)?.clone());
    }
    if kind == "fuse" && !has(&model, "series") {
        put(&mut model, "series", data.figure("fuse_series").map_err(broken)?.clone());
    }
    let part = match entry.get("part") {
        Some(part) => part.clone(),
        None => return Err(broken(format!("the catalogue's {} has no part", key))),
    };
    let maker = match entry.get("maker") {
        Some(maker) => maker.clone(),
        None => text(""),
    };
    Ok(Json::Object(vec![
        (String::from("part"), part),
        (String::from("maker"), maker),
        (String::from("kind"), text(kind)),
        (String::from("model"), model),
        (String::from("catalogue"), text(key)),
    ]))
}

/// One part of the hand-in, checked and read: its kind and the part as the device file will hold it. None if a fault
/// was found, which `faults` then has.
fn take_part(name: &str, said: &Json, inner: &[String], data: &Data, faults: &mut Vec<String>) -> Result<Option<(String, Json)>, Refused> {
    let family = &data.family;
    let longest = data.number("names.part_longest").map_err(broken)?;
    if !is_name(name, longest) {
        faults.push(data.say("part_name", &[("said", crate::py::quoted(name))]));
        return Ok(None);
    }
    let pins_given = match said.get("pins") {
        Some(Json::Object(fields)) => fields.clone(),
        _ => {
            faults.push(data.say("type_and_pins", &[("ref", String::from(name))]));
            return Ok(None);
        }
    };
    let key = match said.get("type") {
        Some(key) if is_object(said) => key.clone(),
        _ => {
            faults.push(data.say("type_and_pins", &[("ref", String::from(name))]));
            return Ok(None);
        }
    };
    let key_text = text_of(&key).map(String::from);
    let kind = match &key_text {
        Some(key) if contains(&family.plain, key.as_str()) => Some(key.clone()),
        Some(key) => data.given.catalogue.get(key.as_str()).and_then(|entry| entry.get("kind")).and_then(text_of).map(String::from),
        None => None,
    };
    let kind = match kind {
        Some(kind) if contains(&family.offered, kind.as_str()) || contains(&family.plain, kind.as_str()) => kind,
        _ => {
            faults.push(data.say("no_type", &[("ref", String::from(name)), ("said", repr_of(&key))]));
            return Ok(None);
        }
    };
    let key = key_text.unwrap_or_default();
    let wanted = data.pins_of(kind.as_str());
    let mut same = pins_given.len() == wanted.len();
    for (pin, _) in &pins_given {
        if !contains(wanted, pin.as_str()) {
            same = false;
        }
    }
    for pin in wanted {
        if position(&pins_given, pin.as_str()).is_none() {
            same = false;
        }
    }
    if !same {
        let mut has = Vec::new();
        for (pin, _) in &pins_given {
            has.push(pin.clone());
        }
        faults.push(data.say(
            "pins",
            &[("ref", String::from(name)), ("kind", kind.clone()), ("wanted", wanted.join(", ")), ("pins", has.join(", "))],
        ));
        return Ok(None);
    }
    let net_longest = data.number("names.net_longest").map_err(broken)?;
    for (_, net) in &pins_given {
        let good = match net {
            Json::Text(net) => is_name(net.as_str(), net_longest),
            _ => false,
        };
        if !good {
            faults.push(data.say("net_name", &[("ref", String::from(name)), ("said", repr_of(net))]));
            return Ok(None);
        }
    }
    let own_mark = data.word("names.own_mark").map_err(broken)?;
    let mut pins = Vec::new();
    for (pin, net) in &pins_given {
        let net = text_of(net).unwrap_or("");
        pins.push((pin.clone(), Json::Text(own(upper(net), inner, own_mark.as_str()))));
    }
    let mut part = Json::Object(vec![(String::from("type"), Json::Text(key.clone())), (String::from("pins"), Json::Object(pins))]);
    let at = |field: &str| format!("{}.{}", name, field);
    if kind.as_str() == "res" {
        let ohms = bounded(&said_or_null(said, "ohms"), "res.ohms", at("ohms").as_str(), data, faults)?;
        let unsaid = match data.figure("amounts").map_err(broken)?.get("res.watts").and_then(|limits| limits.get("unsaid")) {
            Some(said) => said.clone(),
            None => return Err(broken(String::from("the class's family file: its builder has no unsaid res.watts"))),
        };
        let watts_said = match said.get("watts") {
            Some(watts) => watts.clone(),
            None => unsaid,
        };
        let watts = bounded(&watts_said, "res.watts", at("watts").as_str(), data, faults)?;
        if let (Some(ohms), Some(watts)) = (ohms, watts) {
            let big = data.number("resistor_types.from_watts").map_err(broken)?;
            let type_name = data.word(if watts >= big { "resistor_types.big" } else { "resistor_types.small" }).map_err(broken)?;
            put(&mut part, "type", text(type_name.as_str()));
            put(&mut part, "ohms", text(amount_text(ohms, "ohm").as_str()));
            put(&mut part, "value", text(amount_text(ohms, "ohm").as_str()));
            put(&mut part, "watts", text(amount_text(watts, "W").as_str()));
            put(&mut part, "plain", text(kind.as_str()));
        }
    } else if kind.as_str() == "shunt" {
        let ohms = bounded(&said_or_null(said, "ohms"), "shunt.ohms", at("ohms").as_str(), data, faults)?;
        if let Some(ohms) = ohms {
            put(&mut part, "ohms", text(amount_text(ohms, "ohm").as_str()));
            put(&mut part, "value", text(amount_text(ohms, "ohm").as_str()));
            put(&mut part, "plain", text(kind.as_str()));
        }
    } else if kind.as_str() == "ceramic" {
        let farads = bounded(&said_or_null(said, "value"), "ceramic.value", at("value").as_str(), data, faults)?;
        let volts = bounded(&said_or_null(said, "volts"), "ceramic.volts", at("volts").as_str(), data, faults)?;
        if let (Some(farads), Some(volts)) = (farads, volts) {
            let low = crate::obj::items_of(data.figure("ceramic_sizes.low").map_err(broken)?);
            let high = crate::obj::items_of(data.figure("ceramic_sizes.high").map_err(broken)?);
            if low.len() != 2 || high.len() != 2 {
                return Err(broken(String::from("the ceramic sizes need a value and a voltage each")));
            }
            let (low_farads, low_volts) = (number_of(&low[0], "ceramic").map_err(broken)?, number_of(&low[1], "ceramic").map_err(broken)?);
            let (high_farads, high_volts) = (number_of(&high[0], "ceramic").map_err(broken)?, number_of(&high[1], "ceramic").map_err(broken)?);
            if farads * volts > low_farads * low_volts || (volts > low_volts && farads * volts > high_farads * high_volts) {
                faults.push(data.say(
                    "ceramic_size",
                    &[("ref", String::from(name)), ("farads", amount_text(farads, "F")), ("volts", amount_text(volts, "V"))],
                ));
            }
            put(&mut part, "type", text(kind.as_str()));
            put(&mut part, "value", text(amount_text(farads, "F").as_str()));
            put(&mut part, "volts", text(amount_text(volts, "V").as_str()));
            put(&mut part, "plain", text(kind.as_str()));
        }
    } else if kind.as_str() == "core" {
        let primary = bounded(&said_or_null(said, "primary"), "core.primary", at("primary").as_str(), data, faults)?;
        let secondary = bounded(&said_or_null(said, "secondary"), "core.secondary", at("secondary").as_str(), data, faults)?;
        let henries = bounded(&said_or_null(said, "magnetising"), "core.magnetising", at("magnetising").as_str(), data, faults)?;
        if let (Some(primary), Some(secondary), Some(henries)) = (primary, secondary, henries) {
            put(&mut part, "primary", number(primary));
            put(&mut part, "secondary", number(secondary));
            put(&mut part, "magnetising", number(henries));
        }
    }
    Ok(Some((kind, part)))
}

fn count_of(parts: &[Taken], kind: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        if parts[i].kind.as_str() == kind {
            out.push(i);
        }
        i += 1;
    }
    out
}

fn number_in(part: &Json, key: &str) -> f64 {
    match part.get(key) {
        Some(Json::Number(said)) => said.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// The rules on the phases and the bridge that need every part taken: how many of each, and where their gates go.
fn shape(touched: &[Taken], data: &Data) -> Vec<String> {
    let family = &data.family;
    let mut faults = Vec::new();
    let windings = count_of(touched, "core");
    let phases = count_of(touched, "fet-low");
    let bridge = count_of(touched, "fet-high");
    if phases.is_empty() || phases.len() > family.phases.len() || windings.len() != phases.len() {
        faults.push(data.say("phases", &[("windings", format!("{}", windings.len())), ("switches", format!("{}", phases.len()))]));
    }
    let gate = family.gate_pin.as_str();
    let mut gates: Vec<String> = Vec::new();
    for i in &phases {
        gates.push(pin_of(&touched[*i].part, gate));
    }
    gates.sort();
    let mut expected: Vec<String> = Vec::new();
    for name in &family.phases {
        if expected.len() < phases.len() {
            expected.push(name.clone());
        }
    }
    if gates != expected {
        let first = family.phases.first().cloned().unwrap_or_default();
        let second = family.phases.get(1).cloned().unwrap_or_default();
        faults.push(data.say("phase_gates", &[("first", first), ("second", second)]));
    }
    let mut at: Vec<String> = Vec::new();
    for i in &bridge {
        at.push(pin_of(&touched[*i].part, gate));
    }
    let mut same_set = true;
    for name in &at {
        if !contains(&family.gates, name.as_str()) {
            same_set = false;
        }
    }
    let mut counts: Vec<usize> = Vec::new();
    for name in &family.gates {
        let mut count = 0;
        for one in &at {
            if one.as_str() == name.as_str() {
                count += 1;
            }
        }
        if count == 0 {
            same_set = false;
        }
        if !counts.contains(&count) {
            counts.push(count);
        }
    }
    if !same_set || counts.len() > 1 || (at.len() as f64) > family.most_at_each_place * (family.gates.len() as f64) {
        let mut listed = String::new();
        let mut i = 0;
        while i < family.gates.len() {
            if i > 0 {
                listed.push_str(if i + 1 == family.gates.len() { " and " } else { ", " });
            }
            listed.push_str(family.gates[i].as_str());
            i += 1;
        }
        faults.push(data.say("bridge_gates", &[("gates", listed)]));
    }
    let mut kinds_of_winding: Vec<(f64, f64, f64)> = Vec::new();
    for i in &windings {
        let part = &touched[*i].part;
        let one = (number_in(part, "primary"), number_in(part, "secondary"), number_in(part, "magnetising"));
        if !kinds_of_winding.contains(&one) {
            kinds_of_winding.push(one);
        }
    }
    if kinds_of_winding.len() > 1 {
        faults.push(data.say("alike", &[]));
    }
    faults
}

/// The wound parts: their resistance follows from the window, the turns and the length of a turn.
fn wind(device: &mut Json, touched: &mut [Taken], data: &Data) -> Result<(), Refused> {
    let copper = data.number("winding.copper").map_err(broken)?;
    let fill = data.number("winding.fill").map_err(broken)?;
    let skin = data.number("winding.skin").map_err(broken)?;
    let why = format!("from its window, with {} % copper", g(fill * 100.0));
    let mut phases = 0;
    let mut i = 0;
    while i < touched.len() {
        if touched[i].kind.as_str() == "fet-low" {
            put(&mut touched[i].part, "phase", whole(phases));
            phases += 1;
        }
        i += 1;
    }
    let mut i = 0;
    while i < touched.len() {
        if touched[i].kind.as_str() != "core" {
            i += 1;
            continue;
        }
        let type_name = touched[i].part.get("type").and_then(text_of).map(String::from).unwrap_or_default();
        let entry = match data.given.catalogue.get(type_name.as_str()) {
            Some(entry) => entry,
            None => return Err(broken(format!("the catalogue has no {}", type_name))),
        };
        let sheet = |name: &str| -> Result<f64, Refused> {
            match entry.get(name).and_then(si_of) {
                Some(value) => Ok(value),
                None => Err(broken(format!("the catalogue's {} has no amount {}", type_name, name))),
            }
        };
        let window = sheet("window")?;
        let turn = sheet("turn_length")?;
        let copy = |name: &str| -> Result<Json, Refused> {
            match entry.get(name) {
                Some(value) => Ok(value.clone()),
                None => Err(broken(format!("the catalogue's {} has no {}", type_name, name))),
            }
        };
        let primary = number_in(&touched[i].part, "primary");
        let secondary = number_in(&touched[i].part, "secondary");
        let henries = number_in(&touched[i].part, "magnetising");
        let ohms = |turns: f64| copper * turns * turn / (fill * window / 2.0 / turns) * skin;
        let key = format!("{}-{}-{}", type_name, g(primary), g(secondary));
        let model = Json::Object(vec![
            (String::from("primary_ohms"), figure(amount_text(ohms(primary), "ohm").as_str(), "E", why.as_str())),
            (String::from("secondary_ohms"), figure(amount_text(ohms(secondary), "ohm").as_str(), "E", why.as_str())),
            (String::from("core"), data.figure("winding.core").map_err(broken)?.clone()),
            (String::from("winding"), data.figure("winding.between").map_err(broken)?.clone()),
            (String::from("area"), copy("area")?),
            (String::from("most_flux"), copy("most_flux")?),
            (String::from("core_loss"), copy("core_loss")?),
            (String::from("steep"), data.figure("winding.steep").map_err(broken)?.clone()),
        ]);
        let wound = Json::Object(vec![
            (String::from("part"), copy("part")?),
            (String::from("kind"), text("transformer")),
            (String::from("catalogue"), text(type_name.as_str())),
            (String::from("model"), model),
        ]);
        if let Some(types) = get_mut(device, "types") {
            put(types, key.as_str(), wound);
        }
        put(&mut touched[i].part, "type", text(key.as_str()));
        if let Some(stage) = get_mut(device, "stage") {
            put(stage, "magnetising", figure(amount_text(henries, "H").as_str(), "E", "hand-in"));
            put(stage, "primary", figure(format!("{} turns", g(primary)).as_str(), "K", "hand-in"));
            put(stage, "secondary", figure(format!("{} turns", g(secondary)).as_str(), "K", "hand-in"));
        }
        i += 1;
    }
    if let Some(stage) = get_mut(device, "stage") {
        put(stage, "phases", figure(format!("{} pieces", phases).as_str(), "K", "hand-in"));
    }
    Ok(())
}

/// The numbers of the program that the hand-in sets.
fn control(device: &mut Json, hand_in: &Json, data: &Data, faults: &mut Vec<String>) -> Result<(), Refused> {
    let said_all = match hand_in.get("control") {
        Some(control) => fields_of(control).to_vec(),
        None => Vec::new(),
    };
    for (name, said) in &said_all {
        let mut range = None;
        for (known, limits) in &data.family.control {
            if known.as_str() == name.as_str() {
                range = Some(limits);
            }
        }
        let range = match range {
            Some(range) => range,
            None => {
                faults.push(data.say("control_name", &[("said", crate::py::quoted(name.as_str()))]));
                continue;
            }
        };
        let unit = range.unit.as_str();
        let value = match amount(said, unit, range.least, range.most, format!("control.{}", name).as_str(), data, faults) {
            Some(value) => value,
            None => continue,
        };
        if name.as_str() == "switching" {
            let clock = match get(device, "chip").and_then(|chip| chip.get("clock")).and_then(si_of) {
                Some(clock) => clock,
                None => return Err(broken(String::from("the reference device has no chip.clock"))),
            };
            if let Some(stage) = get_mut(device, "stage") {
                put(stage, "switching", figure(amount_text(value, "Hz").as_str(), "K", "hand-in"));
            }
            if let Some(program) = get_mut(device, "control") {
                put(
                    program,
                    "timer",
                    figure(
                        format!("{} steps", round_even(clock / value)).as_str(),
                        "K",
                        format!("hand-in, {} MHz over the switching frequency", g(clock / 1e6)).as_str(),
                    ),
                );
            }
        } else {
            let written = if unit == "%" {
                format!("{} %", g(value * 100.0))
            } else if unit == "s" {
                amount_text(value, "s")
            } else {
                format!("{} {}", round_even(value), unit)
            };
            if let Some(program) = get_mut(device, "control") {
                put(program, name.as_str(), figure(written.as_str(), "K", "hand-in"));
            }
        }
    }
    Ok(())
}

/// The device file of a hand-in, or every reason why there is none.
pub fn build(data: &Data, hand_in: &Json) -> Result<Json, Refused> {
    let family = &data.family;
    let mut faults: Vec<String> = Vec::new();
    let mut device = data.given.reference.clone();
    // A hand-in may say its own shape, as a design does. Built as this family's it would be judged as something it isn't.
    if let Some(rig) = hand_in.get("rig") {
        if text_of(rig) != Some(RIG) {
            let named = text_of(rig).unwrap_or("something that is no name");
            return Err(Refused::Wrong(vec![data.say("rig", &[("named", String::from(named)), ("rig", String::from(RIG))])]));
        }
    }
    let given = match hand_in.get("parts") {
        Some(parts) if is_object(parts) && !fields_of(parts).is_empty() => parts.clone(),
        _ => return Err(Refused::Wrong(vec![data.say("no_parts", &[])])),
    };
    let (given, ignored) = without_gate_parts(&given, data);

    // What stays of the reference is the control board, as the family file lists it.
    let (board, inner, _, _) = board(&device, hand_in, data)?;
    put(&mut device, "parts", board);

    // The twin's own stations ask that each figure names a source that the file lists.
    if let Some(sources) = get_mut(&mut device, "sources") {
        put(sources, "hand-in", text("the hand-in that this file was built from"));
    }
    let board_names = names_of(get(&device, "parts"));
    let mut touched: Vec<Taken> = Vec::new();
    for (name, said) in &given {
        // The board's names carry a mark that a hand-in's could carry too, and then one part would take the other's
        // place. The brief asks for letters and digits, so such a name is refused as no name.
        if contains(&board_names, name.as_str()) {
            faults.push(data.say("part_name", &[("said", crate::py::quoted(name.as_str()))]));
            continue;
        }
        let (kind, part) = match take_part(name.as_str(), said, &inner, data, &mut faults)? {
            Some(taken) => taken,
            None => continue,
        };
        let key = said.get("type").and_then(text_of).unwrap_or("");
        if let Some(entry) = data.given.catalogue.get(key) {
            let known = match get(&device, "types") {
                Some(types) => has(types, key),
                None => false,
            };
            if !known {
                let made = a_type(key, entry, data)?;
                if let Some(types) = get_mut(&mut device, "types") {
                    put(types, key, made);
                }
            }
        }
        touched.push(Taken { name: name.clone(), kind, part });
    }
    for (name, made) in fields_of(data.figure("plain_types").map_err(broken)?) {
        if let Some(types) = get_mut(&mut device, "types") {
            if !has(types, name.as_str()) {
                put(types, name.as_str(), made.clone());
            }
        }
    }
    if !faults.is_empty() {
        return Err(Refused::Wrong(faults));
    }
    let faults = shape(&touched, data);
    if !faults.is_empty() {
        return Err(Refused::Wrong(faults));
    }
    wind(&mut device, &mut touched, data)?;
    let mut faults = Vec::new();
    control(&mut device, hand_in, data, &mut faults)?;
    if !faults.is_empty() {
        return Err(Refused::Wrong(faults));
    }

    for one in &touched {
        if let Some(parts) = get_mut(&mut device, "parts") {
            put(parts, one.name.as_str(), one.part.clone());
        }
    }
    nets(&mut device, &touched, data);
    let circuit = Circuit::new(&device, data);
    let faults = wrong_wires(&circuit, &touched, data);
    if !faults.is_empty() {
        return Err(Refused::Wrong(faults));
    }
    summed(&mut device, &circuit, &touched, data).map_err(broken)?;
    let longest = data.number("names.device_longest").map_err(broken)?;
    let unnamed = data.word("names.unnamed").map_err(broken)?;
    let said_name = match hand_in.get("name") {
        Some(name) => str_of(name),
        None => unnamed,
    };
    let mut name = String::new();
    for c in said_name.chars() {
        if (c.is_ascii_alphanumeric() || c == ' ' || c == '_' || c == '-') && (name.len() as f64) < longest {
            name.push(c);
        }
    }
    put(&mut device, "name", text(name.as_str()));
    put(&mut device, "about", text("A hand-in to the Bench. Nothing was built or measured."));
    let mut left = Vec::new();
    for name in ignored {
        left.push(Json::Text(name));
    }
    put(&mut device, "ignored", Json::List(left));

    // The promise of specs/Lib.antt, checked by holds.rt: the device holds each part of the hand-in that was kept,
    // and besides those only the board's.
    let mark = data.word("names.board_mark").map_err(broken)?;
    let mut kept = Vec::new();
    for (name, _) in &given {
        kept.push(name.clone());
    }
    let mut board_listed = Vec::new();
    for name in &family.board_parts {
        board_listed.push(format!("{}{}", name, mark));
    }
    let made = names_of(get(&device, "parts"));
    if !crate::holds::holds(made.as_slice(), kept.as_slice(), board_listed.as_slice()) {
        return Err(broken(String::from("the device holds other parts than the hand-in's and the board's")));
    }
    Ok(device)
}

/// The names of the parts of a device file.
fn names_of(parts: Option<&Json>) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(Json::Object(fields)) = parts {
        for (name, _) in fields {
            names.push(name.clone());
        }
    }
    names
}

/// The hand-in's nets join the file's list, and a net that only small resistors reach is inside a row of them.
fn nets(device: &mut Json, touched: &[Taken], data: &Data) {
    let mut known: Vec<String> = Vec::new();
    let mut kinds_before: Vec<(String, String)> = Vec::new();
    if let Some(list) = get(device, "nets") {
        for net in crate::obj::items_of(list) {
            let name = net.get("name").and_then(text_of).unwrap_or("");
            let kind = net.get("kind").and_then(text_of).unwrap_or("");
            known.push(String::from(name));
            kinds_before.push((String::from(name), String::from(kind)));
        }
    }
    let mut powered: Vec<String> = Vec::new();
    for one in touched {
        for (_, net) in taken_pins(&one.part) {
            if !contains(&powered, net.as_str()) {
                powered.push(net);
            }
        }
    }
    let mut new: Vec<String> = Vec::new();
    for net in &powered {
        if !contains(&known, net.as_str()) {
            new.push(net.clone());
        }
    }
    new.sort();
    if let Some(Json::List(list)) = get_mut(device, "nets") {
        for net in new {
            list.push(Json::Object(vec![(String::from("name"), Json::Text(net)), (String::from("kind"), text("live"))]));
        }
    }
    let circuit = Circuit::new(device, data);
    let drives = data.drives();
    if let Some(Json::List(list)) = get_mut(device, "nets") {
        for net in list.iter_mut() {
            let name = String::from(net.get("name").and_then(text_of).unwrap_or(""));
            if contains(&powered, name.as_str()) && !contains(&circuit.power, name.as_str()) && !contains(&drives, name.as_str()) {
                let mut reach = 0;
                let mut all_small = true;
                for one in touched {
                    let mut on = false;
                    for (_, pinned) in taken_pins(&one.part) {
                        if pinned.as_str() == name.as_str() {
                            on = true;
                        }
                    }
                    if on {
                        reach += 1;
                        if one.kind.as_str() != "res" {
                            all_small = false;
                        }
                    }
                }
                if reach > 0 && all_small {
                    put(net, "kind", text("divided"));
                }
            } else if contains(&powered, name.as_str()) {
                let mut was_divided = false;
                for (before, kind) in &kinds_before {
                    if before.as_str() == name.as_str() && kind.as_str() == "divided" {
                        was_divided = true;
                    }
                }
                if was_divided {
                    put(net, "kind", text("live"));
                }
            }
        }
    }
}
