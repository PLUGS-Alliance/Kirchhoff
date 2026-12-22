//! The control board's rules, as `bench/small.py` judges them: do the small parts give the chip what its program takes for
//! granted? Each rule holds for any control board with a chip that reads, drivers that switch, and relays.
//!
//! The rules are numbered as in `small.py`, and `README.md` gives the electrical reason for each. The findings come out in
//! the same order as Python's, with the same words.

use crate::amount::{round_to, si};
use crate::circuit::{net, truthy, Circuit, Net, Nets, Part};
use crate::data::{has, items, path, text_at, Limits};
use crate::stations::{finding, Finding, Station};
use json::Json;
use std::f64::consts::PI;

/// What the rules take for granted where no sheet in the device file says it: `bench/board.json`, which `bench/small.py`
/// reads too.
pub struct BoardFacts {
    gate_charge: Vec<(String, f64)>,
    pub(crate) ties: f64,
    people: f64,
    degree: f64,
    /// F: what a relay's coil and its transistor hold by themselves.
    stray: f64,
    bodies: Vec<(String, f64, f64)>,
    pub(crate) orders: Vec<(String, String, String)>,
    pub(crate) reads: Vec<(String, String, String)>,
}

fn value_of(file: &Json, key: &str) -> Result<f64, String> {
    match file.get(key) {
        Some(row) => crate::data::number_at(row, "value"),
        None => Err(format!("board.json has no {}", key)),
    }
}

/// The rows of a table in board.json, without its `about`.
fn rows_of(file: &Json, key: &str) -> Result<Vec<(String, Json)>, String> {
    match file.get(key) {
        Some(table) => {
            let mut out = Vec::new();
            for (name, row) in crate::data::fields(table) {
                if name.as_str() != "about" {
                    out.push((name, row));
                }
            }
            Ok(out)
        }
        None => Err(format!("board.json has no {}", key)),
    }
}

/// A word of a pair such as `["phase", 0]`, as text.
fn word(row: &Json, at: usize) -> Result<String, String> {
    match crate::data::items(row).get(at) {
        Some(Json::Text(t)) => Ok(t.clone()),
        Some(Json::Number(n)) => Ok(n.clone()),
        _ => Err(String::from("board.json has a pair that is not two words")),
    }
}

impl BoardFacts {
    pub fn from_json(file: &Json) -> Result<BoardFacts, String> {
        let mut gate_charge = Vec::new();
        for (kind, said) in rows_of(file, "gate_charge")? {
            gate_charge.push((kind, crate::data::number(&said)?));
        }
        let mut bodies = Vec::new();
        for (name, row) in rows_of(file, "bodies")? {
            let gives = crate::data::number_at(&row, "watts")? * crate::data::number_at(&row, "derating")?;
            bodies.push((name, crate::data::number_at(&row, "volts")?, gives));
        }
        let mut orders = Vec::new();
        for (name, row) in rows_of(file, "orders")? {
            orders.push((name, word(&row, 0)?, word(&row, 1)?));
        }
        let mut reads = Vec::new();
        for (name, row) in rows_of(file, "reads")? {
            reads.push((name, word(&row, 0)?, word(&row, 1)?));
        }
        Ok(BoardFacts { gate_charge, ties: value_of(file, "ties")?, people: value_of(file, "people")?, degree: value_of(file, "degree")?, stray: value_of(file, "stray")?, bodies, orders, reads })
    }

    /// What a gate of this kind takes at 12 V.
    fn gate_charge(&self, kind: &str) -> Result<f64, String> {
        for (name, charge) in &self.gate_charge {
            if name.as_str() == kind {
                return Ok(*charge);
            }
        }
        Err(format!("KeyError: '{}'", kind))
    }
}

/// A part with two ends between two nets, and what it is worth: ohms for a resistor.
#[derive(Clone)]
pub struct Edge {
    pub part: String,
    pub a: Net,
    pub b: Net,
    pub ohms: f64,
}

impl Edge {
    pub(crate) fn touches(&self, one: &Net) -> bool {
        self.a == *one || self.b == *one
    }

    pub(crate) fn between(&self, x: &Net, y: &Net) -> bool {
        Nets::pair(&self.a, &self.b).same(&Nets::pair(x, y))
    }

    /// The other end, seen from one of them.
    pub(crate) fn other(&self, from: &Net) -> Net {
        if self.a == *from { self.b.clone() } else { self.a.clone() }
    }
}

/// A pin as a type lists it.
#[derive(Clone)]
pub struct Listed {
    pub name: String,
    pub role: String,
    pub min: Option<Json>,
    pub max: Option<Json>,
}

/// What a coil does to the transistor that lets it go.
struct LetGo {
    transistor: String,
    drain: Net,
    volts: f64,
    stands: f64,
}

