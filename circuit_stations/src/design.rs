//! A design as the decks see it: gates' `Circuit` (each part's kind, pins, ends and the nets it joins, from
//! bench/kinds.json), with the nets that the main current reaches worked out from the roles of bench/family.json,
//! as bench/deck.py's `Circuit` does. No net's name is written here.

use crate::facts::{Facts, Roles};
use gates::circuit::{Circuit, Net, Nets, Part};
use json::Json;

pub struct Design {
    pub c: Circuit,
    pub power: Nets,
    pub roles: Roles,
    pub ties: f64,
}

/// A net's name, which a deck needs: a pin that the file leaves empty has none.
pub fn named(net: &Net) -> Result<String, String> {
    match net {
        Some(name) => Ok(name.clone()),
        None => Err(String::from("AttributeError: 'NoneType' object has no attribute 'lower'")),
    }
}

/// A net's name as a deck writes it: `low` in bench/deck.py.
pub fn low(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c == '-' {
            out.push('_');
        } else if c == '+' {
            out.push('p');
        } else {
            for l in c.to_lowercase() {
                out.push(l);
            }
        }
    }
    out
}

pub fn one(name: &str) -> Net {
    Some(String::from(name))
}

/// The one rig that the decks draw (classes/CLASS.json, `rig`).
pub const RIG: &str = "flyback-bridge";

impl Design {
    pub fn new(device: &Json, facts: &Facts) -> Result<Design, String> {
        let c = Circuit::new(device, &facts.kinds, &gates::roles::Roles::from_json(&facts.family, &facts.circuit)?)?;
        // Each deck draws the same stage: flyback phases, a link and a bridge. Another device is refused by the name of its
        // rig, and one with no switch at the panel by what it lacks.
        if let Some(Json::Text(rig)) = device.get("rig") {
            if rig.as_str() != RIG {
                return Err(format!("the circuit stations draw the rig {}, and this device is for the rig {}", RIG, rig));
            }
        }
        if c.of(&["fet-low"]).is_empty() {
            return Err(format!("the design has no switch at the panel, so it has no stage of the rig {} for the circuit stations to draw", RIG));
        }
        let roles = facts.roles()?;
        let mut design = Design { c, power: Nets::new(), roles, ties: facts.ties };
        design.power = design.reach_power();
        Ok(design)
    }

    /// The nets that the main current can reach from the panel and from the mains.
    fn reach_power(&self) -> Nets {
        let mut riding = Nets::new();
        for (name, body) in &self.c.nets {
            if gates::data::text_at(body, "kind") == Some("riding") {
                riding.add(&one(name.as_str()));
            }
        }
        let r = &self.roles;
        let mut found = Nets::of(&[r.panel.as_str(), r.panel_return.as_str(), r.line.as_str(), r.neutral.as_str()]);
        let mut grown = true;
        while grown {
            grown = false;
            for part in &self.c.parts {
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

    pub fn part(&self, name: &str) -> Result<&Part, String> {
        match self.c.part(name) {
            Some(part) => Ok(part),
            None => Err(format!("KeyError: '{}'", name)),
        }
    }

    pub fn kind(&self, name: &str) -> Result<String, String> {
        Ok(self.part(name)?.kind.clone())
    }

    /// The parts of these kinds, in the file's order.
    pub fn of(&self, kinds: &[&str]) -> Vec<String> {
        self.c.of(kinds)
    }

    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for part in &self.c.parts {
            out.push(part.name.clone());
        }
        out
    }

    pub fn has_part(&self, name: &str) -> bool {
        self.c.part(name).is_some()
    }

    /// `pins.get(name)`.
    pub fn pin(&self, part: &str, pin: &str) -> Result<Net, String> {
        Ok(self.part(part)?.pin(pin))
    }

    pub fn ends(&self, part: &str) -> Result<(Net, Net), String> {
        self.part(part)?.ends()
    }

    pub fn joins(&self, part: &str) -> Result<Vec<(Net, Net)>, String> {
        Ok(self.part(part)?.joins.clone())
    }

    /// A figure of a part, from the part or its type; missing, it is an error.
    pub fn figure(&self, part: &str, name: &str) -> Result<f64, String> {
        self.c.figure(self.part(part)?, name)
    }

    pub fn figure_or(&self, part: &str, name: &str, otherwise: f64) -> Result<f64, String> {
        self.c.figure_or(self.part(part)?, name, otherwise)
    }

    pub fn has_figure(&self, part: &str, name: &str) -> Result<bool, String> {
        Ok(self.c.find_figure(self.part(part)?, name)?.is_some())
    }

    /// Whether the part itself names this key, as `key in parts[ref]`.
    pub fn says(&self, part: &str, key: &str) -> Result<bool, String> {
        Ok(self.part(part)?.has(key))
    }

    /// The mains terminal's live and neutral nets: the pair that bench/kinds.json says it joins.
    pub fn blades(&self) -> Result<(Net, Net), String> {
        let mains = self.of(&["mains"]);
        if mains.is_empty() {
            return Err(String::from("IndexError: list index out of range"));
        }
        let joins = self.joins(mains[0].as_str())?;
        if joins.is_empty() {
            return Err(String::from("IndexError: list index out of range"));
        }
        Ok(joins[0].clone())
    }

    /// Whether a way of parts of these kinds leads between two nets.
    pub fn leads(&self, kinds: &[String], start: &Net, stop: &Net) -> bool {
        let mut names: Vec<&str> = Vec::new();
        for kind in kinds {
            names.push(kind.as_str());
        }
        self.c.series(&names, start, stop).is_some()
    }

    /// The net itself if the deck has it, or the one that a tie joins it to.
    pub fn beside(&self, net: &Net) -> Result<Net, String> {
        self.c.beside(net, &self.power, self.ties)
    }

    /// A net's kind, as the file's list of nets says it.
    pub fn net_kind(&self, name: &Net) -> Option<String> {
        match name {
            Some(n) => self.c.net_kind(n.as_str()),
            None => None,
        }
    }

    /// The nets of the kind "divided": inside a row of resistors.
    pub fn divided(&self) -> Nets {
        let mut out = Nets::new();
        for (name, body) in &self.c.nets {
            if gates::data::text_at(body, "kind") == Some("divided") {
                out.add(&one(name.as_str()));
            }
        }
        out
    }

    /// The chip: the first part of the kind "controller".
    pub fn chip(&self) -> Option<String> {
        for part in &self.c.parts {
            if part.kind.as_str() == "controller" {
                return Some(part.name.clone());
            }
        }
        None
    }

    pub fn device(&self) -> &Json {
        &self.c.device
    }

    /// A figure of the device file, such as `["rating", "power"]`, in SI units.
    pub fn device_figure(&self, keys: &[&str]) -> Result<f64, String> {
        gates::amount::si(crate::facts::path(&self.c.device, keys)?)
    }
}
