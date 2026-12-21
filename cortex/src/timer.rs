//! ST's timers, as far as they count up, compare, and drive pins and other parts.
//!
//! The rules are those of ST's manual RM0440, chapters 28 to 32. A timer isn't stepped: it knows the time at which its
//! state holds, and works out the rest when somebody looks. `due` says when it next does something by itself that
//! another part would see. Counting down, capturing, following another timer, dead time and breaks are not in it, and
//! the model stops if a program asks for them.

/// What the chip's file says of a timer.
#[derive(Clone, Copy)]
pub struct TimerFacts {
    /// The bus whose divider sets its clock: 1 or 2.
    pub bus: u32,
    /// How many of its channels compare, 0 to 4.
    pub channels: u32,
    /// It counts to 32 bits, not 16.
    pub wide: bool,
    /// It counts repetitions, and its outputs need a main switch.
    pub advanced: bool,
    /// The interrupt of its compares, if that is another one than the update's.
    pub compare_interrupt: Option<u32>,
}

/// A way in which a check spoils the timers. Never set in use.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TimerFlaw {
    /// The period is one count short.
    ShortPeriod,
    /// The divider divides by its register, not by one more.
    DividesByLess,
    /// A match comes one count late.
    LateMatch,
    /// New values are taken at once, whatever the program asked for.
    TakesAtOnce,
}

pub const TIMER_FLAWS: [TimerFlaw; 4] =
    [TimerFlaw::ShortPeriod, TimerFlaw::DividesByLess, TimerFlaw::LateMatch, TimerFlaw::TakesAtOnce];

const NEVER: u64 = u64::MAX;

#[derive(Clone, Copy)]
struct Channel {
    /// The compare value that counts, and the one that the program wrote last.
    value: u32,
    next: u32,
    /// The output before its polarity, for the ways to compare that keep it from one match to the next.
    level: bool,
}

#[derive(Clone)]
pub struct Timer {
    pub facts: TimerFacts,
    control: u32,
    /// What it tells other parts: 0 its reset, 1 its start, 2 its updates.
    tells: u32,
    interrupts: u32,
    status: u32,
    modes: [u32; 2],
    outputs: u32,
    main: u32,
    count: u32,
    /// How far the divider has come towards the next count.
    phase: u64,
    divide: u32,
    next_divide: u32,
    end: u32,
    next_end: u32,
    repeats: u32,
    left: u32,
    channels: [Channel; 4],
    /// The time at which all this holds, and how many of the processor's clocks one of its own takes.
    at: u64,
    pub ratio: u64,
    pub flaw: Option<TimerFlaw>,
}

impl Timer {
    pub fn new(facts: TimerFacts) -> Timer {
        let end = if facts.wide { u32::MAX } else { 0xFFFF };
        Timer {
            facts, control: 0, tells: 0, interrupts: 0, status: 0, modes: [0; 2], outputs: 0, main: 0, count: 0,
            phase: 0, divide: 0, next_divide: 0, end, next_end: end, repeats: 0, left: 0,
            channels: [Channel { value: 0, next: 0, level: false }; 4], at: 0, ratio: 1, flaw: None,
        }
    }

    /// The most that the counter holds.
    fn top(&self) -> u32 {
        if self.facts.wide { u32::MAX } else { 0xFFFF }
    }

    pub fn runs(&self) -> bool {
        // An end of 0 holds the counter still.
        self.control & 1 == 1 && self.end != 0
    }

    /// The last count of a period.
    fn last(&self) -> u32 {
        if self.flaw == Some(TimerFlaw::ShortPeriod) { self.end - 1 } else { self.end }
    }

    fn by(&self) -> u64 {
        if self.flaw == Some(TimerFlaw::DividesByLess) { self.divide.max(1) as u64 } else { self.divide as u64 + 1 }
    }

    fn mode(&self, k: usize) -> u32 {
        let half = self.modes[k >> 1] >> (8 * (k & 1));
        half >> 4 & 7 | half >> 13 & 8
    }

    fn is_preloaded(&self, k: usize) -> bool {
        self.modes[k >> 1] >> (8 * (k & 1) + 3) & 1 == 1 && self.flaw != Some(TimerFlaw::TakesAtOnce)
    }

    /// The counter has passed from one value to the next, up to another. Each compare on the way matches.
    fn pass(&mut self, first: u32, last: u32) {
        for k in 0..self.facts.channels as usize {
            let late = (self.flaw == Some(TimerFlaw::LateMatch)) as u32;
            let value = self.channels[k].value.saturating_add(late);
            if value >= first && value <= last {
                self.matches(k);
            }
        }
    }