/// The most that the transistor of a relay's coil sees when it turns off, and what its sheet lets it stand. The coil goes
/// on pushing its current, I = V / R, into whatever is beside it:
///
/// - a diode to the supply: V, the diode's own drop, and I times the resistor in series with it
/// - a clamp (tvs or varistor): the voltage that its sheet says, on top of V if it leads to the supply
/// - a resistor alone: V + I R
/// - a capacitor, with or without a resistor: at most V + I R + I sqrt(L / C), when all of the coil's energy goes into it
/// - nothing: the same, with the few picofarads that the coil and the transistor have themselves, so far past any rating
///
/// The gentlest of them counts. `None` when a figure that this needs is not stated: the supply's most, the coil's ohms or
/// henries, or what the drain stands.
fn let_go(b: &Board, relay: &Part, one: &Net, other: &Net) -> Result<Option<LetGo>, String> {
    let c = b.c;
    for name in c.of(&["fet-small"]) {
        let q = match c.part(name.as_str()) {
            Some(found) => found,
            None => continue,
        };
        let (drain_pin, source_pin) = c.kinds.end_pins(q.kind.as_str())?;
        let drain = q.pin_strict(drain_pin.as_str())?;
        let top = if drain == *one {
            other.clone()
        } else if drain == *other {
            one.clone()
        } else {
            continue;
        };
        let source = q.pin_strict(source_pin.as_str())?;
        let mut stands = None;
        for pin in listed_pins(c, q)? {
            if pin.name == drain_pin {
                if let Some(most) = &pin.max {
                    stands = Some(si(most)?);
                }
            }
        }
        let (Some(stands), Some(volts), Some(ohms), Some(henries)) = (stands, supply_most(b, &top)?, c.find_figure(relay, "coil")?, c.find_figure(relay, "coil_henries")?) else {
            return Ok(None);
        };
        let amps = volts / ohms;
        let mut most = volts + amps * (henries / b.facts.stray).sqrt();
        for (end, above) in [(&top, volts), (&source, 0.0)] {
            // From the drain to this end: straight, or with one resistor before or after.
            let mut paths = vec![(drain.clone(), end.clone(), 0.0)];
            for r in &b.resistors {
                if r.between(&drain, end) {
                    let level = volts + amps * r.ohms;
                    if end == &top && level < most {
                        most = level;
                    }
                } else if r.touches(&drain) {
                    paths.push((r.other(&drain), end.clone(), r.ohms));
                } else if r.touches(end) {
                    paths.push((drain.clone(), r.other(end), r.ohms));
                }
            }
            for (from, to, series) in &paths {
                let mut held = 0.0;
                for cap in &b.caps {
                    if cap.between(from, to) {
                        held += b.farads_of(&cap.part)?;
                    }
                }
                if held > 0.0 {
                    let level = volts + amps * series + amps * (henries / held).sqrt();
                    if level < most {
                        most = level;
                    }
                }
                for d in c.of(&["diode", "tvs", "varistor"]) {
                    let Some(found) = c.part(d.as_str()) else {
                        continue;
                    };
                    let (a, k) = found.ends()?;
                    let drop = if found.kind.as_str() == "diode" {
                        if a != *from || k != *to {
                            continue; // the other way round, it takes nothing from the coil
                        }
                        c.figure_or(found, "forward", 1.5)? + amps * c.figure_or(found, "slope", 0.0)?
                    } else if Nets::pair(&a, &k).same(&Nets::pair(from, to)) {
                        c.figure(found, "clamp")?
                    } else {
                        continue;
                    };
                    let level = above + drop + amps * series;
                    if level < most {
                        most = level;
                    }
                }
            }
        }
        return Ok(Some(LetGo { transistor: q.name.clone(), drain, volts: most, stands }));
    }
    Ok(None)
}

/// The most that a net can have, from the outputs that feed it: each one's stated most, through small resistors, fuses
/// and diodes. `None` when nothing that states it does.
fn supply_most(b: &Board, at: &Net) -> Result<Option<f64>, String> {
    let c = b.c;
    let mut near = b.passes()?;
    for name in c.of(&["diode"]) {
        if let Some(p) = c.part(name.as_str()) {
            let (a, k) = p.ends()?;
            near.push(Edge { part: p.name.clone(), a, b: k, ohms: 0.0 });
        }
    }
    let mut found: Option<f64> = None;
    // Straight, or through small resistors and fuses; through a diode only when nothing nearer states it.
    for through in [b.passes()?, near] {
        if found.is_some() {
            break;
        }
        let reach = walk(at, &through);
        for i in 0..c.parts.len() {
            for pin in &b.listed[i] {
                if pin.role.as_str() == "power_out" && reach.has(&c.parts[i].pin(pin.name.as_str())) {
                    if let Some(said) = &pin.max {
                        let most = si(said)?;
                        found = Some(match found {
                            Some(before) if before > most => before,
                            _ => most,
                        });
                    }
                }
            }
        }
    }
    Ok(found)
}

/// Every net that can be reached from one, through the parts that `through` lets pass.
pub fn walk(start: &Net, through: &[Edge]) -> Nets {
    let mut seen = Nets::new();
    seen.add(start);
    let mut queue = vec![start.clone()];
    while let Some(at) = queue.pop() {
        for edge in through {
            for (one, other) in [(&edge.a, &edge.b), (&edge.b, &edge.a)] {
                if *one == at && !seen.has(other) {
                    seen.add(other);
                    queue.push(other.clone());
                }
            }
        }
    }
    seen
}

pub(crate) fn show(at: &Net) -> String {
    match at {
        Some(name) => name.clone(),
        None => String::from("None"),
    }
}

pub(crate) fn on_part(name: &str) -> String {
    format!("part:{}", name)
}

pub(crate) fn on_net(at: &Net) -> String {
    format!("net:{}", show(at))
}

pub(crate) struct Board<'a> {
    pub(crate) c: &'a Circuit,
    pub(crate) facts: &'a BoardFacts,
    pub(crate) mains: &'a Mains,
    pub(crate) findings: Vec<Finding>,
    pub(crate) resistors: Vec<Edge>,
    pub(crate) caps: Vec<Edge>,
    pub(crate) listed: Vec<Vec<Listed>>,
    pub(crate) chips: Vec<usize>,
    pub(crate) chip: Option<usize>,
    pub(crate) ties: Vec<Edge>,
}

impl<'a> Board<'a> {
    pub(crate) fn add(&mut self, on: Vec<String>, what: String, value: f64, limit: f64, unit: &str, at_most: bool) {
        self.findings.push(finding(on, what, value, limit, unit, at_most));
    }

    pub(crate) fn part(&self, at: usize) -> &'a Part {
        &self.c.parts[at]
    }

    pub(crate) fn ohms(&self, p: &Part) -> Result<f64, String> {
        self.c.figure_or(p, "ohms", 0.0)
    }

    pub(crate) fn farads(&self, p: &Part) -> Result<f64, String> {
        if p.has("value") { self.c.figure_or(p, "value", 0.0) } else { self.c.figure_or(p, "capacitance", 0.0) }
    }

    pub(crate) fn farads_of(&self, name: &str) -> Result<f64, String> {
        match self.c.part(name) {
            Some(p) => self.farads(p),
            None => Ok(0.0),
        }
    }

    pub(crate) fn ohms_of(&self, name: &str) -> Result<f64, String> {
        match self.c.part(name) {
            Some(p) => self.ohms(p),
            None => Ok(0.0),
        }
    }

    /// The sum of the capacitors between two nets.
    pub(crate) fn held_between(&self, x: &Net, y: &Net) -> Result<f64, String> {
        let mut total = 0.0;
        for cap in &self.caps {
            if cap.between(x, y) {
                total = total + self.farads_of(&cap.part)?;
            }
        }
        Ok(total)
    }

    pub(crate) fn resistors_between(&self, x: &Net, y: &Net) -> Vec<Edge> {
        let mut out = Vec::new();
        for r in &self.resistors {
            if r.between(x, y) {
                out.push(r.clone());
            }
        }
        out
    }

    pub(crate) fn is_shunt(&self, p: &Part) -> Result<bool, String> {
        Ok(p.type_name == self.c.roles.shunt_type || self.c.own_kind(p)?.as_deref() == Some("shunt"))
    }

    pub(crate) fn shunts(&self) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for p in &self.c.parts {
            if self.is_shunt(p)? {
                out.push(p.name.clone());
            }
        }
        Ok(out)
    }

    /// The passes from an output to a supply: small resistors and fuses.
    pub(crate) fn passes(&self) -> Result<Vec<Edge>, String> {
        let mut out = Vec::new();
        for r in &self.resistors {
            if r.ohms <= 100.0 {
                out.push(r.clone());
            }
        }
        for p in &self.c.parts {
            if p.type_name.contains("fuse") || p.kind.as_str() == "fuse" {
                let (a, b) = p.ends()?;
                out.push(Edge { part: p.name.clone(), a, b, ohms: 0.0 });
            }
        }
        Ok(out)
    }
}

