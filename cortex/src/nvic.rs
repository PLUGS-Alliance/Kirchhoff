//! The interrupt controller, with the processor's own exceptions, the tick timer and the system control registers.
//!
//! Exceptions are numbered as the architecture does: 1 to 15 are the processor's own, and interrupt `k` of the chip is
//! exception `16 + k`. How many there are, and how many bits of priority each has, are the chip's facts.

use crate::mpu::Protection;

/// The processor's own exceptions.
pub const NMI: u32 = 2;
pub const HARD: u32 = 3;
pub const MEMORY: u32 = 4;
pub const BUS: u32 = 5;
pub const USAGE: u32 = 6;
pub const CALL: u32 = 11;
pub const SWITCH: u32 = 14;
pub const TICK: u32 = 15;

/// Bits of the fault status register.
pub const FETCH_REFUSED: u32 = 1 << 0;
pub const DATA_REFUSED: u32 = 1 << 1;
pub const UNSTACK_REFUSED: u32 = 1 << 3;
pub const STACK_REFUSED: u32 = 1 << 4;
pub const MEMORY_ADDRESS_VALID: u32 = 1 << 7;
pub const FETCH_FAILED: u32 = 1 << 8;
pub const DATA_FAILED: u32 = 1 << 9;
pub const UNSTACK_FAILED: u32 = 1 << 11;
pub const STACK_FAILED: u32 = 1 << 12;
pub const BUS_ADDRESS_VALID: u32 = 1 << 15;
pub const UNDEFINED: u32 = 1 << 16;
pub const BAD_STATE: u32 = 1 << 17;
pub const BAD_RETURN: u32 = 1 << 18;
pub const NO_COPROCESSOR: u32 = 1 << 19;
pub const UNALIGNED: u32 = 1 << 24;
pub const DIVIDED_BY_ZERO: u32 = 1 << 25;

/// Bits of the hard fault status register.
pub const VECTOR_FAILED: u32 = 1 << 1;
pub const FORCED: u32 = 1 << 30;
pub const DEBUG_EVENT: u32 = 1 << 31;

/// Bits of the configuration register.
pub const TRAP_UNALIGNED: u32 = 1 << 3;
pub const TRAP_DIVISION: u32 = 1 << 4;
pub const ALIGN_STACK: u32 = 1 << 9;

const WORDS: usize = 16;

/// What the chip's file says about the processor.
#[derive(Clone)]
pub struct Settings {
    pub interrupts: u32,
    pub priority_bits: u32,
    pub cpuid: u32,
    pub mpu_regions: u32,
    pub floating_point: bool,
    /// The tick timer's calibration word.
    pub calibration: u32,
    /// The tick timer's other clock is the processor's divided by this. `None` where the chip has none.
    pub reference_divider: Option<u32>,
}

/// The tick timer: 24 bits, counting down.
#[derive(Clone, Default)]
pub struct Ticker {
    control: u32,
    reload: u32,
    value: u32,
    wrapped: bool,
    phase: u32,
}

impl Ticker {
    /// Counts on by so many of its clocks. True if it reached 0.
    fn count(&mut self, clocks: u32) -> bool {
        let mut left = clocks;
        let mut reached = false;
        while left > 0 {
            if self.value == 0 {
                if self.reload == 0 {
                    return reached;
                }
                self.value = self.reload;
                left -= 1;
            } else if self.value > left {
                self.value -= left;
                left = 0;
            } else {
                left -= self.value;
                self.value = 0;
                self.wrapped = true;
                reached = true;
            }
        }
        reached
    }
}

pub struct Nvic {
    facts: Settings,
    /// Exceptions that exist: 16 and the chip's interrupts.
    count: u32,
    /// The bits of a priority that the chip keeps.
    keeps: u8,
    enabled: [u32; WORDS],
    pending: [u32; WORDS],
    active: [u32; WORDS],
    /// Interrupt lines that a part holds up now.
    lines: [u32; WORDS],
    priority: [u8; 512],
    pub primask: bool,
    pub faultmask: bool,
    basepri: u8,
    pub vectors: u32,
    grouping: u32,
    pub sleep_control: u32,
    pub configuration: u32,
    pub fault: u32,
    pub hard_fault: u32,
    pub memory_address: u32,
    pub bus_address: u32,
    pub coprocessors: u32,
    auxiliary: u32,
    auxiliary_fault: u32,
    pub ticker: Ticker,
    pub protection: Protection,
    /// The priority that the processor runs at: 256 with nothing active, below 0 in the fixed ones.
    now: i32,
    /// The exception to turn aside for, or 0.
    pub due: u32,
    /// An exception began to ask for its turn since the processor last looked.
    pub rose: bool,
}

