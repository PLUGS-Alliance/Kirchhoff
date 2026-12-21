//! Draws tests of one instruction each, and lays them out for the program `programs/one.s`.
//!
//! An instruction is drawn as bits, so undefined encodings come up too. The decoder under test only says which
//! operands the bits name, so that a load gets an address that exists. What the bits mean is for the referee to say:
//! if the decoder reads them wrongly, the two answers differ.

use crate::pairs::is_udf;
use crate::places::{Places, SCRATCH};
use crate::random::Random;
use crate::station::LeftOut;
use cortex::decode::{decode, is_long, Kind, Op, AFTER, INDEXED, NOWHERE};

/// Words of a test's row in the table, and of its record.
pub const ROW: u32 = 22;
pub const RECORD: u32 = 27;
/// Bytes of a slot, and where in it the instruction stands. The rest is `svc 0`.
pub const SLOT: u32 = 40;
const HERE: u32 = 12;
const CALL: u32 = 0xDF00;
/// Bytes of `svc 0` after the last slot, so that a load from beside the program counter finds something there.
const TAIL: u32 = 4608;

#[derive(Clone)]
pub struct Test {
    pub kind: Kind,
    pub halfwords: Vec<u32>,
    /// r0 to r15 as the instruction finds them. 15 is where the test starts.
    pub registers: [u32; 16],
    pub flags: u32,
    pub control: u32,
    pub configuration: u32,
    pub handlers: u32,
    pub first: u32,
    pub step: u32,
}

pub struct Batch {
    pub tests: Vec<Test>,
    pub table: u32,
    pub slots: u32,
}

/// The first halfwords and second halfwords that a long instruction is drawn from: bits that are fixed, their value,
/// and how often. Where the architecture fixes many bits, drawing them all would almost never find the instruction.
const SHAPES: [(u32, u32, u32, u32, u32); 24] = [
    (0xFE40, 0xE800, 0x2000, 0, 6),      // many registers at once
    (0xFE40, 0xE840, 0, 0, 5),           // two registers at once
    (0xFFF0, 0xE850, 0x0F00, 0x0F00, 2), // the loads and stores that can fail
    (0xFFF0, 0xE840, 0, 0, 2),
    (0xFFF0, 0xE8D0, 0x0FCF, 0x0F4F, 2),
    (0xFFF0, 0xE8C0, 0x0FC0, 0x0F40, 2),
    (0xFFF0, 0xE8D0, 0xFFE0, 0xF000, 3), // jumps by a table
    (0xFE00, 0xEA00, 0x8000, 0, 12),     // figures of registers
    (0xFA00, 0xF000, 0x8000, 0, 10),     // figures with a constant
    (0xFA00, 0xF200, 0x8000, 0, 8),
    (0xFFC0, 0xF380, 0x8020, 0, 3),      // saturation
    (0xFFC0, 0xF300, 0x8020, 0, 3),
    (0xFFD0, 0xF300, 0xF0F0, 0, 2),
    (0xF800, 0xF000, 0xD000, 0x8000, 3), // jumps
    (0xF800, 0xF000, 0x9000, 0x9000, 4),
    (0xFFF0, 0xF380, 0xF3E0, 0x8000, 4), // the special registers
    (0xFFFF, 0xF3EF, 0xF0E0, 0x8000, 4),
    (0xFFFF, 0xF3BF, 0xFF00, 0x8F00, 1), // barriers
    (0xFFFF, 0xF3AF, 0xFF00, 0x8000, 1), // hints
    (0xFE00, 0xF800, 0, 0, 12),          // one load or store
    (0xFF00, 0xFA00, 0xF000, 0xF000, 14),
    (0xFF80, 0xFB00, 0x00C0, 0, 9),      // products
    (0xFF80, 0xFB80, 0, 0, 9),
    (0xEC00, 0xEC00, 0, 0, 2),           // coprocessors
];

pub fn bits(random: &mut Random) -> (u32, u32) {
    if random.often(1) {
        // Arm's own undefined instruction, short and long.
        let imm = random.next();
        return if random.often(50) { (0xDE00 | imm & 255, CALL) } else { (0xF7F0 | imm & 15, 0xA000 | imm >> 8 & 0xFFF) };
    }
    if random.often(30) {
        let mut h = random.next() & 0xFFFF;
        while is_long(h) {
            h = random.next() & 0xFFFF;
        }
        return (h, CALL);
    }
    let mut whole = 0;
    for shape in SHAPES.iter() {
        whole += shape.4;
    }
    let mut left = random.under(whole);
    for &(mask, value, mask_two, value_two, weight) in SHAPES.iter() {
        if left < weight {
            let (h, k) = (random.next() & 0xFFFF, random.next() & 0xFFFF);
            return (h & !mask | value, k & !mask_two | value_two);
        }
        left -= weight;
    }
    (CALL, CALL)
}