fn listed_pins(c: &Circuit, p: &Part) -> Result<Vec<Listed>, String> {
    let entry = c.type_of(p)?;
    let mut out = Vec::new();
    if let Some(pins) = entry.get("pins") {
        for pin in items(pins) {
            let name = match text_at(&pin, "name") {
                Some(t) => String::from(t),
                None => return Err(String::from("KeyError: 'name'")),
            };
            let role = match text_at(&pin, "role") {
                Some(t) => String::from(t),
                None => return Err(String::from("KeyError: 'role'")),
            };
            out.push(Listed { name, role, min: pin.get("min").cloned(), max: pin.get("max").cloned() });
        }
    }
    Ok(out)
}

fn edges(c: &Circuit, kinds: &[&str], nonzero_ohms: bool) -> Result<Vec<Edge>, String> {
    let mut out = Vec::new();
    for name in c.of(kinds) {
        let p = match c.part(name.as_str()) {
            Some(found) => found,
            None => continue,
        };
        let ohms = c.figure_or(p, "ohms", 0.0)?;
        if nonzero_ohms && ohms == 0.0 {
            continue;
        }
        let (a, b) = p.ends()?;
        out.push(Edge { part: name.clone(), a, b, ohms });
    }
    Ok(out)
}

fn control(c: &Circuit) -> Result<&Json, String> {
    path(&c.device, &["control"])
}

/// `float(device['control'][name][0].split()[0])`: the number of a setting, with its unit left off.
fn plain(c: &Circuit, name: &str) -> Result<f64, String> {
    let said = path(&c.device, &["control", name])?;
    let first = match said {
        Json::List(all) => match all.first() {
            Some(Json::Text(t)) => t.clone(),
            _ => return Err(format!("control {} is no text", name)),
        },
        _ => return Err(format!("control {} is no list", name)),
    };
    let word = match first.split_whitespace().next() {
        Some(w) => String::from(w),
        None => return Err(String::from("IndexError: list index out of range")),
    };
    crate::amount::number(word.as_str())
}

fn degrees(x: f64) -> f64 {
    x * (180.0 / PI)
}

/// Python's `max(a, b)`: the first unless the second is greater.
fn py_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// Python's `str[5:]`.
fn after_five(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for c in text.chars() {
        if at >= 5 {
            out.push(c);
        }
        at += 1;
    }
    out
}

/// What the rules take from the Specification: the highest and the lowest mains that count as good, as shares of the
/// rated voltage, and how long a unit waits after a fault (H10). `bench/small.py` reads the same keys through `L`.
pub struct Mains {
    pub high: f64,
    pub low: f64,
    pub wait: f64,
}

impl Mains {
    /// The three from the Specification port, under the run's profile.
    pub fn read<L: Limits>(limits: &L) -> Result<Mains, String> {
        Ok(Mains { high: limits.limit("high_voltage")?, low: limits.limit("low_voltage")?, wait: limits.limit("wait")? })
    }
}

/// The control board's rules, with `limits` the Specification port under the run's profile.
pub fn small<L: Limits>(c: &Circuit, facts: &BoardFacts, limits: &L) -> Result<Station, String> {
    // These rules look at the whole control board, so they ask for every name that a class can give.
    c.roles.whole()?;
    let mains = Mains::read(limits)?;
    let mut listed = Vec::new();
    for p in &c.parts {
        listed.push(listed_pins(c, p)?);
    }
    let resistors = edges(c, &["res"], true)?;
    let caps = edges(c, &["cap"], false)?;
    let mut chips = Vec::new();
    for at in 0..c.parts.len() {
        let mut powered = false;
        for pin in &listed[at] {
            if pin.role.as_str() == "power_in" || pin.role.as_str() == "power_out" {
                powered = true;
            }
        }
        if listed[at].len() >= 3 && powered {
            chips.push(at);
        }
    }
    let mut chip = None;
    for at in 0..c.parts.len() {
        if c.parts[at].kind.as_str() == "controller" {
            chip = Some(at);
            break;
        }
    }
    let mut ties = Vec::new();
    for r in &resistors {
        if r.ohms <= facts.ties {
            ties.push(r.clone());
        }
    }
    let mut b = Board { c, facts, mains: &mains, findings: Vec::new(), resistors, caps, listed, chips, chip, ties };
    rules(&mut b)?;
    let mut broken = Vec::new();
    for f in &b.findings {
        if !f.holds {
            broken.push(f.clone());
        }
    }
    let mut says = format!("{} rules for the control board, and {} broken", b.findings.len(), broken.len());
    if let Some(first) = broken.first() {
        let place = match first.on.first() {
            Some(p) => p.clone(),
            None => String::new(),
        };
        says.push_str(format!(", the first at {}", after_five(place.as_str())).as_str());
    }
    Ok(Station { name: String::from("small"), says, findings: b.findings })
}

