//! The test rig: the power stage, its filter and its bridge, the mains, and a house load that can keep an island alive.
//!
//! It runs the very control code of the `control` crate, tick by tick, against a circuit in floating point. The power
//! stage is averaged over each period of its switches, and everything after it is solved every two microseconds.
//! None of this is proved. The circuit check has ngspice solve the worst runs again, as a second opinion.

use std::simd::prelude::*;
use std::simd::StdFloat;
use crate::plan::{DrivePlan, MotorPlan, Plan, Surge};
use crate::soc::{Joined, Pins, Seen, Start, UNSEEN};
use control::{Command, Controller, Flaw, Reading, Settings, Step};
use std::f64::consts::PI;

/// A small random number generator, so that each run can be repeated from its seed.
pub struct Dice {
    state: u64,
}

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice { state: seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03 }
    }

    pub fn next(&mut self) -> f64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        (self.state.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / 9007199254740992.0
    }

    /// Between two values.
    pub fn from(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    /// Near 0, mostly within 1 and never past 3.
    pub fn bell(&mut self) -> f64 {
        let mut sum = 0.0;
        for _ in 0..9 {
            sum += self.next();
        }
        (sum - 4.5) / 1.5 * 1.7320508075688772
    }
}

/// What can happen to the mains during a run. Times are in seconds.
#[derive(Clone, Copy)]
pub enum Event {
    None,
    /// The switch upstream opens, and the house is an island.
    Opens(f64),
    /// The voltage goes to a part of what it was, and comes back.
    Sags(f64, f64, f64),
    /// The voltage's angle jumps by this many degrees.
    Jumps(f64, f64),
    /// The frequency slides by this many hertz a second until it has changed by so much.
    Slides(f64, f64, f64),
    /// Narrow notches in every half-cycle, this deep in volts.
    Notches(f64, f64),
    /// A capacitor bank is switched on nearby: a ringing of this many volts at this many hertz.
    Rings(f64, f64, f64),
    /// The light goes to this part of full light, by so much a second, stays there for so long, and comes back as fast.
    Clouds(f64, f64, f64, f64),
    /// The contact in the line falls open by itself, whatever its coil does.
    Drops(f64),
    /// The plug comes out of the wall. Behind the blades there is no mains and no house.
    Unplugged(f64),
}

/// When an event starts, or the end of the run if there is none.
pub fn starts(event: Event, ends: f64) -> f64 {
    match event {
        Event::Opens(at) => at,
        Event::Sags(at, _, _) => at,
        Event::Jumps(at, _) => at,
        Event::Slides(at, _, _) => at,
        Event::Notches(at, _) => at,
        Event::Rings(at, _, _) => at,
        Event::Unplugged(at) => at,
        Event::Clouds(at, _, _, _) => at,
        Event::Drops(at) => at,
        Event::None => ends,
    }
}

/// How a run begins.
#[derive(Clone, Copy)]
pub enum Begins {
    /// The relays are closed and the program feeds the wires.
    Feeding,
    /// The five minutes of good mains are just over. The program tries its relays, closes them and starts.
    Waiting,
}

/// How one contact is.
#[derive(Clone, Copy)]
pub enum Contact {
    Good,
    /// It stays closed, whatever its coil does.
    Welded,
    /// It stays open.
    Dead,
}

/// One run. The load's numbers are those of the standard island test: how its power and its reactive power stand to the
/// inverter's, and its quality factor.
#[derive(Clone, Copy)]
pub struct Case {
    pub power: f64,
    pub real: f64,
    pub reactive: f64,
    /// Whether the house's coil has iron, which can't hold what a steady voltage brings. A laboratory's load has none.
    pub iron: bool,
    pub quality: f64,
    pub hertz: f64,
    pub volts: f64,
    /// Fifth and seventh harmonic, as parts of the voltage.
    pub fifth: f64,
    pub seventh: f64,
    /// Where in a cycle the run starts, as a part of it.
    pub phase: f64,
    pub event: Event,
    pub ends: f64,
    pub seed: u64,
    pub build: Build,
    /// The mains' own resistance and inductance, as a part of the usual. Weak wiring has more.
    pub weak: f64,
    pub begins: Begins,
    /// The contact in the line and the one in the neutral.
    pub contacts: [Contact; 2],
    /// How many cycles before the event the current is looked at, for its harmonics.
    pub cycles: f64,
    /// How long a run goes on after the program has tripped, in seconds.
    pub after: f64,
    /// How much of the ramp after a start is over when the run begins.
    pub risen: f64,
    /// The light on the panel, as a part of full light. 0 is as much as the power of the run needs.
    pub sun: f64,
    /// Whether the tracker starts anew when the run begins, and has yet to find its place.
    pub fresh: bool,
    /// What turns in the house besides its load, if anything.
    pub motor: Machine,
    /// Another inverter in the same house: how it's built, and what its power is as a part of the first one's.
    pub second: Option<(Build, f64)>,
}

/// What can turn in the house and hold its voltage up once the mains have gone.
#[derive(Clone, Copy, PartialEq)]
pub enum Machine {
    None,
    /// The device file's motor: one winding, with a fan or a pump on its shaft.
    Motor,
    /// The same motor with a flywheel, as on a saw.
    Heavy,
    /// A fridge's compressor, with a second winding and a capacitor that stay in while it runs.
    Fridge,
    /// A fan or a pump behind a rectifier and its own drive, which takes the same power whatever the voltage.
    Drive,
}

impl Machine {
    /// Its number in a file: 0 for none, then in the order above.
    pub fn number(self) -> f64 {
        match self {
            Machine::None => 0.0,
            Machine::Motor => 1.0,
            Machine::Heavy => 2.0,
            Machine::Fridge => 3.0,
            Machine::Drive => 4.0,
        }
    }

    pub fn of(number: f64) -> Machine {
        if number > 3.5 { Machine::Drive } else if number > 2.5 { Machine::Fridge } else if number > 1.5 { Machine::Heavy } else if number > 0.5 { Machine::Motor } else { Machine::None }
    }
}

/// The plan of a machine that turns with the mains, if it is one.
fn turning(plan: &Plan, machine: Machine) -> Option<MotorPlan> {
    match machine {
        Machine::Motor => plan.motor,
        Machine::Heavy => plan.heavy,
        Machine::Fridge => plan.fridge,
        _ => None,
    }
}

/// A case at full power on the mains as they should be, with nothing wrong.
pub fn plain(plan: &Plan, event: Event, ends: f64, seed: u64, build: Build) -> Case {
    Case {
        power: 1.0, real: 1.0, reactive: 0.0, iron: false, quality: 1.0, hertz: plan.hertz, volts: plan.volts, fifth: 0.0, seventh: 0.0,
        phase: 0.0, event, ends, seed, build, weak: 1.0, begins: Begins::Feeding, contacts: [Contact::Good, Contact::Good],
        cycles: 6.0, after: 0.02, risen: 1.0, sun: 0.0, fresh: false, motor: Machine::None, second: None,
    }
}

