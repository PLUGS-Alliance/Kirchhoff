//! Reads the chip's instructions: Thumb-2 as a Cortex-M4 takes it, without the floating point unit.
//!
//! Written from the public manual of the ARMv7-M architecture. An instruction that isn't here becomes `Kind::Unknown`,
//! and a chip that meets one stops and says so. It never guesses.

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Not read yet.
    Fresh,
    Unknown,
    AndI, AndR, BicI, BicR, OrrI, OrrR, OrnI, OrnR, EorI, EorR,
    AddI, AddR, AdcI, AdcR, SbcI, SbcR, SubI, SubR, RsbI, RsbR,
    MovI, MvnI, MovR, MvnR, MovT,
    Turn,
    Mul, Mla, Mls, Smull, Umull, Smlal, Umlal, Umaal, Sdiv, Udiv, SmlaHalf, Smmla,
    Ubfx, Sbfx, Bfi, Ssat, Usat,
    Sxtb, Sxth, Uxtb, Uxth, Rev, Rev16, Revsh, Rbit, Clz, Qadd, Qsub, Pkh,
    Ldr, Ldrb, Ldrh, Ldrsb, Ldrsh, Str, Strb, Strh, Ldrd, Strd, Ldm, Stm, Ldrex, Strex,
    B, Bl, Blx, Bx, Cbz, Cbnz, Tbb, Tbh,
    It, Nop, Wfi, Cps, Mrs, Msr, Svc, Trap,
}

/// No register: the result only sets the flags, or there is nothing to add.
pub const NONE: u8 = 16;

/// How a load or a store finds its address.
pub const OFFSET: u8 = 0;
pub const BEFORE: u8 = 1;
pub const AFTER: u8 = 2;
pub const INDEXED: u8 = 3;

#[derive(Clone, Copy)]
pub struct Op {
    pub kind: Kind,
    /// When it runs. 14 is always. An `It` gives it to the instructions after it.
    pub cond: u8,
    /// Its length in bytes.
    pub size: u8,
    pub d: u8,
    pub n: u8,
    pub m: u8,
    pub a: u8,
    pub flags: bool,
    /// The kind of shift, or how an address is found, and by how much.
    pub shift: u8,
    pub by: u8,
    pub imm: u32,
}

pub const FRESH: Op =
    Op { kind: Kind::Fresh, cond: 14, size: 2, d: 0, n: 0, m: 0, a: 0, flags: false, shift: 0, by: 0, imm: 0 };

fn op(kind: Kind, size: u8) -> Op {
    let mut made = FRESH;
    made.kind = kind;
    made.size = size;
    made
}

/// The constant that twelve bits stand for, and whether it was turned, which then sets the carry.
fn expand(imm: u32) -> (u32, bool) {
    let low = imm & 255;
    if imm >> 10 == 0 {
        let value = match (imm >> 8) & 3 {
            0 => low,
            1 => low | low << 16,
            2 => low << 8 | low << 24,
            _ => low | low << 8 | low << 16 | low << 24,
        };
        return (value, false);
    }
    ((128 | imm & 127).rotate_right(imm >> 7), true)
}