/// Whether the station says that the referee can't be asked about these bits.
fn barred(bars: &[LeftOut], h: u32, l: u32) -> bool {
    bars.iter().any(|bar| h & bar.first.0 == bar.first.1 && l & bar.second.0 == bar.second.1)
}

/// Kinds that can't be tested this way, each with the reason.
fn left_out(op: &Op) -> bool {
    match op.kind {
        // The architecture promises nothing.
        Kind::Unpredictable => true,
        // The processor would sleep, and nothing would wake it.
        Kind::Wfi | Kind::Wfe => true,
        // Renode stops for its debugger.
        Kind::Bkpt => true,
        // With all faults masked, the call that ends the test would lock the processor.
        Kind::Cps => op.imm == 1 && op.by & 1 == 1,
        // A new stack pointer from a random number, or the same mask.
        Kind::Msr => matches!(op.imm, 8 | 9 | 19),
        _ => false,
    }
}

/// Whether an instruction only works on registers, so it can stand anywhere in an if-then block.
fn quiet(op: &Op) -> bool {
    use Kind::*;
    let loads = matches!(
        op.kind,
        Ldr | Ldrb | Ldrh | Ldrsb | Ldrsh | Str | Strb | Strh | Ldrd | Strd | Ldm | Stm | Ldrex | Strex
    );
    let jumps = matches!(op.kind, B | Bl | Blx | Bx | Cbz | Cbnz | Tbb | Tbh | It | Svc | Bkpt | Wfi | Wfe);
    let special = matches!(op.kind, Msr | Cps | Undefined | Unpredictable | Coprocessor);
    !loads && !jumps && !special && op.place != NOWHERE && (op.d < 13 || op.d == 16)
}

/// The address of one of the calls around the instruction of slot `k`.
fn pad(random: &mut Random, slots: u32, k: u32) -> u32 {
    slots + k * SLOT + 2 * random.under(HERE / 2)
}

/// Draws one test for slot `k`. `None` if the draw can't be tested.
fn draw(random: &mut Random, places: &Places, bars: &[LeftOut], slots: u32, count: u32, k: u32) -> Option<Test> {
    let (mut h, mut l) = bits(random);
    let mut op = decode(h, l);
    if left_out(&op) || barred(bars, h, l) {
        return None;
    }
    // Renode runs some encodings that Arm leaves undefined as other instructions, so it can't say what is undefined.
    // LLVM does, in the check `encodings`. Here Arm's own undefined instruction stands for all of them.
    if op.kind == Kind::Undefined && !is_udf(h, l) {
        return None;
    }
    let here = slots + k * SLOT + HERE;
    let mut test = Test {
        kind: op.kind,
        halfwords: Vec::new(),
        registers: [0; 16],
        flags: random.next() & 0xF80F_0000,
        control: random.often(25) as u32,
        configuration: 0x200 | (random.under(4) << 3),
        handlers: if random.often(50) { 0x7_0000 } else { 0 },
        first: random.next(),
        step: random.next(),
    };
    for register in 0..15 {
        test.registers[register] = random.value();
    }
    test.registers[13] = places.free + 0x100 + 4 * random.under(0x300);
    test.registers[15] = here;
    let scratch = places.scratch;

    match op.kind {
        Kind::B | Kind::Bl | Kind::Cbz | Kind::Cbnz | Kind::It => {
            (h, l) = aim(random, op, h, l, here, slots, count)?;
            op = decode(h, l);
        }
        Kind::Bx | Kind::Blx => {
            let to = random.under(count);
            let odd = !random.often(10) as u32;
            if op.m < 13 {
                test.registers[op.m as usize] = pad(random, slots, to) | odd;
            } else if op.m == 14 {
                test.registers[14] = pad(random, slots, to) | odd;
            }
        }
        Kind::Tbb | Kind::Tbh => {
            if op.n == 15 || op.n == op.m {
                return None;
            }
            // From after the instruction to the last call before the next slot's instruction.
            let far = random.under((SLOT - 4) / 2);
            let index = random.under(16);
            test.registers[op.m as usize] = index;
            test.registers[op.n as usize] = scratch + 32;
            test.first = far * if op.kind == Kind::Tbb { 0x0101_0101 } else { 0x0001_0001 };
            test.step = 0;
        }
        Kind::Ldr | Kind::Ldrb | Kind::Ldrh | Kind::Ldrsb | Kind::Ldrsh | Kind::Str | Kind::Strb | Kind::Strh
        | Kind::Ldrd | Kind::Strd | Kind::Ldrex | Kind::Strex | Kind::Ldm | Kind::Stm => {
            address(random, &op, &mut test, scratch)?;
            let list = op.kind == Kind::Ldm && op.imm >> 15 & 1 == 1;
            if list || op.kind == Kind::Ldr && op.d == 15 {
                // What it loads is where it goes on.
                if op.n == 15 {
                    return None;
                }
                let to = random.under(count);
                test.first = pad(random, slots, to) | !random.often(10) as u32;
                test.step = 0;
            }
            if op.kind == Kind::Ldr && op.d == 13 {
                if op.n == 15 {
                    return None;
                }
                test.first = scratch + 64 | random.under(4);
                test.step = 0;
            }
        }
        _ => {}
    }
    if op.d == 13 && !matches!(op.kind, Kind::Ldr | Kind::Undefined | Kind::Coprocessor) {
        stack(random, &op, &mut test, scratch)?;
    }
    if op.d == 15 && matches!(op.kind, Kind::AddR | Kind::MovR) && op.size == 2 {
        if op.m == 13 {
            return None;
        }
        let to = random.under(count);
        let to = pad(random, slots, to) | random.under(2);
        test.registers[op.m as usize] = if op.kind == Kind::MovR { to } else { to.wrapping_sub(here + 4) };
    }
    if op.kind == Kind::Msr && matches!(op.imm, 17 | 18) && op.n < 13 {
        test.registers[op.n as usize] &= places.priorities;
    }
    if op.kind == Kind::Msr && op.imm == 20 && op.n < 13 {
        test.registers[op.n as usize] &= 3;
    }
    if op.kind == Kind::It {
        test.halfwords.push(h);
        block(random, bars, &mut test, h & 15);
        return Some(test);
    }
    if quiet(&op) && random.often(15) {
        // Start in the middle of an if-then block, as after an interrupt.
        let mask = random.under(15) + 1;
        let state = random.under(14) << 4 | mask;
        test.flags |= (state & 3) << 25 | (state >> 2) << 10;
        test.kind = Kind::It;
        block(random, bars, &mut test, mask);
        return Some(test);
    }
    test.halfwords.push(h);
    if op.size == 4 {
        test.halfwords.push(l);
    }
    Some(test)
}

