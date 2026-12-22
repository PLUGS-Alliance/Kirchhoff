//! The parts around the processor, as far as the firmware uses them: registers in, registers out, and what each does in
//! between. The addresses and bits are from ST's own header for this chip, and the times from its datasheet.

use crate::ahead::{Debt, Deed, Work};
use crate::{Chip, Out, Pad, Tick};

/// Femtoseconds in a second.
pub const FIVE: f64 = 1.0e15;
const NEVER: u64 = u64::MAX;

/// What drives a pin that reads: a voltage behind a resistance, with a capacitor at the pin. `volts` is what the pin holds at `at`
/// femtoseconds.
#[derive(Clone, Copy)]
pub struct Node {
    pub volts: f64,
    pub source: f64,
    pub ohms: f64,
    pub farads: f64,
    pub at: u64,
}

pub const QUIET: Node = Node { volts: 0.0, source: 0.0, ohms: 0.0, farads: 0.0, at: 0 };

#[derive(Clone, Copy)]
pub struct Clocks {
    control: u32,
    config: u32,
    multiply: u32,
    ahb1: u32,
    ahb2: u32,
    apb1: u32,
    apb2: u32,
    pub cause: u32,
    failed: bool,
    pub crystal_at: u64,
    pub loop_at: u64,
    pub(crate) access: u32,
    /// Set once the supply of the core is up to the highest speed.
    boost: bool,
    cracked: bool,
}

pub const COLD: Clocks = Clocks {
    control: 0x500, config: 1, multiply: 0x1000, ahb1: 0x100, ahb2: 0, apb1: 0, apb2: 0, cause: 0, failed: false,
    crystal_at: NEVER, loop_at: NEVER, access: 0x600, boost: false, cracked: false,
};

/// The processor's own parts: which interrupts wait, which may come, and the kernel's timer.
#[derive(Clone, Copy)]
pub struct Core {
    pub waiting: u64,
    pub enabled: u64,
    pub order: [u8; 64],
    pub switch: bool,
    pub beat: bool,
    pub failing: bool,
    pub switch_order: u8,
    pub beat_order: u8,
    pub vectors: u32,
    beat_control: u32,
    beat_load: u32,
    /// Whether the count has been written since the reset. Until then it is unknown, and this model takes the longest.
    beat_cleared: bool,
    pub beat_next: u64,
    /// Whether something may have to interrupt. It's looked at again only then.
    pub look: bool,
}

pub const CORE: Core = Core {
    waiting: 0, enabled: 0, order: [0; 64], switch: false, beat: false, failing: false, switch_order: 0, beat_order: 0,
    vectors: 0, beat_control: 0, beat_load: 0, beat_cleared: false, beat_next: NEVER, look: false,
};

/// Two ports of pins.
#[derive(Clone, Copy)]
pub struct Pads {
    mode: [u32; 2],
    kind: [u32; 2],
    speed: [u32; 2],
    pull: [u32; 2],
    level: [u32; 2],
    role: [[u32; 2]; 2],
}

pub const PADS: Pads = Pads {
    mode: [0xABFF_FFFF, 0xFFFF_FEBF], kind: [0; 2], speed: [0x0C00_0000, 0xC0], pull: [0x6400_0000, 0x100], level: [0; 2],
    role: [[0; 2]; 2],
};

#[derive(Clone, Copy)]
pub struct Timer {
    control: u32,
    control2: u32,
    allow: u32,
    pub status: u32,
    modes: [u32; 2],
    drive: u32,
    slow: u32,
    top: u32,
    repeat: u32,
    /// The compare values as written, and as they are used in this period.
    wanted: [u32; 4],
    used: [u32; 4],
    main: u32,
    count: u32,
    pub next: u64,
}

pub const TIMER: Timer = Timer {
    control: 0, control2: 0, allow: 0, status: 0, modes: [0; 2], drive: 0, slow: 0, top: 0xFFFF, repeat: 0, wanted: [0; 4],
    used: [0; 4], main: 0, count: 0, next: NEVER,
};

impl Clocks {
    /// Cycles that the flash takes longer than one.
    pub fn waits(&self) -> u32 {
        self.access & 15
    }
}

impl Timer {
    /// Cycles in a period.
    pub fn length(&self) -> u64 {
        (self.top as u64 + 1) * (self.slow as u64 + 1)
    }

    fn runs(&self) -> bool {
        self.control & 1 == 1
    }

    /// The end of the first period that ends after a cycle.
    fn next_after(&self, cycle: u64) -> u64 {
        let length = self.length();
        self.next + ((cycle - self.next) / length + 1) * length
    }

    /// Whether one of its outputs is high at this cycle, where the last instruction began at `began`.
    fn high(&self, channel: usize, cycle: u64, began: u64) -> bool {
        let mode = self.modes[channel / 2] >> (8 * (channel % 2) + 4) & 7;
        if !self.runs() || mode != 6 || self.drive >> (4 * channel) & 1 == 0 || self.next == NEVER {
            return false;
        }
        let next = if self.next <= began { self.next_after(began) } else { self.next };
        let left = if next > cycle { next - cycle } else { 0 };
        let count = (self.length() - left % self.length()) / (self.slow as u64 + 1);
        left > 0 && count < self.used[channel] as u64
    }

    /// The share of a period for which one of its outputs is high.
    fn share(&self, channel: usize) -> f64 {
        let mode = self.modes[channel / 2] >> (8 * (channel % 2) + 4) & 7;
        if !self.runs() || mode != 6 || self.drive >> (4 * channel) & 1 == 0 {
            return 0.0;
        }
        let part = self.used[channel] as f64 / (self.top as f64 + 1.0);
        if part > 1.0 { 1.0 } else { part }
    }
}

#[derive(Clone, Copy)]
pub struct Adc {
    status: u32,
    allow: u32,
    control: u32,
    config: u32,
    config2: u32,
    sample: [u32; 2],
    order: u32,
    inject: u32,
    pub(crate) result: u32,
    pub(crate) results: [u32; 4],
    /// When its own supply is up, and when its calibration is done.
    pub supply: u64,
    calibrated: bool,
    /// What its capacitor still holds from the last conversion.
    pub(crate) held: f64,
    /// 0 for rest, 1 while it samples, 2 while it converts.
    stage: u32,
    injected: bool,
    item: u32,
    left: u32,
    pub(crate) sum: u32,
    /// Whether the next sample is the first of its sum.
    first: bool,
    pub next: u64,
    started: u64,
    /// A conversion of the slow kind that an injected one pushed aside.
    aside: bool,
}