/// How one built inverter differs from the design, as parts of each value.
#[derive(Clone, Copy)]
pub struct Build {
    pub line_gain: f64,
    pub neutral_gain: f64,
    pub current_gain: f64,
    pub panel_gain: f64,
    pub coil: f64,
    pub filter_coil: f64,
    pub capacitor: f64,
    pub clock: f64,
    pub offset: f64,
    /// The drop of the diode that reads the panel.
    pub drop: f64,
    /// How far the resting points of the two pins that read the mains are off, as parts of them.
    pub line_rest: f64,
    pub neutral_rest: f64,
    /// How long each relay takes to close and to let go, as parts of the most that its sheet states.
    pub close: [f64; 2],
    pub open: [f64; 2],
}

pub const AS_DESIGNED: Build = Build {
    line_gain: 1.0,
    neutral_gain: 1.0,
    current_gain: 1.0,
    panel_gain: 1.0,
    coil: 1.0,
    filter_coil: 1.0,
    capacitor: 1.0,
    clock: 1.0,
    offset: 0.0,
    drop: 1.0,
    line_rest: 0.0,
    neutral_rest: 0.0,
    close: [1.0, 1.0],
    open: [1.0, 1.0],
};

/// A build with each part somewhere in its tolerance.
pub fn any_build(plan: &Plan, dice: &mut Dice) -> Build {
    let t = &plan.tolerance;
    Build {
        line_gain: 1.0 + t.divider * dice.from(-1.0, 1.0),
        neutral_gain: 1.0 + t.divider * dice.from(-1.0, 1.0),
        current_gain: 1.0 + t.sense * dice.from(-1.0, 1.0),
        panel_gain: 1.0 + t.divider * dice.from(-1.0, 1.0),
        coil: 1.0 + t.coil * dice.from(-1.0, 1.0),
        filter_coil: 1.0 + t.filter_coil * dice.from(-1.0, 1.0),
        capacitor: 1.0 + t.capacitor * dice.from(-1.0, 1.0),
        clock: 1.0 + t.clock * dice.from(-1.0, 1.0),
        offset: t.offset * dice.from(-1.0, 1.0),
        drop: 1.0 + t.drop * dice.from(-1.0, 1.0),
        // Half of the difference between two resistors.
        line_rest: t.middle * 0.5 * (dice.from(-1.0, 1.0) + dice.from(-1.0, 1.0)),
        neutral_rest: t.middle * 0.5 * (dice.from(-1.0, 1.0) + dice.from(-1.0, 1.0)),
        close: [dice.from(t.relay, 1.0), dice.from(t.relay, 1.0)],
        open: [dice.from(t.relay, 1.0), dice.from(t.relay, 1.0)],
    }
}

/// What came of a run.
#[derive(Clone)]
pub struct Outcome {
    /// When the guard tripped, and when the last power went out, from the start of the run.
    pub tripped: Option<f64>,
    pub last_power: f64,
    /// When the power stage first ran, and when the first contact opened after the trip.
    pub began: Option<f64>,
    pub opened: Option<f64>,
    /// When each contact closed: the time, 0 for the line's and 1 for the neutral's, and the volts between the two lines.
    pub closings: Vec<(f64, usize, f64)>,
    /// What the program says of the contacts, and the highest voltage on the link while one or both of them were open.
    pub flaw: Flaw,
    pub link_alone: f64,
    /// Everything but the fundamental in the current, as a part of the rated current, over the last whole cycles before
    /// the event, and the power sent out.
    pub distortion: f64,
    pub sent: f64,
    pub power_factor: f64,
    /// The current into the house, root mean square.
    pub amps: f64,
    /// The mean of the current over those cycles, in amperes.
    pub direct: f64,
    /// The highest voltage at the outlet and on the link after the event, and the last time at which the outlet had more than
    /// a person may touch.
    pub peak: f64,
    pub link_peak: f64,
    pub last_volts: f64,
    /// When the outlet first and last stood over the voltage at which the power has to end at once.
    pub first_high: Option<f64>,
    pub last_high: f64,
    /// How long the outlet stood over each bound of `plan.surges` after the event, all its moments added up.
    pub high_for: Vec<f64>,
    /// The fundamental of the outlet's voltage, over the cycle before: when it first stood over `rules.jump` after the event,
    /// and for how long at a stretch. A grid rule's voltages are those, and not the voltage of a moment.
    pub first_swell: Option<f64>,
    pub swell: f64,
    /// What the panel gave over the same cycles, and the most that it could have given within the inverter's rating, in watts.
    pub taken: f64,
    pub possible: f64,
    /// The lowest voltage at the panel after the event, and the power sent in each tenth of a second, in watts.
    pub panel_low: f64,
    pub powers: Vec<f64>,
    /// The trace, if it was asked for: time, outlet volts, current, frequency as the guard sees it, the current in the
    /// house's coil, the link's volts, the panel's volts, and the contacts that are closed, 1 for the line's and 2 for the
    /// neutral's.
    pub trace: Vec<[f64; 9]>,
    /// What the control code ordered in each period of the switches, if a trace was asked for.
    pub orders: Vec<Order>,
    /// How the chip did, if the rig ran one, and what it did wrong.
    pub chip: Seen,
    pub notes: Vec<String>,
    /// What the first inverter's watch over the crossings held after each crossing: the time, the finer time of the crossing, the
    /// cycle and the lag in nanoseconds, the half-cycles left of a question, and the cycles in a row that have grown.
    pub watched: Vec<[f64; 6]>,
    /// What the first inverter read at each tick, if a trace was asked for: the time, the two pins at the mains, and whether the
    /// bridge was on.
    pub reads: Vec<[f64; 4]>,
    /// What the first inverter's chip drove, if a pin log was asked for: a row each time that one of the pins changed.
    pub pins: Vec<PinRow>,
}

/// The levels that the chip drives from a moment on: the time, then the lamp, whether the drivers run, the line's and the
/// neutral's relay, and the bridge's four switches, one bit each from the lowest.
#[derive(Clone, Copy)]
pub struct PinRow {
    pub time: f64,
    pub bits: u32,
}

/// The names of the bits of a [`PinRow`], the lowest first, by the net that each pin drives. RUN is 1 while DIS lets the drivers run.
pub const PIN_NETS: [&str; 8] = ["LED", "RUN", "RL1", "RL2", "AH", "AL", "BH", "BL"];

pub fn pin_bits(out: &chip::Out) -> u32 {
    let mut bits = 0;
    for (k, on) in [out.lamp, out.run, out.relays[0], out.relays[1], out.legs[0], out.legs[1], out.legs[2], out.legs[3]].iter().enumerate() {
        if *on {
            bits |= 1 << k;
        }
    }
    bits
}

/// One period: when it starts, how long the switches are on, which way round the bridge is, and what the averaged stage
/// gives: so many watts, and no more than so many amperes.
#[derive(Clone, Copy)]
pub struct Order {
    pub time: f64,
    pub on: f64,
    /// 1, -1, or 0 for a bridge that is off.
    pub side: i8,
    pub watts: f64,
    pub most: f64,
    pub panel: f64,
}

/// The angle and size of the mains at a time, under the event.
struct Mains {
    angle: f64,
    hertz: f64,
}

