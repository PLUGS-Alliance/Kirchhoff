//! ST's analog-to-digital converters of the G4 family: one or two of them, and the registers that they share.
//!
//! The rules are those of ST's manual RM0440, chapter 21: the way to switch one on, the regular and the injected
//! sequence, how the second breaks into the first, triggers, sampling times and oversampling. The model stops where the
//! manual says that software must not do a thing, and for what it doesn't have: watchdogs on the value, offsets,
//! differences of two pins, working in pairs, and the injected queue with more than one entry.
//!
//! A converter asks the chip around it for two things: to join a pin to its capacitor, and to say how many volts the
//! capacitor has when the sampling ends.

use crate::board::Pin;

/// Where a channel's voltage comes from.
#[derive(Clone, Copy)]
pub enum Input {
    Pin(Pin),
    /// The amplifier of this place among the chip's parts.
    Amplifier(usize),
}

#[derive(Clone)]
pub struct ConverterFacts {
    /// For each converter, its channels and where they come from.
    pub inputs: Vec<Vec<(u32, Input)>>,
    /// The timers that can start a sequence: whether it is the injected one, the number, and the timer's place among
    /// the chip's parts.
    pub triggers: Vec<(bool, u32, usize)>,
    pub bits: u32,
    /// The capacitor that holds the voltage, in farads.
    pub hold: f64,
    /// The time until a converter's own supply is up, in seconds.
    pub supply: f64,
    /// Clocks of the converter for its calibration, from being switched on until it is ready, and from a trigger until
    /// the sampling starts.
    pub calibrates: u64,
    pub readies: u64,
    pub starts: u64,
    /// The most clocks a second.
    pub most: u64,
}

/// A way in which a check spoils the converters. Never set in use.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ConverterFlaw {
    /// The first channel of a sequence is converted again and again.
    StaysAtFirst,
    /// Results of the injected sequence go to the registers in the wrong order.
    TurnsRound,
    /// The end of a sequence isn't shown.
    NoEnd,
    /// The value is four steps too high.
    TooHigh,
}

pub const CONVERTER_FLAWS: [ConverterFlaw; 4] =
    [ConverterFlaw::StaysAtFirst, ConverterFlaw::TurnsRound, ConverterFlaw::NoEnd, ConverterFlaw::TooHigh];

const NEVER: u64 = u64::MAX;

/// Half clocks of the converter for each sampling time that a program can choose.
const SAMPLING: [u64; 8] = [5, 13, 25, 49, 95, 185, 495, 1281];

/// Bits of the control register.
const ON: u32 = 1 << 0;
const OFF: u32 = 1 << 1;
const REGULAR: u32 = 1 << 2;
const INJECTED: u32 = 1 << 3;
const REGULAR_STOP: u32 = 1 << 4;
const INJECTED_STOP: u32 = 1 << 5;
const SUPPLIED: u32 = 1 << 28;
const ASLEEP: u32 = 1 << 29;
const DIFFERENCE: u32 = 1 << 30;
const CALIBRATES: u32 = 1 << 31;

/// Flags.
const READY: u32 = 1 << 0;
const SAMPLED: u32 = 1 << 1;
const ONE_DONE: u32 = 1 << 2;
const ALL_DONE: u32 = 1 << 3;
const LOST: u32 = 1 << 4;
const INJECTED_DONE: u32 = 1 << 5;
const INJECTED_ALL: u32 = 1 << 6;

/// Bits of the settings.
const QUEUE_OFF: u32 = 1 << 31;

/// What a converter wants from the chip around it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Nothing,
    /// Join this channel to the capacitor, which has these volts.
    Join(u32, f64),
    /// The sampling of this channel ends: `sampled` wants its volts.
    Volts(u32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Still,
    /// A sequence has been started, and the sampling begins when its time comes.
    Starts,
    Samples,
    Converts,
}

/// How far a sequence has come.
#[derive(Clone, Copy)]
struct Run {
    goes: bool,
    /// The place in the sequence, and in oversampling how many samples there are and their sum.
    place: u32,
    samples: u32,
    sum: u32,
}

const REST: Run = Run { goes: false, place: 0, samples: 0, sum: 0 };

#[derive(Clone)]
struct Unit {
    control: u32,
    flags: u32,
    interrupts: u32,
    settings: u32,
    more: u32,
    sampling: [u32; 2],
    order: [u32; 4],
    injected: u32,
    /// The injected sequence has been written since the queue was last emptied.
    queued: bool,
    data: u32,
    results: [u32; 4],
    limits: [u32; 3],
    /// Its supply is up from then on, in seconds.
    supplied: f64,
    /// It may not be switched on before then: the calibration has just ended.
    rested: u64,
    /// The regular sequence is 0, the injected one is 1.
    runs: [Run; 2],
    stage: Stage,
    breaks_in: bool,
    until: u64,
    ends: u64,
    /// The volts on its capacitor, and the code of the last sample.
    held: f64,
    code: u32,
}

