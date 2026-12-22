//! The circuit check. It writes the power circuit for ngspice from the parts and the nets of the device file, with the
//! very orders that the control code gave in the trip station. ngspice runs outside, and this station judges its answer: the
//! laws of Kirchhoff, Ohm, Faraday and the capacitor at each recorded moment, the energy over a whole cycle, and then
//! the figures that the other stations took for granted.

use crate::draw::{field, must};
use crate::plan::{self, Plan};
use crate::rig::{self, Begins, Build, Case, Contact, Event, Machine, Order, AS_DESIGNED};
use crate::trip::save;
use device::amount::{read, round, si};
use device::Device;
use json::Json;
use std::f64::consts::PI;
use units::Quantity;

/// What a branch does, as far as it can be checked by itself.
#[derive(Clone, Copy)]
pub enum Law {
    Ohms(f64),
    Farads(f64),
    Henries(f64),
    /// A switch or a diode's junction: it can't give energy.
    Takes,
    /// A source, or a winding.
    Free,
}

/// A way for current from one node to another, inside a part.
pub struct Branch {
    pub part: String,
    pub a: String,
    pub b: String,
    pub law: Law,
    /// The name under which ngspice gives its current, and what to multiply it by.
    pub current: String,
    pub gain: f64,
}

pub struct Deck {
    pub text: String,
    pub branches: Vec<Branch>,
    pub saves: Vec<String>,
    /// The parts that it has.
    pub parts: Vec<String>,
}

fn low(text: &str) -> String {
    text.to_lowercase()
}

impl Deck {
    fn new(title: &str) -> Deck {
        Deck { text: format!("* {}\n", title), branches: Vec::new(), saves: Vec::new(), parts: Vec::new() }
    }

    fn line(&mut self, text: String) {
        self.text.push_str(&text);
        self.text.push('\n');
    }

    fn branch(&mut self, part: &str, a: &str, b: &str, law: Law, current: String, gain: f64) {
        if !self.saves.contains(&current) {
            self.saves.push(current.clone());
        }
        self.branches.push(Branch { part: String::from(part), a: low(a), b: low(b), law, current, gain });
    }

    fn ohms(&mut self, part: &str, name: &str, a: &str, b: &str, value: f64) -> String {
        self.line(format!("R{} {} {} {}", name, a, b, value));
        let current = low(&format!("@r{}[i]", name));
        self.branch(part, a, b, Law::Ohms(value), current.clone(), 1.0);
        current
    }

    fn farads(&mut self, part: &str, name: &str, a: &str, b: &str, value: f64, start: f64) {
        self.line(format!("C{} {} {} {} IC={}", name, a, b, value, start));
        self.branch(part, a, b, Law::Farads(value), low(&format!("@c{}[i]", name)), 1.0);
    }

    fn henries(&mut self, part: &str, name: &str, a: &str, b: &str, value: f64) {
        self.henries_from(part, name, a, b, value, 0.0);
    }

    fn henries_from(&mut self, part: &str, name: &str, a: &str, b: &str, value: f64, start: f64) {
        self.line(format!("L{} {} {} {} IC={}", name, a, b, value, start));
        self.branch(part, a, b, Law::Henries(value), low(&format!("l{}#branch", name)), 1.0);
    }

    /// A source of volts. Its current is the one from `a` to `b` through it.
    fn volts(&mut self, part: &str, name: &str, a: &str, b: &str, what: &str) {
        self.line(format!("V{} {} {} {}", name, a, b, what));
        self.branch(part, a, b, Law::Free, low(&format!("v{}#branch", name)), 1.0);
    }

    /// A diode: its slope as a resistor, and then its junction.
    fn diode(&mut self, part: &str, name: &str, a: &str, k: &str, model: &str, slope: f64) {
        let middle = format!("{}_j", name);
        let current = self.ohms(part, name, a, &middle, slope);
        self.line(format!("D{} {} {} {}", name, middle, k, model));
        self.branch(part, &middle, k, Law::Takes, current, 1.0);
    }

