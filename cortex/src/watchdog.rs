//! The kinds of watchdog that a chip's file can name. Each counts on its own slow clock, apart from the processor's.
//!
//! Times are counted in whole numbers: `share` adds the slow clock's rate for each of the processor's clocks, and one
//! count has passed when it reaches the processor's rate times the divider. So nothing is rounded.

/// What the chip's file says about a watchdog.
#[derive(Clone, Copy)]
pub struct Slow {
    /// The rate of its own clock, in hertz.
    pub hertz: u64,
    /// Whether it also refuses to be fed too early.
    pub window: bool,
}

/// ST's independent watchdog: a key opens its registers, another feeds it, another starts it.
///
/// After a feed it lasts between RL and RL + 1 counts, because the divider runs on. ST's formula is RL + 1.
#[derive(Clone)]
pub struct Independent {
    facts: Slow,
    running: bool,
    open: bool,
    prescaler: u32,
    reload: u32,
    limit: u32,
    count: u32,
    share: u64,
    /// The slow clock's ticks until a written register has reached its side.
    settling: u32,
    settled: u64,
    waits: u32,
}

/// The slow clock's ticks that a written register takes to reach the watchdog. ST gives five at most.
const CROSSING: u32 = 5;

impl Independent {
    pub fn new(facts: Slow) -> Independent {
        Independent {
            facts, running: false, open: false, prescaler: 0, reload: 0xFFF, limit: 0xFFF, count: 0xFFF, share: 0,
            settling: 0, settled: 0, waits: 0,
        }
    }

    pub fn read(&self, offset: u32) -> Option<u32> {
        Some(match offset {
            0x00 => 0,
            0x04 => self.prescaler,
            0x08 => self.reload,
            0x0C => if self.settling > 0 { self.waits } else { 0 },
            0x10 if self.facts.window => self.limit,
            _ => return None,
        })
    }

    /// Writes a register. `Some(true)` if that bites at once, `None` if there is no such register.
    pub fn write(&mut self, offset: u32, value: u32) -> Option<bool> {
        match offset {
            0x00 => {
                self.open = value & 0xFFFF == 0x5555;
                match value & 0xFFFF {
                    0xAAAA => return Some(self.feed()),
                    0xCCCC => {
                        // It counts from 0xFFF until it is first fed, whatever the reload register holds.
                        if !self.running {
                            self.running = true;
                            self.share = 0;
                        }
                    }
                    _ => {}
                }
            }
            0x04 if self.open => {
                self.prescaler = value & 7;
                self.cross(1);
            }
            0x08 if self.open => {
                self.reload = value & 0xFFF;
                self.cross(2);
            }
            0x10 if self.facts.window => {
                if self.open {
                    // Writing the window starts the count again, and is never too early.
                    self.limit = value & 0xFFF;
                    self.cross(4);
                    self.count = self.reload;
                }
            }
            0x04 | 0x08 | 0x0C => {}
            _ => return None,
        }
        Some(false)
    }

    fn cross(&mut self, bit: u32) {
        if self.settling == 0 {
            self.waits = 0;
            self.settled = 0;
        }
        self.waits |= bit;
        self.settling = CROSSING;
    }

    /// Starts the count again. True if it was too early.
    fn feed(&mut self) -> bool {
        let early = self.running && self.facts.window && self.count > self.limit;
        self.count = self.reload;
        early
    }

    /// The share that makes one count: the divider is 4, 8, 16 and so on, up to 256.
    fn whole(&self, hertz: u64) -> u64 {
        hertz << (2 + self.prescaler.min(6))
    }

    /// So many of the processor's clocks pass, at `hertz`. True if it bites.
    pub fn advance(&mut self, clocks: u64, hertz: u64) -> bool {
        let step = clocks * self.facts.hertz;
        if self.settling > 0 {
            self.settled += step;
            self.settling = self.settling.saturating_sub((self.settled / hertz).min(CROSSING as u64) as u32);
            self.settled %= hertz;
        }
        if !self.running {
            return false;
        }
        self.share += step;
        let whole = self.whole(hertz);
        let counts = self.share / whole;
        self.share %= whole;
        if counts > self.count as u64 {
            return true;
        }
        self.count -= counts as u32;
        false
    }

