//! The plain instructions, made ready to run fast.
//!
//! Nearly all that the program runs is moves, sums, products, jumps, and words of RAM. `Chip::dash` takes those one after the
//! other from a list where each stands ready, a whole stretch at a time: from where a jump may land to the next jump. How many
//! cycles a stretch takes is known before it runs, so the limit is looked at once and not at each instruction. In front of
//! anything else it stops, and `Chip::one` takes that instruction: a part's register, an exception, an odd form, a write where
//! the protection may be, or the last few before the limit. `one` can take every instruction, so what is ready here is a matter
//! of speed alone, and both do the same to the chip.

use crate::decode::{Kind, Op, INDEXED, NONE, OFFSET};
use crate::{Chip, FLASH, RAM};

const LR: usize = 14;
const PC: usize = 15;
/// From here on up, a jump may be a return from an exception.
const RETURNS: u32 = 0xFFFF_FFE0;

#[derive(Clone, Copy, PartialEq)]
pub enum What {
    /// The next one runs only on its condition, which is in `by`.
    When,
    /// Left to `one`.
    Slow,
    Pass,
    Mov, MovS, MovR, MovRS, MovTop, Shift, ShiftS, MvnR,
    AddI, AddIS, AddR, AddRS, AddShift, SubI, SubIS, SubR, SubRS, SubShift, SubShiftS, RsbI, RsbIS,
    AdcI, AdcIS, AdcR, AdcRS, SbcR, SbcRS, SbcShift,
    AndI, AndR, AndRS, OrrI, OrrR, OrrRS, OrrShift, EorR, EorRS, BicI,
    Mul, Mla, Mls, Umull, Umlal, Udiv, Clz, Qadd, Qsub, Bfi, Ubfx, Uxtb, Uxth, TurnLeft, TurnRight,
    Ldr, LdrAt, Ldrb, Ldrh, Str, StrAt, Strb, Strh, Ldrd, Strd, Push, Pop,
    Jump, Call, Leave, Zero, NotZero,
}

#[derive(Clone, Copy)]
pub struct Quick {
    /// The constant, or for a jump the place in the table where it goes.
    pub imm: u32,
    /// The cycles from the start of its stretch to where the program could have stopped before it, and then its wait for the flash.
    pub before: u16,
    pub what: What,
    pub wait: u8,
    pub d: u8,
    pub n: u8,
    pub m: u8,
    pub a: u8,
    pub by: u8,
    /// Its cycles if it runs, without the wait for the flash, and without what a jump takes if it is taken.
    pub cost: u8,
    /// Which one of its stretch it is, and how many half words after the start.
    pub nth: u8,
    pub far: u8,
}

/// A stretch of plain instructions: where it lies in the list, how many instructions it is, and its cycles if none is passed over, without the
/// first one's wait for the flash. `last` is when the last of them begins.
#[derive(Clone, Copy)]
pub struct Stretch {
    first: u32,
    end: u32,
    count: u32,
    last: u32,
    cycles: u32,
    /// The place after it, and the line of the flash that its last instruction lies in.
    next: u32,
    line: u32,
}

/// No stretch begins here yet, and none can.
pub const UNKNOWN: u32 = u32::MAX;
const NONE_HERE: u32 = u32::MAX - 1;
/// The most instructions in a stretch.
const MOST: usize = 32;
/// What a jump saves: it takes three cycles more.
const JUMPS: u64 = 0xFFFF_FFFF_FFFF_FFFD;

/// What the program was made ready into: for each place the stretch that begins there, and the stretches with their instructions.
#[derive(Clone)]
pub struct Ready {
    heads: Vec<u32>,
    stretches: Vec<Stretch>,
    list: Vec<Quick>,
    /// The waits for the flash that the cycles were counted with.
    waits: u32,
}

impl Ready {
    pub fn new(slots: usize) -> Ready {
        Ready { heads: vec![UNKNOWN; slots], stretches: Vec::new(), list: Vec::new(), waits: 0 }
    }

    /// Forgets all of it: the program or the flash's waits are no longer what they were.
    pub fn clear(&mut self, waits: u32) {
        for head in &mut self.heads {
            *head = UNKNOWN;
        }
        self.stretches.clear();
        self.list.clear();
        self.waits = waits;
    }
}

