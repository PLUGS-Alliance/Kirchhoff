//! A net list, and the counts that need nothing but it.

use pyjson::Value;

use crate::{cut, flat, Reading};

pub struct Part {
    pub name: String,
    /// Its type, with its value if it has one: what a buyer would call a different line of the bill.
    pub kind: String,
    /// The net of each pin that is joined to one.
    pub pins: Vec<usize>,
}

pub struct NetList {
    pub parts: Vec<Part>,
    pub nets: Vec<String>,
}

fn place(names: &mut Vec<String>, name: &str) -> usize {
    let mut i = 0;
    while i < names.len() {
        if names[i].as_str() == name {
            return i;
        }
        i += 1;
    }
    names.push(String::from(name));
    i
}

/// Reads `{"parts": {name: {"type", "value"?, "pins": {pin: net or null}}}}`, or the same under `design`.
pub fn read(given: &Value) -> Result<NetList, String> {
    let given = match given.get("design") {
        Some(design) => design,
        None => given,
    };
    let Some(parts) = given.get("parts").and_then(|p| p.fields()) else {
        return Err(String::from("there is no object `parts`"));
    };
    let mut list = NetList { parts: Vec::new(), nets: Vec::new() };
    for (name, part) in parts {
        let mut kind = match part.get("type") {
            Some(kind) => pyjson::str_of(kind),
            None => return Err(format!("part {} has no type", name)),
        };
        if let Some(value) = part.get("value") {
            kind.push(' ');
            kind.push_str(&pyjson::str_of(value));
        }
        let Some(pins) = part.get("pins").and_then(|p| p.fields()) else {
            return Err(format!("part {} has no object `pins`", name));
        };
        let mut nets = Vec::new();
        for (_, net) in pins {
            if let Some(net) = net.as_text() {
                nets.push(place(&mut list.nets, net));
            }
        }
        list.parts.push(Part { name: name.clone(), kind, pins: nets });
    }
    if list.parts.is_empty() {
        return Err(String::from("`parts` is empty"));
    }
    Ok(list)
}

impl NetList {
    /// The nets that each part touches, each once.
    pub fn touches(&self) -> Vec<Vec<usize>> {
        let mut all = Vec::new();
        for part in &self.parts {
            let mut nets: Vec<usize> = Vec::new();
            for net in &part.pins {
                if !nets.contains(net) {
                    nets.push(*net);
                }
            }
            all.push(nets);
        }
        all
    }

    /// The part-net graph: a point for each part, then one for each net, and a join where a part touches a net.
    pub fn graph(&self) -> flat::Graph {
        let mut edges = Vec::new();
        let mut part = 0;
        for nets in self.touches() {
            for net in nets {
                edges.push((part, self.parts.len() + net));
            }
            part += 1;
        }
        flat::Graph { points: self.parts.len() + self.nets.len(), edges }
    }
}

/// Every measure of a net list. `seed` starts the searches, so that a run can be repeated.
pub fn measure(list: &NetList, seed: u64) -> Vec<Reading> {
    let mut on = Vec::new();
    for _ in &list.nets {
        on.push(0usize);
    }
    let mut pins = 0usize;
    let mut kinds: Vec<String> = Vec::new();
    for part in &list.parts {
        for net in &part.pins {
            on[*net] += 1;
            pins += 1;
        }
        place(&mut kinds, &part.kind);
    }
    let mut widest = 0;
    for count in &on {
        if *count > widest {
            widest = *count;
        }
    }
    let graph = list.graph();
    let loops = graph.edges.len() + graph.pieces() - graph.points;
    let mut all = Vec::new();
    all.push(Reading::counted("parts", list.parts.len() as f64));
    all.push(Reading::counted("nets", list.nets.len() as f64));
    all.push(Reading::counted("pins", pins as f64));
    if list.nets.is_empty() {
        all.push(Reading::unknown("pins_per_net", "no pin is on a net"));
    } else {
        all.push(Reading::counted("pins_per_net", pins as f64 / list.nets.len() as f64));
    }
    all.push(Reading::counted("widest_net", widest as f64));
    all.push(Reading::counted("kinds", kinds.len() as f64));
    all.push(Reading::counted("loops", loops as f64));
    let jumps = flat::jumps(&graph, seed);
    all.push(Reading::counted("flat", if jumps.most == 0 { 1.0 } else { 0.0 }));
    all.push(Reading {
        name: "jumps",
        value: Some(jumps.most as f64),
        low: Some(jumps.least as f64),
        high: Some(jumps.most as f64),
        mark: if jumps.least == jumps.most { "K" } else { "E" },
        how: format!("least: Euler's bound on each block; most: the best of {} orders of joining, seed {}", flat::ORDERS, seed),
    });
    all.push(cut::halves(list, seed));
    all.push(cut::rent(list, seed));
    all
}
