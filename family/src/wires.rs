//! What anybody would see in the drawing before any simulation, and the sums that the trip station's rig takes. A port of
//! `bench/family.py`'s `wrong_wires` and `summed`.
//!
//! The rules are properties of the netlist as a graph: a net's ends, a part's pairs of current-carrying pins, the
//! whether ways through the joins of parts lead from one set of nets to another (`apart.rt`, proved), and ways between nets through parts of some kinds.

use crate::build::{pin_of, taken_pins, Taken};
use crate::circuit::Circuit;
use crate::data::Data;
use crate::obj::{contains, figure, get_mut, put};
use crate::py::text as amount_text;
use crate::apart::{apart, Join};
use json::Json;

/// The nets of the hand-in, numbered in the order that they are first met.
struct Numbered {
    names: Vec<String>,
}

impl Numbered {
    fn number(&mut self, net: &str) -> usize {
        let mut i = 0;
        while i < self.names.len() {
            if self.names[i].as_str() == net {
                return i;
            }
            i += 1;
        }
        self.names.push(String::from(net));
        i
    }
}

fn says(data: &Data, rule: &str, fills: &[(&str, String)], faults: &mut Vec<String>) {
    faults.push(data.say(rule, fills));
}

/// The refusals that the drawing alone shows, sorted and without repeats.
pub fn wrong_wires(circuit: &Circuit, touched: &[Taken], data: &Data) -> Vec<String> {
    let family = &data.family;
    let mut faults: Vec<String> = Vec::new();
    // How many pins stand on each net.
    let mut ends: Vec<(String, usize)> = Vec::new();
    for part in &circuit.parts {
        for (_, net) in &part.pins {
            if let Some(net) = net {
                let mut found = false;
                for entry in ends.iter_mut() {
                    if entry.0.as_str() == net.as_str() {
                        entry.1 += 1;
                        found = true;
                    }
                }
                if !found {
                    ends.push((net.clone(), 1));
                }
            }
        }
    }
    let count = |net: &str| {
        let mut n = 0;
        for (name, k) in &ends {
            if name.as_str() == net {
                n = *k;
            }
        }
        n
    };
    let drives = data.drives();
    for one in touched {
        let name = one.name.clone();
        let pins = taken_pins(&one.part);
        for (pin, net) in &pins {
            let drive_pin = contains(&family.drive_pins, pin.as_str());
            if contains(&drives, net.as_str()) {
                if !drive_pin {
                    says(data, "drive_only", &[("ref", name.clone()), ("pin", pin.clone()), ("net", net.clone())], &mut faults);
                }
            } else if drive_pin {
                says(data, "not_driven", &[("ref", name.clone()), ("pin", pin.clone()), ("net", net.clone())], &mut faults);
            } else if count(net.as_str()) < 2 {
                says(data, "alone", &[("ref", name.clone()), ("pin", pin.clone()), ("net", net.clone())], &mut faults);
            }
        }
        let pairs = data.pairs_of(one.kind.as_str());
        for (a, b) in &pairs {
            let (na, nb) = (pin_of(&one.part, a.as_str()), pin_of(&one.part, b.as_str()));
            if na == nb {
                says(data, "both_ends", &[("ref", name.clone()), ("net", na)], &mut faults);
            }
        }
        if one.kind.as_str() == "bulk" && !pairs.is_empty() {
            let (plus, minus) = (&pairs[0].0, &pairs[0].1);
            if pin_of(&one.part, plus.as_str()) != family.panel || pin_of(&one.part, minus.as_str()) != family.panel_return {
                says(
                    data,
                    "bulk_place",
                    &[("ref", name.clone()), ("panel", family.panel.clone()), ("panel_return", family.panel_return.clone())],
                    &mut faults,
                );
            }
        }
        if one.kind.as_str() == "core" && !pairs.is_empty() {
            let pin = &pairs[0].0;
            if pin_of(&one.part, pin.as_str()) != family.panel {
                says(data, "core_panel", &[("ref", name.clone()), ("pin", pin.clone()), ("panel", family.panel.clone())], &mut faults);
            }
        }
        if one.kind.as_str() == "fet-low" && !pairs.is_empty() {
            let pin = &pairs[0].1;
            if pin_of(&one.part, pin.as_str()) != family.panel_return {
                says(
                    data,
                    "low_source",
                    &[("ref", name.clone()), ("pin", pin.clone()), ("panel_return", family.panel_return.clone())],
                    &mut faults,
                );
            }
        }
    }
    for net in &family.given_nets {
        let mut on = false;
        for one in touched {
            for (_, pinned) in taken_pins(&one.part) {
                if pinned.as_str() == net.as_str() {
                    on = true;
                }
            }
        }
        if !on {
            says(data, "reach", &[("net", net.clone())], &mut faults);
        }
    }
    isolation(circuit, touched, data, &mut faults);
    bridge(circuit, touched, data, &mut faults);
    let mut has_shunt = false;
    for one in touched {
        if one.kind.as_str() == "shunt" {
            let mut nets = Vec::new();
            for (_, net) in taken_pins(&one.part) {
                if !contains(&nets, net.as_str()) {
                    nets.push(net);
                }
            }
            if nets.len() == 2 && contains(&nets, family.bridge_return.as_str()) && contains(&nets, family.link_return.as_str()) {
                has_shunt = true;
            }
        }
    }
    if !has_shunt {
        says(
            data,
            "shunt",
            &[("bridge_return", family.bridge_return.clone()), ("link_return", family.link_return.clone())],
            &mut faults,
        );
    }
    faults.sort();
    faults.dedup();
    faults
}

