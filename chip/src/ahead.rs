//! Lets the chip run ahead of the circuit.
//!
//! The program can't see a voltage before it reads a converter's number, and it does that about once in a tick. Until then nothing that
//! the circuit does can change what the chip does. So the chip runs on from one such reading to the next, and leaves two things behind
//! on its way: a `Stop` for each step of the rig, with all that the rig asks of the chip there, and a list of what its converters have to
//! work out as soon as the voltages at the pins are known, in the very order in which they would have done it.
//!
//! The rig takes the stops one by one, and brings the voltages of each step. When no stop is left, all the voltages are there that the
//! next reading needs. The list is then worked off, the program gets its number, and the chip runs on.
//!
//! None of this changes an answer. Where the chip meets something that this can't follow, it gives up, and the rig takes the whole run
//! again step by step.

use crate::{Chip, Out, Tick, NOTHING};

/// Steps of the rig that the chip may be ahead. It's more than there are in a tick.
const FAR: usize = 64;

/// How the chip stood at the end of one step of the rig.
#[derive(Clone, Copy)]
pub struct Stop {
    pub out: Out,
    /// Stands still for as long as the pins drive the same.
    pub turns: u64,
    pub ticks: u64,
    pub late: u64,
    pub instructions: u64,
    pub notes: usize,
    pub resets: u32,
    pub deepest: u32,
    pub lost: bool,
    /// The byte of RAM that the rig keeps an eye on.
    pub eyed: u8,
}

pub const NOWHERE: Stop =
    Stop { out: NOTHING, turns: u64::MAX, ticks: 0, late: 0, instructions: 0, notes: 0, resets: 0, deepest: 0, lost: false, eyed: 0 };

/// What a converter has to work out once the voltages are known.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Work {
    /// The rig drives the pins with the voltages of its next step.
    Drive,
    /// The converter's capacitor meets a pin.
    Meet,
    /// It has sampled the pin, straight or by way of the amplifier.
    Sample,
    Amplified,
    /// Its sum is a result: one of the four, or the slow one.
    Keep,
    Give,
}

#[derive(Clone, Copy)]
pub(crate) struct Deed {
    /// Femtoseconds, or for a result how far the sum is shifted.
    pub when: u64,
    pub gain: f64,
    pub work: Work,
    pub adc: u8,
    pub pin: u8,
    /// Which of the results, or for a sample whether it is the first of its sum.
    pub item: u8,
}

/// A register that waits for a converter's number: which one, the converter, and which of its results. 4 is the slow one.
#[derive(Clone, Copy)]
pub(crate) struct Debt {
    pub to: u8,
    pub adc: u8,
    pub item: u8,
}

#[derive(Clone)]
pub struct Ahead {
    /// Whether the chip runs ahead at all.
    pub(crate) on: bool,
    /// Whether it met something that this can't follow.
    pub lost_way: bool,
    /// Whether it has to stop as soon as a tick is done, since the rig may want to set something then.
    pub hold: bool,
    pub stops: Vec<Stop>,
    /// The ticks that were done on the way. Each stop's count says which are over.
    pub done: Vec<Tick>,
    /// The voltages that the rig brought and that no pin was driven with yet.
    pub wires: Vec<[f64; 6]>,
    pub pins: [usize; 6],
    pub eye: u32,
    pub(crate) deeds: Vec<Deed>,
    pub(crate) debt: Option<Debt>,
    /// Whether the program asked for a number that isn't there yet, and which.
    pub(crate) asked: Option<Debt>,
    /// What the probe wants to know of the processor at each stop.
    pub(crate) words: Vec<[u64; 20]>,
    /// When the pins were last driven, and which they are, by their bits. None if one of them has nothing to slow it.
    pub(crate) driven: u64,
    pub(crate) lanes: u64,
    /// The femtoseconds in a step, and how many ticks were done at the last stop.
    stride: u64,
    pub(crate) told: u64,
}