    /// A switch, with its resistance when it is on as a resistor.
    fn switch(&mut self, part: &str, name: &str, a: &str, b: &str, gate: &str, on: f64) {
        let middle = format!("{}_s", name);
        let current = self.ohms(part, name, a, &middle, on);
        self.line(format!("S{} {} {} {} 0 switch", name, middle, b, gate));
        self.branch(part, &middle, b, Law::Takes, current, 1.0);
    }
}

/// The model of a diode that has this voltage at 1 A past its slope. `junction` is its capacitance at 0 V.
fn junction(name: &str, forward: f64, junction: f64, steep: f64, back: f64) -> String {
    // At 27 degC, n kT/q is 28.4 mV for an n of 1.1.
    let start = (-forward / 0.02844).exp();
    format!(".model {} D(IS={} N=1.1 RS=0 CJO={} VJ=1.3 M={} TT={})", name, start, junction, steep, back)
}

struct Figures<'a> {
    device: &'a Device,
}

impl Figures<'_> {
    fn of(&self, kind: &str, name: &str, quantity: Quantity) -> Result<f64, String> {
        self.device.si(&format!("types.{}.model.{}", kind, name), quantity)
    }
}

fn amount(part: &Json, key: &str, quantity: Quantity) -> Result<f64, String> {
    Ok(si(read(must(part, key, "a part")?, quantity)?, quantity))
}

/// What drives a deck.
pub struct Drive<'a> {
    pub orders: &'a Vec<Order>,
    /// The deck's time 0 and its end, in the time of the orders.
    pub from: f64,
    pub to: f64,
    /// Whether every switch of the stage is there, or only its average.
    pub whole: bool,
    /// The mains: volts, hertz, and the angle at the deck's time 0, as a part of a turn.
    pub volts: f64,
    pub hertz: f64,
    pub angle: f64,
    pub fifth: f64,
    pub seventh: f64,
    pub weak: f64,
    pub build: Build,
    /// A house load in ohms, henries and farads, when the switch upstream opens, in the deck's time, and the current in
    /// the henries at the start.
    pub house: Option<(f64, f64, f64, f64, f64)>,
    /// What of the panel's current the sun gives.
    pub sun: f64,
    pub step: f64,
    /// Whether the clamp's diodes give as little back as they can when they turn off. What they give back empties the
    /// clamp, so a slow diode hides a clamp that is too weak.
    pub quick: bool,
    /// From when ngspice records.
    pub record: f64,
}

/// A moment in a deck, to the picosecond. Two edges that fall together have to be one number: ngspice would make a step of
/// what rounding leaves between them, and a capacitor's current over 1e-18 s is only noise.
fn edge(time: f64) -> String {
    round(time, 12)
}

/// A voltage that follows the orders, as points in a line. `what` gives its value in a period.
fn steps(drive: &Drive, what: &dyn Fn(&Order) -> f64) -> String {
    let mut text = String::from("PWL(0 ");
    let mut last = f64::MAX;
    let mut held: Option<(f64, i8)> = None;
    for order in drive.orders {
        let time = order.time - drive.from;
        if time > drive.to - drive.from {
            break;
        }
        // Within one order only the panel's voltage moves, and hardly.
        let same = held.map(|(on, side): (f64, i8)| on == order.on && side == order.side).unwrap_or(false);
        let value = if same { last } else { what(order) };
        held = Some((order.on, order.side));
        if time <= 0.0 {
            last = value;
            continue;
        }
        if last == f64::MAX {
            last = value;
            text.push_str(&format!("{}", value));
        } else if value != last {
            if text.len() == 6 {
                text.push_str(&format!("{}", last));
            }
            text.push_str(&format!("\n+ {} {} {} {}", edge(time), last, edge(time + 1.0e-7), value));
            last = value;
        }
    }
    if text.len() == 6 {
        text.push_str(&format!("{}", if last == f64::MAX { 0.0 } else { last }));
    }
    text.push(')');
    text
}