fn touched_kind<'a>(touched: &'a [Taken], name: &str) -> Option<&'a Taken> {
    for one in touched {
        if one.name.as_str() == name {
            return Some(one);
        }
    }
    None
}

/// The panel's side and the mains' side may meet only in a transformer or a capacitor that is made to keep them apart.
/// Each hand-in part joins nets, as `roles` in the family file says, and `apart` (proved in `apart.rt`) says whether
/// a way through those joins leads from the panel's nets to the mains'.
fn isolation(circuit: &Circuit, touched: &[Taken], data: &Data, faults: &mut Vec<String>) {
    let family = &data.family;
    let mut nets = Numbered { names: Vec::new() };
    for part in &circuit.parts {
        for (_, net) in &part.pins {
            if let Some(net) = net {
                nets.number(net.as_str());
            }
        }
    }
    let mut joins: Vec<Join> = Vec::new();
    for part in &circuit.parts {
        let one = match touched_kind(touched, part.name.as_str()) {
            Some(one) => one,
            None => continue,
        };
        let kind = one.kind.as_str();
        if contains(&family.joined_in_pairs, kind) || contains(&family.joins_nothing, kind) {
            continue;
        }
        let mut first: Option<usize> = None;
        for (pin, net) in &part.pins {
            if contains(&family.drive_pins, pin.as_str()) {
                continue;
            }
            if let Some(net) = net {
                let at = nets.number(net.as_str());
                match first {
                    Some(a) => joins.push(Join { a, b: at }),
                    None => first = Some(at),
                }
            }
        }
    }
    for one in touched {
        if contains(&family.joined_in_pairs, one.kind.as_str()) {
            for (a, b) in data.pairs_of(one.kind.as_str()) {
                let (na, nb) = (pin_of(&one.part, a.as_str()), pin_of(&one.part, b.as_str()));
                let (a, b) = (nets.number(na.as_str()), nets.number(nb.as_str()));
                joins.push(Join { a, b });
            }
        }
    }
    let panel = nets.number(family.panel.as_str());
    let panel_return = nets.number(family.panel_return.as_str());
    let line = nets.number(family.line.as_str());
    let link_return = nets.number(family.link_return.as_str());
    let count = nets.names.len();
    let isolated = apart(count, joins.as_slice(), &[panel], &[line, link_return])
        && apart(count, joins.as_slice(), &[panel_return], &[link_return]);
    if !isolated {
        faults.push(data.say("isolation", &[]));
    }
}

