//! The processor: takes one instruction after the other, and turns aside for interrupts.
//!
//! The cycles of each instruction are those of ARM's manual for the Cortex-M4, the highest where it gives a range. Each
//! new line of eight bytes from the flash waits its full time, as if the chip's cache and its fetching ahead did nothing.
//! So the chip here is never faster than the real one should be.

use std::sync::atomic::Ordering;
use crate::ahead::Debt;
use crate::decode::{decode, Kind, Op, AFTER, BEFORE, INDEXED, NONE};
use crate::{Chip, FLASH, RAM};

/// The exception numbers of the processor's own.
const FAILING: u32 = 2;
const CRASH: u32 = 3;
const CALL: u32 = 11;
const SWITCH: u32 = 14;
const BEAT: u32 = 15;
/// The converters' interrupt, whose handler runs the control code.
const CONTROL: u32 = 34;

const SP: usize = 13;
const LR: usize = 14;
const PC: usize = 15;

impl Chip {
    /// What the reset does: every part back to its first state, and the program from its start. RAM keeps what it holds.
    pub(crate) fn reset(&mut self, cause: u32) {
        if self.ahead.on {
            // The converters forget their sums at once, and those that wait to be worked out belong to what was before.
            self.ahead.lost_way = true;
        }
        self.resets += 1;
        let inner = self.facts.inner;
        self.reset_parts(cause);
        self.fenced = false;
        self.blocks = [[0; 2]; 8];
        self.fence();
        self.clock(inner);
        self.start();
    }

    pub(crate) fn start(&mut self) {
        self.r = [0; 16];
        self.r[SP] = self.peek(FLASH) & !3;
        self.other_sp = 0;
        self.on_process = false;
        self.main_sp = 0;
        self.r[LR] = 0xFFFF_FFFF;
        self.r[PC] = self.peek(FLASH + 4) & !1;
        self.masked = false;
        self.base = 0;
        self.active.clear();
        self.sleeping = false;
        self.line = 0;
        self.plan();
    }

    /// Works out which blocks of memory can't be written now.
    pub(crate) fn fence(&mut self) {
        self.shuts = 0;
        for k in 0..8 {
            let [base, setting] = self.blocks[k];
            // This model knows two kinds of access: the program's own code may write, or nothing may.
            let long = 2u32 << (setting >> 1 & 31);
            if self.fenced && setting & 1 == 1 && (setting >> 24 & 7) >= 5 {
                self.shut[self.shuts & 7] = (base & !(long - 1), long);
                self.shuts += 1;
            }
        }
        // A wall round all that is shut in RAM: outside of it a write needs no closer look.
        let (mut low, mut high) = (u32::MAX, 0);
        for k in 0..self.shuts {
            let (first, long) = self.shut[k & 7];
            let last = first.saturating_add(long - 1);
            if last >= RAM && first < RAM + self.ram.len() as u32 {
                low = if first < low { first } else { low };
                high = if last > high { last } else { high };
            }
        }
        self.wall = if low > high { (0, 0) } else { (low, (high - low).saturating_add(1)) };
    }

    /// The number of the exception that runs now, or 0.
    pub(crate) fn running(&self) -> u32 {
        match self.active.last() {
            Some(number) => *number,
            None => 0,
        }
    }

    fn order_of(&self, number: u32) -> i32 {
        match number {
            FAILING => -2,
            CRASH => -1,
            CALL => 0,
            SWITCH => self.core.switch_order as i32,
            BEAT => self.core.beat_order as i32,
            _ => if number >= 16 { self.core.order[(number - 16) as usize & 63] as i32 } else { 0 },
        }
    }

    /// How urgent the work in hand is. Only something more urgent may interrupt it.
    fn urgency(&self) -> i32 {
        let mut now = 256;
        for number in &self.active {
            let order = self.order_of(*number);
            if order < now {
                now = order;
            }
        }
        if self.base != 0 && (self.base as i32) < now {
            now = self.base as i32;
        }
        if self.masked && now > 0 {
            now = 0;
        }
        now
    }

    /// The most urgent exception that waits, and whether it may come now.
    fn next(&self) -> Option<(u32, i32)> {
        if self.core.failing {
            return Some((FAILING, -2));
        }
        let mut best: Option<(u32, i32)> = None;
        let mut offer = |number: u32, order: i32| {
            let better = match best {
                Some((_, old)) => order < old,
                None => true,
            };
            if better {
                best = Some((number, order));
            }
        };
        if self.core.switch {
            offer(SWITCH, self.core.switch_order as i32);
        }
        if self.core.beat {
            offer(BEAT, self.core.beat_order as i32);
        }
        let mut left = self.core.waiting & self.core.enabled;
        while left != 0 {
            let k = left.trailing_zeros();
            offer(16 + k, self.core.order[k as usize] as i32);
            left &= left - 1;
        }
        best
    }

