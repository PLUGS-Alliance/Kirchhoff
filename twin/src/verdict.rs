//! The verdict on the trip: how long the worst island lives, what healthy mains set the guard off, and what bad mains
//! it misses. A search looks for the worst island; nobody picks it.

use crate::plan::Plan;
use crate::progress;
use crate::rig::{any_build, lived, plain, run, starts, Case, Dice, Event, Machine, Outcome, AS_DESIGNED};
use crate::soc::{Seen, UNSEEN};
use control::Settings;
use device::amount::round;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

/// What the rule says of one run.
#[derive(Clone, Copy)]
pub enum Want {
    /// The inverter has to let go within this many seconds of the event.
    Within(f64),
    /// It has to stay.
    Stay,
}

#[derive(Clone, Copy)]
pub struct Trial {
    pub case: Case,
    pub want: Want,
    pub group: usize,
}

pub const GROUPS: [&str; 13] = [
    "island, the standard test's loads",
    "island, any load and any build",
    "voltage far out",
    "voltage near out",
    "frequency far out",
    "healthy, steady",
    "healthy, frequency slides",
    "healthy, angle jumps",
    "healthy, notches and ringing",
    "healthy, short sags",
    "island, the worst found by climbing",
    "frequency between its two windows",
    "healthy, as long as the profile's tables ask",
];

#[derive(Clone, Copy)]
pub struct Found {
    pub trial: Trial,
    /// Seconds from the event until the last power, or `None` if it never let go.
    pub took: Option<f64>,
    /// Whether it let go before anything had happened.
    pub early: bool,
    pub distortion: f64,
    pub peak: f64,
    pub link_peak: f64,
    pub sent: f64,
    pub chip: Seen,
}

impl Found {
    /// A wrong answer: a miss if it had to let go, and a false alarm if it had to stay.
    pub fn wrong(&self) -> bool {
        if self.early {
            return true;
        }
        match (self.trial.want, self.took) {
            (Want::Within(most), Some(took)) => took > most,
            (Want::Within(_), None) => true,
            (Want::Stay, took) => took.is_some(),
        }
    }
}

/// As many at once as the machine has threads.
fn threads() -> usize {
    match thread::available_parallelism() {
        Ok(count) => count.get(),
        Err(_) => 16,
    }
}

fn event_time(case: &Case) -> f64 {
    starts(case.event, 0.0)
}

/// What one trial came to.
fn tried(plan: &Plan, set: &Settings, trial: Trial) -> Found {
    let out = run(plan, set, &trial.case, false);
    let took = match trial.case.event {
        Event::Opens(_) => lived(&trial.case, &out),
        _ => match out.tripped {
            Some(at) => {
                let start = event_time(&trial.case);
                let last = if out.last_power > at { out.last_power } else { at };
                Some(if last > start { last - start } else { 0.0 })
            }
            None => None,
        },
    };
    let early = match (out.tripped, trial.case.event) {
        (Some(_), Event::None) => true,
        (Some(at), _) => at < event_time(&trial.case),
        (None, _) => false,
    };
    Found {
        trial, took, early, distortion: out.distortion, peak: out.peak, link_peak: out.link_peak, sent: out.sent, chip: out.chip,
    }
}

/// What was outside its limit in a trial, in words, for whoever waits.
fn outside(found: &Found) -> Option<String> {
    if !found.wrong() {
        return None;
    }
    let what = match (found.early, found.trial.want, found.took) {
        (true, _, _) => String::from("cut off before anything happened"),
        (_, Want::Within(most), Some(took)) => format!("{} ms, and the rule allows {}", round(took * 1000.0, 1), round(most * 1000.0, 1)),
        (_, Want::Within(_), None) => String::from("never let go"),
        (_, Want::Stay, _) => String::from("cut off on healthy mains"),
    };
    Some(format!("{}: {}", GROUPS[found.trial.group], what))
}

