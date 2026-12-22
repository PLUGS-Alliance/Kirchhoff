//! The processor: takes one instruction after the other, and turns aside for exceptions.
//!
//! The clocks of each instruction are those of Arm's manual for the Cortex-M4, the highest where it gives a range, so
//! the model is never faster than the real one. Waiting for a slow flash isn't in them yet: see the README.

use crate::decode::{decode, is_long, signed, Kind, Op, AFTER, ALWAYS, ANYWHERE, BEFORE, INDEXED, NONE, NOWHERE, OUTSIDE};
use crate::mpu::{Access, Flaw, Right};
use crate::nvic::{self, BUS, CALL, HARD, MEMORY, USAGE};
use crate::Chip;

const SP: usize = 13;
const LR: usize = 14;
const PC: usize = 15;

/// Clocks to turn aside, to come back, and to fill the pipeline after a jump.
const ENTRY: u32 = 12;
const RETURN: u32 = 10;
const REFILL: u32 = 3;

/// Why an instruction could not be carried out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trap {
    Undefined,
    NoCoprocessor,
    /// The program jumped to an even address, which would mean instructions that this processor doesn't have.
    BadState,
    BadReturn(u32),
    Unaligned,
    DividedByZero,
    /// Nothing answers at this address.
    Bus(u32),
    /// The protection unit refuses the access at this address.
    Refused(u32),
    /// Nothing answers where the next instruction should be.
    Fetch,
    /// The next instruction is where none may run.
    FetchRefused,
    Call,
    Break,
    /// The model can't go on. The reason is in `Chip::halt`.
    Halted,
}

type Done = Result<(), Trap>;

fn shifted(value: u32, shift: u8, by: u32, carry: bool) -> (u32, bool) {
    if by == 0 {
        return (value, carry);
    }
    match shift {
        0 => match by {
            1..=31 => (value << by, value >> (32 - by) & 1 == 1),
            32 => (0, value & 1 == 1),
            _ => (0, false),
        },
        1 => match by {
            1..=31 => (value >> by, value >> (by - 1) & 1 == 1),
            32 => (0, value >> 31 == 1),
            _ => (0, false),
        },
        2 => {
            if by < 32 {
                ((value as i32 >> by) as u32, value >> (by - 1) & 1 == 1)
            } else {
                ((value as i32 >> 31) as u32, value >> 31 == 1)
            }
        }
        3 => {
            let turned = value.rotate_right(by & 31);
            (turned, turned >> 31 == 1)
        }
        _ => ((carry as u32) << 31 | value >> 1, value & 1 == 1),
    }
}

/// The sum, its carry, and whether it is wrong as a signed number.
fn sum(a: u32, b: u32, carry: bool) -> (u32, bool, bool) {
    let wide = a as u64 + b as u64 + carry as u64;
    let result = wide as u32;
    (result, wide >> 32 == 1, (a ^ result) & (b ^ result) & 0x8000_0000 != 0)
}

/// The nearest number that fits in so many bits with a sign, and whether it had to move.
fn fit(value: i64, bits: u32) -> (u32, bool) {
    let top = (1i64 << (bits - 1)) - 1;
    let near = value.clamp(-top - 1, top);
    (near as u32, near != value)
}

fn fit_unsigned(value: i64, bits: u32) -> (u32, bool) {
    let near = value.clamp(0, (1i64 << bits) - 1);
    (near as u32, near != value)
}

/// The low or the high half of a register, with its sign.
fn half(value: u32, high: bool) -> i64 {
    (if high { value >> 16 } else { value & 0xFFFF }) as u16 as i16 as i64
}

impl Chip {
    /// One instruction, or one turn aside. Returns the clocks that it took.
    pub(crate) fn turn(&mut self) -> u32 {
        if self.nvic.due != 0 {
            self.sleeping = false;
            self.locked = false;
            let number = self.nvic.due;
            self.enter(number, self.at);
            return ENTRY;
        }
        if self.locked {
            return 1;
        }
        if self.nvic.rose {
            self.nvic.rose = false;
            // A new request counts as an event, if the program asked for that.
            self.event |= self.nvic.sleep_control & 16 != 0;
        }
        if self.sleeping {
            let wakes = if self.awaits_event { self.event } else { self.nvic.wakes() };
            if !wakes {
                return 1;
            }
            self.sleeping = false;
            self.event &= !self.awaits_event;
        }
        let at = self.at;
        self.clocks = 1;
        if let Err(trap) = self.one(at) {
            self.fail(trap, at);
        }
        self.clocks
    }

    fn one(&mut self, at: u32) -> Done {
        if !self.thumb {
            return Err(Trap::BadState);
        }
        let op = self.fetch(at)?;
        let block = self.block;
        let inside = block & 15 != 0;
        let mut cond = op.cond;
        if inside {
            cond = block >> 4;
            if op.place != ANYWHERE && (op.place == NOWHERE || block & 7 != 0) {
                return Err(self.unpredictable(at, "in an if-then block"));
            }
        }
        self.r[PC] = at.wrapping_add(4);
        self.next = at.wrapping_add(op.size as u32);
        if self.holds(cond) {
            self.execute(op, inside)?;
        }
        if self.resumed {
            // A handler ended, and the place in the block came back with the rest.
            self.resumed = false;
        } else if inside {
            self.block = if block & 7 == 0 { 0 } else { block & 0xE0 | block << 1 & 0x1F };
        }
        self.at = self.next;
        if self.calls {
            self.calls = false;
            return Err(Trap::Call);
        }
        Ok(())
    }

