//! Reads the processor's instructions: all of Thumb-2 that a Cortex-M4 takes, apart from the floating point unit.
//!
//! Written by hand from the public manual of the ARMv7-M architecture (Arm DDI 0403), because Arm's machine-readable
//! release covers only the A profile. Renode is the referee: see `cortexcheck/`.
//!
//! Every encoding ends in one of three ways. It is an instruction. Or the architecture says that it is undefined, and
//! then the processor takes a fault, as a real one does. Or the architecture says that it is unpredictable, and then the
//! model stops and says so, because no answer would be the right one.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// The architecture gives this encoding a fault.
    Undefined,
    /// The architecture promises nothing about this encoding.
    Unpredictable,
    /// An instruction for a coprocessor. The floating point unit is numbers 10 and 11.
    Coprocessor,
    AndI, AndR, BicI, BicR, OrrI, OrrR, OrnI, OrnR, EorI, EorR,
    AddI, AddR, AdcI, AdcR, SbcI, SbcR, SubI, SubR, RsbI, RsbR,
    MovI, MvnI, MovR, MvnR, MovT, Adr,
    Turn,
    Mul, Mla, Mls, Smull, Umull, Smlal, Umlal, Umaal, Sdiv, Udiv,
    SmlaHalf, SmlaWide, SmlaDual, SmlsDual, Smmla, Smmls, SmlalHalf, SmlalDual, SmlslDual, Usada,
    Ubfx, Sbfx, Bfi, Ssat, Usat, Ssat16, Usat16,
    Sxtb, Sxth, Uxtb, Uxth, Sxtb16, Uxtb16,
    Rev, Rev16, Revsh, Rbit, Clz, Qadd, Qsub, Qdadd, Qdsub, Pkh, Sel, Lanes,
    Ldr, Ldrb, Ldrh, Ldrsb, Ldrsh, Str, Strb, Strh, Ldrd, Strd, Ldm, Stm, Ldrex, Strex, Clrex,
    B, Bl, Blx, Bx, Cbz, Cbnz, Tbb, Tbh,
    It, Nop, Wfi, Wfe, Sev, Cps, Mrs, Msr, Svc, Bkpt,
}

/// Every kind, for a check that has to name them.
pub const KINDS: [Kind; 108] = [
    Kind::Undefined, Kind::Unpredictable, Kind::Coprocessor, Kind::AndI, Kind::AndR, Kind::BicI, Kind::BicR,
    Kind::OrrI, Kind::OrrR, Kind::OrnI, Kind::OrnR, Kind::EorI, Kind::EorR, Kind::AddI, Kind::AddR, Kind::AdcI,
    Kind::AdcR, Kind::SbcI, Kind::SbcR, Kind::SubI, Kind::SubR, Kind::RsbI, Kind::RsbR, Kind::MovI, Kind::MvnI,
    Kind::MovR, Kind::MvnR, Kind::MovT, Kind::Adr, Kind::Turn, Kind::Mul, Kind::Mla, Kind::Mls, Kind::Smull,
    Kind::Umull, Kind::Smlal, Kind::Umlal, Kind::Umaal, Kind::Sdiv, Kind::Udiv, Kind::SmlaHalf, Kind::SmlaWide,
    Kind::SmlaDual, Kind::SmlsDual, Kind::Smmla, Kind::Smmls, Kind::SmlalHalf, Kind::SmlalDual, Kind::SmlslDual,
    Kind::Usada, Kind::Ubfx, Kind::Sbfx, Kind::Bfi, Kind::Ssat, Kind::Usat, Kind::Ssat16, Kind::Usat16, Kind::Sxtb,
    Kind::Sxth, Kind::Uxtb, Kind::Uxth, Kind::Sxtb16, Kind::Uxtb16, Kind::Rev, Kind::Rev16, Kind::Revsh, Kind::Rbit,
    Kind::Clz, Kind::Qadd, Kind::Qsub, Kind::Qdadd, Kind::Qdsub, Kind::Pkh, Kind::Sel, Kind::Lanes, Kind::Ldr,
    Kind::Ldrb, Kind::Ldrh, Kind::Ldrsb, Kind::Ldrsh, Kind::Str, Kind::Strb, Kind::Strh, Kind::Ldrd, Kind::Strd,
    Kind::Ldm, Kind::Stm, Kind::Ldrex, Kind::Strex, Kind::Clrex, Kind::B, Kind::Bl, Kind::Blx, Kind::Bx, Kind::Cbz,
    Kind::Cbnz, Kind::Tbb, Kind::Tbh, Kind::It, Kind::Nop, Kind::Wfi, Kind::Wfe, Kind::Sev, Kind::Cps, Kind::Mrs,
    Kind::Msr, Kind::Svc, Kind::Bkpt,
];

/// No register: the result only sets the flags, or there is nothing to add.
pub const NONE: u8 = 16;

