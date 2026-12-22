//! The questions that the Bench asks of a device file, as `bench/deck.py`'s `Circuit` asks them.
//!
//! A net is `Option<String>`: a pin that the file leaves empty (`null`) is `None`, and two such pins are the same net, as they
//! are in Python's sets. What a part does comes from its type through `bench/kinds.json`, and which of its pins carry the main
//! current comes from the same file, so no pin's name is written here. Which net plays which part comes from the family's
//! files through `Roles`, so no net's name is written here either.

use crate::amount::si;
use crate::data::{fields, items, text, text_at};
use crate::roles::Roles;
use json::Json;

pub type Net = Option<String>;

pub fn net(name: &str) -> Net {
    Some(String::from(name))
}

/// Python's truth of a net: there is one, and its name isn't empty.
pub fn truthy(net: &Net) -> bool {
    match net {
        Some(name) => !name.is_empty(),
        None => false,
    }
}

/// A set of nets, in the order they came, as small as Python's `set` needs here.
#[derive(Clone)]
pub struct Nets {
    pub items: Vec<Net>,
}

impl Nets {
    pub fn new() -> Nets {
        Nets { items: Vec::new() }
    }

    pub fn of(names: &[&str]) -> Nets {
        let mut out = Nets::new();
        for name in names {
            out.add(&net(name));
        }
        out
    }

    pub fn has(&self, one: &Net) -> bool {
        for item in &self.items {
            if item == one {
                return true;
            }
        }
        false
    }

    pub fn has_name(&self, name: &str) -> bool {
        self.has(&net(name))
    }

    pub fn add(&mut self, one: &Net) -> bool {
        if self.has(one) {
            return false;
        }
        self.items.push(one.clone());
        true
    }

    pub fn join(&mut self, other: &Nets) {
        for item in &other.items {
            self.add(item);
        }
    }

    pub fn union(&self, other: &Nets) -> Nets {
        let mut out = self.clone();
        out.join(other);
        out
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// How many of these nets the other set has.
    pub fn common(&self, other: &Nets) -> usize {
        let mut count = 0;
        for item in &self.items {
            if other.has(item) {
                count += 1;
            }
        }
        count
    }

    pub fn within(&self, other: &Nets) -> bool {
        self.common(other) == self.len()
    }

    pub fn same(&self, other: &Nets) -> bool {
        self.within(other) && other.within(self)
    }

    pub fn pair(a: &Net, b: &Net) -> Nets {
        let mut out = Nets::new();
        out.add(a);
        out.add(b);
        out
    }
}

/// Which pins carry a kind's main current: `power_pins` of `bench/kinds.json`.
#[derive(Clone)]
pub struct Kinds {
    pub types: Vec<(String, String)>,
    pub catalogue: Vec<(String, String)>,
    pub ends: Vec<(String, (String, String))>,
    pub ends_otherwise: Vec<(String, String)>,
    pub joins: Vec<(String, Vec<(String, String)>)>,
    pub carry: Vec<(String, Vec<String>, Option<Vec<String>>)>,
}

fn words(value: &Json) -> Vec<String> {
    let mut out = Vec::new();
    for item in items(value) {
        if let Some(word) = text(&item) {
            out.push(String::from(word));
        }
    }
    out
}

fn two(value: &Json) -> Result<(String, String), String> {
    let both = words(value);
    if both.len() != 2 {
        return Err(String::from("kinds.json: a pair of pins that is not two names"));
    }
    Ok((both[0].clone(), both[1].clone()))
}

fn mapping(value: Option<&Json>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(found) = value {
        for (key, said) in fields(found) {
            if let Some(word) = text(&said) {
                out.push((key, String::from(word)));
            }
        }
    }
    out
}

impl Kinds {
    pub fn from_json(file: &Json) -> Result<Kinds, String> {
        let pins = match file.get("power_pins") {
            Some(found) => found,
            None => return Err(String::from("kinds.json has no power_pins")),
        };
        let mut ends = Vec::new();
        if let Some(found) = pins.get("ends") {
            for (kind, pair) in fields(found) {
                ends.push((kind, two(&pair)?));
            }
        }
        let mut ends_otherwise = Vec::new();
        if let Some(found) = pins.get("ends_otherwise") {
            for pair in items(found) {
                ends_otherwise.push(two(&pair)?);
            }
        }
        if ends_otherwise.is_empty() {
            return Err(String::from("kinds.json: ends_otherwise is empty"));
        }
        let mut joins = Vec::new();
        if let Some(found) = pins.get("joins") {
            for (kind, pairs) in fields(found) {
                let mut all = Vec::new();
                for pair in items(&pairs) {
                    all.push(two(&pair)?);
                }
                joins.push((kind, all));
            }
        }
        let mut carry = Vec::new();
        if let Some(found) = pins.get("carry") {
            for (kind, rule) in fields(found) {
                let except = match rule.get("except") {
                    Some(list) => words(list),
                    None => Vec::new(),
                };
                let only = match rule.get("only") {
                    Some(list) => Some(words(list)),
                    None => None,
                };
                carry.push((kind, except, only));
            }
        }
        Ok(Kinds { types: mapping(file.get("types")), catalogue: mapping(file.get("catalogue")), ends, ends_otherwise, joins, carry })
    }

