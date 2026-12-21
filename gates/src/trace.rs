//! Rules 17 to 21 of the control board, as `bench/small.py`'s `trace` judges them: each order of the program, followed from the
//! chip to the switch that it moves, and each reading back to what it measures.
//!
//! The trip station runs the program against a model of the power stage that takes for granted that the two are joined as they
//! should be. This is where that is checked.

use crate::amount::{round_to, si};
use crate::circuit::{net, truthy, Net, Nets};
use crate::data::{has, path};
use crate::small::{on_net, on_part, walk, Board, Edge};
use json::Json;

struct Lines {
    small_ones: Vec<Edge>,
    power: Vec<Edge>,
    contacts: Vec<Edge>,
    terminal_l: Net,
    terminal_n: Net,
    /// The line's own name, which board.json's orders and reads give as their side.
    line: String,
}

impl Lines {
    fn terminal(&self, side: &str) -> Net {
        if side == self.line.as_str() { self.terminal_l.clone() } else { self.terminal_n.clone() }
    }
}

/// Every gate that an order on this net comes to, through drivers and small resistors.
fn reached(b: &Board, lines: &Lines, start: &Net) -> Result<Vec<String>, String> {
    let c = b.c;
    let mut nets = walk(start, &lines.small_ones);
    for p in &c.parts {
        for (going, coming) in [("INA", "OUTA"), ("INB", "OUTB")] {
            if nets.has(&p.pin(going)) && truthy(&p.pin(coming)) {
                nets = nets.union(&walk(&p.pin_strict(coming)?, &lines.small_ones));
            }
        }
    }
    let mut out = Vec::new();
    for name in c.of(&["fet-low", "fet-high", "fet-small"]) {
        if let Some(p) = c.part(name.as_str()) {
            if nets.has(&p.pin_strict(c.roles.gate_pin.as_str())?) {
                out.push(name.clone());
            }
        }
    }
    Ok(out)
}

