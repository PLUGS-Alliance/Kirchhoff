//! What the builder knows, read once from the files that hold it: `bench/family.json` (the family, its roles, its
//! builder's figures and its refusals), `bench/kinds.json` (what each type of part is), `family/pins.json` (the pins
//! that carry each kind's current), the catalogue, and the family's reference device. Nothing here is written in code:
//! every name and figure comes from those files.

use crate::obj::{fields_of, items_of, need, need_number, need_text, need_texts, text_of};
use json::Json;

/// The files that the builder reads, as JSON. The command line reads them from disk; a test can give them in place.
pub struct Given {
    pub family: Json,
    pub kinds: Json,
    pub pins: Json,
    pub catalogue: Json,
    pub reference: Json,
}

/// A number that a hand-in may set, and what it may be.
pub struct Range {
    pub unit: String,
    pub least: f64,
    pub most: f64,
}

/// One half of the bridge: its high and low gates, and the blade it leads to.
pub struct Half {
    pub name: String,
    pub high: String,
    pub low: String,
    pub blade: String,
}

/// The parts of the family that the builder reads from `bench/family.json`.
pub struct Family {
    pub given_nets: Vec<String>,
    pub phases: Vec<String>,
    pub gates: Vec<String>,
    pub coils: Vec<String>,
    pub pins: Vec<(String, Vec<String>)>,
    pub offered: Vec<String>,
    pub plain: Vec<String>,
    pub control: Vec<(String, Range)>,
    pub board_parts: Vec<String>,
    pub board_line: String,
    pub board_neutral: String,
    pub board_cut: Vec<String>,
    pub panel: String,
    pub panel_return: String,
    pub line: String,
    pub neutral: String,
    pub link: String,
    pub link_return: String,
    pub bridge_return: String,
    pub halves: Vec<Half>,
    pub most_at_each_place: f64,
    pub drive_pins: Vec<String>,
    pub gate_pin: String,
    pub two_ends: Vec<String>,
    pub path: Vec<String>,
    pub joined_in_pairs: Vec<String>,
    pub joins_nothing: Vec<String>,
}

/// What each type of part is: `bench/kinds.json`.
pub struct Kinds {
    pub types: Vec<(String, String)>,
    pub catalogue: Vec<(String, String)>,
}

/// The pins that carry each kind's main current: `family/pins.json`.
pub struct Pins {
    pub ends: Vec<(String, (String, String))>,
    pub ends_otherwise: Vec<(String, String)>,
    pub joins: Vec<(String, Vec<(String, String)>)>,
    pub joins_by_ends: Vec<String>,
    pub types_by_ends: Vec<String>,
    pub types_without: Vec<String>,
}

/// Everything read, with the raw blocks that the builder copies from.
pub struct Data<'a> {
    pub given: &'a Given,
    pub family: Family,
    pub kinds: Kinds,
    pub pins: Pins,
    pub builder: &'a Json,
    pub refusals: &'a Json,
}

fn pair(value: &Json, whose: &str) -> Result<(String, String), String> {
    let items = items_of(value);
    if items.len() != 2 {
        return Err(format!("{} has a pair that isn't two pins", whose));
    }
    match (text_of(&items[0]), text_of(&items[1])) {
        (Some(a), Some(b)) => Ok((String::from(a), String::from(b))),
        _ => Err(format!("{} has a pin that isn't a text", whose)),
    }
}

fn pairs(value: &Json, whose: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for item in items_of(value) {
        out.push(pair(item, whose)?);
    }
    Ok(out)
}

fn words(value: &Json, whose: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (name, item) in fields_of(value) {
        if name.as_str() == "about" {
            continue;
        }
        match text_of(item) {
            Some(word) => out.push((name.clone(), String::from(word))),
            None => return Err(format!("{}'s {} isn't a text", whose, name)),
        }
    }
    Ok(out)
}

