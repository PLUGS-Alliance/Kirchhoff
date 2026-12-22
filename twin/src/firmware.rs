//! The firmware station: the real program for the chip, run on the chip's model, in the rig.

use crate::findings::{most, note};
use crate::plan::{self, Plan};
use crate::rig::{self, Begins, Event, PinRow, AS_DESIGNED, PIN_NETS};
use crate::profile;
use crate::soc::{self, Booted, Joined, Pins, Start};
use crate::trip::save;
use device::amount::{read, round, si};
use crate::program::{above_heat, board, pin_of, read_net};
use device::Device;
use json::Json;
use control::{Settings, Step};
use crate::verdict::numbered;
use std::sync::Arc;
use std::thread;
use units::Quantity;

/// The second converter's channel at a pin, from ST's pin data.
fn channel(net: &str, pin: (usize, u32)) -> Result<u32, String> {
    match pin {
        (0, 0) => Ok(1),
        (0, 4) => Ok(17),
        (0, 5) => Ok(13),
        (0, 6) => Ok(3),
        (0, 7) => Ok(4),
        _ => Err(format!("the second converter can't read the net {}", net)),
    }
}

/// The steps of the converter for the thermistor at so many ohms, below its resistor to the supply.
fn steps_at(device: &Device, ohms: f64) -> Result<u32, String> {
    let above = above_heat(device)?;
    Ok((4096.0 * ohms / (ohms + above)) as u32)
}

/// Writes what the firmware takes from the device file, as Rust: the pins, the clocks and the control code's numbers.
pub fn settings(device: &Device, out: &str) -> Result<bool, String> {
    if profile::index(device)? != 0 {
        return Err(String::from("the firmware carries every profile: write its settings from the device file without one"));
    }
    let plan = plan::read(device)?;
    let set = plan::settings(device, &plan)?;
    let hertz = device.si("chip.clock", Quantity::Frequency)?;
    let crystal = device.si("chip.crystal", Quantity::Frequency)?;
    let mut text = String::from("//! Written by the twin, from the device file. Don't edit it.\n\nuse crate::guard::Limits;\nuse crate::jump::Bounds;\nuse crate::relay::Contacts;\nuse crate::track::Hunt;\nuse crate::wave::Settings;\n\n");
    text.push_str("#[derive(Clone, Copy)]\npub struct Pin {\n    pub port: usize,\n    pub number: u32,\n}\n\n");
    let on = board(device)?;
    for (name, (port, number)) in [
        ("FIRST", on.switches[0]), ("SECOND", on.switches[1]), ("DISABLE", on.stop), ("A_HIGH", on.legs[0]), ("A_LOW", on.legs[1]),
        ("B_HIGH", on.legs[2]), ("B_LOW", on.legs[3]), ("RELAY_LINE", on.relays[0]), ("RELAY_NEUTRAL", on.relays[1]), ("LAMP", on.lamp),
    ] {
        text.push_str(&format!("pub const {}: Pin = Pin {{ port: {}, number: {} }};\n", name, port, number));
    }
    if pin_of(device, read_net(device, "current")?)? != (0, 1) {
        return Err(String::from("the firmware needs the current at PA1, where the amplifier is"));
    }
    for (name, what) in [("CHANNEL_LINE", "line"), ("CHANNEL_NEUTRAL", "neutral"), ("CHANNEL_PANEL", "panel"), ("CHANNEL_LINK", "link"), ("CHANNEL_HEAT", "heat")] {
        let net = read_net(device, what)?;
        text.push_str(&format!("pub const {}: u32 = {};\n", name, channel(net, pin_of(device, net)?)?));
    }
    // Inside the first converter, the amplifier's output is channel 13.
    text.push_str("pub const CHANNEL_CURRENT: u32 = 13;\n");

    // The loop multiplies half the crystal's clock, and halves what comes out.
    let times = (hertz * 2.0 / (crystal / 2.0) + 0.5) as u32;
    if crystal / 2.0 * times as f64 / 2.0 != hertz {
        return Err(String::from("the clock's loop can't make that clock from this crystal"));
    }
    let tick = (device.si("control.tick", Quantity::Time)? * hertz + 0.5) as u32;
    let half_cycles = device.count("chip.sampling")?;
    let code = match [5, 13, 25, 49, 95, 185, 495, 1281].iter().position(|one| *one == half_cycles) {
        Some(code) => code,
        None => return Err(format!("the converter can't sample for {} half-cycles", half_cycles)),
    };
    for (name, value) in [
        ("LOOP_DIVIDE", 2),
        ("LOOP_TIMES", times),
        ("FLASH_WAITS", (hertz / device.si("chip.flash_step", Quantity::Frequency)? - 0.001) as u32),
        ("CYCLES_IN_MICROSECOND", (hertz / 1.0e6) as u32),
        ("TOP", set.top),
        ("TICK_CYCLES", tick),
        ("TICKS_LEAST", (hertz / 1000.0) as u32 / tick / 2),
        ("SAMPLING", code as u32),
        ("DOG_BEATS", device.count("chip.watchdog")? as u32),
        ("HOT_STEPS", steps_at(device, device.si("control.hot", Quantity::Resistance)?)?),
        ("LOOSE_STEPS", steps_at(device, device.si("control.loose", Quantity::Resistance)?)?),
    ] {
        text.push_str(&format!("pub const {}: u32 = {};\n", name, value));
    }
    // Each profile's window, in the order of the device file's list. The first start picks one of them, and the firmware
    // keeps it for good.
    let names = profile::names(device)?;
    text.push_str(&format!("\n/// The settings profiles: {}.\npub const PROFILES: [Limits; {}] = [\n", names.join(", "), names.len()));
    for name in &names {
        let other = profile::named(device, name)?;
        let limits = plan::limits(&other, &plan::read(&other)?)?;
        text.push_str(&format!("    {},\n", limits_text(&limits, "    ")));
    }
    text.push_str("];\n");
    text.push_str(&format!("\npub const SETTINGS: Settings = Settings {{\n    limits: {},\n    contacts: Contacts {{\n", limits_text(&set.limits, "    ")));
    let c = &set.contacts;
    for (name, value) in [("check", c.check), ("volts", c.volts), ("close", c.close), ("open", c.open), ("usual", c.usual), ("moved", c.moved)] {
        text.push_str(&format!("        {}: {},\n", name, value));
    }
    text.push_str("    },\n    bounds: Bounds {\n");
    let b = &set.bounds;
    for (name, value) in [("mains", b.mains), ("link", b.link), ("ticks", b.ticks), ("top", b.top)] {
        text.push_str(&format!("        {}: {},\n", name, value));
    }
    text.push_str("    },\n    hunt: Hunt {\n");
    let h = &set.hunt;
    for (name, value) in [
        ("gain", h.gain), ("time", h.time), ("step", h.step), ("window", h.window), ("first", h.first), ("least", h.least),
        ("most", h.most), ("slack", h.slack), ("fold", h.fold),
    ] {
        text.push_str(&format!("        {}: {},\n", name, value));
    }
    text.push_str("    },\n");
    for (name, value) in [
        ("ramp", set.ramp), ("tick", set.tick), ("blank", set.blank), ("late", set.late), ("rest", set.rest), ("push", set.push), ("swap", set.swap),
        ("gain", set.gain), ("most_push", set.most_push), ("follow", set.follow), ("mean", set.mean), ("calm", set.calm), ("free", set.free), ("lean", set.lean), ("try_free", set.try_free), ("try_cut", set.try_cut), ("try_for", set.try_for), ("try_rest", set.try_rest),
        ("drift", set.drift), ("ask_cut", set.ask_cut), ("ask_for", set.ask_for), ("ask_rest", set.ask_rest), ("grows", set.grows), ("drive", set.drive), ("most_current", set.most_current),
        ("line_step", set.line_step), ("panel_least", set.panel_least), ("panel_open", set.panel_open), ("panel_step", set.panel_step), ("current_step", set.current_step), ("stage", set.stage),
        ("top", set.top), ("most_duty", set.most_duty),
    ] {
        text.push_str(&format!("    {}: {},\n", name, value));
    }
    text.push_str("};\n");
    save(out, "settings.rs", &text)?;
    Ok(true)
}