const FRESH: Unit = Unit {
    control: ASLEEP, flags: 0, interrupts: 0, settings: QUEUE_OFF, more: 0, sampling: [0; 2], order: [0; 4],
    injected: 0, queued: false, data: 0, results: [0; 4], limits: [0x0FFF_0000, 0x00FF_0000, 0x00FF_0000],
    supplied: f64::INFINITY, rested: 0, runs: [REST; 2], stage: Stage::Still, breaks_in: false, until: NEVER,
    ends: NEVER, held: 0.0, code: 0,
};

#[derive(Clone)]
pub struct Converters {
    pub facts: ConverterFacts,
    units: Vec<Unit>,
    common: u32,
    pub flaw: Option<ConverterFlaw>,
}

/// The time now, in clocks of the processor and in seconds, and the processor's rate.
#[derive(Clone, Copy)]
pub struct Moment {
    pub clock: u64,
    pub seconds: f64,
    pub hertz: u64,
}

impl Converters {
    pub fn new(facts: ConverterFacts) -> Converters {
        let units = vec![FRESH; facts.inputs.len()];
        Converters { facts, units, common: 0, flaw: None }
    }

    /// The processor's clocks in one of the converters'.
    fn divider(&self) -> Result<u64, String> {
        match self.common >> 16 & 3 {
            1 => Ok(1),
            2 => Ok(2),
            3 => Ok(4),
            _ => Err(String::from("the model's converters only run from the processor's clock")),
        }
    }

    pub fn units(&self) -> usize {
        self.units.len()
    }

    pub fn is_busy(&self) -> bool {
        self.units.iter().any(|unit| unit.control & (ON | CALIBRATES) != 0)
    }

    /// When a converter next does something, and which one.
    pub fn due(&self) -> (u64, usize) {
        let mut best = (NEVER, 0);
        for (k, unit) in self.units.iter().enumerate() {
            if unit.until < best.0 {
                best = (unit.until, k);
            }
        }
        best
    }

    /// Whether their shared interrupt is up.
    pub fn asks(&self) -> bool {
        self.units.iter().any(|unit| unit.flags & unit.interrupts != 0)
    }

    /// Where a channel's voltage comes from.
    pub fn input(&self, k: usize, channel: u32) -> Result<Input, String> {
        match self.facts.inputs[k].iter().find(|input| input.0 == channel) {
            Some(input) => Ok(input.1),
            None => Err(format!("the chip's file has no input for channel {} of converter {}", channel, k + 1)),
        }
    }

    /// A timer tells the other parts something.
    pub fn trigger(&mut self, timer: usize, now: u64) -> Result<(), String> {
        for k in 0..self.units.len() {
            for injected in [false, true] {
                let unit = &self.units[k];
                let (edge, number, waits) = if injected {
                    (unit.injected >> 7 & 3, unit.injected >> 2 & 31, unit.control & INJECTED != 0)
                } else {
                    (unit.settings >> 10 & 3, unit.settings >> 5 & 31, unit.control & REGULAR != 0)
                };
                let wired = self.facts.triggers.iter().any(|&wire| wire == (injected, number, timer));
                if edge == 0 || !waits || !wired {
                    continue;
                }
                if edge != 1 {
                    return Err(String::from("the model's converters only start at a trigger's rise"));
                }
                self.start(k, injected, now)?;
            }
        }
        Ok(())
    }

    /// Starts a sequence. One that comes while its own kind still runs is lost.
    fn start(&mut self, k: usize, injected: bool, now: u64) -> Result<(), String> {
        let divider = self.divider()?;
        let begins = now + self.facts.starts * divider;
        let unit = &mut self.units[k];
        let which = injected as usize;
        if unit.runs[which].goes {
            return Ok(());
        }
        unit.runs[which] = Run { goes: true, ..REST };
        if injected {
            // It breaks off the regular conversion, which is made again later.
            unit.breaks_in = true;
            unit.stage = Stage::Starts;
            unit.until = begins;
            let steps = unit.more >> 10 & 1 == 1 && unit.more >> 1 & 1 == 0 && unit.more >> 9 & 1 == 0;
            if steps {
                unit.runs[0].samples = 0;
                unit.runs[0].sum = 0;
            }
        } else if unit.stage == Stage::Still {
            unit.breaks_in = false;
            unit.stage = Stage::Starts;
            unit.until = begins;
        }
        Ok(())
    }

