//! An STM32G431 as the twin needs it: the processor, its interrupts, and the parts that the firmware uses.
//!
//! It runs the very bytes that would go into the chip's flash, and counts the cycles. Outside are only voltages at the
//! pins that read, and levels at the pins that drive. What the firmware does wrong on the way, such as writing to a part
//! whose clock is off, goes on a list, because the real chip would say nothing.
//!
//! None of this is proved. The firmware station runs each tick of the control code a second time, as Rattle compiles it for
//! this computer, and both have to say the same.

mod ahead;
mod cpu;
mod decode;
mod native;
mod parts;
mod piece;
mod quick;
mod spell;
mod store;

use std::simd::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use crate::ahead::Ahead;
use crate::decode::{Op, FRESH};
use crate::parts::{Adc, Clocks, Core, Nodes, Pads, Tap, Timer, Watchdog, FIVE};
use crate::quick::Ready;
use crate::store::{Programmer, ONCE_SIZE, PROGRAMMER};

pub use crate::ahead::{Stop, NOWHERE};
pub use crate::store::ONCE;

pub const FLASH: u32 = 0x0800_0000;
pub const RAM: u32 = 0x2000_0000;

/// What RAM holds before a program writes to it, so that a look later shows how far the stacks went.
pub const PAINT: u8 = 0xA5;

/// A pin of the chip: its port, 0 for A and 1 for B, and its number.
pub type Pad = (usize, u32);

/// Which pin the board uses for what, from the device file's nets.
#[derive(Clone, Copy)]
pub struct Board {
    /// High stops every driver.
    pub stop: Pad,
    /// The two switches at the panel. The model's timers reach PA8 and PA9 alone.
    pub switches: [Pad; 2],
    /// The bridge: the first leg's high and low switch, then the second's.
    pub legs: [Pad; 4],
    /// The relays in the line and in the neutral.
    pub relays: [Pad; 2],
    pub lamp: Pad,
}

/// What the twin has to know of the chip, from the device file.
#[derive(Clone, Copy)]
pub struct Facts {
    pub crystal: f64,
    pub inner: f64,
    pub crystal_starts: f64,
    pub loop_locks: f64,
    /// The watchdog's own oscillator.
    pub slow: f64,
    pub flash: usize,
    pub ram: usize,
    /// The highest clock that each number of waits allows is this many hertz for each step.
    pub flash_step: f64,
    pub most_clock: f64,
    pub most_converter: f64,
    /// The converter's sampling capacitor, in farads.
    pub hold: f64,
    pub reference: f64,
    /// Steps of noise at each conversion.
    pub noise: f64,
    pub board: Board,
}

/// One pass of the control interrupt, from the timer that starts the converter to the last write.
#[derive(Clone, Copy)]
pub struct Tick {
    pub started: u64,
    pub entered: u64,
    pub done: u64,
    /// What the program read: the two lines, the panel, the current and the link.
    pub read: [u32; 5],
    pub out: Out,
    /// What the two timers will take at their next period.
    pub next: [u32; 2],
}

/// The levels at the pins that drive something.
#[derive(Clone, Copy)]
pub struct Out {
    /// Whether the drivers are let run. A pin that drives nothing leaves them off, by the resistor beside them.
    pub run: bool,
    /// The share of a period for which each switch at the panel is on.
    pub on: [f64; 2],
    /// The bridge's four switches: the first leg's high and low one, then the second's.
    pub legs: [bool; 4],
    /// The relays in the line and in the neutral.
    pub relays: [bool; 2],
    pub lamp: bool,
}

#[derive(Clone)]
pub struct Chip {
    pub facts: Facts,
    flash: Vec<u8>,
    ram: Vec<u8>,
    ops: Vec<Op>,
    /// The same instructions, made ready: see `dash`.
    ready: Option<Box<Ready>>,