/// Runs every trial, several at a time. The order stays.
///
/// Each thread takes the next trial when it is done with one. No run knows of another, so who runs it makes no difference to it. Dealt
/// out beforehand, the threads that had the long runs or a slow core kept the others waiting.
pub fn run_all(plan: &Arc<Plan>, set: &Settings, trials: &Vec<Trial>) -> Vec<Found> {
    let all = Arc::new(trials.clone());
    progress::list(if plan.chip.is_some() { "on the chip" } else { "the code as compiled" }, all.len());
    let next = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..threads() {
        let (plan, all, next, set) = (plan.clone(), all.clone(), next.clone(), *set);
        handles.push(thread::spawn(move || {
            let mut found = Vec::new();
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= all.len() {
                    return found;
                }
                let one = tried(&plan, &set, all[k]);
                progress::ran(outside(&one));
                found.push((k, one));
            }
        }));
    }
    in_order(handles)
}

/// Each thread's results, put back in the order of what was asked.
pub fn in_order<T>(handles: Vec<thread::JoinHandle<Vec<(usize, T)>>>) -> Vec<T> {
    let mut all = Vec::new();
    for handle in handles {
        match handle.join() {
            Ok(part) => {
                for one in part {
                    all.push(one);
                }
            }
            Err(never) => match never {},
        }
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let mut sorted = Vec::new();
    for (_, one) in all {
        sorted.push(one);
    }
    sorted
}

/// Runs every case, several at a time, and gives all that came of each.
pub fn each(plan: &Arc<Plan>, set: &Settings, cases: &Vec<Case>) -> Vec<Outcome> {
    let all = Arc::new(cases.clone());
    progress::list(if plan.chip.is_some() { "on the chip" } else { "the code as compiled" }, all.len());
    let next = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..threads() {
        let (plan, all, next, set) = (plan.clone(), all.clone(), next.clone(), *set);
        handles.push(thread::spawn(move || {
            let mut found = Vec::new();
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= all.len() {
                    return found;
                }
                let one = run(&plan, &set, &all[k], false);
                progress::ran(None);
                found.push((k, one));
            }
        }));
    }
    in_order(handles)
}

/// Runs a list of trials by their numbers, several at a time, and gives what came of each, in order. A trial whose result `ends` the list
/// lets nobody start one after it. The answers stop there.
pub fn numbered<T, F, E>(count: usize, ends: E, run: F) -> Vec<T>
where
    T: Send + 'static,
    F: Fn(usize) -> T + Send + Sync + 'static,
    E: Fn(&T) -> bool + Send + Sync + 'static,
{
    let work = Arc::new((run, ends));
    progress::list("trials", count);
    let next = Arc::new(AtomicUsize::new(0));
    let last = Arc::new(AtomicUsize::new(count));
    let mut handles = Vec::new();
    for _ in 0..threads().min(count) {
        let (work, next, last) = (work.clone(), next.clone(), last.clone());
        handles.push(thread::spawn(move || {
            let mut found = Vec::new();
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                // Each trial before the first that ends the list is still run, since `last` only ever names one that was.
                if k >= last.load(Ordering::SeqCst) {
                    return found;
                }
                let one = work.0(k);
                progress::ran(None);
                if work.1(&one) {
                    last.fetch_min(k + 1, Ordering::SeqCst);
                }
                found.push((k, one));
            }
        }));
    }
    let mut all = in_order(handles);
    all.truncate(last.load(Ordering::SeqCst));
    all
}

/// When the runs' events start. The run before that lets the current settle.
const START: f64 = 0.5;

/// The standard test's loads: three powers, and the reactive power off by up to 5 % in steps of 1 %, at moments spread
/// over a whole swap of the push.
pub fn standard(plan: &Plan, set: &Settings, moments: usize) -> Vec<Trial> {
    let mut trials = Vec::new();
    let swap = set.swap as f64 / (2.0 * plan.hertz);
    let mut seed = 1;
    for power in [1.0, 0.66, 0.33] {
        for step in 0..11 {
            for moment in 0..moments {
                let opens = START + 2.0 * swap * moment as f64 / moments as f64;
                let mut case = plain(plan, Event::Opens(opens), opens + 2.0, seed, AS_DESIGNED);
                case.power = power;
                case.reactive = plan.rules.reactive * (step as f64 - 5.0) / 5.0;
                case.volts = plan.volts;
                case.hertz = plan.hertz;
                case.phase = (seed % 97) as f64 / 97.0;
                trials.push(Trial { case, want: Want::Within(plan.rules.island), group: 0 });
                seed += 1;
            }
        }
    }
    trials
}

/// From wiring a third as weak as the usual to three times as weak.
fn weakness(dice: &mut Dice) -> f64 {
    3.0f64.powf(dice.from(-1.0, 1.0))
}