/// How a load or a store finds its address.
pub const OFFSET: u8 = 0;
pub const BEFORE: u8 = 1;
pub const AFTER: u8 = 2;
pub const INDEXED: u8 = 3;

/// Whether an instruction sets the flags. The short ones do, but not inside an if-then block.
pub const NEVER: u8 = 0;
pub const ALWAYS: u8 = 1;
pub const OUTSIDE: u8 = 2;

/// Where an instruction may stand in an if-then block.
pub const ANYWHERE: u8 = 0;
pub const LAST: u8 = 1;
pub const NOWHERE: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Op {
    pub kind: Kind,
    /// Its own condition, which only a branch has. 14 is always.
    pub cond: u8,
    /// Its length in bytes.
    pub size: u8,
    pub d: u8,
    pub n: u8,
    pub m: u8,
    pub a: u8,
    pub flags: u8,
    /// The kind of shift, or how an address is found, and by how much.
    pub shift: u8,
    pub by: u8,
    pub imm: u32,
    /// Its place in an if-then block.
    pub place: u8,
    /// A load or a store that acts as if the program had no privilege.
    pub plain: bool,
}

pub const FRESH: Op = Op {
    kind: Kind::Undefined, cond: 14, size: 2, d: 0, n: 0, m: 0, a: 0, flags: 0, shift: 0, by: 0, imm: 0, place: 0,
    plain: false,
};

fn op(kind: Kind, size: u8) -> Op {
    let mut made = FRESH;
    made.kind = kind;
    made.size = size;
    made
}

fn undefined() -> Op {
    op(Kind::Undefined, 4)
}

fn vague(size: u8) -> Op {
    op(Kind::Unpredictable, size)
}

/// The constant that twelve bits stand for, whether it was turned, which then sets the carry, and whether it is allowed.
fn expand(imm: u32) -> (u32, bool, bool) {
    let low = imm & 255;
    if imm >> 10 == 0 {
        let value = match (imm >> 8) & 3 {
            0 => low,
            1 => low | low << 16,
            2 => low << 8 | low << 24,
            _ => low | low << 8 | low << 16 | low << 24,
        };
        return (value, false, imm >> 8 == 0 || low != 0);
    }
    ((128 | imm & 127).rotate_right(imm >> 7), true, true)
}

/// Lengthens a number of so many bits with its sign.
pub fn signed(value: u32, bits: u32) -> u32 {
    let up = 32 - bits;
    ((value << up) as i32 >> up) as u32
}

/// Shifts that an instruction gives as a number: 0 stands for 32 or for a turn through the carry.
fn amount(shift: u32, by: u32) -> (u8, u8) {
    if by == 0 && (shift == 1 || shift == 2) {
        (shift as u8, 32)
    } else if by == 0 && shift == 3 {
        (4, 1)
    } else {
        (shift as u8, by as u8)
    }
}

/// Whether the register is the stack pointer or the program counter, which most long instructions can't take.
fn bad(register: u32) -> bool {
    register == 13 || register == 15
}

/// Whether a first halfword starts an instruction of two halfwords.
pub fn is_long(h: u32) -> bool {
    h >> 11 >= 29
}

/// Reads the instruction that starts with the halfword `h`. `next` is the halfword after it.
pub fn decode(h: u32, next: u32) -> Op {
    if is_long(h) { long(h, next) } else { short(h) }
}

fn three(kind: Kind, d: u32, n: u32, m: u32, flags: u8) -> Op {
    let mut made = op(kind, 2);
    made.d = d as u8;
    made.n = n as u8;
    made.m = m as u8;
    made.flags = flags;
    made
}

fn with(kind: Kind, d: u32, n: u32, imm: u32, flags: u8) -> Op {
    let mut made = op(kind, 2);
    made.d = d as u8;
    made.n = n as u8;
    made.imm = imm;
    made.flags = flags;
    made
}

const NO: u32 = NONE as u32;