/// Makes an instruction ready, or leaves it to `one`.
fn ready(op: &Op, slots: usize) -> Quick {
    let mut made = Quick { imm: op.imm, before: 0, what: What::Slow, wait: 0, d: op.d, n: op.n, m: op.m, a: op.a, by: op.by, cost: 1, nth: 0, far: 0 };
    let plain = op.shift == 0 && op.by == 0;
    // A shift by 1 to 31, one way or the other.
    let shifts = op.shift < 4 && op.by > 0 && op.by < 32;
    // Nothing that touches the program's place is ready, but for the jumps.
    let low = |place: u8| place < 15;
    let to = |address: u32| -> Option<u32> {
        let slot = address.wrapping_sub(FLASH) >> 1;
        if (slot as usize) < slots { Some(slot) } else { None }
    };
    // With flags, the register may be missing: a comparison. It then goes where nobody reads.
    let goes = low(op.d) || op.d == NONE && op.flags;
    if op.d == NONE {
        made.d = SINK;
    }
    let pick = |quiet: What, loud: What| if op.flags { loud } else { quiet };
    let (what, cost) = match op.kind {
        Kind::It | Kind::Nop => (What::Pass, 1),
        Kind::MovI if goes && (!op.flags || op.by != 1) => (pick(What::Mov, What::MovS), 1),
        Kind::MovR if goes && low(op.m) && plain => (pick(What::MovR, What::MovRS), 1),
        Kind::MovR if goes && low(op.m) && shifts => {
            made.a = op.shift;
            (pick(What::Shift, What::ShiftS), 1)
        }
        Kind::MvnR if goes && low(op.m) && plain && !op.flags => (What::MvnR, 1),
        Kind::MovT if low(op.d) => (What::MovTop, 1),
        Kind::AddI if goes && low(op.n) => (pick(What::AddI, What::AddIS), 1),
        Kind::SubI if goes && low(op.n) => (pick(What::SubI, What::SubIS), 1),
        Kind::RsbI if goes && low(op.n) => (pick(What::RsbI, What::RsbIS), 1),
        Kind::AdcI if goes && low(op.n) => (pick(What::AdcI, What::AdcIS), 1),
        Kind::AddR if goes && low(op.n) && low(op.m) && plain => (pick(What::AddR, What::AddRS), 1),
        Kind::SubR if goes && low(op.n) && low(op.m) && plain => (pick(What::SubR, What::SubRS), 1),
        Kind::AdcR if goes && low(op.n) && low(op.m) && plain => (pick(What::AdcR, What::AdcRS), 1),
        Kind::SbcR if goes && low(op.n) && low(op.m) && plain => (pick(What::SbcR, What::SbcRS), 1),
        Kind::AddR if goes && low(op.n) && low(op.m) && shifts && !op.flags => {
            made.a = op.shift;
            (What::AddShift, 1)
        }
        Kind::SubR if goes && low(op.n) && low(op.m) && shifts => {
            made.a = op.shift;
            (pick(What::SubShift, What::SubShiftS), 1)
        }
        Kind::SbcR if goes && low(op.n) && low(op.m) && shifts && !op.flags => {
            made.a = op.shift;
            (What::SbcShift, 1)
        }
        Kind::OrrR if goes && low(op.n) && low(op.m) && shifts && !op.flags => {
            made.a = op.shift;
            (What::OrrShift, 1)
        }
        Kind::AndI if goes && low(op.n) && !op.flags => (What::AndI, 1),
        Kind::OrrI if goes && low(op.n) && !op.flags => (What::OrrI, 1),
        Kind::BicI if goes && low(op.n) && !op.flags => (What::BicI, 1),
        Kind::AndR if goes && low(op.n) && low(op.m) && plain => (pick(What::AndR, What::AndRS), 1),
        Kind::OrrR if goes && low(op.n) && low(op.m) && plain => (pick(What::OrrR, What::OrrRS), 1),
        Kind::EorR if goes && low(op.n) && low(op.m) && plain => (pick(What::EorR, What::EorRS), 1),
        Kind::Mul if low(op.d) && low(op.n) && low(op.m) && !op.flags => (What::Mul, 1),
        Kind::Mla if low(op.d) && low(op.n) && low(op.m) && low(op.a) => (What::Mla, 2),
        Kind::Mls if low(op.d) && low(op.n) && low(op.m) && low(op.a) => (What::Mls, 2),
        Kind::Umull if low(op.d) && low(op.n) && low(op.m) && low(op.a) => (What::Umull, 1),
        Kind::Umlal if low(op.d) && low(op.n) && low(op.m) && low(op.a) => (What::Umlal, 1),
        Kind::Udiv if low(op.d) && low(op.n) && low(op.m) => (What::Udiv, 12),
        Kind::Clz if low(op.d) && low(op.m) => (What::Clz, 1),
        Kind::Qadd if low(op.d) && low(op.n) && low(op.m) => (What::Qadd, 1),
        Kind::Qsub if low(op.d) && low(op.n) && low(op.m) => (What::Qsub, 1),
        Kind::Bfi if low(op.d) && (low(op.n) || op.n == NONE) && op.by < 32 => {
            // The bits that it sets, all at once. With no register it clears them.
            made.imm = (if op.imm < 32 { (1u32 << op.imm) - 1 } else { 0xFFFF_FFFF }) << op.by;
            made.a = (op.n == NONE) as u8;
            (What::Bfi, 1)
        }
        Kind::Ubfx if low(op.d) && low(op.n) && op.by < 32 => {
            made.imm = if op.imm < 32 { (1u32 << op.imm) - 1 } else { 0xFFFF_FFFF };
            (What::Ubfx, 1)
        }
        Kind::Uxtb if low(op.d) && low(op.m) && op.n == NONE && op.by == 0 => (What::Uxtb, 1),
        Kind::Uxth if low(op.d) && low(op.m) && op.n == NONE && op.by == 0 => (What::Uxth, 1),
        Kind::Turn if low(op.d) && low(op.n) && low(op.m) && !op.flags && op.shift == 0 => (What::TurnLeft, 1),
        Kind::Turn if low(op.d) && low(op.n) && low(op.m) && !op.flags && op.shift == 1 => (What::TurnRight, 1),
        Kind::Ldr if low(op.d) && low(op.n) && op.shift == OFFSET => (What::Ldr, 2),
        Kind::Ldr if low(op.d) && low(op.n) && low(op.m) && op.shift == INDEXED && op.by < 32 => (What::LdrAt, 2),
        Kind::Ldrb if low(op.d) && low(op.n) && op.shift == OFFSET => (What::Ldrb, 2),
        Kind::Ldrh if low(op.d) && low(op.n) && op.shift == OFFSET => (What::Ldrh, 2),
        Kind::Str if low(op.d) && low(op.n) && op.shift == OFFSET => (What::Str, 2),
        Kind::Str if low(op.d) && low(op.n) && low(op.m) && op.shift == INDEXED && op.by < 32 => (What::StrAt, 2),
        Kind::Strb if low(op.d) && low(op.n) && op.shift == OFFSET => (What::Strb, 2),
        Kind::Strh if low(op.d) && low(op.n) && op.shift == OFFSET => (What::Strh, 2),
        Kind::Ldrd if low(op.d) && low(op.a) && low(op.n) && op.shift == OFFSET => (What::Ldrd, 3),
        Kind::Strd if low(op.d) && low(op.a) && low(op.n) && op.shift == OFFSET => (What::Strd, 3),
        // Pushes and pops, with the address going down before and up after.
        Kind::Stm if op.n == 13 && op.by == 1 && op.flags && op.imm & 0xA000 == 0 && op.imm != 0 => {
            made.a = op.imm.count_ones() as u8;
            (What::Push, 1 + made.a)
        }
        Kind::Ldm if op.n == 13 && op.by == 0 && op.flags && op.imm & 0x2000 == 0 && op.imm != 0 => {
            made.a = op.imm.count_ones() as u8;
            (What::Pop, 1 + made.a)
        }
        Kind::B => match to(op.imm) {
            Some(slot) => {
                made.imm = slot;
                (What::Jump, 1)
            }
            None => (What::Slow, 1),
        },
        Kind::Bl => match to(op.imm) {
            Some(slot) => {
                made.imm = slot;
                (What::Call, 1)
            }
            None => (What::Slow, 1),
        },
        Kind::Bx if low(op.m) => (What::Leave, 1),
        Kind::Cbz | Kind::Cbnz if low(op.n) => match to(op.imm) {
            Some(slot) => {
                made.imm = slot;
                (if op.kind == Kind::Cbz { What::Zero } else { What::NotZero }, 1)
            }
            None => (What::Slow, 1),
        },
        _ => (What::Slow, 1),
    };
    made.what = what;
    made.cost = cost;
    made
}