/// What kind of house and of moment a search looks at.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// One inverter, and a load of resistors, a coil and a capacitor.
    One,
    /// Two inverters, each with its own build and its own clock.
    Two,
    /// One inverter, and a motor among the loads.
    Motor,
    /// One inverter in full sun that is still on its ramp, from a fiftieth of its power on.
    Rising,
    /// One inverter, and the motor with a flywheel, as on a saw.
    Heavy,
    /// One inverter, and a fridge's compressor with its capacitor.
    Fridge,
    /// One inverter, and a fan behind its own drive.
    Drive,
}

impl Kind {
    /// The least power, as a part of the rated one, at which this kind is looked at.
    fn least(self) -> f64 {
        match self {
            Kind::Rising => 0.02,
            Kind::Motor | Kind::Heavy | Kind::Fridge | Kind::Drive => 0.8,
            _ => 0.1,
        }
    }

    /// What turns in the house of this kind.
    pub fn machine(self) -> Machine {
        match self {
            Kind::Motor => Machine::Motor,
            Kind::Heavy => Machine::Heavy,
            Kind::Fridge => Machine::Fridge,
            Kind::Drive => Machine::Drive,
            _ => Machine::None,
        }
    }
}

/// One island of this kind.
pub fn island(plan: &Plan, set: &Settings, dice: &mut Dice, seed: u64, kind: Kind) -> Trial {
    let mut trial = any_island(plan, set, dice, seed);
    let case = &mut trial.case;
    match kind {
        Kind::One => {}
        Kind::Two => case.second = Some((any_build(plan, dice), dice.from(0.3, 1.0))),
        Kind::Motor | Kind::Heavy | Kind::Fridge | Kind::Drive => {
            case.motor = kind.machine();
            case.power = dice.from(kind.least(), 1.0);
        }
        Kind::Rising => {
            // As often near the start of the ramp as near its end.
            case.power = kind.least().powf(dice.next());
            case.risen = case.power;
            case.sun = 1.0;
        }
    }
    trial
}

/// One island with everything left to chance: the load, the mains before it, the moment and the build.
pub fn any_island(plan: &Plan, set: &Settings, dice: &mut Dice, seed: u64) -> Trial {
    let swap = set.swap as f64 / (2.0 * plan.hertz);
    let opens = START + dice.from(0.0, 2.0 * swap);
    let build = any_build(plan, dice);
    let mut case = plain(plan, Event::Opens(opens), opens + 2.0, seed, build);
    case.power = dice.from(0.1, 1.0);
    case.real = dice.from(0.85, 1.2);
    case.reactive = dice.from(-0.2, 0.2);
    case.quality = dice.from(0.2, 1.0) * plan.rules.quality;
    case.hertz = dice.from(plan.hertz - 0.6, plan.hertz + 0.6);
    case.volts = plan.volts * dice.from(0.94, 1.06);
    case.fifth = dice.from(-0.03, 0.03);
    case.seventh = dice.from(-0.02, 0.02);
    case.phase = dice.next();
    case.weak = weakness(dice);
    Trial { case, want: Want::Within(plan.rules.island), group: 1 }
}

/// A case close to another, for climbing to a worse one.
fn near(plan: &Plan, set: &Settings, from: &Trial, size: f64, dice: &mut Dice) -> Trial {
    let mut trial = *from;
    let case = &mut trial.case;
    let nudge = |value: f64, low: f64, high: f64, dice: &mut Dice| -> f64 {
        let moved = value + (high - low) * size * dice.bell();
        if moved < low { low } else if moved > high { high } else { moved }
    };
    let least = if case.motor != Machine::None { Kind::Motor.least() } else if case.risen < 1.0 { Kind::Rising.least() } else { 0.1 };
    case.power = nudge(case.power, least, 1.0, dice);
    if case.risen < 1.0 {
        case.risen = case.power;
    }
    if let Some((build, part)) = case.second {
        let build = if dice.next() < 0.3 { any_build(plan, dice) } else { build };
        case.second = Some((build, nudge(part, 0.3, 1.0, dice)));
    }
    case.real = nudge(case.real, 0.85, 1.2, dice);
    case.reactive = nudge(case.reactive, -0.2, 0.2, dice);
    case.quality = nudge(case.quality, 0.2 * plan.rules.quality, plan.rules.quality, dice);
    case.hertz = nudge(case.hertz, plan.hertz - 0.6, plan.hertz + 0.6, dice);
    case.volts = nudge(case.volts, 0.94 * plan.volts, 1.06 * plan.volts, dice);
    case.fifth = nudge(case.fifth, -0.03, 0.03, dice);
    case.seventh = nudge(case.seventh, -0.02, 0.02, dice);
    let swap = set.swap as f64 / (2.0 * plan.hertz);
    let opens = nudge(event_time(case), START, START + 2.0 * swap, dice);
    case.event = Event::Opens(opens);
    case.ends = opens + 2.0;
    if dice.next() < 0.3 {
        case.build = any_build(plan, dice);
    }
    case.seed = (dice.next() * 1.0e15) as u64;
    trial.group = 10;
    trial
}