/// Lengthens a number of so many bits with its sign.
fn signed(value: u32, bits: u32) -> u32 {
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

/// Reads the instruction that starts with the halfword `h` at `at`. `next` is the halfword after it.
pub fn decode(h: u32, next: u32, at: u32) -> Op {
    if h >> 11 >= 29 { long(h, next, at) } else { short(h, at) }
}

fn three(kind: Kind, d: u32, n: u32, m: u32, flags: bool) -> Op {
    let mut made = op(kind, 2);
    made.d = d as u8;
    made.n = n as u8;
    made.m = m as u8;
    made.flags = flags;
    made
}

fn with(kind: Kind, d: u32, n: u32, imm: u32, flags: bool) -> Op {
    let mut made = op(kind, 2);
    made.d = d as u8;
    made.n = n as u8;
    made.imm = imm;
    made.flags = flags;
    made
}

fn short(h: u32, at: u32) -> Op {
    let (low, mid, high) = (h & 7, h >> 3 & 7, h >> 6 & 7);
    match h >> 11 {
        0 | 1 | 2 => {
            let mut made = three(Kind::MovR, low, 0, mid, true);
            let (shift, by) = amount(h >> 11, h >> 6 & 31);
            made.shift = shift;
            made.by = by;
            made
        }
        3 => match h >> 9 & 3 {
            0 => three(Kind::AddR, low, mid, high, true),
            1 => three(Kind::SubR, low, mid, high, true),
            2 => with(Kind::AddI, low, mid, high, true),
            _ => with(Kind::SubI, low, mid, high, true),
        },
        4 => with(Kind::MovI, h >> 8 & 7, 0, h & 255, true),
        5 => with(Kind::SubI, NONE as u32, h >> 8 & 7, h & 255, true),
        6 => with(Kind::AddI, h >> 8 & 7, h >> 8 & 7, h & 255, true),
        7 => with(Kind::SubI, h >> 8 & 7, h >> 8 & 7, h & 255, true),
        8 => {
            if h >> 10 & 1 == 0 {
                let turn = |shift: u8| {
                    let mut made = three(Kind::Turn, low, low, mid, true);
                    made.shift = shift;
                    made
                };
                return match h >> 6 & 15 {
                    0 => three(Kind::AndR, low, low, mid, true),
                    1 => three(Kind::EorR, low, low, mid, true),
                    2 => turn(0),
                    3 => turn(1),
                    4 => turn(2),
                    5 => three(Kind::AdcR, low, low, mid, true),
                    6 => three(Kind::SbcR, low, low, mid, true),
                    7 => turn(3),
                    8 => three(Kind::AndR, NONE as u32, low, mid, true),
                    9 => with(Kind::RsbI, low, mid, 0, true),
                    10 => three(Kind::SubR, NONE as u32, low, mid, true),
                    11 => three(Kind::AddR, NONE as u32, low, mid, true),
                    12 => three(Kind::OrrR, low, low, mid, true),
                    13 => three(Kind::Mul, low, low, mid, true),
                    14 => three(Kind::BicR, low, low, mid, true),
                    _ => three(Kind::MvnR, low, 0, mid, true),
                };
            }
            let (d, m) = (h >> 4 & 8 | low, h >> 3 & 15);
            match h >> 8 & 3 {
                0 => three(Kind::AddR, d, d, m, false),
                1 => three(Kind::SubR, NONE as u32, d, m, true),
                2 => three(Kind::MovR, d, 0, m, false),
                _ => three(if h >> 7 & 1 == 1 { Kind::Blx } else { Kind::Bx }, 0, 0, m, false),
            }
        }
        9 => with(Kind::Ldr, h >> 8 & 7, 15, (h & 255) * 4, false),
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
            let mut made = three(kind, low, mid, high, false);
            made.shift = INDEXED;
            made
        }
        12 => with(Kind::Str, low, mid, (h >> 6 & 31) * 4, false),
        13 => with(Kind::Ldr, low, mid, (h >> 6 & 31) * 4, false),
        14 => with(Kind::Strb, low, mid, h >> 6 & 31, false),
        15 => with(Kind::Ldrb, low, mid, h >> 6 & 31, false),
        16 => with(Kind::Strh, low, mid, (h >> 6 & 31) * 2, false),
        17 => with(Kind::Ldrh, low, mid, (h >> 6 & 31) * 2, false),
        18 => with(Kind::Str, h >> 8 & 7, 13, (h & 255) * 4, false),
        19 => with(Kind::Ldr, h >> 8 & 7, 13, (h & 255) * 4, false),
        20 => with(Kind::MovI, h >> 8 & 7, 0, (at.wrapping_add(4) & !3).wrapping_add((h & 255) * 4), false),
        21 => with(Kind::AddI, h >> 8 & 7, 13, (h & 255) * 4, false),
        22 | 23 => other(h, at),
        24 => many(Kind::Stm, h >> 8 & 7, h & 255, true, 2),
        25 => many(Kind::Ldm, h >> 8 & 7, h & 255, h >> (h >> 8 & 7) & 1 == 0, 2),
        26 | 27 => {
            let cond = h >> 8 & 15;
            if cond == 15 {
                return op(Kind::Svc, 2);
            }
            if cond == 14 {
                return op(Kind::Trap, 2);
            }
            let mut made = op(Kind::B, 2);
            made.cond = cond as u8;
            made.imm = at.wrapping_add(4).wrapping_add(signed(h & 255, 8) << 1);
            made
        }
        _ => {
            let mut made = op(Kind::B, 2);
            made.imm = at.wrapping_add(4).wrapping_add(signed(h & 2047, 11) << 1);
            made
        }
    }
}