impl Mains {
    /// Its voltage in each of the next steps, which begin at these times. With nothing `joined` to it, nobody reads that, and it says 0. Its
    /// angle goes on all the same.
    fn volts(&mut self, case: &Case, times: &[f64], h: f64, joined: bool, out: &mut [f64]) {
        for (times, out) in times.chunks(8).zip(out.chunks_mut(8)) {
            let (mut turns, mut sizes, mut mores) = ([0.0; 8], [0.0; 8], [0.0; 8]);
            for k in 0..times.len() {
                (turns[k], sizes[k], mores[k]) = self.turn(case, times[k], h);
            }
            if !joined {
                out.fill(0.0);
                continue;
            }
            let turns = Simd::<f64, 8>::from_array(turns);
            let zero = Simd::<f64, 8>::splat(0.0);
            let fifth = if case.fifth == 0.0 { zero } else { Simd::splat(case.fifth) * (Simd::splat(5.0) * turns).sin() };
            let seventh = if case.seventh == 0.0 { zero } else { Simd::splat(case.seventh) * (Simd::splat(7.0) * turns).sin() };
            let all = (Simd::from_array(sizes) * Simd::splat(case.volts) * Simd::splat(1.4142135623730951) * (turns.sin() + fifth + seventh) + Simd::from_array(mores)).to_array();
            out.copy_from_slice(&all[..out.len()]);
        }
    }

    /// Where in its turn it is at a time, how large it is and what comes on top. Its angle goes on by a step.
    fn turn(&mut self, case: &Case, time: f64, h: f64) -> (f64, f64, f64) {
        let (mut size, mut jump, mut more) = (1.0, 0.0, 0.0);
        match case.event {
            Event::Sags(start, long, part) => {
                if time >= start && time < start + long {
                    size = part;
                }
            }
            Event::Jumps(start, degrees) => {
                if time >= start {
                    jump = degrees / 360.0;
                }
            }
            Event::Slides(start, rate, most) => {
                if time >= start {
                    let moved = rate * (time - start);
                    let limit = if rate < 0.0 { -most } else { most };
                    self.hertz = case.hertz + if (rate < 0.0) == (moved < limit) { limit } else { moved };
                }
            }
            Event::Notches(start, deep) => {
                if time >= start {
                    let at = self.angle * 2.0 - ((self.angle * 2.0) as i64) as f64;
                    if at > 0.23 && at < 0.235 || at > 0.9 && at < 0.905 {
                        more = if (self.angle * 2.0) as i64 % 2 == 0 { -deep } else { deep };
                    }
                }
            }
            Event::Rings(start, volts, hertz) => {
                if time >= start {
                    let since = time - start;
                    more = volts * (-since / 0.004).exp() * (2.0 * PI * hertz * since).sin();
                }
            }
            _ => {}
        }
        self.angle += self.hertz * h;
        (2.0 * PI * (self.angle + jump), size, more)
    }
}

/// The run starts at the end of the five minutes that the inverter waits, with this long still to go.
const WAITS: f64 = 0.1;
/// So many good half-cycles in a row a waiting program has to see for itself, at the end of its wait.
const SEES: u32 = 12;

fn counts(steps: f64) -> u16 {
    let n = steps + 0.5;
    if n < 0.0 { 0 } else if n > 4095.0 { 4095 } else { n as u16 }
}

fn between(value: f64, low: f64, high: f64) -> f64 {
    if value > high { high } else if value < low { low } else { value }
}

/// One contact of a relay: what its coil was last told, and when its contact follows.
#[derive(Clone, Copy)]
struct Blade {
    closed: bool,
    told: bool,
    moves: f64,
}

const OPEN: f64 = 1.0e9;

/// One inverter in the rig: its program, its power stage, its filter and its relays.
struct Unit {
    build: Build,
    set: Settings,
    controller: Controller,
    chip: Option<Joined>,
    dice: Dice,
    command: Command,
    /// Whether the five minutes are over, and whether the guard has let the program start since.
    waited: bool,
    armed: bool,
    next_tick: f64,
    blades: [Blade; 2],
    contacts: [Contact; 2],
    /// The voltage on its own output capacitor. It's the house's voltage while both contacts are closed.
    volts: f64,
    /// The current out of its filter, and the voltage on the link.
    amps: f64,
    link: f64,
    panel: f64,
    /// The panel's voltage as the winding last showed it.
    shown: f64,
    /// What the stage puts into the link in this period.
    into: f64,
    sensed: f64,
    sensed_for: usize,
    out_farads: f64,
    link_farads: f64,
    /// What the panel gives now, in watts.
    given: f64,
    filter: f64,
    filter_ohms: f64,
    /// What stays the same from step to step: the step over its filter, its link's and its output's capacitors, and where its pins at the mains
    /// rest.
    per_filter: f64,
    per_link: f64,
    per_out: f64,
    rests: [f64; 2],
    tripped: Option<f64>,
    last_power: f64,
    began: Option<f64>,
    opened: Option<f64>,
    closings: Vec<(f64, usize, f64)>,
    /// Whether to keep what the program read at each tick: the time, the two pins at the mains, and whether the bridge was on.
    keep: bool,
    reads: Vec<[f64; 4]>,
}

impl Unit {
    fn new(plan: &Plan, set: &Settings, case: &Case, build: Build, seed: u64) -> Unit {
        let chip = match &plan.chip {
            Some(booted) => Some(Joined::new(booted, set, seed)),
            None => None,
        };
        let closed = match case.begins {
            Begins::Feeding => true,
            Begins::Waiting => false,
        };
        let mut blades = [Blade { closed, told: closed, moves: OPEN }; 2];
        for k in 0..2 {
            if plan.relays[k].is_none() {
                blades[k].closed = true;
            }
            match case.contacts[k] {
                Contact::Welded => blades[k].closed = true,
                Contact::Dead => blades[k].closed = false,
                Contact::Good => {}
            }
        }
        Unit {
            build, set: *set, controller: Controller::new(set), chip, dice: Dice::new(seed),
            command: Command { run: false, duty: 0, bridge: false, positive: true, first: false, second: false },
            waited: false, armed: false, next_tick: 0.0, blades, contacts: case.contacts, volts: 0.0, amps: 0.0,
            link: match case.begins { Begins::Feeding => 20.0, Begins::Waiting => 0.0 },
            panel: plan.panel_volts, shown: 0.0, given: 0.0, into: 0.0, sensed: 0.0, sensed_for: 0,
            out_farads: plan.out_farads * build.capacitor, link_farads: plan.link_farads * build.capacitor,
            filter: plan.filter_henries * build.filter_coil, filter_ohms: plan.filter_ohms,
            per_filter: 0.0, per_link: 0.0, per_out: 0.0,
            rests: [plan.line_rest * (1.0 + build.line_rest), plan.line_rest * (1.0 + build.neutral_rest)],
            tripped: None, last_power: 0.0, began: None, opened: None, closings: Vec::new(), keep: false, reads: Vec::new(),
        }
    }

    /// Whether its filter is joined to the house.
    fn joined(&self) -> bool {
        self.blades[0].closed && self.blades[1].closed
    }

    /// How far the two lines stand above the chip's ground, with so many volts between them.
    ///
    /// The dividers alone would hold the ground halfway between the lines, and below that by as much as their pins rest
    /// above it. But a closed contact joins its line to the bridge, and the bridge's diodes hold the ground under that line,
    /// and the link over it.
    fn above_ground(&self, plan: &Plan, volts: f64) -> (f64, f64) {
        let rests = 0.5 * volts - plan.line_lift;
        // Until the rig says that the wait is over, the program has both contacts open, and learns where its pins rest.
        let waits = !self.waited && plan.relays[0].is_some() && plan.relays[1].is_some();
        let (low, high) = match (self.blades[0].closed && !waits, self.blades[1].closed && !waits) {
            (true, true) => if volts < 0.0 { (volts, 0.0) } else { (0.0, volts) },
            (true, false) => (volts, volts),
            (false, true) => (0.0, 0.0),
            (false, false) => (rests, rests),
        };
        let ground = if self.command.bridge { low } else { between(rests, high - self.link - 1.8, low + 0.9) };
        (volts - ground, -ground)
    }

