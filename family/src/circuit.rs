//! A device file as a graph: each part joins some of its pins' nets for the main current. The builder asks a few
//! questions of it, as `bench/deck.py`'s `Circuit` answers them: a part's kind and figures, the nets that the main
//! current reaches from the panel and the mains, and whether a way leads from one net to another through parts of some
//! kinds. Which pins carry a kind's current comes from `family/pins.json`, and what a type is from `bench/kinds.json`.

use crate::data::Data;
use crate::obj::{contains, fields_of, get, text_of};
use crate::py::si_of;
use json::Json;

pub struct Part {
    pub name: String,
    pub type_name: String,
    pub kind: String,
    pub pins: Vec<(String, Option<String>)>,
    pub raw: Json,
}

pub struct Circuit {
    pub parts: Vec<Part>,
    pub types: Json,
    pub nets: Vec<(String, String)>,
    pub power: Vec<String>,
}

fn lookup(list: &[(String, String)], name: &str) -> Option<String> {
    for (key, value) in list {
        if key.as_str() == name {
            return Some(value.clone());
        }
    }
    None
}

/// What a type of part is: the kind that the device file gives it, read through `bench/kinds.json`.
pub fn kind_of(type_name: &str, types: &Json, data: &Data) -> String {
    let mut said = String::from(type_name);
    if let Some(entry) = types.get(type_name) {
        if let Some(Json::Text(kind)) = entry.get("kind") {
            if !kind.is_empty() {
                said = kind.clone();
            }
        }
    }
    if let Some(kind) = lookup(&data.kinds.catalogue, said.as_str()) {
        return kind;
    }
    if let Some(kind) = lookup(&data.kinds.types, said.as_str()) {
        return kind;
    }
    for (_, kind) in &data.kinds.types {
        if kind.as_str() == said.as_str() {
            return said;
        }
    }
    String::from("other")
}

fn pin_net(pins: &[(String, Option<String>)], pin: &str) -> Option<Option<String>> {
    for (name, net) in pins {
        if name.as_str() == pin {
            return Some(net.clone());
        }
    }
    None
}

impl Circuit {
    pub fn new(device: &Json, data: &Data) -> Circuit {
        let types = match get(device, "types") {
            Some(types) => types.clone(),
            None => Json::Object(Vec::new()),
        };
        let mut parts = Vec::new();
        if let Some(all) = get(device, "parts") {
            for (name, raw) in fields_of(all) {
                let type_name = match raw.get("type") {
                    Some(Json::Text(said)) => said.clone(),
                    _ => String::new(),
                };
                let mut pins = Vec::new();
                if let Some(said) = raw.get("pins") {
                    for (pin, net) in fields_of(said) {
                        pins.push((pin.clone(), text_of(net).map(String::from)));
                    }
                }
                let kind = kind_of(type_name.as_str(), &types, data);
                parts.push(Part { name: name.clone(), type_name, kind, pins, raw: raw.clone() });
            }
        }
        let mut nets = Vec::new();
        if let Some(all) = get(device, "nets") {
            for net in crate::obj::items_of(all) {
                let name = net.get("name").and_then(text_of).unwrap_or("");
                let kind = net.get("kind").and_then(text_of).unwrap_or("");
                nets.push((String::from(name), String::from(kind)));
            }
        }
        let mut circuit = Circuit { parts, types, nets, power: Vec::new() };
        circuit.power = circuit.reached(data);
        circuit
    }