    fn unpredictable(&mut self, at: u32, why: &str) -> Trap {
        let (h, k) = (self.peek(at, 2).unwrap_or(0), self.peek(at.wrapping_add(2), 2).unwrap_or(0));
        self.stop(format!("the instruction {:04x} {:04x} at {:#010x} is unpredictable {}", h, k, at, why));
        Trap::Halted
    }

    fn fetch(&mut self, at: u32) -> Result<Op, Trap> {
        self.may_run(at)?;
        let slot = (at >> 1 & 4095) as usize;
        let (tag, op) = self.known[slot];
        if tag == at | 1 {
            if op.size == 4 {
                self.may_run(at.wrapping_add(2))?;
            }
            return Ok(op);
        }
        let h = self.halfword(at)?;
        let k = if is_long(h) {
            self.may_run(at.wrapping_add(2))?;
            self.halfword(at.wrapping_add(2))?
        } else {
            0
        };
        let mut op = decode(h, k);
        if let Some((from, to)) = self.planted {
            if op.kind == from {
                op.kind = to;
            }
        }
        self.known[slot] = (at | 1, op);
        Ok(op)
    }

    /// Whether an instruction may run from here at all.
    fn may_run(&self, at: u32) -> Done {
        let refused = match self.right(at, Access::Fetch, self.privileged()) {
            // The architecture's own map: nothing runs from the parts' addresses or from the processor's own.
            Right::Map => at >> 29 == 2 || at >> 29 >= 5,
            Right::Refused => true,
            _ => at >> 29 == 7,
        };
        if refused { Err(Trap::FetchRefused) } else { Ok(()) }
    }

    fn halfword(&mut self, at: u32) -> Result<u32, Trap> {
        if let Some(half) = self.code(at) {
            return Ok(half);
        }
        if at >> 29 == 2 {
            self.stop(format!("an instruction from {:#010x}, among the parts", at));
            return Err(Trap::Halted);
        }
        Err(Trap::Fetch)
    }

    fn holds(&self, cond: u8) -> bool {
        let holds = match cond >> 1 {
            0 => self.z,
            1 => self.c,
            2 => self.n,
            3 => self.v,
            4 => self.c && !self.z,
            5 => self.n == self.v,
            6 => self.n == self.v && !self.z,
            _ => return true,
        };
        holds != (cond & 1 == 1)
    }

    fn put(&mut self, d: u8, value: u32) {
        match d as usize {
            SP => self.r[SP] = value & !3,
            PC => self.jump(value | 1),
            d if d < 15 => self.r[d] = value,
            _ => {}
        }
    }

    /// Goes on at an address whose lowest bit says which instructions are there.
    fn jump(&mut self, to: u32) {
        self.thumb = to & 1 == 1;
        self.next = to & !1;
        self.clocks += REFILL;
    }

    /// A jump that may also be the end of a handler.
    fn leave(&mut self, to: u32) -> Done {
        if self.running != 0 && to >> 28 == 15 {
            return self.come_back(to);
        }
        self.jump(to);
        Ok(())
    }

    fn privileged(&self) -> bool {
        self.running != 0 || !self.unprivileged
    }

    fn signs(&mut self, value: u32) {
        self.n = value >> 31 == 1;
        self.z = value == 0;
    }

    /// Writes a result and, if it should, its sign and whether it is 0.
    fn result(&mut self, op: Op, sets: bool, value: u32) {
        if sets {
            self.signs(value);
        }
        self.put(op.d, value);
    }

    fn logic(&mut self, op: Op, sets: bool, value: u32, carry: bool) {
        if sets {
            self.c = carry;
        }
        self.result(op, sets, value);
    }

    fn add(&mut self, op: Op, sets: bool, a: u32, b: u32, carry: bool) {
        let (value, c, v) = sum(a, b, carry);
        if sets {
            self.c = c;
            self.v = v;
        }
        self.result(op, sets, value);
    }