/// Where the result of a comparison goes: the place of the program counter, which `dash` keeps elsewhere while it runs.
pub const SINK: u8 = 15;

/// A shift by 1 to 31.
#[inline]
fn swing(value: u32, shift: u8, by: u8) -> u32 {
    let by = by as u32 & 31;
    match shift {
        0 => value << by,
        1 => value >> by,
        2 => (value as i32 >> by) as u32,
        _ => value.rotate_right(by),
    }
}

impl Chip {
    /// Makes the stretch ready that begins at a place, and says which it is.
    #[cold]
    #[inline(never)]
    fn prepare(&mut self, start: usize, ready_made: &mut Ready) -> u32 {
        let slots = self.ops.len();
        let waits = ready_made.waits;
        let first = ready_made.list.len();
        let (mut slot, mut count, mut cycles, mut last, mut line) = (start, 0u32, 0u32, 0u32, start >> 2);
        while (count as usize) < MOST && slot < slots {
            let mut op = self.ops[slot];
            if op.kind == Kind::Fresh {
                op = self.learn(slot, FLASH + 2 * slot as u32);
            }
            let mut made = ready(&op, slots);
            if made.what == What::Slow {
                break;
            }
            last = cycles;
            made.before = cycles as u16;
            made.nth = count as u8;
            made.far = (slot - start) as u8;
            made.wait = if slot >> 2 != line { waits as u8 } else { 0 };
            line = slot >> 2;
            cycles += made.wait as u32 + made.cost as u32;
            count += 1;
            if op.cond != 14 {
                let when = Quick { what: What::When, by: op.cond, ..made };
                ready_made.list.push(when);
            }
            slot += op.size as usize / 2;
            let jumps = match made.what {
                What::Jump | What::Call | What::Leave | What::Zero | What::NotZero => true,
                What::Pop => made.imm >> 15 & 1 == 1,
                _ => false,
            };
            // What does nothing is in the list as well: the limit may fall on it.
            ready_made.list.push(made);
            if jumps {
                break;
            }
        }
        let head = if count == 0 {
            NONE_HERE
        } else {
            ready_made.stretches.push(Stretch {
                first: first as u32, end: ready_made.list.len() as u32, count, last, cycles, next: slot as u32, line: line as u32,
            });
            ready_made.stretches.len() as u32 - 1
        };
        ready_made.heads[start] = head;
        head
    }