    /// Runs until the time that was set.
    pub(crate) fn go(&mut self) {
        while self.cycle < self.until && !self.lost {
            if self.cycle >= self.stop {
                self.events();
                if self.stopped {
                    return;
                }
            }
            self.began = self.cycle;
            if self.core.look {
                self.core.look = false;
                if let Some((number, order)) = self.next() {
                    self.sleeping = false;
                    if order < self.urgency() && !self.stuck {
                        match number {
                            FAILING => self.core.failing = false,
                            SWITCH => self.core.switch = false,
                            BEAT => self.core.beat = false,
                            _ => self.core.waiting &= !(1 << (number - 16)),
                        }
                        self.enter(number);
                        self.look();
                        continue;
                    }
                }
            }
            if self.sleeping || self.stuck {
                self.catch_up();
                self.doze(if self.others < self.until { self.others } else { self.until });
                continue;
            }
            // From here on there is nothing but instructions, until the limit.
            self.limit = if self.stop < self.until { self.stop } else { self.until };
            self.steps();
            if self.ahead.on {
                if self.ahead.asked.is_some() {
                    // Something else than a plain load asked for a converter's number.
                    self.ahead.lost_way = true;
                }
                if self.ahead.debt.is_some() || self.ahead.lost_way {
                    return;
                }
            }
        }
        self.catch_up();
    }

    /// Puts the work in hand aside, and starts an exception's handler.
    fn enter(&mut self, number: u32) {
        let old = self.r[SP];
        let sp = (old - 32) & !4;
        let mut status = self.running();
        status |= (old >> 2 & 1) << 9 | 1 << 24;
        status |= (self.negative as u32) << 31 | (self.zero as u32) << 30 | (self.carry as u32) << 29 | (self.over as u32) << 28;
        let frame = [self.r[0], self.r[1], self.r[2], self.r[3], self.r[12], self.r[LR], self.r[PC], status];
        for k in 0..8 {
            self.put(sp + 4 * k as u32, 4, frame[k]);
        }
        self.r[SP] = sp;
        let back = if !self.active.is_empty() { 0xFFFF_FFF1 } else if self.on_process { 0xFFFF_FFFD } else { 0xFFFF_FFF9 };
        if self.on_process {
            self.other_sp = sp;
            self.r[SP] = self.main_sp;
            self.on_process = false;
        }
        self.low();
        self.r[LR] = back;
        self.active.push(number);
        if number == CONTROL {
            self.last.entered = self.cycle;
        }
        self.spend(12);
        let at = self.core.vectors;
        let handler = self.peek(if at == 0 { FLASH } else { at } + 4 * number);
        self.r[PC] = handler & !1;
        self.line = 0;
    }

    /// Goes back to what an exception had put aside.
    fn leave(&mut self, back: u32) {
        let number = self.running();
        self.active.pop();
        if number == CONTROL {
            let entered = self.last.entered;
            self.busy += self.cycle + 12 - entered;
            self.ticked(entered);
            // The converter's signal stays up until the program has cleared it.
            if self.asks_again() {
                self.core.waiting |= 1 << 18;
            }
        }
        if back & 15 == 13 {
            self.main_sp = self.r[SP];
            self.r[SP] = self.other_sp;
            self.on_process = true;
        }
        let sp = self.r[SP];
        let mut frame = [0u32; 8];
        for k in 0..8 {
            frame[k] = self.get(sp + 4 * k as u32, 4);
        }
        self.r[0] = frame[0];
        self.r[1] = frame[1];
        self.r[2] = frame[2];
        self.r[3] = frame[3];
        self.r[12] = frame[4];
        self.r[LR] = frame[5];
        if frame[6] & 1 == 1 {
            // The processor's manual leaves this open, and some chips fault. Only the lowest bit clear is sure.
            self.note(format!("an exception returns to {:#010x}, an address with its lowest bit set", frame[6]));
        }
        self.r[PC] = frame[6] & !1;
        self.flags(frame[7]);
        self.r[SP] = sp + 32 + (frame[7] >> 9 & 1) * 4;
        self.spend(12);
        self.line = 0;
        self.look();
    }

    fn flags(&mut self, word: u32) {
        self.negative = word >> 31 & 1 == 1;
        self.zero = word >> 30 & 1 == 1;
        self.carry = word >> 29 & 1 == 1;
        self.over = word >> 28 & 1 == 1;
    }

    /// Remembers how far each of the two stacks went down.
    pub(crate) fn low(&mut self) {
        let k = self.on_process as usize;
        if self.r[SP] < self.lowest[k] {
            self.lowest[k] = self.r[SP];
        }
    }

    /// The lowest address that the handlers' stack reached.
    pub fn deepest(&self) -> u32 {
        self.lowest[0]
    }