    fn look(list: &Vec<(String, String)>, key: &str) -> Option<String> {
        for (name, said) in list {
            if name.as_str() == key {
                return Some(said.clone());
            }
        }
        None
    }

    /// Whether `carry` leaves this type out of its kind's main current (`except`): a chip's fuse is no fuse of the mains.
    pub fn leaves_out(&self, kind: &str, type_name: &str) -> bool {
        for (name, except, _) in &self.carry {
            if name.as_str() == kind {
                for named in except {
                    if named.as_str() == type_name {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// The two pins that `ends` names for a kind: a switch's drain, then its source; a relay's two contacts.
    pub fn end_pins(&self, kind: &str) -> Result<(String, String), String> {
        for (name, pair) in &self.ends {
            if name.as_str() == kind {
                return Ok(pair.clone());
            }
        }
        Err(format!("kinds.json names no ends for {}", kind))
    }

    /// The pairs of pins that `joins` names for a kind: a choke's two windings; a transformer's primary, its panel pin
    /// first, then its secondary; a terminal's two blades.
    pub fn join_pins(&self, kind: &str) -> Result<Vec<(String, String)>, String> {
        for (name, pairs) in &self.joins {
            if name.as_str() == kind && !pairs.is_empty() {
                return Ok(pairs.clone());
            }
        }
        Err(format!("kinds.json names no joins for {}", kind))
    }

    /// What a type does: `kind` of its own entry, or its name, through the catalogue's words and the reference's types.
    pub fn kind_of(&self, said: &str) -> String {
        if let Some(found) = Kinds::look(&self.catalogue, said) {
            if !found.is_empty() {
                return found;
            }
        }
        if let Some(found) = Kinds::look(&self.types, said) {
            if !found.is_empty() {
                return found;
            }
        }
        for (_, kind) in &self.types {
            if kind.as_str() == said {
                return String::from(said);
            }
        }
        String::from("other")
    }
}

#[derive(Clone)]
pub struct Part {
    pub name: String,
    pub type_name: String,
    pub kind: String,
    pub pins: Vec<(String, Net)>,
    pub body: Json,
    /// The two ends, or what Python would raise for them.
    pub ends: Result<(Net, Net), String>,
    pub joins: Vec<(Net, Net)>,
}

impl Part {
    /// `pins.get(name)`: the net, or `None` when the pin is missing or empty.
    pub fn pin(&self, name: &str) -> Net {
        for (pin, net) in &self.pins {
            if pin.as_str() == name {
                return net.clone();
            }
        }
        None
    }

    /// `pins[name]`: a pin that is missing is an error.
    pub fn pin_strict(&self, name: &str) -> Result<Net, String> {
        for (pin, net) in &self.pins {
            if pin.as_str() == name {
                return Ok(net.clone());
            }
        }
        Err(format!("KeyError: '{}' (part {})", name, self.name))
    }

    pub fn has_pin(&self, name: &str) -> bool {
        for (pin, _) in &self.pins {
            if pin.as_str() == name {
                return true;
            }
        }
        false
    }

    /// `net in pins.values()`.
    pub fn touches(&self, one: &Net) -> bool {
        for (_, net) in &self.pins {
            if net == one {
                return true;
            }
        }
        false
    }

    pub fn ends(&self) -> Result<(Net, Net), String> {
        self.ends.clone()
    }

    pub fn end_set(&self) -> Result<Nets, String> {
        let (a, b) = self.ends()?;
        Ok(Nets::pair(&a, &b))
    }

    /// `parts[ref].get(key)` as text.
    pub fn said(&self, key: &str) -> Option<String> {
        match text_at(&self.body, key) {
            Some(t) => Some(String::from(t)),
            None => None,
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.body.get(key).is_some()
    }
}

pub struct Circuit {
    pub device: Json,
    pub parts: Vec<Part>,
    pub types: Json,
    pub nets: Vec<(String, Json)>,
    pub power: Nets,
    /// The kinds of part, and which net plays which part, that the circuit was read with.
    pub kinds: Kinds,
    pub roles: Roles,
}

fn pins_of(body: &Json) -> Vec<(String, Net)> {
    let mut out = Vec::new();
    if let Some(pins) = body.get("pins") {
        for (pin, said) in fields(pins) {
            let net = match text(&said) {
                Some(name) => Some(String::from(name)),
                None => None,
            };
            out.push((pin, net));
        }
    }
    out
}

fn ends_of(kinds: &Kinds, kind: &str, part: &Part) -> Result<(Net, Net), String> {
    for (name, (first, second)) in &kinds.ends {
        if name.as_str() == kind && part.has_pin(first.as_str()) {
            return Ok((part.pin_strict(first.as_str())?, part.pin_strict(second.as_str())?));
        }
    }
    let last = kinds.ends_otherwise.len() - 1;
    for at in 0..last {
        let (first, second) = &kinds.ends_otherwise[at];
        if part.has_pin(first.as_str()) {
            return Ok((part.pin_strict(first.as_str())?, part.pin_strict(second.as_str())?));
        }
    }
    let (first, second) = &kinds.ends_otherwise[last];
    Ok((part.pin_strict(first.as_str())?, part.pin_strict(second.as_str())?))
}

fn joins_of(kinds: &Kinds, part: &Part) -> Result<Vec<(Net, Net)>, String> {
    for (name, pairs) in &kinds.joins {
        if *name == part.kind {
            let mut out = Vec::new();
            for (a, b) in pairs {
                out.push((part.pin_strict(a.as_str())?, part.pin_strict(b.as_str())?));
            }
            return Ok(out);
        }
    }
    for (name, except, only) in &kinds.carry {
        if *name == part.kind {
            let mut excepted = false;
            for named in except {
                if *named == part.type_name {
                    excepted = true;
                }
            }
            let allowed = match only {
                Some(list) => {
                    let mut found = false;
                    for named in list {
                        if *named == part.type_name {
                            found = true;
                        }
                    }
                    found
                }
                None => true,
            };
            if !excepted && allowed {
                let mut out = Vec::new();
                out.push(part.ends()?);
                return Ok(out);
            }
            return Ok(Vec::new());
        }
    }
    Ok(Vec::new())
}

impl Circuit {
    /// The circuit of a device file. Like Python's, it fails if a part that joins nets lacks one of its pins.
    pub fn new(device: &Json, kinds: &Kinds, roles: &Roles) -> Result<Circuit, String> {
        let types = match device.get("types") {
            Some(found) => found.clone(),
            None => return Err(String::from("KeyError: 'types'")),
        };
        let listed = match device.get("parts") {
            Some(found) => fields(found),
            None => return Err(String::from("KeyError: 'parts'")),
        };
        let mut parts = Vec::new();
        for (name, body) in listed {
            let type_name = match text_at(&body, "type") {
                Some(t) => String::from(t),
                None => return Err(format!("KeyError: 'type' (part {})", name)),
            };
            let own = match types.get(type_name.as_str()) {
                Some(entry) => match text_at(entry, "kind") {
                    Some(k) if !k.is_empty() => String::from(k),
                    _ => type_name.clone(),
                },
                None => type_name.clone(),
            };
            let kind = kinds.kind_of(own.as_str());
            let mut part = Part { name, type_name, kind: kind.clone(), pins: pins_of(&body), body, ends: Ok((None, None)), joins: Vec::new() };
            part.ends = ends_of(kinds, kind.as_str(), &part);
            parts.push(part);
        }
        for at in 0..parts.len() {
            let joined = joins_of(kinds, &parts[at])?;
            parts[at].joins = joined;
        }
        let mut nets = Vec::new();
        if let Some(found) = device.get("nets") {
            for one in items(found) {
                if let Some(name) = text_at(&one, "name") {
                    nets.push((String::from(name), one.clone()));
                }
            }
        }
        let mut circuit = Circuit { device: device.clone(), parts, types, nets, power: Nets::new(), kinds: kinds.clone(), roles: roles.clone() };
        circuit.power = circuit.reach_power();
        Ok(circuit)
    }

    pub fn part(&self, name: &str) -> Option<&Part> {
        for part in &self.parts {
            if part.name.as_str() == name {
                return Some(part);
            }
        }
        None
    }

    /// The names of the parts of these kinds, in the file's order.
    pub fn of(&self, kinds: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for part in &self.parts {
            for kind in kinds {
                if part.kind.as_str() == *kind {
                    out.push(part.name.clone());
                    break;
                }
            }
        }
        out
    }

    /// The type's entry, or an error as Python's `types[...]` gives.
    pub fn type_of(&self, part: &Part) -> Result<&Json, String> {
        match self.types.get(part.type_name.as_str()) {
            Some(found) => Ok(found),
            None => Err(format!("KeyError: '{}'", part.type_name)),
        }
    }

    /// The kind that a part's type says of itself, if it says one.
    pub fn own_kind(&self, part: &Part) -> Result<Option<String>, String> {
        let entry = self.type_of(part)?;
        Ok(match text_at(entry, "kind") {
            Some(k) if !k.is_empty() => Some(String::from(k)),
            _ => None,
        })
    }

    /// A net's kind. Of two nets with one name, the later counts, as in Python's dict.
    pub fn net_kind(&self, name: &str) -> Option<String> {
        for (net, body) in self.nets.iter().rev() {
            if net.as_str() == name {
                return match text_at(body, "kind") {
                    Some(k) => Some(String::from(k)),
                    None => None,
                };
            }
        }
        None
    }

    pub fn has_net(&self, name: &str) -> bool {
        for (net, _) in &self.nets {
            if net.as_str() == name {
                return true;
            }
        }
        false
    }

    /// A figure of a part: from the part itself, from its type's model, its heat, or the type itself.
    pub fn find_figure(&self, part: &Part, name: &str) -> Result<Option<f64>, String> {
        let entry = self.type_of(part)?;
        if let Some(found) = part.body.get(name) {
            return Ok(Some(si(found)?));
        }
        if let Some(model) = entry.get("model") {
            if let Some(found) = model.get(name) {
                return Ok(Some(si(found)?));
            }
        }
        if let Some(heat) = entry.get("heat") {
            if let Some(found) = heat.get(name) {
                return Ok(Some(si(found)?));
            }
        }
        if let Some(found) = entry.get(name) {
            return Ok(Some(si(found)?));
        }
        Ok(None)
    }

    pub fn figure(&self, part: &Part, name: &str) -> Result<f64, String> {
        match self.find_figure(part, name)? {
            Some(value) => Ok(value),
            None => Err(format!("{} ({}) has no figure {}", part.name, part.type_name, name)),
        }
    }

    /// A figure that a part's type may leave out: its own, or the one that the class's file of roles gives for the kind
    /// (`reference_types.figures`). A part with neither is refused, for a number of another device would judge it wrongly.
    pub fn figure_of(&self, part: &Part, name: &str) -> Result<f64, String> {
        if let Some(value) = self.find_figure(part, name)? {
            return Ok(value);
        }
        for (kind, figure, value) in &self.roles.figures {
            if *kind == part.kind && figure.as_str() == name {
                return Ok(*value);
            }
        }
        Err(format!("{} ({}) has no figure {}, and the class's file of roles has no reference_types.figures.{}.{}", part.name, part.type_name, name, part.kind, name))
    }

    pub fn figure_or(&self, part: &Part, name: &str, otherwise: f64) -> Result<f64, String> {
        match self.find_figure(part, name)? {
            Some(value) => Ok(value),
            None => Ok(otherwise),
        }
    }

    /// The nets that the main current can reach from the panel and from the mains: from the panel, its return, the line
    /// and the neutral, in that order.
    fn reach_power(&self) -> Nets {
        let mut riding = Nets::new();
        for (name, body) in &self.nets {
            if text_at(body, "kind") == Some("riding") {
                riding.add(&net(name.as_str()));
            }
        }
        let r = &self.roles;
        // A class with no panel names none, and then the current starts at the mains alone.
        let mut found = Nets::new();
        for name in [&r.panel, &r.panel_return, &r.line, &r.neutral] {
            if !name.is_empty() {
                found.add(&net(name.as_str()));
            }
        }
        let mut grown = true;
        while grown {
            grown = false;
            for part in &self.parts {
                for (a, b) in &part.joins {
                    if riding.has(a) || riding.has(b) || a.is_none() || b.is_none() {
                        continue;
                    }
                    if found.has(a) != found.has(b) {
                        found.add(a);
                        found.add(b);
                        grown = true;
                    }
                }
            }
        }
        found
    }

    /// The power nets on the panel's side of the transformers' insulation, found from the circuit and not by name.
    pub fn panel_side(&self) -> Nets {
        let mut found = Nets::of(&[self.roles.panel.as_str(), self.roles.panel_return.as_str()]);
        let mut grown = true;
        while grown {
            grown = false;
            for part in &self.parts {
                let mut pairs = part.joins.clone();
                if part.kind.as_str() == "transformer" {
                    pairs.truncate(1);
                }
                for (a, b) in &pairs {
                    if a.is_none() || b.is_none() {
                        continue;
                    }
                    if found.has(a) != found.has(b) {
                        found.add(a);
                        found.add(b);
                        grown = true;
                    }
                }
            }
        }
        found
    }

    /// The parts of these kinds on the way between two nets, if there is one way: the first that a search by breadth finds.
    pub fn series(&self, kinds: &[&str], start: &Net, stop: &Net) -> Option<Vec<String>> {
        let mut seen = Nets::new();
        seen.add(start);
        let mut queue: Vec<(Net, Vec<String>)> = Vec::new();
        queue.push((start.clone(), Vec::new()));
        let mut head = 0;
        while head < queue.len() {
            let (at, way) = queue[head].clone();
            head += 1;
            if at == *stop {
                return Some(way);
            }
            for part in &self.parts {
                let mut wanted = false;
                for kind in kinds {
                    if part.kind.as_str() == *kind {
                        wanted = true;
                    }
                }
                if !wanted {
                    continue;
                }
                for (a, b) in &part.joins {
                    for (one, other) in [(a, b), (b, a)] {
                        if *one == at && !seen.has(other) && other.is_some() {
                            seen.add(other);
                            let mut longer = way.clone();
                            longer.push(part.name.clone());
                            queue.push((other.clone(), longer));
                        }
                    }
                }
            }
        }
        None
    }

    /// The power nets from which these kinds lead to a net.
    pub fn leading_to(&self, kinds: &[&str], stop: &str) -> Nets {
        let mut out = Nets::new();
        let end = net(stop);
        for one in &self.power.items {
            if self.series(kinds, one, &end).is_some() {
                out.add(one);
            }
        }
        out
    }

    /// The net itself if the deck has it, or the one that a tie joins it to.
    pub fn beside(&self, at: &Net, power: &Nets, ties: f64) -> Result<Net, String> {
        if power.has(at) {
            return Ok(at.clone());
        }
        for part in &self.parts {
            if part.kind.as_str() != "res" {
                continue;
            }
            let (a, b) = part.ends()?;
            if (a == *at || b == *at) && self.figure_or(part, "ohms", 99.0)? <= ties {
                let other = if b == *at { a } else { b };
                if power.has(&other) {
                    return Ok(other);
                }
            }
        }
        Ok(at.clone())
    }
}