    r: [u32; 16],
    /// The two stack pointers, one for handlers and one for tasks. The one in use is in `r`, and the other here.
    other_sp: u32,
    on_process: bool,
    negative: bool,
    zero: bool,
    carry: bool,
    over: bool,
    masked: bool,
    base: u32,
    main_sp: u32,
    /// The exceptions that run now, the innermost last.
    active: Vec<u32>,
    sleeping: bool,
    line: u32,

    /// Cycles since power came on, and when something happens next that isn't an instruction.
    pub cycle: u64,
    soon: u64,
    until: u64,
    /// The same without the converters, which have something to do far more often than the rest.
    others: u64,
    /// When something is due that the program has to stop for, whether one converter's conversions are let wait, and which one's. And when
    /// the last instruction began.
    stop: u64,
    lazy: bool,
    waits_for: usize,
    began: u64,
    /// Whether the program was spelled out as functions of this crate, and where the one that runs began, before and after its first wait for
    /// the flash.
    native: bool,
    sound: Arc<Vec<bool>>,
    from: u64,
    opened: u64,
    /// How often `one` had to take each instruction, and then how often a stretch was made ready there, over all the chips that come of this
    /// one. Only `spell` wants to know.
    taken: Option<Arc<Vec<AtomicU32>>>,
    /// When a period of the first two timers ends that changes nothing.
    quiet: u64,
    /// Up to this cycle there is nothing but instructions. 0 as soon as something else has to be looked at.
    limit: u64,
    /// Femtoseconds: the length of a cycle, and the moment at which it last changed.
    long: u64,
    since: u64,
    since_cycle: u64,
    goal: u64,

    clocks: Clocks,
    core: Core,
    pads: Pads,
    one: Timer,
    two: Timer,
    six: Timer,
    adc: [Adc; 2],
    /// Where each of a converter's channels comes from: the four of the injected kind, and the slow one.
    taps: [[Tap; 5]; 2],
    /// What both converters share, such as their clock.
    common: u32,
    amp: u32,
    dog: Watchdog,
    nodes: Nodes,
    /// How far a pin comes to what drives it in a time, for the times that came up last: see `follow`.
    fades: Vec<(u64, f64)>,
    /// The same for all pins at once, with nothing on them.
    rows: Vec<(u64, [f64; 8])>,
    dice: u64,
    /// What the pins drove when they were last worked out, whether something has changed since, and how often it did.
    shown: Out,
    stale: bool,
    turns: u64,
    /// What the factory set: the options, the pages that can't be written, and where the chip starts.
    locks: [u32; 3],
    /// The one-time area, and the flash interface's program step. Pins held from outside, and at which level.
    once: Vec<u8>,
    programmer: Programmer,
    strapped: [u32; 2],
    strap_level: [u32; 2],
    /// The memory protection: whether it is on, which block is chosen, and each block's base and setting. And the blocks that can't be
    /// written now, by their first place and their length.
    fenced: bool,
    block: usize,
    blocks: [[u32; 2]; 8],
    shut: [(u32, u32); 8],
    shuts: usize,
    /// Where the blocks in RAM begin that are shut now, and how far they go, with what lies between them.
    wall: (u32, u32),

    /// What the firmware did wrong, in words, each thing once.
    pub notes: Vec<String>,
    /// Set if the chip met something that this model doesn't know. Nothing after it counts.
    pub lost: bool,
    pub resets: u32,
    pub instructions: u64,
    /// With a number here, all of the chip's state goes into it after each step of the rig, so two versions of this model can be held
    /// against each other cycle by cycle.
    pub probe: Option<u64>,
    /// Takes no short way: each instruction by `one`, each conversion at its own cycle, and nothing worked out before is used again. The
    /// answers have to be the same, only later. The station `trip-bits` holds the two against each other.
    pub careful: bool,
    /// How the chip runs ahead of the circuit, if it does.
    pub ahead: Ahead,
    pub ticks: u64,
    pub last: Tick,
    /// Starts of the converter that came before the last tick was done.
    pub late: u64,
    pub busy: u64,
    stuck: bool,
    stopped: bool,
    lowest: [u32; 2],
}

