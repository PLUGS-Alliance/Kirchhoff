//! A device file whose sums follow from its parts: what the trip station's rig takes for the link, the store, the filter
//! and the dividers. A port of `bench/family.py`'s `derive`.
//!
//! The file states these sums by hand, beside the parts. So a part could change, and the rig would go on with the old
//! figure. The dividers are rows of resistors through nets that the file calls divided; their resistance is found by a
//! depth-first walk, in the same order as the Python's, so that the same row is found.

use crate::circuit::Circuit;
use crate::data::Data;
use crate::obj::{contains, figure, get, get_mut, has, items_of, put, text_of};
use crate::py::text as amount_text;
use json::Json;

fn some_number(value: Option<f64>) -> bool {
    match value {
        Some(number) => number != 0.0,
        None => false,
    }
}

/// The resistance of a row of resistors from one net to another, through nets that the file calls divided.
fn chain(circuit: &Circuit, data: &Data, start: Option<String>, stop: Option<String>) -> Option<f64> {
    let mut inside: Vec<String> = Vec::new();
    for (name, kind) in &circuit.nets {
        if kind.as_str() == "divided" {
            inside.push(name.clone());
        }
    }
    let mut seen: Vec<Option<String>> = vec![start.clone()];
    let mut queue: Vec<(Option<String>, f64)> = vec![(start, 0.0)];
    while let Some((net, total)) = queue.pop() {
        for part in &circuit.parts {
            if part.kind.as_str() != "res" {
                continue;
            }
            let ohms = circuit.figure(part.name.as_str(), "ohms").unwrap_or(0.0);
            let (a, b) = circuit.ends(part, data);
            for (one, other) in [(a.clone(), b.clone()), (b, a)] {
                if one == net && !seen.contains(&other) && ohms != 0.0 {
                    if other == stop {
                        return Some(total + ohms);
                    }
                    let is_inside = match &other {
                        Some(name) => contains(&inside, name.as_str()),
                        None => false,
                    };
                    if is_inside {
                        seen.push(other.clone());
                        queue.push((other, total + ohms));
                    }
                }
            }
        }
    }
    None
}

/// The figure of a part, or 0 where it has none.
fn or_zero(circuit: &Circuit, name: &str, figure_name: &str) -> f64 {
    match circuit.figure(name, figure_name) {
        Ok(value) => value,
        Err(_) => 0.0,
    }
}