fn many(kind: Kind, n: u32, list: u32, back: bool, size: u8) -> Op {
    let mut made = op(kind, size);
    made.n = n as u8;
    made.imm = list;
    made.flags = back;
    made
}

/// The halfwords that start with 1011.
fn other(h: u32, at: u32) -> Op {
    let (low, mid) = (h & 7, h >> 3 & 7);
    match h >> 8 & 15 {
        0 => with(if h >> 7 & 1 == 1 { Kind::SubI } else { Kind::AddI }, 13, 13, (h & 127) * 4, false),
        1 | 3 | 9 | 11 => {
            let far = (h >> 9 & 1) << 6 | (h >> 3 & 31) << 1;
            with(if h >> 11 & 1 == 1 { Kind::Cbnz } else { Kind::Cbz }, 0, low, at.wrapping_add(4).wrapping_add(far), false)
        }
        2 => {
            let kind = match h >> 6 & 3 {
                0 => Kind::Sxth,
                1 => Kind::Sxtb,
                2 => Kind::Uxth,
                _ => Kind::Uxtb,
            };
            three(kind, low, NONE as u32, mid, false)
        }
        4 | 5 => {
            let mut made = many(Kind::Stm, 13, h & 255 | (h >> 8 & 1) << 14, true, 2);
            made.by = 1;
            made
        }
        6 => {
            if h >> 5 & 7 == 3 {
                let mut made = op(Kind::Cps, 2);
                made.imm = h >> 4 & 1;
                made.by = (h & 3) as u8;
                made
            } else {
                op(Kind::Unknown, 2)
            }
        }
        10 => match h >> 6 & 3 {
            0 => three(Kind::Rev, low, 0, mid, false),
            1 => three(Kind::Rev16, low, 0, mid, false),
            3 => three(Kind::Revsh, low, 0, mid, false),
            _ => op(Kind::Unknown, 2),
        },
        12 | 13 => many(Kind::Ldm, 13, h & 255 | (h >> 8 & 1) << 15, true, 2),
        14 => op(Kind::Trap, 2),
        15 => {
            if h & 15 != 0 {
                let mut made = op(Kind::It, 2);
                made.imm = h & 255;
                return made;
            }
            op(if h >> 4 & 15 == 3 { Kind::Wfi } else { Kind::Nop }, 2)
        }
        _ => op(Kind::Unknown, 2),
    }
}