    fn execute(&mut self, op: Op, inside: bool) -> Done {
        let sets = op.flags == ALWAYS || op.flags == OUTSIDE && !inside;
        let r = |k: u8| if k < 16 { self.r[k as usize] } else { 0 };
        let (n, m, a) = (r(op.n), r(op.m), r(op.a));
        let old = self.c;
        // The second operand: a constant that was turned leaves its top bit in the carry.
        let turned = if op.by != 0 { op.imm >> 31 == 1 } else { old };
        match op.kind {
            Kind::AndI => self.logic(op, sets, n & op.imm, turned),
            Kind::BicI => self.logic(op, sets, n & !op.imm, turned),
            Kind::OrrI => self.logic(op, sets, n | op.imm, turned),
            Kind::OrnI => self.logic(op, sets, n | !op.imm, turned),
            Kind::EorI => self.logic(op, sets, n ^ op.imm, turned),
            Kind::MovI => self.logic(op, sets, op.imm, turned),
            Kind::MvnI => self.logic(op, sets, !op.imm, turned),
            Kind::AddI => self.add(op, sets, n, op.imm, false),
            Kind::AdcI => self.add(op, sets, n, op.imm, old),
            Kind::SbcI => self.add(op, sets, n, !op.imm, old),
            Kind::SubI => self.add(op, sets, n, !op.imm, true),
            Kind::RsbI => self.add(op, sets, !n, op.imm, true),
            Kind::AndR | Kind::BicR | Kind::OrrR | Kind::OrnR | Kind::EorR | Kind::MovR | Kind::MvnR => {
                let (b, carry) = shifted(m, op.shift, op.by as u32, old);
                let value = match op.kind {
                    Kind::AndR => n & b,
                    Kind::BicR => n & !b,
                    Kind::OrrR => n | b,
                    Kind::OrnR => n | !b,
                    Kind::EorR => n ^ b,
                    Kind::MovR => b,
                    _ => !b,
                };
                self.logic(op, sets, value, carry);
            }
            Kind::AddR | Kind::AdcR | Kind::SbcR | Kind::SubR | Kind::RsbR => {
                let (b, _) = shifted(m, op.shift, op.by as u32, old);
                match op.kind {
                    Kind::AddR => self.add(op, sets, n, b, false),
                    Kind::AdcR => self.add(op, sets, n, b, old),
                    Kind::SbcR => self.add(op, sets, n, !b, old),
                    Kind::SubR => self.add(op, sets, n, !b, true),
                    _ => self.add(op, sets, !n, b, true),
                }
            }
            Kind::MovT => self.put(op.d, self.r[op.d as usize & 15] & 0xFFFF | op.imm << 16),
            Kind::Adr => self.put(op.d, (self.r[PC] & !3).wrapping_add(op.imm)),
            Kind::Turn => {
                let (value, carry) = shifted(n, op.shift, m & 255, old);
                self.logic(op, sets, value, carry);
            }
            Kind::Pkh => {
                let (b, _) = shifted(m, op.shift, op.by as u32, old);
                self.put(op.d, if op.imm == 1 { n & 0xFFFF_0000 | b & 0xFFFF } else { b & 0xFFFF_0000 | n & 0xFFFF });
            }
            Kind::Ubfx => self.put(op.d, (n >> op.by) & (u32::MAX >> (32 - op.imm))),
            Kind::Sbfx => self.put(op.d, signed(n >> op.by, op.imm)),
            Kind::Bfi => {
                let mask = (u32::MAX >> (32 - op.imm)) << op.by;
                self.put(op.d, self.r[op.d as usize & 15] & !mask | n << op.by & mask);
            }
            Kind::Ssat | Kind::Usat => {
                let value = shifted(n, op.shift, op.by as u32, old).0 as i32 as i64;
                let near = if op.kind == Kind::Ssat { fit(value, op.imm) } else { fit_unsigned(value, op.imm) };
                self.saturated(op, near);
            }
            Kind::Ssat16 | Kind::Usat16 => {
                let near = |high| {
                    let value = half(n, high);
                    if op.kind == Kind::Ssat16 { fit(value, op.imm) } else { fit_unsigned(value, op.imm) }
                };
                let (low, high) = (near(false), near(true));
                self.saturated(op, (low.0 & 0xFFFF | high.0 << 16, low.1 || high.1));
            }
            Kind::Sxtb | Kind::Sxth | Kind::Uxtb | Kind::Uxth => {
                let b = m.rotate_right(op.by as u32);
                let value = match op.kind {
                    Kind::Sxtb => signed(b & 255, 8),
                    Kind::Sxth => signed(b & 0xFFFF, 16),
                    Kind::Uxtb => b & 255,
                    _ => b & 0xFFFF,
                };
                self.put(op.d, n.wrapping_add(value));
            }
            Kind::Sxtb16 | Kind::Uxtb16 => {
                let b = m.rotate_right(op.by as u32);
                let (mut low, mut high) = (b & 255, b >> 16 & 255);
                if op.kind == Kind::Sxtb16 {
                    low = signed(low, 8);
                    high = signed(high, 8);
                }
                self.put(op.d, n.wrapping_add(low) & 0xFFFF | (n >> 16).wrapping_add(high) << 16);
            }
            Kind::Rev => self.put(op.d, m.swap_bytes()),
            Kind::Rev16 => self.put(op.d, m.swap_bytes().rotate_right(16)),
            Kind::Revsh => self.put(op.d, signed(m.swap_bytes() >> 16, 16)),
            Kind::Rbit => self.put(op.d, m.reverse_bits()),
            Kind::Clz => self.put(op.d, m.leading_zeros()),
            Kind::Qadd | Kind::Qsub | Kind::Qdadd | Kind::Qdsub => {
                let (mut b, mut moved) = (n as i32 as i64, false);
                if op.kind == Kind::Qdadd || op.kind == Kind::Qdsub {
                    let twice = fit(2 * b, 32);
                    b = twice.0 as i32 as i64;
                    moved = twice.1;
                }
                let first = m as i32 as i64;
                let add = op.kind == Kind::Qadd || op.kind == Kind::Qdadd;
                let near = fit(if add { first + b } else { first - b }, 32);
                self.saturated(op, (near.0, near.1 || moved));
            }
            Kind::Sel => {
                let mut mask = 0;
                for lane in 0..4 {
                    if self.lanes >> lane & 1 == 1 {
                        mask |= 255 << (8 * lane);
                    }
                }
                self.put(op.d, n & mask | m & !mask);
            }
            Kind::Lanes => self.in_lanes(op, n, m),
            Kind::Mul => {
                let value = n.wrapping_mul(m);
                self.result(op, sets, value);
            }
            Kind::Mla => self.put(op.d, n.wrapping_mul(m).wrapping_add(a)),
            Kind::Mls => self.put(op.d, a.wrapping_sub(n.wrapping_mul(m))),
            Kind::Usada => {
                let mut value = a;
                for lane in 0..4 {
                    value = value.wrapping_add((n >> (8 * lane) & 255).abs_diff(m >> (8 * lane) & 255));
                }
                self.put(op.d, value);
            }
            Kind::SmlaHalf => self.accumulated(op, a, half(n, op.by & 2 != 0) * half(m, op.by & 1 != 0)),
            Kind::SmlaWide => self.accumulated(op, a, (n as i32 as i64 * half(m, op.by & 1 != 0)) >> 16),
            Kind::SmlaDual | Kind::SmlsDual => self.accumulated(op, a, dual(n, m, op.by & 1 != 0, op.kind == Kind::SmlsDual)),
            Kind::Smmla | Kind::Smmls => {
                let product = n as i32 as i64 * m as i32 as i64;
                let base = (a as u64) << 32;
                let whole = if op.kind == Kind::Smmla {
                    base.wrapping_add(product as u64)
                } else {
                    base.wrapping_sub(product as u64)
                };
                let round = if op.by & 1 != 0 { 0x8000_0000 } else { 0 };
                self.put(op.d, (whole.wrapping_add(round) >> 32) as u32);
            }
            Kind::Smull => self.wide(op, (n as i32 as i64 * m as i32 as i64) as u64),
            Kind::Umull => self.wide(op, n as u64 * m as u64),
            Kind::Smlal => self.wide(op, self.both(op).wrapping_add((n as i32 as i64 * m as i32 as i64) as u64)),
            Kind::Umlal => self.wide(op, self.both(op).wrapping_add(n as u64 * m as u64)),
            Kind::Umaal => self.wide(op, n as u64 * m as u64 + a as u64 + self.r[op.d as usize & 15] as u64),
            Kind::SmlalHalf => {
                let product = half(n, op.by & 2 != 0) * half(m, op.by & 1 != 0);
                self.wide(op, self.both(op).wrapping_add(product as u64));
            }
            Kind::SmlalDual | Kind::SmlslDual => {
                let product = dual(n, m, op.by & 1 != 0, op.kind == Kind::SmlslDual);
                self.wide(op, self.both(op).wrapping_add(product as u64));
            }
            Kind::Sdiv | Kind::Udiv => {
                if m == 0 && self.nvic.configuration & nvic::TRAP_DIVISION != 0 {
                    return Err(Trap::DividedByZero);
                }
                self.clocks = 12;
                let value = if m == 0 {
                    0
                } else if op.kind == Kind::Udiv {
                    n / m
                } else {
                    (n as i32).wrapping_div(m as i32) as u32
                };
                self.put(op.d, value);
            }
            Kind::B => self.jump(self.r[PC].wrapping_add(op.imm) | 1),
            Kind::Bl => {
                self.r[LR] = self.next | 1;
                self.jump(self.r[PC].wrapping_add(op.imm) | 1);
            }
            Kind::Blx => {
                self.r[LR] = self.next | 1;
                self.jump(m);
            }
            Kind::Bx => self.leave(m)?,
            Kind::Cbz | Kind::Cbnz => {
                if (n == 0) == (op.kind == Kind::Cbz) {
                    self.jump(self.r[PC].wrapping_add(op.imm) | 1);
                }
            }
            Kind::Tbb | Kind::Tbh => {
                self.clocks = 2;
                let far = if op.kind == Kind::Tbb {
                    self.get(n.wrapping_add(m), 1, false)?
                } else {
                    self.get(n.wrapping_add(m << 1), 2, false)?
                };
                self.jump(self.r[PC].wrapping_add(2 * far) | 1);
            }
            Kind::It => self.block = op.imm as u8,
            Kind::Nop => {}
            Kind::Sev => self.event = true,
            Kind::Wfi => {
                self.sleeping = true;
                self.awaits_event = false;
            }
            Kind::Wfe => {
                // An event that came before lets it go on at once.
                if self.event {
                    self.event = false;
                } else {
                    self.awaits_event = true;
                    self.sleeping = true;
                }
            }
            Kind::Clrex => self.exclusive = false,
            Kind::Cps => {
                self.clocks = 2;
                if self.privileged() {
                    let on = op.imm == 1;
                    if op.by & 2 != 0 {
                        self.nvic.primask = on;
                    }
                    if op.by & 1 != 0 {
                        self.mask_faults(on);
                    }
                    self.nvic.refresh();
                }
            }
            Kind::Mrs => {
                self.clocks = 2;
                let value = self.special(op.imm);
                self.put(op.d, value);
            }
            Kind::Msr => {
                self.clocks = 2;
                self.set_special(op.imm, op.by, n);
            }
            Kind::Svc => self.calls = true,
            Kind::Bkpt => return Err(Trap::Break),
            Kind::Undefined => return Err(Trap::Undefined),
            Kind::Unpredictable => return Err(self.unpredictable(self.at, "")),
            Kind::Coprocessor => {
                let on = matches!(op.imm, 10 | 11)
                    && self.nvic.floating_point()
                    && match self.nvic.coprocessors >> 20 & 3 {
                        3 => true,
                        1 => self.privileged(),
                        _ => false,
                    };
                if !on {
                    return Err(Trap::NoCoprocessor);
                }
                self.stop(format!("a floating point instruction at {:#010x}, and this model has no such unit yet", self.at));
                return Err(Trap::Halted);
            }
            Kind::Ldr | Kind::Ldrb | Kind::Ldrh | Kind::Ldrsb | Kind::Ldrsh | Kind::Str | Kind::Strb | Kind::Strh => {
                self.one_word(op, n, m)?
            }
            Kind::Ldrd | Kind::Strd => {
                self.clocks = 3;
                let n = if op.n == 15 { n & !3 } else { n };
                let far = n.wrapping_add(op.imm);
                let at = if op.shift == AFTER { n } else { far };
                if at & 3 != 0 {
                    return Err(Trap::Unaligned);
                }
                if op.kind == Kind::Ldrd {
                    let one = self.get(at, 4, false)?;
                    let two = self.get(at.wrapping_add(4), 4, false)?;
                    self.r[op.d as usize & 15] = one;
                    self.r[op.a as usize & 15] = two;
                } else {
                    self.set(at, 4, self.r[op.d as usize & 15], false)?;
                    self.set(at.wrapping_add(4), 4, a, false)?;
                }
                if op.shift == BEFORE || op.shift == AFTER {
                    self.put(op.n, far);
                }
            }
            Kind::Ldm | Kind::Stm => self.many_words(op, n)?,
            Kind::Ldrex => {
                self.clocks = 2;
                let at = n.wrapping_add(op.imm);
                if at & (op.by as u32 - 1) != 0 {
                    return Err(Trap::Unaligned);
                }
                let value = self.get(at, op.by as u32, false)?;
                self.exclusive = true;
                self.put(op.d, value);
            }
            Kind::Strex => {
                self.clocks = 2;
                let at = n.wrapping_add(op.imm);
                if at & (op.by as u32 - 1) != 0 {
                    return Err(Trap::Unaligned);
                }
                let free = self.exclusive;
                if free {
                    self.set(at, op.by as u32, self.r[op.d as usize & 15], false)?;
                    self.exclusive = false;
                }
                self.put(op.a, !free as u32);
            }
        }
        Ok(())
    }