impl Ahead {
    pub(crate) fn new() -> Ahead {
        Ahead {
            on: false, lost_way: false, hold: true, stops: Vec::new(), done: Vec::new(), wires: Vec::new(), pins: [0; 6], eye: 0, deeds: Vec::new(),
            debt: None, asked: None, words: Vec::new(), driven: 0, lanes: 0, stride: 0, told: 0,
        }
    }
}

impl Chip {
    /// From here on the chip runs ahead, in steps of so many femtoseconds. The rig drives these pins.
    pub fn go_ahead(&mut self, stride: u64, pins: [usize; 6]) {
        self.ahead.on = true;
        self.ahead.stride = stride;
        self.ahead.pins = pins;
        self.ahead.told = self.ticks;
        self.ahead.lanes = 0;
        for pin in pins {
            self.ahead.lanes |= 1 << (pin & 7);
        }
        for pin in pins {
            if self.nodes.ohms[pin & 7] * self.nodes.farads[pin & 7] <= 0.0 {
                self.ahead.lanes = 0;
            }
        }
        self.ahead.done.clear();
        self.ahead.stops.clear();
        self.ahead.wires.clear();
        self.ahead.deeds.clear();
        let when = self.now();
        // The probe takes no state before the first step, so this one is marked.
        self.ahead.deeds.push(Deed { when, gain: 0.0, work: Work::Drive, adc: 0, pin: 0, item: 1 });
    }

    /// Runs on until the program needs a voltage that isn't known yet. The voltages for every stop so far have to be there.
    pub fn stride(&mut self) {
        // A tick may have been done since the last stop. The rig hasn't seen that one yet.
        let unseen = (self.ticks - self.ahead.told) as usize;
        let seen = self.ahead.done.len().saturating_sub(unseen);
        self.ahead.done.drain(..seen);
        self.ahead.stops.clear();
        self.work_off(true);
        if !self.pay() {
            self.next_step();
        }
        loop {
            self.go();
            if self.ahead.lost_way {
                return;
            }
            if self.ahead.debt.is_some() {
                if !self.ahead.stops.is_empty() {
                    return;
                }
                // No step has ended since the rig last brought its voltages, so the converter saw nothing but those.
                self.work_off(true);
                self.pay();
                continue;
            }
            if self.stopped {
                self.ahead.lost_way = true;
                return;
            }
            if self.stop_here() {
                return;
            }
            self.next_step();
        }
    }

    /// Gives the program the converter's number that it waits for, if it does.
    fn pay(&mut self) -> bool {
        let Some(debt) = self.ahead.debt.take() else {
            return false;
        };
        let adc = &self.adc[debt.adc as usize & 1];
        let value = if debt.item < 4 { adc.results[debt.item as usize & 3] } else { adc.result };
        self.r[debt.to as usize & 15] = value;
        self.saw(debt.adc as usize, debt.item as usize, value);
        true
    }

    pub(crate) fn next_step(&mut self) {
        self.goal += self.ahead.stride;
        self.aim();
    }

    /// The end of a step of the rig: leaves a stop there, and says whether the chip has to wait for the rig.
    fn stop_here(&mut self) -> bool {
        let eyed = self.byte(self.ahead.eye);
        self.leave_stop(eyed)
    }

    pub(crate) fn leave_stop(&mut self, eyed: u8) -> bool {
        if self.stale {
            self.shown = self.levels();
            self.stale = false;
            self.turns += 1;
        }
        if self.probe.is_some() {
            self.ahead.words.push(self.words());
        }
        let when = self.now();
        self.ahead.deeds.push(Deed { when, gain: 0.0, work: Work::Drive, adc: 0, pin: 0, item: 0 });
        if self.ticks != self.ahead.told {
            // The rig looks at a tick when its own step ends. If the next tick has begun by then, right behind this one, the rig finds the
            // first of that one's readings here.
            if let Some(tick) = self.ahead.done.last_mut() {
                *tick = self.last;
            }
        }
        let fresh = self.ticks != self.ahead.told && self.ahead.hold;
        self.ahead.told = self.ticks;
        let stop = Stop { eyed, ..self.standing() };
        self.ahead.stops.push(stop);
        fresh || self.ahead.stops.len() >= FAR
    }