pub fn derive(device: &Json, data: &Data) -> Result<Json, String> {
    let family = &data.family;
    let mut device = device.clone();
    let circuit = Circuit::new(&device, data);
    let why = "design, summed over the parts";
    let k = |number: f64, unit: &str| figure(amount_text(number, unit).as_str(), "E", why);
    let larger = |a: f64, b: f64| if b > a { b } else { a };
    let number = |name: &str| data.number(format!("derive.{}", name).as_str());
    let across = |i: usize| -> Vec<Option<String>> {
        let (a, b) = circuit.ends(&circuit.parts[i], data);
        if a == b { vec![a] } else { vec![a, b] }
    };
    let holds = |nets: &[Option<String>], net: &str| nets.contains(&Some(String::from(net)));
    let leads = |net: &Option<String>, end: &str| match net {
        Some(net) => circuit.leads(&family.path, net.as_str(), end, data),
        None => false,
    };
    let mut caps = Vec::new();
    let mut coils = Vec::new();
    let mut chokes = Vec::new();
    let mut i = 0;
    while i < circuit.parts.len() {
        let kind = circuit.parts[i].kind.as_str();
        if kind == "cap" {
            caps.push(i);
        } else if kind == "coil" {
            coils.push(i);
        } else if kind == "choke" {
            chokes.push(i);
        }
        i += 1;
    }
    let mut link = 0.0;
    let mut store = 0.0;
    let mut filter = 0.0;
    for i in &caps {
        let nets = across(*i);
        let name = circuit.parts[*i].name.as_str();
        if holds(&nets, family.link.as_str()) && (holds(&nets, family.link_return.as_str()) || holds(&nets, family.bridge_return.as_str())) {
            link += or_zero(&circuit, name, "value");
        }
    }
    for i in &caps {
        let nets = across(*i);
        let name = circuit.parts[*i].name.as_str();
        if nets.len() == 2 && holds(&nets, family.panel.as_str()) && holds(&nets, family.panel_return.as_str()) {
            store += or_zero(&circuit, name, "value");
        }
    }
    for i in &caps {
        let nets = across(*i);
        let name = circuit.parts[*i].name.as_str();
        let mut to_line = 0;
        let mut to_neutral = 0;
        for net in &nets {
            if leads(net, family.line.as_str()) {
                to_line += 1;
            }
            if leads(net, family.neutral.as_str()) {
                to_neutral += 1;
            }
        }
        if to_line == 1 && to_neutral == 1 {
            filter += or_zero(&circuit, name, "value");
        }
    }
    let mut coil = 0.0;
    for i in &coils {
        let nets = across(*i);
        let mut reaches = false;
        for net in &nets {
            if leads(net, family.line.as_str()) || leads(net, family.neutral.as_str()) {
                reaches = true;
            }
        }
        if reaches {
            coil += circuit.figure(circuit.parts[*i].name.as_str(), "value")?;
        }
    }
    let mut leak = 0.0;
    for i in &chokes {
        leak += circuit.figure(circuit.parts[*i].name.as_str(), "value")?;
    }
    if let Some(stage) = get_mut(&mut device, "stage") {
        put(stage, "link", k(larger(link, number("least_link")?), "F"));
    }
    if let Some(panel) = get_mut(&mut device, "panel") {
        put(panel, "store", k(larger(store, number("least_store")?), "F"));
    }
    let leak_share = number("leak_share")?;
    if let Some(filter_figures) = get_mut(&mut device, "filter") {
        put(filter_figures, "coil", k(larger(coil, number("least_coil")?), "H"));
        put(filter_figures, "choke_leak", k(larger(leak * leak_share, number("least_leak")?), "H"));
        put(filter_figures, "capacitor", k(larger(filter, number("least_capacitor")?), "F"));
    }
    let shunt_type = data.word("derive.shunt_type")?;
    let mut conductance = 0.0;
    let mut shunts = 0;
    let mut i = 0;
    while i < circuit.parts.len() {
        let nets = across(i);
        if circuit.parts[i].type_name == shunt_type
            && nets.len() == 2
            && holds(&nets, family.bridge_return.as_str())
            && holds(&nets, family.link_return.as_str())
        {
            conductance += 1.0 / or_zero(&circuit, circuit.parts[i].name.as_str(), "ohms");
            shunts += 1;
        }
        i += 1;
    }
    if shunts > 0 {
        if let Some(sense) = get_mut(&mut device, "sense") {
            put(sense, "shunt", k(1.0 / conductance, "ohm"));
        }
    }

    let mut chip = None;
    for part in &circuit.parts {
        if chip.is_none() && part.kind.as_str() == "controller" {
            chip = Some(part);
        }
    }
    let chip = match chip {
        Some(chip) => chip,
        None => return Ok(device),
    };
    let pin = |name: &str| -> Option<String> {
        for (said, net) in &chip.pins {
            if said.as_str() == name {
                return net.clone();
            }
        }
        None
    };
    let sense = match get(&data.given.family, "sense") {
        Some(sense) => sense,
        None => return Err(String::from("the class's family file has no sense")),
    };
    let ground = sense.get("ground").and_then(text_of).map(String::from);
    let supply = sense.get("supply").and_then(text_of).map(String::from);
    let beside = |a: Option<f64>, b: Option<f64>| -> Option<f64> {
        if some_number(a) && some_number(b) {
            let (a, b) = (a.unwrap_or(0.0), b.unwrap_or(0.0));
            Some(a * b / (a + b))
        } else if some_number(a) {
            a
        } else {
            b
        }
    };
    let mut middle_pin = None;
    for read in items_of(sense.get("reads").unwrap_or(&Json::Null)) {
        let name = read.get("name").and_then(text_of).unwrap_or("");
        let at = read.get("pin").and_then(text_of).unwrap_or("");
        let is_middle = match read.get("middle") {
            Some(Json::Bool(true)) => true,
            _ => false,
        };
        if is_middle && middle_pin.is_none() {
            middle_pin = Some(String::from(at));
        }
        let mut top = None;
        for net in items_of(read.get("tops").unwrap_or(&Json::Null)) {
            if top.is_none() {
                let found = chain(&circuit, data, text_of(net).map(String::from), pin(at));
                if some_number(found) {
                    top = found;
                }
            }
        }
        let to_ground = chain(&circuit, data, pin(at), ground.clone());
        let to_supply = if is_middle { chain(&circuit, data, pin(at), supply.clone()) } else { None };
        let bottom = beside(to_ground, to_supply);
        let top_key = format!("{}_top", name);
        let bottom_key = format!("{}_bottom", name);
        if let Some(sensed) = get_mut(&mut device, "sense") {
            if let Some(top) = top {
                if top != 0.0 && has(sensed, top_key.as_str()) {
                    put(sensed, top_key.as_str(), k(top, "ohm"));
                }
            }
            if let Some(bottom) = bottom {
                if bottom != 0.0 && has(sensed, bottom_key.as_str()) {
                    put(sensed, bottom_key.as_str(), k(bottom, "ohm"));
                }
            }
        }
    }
    let middle_pin = match middle_pin {
        Some(middle) => middle,
        None => return Err(String::from("the class's family file reads no middle")),
    };
    let up = chain(&circuit, data, pin(middle_pin.as_str()), supply.clone());
    let down = chain(&circuit, data, pin(middle_pin.as_str()), ground.clone());
    let volts = number("supply_volts")?;
    if let (Some(up), Some(down)) = (up, down) {
        if up != 0.0 && down != 0.0 {
            if let Some(sensed) = get_mut(&mut device, "sense") {
                if has(sensed, "line_middle") {
                    put(sensed, "line_middle", k(volts * down / (up + down), "V"));
                }
            }
        }
    }
    Ok(device)
}