fn long(h: u32, k: u32, at: u32) -> Op {
    let n = h & 15;
    let (t, d, m) = (k >> 12 & 15, k >> 8 & 15, k & 15);
    match h >> 11 & 3 {
        1 => {
            if h >> 9 & 3 == 0 {
                if h >> 6 & 1 == 0 {
                    // Many registers at once.
                    let load = h >> 4 & 1 == 1;
                    let mut made = many(if load { Kind::Ldm } else { Kind::Stm }, n, k, h >> 5 & 1 == 1, 4);
                    made.by = match h >> 7 & 3 {
                        1 => 0,
                        2 => 1,
                        _ => return op(Kind::Unknown, 4),
                    };
                    return made;
                }
                return pairs(h, k, n, t, d, m);
            }
            if h >> 9 & 3 == 1 {
                let (shift, by) = amount(k >> 4 & 3, k >> 10 & 28 | k >> 6 & 3);
                let mut made = figure(h >> 5 & 15, h >> 4 & 1 == 1, n, d, true);
                made.m = m as u8;
                made.shift = shift;
                made.by = by;
                if let Kind::Pkh = made.kind {
                    // The bit that would be a part of the shift's kind says which half is whose.
                    made.flags = k >> 5 & 1 == 1;
                    made.by = (k >> 10 & 28 | k >> 6 & 3) as u8;
                }
                return made;
            }
            op(Kind::Unknown, 4)
        }
        2 => {
            if k >> 15 == 1 {
                return branch(h, k, at);
            }
            let imm = (h >> 10 & 1) << 11 | (k >> 12 & 7) << 8 | k & 255;
            if h >> 9 & 1 == 0 {
                let mut made = figure(h >> 5 & 15, h >> 4 & 1 == 1, n, d, false);
                let (value, turned) = expand(imm);
                made.imm = value;
                made.by = turned as u8;
                return made;
            }
            plain(h, k, n, d, imm, at)
        }
        _ => single(h, k, n, t, d, m),
    }
}

/// The figures of two operands. The second is a register with a shift, or a constant.
fn figure(code: u32, flags: bool, n: u32, d: u32, register: bool) -> Op {
    let pick = |r: Kind, i: Kind| if register { r } else { i };
    let mut made = op(Kind::Unknown, 4);
    made.flags = flags;
    made.n = n as u8;
    made.d = d as u8;
    let only = d == 15 && flags;
    made.kind = match code {
        0 => pick(Kind::AndR, Kind::AndI),
        1 => pick(Kind::BicR, Kind::BicI),
        2 => if n == 15 { pick(Kind::MovR, Kind::MovI) } else { pick(Kind::OrrR, Kind::OrrI) },
        3 => if n == 15 { pick(Kind::MvnR, Kind::MvnI) } else { pick(Kind::OrnR, Kind::OrnI) },
        4 => pick(Kind::EorR, Kind::EorI),
        6 => pick(Kind::Pkh, Kind::Unknown),
        8 => pick(Kind::AddR, Kind::AddI),
        10 => pick(Kind::AdcR, Kind::AdcI),
        11 => pick(Kind::SbcR, Kind::SbcI),
        13 => pick(Kind::SubR, Kind::SubI),
        14 => pick(Kind::RsbR, Kind::RsbI),
        _ => Kind::Unknown,
    };
    if only && (code == 0 || code == 4 || code == 8 || code == 13) {
        made.d = NONE;
    }
    made
}

/// Two registers at once, the stores that can fail, and jumps by a table.
fn pairs(h: u32, k: u32, n: u32, t: u32, d: u32, m: u32) -> Op {
    let (before, up, back, load) = (h >> 8 & 1 == 1, h >> 7 & 1 == 1, h >> 5 & 1 == 1, h >> 4 & 1 == 1);
    if before || back {
        let mut made = op(if load { Kind::Ldrd } else { Kind::Strd }, 4);
        made.n = n as u8;
        made.d = t as u8;
        made.a = d as u8;
        let far = (k & 255) * 4;
        made.imm = if up { far } else { far.wrapping_neg() };
        made.shift = if !back { OFFSET } else if before { BEFORE } else { AFTER };
        return made;
    }
    let mut made = op(Kind::Unknown, 4);
    made.n = n as u8;
    made.d = t as u8;
    made.m = m as u8;
    made.a = d as u8;
    if !up {
        made.kind = if load { Kind::Ldrex } else { Kind::Strex };
        made.imm = (k & 255) * 4;
        made.by = 4;
        return made;
    }
    match (load, k >> 4 & 15) {
        (true, 0) => made.kind = Kind::Tbb,
        (true, 1) => made.kind = Kind::Tbh,
        (true, 4) | (true, 5) => {
            made.kind = Kind::Ldrex;
            made.by = if k >> 4 & 1 == 1 { 2 } else { 1 };
        }
        (false, 4) | (false, 5) => {
            made.kind = Kind::Strex;
            made.a = m as u8;
            made.by = if k >> 4 & 1 == 1 { 2 } else { 1 };
        }
        _ => {}
    }
    made
}