/// One profile's window as Rust, its lines set in by so much.
fn limits_text(l: &control::Limits, by: &str) -> String {
    let mut text = String::from("Limits {\n");
    for (name, value) in [
        ("shortest", l.shortest), ("longest", l.longest), ("quick", l.quick), ("slow", l.slow), ("least", l.least), ("low", l.low),
        ("high", l.high), ("most", l.most), ("far", l.far as u32), ("near", l.near as u32), ("above", l.above as u32),
        ("aside", l.aside as u32), ("sag", l.sag as u32), ("wait", l.wait), ("touch", l.touch),
    ] {
        text.push_str(&format!("{}    {}: {},\n", by, name, value));
    }
    text.push_str(&format!("{}    sags: {},\n{}    swells: {},\n{}}}", by, l.sags, by, l.swells, by));
    text
}

/// Starts the chip from nothing and says what it does, for whoever works on the firmware.
pub fn boot(device: &Device, firmware: &str) -> Result<bool, String> {
    let plan = plan::read(device)?;
    let booted = soc::load(device, &plan, firmware)?;
    let chip = &booted.chip;
    say!(
        "{} ms: {} instructions, {} ticks at {} MHz, {} resets, the last tick {} us, hold {}", round(chip.seconds() * 1000.0, 2), chip.instructions,
        chip.ticks, round(chip.hertz() / 1.0e6, 1), chip.resets, round(chip.lasts(chip.last.done - chip.last.started) * 1.0e6, 2),
        chip.peek(booted.symbols.hold)
    );
    for note in &chip.notes {
        say!("  note: {}", note);
    }
    Ok(!chip.lost && chip.notes.is_empty())
}

/// The chip at good mains that nothing disturbs, without the circuit around it.
struct Quiet {
    joined: Joined,
    time: f64,
    round: f64,
    line: f64,
    /// The longest that a switch at the panel stayed on, in seconds, since something went wrong.
    held: f64,
}

/// How finely the mains move at the pins here, in seconds.
const FINE: f64 = 0.00001;

impl Quiet {
    fn new(plan: &Plan, set: &Settings, booted: &Booted, seed: u64) -> Quiet {
        Quiet {
            joined: Joined::new(booted, set, seed), time: 0.0, round: 2.0 * 3.14159265358979 * plan.hertz,
            line: plan.volts * 2.0f64.sqrt() / plan.line_step, held: 0.0,
        }
    }

    fn step(&mut self, plan: &Plan) {
        self.fine(plan, FINE);
    }