    /// One instruction made ready, with its condition in front of it if it has one, and the place after it. The list is empty if it isn't plain.
    pub(crate) fn plain(&mut self, slot: usize) -> (Vec<Quick>, Option<u32>) {
        let slots = self.ops.len();
        if slot >= slots {
            return (Vec::new(), None);
        }
        let mut op = self.ops[slot];
        if op.kind == Kind::Fresh {
            op = self.learn(slot, FLASH + 2 * slot as u32);
        }
        let next = slot as u32 + op.size as u32 / 2;
        let made = ready(&op, slots);
        let mut list = Vec::new();
        if made.what != What::Slow {
            if op.cond != 14 {
                list.push(Quick { what: What::When, by: op.cond, ..made });
            }
            list.push(made);
        }
        (list, Some(next))
    }

    /// Everywhere that a stretch has begun so far.
    pub(crate) fn been(&self) -> Vec<usize> {
        let mut all = Vec::new();
        if let Some(ready) = &self.ready {
            for (slot, head) in ready.heads.iter().enumerate() {
                if *head != UNKNOWN {
                    all.push(slot);
                }
            }
        }
        all
    }

    #[inline]
    pub(crate) fn word_at(&self, at: u32) -> Option<u32> {
        let place = at.wrapping_sub(RAM) as usize;
        match self.ram.get(place..place + 4) {
            Some(bytes) => Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
            None => None,
        }
    }

    /// Whether so many bytes can be written there with no further look: in RAM, and nowhere near a block that is shut.
    #[inline]
    pub(crate) fn open(&self, at: u32, size: u32) -> bool {
        let place = at.wrapping_sub(RAM) as usize;
        place < self.ram.len() && place + size as usize <= self.ram.len() && at.wrapping_sub(self.wall.0) >= self.wall.1
    }