    /// The channel at a sequence's place.
    fn channel(&self, k: usize, injected: bool, place: u32) -> u32 {
        let unit = &self.units[k];
        let place = if self.flaw == Some(ConverterFlaw::StaysAtFirst) { 0 } else { place };
        if injected {
            return unit.injected >> (9 + 6 * place) & 31;
        }
        // The first register also holds the length, so it has four channels and the others have five.
        let slot = place + 1;
        unit.order[(slot / 5) as usize & 3] >> (6 * (slot % 5)) & 31
    }

    fn half_clocks(&self, k: usize, channel: u32) -> u64 {
        let register = self.units[k].sampling[(channel / 10) as usize & 1];
        SAMPLING[(register >> (3 * (channel % 10)) & 7) as usize]
    }

    /// What a converter does when its time has come.
    pub fn turn(&mut self, k: usize) -> Result<Ask, String> {
        let now = self.units[k].until;
        if self.units[k].control & CALIBRATES != 0 {
            let rest = 4 * self.divider()?;
            let unit = &mut self.units[k];
            unit.control &= !CALIBRATES;
            unit.rested = now + rest;
            unit.until = NEVER;
            return Ok(Ask::Nothing);
        }
        if self.units[k].stage == Stage::Still {
            // The only other thing that it waits for is to be ready.
            let unit = &mut self.units[k];
            unit.flags |= READY;
            unit.until = NEVER;
            return Ok(Ask::Nothing);
        }
        let injected = self.units[k].breaks_in;
        let place = self.units[k].runs[injected as usize].place;
        let channel = self.channel(k, injected, place);
        match self.units[k].stage {
            Stage::Starts => {
                let divider = self.divider()?;
                let sampling = self.half_clocks(k, channel);
                let unit = &mut self.units[k];
                // Fewer bits take two clocks less each time.
                let converting = 25 - 4 * (unit.settings >> 3 & 3) as u64;
                unit.stage = Stage::Samples;
                unit.until = now + sampling * divider / 2;
                unit.ends = now + (sampling + converting) / 2 * divider;
                Ok(Ask::Join(channel, unit.held))
            }
            Stage::Samples => {
                let unit = &mut self.units[k];
                unit.stage = Stage::Converts;
                unit.until = unit.ends;
                unit.flags |= SAMPLED;
                Ok(Ask::Volts(channel))
            }
            _ => {
                self.finish(k, injected);
                Ok(Ask::Nothing)
            }
        }
    }

    /// The capacitor's volts at the end of the sampling, as a part of the reference.
    pub fn sampled(&mut self, k: usize, volts: f64, reference: f64) {
        let less = self.units[k].settings >> 3 & 3;
        let steps = (1u32 << (self.facts.bits - 2 * less)) as f64;
        let mut near = (volts / reference * steps).round();
        if self.flaw == Some(ConverterFlaw::TooHigh) {
            near += 4.0;
        }
        let unit = &mut self.units[k];
        unit.held = volts;
        unit.code = if near < 0.0 { 0 } else if near > steps - 1.0 { steps as u32 - 1 } else { near as u32 };
    }

    /// A conversion is done: its result goes to its place, and the next one follows at once.
    fn finish(&mut self, k: usize, injected: bool) {
        let flaw = self.flaw;
        let unit = &mut self.units[k];
        let which = injected as usize;
        let mut run = unit.runs[which];
        let mut value = unit.code;
        if unit.more >> which & 1 == 1 {
            run.samples += 1;
            run.sum += unit.code;
            if run.samples < 2 << (unit.more >> 2 & 7) {
                unit.runs[which] = run;
                self.next(k);
                return;
            }
            let shift = unit.more >> 5 & 15;
            value = (run.sum + (1 << shift >> 1) >> shift) & 0xFFFF;
            run.samples = 0;
            run.sum = 0;
        }
        let last = if injected { unit.injected & 3 } else { unit.order[0] & 15 };
        let done = run.place == last;
        if injected {
            let slot = if flaw == Some(ConverterFlaw::TurnsRound) { last - run.place } else { run.place };
            unit.results[slot as usize & 3] = value;
            unit.flags |= INJECTED_DONE;
        } else {
            let full = unit.flags & ONE_DONE != 0;
            if full {
                unit.flags |= LOST;
            }
            if !full || unit.settings >> 12 & 1 == 1 {
                unit.data = value;
            }
            unit.flags |= ONE_DONE;
        }
        run.place += 1;
        if done {
            if flaw != Some(ConverterFlaw::NoEnd) {
                unit.flags |= if injected { INJECTED_ALL } else { ALL_DONE };
            }
            let again = !injected && unit.settings >> 13 & 1 == 1;
            run = Run { goes: again, ..REST };
            // A start by the program holds for one sequence, a start by a trigger until the program stops it.
            let edge = if injected { unit.injected >> 7 & 3 } else { unit.settings >> 10 & 3 };
            if edge == 0 && !again {
                unit.control &= !(if injected { INJECTED } else { REGULAR });
            }
        }
        unit.runs[which] = run;
        self.next(k);
    }