    /// How many of the processor's clocks are left until it bites, if nothing feeds it.
    pub fn due(&self, hertz: u64) -> Option<u64> {
        let left = (self.count as u64 + 1) * self.whole(hertz) - self.share;
        if self.running { Some(left.div_ceil(self.facts.hertz)) } else { None }
    }

    /// The processor's rate changes, and this clock's doesn't.
    pub fn rescale(&mut self, old: u64, new: u64) {
        self.share = (self.share as u128 * new as u128 / old as u128) as u64;
        self.settled = (self.settled as u128 * new as u128 / old as u128) as u64;
    }
}

/// Nordic's watchdog: up to eight separate requests have to be fed, and it can't be stopped or changed once it runs.
#[derive(Clone)]
pub struct Requests {
    facts: Slow,
    running: bool,
    reload: u32,
    enabled: u32,
    /// The requests that have not been fed since the last start.
    waiting: u32,
    config: u32,
    interrupts: u32,
    event: bool,
    count: u32,
    share: u64,
    /// Ticks between the event and the reset, once the event has happened.
    ending: Option<u32>,
}

const FOOD: u32 = 0x6E52_4635;
/// Ticks from the event to the reset, for a last interrupt.
const LAST_WORDS: u32 = 2;

impl Requests {
    pub fn new(facts: Slow) -> Requests {
        Requests {
            facts, running: false, reload: u32::MAX, enabled: 1, waiting: 0, config: 1, interrupts: 0, event: false,
            count: 0, share: 0, ending: None,
        }
    }

    pub fn read(&self, offset: u32) -> Option<u32> {
        Some(match offset {
            0x100 => self.event as u32,
            0x304 | 0x308 => self.interrupts,
            0x400 => self.running as u32,
            0x404 => if self.running { self.waiting } else { 1 },
            0x504 => self.reload,
            0x508 => self.enabled,
            0x50C => self.config,
            _ => return None,
        })
    }

    pub fn write(&mut self, offset: u32, value: u32) -> Option<bool> {
        match offset {
            0x000 => {
                if value & 1 == 1 && !self.running {
                    self.running = true;
                    self.share = 0;
                    self.start();
                }
            }
            0x100 => self.event = value & 1 == 1,
            0x304 => self.interrupts |= value & 1,
            0x308 => self.interrupts &= !(value & 1),
            0x504 | 0x508 | 0x50C if self.running => {}
            0x504 => self.reload = value.max(15),
            0x508 => self.enabled = value & 255,
            0x50C => self.config = value & 9,
            0x600..=0x61C => {
                if value == FOOD && self.running && self.ending.is_none() {
                    self.waiting &= !(1 << (offset >> 2 & 7));
                    if self.waiting == 0 {
                        self.start();
                    }
                }
            }
            _ => return None,
        }
        Some(false)
    }

    fn start(&mut self) {
        self.count = self.reload;
        self.waiting = self.enabled;
    }

    /// The line of its interrupt.
    pub fn asks(&self) -> bool {
        self.event && self.interrupts & 1 == 1
    }

    /// So many of the processor's clocks pass, at `hertz`. True if it bites.
    pub fn advance(&mut self, clocks: u64, hertz: u64) -> bool {
        if !self.running {
            return false;
        }
        self.share += clocks * self.facts.hertz;
        let mut ticks = self.share / hertz;
        self.share %= hertz;
        while ticks > 0 {
            match self.ending {
                Some(left) if left as u64 <= ticks => return true,
                Some(left) => {
                    self.ending = Some(left - ticks as u32);
                    return false;
                }
                None if self.count as u64 >= ticks => {
                    self.count -= ticks as u32;
                    return false;
                }
                None => {
                    ticks -= self.count as u64 + 1;
                    self.count = 0;
                    self.event = true;
                    self.ending = Some(LAST_WORDS);
                }
            }
        }
        false
    }

    /// How many of the processor's clocks are left until its event, or its bite.
    pub fn due(&self, hertz: u64) -> Option<u64> {
        let ticks = self.ending.map_or(self.count as u64 + 1, |left| left as u64);
        if self.running { Some((ticks * hertz - self.share).div_ceil(self.facts.hertz)) } else { None }
    }

    /// The processor's rate changes, and this clock's doesn't.
    pub fn rescale(&mut self, old: u64, new: u64) {
        self.share = (self.share as u128 * new as u128 / old as u128) as u64;
    }
}