    /// How the chip stands now.
    pub fn standing(&self) -> Stop {
        Stop {
            out: self.out(), turns: if self.stale { u64::MAX } else { self.turns }, ticks: self.ticks, late: self.late, instructions: self.instructions, notes: self.notes.len(),
            resets: self.resets, deepest: self.lowest[0], lost: self.lost, eyed: self.byte(self.ahead.eye),
        }
    }

    /// Works off the list, as far as the voltages reach. At the end of a run nobody drives the pins any more: the list is then worked off
    /// up to the stop that the rig has reached.
    fn work_off(&mut self, drives: bool) {
        let deeds = std::mem::take(&mut self.ahead.deeds);
        let wires = std::mem::take(&mut self.ahead.wires);
        let words = std::mem::take(&mut self.ahead.words);
        let mut brought = wires.iter();
        let mut marks = words.iter();
        for deed in &deeds {
            if deed.work == Work::Drive {
                if let (Some(sum), true) = (self.probe, deed.item == 0) {
                    if let Some(words) = marks.next() {
                        self.probe = Some(self.mark(sum, words));
                    }
                }
                let Some(volts) = brought.next() else {
                    break;
                };
                self.follow_all(deed.when);
                for k in 0..6 {
                    self.nodes.source[self.ahead.pins[k] & 7] = volts[k];
                }
            } else {
                self.work(deed);
            }
        }
        if drives && brought.next().is_some() {
            // There were more voltages than stops, and that can't be.
            self.ahead.lost_way = true;
        }
        self.ahead.deeds = deeds;
        self.ahead.wires = wires;
        self.ahead.words = words;
        self.ahead.deeds.clear();
        self.ahead.wires.clear();
        self.ahead.words.clear();
    }

    /// The run ends at the last stop that the rig took, with all of its voltages brought. The chip's own count of what it did may be past
    /// that, and the stop's holds.
    pub fn end_ahead(&mut self) {
        if self.ahead.on {
            self.work_off(false);
        }
    }

    /// Has a converter work something out: now, or as soon as the voltages are known.
    #[inline]
    pub(crate) fn deed(&mut self, deed: Deed) {
        if self.ahead.on { self.ahead.deeds.push(deed) } else { self.work(&deed) }
    }

    #[inline]
    fn work(&mut self, deed: &Deed) {
        let k = deed.adc as usize & 1;
        match deed.work {
            Work::Drive => {}
            Work::Meet => {
                self.follow(deed.pin as usize, deed.when, 0.0);
                let hold = self.facts.hold;
                self.meets(deed.pin as usize, k, hold);
            }
            Work::Sample => {
                self.follow(deed.pin as usize, deed.when, self.facts.hold);
                let volts = self.nodes.volts[deed.pin as usize & 7];
                self.sampled(k, volts, deed.item == 1);
            }
            Work::Amplified => {
                self.follow(deed.pin as usize, deed.when, 0.0);
                let volts = self.nodes.volts[deed.pin as usize & 7] * deed.gain;
                self.sampled(k, volts, deed.item == 1);
            }
            Work::Keep => self.adc[k].results[deed.item as usize & 3] = self.adc[k].sum,
            Work::Give => self.adc[k].result = self.adc[k].sum >> (deed.when & 31),
        }
    }

    /// The tick that was the last to be done at a stop, by the stop's count.
    pub fn tick_at(&self, count: u64) -> Tick {
        let after = (self.ticks - count) as usize;
        let k = self.ahead.done.len().wrapping_sub(after + 1);
        match self.ahead.done.get(k) {
            Some(tick) => *tick,
            None => self.last,
        }
    }

    /// The program has read a converter's number.
    #[inline]
    pub(crate) fn saw(&mut self, k: usize, item: usize, value: u32) {
        if item == 4 {
            if k == 0 {
                self.last.read[3] = value;
            }
        } else if k == 1 {
            self.last.read[if item < 3 { item } else { 4 }] = value;
        }
    }
}
