//! A device with no power stage: a fuse, a relay and an outlet, such as a smart plug. Two stations look at it.
//!
//! `load` carries the rated current from the plug to the outlet and says what each part on the way bears, what a short at the
//! outlet would drive, and what passes with the relay open. It writes what each part loses to `losses.json`, for `heat`.
//! `relay` closes the contact at the worst moment, holds the open contact against a surge, and asks whether anything could
//! tell that it has welded.
//!
//! No program runs here, so nothing here says that a program switches when it should.

use crate::findings::{least, most, report, Finding};
use crate::plan::{chain, mains_pins, terminal};
use crate::rigs::{wants, Rig};
use crate::trip::save;
use device::amount::{read, round, si};
use device::Device;
use json::Json;
use units::Quantity;

const ROOT: f64 = 1.4142135623730951;

/// A part that the outlet's current goes through.
struct Step {
    part: String,
    kind: String,
    ohms: f64,
    from: String,
    to: String,
}

impl Step {
    fn at(&self, figure: &str) -> String {
        format!("types.{}.model.{}", self.kind, figure)
    }

    fn on(&self) -> String {
        format!("part:{}", self.part)
    }

    /// A relay is a part whose type says how long it takes to operate.
    fn switches(&self, device: &Device) -> bool {
        device.has(&self.at("operate"))
    }

    fn melts(&self, device: &Device) -> bool {
        device.has(&self.at("melt"))
    }
}

