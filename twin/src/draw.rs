//! The schematic check: draws the device file's schematic through the same edits that an agent uses, so the same checks
//! apply. Each edit goes to a log, and the server can open that log as a board.

use device::amount::read;
use device::Device;
use drawing::api;
use drawing::design::Design;
use drawing::units::{amps, millimetres, volts};
use json::{object, text, Json};
use units::Quantity;

/// A board that is being drawn, and the edits that led to it.
pub struct Drawn {
    pub design: Option<Design>,
    pub log: String,
}

impl Drawn {
    pub fn new() -> Drawn {
        Drawn { design: None, log: String::new() }
    }

    pub fn edit(&mut self, tool: &str, args: Json) -> Result<String, String> {
        let said = match api::apply(&mut self.design, tool, &args) {
            Ok(said) => said,
            Err(fault) => {
                let mut line = String::new();
                args.write(&mut line);
                return Err(format!("{}: {} ({})", tool, fault, line));
            }
        };
        object(vec![("tool", text(tool)), ("args", args)]).write(&mut self.log);
        self.log.push('\n');
        Ok(said)
    }

    pub fn design(&self) -> Result<&Design, String> {
        match &self.design {
            Some(design) => Ok(design),
            None => Err(String::from("there is no board yet")),
        }
    }
}

pub fn number(value: String) -> Json {
    Json::Number(value)
}

/// A length in the device file, as the edits write it: in millimetres.
fn length(value: &str) -> Result<Json, String> {
    Ok(number(millimetres(read(value, Quantity::Length)?)))
}

fn voltage(value: &str) -> Result<Json, String> {
    Ok(number(volts(read(value, Quantity::Voltage)?)))
}

/// Amperes to the milliampere.
fn amperes(value: &str) -> Result<Json, String> {
    Ok(number(amps(read(value, Quantity::Current)? / 1000)))
}

pub fn field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    match value.get(key) {
        Some(Json::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

pub fn must<'a>(value: &'a Json, key: &str, at: &str) -> Result<&'a str, String> {
    match field(value, key) {
        Some(text) => Ok(text),
        None => Err(format!("{} has no {}", at, key)),
    }
}

pub fn items<'a>(value: &'a Json, key: &str, at: &str) -> Result<&'a Vec<Json>, String> {
    match value.get(key) {
        Some(Json::List(items)) => Ok(items),
        _ => Err(format!("{} has no list {}", at, key)),
    }
}

/// A name with only what a file's name may have.
fn plain(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        out.push(if c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_' { c } else { '-' });
    }
    out
}

fn lands(device: &Device, drawn: &mut Drawn) -> Result<(), String> {
    for (name, land) in device.fields("lands")? {
        let mut pads = Vec::new();
        for pad in items(land, "pads", name)? {
            let Json::List(cells) = pad else {
                return Err(format!("{}: a pad is a list", name));
            };
            let mut words = Vec::new();
            for cell in cells {
                match cell {
                    Json::Text(word) => words.push(word.as_str()),
                    _ => return Err(format!("{}: a pad has texts", name)),
                }
            }
            if words.len() != 5 && words.len() != 6 {
                return Err(format!("{}: a pad has a pin, a place, a size and perhaps a hole", name));
            }
            let mut pad = vec![
                ("pin", text(words[0])),
                ("x", length(words[1])?),
                ("y", length(words[2])?),
                ("w", length(words[3])?),
                ("h", length(words[4])?),
            ];
            if words.len() == 6 {
                pad.push(("drill", length(words[5])?));
                pad.push(("round", Json::Bool(words[3] == words[4])));
            }
            pads.push(object(pad));
        }
        let body = items(land, "body", name)?;
        let mut sides = Vec::new();
        for side in body {
            match side {
                Json::Text(side) => sides.push(length(side)?),
                _ => return Err(format!("{}: its body has lengths", name)),
            }
        }
        if sides.len() != 4 {
            return Err(format!("{}: its body has four sides", name));
        }
        let body = object(vec![
            ("x0", sides[0].clone()),
            ("y0", sides[1].clone()),
            ("x1", sides[2].clone()),
            ("y1", sides[3].clone()),
        ]);
        drawn.edit("define_footprint", object(vec![("name", text(&plain(name))), ("body", body), ("pads", Json::List(pads))]))?;
    }
    Ok(())
}