fn rules(b: &mut Board) -> Result<(), String> {
    let c = b.c;
    let r = &c.roles;
    // 1. Each ground of a chip leads to the return of its side, or to the switched net that its driver stands on.
    let mut feet = Nets::new();
    for name in c.of(&["fet-high", "fet-low"]) {
        if let Some(p) = c.part(name.as_str()) {
            feet.add(&p.ends()?.1);
        }
    }
    let mut swinging = Nets::new();
    let fixed_returns = Nets::of(&[r.panel_return.as_str(), r.bridge_return.as_str(), r.link_return.as_str(), r.ground.as_str(), r.drive_ground.as_str()]);
    for one in &feet.items {
        if !fixed_returns.has(one) {
            swinging.add(one);
        }
    }
    let mut returns = Nets::new();
    for one in &Nets::of(&[r.panel_return.as_str(), r.link_return.as_str(), r.bridge_return.as_str()]).union(&feet).items {
        returns.join(&walk(one, &b.ties));
    }
    let chips = b.chips.clone();
    for &at in &chips {
        let p = b.part(at);
        for pin in b.listed[at].clone() {
            let place = p.pin(pin.name.as_str());
            let ground = ["GND", "VSS", "VSSA", "VSSB", "-IN", "-OUT"].contains(&pin.name.as_str()) || pin.role.as_str() == "power_return";
            if truthy(&place) && ground {
                let value = if returns.has(&place) { 1.0 } else { 0.0 };
                b.add(vec![on_part(&p.name), on_net(&place)], format!("whether its pin {} leads to a return", pin.name), value, 1.0, "", false);
            }
        }
    }

    // 2. Each supply pin has something that feeds it: an output, or a diode or a small resistor from one.
    let mut sources = Nets::new();
    for at in 0..c.parts.len() {
        for pin in &b.listed[at] {
            if pin.role.as_str() == "power_out" {
                let place = c.parts[at].pin(pin.name.as_str());
                if place.is_some() {
                    sources.add(&place);
                }
            }
        }
    }
    let passes = b.passes()?;
    let mut fed = Nets::new();
    let mut starts = sources.clone();
    starts.add(&net(r.panel.as_str()));
    for one in &starts.items {
        fed.join(&walk(one, &passes));
    }
    for name in c.of(&["diode"]) {
        if let Some(p) = c.part(name.as_str()) {
            let (a, k) = p.ends()?;
            if fed.has(&a) {
                fed.add(&k);
            }
        }
    }
    for &at in &chips {
        let p = b.part(at);
        for pin in b.listed[at].clone() {
            let place = p.pin(pin.name.as_str());
            let supply = pin.role.as_str() == "power_in" || ["VDDA", "VDDB", "VCCI", "+IN"].contains(&pin.name.as_str());
            if truthy(&place) && supply {
                let value = if fed.has(&place) { 1.0 } else { 0.0 };
                b.add(vec![on_part(&p.name), on_net(&place)], format!("whether something feeds its pin {}", pin.name), value, 1.0, "", false);
            }
        }
    }

    // 3. A driver that stands on a switched net lives from a capacitor. It has to hold a half-cycle of the mains and fill the gate.
    let mut tied = Nets::new();
    for one in &swinging.items {
        tied.join(&walk(one, &b.ties));
    }
    for &at in &chips {
        let p = b.part(at);
        for (high, foot) in [("VDDA", "VSSA"), ("VDDB", "VSSB")] {
            if truthy(&p.pin(high)) && tied.has(&p.pin(foot)) {
                let top = p.pin_strict(high)?;
                let bottom = p.pin_strict(foot)?;
                let holds = b.held_between(&top, &bottom)?;
                // A half-cycle of the mains: the device's rated frequency, twice.
                let takes = b.facts.gate_charge("fet-high")? + 1.5e-3 / (2.0 * si(path(&c.device, &["rating", "frequency"])?)?);
                let value = if holds != 0.0 { takes / holds } else { 99.0 };
                b.add(vec![on_part(&p.name), on_net(&top)], format!("what the supply of its {} loses in a half-cycle", high), value, 1.5, "V", true);
            }
        }
    }

    // 4. When a transistor lets a relay's coil go, it stands the voltage that the coil makes, whatever takes the coil's
    // energy: a diode, a clamp or a snubber. Until Bench version 2 the rule asked for the diode itself.
    for name in c.of(&["relay"]) {
        let p = match c.part(name.as_str()) {
            Some(found) => found,
            None => continue,
        };
        let one = p.pin(r.relay_coil.0.as_str());
        let other = p.pin(r.relay_coil.1.as_str());
        if truthy(&one) && truthy(&other) {
            let seen = let_go(b, p, &one, &other)?;
            match seen {
                Some(seen) => b.add(vec![on_part(&name), on_part(&seen.transistor), on_net(&seen.drain)], String::from("the most that its transistor sees when it lets the coil go"), seen.volts, seen.stands, "V", true),
                None => b.add(vec![on_part(&name)], String::from("whether the most that its transistor sees when it lets the coil go can be worked out"), 0.0, 1.0, "", false),
            }
        }
    }

    // 5. What the chip reads: inside its range at the most that can come, and not so small that its steps show.
    if let Some(at) = b.chip {
        reads(b, at)?;
    }

    // 8. What leaks through the capacitors between the two sides goes through whoever touches the panel.
    let sides = Nets::of(&[r.panel.as_str(), r.panel_return.as_str(), r.drive_ground.as_str()]);
    let mut across = Vec::new();
    for cap in b.caps.clone() {
        let p = match c.part(cap.part.as_str()) {
            Some(found) => found,
            None => continue,
        };
        if Nets::pair(&cap.a, &cap.b).common(&sides) == 1 && c.own_kind(p)?.as_deref() == Some("cap-y") {
            across.push((cap.part.clone(), b.farads(p)?));
        }
    }
    let mut total = 0.0;
    for (_, value) in &across {
        total = total + *value;
    }
    let hertz = si(path(&c.device, &["rating", "frequency"])?)?;
    let leak = total * 2.0 * PI * hertz * si(path(&c.device, &["rating", "voltage"])?)? * b.mains.high;
    let mut on = Vec::new();
    for (name, _) in &across {
        on.push(on_part(name));
    }
    if on.is_empty() {
        on.push(String::from("device"));
    }
    b.add(on, String::from("what leaks from the mains to the panel through them"), leak * 1e3, b.facts.people * 1e3, "mA", true);

    // 9. The most that the program allows, beside what the parts stand.
    let settings = control(c)?.clone();
    let allowed = if has(&settings, "most_current") { si(path(&settings, &["most_current"])?)? } else { 0.0 };
    if allowed != 0.0 {
        for name in c.of(&["coil"]) {
            if let Some(p) = c.part(name.as_str()) {
                let most = round_to(c.figure(p, "most_peak")?, 2);
                b.add(vec![on_part(&name)], String::from("the most current that the program allows"), allowed, most, "A", true);
            }
        }
    }
    if has(&settings, "most_on") {
        let on_share = si(path(&settings, &["most_on"])?)? / si(path(&c.device, &["stage", "switching"])?)?;
        for name in c.of(&["transformer"]) {
            if let Some(p) = c.part(name.as_str()) {
                let area = c.figure(p, "area")?;
                let flux = si(path(&c.device, &["panel", "best_voltage"])?)? * on_share / si(path(&c.device, &["stage", "primary"])?)? / area;
                let most = round_to(c.figure(p, "most_flux")? * 1e3, 0);
                b.add(vec![on_part(&name)], String::from("flux at the longest pulse that the program allows"), flux * 1e3, most, "mT", true);
            }
        }
    }

    // 10. Each gate that switches has a resistor that holds it off, and one in series that its driver can feed.
    let mut outputs = Nets::new();
    for at in 0..c.parts.len() {
        for pin in &b.listed[at] {
            if pin.role.as_str() == "output" {
                let place = c.parts[at].pin(pin.name.as_str());
                if place.is_some() {
                    outputs.add(&place);
                }
            }
        }
    }
    for name in c.of(&["fet-low", "fet-high", "fet-small"]) {
        let p = match c.part(name.as_str()) {
            Some(found) => found,
            None => continue,
        };
        let gate = p.pin_strict(r.gate_pin.as_str())?;
        let foot = p.pin_strict(c.kinds.end_pins(p.kind.as_str())?.1.as_str())?;
        let home = walk(&foot, &b.ties);
        let mut holding = 0.0;
        let mut series = Vec::new();
        for r in &b.resistors {
            if r.touches(&gate) && home.has(&r.other(&gate)) && 1e3 <= r.ohms && r.ohms <= 1e5 {
                holding += 1.0;
            }
        }
        for r in &b.resistors {
            if r.touches(&gate) && outputs.has(&r.other(&gate)) {
                series.push(r.ohms);
            }
        }
        b.add(vec![on_part(&name), on_net(&gate)], String::from("resistors that hold its gate off"), holding, 1.0, "", false);
        if p.kind.as_str() != "fet-small" && !series.is_empty() {
            b.add(vec![on_part(&name), on_net(&gate)], String::from("what its driver gives at first"), 12.0 / (series[0] + 1.0), 6.0, "A", true);
            let charge = b.facts.gate_charge(p.kind.as_str())?;
            let limit = if p.kind.as_str() == "fet-low" { 100.0 } else { 1000.0 };
            b.add(vec![on_part(&name), on_net(&gate)], String::from("how long its gate takes to fill"), 2.0 * charge * (series[0] + 1.0) / 12.0 * 1e9, limit, "ns", true);
        }
    }

    // 11. Nothing drives the gates until the program says so.
    if let Some(at) = b.chip {
        let p = b.part(at);
        if truthy(&p.pin(r.stop_pin.as_str())) {
            let stop = p.pin_strict(r.stop_pin.as_str())?;
            let mut held = 0.0;
            for one in &b.resistors {
                if one.between(&stop, &net(r.supply.as_str())) && one.ohms <= 1e5 {
                    held += 1.0;
                }
            }
            b.add(vec![on_net(&stop)], String::from("resistors that hold the drivers off while the chip starts"), held, 1.0, "", false);
            let mut stopped = 0.0;
            let mut able = 0.0;
            for &other in &chips {
                if b.part(other).pin("DIS") == stop {
                    stopped += 1.0;
                }
            }
            for &other in &chips {
                if b.part(other).has_pin("DIS") {
                    able += 1.0;
                }
            }
            b.add(vec![on_net(&stop)], String::from("drivers that this line can stop"), stopped, able, "", false);
        }
    }

    // 12. Between the two switches of a leg there is a pause, and it is longer than a gate takes to empty.
    for &at in &chips {
        let p = b.part(at);
        let pause = p.pin("DT");
        if truthy(&pause) && pause != p.pin("VCCI") {
            let mut ohms = 0.0;
            for r in b.resistors_between(&pause, &p.pin("GND")) {
                ohms = ohms + r.ohms;
            }
            let kohm = ohms / 1e3;
            b.add(vec![on_part(&p.name), on_net(&pause)], String::from("the pause between its two switches"), kohm * 10.0, 300.0, "ns", false);
            b.add(vec![on_part(&p.name), on_net(&pause)], String::from("the pause between its two switches, so that it stays under the program's own"), kohm * 10.0, 5000.0, "ns", true);
        }
    }

    // 13. Each chip has a capacitor of 100 nF or more at each supply pin, and nothing pulls its reset down for good.
    for &at in &chips {
        let p = b.part(at);
        for (pin, ground) in [("VCCI", "GND"), ("VDDA", "VSSA"), ("VDDB", "VSSB"), ("VDD", "VSS"), ("IN", "GND"), ("+IN", "-IN")] {
            let high = p.pin(pin);
            let foot = p.pin(ground);
            if truthy(&high) && truthy(&foot) {
                let held = b.held_between(&high, &foot)?;
                b.add(vec![on_part(&p.name), on_net(&high)], format!("capacitance at its pin {}", pin), held * 1e9, 90.0, "nF", false);
            }
        }
    }
    if let Some(at) = b.chip {
        let p = b.part(at);
        if truthy(&p.pin(r.reset_pin.as_str())) {
            let reset = p.pin_strict(r.reset_pin.as_str())?;
            let mut down = 0.0;
            for one in &b.resistors {
                if one.touches(&reset) && one.touches(&net(r.ground.as_str())) {
                    down += 1.0;
                }
            }
            b.add(vec![on_net(&reset)], String::from("resistors that pull the reset down"), down, 0.0, "", true);
        }
    }

    // 14. The crystal's two capacitors suit it.
    for p in &c.parts {
        if p.type_name != r.crystal {
            continue;
        }
        let mut sides = Vec::new();
        for (_, place) in &p.pins {
            if truthy(place) {
                let mut held = 0.0;
                for cap in &b.caps {
                    if cap.touches(place) && cap.touches(&net(r.ground.as_str())) {
                        held = held + b.farads_of(&cap.part)?;
                    }
                }
                sides.push((place.clone(), held));
            }
        }
        for (place, side) in sides {
            b.add(vec![on_part(&p.name), on_net(&place)], String::from("capacitance at this side"), side * 1e12, 33.0, "pF", true);
            b.add(vec![on_part(&p.name), on_net(&place)], String::from("capacitance at this side, at least"), side * 1e12, 8.0, "pF", false);
        }
    }

    // 15. A regulator with a divider gives the voltage that its net is called after.
    for &at in &chips {
        let p = b.part(at);
        let back = p.pin("FB");
        let out = p.pin("OUT");
        if truthy(&back) && truthy(&out) {
            let mut top = 0.0;
            for r in b.resistors_between(&back, &out) {
                top = top + r.ohms;
            }
            let low = b.resistors_between(&back, &p.pin("GND"));
            let gives = if let Some(first) = low.first() { 1.173 * (1.0 + top / first.ohms) } else { 99.0 };
            b.add(vec![on_part(&p.name), on_net(&out)], String::from("what it gives"), gives, 13.5, "V", true);
            b.add(vec![on_part(&p.name), on_net(&out)], String::from("what it gives, at least"), gives, 10.5, "V", false);
        }
    }

    // 16. The program's numbers beside the parts that they speak of.
    if has(&settings, "relay_close") {
        for name in c.of(&["relay"]) {
            if let Some(p) = c.part(name.as_str()) {
                let close = si(path(&settings, &["relay_close"])?)? * 1e3;
                b.add(vec![on_part(&name)], String::from("how much longer than its sheet says the program waits for it to close"), close, 3.0, "ms", false);
                let open = si(path(&settings, &["relay_open"])?)? * 1e3;
                let sheet = round_to(2.0 * c.figure(p, "release")? * 1e3, 1);
                b.add(vec![on_part(&name)], String::from("how much longer than its sheet says the program waits for it to open"), open, sheet, "ms", false);
            }
        }
    }
    if has(&settings, "weld_volts") {
        let weld = si(path(&settings, &["weld_volts"])?)?;
        b.add(vec![on_net(&net(r.link.as_str()))], String::from("the link voltage from which the program calls a contact welded"), weld, 45.0, "V", false);
        b.add(vec![on_net(&net(r.link.as_str()))], String::from("the same, well under what a welded one gives in a low mains"), weld, 100.0, "V", true);
    }
    if has(&settings, "wait") {
        let wait = plain(c, "wait")? / (2.0 * si(path(&settings, &["high_frequency"])?)?);
        b.add(vec![String::from("device")], String::from("how long it waits after a fault, at the highest frequency that counts as good (H10)"), wait, b.mains.wait, "s", false);
    }
    if has(&settings, "timer") && has(path(&c.device, &["chip"])?, "clock") {
        let off = (si(path(&c.device, &["chip", "clock"])?)? / plain(c, "timer")? / si(path(&c.device, &["stage", "switching"])?)? - 1.0).abs() * 100.0;
        b.add(vec![String::from("device")], String::from("how far the timer is from the switching frequency"), off, 1.0, "%", true);
    }
    if has(&settings, "trim") {
        b.add(vec![String::from("device")], String::from("the current that the program asks for over the rated one (H3)"), plain(c, "trim")?, 105.0, "%", true);
    }
    if has(&settings, "hot") && has(&settings, "loose") {
        let hot = si(path(&settings, &["hot"])?)?;
        b.add(vec![String::from("device")], String::from("the thermistor at which the program stops for heat, so that a hot day does not"), hot, 2500.0, "ohm", true);
        b.add(vec![String::from("device")], String::from("the same, so that it stops before the parts are past their limits"), hot, 750.0, "ohm", false);
        let loose = si(path(&settings, &["loose"])?)? / 1e3;
        b.add(vec![String::from("device")], String::from("the thermistor that counts as fallen off, so that a cold day does not"), loose, 250.0, "kohm", false);
    }
    let traced = b.chip.is_some() && !c.of(&["fet-high"]).is_empty() && !c.of(&["relay"]).is_empty();
    if traced {
        if let Some(at) = b.chip {
            crate::trace::trace(b, at)?;
        }
    }

    // 22. The clamp's resistor takes what the leak of each transformer holds, over a half-cycle of the mains.
    let mut burns: Vec<(String, f64, f64)> = Vec::new();
    clamps(b, &mut burns)?;

    // 24. A chip that can be told to stop has to be told to run.
    for &at in &chips {
        let p = b.part(at);
        let place = p.pin("EN");
        if truthy(&place) {
            let up = walk(&place, &b.resistors).common(&fed) > 0 && !returns.has(&place);
            b.add(vec![on_part(&p.name), on_net(&place)], String::from("whether its pin EN is held up"), if up { 1.0 } else { 0.0 }, 1.0, "", false);
        }
    }

    // 25. Each resistor stands the voltage across it and the heat in it, as small as its body is.
    spread(c, &mut burns, &b.resistors, b.facts.ties, b.mains.high)?;
    burns.sort_unstable_by(|x, y| x.0.cmp(&y.0));
    for (name, volts, watts) in &burns {
        let p = match c.part(name.as_str()) {
            Some(found) => found,
            None => continue,
        };
        let mut body = None;
        for (named, most, gives) in &b.facts.bodies {
            if p.type_name.contains(named.as_str()) {
                body = Some((*most, *gives));
                break;
            }
        }
        if let Some((most, gives)) = body {
            if *volts > 20.0 {
                b.add(vec![on_part(name)], String::from("the highest voltage across it"), *volts, most, "V", true);
                b.add(vec![on_part(name)], String::from("the heat in it, beside what its body gives off at 85 degC"), *watts * 1e3, gives * 1e3, "mW", true);
            }
        }
    }

    // 26. A winding that fills a store through a diode: the diode points at the store.
    let mut wound = Nets::new();
    for name in c.of(&["transformer"]) {
        if let Some(p) = c.part(name.as_str()) {
            for (pin, place) in &p.pins {
                if *pin == r.store_winding {
                    wound.add(place);
                }
            }
        }
    }
    for name in c.of(&["diode"]) {
        if let Some(p) = c.part(name.as_str()) {
            let (a, k) = p.ends()?;
            if Nets::pair(&a, &k).common(&wound) == 1 {
                b.add(vec![on_part(&name), on_net(&k)], String::from("whether it points from its winding to the store"), if wound.has(&a) { 1.0 } else { 0.0 }, 1.0, "", false);
            }
        }
    }

    // 23. A rule that finds nothing to judge says nothing, and that looks like a pass. So each of these has to have judged something.
    if traced {
        let mut divider = false;
        for f in &b.findings {
            if f.what.contains("whether a divider") {
                divider = true;
            }
        }
        let said = [
            "leads to a return",
            "whether something feeds",
            "loses in a half-cycle",
            "sees when it lets the coil go",
            "the current amplifier gives",
            if divider { "a divider leads" } else { "the most that comes to the pin" },
            "hold its gate off",
            "how long its gate takes",
            "drivers off while the chip starts",
            "the pause between its two",
            "capacitance at its pin",
            "what it gives",
            "lowest voltage that comes",
            "takes the energy of the leak",
            "the highest voltage across it",
            "from its winding to the store",
        ];
        for words in said {
            let mut count = 0.0;
            for f in &b.findings {
                if f.what.contains(words) {
                    count += 1.0;
                }
            }
            b.add(vec![String::from("device")], format!("places where the rule \"{}\" had something to judge", words), count, 1.0, "", false);
        }
    }
    Ok(())
}