/// Climbs from the worst islands of a first look to worse ones.
pub fn climb(plan: &Arc<Plan>, set: &Settings, first: &Vec<Found>, rounds: usize, dice: &mut Dice) -> Vec<Found> {
    let time = |found: &Found| -> f64 {
        match found.took {
            Some(took) => took,
            None => 9.0,
        }
    };
    let mut best: Vec<Found> = Vec::new();
    for found in first {
        best.push(*found);
    }
    best.sort_by(|a, b| time(b).total_cmp(&time(a)));
    best.truncate(24);
    let mut all = Vec::new();
    let mut size = 0.12;
    for _ in 0..rounds {
        let mut trials = Vec::new();
        for found in &best {
            for _ in 0..20 {
                trials.push(near(plan, set, &found.trial, size, dice));
            }
        }
        let next = run_all(plan, set, &trials);
        for found in &next {
            best.push(*found);
            all.push(*found);
        }
        best.sort_by(|a, b| time(b).total_cmp(&time(a)));
        best.truncate(24);
        size *= 0.75;
    }
    all
}

/// Mains that the rule's tables say is bad, outside the limits by more than the error of the reading.
pub fn bad(plan: &Plan, dice: &mut Dice, each: usize) -> Vec<Trial> {
    let mut trials = Vec::new();
    let rules = &plan.rules;
    // A run lasts as long as its band allows, and a little more. The long bands of some profiles take many seconds a run, so
    // fewer of those run.
    let ends = |start: f64, within: f64| start + if within < 0.2 { 0.5 } else { within + 0.5 };
    let long = if each / 10 > 4 { each / 10 } else { 4 };
    for k in 0..each {
        for group in 2..5 {
            let build = any_build(plan, dice);
            let start = START + dice.from(0.0, 0.1);
            let up = k % 2 == 0;
            // A sag lasts until the run ends.
            let (event, within) = match group {
                2 => {
                    if up {
                        (Event::Sags(start, LASTS, dice.from(rules.most_voltage + 0.02, 1.35)), rules.far_time)
                    } else {
                        // Where a profile pauses under `least_voltage`, it has its own time until the trip.
                        (Event::Sags(start, LASTS, dice.from(0.0, rules.least_voltage - 0.02)), rules.sag_time.unwrap_or(rules.far_time))
                    }
                }
                3 => {
                    if up {
                        (Event::Sags(start, LASTS, dice.from(rules.high_voltage + 0.02, rules.most_voltage - 0.02)), rules.high_time)
                    } else {
                        (Event::Sags(start, LASTS, dice.from(rules.least_voltage + 0.02, rules.low_voltage - 0.02)), rules.near_time)
                    }
                }
                _ => {
                    let by = dice.from(0.05, 2.0);
                    let out = if up { rules.high_frequency + by - plan.hertz } else { plan.hertz - rules.low_frequency + by };
                    // It jumps there, so the clock starts at once.
                    (Event::Slides(start, if up { 1.0e6 } else { -1.0e6 }, out), rules.frequency_time)
                }
            };
            if within > 3.0 && k >= long {
                continue;
            }
            let mut case = plain(plan, event, ends(start, within), (dice.next() * 1.0e15) as u64, build);
            case.power = dice.from(0.1, 1.0);
            case.phase = dice.next();
            case.weak = weakness(dice);
            trials.push(Trial { case, want: Want::Within(within), group });
        }
    }
    // Between the frequency's own window and the far one, where a profile has such a band. Its runs last minutes.
    if rules.aside_time > 0.0 {
        for k in 0..aside_runs(each) {
            let build = any_build(plan, dice);
            let start = START + dice.from(0.0, 0.1);
            let up = k % 2 == 0;
            let out = if up {
                dice.from(rules.good_high_frequency + 0.05, rules.high_frequency - 0.05) - plan.hertz
            } else {
                plan.hertz - dice.from(rules.low_frequency + 0.05, rules.good_low_frequency - 0.05)
            };
            let event = Event::Slides(start, if up { 1.0e6 } else { -1.0e6 }, out);
            let mut case = plain(plan, event, start + rules.aside_time + 0.5, (dice.next() * 1.0e15) as u64, build);
            case.power = dice.from(0.1, 1.0);
            case.phase = dice.next();
            case.weak = weakness(dice);
            trials.push(Trial { case, want: Want::Within(rules.aside_time), group: 11 });
        }
    }
    trials
}