    /// The steps that the two pins at the mains would read with no noise.
    fn at_mains(&self, plan: &Plan, volts: f64) -> (f64, f64) {
        let (line, neutral) = self.above_ground(plan, volts);
        let build = &self.build;
        (
            line * build.line_gain / plan.line_step + self.rests[0] + build.offset,
            neutral * build.neutral_gain / plan.line_step + self.rests[1],
        )
    }

    fn at_panel(&self, plan: &Plan) -> f64 {
        (self.shown - plan.panel_lost * self.build.drop) * self.build.panel_gain / plan.panel_step
    }

    /// The five minutes are over, says the rig, as a debugger would.
    fn begin(&mut self, plan: &Plan, case: &Case, power: f64, sun: f64) {
        self.waited = true;
        let feeding = match case.begins {
            Begins::Feeding => true,
            Begins::Waiting => false,
        };
        // The tracker has found its place, as it would have within some seconds.
        let share = if case.risen < 1.0 { case.risen } else { power };
        let scale = self.set.panel_step as f64 / 1.0e6;
        let start = Start {
            tripped: !feeding,
            good: if feeding { 0 } else { self.set.limits.wait.saturating_sub(SEES) },
            step: if feeding { Step::Feed } else { Step::Rest },
            // One that waits fed before, and its ramp has to begin anew.
            risen: (self.set.ramp as f64 * case.risen) as u32,
            aim: if case.fresh { self.set.hunt.first } else { (plan.best(sun).1 / scale) as u32 },
            base: if feeding && !case.fresh { (65536.0 * share) as u32 } else { 0 },
            own: (5.0e8 / case.hertz / self.build.clock) as u32,
        };
        match &mut self.chip {
            Some(joined) => {
                joined.begin(&start);
                // From here on the rig sets nothing in the program any more.
                joined.hold(false);
            }
            None => start.give(&mut self.controller),
        }
    }

    /// The control code reads, and gives its orders.
    fn tick(&mut self, plan: &Plan, volts: f64) {
        let current = if self.sensed_for == 0 { 0.0 } else { self.sensed / self.sensed_for as f64 };
        self.sensed = 0.0;
        self.sensed_for = 0;
        let noise = plan.noise;
        let (line, neutral) = self.at_mains(plan, volts);
        let panel = self.at_panel(plan);
        let dice = &mut self.dice;
        let reading = Reading {
            line: counts(line + noise * dice.bell()),
            neutral: counts(neutral + noise * dice.bell()),
            current: counts(current * self.build.current_gain / plan.current_step + noise * dice.bell()),
            panel: counts(panel + noise * dice.bell()),
            link: counts(self.link / plan.link_step + noise * dice.bell()),
        };
        if self.keep {
            self.reads.push([0.0, reading.line as f64, reading.neutral as f64, if self.command.bridge { 1.0 } else { 0.0 }]);
        }
        self.command = self.controller.tick(&self.set, reading);
    }

    /// What a period of the switches takes from the panel, and what it brings to the link.
    fn stage(&mut self, plan: &Plan, sun: f64, period: f64) -> (f64, f64, f64) {
        let on = if self.command.run { self.command.duty as f64 / plan.top as f64 * period } else { 0.0 };
        let henry = plan.coil_henries * self.build.coil;
        let peak = self.panel * on / henry;
        let energy = plan.phases * 0.5 * henry * peak * peak * plan.stage_share;
        let most = plan.phases * peak / plan.turns * 0.5;
        let into = energy * plan.switching / (if self.link > 1.0 { self.link } else { 1.0 } + 1.5);
        self.into = if into > most { most } else { into };
        // The winding shows the panel's voltage only while a switch is on. In between, its capacitor empties.
        if on > 3.0e-7 {
            self.shown = self.panel;
        } else {
            self.shown *= plan.panel_fades;
        }
        // The panel gives what it can at its voltage, and the capacitors beside it hold the rest.
        let given = plan.panel_gives(self.panel, sun);
        self.given = given * self.panel;
        self.panel += (given - plan.phases * 0.5 * peak * on * plan.switching) * period / plan.panel_farads;
        self.link -= period * self.link / (plan.link_ohms * self.link_farads);
        (on, energy * plan.switching, most)
    }

    /// Passes the orders on to the relays, and moves the contacts whose time has come. `house` is the house's voltage and
    /// what holds it.
    fn relays(&mut self, plan: &Plan, time: f64, house: &mut f64, house_farads: f64) {
        let told = [self.command.first, self.command.second];
        for k in 0..2 {
            let relay = match &plan.relays[k] {
                Some(relay) => relay,
                None => continue,
            };
            if told[k] != self.blades[k].told {
                self.blades[k].told = told[k];
                let again = plan.tolerance.again * self.dice.from(-1.0, 1.0);
                self.blades[k].moves = time + again + if told[k] { relay.close * self.build.close[k] } else { relay.open * self.build.open[k] };
            }
            if time < self.blades[k].moves {
                continue;
            }
            self.blades[k].moves = OPEN;
            let closes = match self.contacts[k] {
                Contact::Welded => true,
                Contact::Dead => false,
                Contact::Good => self.blades[k].told,
            };
            if closes == self.blades[k].closed {
                continue;
            }
            let was = self.joined();
            self.blades[k].closed = closes;
            if closes {
                self.closings.push((time, k, *house));
                if self.joined() {
                    // Two capacitors share their charge at once. The rush between them is the circuit check's.
                    *house = (*house * house_farads + self.volts * self.out_farads) / (house_farads + self.out_farads);
                }
            } else {
                if was {
                    self.volts = *house;
                }
                if self.tripped.is_some() && self.opened.is_none() {
                    self.opened = Some(time);
                }
            }
        }
        if !self.joined() {
            // What the dividers pass while the bridge's diodes hold the ground up ends in the link.
            let (line, neutral) = self.above_ground(plan, *house);
            let leak = (line + neutral - 2.0 * plan.line_lift) / plan.line_ohms;
            if leak > 0.0 {
                self.link += leak * plan.period() / self.link_farads;
            }
        }
    }

    /// One short step of the bridge and the filter against this voltage. Gives what flows through the bridge's shunt.
    fn step(&mut self, plan: &Plan, volts: f64) -> f64 {
        let side = if self.command.positive { 1.0 } else { -1.0 };
        let on = self.command.bridge;
        // The bridge: its switches join the link to the filter either way round. With them off, its diodes let current only
        // back into the link.
        let applied = if on {
            side * self.link - plan.bridge_ohms * self.amps
        } else if self.amps > 0.0 {
            -self.link - 1.8
        } else if self.amps < 0.0 {
            self.link + 1.8
        } else if volts > self.link + 1.8 {
            self.link + 1.8
        } else if volts < -self.link - 1.8 {
            -self.link - 1.8
        } else {
            volts
        };
        let was = self.amps;
        self.amps += self.per_filter * (applied - self.filter_ohms * self.amps - volts);
        if !on && was * self.amps < 0.0 {
            self.amps = 0.0;
        }
        let drawn = if on { side * self.amps } else if self.amps < 0.0 { self.amps } else { -self.amps };
        self.link += self.per_link * (self.into - drawn);
        if self.link < -0.7 {
            self.link = -0.7;
        }
        self.link = held(&plan.link_surge, self.link, self.per_link);
        self.sensed += drawn;
        self.sensed_for += 1;
        drawn
    }