    fn saturated(&mut self, op: Op, (value, moved): (u32, bool)) {
        self.q |= moved;
        self.put(op.d, value);
    }

    /// Adds a product to a register. The sticky flag says that the sum didn't fit.
    fn accumulated(&mut self, op: Op, a: u32, product: i64) {
        let whole = a as i32 as i64 + product;
        self.q |= whole != whole as i32 as i64;
        self.put(op.d, whole as u32);
    }

    /// The two registers of a long result as one number.
    fn both(&self, op: Op) -> u64 {
        (self.r[op.d as usize & 15] as u64) << 32 | self.r[op.a as usize & 15] as u64
    }

    fn wide(&mut self, op: Op, value: u64) {
        self.put(op.a, value as u32);
        self.put(op.d, (value >> 32) as u32);
    }

    /// Two sums of 16 bits or four of 8, side by side.
    fn in_lanes(&mut self, op: Op, n: u32, m: u32) {
        let unsigned = op.by & 4 != 0;
        let narrow = op.shift & 3 == 0;
        let (count, bits) = if narrow { (4, 8) } else { (2, 16) };
        let lane = |value: u32, k: u32| {
            let raw = value >> (k * bits) & ((1 << bits) - 1);
            if unsigned { raw as i32 } else { signed(raw, bits) as i32 }
        };
        let crossed = op.shift & 3 == 2;
        let (mut value, mut passed) = (0, 0);
        for k in 0..count {
            // Crossed over, one lane is a sum and the other a difference.
            let less = if crossed { (k == 0) != (op.shift == 6) } else { op.shift & 4 != 0 };
            let other = lane(m, if crossed { 1 - k } else { k });
            let mut whole = if less { lane(n, k) - other } else { lane(n, k) + other };
            let through = if unsigned && !less { whole >> bits != 0 } else { whole >= 0 };
            if through {
                passed |= if narrow { 1 << k } else { 3 << (2 * k) };
            }
            match op.by & 3 {
                1 => {
                    whole = if unsigned {
                        fit_unsigned(whole as i64, bits).0 as i32
                    } else {
                        fit(whole as i64, bits).0 as i32
                    }
                }
                2 => whole >>= 1,
                _ => {}
            }
            value |= (whole as u32 & ((1 << bits) - 1)) << (k * bits);
        }
        if op.by & 3 == 0 {
            self.lanes = passed;
        }
        self.put(op.d, value);
    }