/// Longer than any run.
const LASTS: f64 = 1000.0;

/// So many runs of minutes each, for so many of every other kind.
fn aside_runs(each: usize) -> usize {
    if each / 50 > 4 { each / 50 } else { 4 }
}

/// Mains that is healthy, so the inverter has to stay.
pub fn healthy(plan: &Plan, dice: &mut Dice, each: usize) -> Vec<Trial> {
    let mut trials = Vec::new();
    for k in 0..each {
        for group in 5..10 {
            let build = any_build(plan, dice);
            let start = START + dice.from(0.0, 0.3);
            let mut case = plain(plan, Event::None, start + 1.0, (dice.next() * 1.0e15) as u64, build);
            case.volts = plan.volts * dice.from(0.94, 1.06);
            case.hertz = dice.from(plan.hertz - 0.3, plan.hertz + 0.3);
            case.fifth = dice.from(-0.03, 0.03);
            case.seventh = dice.from(-0.02, 0.02);
            case.power = dice.from(0.1, 1.0);
            case.phase = dice.next();
            case.weak = weakness(dice);
            match group {
                5 => {
                    // Anywhere inside the window, less the error of the reading, and with more harmonics.
                    case.volts = plan.volts * dice.from(plan.rules.low_voltage + 0.03, plan.rules.high_voltage - 0.03);
                    case.hertz = dice.from(plan.rules.good_low_frequency + 0.1, plan.rules.good_high_frequency - 0.1);
                    case.fifth = dice.from(-0.05, 0.05);
                    case.seventh = dice.from(-0.03, 0.03);
                    case.ends = start + 2.0;
                }
                6 => {
                    let rate = dice.from(0.2, 3.0);
                    let span = 0.6;
                    case.event = Event::Slides(start, if k % 2 == 0 { rate } else { -rate }, span);
                    case.ends = start + span / rate + 0.5;
                }
                7 => case.event = Event::Jumps(start, dice.from(-20.0, 20.0)),
                8 => {
                    case.event = if k % 2 == 0 {
                        Event::Notches(start, dice.from(10.0, 60.0))
                    } else {
                        Event::Rings(start, dice.from(20.0, 120.0), dice.from(300.0, 900.0))
                    }
                }
                _ => {
                    let long = dice.from(0.05, 1.2);
                    case.event = Event::Sags(start, long, dice.from(plan.rules.least_voltage + 0.04, 0.85));
                    case.ends = start + long + 0.5;
                }
            }
            trials.push(Trial { case, want: Want::Stay, group });
        }
    }
    // Where a profile's tables ask it to stay through a band for a time, it has to: under `low_voltage`, under the middle of
    // that band, under `least_voltage` in a pause, and between the frequency's two windows. Each run lasts almost as long as
    // the table asks.
    let rules = &plan.rules;
    let bands = [
        (rules.low_stay, 0.70, rules.low_voltage - 0.02, 0.0),
        (rules.least_stay, rules.least_voltage + 0.02, 0.69, 0.0),
        (rules.sag_stay, 0.0, rules.least_voltage - 0.02, 0.0),
        (rules.aside_stay, 0.0, 0.0, 1.0),
    ];
    for (stay, lowest, highest, frequency) in bands {
        if stay <= 0.0 {
            continue;
        }
        for k in 0..aside_runs(each) {
            let build = any_build(plan, dice);
            let start = START + dice.from(0.0, 0.3);
            let long = stay * dice.from(0.5, 0.97);
            let mut case = plain(plan, Event::None, start + long + 1.0, (dice.next() * 1.0e15) as u64, build);
            case.power = dice.from(0.1, 1.0);
            case.phase = dice.next();
            case.weak = weakness(dice);
            if frequency > 0.0 {
                // It jumps there and stays until the run ends, before the table's time is over: only in the band that the
                // tables ask it to stay through.
                let up = k % 2 == 0;
                let out = if up {
                    dice.from(rules.good_high_frequency + 0.05, rules.stay_high_frequency - 0.05) - plan.hertz
                } else {
                    plan.hertz - dice.from(rules.stay_low_frequency + 0.05, rules.good_low_frequency - 0.05)
                };
                case.event = Event::Slides(start, if up { 1.0e6 } else { -1.0e6 }, out);
                case.ends = start + long;
            } else {
                case.event = Event::Sags(start, long, dice.from(lowest, highest));
            }
            trials.push(Trial { case, want: Want::Stay, group: 12 });
        }
    }
    trials
}

