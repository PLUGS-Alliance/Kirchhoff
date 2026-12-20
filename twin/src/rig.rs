//! The test rig: the power stage, its filter and its bridge, the mains, and a house load that can keep an island alive.
//!
//! It runs the very control code of the `control` crate, tick by tick, against a circuit in floating point. The power
//! stage is averaged over each period of its switches, and everything after it is solved every two microseconds.
//! None of this is proved. The circuit room has ngspice solve the worst runs again, as a second opinion.

use crate::plan::Plan;
use crate::soc::{Joined, Seen, UNSEEN};
use control::{Command, Controller, Guard, Reading, Settings};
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
}

/// One run. The load's numbers are those of the standard island test: how its power and its reactive power stand to the
/// inverter's, and its quality factor.
#[derive(Clone, Copy)]
pub struct Case {
    pub power: f64,
    pub real: f64,
    pub reactive: f64,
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
    }
}

/// What came of a run.
#[derive(Clone)]
pub struct Outcome {
    /// When the guard tripped, and when the last power went out, from the start of the run.
    pub tripped: Option<f64>,
    pub last_power: f64,
    /// Everything but the fundamental in the current, as a part of the rated current, over the last whole cycles before
    /// the event, and the power sent out.
    pub distortion: f64,
    pub sent: f64,
    pub power_factor: f64,
    /// The highest voltage at the outlet and on the link after the event.
    pub peak: f64,
    pub link_peak: f64,
    /// The trace, if it was asked for: time, outlet volts, current, frequency as the guard sees it, and the current in
    /// the house's coil.
    pub trace: Vec<[f64; 5]>,
    /// What the control code ordered in each period of the switches, if a trace was asked for.
    pub orders: Vec<Order>,
    /// How the chip did, if the rig ran one, and what it did wrong.
    pub chip: Seen,
    pub notes: Vec<String>,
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
    fn volts(&mut self, case: &Case, time: f64, h: f64) -> f64 {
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
        let turn = 2.0 * PI * (self.angle + jump);
        size * case.volts * 1.4142135623730951
            * (turn.sin() + case.fifth * (5.0 * turn).sin() + case.seventh * (7.0 * turn).sin()) + more
    }
}

/// The run starts at the end of the five minutes that the inverter waits, with this long still to go.
const WAITS: f64 = 0.1;

fn counts(volts: f64, step: f64) -> u16 {
    let n = volts / step + 0.5;
    if n < 0.0 { 0 } else if n > 4095.0 { 4095 } else { n as u16 }
}

/// Runs one case. `steps` is how many solver steps there are in a period of the switches.
pub fn run(plan: &Plan, set: &Settings, case: &Case, trace: bool) -> Outcome {
    run_with(plan, set, case, trace, 5)
}

