//! The chip in the rig: its pins joined to the circuit, and the same control code beside it as a check.
//!
//! Rust's compiler makes the chip's version of the control code, and Rattle's makes the one for this computer. At each
//! tick both get the same readings, and what the chip then drives has to be what the code beside it orders.

use crate::plan::Plan;
use chip::{Chip, Facts, Tick};
use control::{Command, Controller, Guard, Reading, Relays, Settings, Step};
use device::amount::{read, round, si};
use device::Device;
use json::Json;
use units::Quantity;

/// How the chip did over a run.
#[derive(Clone, Copy)]
pub struct Seen {
    pub ticks: u64,
    /// Ticks at which the chip did something else than the code beside it.
    pub odd: u64,
    /// Ticks that began before the last was done.
    pub late: u64,
    /// The longest that a tick took, in seconds, from the timer's start of the converter to the new orders.
    pub longest: f64,
    pub notes: usize,
    pub resets: u32,
    pub lost: bool,
    /// The lowest address that the handlers' stack reached.
    pub deepest: u32,
}

pub const UNSEEN: Seen =
    Seen { ticks: 0, odd: 0, late: 0, longest: 0.0, notes: 0, resets: 0, lost: false, deepest: 0xFFFF_FFFF };

impl Seen {
    /// Puts another run's numbers to these.
    pub fn add(&mut self, other: &Seen) {
        self.ticks += other.ticks;
        self.odd += other.odd;
        self.late += other.late;
        self.notes += other.notes;
        self.resets += other.resets;
        self.lost = self.lost || other.lost;
        if other.longest > self.longest {
            self.longest = other.longest;
        }
        if other.deepest < self.deepest {
            self.deepest = other.deepest;
        }
    }

    /// What no run may do, whatever happens on the wires.
    pub fn judge(&self, booted: &Booted, faults: &mut Vec<String>) {
        if self.lost {
            faults.push(String::from("the program did something that the model of the chip doesn't know"));
        }
        if self.notes > 0 {
            faults.push(format!("the chip's list of misuse has {} entries", self.notes));
        }
        if self.odd > 0 {
            faults.push(format!("{} of {} ticks on the chip gave other orders than the proved code beside it", self.odd, self.ticks));
        }
        if self.late > 0 {
            faults.push(format!("{} ticks began before the last was done", self.late));
        }
        if self.longest > booted.most_busy {
            faults.push(format!("a tick took {} us, and the design allows {} us", round(self.longest * 1.0e6, 1), round(booted.most_busy * 1.0e6, 1)));
        }
        if self.resets > 0 {
            faults.push(format!("the chip started again {} times", self.resets));
        }
    }
}

/// A chip that has started, and where the twin finds things in its program.
pub struct Booted {
    pub chip: Chip,
    pub beside: Controller,
    pub symbols: Symbols,
    /// The reading of the thermistor, in steps.
    pub warm: f64,
    pub step: f64,
    /// The longest that a tick may take, in seconds, and what it did on its way up.
    pub most_busy: f64,
    pub start: Seen,
}

#[derive(Clone, Copy)]
pub struct Symbols {
    pub controller: u32,
    pub setup: u32,
    pub hold: u32,
    pub stacks: u32,
    pub low: u32,
    pub top: u32,
    /// The settings profile that the program keeps, by its place in the table, or 255 for none.
    pub profile: u32,
    /// Where the guard's fields lie in the controller, the drive in the setup, the words of a task's stack, where the
    /// relays' step and its ticks, the ramp, and the tracker's aim and its share lie in the controller, and last the guard's
    /// three other counts.
    pub places: [u32; 16],
}

/// What the five pins read, in steps of the converter.
pub struct Pins {
    pub line: f64,
    pub neutral: f64,
    pub current: f64,
    pub panel: f64,
    pub link: f64,
}

/// Where the rig sets the program when the five minutes are over, as a debugger would.
#[derive(Clone, Copy)]
pub struct Start {
    pub tripped: bool,
    pub good: u32,
    pub step: Step,
    /// Half-cycles of the ramp that are over, and the tracker's aim and the slow part of its share.
    pub risen: u32,
    pub aim: u32,
    pub base: u32,
    /// The mains' own half-cycle in nanoseconds of the chip's clock, which the program learns while it waits.
    pub own: u32,
}

