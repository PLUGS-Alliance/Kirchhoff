//! What the stations need of the device file, read once. Each station gets SI floats for its simulator from here, and the
//! control code gets its whole numbers.

use crate::soc::{self, Booted};
use crate::rigs::{wants, Rig};
use control::{Bounds, Contacts, Hunt, Limits, Settings};
use device::amount::{read as read_amount, si};
use device::Device;
use json::Json;
use units::Quantity;

pub struct Tolerance {
    pub divider: f64,
    pub sense: f64,
    pub coil: f64,
    pub filter_coil: f64,
    pub capacitor: f64,
    pub clock: f64,
    pub offset: f64,
    pub drop: f64,
    /// How far apart the resting points of the two pins that read the mains can be, as a part of the supply's half.
    pub middle: f64,
    /// The least that a relay takes to close or to let go, as a part of the most that its sheet states.
    pub relay: f64,
    /// How much the time of one relay differs from one time to the next, in seconds.
    pub again: f64,
}

/// A relay at the mains. Times in seconds, and the most that its sheet states.
#[derive(Clone)]
pub struct Relay {
    pub part: String,
    /// The nets at its contact.
    pub nets: Vec<String>,
    pub close: f64,
    pub open: f64,
    pub contact: f64,
}

/// A single-phase induction motor in the house. Ohms, henries, and its load at the shaft.
#[derive(Clone, Copy)]
pub struct MotorPlan {
    pub stator: f64,
    pub rotor: f64,
    /// The stator's own inductance, the rotor's, and the one that they share.
    pub stator_henries: f64,
    pub rotor_henries: f64,
    pub shared: f64,
    pub pairs: f64,
    /// The speed at which the load is stated, in radians a second, the load there in newton metres, and the inertia.
    pub speed: f64,
    pub torque: f64,
    pub inertia: f64,
    /// The load goes with the speed to this power: 2 for a fan or a pump, 0 for a piston.
    pub law: f64,
    /// A second winding across the first, with a capacitor in series, if the motor runs with one.
    pub aux: Option<Winding>,
}

/// The second winding of a motor that runs with a capacitor: its resistance and its own inductance, its turns against those of
/// the main winding, and the capacitor in series with it.
#[derive(Clone, Copy)]
pub struct Winding {
    pub ohms: f64,
    pub leak: f64,
    pub turns: f64,
    pub farads: f64,
}

/// A fan or a pump behind a rectifier and its own drive. The drive takes the same power whatever the voltage on its capacitor,
/// until that falls under `least`, and starts again over `again`. `ohms` is what holds back the rectifier's current.
/// `start` is the share of the mains' peak that its capacitor holds when a case begins (the device file's
/// `house.drive_start`).
#[derive(Clone, Copy)]
pub struct DrivePlan {
    pub farads: f64,
    pub ohms: f64,
    pub watts: f64,
    pub least: f64,
    pub again: f64,
    pub start: f64,
}

/// What holds a surge at the outlet: the volts at which it passes 1 mA, and those at which it passes so many amperes.
#[derive(Clone, Copy)]
pub struct Surge {
    pub knee: f64,
    pub clamp: f64,
    pub amps: f64,
    pub farads: f64,
    /// How steeply its current goes up with the voltage: the exponent of the curve through 1 mA at the knee and `amps` at the clamp.
    pub steep: f64,
}

pub struct Rules {
    pub island: f64,
    pub far_time: f64,
    pub near_time: f64,
    pub least_voltage: f64,
    pub low_voltage: f64,
    pub high_voltage: f64,
    pub most_voltage: f64,
    pub low_frequency: f64,
    pub high_frequency: f64,
    pub wait: f64,
    pub quality: f64,
    pub reactive: f64,
    pub distortion: f64,
    pub nuisance: f64,
    /// Over this part of the nominal peak, the power has to end at once.
    pub jump: f64,
    /// The profile's own bands. The frequency's own window, inside the far one, and how long the frequency may stay between
    /// the two. The time from `high_voltage` on, and the far time for the frequency. Without them the file's own bands are
    /// these: no window between, and the near and far times.
    pub good_low_frequency: f64,
    pub good_high_frequency: f64,
    pub aside_time: f64,
    pub high_time: f64,
    pub frequency_time: f64,
    /// Where the profile pauses under `least_voltage`: how long it may pause there until it trips. From `high_voltage` on,
    /// `high_time` is the time until the trip, paused or not.
    pub sag_time: Option<f64>,
    /// How long it has to stay on, where the profile says so: under `low_voltage`, under the middle of the low band, aside,
    /// and under `least_voltage` while it pauses.
    pub low_stay: f64,
    pub least_stay: f64,
    pub aside_stay: f64,
    pub sag_stay: f64,
    /// The ends of the bands between the frequency's two windows in which the tables ask it to stay on for `aside_stay`.
    /// Without them, the far window's ends.
    pub stay_low_frequency: f64,
    pub stay_high_frequency: f64,
    /// What a person may touch at the blades of a plug, in volts, from `rules.touch_voltage`. The unplug test counts the time
    /// until the blades stay under it, and the guard takes a reading with no crossing at it or over it for no grid. Without the
    /// rule it is 0: nothing may stand there.
    pub touch: f64,
}