fn short(h: u32) -> Op {
    let (low, mid, high) = (h & 7, h >> 3 & 7, h >> 6 & 7);
    match h >> 11 {
        0 | 1 | 2 => {
            let mut made = three(Kind::MovR, low, 0, mid, OUTSIDE);
            let (shift, by) = amount(h >> 11, h >> 6 & 31);
            made.shift = shift;
            made.by = by;
            if h >> 6 == 0 {
                made.flags = ALWAYS;
                made.place = NOWHERE;
            }
            made
        }
        3 => match h >> 9 & 3 {
            0 => three(Kind::AddR, low, mid, high, OUTSIDE),
            1 => three(Kind::SubR, low, mid, high, OUTSIDE),
            2 => with(Kind::AddI, low, mid, high, OUTSIDE),
            _ => with(Kind::SubI, low, mid, high, OUTSIDE),
        },
        4 => with(Kind::MovI, h >> 8 & 7, 0, h & 255, OUTSIDE),
        5 => with(Kind::SubI, NO, h >> 8 & 7, h & 255, ALWAYS),
        6 => with(Kind::AddI, h >> 8 & 7, h >> 8 & 7, h & 255, OUTSIDE),
        7 => with(Kind::SubI, h >> 8 & 7, h >> 8 & 7, h & 255, OUTSIDE),
        8 => {
            if h >> 10 & 1 == 0 {
                let turn = |shift: u8| {
                    let mut made = three(Kind::Turn, low, low, mid, OUTSIDE);
                    made.shift = shift;
                    made
                };
                return match h >> 6 & 15 {
                    0 => three(Kind::AndR, low, low, mid, OUTSIDE),
                    1 => three(Kind::EorR, low, low, mid, OUTSIDE),
                    2 => turn(0),
                    3 => turn(1),
                    4 => turn(2),
                    5 => three(Kind::AdcR, low, low, mid, OUTSIDE),
                    6 => three(Kind::SbcR, low, low, mid, OUTSIDE),
                    7 => turn(3),
                    8 => three(Kind::AndR, NO, low, mid, ALWAYS),
                    9 => with(Kind::RsbI, low, mid, 0, OUTSIDE),
                    10 => three(Kind::SubR, NO, low, mid, ALWAYS),
                    11 => three(Kind::AddR, NO, low, mid, ALWAYS),
                    12 => three(Kind::OrrR, low, low, mid, OUTSIDE),
                    13 => three(Kind::Mul, low, low, mid, OUTSIDE),
                    14 => three(Kind::BicR, low, low, mid, OUTSIDE),
                    _ => three(Kind::MvnR, low, 0, mid, OUTSIDE),
                };
            }
            high_registers(h)
        }
        9 => with(Kind::Ldr, h >> 8 & 7, 15, (h & 255) * 4, NEVER),
        10 | 11 => {
            let kind = match h >> 9 & 7 {
                0 => Kind::Str,
                1 => Kind::Strh,
                2 => Kind::Strb,
                3 => Kind::Ldrsb,
                4 => Kind::Ldr,
                5 => Kind::Ldrh,
                6 => Kind::Ldrb,
                _ => Kind::Ldrsh,
            };
            let mut made = three(kind, low, mid, high, NEVER);
            made.shift = INDEXED;
            made
        }
        12 => with(Kind::Str, low, mid, (h >> 6 & 31) * 4, NEVER),
        13 => with(Kind::Ldr, low, mid, (h >> 6 & 31) * 4, NEVER),
        14 => with(Kind::Strb, low, mid, h >> 6 & 31, NEVER),
        15 => with(Kind::Ldrb, low, mid, h >> 6 & 31, NEVER),
        16 => with(Kind::Strh, low, mid, (h >> 6 & 31) * 2, NEVER),
        17 => with(Kind::Ldrh, low, mid, (h >> 6 & 31) * 2, NEVER),
        18 => with(Kind::Str, h >> 8 & 7, 13, (h & 255) * 4, NEVER),
        19 => with(Kind::Ldr, h >> 8 & 7, 13, (h & 255) * 4, NEVER),
        20 => with(Kind::Adr, h >> 8 & 7, 15, (h & 255) * 4, NEVER),
        21 => with(Kind::AddI, h >> 8 & 7, 13, (h & 255) * 4, NEVER),
        22 | 23 => other(h),
        24 => {
            let n = h >> 8 & 7;
            let list = h & 255;
            // A base that is in the list, but isn't its lowest, is stored as an unknown value.
            if list == 0 || list >> n & 1 == 1 && list & ((1 << n) - 1) != 0 {
                return vague(2);
            }
            many(Kind::Stm, n, list, true, 2)
        }
        25 => {
            let n = h >> 8 & 7;
            if h & 255 == 0 {
                return vague(2);
            }
            many(Kind::Ldm, n, h & 255, h >> n & 1 == 0, 2)
        }
        26 | 27 => {
            let cond = h >> 8 & 15;
            if cond == 15 {
                return with(Kind::Svc, 0, 0, h & 255, NEVER);
            }
            if cond == 14 {
                return op(Kind::Undefined, 2);
            }
            let mut made = op(Kind::B, 2);
            made.cond = cond as u8;
            made.imm = signed(h & 255, 8) << 1;
            made.place = NOWHERE;
            made
        }
        _ => {
            let mut made = op(Kind::B, 2);
            made.imm = signed(h & 2047, 11) << 1;
            made.place = LAST;
            made
        }
    }
}