pub const ADC: Adc = Adc {
    status: 0, allow: 0, control: 0x2000_0000, config: 0x8000_0000, config2: 0, sample: [0; 2], order: 0, inject: 0, result: 0,
    results: [0; 4], supply: NEVER, calibrated: false, held: 0.0, stage: 0, injected: false, item: 0, left: 0, sum: 0, first: true,
    next: NEVER, started: 0, aside: false,
};

/// Where a converter's channel comes from: a pin or the amplifier, with its gain, and for how many cycles it samples and converts.
#[derive(Clone, Copy)]
pub struct Tap {
    known: bool,
    /// Whether nothing is amiss with it, so that there is nothing to note.
    clean: bool,
    amplifies: bool,
    pin: usize,
    gain: f64,
    wait: u64,
    last: u64,
}

pub const UNTAPPED: Tap = Tap { known: false, clean: false, amplifies: false, pin: 0, gain: 0.0, wait: 0, last: 0 };

/// Twice the cycles that each code of the sampling time stands for.
const SAMPLING: [u64; 8] = [5, 13, 25, 49, 95, 185, 495, 1281];

#[derive(Clone, Copy)]
pub struct Watchdog {
    open: bool,
    slow: u32,
    load: u32,
    running: bool,
    pub bites: u64,
}

pub const DOG: Watchdog = Watchdog { open: false, slow: 0, load: 0xFFF, running: false, bites: NEVER };

impl Chip {
    /// Puts every part as it is after a reset.
    pub(crate) fn reset_parts(&mut self, cause: u32) {
        let cracked = self.clocks.cracked;
        self.clocks = COLD;
        self.clocks.cause = cause;
        self.clocks.cracked = cracked;
        self.core = CORE;
        self.pads = PADS;
        self.one = TIMER;
        self.two = TIMER;
        self.six = TIMER;
        self.adc = [ADC, ADC];
        self.taps = [[UNTAPPED; 5]; 2];
        self.common = 0;
        self.amp = 0;
        self.dog = DOG;
        self.programmer = crate::store::PROGRAMMER;
        self.stopped = false;
        self.stuck = false;
        self.stale = true;
    }

    /// When the next thing happens that isn't an instruction.
    pub(crate) fn plan(&mut self) {
        let mut soon = NEVER;
        for at in [self.clocks.crystal_at, self.clocks.loop_at, self.core.beat_next, self.six.next, self.dog.bites] {
            if at < soon {
                soon = at;
            }
        }
        // A period of the first two timers that ends with nothing new to take over changes nothing but the count, so the program needn't
        // stop for it: see `turn_over`.
        self.quiet = NEVER;
        for timer in [&self.one, &self.two] {
            if timer.used == timer.wanted && !self.careful {
                self.quiet = if timer.next < self.quiet { timer.next } else { self.quiet };
            } else if timer.next < soon {
                soon = timer.next;
            }
        }
        self.others = soon;
        self.plan_converters();
    }

    /// The same, where only the converters have moved on.
    ///
    /// A converter that takes the slow kind of conversion on its own, with nothing amiss, touches nothing that the program sees before
    /// it reads one of the converter's registers. So the program needn't stop for it: see `catch_up`.
    fn plan_converters(&mut self) {
        let (one, two) = (self.adc[0].next, self.adc[1].next);
        let first = if one < two { one } else { two };
        let loud = if first < self.others { first } else { self.others };
        self.soon = if self.quiet < loud { self.quiet } else { loud };
        self.waits_for = if one == NEVER && two != NEVER { 1 } else { 0 };
        let k = self.waits_for;
        self.lazy = !self.careful && (one == NEVER) != (two == NEVER) && !self.adc[k].injected && self.tap(k).clean;
        self.stop = if self.lazy { self.others } else { loud };
        if self.stop < self.limit {
            self.limit = self.stop;
        }
    }

    /// Takes the conversions that were let wait up to a count of cycles.
    ///
    /// The noise comes from one row of numbers, so the order counts: each conversion has to come where it would have come if the program
    /// had stopped for it. It would have stopped before the first instruction that begins at its time or later. `began` is when the last
    /// one began, so what is due by then comes first, and what came due since comes with whatever else is due now.
    pub(crate) fn catch_up(&mut self) {
        if self.lazy && self.adc[self.waits_for].next <= self.began {
            let k = self.waits_for;
            let upto = self.began;
            while self.adc[k].next <= upto {
                self.convert(k);
            }
            self.plan_converters();
        }
    }

    /// Goes on asleep up to a count of cycles, with nothing but conversions on the way. One that calls the program ends it.
    pub(crate) fn doze(&mut self, upto: u64) {
        while !self.core.look {
            let (one, two) = (self.adc[0].next, self.adc[1].next);
            let now = if one < two { one } else { two };
            if now >= upto {
                self.cycle = upto;
                self.began = upto.wrapping_sub(1);
                break;
            }
            self.cycle = now;
            self.began = now;
            if one <= now {
                self.convert(0);
            }
            if two <= now {
                self.convert(1);
            }
        }
        self.plan_converters();
    }

    /// Where a converter's present channel comes from, worked out once for each of its places.
    #[inline]
    fn tap(&mut self, k: usize) -> Tap {
        let adc = &self.adc[k];
        let place = if adc.injected { adc.item as usize & 3 } else { 4 };
        let tap = self.taps[k][place];
        if tap.known && !self.careful { tap } else { self.find_tap(k, place) }
    }

    /// Whether a register has a say in where a converter's channel comes from: its order, its times, its clock, the amplifier, or
    /// what port A's pins are set to.
    pub(crate) fn moves_taps(at: u32) -> bool {
        match at >> 8 {
            0x500000 | 0x500001 => at & 255 >= 0x0C && at & 255 < 0x80,
            0x500003 | 0x400103 => true,
            _ => at == 0x4800_0000,
        }
    }

    /// Forgets where the channels come from, after such a register was told something.
    pub(crate) fn untap(&mut self) {
        self.taps = [[UNTAPPED; 5]; 2];
        self.plan_converters();
    }