pub struct Plan {
    pub watts: f64,
    pub volts: f64,
    pub hertz: f64,
    /// How long the outlet may stand over each voltage in an outage, all its moments added up: volts and seconds.
    pub surges: Vec<(f64, f64)>,
    pub rules: Rules,
    pub switching: f64,
    pub phases: f64,
    pub coil_henries: f64,
    pub turns: f64,
    pub stage_share: f64,
    /// The current asked for, over the rated one.
    pub trim: f64,
    pub link_farads: f64,
    pub filter_henries: f64,
    pub filter_ohms: f64,
    pub out_farads: f64,
    pub bridge_ohms: f64,
    pub panel_open: f64,
    pub panel_amps: f64,
    pub panel_volts: f64,
    pub panel_bend: f64,
    pub panel_farads: f64,
    /// What is left of the reading of the panel's voltage after one period in which no switch is on.
    pub panel_fades: f64,
    pub mains_ohms: f64,
    pub mains_henries: f64,
    pub tick: f64,
    pub top: u32,
    /// One step of the converter, in volts of the mains, volts of the panel and amperes.
    pub line_step: f64,
    /// Where the two pins that read the mains rest with no voltage across them, in steps, and the same point in volts of
    /// the mains above the chip's ground.
    pub line_rest: f64,
    pub line_lift: f64,
    /// All the resistance from one line through its divider to the chip's ground.
    pub line_ohms: f64,
    pub link_step: f64,
    pub link_ohms: f64,
    pub panel_step: f64,
    /// How much lower than the panel's voltage the reading is, in volts of the panel.
    pub panel_lost: f64,
    pub current_step: f64,
    pub noise: f64,
    pub tolerance: Tolerance,
    /// The relays in the line and in the neutral, if they are there.
    pub relays: [Option<Relay>; 2],
    /// What holds a surge at the outlet, and at the link.
    pub surge: Option<Surge>,
    pub link_surge: Option<Surge>,
    /// The resistance that empties the filter's capacitors when the relays are open.
    pub bleed_ohms: f64,
    pub motor: Option<MotorPlan>,
    /// Three more kinds of motor for the house: the same motor with a flywheel, a fridge's compressor with its capacitor, and a fan
    /// behind its own drive.
    pub heavy: Option<MotorPlan>,
    pub fridge: Option<MotorPlan>,
    pub drive: Option<DrivePlan>,
    /// The most that the panel can give at each four hundredth of full light, in watts, and the voltage at which it does.
    pub bests: Vec<(f64, f64)>,
    /// The chip with its firmware, if the rig is to run that. Without it, the rig runs the control code as it's compiled
    /// for this computer.
    pub chip: Option<Booted>,
}

fn motor(device: &Device) -> Result<Option<MotorPlan>, String> {
    if !device.has("house.motor_stator") {
        return Ok(None);
    }
    let ohms = |name: &str| device.si(&format!("house.{}", name), Quantity::Resistance);
    let henries = |name: &str| device.si(&format!("house.{}", name), Quantity::Inductance);
    let shared = henries("motor_shared")?;
    let speed = device.count("house.motor_turns")? as f64 * 2.0 * 3.141592653589793 / 60.0;
    Ok(Some(MotorPlan {
        stator: ohms("motor_stator")?,
        rotor: ohms("motor_rotor")?,
        stator_henries: shared + henries("motor_stator_leak")?,
        rotor_henries: shared + henries("motor_rotor_leak")?,
        shared,
        pairs: device.count("house.motor_pole_pairs")? as f64,
        speed,
        torque: device.si("house.motor_shaft", Quantity::Power)? / speed,
        inertia: 2.0 * device.si("house.motor_energy", Quantity::Energy)? / (speed * speed),
        // A fan or a pump: its load goes with the square of the speed.
        law: 2.0,
        aux: None,
    }))
}

/// The house's motor with a flywheel, as on a saw: the same motor and load, holding `house.heavy_energy` at its speed.
fn heavy(device: &Device, motor: &Option<MotorPlan>) -> Result<Option<MotorPlan>, String> {
    let one = match motor {
        Some(one) => *one,
        None => return Ok(None),
    };
    if !device.has("house.heavy_energy") {
        return Ok(None);
    }
    let inertia = 2.0 * device.si("house.heavy_energy", Quantity::Energy)? / (one.speed * one.speed);
    Ok(Some(MotorPlan {
        stator: one.stator, rotor: one.rotor, stator_henries: one.stator_henries, rotor_henries: one.rotor_henries, shared: one.shared,
        pairs: one.pairs, speed: one.speed, torque: one.torque, inertia, law: one.law, aux: None,
    }))
}