    #[inline]
    pub(crate) fn put_word(&mut self, at: u32, value: u32) {
        let place = at.wrapping_sub(RAM) as usize;
        if let Some(bytes) = self.ram.get_mut(place..place + 4) {
            bytes.copy_from_slice(&value.to_le_bytes());
        }
    }

    #[inline]
    fn marks(&mut self, word: u32) {
        self.negative = word >> 31 == 1;
        self.zero = word == 0;
    }

    /// Takes stretches of plain instructions until the limit, and may stop inside one there. It stops in front of an instruction that isn't
    /// plain.
    pub(crate) fn dash(&mut self) {
        if self.careful {
            return;
        }
        let mut made = match self.ready.take() {
            Some(made) => made,
            None => return,
        };
        let (limit, waits) = (self.limit, self.clocks.waits() as u64);
        if made.waits as u64 != waits {
            made.clear(waits as u32);
        }
        let mut cycle = self.cycle;
        let mut slot = (self.r[PC].wrapping_sub(FLASH) >> 1) as usize;
        // The line of the flash that is open, counted from the flash's start. A jump opens a new one.
        const NO_LINE: usize = usize::MAX;
        let mut line = if self.line == 0 { NO_LINE } else { self.line.wrapping_sub(FLASH >> 3) as usize };
        let mut count = 0u64;
        let mut began = self.began;
        while cycle < limit {
            let mut head = match made.heads.get(slot) {
                Some(head) => *head,
                None => break,
            };
            if head == UNKNOWN {
                head = self.prepare(slot, &mut made);
            }
            let stretch = match made.stretches.get(head as usize) {
                Some(stretch) => stretch,
                None => break,
            };
            // Each instruction but the first has to begin before the limit, so within so many cycles of the start.
            let start = if slot >> 2 != line { cycle.wrapping_add(waits) } else { cycle };
            let room = if start < limit { limit - start } else { 1 };
            let mut full = false;
            let mut here = 0u64;
            // The cycles saved by what was passed over, those that the last one saved or, for a jump, took on top, and where a jump goes.
            let mut less = 0u64;
            let mut tail = 0u64;
            let mut goes = usize::MAX;
            let mut left = None;
            let mut skip = false;
            for q in &made.list[stretch.first as usize..stretch.end as usize] {
                let begins = (q.before as u64).wrapping_sub(less);
                if begins >= room {
                    left = Some(q);
                    full = true;
                    break;
                }
                here = begins;
                if skip {
                    skip = false;
                    let saved = q.cost as u64 - 1;
                    if q.nth as u32 + 1 == stretch.count { tail = saved } else { less = less.wrapping_add(saved) }
                    continue;
                }
                match q.what {
                    What::When => skip = !self.passes(q.by),
                    What::Slow => {
                        left = Some(q);
                        break;
                    }
                    What::Pass => {}
                    What::Mov => self.r[q.d as usize & 15] = q.imm,
                    What::MovS => {
                        self.marks(q.imm);
                        self.r[q.d as usize & 15] = q.imm;
                    }
                    What::MovR => self.r[q.d as usize & 15] = self.r[q.m as usize & 15],
                    What::MovRS => {
                        let word = self.r[q.m as usize & 15];
                        self.marks(word);
                        self.r[q.d as usize & 15] = word;
                    }
                    What::MovTop => self.r[q.d as usize & 15] = self.r[q.d as usize & 15] & 0xFFFF | q.imm << 16,
                    What::Shift => self.r[q.d as usize & 15] = swing(self.r[q.m as usize & 15], q.a, q.by),
                    What::ShiftS => {
                        let value = self.r[q.m as usize & 15];
                        let word = swing(value, q.a, q.by);
                        let by = q.by as u32 & 31;
                        self.carry = if q.a == 0 { value >> (32 - by & 31) & 1 == 1 } else { value >> (by.wrapping_sub(1) & 31) & 1 == 1 };
                        self.marks(word);
                        self.r[q.d as usize & 15] = word;
                    }
                    What::MvnR => self.r[q.d as usize & 15] = !self.r[q.m as usize & 15],
                    What::AddI => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_add(q.imm),
                    What::AddIS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], q.imm, false, true),
                    What::AddR => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_add(self.r[q.m as usize & 15]),
                    What::AddRS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], self.r[q.m as usize & 15], false, true),
                    What::AddShift => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_add(swing(self.r[q.m as usize & 15], q.a, q.by)),
                    What::SubI => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_sub(q.imm),
                    What::SubIS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], !q.imm, true, true),
                    What::SubR => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_sub(self.r[q.m as usize & 15]),
                    What::SubRS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], !self.r[q.m as usize & 15], true, true),
                    What::SubShift => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_sub(swing(self.r[q.m as usize & 15], q.a, q.by)),
                    What::SubShiftS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], !swing(self.r[q.m as usize & 15], q.a, q.by), true, true),
                    What::RsbI => self.r[q.d as usize & 15] = q.imm.wrapping_sub(self.r[q.n as usize & 15]),
                    What::RsbIS => self.r[q.d as usize & 15] = self.sum(!self.r[q.n as usize & 15], q.imm, true, true),
                    What::AdcI => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_add(q.imm).wrapping_add(self.carry as u32),
                    What::AdcIS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], q.imm, self.carry, true),
                    What::AdcR => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_add(self.r[q.m as usize & 15]).wrapping_add(self.carry as u32),
                    What::AdcRS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], self.r[q.m as usize & 15], self.carry, true),
                    What::SbcR => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_add(!self.r[q.m as usize & 15]).wrapping_add(self.carry as u32),
                    What::SbcRS => self.r[q.d as usize & 15] = self.sum(self.r[q.n as usize & 15], !self.r[q.m as usize & 15], self.carry, true),
                    What::SbcShift => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_add(!swing(self.r[q.m as usize & 15], q.a, q.by)).wrapping_add(self.carry as u32),
                    What::AndI => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] & q.imm,
                    What::BicI => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] & !q.imm,
                    What::OrrI => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] | q.imm,
                    What::AndR => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] & self.r[q.m as usize & 15],
                    What::AndRS => {
                        let word = self.r[q.n as usize & 15] & self.r[q.m as usize & 15];
                        self.marks(word);
                        self.r[q.d as usize & 15] = word;
                    }
                    What::OrrR => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] | self.r[q.m as usize & 15],
                    What::OrrRS => {
                        let word = self.r[q.n as usize & 15] | self.r[q.m as usize & 15];
                        self.marks(word);
                        self.r[q.d as usize & 15] = word;
                    }
                    What::OrrShift => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] | swing(self.r[q.m as usize & 15], q.a, q.by),
                    What::EorR => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] ^ self.r[q.m as usize & 15],
                    What::EorRS => {
                        let word = self.r[q.n as usize & 15] ^ self.r[q.m as usize & 15];
                        self.marks(word);
                        self.r[q.d as usize & 15] = word;
                    }
                    What::Mul => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_mul(self.r[q.m as usize & 15]),
                    What::Mla => self.r[q.d as usize & 15] = self.r[q.n as usize & 15].wrapping_mul(self.r[q.m as usize & 15]).wrapping_add(self.r[q.a as usize & 15]),
                    What::Mls => self.r[q.d as usize & 15] = self.r[q.a as usize & 15].wrapping_sub(self.r[q.n as usize & 15].wrapping_mul(self.r[q.m as usize & 15])),
                    What::Umull => {
                        let wide = (self.r[q.n as usize & 15] as u64).wrapping_mul(self.r[q.m as usize & 15] as u64);
                        self.r[q.a as usize & 15] = wide as u32;
                        self.r[q.d as usize & 15] = (wide >> 32) as u32;
                    }
                    What::Umlal => {
                        let low = q.a as usize & 15;
                        let wide = (self.r[q.n as usize & 15] as u64).wrapping_mul(self.r[q.m as usize & 15] as u64).wrapping_add((self.r[q.d as usize & 15] as u64) << 32 | self.r[low] as u64);
                        self.r[low] = wide as u32;
                        self.r[q.d as usize & 15] = (wide >> 32) as u32;
                    }
                    What::Udiv => {
                        let by = self.r[q.m as usize & 15];
                        self.r[q.d as usize & 15] = if by == 0 { 0 } else { self.r[q.n as usize & 15] / by };
                    }
                    What::Clz => self.r[q.d as usize & 15] = self.r[q.m as usize & 15].leading_zeros(),
                    What::Qadd => self.r[q.d as usize & 15] = (self.r[q.m as usize & 15] as i32).saturating_add(self.r[q.n as usize & 15] as i32) as u32,
                    What::Qsub => self.r[q.d as usize & 15] = (self.r[q.m as usize & 15] as i32).saturating_sub(self.r[q.n as usize & 15] as i32) as u32,
                    What::Bfi => {
                        let from = if q.a == 1 { 0 } else { self.r[q.n as usize & 15] << (q.by as u32 & 31) };
                        self.r[q.d as usize & 15] = self.r[q.d as usize & 15] & !q.imm | from & q.imm;
                    }
                    What::Ubfx => self.r[q.d as usize & 15] = self.r[q.n as usize & 15] >> (q.by as u32 & 31) & q.imm,
                    What::Uxtb => self.r[q.d as usize & 15] = self.r[q.m as usize & 15] & 0xFF,
                    What::Uxth => self.r[q.d as usize & 15] = self.r[q.m as usize & 15] & 0xFFFF,
                    What::TurnLeft => {
                        let by = self.r[q.m as usize & 15] & 255;
                        self.r[q.d as usize & 15] = if by < 32 { self.r[q.n as usize & 15] << by } else { 0 };
                    }
                    What::TurnRight => {
                        let by = self.r[q.m as usize & 15] & 255;
                        self.r[q.d as usize & 15] = if by < 32 { self.r[q.n as usize & 15] >> by } else { 0 };
                    }
                    What::Ldr => match self.word_at(self.r[q.n as usize & 15].wrapping_add(q.imm)) {
                        Some(word) => self.r[q.d as usize & 15] = word,
                        None => {
                            left = Some(q);
                            break;
                        }
                    },
                    What::LdrAt => match self.word_at(self.r[q.n as usize & 15].wrapping_add(self.r[q.m as usize & 15] << (q.by as u32 & 31))) {
                        Some(word) => self.r[q.d as usize & 15] = word,
                        None => {
                            left = Some(q);
                            break;
                        }
                    },
                    What::Ldrb => match self.ram.get(self.r[q.n as usize & 15].wrapping_add(q.imm).wrapping_sub(RAM) as usize) {
                        Some(byte) => self.r[q.d as usize & 15] = *byte as u32,
                        None => {
                            left = Some(q);
                            break;
                        }
                    },
                    What::Ldrh => {
                        let place = self.r[q.n as usize & 15].wrapping_add(q.imm).wrapping_sub(RAM) as usize;
                        match self.ram.get(place..place + 2) {
                            Some(bytes) => self.r[q.d as usize & 15] = u16::from_le_bytes([bytes[0], bytes[1]]) as u32,
                            None => {
                                left = Some(q);
                                break;
                            }
                        }
                    }
                    What::Str | What::StrAt => {
                        let more = if q.what == What::Str { q.imm } else { self.r[q.m as usize & 15] << (q.by as u32 & 31) };
                        let at = self.r[q.n as usize & 15].wrapping_add(more);
                        if self.open(at, 4) {
                            self.put_word(at, self.r[q.d as usize & 15]);
                        } else {
                            left = Some(q);
                            break;
                        }
                    }
                    What::Strb => {
                        let at = self.r[q.n as usize & 15].wrapping_add(q.imm);
                        if self.open(at, 1) {
                            self.ram[at.wrapping_sub(RAM) as usize] = self.r[q.d as usize & 15] as u8;
                        } else {
                            left = Some(q);
                            break;
                        }
                    }
                    What::Strh => {
                        let at = self.r[q.n as usize & 15].wrapping_add(q.imm);
                        if self.open(at, 2) {
                            let place = at.wrapping_sub(RAM) as usize;
                            self.ram[place] = self.r[q.d as usize & 15] as u8;
                            self.ram[place + 1] = (self.r[q.d as usize & 15] >> 8) as u8;
                        } else {
                            left = Some(q);
                            break;
                        }
                    }
                    What::Ldrd => {
                        let at = self.r[q.n as usize & 15].wrapping_add(q.imm);
                        match (self.word_at(at), self.word_at(at.wrapping_add(4))) {
                            (Some(one), Some(two)) => {
                                self.r[q.d as usize & 15] = one;
                                self.r[q.a as usize & 15] = two;
                            }
                            _ => {
                                left = Some(q);
                                break;
                            }
                        }
                    }
                    What::Strd => {
                        let at = self.r[q.n as usize & 15].wrapping_add(q.imm);
                        if self.open(at, 4) && self.open(at.wrapping_add(4), 4) {
                            let two = self.r[q.a as usize & 15];
                            self.put_word(at, self.r[q.d as usize & 15]);
                            self.put_word(at.wrapping_add(4), two);
                        } else {
                            left = Some(q);
                            break;
                        }
                    }
                    What::Push => {
                        let size = 4 * q.a as u32;
                        let at = self.r[13].wrapping_sub(size);
                        // All of it lies in RAM, and the shut blocks are outside.
                        if self.open(at, size) && self.clear(at, size) {
                            let (mut to, mut rest) = (at, q.imm & 0xFFFF);
                            while rest != 0 {
                                let k = rest.trailing_zeros() as usize & 15;
                                rest &= rest - 1;
                                self.put_word(to, self.r[k]);
                                to = to.wrapping_add(4);
                            }
                            self.r[13] = at;
                            self.low();
                        } else {
                            left = Some(q);
                            break;
                        }
                    }
                    What::Pop => {
                        let size = 4 * q.a as u32;
                        let from = self.r[13];
                        let place = from.wrapping_sub(RAM) as usize;
                        let mut last = None;
                        let mut fits = true;
                        if q.imm >> 15 & 1 == 1 {
                            last = self.word_at(from.wrapping_add(size - 4));
                            if let Some(to) = last {
                                fits = to < RETURNS;
                            }
                        }
                        if place >= self.ram.len() || place + size as usize > self.ram.len() {
                            fits = false;
                        }
                        if !fits {
                            left = Some(q);
                            break;
                        }
                        {
                            self.r[13] = from.wrapping_add(size);
                            let (mut from, mut rest) = (from, q.imm & 0x7FFF);
                            while rest != 0 {
                                let k = rest.trailing_zeros() as usize & 15;
                                rest &= rest - 1;
                                if let Some(word) = self.word_at(from) {
                                    self.r[k] = word;
                                }
                                from = from.wrapping_add(4);
                            }
                            if let Some(to) = last {
                                tail = JUMPS;
                                goes = (to.wrapping_sub(FLASH) >> 1) as usize;
                            }
                        }
                    }
                    What::Jump => {
                        tail = JUMPS;
                        goes = q.imm as usize;
                    }
                    What::Call => {
                        self.r[LR] = (FLASH + 2 * stretch.next) | 1;
                        tail = JUMPS;
                        goes = q.imm as usize;
                    }
                    What::Leave => {
                        let to = self.r[q.m as usize & 15];
                        if to >= RETURNS {
                            left = Some(q);
                            break;
                        }
                        tail = JUMPS;
                        goes = (to.wrapping_sub(FLASH) >> 1) as usize;
                    }
                    What::Zero | What::NotZero => {
                        if (self.r[q.n as usize & 15] == 0) == (q.what == What::Zero) {
                            tail = JUMPS;
                            goes = q.imm as usize;
                        }
                    }
                }
            }
            if let Some(q) = left {
                // This instruction comes next, with its wait for the flash.
                began = if full && q.nth > 1 { start.wrapping_add(here) } else { cycle };
                if q.nth > 0 {
                    cycle = start.wrapping_add(q.before as u64).wrapping_sub(less);
                    slot += q.far as usize;
                    line = if q.wait != 0 { NO_LINE } else { slot >> 2 };
                    count = count.wrapping_add(q.nth as u64);
                }
                break;
            }
            began = if stretch.count == 1 { cycle } else { start.wrapping_add(stretch.last as u64).wrapping_sub(less) };
            cycle = start.wrapping_add(stretch.cycles as u64).wrapping_sub(less).wrapping_sub(tail);
            count = count.wrapping_add(stretch.count as u64);
            if goes == usize::MAX {
                slot = stretch.next as usize;
                line = stretch.line as usize;
            } else {
                slot = goes;
                line = NO_LINE;
            }
            if self.can_fly(slot, cycle, limit) {
                break;
            }
        }
        self.ready = Some(made);
        self.r[PC] = FLASH.wrapping_add((slot as u32).wrapping_shl(1));
        self.line = if line == NO_LINE { 0 } else { (line as u32).wrapping_add(FLASH >> 3) };
        self.cycle = cycle;
        self.began = began;
        self.instructions = self.instructions.wrapping_add(count);
    }

    /// Whether the wall round the shut blocks lies wholly outside of a run of bytes.
    pub(crate) fn clear(&self, at: u32, size: u32) -> bool {
        self.wall.1 == 0 || self.wall.0.wrapping_sub(at) >= size
    }
}