    #[cold]
    #[inline(never)]
    fn find_tap(&mut self, k: usize, place: usize) -> Tap {
        let channel = self.channel(k);
        let code = if channel < 10 { self.adc[k].sample[0] >> (3 * channel) & 7 } else { self.adc[k].sample[1] >> (3 * (channel - 10)) & 7 };
        let set = self.amp;
        let amplifies = k == 0 && channel == 13;
        let gain = match set >> 14 & 31 {
            0 => 2.0,
            1 => 4.0,
            2 => 8.0,
            3 => 16.0,
            4 => 32.0,
            5 => 64.0,
            _ => 1.0,
        };
        let (pin, clean) = match self.behind(k, channel) {
            Some(pin) => (pin, self.pads.mode[0] >> (2 * pin) & 3 == 3),
            None => (1, amplifies && !(set & 1 == 0 || set >> 8 & 1 == 0 || set >> 5 & 3 != 2 || set >> 2 & 3 != 0 || set & 2 != 0)),
        };
        let tap = Tap { known: true, clean, amplifies, pin, gain, wait: SAMPLING[code as usize] * self.divider() / 2, last: 25 * self.divider() / 2 };
        self.taps[k][place] = tap;
        tap
    }

    /// Something may have to interrupt.
    pub(crate) fn look(&mut self) {
        self.core.look = true;
        self.limit = 0;
    }

    /// Does what is due by now.
    pub(crate) fn events(&mut self) {
        self.catch_up();
        let now = self.cycle;
        if self.quiet <= now {
            self.turn_over(now);
        }
        if self.others > now {
            for k in 0..2 {
                while self.adc[k].next <= now {
                    self.convert(k);
                }
            }
            self.plan_converters();
            return;
        }
        if self.dog.bites <= now {
            self.reset(0x2000_0000);
            return;
        }
        if self.clocks.crystal_at <= now {
            self.clocks.crystal_at = NEVER;
            self.clocks.control |= 1 << 17;
        }
        if self.clocks.loop_at <= now {
            self.clocks.loop_at = NEVER;
            self.clocks.control |= 1 << 25;
        }
        if self.core.beat_next <= now {
            self.core.beat_next += self.core.beat_load as u64 + 1;
            self.core.beat_control |= 1 << 16;
            if self.core.beat_control & 2 != 0 {
                self.core.beat = true;
                self.look();
            }
        }
        if self.one.next <= now {
            self.one.next += self.one.length();
            if self.one.used != self.one.wanted {
                self.one.used = self.one.wanted;
                self.stale = true;
            }
        }
        if self.two.next <= now {
            self.two.next += self.two.length();
            if self.two.used != self.two.wanted {
                self.two.used = self.two.wanted;
                self.stale = true;
            }
        }
        if self.six.next <= now {
            let at = self.six.next;
            self.six.next += self.six.length();
            self.six.status |= 1;
            if self.six.control2 >> 4 & 7 == 2 {
                self.trigger(at);
            }
        }
        for k in 0..2 {
            while self.adc[k].next <= now {
                self.convert(k);
            }
        }
        self.plan();
    }

    /// The periods that ended without anything new.
    fn turn_over(&mut self, now: u64) {
        self.quiet = NEVER;
        for timer in [&mut self.one, &mut self.two] {
            if timer.used == timer.wanted {
                if timer.next <= now {
                    timer.next = timer.next_after(now);
                }
                self.quiet = if timer.next < self.quiet { timer.next } else { self.quiet };
            }
        }
    }

    /// The sixth timer's signal, which can start the converters.
    fn trigger(&mut self, at: u64) {
        let inside = self.active.contains(&34);
        let wait = 3 * self.divider();
        for k in 0..2 {
            let adc = &mut self.adc[k];
            if adc.control & 1 == 0 {
                continue;
            }
            if adc.control & 8 != 0 && adc.inject >> 2 & 31 == 14 && adc.inject >> 7 & 3 == 1 {
                if adc.injected || adc.status & 0x40 != 0 || inside {
                    self.late += 1;
                }
                let adc = &mut self.adc[k];
                if adc.stage != 0 && !adc.injected {
                    adc.aside = true;
                }
                adc.injected = true;
                adc.item = 0;
                adc.left = 1;
                adc.first = true;
                adc.stage = 0;
                adc.started = at;
                adc.next = at + wait;
            }
            let adc = &mut self.adc[k];
            if adc.control & 4 != 0 && adc.config >> 5 & 31 == 13 && adc.config >> 10 & 3 == 1 && adc.stage == 0 && !adc.injected {
                self.begin(k, at + wait);
            }
        }
    }

    /// Starts the slow kind of conversion.
    fn begin(&mut self, k: usize, at: u64) {
        let adc = &mut self.adc[k];
        adc.injected = false;
        adc.item = 0;
        adc.first = true;
        adc.left = if adc.config2 & 1 == 1 { 2 << (adc.config2 >> 2 & 7) } else { 1 };
        adc.stage = 0;
        adc.next = at;
    }

    /// Cycles of the processor for one of the converter.
    fn divider(&self) -> u64 {
        match self.common >> 16 & 3 {
            1 => 1,
            2 => 2,
            _ => 4,
        }
    }

    /// The channel that a converter reads now.
    fn channel(&self, k: usize) -> u32 {
        let adc = &self.adc[k];
        if adc.injected {
            let place = match adc.item {
                0 => 9,
                1 => 15,
                2 => 21,
                _ => 27,
            };
            return adc.inject >> place & 31;
        }
        adc.order >> 6 & 31
    }

    /// The pin of port A behind a channel. 13 of the first converter is the amplifier's output.
    fn behind(&self, k: usize, channel: u32) -> Option<usize> {
        match (k, channel) {
            (_, 1) => Some(0),
            (_, 2) => Some(1),
            (1, 17) => Some(4),
            (1, 13) => Some(5),
            (1, 3) => Some(6),
            (1, 4) => Some(7),
            _ => None,
        }
    }

