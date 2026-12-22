//! Runs the program by the pieces of it that `spell` wrote out as functions, for as long as there is nothing but plain instructions.

use crate::decode::{Kind, FRESH};
use crate::native::{HEADS, PIECES, WAITS};
use crate::{Chip, FLASH, RAM};
use std::sync::Arc;

const PC: usize = 15;
/// On top of the place where a piece ended: what comes next there is for `one`.
pub(crate) const LEFT: u32 = 1 << 31;
/// No step of the rig ends inside a piece unless there is space for this many more stops.
const SPARE: usize = 60;

/// The next piece is known, and the rest of the number says which it is. Without this, it is a place in the program.
pub(crate) const KNOWN: u32 = 1 << 30;

/// One piece of the program.
pub(crate) struct Piece {
    pub run: fn(&mut Chip) -> u32,
    /// When each of its instructions begins. Only its end may depend on what happens in it.
    pub begins: &'static [u16],
    /// When its last instruction begins, counted from the first one's wait for the flash.
    pub last: u32,
    /// The line of the flash that it begins in.
    pub line: u32,
    /// Where it begins, in half words.
    pub slot: u32,
    /// Which of its instructions lets the stack grow. There is at most one.
    pub push_at: u32,
    /// A number for the instructions that it was made from.
    pub sum: u64,
}

impl Chip {
    /// A number for all that a piece is made from: so many instructions from a place on, as `spell` reads them.
    pub(crate) fn sum_of(&mut self, start: usize, count: usize) -> u64 {
        let mut sum = start as u64;
        let mut add = |part: u64| sum = (sum ^ part).wrapping_mul(0x100_0000_01B3).rotate_left(23);
        let mut slot = start;
        for _ in 0..count {
            let (list, next) = self.plain(slot);
            add(list.len() as u64);
            for q in &list {
                add(q.imm as u64 | (q.what as u64) << 32 | (q.cost as u64) << 40);
                add(q.d as u64 | (q.n as u64) << 8 | (q.m as u64) << 16 | (q.a as u64) << 24 | (q.by as u64) << 32);
            }
            let Some(next) = next else {
                return 0;
            };
            add(next as u64);
            slot = next as usize;
        }
        sum
    }

    /// Which of the pieces hold for this image: those whose instructions stand where they stood in the image that they were made from. Asked
    /// once, when a chip is made. So a program with a change keeps the pieces that the change left alone.
    pub(crate) fn spelled(&mut self) -> Arc<Vec<bool>> {
        let mut sound = Vec::with_capacity(PIECES.len());
        let mut sets = Vec::new();
        for piece in &PIECES {
            let (start, count) = (piece.slot as usize, piece.begins.len());
            // A place that an instruction for conditions was read at tells the ones after it. What another piece read there must not count.
            for op in self.ops.iter_mut().skip(start).take(2 * count + 8) {
                *op = FRESH;
            }
            let same = self.sum_of(start, count) == piece.sum;
            if same {
                for slot in start..self.ops.len().min(start + 2 * count) {
                    if self.ops[slot].kind == Kind::It {
                        sets.push(slot);
                    }
                }
            }
            sound.push(same);
        }
        for op in &mut self.ops {
            *op = FRESH;
        }
        // A piece goes past an instruction that sets conditions for the next ones, and `one` may have to take one of those.
        for slot in sets {
            self.learn(slot, FLASH + 2 * slot as u32);
        }
        Arc::new(sound)
    }

    /// How many of the pieces hold for this image, and how many there are.
    pub fn pieces(&self) -> (usize, usize) {
        (self.sound.iter().filter(|holds| **holds).count(), self.sound.len())
    }

    /// Whether a piece holds for this image.
    #[inline]
    fn holds(&self, which: usize) -> bool {
        match self.sound.get(which) {
            Some(holds) => *holds,
            None => false,
        }
    }