/// The short instructions that take all sixteen registers.
fn high_registers(h: u32) -> Op {
    let (d, m) = (h >> 4 & 8 | h & 7, h >> 3 & 15);
    match h >> 8 & 3 {
        0 => {
            if d == 15 && m == 15 {
                return vague(2);
            }
            let mut made = three(Kind::AddR, d, d, m, NEVER);
            if d == 15 {
                made.place = LAST;
            }
            made
        }
        1 => {
            if d < 8 && m < 8 || d == 15 || m == 15 {
                return vague(2);
            }
            three(Kind::SubR, NO, d, m, ALWAYS)
        }
        2 => {
            let mut made = three(Kind::MovR, d, 0, m, NEVER);
            if d == 15 {
                made.place = LAST;
            }
            made
        }
        _ => {
            let link = h >> 7 & 1 == 1;
            if h & 7 != 0 || link && m == 15 {
                return vague(2);
            }
            let mut made = three(if link { Kind::Blx } else { Kind::Bx }, 0, 0, m, NEVER);
            made.place = LAST;
            made
        }
    }
}

fn many(kind: Kind, n: u32, list: u32, back: bool, size: u8) -> Op {
    let mut made = op(kind, size);
    made.n = n as u8;
    made.imm = list;
    made.a = back as u8;
    if kind == Kind::Ldm && list >> 15 & 1 == 1 {
        made.place = LAST;
    }
    made
}

/// The halfwords that start with 1011.
fn other(h: u32) -> Op {
    let (low, mid) = (h & 7, h >> 3 & 7);
    match h >> 8 & 15 {
        0 => with(if h >> 7 & 1 == 1 { Kind::SubI } else { Kind::AddI }, 13, 13, (h & 127) * 4, NEVER),
        1 | 3 | 9 | 11 => {
            let far = (h >> 9 & 1) << 6 | (h >> 3 & 31) << 1;
            let mut made = with(if h >> 11 & 1 == 1 { Kind::Cbnz } else { Kind::Cbz }, 0, low, far, NEVER);
            made.place = NOWHERE;
            made
        }
        2 => {
            let kind = match h >> 6 & 3 {
                0 => Kind::Sxth,
                1 => Kind::Sxtb,
                2 => Kind::Uxth,
                _ => Kind::Uxtb,
            };
            three(kind, low, NO, mid, NEVER)
        }
        4 | 5 => {
            let list = h & 255 | (h >> 8 & 1) << 14;
            if list == 0 {
                return vague(2);
            }
            let mut made = many(Kind::Stm, 13, list, true, 2);
            made.by = 1;
            made
        }
        6 => {
            if h >> 5 & 7 != 3 {
                return op(Kind::Undefined, 2);
            }
            if h & 12 != 0 || h & 3 == 0 {
                return vague(2);
            }
            let mut made = op(Kind::Cps, 2);
            made.imm = h >> 4 & 1;
            made.by = (h & 3) as u8;
            made.place = NOWHERE;
            made
        }
        10 => match h >> 6 & 3 {
            0 => three(Kind::Rev, low, 0, mid, NEVER),
            1 => three(Kind::Rev16, low, 0, mid, NEVER),
            3 => three(Kind::Revsh, low, 0, mid, NEVER),
            _ => op(Kind::Undefined, 2),
        },
        12 | 13 => {
            let list = h & 255 | (h >> 8 & 1) << 15;
            if list == 0 {
                return vague(2);
            }
            many(Kind::Ldm, 13, list, true, 2)
        }
        14 => with(Kind::Bkpt, 0, 0, h & 255, NEVER),
        15 => {
            let mask = h & 15;
            if mask != 0 {
                let first = h >> 4 & 15;
                if first == 15 || first == 14 && mask.count_ones() != 1 {
                    return vague(2);
                }
                let mut made = op(Kind::It, 2);
                made.imm = h & 255;
                made.place = NOWHERE;
                return made;
            }
            op(hint(h >> 4 & 15), 2)
        }
        _ => op(Kind::Undefined, 2),
    }
}

fn hint(code: u32) -> Kind {
    match code {
        2 => Kind::Wfe,
        3 => Kind::Wfi,
        4 => Kind::Sev,
        _ => Kind::Nop,
    }
}

fn long(h: u32, k: u32) -> Op {
    let n = h & 15;
    let (t, d, m) = (k >> 12 & 15, k >> 8 & 15, k & 15);
    if h >> 10 & 1 == 1 && h >> 11 & 3 != 2 {
        // 000000 and 000001 hold nothing here, and neither do the encodings that start with 11.
        if h >> 5 & 31 == 0 || h >> 8 & 3 == 3 {
            return undefined();
        }
        let mut made = op(Kind::Coprocessor, 4);
        made.imm = d;
        return made;
    }
    match h >> 11 & 3 {
        1 => {
            if h >> 9 & 1 == 0 {
                if h >> 6 & 1 == 0 {
                    return registers(h, k, n);
                }
                return pairs(h, k, n, t, d, m);
            }
            shifted(h, k, n, d, m)
        }
        2 => {
            if k >> 15 == 1 {
                return branch(h, k);
            }
            let imm = (h >> 10 & 1) << 11 | (k >> 12 & 7) << 8 | k & 255;
            if h >> 9 & 1 == 0 {
                let code = h >> 5 & 15;
                let mut made = figure(code, h >> 4 & 1 == 1, n, d, false);
                if made.kind == Kind::Undefined || made.kind == Kind::Unpredictable {
                    return made;
                }
                let (value, turned, allowed) = expand(imm);
                if !allowed {
                    return vague(4);
                }
                made.imm = value;
                made.by = turned as u8;
                return made;
            }
            plain(h, k, n, d, imm)
        }
        _ => {
            if h >> 9 & 1 == 0 {
                single(h, k, n, t, m)
            } else if h >> 8 & 1 == 0 {
                registers_only(h, k, n, t, d, m)
            } else {
                products(h, k, n, t, d, m)
            }
        }
    }
}