/// How many times each pin keeps, with the converter's capacitor on it and without.
const FADES: usize = 256;

pub const NOTHING: Out = Out { run: false, on: [0.0, 0.0], legs: [false; 4], relays: [false; 2], lamp: false };

impl Chip {
    /// A chip with this in its flash, at the moment when power comes on. Each pin that reads has the resistance and the
    /// capacitance of what drives it.
    pub fn new(facts: Facts, image: &[u8], sources: &[(f64, f64); 8]) -> Result<Chip, String> {
        if image.len() > facts.flash {
            return Err(format!("the firmware has {} bytes, and the flash has space for {}", image.len(), facts.flash));
        }
        let mut flash = image.to_vec();
        while flash.len() % 8 != 0 {
            flash.push(0xFF);
        }
        let slots = flash.len() / 2;
        let mut nodes = parts::QUIET;
        for k in 0..8 {
            nodes.ohms[k] = sources[k].0;
            nodes.farads[k] = sources[k].1;
        }
        let mut chip = Chip {
            facts,
            flash,
            ram: vec![PAINT; facts.ram],
            ops: vec![FRESH; slots],
            ready: Some(Box::new(Ready::new(slots))),
            r: [0; 16],
            other_sp: 0,
            on_process: false,
            negative: false,
            zero: false,
            carry: false,
            over: false,
            masked: false,
            base: 0,
            main_sp: 0,
            active: Vec::new(),
            sleeping: false,
            line: 0,
            cycle: 0,
            soon: 0,
            until: 0,
            others: 0,
            limit: 0,
            stop: 0,
            lazy: false,
            waits_for: 0,
            began: 0,
            native: false,
            sound: Arc::new(Vec::new()),
            from: 0,
            opened: 0,
            taken: None,
            quiet: u64::MAX,
            long: (FIVE / facts.inner) as u64,
            since: 0,
            since_cycle: 0,
            goal: 0,
            clocks: parts::COLD,
            core: parts::CORE,
            pads: parts::PADS,
            one: parts::TIMER,
            two: parts::TIMER,
            six: parts::TIMER,
            adc: [parts::ADC, parts::ADC],
            taps: [[parts::UNTAPPED; 5]; 2],
            common: 0,
            amp: 0,
            dog: parts::DOG,
            nodes,
            fades: vec![(0, 0.0); 16 * FADES],
            rows: vec![(0, [0.0; 8]); FADES],
            dice: 1,
            shown: NOTHING,
            stale: true,
            turns: 0,
            locks: Chip::LOCKED, once: vec![0xFF; ONCE_SIZE], programmer: PROGRAMMER, strapped: [0; 2], strap_level: [0; 2], fenced: false, block: 0, blocks: [[0; 2]; 8], shut: [(0, 0); 8], shuts: 0, wall: (0, 0),
            notes: Vec::new(),
            lost: false,
            resets: 0,
            instructions: 0,
            probe: None,
            careful: false,
            ahead: Ahead::new(),
            ticks: 0,
            last: Tick { started: 0, entered: 0, done: 0, read: [0; 5], out: NOTHING, next: [0; 2] },
            late: 0,
            busy: 0,
            stuck: false,
            stopped: false,
            lowest: [0xFFFF_FFFF; 2],
        };
        chip.sound = chip.spelled();
        chip.native = chip.sound.contains(&true);
        chip.start();
        Ok(chip)
    }

    /// Adds a line to the list of what went wrong, once.
    fn note(&mut self, text: String) {
        for old in &self.notes {
            if *old == text {
                return;
            }
        }
        if self.notes.len() < 20 {
            self.notes.push(text);
        }
    }

    /// Stops the chip for good, since the model can't follow it.
    fn lose(&mut self, text: String) {
        self.note(text);
        self.lost = true;
        self.limit = 0;
    }

    /// The femtoseconds since power came on.
    fn now(&self) -> u64 {
        self.since + (self.cycle - self.since_cycle) * self.long
    }