    fn fine(&mut self, plan: &Plan, long: f64) {
        // With its relays open, the chip's ground floats halfway between the lines. Closed, it lies on the lower one, and the
        // link has the mains' peak. The contacts move with the order here: how long they take is the rig's.
        let now = self.line * (self.round * self.time).sin();
        let closed = self.joined.chip.out().relays;
        let fed = closed[0] && closed[1] || plan.relays[0].is_none() && plan.relays[1].is_none();
        let lift = plan.line_lift / plan.line_step;
        let ground = if fed { if now < 0.0 { now } else { 0.0 } } else { 0.5 * now - lift };
        let panel = (plan.panel_volts - plan.panel_lost) / plan.panel_step;
        let link = if fed { self.line * plan.line_step / plan.link_step } else { 0.0 };
        self.joined.run(long, &Pins { line: now - ground + plan.line_rest, neutral: plan.line_rest - ground, current: 0.0, panel, link });
        self.time += long;
    }

    /// Five minutes of good mains have passed, as far as the program knows. It has seen a few cycles of them for real.
    fn waited(&mut self, plan: &Plan) {
        while self.time < 0.15 {
            self.step(plan);
        }
        while !self.joined.fresh {
            self.step(plan);
        }
        // At full power, with the panel at the aim.
        let ramp = self.joined.ramp();
        let aim = self.joined.aim();
        self.joined.begin(&Start { tripped: false, good: 0, step: Step::Feed, risen: ramp, aim, base: 65536, own: 8333333 });
    }

    /// Runs on until the drivers are on or off, or the time is up. Gives the time that it took.
    fn until(&mut self, plan: &Plan, run: bool, most: f64) -> Option<f64> {
        let start = self.time;
        let mut on = [0.0f64; 2];
        while self.time < start + most {
            // What a switch at the panel does shows only in fine steps.
            let close = !run && self.time < start + 0.02;
            let long = if close { 1.0e-7 } else { FINE };
            self.fine(plan, long);
            let gates = self.joined.chip.gates();
            for k in 0..2 {
                on[k] = if close && gates[k] { on[k] + long } else { 0.0 };
                if on[k] > self.held {
                    self.held = on[k];
                }
            }
            if self.joined.chip.out().run == run {
                return Some(self.time - start);
            }
        }
        None
    }

    /// Whether the drivers stay off for so long.
    fn stays_off(&mut self, plan: &Plan, long: f64) -> bool {
        self.until(plan, true, long).is_none()
    }
}

/// Somebody looks at the lamp for long enough to see two pauses, and counts the flashes between them.
fn flashes(quiet: &mut Quiet, plan: &Plan) -> usize {
    while quiet.time < 1.0 {
        quiet.step(plan);
    }
    let (from, mut lit, mut rises) = (quiet.time, quiet.joined.chip.out().lamp, Vec::new());
    while quiet.time < from + 11.0 {
        quiet.step(plan);
        let now = quiet.joined.chip.out().lamp;
        if now && !lit {
            rises.push(quiet.time);
        }
        lit = now;
    }
    let mut short = 100.0;
    for k in 1..rises.len() {
        if rises[k] - rises[k - 1] < short {
            short = rises[k] - rises[k - 1];
        }
    }
    let (mut count, mut counted) = (0, 0);
    let mut began = false;
    for k in 1..rises.len() {
        count += 1;
        if rises[k] - rises[k - 1] > 1.4 * short {
            if began {
                counted = count;
            }
            began = true;
            count = 0;
        }
    }
    counted
}

/// What a record of the settings profile holds in the one-time area, as the firmware writes it.
fn record(k: u32) -> [u32; 2] {
    [0x5A5A_0000 | k, !(0x5A5A_0000 | k)]
}

/// What may try to change the settings profile after the first start.
#[derive(Clone, Copy)]
enum Change {
    /// Another link at the header, or none, or two.
    Link([Option<bool>; 2]),
    /// A debugger at the header programs another profile's record.
    Debugger(u32),
    /// A fault in the program runs the flash's program step with another profile's record, or with zeros.
    Program(u32),
    Zeros,
    /// A fault in the program writes a word into the record without the program step.
    Stray(u32),
}

/// What goes wrong in the chip on purpose, while it feeds the wires.
#[derive(Clone, Copy)]
enum Harm {
    Hangs,
    CrystalStops,
    /// A bit of the flash flips, in the table of interrupts, where nothing that runs uses it.
    Spoiled,
    Hot(f64),
    /// Something in the program writes where a limit stands.
    Stray,
}

/// What came of one trial with something wrong in the chip.
struct Tried {
    /// How long until the drivers were off, or none if they stayed on for a second.
    took: Option<f64>,
    /// Until both relays' coils were off, and how much of that was after the drivers.
    coils: f64,
    after: f64,
    /// The longest that a switch at the panel stayed on.
    held: f64,
    /// Whether the drivers stay off for the next second, and whether a relay closes again in it.
    stays: bool,
    closed: bool,
}