fn read_family(family: &Json) -> Result<Family, String> {
    let whose = "the class's family file";
    let mut pins = Vec::new();
    for (kind, list) in fields_of(need(family, "pins", whose)?) {
        let mut names = Vec::new();
        for item in items_of(list) {
            match text_of(item) {
                Some(name) => names.push(String::from(name)),
                None => return Err(format!("{}: a pin of {} isn't a text", whose, kind)),
            }
        }
        pins.push((kind.clone(), names));
    }
    let mut control = Vec::new();
    for (name, said) in fields_of(need(family, "control", whose)?) {
        let items = items_of(said);
        if items.len() != 3 {
            return Err(format!("{}: control {} needs a unit, a least and a most", whose, name));
        }
        let unit = match text_of(&items[0]) {
            Some(unit) => String::from(unit),
            None => return Err(format!("{}: control {} has no unit", whose, name)),
        };
        let least = number_of(&items[1], whose)?;
        let most = number_of(&items[2], whose)?;
        control.push((name.clone(), Range { unit, least, most }));
    }
    let board = need(family, "board", whose)?;
    let roles = need(family, "roles", whose)?;
    let mut halves = Vec::new();
    for half in items_of(need(roles, "halves", whose)?) {
        halves.push(Half {
            name: need_text(half, "name", whose)?,
            high: need_text(half, "high", whose)?,
            low: need_text(half, "low", whose)?,
            blade: need_text(half, "blade", whose)?,
        });
    }
    Ok(Family {
        given_nets: need_texts(family, "given_nets", whose)?,
        phases: need_texts(family, "phases", whose)?,
        gates: need_texts(family, "gates", whose)?,
        coils: need_texts(family, "coils", whose)?,
        pins,
        offered: need_texts(family, "offered", whose)?,
        plain: need_texts(family, "plain", whose)?,
        control,
        board_parts: need_texts(board, "parts", whose)?,
        board_line: need_text(board, "line", whose)?,
        board_neutral: need_text(board, "neutral", whose)?,
        board_cut: need_texts(board, "cut", whose)?,
        panel: need_text(roles, "panel", whose)?,
        panel_return: need_text(roles, "panel_return", whose)?,
        line: need_text(roles, "line", whose)?,
        neutral: need_text(roles, "neutral", whose)?,
        link: need_text(roles, "link", whose)?,
        link_return: need_text(roles, "link_return", whose)?,
        bridge_return: need_text(roles, "bridge_return", whose)?,
        halves,
        most_at_each_place: need_number(roles, "most_at_each_place", whose)?,
        drive_pins: need_texts(roles, "drive_pins", whose)?,
        gate_pin: need_text(roles, "gate_pin", whose)?,
        two_ends: need_texts(roles, "two_ends", whose)?,
        path: need_texts(roles, "path", whose)?,
        joined_in_pairs: need_texts(roles, "joined_in_pairs", whose)?,
        joins_nothing: need_texts(roles, "joins_nothing", whose)?,
    })
}

pub fn number_of(value: &Json, whose: &str) -> Result<f64, String> {
    match value {
        Json::Number(text) => match text.parse::<f64>() {
            Ok(number) => Ok(number),
            Err(_) => Err(format!("{}: {} is no number", whose, text)),
        },
        _ => Err(format!("{}: a number is missing", whose)),
    }
}

fn read_pins(pins: &Json) -> Result<Pins, String> {
    let whose = "family/pins.json";
    let mut ends = Vec::new();
    for (kind, said) in fields_of(need(pins, "ends", whose)?) {
        ends.push((kind.clone(), pair(said, whose)?));
    }
    let mut joins = Vec::new();
    for (kind, said) in fields_of(need(pins, "joins", whose)?) {
        joins.push((kind.clone(), pairs(said, whose)?));
    }
    Ok(Pins {
        ends,
        ends_otherwise: pairs(need(pins, "ends_otherwise", whose)?, whose)?,
        joins,
        joins_by_ends: need_texts(pins, "joins_by_ends", whose)?,
        types_by_ends: need_texts(pins, "types_by_ends", whose)?,
        types_without: need_texts(pins, "types_without", whose)?,
    })
}

/// The rig that the builder's devices are for: flyback phases, a link and a bridge of four switches (classes/CLASS.json, `rig`).
pub const RIG: &str = "flyback-bridge";