/// What a write to a register asks of the processor.
#[derive(PartialEq, Debug)]
pub enum Asked {
    Nothing,
    Reset,
    /// The model has no such register, or can't do what was asked.
    Missing(&'static str),
}

fn has(bits: &[u32; WORDS], number: u32) -> bool {
    bits[(number >> 5) as usize & 15] >> (number & 31) & 1 == 1
}

fn set(bits: &mut [u32; WORDS], number: u32, on: bool) {
    let word = (number >> 5) as usize & 15;
    if on {
        bits[word] |= 1 << (number & 31);
    } else {
        bits[word] &= !(1 << (number & 31));
    }
}

impl Nvic {
    pub fn new(facts: Settings) -> Nvic {
        let bits = facts.priority_bits.clamp(3, 8);
        let mut made = Nvic {
            count: 16 + facts.interrupts.min(496),
            keeps: (0xFF00u32 >> bits) as u8,
            protection: Protection::new(facts.mpu_regions),
            facts,
            enabled: [0; WORDS],
            pending: [0; WORDS],
            active: [0; WORDS],
            lines: [0; WORDS],
            priority: [0; 512],
            primask: false,
            faultmask: false,
            basepri: 0,
            vectors: 0,
            grouping: 0,
            sleep_control: 0,
            configuration: ALIGN_STACK,
            fault: 0,
            hard_fault: 0,
            memory_address: 0,
            bus_address: 0,
            coprocessors: 0,
            auxiliary: 0,
            auxiliary_fault: 0,
            ticker: Ticker::default(),
            now: 256,
            due: 0,
            rose: false,
        };
        made.enabled[0] = 0xFFFF & !(1 << MEMORY | 1 << BUS | 1 << USAGE);
        made
    }

    /// Everything as a reset leaves it.
    pub fn reset(&mut self) {
        let (lines, flaws) = (self.lines, self.protection.flaws);
        *self = Nvic::new(self.facts.clone());
        self.lines = lines;
        self.protection.flaws = flaws;
    }

    /// The priority of an exception before the grouping. Lower is more urgent.
    fn level(&self, number: u32) -> i32 {
        match number {
            1 => -3,
            NMI => -2,
            HARD => -1,
            _ => self.priority[number as usize & 511] as i32,
        }
    }

    /// The part of a priority that decides whether one exception may interrupt another.
    fn group(&self, level: i32) -> i32 {
        if level < 0 { level } else { level & !((2 << self.grouping) - 1) }
    }

    /// Works out the priority that the processor runs at, and which exception is due.
    pub fn refresh(&mut self) {
        let mut now = 256;
        let mut best: Option<(i32, u32)> = None;
        for word in 0..WORDS {
            let mut left = self.active[word];
            while left != 0 {
                let number = word as u32 * 32 + left.trailing_zeros();
                left &= left - 1;
                now = now.min(self.group(self.level(number)));
            }
            let mut left = self.pending[word] & self.enabled[word];
            while left != 0 {
                let number = word as u32 * 32 + left.trailing_zeros();
                left &= left - 1;
                let level = self.level(number);
                // The numbers rise, so on a tie the first one stays.
                if best.is_none_or(|(other, _)| level < other) {
                    best = Some((level, number));
                }
            }
        }
        if self.basepri != 0 {
            now = now.min(self.group(self.basepri as i32));
        }
        if self.primask {
            now = now.min(0);
        }
        if self.faultmask {
            now = now.min(-1);
        }
        self.now = now;
        self.due = match best {
            Some((level, number)) if self.group(level) < now => number,
            _ => 0,
        };
    }

    /// The priority that the processor runs at.
    pub fn running(&self) -> i32 {
        self.now
    }