impl Start {
    pub fn give(&self, controller: &mut Controller) {
        controller.guard = Guard::set(self.tripped, self.good);
        controller.relays = Relays::new();
        controller.relays.step = self.step;
        controller.risen = self.risen;
        controller.track.aim = self.aim;
        controller.track.base = self.base;
        controller.own = self.own;
        controller.pace = self.own;
    }
}

/// The number by which the chip knows a step.
fn number(step: Step) -> u8 {
    match step {
        Step::Rest => 0,
        Step::Look => 1,
        Step::Second => 2,
        Step::Between => 3,
        Step::First => 4,
        Step::Aim => 5,
        Step::Close => 6,
        Step::Feed => 7,
        Step::Stuck => 8,
    }
}

pub struct Joined {
    pub chip: Chip,
    pub beside: Controller,
    set: Settings,
    symbols: Symbols,
    warm: f64,
    step: f64,
    ticks: u64,
    pub seen: Seen,
    /// Whether a tick has just ended, so that nothing in the chip is half done.
    pub fresh: bool,
    /// Set if the chip did something on purpose that the code beside it knows nothing of.
    pub apart: bool,
}

/// What the twin knows of the chip, from the device file.
pub fn facts(device: &Device, plan: &Plan) -> Result<Facts, String> {
    let hertz = |path: &str| device.si(path, Quantity::Frequency);
    Ok(Facts {
        crystal: hertz("chip.crystal")?,
        inner: hertz("chip.inner_clock")?,
        crystal_starts: device.si("chip.crystal_starts", Quantity::Time)?,
        loop_locks: device.si("chip.loop_locks", Quantity::Time)?,
        slow: hertz("chip.slow_clock")?,
        flash: device.count("chip.flash")? as usize,
        ram: device.count("chip.ram")? as usize,
        flash_step: hertz("chip.flash_step")?,
        most_clock: hertz("chip.clock")?,
        most_converter: hertz("chip.converter_clock")?,
        hold: device.si("chip.converter_hold", Quantity::Capacitance)?,
        reference: device.si("sense.reference", Quantity::Voltage)?,
        noise: plan.noise,
    })
}

/// One resistor beside another, if that one is there.
fn with(device: &Device, value: f64, part: &str) -> Result<f64, String> {
    if !device.has(&format!("parts.{}", part)) {
        return Ok(value);
    }
    let other = ohms(device, part)?;
    Ok(value * other / (value + other))
}

fn ohms(device: &Device, part: &str) -> Result<f64, String> {
    Ok(si(read(device.text(&format!("parts.{}.ohms", part))?, Quantity::Resistance)?, Quantity::Resistance))
}

fn farads(device: &Device, part: &str) -> Result<f64, String> {
    Ok(si(read(device.text(&format!("parts.{}.value", part))?, Quantity::Capacitance)?, Quantity::Capacitance))
}

/// The resistance and the capacitance behind each pin of port A that reads, from the parts of the schematic.
fn sources(device: &Device) -> Result<[(f64, f64); 8], String> {
    let beside = |a: f64, b: f64| a * b / (a + b);
    let line = 2.0 * ohms(device, "R28")?;
    let mut all = [(0.0, 0.0); 8];
    all[0] = (with(device, beside(line, ohms(device, "R29")?), "R44")?, farads(device, "C26")?);
    all[1] = (ohms(device, "R26")?, farads(device, "C25")?);
    all[4] = (with(device, beside(2.0 * ohms(device, "R31")?, ohms(device, "R32")?), "R45")?, farads(device, "C27")?);
    all[5] = (beside(ohms(device, "R36")?, ohms(device, "R37")?), farads(device, "C30")?);
    all[6] = (beside(ohms(device, "R33")? + ohms(device, "R34")?, ohms(device, "R35")?), farads(device, "C28")?);
    // The thermistor at 50 degrees, beside its resistor to the supply.
    all[7] = (beside(WARM, ohms(device, "R41")?), farads(device, "C37")?);
    Ok(all)
}

/// The thermistor in a box at 50 degrees, in ohms.
const WARM: f64 = 4160.0;

