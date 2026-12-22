//! Writes the power circuit of a design for ngspice, as bench/deck.py does, to the byte: what a part does comes from
//! its kind, and where it stands from its nets. The deck adds the mains and its rig, the drives that the control code
//! gives, the chip's dividers and the strays that carry noise. Every figure that is not the design's comes from
//! bench/circuit.json; every net's role from bench/family.json.

use crate::design::{low, named, one, Design};
use crate::facts::Facts;
use crate::pyfmt::{fill, g, general, repr, Value};
use gates::circuit::{Net, Nets};
use std::f64::consts::PI;

/// What an element of the deck is.
#[derive(Clone, Copy, PartialEq)]
pub enum What {
    R,
    C,
    L,
    D,
    S,
    V,
}

/// The deck's own parts round the design, as an element's part: the mains and its rig, the probe, the ties to the
/// zero, the chip's side and the panel's frame. A part's loss leaves them out.
pub const RIG: [&str; 6] = ["mains", "zero", "probe", "tie", "chip", "panel"];

/// An element, as bench/deck.py's `elements` keeps it: the part it models, what it is, its two nodes and its value.
/// `more` is a coil's name, a diode's or a switch's inner node, or a clamp's outer node; `ohms` a clamp's
/// resistance.
#[derive(Clone)]
pub struct Element {
    pub part: String,
    pub what: What,
    pub a: String,
    pub b: String,
    pub value: f64,
    pub more: String,
    pub ohms: f64,
}

pub struct Deck {
    pub lines: Vec<String>,
    /// Each model's text and its name, in the order they came.
    pub models: Vec<(String, String)>,
    pub elements: Vec<Element>,
    switch: String,
    options: String,
}

impl Deck {
    fn new(title: &str, facts: &Facts) -> Result<Deck, String> {
        Ok(Deck {
            lines: vec![format!("* {}", title)],
            models: Vec::new(),
            elements: Vec::new(),
            switch: facts.text(&["solver", "switch"])?,
            options: fill(facts.text(&["solver", "options"])?.as_str(), &[("options", Value::Text(String::new()))])?,
        })
    }

    fn line(&mut self, text: String) {
        self.lines.push(text);
    }

    fn element(&mut self, part: &str, what: What, a: &str, b: &str, value: f64, more: &str, ohms: f64) {
        self.elements.push(Element { part: String::from(part), what, a: String::from(a), b: String::from(b), value, more: String::from(more), ohms });
    }

    fn r(&mut self, part: &str, name: &str, a: &str, b: &str, ohms: f64) {
        self.line(format!("R{} {} {} {}", name, a, b, g(ohms, 9)));
        self.element(part, What::R, a, b, ohms, "", 0.0);
    }

    fn c(&mut self, part: &str, name: &str, a: &str, b: &str, farads: f64, start: f64) {
        self.line(format!("C{} {} {} {} IC={}", name, a, b, g(farads, 9), g(start, 6)));
        self.element(part, What::C, a, b, farads, "", 0.0);
    }

    fn l(&mut self, part: &str, name: &str, a: &str, b: &str, henries: f64, start: f64) {
        self.line(format!("L{} {} {} {} IC={}", name, a, b, g(henries, 9), g(start, 6)));
        let coil = format!("l{}", name).to_lowercase();
        self.element(part, What::L, a, b, henries, coil.as_str(), 0.0);
    }

    fn model(&mut self, text: String) -> String {
        for (said, name) in &self.models {
            if *said == text {
                return name.clone();
            }
        }
        let name = format!("d{}", self.models.len());
        self.models.push((text, name.clone()));
        name
    }

    fn diode(&mut self, facts: &Facts, part: &str, name: &str, a: &str, k: &str, forward: f64, slope: f64, farads: f64, recovery: f64) -> Result<(), String> {
        let start = (-forward / facts.amount(&["solver", "thermal"])?).exp_nearest();
        let text = fill(
            facts.text(&["solver", "diode"])?.as_str(),
            &[("saturation", Value::Number(start)), ("junction", Value::Number(farads)), ("recovery", Value::Number(recovery))],
        )?;
        let model = self.model(text);
        let inner = format!("{}_j", name);
        self.r(part, format!("{}d", name).as_str(), a, inner.as_str(), slope);
        self.line(format!("D{} {} {} {}", name, inner, k, model));
        self.element(part, What::D, a, k, slope, inner.as_str(), 0.0);
        Ok(())
    }

    fn switch(&mut self, part: &str, name: &str, a: &str, b: &str, gate: &str, ohms: f64) {
        let inner = format!("{}_s", name);
        self.r(part, format!("{}s", name).as_str(), a, inner.as_str(), ohms);
        self.line(format!("S{} {} {} {} 0 switch", name, inner, b, gate));
        self.element(part, What::S, a, b, ohms, inner.as_str(), 0.0);
    }

    /// The deck's text for a run with this step and this end.
    pub fn text(&self, step: f64, stop: f64) -> String {
        let mut out = self.lines.clone();
        out.push(self.switch.clone());
        for (text, name) in &self.models {
            out.push(format!(".model {} {}", name, text));
        }
        out.push(self.options.clone());
        out.push(String::from(".save all"));
        out.push(format!(".tran {} {} {} {} uic", g(step, 6), g(stop, 9), g(0.0, 9), g(step, 6)));
        out.push(String::from(".end"));
        let mut text = out.join("\n");
        text.push('\n');
        text
    }