    fn one_word(&mut self, op: Op, n: u32, m: u32) -> Done {
        self.clocks = 2;
        let n = if op.n == 15 { n & !3 } else { n };
        let far = if op.shift == INDEXED { n.wrapping_add(m << op.by) } else { n.wrapping_add(op.imm) };
        let at = if op.shift == AFTER { n } else { far };
        let d = op.d as usize & 15;
        let loaded = match op.kind {
            Kind::Ldr => self.get(at, 4, op.plain)?,
            Kind::Ldrb => self.get(at, 1, op.plain)?,
            Kind::Ldrh => self.get(at, 2, op.plain)?,
            Kind::Ldrsb => signed(self.get(at, 1, op.plain)?, 8),
            Kind::Ldrsh => signed(self.get(at, 2, op.plain)?, 16),
            _ => {
                let size = match op.kind {
                    Kind::Strb => 1,
                    Kind::Strh => 2,
                    _ => 4,
                };
                self.set(at, size, self.r[d], op.plain)?;
                if op.shift == BEFORE || op.shift == AFTER {
                    self.put(op.n, far);
                }
                return Ok(());
            }
        };
        if d == PC && at & 3 != 0 {
            return Err(self.unpredictable(self.at, "with an address that isn't a multiple of 4"));
        }
        if op.shift == BEFORE || op.shift == AFTER {
            self.put(op.n, far);
        }
        if d == PC {
            return self.leave(loaded);
        }
        self.put(op.d, loaded);
        Ok(())
    }