/// The count of one group: how many runs, how many wrong answers, and the mean and the longest time.
#[derive(Clone, Copy)]
pub struct Tally {
    pub runs: usize,
    pub wrong: usize,
    pub early: usize,
    pub mean: f64,
    pub longest: f64,
    pub distortion: f64,
}

pub fn tally(found: &Vec<Found>, group: usize) -> Tally {
    let mut t = Tally { runs: 0, wrong: 0, early: 0, mean: 0.0, longest: 0.0, distortion: 0.0 };
    let mut ended = 0;
    for one in found {
        if one.trial.group != group {
            continue;
        }
        t.runs += 1;
        if one.wrong() {
            t.wrong += 1;
        }
        if one.early {
            t.early += 1;
        }
        if let Some(took) = one.took {
            t.mean += took;
            ended += 1;
            if took > t.longest {
                t.longest = took;
            }
        }
        if one.distortion > t.distortion {
            t.distortion = one.distortion;
        }
    }
    if ended > 0 {
        t.mean /= ended as f64;
    }
    t
}

/// Every run of one inverter, from the standard test to the climb.
pub fn everything(plan: &Arc<Plan>, set: &Settings, size: usize, seed: u64) -> Vec<Found> {
    everything_and(plan, set, size, seed, &Vec::new())
}

/// Whether a trial belongs to a group of islands: the standard test, the ones drawn by chance, or the ones of a climb.
fn is_island(trial: &Trial) -> bool {
    trial.group < 2 || trial.group == 10
}

/// The worst islands of searches with the code compiled for this computer, which is many times faster than the chip. Each
/// comes back with its own noise and with three others.
pub fn scout(plan: &Arc<Plan>, set: &Settings, size: usize, seeds: u64) -> Vec<Trial> {
    let mut worst = Vec::new();
    progress::judged(false);
    for seed in 1..seeds + 1 {
        // As in `everything`, but only islands count here. All the dice of the first runs fall before any of them starts, so the climb gets
        // the same ones without the runs on bad and on healthy mains.
        let mut dice = Dice::new(seed);
        let mut trials = drawn(plan, set, size, &mut dice);
        trials.retain(is_island);
        let mut islands = run_all(plan, set, &trials);
        let mut more = climb(plan, set, &islands, 8, &mut dice);
        islands.append(&mut more);
        islands.sort_by(|a: &Found, b: &Found| b.took.unwrap_or(9.0).total_cmp(&a.took.unwrap_or(9.0)));
        islands.truncate(50);
        for one in &islands {
            for other in 0..4 {
                let mut trial = one.trial;
                trial.case.seed = trial.case.seed.wrapping_add(other * 7919);
                trial.group = 10;
                worst.push(trial);
            }
        }
    }
    progress::judged(true);
    worst
}

/// The runs that a trip station draws before it climbs: the standard test, islands, bad mains and healthy mains.
pub fn drawn(plan: &Plan, set: &Settings, size: usize, dice: &mut Dice) -> Vec<Trial> {
    let mut trials = standard(plan, set, if size > 4000 { 24 } else { 8 });
    for _ in 0..size {
        let seed = (dice.next() * 1.0e15) as u64;
        trials.push(any_island(plan, set, dice, seed));
    }
    let mut more = bad(plan, dice, size / 10);
    trials.append(&mut more);
    let mut more = healthy(plan, dice, size / 10);
    trials.append(&mut more);
    trials
}