    /// The nodes that the deck's elements name.
    pub fn nodes(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in &self.elements {
            for node in [&e.a, &e.b] {
                let mut seen = false;
                for had in &out {
                    if had == node {
                        seen = true;
                    }
                }
                if !seen {
                    out.push(node.clone());
                }
            }
        }
        out
    }
}

/// A line through points for ngspice, with the longer texts broken up.
pub fn pieces(points: &[(f64, f64)]) -> String {
    let mut words = Vec::new();
    for (t, v) in points {
        words.push(format!("{} {}", g(*t, 12), g(*v, 9)));
    }
    let mut rows = Vec::new();
    let mut k = 0;
    while k < words.len() {
        let end = if k + 6 < words.len() { k + 6 } else { words.len() };
        rows.push(words[k..end].join(" "));
        k += 6;
    }
    format!("PWL({})", rows.join("\n+ "))
}

/// How a relay's contact moves in a run.
#[derive(Clone)]
pub enum Relay {
    Welded,
    Times(Vec<(f64, bool)>),
}

/// What happens in a deck: bench/deck.py's `Run`.
#[derive(Clone)]
pub struct Run {
    /// Of the rated power.
    pub share: f64,
    pub volts: f64,
    pub hertz: f64,
    /// Of the mains at time 0, as a part of a turn.
    pub angle: f64,
    pub stop: f64,
    /// Without an entry a relay is closed.
    pub relays: Vec<(String, Relay)>,
    /// Whether the stage and the bridge run.
    pub converts: bool,
    /// The whole stage, or its average.
    pub whole: bool,
    /// The network for radio noise, or the mains.
    pub lisn: bool,
    /// (volts, time).
    pub surge: Option<(f64, f64)>,
    /// When the plug is pulled.
    pub pulled: Option<f64>,
    /// When the drivers go off.
    pub off: Option<f64>,
    /// Clamp diodes that give nothing back.
    pub quick: bool,
    /// The link's voltage at time 0.
    pub start: Option<f64>,
    pub earth: bool,
    pub trim: Option<f64>,
    /// A part that has failed shorted, from this time on: (net, net, ohms, time).
    pub broken: Option<(Net, Net, f64, f64)>,
    /// Parts that have failed open.
    pub lost: Vec<String>,
    /// Coils far past the current at which their cores give in.
    pub saturated: bool,
}

impl Run {
    pub fn new(facts: &Facts, stop: f64) -> Result<Run, String> {
        Ok(Run {
            share: 1.0,
            volts: facts.amount(&["mains", "volts"])?,
            hertz: facts.amount(&["mains", "hertz"])?,
            angle: 0.0,
            stop,
            relays: Vec::new(),
            converts: true,
            whole: true,
            lisn: false,
            surge: None,
            pulled: None,
            off: None,
            quick: false,
            start: None,
            earth: false,
            trim: None,
            broken: None,
            lost: Vec::new(),
            saturated: false,
        })
    }

    fn relay(&self, part: &str) -> Vec<(f64, bool)> {
        for (name, how) in &self.relays {
            if name.as_str() == part {
                return match how {
                    Relay::Welded => vec![(0.0, true)],
                    Relay::Times(times) => times.clone(),
                };
            }
        }
        vec![(0.0, true)]
    }
}

struct Stage {
    phases: usize,
    switches: Vec<String>,
    magnetising: f64,
    turns: f64,
    switching: f64,
    share: f64,
    leak: f64,
    between: f64,
}

fn stage_figures(design: &Design) -> Result<Stage, String> {
    let switches = design.of(&["fet-low"]);
    // The decks draw a transformer for each switch at the panel and a bridge of four places. Other counts are another shape.
    // Switches beside each other share a place: they join the same two nets.
    let coils = design.of(&["transformer"]).len();
    let mut places: Vec<Nets> = Vec::new();
    for name in design.of(&["fet-high"]) {
        let (drain, source) = design.c.kinds.end_pins("fet-high")?;
        let place = Nets::pair(&design.pin(name.as_str(), drain.as_str())?, &design.pin(name.as_str(), source.as_str())?);
        if !places.iter().any(|p| p.same(&place)) {
            places.push(place);
        }
    }
    let bridge = places.len();
    if switches.len() > 2 || coils != switches.len() || bridge != 4 {
        return Err(format!(
            "the rig {} has one or two switches at the panel, a transformer for each and a bridge of four, and the design has {}, {} and {}",
            crate::design::RIG, switches.len(), coils, bridge
        ));
    }
    Ok(Stage {
        phases: switches.len(),
        switches,
        magnetising: design.device_figure(&["stage", "magnetising"])?,
        turns: design.device_figure(&["stage", "secondary"])? / design.device_figure(&["stage", "primary"])?,
        switching: design.device_figure(&["stage", "switching"])?,
        share: design.device_figure(&["stage", "share"])?,
        leak: design.device_figure(&["stage", "leak"])?,
        between: design.device_figure(&["stage", "between"])?,
    })
}