    /// Takes pieces one after the other, as long as each ends before the limit, or only a step of the rig ends inside it.
    ///
    /// It says whether `one` has to take what comes next.
    #[inline(never)]
    pub(crate) fn fly(&mut self) -> bool {
        if self.clocks.waits() as u64 != WAITS {
            return false;
        }
        let mut next = self.r[PC].wrapping_sub(FLASH) >> 1;
        while self.cycle < self.limit && next & LEFT == 0 {
            let which = if next & KNOWN != 0 { (next & !KNOWN) as usize } else { Chip::piece_at(next) };
            let Some(piece) = PIECES.get(which).filter(|_| self.holds(which)) else {
                break;
            };
            let start = if self.line == piece.line { self.cycle } else { self.cycle + WAITS };
            let last = start + piece.last as u64;
            if last < self.limit {
                self.from = self.cycle;
                self.opened = start;
                next = (piece.run)(self);
            } else if last < self.stop && self.may_pass() {
                next = self.pass_through(piece, start);
            } else {
                break;
            }
        }
        let slot = if next & KNOWN == 0 {
            next & !LEFT
        } else if let Some(piece) = PIECES.get((next & !KNOWN) as usize) {
            piece.slot
        } else {
            0
        };
        self.r[PC] = FLASH.wrapping_add(slot << 1);
        next & LEFT != 0
    }

    /// Which piece begins at a place, or a number that is too large if none does.
    #[inline]
    fn piece_at(slot: u32) -> usize {
        match HEADS.get(slot as usize) {
            Some(head) => (*head as usize).wrapping_sub(1),
            None => usize::MAX,
        }
    }

    /// Whether a piece begins there that ends before the limit, so that `dash` can hand over to `fly`.
    #[inline]
    pub(crate) fn can_fly(&self, slot: usize, cycle: u64, limit: u64) -> bool {
        let which = Chip::piece_at(slot as u32);
        self.native && self.clocks.waits() as u64 == WAITS && self.holds(which) && match PIECES.get(which) {
            Some(piece) => {
                let last = cycle + WAITS + piece.last as u64;
                last < limit || last < self.stop && self.may_pass()
            }
            None => false,
        }
    }

    /// Whether a step of the rig may end inside a piece now. Not if somebody wants to know of every register there, or to set something.
    fn may_pass(&self) -> bool {
        self.ahead.on && self.probe.is_none() && self.ahead.stops.len() < SPARE && !(self.ahead.hold && self.ticks != self.ahead.told)
    }

    /// Runs a piece in which a step of the rig ends, and leaves the stop as it would have been there.
    #[inline(never)]
    fn pass_through(&mut self, piece: &Piece, start: u64) -> u32 {
        let (from, first, deepest) = (self.cycle, self.instructions, self.lowest[0]);
        // No piece stores anything there.
        let eyed = self.byte(self.ahead.eye);
        self.from = from;
        self.opened = start;
        let next = (piece.run)(self);
        let (cycle, began, count, deep) = (self.cycle, self.began, self.instructions, self.lowest[0]);
        while cycle >= self.until {
            // The step ends before the first instruction that begins at its time or later.
            let ran = (count - first) as usize;
            let mut k = 1;
            while k < ran && k < piece.begins.len() && start + (piece.begins[k] as u64) < self.until {
                k += 1;
            }
            if k < ran && k < piece.begins.len() {
                self.cycle = start + piece.begins[k] as u64;
                self.began = if k == 1 { from } else { start + piece.begins[k - 1] as u64 };
                self.instructions = first + k as u64;
            } else {
                self.cycle = cycle;
                self.began = began;
                self.instructions = count;
            }
            self.lowest[0] = if (piece.push_at as usize) < k { deep } else { deepest };
            self.catch_up();
            self.leave_stop(eyed);
            self.next_step();
        }
        self.cycle = cycle;
        self.began = began;
        self.instructions = count;
        self.lowest[0] = deep;
        self.limit = if self.ahead.lost_way { 0 } else if self.stop < self.until { self.stop } else { self.until };
        next
    }