    /// Goes on with what is left: the injected sequence first.
    fn next(&mut self, k: usize) {
        let unit = &mut self.units[k];
        let now = unit.until;
        unit.breaks_in = unit.runs[1].goes;
        if unit.runs[0].goes || unit.runs[1].goes {
            unit.stage = Stage::Starts;
            unit.until = now;
        } else {
            unit.stage = Stage::Still;
            unit.until = NEVER;
        }
    }

    pub fn read(&mut self, offset: u32) -> Option<u32> {
        let k = (offset >> 8) as usize;
        if k == 3 {
            return match offset {
                0x300 => {
                    let second = self.units.get(1).map_or(0, |unit| unit.flags);
                    Some(self.units[0].flags | second << 16)
                }
                0x308 => Some(self.common),
                _ => None,
            };
        }
        let unit = self.units.get_mut(k)?;
        Some(match offset & 0xFF {
            0x00 => unit.flags,
            0x04 => unit.interrupts,
            0x08 => unit.control,
            0x0C => unit.settings,
            0x10 => unit.more,
            0x14 | 0x18 => unit.sampling[(offset >> 2 & 7) as usize - 5],
            0x20 | 0x24 | 0x28 => unit.limits[(offset >> 2 & 3) as usize],
            0x30..=0x3C => unit.order[(offset >> 2 & 3) as usize],
            0x40 => {
                unit.flags &= !ONE_DONE;
                unit.data
            }
            0x4C => unit.injected,
            0x60..=0x6C | 0xA0 | 0xA4 | 0xB0 => 0,
            0x80..=0x8C => unit.results[(offset >> 2 & 3) as usize],
            _ => return None,
        })
    }

    /// Writes a register. The error says why the model can't go on.
    pub fn write(&mut self, offset: u32, value: u32, now: Moment) -> Result<(), String> {
        let no = |why: &str| Err(String::from(why));
        let k = (offset >> 8) as usize;
        if k == 3 {
            if offset != 0x308 {
                return no("the model has no such register that the converters share");
            }
            if value & 0x1F != 0 {
                return no("the model's converters don't work in pairs");
            }
            if value != self.common && self.is_busy() {
                return no("the converters' shared settings were changed while one is on, which the manual forbids");
            }
            self.common = value & 0x01FF_0000;
            return Ok(());
        }
        if k >= self.units.len() {
            return no("the chip's file has no such converter");
        }
        if offset & 0xFF == 0x08 {
            return self.order(k, value, now);
        }
        let unit = &mut self.units[k];
        let starts = unit.control & (REGULAR | INJECTED);
        match offset & 0xFF {
            // A flag is cleared by writing it as 1.
            0x00 => unit.flags &= !value,
            0x04 => {
                if value & !0x7F != 0 {
                    return no("the model's converters have no such interrupt");
                }
                unit.interrupts = value;
            }
            0x0C => {
                if value & 0x7FFF_C007 != 0 {
                    return no("the model's converters don't have this setting");
                }
                if value != unit.settings && starts != 0 {
                    return no("a converter's settings were changed while it is started, which the manual forbids");
                }
                if (value ^ unit.settings) & QUEUE_OFF != 0 {
                    unit.injected = 0;
                    unit.queued = false;
                }
                unit.settings = value;
            }
            0x10 => {
                if value & !0x07FF != 0 {
                    return no("the model's converters don't have this setting");
                }
                if value != unit.more && starts != 0 {
                    return no("a converter's oversampling was changed while it is started, which the manual forbids");
                }
                if value >> 9 & 1 == 1 || value >> 5 & 15 > 8 {
                    return no("the model's converters don't have this kind of oversampling");
                }
                unit.more = value;
            }
            0x14 | 0x18 => {
                if starts != 0 {
                    return no("a sampling time was changed while the converter is started, which the manual forbids");
                }
                unit.sampling[(offset >> 2 & 7) as usize - 5] = value;
            }
            0x20 | 0x24 | 0x28 => unit.limits[(offset >> 2 & 3) as usize] = value,
            0x30..=0x3C => {
                if unit.control & REGULAR != 0 {
                    return no("the regular sequence was changed while it is started, which the manual forbids");
                }
                unit.order[(offset >> 2 & 3) as usize] = value;
            }
            0x4C => {
                let queue = unit.settings & QUEUE_OFF == 0;
                if queue && unit.queued || !queue && unit.control & INJECTED != 0 {
                    return no("the model's injected queue only has one entry");
                }
                unit.injected = value;
                unit.queued = true;
            }
            0x60..=0x6C | 0xA0 | 0xA4 | 0xB0 if value == 0 => {}
            _ => return no("the model's converters don't have this register, or this setting of it"),
        }
        Ok(())
    }