    fn matches(&mut self, k: usize) {
        self.status |= 2 << k;
        self.channels[k].level = match self.mode(k) {
            1 => true,
            2 => false,
            3 => !self.channels[k].level,
            _ => self.channels[k].level,
        };
    }

    /// New values for what waits for the end of a period.
    fn update(&mut self) {
        self.divide = self.next_divide;
        self.end = self.next_end;
        self.left = self.repeats;
        for channel in self.channels.iter_mut() {
            channel.value = channel.next;
        }
    }

    /// The counter goes over its end. True if that is an update.
    fn overflow(&mut self) -> bool {
        self.count = 0;
        self.phase = 0;
        for k in 0..self.facts.channels as usize {
            if self.channels[k].value > self.end {
                self.status |= 2 << k;
            }
        }
        let mut updates = false;
        if self.control >> 1 & 1 == 0 {
            if self.left == 0 {
                self.update();
                self.status |= 1;
                updates = true;
                if self.control >> 3 & 1 == 1 {
                    self.control &= !1;
                }
            } else {
                self.left -= 1;
            }
        }
        self.pass(0, 0);
        updates
    }

    /// Counts up to a time. Gives how often it told the other parts something on the way.
    pub fn advance(&mut self, now: u64) -> u32 {
        let mut told = 0;
        while self.runs() && now > self.at {
            let left = (now - self.at) / self.ratio;
            let by = self.by();
            let steps = (self.phase + left) / by;
            let room = (self.last() - self.count) as u64;
            if steps <= room {
                self.at += left * self.ratio;
                self.phase = (self.phase + left) % by;
                if steps > 0 {
                    let first = self.count + 1;
                    self.count += steps as u32;
                    self.pass(first, self.count);
                }
                break;
            }
            self.at += ((room + 1) * by - self.phase) * self.ratio;
            if room > 0 {
                self.pass(self.count + 1, self.last());
            }
            told += (self.overflow() && self.tells == 2) as u32;
        }
        if !self.runs() && now > self.at {
            self.at = now;
        }
        told
    }

    /// The time at which the counter will have gone so many counts further.
    fn after(&self, counts: u64) -> u64 {
        self.at + (counts * self.by() - self.phase) * self.ratio
    }

    /// When it next does something that another part would see.
    pub fn due(&self) -> u64 {
        if !self.runs() || self.count > self.last() {
            return NEVER;
        }
        let period = self.last() as u64 + 1;
        let mut soon = NEVER;
        if self.tells == 2 || self.interrupts & 1 == 1 && self.status & 1 == 0 {
            soon = self.after(period - self.count as u64);
        }
        for k in 0..self.facts.channels as usize {
            if self.interrupts >> (k + 1) & 1 == 1 && self.status >> (k + 1) & 1 == 0 {
                let value = self.channels[k].value as u64;
                let count = self.count as u64;
                let counts = if value > count && value < period { value - count } else { period - count };
                soon = soon.min(self.after(counts));
            }
        }
        soon
    }

    /// Whether the interrupt of the updates is up, and that of the compares.
    pub fn asks(&self) -> (bool, bool) {
        let up = self.status & self.interrupts;
        (up & 1 != 0, up & 0x1E != 0)
    }

    /// The level that a channel gives its pin, or nothing if it leaves the pin alone.
    pub fn output(&self, k: usize) -> Option<bool> {
        if self.outputs >> (4 * k) & 1 == 0 || self.facts.advanced && self.main >> 15 & 1 == 0 {
            return None;
        }
        let channel = &self.channels[k & 3];
        let level = match self.mode(k) {
            4 => false,
            5 => true,
            6 => self.count < channel.value,
            7 => self.count >= channel.value,
            _ => channel.level,
        };
        Some(level != (self.outputs >> (4 * k + 1) & 1 == 1))
    }

    pub fn read(&self, offset: u32) -> Option<u32> {
        Some(match offset {
            0x00 => self.control,
            0x04 => self.tells << 4,
            0x08 if self.facts.channels > 0 => 0,
            0x0C => self.interrupts,
            0x10 => self.status,
            0x14 => 0,
            0x18 | 0x1C if self.facts.channels > 0 => self.modes[(offset >> 2 & 1) as usize],
            0x20 if self.facts.channels > 0 => self.outputs,
            0x24 => self.count,
            0x28 => self.next_divide,
            0x2C => self.next_end,
            0x30 if self.facts.advanced => self.repeats,
            0x34..=0x40 if (offset - 0x34 >> 2) < self.facts.channels => self.channels[(offset - 0x34 >> 2) as usize].next,
            0x44 if self.facts.advanced => self.main,
            _ => return None,
        })
    }