/// Many registers at once.
fn registers(h: u32, k: u32, n: u32) -> Op {
    let load = h >> 4 & 1 == 1;
    let back = h >> 5 & 1 == 1;
    let down = match h >> 7 & 3 {
        1 => 0,
        2 => 1,
        _ => return undefined(),
    };
    if n == 15 || k.count_ones() < 2 || k >> 13 & 1 == 1 || back && k >> n & 1 == 1 {
        return vague(4);
    }
    if load && k >> 14 == 3 || !load && k >> 15 == 1 {
        return vague(4);
    }
    let mut made = many(if load { Kind::Ldm } else { Kind::Stm }, n, k, back, 4);
    made.by = down;
    made
}

/// The figures of two registers, the second one shifted by a number.
fn shifted(h: u32, k: u32, n: u32, d: u32, m: u32) -> Op {
    let code = h >> 5 & 15;
    let sets = h >> 4 & 1 == 1;
    let number = k >> 10 & 28 | k >> 6 & 3;
    let (shift, by) = amount(k >> 4 & 3, number);
    if code == 6 {
        // The bit that would be a part of the shift's kind says which half is whose.
        if sets || k >> 4 & 1 == 1 {
            return undefined();
        }
        if bad(d) || bad(n) || bad(m) || k >> 15 == 1 {
            return vague(4);
        }
        let mut made = three(Kind::Pkh, d, n, m, NEVER);
        made.size = 4;
        made.imm = k >> 5 & 1;
        made.shift = if made.imm == 1 { 2 } else { 0 };
        made.by = if made.imm == 1 && number == 0 { 32 } else { number as u8 };
        return made;
    }
    let mut made = figure(code, sets, n, d, true);
    if made.kind == Kind::Undefined || made.kind == Kind::Unpredictable {
        return made;
    }
    if k >> 15 == 1 {
        return vague(4);
    }
    made.m = m as u8;
    made.shift = shift;
    made.by = by;
    if made.kind == Kind::MovR && number == 0 && k >> 4 & 3 == 0 {
        // A plain move, which may name the stack pointer once.
        if sets && (bad(d) || bad(m)) || d == 15 || m == 15 || d == 13 && m == 13 {
            return vague(4);
        }
        return made;
    }
    if bad(m) || made.kind == Kind::MovR && bad(d) {
        return vague(4);
    }
    if d == 13 && (k >> 4 & 3 != 0 || number > 3) {
        return vague(4);
    }
    made
}

/// The figures of two operands. The second is a register with a shift, or a constant.
fn figure(code: u32, sets: bool, n: u32, d: u32, register: bool) -> Op {
    let pick = |r: Kind, i: Kind| if register { r } else { i };
    let mut made = op(Kind::Undefined, 4);
    made.flags = sets as u8;
    made.n = n as u8;
    made.d = d as u8;
    made.kind = match code {
        0 => pick(Kind::AndR, Kind::AndI),
        1 => pick(Kind::BicR, Kind::BicI),
        2 => if n == 15 { pick(Kind::MovR, Kind::MovI) } else { pick(Kind::OrrR, Kind::OrrI) },
        3 => if n == 15 { pick(Kind::MvnR, Kind::MvnI) } else { pick(Kind::OrnR, Kind::OrnI) },
        4 => pick(Kind::EorR, Kind::EorI),
        8 => pick(Kind::AddR, Kind::AddI),
        10 => pick(Kind::AdcR, Kind::AdcI),
        11 => pick(Kind::SbcR, Kind::SbcI),
        13 => pick(Kind::SubR, Kind::SubI),
        14 => pick(Kind::RsbR, Kind::RsbI),
        _ => return made,
    };
    let test = d == 15 && sets && (code == 0 || code == 4 || code == 8 || code == 13);
    let add = code == 8 || code == 13;
    let wrong = if test {
        made.d = NONE;
        n == 15 || n == 13 && !add
    } else if made.kind == Kind::MovR {
        // The caller looks at the registers of a move.
        false
    } else if code == 2 || code == 3 {
        bad(d) || n == 13
    } else if add {
        // Only a sum with the stack pointer goes back into it.
        d == 15 || n == 15 || d == 13 && n != 13
    } else {
        bad(d) || bad(n)
    };
    if wrong { vague(4) } else { made }
}