fn text<'a>(json: &'a Json, key: &str) -> Option<&'a str> {
    match json.get(key) {
        Some(Json::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// The net of a part's pin. A path gives the pin's number, and a part may give its name.
fn net_of(device: &Device, part: &str, pin: &str) -> Result<Option<String>, String> {
    let kind = device.text(&format!("parts.{}.type", part))?;
    let mut called = vec![String::from(pin)];
    for one in device.list(&format!("types.{}.pins", kind))? {
        if text(one, "pin") == Some(pin) {
            if let Some(name) = text(one, "name") {
                called.push(String::from(name));
            }
        }
    }
    for (name, net) in device.fields(&format!("parts.{}.pins", part))? {
        if called.contains(name) {
            return Ok(match net {
                Json::Text(net) => Some(net.clone()),
                _ => None,
            });
        }
    }
    Ok(None)
}

/// What a part on the way resists with: a contact, a fuse, or a resistor.
fn resists(device: &Device, part: &str, kind: &str) -> Result<f64, String> {
    for path in [format!("types.{}.model.contact", kind), format!("types.{}.model.series", kind), format!("parts.{}.ohms", part)] {
        if device.has(&path) {
            // A resistor of a design is plain text, and a type's figure has its mark and its source.
            return if path.starts_with("parts.") {
                Ok(si(read(device.text(&path)?, Quantity::Resistance)?, Quantity::Resistance))
            } else {
                device.si(&path, Quantity::Resistance)
            };
        }
    }
    Err(format!("{} stands between the plug and the outlet, and nothing says what it resists (its type's model.contact or model.series)", part))
}

/// The parts between two nets, by the design's paths: the shortest way, or none.
fn way(device: &Device, from: &str, to: &str) -> Result<Option<Vec<Step>>, String> {
    let mut links = Vec::new();
    for path in device.list("paths")? {
        let (Some(part), Some(a), Some(b)) = (text(path, "part"), text(path, "a"), text(path, "b")) else {
            return Err(String::from("a path has no part, a or b"));
        };
        if let (Some(a), Some(b)) = (net_of(device, part, a)?, net_of(device, part, b)?) {
            links.push((String::from(part), a, b));
        }
    }
    // For each net that was reached, the link that led there.
    let mut reached: Vec<(String, Option<usize>)> = vec![(String::from(from), None)];
    let mut next = 0;
    while next < reached.len() {
        let here = reached[next].0.clone();
        for k in 0..links.len() {
            let (_, a, b) = &links[k];
            let far = if *a == here { b } else if *b == here { a } else { continue };
            if !reached.iter().any(|(net, _)| net == far) {
                reached.push((far.clone(), Some(k)));
            }
        }
        next += 1;
    }
    let mut here = String::from(to);
    let mut steps = Vec::new();
    loop {
        let Some((_, by)) = reached.iter().find(|(net, _)| *net == here) else {
            return Ok(None);
        };
        let Some(k) = by else {
            steps.reverse();
            return Ok(Some(steps));
        };
        let (part, a, b) = &links[*k];
        let before = if *b == here { a } else { b };
        let kind = device.text(&format!("parts.{}.type", part))?;
        steps.push(Step { part: part.clone(), kind: String::from(kind), ohms: resists(device, part, kind)?, from: before.clone(), to: here.clone() });
        here = before.clone();
    }
}

/// The device's two ways, and the net of the outlet's live pin.
struct Ways {
    line: Vec<Step>,
    neutral: Vec<Step>,
    outlet: String,
    live: String,
}

impl Ways {
    fn all(&self) -> Vec<&Step> {
        let mut all = Vec::new();
        for step in self.line.iter().chain(self.neutral.iter()) {
            all.push(step);
        }
        all
    }

    fn ohms(&self) -> f64 {
        let mut sum = 0.0;
        for step in self.all() {
            sum += step.ohms;
        }
        sum
    }
}

fn ways(device: &Device) -> Result<Ways, String> {
    let Some((line, neutral)) = mains_pins(device)? else {
        return Err(String::from("no part is the mains' terminal"));
    };
    let outlet = String::from(device.text("load.outlet")?);
    let mut part = None;
    for (name, one) in device.fields("parts")? {
        if name.as_str() == outlet {
            part = Some(one);
        }
    }
    let Some(part) = part else {
        return Err(format!("load.outlet names {}, and there is no such part", outlet));
    };
    let Some((live, back)) = terminal(part) else {
        return Err(format!("the outlet {} has no pins L and N on nets", outlet));
    };
    let found = |from: &str, to: &str| match way(device, from, to) {
        Ok(Some(steps)) => Ok(steps),
        Ok(None) => Err(format!("no path joins the plug's {} to the outlet's {}", from, to)),
        Err(why) => Err(why),
    };
    Ok(Ways { line: found(&line, &live)?, neutral: found(&neutral, &back)?, outlet, live })
}

/// What passes round an open contact, in amperes: through the resistors in a row and the capacitors that stand across it.
fn round_it(device: &Device, step: &Step, volts: f64, hertz: f64) -> Result<f64, String> {
    let mut amps = match chain(device, &step.from, &step.to)? {
        Some(ohms) => volts / ohms,
        None => 0.0,
    };
    for (name, part) in device.fields("parts")? {
        let kind = text(part, "type").unwrap_or("");
        let farads = format!("types.{}.model.farads", kind);
        if name.as_str() == step.part.as_str() || !device.has(&farads) {
            continue;
        }
        let Some(Json::Object(pins)) = part.get("pins") else {
            continue;
        };
        let touches = |net: &str| pins.iter().any(|(_, to)| match to { Json::Text(to) => to.as_str() == net, _ => false });
        if touches(&step.from) && touches(&step.to) {
            amps += volts * 2.0 * 3.141592653589793 * hertz * device.si(&farads, Quantity::Capacitance)?;
        }
    }
    Ok(amps)
}

pub fn load(device: &Device, out: &str) -> Result<bool, String> {
    wants(device, Rig::SwitchedLoad)?;
    let ways = ways(device)?;
    let amps = device.si("rating.current", Quantity::Current)?;
    let volts = device.si("rating.voltage", Quantity::Voltage)?;
    let hertz = device.si("rating.frequency", Quantity::Frequency)?;
    let mut all: Vec<Finding> = Vec::new();
    if device.has("rules.rated_current") {
        all.push(most(&["device"], "the current that it is made for, against the most that its class allows", amps, device.si("rules.rated_current", Quantity::Current)?, "A"));
    }
    let short = volts / (device.si("mains.resistance", Quantity::Resistance)? + ways.ohms());
    let mut lets = amps;
    for step in ways.all() {
        if step.melts(device) {
            let rated = device.si(&step.at("rated"), Quantity::Current)?;
            lets = if rated > lets { rated } else { lets };
            all.push(most(&[&step.on()], "rated current through the fuse", amps, rated, "A"));
            all.push(most(&[&step.on()], "current into a short at the outlet, which the fuse has to break", short, device.si(&step.at("breaking"), Quantity::Current)?, "A"));
        }
    }
    let mut leak = 0.0;
    for step in ways.all() {
        if step.switches(device) {
            all.push(most(&[&step.on()], "current through the contact, as much as the fuse lets through for hours", lets, device.si(&step.at("most_amps"), Quantity::Current)?, "A"));
            leak += round_it(device, step, volts, hertz)?;
        }
    }
    if device.has("rules.off_leak") {
        let on = format!("net:{}", ways.live);
        all.push(most(&[&on], "current that reaches the outlet with the relay open", leak * 1000.0, device.si("rules.off_leak", Quantity::Current)? * 1000.0, "mA"));
    }
    let (mut lost, mut rows) = (0.0, Vec::new());
    for step in ways.all() {
        let watts = amps * amps * step.ohms;
        lost += watts;
        rows.push(format!("  \"{}\": {}", step.part, round(watts, 4)));
    }
    save(out, "losses.json", &format!("{{\n{}\n}}\n", rows.join(",\n")))?;
    let figures = format!("    \"rated_amps\": {}, \"lost_W\": {}, \"drop_V\": {}, \"amps_into_a_short\": {}", round(amps, 2), round(lost, 3), round(amps * ways.ohms(), 3), round(short, 0));
    let says = format!("{} A to {} through {} parts, which lose {} W", round(amps, 2), ways.outlet, rows.len(), round(lost, 2));
    report(out, "load", &says, &all, &figures)
}

pub fn relay(device: &Device, out: &str) -> Result<bool, String> {
    wants(device, Rig::SwitchedLoad)?;
    let ways = ways(device)?;
    let volts = device.si("rating.voltage", Quantity::Voltage)?;
    let live = format!("net:{}", ways.live);
    let mut all: Vec<Finding> = Vec::new();
    let mut opens = 0;
    for step in &ways.line {
        if step.switches(device) {
            opens += 1;
        }
    }
    all.push(least(&[&live], "relays that open the live line to the outlet", opens as f64, 1.0, ""));
    let rush = volts * ROOT / (device.si("mains.resistance", Quantity::Resistance)? + ways.ohms() + device.si("load.rush_ohms", Quantity::Resistance)?);
    let mut times = Vec::new();
    for step in ways.all() {
        if !step.switches(device) {
            continue;
        }
        let on = step.on();
        all.push(most(&[&on], "current at the first moment, when it closes on the crest of the mains into an empty capacitor", rush, device.si(&step.at("most_rush"), Quantity::Current)?, "A"));
        // The most that the net before the contact can have, as the design states it, or else the crest of the mains.
        let mut surge = volts * ROOT;
        for level in device.list("levels")? {
            if text(level, "net") == Some(step.from.as_str()) || text(level, "net") == Some(step.to.as_str()) {
                if let Some(most) = text(level, "max") {
                    let most = si(read(most, Quantity::Voltage)?, Quantity::Voltage);
                    surge = if most > surge { most } else { surge };
                }
            }
        }
        all.push(most(&[&on], "peak voltage across the open contact in a surge", surge, device.si(&step.at("gap_stands"), Quantity::Voltage)? * ROOT, "V"));
        times.push(format!("\"{}\": {{\"closes_in_ms\": {}, \"opens_in_ms\": {}}}", step.part, round(device.si(&step.at("operate"), Quantity::Time)? * 1000.0, 1), round(device.si(&step.at("release"), Quantity::Time)? * 1000.0, 1)));
    }
    // A welded contact leaves the outlet live, and only a part that is joined to the outlet's own net can tell.
    let mut sees = 0;
    for (name, part) in device.fields("parts")? {
        let on_way = name.as_str() == ways.outlet.as_str() || ways.all().iter().any(|step| step.part.as_str() == name.as_str());
        if let (false, Some(Json::Object(pins))) = (on_way, part.get("pins")) {
            if pins.iter().any(|(_, net)| match net { Json::Text(net) => net.as_str() == ways.live.as_str(), _ => false }) {
                sees += 1;
            }
        }
    }
    all.push(least(&[&live], "parts that are joined to the outlet's live pin, without which nothing can tell that the contact has welded", sees as f64, 1.0, ""));
    let says = format!("{} opens the live line, and closing it on a crest drives {} A", if opens == 1 { String::from("one relay") } else { format!("{} relays", opens) }, round(rush, 1));
    report(out, "relay", &says, &all, &format!("    {}", times.join(", ")))
}