/// A fridge's compressor: the windings of the house's motor, with a second winding and its capacitor that stay in while it runs.
/// It turns at its own speed, with its own load and rotor. A piston's load is much the same at any speed.
fn fridge(device: &Device, motor: &Option<MotorPlan>) -> Result<Option<MotorPlan>, String> {
    let one = match motor {
        Some(one) => *one,
        None => return Ok(None),
    };
    if !device.has("house.fridge_capacitor") {
        return Ok(None);
    }
    let speed = device.count("house.fridge_turns")? as f64 * 2.0 * 3.141592653589793 / 60.0;
    Ok(Some(MotorPlan {
        stator: one.stator, rotor: one.rotor, stator_henries: one.stator_henries, rotor_henries: one.rotor_henries, shared: one.shared,
        pairs: device.count("house.fridge_pole_pairs")? as f64,
        speed,
        torque: device.si("house.fridge_shaft", Quantity::Power)? / speed,
        inertia: 2.0 * device.si("house.fridge_energy", Quantity::Energy)? / (speed * speed),
        law: 0.0,
        aux: Some(Winding {
            ohms: device.si("house.fridge_aux", Quantity::Resistance)?,
            leak: device.si("house.fridge_aux_leak", Quantity::Inductance)?,
            turns: device.si("house.fridge_aux_turns", Quantity::Share)?,
            farads: device.si("house.fridge_capacitor", Quantity::Capacitance)?,
        }),
    }))
}

/// A fan or a pump behind a rectifier and its own drive.
fn drive(device: &Device) -> Result<Option<DrivePlan>, String> {
    if !device.has("house.drive_power") {
        return Ok(None);
    }
    let volts = |name: &str| device.si(&format!("house.{}", name), Quantity::Voltage);
    Ok(Some(DrivePlan {
        farads: device.si("house.drive_capacitor", Quantity::Capacitance)?,
        ohms: device.si("house.drive_ohms", Quantity::Resistance)?,
        watts: device.si("house.drive_power", Quantity::Power)?,
        least: volts("drive_least")?,
        again: volts("drive_again")?,
        start: device.si("house.drive_start", Quantity::Share)?,
    }))
}

/// The relays whose contacts stand in the two lines. A relay is a part whose type says how long it takes to operate.
fn relays(device: &Device) -> Result<[Option<Relay>; 2], String> {
    let (mut line, mut neutral) = (None, None);
    let returns = match mains_pins(device)? {
        Some((_, net)) => net,
        None => String::from("N"),
    };
    for (name, part) in device.fields("parts")? {
        let kind = match part.get("type") {
            Some(Json::Text(kind)) => kind.as_str(),
            _ => return Err(format!("the part {} has no type", name)),
        };
        let at = |figure: &str| format!("types.{}.model.{}", kind, figure);
        if !device.has(&at("operate")) {
            continue;
        }
        let mut nets = Vec::new();
        if let Some(Json::Object(pins)) = part.get("pins") {
            for (pin, net) in pins {
                if let (true, Json::Text(net)) = (pin.starts_with("C"), net) {
                    nets.push(net.clone());
                }
            }
        }
        let neutral_side = nets.contains(&returns);
        let relay = Relay {
            part: name.clone(), nets,
            close: device.si(&at("operate"), Quantity::Time)?,
            open: device.si(&at("release"), Quantity::Time)?,
            contact: device.si(&at("contact"), Quantity::Resistance)?,
        };
        let place = if neutral_side { &mut neutral } else { &mut line };
        if place.is_some() {
            return Err(format!("{} is a second relay in the same line, and the rig knows one in each", name));
        }
        *place = Some(relay);
    }
    Ok([line, neutral])
}

/// The nets at the line's and the neutral's pin of a terminal, the mains' or an outlet's.
pub fn terminal(part: &Json) -> Option<(String, String)> {
    let pins = part.get("pins")?;
    match (pins.get("L"), pins.get("N")) {
        (Some(Json::Text(line)), Some(Json::Text(neutral))) => Some((line.clone(), neutral.clone())),
        _ => None,
    }
}