/// Two registers at once, the stores that can fail, and jumps by a table.
fn pairs(h: u32, k: u32, n: u32, t: u32, d: u32, m: u32) -> Op {
    let (before, up, back, load) = (h >> 8 & 1 == 1, h >> 7 & 1 == 1, h >> 5 & 1 == 1, h >> 4 & 1 == 1);
    if before || back {
        if bad(t) || bad(d) || back && (n == t || n == d || n == 15) {
            return vague(4);
        }
        if load && t == d || !load && n == 15 {
            return vague(4);
        }
        let mut made = op(if load { Kind::Ldrd } else { Kind::Strd }, 4);
        made.n = n as u8;
        made.d = t as u8;
        made.a = d as u8;
        let far = (k & 255) * 4;
        made.imm = if up { far } else { far.wrapping_neg() };
        made.shift = if !back { OFFSET } else if before { BEFORE } else { AFTER };
        return made;
    }
    let mut made = op(Kind::Undefined, 4);
    made.n = n as u8;
    made.d = t as u8;
    made.m = m as u8;
    made.a = d as u8;
    if !up {
        made.kind = if load { Kind::Ldrex } else { Kind::Strex };
        made.imm = (k & 255) * 4;
        made.by = 4;
        if bad(t) || n == 15 || load && d != 15 || !load && (bad(d) || d == n || d == t) {
            return vague(4);
        }
        return made;
    }
    match (load, k >> 4 & 15) {
        (true, 0) | (true, 1) => {
            if n == 13 || bad(m) || t != 15 || d != 0 {
                return vague(4);
            }
            made.kind = if k >> 4 & 1 == 1 { Kind::Tbh } else { Kind::Tbb };
            made.place = LAST;
        }
        (true, 4) | (true, 5) => {
            if bad(t) || n == 15 || d != 15 || m != 15 {
                return vague(4);
            }
            made.kind = Kind::Ldrex;
            made.by = if k >> 4 & 1 == 1 { 2 } else { 1 };
        }
        (false, 4) | (false, 5) => {
            if bad(t) || n == 15 || bad(m) || d != 15 || m == n || m == t {
                return vague(4);
            }
            made.kind = Kind::Strex;
            made.a = m as u8;
            made.by = if k >> 4 & 1 == 1 { 2 } else { 1 };
        }
        _ => {}
    }
    made
}

/// Figures with a constant as it stands, and fields of bits.
fn plain(h: u32, k: u32, n: u32, d: u32, imm: u32) -> Op {
    let wide = n << 12 | imm;
    let first = k >> 10 & 28 | k >> 6 & 3;
    let last = k & 31;
    let mut made = op(Kind::Undefined, 4);
    made.d = d as u8;
    made.n = n as u8;
    made.imm = imm;
    let code = h >> 4 & 31;
    match code {
        0 | 10 => {
            if n == 15 {
                made.kind = Kind::Adr;
                if code == 10 {
                    made.imm = imm.wrapping_neg();
                }
            } else {
                made.kind = if code == 0 { Kind::AddI } else { Kind::SubI };
            }
            if d == 15 || d == 13 && n != 13 {
                return vague(4);
            }
            return made;
        }
        4 | 12 => {
            made.kind = if code == 4 { Kind::MovI } else { Kind::MovT };
            made.imm = wide;
            return if bad(d) { vague(4) } else { made };
        }
        16 | 18 | 24 | 26 => {
            let unsigned = code >= 24;
            if code & 2 == 2 && first == 0 {
                made.kind = if unsigned { Kind::Usat16 } else { Kind::Ssat16 };
                if last > 15 {
                    return vague(4);
                }
            } else {
                made.kind = if unsigned { Kind::Usat } else { Kind::Ssat };
                let (shift, by) = amount(code & 2, first);
                made.shift = shift;
                made.by = by;
            }
            made.imm = if unsigned { last } else { last + 1 };
        }
        20 | 28 => {
            made.kind = if code == 28 { Kind::Ubfx } else { Kind::Sbfx };
            made.by = first as u8;
            made.imm = last + 1;
            if first + last > 31 {
                return vague(4);
            }
        }
        22 => {
            if last < first || n == 13 {
                return vague(4);
            }
            made.kind = Kind::Bfi;
            made.by = first as u8;
            made.imm = last + 1 - first;
            if n == 15 {
                made.n = NONE;
            }
        }
        _ => return made,
    }
    // The bits that these leave free have to be 0.
    if bad(d) || made.n < 16 && bad(n) || h >> 10 & 1 == 1 || k >> 5 & 1 == 1 {
        return vague(4);
    }
    made
}