/// The gate of one phase of the stage: on for as long as ordered in each period, half a period later for the second.
fn gate(drive: &Drive, late: f64) -> String {
    let mut text = String::from("PWL(0 0");
    for order in drive.orders {
        let time = order.time - drive.from + late;
        if time > drive.to - drive.from {
            break;
        }
        if time > 1.0e-8 && order.on > 3.0e-8 {
            text.push_str(&format!("\n+ {} 0 {} 1 {} 1 {} 0", edge(time), edge(time + 1.0e-8), edge(time + order.on), edge(time + order.on + 1.0e-8)));
        }
    }
    text.push(')');
    text
}

/// Whether capacitors join the two sides, so that neither zero can be tied to the other.
fn floats(device: &Device) -> Result<bool, String> {
    for (_, part) in device.fields("parts")? {
        if let Some(Json::Text(kind)) = part.get("type") {
            let place = format!("types.{}.kind", kind);
            if kind.as_str() == "cap-y" || device.has(&place) && device.text(&place)? == "cap-y" {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Writes the deck. It has each part of the schematic whose nets are all in the list of the device file.
pub fn deck(device: &Device, plan: &Plan, drive: &Drive, title: &str) -> Result<Deck, String> {
    let figures = Figures { device };
    let mut deck = Deck::new(title);
    let mut nets: Vec<String> = Vec::new();
    for net in device.list("circuit.nets")? {
        if let Json::Text(name) = net {
            nets.push(name.clone());
        }
    }
    let build = &drive.build;
    let panel = if drive.orders.len() > 0 { drive.orders[0].panel } else { plan.panel_volts };
    deck.line(String::from(".model switch SW(VT=0.5 VH=-0.45 RON=0.0001 ROFF=20Meg)"));
    let mut phase = 0;
    let mut models: Vec<String> = Vec::new();
    for (name, part) in device.fields("parts")? {
        let pins = match part.get("pins") {
            Some(Json::Object(pins)) => pins,
            _ => continue,
        };
        let mut inside = true;
        let relay = device.text(&format!("parts.{}.type", name))? == "relay";
        for (pin, net) in pins {
            match net {
                // The winding that reads the panel carries a few milliamperes, so the deck leaves it out.
                _ if pin.as_str() == "AR" || pin.as_str() == "AS" || pin.as_str() == "G" => {}
                // A relay's coil belongs to the control board. Its contact is what the deck needs.
                _ if relay && pin.as_str().starts_with('A') => {}
                Json::Text(net) => inside = inside && nets.contains(net),
                _ => {}
            }
        }
        if !inside {
            continue;
        }
        let wired = match part.get("pins") {
            Some(wired) => wired,
            None => continue,
        };
        let on = |pin: &str| field(wired, pin).unwrap_or("0");
        let typed = must(part, "type", name)?;
        // A type can say what it's a kind of.
        let place = format!("types.{}.kind", typed);
        let kind = if device.has(&place) { device.text(&place)? } else { typed };
        let stage = match kind {
            "bulk" | "mlcc-100V" | "flyback" | "flyback-sense" | "fet-200" | "resistor-3W" | "mlcc-250V" | "panel-terminal" | "panel-header" | "cap-y" => true,
            "diode-fast" | "diode-clamp" | "diode-sic" => true,
            _ => false,
        };
        if stage && !drive.whole {
            continue;
        }
        match kind {
            "panel-terminal" | "panel-header" => {
                deck.line(format!(
                    "B{} {} {} I={}*(1-exp((v({})-v({})-{})/{}))", name, on("PV-"), on("PV+"), plan.panel_amps * drive.sun,
                    on("PV+"), on("PV-"), plan.panel_open, plan.panel_bend
                ));
                let current = low(&format!("@b{}[i]", name));
                deck.branch(name, on("PV-"), on("PV+"), Law::Free, current, 1.0);
                // The panel's side is the zero of the deck, for its large capacitors need their small differences exact.
                deck.volts("zero", "zero1", on("PV-"), "0", "0");
            }
            "bulk" | "mlcc-100V" | "mlcc-250V" | "film-x2" | "film-x2-small" | "cap-y" => {
                let (a, b) = if kind == "bulk" { (on("+"), on("-")) } else { (on("1"), on("2")) };
                let value = amount(part, "value", Quantity::Capacitance)?;
                let value = match kind {
                    "film-x2" | "film-x2-small" => value * build.capacitor,
                    _ => value,
                };
                let start = match kind {
                    "bulk" | "mlcc-100V" => panel,
                    "mlcc-250V" => 110.0,
                    "film-x2" if on("1") == "LINK" => 2.0,
                    _ => 0.0,
                };
                let middle = format!("{}_c", name);
                deck.ohms(name, name, a, &middle, figures.of(typed, "series", Quantity::Resistance)?);
                deck.farads(name, name, &middle, b, value, start);
            }
            "flyback" | "flyback-sense" => {
                // From the panel through the winding's resistance and its leakage to the coil that stores, with an ideal
                // transformer across that coil.
                let (one, two, three, four) =
                    (format!("{}_1", name), format!("{}_2", name), format!("{}_3", name), format!("{}_4", name));
                let henries = plan.coil_henries * build.coil;
                let turns = plan.turns;
                deck.ohms(name, &format!("{}p", name), on("PV"), &one, figures.of(kind, "primary_ohms", Quantity::Resistance)?);
                deck.henries(name, &format!("{}k", name), &one, &two, henries * device.si("stage.leak", Quantity::Share)?);
                deck.henries(name, &format!("{}m", name), &two, on("SW"), henries);
                deck.ohms(name, &format!("{}c", name), &two, on("SW"), figures.of(kind, "core", Quantity::Resistance)?);
                deck.ohms(name, &format!("{}w", name), on("SA"), &format!("{}_w", name), 10.0);
                deck.farads(name, &format!("{}w", name), &format!("{}_w", name), on("SR"), figures.of(kind, "winding", Quantity::Capacitance)?, 0.0);
                deck.ohms(name, &format!("{}x", name), on("PV"), &format!("{}_x", name), 10.0);
                deck.farads(name, &format!("{}x", name), &format!("{}_x", name), on("SR"), device.si("stage.between", Quantity::Capacitance)?, 0.0);
                deck.volts(name, &format!("{}i", name), &three, &four, "0");
                deck.ohms(name, &format!("{}s", name), &four, on("SA"), figures.of(kind, "secondary_ohms", Quantity::Resistance)?);
                deck.line(format!("E{} {} {} {} {} {}", name, three, on("SR"), two, on("SW"), -turns));
                deck.branch(name, &three, on("SR"), Law::Free, low(&format!("e{}#branch", name)), 1.0);
                deck.line(format!("F{} {} {} V{}i {}", name, two, on("SW"), name, -turns));
                deck.branch(name, &two, on("SW"), Law::Free, low(&format!("v{}i#branch", name)), -turns);
            }
            "fet-200" => {
                let late = if phase == 0 { 0.0 } else { 0.5 / plan.switching };
                phase += 1;
                deck.line(format!("V{}g {}_g 0 {}", name, name, gate(drive, late)));
                deck.switch(name, name, on("D"), on("S"), &format!("{}_g", name), figures.of(kind, "on", Quantity::Resistance)?);
                let model = junction("body200", figures.of(kind, "body", Quantity::Voltage)?, figures.of(kind, "output", Quantity::Capacitance)?, 0.5, 0.0);
                if !models.contains(&model) { models.push(model); }
                deck.diode(name, &format!("{}b", name), on("S"), on("D"), "body200", 0.002);
            }
            "fet-600" => {
                let positive = on("D") == "LINK" && on("S") == "AC1" || on("D") == "AC2" && on("S") != "AC1";
                let follow = |order: &Order| if order.side == (if positive { 1 } else { -1 }) { 1.0 } else { 0.0 };
                deck.line(format!("V{}g {}_g 0 {}", name, name, steps(drive, &follow)));
                deck.switch(name, name, on("D"), on("S"), &format!("{}_g", name), figures.of(kind, "on", Quantity::Resistance)?);
                let model = junction("body600", figures.of(kind, "body", Quantity::Voltage)?, figures.of(kind, "output", Quantity::Capacitance)?, 0.6, 0.0);
                if !models.contains(&model) { models.push(model); }
                deck.diode(name, &format!("{}b", name), on("S"), on("D"), "body600", 0.02);
            }
            "diode-sic" | "diode-fast" | "diode-clamp" => {
                let model = if kind == "diode-sic" { "sic" } else if kind == "diode-clamp" { "clamp" } else { "fast" };
                let back = if kind == "diode-sic" { 0.0 } else {
                    figures.of(kind, if drive.quick { "recovery_least" } else { "recovery" }, Quantity::Time)?
                };
                let text = junction(model, figures.of(kind, "forward", Quantity::Voltage)?, figures.of(kind, "junction", Quantity::Capacitance)?, 0.5, back);
                if !models.contains(&text) { models.push(text); }
                deck.diode(name, name, on("A"), on("K"), model, figures.of(kind, "slope", Quantity::Resistance)?);
            }
            "resistor-3W" | "shunt" | "chip-1206" => {
                deck.ohms(name, name, on("1"), on("2"), amount(part, "ohms", Quantity::Resistance)?);
            }
            "coil" => {
                let middle = format!("{}_l", name);
                deck.ohms(name, name, on("1"), &middle, figures.of(kind, "series", Quantity::Resistance)?);
                deck.henries(name, name, &middle, on("2"), amount(part, "value", Quantity::Inductance)? * build.filter_coil);
                deck.ohms(name, &format!("{}c", name), &middle, on("2"), figures.of(kind, "core", Quantity::Resistance)?);
            }
            "choke" => {
                // Its two windings cancel for the mains' current, all but the leakage.
                let series = figures.of(kind, "series", Quantity::Resistance)?;
                let middle = format!("{}_l", name);
                deck.ohms(name, &format!("{}a", name), on("A2"), &middle, series);
                deck.henries(name, name, &middle, on("A1"), device.si("filter.choke_leak", Quantity::Inductance)? * build.filter_coil);
                deck.ohms(name, &format!("{}c", name), &middle, on("A1"), figures.of(kind, "core", Quantity::Resistance)?);
                deck.ohms(name, &format!("{}b", name), on("B1"), on("B2"), series);
            }
            "fuse" => {
                deck.ohms(name, name, on("2"), on("1"), figures.of(kind, "series", Quantity::Resistance)?);
            }
            "mains-terminal" | "mains-header" => {
                let peak = drive.volts * 1.4142135623730951;
                let sine = |part: f64, times: f64| format!("{}*sin({}*time+{})", peak * part, 2.0 * PI * drive.hertz * times, 2.0 * PI * drive.angle * times);
                deck.line(format!("Bmains mains {} V={}+{}+{}", on("N"), sine(1.0, 1.0), sine(drive.fifth, 5.0), sine(drive.seventh, 7.0)));
                deck.volts("mains", "mains", "mains", "mains_i", "0");
                deck.ohms("mains", "mains", "mains_i", "mains_r", plan.mains_ohms * drive.weak);
                deck.henries("mains", "mains", "mains_r", "mains_l", plan.mains_henries * drive.weak);
                if drive.whole && floats(device)? {
                    // Nothing but a few capacitors joins the panel's side to the mains' side, so neutral is at what they make it.
                    deck.ohms("zero", "zero2", on("N"), "0", 1.0e7);
                } else {
                    // Neutral is the zero of the mains' side.
                    deck.volts("zero", "zero2", on("N"), "0", "0");
                }
                deck.branch("mains", on("N"), "mains", Law::Free, String::from("vmains#branch"), 1.0);
                match drive.house {
                    Some((ohms, henries, farads, opens, start)) => {
                        deck.line(format!("Vopen open 0 PWL(0 1 {} 1 {} 0)", opens, opens + 1.0e-7));
                        deck.switch("mains", "open", "mains_l", on("L"), "open", 0.0001);
                        deck.ohms("house", "house", on("L"), on("N"), ohms);
                        deck.ohms("house", "housel", on("L"), "house_l", 0.001);
                        deck.henries_from("house", "house", "house_l", on("N"), henries, start);
                        deck.farads("house", "house", on("L"), on("N"), farads, 0.0);
                    }
                    None => {
                        deck.ohms("mains", "joint", "mains_l", on("L"), 0.0001);
                    }
                }
            }
            "relay" => {
                // Closed, as it is whenever the power stage runs.
                deck.ohms(name, name, on("C1"), on("C2"), figures.of(kind, "contact", Quantity::Resistance)?);
            }
            "varistor" => continue,
            _ => return Err(format!("{} is of type {}, and the circuit check has no model of that", name, kind)),
        }
        deck.parts.push(name.clone());
    }
    if !drive.whole {
        // The stage as the trip station has it: so many watts into the link, and no more than so many amperes.
        deck.line(format!("Vwatts watts 0 {}", steps(drive, &|order: &Order| order.watts)));
        deck.line(format!("Vmost most 0 {}", steps(drive, &|order: &Order| order.most)));
        deck.line(String::from("Bstage HRET LINK I=min(v(watts)/(max(v(LINK)-v(HRET),1)+1.5),v(most))"));
        deck.branch("stage", "HRET", "LINK", Law::Free, String::from("@bstage[i]"), 1.0);
    }
    for model in models {
        deck.line(model);
    }
    let mut seen: Vec<String> = Vec::new();
    let mut names = String::new();
    for branch in &deck.branches {
        for node in [&branch.a, &branch.b] {
            if node.as_str() != "0" && !seen.contains(node) {
                seen.push(node.clone());
                names.push_str(&format!(" v({})", node));
            }
        }
    }
    for current in &deck.saves {
        names.push(' ');
        names.push_str(current);
    }
    deck.line(format!(".save{}", names));
    // Without its switches the stage is one source, whose current follows the link's voltage steeply, and ngspice tells it as
    // it was one try earlier. So this deck, which is small, has to settle closer.
    let (near, volts, amps) = if drive.whole { (0.0005, "1e-4", "1e-5") } else { (0.0001, "2e-5", "2e-6") };
    deck.line(format!(".options method=gear reltol={} abstol={} vntol={} chgtol=1e-11 trtol=10 itl4=50", near, amps, volts));
    deck.line(format!(".tran {} {} {} {} uic", drive.step, drive.to - drive.from, drive.record, drive.step));
    deck.line(String::from(".end"));
    Ok(deck)
}

/// The control code's orders over a run on good mains, and where a half-cycle starts in it.
fn steady(device: &Device, plan: &Plan, build: Build) -> Result<(Vec<Order>, Case), String> {
    let set = plan::settings(device, plan)?;
    let case = rig::plain(plan, Event::None, 0.6, 1, build);
    let done = rig::run(plan, &set, &case, true);
    if done.tripped.is_some() {
        return Err(String::from("the control code tripped on good mains, so there is nothing to solve"));
    }
    Ok((done.orders, case))
}

/// A steady run with every switch: one whole cycle after half a cycle of settling, or if it is `short` only the part round
/// the peak. If it is `quick`, the clamp's diodes give nothing back.
fn steady_drive<'a>(device: &Device, plan: &Plan, orders: &'a Vec<Order>, build: Build, short: bool, quick: bool) -> Result<Drive<'a>, String> {
    let cycle = 1.0 / plan.hertz;
    let warm = device.si("circuit.warm", Quantity::Time)?;
    // 0.5 s is a whole number of cycles, and the mains starts each at 0 V.
    let (from, to, record) = if short {
        (0.5 + 0.1 * cycle, 0.5 + 0.32 * cycle, 0.1 * cycle)
    } else {
        (0.5 - warm, 0.5 + cycle, warm)
    };
    let angle = from * plan.hertz;
    Ok(Drive {
        orders, from, to, whole: true, volts: plan.volts, hertz: plan.hertz, angle: angle - (angle as i64) as f64, fifth: 0.0, seventh: 0.0,
        weak: 1.0, build, house: None, sun: 1.0, step: 2.0e-8, quick, record,
    })
}

/// A build whose coils are at the low end and whose stage is hit hardest.
fn hardest(plan: &Plan) -> Build {
    Build { coil: 1.0 - plan.tolerance.coil, filter_coil: 1.0 - plan.tolerance.filter_coil, capacitor: 1.0 - plan.tolerance.capacitor, ..AS_DESIGNED }
}

/// The load of an island, as the trip station has it.
fn house(plan: &Plan, case: &Case) -> (f64, f64, f64) {
    let watts = plan.watts * case.power;
    let round = 2.0 * PI * case.hertz;
    // The varistor's own capacitance is too small to count here.
    (
        case.volts * case.volts / (watts * case.real),
        case.volts * case.volts / (round * case.quality * watts * (1.0 + case.reactive)),
        case.quality * watts / (round * case.volts * case.volts),
    )
}

fn at(value: &Json, key: &str) -> Result<f64, String> {
    match value.get(key) {
        Some(Json::Number(text)) => match text.parse::<f64>() {
            Ok(found) => Ok(found),
            Err(_) => Err(format!("{} isn't a number", key)),
        },
        _ => Err(format!("the trip station's file has no {}", key)),
    }
}

/// A figure that older files don't have, and that is 0 there.
fn later(value: &Json, key: &str) -> Result<f64, String> {
    if value.get(key).is_none() { Ok(0.0) } else { at(value, key) }
}

/// The island that lived longest in the trip station, as that station wrote it down.
fn worst(out: &str) -> Result<(Case, f64), String> {
    let path = format!("{}/worst-island.json", out);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Err(format!("there is no {}: the station trip writes it, so run that first", path)),
    };
    let found = match json::parse(&text) {
        Ok(found) => found,
        Err(fault) => return Err(format!("{}: {}", path, fault)),
    };
    read_case(&found)
}

/// An island as the trip station writes it down, and when its switch opens.
pub fn read_case(found: &Json) -> Result<(Case, f64), String> {
    let build = Build {
        line_gain: at(found, "line_gain")?, neutral_gain: at(found, "neutral_gain")?, current_gain: at(found, "current_gain")?,
        panel_gain: at(found, "panel_gain")?, coil: at(found, "coil")?, filter_coil: at(found, "filter_coil")?,
        capacitor: at(found, "capacitor")?, clock: at(found, "clock")?, offset: at(found, "offset")?, drop: at(found, "drop")?,
        line_rest: later(found, "line_rest")?, neutral_rest: later(found, "neutral_rest")?, close: [1.0, 1.0], open: [1.0, 1.0],
    };
    let opens = at(found, "opens")?;
    let seed = match found.get("seed") {
        Some(Json::Number(text)) => match text.parse::<u64>() {
            Ok(seed) => seed,
            Err(_) => return Err(String::from("the seed isn't a whole number")),
        },
        _ => return Err(String::from("the trip station's file has no seed")),
    };
    Ok((Case {
        power: at(found, "power")?, real: at(found, "real")?, reactive: at(found, "reactive")?, iron: false, quality: at(found, "quality")?,
        hertz: at(found, "hertz")?, volts: at(found, "volts")?, fifth: at(found, "fifth")?, seventh: at(found, "seventh")?,
        phase: at(found, "phase")?, event: Event::Opens(opens), ends: at(found, "ends")?, seed, build,
        weak: at(found, "weak")?, begins: Begins::Feeding, contacts: [Contact::Good, Contact::Good], cycles: 6.0, after: 0.02,
        risen: if found.get("risen").is_none() { 1.0 } else { at(found, "risen")? }, sun: later(found, "sun")?, fresh: false, motor: Machine::of(later(found, "machine")?), second: None,
    }, opens))
}

pub struct Run {
    pub name: String,
    pub deck: Deck,
    /// What the trip station's own rig found for the same run: time in the deck, and volts at the outlet.
    pub rig: Vec<[f64; 2]>,
    /// When the switch opened and when the last power went out, in the deck's time, or 0 for a run with no island.
    pub opens: f64,
    pub last: f64,
    /// When the deck has settled from its cold start.
    pub ready: f64,
}

/// Every run that ngspice has to do for the device.
pub fn runs(device: &Device, out: &str, short: bool, firmware: &str) -> Result<Vec<Run>, String> {
    let plan = plan::read_with(device, firmware)?;
    let mut all = Vec::new();
    let mut add = |name: &str, title: &str, build: Build, short: bool, quick: bool| -> Result<(), String> {
        let (orders, _) = steady(device, &plan, build)?;
        let drive = steady_drive(device, &plan, &orders, build, short, quick)?;
        all.push(Run { name: String::from(name), deck: deck(device, &plan, &drive, title)?, rig: Vec::new(), opens: 0.0, last: 0.0, ready: 0.0 });
        Ok(())
    };
    if !short {
        add("steady", "one cycle at full power, every switch", AS_DESIGNED, false, false)?;
        add("clamp", "one cycle at full power, and the clamp's diodes give nothing back", AS_DESIGNED, false, true)?;
    }
    add("hard", "round the peak, every coil and capacitor at its low end", hardest(&plan), true, false)?;
    add("quick", "round the peak, as designed, and the clamp's diodes give nothing back", AS_DESIGNED, true, true)?;
    let set = plan::settings(device, &plan)?;
    let (case, opens) = worst(out)?;
    let done = rig::run(&plan, &set, &case, true);
    let cycle = 1.0 / case.hertz;
    let from = opens - 6.0 * cycle;
    let last = if done.last_power > opens { done.last_power } else { opens };
    let to = last + 0.03;
    let angle = case.phase + from * case.hertz;
    let (ohms, henries, farads) = house(&plan, &case);
    let mut start = 0.0;
    for row in &done.trace {
        if row[0] <= from {
            start = row[4];
        }
    }
    let drive = Drive {
        orders: &done.orders, from, to, whole: false, volts: case.volts, hertz: case.hertz, angle: angle - (angle as i64) as f64,
        fifth: case.fifth, seventh: case.seventh, weak: case.weak, build: case.build, house: Some((ohms, henries, farads, opens - from, start)), sun: 1.0,
        step: 2.0e-6, quick: false, record: 0.0,
    };
    let mut rows = Vec::new();
    for row in &done.trace {
        if row[0] > from && row[0] < to {
            rows.push([row[0] - from, row[1]]);
        }
    }
    all.push(Run { name: String::from("island"), deck: deck(device, &plan, &drive, "the island that lived longest")?, rig: rows, opens: opens - from, last: last - from, ready: 1.5 * cycle });
    Ok(all)
}

pub fn write(device: &Device, out: &str, short: bool, firmware: &str) -> Result<bool, String> {
    for run in runs(device, out, short, firmware)? {
        save(out, &format!("{}.cir", run.name), &run.deck.text)?;
        if run.rig.len() > 0 {
            let mut rows = String::new();
            for row in &run.rig {
                rows.push_str(&format!("{} {}\n", row[0], row[1]));
            }
            save(out, &format!("{}-rig.txt", run.name), &rows)?;
        }
        println!("{}: {} branches, parts {}", run.name, run.deck.branches.len(), run.deck.parts.join(" "));
    }
    Ok(true)
}