/// Fills an if-then block of as many instructions as the mask says.
fn block(random: &mut Random, bars: &[LeftOut], test: &mut Test, mask: u32) {
    for _ in 0..4 - mask.trailing_zeros() {
        loop {
            let (h, l) = bits(random);
            let op = decode(h, l);
            if quiet(&op) && !left_out(&op) && !barred(bars, h, l) {
                test.halfwords.push(h);
                if op.size == 4 {
                    test.halfwords.push(l);
                }
                break;
            }
        }
    }
}

/// Points a jump at one of the calls in some slot.
fn aim(random: &mut Random, op: Op, h: u32, l: u32, here: u32, slots: u32, count: u32) -> Option<(u32, u32)> {
    if op.kind == Kind::It {
        return Some((h, l));
    }
    let from = here + 4;
    if op.kind == Kind::Cbz || op.kind == Kind::Cbnz {
        // Up to the last call before the next slot's instruction.
        let far = 1 + random.under((SLOT - 6) / 2);
        return Some((h & !0x02F8 | (far & 31) << 3 | (far >> 5) << 9, l));
    }
    // How far each form of the jump reaches, in halfwords.
    let reach: i64 = match (op.size, op.cond) {
        (2, 14) => 1 << 10,
        (2, _) => 1 << 7,
        (_, 14) => 1 << 23,
        _ => 1 << 19,
    };
    for _ in 0..50 {
        let to = if op.size == 2 {
            let near = (here - slots) / SLOT + random.under(64);
            if near < 32 || near - 32 >= count {
                continue;
            }
            pad(random, slots, near - 32)
        } else {
            let to = random.under(count);
            pad(random, slots, to)
        };
        let far = (to as i64 - from as i64) / 2;
        if far < -reach || far >= reach {
            continue;
        }
        let far = far as i32 as u32;
        return Some(match (op.size, op.cond) {
            (2, 14) => (h & !0x7FF | far & 0x7FF, l),
            (2, _) => (h & !0xFF | far & 0xFF, l),
            (_, 14) => {
                let sign = far >> 23 & 1;
                let (j1, j2) = (1 ^ sign ^ far >> 22 & 1, 1 ^ sign ^ far >> 21 & 1);
                (h & !0x7FF | sign << 10 | far >> 11 & 0x3FF, l & !0x2FFF | j1 << 13 | j2 << 11 | far & 0x7FF)
            }
            _ => {
                let sign = far >> 19 & 1;
                let (j2, j1) = (far >> 18 & 1, far >> 17 & 1);
                (h & !0x43F | sign << 10 | far >> 11 & 0x3F, l & !0x2FFF | j1 << 13 | j2 << 11 | far & 0x7FF)
            }
        });
    }
    None
}