fn types(device: &Device, drawn: &mut Drawn) -> Result<(), String> {
    for (name, kind) in device.fields("types")? {
        let source = must(kind, "source", name)?;
        let key = match source.find(',') {
            Some(at) => &source[..at],
            None => source,
        };
        if !device.has(&format!("sources.{}", key)) {
            return Err(format!("{}: {} isn't in the list of sources", name, key));
        }
        let mut args = vec![("name", text(name)), ("source", text(&format!("{}: {}", must(kind, "part", name)?, source)))];
        if field(kind, "capacitor").is_some() {
            args.push(("capacitor", Json::Bool(true)));
        }
        // Whatever `battery` says, such as its cells, the type is one. Only `false` says that it isn't.
        match kind.get("battery") {
            None | Some(Json::Bool(false)) => {}
            Some(_) => args.push(("battery", Json::Bool(true))),
        }
        for key in ["ground", "supply"] {
            if let Some(pin) = field(kind, key) {
                args.push((key, text(pin)));
            }
        }
        if let Some(sides) = kind.get("sides") {
            args.push(("sides", sides.clone()));
        }
        let mut pins = Vec::new();
        for pin in items(kind, "pins", name)? {
            let mut made = vec![
                ("number", text(must(pin, "pin", name)?)),
                ("name", text(must(pin, "name", name)?)),
                ("role", text(must(pin, "role", name)?)),
            ];
            if let Some(side) = field(pin, "side") {
                made.push(("side", text(side)));
            }
            if let Some(least) = field(pin, "min") {
                made.push(("min_v", voltage(least)?));
            }
            if let Some(most) = field(pin, "max") {
                made.push(("max_v", voltage(most)?));
            }
            pins.push(object(made));
        }
        args.push(("pins", Json::List(pins)));
        drawn.edit("define_device", object(args))?;
    }
    Ok(())
}

/// Draws the schematic. Nothing has a place on the board yet.
pub fn schematic(device: &Device) -> Result<Drawn, String> {
    let mut drawn = Drawn::new();
    drawn.edit("new_board", object(vec![
        ("name", text(device.text("name")?)),
        ("width", length(device.text("board.width")?)?),
        ("height", length(device.text("board.height")?)?),
    ]))?;
    for net in device.list("nets")? {
        let name = must(net, "name", "a net")?;
        let mut args = vec![("name", text(name)), ("kind", text(must(net, "kind", name)?))];
        for key in ["stands_on", "why"] {
            if let Some(value) = field(net, key) {
                args.push((key, text(value)));
            }
        }
        if let Some(value) = field(net, "amps") {
            args.push(("amps", amperes(value)?));
        }
        drawn.edit("add_net", object(args))?;
    }
    // A station finds a figure by a path with dots in it, such as `types.relay.heat`. A name with a dot of its own sends it elsewhere.
    for list in ["types", "parts", "lands"] {
        for (name, _) in device.fields(list)? {
            if name.as_str().contains('.') {
                return Err(format!("{} in {} has a dot in its name", name, list));
            }
        }
    }
    lands(device, &mut drawn)?;
    types(device, &mut drawn)?;
    for (name, part) in device.fields("parts")? {
        let kind = must(part, "type", name)?;
        let land = device.text(&format!("types.{}.land", kind))?;
        let mut args = vec![("name", text(name)), ("device", text(kind)), ("footprint", text(&plain(land)))];
        if let Some(value) = field(part, "value") {
            args.push(("value", text(value)));
        }
        if let Some(value) = field(part, "ohms") {
            args.push(("ohms", number(drawing::units::ohms(read(value, Quantity::Resistance)? / 1000))));
            let share = read(must(part, "tolerance", name)?, Quantity::Share)?;
            args.push(("tolerance", number(millimetres(share * 100))));
        }
        match part.get("pins") {
            Some(pins) => args.push(("pins", pins.clone())),
            None => return Err(format!("{} has no pins", name)),
        }
        drawn.edit("add_part", object(args))?;
    }
    for path in device.list("paths")? {
        let part = must(path, "part", "a path")?;
        let mut args = vec![("part", text(part)), ("a", text(must(path, "a", part)?)), ("b", text(must(path, "b", part)?))];
        if let Some(fuse) = field(path, "fuse") {
            args.push(("fuse_amps", amperes(fuse)?));
        }
        drawn.edit("add_path", object(args))?;
    }
    for level in device.list("levels")? {
        let net = must(level, "net", "a level")?;
        let mut args = vec![
            ("net", text(net)),
            ("min_v", voltage(must(level, "min", net)?)?),
            ("max_v", voltage(must(level, "max", net)?)?),
            ("why", text(must(level, "why", net)?)),
        ];
        if let Some(from) = field(level, "from") {
            args.push(("from", text(from)));
        }
        drawn.edit("set_level", object(args))?;
    }
    Ok(drawn)
}

/// The station: draws the schematic and puts it through the proved checks.
pub fn station(device: &Device, out: &str) -> Result<bool, String> {
    let drawn = schematic(device)?;
    super::trip::save(out, "schematic.jsonl", &drawn.log)?;
    let design = drawn.design()?;
    match api::try_schematic(design) {
        Ok(sound) => {
            println!(
                "schematic: PASS. {} parts, {} nets, {} pins' voltages checked against their limits",
                design.parts.len(), design.nets.len(), sound.voltages.checked
            );
            Ok(true)
        }
        Err(fault) => {
            println!("schematic: FAIL. {}", fault);
            Ok(false)
        }
    }
}