    /// Whether a fault or a call may be taken at once.
    pub fn may_take(&self, number: u32) -> bool {
        has(&self.enabled, number) && self.group(self.level(number)) < self.now
    }

    /// Whether something would wake the processor: an exception that is due, or would be without PRIMASK.
    pub fn wakes(&mut self) -> bool {
        if self.due != 0 {
            return true;
        }
        if !self.primask {
            return false;
        }
        self.primask = false;
        self.refresh();
        let wakes = self.due != 0;
        self.primask = true;
        self.refresh();
        wakes
    }

    pub fn floating_point(&self) -> bool {
        self.facts.floating_point
    }

    /// A processor's own exception, or an interrupt, asks for its turn.
    pub fn pend(&mut self, number: u32) {
        if number < self.count {
            self.rose |= !has(&self.pending, number);
            set(&mut self.pending, number, true);
            self.refresh();
        }
    }

    /// A part raises or drops the line of interrupt `k`. A line that is still up when its handler ends asks again.
    pub fn signal(&mut self, k: u32, up: bool) {
        let number = 16 + k;
        if number >= self.count {
            return;
        }
        let before = has(&self.lines, number);
        set(&mut self.lines, number, up);
        if up && !before {
            self.pend(number);
        }
    }

    /// The exception's handler starts.
    pub fn start(&mut self, number: u32) {
        set(&mut self.pending, number, false);
        set(&mut self.active, number, true);
        self.refresh();
    }

    /// The exception's handler has ended. Any but the NMI's also ends the fault mask.
    pub fn end(&mut self, number: u32) {
        set(&mut self.active, number, false);
        if number != NMI {
            self.faultmask = false;
        }
        if number >= 16 && has(&self.lines, number) {
            set(&mut self.pending, number, true);
        }
        self.refresh();
    }

    pub fn is_active(&self, number: u32) -> bool {
        has(&self.active, number)
    }

    /// How many handlers have started and not ended.
    pub fn nested(&self) -> u32 {
        self.active.iter().map(|word| word.count_ones()).sum()
    }

    pub fn basepri(&self) -> u32 {
        self.basepri as u32
    }

    pub fn set_basepri(&mut self, value: u32) {
        self.basepri = value as u8 & self.keeps;
        self.refresh();
    }

    /// Takes the new base only if it holds back more than the old one.
    pub fn raise_basepri(&mut self, value: u32) {
        let new = value as u8 & self.keeps;
        if new != 0 && (new < self.basepri || self.basepri == 0) {
            self.set_basepri(new as u32);
        }
    }

    /// Time passes: so many of the processor's clocks.
    pub fn advance(&mut self, clocks: u32) {
        if self.ticker.control & 1 == 0 {
            return;
        }
        let mut own = clocks;
        if self.ticker.control & 4 == 0 {
            let divider = self.facts.reference_divider.unwrap_or(1).max(1);
            self.ticker.phase += clocks;
            own = self.ticker.phase / divider;
            self.ticker.phase %= divider;
        }
        if self.ticker.count(own) && self.ticker.control & 2 != 0 {
            self.pend(TICK);
        }
    }

    /// The interrupts of a register that holds one bit for each, starting at interrupt `32 * k`.
    fn interrupts(&self, bits: &[u32; WORDS], k: u32) -> u32 {
        let low = bits[k as usize & 15] >> 16;
        let high = if k < 15 { bits[k as usize + 1] << 16 } else { 0 };
        low | high
    }

    /// Whether interrupt `32 * k + bit` exists, for all bits at once.
    fn exist(&self, k: u32) -> u32 {
        let left = (self.count - 16).saturating_sub(32 * k);
        if left >= 32 { u32::MAX } else { (1 << left) - 1 }
    }

    fn change(&mut self, k: u32, value: u32, which: u32, on: bool) {
        let value = value & self.exist(k);
        let bits = if which == 0 { &mut self.enabled } else { &mut self.pending };
        for bit in 0..32 {
            if value >> bit & 1 == 1 {
                self.rose |= which == 1 && on && !has(bits, 16 + 32 * k + bit);
                set(bits, 16 + 32 * k + bit, on);
            }
        }
        if which == 1 && !on {
            // A line that is still up asks again at once.
            for word in 0..WORDS {
                self.pending[word] |= self.lines[word] & !self.active[word];
            }
        }
        self.refresh();
    }