    fn many_words(&mut self, op: Op, n: u32) -> Done {
        let count = op.imm.count_ones();
        self.clocks = 1 + count;
        // A push goes down, and its instruction has no bit that says so.
        let down = op.by == 1;
        let far = if down { n.wrapping_sub(4 * count) } else { n.wrapping_add(4 * count) };
        let mut at = if down { far } else { n };
        if at & 3 != 0 {
            return Err(Trap::Unaligned);
        }
        let mut loaded = [0; 16];
        for k in 0..16 {
            if op.imm >> k & 1 == 0 {
                continue;
            }
            if op.kind == Kind::Ldm {
                loaded[k] = self.get(at, 4, false)?;
            } else {
                self.set(at, 4, self.r[k], false)?;
            }
            at = at.wrapping_add(4);
        }
        if op.a == 1 {
            self.put(op.n, far);
        }
        if op.kind == Kind::Ldm {
            for k in 0..15 {
                if op.imm >> k & 1 == 1 {
                    self.r[k] = loaded[k];
                }
            }
            if op.imm >> 15 & 1 == 1 {
                return self.leave(loaded[PC]);
            }
        }
        Ok(())
    }

    /// Loads a number for the program. `plain` acts as if the program had no privilege.
    fn get(&mut self, at: u32, size: u32, plain: bool) -> Result<u32, Trap> {
        if at & (size - 1) != 0 && self.nvic.configuration & nvic::TRAP_UNALIGNED != 0 {
            return Err(Trap::Unaligned);
        }
        let privileged = self.privileged() && !plain;
        self.load(at, size, privileged)
    }

    fn set(&mut self, at: u32, size: u32, value: u32, plain: bool) -> Done {
        if at & (size - 1) != 0 && self.nvic.configuration & nvic::TRAP_UNALIGNED != 0 {
            return Err(Trap::Unaligned);
        }
        let privileged = self.privileged() && !plain;
        self.store(at, size, value, privileged)
    }

    /// The mask that also holds back faults can't be set from where it would do nothing.
    fn mask_faults(&mut self, on: bool) {
        if !on || self.nvic.running() > -1 {
            self.nvic.faultmask = on;
        }
    }

    pub(crate) fn flags(&self) -> u32 {
        (self.n as u32) << 31 | (self.z as u32) << 30 | (self.c as u32) << 29 | (self.v as u32) << 28
            | (self.q as u32) << 27 | (self.lanes as u32) << 16
    }

    /// The whole program status register, as an exception stores it.
    fn status(&self) -> u32 {
        let block = self.block as u32;
        self.flags() | (block & 3) << 25 | (self.thumb as u32) << 24 | (block >> 2) << 10 | self.running
    }

    fn special(&self, which: u32) -> u32 {
        let own = self.privileged();
        match which {
            0..=7 => {
                let number = if which & 1 == 1 { self.running } else { 0 };
                number | if which & 4 == 0 { self.flags() } else { 0 }
            }
            20 => (self.on_process as u32) << 1 | self.unprivileged as u32,
            _ if !own => 0,
            8 => if self.on_process { self.other } else { self.r[SP] },
            9 => if self.on_process { self.r[SP] } else { self.other },
            16 => self.nvic.primask as u32,
            17 | 18 => self.nvic.basepri(),
            _ => self.nvic.faultmask as u32,
        }
    }

