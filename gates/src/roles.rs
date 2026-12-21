//! The names of one device that the gates ask about, read from the family's files and not written in the gates' code:
//! which net plays which part, which pins of the chip read or hold what, and what the reference's own types stand for.
//!
//! `bench/family.json` holds them all but three: the chip's pins that read the line, the neutral and the link are
//! `nets.reads` of `bench/circuit.json`, which the decks read too. A second device of the family, or a copy of this one
//! with every net renamed, is a second pair of files; the gates run on it without a change to their code. Which pins of
//! a kind carry its main current (a relay's contacts, a choke's windings, a switch's drain and source) is
//! `bench/kinds.json`'s, through `Kinds`.
//!
//! What stays in the code is method: the words of the kinds (`res`, `relay`, `cap-y`), the roles of a net in the device
//! file (`riding`, `divided`), the roles of the reads (`line`, `panel`), the numbers of the rules, and the pin names of
//! the control board's drivers and supplies, whose home is their type's pin list (`DATA-MODEL.md`).

use crate::data::{items, path, text, text_at};
use json::Json;

#[derive(Clone)]
pub struct Roles {
    /// `roles` of bench/family.json: the given nets of the power stage.
    pub panel: String,
    pub panel_return: String,
    pub line: String,
    pub neutral: String,
    pub link: String,
    pub link_return: String,
    pub bridge_return: String,
    /// The pin of a switch that its driver moves.
    pub gate_pin: String,
    /// The kinds through which a power net leads to the line or the neutral.
    pub path: Vec<String>,
    /// The pin of a hand-in's relay that its coil is driven on: the pin of `pins.relay` that `roles.drive_pins` names.
    pub relay_drive: String,
    /// `sense`: the chip's ground and supply, the nets it reads the current and the heat on, and its pin for the panel.
    pub ground: String,
    pub supply: String,
    pub current: String,
    pub heat: String,
    pub read_panel: String,
    /// `nets.reads` of bench/circuit.json: the chip's pins that read the line, the neutral and the link.
    pub read_line: String,
    pub read_neutral: String,
    pub read_link: String,
    /// `board`: the ground of the drivers on the panel's side, and the chip's pins that stop the drivers, reset it and
    /// say where it starts from.
    pub drive_ground: String,
    pub stop_pin: String,
    pub reset_pin: String,
    pub start_pin: String,
    /// `reference_types`: what the reference's own types stand for where they say no kind, the type of its crystal, the
    /// pins of its relay's coil (the supply's end first), and the pin of its transformer's winding that fills a store.
    pub stands_for: Vec<(String, String)>,
    pub crystal: String,
    pub relay_coil: (String, String),
    pub store_winding: String,
    /// `builder.derive.shunt_type`: the type that the builder gives a shunt.
    pub shunt_type: String,
}

fn found<'a>(file: &'a Json, keys: &[&str], whose: &str) -> Result<&'a Json, String> {
    match path(file, keys) {
        Ok(at) => Ok(at),
        Err(_) => Err(format!("{} has no {}", whose, keys.join("."))),
    }
}

fn word(file: &Json, keys: &[&str], whose: &str) -> Result<String, String> {
    match text(found(file, keys, whose)?) {
        Some(name) => Ok(String::from(name)),
        None => Err(format!("{}: {} is no name", whose, keys.join("."))),
    }
}

fn words(file: &Json, keys: &[&str], whose: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for item in items(found(file, keys, whose)?) {
        match text(&item) {
            Some(name) => out.push(String::from(name)),
            None => return Err(format!("{}: {} holds something that is no name", whose, keys.join("."))),
        }
    }
    Ok(out)
}

impl Roles {
    /// The names, from bench/family.json and bench/circuit.json.
    pub fn from_json(family: &Json, circuit: &Json) -> Result<Roles, String> {
        let whose = "the class's family file";
        let drive_pins = words(family, &["roles", "drive_pins"], whose)?;
        let mut relay_drive = None;
        for pin in words(family, &["pins", "relay"], whose)? {
            if relay_drive.is_none() && drive_pins.contains(&pin) {
                relay_drive = Some(pin);
            }
        }
        let relay_drive = match relay_drive {
            Some(pin) => pin,
            None => return Err(format!("{}: no pin of pins.relay is in roles.drive_pins", whose)),
        };
        let mut read_panel = None;
        for read in items(found(family, &["sense", "reads"], whose)?) {
            if text_at(&read, "name") == Some("panel") {
                if let Some(pin) = text_at(&read, "pin") {
                    read_panel = Some(String::from(pin));
                }
            }
        }
        let read_panel = match read_panel {
            Some(pin) => pin,
            None => return Err(format!("{}: sense.reads has no pin for the panel", whose)),
        };
        let mut stands_for = Vec::new();
        for (name, said) in crate::data::fields(found(family, &["reference_types", "stand_for"], whose)?) {
            match text(&said) {
                Some(kind) => stands_for.push((name, String::from(kind))),
                None => return Err(format!("{}: reference_types.stand_for.{} is no name", whose, name)),
            }
        }
        let coil = words(family, &["reference_types", "relay_coil"], whose)?;
        if coil.len() != 2 {
            return Err(format!("{}: reference_types.relay_coil names two pins", whose));
        }
        let reads = "the class's circuit facts";
        Ok(Roles {
            panel: word(family, &["roles", "panel"], whose)?,
            panel_return: word(family, &["roles", "panel_return"], whose)?,
            line: word(family, &["roles", "line"], whose)?,
            neutral: word(family, &["roles", "neutral"], whose)?,
            link: word(family, &["roles", "link"], whose)?,
            link_return: word(family, &["roles", "link_return"], whose)?,
            bridge_return: word(family, &["roles", "bridge_return"], whose)?,
            gate_pin: word(family, &["roles", "gate_pin"], whose)?,
            path: words(family, &["roles", "path"], whose)?,
            relay_drive,
            ground: word(family, &["sense", "ground"], whose)?,
            supply: word(family, &["sense", "supply"], whose)?,
            current: word(family, &["sense", "current"], whose)?,
            heat: word(family, &["sense", "heat"], whose)?,
            read_panel,
            read_line: word(circuit, &["nets", "reads", "line"], reads)?,
            read_neutral: word(circuit, &["nets", "reads", "neutral"], reads)?,
            read_link: word(circuit, &["nets", "reads", "link"], reads)?,
            drive_ground: word(family, &["board", "drive_ground"], whose)?,
            stop_pin: word(family, &["board", "chip", "stop"], whose)?,
            reset_pin: word(family, &["board", "chip", "reset"], whose)?,
            start_pin: word(family, &["board", "chip", "start"], whose)?,
            stands_for,
            crystal: word(family, &["reference_types", "crystal"], whose)?,
            relay_coil: (coil[0].clone(), coil[1].clone()),
            store_winding: word(family, &["reference_types", "store_winding"], whose)?,
            shunt_type: word(family, &["builder", "derive", "shunt_type"], whose)?,
        })
    }

    /// The kinds of `path`, as the circuit's questions take them.
    pub fn path_kinds(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for kind in &self.path {
            out.push(kind.as_str());
        }
        out
    }

    /// What a type of the reference that says no kind stands for, if `reference_types.stand_for` names it.
    pub fn stands_for(&self, type_name: &str) -> Option<String> {
        for (name, kind) in &self.stands_for {
            if name.as_str() == type_name {
                return Some(kind.clone());
            }
        }
        None
    }
}