/// The nets at the two pins of the mains' terminal.
pub fn mains_pins(device: &Device) -> Result<Option<(String, String)>, String> {
    for (_, part) in device.fields("parts")? {
        if let (Some("mains-terminal" | "mains-header"), Some(found)) = (part.get("type").and_then(word), terminal(part)) {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

fn word(value: &Json) -> Option<&str> {
    match value {
        Json::Text(text) => Some(text.as_str()),
        _ => None,
    }
}

/// The nets of a part's two pins, if it has just two and both are wired.
fn ends(part: &Json) -> Option<(String, String)> {
    match part.get("pins") {
        Some(Json::Object(pins)) if pins.len() == 2 => match (&pins[0].1, &pins[1].1) {
            (Json::Text(one), Json::Text(other)) => Some((one.clone(), other.clone())),
            _ => None,
        },
        _ => None,
    }
}

/// The resistance of a chain of resistors from one net to another, through nets that the device file calls divided.
pub fn chain(device: &Device, from: &str, to: &str) -> Result<Option<f64>, String> {
    let mut between: Vec<String> = Vec::new();
    for net in device.list("nets")? {
        if let (Some(Json::Text(name)), Some(Json::Text(kind))) = (net.get("name"), net.get("kind")) {
            if kind.as_str() == "divided" {
                between.push(name.clone());
            }
        }
    }
    let (mut here, mut sum, mut used) = (String::from(from), 0.0, Vec::new());
    while here.as_str() != to {
        let mut next = None;
        for (name, part) in device.fields("parts")? {
            if part.get("ohms").is_none() || used.contains(name) {
                continue;
            }
            if let Some((one, other)) = ends(part) {
                let far = if one == here { other } else if other == here { one } else { continue };
                if far.as_str() == to || between.contains(&far) {
                    next = Some((name.clone(), far));
                }
            }
        }
        match next {
            Some((name, far)) => {
                sum += si(read_amount(device.text(&format!("parts.{}.ohms", name))?, Quantity::Resistance)?, Quantity::Resistance);
                used.push(name);
                here = far;
            }
            None => return Ok(None),
        }
    }
    Ok(Some(sum))
}

/// The part that holds a surge, if its type says how: the one at the mains' return, or else the one at the link.
fn surge(device: &Device, outlet: bool) -> Result<Option<Surge>, String> {
    let returns = match mains_pins(device)? {
        Some((_, net)) => net,
        None => String::from("N"),
    };
    for (_, part) in device.fields("parts")? {
        let kind = match part.get("type") {
            Some(Json::Text(kind)) => kind.as_str(),
            _ => continue,
        };
        let here = match ends(part) {
            Some((one, other)) => (one == returns || other == returns) == outlet,
            None => false,
        };
        let at = |figure: &str| format!("types.{}.model.{}", kind, figure);
        if here && device.has(&at("knee")) && device.has(&at("clamp_amps")) {
            // A catalogue can give the least, the nominal and the greatest.
            let knee = if device.has(&at("knee.nominal")) { at("knee.nominal") } else { at("knee") };
            let knee = device.si(&knee, Quantity::Voltage)?;
            let clamp = device.si(&at("clamp"), Quantity::Voltage)?;
            let amps = device.si(&at("clamp_amps"), Quantity::Current)?;
            return Ok(Some(Surge {
                knee,
                clamp,
                amps,
                farads: if device.has(&at("farads")) { device.si(&at("farads"), Quantity::Capacitance)? } else { 0.0 },
                steep: (amps / 0.001).ln() / (clamp / knee).ln(),
            }));
        }
    }
    Ok(None)
}

impl Plan {
    /// What the panel gives at so many volts, in amperes, with this part of full light. Its current goes with the light, and
    /// the voltage at which it gives nothing goes with the light's logarithm.
    pub fn panel_gives(&self, volts: f64, sun: f64) -> f64 {
        let amps = self.panel_amps * (sun - ((volts - self.panel_open) / self.panel_bend).exp());
        if amps < 0.0 { 0.0 } else { amps }
    }

    /// The voltage at which the panel gives most in this light, and how many watts.
    fn search(&self, sun: f64) -> (f64, f64) {
        let (mut low, mut high) = (1.0, self.panel_open);
        for _ in 0..60 {
            let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
            if a * self.panel_gives(a, sun) < b * self.panel_gives(b, sun) { low = a; } else { high = b; }
        }
        (low, low * self.panel_gives(low, sun))
    }

    /// The same from the table, which is quick. Gives the watts and the volts.
    pub fn best(&self, sun: f64) -> (f64, f64) {
        let at = if sun < 0.0 { 0.0 } else if sun > 1.0 { 400.0 } else { sun * 400.0 };
        let k = if at >= 399.0 { 399 } else { at as usize };
        let part = at - k as f64;
        let (one, other) = (self.bests[k], self.bests[k + 1]);
        (one.0 + part * (other.0 - one.0), one.1 + part * (other.1 - one.1))
    }

    /// What the stage takes from the panel to send this part of the rated power.
    pub fn draws(&self, power: f64) -> f64 {
        self.watts * self.trim * power / self.stage_share
    }

    /// The light in which the panel can give just enough for this part of the rated power, or full light.
    pub fn sun_for(&self, power: f64) -> f64 {
        let wants = self.draws(power);
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..40 {
            let middle = 0.5 * (low + high);
            if self.best(middle).0 < wants { low = middle; } else { high = middle; }
        }
        high
    }

    /// The length of one period of the switches.
    pub fn period(&self) -> f64 {
        1.0 / self.switching
    }
}

/// The resistance across the filter's capacitors, behind the relays.
fn bleed(device: &Device, relays: &[Option<Relay>; 2]) -> Result<f64, String> {
    let returns = mains_pins(device)?;
    let inner = |relay: &Relay| -> String {
        let outer = |net: &String| match &returns {
            Some((line, neutral)) => net == line || net == neutral,
            None => false,
        };
        // The fuse stands between the terminal and the line's contact, so the last of the two nets is the inner one.
        match relay.nets.iter().rev().find(|net: &&String| !outer(*net)) {
            Some(net) => net.clone(),
            None => String::new(),
        }
    };
    if let (Some(one), Some(other)) = (&relays[0], &relays[1]) {
        if let Some(ohms) = chain(device, &inner(one), &inner(other))? {
            return Ok(ohms);
        }
    }
    Ok(1.0e9)
}

pub fn read(device: &Device) -> Result<Plan, String> {
    wants(device, Rig::FlybackBridge)?;
    let contacts = relays(device)?;
    let share = |path: &str| device.si(path, Quantity::Share);
    let volts = |path: &str| device.si(path, Quantity::Voltage);
    let amps = |path: &str| device.si(path, Quantity::Current);
    let ohms = |path: &str| device.si(path, Quantity::Resistance);
    let henries = |path: &str| device.si(path, Quantity::Inductance);
    let farads = |path: &str| device.si(path, Quantity::Capacitance);
    let seconds = |path: &str| device.si(path, Quantity::Time);
    let hertz = |path: &str| device.si(path, Quantity::Frequency);
    let count = |path: &str| device.si(path, Quantity::Count);
    let phases = count("stage.phases")?;
    if phases != 1.0 && phases != 2.0 {
        return Err(format!("the rig {} has one or two flyback stages, and {} has {}", Rig::FlybackBridge.name(), device.text("name")?, phases));
    }
    let step = volts("sense.reference")? / count("sense.levels")?;
    let (line_top, line_bottom) = (ohms("sense.line_top")?, ohms("sense.line_bottom")?);
    // Without this figure the dividers rest at the chip's ground, as they do when nothing joins them to the supply.
    let middle = if device.has("sense.line_middle") { volts("sense.line_middle")? } else { 0.0 };
    // A design that does not read its link has no divider there, and the program reads nothing.
    let reads_link = device.has("sense.link_top");
    let (link_top, link_bottom) = if reads_link { (ohms("sense.link_top")?, ohms("sense.link_bottom")?) } else { (1.0e12, 1.0) };
    let (panel_top, panel_bottom) = (ohms("sense.panel_top")?, ohms("sense.panel_bottom")?);
    // The winding shows the panel's voltage by its turns, less what its diode keeps.
    let ratio = count("stage.primary")? / count("sense.panel_turns")?;
    let (open, best) = (volts("panel.open_voltage")?, volts("panel.best_voltage")?);
    let (short, best_amps) = (amps("panel.short_current")?, amps("panel.best_current")?);
    let peak = 1.4142135623730951 * volts("rating.voltage")?;
    let mut surges = Vec::new();
    for name in ["first", "second", "third", "fourth"] {
        let over = format!("rules.surge_{}_voltage", name);
        if device.has(&over) {
            surges.push((share(&over)? * peak, seconds(&format!("rules.surge_{}_time", name))?));
        }
    }
    let mut plan = Plan {
        watts: device.si("rating.power", Quantity::Power)?,
        volts: volts("rating.voltage")?,
        hertz: hertz("rating.frequency")?,
        surges,
        rules: Rules {
            island: seconds("rules.island")?,
            far_time: seconds("rules.far_time")?,
            near_time: seconds("rules.near_time")?,
            least_voltage: share("rules.least_voltage")?,
            low_voltage: share("rules.low_voltage")?,
            high_voltage: share("rules.high_voltage")?,
            most_voltage: share("rules.most_voltage")?,
            low_frequency: hertz("rules.low_frequency")?,
            high_frequency: hertz("rules.high_frequency")?,
            wait: seconds("rules.wait")?,
            quality: share("rules.quality")?,
            reactive: share("rules.reactive_sweep")?,
            distortion: share("rules.distortion")?,
            nuisance: share("rules.nuisance")?,
            jump: if device.has("rules.jump_voltage") { share("rules.jump_voltage")? } else { 1.37 },
            good_low_frequency: if device.has("rules.good_low_frequency") { hertz("rules.good_low_frequency")? } else { hertz("rules.low_frequency")? },
            good_high_frequency: if device.has("rules.good_high_frequency") { hertz("rules.good_high_frequency")? } else { hertz("rules.high_frequency")? },
            aside_time: if device.has("rules.aside_time") { seconds("rules.aside_time")? } else { 0.0 },
            high_time: if device.has("rules.high_time") { seconds("rules.high_time")? } else { seconds("rules.near_time")? },
            frequency_time: if device.has("rules.frequency_time") { seconds("rules.frequency_time")? } else { seconds("rules.far_time")? },
            sag_time: if device.has("rules.sag_time") { Some(seconds("rules.sag_time")?) } else { None },
            low_stay: if device.has("rules.low_stay") { seconds("rules.low_stay")? } else { 0.0 },
            least_stay: if device.has("rules.least_stay") { seconds("rules.least_stay")? } else { 0.0 },
            aside_stay: if device.has("rules.aside_stay") { seconds("rules.aside_stay")? } else { 0.0 },
            sag_stay: if device.has("rules.sag_stay") { seconds("rules.sag_stay")? } else { 0.0 },
            stay_low_frequency: if device.has("rules.stay_low_frequency") { hertz("rules.stay_low_frequency")? } else { hertz("rules.low_frequency")? },
            stay_high_frequency: if device.has("rules.stay_high_frequency") { hertz("rules.stay_high_frequency")? } else { hertz("rules.high_frequency")? },
            touch: if device.has("rules.touch_voltage") { device.si("rules.touch_voltage", Quantity::Voltage)? } else { 0.0 },
        },
        switching: hertz("stage.switching")?,
        phases,
        coil_henries: henries("stage.magnetising")?,
        turns: count("stage.secondary")? / count("stage.primary")?,
        stage_share: share("stage.share")?,
        trim: share("control.trim")?,
        link_farads: farads("stage.link")?,
        filter_henries: henries("filter.coil")? + henries("filter.choke_leak")?,
        filter_ohms: ohms("filter.resistance")?,
        out_farads: farads("filter.capacitor")?,
        bridge_ohms: ohms("filter.bridge_resistance")?,
        panel_open: open,
        panel_amps: short,
        panel_volts: best,
        // The bend is where the panel's curve passes through its best point.
        panel_bend: (open - best) / -(1.0 - best_amps / short).ln(),
        panel_farads: farads("panel.store")?,
        panel_fades: if device.has("sense.panel_hold") { (-1.0 / hertz("stage.switching")? / seconds("sense.panel_hold")?).exp() } else { 1.0 },
        mains_ohms: ohms("mains.resistance")?,
        mains_henries: henries("mains.inductance")?,
        tick: seconds("control.tick")?,
        top: device.count("control.timer")? as u32,
        line_step: step * (line_top + line_bottom) / line_bottom,
        line_rest: middle * line_top / (line_top + line_bottom) / step,
        line_lift: middle,
        line_ohms: line_top + line_bottom,
        link_step: step * (link_top + link_bottom) / link_bottom,
        link_ohms: link_top + link_bottom,
        panel_step: step * (panel_top + panel_bottom) / panel_bottom * ratio,
        panel_lost: volts("sense.panel_drop")? * ratio,
        current_step: step / (count("sense.gain")? * ohms("sense.shunt")?),
        noise: count("sense.noise")?,
        tolerance: Tolerance {
            divider: share("tolerance.divider")?,
            sense: share("tolerance.sense")?,
            coil: share("tolerance.coil")?,
            filter_coil: share("tolerance.filter_coil")?,
            capacitor: share("tolerance.capacitor")?,
            clock: share("tolerance.clock")?,
            offset: count("tolerance.offset")?,
            drop: share("tolerance.drop")?,
            middle: if middle > 0.0 { share("tolerance.middle")? } else { 0.0 },
            relay: if device.has("tolerance.relay") { share("tolerance.relay")? } else { 1.0 },
            again: if device.has("tolerance.relay_again") { device.si("tolerance.relay_again", Quantity::Time)? } else { 0.0 },
        },
        bleed_ohms: bleed(device, &contacts)?,
        motor: motor(device)?,
        heavy: heavy(device, &motor(device)?)?,
        fridge: fridge(device, &motor(device)?)?,
        drive: drive(device)?,
        bests: Vec::new(),
        relays: contacts,
        surge: surge(device, true)?,
        link_surge: surge(device, false)?,
        chip: None,
    };
    for k in 0..401 {
        let (volts, watts) = plan.search(k as f64 / 400.0);
        plan.bests.push((watts, volts));
    }
    Ok(plan)
}

/// The control code's own whole numbers.
/// The plan, with the chip that runs the program in this folder, if there is one.
pub fn read_with(device: &Device, firmware: &str) -> Result<Plan, String> {
    let mut plan = read(device)?;
    if firmware.len() > 0 {
        let booted = soc::load(device, &plan, firmware)?;
        plan.chip = Some(booted);
    }
    Ok(plan)
}

pub fn settings(device: &Device, plan: &Plan) -> Result<Settings, String> {
    let nanoseconds = |path: &str| -> Result<u32, String> { Ok(device.get(path, Quantity::Time)? as u32) };
    let share = |path: &str| -> Result<f64, String> { device.si(path, Quantity::Share) };
    let count = |path: &str| -> Result<u32, String> { Ok(device.count(path)? as u32) };
    // With no relay in either line there is nothing to check and nothing to wait for.
    let panel_steps = |path: &str| -> Result<u32, String> {
        let scale = plan.panel_step * plan.panel_volts / (plan.panel_volts - plan.panel_lost);
        Ok((device.si(path, Quantity::Voltage)? / scale + 0.5) as u32)
    };
    // With the keys for it left out, the program holds its current and looks for nothing.
    let hunt = if device.has("control.track_width") {
        Hunt {
            gain: 65536 / panel_steps("control.track_width")?,
            time: count("control.track_time")?,
            step: panel_steps("control.track_step")?,
            window: count("control.track_window")?,
            first: panel_steps("panel.best_voltage")?,
            least: panel_steps("control.track_least")?,
            most: panel_steps("control.track_most")?,
            slack: panel_steps("control.track_slack")?,
            fold: 65536 / panel_steps("control.track_fold")?,
        }
    } else {
        Hunt { gain: 0, time: 0, step: 0, window: 0, first: 0, least: 0, most: 0, slack: 0, fold: 0 }
    };
    let mut bounds = Bounds { mains: 4096, link: 4096, ticks: 0, top: 4096 };
    if device.has("control.jump_voltage") {
        let peak = share("control.jump_voltage")? * plan.volts * 1.4142135623730951;
        bounds.mains = (peak / plan.line_step) as u32;
        bounds.ticks = count("control.jump_ticks")?;
        if device.has("sense.link_top") {
            bounds.link = (peak / plan.link_step) as u32;
        }
    }
    if device.has("control.pause_voltage") {
        let peak = share("control.pause_voltage")? * plan.volts * 1.4142135623730951;
        bounds.top = (peak / plan.line_step) as u32;
    }
    let ramp = if device.has("control.ramp") { (device.si("control.ramp", Quantity::Time)? * 2.0 * plan.hertz + 0.5) as u32 } else { 0 };
    let fitted = plan.relays.iter().any(|one| one.is_some());
    let ticks = |path: &str| -> Result<u32, String> { Ok((device.si(path, Quantity::Time)? / plan.tick + 0.5) as u32) };
    // The part's own figures, and some time more.
    let (mut slowest, mut stays) = (0.0, 0.0);
    for one in &plan.relays {
        if let Some(relay) = one {
            if relay.close > slowest { slowest = relay.close; }
            if relay.open > stays { stays = relay.open; }
        }
    }
    let after = |path: &str, most: f64| -> Result<u32, String> { Ok(((device.si(path, Quantity::Time)? + most) / plan.tick + 0.5) as u32) };
    let contacts = if fitted && device.has("sense.link_top") {
        Contacts {
            check: ticks("control.weld_check")?,
            volts: (device.si("control.weld_volts", Quantity::Voltage)? / plan.link_step) as u32,
            close: after("control.relay_close", slowest)?,
            open: after("control.relay_open", stays)?,
            // The middle of what such a relay can take.
            usual: (slowest * 0.5 * (1.0 + plan.tolerance.relay) * 1.0e9) as u32,
            moved: (2.0 * device.si("control.relay_moved", Quantity::Voltage)? / plan.line_step) as u32,
        }
    } else {
        Contacts { check: 0, volts: 0, close: 0, open: 0, usual: 0, moved: 0 }
    };
    Ok(Settings {
        contacts,
        bounds,
        hunt,
        ramp,
        limits: limits(device, plan)?,
        tick: nanoseconds("control.tick")?,
        blank: nanoseconds("control.blank")?,
        late: nanoseconds("control.late")?,
        rest: nanoseconds("control.rest")?,
        push: (share("control.push")? * 1.0e6) as u32,
        swap: count("control.swap")?,
        gain: (share("control.gain")? * 1.0e3) as u32,
        most_push: (share("control.most_push")? * 1.0e6) as u32,
        follow: count("control.follow")?,
        mean: if device.has("control.mean") {
            let n = count("control.mean")?;
            if n % 2 == 1 { return Err("control.mean is an odd number of half-cycles: a mean needs whole cycles".to_string()); }
            n
        } else {
            0
        },
        calm: if device.has("control.calm") { count("control.calm")? / 2 } else { 0 },
        free: if device.has("control.lean_free") { (share("control.lean_free")? * 4096.0) as u32 } else { 0 },
        try_free: if device.has("control.try_free") { (share("control.try_free")? * 4096.0) as u32 } else { 4096 },
        try_cut: if device.has("control.try_cut") { (share("control.try_cut")? * 65536.0) as u32 } else { 0 },
        try_for: if device.has("control.try_for") { count("control.try_for")? } else { 0 },
        try_rest: if device.has("control.try_rest") { count("control.try_rest")? } else { 0 },
        drift: if device.has("control.drift") { (device.si("control.drift", Quantity::Time)? * 1e9 + 0.5) as u32 } else { 0 },
        grows: if device.has("control.grows") { (device.si("control.grows", Quantity::Time)? * 1e9 + 0.5) as u32 } else { 0 },
        ask_cut: if device.has("control.ask_cut") { (share("control.ask_cut")? * 65536.0 + 0.5) as u32 } else { 0 },
        ask_for: if device.has("control.ask_for") { count("control.ask_for")? } else { 0 },
        ask_rest: if device.has("control.ask_rest") { count("control.ask_rest")? } else { 0 },
        lean: if device.has("control.lean") { (share("control.lean")? * 16.0) as u32 } else { 0 },
        drive: (1.4142135623730951 * plan.watts * share("control.trim")? / plan.line_step * 1000.0) as u32,
        most_current: (device.si("control.most_current", Quantity::Current)? * 1000.0) as u32,
        line_step: (plan.line_step * 1.0e6) as u32,
        // The scale is right at the panel's best voltage, where it matters most.
        panel_least: (0.4 * plan.panel_volts / plan.panel_step) as u32,
        panel_open: (plan.panel_open / plan.panel_step) as u32,
        panel_step: (plan.panel_step * plan.panel_volts / (plan.panel_volts - plan.panel_lost) * 1.0e6) as u32,
        current_step: (plan.current_step * 1.0e6) as u32,
        stage: (2.0 * plan.coil_henries * plan.switching / (plan.phases * plan.stage_share) * 1000.0) as u32,
        top: plan.top,
        most_duty: (share("control.most_on")? * plan.top as f64) as u32,
    })
}

/// The trip guard's window and counts. A profile that names no window of its own for the frequency has none between, and one
/// that names no pause doesn't pause.
pub fn limits(device: &Device, plan: &Plan) -> Result<Limits, String> {
    let count = |path: &str| -> Result<u32, String> { Ok(device.count(path)? as u32) };
    let cycle = |path: &str| -> Result<u32, String> { Ok((1.0e9 / device.si(path, Quantity::Frequency)?) as u32) };
    let square = |path: &str| -> Result<u32, String> {
        let steps = device.si(path, Quantity::Share)? * plan.volts / plan.line_step;
        Ok((steps * steps) as u32)
    };
    let small = |path: &str| -> Result<u16, String> {
        let n = count(path)?;
        if n > 65535 { Err(format!("{} is more readings than the guard counts", path)) } else { Ok(n as u16) }
    };
    let shortest = cycle("control.high_frequency")?;
    let longest = cycle("control.low_frequency")?;
    let near = small("control.near")?;
    let swells = device.has("control.swell");
    // What may stand on the blades of a plug, from the rules, as a mean square in the converter's steps. With no crossing of
    // zero, a reading at it or over it isn't the grid. Without a touch limit it is 0, so each half-cycle with no crossing is far out.
    let touch = {
        let steps = plan.rules.touch / plan.line_step;
        (steps * steps) as u32
    };
    Ok(Limits {
        shortest,
        longest,
        quick: if device.has("control.good_high_frequency") { cycle("control.good_high_frequency")? } else { shortest },
        slow: if device.has("control.good_low_frequency") { cycle("control.good_low_frequency")? } else { longest },
        least: square("control.least_voltage")?,
        low: square("control.low_voltage")?,
        high: square("control.high_voltage")?,
        most: square("control.most_voltage")?,
        far: small("control.far")?,
        near,
        above: if swells { small("control.swell")? } else if device.has("control.above") { small("control.above")? } else { near },
        aside: if device.has("control.aside") { small("control.aside")? } else { 0 },
        sag: if device.has("control.sag") { small("control.sag")? } else { 0 },
        sags: device.has("control.sag"),
        swells,
        wait: count("control.wait")?,
        touch,
    })
}