/// Chooses the registers of a load or a store so that it lands in the scratch memory.
fn address(random: &mut Random, op: &Op, test: &mut Test, scratch: u32) -> Option<()> {
    if op.n == 15 {
        // It loads from beside the program, which is the same for both.
        return Some(());
    }
    let whole = matches!(op.kind, Kind::Ldm | Kind::Stm | Kind::Ldrd | Kind::Strd | Kind::Ldrex | Kind::Strex);
    let bytes = match op.kind {
        Kind::Ldm | Kind::Stm => 4 * op.imm.count_ones(),
        _ => 8,
    };
    let mut at = scratch + 4 * random.under((SCRATCH - bytes) / 4 + 1);
    if op.n != 13 && random.often(if whole { 10 } else { 50 }) {
        at += random.under(4);
    }
    let base = match op.kind {
        Kind::Ldm | Kind::Stm => if op.by == 1 { at + bytes } else { at },
        _ if op.shift == INDEXED => {
            if op.m == op.n || op.m >= 13 {
                return None;
            }
            let index = random.under(16);
            test.registers[op.m as usize] = index;
            at.wrapping_sub(index << op.by)
        }
        _ if op.shift == AFTER => at,
        _ => at.wrapping_sub(op.imm),
    };
    if op.n == 13 && base & 3 != 0 {
        return None;
    }
    test.registers[op.n as usize & 15] = base;
    Some(())
}

/// Chooses the registers of a sum that goes into the stack pointer, so that there is a stack afterwards.
fn stack(random: &mut Random, op: &Op, test: &mut Test, scratch: u32) -> Option<()> {
    match op.kind {
        Kind::AddI | Kind::SubI if op.imm <= 512 => {
            test.registers[13] = if op.kind == Kind::AddI { scratch - (op.imm & !3) } else { scratch + (op.imm & !3) };
        }
        Kind::AddR | Kind::SubR if op.n == 13 && op.m < 13 => {
            test.registers[13] = scratch;
            test.registers[op.m as usize] = random.under(16);
        }
        Kind::MovR if op.m < 13 => test.registers[op.m as usize] = scratch + random.under(64),
        _ => return None,
    }
    Some(())
}

/// How many tests a chip has room for at once.
pub fn fits(places: &Places, monitor: u32) -> u32 {
    let by_records = places.room() / (4 * RECORD) - 2;
    let by_flash = places.code_size.saturating_sub(monitor + 2 * TAIL) / (4 * ROW + SLOT);
    by_records.min(by_flash)
}

/// Draws tests for one program whose first part, the monitor, is so many bytes long.
pub fn batch(random: &mut Random, places: &Places, bars: &[LeftOut], monitor: u32, count: u32) -> Batch {
    let table = places.code + (monitor + 63 & !63);
    let slots = table + count * ROW * 4 + TAIL;
    let mut tests = Vec::new();
    while (tests.len() as u32) < count {
        let k = tests.len() as u32;
        if let Some(test) = draw(random, places, bars, slots, count, k) {
            tests.push(test);
        }
    }
    Batch { tests, table, slots }
}

fn word(image: &mut Vec<u8>, value: u32) {
    image.extend_from_slice(&value.to_le_bytes());
}

fn calls(image: &mut Vec<u8>, end: u32) {
    while (image.len() as u32) < end {
        image.extend_from_slice(&(CALL as u16).to_le_bytes());
    }
}

/// The whole program: the monitor, the table and the slots.
pub fn image(places: &Places, monitor: &[u8], batch: &Batch) -> Vec<u8> {
    let mut image = monitor.to_vec();
    calls(&mut image, batch.table - places.code);
    for test in batch.tests.iter() {
        let r = &test.registers;
        for k in [0, 1, 2, 3, 12, 14, 15] {
            word(&mut image, r[k]);
        }
        word(&mut image, test.flags | 1 << 24);
        for k in 4..12 {
            word(&mut image, r[k]);
        }
        for value in [r[13], test.control, test.configuration, test.handlers, test.first, test.step] {
            word(&mut image, value);
        }
    }
    calls(&mut image, batch.slots - places.code);
    for (k, test) in batch.tests.iter().enumerate() {
        let slot = batch.slots - places.code + k as u32 * SLOT;
        calls(&mut image, slot + HERE);
        for &half in test.halfwords.iter() {
            image.extend_from_slice(&(half as u16).to_le_bytes());
        }
        calls(&mut image, slot + SLOT);
    }
    let end = image.len() as u32 + TAIL;
    calls(&mut image, end);
    image
}

/// What each word of a record is.
pub const FIELDS: [&str; 27] = [
    "exception", "return value", "frame", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r0", "r1", "r2", "r3", "r12",
    "lr", "pc", "status", "main stack", "process stack", "control", "primask", "basepri", "fault", "hard fault", "scratch",
];