/// The knee, the steepness and the series resistance of a varistor, from its voltage at 1 mA and its clamping point,
/// and its capacitance.
fn varistor(design: &Design, facts: &Facts, part: &str) -> Result<(f64, f64, f64, f64), String> {
    let p = design.part(part)?;
    let entry = design.c.type_of(p)?;
    let model = entry.get("model");
    let has = |key: &str| -> bool {
        match model {
            Some(m) => m.get(key).is_some(),
            None => false,
        }
    };
    let figure = |key: &str| -> Result<f64, String> {
        match model.and_then(|m| m.get(key)) {
            Some(found) => gates::amount::si(found),
            None => Err(format!("KeyError: '{}'", key)),
        }
    };
    let knee = if has("knee") {
        figure("knee")?
    } else {
        let value = match p.said("value") {
            Some(v) => v,
            None => facts.text(&["defaults", "varistor", "value"])?,
        };
        // The leading digits of its value, as re.match(r'[\d.]+', value).
        let mut lead = String::new();
        for c in value.chars() {
            if c.is_ascii_digit() || c == '.' {
                lead.push(c);
            } else {
                break;
            }
        }
        let rated = match lead.parse::<f64>() {
            Ok(x) => x,
            Err(_) => return Err(format!("could not convert string to float: '{}'", lead)),
        };
        facts.amount(&["defaults", "varistor", "knee_per_value"])? * rated
    };
    let (clamp, amps) = if has("clamp") {
        (figure("clamp")?, figure("clamp_amps")?)
    } else {
        (knee * facts.amount(&["defaults", "varistor", "clamp_per_knee"])?, facts.amount(&["defaults", "varistor", "clamp_amps"])?)
    };
    let steep = (amps / facts.amount(&["defaults", "clamp", "knee_amps"])?).ln_nearest() / (clamp / knee).ln_nearest();
    let mut ohms = facts.amount(&["defaults", "varistor", "series"])?;
    for pair in crate::facts::list(facts.fact(&["defaults", "varistor", "past"])?)? {
        let both = crate::facts::list(pair)?;
        if both.len() != 2 {
            return Err(String::from("a point past the clamping point that is not a name and a current"));
        }
        let name = crate::facts::text(&both[0])?;
        if has(name.as_str()) {
            let at = gates::amount::si(&both[1])?;
            let over = clamp * (at / amps).powf_almost_nearest(1.0 / steep);
            let rest = (figure(name.as_str())? - over) / at;
            ohms = if rest > 0.0 { rest } else { 0.0 };
            break;
        }
    }
    let farads = if has("capacitance") { figure("capacitance")? } else { facts.amount(&["defaults", "varistor", "capacitance"])? };
    Ok((knee, steep, ohms, farads))
}