    /// A piece is over, or has to be left: so many cycles after its start, with the last instruction begun at `began`, and so many done.
    #[inline]
    pub(crate) fn over(&mut self, cycles: u64, began: u64, count: u64, line: u32, next: u32) -> u32 {
        self.cycle = self.opened + cycles;
        // The first one begins with its wait for the flash.
        self.began = if began == 0 { self.from } else { self.opened + began };
        self.instructions += count;
        self.line = if line == 0 { 0 } else { line + (FLASH >> 3) };
        next
    }

    /// The first instruction of a piece is for `one`.
    #[inline]
    pub(crate) fn stay(&mut self, slot: u32) -> u32 {
        slot | LEFT
    }

    /// Whether a piece may write there. The byte that each stop tells of is for `one`.
    #[inline]
    fn may_keep(&self, at: u32, size: u32) -> bool {
        self.open(at, size) && self.ahead.eye.wrapping_sub(at) >= size
    }

    #[inline]
    pub(crate) fn byte_in(&self, at: u32) -> Option<u32> {
        match self.ram.get(at.wrapping_sub(RAM) as usize) {
            Some(byte) => Some(*byte as u32),
            None => None,
        }
    }

    #[inline]
    pub(crate) fn half_in(&self, at: u32) -> Option<u32> {
        let place = at.wrapping_sub(RAM) as usize;
        match self.ram.get(place..place + 2) {
            Some(bytes) => Some(u16::from_le_bytes([bytes[0], bytes[1]]) as u32),
            None => None,
        }
    }

    #[inline]
    pub(crate) fn words_at<const N: usize>(&self, at: u32) -> Option<[u32; N]> {
        let place = at.wrapping_sub(RAM) as usize;
        let bytes = self.ram.get(place..place + 4 * N)?;
        let mut words = [0; N];
        for k in 0..N {
            words[k] = u32::from_le_bytes([bytes[4 * k], bytes[4 * k + 1], bytes[4 * k + 2], bytes[4 * k + 3]]);
        }
        Some(words)
    }

    /// Stores a word if there is nothing to look at there, and says whether it did.
    #[inline]
    pub(crate) fn keep_word(&mut self, at: u32, value: u32) -> bool {
        let free = self.may_keep(at, 4);
        if free {
            self.put_word(at, value);
        }
        free
    }

    #[inline]
    pub(crate) fn keep_two(&mut self, at: u32, one: u32, two: u32) -> bool {
        let free = self.may_keep(at, 4) && self.may_keep(at.wrapping_add(4), 4);
        if free {
            self.put_word(at, one);
            self.put_word(at.wrapping_add(4), two);
        }
        free
    }

    #[inline]
    pub(crate) fn keep_half(&mut self, at: u32, value: u32) -> bool {
        let free = self.may_keep(at, 2);
        if free {
            let place = at.wrapping_sub(RAM) as usize;
            if let Some(bytes) = self.ram.get_mut(place..place + 2) {
                bytes.copy_from_slice(&(value as u16).to_le_bytes());
            }
        }
        free
    }

    #[inline]
    pub(crate) fn keep_byte(&mut self, at: u32, value: u32) -> bool {
        let free = self.may_keep(at, 1);
        if free {
            if let Some(byte) = self.ram.get_mut(at.wrapping_sub(RAM) as usize) {
                *byte = value as u8;
            }
        }
        free
    }

    /// Whether the stack may grow by so many bytes there.
    #[inline]
    pub(crate) fn room(&self, at: u32, size: u32) -> bool {
        self.may_keep(at, size) && self.clear(at, size)
    }

    #[inline]
    pub(crate) fn deeper(&mut self, sp: u32) {
        let k = self.on_process as usize;
        if sp < self.lowest[k] {
            self.lowest[k] = sp;
        }
    }
}