/// The wire link at the factory header J3 that picks a settings profile at the first start: IO to G for the first, IO to V
/// for the second, CK to G for the third, CK to V for the fourth. What the two pins are held at, IO's and CK's.
pub fn link(k: usize) -> [Option<bool>; 2] {
    match k {
        0 => [Some(false), None],
        1 => [Some(true), None],
        2 => [None, Some(false)],
        3 => [None, Some(true)],
        _ => [None, None],
    }
}

/// Puts a link at the header, or takes it away. IO is PA13, and CK is PA14.
pub fn strap(chip: &mut Chip, held: [Option<bool>; 2]) {
    chip.strap(0, 13, held[0]);
    chip.strap(0, 14, held[1]);
}

/// Reads the program from a folder, as `//firmware_build:build` leaves it, and puts it into a new chip with the link for the device
/// file's profile. The chip starts for the first time, and the program has to keep that profile.
pub fn load(device: &Device, plan: &Plan, folder: &str) -> Result<Booted, String> {
    let k = crate::profile::index(device)?;
    let booted = load_with(device, plan, folder, link(k))?;
    let kept = booted.chip.peek(booted.symbols.profile);
    if kept != k as u32 {
        return Err(format!("the device file asks for profile {} and the program keeps {}", k, kept));
    }
    Ok(booted)
}

/// The same, with any link at the header, or none.
pub fn load_with(device: &Device, plan: &Plan, folder: &str, held: [Option<bool>; 2]) -> Result<Booted, String> {
    let path = format!("{}/firmware.bin", folder);
    let image = match std::fs::read(&path) {
        Ok(image) => image,
        Err(_) => return Err(format!("couldn't read {}. //firmware_build:build makes it", path)),
    };
    let path = format!("{}/symbols.json", folder);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    let names = json::parse(&text)?;
    let at = |name: &str| -> Result<u32, String> {
        match names.get(name) {
            Some(Json::Number(value)) => value.parse::<u32>().map_err(|_| format!("{} isn't an address", name)),
            _ => Err(format!("the firmware has no {}", name)),
        }
    };
    let mut chip = Chip::new(facts(device, plan)?, &image, &sources(device)?)?;
    strap(&mut chip, held);
    let places = at("WHERE")?;
    let mut symbols = Symbols {
        controller: at("CONTROLLER")?, setup: at("SETUP")?, hold: at("HOLD")?, stacks: at("STACKS")?, low: at("__stack_low")?,
        top: at("__stack_top")?, profile: at("PROFILE")?, places: [0; 16],
    };
    for k in 0..16 {
        symbols.places[k] = chip.peek(places + 4 * k as u32);
    }
    let above = ohms(device, "R41")?;
    let set = crate::plan::settings(device, plan)?;
    let cold = Booted {
        chip,
        beside: Controller::new(&set),
        symbols,
        warm: 4096.0 * WARM / (WARM + above),
        step: device.si("sense.reference", Quantity::Voltage)? / 4096.0,
        most_busy: device.si("chip.busy", Quantity::Share)? * plan.tick,
        start: UNSEEN,
    };
    // It starts with no mains at the wires. Each run begins from here.
    let mut joined = Joined::new(&cold, &set, 1);
    for _ in 0..STARTS {
        joined.run(0.000002, &Pins { line: plan.line_rest, neutral: plan.line_rest, current: 0.0, panel: 0.0, link: 0.0 });
    }
    if joined.chip.ticks < 100 {
        return Err(format!("the firmware doesn't start: {}", joined.chip.notes.join("; ")));
    }
    let start = joined.seen;
    Ok(Booted { chip: joined.chip, beside: joined.beside, start, ..cold })
}

/// Steps of 2 us for the start: 30 ms.
const STARTS: usize = 15000;

impl Joined {
    pub fn new(booted: &Booted, set: &Settings, seed: u64) -> Joined {
        let mut chip = booted.chip.clone();
        chip.seed(seed);
        let ticks = chip.ticks;
        let mut joined = Joined {
            chip, beside: booted.beside, set: *set, symbols: booted.symbols, warm: booted.warm, step: booted.step, ticks,
            seen: UNSEEN, fresh: false, apart: false,
        };
        // The sun gives a part of the rated power. The firmware has no tracker yet, so the twin sets it. Before the program
        // has started, there is nothing to set.
        if ticks > 0 {
            joined.write(booted.symbols.setup + booted.symbols.places[4], set.drive);
        }
        joined
    }

