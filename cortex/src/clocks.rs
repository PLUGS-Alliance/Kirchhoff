//! The clock controller and the supply of ST's G4 family: the inner oscillator, a crystal, the loop that multiplies,
//! and the gates that let a clock through to each part.
//!
//! The rules are those of ST's manual RM0440, chapters 6 and 7. Rates, start times and limits come from the chip's
//! file, and the crystal from the board's. Where the manual only says that software must not do a thing, the model
//! stops, because nobody knows what the chip does then.

/// What the chip's file says of its oscillators.
#[derive(Clone, Copy)]
pub struct ClockFacts {
    /// The inner oscillator, in hertz.
    pub inner: u64,
    /// How long the loop takes to lock, in seconds.
    pub locks: f64,
    /// The least and the most that may go into the loop's oscillator, and come out of it.
    pub feed: (u64, u64),
    pub swing: (u64, u64),
}

/// What stands on the board beside the chip.
#[derive(Clone, Copy)]
pub struct Crystal {
    pub hertz: u64,
    /// The time from its start until it is steady, in seconds.
    pub starts: f64,
}

const NEVER: f64 = f64::INFINITY;

/// Bits of the control register.
const INNER_ON: u32 = 1 << 8;
const INNER_READY: u32 = 1 << 10;
const CRYSTAL_ON: u32 = 1 << 16;
const CRYSTAL_READY: u32 = 1 << 17;
const WATCHED: u32 = 1 << 19;
const LOOP_ON: u32 = 1 << 24;
const LOOP_READY: u32 = 1 << 25;

/// Why the chip started again, as the register shows it.
const FROM_WATCHDOG: u32 = 1 << 29;
const FROM_PROGRAM: u32 = 1 << 28;
const FROM_POWER: u32 = 1 << 27;
const FROM_PIN: u32 = 1 << 26;

/// Why the clocks are what they are after a reset.
#[derive(Clone, Copy, PartialEq)]
pub enum After {
    Power,
    Program,
    Watchdog,
}

/// Whether a part's clock runs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gate {
    Open,
    Shut,
    /// It was opened less than two clocks ago.
    Opening,
}

const GATES: u32 = 0x48;
const GATE_WORDS: usize = 7;

#[derive(Clone)]
pub struct Clocks {
    facts: ClockFacts,
    crystal: Option<Crystal>,
    control: u32,
    /// The source in use, and the settings with the source that the program asked for.
    source: u32,
    config: u32,
    multiply: u32,
    gates: [u32; GATE_WORDS],
    /// For each word of gates, the bits that were opened last and when.
    opened: [(u32, u64); GATE_WORDS],
    causes: u32,
    slow_on: bool,
    crystal_at: f64,
    loop_at: f64,
    failed: bool,
    cracked: bool,
}

/// The processor's clock is the system's, divided by this.
fn divider(code: u32) -> u64 {
    match code {
        8 => 2,
        9 => 4,
        10 => 8,
        11 => 16,
        12 => 64,
        13 => 128,
        14 => 256,
        15 => 512,
        _ => 1,
    }
}

impl Clocks {
    pub fn new(facts: ClockFacts, crystal: Option<Crystal>) -> Clocks {
        Clocks {
            facts,
            crystal,
            control: INNER_ON | INNER_READY,
            source: 1,
            config: 1,
            multiply: 0x1000,
            gates: [0x100, 0, 0, 0, 0, 0, 0],
            opened: [(0, 0); GATE_WORDS],
            causes: FROM_POWER | FROM_PIN,
            slow_on: false,
            crystal_at: NEVER,
            loop_at: NEVER,
            failed: false,
            cracked: false,
        }
    }

    /// The clocks after a reset. The register of causes keeps what the program hasn't cleared.
    pub fn restarted(&self, after: After) -> Clocks {
        let mut new = Clocks::new(self.facts, self.crystal);
        new.cracked = self.cracked;
        // A reset from inside also pulls the reset pin down, which the register shows.
        new.causes = FROM_PIN
            | match after {
                After::Power => FROM_POWER,
                After::Program => self.causes | FROM_PROGRAM,
                After::Watchdog => self.causes | FROM_WATCHDOG,
            };
        new
    }

    /// The rate that a source has now, or 0 if it stands still.
    fn rate(&self, source: u32) -> u64 {
        match source {
            1 => self.facts.inner,
            2 => self.crystal.map_or(0, |crystal| crystal.hertz),
            3 => {
                let (by, times, out) = self.factors();
                let parts = by as u64 * out as u64;
                (self.feed() * times as u64 + parts / 2) / parts
            }
            _ => 0,
        }
    }

    /// The rate that goes into the loop. Its field numbers the two sources otherwise than the system's does.
    fn feed(&self) -> u64 {
        match self.multiply & 3 {
            2 => self.facts.inner,
            3 => self.crystal.map_or(0, |crystal| crystal.hertz),
            _ => 0,
        }
    }