fn branch(h: u32, k: u32) -> Op {
    let sign = h >> 10 & 1;
    let (j1, j2) = (k >> 13 & 1, k >> 11 & 1);
    if k >> 12 & 1 == 1 {
        let (i1, i2) = (1 ^ j1 ^ sign, 1 ^ j2 ^ sign);
        let far = sign << 24 | i1 << 23 | i2 << 22 | (h & 1023) << 12 | (k & 2047) << 1;
        let mut made = op(if k >> 14 & 1 == 1 { Kind::Bl } else { Kind::B }, 4);
        made.imm = signed(far, 25);
        made.place = LAST;
        return made;
    }
    if k >> 14 & 1 == 1 {
        return undefined();
    }
    if h >> 7 & 7 != 7 {
        let far = sign << 20 | j2 << 19 | j1 << 18 | (h & 63) << 12 | (k & 2047) << 1;
        let mut made = op(Kind::B, 4);
        made.cond = (h >> 6 & 15) as u8;
        made.imm = signed(far, 21);
        made.place = NOWHERE;
        return made;
    }
    if sign == 1 {
        return undefined();
    }
    let code = k & 255;
    match h >> 4 & 63 {
        56 | 57 => {
            let mask = k >> 10 & 3;
            let known = matches!(code, 0..=3 | 5..=9 | 16..=20);
            let allowed = if code < 4 { mask != 0 } else { mask == 2 };
            if !known || !allowed || bad(h & 15) || h >> 4 & 1 == 1 || k >> 13 & 1 == 1 || k >> 8 & 3 != 0 {
                return vague(4);
            }
            let mut made = op(Kind::Msr, 4);
            made.n = (h & 15) as u8;
            made.imm = code;
            made.by = mask as u8;
            made
        }
        58 => {
            if k >> 8 & 7 != 0 {
                return undefined();
            }
            if h & 15 != 15 || k >> 11 & 5 != 0 {
                return vague(4);
            }
            op(if code < 16 { hint(code) } else { Kind::Nop }, 4)
        }
        59 => {
            let kind = match k >> 4 & 15 {
                2 => Kind::Clrex,
                4 | 5 | 6 => Kind::Nop,
                _ => return undefined(),
            };
            if h & 15 != 15 || k >> 8 & 15 != 15 || k >> 13 & 1 == 1 || kind == Kind::Clrex && k & 15 != 15 {
                return vague(4);
            }
            op(kind, 4)
        }
        62 | 63 => {
            let d = k >> 8 & 15;
            let known = matches!(code, 0..=3 | 5..=9 | 16..=20);
            if !known || bad(d) || h & 31 != 15 || k >> 13 & 1 == 1 || k >> 12 & 1 == 1 {
                return vague(4);
            }
            let mut made = op(Kind::Mrs, 4);
            made.d = d as u8;
            made.imm = code;
            made
        }
        _ => undefined(),
    }
}

/// One load or store.
fn single(h: u32, k: u32, n: u32, t: u32, m: u32) -> Op {
    let load = h >> 4 & 1 == 1;
    let sign = h >> 8 & 1 == 1;
    let width = h >> 5 & 3;
    let kind = match (load, sign, width) {
        (false, false, 0) => Kind::Strb,
        (false, false, 1) => Kind::Strh,
        (false, false, 2) => Kind::Str,
        (true, false, 0) => Kind::Ldrb,
        (true, false, 1) => Kind::Ldrh,
        (true, false, 2) => Kind::Ldr,
        (true, true, 0) => Kind::Ldrsb,
        (true, true, 1) => Kind::Ldrsh,
        _ => return undefined(),
    };
    if !load && n == 15 {
        return undefined();
    }
    let mut made = op(kind, 4);
    made.d = t as u8;
    made.n = n as u8;
    // A load of less than a word into the program counter is a hint to fetch ahead.
    let ahead = load && t == 15 && width != 2;
    let mut wrong = !ahead && if width == 2 { t == 15 && !load } else { bad(t) };
    if n == 15 {
        // Arm leaves the unsigned halfword from beside the program unpredictable here, and the other three do nothing.
        wrong |= ahead && kind == Kind::Ldrh;
        let far = k & 4095;
        made.imm = if h >> 7 & 1 == 1 { far } else { far.wrapping_neg() };
    } else if h >> 7 & 1 == 1 {
        made.imm = k & 4095;
    } else if k >> 11 & 1 == 1 {
        let far = k & 255;
        made.imm = if k >> 9 & 1 == 1 { far } else { far.wrapping_neg() };
        let how = k >> 8 & 7;
        made.shift = match how & 5 {
            4 => OFFSET,
            5 => BEFORE,
            1 => AFTER,
            _ => return undefined(),
        };
        if how == 6 {
            made.plain = true;
            wrong |= bad(t);
        }
        wrong |= how & 1 == 1 && n == t || ahead && how != 4;
    } else {
        if k >> 6 & 31 != 0 {
            return undefined();
        }
        made.shift = INDEXED;
        made.m = m as u8;
        made.by = (k >> 4 & 3) as u8;
        wrong |= bad(m);
    }
    if wrong {
        return vague(4);
    }
    if ahead {
        return op(Kind::Nop, 4);
    }
    if load && t == 15 {
        made.place = LAST;
    }
    made
}