impl Given {
    /// Reads what the builder needs. An error names the file and what it lacks.
    pub fn read(&self) -> Result<Data<'_>, String> {
        // The builder knows one shape of power path. A family of another is refused by its name, and one that names none too.
        match self.family.get("rig").and_then(text_of) {
            Some(rig) if rig == RIG => {}
            Some(rig) => return Err(format!("the builder of hand-ins makes devices for the rig {}, and the class's family file is for the rig {}", RIG, rig)),
            None => return Err(String::from("the class's family file names no rig")),
        }
        let family = read_family(&self.family)?;
        let kinds = Kinds {
            types: words(need(&self.kinds, "types", "the class's kinds file")?, "the class's kinds file")?,
            catalogue: words(need(&self.kinds, "catalogue", "the class's kinds file")?, "the class's kinds file")?,
        };
        let pins = read_pins(&self.pins)?;
        Ok(Data {
            given: self,
            family,
            kinds,
            pins,
            builder: need(&self.family, "builder", "the class's family file")?,
            refusals: need(&self.family, "refusals", "the class's family file")?,
        })
    }
}

impl<'a> Data<'a> {
    /// A figure of the builder's block, by its path: `"winding.fill"`.
    pub fn figure(&self, path: &str) -> Result<&'a Json, String> {
        let mut at: &'a Json = self.builder;
        for step in path.split('.') {
            at = match at.get(step) {
                Some(next) => next,
                None => return Err(format!("the class's family file: its builder has no {}", path)),
            };
        }
        Ok(at)
    }

    pub fn number(&self, path: &str) -> Result<f64, String> {
        number_of(self.figure(path)?, "the class's family file, builder")
    }

    pub fn word(&self, path: &str) -> Result<String, String> {
        match text_of(self.figure(path)?) {
            Some(word) => Ok(String::from(word)),
            None => Err(format!("the class's family file: its builder has no text {}", path)),
        }
    }

    /// A refusal, as the family file words it, with its names filled in.
    pub fn say(&self, rule: &str, fills: &[(&str, String)]) -> String {
        let said = match self.refusals.get(rule) {
            Some(entry) => match entry.get("says") {
                Some(Json::Text(text)) => text.clone(),
                _ => format!("(the family file words no refusal {})", rule),
            },
            None => format!("(the family file words no refusal {})", rule),
        };
        fill(said.as_str(), fills)
    }

    /// The pins of a kind, as the family file lists them, or the two ends of a part with two.
    pub fn pins_of(&self, kind: &str) -> &[String] {
        for (name, list) in &self.family.pins {
            if name.as_str() == kind {
                return list.as_slice();
            }
        }
        self.family.two_ends.as_slice()
    }

    /// The pins that carry a kind's current, two by two, in the order that the family file lists them.
    pub fn pairs_of(&self, kind: &str) -> Vec<(String, String)> {
        let mut carrying = Vec::new();
        for pin in self.pins_of(kind) {
            if !crate::obj::contains(&self.family.drive_pins, pin.as_str()) {
                carrying.push(pin.clone());
            }
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i + 1 < carrying.len() {
            out.push((carrying[i].clone(), carrying[i + 1].clone()));
            i += 2;
        }
        out
    }

    /// The nets that only the board drives: the gates, the phases and the coils.
    pub fn drives(&self) -> Vec<String> {
        let mut out = self.family.gates.clone();
        out.extend_from_slice(self.family.phases.as_slice());
        out.extend_from_slice(self.family.coils.as_slice());
        out
    }
}

/// A sentence with each `{name}` in it replaced by its value, in one pass, as Python's `format` does.
pub fn fill(template: &str, fills: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    loop {
        match rest.find('{') {
            None => {
                out.push_str(rest);
                return out;
            }
            Some(open) => {
                out.push_str(&rest[..open]);
                let after = &rest[open + 1..];
                let mut done = false;
                if let Some(close) = after.find('}') {
                    let name = &after[..close];
                    for (key, value) in fills {
                        if *key == name {
                            out.push_str(value.as_str());
                            rest = &after[close + 1..];
                            done = true;
                            break;
                        }
                    }
                }
                if !done {
                    out.push('{');
                    rest = after;
                }
            }
        }
    }
}