    /// The loop's three numbers: its input is divided by the first, multiplied by the second, and its output is divided
    /// by the third.
    fn factors(&self) -> (u32, u32, u32) {
        ((self.multiply >> 4 & 15) + 1, self.multiply >> 8 & 127, 2 * (self.multiply >> 25 & 3) + 2)
    }

    /// The rate of the whole system.
    pub fn system(&self) -> u64 {
        self.rate(self.source)
    }

    /// The rate of the processor and the memories.
    pub fn hertz(&self) -> u64 {
        self.system() / divider(self.config >> 4 & 15)
    }

    /// How many of the processor's clocks one clock of the timers on this bus takes.
    pub fn timer_ratio(&self, bus: u32) -> u64 {
        // A bus that runs at a part of the processor's rate gives its timers twice its own.
        match self.config >> (if bus == 1 { 8 } else { 11 }) & 7 {
            5 => 2,
            6 => 4,
            7 => 8,
            _ => 1,
        }
    }

    /// Whether the crystal has failed, which holds the NMI up until the program clears it.
    pub fn alarm(&self) -> bool {
        self.failed
    }

    /// When something here changes by itself, in seconds.
    pub fn due(&self) -> f64 {
        let crystal = if self.control & CRYSTAL_READY == 0 { self.crystal_at } else { NEVER };
        let multiplied = if self.control & LOOP_READY == 0 { self.loop_at } else { NEVER };
        if crystal < multiplied { crystal } else { multiplied }
    }

    /// Brings the flags up to a time, and changes to the source that the program asked for once it is ready.
    pub fn settle(&mut self, now: f64) -> Result<(), String> {
        // Less than any clock: times in seconds are rounded.
        let now = now + 1e-10;
        if now >= self.crystal_at {
            self.control |= CRYSTAL_READY;
        }
        if now >= self.loop_at {
            self.control |= LOOP_READY;
        }
        let wanted = self.config & 3;
        if wanted == self.source {
            return Ok(());
        }
        let ready = match wanted {
            1 => true,
            2 => self.control & CRYSTAL_READY != 0,
            _ => self.control & LOOP_READY != 0,
        };
        if ready {
            if wanted == 3 && self.multiply >> 24 & 1 == 0 {
                return Err(String::from("the system was given the loop's clock, whose output is off"));
            }
            self.source = wanted;
        }
        Ok(())
    }

    /// The crystal stops. The error says why the model can't follow what comes after.
    pub fn crack(&mut self) -> Result<(), String> {
        self.cracked = true;
        let runs = self.control & CRYSTAL_READY != 0;
        self.crystal_at = NEVER;
        if !runs {
            return Ok(());
        }
        let used = self.source == 2 || self.source == 3 && self.multiply & 3 == 3;
        if self.control & WATCHED == 0 {
            if used {
                return Err(String::from("the crystal stopped, and the program doesn't have it watched"));
            }
            self.control &= !CRYSTAL_READY;
            return Ok(());
        }
        self.control &= !(CRYSTAL_ON | CRYSTAL_READY);
        self.failed = true;
        if used {
            self.source = 1;
            self.config = self.config & !3 | 1;
            if self.multiply & 3 == 3 {
                self.control &= !(LOOP_ON | LOOP_READY);
                self.loop_at = NEVER;
            }
        }
        Ok(())
    }

    /// Whether the gate at a register's offset and bit lets a clock through.
    pub fn gate(&self, (offset, bit): (u32, u32), clock: u64) -> Gate {
        let k = (offset.wrapping_sub(GATES) >> 2) as usize;
        if k >= GATE_WORDS || self.gates[k] >> bit & 1 == 0 {
            return Gate::Shut;
        }
        let (bits, at) = self.opened[k];
        if bits >> bit & 1 == 1 && clock < at + 2 { Gate::Opening } else { Gate::Open }
    }

    pub fn read(&self, offset: u32) -> Option<u32> {
        Some(match offset {
            0x00 => self.control,
            0x08 => self.config | self.source << 2,
            0x0C => self.multiply,
            0x18 | 0x20 | 0x28..=0x40 | 0x88 => 0,
            0x1C => (self.failed as u32) << 8,
            0x48..=0x60 => self.gates[(offset - GATES >> 2) as usize],
            0x94 => self.causes | self.slow_on as u32 | (self.slow_on as u32) << 1,
            _ => return None,
        })
    }