/// 5 and 6: the current amplifier and the dividers that bring the mains, the link and the panel to the chip.
fn reads(b: &mut Board, at: usize) -> Result<(), String> {
    let c = b.c;
    let (ground, supply_net) = (net(c.roles.ground.as_str()), net(c.roles.supply.as_str()));
    let chip = b.part(at);
    let sense = path(&c.device, &["sense"])?;
    let supply = si(path(sense, &["reference"])?)?;
    let _steps = si(path(sense, &["levels"])?)?;
    let settings = control(c)?;
    let most = match settings.get("most_current") {
        Some(found) => si(found)?,
        None => crate::amount::si_text("3.4 A")?,
    } * 1.05;
    let shunts = b.shunts()?;
    let mut every = !shunts.is_empty();
    for name in &shunts {
        if b.ohms_of(name)? == 0.0 {
            every = false;
        }
    }
    let total = if every {
        let mut sum = 0.0;
        for name in &shunts {
            sum = sum + 1.0 / b.ohms_of(name)?;
        }
        1.0 / sum
    } else {
        0.0
    };
    let gain = si(path(sense, &["gain"])?)?;
    let amplified = total * most * gain;
    let mut on = Vec::new();
    for name in &shunts {
        on.push(on_part(name));
    }
    if on.is_empty() {
        on.push(on_part(&chip.name));
    }
    b.add(on.clone(), String::from("what the current amplifier gives at the most current that the program allows"), amplified, supply, "V", true);
    b.add(on, String::from("the same, as a share of its range"), amplified / supply * 100.0, 25.0, "%", false);
    let peak = si(path(&c.device, &["rating", "voltage"])?)? * 2.0f64.sqrt();
    let open = si(path(&c.device, &["panel", "open_voltage"])?)?;
    let mut inside = Nets::new();
    for (name, body) in &c.nets {
        if text_at(body, "kind") == Some("divided") {
            inside.add(&net(name.as_str()));
        }
    }
    // Which reads there are, what can come to each, and whether it rests in the middle of the chip's range, is the
    // rule's; which pin of the chip each comes to is the family's.
    let r = &c.roles;
    for (name, pin, volts, middle) in [
        ("line", r.read_line.as_str(), peak * 1.25, true),
        ("neutral", r.read_neutral.as_str(), peak * 1.25, true),
        ("link", r.read_link.as_str(), peak * 1.25, false),
        ("panel", r.read_panel.as_str(), open, false),
    ] {
        let place = chip.pin(pin);
        let mut below = Vec::new();
        for r in b.resistors_between(&place, &ground) {
            below.push(r.ohms);
        }
        let mut above = Vec::new();
        for r in b.resistors_between(&place, &supply_net) {
            above.push(r.ohms);
        }
        let mut rest = 0.0;
        let mut here = place.clone();
        let mut seen = Nets::new();
        seen.add(&place);
        loop {
            let mut stop = seen.clone();
            stop.add(&ground);
            stop.add(&supply_net);
            let mut step = None;
            for r in &b.resistors {
                if r.touches(&here) && !stop.has(&r.other(&here)) {
                    step = Some((r.ohms, r.other(&here)));
                    break;
                }
            }
            let (ohms, next) = match step {
                Some(found) => found,
                None => break,
            };
            rest = rest + ohms;
            here = next;
            seen.add(&here);
            if !inside.has(&here) {
                break;
            }
        }
        if rest == 0.0 || below.is_empty() {
            b.add(vec![on_net(&place), on_part(&chip.name)], format!("whether a divider leads to the pin that reads the {}", name), 0.0, 1.0, "", false);
            continue;
        }
        let mut conductance = 0.0;
        for x in below.iter().chain(above.iter()) {
            conductance = conductance + 1.0 / *x;
        }
        let low = 1.0 / conductance;
        let mut swing = volts * low / (rest + low);
        let stands = if let Some(first) = above.first() { supply * below[0] / (below[0] + *first) } else { 0.0 };
        if name == "panel" {
            let turns_said = match sense.get("panel_turns") {
                Some(found) => si(found)?,
                None => crate::amount::si_text("2 turns")?,
            };
            let turns = turns_said / si(path(&c.device, &["stage", "primary"])?)?;
            if has(sense, "panel_turns") {
                swing = open * turns * low / (rest + low);
            }
        }
        let top = stands + if middle { swing / 2.0 } else { swing };
        b.add(vec![on_net(&place), on_part(&chip.name)], format!("the most that comes to the pin that reads the {}", name), top, supply, "V", true);
        b.add(vec![on_net(&place), on_part(&chip.name)], format!("how much of its range the {} uses", name), swing / supply * 100.0, 25.0, "%", false);
        if middle {
            b.add(vec![on_net(&place), on_part(&chip.name)], format!("how far the {} rests from the middle", name), (stands / supply - 0.5).abs() * 100.0, 2.0, "%", true);
        }
        // 6. The filter at the pin makes the reading late.
        let late = b.held_between(&place, &ground)? * (low * rest / (low + rest));
        if name == "line" || name == "neutral" || name == "link" {
            b.add(vec![on_net(&place), on_part(&chip.name)], format!("how late the reading of the {} is", name), degrees((2.0 * PI * si(path(&c.device, &["rating", "frequency"])?)? * late).atan()), b.facts.degree, "degrees", true);
        }
    }

    // 7. The pin that says where the chip starts from is held low, and the one that resets it has nothing that holds it there.
    let boot = chip.pin(c.roles.start_pin.as_str());
    if truthy(&boot) {
        let mut held = 0.0;
        for r in b.resistors_between(&boot, &ground) {
            if r.ohms <= 1e5 {
                held += 1.0;
            }
        }
        b.add(vec![on_net(&boot), on_part(&chip.name)], String::from("resistors that hold the start pin at ground"), held, 1.0, "", false);
        let up = b.resistors_between(&boot, &supply_net).len() as f64;
        b.add(vec![on_net(&boot), on_part(&chip.name)], String::from("resistors that pull the start pin up"), up, 0.0, "", true);
    }
    Ok(())
}

