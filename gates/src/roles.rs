//! The names of one device that the gates ask about, read from the family's files and not written in the gates' code:
//! which net plays which part.
//!
//! `bench/family.json` holds them. A second device of the family, or a copy of this one with every net renamed, is a
//! second file; the gates run on it without a change to their code.
//!
//! What stays in the code is method: the words of the kinds (`res`, `relay`, `cap-y`), the roles of a net in the device
//! file (`riding`, `divided`), and the numbers of the rules (`DATA-MODEL.md`).

use crate::data::{path, text};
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
    /// `sense`: the chip's ground and supply.
    pub ground: String,
    pub supply: String,
    /// `board`: the ground of the drivers on the panel's side.
    pub drive_ground: String,
}

fn word(file: &Json, keys: &[&str], whose: &str) -> Result<String, String> {
    match path(file, keys) {
        Ok(found) => match text(found) {
            Some(name) => Ok(String::from(name)),
            None => Err(format!("{}: {} is no name", whose, keys.join("."))),
        },
        Err(_) => Err(format!("{} has no {}", whose, keys.join("."))),
    }
}

impl Roles {
    /// The names, from bench/family.json and bench/circuit.json.
    pub fn from_json(family: &Json, circuit: &Json) -> Result<Roles, String> {
        let whose = "bench/family.json";
        let _ = circuit;
        Ok(Roles {
            panel: word(family, &["roles", "panel"], whose)?,
            panel_return: word(family, &["roles", "panel_return"], whose)?,
            line: word(family, &["roles", "line"], whose)?,
            neutral: word(family, &["roles", "neutral"], whose)?,
            link: word(family, &["roles", "link"], whose)?,
            link_return: word(family, &["roles", "link_return"], whose)?,
            bridge_return: word(family, &["roles", "bridge_return"], whose)?,
            ground: word(family, &["sense", "ground"], whose)?,
            supply: word(family, &["sense", "supply"], whose)?,
            drive_ground: word(family, &["board", "drive_ground"], whose)?,
        })
    }
}