    /// The chip runs on for one short step, and what it drives counts from the next step on.
    fn chip_step(&mut self, plan: &Plan, case: &Case, power: f64, sun: f64, h: f64, time: f64, volts: f64, drawn: f64) {
        let (line, neutral) = self.at_mains(plan, volts);
        let panel = self.at_panel(plan);
        let current = drawn * self.build.current_gain / plan.current_step;
        let link = self.link / plan.link_step;
        let begins = !self.waited && time >= WAITS;
        let mut now = false;
        if let Some(joined) = &mut self.chip {
            joined.run(h / self.build.clock, &Pins { line, neutral, current, panel, link });
            now = begins && joined.fresh;
            if self.keep && joined.fresh {
                let read = joined.last().read;
                self.reads.push([time, read[0] as f64, read[1] as f64, if self.command.bridge { 1.0 } else { 0.0 }]);
            }
        }
        if now {
            self.begin(plan, case, power, sun);
        }
        if let Some(joined) = &mut self.chip {
            let order = joined.command(plan.top);
            self.command = Command { duty: self.command.duty, ..order };
        }
        self.watch(time);
    }

    /// Notes the moment at which the guard trips, once it has let the program start.
    fn watch(&mut self, time: f64) {
        let tripped = match &self.chip {
            Some(joined) => joined.tripped(),
            None => self.controller.guard.tripped,
        };
        if self.waited && !tripped {
            self.armed = true;
        }
        if self.armed && tripped && self.tripped.is_none() {
            self.tripped = Some(time);
        }
    }

    fn hertz(&self) -> f64 {
        match &self.chip {
            Some(joined) => joined.beside.hertz(),
            None => self.controller.hertz(),
        }
    }

    /// What its watch over the crossings holds. On the chip, the code beside it holds the same.
    fn watched(&self) -> (i32, i32, i32, u32, u32) {
        match &self.chip {
            Some(joined) => joined.beside.watched(),
            None => self.controller.watched(),
        }
    }
}

/// The volts that are left of `volts` once the varistor has taken its part of a capacitor's charge, over a step of `share`
/// seconds for each farad.
fn held(surge: &Option<Surge>, volts: f64, share: f64) -> f64 {
    let surge = match surge {
        Some(surge) => surge,
        None => return volts,
    };
    let size = if volts < 0.0 { -volts } else { volts };
    if size < 0.7 * surge.knee {
        return volts;
    }
    let steep = surge.steep;
    // v + share * i(v) = size. The curve bends one way only, so Newton's steps from above never overshoot.
    let mut v = size;
    for _ in 0..40 {
        let amps = surge.amps * (v / surge.clamp).powf(steep);
        let off = v + share * amps - size;
        let next = v - off / (1.0 + share * amps * steep / v);
        if v - next < 1.0e-6 * size {
            v = next;
            break;
        }
        v = next;
    }
    if volts < 0.0 { -v } else { v }
}

/// The motor's state: what its three windings have gathered, in volt seconds, and its speed in radians a second. A motor with
/// a second winding has what that has gathered too, and the voltage on its capacitor.
struct Motor {
    plan: MotorPlan,
    stator: f64,
    along: f64,
    across: f64,
    speed: f64,
    aux: f64,
    charge: f64,
}

impl Motor {
    fn new(plan: &MotorPlan) -> Motor {
        Motor { plan: *plan, stator: 0.0, along: 0.0, across: 0.0, speed: plan.speed, aux: 0.0, charge: 0.0 }
    }

    /// One short step at this voltage. Gives the current that it takes.
    ///
    /// The one stator winding, and the rotor as two windings, along it and across it. The turning rotor couples those two, and
    /// that is what keeps the voltage up when the mains is gone.
    fn step(&mut self, h: f64, volts: f64) -> f64 {
        if self.plan.aux.is_some() {
            return self.step_both(h, volts);
        }
        let p = &self.plan;
        let apart = p.stator_henries * p.rotor_henries - p.shared * p.shared;
        let amps = (p.rotor_henries * self.stator - p.shared * self.along) / apart;
        let along = (p.stator_henries * self.along - p.shared * self.stator) / apart;
        let across = self.across / p.rotor_henries;
        let turns = p.pairs * self.speed;
        self.stator += h * (volts - p.stator * amps);
        let next = self.along + h * (-p.rotor * along - turns * self.across);
        self.across += h * (-p.rotor * across + turns * self.along);
        self.along = next;
        let torque = p.pairs * p.shared * (-amps * across);
        // A fan or a pump: its load goes with the square of the speed.
        let part = self.speed / p.speed;
        self.speed += h * (torque - p.torque * part * part) / p.inertia;
        if self.speed < 0.0 {
            self.speed = 0.0;
        }
        amps
    }

    /// The same, for a motor with a second winding across the first and a capacitor in series with it. That winding and the
    /// rotor across it share `turns` times the main winding's field. Gives the current of both windings.
    fn step_both(&mut self, h: f64, volts: f64) -> f64 {
        let p = &self.plan;
        let (ohms, leak, turns, farads) = match &p.aux {
            Some(second) => (second.ohms, second.leak, second.turns, second.farads),
            None => (0.0, 0.0, 0.0, 1.0),
        };
        let apart = p.stator_henries * p.rotor_henries - p.shared * p.shared;
        let amps = (p.rotor_henries * self.stator - p.shared * self.along) / apart;
        let along = (p.stator_henries * self.along - p.shared * self.stator) / apart;
        // Its current leads that of the main winding. It is joined so that the field that this makes turns the way the rotor runs.
        let ratio = -turns;
        let shared = ratio * p.shared;
        let own = leak + ratio * shared;
        let apart = own * p.rotor_henries - shared * shared;
        let aux = (p.rotor_henries * self.aux - shared * self.across) / apart;
        let across = (own * self.across - shared * self.aux) / apart;
        let turns = p.pairs * self.speed;
        self.stator += h * (volts - p.stator * amps);
        self.aux += h * (volts - ohms * aux - self.charge);
        self.charge += h * aux / farads;
        let next = self.along + h * (-p.rotor * along - turns * self.across);
        self.across += h * (-p.rotor * across + turns * self.along);
        self.along = next;
        // The second winding's current counts at its turns, across the rotor's current along the first.
        let torque = p.pairs * p.shared * (ratio * aux * along - amps * across);
        let part = self.speed / p.speed;
        let load = if p.law > 0.0 { p.torque * part.powf(p.law) } else { p.torque };
        self.speed += h * (torque - load) / p.inertia;
        if self.speed < 0.0 {
            self.speed = 0.0;
        }
        amps + aux
    }
}

/// A fan or a pump behind its own drive: the voltage on the capacitor after the rectifier, and whether the drive runs.
struct Drive {
    plan: DrivePlan,
    volts: f64,
    runs: bool,
}

