//! The flash interface's program step, and the chip's one-time area: 1 KB at 0x1FFF_7000 that the program writes a double
//! word at a time and nothing erases. ST leaves it all ones. A double word that isn't all ones can be written again only
//! with zeros, as the reference manual RM0440 says of the program step: anything else is a programming error, and the
//! area keeps what it held.
//!
//! The model programs the one-time area only. A program step into the main flash is refused while the factory's lock
//! shuts every page, and is something the model doesn't know otherwise.

use crate::{Chip, FLASH};

/// Where the one-time area starts, and its size.
pub const ONCE: u32 = 0x1FFF_7000;
pub const ONCE_SIZE: usize = 1024;

/// The two keys that open the flash interface's control register, in this order.
const KEYS: [u32; 2] = [0x4567_0123, 0xCDEF_89AB];

/// Bits of the status register.
const PROGERR: u32 = 1 << 3;
const WRPERR: u32 = 1 << 4;
const PGAERR: u32 = 1 << 5;
const PGSERR: u32 = 1 << 7;
const ERRORS: u32 = 1 << 1 | PROGERR | WRPERR | PGAERR | 1 << 6 | PGSERR | 1 << 8 | 1 << 9 | 1 << 14 | 1 << 15;

/// Bits of the control register.
const PG: u32 = 1;
const LOCK: u32 = 1 << 31;

#[derive(Clone, Copy)]
pub struct Programmer {
    pub control: u32,
    pub status: u32,
    /// How many keys came right. A wrong one keeps the register shut until the next reset.
    keys: u8,
    wrong: bool,
    /// The first word of a double word, and where it goes.
    first: Option<(u32, u32)>,
}

pub const PROGRAMMER: Programmer = Programmer { control: LOCK, status: 0, keys: 0, wrong: false, first: None };

impl Chip {
    /// Whether an address is in the one-time area.
    pub(crate) fn in_once(at: u32, size: u32) -> bool {
        at >= ONCE && (at - ONCE) as usize + size as usize <= ONCE_SIZE
    }

    pub(crate) fn tell_flash(&mut self, low: u32, value: u32) -> bool {
        match low {
            0x00 => self.clocks.access = value,
            0x08 => {
                let p = &mut self.programmer;
                if p.wrong || p.control & LOCK == 0 {
                    p.wrong = true;
                } else if value == KEYS[p.keys as usize] {
                    p.keys += 1;
                    if p.keys == 2 {
                        p.control &= !LOCK;
                        p.keys = 0;
                    }
                } else {
                    p.wrong = true;
                    p.keys = 0;
                }
            }
            0x10 => self.programmer.status &= !(value & ERRORS | value & 1),
            0x14 => {
                let p = &mut self.programmer;
                if p.control & LOCK == 0 {
                    p.control = value & (PG | LOCK);
                    if p.control & PG == 0 {
                        p.first = None;
                    }
                }
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn ask_flash(&self, low: u32) -> Option<u32> {
        Some(match low {
            0x00 => self.clocks.access,
            0x10 => self.programmer.status,
            0x14 => self.programmer.control,
            0x20 => self.locks[0],
            0x2C => self.locks[1],
            0x70 => self.locks[2],
            _ => return None,
        })
    }

    /// A word written into the flash or the one-time area. False if the program step isn't on, which the model takes as a
    /// write where there is nothing.
    pub(crate) fn program_word(&mut self, at: u32, value: u32) -> bool {
        if self.programmer.control & (PG | LOCK) != PG {
            return false;
        }
        match self.programmer.first {
            None => {
                if at & 7 != 0 {
                    self.programmer.status |= PGAERR;
                } else {
                    self.programmer.first = Some((at, value));
                }
            }
            Some((first, low)) => {
                self.programmer.first = None;
                if at != first + 4 {
                    self.programmer.status |= PGAERR;
                } else {
                    self.program_double(first, low, value);
                }
            }
        }
        true
    }

    /// Programs one double word, if the rules let it.
    fn program_double(&mut self, at: u32, low: u32, high: u32) {
        if self.programmer.status & ERRORS != 0 {
            self.programmer.status |= PGSERR;
            return;
        }
        if !Chip::in_once(at, 8) {
            if at >= FLASH && self.locks[1] & 0x003F_003F == 0x003F_0000 {
                self.programmer.status |= WRPERR;
            } else {
                self.lose(format!("it programs the main flash at {:#010x}, which the model doesn't know", at));
            }
            return;
        }
        let place = (at - ONCE) as usize;
        let blank = self.once[place..place + 8].iter().all(|byte| *byte == 0xFF);
        if !blank && (low != 0 || high != 0) {
            self.programmer.status |= PROGERR;
            return;
        }
        for k in 0..4 {
            self.once[place + k] = (low >> (8 * k)) as u8;
            self.once[place + 4 + k] = (high >> (8 * k)) as u8;
        }
    }

    /// Someone asks the flash interface for one double word in the one-time area: the keys, the program step, both words, and
    /// the lock again. A debugger can do it only while the read-out protection is below level 2. The program itself always
    /// can, as a fault in it might. True if the area holds the two words after it.
    pub fn burn(&mut self, at: u32, low: u32, high: u32, debugger: bool) -> bool {
        if debugger && self.locks[0] & 0xFF == 0xCC || !Chip::in_once(at, 8) {
            return false;
        }
        let kept = self.programmer;
        self.programmer = PROGRAMMER;
        self.tell_flash(0x08, KEYS[0]);
        self.tell_flash(0x08, KEYS[1]);
        self.tell_flash(0x14, PG);
        self.program_word(at, low);
        self.program_word(at + 4, high);
        self.programmer = kept;
        self.peek_once(at) == low && self.peek_once(at + 4) == high
    }

    /// A word of the one-time area.
    pub fn peek_once(&self, at: u32) -> u32 {
        let mut word = 0;
        if Chip::in_once(at, 4) {
            for k in 0..4 {
                word |= (self.once[(at - ONCE) as usize + k] as u32) << (8 * k);
            }
        }
        word
    }

    /// A pin held high or low from outside, such as by a wire link at a header, or let go with `None`. It stays so through
    /// every reset, as a wire would.
    pub fn strap(&mut self, port: usize, pin: u32, level: Option<bool>) {
        let bit = 1 << pin;
        match level {
            Some(high) => {
                self.strapped[port] |= bit;
                if high { self.strap_level[port] |= bit } else { self.strap_level[port] &= !bit }
            }
            None => self.strapped[port] &= !bit,
        }
    }
}