/// Figures with a constant as it stands, and fields of bits.
fn plain(h: u32, k: u32, n: u32, d: u32, imm: u32, at: u32) -> Op {
    let here = at.wrapping_add(4) & !3;
    let wide = n << 12 | imm;
    let first = k >> 10 & 28 | k >> 6 & 3;
    let last = k & 31;
    let mut made = op(Kind::Unknown, 4);
    made.d = d as u8;
    made.n = n as u8;
    made.imm = imm;
    match h >> 4 & 31 {
        0 => {
            made.kind = Kind::AddI;
            if n == 15 {
                made.kind = Kind::MovI;
                made.imm = here.wrapping_add(imm);
            }
        }
        10 => {
            made.kind = Kind::SubI;
            if n == 15 {
                made.kind = Kind::MovI;
                made.imm = here.wrapping_sub(imm);
            }
        }
        4 => {
            made.kind = Kind::MovI;
            made.imm = wide;
        }
        12 => {
            made.kind = Kind::MovT;
            made.imm = wide;
        }
        16 | 18 | 24 | 26 => {
            made.kind = if h >> 7 & 1 == 1 { Kind::Usat } else { Kind::Ssat };
            let (shift, by) = amount(h >> 4 & 2, first);
            made.shift = shift;
            made.by = by;
            made.imm = if h >> 7 & 1 == 1 { last } else { last + 1 };
        }
        20 | 28 => {
            made.kind = if h >> 7 & 1 == 1 { Kind::Ubfx } else { Kind::Sbfx };
            made.by = first as u8;
            made.imm = last + 1;
        }
        22 => {
            if last < first {
                return op(Kind::Unknown, 4);
            }
            made.kind = Kind::Bfi;
            made.by = first as u8;
            made.imm = last + 1 - first;
            if n == 15 {
                made.n = NONE;
            }
        }
        _ => {}
    }
    made
}

fn branch(h: u32, k: u32, at: u32) -> Op {
    let here = at.wrapping_add(4);
    let sign = h >> 10 & 1;
    let (j1, j2) = (k >> 13 & 1, k >> 11 & 1);
    if k >> 12 & 1 == 1 {
        let (i1, i2) = (1 ^ j1 ^ sign, 1 ^ j2 ^ sign);
        let far = sign << 24 | i1 << 23 | i2 << 22 | (h & 1023) << 12 | (k & 2047) << 1;
        let mut made = op(if k >> 14 & 1 == 1 { Kind::Bl } else { Kind::B }, 4);
        made.imm = here.wrapping_add(signed(far, 25));
        return made;
    }
    if k >> 14 & 1 == 1 {
        return op(Kind::Unknown, 4);
    }
    if h >> 7 & 7 != 7 {
        let far = sign << 20 | j2 << 19 | j1 << 18 | (h & 63) << 12 | (k & 2047) << 1;
        let mut made = op(Kind::B, 4);
        made.cond = (h >> 6 & 15) as u8;
        made.imm = here.wrapping_add(signed(far, 21));
        return made;
    }
    match h >> 4 & 127 {
        56 | 57 => {
            let mut made = op(Kind::Msr, 4);
            made.n = (h & 15) as u8;
            made.imm = k & 255;
            made
        }
        58 => op(if k & 255 == 3 { Kind::Wfi } else { Kind::Nop }, 4),
        59 => op(Kind::Nop, 4),
        62 | 63 => {
            let mut made = op(Kind::Mrs, 4);
            made.d = (k >> 8 & 15) as u8;
            made.imm = k & 255;
            made
        }
        _ => op(Kind::Unknown, 4),
    }
}