    pub fn seconds(&self) -> f64 {
        self.now() as f64 / FIVE
    }

    /// The seconds between two counts of cycles, at the clock of now.
    pub fn lasts(&self, cycles: u64) -> f64 {
        cycles as f64 * self.long as f64 / FIVE
    }

    /// The length of a cycle changes now. What waits for a time, and not for a count of cycles, is moved.
    fn clock(&mut self, hertz: f64) {
        let now = self.now();
        let old = self.long;
        self.since = now;
        self.since_cycle = self.cycle;
        self.long = (FIVE / hertz) as u64;
        let cycle = self.cycle;
        let long = self.long;
        let moved = |at: u64| -> u64 {
            if at == u64::MAX || at < cycle { at } else { cycle + (at - cycle) * old / long }
        };
        self.clocks.crystal_at = moved(self.clocks.crystal_at);
        self.clocks.loop_at = moved(self.clocks.loop_at);
        self.dog.bites = moved(self.dog.bites);
        self.adc[0].supply = moved(self.adc[0].supply);
        self.adc[1].supply = moved(self.adc[1].supply);
        self.aim();
        self.plan();
    }

    fn aim(&mut self) {
        self.until = self.since_cycle + (if self.goal > self.since { self.goal - self.since } else { 0 }) / self.long;
        self.limit = 0;
    }

    /// The cycles that a time takes now.
    fn cycles(&self, seconds: f64) -> u64 {
        (seconds * FIVE / self.long as f64) as u64 + 1
    }

    /// Seeds the noise.
    pub fn seed(&mut self, seed: u64) {
        self.dice = seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0x3C6EF372FE94F82B;
        if self.dice == 0 {
            self.dice = 1;
        }
    }

    /// The voltage that drives a pin of port A, past its resistance, from now on.
    pub fn drive(&mut self, pin: usize, volts: f64) {
        let now = self.now();
        self.follow(pin, now, 0.0);
        self.nodes.source[pin & 7] = volts;
    }

    /// Lets every pin that reads settle at what drives it.
    pub fn settle(&mut self) {
        let now = self.now();
        self.nodes.volts = self.nodes.source;
        self.nodes.at = [now; 8];
    }

    /// The femtoseconds since power came on at a count of cycles, at the clock of now.
    pub(crate) fn at_cycle(&self, cycle: u64) -> u64 {
        if cycle > self.since_cycle { self.since + (cycle - self.since_cycle) * self.long } else { self.since }
    }

    /// Lets a pin that reads follow what drives it, past its resistance, up to a time in femtoseconds. `more` is a capacitance that
    /// stands on the pin meanwhile, as the converter's own does while it samples. A pin is brought up to the time when it is read or
    /// its source changes, so that the time of a reading counts to the femtosecond, and not to the step at which the twin drives it.
    ///
    /// How far it comes in a time depends on nothing but the time, the pin and whether the converter's capacitor is on it. The same few
    /// times come up over and over, so each is kept with the answer it gave.
    pub(crate) fn follow(&mut self, pin: usize, to: u64, more: f64) {
        let pin = pin & 7;
        if to <= self.nodes.at[pin] {
            return;
        }
        let gap = to - self.nodes.at[pin];
        let row = (pin * 2 + (more > 0.0) as usize) * FADES + (gap.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56) as usize;
        let mut kept = self.fades[row];
        if kept.0 != gap || self.careful {
            kept = (gap, self.fade(pin, gap, more));
            self.fades[row] = kept;
        }
        let (volts, source) = (self.nodes.volts[pin], self.nodes.source[pin]);
        self.nodes.volts[pin] = if kept.1 >= 0.0 { volts + (source - volts) * kept.1 } else { source };
        self.nodes.at[pin] = to;
    }