/// One trial of a hundred with something wrong in the chip. None if the inverter didn't feed the wires when it came.
fn harmed(plan: &Plan, set: &Settings, booted: &Booted, harm: Harm, above: f64, setup: u32, k: u64) -> Option<Tried> {
    let mut quiet = Quiet::new(plan, set, booted, 100 + k);
    quiet.waited(plan);
    // At a hundred moments over a cycle of the mains, a beat of the kernel and a period of the switches.
    let when = 0.25 + k as f64 * 0.000171;
    while quiet.time < when {
        quiet.step(plan);
    }
    for _ in 0..(k * 37) % 100 {
        quiet.fine(plan, 1.0e-7);
    }
    if !quiet.joined.chip.out().run {
        return None;
    }
    match harm {
        Harm::Hangs => quiet.joined.chip.hang(),
        Harm::CrystalStops => quiet.joined.chip.crack(),
        Harm::Spoiled => quiet.joined.chip.spoil(chip::FLASH + 4 * (40 + (k as u32 % 10)), k as u32),
        Harm::Hot(ohms) => quiet.joined.heat(ohms, above),
        Harm::Stray => quiet.joined.chip.stray(setup + 4 * (k as u32 % 60), 0x7FFF_FFFF),
    }
    let start = quiet.time;
    let took = quiet.until(plan, false, 1.0);
    while quiet.time < start + 1.0 && (quiet.joined.chip.out().relays[0] || quiet.joined.chip.out().relays[1]) {
        quiet.step(plan);
    }
    let coils = quiet.time - start;
    // Whatever stops the drivers opens the relays too, and leaves nothing for the watchdog to do.
    let after = match took {
        Some(at) => quiet.time - start - at,
        None => 0.0,
    };
    let held = quiet.held;
    let stays = quiet.stays_off(plan, 1.0);
    let relays = quiet.joined.chip.out().relays;
    Some(Tried { took, coils, after, held, stays, closed: relays[0] || relays[1] })
}