/// The bridge: each high gate drives a switch from the link, each low gate one to the bridge's return, and each half
/// meets in a net of its own that leads to its blade.
fn bridge(circuit: &Circuit, touched: &[Taken], data: &Data, faults: &mut Vec<String>) {
    let family = &data.family;
    let gate_pin = family.gate_pin.as_str();
    let pairs = data.pairs_of("fet-high");
    if pairs.is_empty() {
        return;
    }
    let (drain_pin, source_pin) = (pairs[0].0.clone(), pairs[0].1.clone());
    let mut middle: Vec<(usize, Vec<String>)> = Vec::new();
    for one in touched {
        if one.kind.as_str() != "fet-high" {
            continue;
        }
        let gate = pin_of(&one.part, gate_pin);
        let drain = pin_of(&one.part, drain_pin.as_str());
        let source = pin_of(&one.part, source_pin.as_str());
        let mut half = None;
        let mut high = false;
        let mut h = 0;
        while h < family.halves.len() {
            if family.halves[h].high == gate {
                half = Some(h);
                high = true;
            } else if family.halves[h].low == gate {
                half = Some(h);
            }
            h += 1;
        }
        if (high && drain != family.link) || (half.is_some() && !high && source != family.bridge_return) {
            if high {
                faults.push(data.say("high_drain", &[("ref", one.name.clone()), ("gate", gate.clone()), ("link", family.link.clone())]));
            } else {
                faults.push(data.say(
                    "low_source_bridge",
                    &[("ref", one.name.clone()), ("gate", gate.clone()), ("bridge_return", family.bridge_return.clone())],
                ));
            }
        }
        if let Some(h) = half {
            let net = if high { source } else { drain };
            let mut found = false;
            for entry in middle.iter_mut() {
                if entry.0 == h {
                    found = true;
                    if !contains(&entry.1, net.as_str()) {
                        entry.1.push(net.clone());
                    }
                }
            }
            if !found {
                middle.push((h, vec![net]));
            }
        }
    }
    let mut all: Vec<String> = Vec::new();
    let mut each_one = true;
    for (_, nets) in &middle {
        if nets.len() != 1 {
            each_one = false;
        }
        for net in nets {
            if !contains(&all, net.as_str()) {
                all.push(net.clone());
            }
        }
    }
    let halves = &family.halves;
    if !each_one || all.len() != halves.len() || halves.len() < 2 {
        let mut fills: Vec<(&str, String)> = Vec::new();
        if halves.len() >= 2 {
            fills.push(("high1", halves[0].high.clone()));
            fills.push(("low1", halves[0].low.clone()));
            fills.push(("high2", halves[1].high.clone()));
            fills.push(("low2", halves[1].low.clone()));
        }
        faults.push(data.say("halves_meet", &fills));
        return;
    }
    let mut leads = true;
    for (h, nets) in &middle {
        if !circuit.leads(&family.path, nets[0].as_str(), halves[*h].blade.as_str(), data) {
            leads = false;
        }
    }
    if !leads {
        faults.push(data.say(
            "halves_lead",
            &[
                ("half1", halves[0].name.clone()),
                ("blade1", halves[0].blade.clone()),
                ("half2", halves[1].name.clone()),
                ("blade2", halves[1].blade.clone()),
            ],
        ));
    }
}