impl Drive {
    /// One short step at this voltage. Gives the current that the rectifier takes. Two of its diodes carry it at a time.
    fn step(&mut self, h: f64, volts: f64) -> f64 {
        let p = &self.plan;
        let size = if volts < 0.0 { -volts } else { volts };
        let amps = if size > self.volts + 1.8 { (size - self.volts - 1.8) / p.ohms } else { 0.0 };
        if self.runs && self.volts < p.least {
            self.runs = false;
        }
        if !self.runs && self.volts > p.again {
            self.runs = true;
        }
        let taken = if self.runs { p.watts / self.volts } else { 0.0 };
        self.volts += h * (amps - taken) / p.farads;
        if self.volts < 0.0 {
            self.volts = 0.0;
        }
        if volts < 0.0 { -amps } else { amps }
    }
}

/// What a drive takes once it runs evenly, in watts and in watts that only swing to and fro, and the drive as it is then.
fn rectified(plan: &DrivePlan, volts: f64, hertz: f64, phase: f64) -> (f64, f64, Drive) {
    // Its capacitor starts at the plan's share of the peak, near where it runs, so that the cycles below settle it.
    let mut drive = Drive { plan: *plan, volts: 1.4142135623730951 * volts * plan.start, runs: true };
    let h = 2.0e-6;
    let cycles = 30;
    let steps = (cycles as f64 / hertz / h) as usize;
    let tail = (10.0 / hertz / h) as usize;
    let (mut real, mut swing) = (0.0, 0.0);
    for k in 0..steps {
        let angle = 2.0 * PI * (phase + hertz * k as f64 * h);
        let v = 1.4142135623730951 * volts * angle.sin();
        let amps = drive.step(h, v);
        if k + tail >= steps {
            real += v * amps;
            swing -= 1.4142135623730951 * volts * angle.cos() * amps;
        }
    }
    (real / tail as f64, swing / tail as f64, drive)
}

/// What a motor takes once it runs evenly, in watts, and in watts that only swing to and fro, and the motor as it is then, at
/// the start of a cycle.
fn settled(plan: &MotorPlan, volts: f64, hertz: f64, phase: f64) -> (f64, f64, Motor) {
    let mut motor = Motor::new(plan);
    let h = 2.0e-5;
    let cycles = 180;
    let steps = (cycles as f64 / hertz / h) as usize;
    let tail = (30.0 / hertz / h) as usize;
    let (mut real, mut swing) = (0.0, 0.0);
    for k in 0..steps {
        let angle = 2.0 * PI * (phase + hertz * k as f64 * h);
        let v = 1.4142135623730951 * volts * angle.sin();
        let amps = motor.step(h, v);
        if k + tail >= steps {
            real += v * amps;
            swing -= 1.4142135623730951 * volts * angle.cos() * amps;
        }
    }
    (real / tail as f64, swing / tail as f64, motor)
}

/// The house: its voltage, and what hangs on it.
struct House {
    volts: f64,
    ohms: f64,
    henries: f64,
    farads: f64,
    coil: f64,
    /// Over this current its iron is full, and the coil holds much less.
    full: f64,
    motor: Option<Motor>,
    drive: Option<Drive>,
}

/// The iron of a house's motors and transformers is full at this many times the peak that the mains bring it to. Then a coil
/// has this part of its henries left. Both are guesses: sheets say 1.2 to 2, and a hundredth or less.
const FULL: f64 = 1.5;
const LEFT: f64 = 0.02;

/// Nothing is without some capacitance, if only that of the varistor and the wires.
fn least_farads(plan: &Plan) -> f64 {
    1.0e-10 + match &plan.surge { Some(surge) => surge.farads, None => 0.0 }
}

impl House {
    /// The load is tuned for the power that the inverters send out, at the voltage of the mains.
    fn new(plan: &Plan, case: &Case) -> House {
        let more = match &case.second { Some((_, part)) => 1.0 + *part, None => 1.0 };
        let watts = plan.watts * case.power * more;
        let round = 2.0 * PI * case.hertz;
        let square = case.volts * case.volts;
        let swing = case.quality * watts;
        let (mut real, mut coil) = (watts * case.real, swing * (1.0 + case.reactive));
        let mut motor = None;
        if let Some(one) = turning(plan, case.motor) {
            let (takes, swings, ran) = settled(&one, case.volts, case.hertz, case.phase);
            real -= takes;
            coil -= swings;
            motor = Some(ran);
        }
        let mut drive = None;
        if let (Machine::Drive, Some(one)) = (case.motor, &plan.drive) {
            let (takes, swings, ran) = rectified(one, case.volts, case.hertz, case.phase);
            real -= takes;
            coil -= swings;
            drive = Some(ran);
        }
        // What the motor takes by itself is already more than the load should be: then it is all there is.
        let mut farads = swing / (round * square);
        // At -1 there is no coil at all. A tiny one would be a coil of many henries, which no house has, and it would swing.
        let none = case.reactive <= -1.0 && case.motor == Machine::None;
        if coil < 0.01 * watts && !none {
            farads += (0.01 * watts - coil) / (round * square);
            coil = 0.01 * watts;
        }
        House {
            volts: 0.0, ohms: if real > 1.0 { square / real } else { square }, henries: if none { 1.0e12 } else { square / (round * coil) },
            farads: farads + least_farads(plan), coil: 0.0, motor, drive,
            full: if case.iron { FULL * 1.4142135623730951 * coil / case.volts } else { 1.0e12 },
        }
    }

    /// What is left at the blades of the plug: the dividers and the varistor.
    fn pulled(&mut self, plan: &Plan) {
        self.ohms = 2.0 * plan.line_ohms;
        self.henries = 1.0e12;
        self.farads = least_farads(plan);
        self.coil = 0.0;
        self.motor = None;
        self.drive = None;
    }
}

/// The light at a time, as a part of full light.
fn light(case: &Case, sun: f64, time: f64) -> f64 {
    match case.event {
        Event::Clouds(at, rate, to, long) if time >= at => {
            let gone = rate * (time - at);
            let back = rate * (time - at - long) - (sun - to);
            let down = if sun - gone < to { to } else { sun - gone };
            if back <= 0.0 { down } else if to + back > sun { sun } else { to + back }
        }
        _ => sun,
    }
}

/// Runs one case. `steps` is how many solver steps there are in a period of the switches.
pub fn run(plan: &Plan, set: &Settings, case: &Case, trace: bool) -> Outcome {
    run_with(plan, set, case, trace, 5)
}

pub fn run_with(plan: &Plan, set: &Settings, case: &Case, trace: bool, steps: usize) -> Outcome {
    run_logged(plan, set, case, trace, steps, false)
}

/// The same, and with `pins` it notes each change of what the chip drives.
pub fn run_logged(plan: &Plan, set: &Settings, case: &Case, trace: bool, steps: usize, pins: bool) -> Outcome {
    let careful = match &plan.chip {
        Some(booted) => booted.chip.careful,
        None => false,
    };
    // The chip runs ahead of the circuit, and that is a matter of speed alone. What it can't follow so is taken again step by step.
    match run_so(plan, set, case, trace, steps, pins, !careful) {
        Some(outcome) => outcome,
        None => match run_so(plan, set, case, trace, steps, pins, false) {
            Some(outcome) => outcome,
            None => unreachable!(),
        },
    }
}