    /// Takes a converter one step on: it starts to sample, it has sampled, or it has converted.
    fn convert(&mut self, k: usize) {
        if self.adc[k].stage == 2 {
            self.finish(k);
            return;
        }
        let tap = self.tap(k);
        if !tap.clean {
            self.convert_amiss(k);
            return;
        }
        let at = self.adc[k].next;
        let when = self.at_cycle(at);
        if self.adc[k].stage == 0 {
            if !tap.amplifies {
                // The capacitor meets the pin, and shares what it still holds from the last channel.
                self.deed(Deed { when, gain: 0.0, work: Work::Meet, adc: k as u8, pin: tap.pin as u8, item: 0 });
            }
            self.adc[k].stage = 1;
            self.adc[k].next = at + tap.wait;
            return;
        }
        // The capacitor has stood on the pin since the sampling began, and both follow what drives the pin. The amplifier keeps it away.
        let adc = &mut self.adc[k];
        let first = adc.first;
        adc.first = false;
        adc.stage = 2;
        adc.next = at + tap.last;
        self.deed(Deed { when, gain: tap.gain, work: if tap.amplifies { Work::Amplified } else { Work::Sample }, adc: k as u8, pin: tap.pin as u8, item: first as u8 });
    }

    /// The converter has sampled so many volts. Its number is the first of a sum, or comes on top of it.
    #[inline]
    pub(crate) fn sampled(&mut self, k: usize, volts: f64, first: bool) {
        let top = self.facts.reference;
        let volts = if volts < 0.0 { 0.0 } else if volts > top { top } else { volts };
        let exact = volts / top * 4096.0 + self.facts.noise * self.bell() + 0.5;
        let code = if exact < 0.0 { 0 } else if exact > 4095.0 { 4095 } else { exact as u32 };
        let adc = &mut self.adc[k];
        adc.held = volts;
        adc.sum = if first { code } else { adc.sum + code };
    }

    /// The same in full, with all that can be amiss.
    #[inline(never)]
    fn convert_amiss(&mut self, k: usize) {
        if self.ahead.on {
            self.ahead.lost_way = true;
            self.limit = 0;
        }
        let channel = self.channel(k);
        let divide = self.divider();
        let at = self.adc[k].next;
        if self.adc[k].stage == 0 {
            // The capacitor meets the pin, and shares what it still holds from the last channel.
            if let Some(pin) = self.behind(k, channel) {
                if self.pads.mode[0] >> (2 * pin) & 3 != 3 {
                    self.note(format!("the converter reads PA{}, which isn't set as an analog pin", pin));
                }
                let when = self.at_cycle(at);
                self.follow(pin, when, 0.0);
                let hold = self.facts.hold;
                let node = &mut self.nodes[pin];
                node.volts = (node.volts * node.farads + self.adc[k].held * hold) / (node.farads + hold);
            }
            let code = if channel < 10 { self.adc[k].sample[0] >> (3 * channel) & 7 } else { self.adc[k].sample[1] >> (3 * (channel - 10)) & 7 };
            self.adc[k].stage = 1;
            self.adc[k].next = at + SAMPLING[code as usize] * divide / 2;
            return;
        }
        if self.adc[k].stage == 1 {
            let volts = match self.behind(k, channel) {
                Some(pin) => {
                    // The capacitor has stood on the pin since the sampling began, and both follow what drives the pin.
                    let (when, hold) = (self.at_cycle(at), self.facts.hold);
                    self.follow(pin, when, hold);
                    self.nodes[pin].volts
                }
                None => if k == 0 && channel == 13 { self.amplified(at) } else {
                    self.note(format!("converter {} reads channel {}, which has no pin here", k + 1, channel));
                    0.0
                },
            };
            let adc = &mut self.adc[k];
            let first = adc.first;
            adc.first = false;
            adc.stage = 2;
            adc.next = at + 25 * divide / 2;
            self.sampled(k, volts, first);
        }
    }

    /// The converter has converted: it goes on with the next, or it is done.
    fn finish(&mut self, k: usize) {
        let at = self.adc[k].next;
        let adc = &mut self.adc[k];
        adc.left -= 1;
        adc.stage = 0;
        if adc.left > 0 {
            return;
        }
        if adc.injected {
            let item = adc.item as u8;
            adc.first = true;
            adc.left = 1;
            adc.status |= 0x20;
            self.deed(Deed { when: 0, gain: 0.0, work: Work::Keep, adc: k as u8, pin: 0, item });
            let adc = &mut self.adc[k];
            if adc.item < adc.inject & 3 {
                adc.item += 1;
                return;
            }
            adc.status |= 0x40;
            adc.injected = false;
            adc.next = NEVER;
            let (aside, allowed) = (adc.aside, adc.allow & 0x40 != 0);
            adc.aside = false;
            if allowed {
                self.core.waiting |= 1 << 18;
                self.look();
            }
            if aside {
                self.begin(k, at);
            }
            return;
        }
        let shift = if adc.config2 & 1 == 1 { adc.config2 >> 5 & 15 } else { 0 };
        adc.status |= 4;
        adc.next = NEVER;
        if adc.config >> 10 & 3 == 0 {
            adc.control &= !4;
        }
        self.deed(Deed { when: shift as u64, gain: 0.0, work: Work::Give, adc: k as u8, pin: 0, item: 0 });
    }

    /// What leaves the amplifier at a count of cycles: the first pin's voltage, 32 times as large if it's set so.
    fn amplified(&mut self, at: u64) -> f64 {
        let set = self.amp;
        if set & 1 == 0 || set >> 8 & 1 == 0 || set >> 5 & 3 != 2 || set >> 2 & 3 != 0 || set & 2 != 0 {
            self.note(String::from("the converter reads the amplifier, which isn't on and joined to it"));
            return 0.0;
        }
        let gain = match set >> 14 & 31 {
            0 => 2.0,
            1 => 4.0,
            2 => 8.0,
            3 => 16.0,
            4 => 32.0,
            5 => 64.0,
            _ => 1.0,
        };
        let when = self.at_cycle(at);
        self.follow(1, when, 0.0);
        self.nodes[1].volts * gain
    }

    /// Near 0, mostly within 1 and never past 3.
    fn bell(&mut self) -> f64 {
        // Whole numbers under 2^25 in all, so it makes no difference that they are added before they become a fraction.
        let mut sum = 0u64;
        for _ in 0..3 {
            self.dice ^= self.dice << 13;
            self.dice ^= self.dice >> 7;
            self.dice ^= self.dice << 17;
            let word = self.dice.wrapping_mul(0x2545F4914F6CDD1D);
            sum = sum.wrapping_add((word >> 43).wrapping_add(word >> 22 & 0x1F_FFFF).wrapping_add(word >> 1 & 0x1F_FFFF));
        }
        let sum = sum as u32 as f64;
        (sum / 2097152.0 - 4.5) / 1.5 * 1.7320508075688772
    }