/// The figures of registers alone.
fn registers_only(h: u32, k: u32, n: u32, t: u32, d: u32, m: u32) -> Op {
    if t != 15 {
        return undefined();
    }
    let mut made = op(Kind::Undefined, 4);
    made.d = d as u8;
    made.n = n as u8;
    made.m = m as u8;
    let (one, two) = (h >> 4 & 15, k >> 4 & 15);
    if one < 8 {
        if two == 0 {
            made.kind = Kind::Turn;
            made.shift = (one >> 1) as u8;
            made.flags = (one & 1) as u8;
        } else if two >= 8 && one < 6 {
            made.kind = match one {
                0 => Kind::Sxth,
                1 => Kind::Uxth,
                2 => Kind::Sxtb16,
                3 => Kind::Uxtb16,
                4 => Kind::Sxtb,
                _ => Kind::Uxtb,
            };
            if bad(d) || bad(m) || n == 13 || two & 4 != 0 {
                return vague(4);
            }
            made.by = ((two & 3) * 8) as u8;
            if n == 15 {
                made.n = NONE;
            }
            return made;
        } else {
            return made;
        }
    } else if two < 8 {
        if one & 3 == 3 || two & 3 == 3 {
            return made;
        }
        // Sums and differences in lanes. `shift` is the sum, and `by` says how each lane ends.
        made.kind = Kind::Lanes;
        made.shift = (one & 7) as u8;
        made.by = two as u8;
    } else if one < 12 && two < 12 {
        made.kind = match (one & 3, two & 3) {
            (0, 0) => Kind::Qadd,
            (0, 1) => Kind::Qdadd,
            (0, 2) => Kind::Qsub,
            (0, _) => Kind::Qdsub,
            (1, 0) => Kind::Rev,
            (1, 1) => Kind::Rev16,
            (1, 2) => Kind::Rbit,
            (1, _) => Kind::Revsh,
            (2, 0) => Kind::Sel,
            (3, 0) => Kind::Clz,
            _ => return made,
        };
        if one & 1 == 1 && n != m {
            return vague(4);
        }
    } else {
        return made;
    }
    if bad(d) || bad(n) || bad(m) { vague(4) } else { made }
}

/// Products and quotients.
fn products(h: u32, k: u32, n: u32, t: u32, d: u32, m: u32) -> Op {
    let (one, two) = (h >> 4 & 7, k >> 4 & 15);
    let mut made = op(Kind::Undefined, 4);
    made.d = d as u8;
    made.n = n as u8;
    made.m = m as u8;
    made.a = t as u8;
    made.by = two as u8;
    if h >> 7 & 1 == 0 {
        made.kind = match (one, two) {
            (0, 0) => if t == 15 { Kind::Mul } else { Kind::Mla },
            (0, 1) => Kind::Mls,
            (1, 0..=3) => Kind::SmlaHalf,
            (2, 0 | 1) => Kind::SmlaDual,
            (3, 0 | 1) => Kind::SmlaWide,
            (4, 0 | 1) => Kind::SmlsDual,
            (5, 0 | 1) => Kind::Smmla,
            (6, 0 | 1) => Kind::Smmls,
            (7, 0) => Kind::Usada,
            _ => return made,
        };
        if bad(d) || bad(n) || bad(m) || t == 13 {
            return vague(4);
        }
        if t == 15 {
            made.a = NONE;
            if made.kind == Kind::Mls || made.kind == Kind::Smmls {
                return vague(4);
            }
        }
        return made;
    }
    made.kind = match (one, two) {
        (0, 0) => Kind::Smull,
        (1, 15) => Kind::Sdiv,
        (2, 0) => Kind::Umull,
        (3, 15) => Kind::Udiv,
        (4, 0) => Kind::Smlal,
        (4, 8..=11) => Kind::SmlalHalf,
        (4, 12 | 13) => Kind::SmlalDual,
        (5, 12 | 13) => Kind::SmlslDual,
        (6, 0) => Kind::Umlal,
        (6, 6) => Kind::Umaal,
        _ => return made,
    };
    if bad(d) || bad(n) || bad(m) {
        return vague(4);
    }
    let divides = made.kind == Kind::Sdiv || made.kind == Kind::Udiv;
    if divides && t != 15 || !divides && (bad(t) || t == d) {
        return vague(4);
    }
    made
}