/// The station for the firmware: what a real program has to do besides the trip, which is the next station's.
pub fn station(device: &Device, out: &str, firmware: &str) -> Result<bool, String> {
    let plan = Arc::new(plan::read(device)?);
    let set = plan::settings(device, &plan)?;
    let booted = Arc::new(soc::load(device, &plan, firmware)?);
    let mut faults = Vec::new();
    let mut rows = Vec::new();
    booted.start.judge(&booted, &mut faults);
    let start = booted.chip.seconds() - booted.chip.ticks as f64 * plan.tick;
    rows.push((String::from("ready_ms"), round(start * 1000.0, 2)));
    let clock = device.si("chip.clock", Quantity::Frequency)?;
    let off = booted.chip.hertz() / clock - 1.0;
    if off > 0.0001 || off < -0.0001 {
        faults.push(format!("the processor runs at {} MHz, and not at {} MHz", round(booted.chip.hertz() / 1.0e6, 1), round(clock / 1.0e6, 1)));
    }

    // The whole wait, with nothing left out: the drivers stay off until five minutes of good mains have passed. It's the longest single run
    // here and nothing below needs its end, so it goes beside the rest and is judged first all the same.
    let wait = plan.rules.wait;
    let long = {
        let (plan, booted) = (plan.clone(), booted.clone());
        thread::spawn(move || {
            let mut quiet = Quiet::new(&plan, &set, &booted, 11);
            let came = quiet.until(&plan, true, wait * 1.03);
            (came, quiet.joined.chip.apart(), quiet.joined.seen)
        })
    };
    let (mut first, mut first_rows) = (faults, rows);
    let mut faults = Vec::new();
    let mut rows = Vec::new();

    // Then the faults inside the chip. Each starts while the inverter feeds the wires.
    let above = above_heat(device)?;
    let hot = device.si("control.hot", Quantity::Resistance)?;
    let most_off = device.si("chip.off_in", Quantity::Time)?;
    // How long a switch may stay on until the transformer's core is full, at the voltage at which the panel gives most.
    let kind = device.text("parts.T1.type")?;
    let turns = device.si("stage.primary", Quantity::Count)?;
    let area = device.si(&format!("types.{}.model.area", kind), Quantity::Area)?;
    let bears = device.si(&format!("types.{}.model.most_flux", kind), Quantity::Field)? * turns * area / plan.panel_volts;
    let mut harms = Vec::new();
    for (name, harm, within) in [
        ("the program hangs", Harm::Hangs, most_off),
        ("the crystal stops", Harm::CrystalStops, most_off),
        ("a bit of the flash flips", Harm::Spoiled, 100.0 * most_off),
        ("the thermistor says 5 % over the limit", Harm::Hot(hot * 0.95), 10.0 * most_off),
        ("the thermistor comes off", Harm::Hot(1.0e9), 10.0 * most_off),
        ("something else in the program writes over a limit", Harm::Stray, most_off),
    ] {
        let mut longest: f64 = 0.0;
        let mut held: f64 = 0.0;
        // From the harm until both coils are off.
        let mut coils: f64 = 0.0;
        let mut after: f64 = 0.0;
        let hit = booted.symbols.setup;
        let (with, kit) = (plan.clone(), booted.clone());
        let tried = numbered(100, |one: &Option<Tried>| !matches!(one, Some(one) if one.took.is_some() && one.stays), move |k| harmed(&with, &set, &kit, harm, above, hit, k as u64));
        for one in tried {
            let Some(one) = one else {
                faults.push(format!("the inverter doesn't feed the wires, so nothing can be said of this: {}", name));
                break;
            };
            if one.coils > coils {
                coils = one.coils;
            }
            if one.after > after {
                after = one.after;
            }
            if one.held > held {
                held = one.held;
            }
            if one.closed {
                // Five minutes have to pass first.
                coils = 1.0;
            }
            match one.took {
                None => longest = 1.0,
                Some(at) => {
                    if at > longest {
                        longest = at;
                    }
                }
            }
            if one.took.is_none() || !one.stays {
                faults.push(format!("{}, and the drivers {}", name, if one.took.is_none() { "stay on" } else { "come back" }));
                break;
            }
        }
        if longest > within {
            faults.push(format!("{}, and the drivers are off only after {} ms, where the design allows {} ms", name, round(longest * 1000.0, 1), round(within * 1000.0, 1)));
        }
        if held > bears {
            faults.push(format!("{}, and a switch at the panel stays on for {} us, where the transformer bears {} us", name, round(held * 1.0e6, 1), round(bears * 1.0e6, 1)));
        }
        if coils > within + FINE {
            faults.push(format!("{}, and a relay's coil is off only after {} ms", name, round(coils * 1000.0, 1)));
        }
        if after > 1.0e-3 {
            faults.push(format!("{}, and the relays stay closed for {} ms after the drivers are off", name, round(after * 1000.0, 2)));
        }
        harms.push((name, longest, held, coils));
    }
    // A chip that the factory hasn't locked may hold any program. This one sees it and never feeds the wires.
    let shut = chip::Chip::LOCKED;
    let mut opens = 0;
    let trials = [
        ("as it is sold", chip::Chip::NEW), ("with its debug port open", [shut[0] & !255 | 0xAA, shut[1], shut[2]]),
        ("with its debug port half shut", [shut[0] & !255 | 0xBB, shut[1], shut[2]]),
        ("that starts where a pin says", [shut[0] | 1 << 26, shut[1], shut[2]]), ("whose last page can be written", [shut[0], 0x003E_0000, shut[2]]),
        ("whose start isn't locked", [shut[0], shut[1], 0]), ("that is locked", shut),
    ];
    for (name, locks) in trials {
        let mut quiet = Quiet::new(&plan, &set, &booted, 5);
        quiet.joined.chip.lock(locks);
        quiet.waited(&plan);
        let feeds = quiet.until(&plan, true, 0.5).is_some();
        if feeds != (locks == shut) {
            faults.push(format!("a chip {} {}", name, if feeds { "feeds the wires" } else { "doesn't feed the wires" }));
        }
        opens += (feeds && locks != shut) as u32;
    }
    rows.push((String::from("unlocked_chips_tried"), format!("{}", trials.len() - 1)));
    rows.push((String::from("unlocked_chips_that_feed"), format!("{}", opens)));

    // The settings profile. The new chip above started for the first time with the link for this file's profile, and keeps it.
    // Nothing after that changes it: not another link, not a write to the one-time area, whoever makes it. Zeros over the record
    // are the one write that the flash takes, and they leave no profile, so the inverter never feeds.
    let k = profile::index(device)? as u32;
    let count = profile::names(device)?.len() as u32;
    let other = (k + 1) % 4;
    let mut changes = Vec::new();
    for j in 0..5 {
        if j != k as usize {
            let name = if j < 4 { format!("the link moved to the one for profile {}", j) } else { String::from("the link taken away") };
            changes.push((name, Change::Link(soc::link(j))));
        }
    }
    changes.push((String::from("both pins linked"), Change::Link([Some(false), Some(true)])));
    changes.push((format!("a debugger writes the record of profile {}", other), Change::Debugger(other)));
    changes.push((format!("the program writes the record of profile {}", other), Change::Program(other)));
    changes.push((String::from("the program writes a word of the record without the program step"), Change::Stray(other)));
    changes.push((String::from("the program writes zeros over the record"), Change::Zeros));
    let (mut moved, mut kept_rows) = (0, Vec::new());
    for (name, change) in &changes {
        let mut quiet = Quiet::new(&plan, &set, &booted, 21);
        let chip = &mut quiet.joined.chip;
        match *change {
            Change::Link(held) => soc::strap(chip, held),
            Change::Debugger(j) => {
                chip.burn(chip::ONCE, record(j)[0], record(j)[1], true);
            }
            Change::Program(j) => {
                chip.burn(chip::ONCE, record(j)[0], record(j)[1], false);
            }
            Change::Zeros => {
                chip.burn(chip::ONCE, 0, 0, false);
            }
            Change::Stray(j) => chip.stray(chip::ONCE, record(j)[0]),
        }
        // It starts again, as after a loss of power.
        chip.lock(shut);
        quiet.waited(&plan);
        let feeds = quiet.until(&plan, true, 0.5).is_some();
        let kept = quiet.joined.chip.peek(booted.symbols.profile);
        let right = match change {
            Change::Zeros => kept == 255 && !feeds,
            _ => kept == k && feeds,
        };
        if !right {
            moved += 1;
            faults.push(format!("{}, and the program keeps profile {} and {}", name, kept, if feeds { "feeds" } else { "doesn't feed" }));
        }
        kept_rows.push(format!("    {{\"what\": \"{}\", \"profile\": {}, \"feeds\": {}}}", name, kept, feeds));
    }
    // A new chip takes the profile of its link at its first start, and none without one link.
    let mut wrong_first = 0;
    let mut firsts = Vec::new();
    for j in 0..6 {
        let held = if j < 5 { soc::link(j) } else { [Some(true), Some(false)] };
        let fresh = soc::load_with(device, &plan, firmware, held)?;
        let kept = fresh.chip.peek(fresh.symbols.profile);
        let want = if (j as u32) < count { j as u32 } else { 255 };
        let mut quiet = Quiet::new(&plan, &set, &fresh, 22);
        quiet.waited(&plan);
        let feeds = quiet.until(&plan, true, 0.5).is_some();
        let written = fresh.chip.peek_once(chip::ONCE);
        let right = kept == want && feeds == (want != 255) && (want == 255 && written == 0xFFFF_FFFF || want != 255 && written == record(want)[0]);
        if !right {
            wrong_first += 1;
            faults.push(format!("a new chip with link {} keeps profile {} and {}", j, kept, if feeds { "feeds" } else { "doesn't feed" }));
        }
        firsts.push(format!("    {{\"link\": {}, \"profile\": {}, \"feeds\": {}}}", j, kept, feeds));
        // One that started without a link takes one at the first start that has it, and keeps that.
        if j == 4 {
            let mut quiet = Quiet::new(&plan, &set, &fresh, 23);
            soc::strap(&mut quiet.joined.chip, soc::link(other as usize));
            quiet.joined.chip.lock(shut);
            quiet.waited(&plan);
            let later = quiet.joined.chip.peek(fresh.symbols.profile);
            soc::strap(&mut quiet.joined.chip, soc::link(k as usize));
            quiet.joined.chip.lock(shut);
            quiet.waited(&plan);
            let after = quiet.joined.chip.peek(fresh.symbols.profile);
            if later != other || after != other {
                wrong_first += 1;
                faults.push(format!("a chip that first started with no link keeps profile {}, and then {}, and not {}", later, after, other));
            }
        }
    }
    // With no profile, the lamp gives eight flashes.
    let mut quiet = Quiet::new(&plan, &set, &soc::load_with(device, &plan, firmware, [None, None])?, 6);
    quiet.waited(&plan);
    let none_flashes = flashes(&mut quiet, &plan);
    if none_flashes != 8 {
        faults.push(format!("the lamp gives {} flashes and not 8: no settings profile", none_flashes));
    }
    rows.push((String::from("profile"), format!("{}", k)));
    rows.push((String::from("profile_changes_tried"), format!("{}", changes.len())));
    rows.push((String::from("profile_changes_that_took"), format!("{}", moved)));
    rows.push((String::from("profile_changes"), format!("[\n{}\n  ]", kept_rows.join(",\n"))));
    rows.push((String::from("first_starts"), format!("[\n{}\n  ]", firsts.join(",\n"))));
    rows.push((String::from("no_profile_flashes"), format!("{}", none_flashes)));

    // What the lamp says. A person counts the flashes, and the number has to be the right one.
    let (mut codes, mut misread) = (Vec::new(), 0);
    for (name, want, harm, locks) in [
        ("at full power, a wink for each tenth", 10, None, shut), ("too hot", 5, Some(Harm::Hot(hot * 0.5)), shut),
        ("a damaged program", 6, Some(Harm::Spoiled), shut), ("a chip that isn't locked", 7, None, chip::Chip::NEW),
    ] {
        let mut quiet = Quiet::new(&plan, &set, &booted, 6);
        if locks != shut {
            quiet.joined.chip.lock(locks);
        }
        quiet.waited(&plan);
        match harm {
            Some(Harm::Hot(ohms)) => quiet.joined.heat(ohms, above),
            Some(Harm::Spoiled) => quiet.joined.chip.spoil(chip::FLASH + 4 * 41, 3),
            _ => {}
        }
        let counted = flashes(&mut quiet, &plan);
        if counted != want {
            misread += 1;
            faults.push(format!("the lamp gives {} flashes and not {}: {}", counted, want, name));
        }
        codes.push(format!("    {{\"what\": \"{}\", \"flashes\": {}}}", name, counted));
    }

    // One that is only just cool enough has to go on.
    let mut quiet = Quiet::new(&plan, &set, &booted, 7);
    quiet.waited(&plan);
    quiet.joined.heat(hot * 1.1, above);
    while quiet.time < 1.5 {
        quiet.step(&plan);
    }
    if !quiet.joined.chip.out().run {
        faults.push(String::from("the thermistor is 10 % from the limit, on the cool side, and the inverter is off"));
    }

    // Now the wait has to be over.
    let (came, apart, calm) = match long.join() {
        Ok(all) => all,
        Err(never) => match never {},
    };
    match came {
        None => first.push(format!("the drivers are still off after {} s of good mains", round(wait * 1.03, 0))),
        Some(at) if at < wait => first.push(format!("the drivers came on after {} s of good mains, and the rule asks for {} s", round(at, 1), round(wait, 0))),
        _ => {}
    }
    first_rows.push((String::from("waits_s"), round(came.unwrap_or(0.0), 2)));
    if came.is_some() && (apart < 0.49 || apart > 0.51) {
        first.push(format!("the second switch follows the first by {} of a period, and not by half", round(apart, 3)));
    }
    calm.judge(&booted, &mut first);
    first.append(&mut faults);
    first_rows.append(&mut rows);
    let (mut faults, mut rows) = (first, first_rows);

    // Station in the memories.
    let chip = &quiet.joined.chip;
    let symbols = &booted.symbols;
    let spare = device.si("chip.stack_left", Quantity::Share)?;
    let mut stacks = Vec::new();
    let deepest = if calm.deepest < quiet.joined.seen.deepest { calm.deepest } else { quiet.joined.seen.deepest };
    stacks.push((String::from("handlers"), symbols.top - deepest, symbols.top - symbols.low));
    let words = symbols.places[5];
    for k in 0..TASKS {
        let base = symbols.stacks + k * 4 * words;
        let mut free = 1;
        while free < words && chip.peek(base + 4 * free) == 0 {
            free += 1;
        }
        stacks.push((format!("task {}", k + 1), 4 * (words - free), 4 * words));
    }
    for (name, used, size) in &stacks {
        if (*size - *used) as f64 <= spare * *size as f64 {
            faults.push(format!("the stack of {} is used up to {} of {} bytes", name, used, size));
        }
    }
    let image = match crate::kept::read(&format!("{}/firmware.bin", firmware)) {
        Ok(image) => image.len(),
        Err(_) => 0,
    };
    rows.push((String::from("flash_bytes"), format!("{}", image)));
    rows.push((String::from("longest_tick_us"), round(calm.longest * 1.0e6, 2)));
    rows.push((String::from("ticks"), format!("{}", calm.ticks)));
    rows.push((String::from("ticks_unlike_the_code_beside"), format!("{}", calm.odd)));

    for note in &quiet.joined.chip.notes {
        faults.insert(0, format!("misuse: {}", note));
    }
    let pass = faults.is_empty();
    let mut all = Vec::new();
    all.push(most(&["part:U6"], "longest run of the control's interrupt", calm.longest * 1.0e6, booted.most_busy * 1.0e6, "us"));
    all.push(most(&["part:U6"], "numbers that the lamp gives wrong, of four: the power in tenths, heat, a damaged program, an unlocked chip", misread as f64, 0.0, ""));
    all.push(most(&["part:J3", "part:U6"], "chips that the factory hasn't locked and that feed the wires, of six", opens as f64, 0.0, ""));
    all.push(most(&["part:J3", "part:U6"], &format!("changes after the first start that change the settings profile, of {}", changes.len()), moved as f64, 0.0, ""));
    all.push(most(&["part:J3", "part:U6"], "new chips that keep another profile than their link picks, or feed with none, of six", wrong_first as f64, 0.0, ""));
    all.push(most(&["part:U6"], "flashes of the lamp with no settings profile, against 8", (none_flashes as f64 - 8.0).abs(), 0.0, ""));
    for (name, took, held, coils) in &harms {
        let within = 1000.0 * if name.starts_with("the thermistor") { 10.0 * most_off } else if name.starts_with("a bit") { 100.0 * most_off } else { most_off };
        all.push(most(&["part:U6"], &format!("{}: time until the drivers are off", name), *took * 1000.0, within, "ms"));
        all.push(most(&["part:K1", "part:K2"], &format!("{}: time until both relays' coils are off", name), *coils * 1000.0, within + 1000.0 * FINE, "ms"));
        all.push(most(&["part:T1"], &format!("{}: longest that a switch at the panel stays on", name), *held * 1.0e6, bears * 1.0e6, "us"));
    }
    note(out, "firmware", pass, &format!("the longest run of the control's interrupt takes {} us, and {} of {} ticks gave other orders than the proved code", round(calm.longest * 1.0e6, 2), calm.odd, calm.ticks), &all)?;
    say!(
        "{}: the program waits {} s before it feeds the wires, and its longest tick takes {} of {} us.", if pass { "PASS" } else { "FAIL" },
        round(came.unwrap_or(0.0), 1), round(calm.longest * 1.0e6, 2), round(booted.most_busy * 1.0e6, 1)
    );
    say!("  {} bytes of flash, {} ticks, {} unlike the proved code beside it", image, calm.ticks, calm.odd);
    for (name, took, held, coils) in &harms {
        say!("  {}: drivers off within {} ms, both relays' coils within {} ms, a switch on for {} us of the {} us that the transformer bears", name, round(*took * 1000.0, 3), round(*coils * 1000.0, 3), round(*held * 1.0e6, 1), round(bears * 1.0e6, 1));
    }
    for (name, used, size) in &stacks {
        say!("  stack of {}: {} of {} bytes", name, used, size);
    }
    for fault in &faults {
        say!("  fault: {}", fault);
    }
    let mut text = format!("{{\n  \"pass\": {},\n", pass);
    for (name, value) in &rows {
        text.push_str(&format!("  \"{}\": {},\n", name, value));
    }
    let list: Vec<String> = harms.iter().map(|one: &(&str, f64, f64, f64)| format!("    {{\"what\": \"{}\", \"off_in_ms\": {}, \"coils_off_in_ms\": {}, \"switch_on_us\": {}}}", one.0, round(one.1 * 1000.0, 3), round(one.3 * 1000.0, 3), round(one.2 * 1.0e6, 1))).collect();
    text.push_str(&format!("  \"lamp\": [\n{}\n  ],\n", codes.join(",\n")));
    text.push_str(&format!("  \"harms\": [\n{}\n  ],\n", list.join(",\n")));
    let list: Vec<String> = stacks.iter().map(|one: &(String, u32, u32)| format!("    {{\"of\": \"{}\", \"used\": {}, \"size\": {}}}", one.0, one.1, one.2)).collect();
    text.push_str(&format!("  \"stacks\": [\n{}\n  ]\n}}\n", list.join(",\n")));
    save(out, "firmware.json", &text)?;
    Ok(pass)
}