    /// What a port's pins read. A pin that drives reads its own level. One that doesn't reads what holds it from outside, or
    /// else its pull: up or down, and with none the level it was last told.
    fn input(&self, port: usize) -> u32 {
        let mut word = 0;
        for pin in 0..16 {
            let bit = 1 << pin;
            let high = if self.pads.mode[port] >> (2 * pin) & 3 == 1 {
                self.pads.level[port] & bit != 0
            } else if self.strapped[port] & bit != 0 {
                self.strap_level[port] & bit != 0
            } else {
                match self.pads.pull[port] >> (2 * pin) & 3 {
                    1 => true,
                    2 => false,
                    _ => self.pads.level[port] & bit != 0,
                }
            };
            if high {
                word |= bit;
            }
        }
        word
    }

    /// The level that a pin drives, or nothing if it drives none.
    fn level(&self, port: usize, pin: u32) -> Option<bool> {
        if self.pads.mode[port] >> (2 * pin) & 3 == 1 { Some(self.pads.level[port] >> pin & 1 == 1) } else { None }
    }

    fn role(&self, port: usize, pin: usize) -> u32 {
        if self.pads.mode[port] >> (2 * pin) & 3 != 2 {
            return 16;
        }
        self.pads.role[port][pin / 8] >> (4 * (pin % 8)) & 15
    }

    pub(crate) fn levels(&self) -> Out {
        let board = self.facts.board;
        let high = |pad: Pad| self.level(pad.0, pad.1) == Some(true);
        let first = if self.role(0, 8) == 6 && self.one.main >> 15 & 1 == 1 { self.one.share(0) } else if high((0, 8)) { 1.0 } else { 0.0 };
        let second = if self.role(0, 9) == 10 { self.two.share(2) } else if high((0, 9)) { 1.0 } else { 0.0 };
        Out {
            run: self.level(board.stop.0, board.stop.1) == Some(false),
            on: [first, second],
            legs: board.legs.map(high),
            relays: board.relays.map(high),
            lamp: high(board.lamp),
        }
    }

    /// Whether each switch at the panel is on now, at this very moment. If the clock has stopped, it stays so.
    pub fn gates(&self) -> [bool; 2] {
        let stop = self.facts.board.stop;
        if self.level(stop.0, stop.1) != Some(false) {
            return [false; 2];
        }
        let first = if self.role(0, 8) == 6 && self.one.main >> 15 & 1 == 1 { self.one.high(0, self.cycle, self.began) } else { self.level(0, 8) == Some(true) };
        let second = if self.role(0, 9) == 10 { self.two.high(2, self.cycle, self.began) } else { self.level(0, 9) == Some(true) };
        [first, second]
    }

    /// Both switches of one leg on at once would short the link.
    fn watch_legs(&mut self) {
        let out = self.levels();
        if out.run && (out.legs[0] && out.legs[1] || out.legs[2] && out.legs[3]) {
            self.note(String::from("both switches of one leg of the bridge were on at once"));
        }
    }

    /// Whether the second converter still asks for its interrupt.
    pub(crate) fn asks_again(&self) -> bool {
        self.adc[1].status & self.adc[1].allow & 0x40 != 0
    }

    /// The end of the control interrupt.
    pub(crate) fn ticked(&mut self, entered: u64) {
        self.ticks += 1;
        self.last = Tick {
            started: self.adc[1].started, entered, done: self.cycle, read: self.last.read, out: self.levels(),
            next: [self.one.wanted[0], self.two.wanted[2]],
        };
        if self.ahead.on {
            let tick = self.last;
            self.ahead.done.push(tick);
        }
    }

    /// The crystal stops. With the watch on it, the chip goes on at its own slow clock and says so. Without, it stands still.
    pub(crate) fn lose_crystal(&mut self) {
        self.clocks.cracked = true;
        let used = self.clocks.config >> 2 & 3 >= 2;
        if !used {
            return;
        }
        if self.clocks.control >> 19 & 1 == 1 {
            self.clocks.control &= !(1 << 16 | 1 << 17 | 1 << 24 | 1 << 25);
            self.clocks.config = self.clocks.config & !15 | 1 | 1 << 2;
            self.clocks.failed = true;
            self.core.failing = true;
            self.look();
            self.clock(self.facts.inner);
        } else {
            self.stopped = true;
        }
    }

    /// Time goes by with no clock. Only the watchdog, with its own, still counts.
    pub(crate) fn frozen(&mut self) {
        if self.dog.bites == NEVER {
            return;
        }
        let left = (self.dog.bites - self.cycle) * self.long;
        if self.goal >= self.since + (self.cycle - self.since_cycle) * self.long + left {
            self.cycle = self.dog.bites;
            self.reset(0x2000_0000);
            self.aim();
            self.go();
        }
    }

    fn clocked(&mut self, at: u32) -> bool {
        let on = match at >> 8 {
            0x480000 => self.clocks.ahb2 & 1 != 0,
            0x480004 => self.clocks.ahb2 & 2 != 0,
            0x500000 | 0x500001 | 0x500003 => self.clocks.ahb2 >> 13 & 1 != 0,
            0x40012C => self.clocks.apb2 >> 11 & 1 != 0,
            0x400103 => self.clocks.apb2 & 1 != 0,
            0x400000 => self.clocks.apb1 & 1 != 0,
            0x400010 => self.clocks.apb1 >> 4 & 1 != 0,
            0x400070 => self.clocks.apb1 >> 28 & 1 != 0,
            _ => true,
        };
        if !on {
            self.note(format!("the firmware uses the part at {:#010x} before its clock is on", at));
        }
        on
    }

    /// A converter's number, for the program. If the chip runs ahead, it isn't known yet, and the program has to wait for it.
    fn number(&mut self, k: usize, item: usize) -> u32 {
        if self.ahead.on {
            self.ahead.asked = Some(Debt { to: 0, adc: k as u8, item: item as u8 });
            return 0;
        }
        let value = if item < 4 { self.adc[k].results[item & 3] } else { self.adc[k].result };
        self.saw(k, item, value);
        value
    }