    fn set_special(&mut self, which: u32, mask: u8, value: u32) {
        if which < 4 {
            if mask & 2 != 0 {
                self.n = value >> 31 & 1 == 1;
                self.z = value >> 30 & 1 == 1;
                self.c = value >> 29 & 1 == 1;
                self.v = value >> 28 & 1 == 1;
                self.q = value >> 27 & 1 == 1;
            }
            if mask & 1 != 0 {
                self.lanes = (value >> 16 & 15) as u8;
            }
            return;
        }
        if which < 8 || !self.privileged() {
            return;
        }
        match which {
            8 | 9 => {
                if (which == 9) == self.on_process {
                    self.r[SP] = value & !3;
                } else {
                    self.other = value & !3;
                }
            }
            16 => {
                self.nvic.primask = value & 1 == 1;
                self.nvic.refresh();
            }
            17 => self.nvic.set_basepri(value),
            18 => self.nvic.raise_basepri(value),
            19 => {
                self.mask_faults(value & 1 == 1);
                self.nvic.refresh();
            }
            _ => {
                if value & 4 != 0 && self.nvic.floating_point() {
                    self.stop(format!("the program at {:#010x} turns on the floating point, which isn't modelled", self.at));
                    return;
                }
                self.unprivileged = value & 1 == 1;
                if self.running == 0 {
                    self.choose_stack(value & 2 != 0);
                }
            }
        }
    }

    fn choose_stack(&mut self, process: bool) {
        if process != self.on_process {
            let kept = self.r[SP];
            self.r[SP] = self.other;
            self.other = kept;
            self.on_process = process;
        }
    }

    /// An instruction failed, or called the system. `at` is where it stands.
    fn fail(&mut self, trap: Trap, at: u32) {
        let (number, bits) = match trap {
            Trap::Halted => return,
            Trap::Undefined => (USAGE, nvic::UNDEFINED),
            Trap::NoCoprocessor => (USAGE, nvic::NO_COPROCESSOR),
            Trap::BadState => (USAGE, nvic::BAD_STATE),
            Trap::BadReturn(_) => (USAGE, nvic::BAD_RETURN),
            Trap::Unaligned => (USAGE, nvic::UNALIGNED),
            Trap::DividedByZero => (USAGE, nvic::DIVIDED_BY_ZERO),
            Trap::Bus(address) => {
                self.nvic.bus_address = address;
                (BUS, nvic::DATA_FAILED | nvic::BUS_ADDRESS_VALID)
            }
            Trap::Refused(address) => {
                self.nvic.memory_address = address;
                (MEMORY, nvic::DATA_REFUSED | nvic::MEMORY_ADDRESS_VALID)
            }
            Trap::Fetch => (BUS, nvic::FETCH_FAILED),
            Trap::FetchRefused => (MEMORY, nvic::FETCH_REFUSED),
            Trap::Call => (CALL, 0),
            Trap::Break => (HARD, 0),
        };
        self.nvic.fault |= bits;
        if trap == Trap::Break {
            self.nvic.hard_fault |= nvic::DEBUG_EVENT;
        }
        let back = if trap == Trap::Call { self.at } else { at };
        let Some(number) = self.escalate(number) else {
            self.locked = true;
            self.at = back;
            return;
        };
        self.clocks += ENTRY;
        if let Trap::BadReturn(value) = trap {
            // The handler that failed to end has left its frame where it was, so nothing is stored again.
            self.r[LR] = 0xF000_0000 | value;
            self.take(number);
        } else {
            self.enter(number, back);
        }
    }

    /// The exception that is taken for this one: itself, or a hard fault. `None` if not even that may be taken.
    fn escalate(&mut self, number: u32) -> Option<u32> {
        if number != HARD && self.nvic.may_take(number) {
            return Some(number);
        }
        if !self.nvic.may_take(HARD) {
            return None;
        }
        if number != HARD {
            self.nvic.hard_fault |= nvic::FORCED;
        }
        Some(HARD)
    }

    /// Stores what a handler may change, and starts the handler.
    pub(crate) fn enter(&mut self, number: u32, back: u32) {
        self.taken[number as usize & 255] += 1;
        let status = self.status();
        let odd = self.r[SP] >> 2 & 1 == 1 && self.nvic.configuration & nvic::ALIGN_STACK != 0;
        let mut frame = self.r[SP].wrapping_sub(32);
        if odd {
            frame &= !4;
        }
        self.r[SP] = frame;
        let words = [
            self.r[0], self.r[1], self.r[2], self.r[3], self.r[12], self.r[LR], back, status | (odd as u32) << 9,
        ];
        self.r[LR] = match (self.running != 0, self.on_process) {
            (true, _) => 0xFFFF_FFF1,
            (false, false) => 0xFFFF_FFF9,
            (false, true) => 0xFFFF_FFFD,
        };
        let mut number = number;
        // The frame is stored with the rights that the program had.
        let privileged = self.privileged() || self.nvic.protection.has(Flaw::StacksWithPrivilege);
        for (k, word) in words.iter().enumerate() {
            if let Err(trap) = self.store(frame.wrapping_add(4 * k as u32), 4, *word, privileged) {
                let (bits, fault) = match trap {
                    Trap::Halted => return,
                    Trap::Refused(_) => (nvic::STACK_REFUSED, MEMORY),
                    _ => (nvic::STACK_FAILED, BUS),
                };
                self.nvic.fault |= bits;
                number = self.late(number, fault);
                break;
            }
        }
        self.take(number);
    }