    /// The part of the way to its source that a pin goes in a time. Less than 0 for a pin with nothing to slow it: it is where its source is,
    /// which no part of the way says exactly.
    #[cold]
    #[inline(never)]
    fn fade(&self, pin: usize, gap: u64, more: f64) -> f64 {
        let slow = self.nodes.ohms[pin] * (self.nodes.farads[pin] + more);
        if slow > 0.0 { 1.0 - (-(gap as f64 / FIVE) / slow).exp() } else { -1.0 }
    }

    /// Lets all the pins that the rig drives follow their sources up to a time. Most of them stand where the rig last drove them, so all of
    /// those go the same time, side by side.
    pub(crate) fn follow_all(&mut self, to: u64) {
        let lanes = if self.careful { 0 } else { self.ahead.lanes };
        let at = Simd::<u64, 8>::from_array(self.nodes.at);
        let level = at.simd_eq(Simd::splat(self.ahead.driven)).to_bitmask() & lanes;
        for pin in self.ahead.pins {
            if level >> (pin & 7) & 1 == 0 {
                self.follow(pin, to, 0.0);
            }
        }
        if level != 0 && to > self.ahead.driven {
            let gap = to - self.ahead.driven;
            let row = (gap.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56) as usize;
            if self.rows[row].0 != gap {
                let mut all = [0.0; 8];
                for pin in 0..8 {
                    all[pin] = self.fade(pin, gap, 0.0);
                }
                self.rows[row] = (gap, all);
            }
            let share = Simd::<f64, 8>::from_array(self.rows[row].1);
            let (volts, source) = (Simd::<f64, 8>::from_array(self.nodes.volts), Simd::<f64, 8>::from_array(self.nodes.source));
            let goes = Mask::<i64, 8>::from_bitmask(level);
            self.nodes.volts = goes.select(volts + (source - volts) * share, volts).to_array();
            self.nodes.at = goes.select(Simd::splat(to), Simd::<u64, 8>::from_array(self.nodes.at)).to_array();
        }
        self.ahead.driven = to;
    }

    /// A converter's capacitor meets a pin, and shares what it still holds from the last channel.
    #[inline]
    pub(crate) fn meets(&mut self, pin: usize, k: usize, hold: f64) {
        let pin = pin & 7;
        self.nodes.volts[pin] = (self.nodes.volts[pin] * self.nodes.farads[pin] + self.adc[k].held * hold) / (self.nodes.farads[pin] + hold);
    }

    /// Runs on for so many seconds.
    pub fn run(&mut self, seconds: f64) {
        self.goal += (seconds * FIVE) as u64;
        if self.stopped {
            self.frozen();
        } else {
            self.aim();
            self.go();
        }
        if self.stale || self.careful {
            self.shown = self.levels();
            self.stale = false;
            self.turns += 1;
        }
        if let Some(sum) = self.probe {
            let words = self.words();
            self.probe = Some(self.mark(sum, &words));
        }
    }

    /// Its count of cycles and instructions, registers, flags, pins and noise, gathered into one number.
    #[inline(never)]
    fn mark(&self, sum: u64, words: &[u64; 20]) -> u64 {
        let mut sum = sum;
        let mut add = |word: u64| sum = (sum ^ word).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
        add(words[0]);
        add(words[1]);
        add(self.dice);
        for word in &words[2..20] {
            add(*word);
        }
        for k in 0..8 {
            add(self.nodes.volts[k].to_bits());
            add(self.nodes.at[k]);
        }
        sum
    }

    /// What the processor has to say to that: its counts, registers and flags.
    fn words(&self) -> [u64; 20] {
        let mut words = [0; 20];
        words[0] = self.cycle;
        words[1] = self.instructions;
        for k in 0..16 {
            words[2 + k] = self.r[k] as u64;
        }
        words[18] = self.other_sp as u64;
        words[19] = self.negative as u64 | (self.zero as u64) << 1 | (self.carry as u64) << 2 | (self.over as u64) << 3 | (self.sleeping as u64) << 4;
        words
    }

    /// What the pins drive now.
    pub fn out(&self) -> Out {
        if self.stale { self.levels() } else { self.shown }
    }