    /// Reads a part's register.
    pub(crate) fn ask(&mut self, at: u32) -> Option<u32> {
        if !self.clocked(at) {
            return Some(0);
        }
        let low = at & 255;
        Some(match at >> 8 {
            0x400210 => match low {
                0x00 => self.clocks.control,
                0x08 => self.clocks.config,
                0x0C => self.clocks.multiply,
                0x1C => (self.clocks.failed as u32) << 8,
                0x48 => self.clocks.ahb1,
                0x4C => self.clocks.ahb2,
                0x58 => self.clocks.apb1,
                0x60 => self.clocks.apb2,
                0x94 => self.clocks.cause,
                _ => return None,
            },
            0x400220 => return self.ask_flash(low),
            0x400070 => match low {
                0x00 => 0x200,
                0x14 => 0,
                0x80 => (!self.clocks.boost as u32) << 8,
                _ => return None,
            },
            0x480000 | 0x480004 => {
                let k = (at >> 10 & 1) as usize;
                match low {
                    0x00 => self.pads.mode[k],
                    0x04 => self.pads.kind[k],
                    0x08 => self.pads.speed[k],
                    0x0C => self.pads.pull[k],
                    0x10 => self.input(k),
                    0x14 => self.pads.level[k],
                    0x20 => self.pads.role[k][0],
                    0x24 => self.pads.role[k][1],
                    _ => return None,
                }
            }
            0x500000 | 0x500001 => {
                let k = (at >> 8 & 1) as usize;
                let cycle = self.cycle;
                match low {
                    0x00 => self.adc[k].status,
                    0x04 => self.adc[k].allow,
                    0x08 => {
                        let adc = &mut self.adc[k];
                        if adc.control >> 31 == 1 && cycle >= adc.supply {
                            adc.control &= 0x7FFF_FFFF;
                            adc.calibrated = true;
                        }
                        adc.control
                    }
                    0x0C => self.adc[k].config,
                    0x10 => self.adc[k].config2,
                    0x14 => self.adc[k].sample[0],
                    0x18 => self.adc[k].sample[1],
                    0x30 => self.adc[k].order,
                    0x4C => self.adc[k].inject,
                    0x40 => {
                        self.adc[k].status &= !4;
                        self.number(k, 4)
                    }
                    0x80 | 0x84 | 0x88 | 0x8C => {
                        self.number(k, (low as usize - 0x80) / 4)
                    }
                    _ => return None,
                }
            }
            0x500003 => if low == 8 { self.common } else { return None },
            0x400103 => if low == 0 { self.amp } else { return None },
            0x400030 => if low == 0x0C { 0 } else { return None },
            0x40012C | 0x400000 | 0x400010 => {
                let cycle = self.cycle;
                let timer = match at >> 8 {
                    0x40012C => &self.one,
                    0x400000 => &self.two,
                    _ => &self.six,
                };
                match low {
                    0x00 => timer.control,
                    0x04 => timer.control2,
                    0x0C => timer.allow,
                    0x10 => timer.status,
                    0x18 => timer.modes[0],
                    0x1C => timer.modes[1],
                    0x20 => timer.drive,
                    0x24 => if timer.next == NEVER { timer.count } else { timer.top - ((timer.next - cycle) / (timer.slow as u64 + 1)) as u32 },
                    0x28 => timer.slow,
                    0x2C => timer.top,
                    0x30 => timer.repeat,
                    0x34 | 0x38 | 0x3C | 0x40 => timer.wanted[(low as usize - 0x34) / 4],
                    0x44 => timer.main,
                    _ => return None,
                }
            }
            0xE000E0 => match low {
                0x10 => {
                    let value = self.core.beat_control;
                    self.core.beat_control &= !(1 << 16);
                    value
                }
                0x14 => self.core.beat_load,
                0x18 => if self.core.beat_next != NEVER { (self.core.beat_next - self.cycle) as u32 } else if self.core.beat_cleared { 0 } else { 0xFF_FFFF },
                _ => return None,
            },
            0xE000ED => match low {
                0x00 => 0x410F_C241,
                0x04 => (self.core.switch as u32) << 28 | (self.core.beat as u32) << 26 | self.running(),
                0x08 => self.core.vectors,
                0x20 => (self.core.switch_order as u32) << 16 | (self.core.beat_order as u32) << 24,
                0x28 | 0x2C | 0x38 => 0,
                _ => return None,
            },
            _ => return None,
        })
    }