    /// The register of what is pending and active. `running` is the exception that the processor is in.
    fn state(&self, running: u32) -> u32 {
        let mut value = running;
        let mut best: Option<(i32, u32)> = None;
        for number in 2..self.count {
            if has(&self.pending, number) && has(&self.enabled, number) {
                let level = self.level(number);
                if best.is_none_or(|(other, _)| level < other) {
                    best = Some((level, number));
                }
            }
        }
        // What the base priority and the fault mask hold back isn't shown. What PRIMASK holds back is.
        if let Some((level, number)) = best {
            let held = self.faultmask && level >= -1
                || self.basepri != 0 && self.group(level) >= self.group(self.basepri as i32);
            if !held {
                value |= number << 12;
            }
        }
        if (16..self.count).any(|number| has(&self.pending, number)) {
            value |= 1 << 22;
        }
        if self.nested() <= 1 {
            value |= 1 << 11;
        }
        value |= (has(&self.pending, TICK) as u32) << 26;
        value |= (has(&self.pending, SWITCH) as u32) << 28;
        value | (has(&self.pending, NMI) as u32) << 31
    }

    /// Reads the word at `offset` from 0xE000E000. `None` where the model has no register.
    pub fn read(&mut self, offset: u32, running: u32) -> Option<u32> {
        let k = offset >> 2 & 15;
        Some(match offset {
            0x004 => (self.count - 16).div_ceil(32).max(1) - 1,
            0x008 => self.auxiliary,
            0x010 => {
                let flag = (self.ticker.wrapped as u32) << 16;
                self.ticker.wrapped = false;
                self.ticker.control | flag
            }
            0x014 => self.ticker.reload,
            0x018 => self.ticker.value,
            0x01C => self.facts.calibration,
            0x100..=0x13C | 0x180..=0x1BC => self.interrupts(&self.enabled, k),
            0x200..=0x23C | 0x280..=0x2BC => self.interrupts(&self.pending, k),
            0x300..=0x33C => self.interrupts(&self.active, k),
            0x400..=0x5EF => self.priorities(16 + offset - 0x400),
            0xD00 => self.facts.cpuid,
            0xD04 => self.state(running),
            0xD08 => self.vectors,
            0xD0C => 0xFA05_0000 | self.grouping << 8,
            0xD10 => self.sleep_control,
            0xD14 => self.configuration,
            0xD18 => self.priorities(4),
            0xD1C => self.priorities(8),
            0xD20 => self.priorities(12),
            0xD24 => self.handlers(),
            0xD28 => self.fault,
            0xD2C => self.hard_fault,
            0xD30 => 0,
            0xD34 => self.memory_address,
            0xD38 => self.bus_address,
            0xD3C => self.auxiliary_fault,
            0xD40 => 0x30,
            0xD44 => 0x200,
            0xD48 => 0x0010_0000,
            0xD4C => 0,
            0xD50 => 0x0010_0030,
            0xD54 => 0,
            0xD58 => 0x0100_0000,
            0xD5C => 0,
            0xD60 => 0x0114_1110,
            0xD64 => 0x0211_2000,
            0xD68 => 0x2123_2231,
            0xD6C => 0x0111_1131,
            0xD70 => 0x0131_0102,
            0xD88 => self.coprocessors,
            0xD90..=0xDB8 => return self.protection.read(offset),
            _ => return None,
        })
    }

    fn priorities(&self, first: u32) -> u32 {
        let at = |k: u32| self.priority[(first + k) as usize & 511] as u32;
        at(0) | at(1) << 8 | at(2) << 16 | at(3) << 24
    }

    /// Sets four priorities, or those of them that `lanes` names.
    fn prioritize(&mut self, first: u32, value: u32, lanes: u32) {
        for k in 0..4 {
            let number = first + k;
            let exists = number < self.count && !matches!(number, 0..=3 | 7..=10 | 13);
            if exists && lanes >> (8 * k) & 1 == 1 {
                self.priority[number as usize & 511] = (value >> (8 * k)) as u8 & self.keeps;
            }
        }
        self.refresh();
    }

