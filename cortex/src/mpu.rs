//! The memory protection unit: up to sixteen regions, each with its own rights, over the architecture's own map.
//!
//! The rules are those of the Armv7-M manual, DDI 0403E.e, section B3.5. A setting that the manual calls unpredictable
//! stops the model as soon as the unit is on, whether or not the program ever touches that region.

/// What the processor wants to do at an address.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Access {
    Load,
    Store,
    Fetch,
}

/// What the unit says of an access.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Right {
    /// No region covers the address, or the unit doesn't look: the architecture's own map holds.
    Map,
    Granted,
    /// Granted, at an address that the program calls a device. An access there has to be aligned.
    Device,
    Refused,
}

const MOST: usize = 16;

/// Bits of the control register: the unit is on; it also looks during a hard fault, the NMI and FAULTMASK; and
/// privileged code may use the architecture's map where no region is.
const ON: u32 = 1;
const IN_FAULTS: u32 = 2;
const BACKGROUND: u32 = 4;

#[derive(Clone)]
pub struct Protection {
    count: u32,
    control: u32,
    chosen: u32,
    base: [u32; MOST],
    shape: [u32; MOST],
    /// Faults that a check plants, one bit for each. Never set in use.
    pub flaws: u32,
}

/// The faults that a check can plant in the unit.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flaw {
    LowestRegionWins,
    ForgetsTheParts,
    RunsAnywhere,
    MapForEveryone,
    ReadsForPrivilegedOnly,
    WritesAsReads,
    /// Looks only at the first byte of an access. Renode does.
    FirstByteOnly,
    /// Stores an exception's frame with privilege, whatever the program had. Renode does.
    StacksWithPrivilege,
    UnstacksWithPrivilege,
}

pub const FLAWS: [Flaw; 9] = [
    Flaw::LowestRegionWins, Flaw::ForgetsTheParts, Flaw::RunsAnywhere, Flaw::MapForEveryone, Flaw::ReadsForPrivilegedOnly,
    Flaw::WritesAsReads, Flaw::FirstByteOnly, Flaw::StacksWithPrivilege, Flaw::UnstacksWithPrivilege,
];

/// How many times 2 a region's size is, less one.
fn power(shape: u32) -> u32 {
    shape >> 1 & 31
}

impl Protection {
    pub fn new(count: u32) -> Protection {
        let count = count.min(MOST as u32);
        Protection { count, control: 0, chosen: 0, base: [0; MOST], shape: [0; MOST], flaws: 0 }
    }

    /// Whether a check has planted this fault.
    pub fn has(&self, flaw: Flaw) -> bool {
        self.flaws >> flaw as u32 & 1 == 1
    }

    pub fn is_on(&self) -> bool {
        self.control & ON != 0
    }

    /// Reads the word at `offset` from 0xE000E000. `None` where the unit has no register.
    pub fn read(&self, offset: u32) -> Option<u32> {
        let k = self.chosen as usize & 15;
        Some(match offset {
            0xD90 => self.count << 8,
            0xD94 => self.control,
            0xD98 => self.chosen,
            0xD9C | 0xDA4 | 0xDAC | 0xDB4 => self.base[k] | self.chosen,
            0xDA0 | 0xDA8 | 0xDB0 | 0xDB8 => self.shape[k],
            _ => return None,
        })
    }

    /// Writes a whole word. The error says why the model can't go on.
    pub fn write(&mut self, offset: u32, value: u32) -> Result<(), &'static str> {
        if self.count == 0 {
            return Ok(());
        }
        match offset {
            0xD94 => {
                if value & (ON | IN_FAULTS) == IN_FAULTS {
                    return Err("the protection unit is off and yet asked to look during faults, which is unpredictable");
                }
                self.control = value & 7;
            }
            0xD98 => self.choose(value & 0xFF)?,
            0xD9C | 0xDA4 | 0xDAC | 0xDB4 => {
                if value & 16 != 0 {
                    self.choose(value & 15)?;
                }
                self.base[self.chosen as usize & 15] = value & !31;
            }
            0xDA0 | 0xDA8 | 0xDB0 | 0xDB8 => self.shape[self.chosen as usize & 15] = value & 0x173F_FF3F,
            _ => {}
        }
        self.sound()
    }

    fn choose(&mut self, k: u32) -> Result<(), &'static str> {
        if k >= self.count {
            return Err("the program chose a protection region that the chip doesn't have, which is unpredictable");
        }
        self.chosen = k;
        Ok(())
    }

    /// Whether the manual says what every region that is on does.
    fn sound(&self) -> Result<(), &'static str> {
        if !self.is_on() {
            return Ok(());
        }
        for k in 0..MOST {
            let shape = self.shape[k];
            if shape & 1 == 0 {
                continue;
            }
            if power(shape) < 4 {
                return Err("a protection region is smaller than 32 bytes, which is unpredictable");
            }
            if self.base[k] & ((2u32 << power(shape)).wrapping_sub(1)) != 0 {
                return Err("a protection region doesn't start at a multiple of its size, which is unpredictable");
            }
            if power(shape) < 7 && shape >> 8 & 0xFF != 0 {
                return Err("a protection region under 256 bytes has a part switched off, which is unpredictable");
            }
            if shape >> 24 & 7 == 4 {
                return Err("a protection region has the rights 4, which are unpredictable");
            }
        }
        Ok(())
    }

    /// Whether the region covers the address, with that eighth of it switched on.
    fn covers(&self, k: usize, at: u32) -> bool {
        let shape = self.shape[k];
        if shape & 1 == 0 {
            return false;
        }
        let power = power(shape);
        let from = at.wrapping_sub(self.base[k]);
        if power < 31 && from >> (power + 1) != 0 {
            return false;
        }
        power < 7 || self.has(Flaw::ForgetsTheParts) || shape >> (8 + (from >> (power - 2) & 7)) & 1 == 0
    }

    /// What the unit says of an access at one address. `urgent` is whether the processor runs above every priority that
    /// a program can set. The processor's own registers and the reading of a vector don't ask it.
    pub fn look(&self, at: u32, access: Access, privileged: bool, urgent: bool) -> Right {
        if !self.is_on() || urgent && self.control & IN_FAULTS == 0 {
            return Right::Map;
        }
        let mut found = None;
        for k in 0..MOST {
            if self.covers(k, at) && !(self.has(Flaw::LowestRegionWins) && found.is_some()) {
                found = Some(self.shape[k]);
            }
        }
        let Some(shape) = found else {
            let everyone = self.has(Flaw::MapForEveryone);
            return if (privileged || everyone) && self.control & BACKGROUND != 0 { Right::Map } else { Right::Refused };
        };
        let (reads, writes) = match (shape >> 24 & 7, privileged) {
            (1, true) | (2, true) | (3, _) => (true, true),
            (2, false) if self.has(Flaw::ReadsForPrivilegedOnly) => (false, false),
            (2, false) | (5, true) | (6, _) | (7, _) => (true, false),
            _ => (false, false),
        };
        let granted = match access {
            Access::Load => reads,
            Access::Store if self.has(Flaw::WritesAsReads) => reads,
            Access::Store => writes,
            Access::Fetch if self.has(Flaw::RunsAnywhere) => reads,
            Access::Fetch => reads && shape >> 28 & 1 == 0,
        };
        if !granted {
            return Right::Refused;
        }
        // The memory's type: strongly ordered, or a device's.
        let kind = shape >> 19 & 7;
        let cached = shape >> 16 & 3;
        if kind == 0 && cached < 2 || kind == 2 && cached == 0 { Right::Device } else { Right::Granted }
    }
}