pub fn run_with(plan: &Plan, set: &Settings, case: &Case, trace: bool, steps: usize) -> Outcome {
    let build = &case.build;
    let period = 1.0 / plan.switching;
    let h = period / steps as f64;
    let mut dice = Dice::new(case.seed);
    let mut settings = *set;
    settings.drive = (set.drive as f64 * case.power) as u32;

    // The load is tuned for the power that the inverter sends out, at the voltage of the mains.
    let watts = plan.watts * case.power;
    let round = 2.0 * PI * case.hertz;
    let ohms = case.volts * case.volts / (watts * case.real);
    let farads = case.quality * watts / (round * case.volts * case.volts);
    let henries = case.volts * case.volts / (round * case.quality * watts * (1.0 + case.reactive));

    let out_farads = plan.out_farads * build.capacitor;
    let node = out_farads + farads;
    let link_farads = plan.link_farads * build.capacitor;
    let filter = plan.filter_henries * build.filter_coil;

    let mut mains = Mains { angle: case.phase, hertz: case.hertz };
    let mut controller = Controller::new(&settings);
    let mut chip = match &plan.chip {
        Some(booted) => Some(Joined::new(booted, &settings, case.seed)),
        None => None,
    };
    let mut waited = false;
    let mut command = Command { run: false, duty: 0, bridge: false, positive: true };

    let (mut volts, mut coil, mut grid, mut sent_current, mut link) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 20.0f64);
    let mut panel = plan.panel_volts;
    let mut closed = true;
    let opens = match case.event {
        Event::Opens(at) => at,
        Event::Sags(at, _, _) => at,
        Event::Jumps(at, _) => at,
        Event::Slides(at, _, _) => at,
        Event::Notches(at, _) => at,
        Event::Rings(at, _, _) => at,
        Event::None => case.ends,
    };
    let islands = match case.event {
        Event::Opens(_) => true,
        _ => false,
    };

    let tick = plan.tick * build.clock;
    let mut next_tick = 0.0;
    let mut time = 0.0;
    let mut result = Outcome {
        tripped: None, last_power: 0.0, distortion: 0.0, sent: 0.0, power_factor: 0.0, peak: 0.0, link_peak: 0.0,
        trace: Vec::new(), orders: Vec::new(), chip: UNSEEN, notes: Vec::new(),
    };
    // The current over the last six whole cycles before the event, for its harmonics.
    let cycles = 6.0;
    let window = opens - cycles / case.hertz;
    let (mut c1, mut s1, mut squares, mut volt_squares, mut work, mut taken) = (0.0, 0.0, 0.0, 0.0, 0.0, 0usize);
    let (mut sensed, mut sensed_for) = (0.0f64, 0usize);
    let mut kept = 0usize;
    while time < case.ends {
        if let Some(joined) = &mut chip {
            command = joined.command(plan.top);
        } else if time >= next_tick {
            next_tick += tick;
            let noise = plan.noise;
            let current = if sensed_for == 0 { 0.0 } else { sensed / sensed_for as f64 };
            sensed = 0.0;
            sensed_for = 0;
            let reading = Reading {
                line: counts(volts * build.line_gain + (build.offset + noise * dice.bell()) * plan.line_step, plan.line_step),
                neutral: counts(-volts * build.neutral_gain + noise * dice.bell() * plan.line_step, plan.line_step),
                current: counts(current * build.current_gain + noise * dice.bell() * plan.current_step, plan.current_step),
                panel: counts((panel - plan.panel_lost * build.drop) * build.panel_gain + noise * dice.bell() * plan.panel_step, plan.panel_step),
            };
            if !waited && time >= WAITS {
                // Five minutes of good mains have passed. It starts here.
                waited = true;
                controller.guard = Guard { tripped: false, far: 0, near: 0, good: 0 };
            }
            command = controller.tick(&settings, reading);
            if waited && controller.guard.tripped && result.tripped.is_none() {
                result.tripped = Some(time);
            }
        }
        // One period of the switches: what they take from the panel comes to the link.
        let on = if command.run { command.duty as f64 / plan.top as f64 * period } else { 0.0 };
        let henry = plan.coil_henries * build.coil;
        let peak = panel * on / henry;
        let energy = plan.phases * 0.5 * henry * peak * peak * plan.stage_share;
        let most = plan.phases * peak / plan.turns * 0.5;
        let into = energy * plan.switching / (if link > 1.0 { link } else { 1.0 } + 1.5);
        let into = if into > most { most } else { into };
        if trace {
            let side = if !command.bridge { 0 } else if command.positive { 1 } else { -1 };
            result.orders.push(Order { time, on, side, watts: energy * plan.switching, most, panel });
        }
        // The panel gives what it can at its voltage, and the capacitors beside it hold the rest.
        let given = plan.panel_amps * (1.0 - ((panel - plan.panel_open) / plan.panel_bend).exp()) * case.power;
        panel += (given - plan.phases * 0.5 * peak * on * plan.switching) * period / plan.panel_farads;

        let opened = islands && time >= opens;
        if opened && closed {
            closed = false;
            grid = 0.0;
        }
        for _ in 0..steps {
            let source = mains.volts(case, time, h);
            let side = if command.positive { 1.0 } else { -1.0 };
            let on = command.bridge;
            // The bridge: its switches join the link to the filter either way round. With them off, its diodes let
            // current only back into the link.
            let drop = plan.bridge_ohms * sent_current;
            let applied = if on {
                side * link - drop
            } else if sent_current > 0.0 {
                -link - 1.8
            } else if sent_current < 0.0 {
                link + 1.8
            } else if volts > link + 1.8 {
                link + 1.8
            } else if volts < -link - 1.8 {
                -link - 1.8
            } else {
                volts
            };
            let was = sent_current;
            sent_current += h / filter * (applied - plan.filter_ohms * sent_current - volts);
            if !on && was * sent_current < 0.0 {
                sent_current = 0.0;
            }
            let drawn = if on { side * sent_current } else if sent_current < 0.0 { sent_current } else { -sent_current };
            link += h / link_farads * (into - drawn);
            if link < -0.7 {
                link = -0.7;
            }
            coil += h / henries * volts;
            if closed {
                grid += h / (plan.mains_henries * case.weak) * (source - plan.mains_ohms * case.weak * grid - volts);
            }
            volts = (volts + h / node * (sent_current + grid - coil)) / (1.0 + h / (node * ohms));
            sensed += drawn;
            sensed_for += 1;
            if let Some(joined) = &mut chip {
                // The chip sees its pins, and what it drives counts from the next step on.
                let seen = (panel - plan.panel_lost * build.drop) * build.panel_gain / plan.panel_step;
                joined.run(
                    h / build.clock, volts * build.line_gain / plan.line_step + build.offset, -volts * build.neutral_gain / plan.line_step,
                    drawn * build.current_gain / plan.current_step, seen,
                );
                if !waited && time >= WAITS && joined.fresh {
                    waited = true;
                    joined.waited();
                }
                let order = joined.command(plan.top);
                command.run = order.run;
                command.bridge = order.bridge;
                command.positive = order.positive;
                if waited && result.tripped.is_none() && joined.tripped() {
                    result.tripped = Some(time);
                }
            }

            if time >= window && time < opens {
                let angle = 2.0 * PI * case.hertz * time;
                c1 += sent_current * angle.cos();
                s1 += sent_current * angle.sin();
                squares += sent_current * sent_current;
                volt_squares += volts * volts;
                work += sent_current * volts;
                taken += 1;
            }
            if time >= opens {
                let size = if volts < 0.0 { -volts } else { volts };
                if size > result.peak {
                    result.peak = size;
                }
                if link > result.link_peak {
                    result.link_peak = link;
                }
            }
            if sent_current * volts > 0.5 {
                result.last_power = time;
            }
            time += h;
        }
        if trace {
            kept += 1;
            if kept % 10 == 0 {
                let hertz = match &chip {
                    Some(joined) => joined.beside.hertz(),
                    None => controller.hertz(),
                };
                result.trace.push([time, volts, sent_current, hertz, coil]);
            }
        }
        if let Some(at) = result.tripped {
            if time > at + 0.02 && !trace {
                break;
            }
        }
    }
    if let Some(joined) = chip {
        result.chip = joined.seen;
        result.notes = joined.chip.notes.clone();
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
    }
    result
}

/// How long the island lived after the switch opened, in seconds, or `None` if the inverter still ran at the end.
pub fn lived(case: &Case, outcome: &Outcome) -> Option<f64> {
    let opens = match case.event {
        Event::Opens(at) => at,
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