    /// Writes a register at a time in seconds and in clocks. The error says why the model can't go on.
    pub fn write(&mut self, offset: u32, value: u32, now: f64, clock: u64) -> Result<(), String> {
        let no = |why: &str| Err(String::from(why));
        match offset {
            0x00 => return self.switch(value, now),
            0x08 => {
                if value >> 24 != 0 {
                    return no("the model has no clock at a pin");
                }
                if value & 3 == 0 {
                    return no("the system was given no clock at all, which the manual leaves open");
                }
                self.config = value & 0x3FF3;
            }
            0x0C => {
                if value == self.multiply {
                    return Ok(());
                }
                if self.control & LOOP_ON != 0 {
                    return no("the loop was changed while it runs, which the manual forbids");
                }
                self.multiply = value;
            }
            0x18 | 0x28..=0x40 | 0x88 if value == 0 => {}
            0x18 => return no("the model has no interrupts of the clocks"),
            0x20 => {
                if value >> 8 & 1 == 1 {
                    self.failed = false;
                }
            }
            0x28..=0x40 => return no("the model can't reset one part alone"),
            0x48..=0x60 => {
                let k = (offset - GATES >> 2) as usize;
                self.opened[k] = (value & !self.gates[k], clock);
                self.gates[k] = value;
            }
            0x94 => {
                self.slow_on = value & 1 == 1;
                if value >> 23 & 1 == 1 {
                    self.causes = 0;
                }
            }
            _ => return no("the model has no such register of the clocks"),
        }
        self.settle(now)
    }

    /// Switches the oscillators.
    fn switch(&mut self, value: u32, now: f64) -> Result<(), String> {
        if value & INNER_ON == 0 {
            return Err(String::from("the model can't switch the inner oscillator off"));
        }
        if value >> 18 & 1 == 1 {
            return Err(String::from("the model has a crystal, and no clock from outside in its place"));
        }
        let inner = value >> 9 & 1;
        self.control = self.control & !(1 << 9) | inner << 9 | value & WATCHED;
        let loop_used = self.source == 3;
        let crystal_used = self.source == 2 || loop_used && self.multiply & 3 == 3;
        if value & CRYSTAL_ON != 0 && self.control & CRYSTAL_ON == 0 {
            self.control |= CRYSTAL_ON;
            self.crystal_at = match self.crystal {
                Some(crystal) if !self.cracked => now + crystal.starts,
                _ => NEVER,
            };
        } else if value & CRYSTAL_ON == 0 && !crystal_used {
            self.control &= !(CRYSTAL_ON | CRYSTAL_READY);
            self.crystal_at = NEVER;
        }
        if value & LOOP_ON != 0 && self.control & LOOP_ON == 0 {
            self.lock(now)?;
        } else if value & LOOP_ON == 0 && !loop_used {
            self.control &= !(LOOP_ON | LOOP_READY);
            self.loop_at = NEVER;
        }
        self.settle(now)
    }

    /// Switches the loop on, after a look at what it is given.
    fn lock(&mut self, now: f64) -> Result<(), String> {
        let ready = match self.multiply & 3 {
            2 => true,
            3 => self.control & CRYSTAL_READY != 0,
            _ => false,
        };
        if !ready {
            return Err(String::from("the loop was switched on before its source was ready"));
        }
        let input = self.feed();
        let (by, times, _) = self.factors();
        let (by, times) = (by as u64, times as u64);
        if times < 8 {
            return Err(String::from("the loop multiplies by less than 8, which the manual forbids"));
        }
        let outside = |value: u64, (least, most): (u64, u64)| value < least * by || value > most * by;
        if outside(input, self.facts.feed) || outside(input * times, self.facts.swing) {
            return Err(format!("the loop was set to {} Hz / {} x {}, outside its limits", input, by, times));
        }
        self.control |= LOOP_ON;
        self.loop_at = now + self.facts.locks;
        Ok(())
    }
}

/// The voltage that the supply gives the core, which sets how fast it may run.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    Low,
    Normal,
    Boost,
}

/// The supply: two registers of it.
#[derive(Clone)]
pub struct Supply {
    control: u32,
    /// Bit 8 is set for the normal voltage, and clear for the higher one.
    range: u32,
}

impl Supply {
    pub fn new() -> Supply {
        Supply { control: 0x200, range: 0x100 }
    }

    /// Only the power coming on resets the register of the higher voltage.
    pub fn restarted(&self) -> Supply {
        Supply { control: 0x200, range: self.range }
    }

    pub fn power(&self) -> Power {
        match (self.control >> 9 & 3, self.range >> 8 & 1) {
            (2, _) => Power::Low,
            (_, 1) => Power::Normal,
            _ => Power::Boost,
        }
    }

    pub fn read(&self, offset: u32) -> Option<u32> {
        match offset {
            0x00 => Some(self.control),
            // The model's supply gets to its new voltage at once.
            0x14 => Some(0),
            0x80 => Some(self.range),
            _ => None,
        }
    }

    pub fn write(&mut self, offset: u32, value: u32) -> Result<(), String> {
        match offset {
            0x00 => {
                if value >> 14 & 1 == 1 || matches!(value >> 9 & 3, 0 | 3) {
                    return Err(String::from("the model doesn't have this setting of the supply"));
                }
                self.control = value & 0x707;
            }
            0x80 => self.range = value & 0x100,
            _ => return Err(String::from("the model has no such register of the supply")),
        }
        Ok(())
    }
}