pub fn trace(b: &mut Board, at: usize) -> Result<(), String> {
    let c = b.c;
    let roles = &c.roles;
    let chip = b.part(at);
    let mut small_ones = Vec::new();
    for r in &b.resistors {
        if r.ohms <= 1e3 {
            small_ones.push(r.clone());
        }
    }
    let mut power = Vec::new();
    for p in &c.parts {
        if p.kind.as_str() == "coil" || p.kind.as_str() == "fuse" {
            let (a, z) = p.ends()?;
            power.push(Edge { part: p.name.clone(), a, b: z, ohms: 0.0 });
        }
    }
    for p in &c.parts {
        if p.kind.as_str() == "choke" {
            for (one, other) in c.kinds.join_pins(p.kind.as_str())? {
                power.push(Edge { part: p.name.clone(), a: p.pin_strict(one.as_str())?, b: p.pin_strict(other.as_str())?, ohms: 0.0 });
            }
        }
    }
    let mut contacts = Vec::new();
    for name in c.of(&["relay"]) {
        if let Some(p) = c.part(name.as_str()) {
            let (one, other) = c.kinds.end_pins(p.kind.as_str())?;
            contacts.push(Edge { part: name.clone(), a: p.pin_strict(one.as_str())?, b: p.pin_strict(other.as_str())?, ohms: 0.0 });
        }
    }
    let shunts = b.shunts()?;
    let mut terminal_l = net(roles.line.as_str());
    let mut terminal_n = net(roles.neutral.as_str());
    for p in &c.parts {
        if p.type_name.as_str() == "mains-terminal" {
            let blades = c.kinds.join_pins(p.kind.as_str())?;
            terminal_l = p.pin(blades[0].0.as_str());
            terminal_n = p.pin(blades[0].1.as_str());
            break;
        }
    }
    let lines = Lines { small_ones, power, contacts, terminal_l, terminal_n, line: roles.line.clone() };
    let pins = chip.pins.clone();
    let has_net = |name: &str| -> Net {
        for (_, place) in &pins {
            if *place == net(name) {
                return net(name);
            }
        }
        None
    };

    // 17. Each order comes to one switch, the right one.
    let mut grounding = Vec::new();
    for r in &b.ties {
        if !shunts.contains(&r.part) {
            grounding.push(r.clone());
        }
    }
    let ground = walk(&net(roles.ground.as_str()), &grounding);
    let mut both_ways = lines.power.clone();
    both_ways.extend(lines.contacts.clone());
    let orders = b.facts.orders.clone();
    for (order, role, side) in &orders {
        let (order, role, side) = (order.as_str(), role.as_str(), side.as_str());
        let place = has_net(order);
        let moved = if truthy(&place) { reached(b, &lines, &place)? } else { Vec::new() };
        let mut right = 0usize;
        for name in &moved {
            let p = match c.part(name.as_str()) {
                Some(found) => found,
                None => continue,
            };
            if role == "phase" && p.kind.as_str() == "fet-low" {
                for t in c.of(&["transformer"]) {
                    if let Some(found) = c.part(t.as_str()) {
                        // The primary's switched end, and the switch's drain.
                        let switched = c.kinds.join_pins(found.kind.as_str())?[0].1.clone();
                        let drain = c.kinds.end_pins(p.kind.as_str())?.0;
                        if found.pin_strict(switched.as_str())? == p.pin_strict(drain.as_str())? {
                            right += 1;
                        }
                    }
                }
            }
            let (drain, source) = if p.kind.as_str() == "fet-high" { c.kinds.end_pins(p.kind.as_str())? } else { (String::new(), String::new()) };
            if (role == "high" || role == "low") && p.kind.as_str() == "fet-high" && ((p.pin_strict(drain.as_str())? == net(roles.link.as_str())) == (role == "high")) {
                let middle = if role == "high" { p.pin_strict(source.as_str())? } else { p.pin_strict(drain.as_str())? };
                if walk(&middle, &both_ways).has(&lines.terminal(side)) {
                    right += 1;
                }
            }
            if role == "relay" && p.kind.as_str() == "fet-small" {
                for r in c.of(&["relay"]) {
                    if let Some(relay) = c.part(r.as_str()) {
                        let drain = p.pin_strict(c.kinds.end_pins(p.kind.as_str())?.0.as_str())?;
                        if drain == relay.pin(roles.relay_coil.0.as_str()) || drain == relay.pin(roles.relay_coil.1.as_str()) {
                            let (one, other) = c.kinds.end_pins(relay.kind.as_str())?;
                            let reach = walk(&relay.pin_strict(one.as_str())?, &lines.power).union(&walk(&relay.pin_strict(other.as_str())?, &lines.power));
                            if reach.has(&lines.terminal(side)) {
                                right += 1;
                            }
                        }
                    }
                }
            }
        }
        let name = match role {
            "phase" => format!("the switch of phase {}", if side == "0" { "1" } else { "2" }),
            "high" => format!("the upper switch on the side of {}", side),
            "low" => format!("the lower switch on the side of {}", side),
            _ => format!("the relay of {}", side),
        };
        let mut on = vec![on_part(&chip.name)];
        if truthy(&place) {
            on.push(on_net(&place));
        }
        for name in &moved {
            on.push(on_part(name));
        }
        let most = if right > 1 { right } else { 1 };
        let value = if moved.len() <= most { right as f64 } else { 0.0 };
        b.add(on, format!("switches that its order for {} moves, and no other", name), value, 1.0, "", false);
    }
    // The orders of the phases, in board.json's order.
    let mut phases: Vec<Vec<String>> = Vec::new();
    for (order, role, _) in &orders {
        if role.as_str() != "phase" {
            continue;
        }
        let place = has_net(order.as_str());
        if truthy(&place) {
            phases.push(reached(b, &lines, &place)?);
        }
    }
    if phases.len() == 2 && c.of(&["fet-low"]).len() > 1 {
        let distinct = if phases[0] == phases[1] { 1.0 } else { 2.0 };
        b.add(vec![on_part(&chip.name)], String::from("phases that have an order of their own"), distinct, 2.0, "", false);
    }

    // 18. Each reading comes from what the program takes it for.
    let mut rows = Vec::new();
    for r in &b.resistors {
        if r.ohms > 1e3 {
            rows.push(r.clone());
        }
    }
    let mut fuse_power = Vec::new();
    for edge in &lines.power {
        if let Some(p) = c.part(edge.part.as_str()) {
            if p.kind.as_str() == "fuse" {
                fuse_power.push(edge.clone());
            }
        }
    }
    let divided = |name: &Net| -> Result<bool, String> {
        match name {
            Some(n) => {
                if !c.has_net(n.as_str()) {
                    return Err(format!("KeyError: '{}'", n));
                }
                Ok(c.net_kind(n.as_str()).as_deref() == Some("divided"))
            }
            None => Err(String::from("KeyError: None")),
        }
    };
    let reads = b.facts.reads.clone();
    for (reading, name, side) in &reads {
        let (reading, name, side) = (reading.as_str(), name.as_str(), side.as_str());
        let begin = has_net(reading);
        let mut home = ground.clone();
        home.add(&net(roles.supply.as_str()));
        let mut seen = Nets::new();
        seen.add(&begin);
        let mut queue = vec![begin.clone()];
        while let Some(here) = queue.pop() {
            for r in &rows {
                let other = if r.a == here {
                    r.b.clone()
                } else if r.b == here {
                    r.a.clone()
                } else {
                    None
                };
                if truthy(&other) && !seen.has(&other) && !home.has(&other) {
                    seen.add(&other);
                    if divided(&other)? {
                        queue.push(other);
                    }
                }
            }
        }
        let mut ends = Vec::new();
        for n in &seen.items {
            if *n != begin && !divided(n)? {
                ends.push(n.clone());
            }
        }
        let at_terminal = side == roles.line.as_str() || side == roles.neutral.as_str();
        let asks = if at_terminal { lines.terminal(side) } else { net(side) };
        let mut found = false;
        for end in &ends {
            if walk(end, &fuse_power).has(&asks) {
                found = true;
                break;
            }
        }
        let what = if at_terminal { format!("whether it reads {} on the house's side of the relays", name) } else { format!("whether it reads {}", name) };
        b.add(vec![on_part(&chip.name), on_net(&begin)], what, if found { 1.0 } else { 0.0 }, 1.0, "", false);
    }
    let current = has_net(roles.current.as_str());
    let mut shunted = Nets::new();
    for name in &shunts {
        if let Some(p) = c.part(name.as_str()) {
            let (a, z) = p.ends()?;
            shunted.add(&a);
            shunted.add(&z);
        }
    }
    let mut far = Nets::new();
    for r in &b.resistors {
        if r.touches(&current) {
            far.add(&r.other(&current));
        }
    }
    let mut shunted_off = Nets::new();
    for one in &shunted.items {
        if !ground.has(one) {
            shunted_off.add(one);
        }
    }
    let mut far_off = Nets::new();
    for one in &far.items {
        if !ground.has(one) {
            far_off.add(one);
        }
    }
    let reads_it = far_off.common(&shunted_off) > 0 || shunted_off.has(&current);
    b.add(vec![on_part(&chip.name), on_net(&current)], String::from("whether it reads the current at the far end of the shunt"), if reads_it { 1.0 } else { 0.0 }, 1.0, "", false);
    let heat = has_net(roles.heat.as_str());
    let mut both = 0usize;
    for p in &c.parts {
        if p.type_name.contains("thermistor") && p.touches(&heat) {
            let mut grounded = false;
            for (_, place) in &p.pins {
                if ground.has(place) {
                    grounded = true;
                }
            }
            if grounded {
                both += 1;
            }
        }
    }
    let above = b.resistors_between(&heat, &net(roles.supply.as_str())).len();
    b.add(vec![on_part(&chip.name), on_net(&heat)], String::from("thermistors between the pin for heat and ground, with a resistor above them"), (if both < above { both } else { above }) as f64, 1.0, "", false);

    // 19. What feeds a supply pin has a voltage that the pin can use.
    let mut volts: Vec<(Net, f64)> = Vec::new();
    fn put(volts: &mut Vec<(Net, f64)>, at: &Net, value: f64) {
        for row in volts.iter_mut() {
            if row.0 == *at {
                row.1 = value;
                return;
            }
        }
        volts.push((at.clone(), value));
    }
    fn get(volts: &Vec<(Net, f64)>, at: &Net) -> Option<f64> {
        for row in volts {
            if row.0 == *at {
                return Some(row.1);
            }
        }
        None
    }
    for i in 0..c.parts.len() {
        let p = &c.parts[i];
        for pin in &b.listed[i] {
            if pin.role.as_str() == "power_out" && truthy(&p.pin(pin.name.as_str())) {
                let least = match &pin.min {
                    Some(said) => si(said)?,
                    None => return Err(String::from("KeyError: 'min'")),
                };
                put(&mut volts, &p.pin_strict(pin.name.as_str())?, least);
            }
        }
    }
    if c.has_net(roles.panel.as_str()) {
        put(&mut volts, &net(roles.panel.as_str()), 22.0);
    }
    let near = b.passes()?;
    for (one, v) in volts.clone() {
        for other in walk(&one, &near).items {
            let before = match get(&volts, &other) {
                Some(x) => x,
                None => 0.0,
            };
            put(&mut volts, &other, if before > v { before } else { v });
        }
    }
    for name in c.of(&["diode"]) {
        if let Some(p) = c.part(name.as_str()) {
            let (a, k) = p.ends()?;
            if let Some(anode) = get(&volts, &a) {
                if get(&volts, &k).is_none() {
                    put(&mut volts, &k, anode - 1.0);
                }
            }
        }
    }
    for i in 0..c.parts.len() {
        let p = &c.parts[i];
        for pin in b.listed[i].clone() {
            let place = p.pin(pin.name.as_str());
            let said = match &pin.min {
                Some(Json::Text(t)) => !t.is_empty(),
                Some(Json::List(all)) => !all.is_empty(),
                Some(Json::Number(_)) => true,
                Some(Json::Bool(yes)) => *yes,
                Some(Json::Object(all)) => !all.is_empty(),
                _ => false,
            };
            if pin.role.as_str() == "power_in" && said {
                if let Some(given) = get(&volts, &place) {
                    let least = match &pin.min {
                        Some(found) => si(found)?,
                        None => 0.0,
                    };
                    b.add(vec![on_part(&p.name), on_net(&place)], format!("the lowest voltage that comes to its pin {}", pin.name), given, least, "V", false);
                }
            }
        }
    }

    // 20. A driver keeps the two switches of one leg apart, and lets the two phases overlap.
    for p in &c.parts {
        if truthy(&p.pin("OUTA")) && truthy(&p.pin("OUTB")) && p.has_pin("DT") {
            let mut kinds: Vec<String> = Vec::new();
            for pin in ["INA", "INB"] {
                for m in reached(b, &lines, &p.pin(pin))? {
                    if let Some(found) = c.part(m.as_str()) {
                        if !kinds.contains(&found.kind) {
                            kinds.push(found.kind.clone());
                        }
                    }
                }
            }
            let pause = p.pin_strict("DT")?;
            if kinds.len() == 1 && kinds[0].as_str() == "fet-low" {
                b.add(vec![on_part(&p.name), on_net(&pause)], String::from("whether it lets its two phases overlap"), if pause == p.pin("VCCI") { 1.0 } else { 0.0 }, 1.0, "", false);
            }
            if kinds.len() == 1 && kinds[0].as_str() == "fet-high" {
                b.add(vec![on_part(&p.name), on_net(&pause)], String::from("whether it keeps the two switches of its leg apart"), if pause != p.pin("VCCI") { 1.0 } else { 0.0 }, 1.0, "", false);
            }
        }
    }

    // 21. The program may ask for enough current for the rated power at the lowest mains that counts as good, and it looks for
    // a welded contact for as long as the link takes to fill.
    let settings = path(&c.device, &["control"])?;
    if has(settings, "most_current") {
        let peak = round_to(si(path(&c.device, &["rating", "power"])?)? / (b.mains.low * si(path(&c.device, &["rating", "voltage"])?)?) * 2.0f64.sqrt(), 2);
        b.add(vec![String::from("device")], String::from("the most current that the program allows, beside the peak at rated power in the lowest good mains"), si(path(settings, &["most_current"])?)?, peak, "A", false);
    }
    if has(settings, "weld_check") {
        b.add(vec![String::from("device")], String::from("how long the program looks for a welded contact: two cycles of the mains"), si(path(settings, &["weld_check"])?)? * 1e3, 33.3, "ms", false);
    }
    Ok(())
}
