//! A port of sixteen pins, as ST's chips have them.
//!
//! The rules are those of ST's manual RM0440, chapter 9. What stands at a pin from outside, and what a timer sends to
//! it, comes from the chip around the port.

use crate::flaws::{Flaws, PartFlaw};

/// What a port's registers hold after a reset.
#[derive(Clone, Copy)]
pub struct PortFacts {
    /// 0 for port A, 1 for port B, and so on.
    pub letter: u8,
    pub mode: u32,
    pub speed: u32,
    pub pull: u32,
}

/// What the program has set a pin to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Input,
    /// Driven to this level by the program.
    Output(bool),
    /// Lent to another part: the number of the part's role at this pin.
    Lent(u32),
    Analog,
}

#[derive(Clone)]
pub struct Port {
    pub facts: PortFacts,
    mode: u32,
    /// Bits of the pins that only pull down.
    open: u32,
    speed: u32,
    pull: u32,
    out: u32,
    roles: [u32; 2],
    /// The pins whose settings are fixed until the next reset, and how far the key for that has come.
    locks: u32,
    key: u32,
    locked: bool,
    pub flaws: Flaws,
}

/// Two bits for each pin that `pins` names.
fn pairs(pins: u32) -> u32 {
    (0..16).filter(|k| pins >> k & 1 == 1).map(|k| 3 << (2 * k)).sum()
}

/// Four bits for each of the eight pins that `pins` names.
fn fours(pins: u32) -> u32 {
    (0..8).filter(|k| pins >> k & 1 == 1).map(|k| 15 << (4 * k)).sum()
}

impl Port {
    pub fn new(facts: PortFacts) -> Port {
        Port {
            facts, mode: facts.mode, open: 0, speed: facts.speed, pull: facts.pull, out: 0, roles: [0; 2], locks: 0,
            key: 0, locked: false, flaws: Flaws::NONE,
        }
    }

    pub fn mode(&self, pin: u32) -> Mode {
        match self.mode >> (2 * pin) & 3 {
            0 => Mode::Input,
            1 => Mode::Output(self.out >> pin & 1 == 1),
            2 => Mode::Lent(self.roles[(pin >> 3) as usize & 1] >> (4 * (pin & 7)) & 15),
            _ => Mode::Analog,
        }
    }

    /// Whether the pin only pulls down, and leaves the high level to whatever else is there.
    pub fn is_open(&self, pin: u32) -> bool {
        self.open >> pin & 1 == 1
    }

    /// The level that the chip's own weak resistor pulls to.
    pub fn pull(&self, pin: u32) -> Option<bool> {
        match self.pull >> (2 * pin) & 3 {
            _ if self.flaws.has(PartFlaw::NoPulls) => None,
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }

    /// Reads a register. `levels` are the pins' levels now.
    pub fn read(&mut self, offset: u32, levels: u32) -> Option<u32> {
        Some(match offset {
            0x00 => self.mode,
            0x04 => self.open,
            0x08 => self.speed,
            0x0C => self.pull,
            0x10 => levels,
            0x14 => self.out,
            0x18 | 0x28 => 0,
            0x1C => {
                // The key is three writes and this read.
                if self.key == 3 {
                    self.locked = true;
                }
                self.locks | (self.locked as u32) << 16
            }
            0x20 | 0x24 => self.roles[(offset >> 2 & 1) as usize],
            _ => return None,
        })
    }

    /// Writes the bits of a register that `lanes` covers. False if there is no such register.
    pub fn write(&mut self, offset: u32, value: u32, lanes: u32) -> bool {
        let shut = if self.locked && !self.flaws.has(PartFlaw::ForgetsTheKey) { self.locks } else { 0 };
        let mixed = |old: u32, fixed: u32| {
            let free = lanes & !fixed;
            old & !free | value & free
        };
        match offset {
            0x00 => self.mode = mixed(self.mode, pairs(shut)),
            0x04 => self.open = mixed(self.open, shut) & 0xFFFF,
            0x08 => self.speed = mixed(self.speed, pairs(shut)),
            0x0C => self.pull = mixed(self.pull, pairs(shut)),
            0x10 => {}
            0x14 => self.out = mixed(self.out, 0) & 0xFFFF,
            0x18 if self.flaws.has(PartFlaw::ClearingWins) => {
                self.out = (self.out | value & lanes & 0xFFFF) & !((value & lanes) >> 16);
            }
            // Setting a pin wins over clearing it.
            0x18 => self.out = self.out & !((value & lanes) >> 16) | value & lanes & 0xFFFF,
            0x1C => self.turn_key(value & lanes),
            0x20 => self.roles[0] = mixed(self.roles[0], fours(shut)),
            0x24 => self.roles[1] = mixed(self.roles[1], fours(shut >> 8)),
            0x28 => self.out &= !(value & lanes & 0xFFFF),
            _ => return false,
        }
        true
    }

    /// The key that fixes the settings: the same pins three times, with bit 16 set, clear and set.
    fn turn_key(&mut self, value: u32) {
        if self.locked {
            return;
        }
        let (pins, bit) = (value & 0xFFFF, value >> 16 & 1);
        let wanted = [1, 0, 1].get(self.key as usize) == Some(&bit);
        if wanted && (self.key == 0 || pins == self.locks) {
            self.key += 1;
        } else {
            self.key = bit;
        }
        self.locks = pins;
    }
}