/// The kernel's tasks, the one that only sleeps among them.
const TASKS: u32 = 4;

// What the film shows (film/README.md). Three runs of the real program on the chip's model, each with a row for each change
// of what the chip drives. They judge nothing that the stations judge; they refuse to write a run in which the chip did
// something that the firmware station would refuse.

/// The rows of a pin log as a file: the time in seconds, then 0 or 1 for each net.
fn pin_text(rows: &Vec<PinRow>) -> String {
    let mut text = format!("seconds,{}\n", PIN_NETS.join(","));
    for row in rows {
        text.push_str(&round(row.time, 6));
        for k in 0..PIN_NETS.len() {
            text.push_str(if row.bits >> k & 1 == 1 { ",1" } else { ",0" });
        }
        text.push('\n');
    }
    text
}

fn sound(faults: Vec<String>) -> Result<bool, String> {
    if faults.is_empty() { Ok(true) } else { Err(format!("this run is not one to show: {}", faults.join("; "))) }
}

/// From the moment when power comes on: the start, then the five minutes of good mains, and a little after. No circuit is
/// around the chip, only good mains at its pins.
pub fn film_wait(device: &Device, out: &str, firmware: &str) -> Result<bool, String> {
    let plan = plan::read(device)?;
    let set = plan::settings(device, &plan)?;
    let booted = soc::load(device, &plan, firmware)?;
    let before = booted.chip.seconds();
    let mut quiet = Quiet::new(&plan, &set, &booted, 11);
    let (mut rows, mut driven): (Vec<PinRow>, u32) = (Vec::new(), u32::MAX);
    let mut ran = None;
    while quiet.time < plan.rules.wait * 1.03 {
        quiet.step(&plan);
        let bits = rig::pin_bits(&quiet.joined.chip.out());
        if bits != driven {
            driven = bits;
            rows.push(PinRow { time: before + quiet.time, bits });
        }
        if ran.is_none() && quiet.joined.chip.out().run {
            ran = Some(before + quiet.time);
        }
        if let Some(at) = ran {
            if before + quiet.time > at + 0.1 {
                break;
            }
        }
    }
    let mut faults = Vec::new();
    quiet.joined.seen.judge(&booted, &mut faults);
    match ran {
        Some(at) => say!("power on at 0 s, the drivers run at {} s, {} changes of the pins, {} ticks", round(at, 3), rows.len(), quiet.joined.seen.ticks),
        None => faults.push(String::from("the drivers never ran")),
    }
    save(out, "wait-pins.csv", &pin_text(&rows))?;
    sound(faults)
}