/// One load or store, and the rest of the figures.
fn single(h: u32, k: u32, n: u32, t: u32, d: u32, m: u32) -> Op {
    if h >> 9 & 3 == 0 {
        let load = h >> 4 & 1 == 1;
        let sign = h >> 8 & 1 == 1;
        let kind = match (load, sign, h >> 5 & 3) {
            (false, false, 0) => Kind::Strb,
            (false, false, 1) => Kind::Strh,
            (false, false, 2) => Kind::Str,
            (true, false, 0) => Kind::Ldrb,
            (true, false, 1) => Kind::Ldrh,
            (true, false, 2) => Kind::Ldr,
            (true, true, 0) => Kind::Ldrsb,
            (true, true, 1) => Kind::Ldrsh,
            _ => return op(Kind::Unknown, 4),
        };
        let mut made = op(kind, 4);
        made.d = t as u8;
        made.n = n as u8;
        if load && t == 15 && h >> 5 & 3 != 2 {
            // A hint to fetch ahead.
            return op(Kind::Nop, 4);
        }
        if n == 15 {
            let far = k & 4095;
            made.imm = if h >> 7 & 1 == 1 { far } else { far.wrapping_neg() };
        } else if h >> 7 & 1 == 1 {
            made.imm = k & 4095;
        } else if k >> 11 & 1 == 1 {
            let far = k & 255;
            made.imm = if k >> 9 & 1 == 1 { far } else { far.wrapping_neg() };
            made.shift = match (k >> 10 & 1, k >> 8 & 1) {
                (1, 0) => OFFSET,
                (1, 1) => BEFORE,
                (0, 1) => AFTER,
                _ => return op(Kind::Unknown, 4),
            };
        } else {
            if k >> 6 & 31 != 0 {
                return op(Kind::Unknown, 4);
            }
            made.shift = INDEXED;
            made.m = m as u8;
            made.by = (k >> 4 & 3) as u8;
        }
        return made;
    }
    let mut made = op(Kind::Unknown, 4);
    made.d = d as u8;
    made.n = n as u8;
    made.m = m as u8;
    made.a = t as u8;
    if h >> 8 & 7 == 2 {
        let (one, two) = (h >> 4 & 15, k >> 4 & 15);
        if two == 0 && one < 8 {
            made.kind = Kind::Turn;
            made.shift = (one >> 1) as u8;
            made.flags = one & 1 == 1;
        } else if two >= 8 && one < 8 {
            made.kind = match one {
                0 => Kind::Sxth,
                1 => Kind::Uxth,
                4 => Kind::Sxtb,
                5 => Kind::Uxtb,
                _ => Kind::Unknown,
            };
            made.by = ((two & 3) * 8) as u8;
            if n == 15 {
                made.n = NONE;
            }
        } else {
            made.kind = match (one, two) {
                (9, 8) => Kind::Rev,
                (9, 9) => Kind::Rev16,
                (9, 10) => Kind::Rbit,
                (9, 11) => Kind::Revsh,
                (11, 8) => Kind::Clz,
                (8, 8) => Kind::Qadd,
                (8, 10) => Kind::Qsub,
                _ => Kind::Unknown,
            };
        }
        return made;
    }
    if h >> 8 & 7 == 3 {
        let (one, two) = (h >> 4 & 15, k >> 4 & 15);
        if t == 15 && one < 8 {
            made.a = NONE;
        }
        made.kind = match (one, two) {
            (0, 0) => if t == 15 { Kind::Mul } else { Kind::Mla },
            (0, 1) => Kind::Mls,
            (1, 0) | (1, 1) | (1, 2) | (1, 3) => Kind::SmlaHalf,
            (5, 0) | (5, 1) => Kind::Smmla,
            (8, 0) => Kind::Smull,
            (9, 15) => Kind::Sdiv,
            (10, 0) => Kind::Umull,
            (11, 15) => Kind::Udiv,
            (12, 0) => Kind::Smlal,
            (14, 0) => Kind::Umlal,
            (14, 6) => Kind::Umaal,
            _ => Kind::Unknown,
        };
        made.by = two as u8;
    }
    made
}