fn bigger(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

fn smaller(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// Python's `a % b` for floats: the result takes the divisor's sign.
pub fn modulo(a: f64, b: f64) -> f64 {
    let r = a % b;
    if r != 0.0 && ((r < 0.0) != (b < 0.0)) { r + b } else { r }
}

/// The deck of one run.
pub fn write(design: &Design, facts: &Facts, run: &Run, title: &str) -> Result<Deck, String> {
    let mut d = Deck::new(title, facts)?;
    let stage = stage_figures(design)?;
    let roles = design.roles.clone();
    let power = design.power.clone();
    // Each side has a net that other voltages are measured from. Without an earth in the deck, both are the zero.
    let node = |net: &Net| -> Result<String, String> {
        let name = named(net)?;
        if name == roles.panel_return && !run.earth {
            return Ok(String::from("0"));
        }
        Ok(low(name.as_str()))
    };
    let peak = run.volts * 2.0f64.sqrt();
    let turn = 2.0 * PI * run.hertz;
    let phase = 2.0 * PI * run.angle;
    let mains_now = peak * phase.sin_almost_nearest();
    let link = match run.start {
        Some(start) => start,
        None => mains_now.abs(),
    };
    let trim = match run.trim {
        Some(t) if t != 0.0 => t,
        _ => 1.0,
    };
    let watts = design.device_figure(&["rating", "power"])? * run.share * trim;
    let period = 1.0 / stage.switching;
    let off = match run.off {
        Some(off) => off,
        None => run.stop + 1.0,
    };
    let panel_volts = design.device_figure(&["panel", "best_voltage"])?;
    let rest = design.device_figure(&["control", "rest"])?;
    let half = 0.5 / run.hertz;

    // The mains.
    let (blade_l, blade_n) = design.blades()?;
    let blade = facts.amount(&["mains", "blade"])?;
    d.line(format!("Bmains mains earth V={}*sin({}*time+{})", g(peak, 9), g(turn, 9), g(phase, 9)));
    d.line(format!("Rearth earth 0 {}", g(facts.amount(&["mains", "earth"])?, 9)));
    let (plug_l, plug_n) = ("plug_l", "plug_n");
    if run.lisn {
        // The network that a radio-noise test puts between: 50 uH in each line, and 50 ohm to earth behind a capacitor.
        for (side, far) in [(plug_l, "mains"), (plug_n, "earth")] {
            d.r("mains", format!("{}m", side).as_str(), far, format!("{}_m", side).as_str(), facts.amount(&["lisn", "series"])?);
            d.l("mains", side, format!("{}_m", side).as_str(), side, facts.amount(&["lisn", "inductance"])?, 0.0);
            d.c("mains", format!("{}x", side).as_str(), side, format!("{}_50", side).as_str(), facts.amount(&["lisn", "coupling"])?, 0.0);
            d.r("mains", format!("{}x", side).as_str(), format!("{}_50", side).as_str(), "earth", facts.amount(&["lisn", "load"])?);
        }
    } else {
        d.r("mains", "mains", "mains", "mains_l", design.device_figure(&["mains", "resistance"])?);
        let henries = if run.surge.is_some() { facts.amount(&["surge", "decoupling"])? } else { design.device_figure(&["mains", "inductance"])? };
        d.l("mains", "mains", "mains_l", plug_l, henries, 0.0);
        if let Some((volts, at)) = run.surge {
            // The generator of the combination wave (IEC 61000-4-5), coupled to the line: bench/circuit.json.
            let fires = pieces(&[(0.0, 0.0), (at, 0.0), (at + facts.amount(&["surge", "fires"])?, 1.0)]);
            let charged = volts / facts.amount(&["surge", "charge_share"])?;
            for template in facts.texts(&["surge", "generator"])? {
                d.line(fill(
                    template.as_str(),
                    &[
                        ("charged", Value::Number(charged)),
                        ("fires", Value::Text(fires.clone())),
                        ("line", Value::Text(String::from(plug_l))),
                        ("line_start", Value::Number(-mains_now)),
                    ],
                )?);
            }
        }
        d.r("mains", "mainsn", "earth", plug_n, blade);
    }
    if let Some(pulled) = run.pulled {
        d.line(format!("Vplug plug 0 {}", pieces(&[(0.0, 1.0), (pulled, 1.0), (pulled + facts.amount(&["mains", "parting"])?, 0.0)])));
        d.switch("mains", "plugl", plug_l, low(named(&blade_l)?.as_str()).as_str(), "plug", blade);
        d.switch("mains", "plugn", plug_n, node(&blade_n)?.as_str(), "plug", blade);
        // Somebody's probe on the blades.
        let probe = facts.amount(&["mains", "probe"])?;
        d.r("probe", "blades", low(named(&blade_l)?.as_str()).as_str(), node(&blade_n)?.as_str(), probe);
        d.r("probe", "blade", node(&blade_n)?.as_str(), "0", probe);
    } else {
        d.r("mains", "plugl", plug_l, low(named(&blade_l)?.as_str()).as_str(), blade);
        d.r("mains", "plugn", plug_n, node(&blade_n)?.as_str(), blade);
    }

    // What the control code orders: a half-sine of current, so the switches' time goes with the sine.
    let asks = |t: f64| -> (f64, i32) {
        let angle = modulo(run.angle + run.hertz * t, 1.0);
        let into = modulo(angle, 0.5) / run.hertz;
        let rests = into < rest || into > half - rest;
        let s = (2.0 * PI * angle).sin_almost_nearest();
        (s * s, if rests { 0 } else if angle < 0.5 { 1 } else { -1 })
    };
    let top = 2.0 * watts / stage.share;
    let runs = run.converts;
    let edge = facts.number(&["drive", "edge"])?;
    let lead = facts.number(&["drive", "lead"])?;
    let least_on = facts.number(&["drive", "least"])?;
    let mut k = 0;
    if run.whole {
        for part in &stage.switches {
            let mut points = vec![(0.0, 0.0)];
            let mut t = (k as f64) * period / (stage.phases as f64) + lead;
            while runs && t < smaller(run.stop, off) {
                let (ask, side) = asks(t);
                let on = if side != 0 { (2.0 * stage.magnetising * ask * top * period / (stage.phases as f64)).sqrt() / panel_volts } else { 0.0 };
                if on > least_on {
                    let end = smaller(t + on, off);
                    points.push((t, 0.0));
                    points.push((t + edge, 1.0));
                    points.push((end + edge, 1.0));
                    points.push((end + 2.0 * edge, 0.0));
                }
                t += period;
            }
            let name = low(part.as_str());
            d.line(format!("V{}g {}_g 0 {}", name, name, pieces(&points)));
            k += 1;
        }
    }

    let closures = design.of(&["fet-high"]);
    let after = facts.number(&["drive", "after"])?;
    let rise = facts.number(&["drive", "rise"])?;
    let step = facts.number(&["drive", "step"])?;
    for way in [1i32, -1] {
        let mut points = vec![(0.0, 0.0)];
        let mut t = 0.0;
        let mut last = 0;
        while t < run.stop {
            let on = if runs && t < off && asks(t).1 == way { 1 } else { 0 };
            if on != last {
                points.push((t + after, last as f64));
                points.push((t + rise, on as f64));
                last = on;
            }
            t += step;
        }
        let side = if way > 0 { "p" } else { "n" };
        d.line(format!("Vway{} way{} 0 {}", side, side, pieces(&points)));
    }
    // Which line each half of the bridge feeds: the one whose filter leads to the live terminal is the first.
    let link_net = one(roles.link.as_str());
    let mut middle: Vec<Net> = Vec::new();
    for part in &closures {
        let (drain, source) = design.ends(part.as_str())?;
        let at = if drain == link_net { source } else { drain };
        let mut seen = false;
        for had in &middle {
            if *had == at {
                seen = true;
            }
        }
        if !seen {
            middle.push(at);
        }
    }
    let mut to_line = Nets::new();
    for net in &middle {
        if design.leads(&roles.path, net, &blade_l) {
            to_line.add(net);
        }
    }

    // The nets inside a row of resistors, such as a bleeder's. Those of the chip's dividers are written further down.
    let mut inside = design.divided();
    let chip = design.chip();
    let reads = read_pins(facts)?;
    let mut chain = Nets::new();
    if let Some(chip) = &chip {
        for pin in &reads {
            let net = design.pin(chip.as_str(), pin.as_str())?;
            if net.is_some() {
                chain.add(&net);
            }
        }
    }
    let mut sensed = chain.len() + 1;
    while !chain.is_empty() && chain.len() != sensed {
        sensed = chain.len();
        for part in design.of(&["res"]) {
            let (a, b) = design.ends(part.as_str())?;
            if chain.has(&a) && inside.has(&b) {
                chain.add(&b);
            } else if chain.has(&b) && inside.has(&a) {
                chain.add(&a);
            }
        }
    }
    let mut left = Nets::new();
    for net in &inside.items {
        if !chain.has(net) {
            left.add(net);
        }
    }
    inside = left;

    let panel_nets = Nets::of(&[roles.panel.as_str(), roles.panel_return.as_str()]);
    let mut off_panel = Nets::of(&[roles.link.as_str(), roles.link_return.as_str()]);
    for net in facts.texts(&["nets", "filter"])? {
        off_panel.add(&one(net.as_str()));
    }
    let leads_to_line = |net: &Net| -> bool { design.leads(&roles.path, net, &blade_l) };
    for part in design.names() {
        let kind = design.kind(part.as_str())?;
        let name = low(part.as_str());
        let whole = run.whole;
        let mut lost = false;
        for gone in &run.lost {
            if *gone == part {
                lost = true;
            }
        }
        if lost {
            continue;
        }
        let p = part.as_str();
        if kind == "panel" && whole {
            let open = design.device_figure(&["panel", "open_voltage"])?;
            let best = design.device_figure(&["panel", "best_voltage"])?;
            let short = design.device_figure(&["panel", "short_current"])?;
            let amps = design.device_figure(&["panel", "best_current"])?;
            let bend = (open - best) / -(1.0 - amps / short).ln_nearest();
            let plus = node(&one(roles.panel.as_str()))?;
            let minus = node(&one(roles.panel_return.as_str()))?;
            let back = if run.earth { format!("v({})", minus) } else { String::from("0") };
            d.line(format!("B{} {} {} I={}*(1-exp((v({})-{}-{})/{}))", name, minus, plus, g(short * run.share, 6), plus, back, repr(open), g(bend, 6)));
            if run.earth {
                d.c("panel", "frame", minus.as_str(), "earth", facts.amount(&["panel", "frame"])?, 0.0);
            }
        } else if kind == "cap" {
            let (ea, eb) = design.ends(p)?;
            let a = design.beside(&ea)?;
            let b = design.beside(&eb)?;
            if !power.has(&a) || !power.has(&b) {
                continue;
            }
            let both = Nets::pair(&a, &b);
            let on_panel = both.within(&panel_nets) || ((panel_nets.has(&a) || panel_nets.has(&b)) && both.common(&off_panel) == 0);
            if on_panel && !whole {
                continue;
            }
            let farads = if design.says(p, "value")? { design.figure(p, "value")? } else { design.figure(p, "capacitance")? };
            let series = design.figure_or(p, "series", facts.amount(&["defaults", "cap", "series"])?)?;
            let charged = facts.amount(&["panel", "charged"])?;
            let start = if both.same(&panel_nets) {
                if a == one(roles.panel.as_str()) { panel_volts } else { -panel_volts }
            } else if a == link_net || b == link_net {
                if a == link_net { link } else { -link }
            } else if on_panel {
                if b == one(roles.panel.as_str()) { charged } else { -charged }
            } else {
                let mut start = if run.start.is_some() { 0.0 } else { mains_now * (if leads_to_line(&a) { 1.0 } else { -1.0 }) };
                let mut touches_line = false;
                for net in &power.items {
                    if (*net == a || *net == b) && leads_to_line(net) {
                        touches_line = true;
                    }
                }
                if !touches_line || a == one(roles.panel_return.as_str()) || b == one(roles.panel_return.as_str()) {
                    start = 0.0;
                }
                start
            };
            let inner = format!("{}_c", name);
            d.r(p, name.as_str(), node(&a)?.as_str(), inner.as_str(), bigger(series, facts.amount(&["defaults", "cap", "least_series"])?));
            d.c(p, name.as_str(), inner.as_str(), node(&b)?.as_str(), farads, start);
        } else if kind == "transformer" && whole {
            let (lm, ratio) = (stage.magnetising, stage.turns);
            let figure = |key: &str| -> Result<f64, String> { design.figure_or(p, key, facts.amount(&["defaults", "transformer", key])?) };
            let damping = facts.amount(&["defaults", "transformer", "damping"])?;
            // The primary, from the panel's end to the switch's, and the secondary, from its out end to its return: the
            // first two pairs that bench/kinds.json says it joins.
            let joins = design.joins(p)?;
            if joins.len() < 2 {
                return Err(String::from("ValueError: not enough values to unpack"));
            }
            let (top, switched) = (node(&joins[0].0)?, node(&joins[0].1)?);
            let (out, back) = (node(&joins[1].0)?, node(&joins[1].1)?);
            let n = name.as_str();
            d.r(p, format!("{}p", n).as_str(), top.as_str(), format!("{}_1", n).as_str(), figure("primary_ohms")?);
            d.l(p, format!("{}k", n).as_str(), format!("{}_1", n).as_str(), format!("{}_2", n).as_str(), lm * stage.leak, 0.0);
            d.l(p, format!("{}m", n).as_str(), format!("{}_2", n).as_str(), switched.as_str(), lm, 0.0);
            d.r(p, format!("{}c", n).as_str(), format!("{}_2", n).as_str(), switched.as_str(), figure("core")?);
            d.r(p, format!("{}w", n).as_str(), out.as_str(), format!("{}_w", n).as_str(), damping);
            d.c(p, format!("{}w", n).as_str(), format!("{}_w", n).as_str(), back.as_str(), figure("winding")?, 0.0);
            // The two windings lie on each other along their length, so half of their capacitance is at each end.
            d.r(p, format!("{}x", n).as_str(), top.as_str(), format!("{}_x", n).as_str(), damping);
            d.c(p, format!("{}x", n).as_str(), format!("{}_x", n).as_str(), back.as_str(), stage.between / 2.0, 0.0);
            d.r(p, format!("{}y", n).as_str(), switched.as_str(), format!("{}_y", n).as_str(), damping);
            d.c(p, format!("{}y", n).as_str(), format!("{}_y", n).as_str(), out.as_str(), stage.between / 2.0, 0.0);
            d.line(format!("V{}i {}_3 {}_4 0", n, n, n));
            d.r(p, format!("{}s", n).as_str(), format!("{}_4", n).as_str(), out.as_str(), figure("secondary_ohms")?);
            d.line(format!("E{} {}_3 {} {}_2 {} {}", n, n, back, n, switched, g(-ratio, 9)));
            d.line(format!("F{} {}_2 {} V{}i {}", n, n, switched, n, g(-ratio, 9)));
        } else if kind == "fet-low" && whole {
            let (drain, source) = design.ends(p)?;
            let (dn, sn) = (node(&drain)?, node(&source)?);
            let on = or_else(design.figure_or(p, "on_hot", 0.0)?, || design.figure(p, "on"))?;
            d.switch(p, name.as_str(), dn.as_str(), sn.as_str(), format!("{}_g", name).as_str(), on);
            let body = design.figure_or(p, "body", facts.amount(&["defaults", kind.as_str(), "body"])?)?;
            d.diode(facts, p, format!("{}b", name).as_str(), sn.as_str(), dn.as_str(), body, facts.amount(&["defaults", kind.as_str(), "body_slope"])?, design.figure(p, "output")?, 0.0)?;
            if run.earth {
                // Its tab, its copper and a soft pad lie against the box, and the box stands at earth.
                d.c(p, format!("{}box", name).as_str(), dn.as_str(), "earth", facts.amount(&["defaults", kind.as_str(), "box"])?, 0.0);
            }
        } else if kind == "fet-high" {
            let (drain, source) = design.ends(p)?;
            let net = if drain == link_net { source.clone() } else { drain.clone() };
            let upper = drain == link_net;
            let way = if to_line.has(&net) == upper { "wayp" } else { "wayn" };
            let (dn, sn) = (node(&drain)?, node(&source)?);
            let on = or_else(design.figure_or(p, "on_hot", 0.0)?, || design.figure(p, "on"))?;
            d.switch(p, name.as_str(), dn.as_str(), sn.as_str(), way, on);
            let body = design.figure_or(p, "body", facts.amount(&["defaults", kind.as_str(), "body"])?)?;
            d.diode(facts, p, format!("{}b", name).as_str(), sn.as_str(), dn.as_str(), body, facts.amount(&["defaults", kind.as_str(), "body_slope"])?, design.figure(p, "output")?, 0.0)?;
        } else if kind == "diode" {
            let (a, k) = design.ends(p)?;
            if !power.has(&a) || !power.has(&k) || !whole {
                continue;
            }
            let recovery = design.figure_or(p, "recovery", facts.amount(&["defaults", "diode", "recovery"])?)?;
            let quick = if run.quick && recovery != 0.0 { facts.amount(&["defaults", "diode", "quick"])? } else { recovery };
            let slope = design.figure_or(p, "slope", facts.amount(&["defaults", "diode", "slope"])?)?;
            d.diode(facts, p, name.as_str(), node(&a)?.as_str(), node(&k)?.as_str(), design.figure(p, "forward")?, slope, design.figure(p, "junction")?, quick)?;
        } else if kind == "coil" {
            let (a, b) = design.ends(p)?;
            let henries = if design.says(p, "value")? { design.figure(p, "value")? } else { design.figure(p, "inductance")? };
            let inner = format!("{}_l", name);
            d.r(p, name.as_str(), node(&a)?.as_str(), inner.as_str(), design.figure(p, "series")?);
            // A core that has given in leaves about the coil's own air.
            let left = if run.saturated { facts.amount(&["defaults", "coil", "saturated"])? } else { 1.0 };
            d.l(p, name.as_str(), inner.as_str(), node(&b)?.as_str(), henries * left, 0.0);
            d.r(p, format!("{}c", name).as_str(), inner.as_str(), node(&b)?.as_str(), design.figure_or(p, "core", facts.amount(&["defaults", "coil", "core"])?)?);
        } else if kind == "choke" {
            // Two coupled windings. What the mains' current sees is their leakage, and noise to earth sees all of it.
            let henries = if design.says(p, "value")? { design.figure(p, "value")? } else { design.figure(p, "inductance")? };
            let own = design.figure_or(p, "leak", 0.0)?;
            let leak = if own != 0.0 {
                own
            } else {
                match design.device().get("filter").and_then(|f| f.get("choke_leak")) {
                    Some(found) => gates::amount::si(found)?,
                    None => henries * facts.amount(&["defaults", "choke", "leak_share"])?,
                }
            };
            let series = design.figure(p, "series")?;
            // Its two windings: the pairs that bench/kinds.json says it joins.
            let joins = design.joins(p)?;
            let mut w = 0;
            for side in ["a", "b"] {
                if w >= joins.len() {
                    break;
                }
                let (start, end) = (node(&joins[w].0)?, node(&joins[w].1)?);
                let inner = format!("{}_{}", name, side);
                let own_name = format!("{}{}", name, side);
                d.r(p, own_name.as_str(), start.as_str(), inner.as_str(), series);
                d.l(p, own_name.as_str(), inner.as_str(), end.as_str(), henries, 0.0);
                d.r(p, format!("{}c", own_name).as_str(), inner.as_str(), end.as_str(), facts.amount(&["defaults", "choke", "damping"])?);
                d.c(p, own_name.as_str(), inner.as_str(), end.as_str(), design.figure_or(p, "winding", facts.amount(&["defaults", "choke", "winding"])?)?, 0.0);
                w += 1;
            }
            d.line(format!("K{} L{}a L{}b {}", name, name, name, g(1.0 - leak / 2.0 / henries, 9)));
        } else if kind == "fuse" && !design.joins(p)?.is_empty() {
            // A fuse that carries the main current, as bench/kinds.json says which do.
            let (a, b) = design.ends(p)?;
            d.r(p, name.as_str(), node(&a)?.as_str(), node(&b)?.as_str(), design.figure_or(p, "series", facts.amount(&["defaults", "fuse", "series"])?)?);
        } else if kind == "relay" {
            let (a, b) = design.ends(p)?;
            let when = run.relay(p);
            let first = if when[0].0 <= 0.0 && when[0].1 { 1.0 } else { 0.0 };
            let mut points = vec![(0.0, first)];
            let moves = facts.amount(&["defaults", "relay", "moves"])?;
            for (t, closed) in &when {
                if *t > 0.0 {
                    let last = points[points.len() - 1].1;
                    points.push((*t, last));
                    points.push((*t + moves, if *closed { 1.0 } else { 0.0 }));
                }
            }
            d.line(format!("V{}k {}_k 0 {}", name, name, pieces(&points)));
            let contact = or_else(design.figure_or(p, "contact", 0.0)?, || design.figure_or(p, "contact_ohms", facts.amount(&["defaults", "relay", "contact_ohms"])?))?;
            let (an, bn) = (node(&a)?, node(&b)?);
            d.switch(p, name.as_str(), an.as_str(), bn.as_str(), format!("{}_k", name).as_str(), contact);
            d.c(p, name.as_str(), an.as_str(), bn.as_str(), facts.amount(&["defaults", "relay", "across"])?, 0.0);
        } else if kind == "varistor" || kind == "tvs" {
            let (a, b) = design.ends(p)?;
            let (knee, steep, ohms, farads) = if kind == "varistor" {
                varistor(design, facts, p)?
            } else {
                let knee = design.figure(p, "breakdown")?;
                let clamp = design.figure(p, "clamp")?;
                let amps = design.figure(p, "clamp_amps")?;
                let rest = (clamp - knee * facts.amount(&["defaults", "tvs", "knee_margin"])?) / amps;
                (knee, facts.amount(&["defaults", "tvs", "steep"])?, if rest > 0.0 { rest } else { 0.0 }, facts.amount(&["defaults", "tvs", "capacitance"])?)
            };
            let (an, bn) = (node(&a)?, node(&b)?);
            let inner = format!("{}_v", name);
            d.r(p, name.as_str(), an.as_str(), inner.as_str(), bigger(ohms, facts.amount(&["defaults", "clamp", "least_series"])?));
            let law = fill(
                facts.text(&["defaults", "clamp", "law"])?.as_str(),
                &[("across", Value::Text(format!("{},{}", inner, bn))), ("knee", Value::Number(knee)), ("steep", Value::Number(steep))],
            )?;
            d.line(format!("B{} {} {} {}", name, inner, bn, law));
            d.element(p, What::V, inner.as_str(), bn.as_str(), knee, an.as_str(), ohms);
            let live = design.leads(&[String::from("fuse")], &a, &blade_l);
            let start = if live { mains_now } else if a == link_net { link } else { 0.0 };
            d.c(p, name.as_str(), inner.as_str(), bn.as_str(), farads, start);
        } else if kind == "res" {
            let (a, b) = design.ends(p)?;
            let ohms = design.figure_or(p, "ohms", 0.0)?;
            // A resistor that carries the main current, as bench/kinds.json says which do, is in every deck.
            let spans = ((power.has(&a) || inside.has(&a)) && (power.has(&b) || inside.has(&b))) || !design.joins(p)?.is_empty();
            if spans && (whole || !(panel_nets.has(&a) || panel_nets.has(&b))) && ohms != 0.0 {
                d.r(p, name.as_str(), node(&a)?.as_str(), node(&b)?.as_str(), ohms);
            }
        }
    }

    for part in design.names() {
        if design.kind(part.as_str())? == "other" {
            let mut touching = Nets::new();
            for (_, net) in &design.part(part.as_str())?.pins {
                if power.has(net) {
                    touching.add(net);
                }
            }
            if touching.len() > 1 {
                return Err(format!("ValueError: {} is of type {}, and no deck has a model of that", part, design.part(part.as_str())?.type_name));
            }
        }
    }

    // The dividers that the chip reads the mains and the link with, on its own ground, and the diodes inside its pins.
    let ground = low(roles.ground.as_str());
    let supply = low(roles.supply.as_str());
    d.r("tie", ground.as_str(), ground.as_str(), node(&one(roles.link_return.as_str()))?.as_str(), facts.amount(&["chip", "tie"])?);
    d.line(format!("V{} {} {} {}", supply, supply, ground, g(facts.amount(&["chip", "supply"])?, 9)));
    let mut sense = Nets::new();
    if let Some(chip) = &chip {
        for pin in &reads {
            let net = design.pin(chip.as_str(), pin.as_str())?;
            if net.is_some() {
                sense.add(&net);
            }
        }
    }
    let mut between = Nets::new();
    for part in design.of(&["res"]) {
        let (a, b) = design.ends(part.as_str())?;
        for (x, y) in [(&a, &b), (&b, &a)] {
            if sense.has(x) && design.net_kind(y).as_deref() == Some("divided") {
                between.add(y);
            }
        }
    }
    for part in design.of(&["res"]) {
        let (a, b) = design.ends(part.as_str())?;
        let touches = sense.has(&a) || sense.has(&b) || between.has(&a) || between.has(&b);
        if touches && design.figure_or(part.as_str(), "ohms", 0.0)? != 0.0 {
            let name_of = |net: &Net| -> Result<String, String> {
                if *net == one(roles.ground.as_str()) {
                    return Ok(ground.clone());
                }
                if *net == one(roles.supply.as_str()) {
                    return Ok(supply.clone());
                }
                node(net)
            };
            d.r(part.as_str(), low(part.as_str()).as_str(), name_of(&a)?.as_str(), name_of(&b)?.as_str(), design.figure(part.as_str(), "ohms")?);
        }
    }
    let mut sorted: Vec<String> = Vec::new();
    for net in &sense.items {
        sorted.push(named(net)?);
    }
    sort_texts(&mut sorted);
    for net in &sorted {
        let n = low(net.as_str());
        d.line(format!("Desd{}a {} {} esd", n, ground, n));
        d.line(format!("Desd{}b {} {} esd", n, n, supply));
        d.c("chip", format!("pin{}", n).as_str(), n.as_str(), ground.as_str(), facts.amount(&["chip", "pin"])?, 0.0);
    }
    if !sense.is_empty() {
        let esd = facts.text(&["solver", "esd"])?;
        let mut found = false;
        for entry in d.models.iter_mut() {
            if entry.0 == esd {
                entry.1 = String::from("esd");
                found = true;
            }
        }
        if !found {
            d.models.push((esd, String::from("esd")));
        }
    }

    if !run.whole {
        // The stage's average: the power that the control code asks for, into the link.
        let angle = format!("sin({}*time+{})", g(turn, 9), g(phase, 9));
        let live = if runs { 1 } else { 0 };
        let (into, back) = (low(roles.link.as_str()), low(roles.link_return.as_str()));
        let least = facts.number(&["drive", "least_link"])?;
        let drop = facts.number(&["drive", "drop"])?;
        let most = 2.0 * watts / peak * facts.number(&["drive", "most_share"])?;
        d.line(format!(
            "Bstage {} {} I={}*(time<{} ? 1 : 0)*min({}*{}*{}/(max(v({})-v({}),{})+{}),{})",
            back, into, live, g(off, 9), g(2.0 * watts, 6), angle, angle, into, back, general(least), general(drop), g(most, 6)
        ));
    }
    if let Some((one_net, other, ohms, at)) = &run.broken {
        d.line(format!("Vbroken broken 0 {}", pieces(&[(0.0, 0.0), (*at, 0.0), (*at + facts.number(&["stations", "broken", "onset"])?, 1.0)])));
        d.switch("broken", "broken", node(one_net)?.as_str(), node(other)?.as_str(), "broken", *ohms);
    }
    // Both sides have to hang on the zero somehow.
    let float = facts.amount(&["mains", "float"])?;
    d.r("zero", "float", low(roles.link_return.as_str()).as_str(), "0", float);
    if run.earth {
        d.r("zero", "float2", low(roles.panel_return.as_str()).as_str(), "0", float);
    }
    Ok(d)
}

/// Python's `a or b` for a figure: b when a is zero.
fn or_else<F: Fn() -> Result<f64, String>>(a: f64, b: F) -> Result<f64, String> {
    if a != 0.0 { Ok(a) } else { b() }
}

/// The chip's pins that read the mains and the link: bench/circuit.json's `nets.reads`, in its order.
pub fn read_pins(facts: &Facts) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    match facts.fact(&["nets", "reads"])? {
        json::Json::Object(fields) => {
            for (_, pin) in fields {
                out.push(crate::facts::text(pin)?);
            }
        }
        _ => return Err(String::from("nets.reads is no table")),
    }
    Ok(out)
}

/// Python's `sorted` of texts: by their characters' codes.
pub fn sort_texts(items: &mut Vec<String>) {
    let mut k = 1;
    while k < items.len() {
        let mut j = k;
        while j > 0 && items[j - 1].as_bytes() > items[j].as_bytes() {
            items.swap(j - 1, j);
            j -= 1;
        }
        k += 1;
    }
}