    /// Writes a register at a time. Gives whether it told the other parts something. The error says why the model
    /// can't go on.
    pub fn write(&mut self, offset: u32, value: u32, now: u64) -> Result<bool, String> {
        let no = |why: &str| Err(String::from(why));
        let compares = self.facts.channels > 0;
        let mut told = false;
        match offset {
            0x00 => {
                if value & !0x038F != 0 {
                    return no("the model's timers only count up");
                }
                let starts = value & 1 == 1 && self.control & 1 == 0;
                self.control = value;
                if starts {
                    // It starts to count one of its clocks later.
                    self.at = now + self.ratio;
                    told = self.tells == 1;
                }
            }
            0x04 => {
                if value & !0x70 != 0 || value >> 4 & 7 > 2 {
                    return no("the model's timers only tell others of a reset, a start or an update");
                }
                self.tells = value >> 4 & 7;
            }
            0x08 if compares => {
                if value != 0 {
                    return no("the model's timers can't follow another one");
                }
            }
            0x0C => {
                if value & !((2 << self.facts.channels) - 1) != 0 {
                    return no("the model's timers only have interrupts for updates and compares");
                }
                self.interrupts = value;
            }
            // Each flag is cleared by writing it as 0.
            0x10 => self.status &= value,
            0x14 => told = self.generate(value, now)?,
            0x18 | 0x1C if compares => {
                if value & 0xFEFE_8787 != 0 {
                    return no("the model's timers don't capture, and have none of the newer ways to compare");
                }
                self.modes[(offset >> 2 & 1) as usize] = value;
                self.take();
            }
            0x20 if compares => {
                if value & !0x3333 != 0 {
                    return no("the model's timers have no second output for a channel");
                }
                self.outputs = value;
            }
            0x24 => {
                self.count = value & self.top();
                self.phase = 0;
            }
            0x28 => {
                self.next_divide = value & 0xFFFF;
                if self.flaw == Some(TimerFlaw::TakesAtOnce) {
                    self.divide = self.next_divide;
                }
            }
            0x2C => {
                self.next_end = value & self.top();
                if self.control >> 7 & 1 == 0 || self.flaw == Some(TimerFlaw::TakesAtOnce) {
                    if self.end == 0 {
                        self.at = now;
                    }
                    self.end = self.next_end;
                }
            }
            0x30 if self.facts.advanced => self.repeats = value & 0xFFFF,
            0x34..=0x40 if (offset - 0x34 >> 2) < self.facts.channels => {
                self.channels[(offset - 0x34 >> 2) as usize].next = value & self.top();
                self.take();
            }
            0x44 if self.facts.advanced => {
                if value & !0x8000 != 0 {
                    return no("the model's timers have no dead time and no break");
                }
                self.main = value;
            }
            _ => return no("the model has no such register of a timer"),
        }
        if self.runs() && self.count > self.last() {
            return no("a timer counts beyond its end, and the manual doesn't say what happens when it gets round");
        }
        Ok(told)
    }

    /// Compare values that don't wait for an update hold at once.
    fn take(&mut self) {
        for k in 0..4 {
            if !self.is_preloaded(k) {
                self.channels[k].value = self.channels[k].next;
            }
        }
    }

    /// The program makes an event.
    fn generate(&mut self, value: u32, now: u64) -> Result<bool, String> {
        if value & !((2 << self.facts.channels) - 1) != 0 {
            return Err(String::from("the model's timers only make updates and compares by order"));
        }
        for k in 0..self.facts.channels as usize {
            if value >> (k + 1) & 1 == 1 {
                self.status |= 2 << k;
            }
        }
        if value & 1 == 0 {
            return Ok(false);
        }
        self.count = 0;
        self.phase = 0;
        if now > self.at {
            self.at = now;
        }
        let updates = self.control >> 1 & 1 == 0;
        if updates {
            self.update();
            if self.control >> 2 & 1 == 0 {
                self.status |= 1;
            }
        }
        Ok(self.tells == 0 || self.tells == 2 && updates)
    }
}