    /// The register that shows and enables the processor's own handlers.
    fn handlers(&self) -> u32 {
        let mut value = 0;
        for (number, bit) in ACTIVE {
            value |= (has(&self.active, number) as u32) << bit;
        }
        for (number, bit) in PENDED {
            value |= (has(&self.pending, number) as u32) << bit;
        }
        for (number, bit) in ENABLED {
            value |= (has(&self.enabled, number) as u32) << bit;
        }
        value
    }

    /// Writes the word at `offset` from 0xE000E000, or the bytes of it that `lanes` covers.
    pub fn write(&mut self, offset: u32, value: u32, lanes: u32) -> Asked {
        let k = offset >> 2 & 15;
        let value = value & lanes;
        match offset {
            0x004 | 0x01C | 0x300..=0x33C | 0xD00 | 0xD40..=0xD70 => {}
            0x008 => self.auxiliary = value,
            0x010 => {
                self.ticker.control = value & 7;
                if self.facts.reference_divider.is_none() {
                    self.ticker.control |= 4;
                }
            }
            0x014 => self.ticker.reload = value & 0xFF_FFFF,
            0x018 => {
                self.ticker.value = 0;
                self.ticker.wrapped = false;
            }
            0x100..=0x13C => self.change(k, value, 0, true),
            0x180..=0x1BC => self.change(k, value, 0, false),
            0x200..=0x23C => self.change(k, value, 1, true),
            0x280..=0x2BC => self.change(k, value, 1, false),
            0x400..=0x5EF => self.prioritize(16 + offset - 0x400, value, lanes),
            0xF00 => self.pend(16 + (value & 511)),
            0xD04 => {
                if value >> 31 & 1 == 1 {
                    set(&mut self.pending, NMI, true);
                }
                for (number, bit) in [(SWITCH, 28), (TICK, 26)] {
                    if value >> bit & 1 == 1 {
                        set(&mut self.pending, number, true);
                    }
                    if value >> (bit - 1) & 1 == 1 {
                        set(&mut self.pending, number, false);
                    }
                }
                self.refresh();
            }
            0xD08 => self.vectors = value & 0xFFFF_FF80,
            0xD0C => {
                if value >> 16 != 0x05FA {
                    return Asked::Nothing;
                }
                self.grouping = value >> 8 & 7;
                self.refresh();
                if value & 4 != 0 {
                    return Asked::Reset;
                }
            }
            0xD10 => self.sleep_control = value & 0x16,
            0xD14 => self.configuration = value & 0x31B,
            0xD18 => self.prioritize(4, value, lanes),
            0xD1C => self.prioritize(8, value, lanes),
            0xD20 => self.prioritize(12, value, lanes),
            0xD24 => {
                for (number, bit) in ACTIVE {
                    set(&mut self.active, number, value >> bit & 1 == 1);
                }
                for (number, bit) in PENDED {
                    set(&mut self.pending, number, value >> bit & 1 == 1);
                }
                for (number, bit) in ENABLED {
                    set(&mut self.enabled, number, value >> bit & 1 == 1);
                }
                self.refresh();
            }
            // These clear the bits that are written as 1.
            0xD28 => self.fault &= !value,
            0xD2C => self.hard_fault &= !value,
            0xD30 => {}
            0xD34 => self.memory_address = value,
            0xD38 => self.bus_address = value,
            0xD3C => self.auxiliary_fault = value,
            0xD88 => self.coprocessors = value & 0x00F0_0000,
            0xD90..=0xDB8 => {
                if lanes != u32::MAX {
                    return Asked::Missing("the protection unit's registers only take whole words");
                }
                if let Err(why) = self.protection.write(offset, value) {
                    return Asked::Missing(why);
                }
            }
            _ => return Asked::Missing("no such register in the model"),
        }
        Asked::Nothing
    }
}

/// Where the register of the processor's own handlers shows each of them.
const ACTIVE: [(u32, u32); 6] = [(MEMORY, 0), (BUS, 1), (USAGE, 3), (CALL, 7), (SWITCH, 10), (TICK, 11)];
const PENDED: [(u32, u32); 4] = [(USAGE, 12), (MEMORY, 13), (BUS, 14), (CALL, 15)];
const ENABLED: [(u32, u32); 3] = [(MEMORY, 16), (BUS, 17), (USAGE, 18)];