/// The figures that the trip station's rig takes as sums: the link, the filter, the store.
pub fn summed(device: &mut Json, circuit: &Circuit, touched: &[Taken], data: &Data) -> Result<(), String> {
    let family = &data.family;
    let why = "hand-in, summed over its parts";
    let k = |number: f64, unit: &str| figure(amount_text(number, unit).as_str(), "E", why);
    let of = |kinds: &[&str]| {
        let mut out: Vec<String> = Vec::new();
        for one in touched {
            if kinds.contains(&one.kind.as_str()) {
                out.push(one.name.clone());
            }
        }
        out
    };
    let farads = |name: &str| -> Result<f64, String> {
        let has_value = match circuit.index(name) {
            Some(i) => circuit.parts[i].raw.get("value").is_some(),
            None => false,
        };
        if has_value { circuit.figure(name, "value") } else { circuit.figure(name, "capacitance") }
    };
    let across = |name: &str| -> Vec<String> {
        let mut out = Vec::new();
        for net in circuit.across(name) {
            out.push(net.unwrap_or_else(|| String::from("\u{0}")));
        }
        out
    };
    let is_pair = |nets: &[String], a: &str, b: &str| nets.len() == 2 && contains(nets, a) && contains(nets, b);
    let caps = of(&["film-x2", "ceramic", "bulk"]);
    let mut link = 0.0;
    let mut store = 0.0;
    let mut filter = 0.0;
    for name in &caps {
        let nets = across(name.as_str());
        if is_pair(&nets, family.link.as_str(), family.link_return.as_str()) || is_pair(&nets, family.link.as_str(), family.bridge_return.as_str()) {
            link += farads(name.as_str())?;
        }
    }
    for name in &caps {
        let nets = across(name.as_str());
        if is_pair(&nets, family.panel.as_str(), family.panel_return.as_str()) {
            store += farads(name.as_str())?;
        }
    }
    for name in &caps {
        let nets = across(name.as_str());
        let mut to_line = 0;
        let mut to_neutral = 0;
        for net in &nets {
            if circuit.leads(&family.path, net.as_str(), family.line.as_str(), data) {
                to_line += 1;
            }
            if circuit.leads(&family.path, net.as_str(), family.neutral.as_str(), data) {
                to_neutral += 1;
            }
        }
        if to_line == 1 && to_neutral == 1 {
            filter += farads(name.as_str())?;
        }
    }
    let mut coils = 0.0;
    for name in of(&["coil"]) {
        coils += circuit.figure(name.as_str(), "inductance")?;
    }
    let chokes = of(&["choke"]);
    let bridge = of(&["fet-high"]);
    let mut sum_coil = 0.0;
    for name in of(&["coil"]) {
        sum_coil += circuit.figure(name.as_str(), "series")?;
    }
    let mut sum_choke = 0.0;
    for name in &chokes {
        sum_choke += 2.0 * circuit.figure(name.as_str(), "series")?;
    }
    let mut sum_fuse = 0.0;
    for name in of(&["fuse"]) {
        sum_fuse += circuit.figure(name.as_str(), "series")?;
    }
    let most_contact = data.number("sums.most_contact")?;
    let mut sum_relay = 0.0;
    for name in of(&["relay"]) {
        let contact = circuit.figure(name.as_str(), "contact_ohms")?;
        sum_relay += if most_contact < contact { most_contact } else { contact };
    }
    let mut sum_shunt = 0.0;
    for name in of(&["shunt"]) {
        sum_shunt += circuit.figure(name.as_str(), "ohms")?;
    }
    let mut ohms = sum_coil + sum_choke + sum_fuse;
    ohms += sum_relay + sum_shunt;
    let larger = |a: f64, b: f64| if b > a { b } else { a };
    let least_link = data.number("sums.least_link")?;
    let least_store = data.number("sums.least_store")?;
    if let Some(stage) = get_mut(device, "stage") {
        put(stage, "link", k(larger(link, least_link), "F"));
    }
    if let Some(panel) = get_mut(device, "panel") {
        put(panel, "store", k(larger(store, least_store), "F"));
    }
    let mut leak = 0.0;
    for name in &chokes {
        leak += circuit.figure(name.as_str(), "leak")?;
    }
    let mut hottest: Option<f64> = None;
    for name in &bridge {
        let on = circuit.figure(name.as_str(), "on_hot")?;
        hottest = match hottest {
            Some(most) => Some(larger(most, on)),
            None => Some(on),
        };
    }
    let per_pair = data.number("sums.switches_per_pair")? as usize;
    let pairs = if bridge.len() / per_pair > 1 { bridge.len() / per_pair } else { 1 };
    let bridge_ohms = 2.0 * hottest.unwrap_or(0.0) / (pairs as f64);
    let filter_figures = Json::Object(vec![
        (String::from("coil"), k(larger(coils, data.number("sums.least_coil")?), "H")),
        (String::from("choke_leak"), k(larger(leak, data.number("sums.least_leak")?), "H")),
        (String::from("resistance"), k(ohms, "ohm")),
        (String::from("capacitor"), k(larger(filter, data.number("sums.least_capacitor")?), "F")),
        (String::from("bridge_resistance"), k(bridge_ohms, "ohm")),
    ]);
    crate::obj::put(device, "filter", filter_figures);
    let mut shunt = None;
    for one in touched {
        if one.kind.as_str() == "shunt" && shunt.is_none() {
            let nets = across(one.name.as_str());
            if is_pair(&nets, family.bridge_return.as_str(), family.link_return.as_str()) {
                shunt = Some(one.name.clone());
            }
        }
    }
    let shunt = match shunt {
        Some(shunt) => shunt,
        None => return Err(String::from("no shunt stands from the bridge's return to the link's return")),
    };
    let ohms = circuit.figure(shunt.as_str(), "ohms")?;
    if let Some(sense) = get_mut(device, "sense") {
        put(sense, "shunt", k(ohms, "ohm"));
    }
    Ok(())
}