    /// The program did what the processor can't. The real chip turns to its crash handler, and so does this one.
    #[cold]
    #[inline(never)]
    fn crash(&mut self, why: String) {
        self.note(format!("the program crashed at {:#010x}: {}", self.r[PC], why));
        if self.order_now() <= -1 {
            // A crash inside the crash handler: the processor stands still, and only the watchdog helps.
            self.stuck = true;
            self.limit = 0;
            return;
        }
        self.enter(CRASH);
    }

    fn order_now(&self) -> i32 {
        let mut now = 256;
        for number in &self.active {
            let order = self.order_of(*number);
            if order < now {
                now = order;
            }
        }
        now
    }

    /// Reads memory or a part's register.
    #[inline]
    fn get(&mut self, at: u32, size: u32) -> u32 {
        let place = at.wrapping_sub(RAM) as usize;
        match size {
            4 => if let Some(bytes) = self.ram.get(place..place + 4) { return u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]); },
            2 => if let Some(bytes) = self.ram.get(place..place + 2) { return u16::from_le_bytes([bytes[0], bytes[1]]) as u32; },
            _ => if let Some(byte) = self.ram.get(place) { return *byte as u32; },
        }
        self.get_far(at, size)
    }

    /// The same, for what isn't in RAM.
    #[inline(never)]
    fn get_far(&mut self, at: u32, size: u32) -> u32 {
        let place = at.wrapping_sub(FLASH) as usize;
        if place < self.flash.len() && place + size as usize <= self.flash.len() {
            self.spend(self.clocks.waits() as u64);
            let mut word = self.flash[place] as u32;
            if size > 1 {
                word |= (self.flash[place + 1] as u32) << 8;
            }
            if size > 2 {
                word |= (self.flash[place + 2] as u32) << 16 | (self.flash[place + 3] as u32) << 24;
            }
            return word;
        }
        if Chip::in_once(at, size) {
            self.spend(self.clocks.waits() as u64);
            let mut word = 0;
            for k in 0..size {
                word |= (self.byte(at + k) as u32) << (8 * k);
            }
            return word;
        }
        if at >= 0x4000_0000 && size == 4 && at & 3 == 0 {
            self.spend(3);
            if self.cycle >= self.soon {
                self.events();
            }
            if let Some(word) = self.ask(at) {
                return word;
            }
        }
        self.crash(format!("it read {} bytes at {:#010x}, where there is nothing", size, at));
        0
    }

    /// Writes memory or a part's register.
    #[inline]
    pub(crate) fn put(&mut self, at: u32, size: u32, value: u32) {
        for k in 0..self.shuts {
            let (first, long) = self.shut[k & 7];
            if at.wrapping_sub(first) < long {
                self.crash(format!("it wrote {} bytes at {:#010x}, which is read-only", size, at));
                return;
            }
        }
        let place = at.wrapping_sub(RAM) as usize;
        match size {
            4 => if let Some(bytes) = self.ram.get_mut(place..place + 4) { bytes.copy_from_slice(&value.to_le_bytes()); return; },
            2 => if let Some(bytes) = self.ram.get_mut(place..place + 2) { bytes.copy_from_slice(&(value as u16).to_le_bytes()); return; },
            _ => if let Some(byte) = self.ram.get_mut(place) { *byte = value as u8; return; },
        }
        self.put_far(at, size, value);
    }

    /// The same, for what isn't in RAM.
    #[inline(never)]
    fn put_far(&mut self, at: u32, size: u32, value: u32) {
        let flash = at.wrapping_sub(FLASH) as usize;
        if size == 4 && (Chip::in_once(at, 4) || flash < self.flash.len()) && self.program_word(at, value) {
            self.spend(3);
            return;
        }
        if at >= 0x4000_0000 && size == 4 && at & 3 == 0 {
            self.spend(3);
            if self.cycle >= self.soon {
                self.events();
            }
            let told = self.tell(at, value);
            if Chip::moves_taps(at) {
                self.untap();
            }
            if told {
                return;
            }
        }
        self.crash(format!("it wrote {} bytes at {:#010x}, where there is nothing", size, at));
    }

    #[inline]
    pub(crate) fn passes(&self, cond: u8) -> bool {
        let yes = match cond >> 1 {
            0 => self.zero,
            1 => self.carry,
            2 => self.negative,
            3 => self.over,
            4 => self.carry && !self.zero,
            5 => self.negative == self.over,
            6 => !self.zero && self.negative == self.over,
            _ => return true,
        };
        yes != (cond & 1 == 1)
    }

    /// Reads an instruction the first time that it's met.
    #[cold]
    #[inline(never)]
    pub(crate) fn learn(&mut self, slot: usize, at: u32) -> Op {
        let half = |k: usize| self.flash[2 * k] as u32 | (self.flash[2 * k + 1] as u32) << 8;
        let next = if slot + 1 < self.ops.len() { half(slot + 1) } else { 0 };
        let op = decode(half(slot), next, at);
        self.ops[slot] = op;
        if op.kind == Kind::It {
            // The conditions go with the next one to four instructions.
            let (first, mut mask) = (op.imm >> 4, op.imm & 15);
            let mut cond = first;
            let mut k = slot + 1;
            while mask & 15 != 0 && k < self.ops.len() {
                let after = if k + 1 < self.ops.len() { half(k + 1) } else { 0 };
                let mut one = decode(half(k), after, FLASH + 2 * k as u32);
                one.cond = cond as u8;
                if one.size == 2 && one.d != NONE && keeps(one.kind) {
                    one.flags = false;
                }
                self.ops[k] = one;
                k += one.size as usize / 2;
                cond = first & 14 | mask >> 3 & 1;
                mask = mask << 1 & 15;
            }
        }
        op
    }

    fn operand(&mut self, op: &Op) -> (u32, bool) {
        let value = self.r[op.m as usize];
        if op.by == 0 && op.shift == 0 {
            return (value, self.carry);
        }
        turn(value, op.shift, op.by as u32, self.carry)
    }

    #[inline]
    pub(crate) fn sum(&mut self, a: u32, b: u32, carry: bool, flags: bool) -> u32 {
        let wide = a as u64 + b as u64 + carry as u64;
        let word = wide as u32;
        if flags {
            self.negative = word >> 31 == 1;
            self.zero = word == 0;
            self.carry = wide >> 32 != 0;
            self.over = (a ^ word) & (b ^ word) & 0x8000_0000 != 0;
        }
        word
    }

    /// The result of an operation on bits, with its flags.
    fn bits(&mut self, op: &Op, word: u32, carry: bool) {
        if op.flags {
            self.negative = word >> 31 == 1;
            self.zero = word == 0;
            self.carry = carry;
        }
        self.set(op.d, word);
    }

    fn set(&mut self, d: u8, word: u32) {
        if d < 15 {
            self.r[d as usize] = word;
        } else if d == 15 {
            self.jump(word);
        }
    }

    fn jump(&mut self, to: u32) {
        if to >= 0xFFFF_FFE0 && !self.active.is_empty() {
            self.leave(to);
            return;
        }
        self.r[PC] = to & !1;
        self.spend(3);
        self.line = 0;
    }

    /// The carry that a constant gives: its top bit if it was turned.
    fn constant(&self, op: &Op) -> bool {
        if op.by == 1 { op.imm >> 31 == 1 } else { self.carry }
    }

    /// Lets so many cycles go by. Their count takes thousands of years to run over.
    #[inline]
    fn spend(&mut self, cycles: u64) {
        self.cycle = self.cycle.wrapping_add(cycles);
    }

    /// Takes instructions until the limit.
    fn steps(&mut self) {
        while self.cycle < self.limit {
            let left = self.native && self.fly();
            if self.cycle < self.limit && !left && self.dash() {
                continue;
            }
            if self.cycle < self.limit {
                self.began = self.cycle;
                if self.taken.is_some() {
                    self.count((self.r[PC].wrapping_sub(FLASH) >> 1) as usize);
                }
                self.one();
            }
        }
    }

    #[cold]
    pub(crate) fn count(&self, place: usize) {
        if let Some(taken) = &self.taken {
            if let Some(count) = taken.get(place) {
                count.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Takes one instruction, whatever it is.
    fn one(&mut self) {
        let at = self.r[PC];
        let slot = (at.wrapping_sub(FLASH) >> 1) as usize;
        if slot >= self.ops.len() {
            self.crash(String::from("it ran off the end of the program"));
            return;
        }
        let line = at >> 3;
        if line != self.line {
            self.line = line;
            self.spend(self.clocks.waits() as u64);
        }
        let mut op = self.ops[slot];
        if op.kind == Kind::Fresh {
            op = self.learn(slot, at);
        }
        let next = at.wrapping_add(op.size as u32);
        self.r[PC] = next;
        self.spend(1);
        self.instructions = self.instructions.wrapping_add(1);
        if op.cond != 14 && !self.passes(op.cond) {
            return;
        }
        let (n, imm) = (op.n as usize & 15, op.imm);
        match op.kind {
            Kind::MovR => {
                let (word, carry) = if op.m == 15 { (at + 4, self.carry) } else { self.operand(&op) };
                self.bits(&op, word, carry);
            }
            Kind::MovI => {
                let carry = self.constant(&op);
                self.bits(&op, imm, carry);
            }
            Kind::AddI => {
                let word = self.sum(self.r[n], imm, false, op.flags);
                self.set(op.d, word);
            }
            Kind::AddR => {
                let (b, _) = if op.m == 15 { (at + 4, false) } else { self.operand(&op) };
                let a = if n == 15 { at + 4 } else { self.r[n] };
                let word = self.sum(a, b, false, op.flags);
                self.set(op.d, word);
            }
            Kind::SubI => {
                let word = self.sum(self.r[n], !imm, true, op.flags);
                self.set(op.d, word);
            }
            Kind::SubR => {
                let (b, _) = self.operand(&op);
                let word = self.sum(self.r[n], !b, true, op.flags);
                self.set(op.d, word);
            }
            Kind::RsbI => {
                let word = self.sum(!self.r[n], imm, true, op.flags);
                self.set(op.d, word);
            }
            Kind::RsbR => {
                let (b, _) = self.operand(&op);
                let word = self.sum(!self.r[n], b, true, op.flags);
                self.set(op.d, word);
            }
            Kind::AdcI => {
                let word = self.sum(self.r[n], imm, self.carry, op.flags);
                self.set(op.d, word);
            }
            Kind::AdcR => {
                let (b, _) = self.operand(&op);
                let word = self.sum(self.r[n], b, self.carry, op.flags);
                self.set(op.d, word);
            }
            Kind::SbcI => {
                let word = self.sum(self.r[n], !imm, self.carry, op.flags);
                self.set(op.d, word);
            }
            Kind::SbcR => {
                let (b, _) = self.operand(&op);
                let word = self.sum(self.r[n], !b, self.carry, op.flags);
                self.set(op.d, word);
            }
            Kind::AndI => {
                let carry = self.constant(&op);
                self.bits(&op, self.r[n] & imm, carry);
            }
            Kind::AndR => {
                let (b, carry) = self.operand(&op);
                self.bits(&op, self.r[n] & b, carry);
            }
            Kind::BicI => {
                let carry = self.constant(&op);
                self.bits(&op, self.r[n] & !imm, carry);
            }
            Kind::BicR => {
                let (b, carry) = self.operand(&op);
                self.bits(&op, self.r[n] & !b, carry);
            }
            Kind::OrrI => {
                let carry = self.constant(&op);
                self.bits(&op, self.r[n] | imm, carry);
            }
            Kind::OrrR => {
                let (b, carry) = self.operand(&op);
                self.bits(&op, self.r[n] | b, carry);
            }
            Kind::OrnI => {
                let carry = self.constant(&op);
                self.bits(&op, self.r[n] | !imm, carry);
            }
            Kind::OrnR => {
                let (b, carry) = self.operand(&op);
                self.bits(&op, self.r[n] | !b, carry);
            }
            Kind::EorI => {
                let carry = self.constant(&op);
                self.bits(&op, self.r[n] ^ imm, carry);
            }
            Kind::EorR => {
                let (b, carry) = self.operand(&op);
                self.bits(&op, self.r[n] ^ b, carry);
            }
            Kind::MvnI => {
                let carry = self.constant(&op);
                self.bits(&op, !imm, carry);
            }
            Kind::MvnR => {
                let (b, carry) = self.operand(&op);
                self.bits(&op, !b, carry);
            }
            Kind::MovT => {
                let d = op.d as usize & 15;
                self.r[d] = self.r[d] & 0xFFFF | imm << 16;
            }
            Kind::Turn => {
                let by = self.r[op.m as usize] & 255;
                let (word, carry) = turn(self.r[n], op.shift, by, self.carry);
                self.bits(&op, word, carry);
            }
            Kind::Mul => {
                let word = self.r[n].wrapping_mul(self.r[op.m as usize]);
                if op.flags {
                    self.negative = word >> 31 == 1;
                    self.zero = word == 0;
                }
                self.set(op.d, word);
            }
            Kind::Mla => {
                self.spend(1);
                let word = self.r[n].wrapping_mul(self.r[op.m as usize]).wrapping_add(self.r[op.a as usize]);
                self.set(op.d, word);
            }
            Kind::Mls => {
                self.spend(1);
                let word = self.r[op.a as usize].wrapping_sub(self.r[n].wrapping_mul(self.r[op.m as usize]));
                self.set(op.d, word);
            }
            Kind::Umull | Kind::Umlal | Kind::Umaal => {
                let mut wide = self.r[n] as u64 * self.r[op.m as usize] as u64;
                let (low, high) = (op.a as usize & 15, op.d as usize & 15);
                if op.kind == Kind::Umlal {
                    wide = wide.wrapping_add((self.r[high] as u64) << 32 | self.r[low] as u64);
                } else if op.kind == Kind::Umaal {
                    wide = wide.wrapping_add(self.r[high] as u64).wrapping_add(self.r[low] as u64);
                }
                self.r[low] = wide as u32;
                self.r[high] = (wide >> 32) as u32;
            }
            Kind::Smull | Kind::Smlal => {
                let mut wide = (self.r[n] as i32 as i64).wrapping_mul(self.r[op.m as usize] as i32 as i64) as u64;
                let (low, high) = (op.a as usize & 15, op.d as usize & 15);
                if op.kind == Kind::Smlal {
                    wide = wide.wrapping_add((self.r[high] as u64) << 32 | self.r[low] as u64);
                }
                self.r[low] = wide as u32;
                self.r[high] = (wide >> 32) as u32;
            }
            Kind::Udiv => {
                self.spend(11);
                let by = self.r[op.m as usize];
                let word = if by == 0 { 0 } else { self.r[n] / by };
                self.set(op.d, word);
            }
            Kind::Sdiv => {
                self.spend(11);
                let by = self.r[op.m as usize] as i32;
                let word = if by == 0 { 0 } else { (self.r[n] as i32).wrapping_div(by) as u32 };
                self.set(op.d, word);
            }
            Kind::SmlaHalf => {
                let half = |word: u32, high: bool| (if high { word >> 16 } else { word & 0xFFFF }) as u16 as i16 as i32;
                let made = half(self.r[n], op.by & 2 != 0).wrapping_mul(half(self.r[op.m as usize], op.by & 1 != 0)) as u32;
                let word = if op.a == NONE { made } else { made.wrapping_add(self.r[op.a as usize]) };
                self.set(op.d, word);
            }
            Kind::Smmla => {
                let mut wide = (self.r[n] as i32 as i64).wrapping_mul(self.r[op.m as usize] as i32 as i64) as u64;
                if op.a != NONE {
                    wide = wide.wrapping_add((self.r[op.a as usize] as u64) << 32);
                }
                if op.by == 1 {
                    wide = wide.wrapping_add(0x8000_0000);
                }
                self.set(op.d, (wide >> 32) as u32);
            }
            Kind::Ubfx => {
                let word = self.r[n] >> op.by;
                let word = if imm < 32 { word & ((1 << imm) - 1) } else { word };
                self.set(op.d, word);
            }
            Kind::Sbfx => {
                let up = 32 - op.by as u32 - imm;
                let word = ((self.r[n] << up) as i32 >> (32 - imm)) as u32;
                self.set(op.d, word);
            }
            Kind::Bfi => {
                let mask = (if imm < 32 { (1u32 << imm) - 1 } else { 0xFFFF_FFFF }) << op.by;
                let from = if op.n == NONE { 0 } else { self.r[n] << op.by };
                let d = op.d as usize & 15;
                self.r[d] = self.r[d] & !mask | from & mask;
            }
            Kind::Ssat => {
                let value = turn(self.r[n], op.shift, op.by as u32, false).0 as i32 as i64;
                let top = (1i64 << (imm - 1)) - 1;
                let word = if value > top { top } else if value < -top - 1 { -top - 1 } else { value };
                self.set(op.d, word as u32);
            }
            Kind::Usat => {
                let value = turn(self.r[n], op.shift, op.by as u32, false).0 as i32 as i64;
                let top = (1i64 << imm) - 1;
                let word = if value > top { top } else if value < 0 { 0 } else { value };
                self.set(op.d, word as u32);
            }
            Kind::Sxtb | Kind::Sxth | Kind::Uxtb | Kind::Uxth => {
                let value = self.r[op.m as usize].rotate_right(op.by as u32);
                let word = match op.kind {
                    Kind::Sxtb => value as u8 as i8 as i32 as u32,
                    Kind::Sxth => value as u16 as i16 as i32 as u32,
                    Kind::Uxtb => value & 255,
                    _ => value & 0xFFFF,
                };
                let word = if op.n == NONE { word } else { word.wrapping_add(self.r[n]) };
                self.set(op.d, word);
            }
            Kind::Rev => self.set(op.d, self.r[op.m as usize].swap_bytes()),
            Kind::Rev16 => self.set(op.d, self.r[op.m as usize].swap_bytes().rotate_right(16)),
            Kind::Revsh => {
                let word = (self.r[op.m as usize] as u16).swap_bytes() as i16 as i32 as u32;
                self.set(op.d, word);
            }
            Kind::Rbit => self.set(op.d, self.r[op.m as usize].reverse_bits()),
            Kind::Clz => self.set(op.d, self.r[op.m as usize].leading_zeros()),
            // The sum or the difference of two numbers with a sign, held at the ends of what 32 bits can tell.
            Kind::Qadd => {
                let word = (self.r[op.m as usize] as i32).saturating_add(self.r[n] as i32) as u32;
                self.set(op.d, word);
            }
            Kind::Qsub => {
                let word = (self.r[op.m as usize] as i32).saturating_sub(self.r[n] as i32) as u32;
                self.set(op.d, word);
            }
            Kind::Pkh => {
                let other = self.r[op.m as usize];
                let word = if op.flags {
                    let low = if op.by == 0 { (other as i32 >> 31) as u32 } else { (other as i32 >> op.by) as u32 };
                    self.r[n] & 0xFFFF_0000 | low & 0xFFFF
                } else {
                    self.r[n] & 0xFFFF | other << op.by & 0xFFFF_0000
                };
                self.set(op.d, word);
            }
            Kind::Ldr | Kind::Ldrb | Kind::Ldrh | Kind::Ldrsb | Kind::Ldrsh => {
                let from = self.address(&op, at);
                self.spend(1);
                let word = match op.kind {
                    Kind::Ldr => self.get(from, 4),
                    Kind::Ldrb => self.get(from, 1),
                    Kind::Ldrh => self.get(from, 2),
                    Kind::Ldrsb => self.get(from, 1) as u8 as i8 as i32 as u32,
                    _ => self.get(from, 2) as u16 as i16 as i32 as u32,
                };
                self.set(op.d, word);
                if let Some(debt) = self.ahead.asked.take() {
                    // The number goes into the register as soon as it is known, before anything else happens.
                    if op.kind == Kind::Ldr && op.d < 15 {
                        self.ahead.debt = Some(Debt { to: op.d, ..debt });
                    } else {
                        self.ahead.lost_way = true;
                    }
                    self.limit = 0;
                }
            }
            Kind::Str | Kind::Strb | Kind::Strh => {
                let value = self.r[op.d as usize & 15];
                let to = self.address(&op, at);
                self.spend(1);
                self.put(to, match op.kind { Kind::Str => 4, Kind::Strb => 1, _ => 2 }, value);
            }
            Kind::Ldrd => {
                let from = self.address(&op, at);
                self.spend(2);
                let one = self.get(from, 4);
                let two = self.get(from.wrapping_add(4), 4);
                self.set(op.d, one);
                self.set(op.a, two);
            }
            Kind::Strd => {
                let (one, two) = (self.r[op.d as usize & 15], self.r[op.a as usize & 15]);
                let to = self.address(&op, at);
                self.spend(2);
                self.put(to, 4, one);
                self.put(to.wrapping_add(4), 4, two);
            }
            Kind::Ldm => {
                let size = imm.count_ones() * 4;
                self.spend(size as u64 / 4);
                let start = self.r[n];
                let mut from = if op.by == 1 { start.wrapping_sub(size) } else { start };
                let end = if op.by == 1 { from } else { start.wrapping_add(size) };
                if op.flags {
                    self.r[n] = end;
                }
                let mut to = None;
                let mut left = imm & 0xFFFF;
                while left != 0 {
                    let k = left.trailing_zeros() as usize & 15;
                    left &= left - 1;
                    let word = self.get(from, 4);
                    from = from.wrapping_add(4);
                    if k == 15 {
                        to = Some(word);
                    } else {
                        self.r[k] = word;
                    }
                }
                if let Some(word) = to {
                    self.jump(word);
                }
            }
            Kind::Stm => {
                let size = imm.count_ones() * 4;
                self.spend(size as u64 / 4);
                let start = self.r[n];
                let mut to = if op.by == 1 { start.wrapping_sub(size) } else { start };
                let end = if op.by == 1 { to } else { start.wrapping_add(size) };
                let mut left = imm & 0xFFFF;
                while left != 0 {
                    let k = left.trailing_zeros() as usize & 15;
                    left &= left - 1;
                    let word = self.r[k];
                    self.put(to, 4, word);
                    to = to.wrapping_add(4);
                }
                if op.flags {
                    self.r[n] = end;
                }
                if n == SP {
                    self.low();
                }
            }
            Kind::Ldrex => {
                self.spend(1);
                let word = self.get(self.r[n].wrapping_add(imm), op.by as u32);
                self.set(op.d, word);
            }
            Kind::Strex => {
                self.spend(1);
                self.put(self.r[n].wrapping_add(imm), op.by as u32, self.r[op.d as usize & 15]);
                self.set(op.a, 0);
            }
            Kind::B => {
                self.r[PC] = imm;
                self.spend(3);
                self.line = 0;
            }
            Kind::Bl => {
                self.r[LR] = next | 1;
                self.r[PC] = imm;
                self.spend(3);
                self.line = 0;
            }
            Kind::Blx => {
                let to = self.r[op.m as usize];
                self.r[LR] = next | 1;
                self.jump(to);
            }
            Kind::Bx => self.jump(self.r[op.m as usize]),
            Kind::Cbz | Kind::Cbnz => {
                if (self.r[n] == 0) == (op.kind == Kind::Cbz) {
                    self.r[PC] = imm;
                    self.spend(3);
                    self.line = 0;
                }
            }
            Kind::Tbb | Kind::Tbh => {
                self.spend(2);
                let base = if n == 15 { at + 4 } else { self.r[n] };
                let step = self.r[op.m as usize];
                let far = if op.kind == Kind::Tbb { self.get(base.wrapping_add(step), 1) } else { self.get(base.wrapping_add(2 * step), 2) };
                self.r[PC] = (at + 4).wrapping_add(2 * far);
                self.spend(3);
                self.line = 0;
            }
            Kind::It | Kind::Nop => {}
            Kind::Wfi => {
                if self.next().is_none() {
                    self.sleeping = true;
                    self.limit = 0;
                }
            }
            Kind::Cps => {
                if op.by & 2 != 0 {
                    self.masked = imm == 1;
                }
                self.look();
            }
            Kind::Mrs => {
                let word = match imm {
                    0..=3 => (self.negative as u32) << 31 | (self.zero as u32) << 30 | (self.carry as u32) << 29 | (self.over as u32) << 28 | self.running(),
                    5 => self.running(),
                    8 => if self.on_process { self.main_sp } else { self.r[SP] },
                    9 => if self.on_process { self.r[SP] } else { self.other_sp },
                    16 => self.masked as u32,
                    17 | 18 => self.base,
                    20 => (self.on_process as u32) << 1,
                    _ => {
                        self.lose(format!("the program reads the special register {}, which this model doesn't know", imm));
                        0
                    }
                };
                self.spend(1);
                self.set(op.d, word);
            }
            Kind::Msr => {
                let word = self.r[n];
                match imm {
                    0..=3 => self.flags(word),
                    8 => if self.on_process { self.main_sp = word } else { self.r[SP] = word },
                    9 => if self.on_process { self.r[SP] = word } else { self.other_sp = word },
                    16 => self.masked = word & 1 == 1,
                    17 => self.base = word & 0xF0,
                    20 => {
                        if self.active.is_empty() && (word & 2 != 0) != self.on_process {
                            if self.on_process {
                                self.other_sp = self.r[SP];
                                self.r[SP] = self.main_sp;
                            } else {
                                self.main_sp = self.r[SP];
                                self.r[SP] = self.other_sp;
                            }
                            self.on_process = !self.on_process;
                        }
                    }
                    _ => self.lose(format!("the program writes the special register {}, which this model doesn't know", imm)),
                }
                self.spend(1);
                self.look();
            }
            Kind::Svc => self.enter(CALL),
            Kind::Trap => {
                self.r[PC] = at;
                self.crash(String::from("the program gave up there"));
            }
            Kind::Fresh | Kind::Unknown => {
                self.r[PC] = at;
                let word = self.peek(at);
                self.lose(format!("the instruction {:04x} {:04x} at {:#010x} isn't one that this model knows", word & 0xFFFF, word >> 16, at));
            }
        }
    }

    /// The address of a load or a store, and what it leaves in the register that it came from.
    fn address(&mut self, op: &Op, at: u32) -> u32 {
        let base = if op.n == 15 { (at + 4) & !3 } else { self.r[op.n as usize & 15] };
        match op.shift {
            INDEXED => base.wrapping_add(self.r[op.m as usize] << op.by),
            BEFORE => {
                let to = base.wrapping_add(op.imm);
                self.r[op.n as usize & 15] = to;
                to
            }
            AFTER => {
                self.r[op.n as usize & 15] = base.wrapping_add(op.imm);
                base
            }
            _ => base.wrapping_add(op.imm),
        }
    }
}

/// Whether a short instruction of this kind leaves the flags alone inside a condition.
fn keeps(kind: Kind) -> bool {
    match kind {
        Kind::AndR | Kind::EorR | Kind::Turn | Kind::AdcR | Kind::SbcR | Kind::RsbI | Kind::OrrR | Kind::Mul | Kind::BicR
        | Kind::MvnR | Kind::MovR | Kind::MovI | Kind::AddR | Kind::SubR | Kind::AddI | Kind::SubI => true,
        _ => false,
    }
}

/// Shifts a word, and gives the last bit that left it.
fn turn(value: u32, shift: u8, by: u32, carry: bool) -> (u32, bool) {
    if shift == 4 {
        return (value >> 1 | (carry as u32) << 31, value & 1 == 1);
    }
    if by == 0 {
        return (value, carry);
    }
    match shift {
        0 => {
            if by < 32 {
                (value << by, value >> (32 - by) & 1 == 1)
            } else {
                (0, by == 32 && value & 1 == 1)
            }
        }
        1 => {
            if by < 32 {
                (value >> by, value >> (by - 1) & 1 == 1)
            } else {
                (0, by == 32 && value >> 31 == 1)
            }
        }
        2 => {
            if by < 32 {
                ((value as i32 >> by) as u32, value >> (by - 1) & 1 == 1)
            } else {
                // The sign is all that is left, and it is also the last bit that left.
                ((value as i32 >> 31) as u32, value >> 31 == 1)
            }
        }
        _ => {
            let word = value.rotate_right(by & 31);
            (word, word >> 31 == 1)
        }
    }
}