/// The same, with more islands to begin with.
pub fn everything_and(plan: &Arc<Plan>, set: &Settings, size: usize, seed: u64, first: &Vec<Trial>) -> Vec<Found> {
    let mut dice = Dice::new(seed);
    let mut trials = drawn(plan, set, size, &mut dice);
    for trial in first {
        trials.push(*trial);
    }
    let mut found = run_all(plan, set, &trials);
    let mut islands = Vec::new();
    for one in &found {
        if is_island(&one.trial) {
            islands.push(*one);
        }
    }
    let mut more = climb(plan, set, &islands, 8, &mut dice);
    found.append(&mut more);
    found
}

/// One climber for each start: it tries a few islands near the worst that it knows, and goes on from the worst of those.
/// Many that know nothing of each other find more than one crowd does, which soon stands on one hill.
fn climbers(plan: &Arc<Plan>, set: &Settings, starts: &Vec<Found>, rounds: usize, tries: usize, dice: &mut Dice) -> Vec<Found> {
    let mut here = Vec::new();
    for start in starts {
        here.push(*start);
    }
    let mut all = Vec::new();
    let mut size = 0.12;
    for _ in 0..rounds {
        let mut trials = Vec::new();
        for one in &here {
            for _ in 0..tries {
                trials.push(near(plan, set, &one.trial, size, dice));
            }
        }
        let next = run_all(plan, set, &trials);
        let mut k = 0;
        while k < next.len() {
            let mine = &mut here[k / tries];
            if next[k].took.unwrap_or(9.0) > mine.took.unwrap_or(9.0) {
                *mine = next[k];
            }
            all.push(next[k]);
            k += 1;
        }
        size *= 0.8;
    }
    all
}

/// The deep search, with the control code alone. For each seed it draws its own islands, and then climbs from the worst of
/// them, each climber by itself. Gives the islands drawn by chance and those that the climbers tried.
pub fn deep(plan: &Arc<Plan>, set: &Settings, kind: Kind, seeds: u64, draws: usize, starts: usize, first: &Vec<Trial>) -> (Vec<Found>, Vec<Found>) {
    let (mut drawn, mut climbed) = (Vec::new(), Vec::new());
    for seed in 1..seeds + 1 {
        let mut dice = Dice::new(seed.wrapping_mul(1000003));
        let mut trials = Vec::new();
        for _ in 0..draws {
            let seed = (dice.next() * 1.0e15) as u64;
            trials.push(island(plan, set, &mut dice, seed, kind));
        }
        let mut found = run_all(plan, set, &trials);
        let mut best = Vec::new();
        for one in &found {
            best.push(*one);
        }
        best.sort_by(|a: &Found, b: &Found| b.took.unwrap_or(9.0).total_cmp(&a.took.unwrap_or(9.0)));
        best.truncate(starts);
        if seed == 1 && first.len() > 0 {
            let mut known = run_all(plan, set, first);
            for one in &known {
                best.push(*one);
            }
            climbed.append(&mut known);
        }
        let mut more = climbers(plan, set, &best, 10, 8, &mut dice);
        drawn.append(&mut found);
        climbed.append(&mut more);
    }
    (drawn, climbed)
}

/// What the station says of one inverter.
pub struct Verdict {
    pub islands: usize,
    pub island_misses: usize,
    pub longest: f64,
    pub bad: usize,
    pub bad_misses: usize,
    pub healthy: usize,
    pub alarms: usize,
    pub distortion: f64,
    /// What the chip did in all the runs together, if the rig ran one.
    pub chip: Seen,
    pub faults: Vec<String>,
}

