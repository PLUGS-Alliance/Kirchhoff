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
    /// `roles.beyond`: the nets that a relay has to part from the mains, and what they are called.
    pub beyond: Vec<String>,
    pub beyond_called: String,
    /// `reference_types.figures`: what a part of a kind bears where its type doesn't say: the kind, the figure, the value.
    pub figures: Vec<(String, String, f64)>,
    /// The names that the class's files don't give, as `roles.link`. A check that asks for one is refused by that name.
    pub missing: Vec<String>,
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

/// Reads the names, and keeps a list of those that aren't there. A class has the names that its own checks ask for, and no
/// more: a smart plug has no link. So a name that is missing is refused by the check that wants it, and not here. A name of
/// the wrong shape is refused at once.
struct Reader<'a> {
    file: &'a Json,
    whose: &'static str,
    missing: Vec<String>,
}

impl<'a> Reader<'a> {
    fn lacks(&mut self, keys: &[&str]) -> bool {
        if path(self.file, keys).is_ok() {
            return false;
        }
        self.missing.push(format!("{} has no {}", self.whose, keys.join(".")));
        true
    }

    fn word(&mut self, keys: &[&str]) -> Result<String, String> {
        if self.lacks(keys) { Ok(String::new()) } else { word(self.file, keys, self.whose) }
    }

    fn words(&mut self, keys: &[&str]) -> Result<Vec<String>, String> {
        if self.lacks(keys) { Ok(Vec::new()) } else { words(self.file, keys, self.whose) }
    }
}

impl Roles {
    /// The names, from bench/family.json and bench/circuit.json, or from another class's own two.
    pub fn from_json(family: &Json, circuit: &Json) -> Result<Roles, String> {
        let whose = "the class's file of roles";
        let mut f = Reader { file: family, whose, missing: Vec::new() };
        let mut reads = Reader { file: circuit, whose: "the class's circuit facts", missing: Vec::new() };
        let mut relay_drive = String::new();
        if !f.lacks(&["roles", "drive_pins"]) && !f.lacks(&["pins", "relay"]) {
            let drive_pins = f.words(&["roles", "drive_pins"])?;
            for pin in f.words(&["pins", "relay"])? {
                if relay_drive.is_empty() && drive_pins.contains(&pin) {
                    relay_drive = pin;
                }
            }
            if relay_drive.is_empty() {
                return Err(format!("{}: no pin of pins.relay is in roles.drive_pins", whose));
            }
        }
        let mut read_panel = String::new();
        if !f.lacks(&["sense", "reads"]) {
            for read in items(found(family, &["sense", "reads"], whose)?) {
                if text_at(&read, "name") == Some("panel") {
                    if let Some(pin) = text_at(&read, "pin") {
                        read_panel = String::from(pin);
                    }
                }
            }
            if read_panel.is_empty() {
                return Err(format!("{}: sense.reads has no pin for the panel", whose));
            }
        }
        // Nothing needs these two of every class. A type that says its kind needs no `stand_for`, and one that says its
        // figures needs no `figures`; `Circuit::figure_of` refuses a figure that neither gives.
        let mut stands_for = Vec::new();
        if let Ok(all) = path(family, &["reference_types", "stand_for"]) {
            for (name, said) in crate::data::fields(all) {
                match text(&said) {
                    Some(kind) => stands_for.push((name, String::from(kind))),
                    None => return Err(format!("{}: reference_types.stand_for.{} is no name", whose, name)),
                }
            }
        }
        let mut figures = Vec::new();
        if let Ok(all) = path(family, &["reference_types", "figures"]) {
            for (kind, given) in crate::data::fields(all) {
                for (name, value) in crate::data::fields(&given) {
                    figures.push((kind.clone(), name, crate::amount::si(&value)?));
                }
            }
        }
        let coil = f.words(&["reference_types", "relay_coil"])?;
        if coil.len() != 2 && coil.len() != 0 {
            return Err(format!("{}: reference_types.relay_coil names two pins", whose));
        }
        let relay_coil = if coil.len() == 2 { (coil[0].clone(), coil[1].clone()) } else { (String::new(), String::new()) };
        let mut roles = Roles {
            panel: f.word(&["roles", "panel"])?,
            panel_return: f.word(&["roles", "panel_return"])?,
            line: f.word(&["roles", "line"])?,
            neutral: f.word(&["roles", "neutral"])?,
            link: f.word(&["roles", "link"])?,
            link_return: f.word(&["roles", "link_return"])?,
            bridge_return: f.word(&["roles", "bridge_return"])?,
            gate_pin: f.word(&["roles", "gate_pin"])?,
            path: f.words(&["roles", "path"])?,
            relay_drive,
            ground: f.word(&["sense", "ground"])?,
            supply: f.word(&["sense", "supply"])?,
            current: f.word(&["sense", "current"])?,
            heat: f.word(&["sense", "heat"])?,
            read_panel,
            read_line: reads.word(&["nets", "reads", "line"])?,
            read_neutral: reads.word(&["nets", "reads", "neutral"])?,
            read_link: reads.word(&["nets", "reads", "link"])?,
            drive_ground: f.word(&["board", "drive_ground"])?,
            stop_pin: f.word(&["board", "chip", "stop"])?,
            reset_pin: f.word(&["board", "chip", "reset"])?,
            start_pin: f.word(&["board", "chip", "start"])?,
            stands_for,
            crystal: f.word(&["reference_types", "crystal"])?,
            relay_coil,
            store_winding: f.word(&["reference_types", "store_winding"])?,
            shunt_type: f.word(&["builder", "derive", "shunt_type"])?,
            beyond: f.words(&["roles", "beyond", "nets"])?,
            beyond_called: f.word(&["roles", "beyond", "called"])?,
            figures,
            missing: Vec::new(),
        };
        roles.missing = f.missing;
        roles.missing.extend(reads.missing);
        Ok(roles)
    }

    /// Refuses a check whose names the class's files don't give. `asks` are their paths, such as `roles.link`.
    pub fn needs(&self, check: &str, asks: &[&str]) -> Result<(), String> {
        for ask in asks {
            for lack in &self.missing {
                if lack.ends_with(&format!(" has no {}", ask)) {
                    return Err(format!("{}, and the check {} asks for it", lack, check));
                }
            }
        }
        Ok(())
    }

    /// Refuses a class that lacks any name: the control board's rules ask for them all but `roles.beyond`.
    pub fn whole(&self) -> Result<(), String> {
        for lack in &self.missing {
            if !lack.contains(" roles.beyond.") {
                return Err(lack.clone());
            }
        }
        Ok(())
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