/// 22. The clamp's resistor takes what the leak of each transformer holds, over a half-cycle of the mains, and the switch stands
/// the voltage at which it does. Half of the energy at the peak, since the power goes with the square of the sine.
fn clamps(b: &mut Board, burns: &mut Vec<(String, f64, f64)>) -> Result<(), String> {
    let c = b.c;
    let stage = path(&c.device, &["stage"])?.clone();
    let panel = si(path(&c.device, &["panel", "best_voltage"])?)?;
    if !has(&stage, "leak") {
        return Ok(());
    }
    for name in c.of(&["fet-low"]) {
        let p = match c.part(name.as_str()) {
            Some(found) => found,
            None => continue,
        };
        let drain = p.pin_strict(c.kinds.end_pins(p.kind.as_str())?.0.as_str())?;
        for d in c.of(&["diode"]) {
            let diode = match c.part(d.as_str()) {
                Some(found) => found,
                None => continue,
            };
            let (a, k) = diode.ends()?;
            let mut rows = Vec::new();
            if a == drain {
                for r in &b.resistors {
                    if r.between(&k, &net(c.roles.panel.as_str())) {
                        rows.push(r.clone());
                    }
                }
            }
            if rows.is_empty() {
                continue;
            }
            let rate = si(path(&stage, &["switching"])?)?;
            let coil = si(path(&stage, &["magnetising"])?)?;
            let power = si(path(&c.device, &["rating", "power"])?)?;
            let share = si(path(&stage, &["share"])?)?;
            let phases = si(path(&stage, &["phases"])?)?;
            let peak = if share > 1.0 {
                (2.0 * 2.0 * power / share * 100.0 / phases / (coil * rate)).sqrt()
            } else {
                (2.0 * 2.0 * power / share / phases / (coil * rate)).sqrt()
            };
            let leaks = si(path(&stage, &["leak"])?)?;
            let leak = leaks / (if leaks > 1.0 { 100.0 } else { 1.0 }) * coil;
            let back = si(path(&c.device, &["rating", "voltage"])?)? * 2.0f64.sqrt() * si(path(&stage, &["primary"])?)? / si(path(&stage, &["secondary"])?)?;
            let mut conductance = 0.0;
            for r in &rows {
                conductance = conductance + 1.0 / r.ohms;
            }
            let mut volts = back * 1.5;
            for _ in 0..60 {
                volts = (0.25 * leak * (peak * peak) * rate * volts / py_max(volts - back, 1.0) / conductance).sqrt();
                volts = py_max(volts, back * 1.05);
            }
            for r in &rows {
                let watts = 0.25 * leak * (peak * peak) * rate / r.ohms / conductance;
                let mut found = false;
                for burn in burns.iter_mut() {
                    if burn.0 == r.part {
                        burn.1 = volts;
                        burn.2 = watts;
                        found = true;
                    }
                }
                if !found {
                    burns.push((r.part.clone(), volts, watts));
                }
            }
            let mut on = vec![on_part(&name)];
            for r in &rows {
                on.push(on_part(&r.part));
            }
            on.push(on_net(&k));
            let most = c.figure_or(p, "most_volts", 200.0)?;
            b.add(on, String::from("the voltage at which its clamp takes the energy of the leak"), volts + panel, most, "V", true);
        }
    }
    Ok(())
}