    /// Writes the control register. Most of its bits are orders, which only count when they are written as 1.
    fn order(&mut self, k: usize, value: u32, now: Moment) -> Result<(), String> {
        let no = |why: &str| Err(format!("converter {}: {}", k + 1, why));
        let old = self.units[k].control;
        let new = value & !old;
        if value & 0x0FFF_FFC0 != 0 {
            return no("a reserved bit was set");
        }
        if (value ^ old) & (SUPPLIED | ASLEEP | DIFFERENCE) != 0 {
            if old & (CALIBRATES | 0x3F) != 0 {
                return no("its supply was changed while it is on, which the manual forbids");
            }
            let unit = &mut self.units[k];
            unit.control = value & (SUPPLIED | ASLEEP | DIFFERENCE);
            if value & SUPPLIED == 0 || value & ASLEEP != 0 {
                unit.supplied = f64::INFINITY;
            } else if old & SUPPLIED == 0 || old & ASLEEP != 0 {
                unit.supplied = now.seconds + self.facts.supply;
            }
        }
        if new & (CALIBRATES | ON) != 0 {
            if old & (CALIBRATES | 0x3F) != 0 || new & CALIBRATES != 0 && new & ON != 0 {
                return no("it was calibrated or switched on while it does something else, which the manual forbids");
            }
            if now.seconds < self.units[k].supplied {
                return no("it was calibrated or switched on before its own supply was up");
            }
            if now.clock < self.units[k].rested {
                return no("it was switched on less than four of its clocks after its calibration");
            }
            let divider = self.divider()?;
            if now.hertz > self.facts.most * divider {
                return no("its clock is faster than the maker allows");
            }
            let takes = if new & ON != 0 { self.facts.readies } else { self.facts.calibrates };
            let unit = &mut self.units[k];
            unit.control |= new & (CALIBRATES | ON);
            unit.until = now.clock + takes * divider;
        }
        let orders = new & (REGULAR | INJECTED);
        if orders != 0 {
            if old & ON == 0 || old & OFF != 0 || self.units[k].flags & READY == 0 && self.units[k].until != NEVER {
                return no("it was started before it was ready, which the manual forbids");
            }
            self.units[k].control |= orders;
            for injected in [true, false] {
                let bit = if injected { INJECTED } else { REGULAR };
                let unit = &self.units[k];
                // The queue takes no start from the program.
                let queue = injected && unit.settings & QUEUE_OFF == 0;
                let edge = if injected { unit.injected >> 7 & 3 } else { unit.settings >> 10 & 3 };
                if orders & bit != 0 && edge == 0 && !queue {
                    self.start(k, injected, now.clock)?;
                }
            }
        }
        if new & (REGULAR_STOP | INJECTED_STOP) != 0 {
            self.stop(k, new, now.clock);
        }
        if new & OFF != 0 {
            let unit = &mut self.units[k];
            if unit.control & (REGULAR | INJECTED) != 0 || unit.control & ON == 0 {
                return no("it was switched off while it is started, which the manual forbids");
            }
            unit.control &= !ON;
            unit.flags &= !READY;
            unit.until = NEVER;
        }
        Ok(())
    }

    /// Breaks sequences off. The model does it at once.
    fn stop(&mut self, k: usize, orders: u32, now: u64) {
        let unit = &mut self.units[k];
        let was = unit.breaks_in;
        for (order, start, which) in [(REGULAR_STOP, REGULAR, 0), (INJECTED_STOP, INJECTED, 1)] {
            if orders & order != 0 {
                unit.control &= !start;
                unit.runs[which] = REST;
            }
        }
        let broken = !unit.runs[was as usize].goes;
        if unit.stage != Stage::Still && broken {
            unit.until = now;
            self.next(k);
        }
    }
}