    /// Writes a part's register. False if there is none there.
    pub(crate) fn tell(&mut self, at: u32, value: u32) -> bool {
        if !self.clocked(at) {
            return true;
        }
        let low = at & 255;
        match at >> 8 {
            0x400210 => return self.tell_clocks(low, value),
            0x400220 => return self.tell_flash(low, value),
            0x400070 => match low {
                0x00 => {}
                0x80 => self.clocks.boost = value >> 8 & 1 == 0,
                _ => return false,
            },
            0x480000 | 0x480004 => {
                let k = (at >> 10 & 1) as usize;
                match low {
                    0x00 => self.pads.mode[k] = value,
                    0x04 => self.pads.kind[k] = value,
                    0x08 => self.pads.speed[k] = value,
                    0x0C => self.pads.pull[k] = value,
                    0x14 => self.pads.level[k] = value & 0xFFFF,
                    0x18 => self.pads.level[k] = self.pads.level[k] & !(value >> 16) | value & 0xFFFF,
                    0x20 => self.pads.role[k][0] = value,
                    0x24 => self.pads.role[k][1] = value,
                    0x28 => self.pads.level[k] &= !value,
                    _ => return false,
                }
                self.stale = true;
                self.watch_legs();
            }
            0x500000 | 0x500001 => return self.tell_adc((at >> 8 & 1) as usize, low, value),
            0x500003 => {
                if low != 8 {
                    return false;
                }
                self.common = value;
                let hertz = self.hertz();
                let fast = hertz / self.divider() as f64;
                if value >> 16 & 3 == 0 {
                    self.note(String::from("the converter's clock isn't taken from the processor's, which this model needs"));
                }
                if fast > self.facts.most_converter * 1.001 {
                    self.note(format!("the converter's clock is {} MHz, and {} is the most", (fast / 1.0e6) as u32, (self.facts.most_converter / 1.0e6) as u32));
                }
            }
            0x400103 => {
                if low != 0 {
                    return false;
                }
                self.amp = value;
            }
            0x400030 => {
                match low {
                    0x00 => {
                        self.dog.open = value == 0x5555;
                        if value == 0xCCCC {
                            self.dog.running = true;
                        }
                        if self.dog.running && (value == 0xAAAA || value == 0xCCCC) {
                            let beats = (self.dog.load as f64 + 1.0) * (4 << self.dog.slow) as f64;
                            self.dog.bites = self.cycle + self.cycles(beats / self.facts.slow);
                        }
                    }
                    0x04 => if self.dog.open { self.dog.slow = value & 7 },
                    0x08 => if self.dog.open { self.dog.load = value & 4095 },
                    _ => return false,
                }
                self.plan();
            }
            0x40012C | 0x400000 | 0x400010 => return self.tell_timer(at >> 8, low, value),
            0xE000E0 => {
                match low {
                    0x10 => {
                        self.core.beat_control = value & 7;
                        let count = if self.core.beat_cleared || value & 1 == 0 {
                            self.core.beat_load
                        } else {
                            self.note(String::from(
                                "the kernel's timer starts with its count never cleared, which is unknown after a reset: this model takes the longest, 2^24 cycles",
                            ));
                            0xFF_FFFF
                        };
                        if value & 1 == 1 {
                            self.core.beat_cleared = true;
                        }
                        self.core.beat_next = if value & 1 == 1 { self.cycle + count as u64 + 1 } else { NEVER };
                        if value & 4 == 0 && value & 1 == 1 {
                            self.note(String::from("the kernel's timer isn't set to the processor's clock, which this model needs"));
                        }
                    }
                    0x14 => self.core.beat_load = value & 0xFF_FFFF,
                    0x18 => {
                        self.core.beat_cleared = true;
                        if self.core.beat_next != NEVER {
                            self.core.beat_next = self.cycle + self.core.beat_load as u64 + 1;
                        }
                    }
                    _ => return false,
                }
                self.plan();
            }
            0xE000E1 | 0xE000E2 => {
                let shift = if low & 4 == 0 { 0 } else { 32 };
                let bits = (value as u64) << shift;
                if low & 0x7F > 7 {
                    return false;
                }
                match (at >> 7) & 7 {
                    2 => self.core.enabled |= bits,
                    3 => self.core.enabled &= !bits,
                    4 => self.core.waiting |= bits,
                    _ => self.core.waiting &= !bits,
                }
                self.look();
            }
            0xE000E4 => {
                for k in 0..4 {
                    if low as usize + k < 64 {
                        self.core.order[low as usize + k] = (value >> (8 * k) & 0xF0) as u8;
                    }
                }
                self.look();
            }
            0xE000ED => {
                match low {
                    0x04 => {
                        if value >> 28 & 1 == 1 {
                            self.core.switch = true;
                        }
                        if value >> 27 & 1 == 1 {
                            self.core.switch = false;
                        }
                        if value >> 26 & 1 == 1 {
                            self.core.beat = true;
                        }
                        self.look();
                    }
                    0x08 => self.core.vectors = value & !127,
                    0x0C => {
                        if value == 0x05FA_0004 {
                            self.reset(0x1000_0000);
                        }
                    }
                    0x20 => {
                        self.core.switch_order = (value >> 16 & 0xF0) as u8;
                        self.core.beat_order = (value >> 24 & 0xF0) as u8;
                        self.look();
                    }
                    0x10 | 0x14 | 0x1C | 0x24 | 0x28 | 0x2C | 0x88 => {}
                    0x94 => {
                        self.fenced = value & 1 == 1;
                        if self.fenced && value >> 2 & 1 == 0 {
                            self.note(String::from("the memory protection leaves no way to the rest of the memory"));
                        }
                        self.fence();
                    }
                    0x98 => self.block = (value & 7) as usize,
                    0x9C => {
                        self.blocks[self.block][0] = value & !31;
                        self.fence();
                    }
                    0xA0 => {
                        self.blocks[self.block][1] = value;
                        let long = 2u32 << (value >> 1 & 31);
                        if value & 1 == 1 && self.blocks[self.block][0] & (long - 1) != 0 {
                            self.note(String::from("a block of the memory protection doesn't begin at a multiple of its length"));
                        }
                        self.fence();
                    }
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }

    fn tell_clocks(&mut self, low: u32, value: u32) -> bool {
        match low {
            0x00 => {
                let was = self.clocks.control;
                // The ready bits are the chip's own.
                let ready = 1 << 10 | 1 << 17 | 1 << 25;
                self.clocks.control = value & !ready | was & ready;
                if value >> 16 & 1 == 1 && was >> 16 & 1 == 0 && !self.clocks.cracked {
                    self.clocks.crystal_at = self.cycle + self.cycles(self.facts.crystal_starts);
                }
                if value >> 24 & 1 == 1 && was >> 24 & 1 == 0 {
                    self.clocks.loop_at = self.cycle + self.cycles(self.facts.loop_locks);
                    let (input, _) = self.multiplied();
                    if !(2.66e6..=16.0e6).contains(&input) {
                        self.note(format!("the clock's loop gets {} kHz, and it takes 2,660 to 16,000", (input / 1000.0) as u32));
                    }
                }
                if value >> 24 & 1 == 0 {
                    self.clocks.control &= !(1 << 25);
                }
            }
            0x08 => {
                let source = value & 3;
                let hertz = match source {
                    1 => self.facts.inner,
                    2 => self.facts.crystal,
                    3 => self.multiplied().1,
                    _ => return true,
                };
                let ready = match source {
                    1 => true,
                    2 => self.clocks.control >> 17 & 1 == 1,
                    _ => self.clocks.control >> 25 & 1 == 1 && self.clocks.multiply >> 24 & 1 == 1,
                };
                if !ready {
                    self.note(String::from("the firmware turned to a clock that wasn't ready"));
                    return true;
                }
                let divide = match value >> 4 & 15 {
                    8 => 2.0,
                    9 => 4.0,
                    10 => 8.0,
                    11 => 16.0,
                    _ => 1.0,
                };
                if value >> 8 & 63 != 0 {
                    self.note(String::from("the timers' buses are slowed, which this model doesn't follow"));
                }
                self.clocks.config = value & !12 | source << 2;
                let hertz = hertz / divide;
                let waits = (self.clocks.access & 15) as f64;
                if hertz > (waits + 1.0) * self.facts.flash_step * 1.001 {
                    self.note(format!("the flash is read with {} waits at {} MHz, which is too fast for it", waits as u32, (hertz / 1.0e6) as u32));
                }
                if hertz > 150.0e6 && !self.clocks.boost {
                    self.note(String::from("the clock is above 150 MHz without the stronger supply for the core"));
                }
                if hertz > self.facts.most_clock * 1.001 {
                    self.note(format!("the clock is {} MHz, and {} is the most", (hertz / 1.0e6) as u32, (self.facts.most_clock / 1.0e6) as u32));
                }
                self.clock(hertz);
            }
            0x0C => {
                if self.clocks.control >> 24 & 1 == 1 {
                    self.note(String::from("the clock's loop was changed while it ran"));
                    return true;
                }
                self.clocks.multiply = value;
            }
            0x20 => if value >> 8 & 1 == 1 { self.clocks.failed = false },
            0x48 => self.clocks.ahb1 = value,
            0x4C => self.clocks.ahb2 = value,
            0x58 => self.clocks.apb1 = value,
            0x60 => self.clocks.apb2 = value,
            0x88 => {}
            0x94 => if value >> 23 & 1 == 1 { self.clocks.cause = 0 },
            _ => return false,
        }
        self.plan();
        true
    }

    /// What goes into the clock's loop, and what comes out.
    fn multiplied(&self) -> (f64, f64) {
        let set = self.clocks.multiply;
        let from = if set & 3 == 3 { self.facts.crystal } else { self.facts.inner };
        let input = from / ((set >> 4 & 15) as f64 + 1.0);
        (input, input * (set >> 8 & 127) as f64 / (2.0 * ((set >> 25 & 3) as f64 + 1.0)))
    }

    fn tell_adc(&mut self, k: usize, low: u32, value: u32) -> bool {
        let cycle = self.cycle;
        match low {
            0x00 => self.adc[k].status &= !value,
            0x04 => self.adc[k].allow = value,
            0x08 => {
                let was = self.adc[k].control;
                let adc = &mut self.adc[k];
                adc.control = value & 0x7000_0000 | was & 0x8000_0000 | (was | value) & 0xF;
                let up = value >> 28 & 1 == 1 && value >> 29 & 1 == 0;
                if up && (was >> 28 & 1 == 0 || was >> 29 & 1 == 1) {
                    // The datasheet gives its supply 20 microseconds.
                    let wait = self.cycles(20.0e-6);
                    self.adc[k].supply = cycle + wait;
                }
                let ready = up && cycle >= self.adc[k].supply;
                if value >> 31 == 1 {
                    if !ready {
                        self.note(format!("converter {} was calibrated before its supply was up", k + 1));
                    }
                    let wait = 116 * self.divider();
                    self.adc[k].control |= 0x8000_0000;
                    self.adc[k].supply = cycle + wait;
                }
                if value & 1 == 1 && was & 1 == 0 {
                    if !ready {
                        self.note(format!("converter {} was turned on before its supply was up", k + 1));
                    }
                    if !self.adc[k].calibrated {
                        self.note(format!("converter {} isn't calibrated", k + 1));
                    }
                    self.adc[k].status |= 1;
                }
                if value & 12 != 0 && self.adc[k].control & 1 == 0 {
                    self.note(format!("converter {} was started before it was on", k + 1));
                    self.adc[k].control &= !12;
                    return true;
                }
                if value & 4 != 0 && was & 4 == 0 && self.adc[k].config >> 10 & 3 == 0 {
                    if self.adc[k].injected {
                        self.adc[k].aside = true;
                    } else {
                        let after = cycle + 3 * self.divider();
                        self.begin(k, after);
                    }
                }
                self.plan();
            }
            0x0C => self.adc[k].config = value,
            0x10 => self.adc[k].config2 = value,
            0x14 => self.adc[k].sample[0] = value,
            0x18 => self.adc[k].sample[1] = value,
            0x30 => {
                if value & 15 != 0 {
                    self.note(String::from("the converter is set to more than one channel in a row, which this model doesn't follow"));
                }
                self.adc[k].order = value;
            }
            0x4C => self.adc[k].inject = value,
            _ => return false,
        }
        true
    }

    fn tell_timer(&mut self, which: u32, low: u32, value: u32) -> bool {
        let cycle = self.cycle;
        self.stale = true;
        let timer = match which {
            0x40012C => &mut self.one,
            0x400000 => &mut self.two,
            _ => &mut self.six,
        };
        match low {
            0x00 => {
                let was = timer.control;
                timer.control = value;
                if value & 1 == 1 && was & 1 == 0 {
                    timer.next = cycle + (timer.top - if timer.count < timer.top { timer.count } else { timer.top }) as u64 * (timer.slow as u64 + 1) + 1;
                }
                if value & 1 == 0 {
                    timer.next = NEVER;
                }
            }
            0x04 => timer.control2 = value,
            0x0C => timer.allow = value,
            0x10 => timer.status &= value,
            0x14 => {
                if value & 1 == 1 {
                    timer.used = timer.wanted;
                    timer.count = 0;
                    if timer.control & 1 == 1 {
                        timer.next = cycle + timer.length();
                    }
                }
            }
            0x18 => timer.modes[0] = value,
            0x1C => timer.modes[1] = value,
            0x20 => timer.drive = value,
            0x24 => timer.count = value,
            0x28 => timer.slow = value,
            0x2C => timer.top = value,
            0x30 => timer.repeat = value,
            0x34 | 0x38 | 0x3C | 0x40 => {
                let channel = (low as usize - 0x34) / 4;
                timer.wanted[channel] = value;
                // Without the bit that holds it back, a new value counts at once, in the middle of a period.
                if timer.modes[channel / 2] >> (8 * (channel % 2) + 3) & 1 == 0 {
                    timer.used[channel] = value;
                }
            }
            0x44 => timer.main = value,
            _ => return false,
        }
        self.plan();
        true
    }
}