    /// A number that stands still for as long as the pins drive the same, or nothing if that isn't known now.
    pub fn turned(&self) -> Option<u64> {
        if self.stale { None } else { Some(self.turns) }
    }

    /// Has this chip and all that come of it count what `spell` wants to know. They do without what is spelled out already.
    pub fn counts(&mut self) -> Arc<Vec<AtomicU32>> {
        let taken: Arc<Vec<AtomicU32>> = Arc::new((0..2 * self.ops.len()).map(|_| AtomicU32::new(0)).collect());
        self.taken = Some(taken.clone());
        self.native = false;
        for op in &mut self.ops {
            *op = FRESH;
        }
        if let Some(ready) = &mut self.ready {
            ready.clear(0);
        }
        taken
    }

    /// The processor stops taking instructions from here on, and everything else goes on: a crash as bad as it gets.
    pub fn hang(&mut self) {
        self.stuck = true;
    }

    /// One bit of the flash is the other way round from here on.
    pub fn spoil(&mut self, at: u32, bit: u32) {
        if at >= FLASH && ((at - FLASH) as usize) < self.flash.len() {
            let k = (at - FLASH) as usize;
            self.flash[k] ^= 1 << (bit & 7);
            self.native = false;
            // What was read as an instruction here and just before is read anew.
            self.ops[k / 2] = FRESH;
            if let Some(ready) = &mut self.ready {
                ready.clear(0);
            }
            if k >= 2 {
                self.ops[k / 2 - 1] = FRESH;
            }
        }
    }

    /// What the factory leaves in a chip that nobody can read, load or start another way: level 2 of the read-out protection, a start from
    /// the main flash whatever the pin says, all 64 pages shut to writing, and the start locked to the flash.
    pub const LOCKED: [u32; 3] = [0xFBEF_F8CC, 0x003F_0000, 1 << 16];
    /// As ST sells it.
    pub const NEW: [u32; 3] = [0xFFEF_F8AA, 0x0000_003F, 0];

    /// Sets what the factory sets. The program sees it from its next start on, so this starts it.
    pub fn lock(&mut self, locks: [u32; 3]) {
        self.locks = locks;
        self.reset(0);
    }

    /// The program writes a word where it has no business to, from whatever it does now.
    pub fn stray(&mut self, at: u32, value: u32) {
        self.put(at, 4, value);
    }

    /// The crystal stops from here on.
    pub fn crack(&mut self) {
        self.lose_crystal();
    }

    /// A word of RAM or flash, for the twin's own look at the program. 0 if there is none.
    pub fn peek(&self, at: u32) -> u32 {
        let mut word = 0;
        for k in 0..4 {
            word |= (self.byte(at.wrapping_add(k)) as u32) << (8 * k);
        }
        word
    }

    pub fn byte(&self, at: u32) -> u8 {
        if at >= RAM && ((at - RAM) as usize) < self.ram.len() {
            self.ram[(at - RAM) as usize]
        } else if at >= FLASH && ((at - FLASH) as usize) < self.flash.len() {
            self.flash[(at - FLASH) as usize]
        } else if Chip::in_once(at, 1) {
            self.once[(at - ONCE) as usize]
        } else {
            0
        }
    }

    /// Writes a byte of RAM, as a debugger would.
    pub fn poke(&mut self, at: u32, value: u8) {
        if at >= RAM && ((at - RAM) as usize) < self.ram.len() {
            self.ram[(at - RAM) as usize] = value;
        }
    }

    /// The speed of the clock now.
    pub fn hertz(&self) -> f64 {
        FIVE / self.long as f64
    }

    /// By what part of a period the second switch follows the first.
    pub fn apart(&self) -> f64 {
        if self.one.length() == 0 || self.one.next == u64::MAX || self.two.next == u64::MAX {
            return 0.0;
        }
        let period = self.one.length();
        ((self.one.next + period - self.two.next % period) % period) as f64 / period as f64
    }
}