    pub fn index(&self, name: &str) -> Option<usize> {
        let mut i = 0;
        while i < self.parts.len() {
            if self.parts[i].name.as_str() == name {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    /// The two power pins of a part with two of them.
    pub fn ends(&self, part: &Part, data: &Data) -> (Option<String>, Option<String>) {
        for (kind, (a, b)) in &data.pins.ends {
            if kind.as_str() == part.kind.as_str() {
                if let Some(first) = pin_net(&part.pins, a.as_str()) {
                    return (first, pin_net(&part.pins, b.as_str()).unwrap_or(None));
                }
            }
        }
        let otherwise = &data.pins.ends_otherwise;
        let mut i = 0;
        while i + 1 < otherwise.len() {
            if let Some(first) = pin_net(&part.pins, otherwise[i].0.as_str()) {
                return (first, pin_net(&part.pins, otherwise[i].1.as_str()).unwrap_or(None));
            }
            i += 1;
        }
        if otherwise.is_empty() {
            return (None, None);
        }
        let last = &otherwise[otherwise.len() - 1];
        (pin_net(&part.pins, last.0.as_str()).unwrap_or(None), pin_net(&part.pins, last.1.as_str()).unwrap_or(None))
    }

    /// The pairs of nets that a part joins for the main current.
    pub fn joins(&self, part: &Part, data: &Data) -> Vec<(Option<String>, Option<String>)> {
        let mut out = Vec::new();
        if contains(&data.pins.types_without, part.type_name.as_str()) {
            return out;
        }
        for (kind, pairs) in &data.pins.joins {
            if kind.as_str() == part.kind.as_str() {
                for (a, b) in pairs {
                    out.push((pin_net(&part.pins, a.as_str()).unwrap_or(None), pin_net(&part.pins, b.as_str()).unwrap_or(None)));
                }
                return out;
            }
        }
        if contains(&data.pins.joins_by_ends, part.kind.as_str()) || contains(&data.pins.types_by_ends, part.type_name.as_str()) {
            out.push(self.ends(part, data));
        }
        out
    }

    /// The nets that the main current can reach from the panel and from the mains.
    fn reached(&self, data: &Data) -> Vec<String> {
        let mut riding = Vec::new();
        for (name, kind) in &self.nets {
            if kind.as_str() == "riding" {
                riding.push(name.clone());
            }
        }
        let family = &data.family;
        let mut found = vec![family.panel.clone(), family.panel_return.clone(), family.line.clone(), family.neutral.clone()];
        let mut grown = true;
        while grown {
            grown = false;
            for part in &self.parts {
                for (a, b) in self.joins(part, data) {
                    if let (Some(a), Some(b)) = (a, b) {
                        if contains(&riding, a.as_str()) || contains(&riding, b.as_str()) {
                            continue;
                        }
                        let has_a = contains(&found, a.as_str());
                        let has_b = contains(&found, b.as_str());
                        if has_a != has_b {
                            if !has_a {
                                found.push(a);
                            }
                            if !has_b {
                                found.push(b);
                            }
                            grown = true;
                        }
                    }
                }
            }
        }
        found
    }

    /// Whether a way leads from one net to another through parts of these kinds.
    pub fn leads(&self, kinds: &[String], start: &str, stop: &str, data: &Data) -> bool {
        let mut seen = vec![String::from(start)];
        let mut queue = vec![String::from(start)];
        let mut at = 0;
        while at < queue.len() {
            let net = queue[at].clone();
            at += 1;
            if net.as_str() == stop {
                return true;
            }
            for part in &self.parts {
                if !contains(kinds, part.kind.as_str()) {
                    continue;
                }
                for (a, b) in self.joins(part, data) {
                    for (one, other) in [(a.clone(), b.clone()), (b, a)] {
                        if let (Some(one), Some(other)) = (one, other) {
                            if one.as_str() == net.as_str() && !contains(&seen, other.as_str()) {
                                seen.push(other.clone());
                                queue.push(other);
                            }
                        }
                    }
                }
            }
        }
        false
    }

    /// A figure of a part: from the part itself, or from its type's model, its heat, or the type.
    pub fn figure(&self, name: &str, figure: &str) -> Result<f64, String> {
        let part = match self.index(name) {
            Some(i) => &self.parts[i],
            None => return Err(format!("there is no part {}", name)),
        };
        let mut places: Vec<&Json> = vec![&part.raw];
        let kind = match self.types.get(part.type_name.as_str()) {
            Some(kind) => kind,
            None => return Err(format!("{} has the type {}, which the file lacks", name, part.type_name)),
        };
        if let Some(model) = kind.get("model") {
            places.push(model);
        }
        if let Some(heat) = kind.get("heat") {
            places.push(heat);
        }
        places.push(kind);
        for place in places {
            if let Some(value) = place.get(figure) {
                return match si_of(value) {
                    Some(number) => Ok(number),
                    None => Err(format!("{}'s {} is no amount", name, figure)),
                };
            }
        }
        Err(format!("{} ({}) has no figure {}", name, part.type_name, figure))
    }

    /// The nets of a part's pins, without repeats.
    pub fn across(&self, name: &str) -> Vec<Option<String>> {
        let mut out: Vec<Option<String>> = Vec::new();
        if let Some(i) = self.index(name) {
            for (_, net) in &self.parts[i].pins {
                let mut seen = false;
                for other in &out {
                    if *other == *net {
                        seen = true;
                    }
                }
                if !seen {
                    out.push(net.clone());
                }
            }
        }
        out
    }
}