/// One run, with the chip ahead of the circuit or step by step with it. Nothing if the chip lost its way ahead.
fn run_so(plan: &Plan, set: &Settings, case: &Case, trace: bool, steps: usize, pins: bool, ahead: bool) -> Option<Outcome> {
    let period = plan.period();
    let h = period / steps as f64;
    // With a tracker, the light sets the power, and the program finds it. Without one, the program is told.
    let hunts = set.hunt.gain > 0;
    let mut units = Vec::new();
    let mut add = |build: Build, power: f64, seed: u64| {
        let mut settings = *set;
        let sun;
        if hunts {
            sun = if case.sun > 0.0 { case.sun } else { plan.sun_for(case.power * power) };
        } else {
            settings.drive = (set.drive as f64 * case.power * power) as u32;
            // It can't find the best point, so in just enough light it would pull the panel down. The case says when it has to.
            sun = if case.sun > 0.0 { case.sun } else { 1.0 };
        }
        units.push((Unit::new(plan, &settings, case, build, seed), case.power * power, sun));
    };
    add(case.build, 1.0, case.seed);
    if let Some((build, power)) = case.second {
        add(build, power, case.seed.wrapping_add(77));
    }
    units[0].0.keep = trace;
    for (unit, _, _) in &mut units {
        (unit.per_filter, unit.per_link, unit.per_out) = (h / unit.filter, h / unit.link_farads, h / unit.out_farads);
    }
    if ahead {
        for (unit, _, _) in &mut units {
            let long = h / unit.build.clock;
            if let Some(joined) = &mut unit.chip {
                joined.go_ahead(long);
            }
        }
    }

    let mut mains = Mains { angle: case.phase, hertz: case.hertz };
    let mut house = House::new(plan, case);
    let mut grid = 0.0f64;
    let mut closed = true;
    let opens = starts(case.event, case.ends);
    let (islands, unplugs) = match case.event {
        Event::Opens(_) => (true, false),
        Event::Unplugged(_) => (true, true),
        _ => (false, false),
    };

    let mut time = 0.0;
    let mut result = Outcome {
        tripped: None, last_power: 0.0, began: None, opened: None, closings: Vec::new(), flaw: Flaw::Nothing, link_alone: 0.0,
        distortion: 0.0, sent: 0.0, power_factor: 0.0, amps: 0.0, direct: 0.0, peak: 0.0, link_peak: 0.0, last_volts: 0.0, first_high: None, last_high: 0.0, high_for: vec![0.0; plan.surges.len()], first_swell: None, swell: 0.0, taken: 0.0,
        possible: 0.0, panel_low: plan.panel_open, powers: Vec::new(), trace: Vec::new(), orders: Vec::new(), chip: UNSEEN, notes: Vec::new(),
        watched: Vec::new(), reads: Vec::new(), pins: Vec::new(),
    };
    let mut driven = u32::MAX;
    let mut seen_watch = (0i32, 0i32, 0i32, 0u32, 0u32);
    // The current over the last whole cycles before the event, for its harmonics.
    let window = if let Event::Clouds(_, _, _, _) = case.event { opens } else { opens - case.cycles / case.hertz };
    let until = if let Event::Clouds(_, _, _, _) = case.event { case.ends } else { opens };
    let rated = plan.draws(1.0);
    let (mut c1, mut s1, mut squares, mut volt_squares, mut work, mut sum, mut taken) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0usize);
    let mut periods = 0usize;
    let (mut tenth, mut sums) = (0.1, 0.0);
    let mut kept = 0usize;
    // The last cycle of the outlet's voltage, against a sine and a cosine of the rated frequency.
    let cycle = (1.0 / (plan.hertz * period) + 0.5) as usize;
    // The same turns come by in each cycle.
    let mut circle = vec![(0.0f64, 0.0f64); cycle];
    for (k, point) in circle.iter_mut().enumerate() {
        let turn = 2.0 * PI * k as f64 / cycle as f64;
        *point = (turn.cos(), turn.sin());
    }
    let (mut ring, mut place, mut along, mut across, mut swells) = (vec![(0.0f64, 0.0f64); cycle], 0usize, 0.0f64, 0.0f64, 0.0f64);
    let feeding = match case.begins {
        Begins::Feeding => true,
        Begins::Waiting => false,
    };
    // The house's voltage when the last period of the switches began.
    let mut was = house.volts;
    let (per_mains, mains_ohms) = (h / (plan.mains_henries * case.weak), plan.mains_ohms * case.weak);
    // For each step of a period: when it begins, the mains' voltage, and a cosine and a sine of the case's frequency.
    let (mut times, mut sources, mut waves) = (vec![0.0f64; steps], vec![0.0f64; steps], vec![(0.0f64, 0.0f64); steps]);
    while time < case.ends {
        let mut node = house.farads;
        let before = was;
        was = house.volts;
        for (unit, power, full) in &mut units {
            let sun = light(case, *full, time);
            if let Some(joined) = &mut unit.chip {
                unit.command = joined.command(plan.top);
            } else if time >= unit.next_tick {
                // The chip's timer reads the pins between two of the rig's steps, and not at the next of them.
                let late = (time - unit.next_tick) / period;
                let volts = if late < 1.0 { house.volts + (before - house.volts) * late } else { house.volts };
                unit.next_tick += plan.tick * unit.build.clock;
                if !unit.waited && time >= WAITS {
                    unit.begin(plan, case, *power, sun);
                }
                unit.tick(plan, volts);
                if unit.keep {
                    let last = unit.reads.len() - 1;
                    unit.reads[last][0] = time;
                }
                unit.watch(time);
            }
            if !unit.joined() && unit.began.is_none() && unit.link > result.link_alone {
                result.link_alone = unit.link;
            }
            if unit.command.run && unit.began.is_none() {
                unit.began = Some(time);
            }
            let (on, gives, most) = unit.stage(plan, sun, period);
            if trace && result.orders.len() == result.trace.len() * 10 + kept % 10 {
                let side = if !unit.command.bridge { 0 } else if unit.command.positive { 1 } else { -1 };
                result.orders.push(Order { time, on, side, watts: gives, most, panel: unit.panel });
            }
            if time >= window && time < until {
                result.taken += unit.given;
                let best = plan.best(sun).0;
                result.possible += if best < rated { best } else { rated };
            }
        }
        if time >= window && time < until {
            periods += 1;
        }
        // A run that begins in the middle holds its relays closed until the program knows of it.
        for k in 0..units.len() {
            let mut others = house.farads;
            for other in 0..units.len() {
                if other != k && units[other].0.joined() {
                    others += units[other].0.out_farads;
                }
            }
            let unit = &mut units[k].0;
            if let (Event::Drops(at), 0) = (case.event, k) {
                if time >= at && unit.blades[0].closed {
                    unit.contacts[0] = Contact::Dead;
                    unit.blades[0].moves = time;
                }
            }
            if unit.waited || !feeding {
                unit.relays(plan, time, &mut house.volts, others);
            }
        }
        if islands && closed && time >= opens {
            closed = false;
            grid = 0.0;
            if unplugs {
                house.pulled(plan);
            }
            node = house.farads;
        }
        for (unit, _, _) in &units {
            if unit.joined() {
                node += unit.out_farads;
            }
        }
        let mut then = time;
        for at in &mut times {
            *at = then;
            then += h;
        }
        mains.volts(case, &times, h, closed, &mut sources);
        if time < until && then >= window {
            for (times, waves) in times.chunks(8).zip(waves.chunks_mut(8)) {
                let mut angles = [0.0; 8];
                for k in 0..times.len() {
                    angles[k] = 2.0 * PI * case.hertz * times[k];
                }
                let angles = Simd::<f64, 8>::from_array(angles);
                let (cos, sin) = (angles.cos().to_array(), angles.sin().to_array());
                for k in 0..times.len() {
                    waves[k] = (cos[k], sin[k]);
                }
            }
        }
        let (per_node, damped) = (h / node, 1.0 + h / (node * house.ohms));
        let (per_coil, per_full) = (h / house.henries, h / (house.henries * LEFT));
        for k in 0..steps {
            let source = sources[k];
            let volts = house.volts;
            let mut sent = 0.0;
            for (unit, power, full) in &mut units {
                let joined = unit.joined();
                let drawn = unit.step(plan, if joined { volts } else { unit.volts });
                if joined {
                    sent += unit.amps;
                    if unit.amps * volts > 0.5 {
                        unit.last_power = time;
                    }
                } else {
                    unit.volts += unit.per_out * (unit.amps - unit.volts / plan.bleed_ohms);
                }
                if unit.chip.is_some() {
                    unit.chip_step(plan, case, *power, light(case, *full, time), h, time, volts, drawn);
                }
            }
            if pins {
                if let Some(joined) = &units[0].0.chip {
                    let bits = pin_bits(&joined.out());
                    if bits != driven {
                        driven = bits;
                        result.pins.push(PinRow { time, bits });
                    }
                }
            }
            let full = house.coil > house.full || house.coil < -house.full;
            house.coil += (if full { per_full } else { per_coil }) * volts;
            let mut takes = house.coil;
            if let Some(motor) = &mut house.motor {
                takes += motor.step(h, volts);
            }
            if let Some(drive) = &mut house.drive {
                takes += drive.step(h, volts);
            }
            if closed {
                grid += per_mains * (source - mains_ohms * grid - volts);
            }
            house.volts = held(&plan.surge, (volts + per_node * (sent + grid - takes)) / damped, per_node);

            let volts = house.volts;
            sums += sent * volts * h;
            if time >= tenth {
                result.powers.push(sums * 10.0);
                sums = 0.0;
                tenth += 0.1;
            }
            if time >= window && time < until {
                c1 += sent * waves[k].0;
                s1 += sent * waves[k].1;
                squares += sent * sent;
                volt_squares += volts * volts;
                work += sent * volts;
                sum += sent;
                taken += 1;
            }
            if time >= opens {
                if units[0].0.panel < result.panel_low {
                    result.panel_low = units[0].0.panel;
                }
                let size = if volts < 0.0 { -volts } else { volts };
                if size > result.peak {
                    result.peak = size;
                }
                if size > plan.rules.touch {
                    result.last_volts = time;
                }
                for (bound, long) in plan.surges.iter().zip(result.high_for.iter_mut()) {
                    if size > bound.0 {
                        *long += h;
                    }
                }
                if size > plan.rules.jump * plan.volts * std::f64::consts::SQRT_2 {
                    result.last_high = time;
                    if result.first_high.is_none() {
                        result.first_high = Some(time);
                    }
                }
                for (unit, _, _) in &units {
                    if unit.link > result.link_peak {
                        result.link_peak = unit.link;
                    }
                }
            }
            time += h;
        }
        let now = (house.volts * circle[place].0, house.volts * circle[place].1);
        along += now.0 - ring[place].0;
        across += now.1 - ring[place].1;
        ring[place] = now;
        place = if place + 1 == cycle { 0 } else { place + 1 };
        let fundamental = 1.4142135623730951 * (along * along + across * across).sqrt() / cycle as f64;
        if time >= opens && fundamental >= plan.rules.jump * plan.volts {
            if result.first_swell.is_none() {
                result.first_swell = Some(time);
            }
            swells += period;
            if swells > result.swell {
                result.swell = swells;
            }
        } else {
            swells = 0.0;
        }
        let unit = &units[0].0;
        let watch = unit.watched();
        if watch.0 != seen_watch.0 || watch.1 != seen_watch.1 {
            seen_watch = watch;
            result.watched.push([time, watch.0 as f64, watch.1 as f64, watch.2 as f64, watch.3 as f64, watch.4 as f64]);
        }
        if trace {
            kept += 1;
            if kept % 10 == 0 {
                let contacts = if unit.blades[0].closed { 1.0 } else { 0.0 } + if unit.blades[1].closed { 2.0 } else { 0.0 };
                result.trace.push([time, house.volts, unit.amps, unit.hertz(), house.coil, unit.link, unit.panel, contacts, match (&house.motor, &house.drive) { (Some(motor), _) => motor.speed, (None, Some(drive)) => drive.volts, _ => 0.0 }]);
            }
        }
        let mut over = !trace;
        for (unit, _, _) in &units {
            if let Some(joined) = &unit.chip {
                if joined.lost_way() {
                    return None;
                }
            }
            match unit.tripped {
                Some(at) => over = over && time > at + case.after,
                None => over = false,
            }
        }
        if over {
            break;
        }
    }
    // With two, the one that lets go last counts.
    let mut first = true;
    result.reads = units[0].0.reads.clone();
    for (unit, _, _) in units {
        let later = match (unit.tripped, result.tripped) {
            (Some(one), Some(other)) => Some(if one > other { one } else { other }),
            (one, _) if first => one,
            _ => None,
        };
        result.tripped = later;
        if unit.last_power > result.last_power {
            result.last_power = unit.last_power;
        }
        if first {
            result.began = unit.began;
            result.opened = unit.opened;
            result.flaw = match &unit.chip {
                Some(joined) => joined.beside.relays.flaw,
                None => unit.controller.relays.flaw,
            };
            result.closings = unit.closings;
        }
        if let Some(mut joined) = unit.chip {
            joined.end();
            result.chip.add(&joined.seen);
            for note in joined.notes() {
                result.notes.push(note);
            }
        }
        first = false;
    }
    if taken > 0 {
        let n = taken as f64;
        let first = (c1 * c1 + s1 * s1) * 2.0 / (n * n);
        let all = squares / n;
        // IEEE 1547 counts everything but the fundamental against the rated current, not against the current of the run.
        let rated = plan.watts / plan.volts;
        result.distortion = if all > first { (all - first).sqrt() / rated } else { 0.0 };
        result.sent = work / n;
        result.power_factor = work / n / (all * volt_squares / n).sqrt();
        result.amps = all.sqrt();
        result.direct = sum / n;
    }
    if periods > 0 {
        result.taken /= periods as f64;
        result.possible /= periods as f64;
    }
    Some(result)
}

/// How long the island lived after the switch opened, in seconds, or `None` if the inverter still ran at the end.
pub fn lived(case: &Case, outcome: &Outcome) -> Option<f64> {
    let opens = match case.event {
        Event::Opens(at) => at,
        Event::Unplugged(at) => at,
        _ => return None,
    };
    match outcome.tripped {
        Some(at) => {
            let last = if outcome.last_power > at { outcome.last_power } else { at };
            Some(if last > opens { last - opens } else { 0.0 })
        }
        None => None,
    }
}