/// The end of the wait, the relays' trials, the relays closing, and the whole slow rise to full power, with the power stage,
/// the mains and a house's load around the chip. The program is set to the end of its wait, as the relay station sets it.
pub fn film_start(device: &Device, out: &str, firmware: &str) -> Result<bool, String> {
    let ramp = device.si("control.ramp", Quantity::Time)?;
    let done = filmed(device, firmware, ramp + 12.0, false, |case| case.begins = Begins::Waiting)?;
    // Five minutes of the bridge's switches would be 36,000 rows of the same beat, which the runs of `film_wave` show. Here
    // the four are left out, and a row stays only where the lamp, the drivers' leave or a relay changed.
    let beat = 0b1111_0000;
    let mut rows: Vec<PinRow> = Vec::new();
    for row in &done.pins {
        let bits = row.bits & !beat;
        if rows.last().map_or(true, |last| last.bits != bits) {
            rows.push(PinRow { time: row.time, bits });
        }
    }
    save(out, "start-pins.csv", &pin_text(&rows))?;
    let mut text = String::from("seconds,watts\n");
    for (k, watts) in done.powers.iter().enumerate() {
        text.push_str(&format!("{},{}\n", round((k + 1) as f64 * 0.1, 1), round(*watts, 2)));
    }
    save(out, "start-power.csv", &text)?;
    let mut text = String::from("seconds,contact,volts between the lines\n");
    for (at, which, volts) in &done.closings {
        text.push_str(&format!("{},{},{}\n", round(*at, 6), if *which == 0 { "line" } else { "neutral" }, round(*volts, 2)));
    }
    save(out, "start-contacts.csv", &text)?;
    Ok(true)
}

