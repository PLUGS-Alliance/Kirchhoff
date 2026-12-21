//! The flash's own controller in ST's G4 family, for the chips with one bank: waits, keys, and the writing of double
//! words, in the main flash and in the area that can be written once.
//!
//! The rules are those of ST's manual RM0440, chapter 5. Erasing and changing the options are not in the model.

use crate::clocks::Power;

/// What the chip's file says of the flash and its controller.
#[derive(Clone)]
pub struct FlashFacts {
    /// The memories that it writes: the main one, and the one that can be written once. By their place in the file.
    pub main: usize,
    pub once: usize,
    pub page: u32,
    /// For each voltage, low first: the most clocks a second for each wait and one more, and the most of all.
    pub steps: [u64; 3],
    pub most: [u64; 3],
    /// The time to write a double word, in seconds.
    pub writes: f64,
    /// The options as the maker sells the chip: OPTR, WRP1AR, WRP1BR and SEC1R.
    pub options: [u32; 4],
}

/// Errors in the status register.
const NOT_BLANK: u32 = 1 << 3;
const SHUT: u32 = 1 << 4;
const BAD_PLACE: u32 = 1 << 5;
const BAD_SIZE: u32 = 1 << 6;
const BAD_ORDER: u32 = 1 << 7;

const LOCKED: u32 = 1 << 31;
const OPTIONS_LOCKED: u32 = 1 << 30;

/// What a store into the flash comes to.
#[derive(PartialEq, Debug)]
pub enum Stored {
    /// Nothing changes in the memory yet, or at all.
    Nothing,
    /// The double word at this place in the memory gets this value, and the flash is busy with it.
    Write(u32, u64),
}

#[derive(Clone)]
pub struct Flash {
    facts: FlashFacts,
    access: u32,
    status: u32,
    control: u32,
    /// How many of the two keys were right.
    keys: u32,
    refused: bool,
    /// The first half of a double word that waits for the second: the memory, the place and the word.
    half: Option<(usize, u32, u32)>,
    options: [u32; 4],
    /// It is busy until then, in seconds.
    busy: f64,
}

/// The flag that it is busy.
const BUSY: u32 = 1 << 16;

impl Flash {
    pub fn new(facts: FlashFacts) -> Flash {
        let options = facts.options;
        Flash {
            facts,
            access: 0x0004_0601,
            status: 0,
            control: LOCKED | OPTIONS_LOCKED,
            keys: 0,
            refused: false,
            half: None,
            options,
            busy: 0.0,
        }
    }

    pub fn restarted(&self) -> Flash {
        let mut new = Flash::new(self.facts.clone());
        new.options = self.options;
        new
    }

    /// Sets the options as a factory does. They hold from the next start on.
    pub fn set_options(&mut self, options: [u32; 4]) {
        self.options = options;
    }

    pub fn writes(&self, memory: usize) -> bool {
        memory == self.facts.main || memory == self.facts.once
    }

    pub fn takes(&self) -> f64 {
        self.facts.writes
    }

    /// Why this many clocks a second are too many, for the voltage and the waits that are set.
    pub fn too_fast(&self, system: u64, hertz: u64, power: Power) -> Option<String> {
        let k = power as usize;
        if system > self.facts.most[k] {
            return Some(format!("the system runs at {} Hz, and this supply allows {}", system, self.facts.most[k]));
        }
        let waits = (self.access & 15) as u64;
        if hertz > (waits + 1) * self.facts.steps[k] {
            return Some(format!("the flash is read with {} waits at {} Hz, too fast for it", waits, hertz));
        }
        None
    }

    pub fn read(&self, offset: u32, now: f64) -> Option<u32> {
        Some(match offset {
            0x00 => self.access,
            0x10 => self.status | if now < self.busy { BUSY } else { 0 },
            0x14 => self.control,
            0x20 => self.options[0],
            0x2C => self.options[1],
            0x30 => self.options[2],
            0x70 => self.options[3],
            _ => return None,
        })
    }

    /// Writes a register. `Ok(false)` is a bus fault, which a wrong key gets.
    pub fn write(&mut self, offset: u32, value: u32) -> Result<bool, String> {
        let no = |why: &str| Err(String::from(why));
        match offset {
            0x00 => {
                if value & 0x6000 != 0 {
                    return no("the model can't put the flash to sleep");
                }
                self.access = value & 0x0004_1F0F;
            }
            0x08 => {
                let right = [0x4567_0123, 0xCDEF_89AB].get(self.keys as usize) == Some(&value);
                if self.refused || !right || self.control & LOCKED == 0 {
                    self.refused = true;
                    return Ok(false);
                }
                self.keys += 1;
                if self.keys == 2 {
                    self.keys = 0;
                    self.control &= !LOCKED;
                }
            }
            // The flags are cleared by writing them as 1.
            0x10 => self.status &= !value,
            0x14 => {
                if self.control & LOCKED != 0 {
                    return no("the flash's control register was written while it is locked");
                }
                if value & !(LOCKED | OPTIONS_LOCKED | 1) != 0 {
                    return no("the model only writes double words: no erasing, no fast rows, no interrupts");
                }
                self.control = value & (LOCKED | 1) | self.control & OPTIONS_LOCKED;
                self.half = None;
            }
            0x0C | 0x20 | 0x2C | 0x30 | 0x70 => return no("the model can't change the flash's options"),
            _ => return no("the model has no such register of the flash"),
        }
        Ok(true)
    }

    fn fail(&mut self, error: u32) -> Stored {
        self.status |= error;
        self.half = None;
        Stored::Nothing
    }

    /// Whether a page of the main flash is shut to writing.
    fn is_shut(&self, page: u32) -> bool {
        self.options[1..3].iter().any(|area| (area & 0x3F..=area >> 16 & 0x3F).contains(&page))
    }

    /// The program stores into the flash: `size` bytes at a place of one of its memories, where `old` stands in the
    /// double word around it.
    pub fn store(&mut self, memory: usize, from: u32, size: u32, value: u32, old: u64, now: f64) -> Stored {
        if self.control & 1 == 0 || self.status & 0x3FA != 0 || now < self.busy {
            return self.fail(BAD_ORDER);
        }
        if size != 4 {
            return self.fail(BAD_SIZE);
        }
        let Some(first) = self.half else {
            if from & 7 != 0 {
                return self.fail(BAD_PLACE);
            }
            self.half = Some((memory, from, value));
            return Stored::Nothing;
        };
        if first.0 != memory || from != first.1 + 4 {
            return self.fail(BAD_PLACE);
        }
        if memory == self.facts.main && self.is_shut(from / self.facts.page) {
            return self.fail(SHUT);
        }
        let whole = first.2 as u64 | (value as u64) << 32;
        if old != u64::MAX && whole != 0 {
            return self.fail(NOT_BLANK);
        }
        self.half = None;
        self.busy = now + self.facts.writes;
        Stored::Write(first.1, whole)
    }
}