/// The peak voltage across each resistor between the mains or the link and their return, and its mean heat, with the mains at
/// their highest: a relaxation of the resistor network, with the mains, the link and the grounds held.
fn spread(c: &Circuit, burns: &mut Vec<(String, f64, f64)>, resistors: &[Edge], ties: f64, high: f64) -> Result<(), String> {
    let top = si(path(&c.device, &["rating", "voltage"])?)? * high * 2.0f64.sqrt();
    let way = c.roles.path_kinds();
    let mut fixed: Vec<(Net, f64)> = Vec::new();
    let set = |fixed: &mut Vec<(Net, f64)>, at: &Net, volts: f64| {
        for row in fixed.iter_mut() {
            if row.0 == *at {
                row.1 = volts;
                return;
            }
        }
        fixed.push((at.clone(), volts));
    };
    let r = &c.roles;
    let line = net(r.line.as_str());
    let neutral = net(r.neutral.as_str());
    for one in &c.power.items {
        if *one == line || c.series(&way, one, &line).is_some() {
            set(&mut fixed, one, top);
        } else if *one == neutral || c.series(&way, one, &neutral).is_some() || *one == net(r.link_return.as_str()) || *one == net(r.bridge_return.as_str()) {
            set(&mut fixed, one, 0.0);
        }
    }
    set(&mut fixed, &net(r.link.as_str()), top);
    set(&mut fixed, &net(r.ground.as_str()), 0.0);
    let is_fixed = |fixed: &Vec<(Net, f64)>, at: &Net| -> bool {
        for row in fixed {
            if row.0 == *at {
                return true;
            }
        }
        false
    };
    let mut rows = Vec::new();
    for r in resistors {
        if r.ohms > ties {
            rows.push(r.clone());
        }
    }
    let mut seen: Vec<String> = Vec::new();
    for (start, volts) in fixed.clone() {
        if volts == 0.0 {
            continue;
        }
        let mut queue = vec![start.clone()];
        while let Some(at) = queue.pop() {
            for r in &rows {
                if r.touches(&at) && !seen.contains(&r.part) {
                    seen.push(r.part.clone());
                    let other = r.other(&at);
                    if !is_fixed(&fixed, &other) {
                        queue.push(other);
                    }
                }
            }
        }
    }
    let mut kept = Vec::new();
    for r in rows {
        if seen.contains(&r.part) {
            kept.push(r);
        }
    }
    // Every net in the network, the held ones first, then the loose ones.
    let mut names: Vec<Net> = Vec::new();
    let mut values: Vec<f64> = Vec::new();
    for (at, volts) in &fixed {
        names.push(at.clone());
        values.push(*volts);
    }
    let held = names.len();
    for r in &kept {
        for one in [&r.a, &r.b] {
            if !names.contains(one) {
                names.push(one.clone());
                values.push(0.0);
            }
        }
    }
    let index = |names: &Vec<Net>, at: &Net| -> usize {
        for i in 0..names.len() {
            if names[i] == *at {
                return i;
            }
        }
        0
    };
    // For each loose net, its neighbours through the resistors, in the resistors' order.
    let mut near: Vec<Vec<(usize, f64)>> = Vec::new();
    for i in held..names.len() {
        let mut list = Vec::new();
        for r in &kept {
            if r.touches(&names[i]) {
                list.push((index(&names, &r.other(&names[i])), 1.0 / r.ohms));
            }
        }
        near.push(list);
    }
    for _ in 0..4000 {
        for i in held..names.len() {
            let mut weighted = 0.0;
            let mut total = 0.0;
            for (j, g) in &near[i - held] {
                weighted = weighted + values[*j] * *g;
            }
            for (_, g) in &near[i - held] {
                total = total + *g;
            }
            values[i] = weighted / total;
        }
    }
    for r in &kept {
        let over = (values[index(&names, &r.a)] - values[index(&names, &r.b)]).abs();
        let watts = over * over / 2.0 / r.ohms;
        let mut found = false;
        for burn in burns.iter_mut() {
            if burn.0 == r.part {
                burn.1 = over;
                burn.2 = watts;
                found = true;
            }
        }
        if !found {
            burns.push((r.part.clone(), over, watts));
        }
    }
    Ok(())
}