/// The first second and a half of the same start, and six cycles at full power, each with the waves at the outlet.
pub fn film_wave(device: &Device, out: &str, firmware: &str) -> Result<bool, String> {
    for (name, ends) in [("first", 1.5), ("full", 0.25)] {
        let first = name == "first";
        let done = filmed(device, firmware, ends, true, |case| if first { case.begins = Begins::Waiting })?;
        save(out, &format!("{}-pins.csv", name), &pin_text(&done.pins))?;
        let mut text = String::from("seconds,volts,amperes,link volts\n");
        for row in &done.trace {
            text.push_str(&format!("{},{},{},{}\n", round(row[0], 6), round(row[1], 2), round(row[2], 3), round(row[5], 2)));
        }
        save(out, &format!("{}-wave.csv", name), &text)?;
    }
    Ok(true)
}

fn filmed<F: Fn(&mut rig::Case)>(device: &Device, firmware: &str, ends: f64, trace: bool, change: F) -> Result<rig::Outcome, String> {
    if firmware.is_empty() {
        return Err(String::from("this run needs the program's folder: without the chip there are no pins"));
    }
    let plan = plan::read_with(device, firmware)?;
    let set = plan::settings(device, &plan)?;
    let mut case = rig::plain(&plan, Event::None, ends, 11, AS_DESIGNED);
    change(&mut case);
    let done = rig::run_logged(&plan, &set, &case, trace, 5, true);
    let mut faults = Vec::new();
    if let Some(booted) = &plan.chip {
        done.chip.judge(booted, &mut faults);
    }
    if done.tripped.is_some() {
        faults.push(String::from("the program let go"));
    }
    say!("{} s: {} changes of the pins, {} ticks, the drivers first ran at {} s", round(ends, 2), done.pins.len(), done.chip.ticks, match done.began {
        Some(at) => round(at, 4),
        None => String::from("no"),
    });
    sound(faults)?;
    Ok(done)
}