    fn write(&mut self, at: u32, word: u32) {
        for k in 0..4 {
            self.chip.poke(at + k, (word >> (8 * k)) as u8);
        }
    }

    /// Runs the chip on, with these readings at its pins, in steps of its converter.
    pub fn run(&mut self, seconds: f64, pins: &Pins) {
        self.chip.drive(0, pins.line * self.step);
        self.chip.drive(4, pins.neutral * self.step);
        self.chip.drive(5, pins.panel * self.step);
        self.chip.drive(6, pins.link * self.step);
        self.chip.drive(1, pins.current * self.step / 32.0);
        self.chip.drive(7, self.warm * self.step);
        self.chip.run(seconds);
        self.fresh = self.chip.ticks != self.ticks;
        if self.fresh {
            self.ticks = self.chip.ticks;
            let tick = self.chip.last;
            self.compare(&tick);
        }
        self.seen.notes = self.chip.notes.len();
        self.seen.lost = self.chip.lost;
        self.seen.late = self.chip.late;
        self.seen.resets = self.chip.resets;
        self.seen.deepest = self.chip.deepest();
    }

    fn compare(&mut self, tick: &Tick) {
        self.seen.ticks += 1;
        let took = self.chip.lasts(tick.done - tick.started);
        if took > self.seen.longest {
            self.seen.longest = took;
        }
        let reading = Reading {
            line: tick.read[0] as u16, neutral: tick.read[1] as u16, panel: tick.read[2] as u16, current: tick.read[3] as u16,
            link: tick.read[4] as u16,
        };
        let want = self.beside.tick(&self.set, reading);
        let legs = if !want.run || !want.bridge {
            [false; 4]
        } else if want.positive {
            [true, false, false, true]
        } else {
            [false, true, true, false]
        };
        let same = tick.out.run == want.run && tick.out.legs == legs && tick.next == [want.duty, want.duty] && tick.out.relays == [want.first, want.second];
        if !same && !self.apart {
            self.seen.odd += 1;
        }
    }

    /// What the pins order now, in the words of the control code. The two switches at the panel count together.
    pub fn command(&self, top: u32) -> Command {
        let out = self.chip.out();
        let (ahead, back) = (out.legs[0] && out.legs[3], out.legs[1] && out.legs[2]);
        Command {
            run: out.run,
            duty: if out.run { ((out.on[0] + out.on[1]) / 2.0 * top as f64 + 0.5) as u32 } else { 0 },
            bridge: out.run && (ahead || back),
            positive: ahead,
            first: out.relays[0],
            second: out.relays[1],
        }
    }

    /// How long the ramp is, and the tracker's first aim.
    pub fn ramp(&self) -> u32 {
        self.set.ramp
    }

    pub fn aim(&self) -> u32 {
        self.set.hunt.first
    }

    /// Sets the program where the rig wants it, in the chip's memory and in the code beside it.
    pub fn begin(&mut self, start: &Start) {
        let (base, places) = (self.symbols.controller, self.symbols.places);
        self.chip.poke(base + places[0], if start.tripped { 1 } else { 0 });
        for place in [1, 2, 13, 14, 15] {
            for k in 0..2 {
                self.chip.poke(base + places[place] + k, 0);
            }
        }
        self.write(base + places[3], start.good);
        self.chip.poke(base + places[6], number(start.step));
        self.write(base + places[7], 0);
        self.write(base + places[8], start.risen);
        self.write(base + places[9], start.aim);
        self.write(base + places[10], start.base);
        self.write(base + places[11], start.own);
        self.write(base + places[12], start.own);
        start.give(&mut self.beside);
    }

    /// Whether the guard in the chip's own memory has tripped.
    pub fn tripped(&self) -> bool {
        self.chip.byte(self.symbols.controller + self.symbols.places[0]) != 0
    }

    pub fn held(&self) -> u32 {
        self.chip.peek(self.symbols.hold)
    }

    /// Sets what the thermistor reads, in ohms, with its resistor to the supply.
    pub fn heat(&mut self, ohms: f64, above: f64) {
        self.warm = 4096.0 * ohms / (ohms + above);
    }
}