    /// A fault came while the processor was turning aside for `number`. The more urgent of the two goes first.
    fn late(&mut self, number: u32, fault: u32) -> u32 {
        let first = match self.escalate(fault) {
            Some(fault) => fault,
            None => return number,
        };
        self.nvic.pend(number);
        self.nvic.pend(first);
        if self.nvic.due == number { number } else { first }
    }

    fn take(&mut self, number: u32) {
        self.choose_stack(false);
        self.running = number;
        self.block = 0;
        self.nvic.start(number);
        self.exclusive = false;
        self.event = true;
        let slot = self.nvic.vectors.wrapping_add(4 * number);
        match self.bring(slot, 4, true) {
            Ok(to) => {
                self.thumb = to & 1 == 1;
                self.at = to & !1;
            }
            Err(_) => {
                self.nvic.hard_fault |= nvic::VECTOR_FAILED;
                if number == HARD || self.halt.is_some() || !self.nvic.may_take(HARD) {
                    self.locked = true;
                } else {
                    self.take(HARD);
                }
            }
        }
    }

    /// A handler ends: takes back what was stored, and goes on where the program was.
    fn come_back(&mut self, value: u32) -> Done {
        self.clocks = RETURN;
        if value & 0x0FFF_FFF0 != 0x0FFF_FFF0 {
            self.stop(format!("the handler at {:#010x} returns with {:#010x}, which is unpredictable", self.at, value));
            return Err(Trap::Halted);
        }
        let number = self.running;
        let nested = self.nvic.nested();
        let was_active = self.nvic.is_active(number);
        let base = nested == 1 || self.nvic.configuration & 1 != 0;
        let (process, handler) = match value & 15 {
            1 => (false, true),
            9 if base => (false, false),
            13 if base => (true, false),
            _ => {
                self.nvic.end(number);
                return Err(Trap::BadReturn(value));
            }
        };
        self.nvic.end(number);
        if number == nvic::NMI {
            self.ask_again();
        }
        if !was_active {
            return Err(Trap::BadReturn(value));
        }
        self.choose_stack(process);
        let frame = self.r[SP];
        let mut words = [0; 8];
        // The frame comes back with the rights of what it goes back to.
        let privileged = handler || !self.unprivileged || self.nvic.protection.has(Flaw::UnstacksWithPrivilege);
        for k in 0..8 {
            match self.load(frame.wrapping_add(4 * k as u32), 4, privileged) {
                Ok(word) => words[k] = word,
                Err(trap) => {
                    let (bits, fault) = match trap {
                        Trap::Halted => return Err(trap),
                        Trap::Refused(_) => (nvic::UNSTACK_REFUSED, MEMORY),
                        _ => (nvic::UNSTACK_FAILED, BUS),
                    };
                    self.nvic.fault |= bits;
                    let Some(fault) = self.escalate(fault) else {
                        self.locked = true;
                        return Ok(());
                    };
                    self.r[LR] = value;
                    self.take(fault);
                    self.next = self.at;
                    self.resumed = true;
                    return Ok(());
                }
            }
        }
        let status = words[7];
        let odd = status >> 9 & 1 == 1 && self.nvic.configuration & nvic::ALIGN_STACK != 0;
        let returned = status & 511;
        if handler == (returned == 0) {
            // It says that it returns to a handler, but the frame is the main program's, or the other way round.
            self.running = if handler { number } else { 0 };
            return Err(Trap::BadReturn(value));
        }
        self.r[0] = words[0];
        self.r[1] = words[1];
        self.r[2] = words[2];
        self.r[3] = words[3];
        self.r[12] = words[4];
        self.r[LR] = words[5];
        self.r[SP] = frame.wrapping_add(32) | (odd as u32) << 2;
        self.n = status >> 31 & 1 == 1;
        self.z = status >> 30 & 1 == 1;
        self.c = status >> 29 & 1 == 1;
        self.v = status >> 28 & 1 == 1;
        self.q = status >> 27 & 1 == 1;
        self.lanes = (status >> 16 & 15) as u8;
        self.thumb = status >> 24 & 1 == 1;
        self.block = (status >> 25 & 3 | (status >> 10 & 63) << 2) as u8;
        self.running = returned;
        self.next = words[6] & !1;
        self.exclusive = false;
        self.event = true;
        self.resumed = true;
        if !handler && self.nvic.sleep_control & 2 != 0 {
            self.awaits_event = false;
            self.sleeping = true;
        }
        Ok(())
    }
}

/// The two products of the halves of two registers, added or subtracted.
fn dual(n: u32, m: u32, crossed: bool, less: bool) -> i64 {
    let one = half(n, false) * half(m, crossed);
    let two = half(n, true) * half(m, !crossed);
    if less { one - two } else { one + two }
}