/// Judges the runs: no miss at all, no more false alarms than the device file allows, and no more distortion than the rule.
pub fn judge_all(plan: &Plan, found: &Vec<Found>) -> Verdict {
    let mut v = Verdict {
        islands: 0, island_misses: 0, longest: 0.0, bad: 0, bad_misses: 0, healthy: 0, alarms: 0, distortion: 0.0,
        chip: UNSEEN, faults: Vec::new(),
    };
    for group in 0..GROUPS.len() {
        let t = tally(found, group);
        match group {
            0 | 1 | 10 => {
                v.islands += t.runs;
                v.island_misses += t.wrong;
                if t.longest > v.longest {
                    v.longest = t.longest;
                }
            }
            2 | 3 | 4 | 11 => {
                v.bad += t.runs;
                v.bad_misses += t.wrong;
            }
            _ => {
                v.healthy += t.runs;
                v.alarms += t.wrong;
            }
        }
        if group == 0 {
            v.distortion = t.distortion;
        }
    }
    for one in found {
        v.chip.add(&one.chip);
    }
    if let Some(booted) = &plan.chip {
        v.chip.judge(booted, &mut v.faults);
    }
    if v.island_misses > 0 {
        v.faults.push(format!("{} of {} islands lived longer than the rule allows", v.island_misses, v.islands));
    }
    if v.bad_misses > 0 {
        v.faults.push(format!("{} of {} runs on bad mains went on for too long", v.bad_misses, v.bad));
    }
    if v.alarms as f64 > plan.rules.nuisance * v.healthy as f64 {
        v.faults.push(format!("{} of {} runs on healthy mains were cut off", v.alarms, v.healthy));
    }
    if v.distortion > plan.rules.distortion {
        v.faults.push(format!("the current's distortion is {} %, over the limit", device::amount::round(v.distortion * 100.0, 2)));
    }
    v
}

/// Controls with one thing wrong, and controls with one thing a little different and nothing wrong. The station has to
/// refuse each of the first kind and none of the second.
pub fn planted(set: &Settings) -> Vec<(String, bool, Settings, f64)> {
    let mut all = Vec::new();
    let mut add = |name: &str, faulty: bool, clock: f64, change: &dyn Fn(&mut Settings)| {
        let mut other = *set;
        change(&mut other);
        all.push((String::from(name), faulty, other, clock));
    };
    let usual = 0.00005;
    add("no push at all, only the windows", true, usual, &|s| { s.push = 0; s.gain = 0; });
    add("a push without feedback", true, usual, &|s| s.gain = 0);
    add("feedback ten times too weak", true, usual, &|s| s.gain /= 10);
    add("the push swaps its sign once a second", true, usual, &|s| { s.swap = 120; s.gain = 3600; });
    add("a ceiling on the push that the gain can reach", true, usual, &|s| { s.most_push = 60000; });
    add("the mains' own time follows at once", true, usual, &|s| s.follow = 1);
    add("a window of 55 to 65 Hz", true, usual, &|s| { s.limits.shortest = 15384615; s.limits.longest = 18181818; });
    add("thirty readings to make sure", true, usual, &|s| s.limits.far = 30);
    add("one reading is enough", true, usual, &|s| { s.limits.far = 0; });
    add("the window for high voltage open to 130 %", true, usual, &|s| {
        s.limits.high = (s.limits.high as f64 * 1.422) as u32;
        s.limits.most = s.limits.high;
    });
    add("no window for low voltage", true, usual, &|s| { s.limits.low = 0; s.limits.least = 0; });
    add("the chip's own clock, good to 1 %", true, 0.01, &|_| {});
    add("a push of 5 %", true, usual, &|s| s.push = 50000);
    add("the slow limit set to five seconds", true, usual, &|s| { s.limits.near = 600; s.limits.above = 600; });
    add("a push 2 % larger", false, usual, &|s| s.push = s.push * 102 / 100);
    add("a push 2 % smaller", false, usual, &|s| s.push = s.push * 98 / 100);
    add("a gain 2 % larger", false, usual, &|s| s.gain = s.gain * 102 / 100);
    add("a gain 2 % smaller", false, usual, &|s| s.gain = s.gain * 98 / 100);
    add("a ceiling 2 % higher", false, usual, &|s| s.most_push = s.most_push * 102 / 100);
    add("the mains followed over 33 half-cycles", false, usual, &|s| s.follow = 33);
    add("two readings fewer for the slow limit", false, usual, &|s| { s.limits.near -= 2; s.limits.above -= 2; });
    add("a clock good to 30 ppm", false, 0.00003, &|_| {});
    add("a current limit 2 % higher", false, usual, &|s| s.most_current = s.most_current * 102 / 100);
    add("a wait 2 % longer", false, usual, &|s| s.limits.wait = s.limits.wait * 102 / 100);
    all
}
